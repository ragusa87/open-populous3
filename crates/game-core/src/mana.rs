//! A player's mana (rev/economy.md "Mana rules"): what is gained or spent during a turn waits in
//! `incoming` (`add`); once per turn `tick` adds the income, feeds the training
//! units (`crate::production`), charges the spells and banks the rest. Only `tick` changes the bank, the
//! spell charges and the training units' stores.
//!
//! `advisor_eta`/`advisor_fraction` are the HUD mana bar's own basis (rev/economy.md "The mana bar
//! (HUD)"): the bar is not `bank / MAX_MANA` at all, it is `received` (last turn's income) against a pacing
//! estimate for whatever spell is currently charging, always full with nothing charging.

use crate::production::{self, Production};
use crate::spell_book::{SpellBook, SpellSlot};
use crate::time::{Countdown, Every, Tick, Ticks};
use crate::tribes::Controller;

/// An amount of mana.
#[derive(
    Clone,
    Copy,
    Debug,
    Default,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    serde::Serialize,
    serde::Deserialize,
)]
pub struct Mana(pub u32);

impl Mana {
    pub const ZERO: Mana = Mana(0);

    pub fn saturating_sub(self, other: Mana) -> Mana {
        Mana(self.0.saturating_sub(other.0))
    }
}

impl std::ops::Add for Mana {
    type Output = Mana;
    fn add(self, other: Mana) -> Mana {
        Mana(self.0.saturating_add(other.0))
    }
}

impl std::ops::AddAssign for Mana {
    fn add_assign(&mut self, other: Mana) {
        *self = *self + other;
    }
}

/// `MAX_MANA` (constant.dat).
pub const MAX_MANA: Mana = Mana(1_000_000);
/// `START_MANA` (constant.dat).
pub const START_MANA: Mana = Mana(30_000);
/// `SHAMEN_DEAD_MANA_%_LOST`: the tribe's own share of `base` lost when its shaman dies (rev/economy.md
/// "Shaman death"). File and exe agree: 25.
pub const SHAMEN_DEAD_MANA_PCT_LOST: u32 = 25;
/// `SHAMEN_DEAD_MANA_%_GAIN`: the killer tribe's own share, through a delayed reservoir (1000 turns) not
/// implemented yet - exe-confirmed 0, not the file's 25, so there is nothing to deliver either way.
pub const SHAMEN_DEAD_MANA_PCT_GAIN: u32 = 0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ManaPool {
    pub bank: Mana,
    /// Gained or spent this turn, not distributed yet.
    pub incoming: Mana,
    /// The last income.
    pub received: Mana,
    /// Charged into spells since the last income.
    pub used: Mana,
    /// The HUD mana bar's own target (rev/economy.md "The mana bar (HUD)", `advisor_fraction`):
    /// `Mana::ZERO` when no spell is charging. Recomputed every income turn from the charging candidate.
    pub advisor_eta: Mana,
    /// Mana given with a delay (`give_delayed`), released into `incoming` turn by turn.
    pub reservoir: Reservoir,
    /// The last distribution had mana with nowhere to go while a spell that could take it was paused (`wasting`):
    /// the HUD mana bar flashes.
    #[serde(default)]
    pub wasted: bool,
}

/// `give_mana_delayed`'s wait (rev/economy.md "Reservoir"): 1000 turns before any of it is released.
pub const RESERVOIR_DELAY: Ticks = Ticks::new(1000);
/// The same wait in a multiplayer game (the original's multiplayer game flag, "Reservoir").
pub const RESERVOIR_DELAY_MULTIPLAYER: Ticks = Ticks::new(50);

/// The reservoir's wait in a game that is (or is not) a multiplayer one.
pub fn reservoir_delay(multiplayer: bool) -> Ticks {
    if multiplayer {
        RESERVOIR_DELAY_MULTIPLAYER
    } else {
        RESERVOIR_DELAY
    }
}

/// Delayed mana (rev/economy.md "Reservoir"): `held` waits `delay` (`reservoir_delay`) after the last gift, then
/// flows out at a `rate` fixed when the release starts (`release_rate`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Reservoir {
    pub held: Mana,
    wait: Option<Countdown>,
    rate: Mana,
}

impl Reservoir {
    /// A gift: added to what is held, and the wait of `delay` starts over.
    pub fn give(&mut self, amount: Mana, delay: Ticks) {
        self.held += amount;
        self.wait = Some(Countdown::new(delay));
        self.rate = Mana::ZERO;
    }

    /// One turn: nothing while waiting, then `rate` (at most what is left).
    pub fn release(&mut self) -> Mana {
        if self.held == Mana::ZERO {
            return Mana::ZERO;
        }
        if let Some(wait) = &mut self.wait {
            if !wait.tick() {
                return Mana::ZERO;
            }
            self.wait = None;
        }
        if self.rate == Mana::ZERO {
            self.rate = release_rate(self.held);
        }
        let out = self.rate.min(self.held);
        self.held = self.held.saturating_sub(out);
        out
    }
}

/// The release rate per turn for the amount left when it starts ("Reservoir"'s table).
pub fn release_rate(left: Mana) -> Mana {
    match left.0 {
        0..36_000 => Mana((left.0 / 24).max(1)),
        36_000..=361_500 => Mana(1500),
        _ => Mana(left.0 / 240),
    }
}

impl Default for ManaPool {
    fn default() -> Self {
        ManaPool {
            bank: START_MANA,
            incoming: Mana::ZERO,
            received: Mana::ZERO,
            used: Mana::ZERO,
            advisor_eta: Mana::ZERO,
            reservoir: Reservoir::default(),
            wasted: false,
        }
    }
}

impl ManaPool {
    /// Mana gained during the turn ("Spending and other sources"): settled by the next `tick`.
    pub fn add(&mut self, amount: Mana) {
        self.incoming += amount;
    }

    /// `give_mana_delayed`: mana that reaches `incoming` only once the reservoir releases it (`Reservoir`).
    pub fn give_delayed(&mut self, amount: Mana, delay: Ticks) {
        self.reservoir.give(amount, delay);
    }

    /// The turn's update ("Every turn, per tribe"): `income` (`GameMap::mana_income`, huts-and-training.md
    /// rule 7) on `update_every`'s turns (`balance::Income::update_every`), the reservoir's release, then
    /// `distribute`.
    pub fn tick(
        &mut self,
        now: Tick,
        update_every: Every,
        income: Mana,
        book: &mut SpellBook,
        stores: &mut [&mut Production],
        by: Controller,
    ) {
        if update_every.fires(now, 0) {
            self.received = income;
            self.used = Mana::ZERO;
            self.incoming += income;
            self.advisor_eta = advisor_eta(book, update_every);
        }
        self.incoming += self.reservoir.release();
        self.distribute(book, stores, by);
    }

    /// The HUD mana bar's own fill fraction (`0.0..=1.0`, "The mana bar (HUD)"): always full with nothing
    /// charging (`advisor_eta` zero); otherwise how well `received` kept pace with `advisor_eta`'s estimate,
    /// scaled the same ~1.78x the exe does (`456 / 256`).
    pub fn advisor_fraction(&self) -> f32 {
        if self.advisor_eta == Mana::ZERO {
            return 1.0;
        }
        let scale = ((self.advisor_eta.0 as u64 * 456 / 256) as u32).max(1);
        let value = self.received.0.min(scale);
        value as f32 / scale as f32
    }

    /// The distribution ("Distribution"): the training units' `stores` making nothing give some back; those
    /// making something take their share of half of `incoming` (`production::charge`); the rest charges
    /// the spells (`SpellBook::charge`); with every spell full, the stores take another share of what is
    /// left, and the rest goes to the bank. A computer player's stores get no second share: the rest is banked
    /// [exe]; its spells still charge here [ours: its mana-paid casts from the bank are not modelled yet].
    pub fn distribute(
        &mut self,
        book: &mut SpellBook,
        stores: &mut [&mut Production],
        by: Controller,
    ) {
        for store in stores.iter_mut() {
            self.incoming += store.refund();
        }
        let half = Mana(self.incoming.0 / 2);
        let half_left = production::charge(stores, half);
        self.wasted = wasting(self.incoming, half_left != half, book);
        let rest = self.incoming.saturating_sub(half) + half_left;
        let mut left = book.charge(rest);
        self.used += rest.saturating_sub(left);
        if by == Controller::Human && !book.slots.iter().any(SpellSlot::takes_mana) {
            left = production::top_up(stores, left);
        }
        self.bank = (self.bank + left).min(MAX_MANA);
        self.incoming = Mana::ZERO;
    }
}

/// The distribution's "nowhere to go" case that flashes the mana bar (rev/economy.md "Mana distribution and cast
/// cost"): `incoming` to give, no training unit took any, no spell takes mana, and a known spell not full is paused
/// (the original's "blocked"). Every spell simply full wastes it silently.
fn wasting(incoming: Mana, stores_took: bool, book: &SpellBook) -> bool {
    incoming > Mana::ZERO
        && !stores_took
        && !book.slots.iter().any(SpellSlot::takes_mana)
        && book.slots.iter().any(|s| s.is_recharging() && s.paused)
}

/// `[ours]`: the exe scales its own advisor estimate by an undecoded global byte (rev/economy.md "The mana bar
/// (HUD)"). Lacking it, this reads `SpellStats::advisor_seconds` as "the candidate should be full in about this
/// long" and spreads its own cost over that many income periods, rounded up.
fn advisor_eta(book: &SpellBook, update_every: Every) -> Mana {
    let Some(stats) = book.charging_candidate() else {
        return Mana::ZERO;
    };
    let periods = (Ticks::secs(stats.advisor_seconds).get() / update_every.period()).max(1);
    Mana(stats.cost.div_ceil(periods))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::spell_book::{Availability, SpellKind};

    /// A plausible income, for tests that only care about the tick's own timing, not `GameMap::mana_income`.
    const TEST_INCOME: Mana = Mana(560);
    /// `balance::Income::update_every`'s default, for tests that build a `ManaPool` on its own.
    const UPDATE_EVERY: Every = crate::balance::Balance::ours().income.update_every;

    fn book(known: &[SpellKind]) -> SpellBook {
        let mut b = SpellBook::new();
        for &k in known {
            b.set(k, Availability::Known);
        }
        b
    }

    #[test]
    fn spells_charge_first_and_the_rest_is_banked() {
        let mut b = book(&[SpellKind::Blast]);
        let mut pool = ManaPool {
            bank: Mana::ZERO,
            ..ManaPool::default()
        };
        pool.add(Mana(1000));
        pool.distribute(&mut b, &mut [], Controller::Human);
        assert_eq!(
            b.slot(SpellKind::Blast).unwrap().charges,
            4,
            "4 charges of 40"
        );
        assert_eq!(
            (pool.used, pool.bank, pool.incoming),
            (Mana(160), Mana(840), Mana::ZERO)
        );
    }

    #[test]
    fn income_with_only_a_paused_spell_to_charge_is_wasted() {
        let mut b = book(&[SpellKind::Blast]);
        b.set_paused(SpellKind::Blast, true);
        let mut pool = ManaPool::default();
        pool.add(Mana(1000));
        pool.distribute(&mut b, &mut [], Controller::Human);
        assert!(pool.wasted);
        pool.distribute(&mut b, &mut [], Controller::Human);
        assert!(
            !pool.wasted,
            "cleared by the next distribution, with nothing to give"
        );
        b.set_paused(SpellKind::Blast, false);
        pool.add(Mana(1000));
        pool.distribute(&mut b, &mut [], Controller::Human);
        assert!(!pool.wasted, "the spell took it");
    }

    #[test]
    fn full_spells_waste_income_silently() {
        let mut b = book(&[SpellKind::Blast]);
        b.fill();
        let mut pool = ManaPool::default();
        pool.add(Mana(1000));
        pool.distribute(&mut b, &mut [], Controller::Human);
        assert!(!pool.wasted);
    }

    #[test]
    fn training_units_take_their_share_before_the_spells() {
        let mut b = book(&[SpellKind::Swarm]);
        let mut pool = ManaPool {
            bank: Mana::ZERO,
            ..ManaPool::default()
        };
        let mut warrior = Production {
            stored: 0,
            cost: 3500,
            short: false,
        };
        pool.add(Mana(560));
        pool.distribute(&mut b, &mut [&mut warrior], Controller::Human);
        assert_eq!(
            warrior.stored, 109,
            "a 32nd of its cost, out of half of 560"
        );
        assert_eq!(
            (pool.used, pool.bank),
            (Mana(451), Mana::ZERO),
            "the rest charges the spell, still not full"
        );
    }

    #[test]
    fn with_every_spell_full_the_store_takes_a_second_share() {
        let mut pool = ManaPool {
            bank: Mana::ZERO,
            ..ManaPool::default()
        };
        let mut warrior = Production {
            stored: 0,
            cost: 3500,
            short: false,
        };
        pool.add(Mana(560));
        pool.distribute(
            &mut SpellBook::new(),
            &mut [&mut warrior],
            Controller::Human,
        );
        assert_eq!((warrior.stored, pool.bank), (218, Mana(342)));
    }

    #[test]
    fn a_computer_player_s_store_gets_no_second_share_and_the_rest_is_banked() {
        let mut pool = ManaPool {
            bank: Mana::ZERO,
            ..ManaPool::default()
        };
        let mut warrior = Production {
            stored: 0,
            cost: 1000,
            short: false,
        };
        pool.add(Mana(560));
        pool.distribute(
            &mut SpellBook::new(),
            &mut [&mut warrior],
            Controller::Computer,
        );
        assert_eq!(
            (warrior.stored, pool.bank),
            (31, Mana(529)),
            "cost / 32 from half the income"
        );
    }

    #[test]
    fn a_store_making_nothing_goes_back_to_the_bank() {
        let mut pool = ManaPool {
            bank: Mana::ZERO,
            ..ManaPool::default()
        };
        let mut done = Production {
            stored: 150,
            cost: 0,
            short: false,
        };
        pool.distribute(&mut SpellBook::new(), &mut [&mut done], Controller::Human);
        assert_eq!((done.stored, pool.bank), (50, Mana(100)));
    }

    #[test]
    fn the_bank_is_capped() {
        let mut pool = ManaPool {
            bank: Mana(999_990),
            ..ManaPool::default()
        };
        pool.add(Mana(100));
        pool.distribute(&mut SpellBook::new(), &mut [], Controller::Human);
        assert_eq!(pool.bank, MAX_MANA);
    }

    #[test]
    fn added_mana_waits_for_the_tick() {
        let mut b = book(&[SpellKind::Blast]);
        let mut pool = ManaPool::default();
        pool.add(Mana(40));
        assert_eq!(b.slot(SpellKind::Blast).unwrap().charges, 0);
        pool.tick(
            Tick::ZERO.next(),
            UPDATE_EVERY,
            TEST_INCOME,
            &mut b,
            &mut [],
            Controller::Human,
        );
        assert_eq!(
            b.slot(SpellKind::Blast).unwrap().charges,
            1,
            "tick 1 is not an income turn: just the added 40"
        );
    }

    #[test]
    fn income_comes_every_4_turns() {
        let mut b = SpellBook::new();
        let mut pool = ManaPool {
            bank: Mana::ZERO,
            ..ManaPool::default()
        };
        let mut now = Tick::ZERO;
        for _ in 0..8 {
            now = now.next();
            pool.tick(
                now,
                UPDATE_EVERY,
                TEST_INCOME,
                &mut b,
                &mut [],
                Controller::Human,
            );
        }
        assert_eq!(
            (pool.bank, pool.received),
            (Mana(2 * TEST_INCOME.0), TEST_INCOME)
        );
    }

    #[test]
    fn used_counts_since_the_last_income() {
        let mut b = book(&[SpellKind::Swarm]);
        let mut pool = ManaPool {
            bank: Mana::ZERO,
            ..ManaPool::default()
        };
        pool.tick(
            Tick::ZERO,
            UPDATE_EVERY,
            TEST_INCOME,
            &mut b,
            &mut [],
            Controller::Human,
        );
        assert_eq!(
            (pool.used, pool.bank),
            (Mana(480), Mana(80)),
            "4 swarm charges of 120"
        );
        pool.tick(
            Tick::ZERO.next(),
            UPDATE_EVERY,
            TEST_INCOME,
            &mut b,
            &mut [],
            Controller::Human,
        );
        assert_eq!(pool.used, Mana(480), "kept between incomes");
    }

    #[test]
    fn advisor_fraction_is_full_with_nothing_charging() {
        assert_eq!(ManaPool::default().advisor_fraction(), 1.0);
    }

    #[test]
    fn advisor_fraction_reflects_how_income_kept_pace() {
        let short = ManaPool {
            advisor_eta: Mana(100),
            received: Mana(50),
            ..ManaPool::default()
        };
        assert!(
            (short.advisor_fraction() - 50.0 / 178.0).abs() < 0.001,
            "scale = 100 * 456 / 256 = 178"
        );
        let caught_up = ManaPool {
            advisor_eta: Mana(100),
            received: Mana(1000),
            ..ManaPool::default()
        };
        assert_eq!(caught_up.advisor_fraction(), 1.0, "never past a full bar");
    }

    #[test]
    fn advisor_eta_is_zero_with_no_charging_spell() {
        let mut pool = ManaPool::default();
        pool.tick(
            Tick::ZERO,
            UPDATE_EVERY,
            TEST_INCOME,
            &mut SpellBook::new(),
            &mut [],
            Controller::Human,
        );
        assert_eq!(pool.advisor_eta, Mana::ZERO);
    }

    #[test]
    fn advisor_eta_is_spread_from_the_charging_candidate() {
        let mut b = book(&[SpellKind::Blast]);
        let mut pool = ManaPool::default();
        pool.tick(
            Tick::ZERO,
            UPDATE_EVERY,
            TEST_INCOME,
            &mut b,
            &mut [],
            Controller::Human,
        );
        assert_eq!(
            pool.advisor_eta,
            Mana(1),
            "blast: cost 40 over 30 s / 4 turns = 90 periods, rounded up"
        );
    }

    #[test]
    fn the_release_rate_follows_the_amount_left() {
        assert_eq!(release_rate(Mana(10)), Mana(1), "at least 1");
        assert_eq!(release_rate(Mana(24_000)), Mana(1000));
        assert_eq!(release_rate(Mana(36_000)), Mana(1500));
        assert_eq!(release_rate(Mana(361_500)), Mana(1500));
        assert_eq!(release_rate(Mana(480_000)), Mana(2000));
    }

    #[test]
    fn delayed_mana_waits_then_flows_at_its_starting_rate() {
        let mut r = Reservoir::default();
        r.give(Mana(2400), RESERVOIR_DELAY);
        for _ in 1..RESERVOIR_DELAY.get() {
            assert_eq!(r.release(), Mana::ZERO);
        }
        assert_eq!(r.release(), Mana(100), "the 1000th turn: 2400 / 24");
        assert_eq!(
            r.release(),
            Mana(100),
            "the rate stays while the amount shrinks"
        );
        let rest: u32 = (0..30).map(|_| r.release().0).sum();
        assert_eq!((rest, r.held), (2200, Mana::ZERO));
    }

    #[test]
    fn a_multiplayer_game_waits_50_turns() {
        let mut r = Reservoir::default();
        r.give(Mana(2400), reservoir_delay(true));
        assert!((1..50).all(|_| r.release() == Mana::ZERO));
        assert_eq!(r.release(), Mana(100));
        assert_eq!(reservoir_delay(false), RESERVOIR_DELAY);
    }

    #[test]
    fn another_gift_restarts_the_wait() {
        let mut r = Reservoir::default();
        r.give(Mana(2400), RESERVOIR_DELAY);
        for _ in 0..RESERVOIR_DELAY.get() {
            r.release();
        }
        r.give(Mana(100), RESERVOIR_DELAY);
        assert_eq!(
            (r.release(), r.held),
            (Mana::ZERO, Mana(2400)),
            "held again, 100 of the first already out"
        );
    }

    #[test]
    fn released_mana_is_distributed_like_any_other() {
        let mut pool = ManaPool {
            bank: Mana::ZERO,
            ..ManaPool::default()
        };
        pool.give_delayed(Mana(240), RESERVOIR_DELAY);
        let mut now = Tick::ZERO;
        for _ in 0..RESERVOIR_DELAY.get() {
            now = now.next();
            pool.tick(
                now,
                UPDATE_EVERY,
                Mana::ZERO,
                &mut SpellBook::new(),
                &mut [],
                Controller::Human,
            );
        }
        assert_eq!(
            pool.bank,
            Mana(10),
            "240 / 24 banked on the last turn of the wait"
        );
    }
}
