//! A player's mana (rev/economy.md "Mana rules"): what is gained or spent during a turn waits in
//! `incoming` (`add`) or `debt` (`spend`); once per turn `tick` adds the income, feeds the training
//! units (`crate::production`), then charges a human's spells or fills a computer's bank. A human tribe never banks:
//! what nothing takes is lost. Only `tick` changes the bank, the mana poured into spells and the training units'
//! stores.
//!
//! `advisor_eta`/`advisor_fraction` are the HUD mana bar's own basis (rev/economy.md "The mana bar
//! (HUD)"): the bar is not `bank / MAX_MANA` at all, it is `received` (last turn's income) against a pacing
//! estimate for whatever spell is currently charging, always full with nothing charging.

use crate::map::GameMap;
use crate::message::{TIP_MANA_WASTED, TIP_SLOW_CHARGE};
use crate::production::{self, Production};
use crate::spell_book::SpellBook;
use crate::time::{Countdown, Every, Tick, Ticks};
use crate::tribes::{Controller, TribeId};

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
    /// A computer tribe's mana; a human tribe's stays 0.
    pub bank: Mana,
    /// Gained this turn, not distributed yet.
    pub incoming: Mana,
    /// Lost or spent this turn (`spend`), taken by the next distribution.
    #[serde(default)]
    pub debt: Mana,
    /// The last income.
    pub received: Mana,
    /// Charged into spells since the last income.
    pub used: Mana,
    /// The HUD mana bar's own target (rev/economy.md "The mana bar (HUD)", `advisor_fraction`): recomputed by every
    /// distribution of a human's mana while a spell charges, kept otherwise; `Mana::ZERO` until the first.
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
            bank: Mana::ZERO,
            incoming: Mana::ZERO,
            debt: Mana::ZERO,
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

    /// Mana lost or spent during the turn (a computer's mana-paid cast, a shaman's death): taken by the next `tick`.
    pub fn spend(&mut self, amount: Mana) {
        self.debt += amount;
    }

    /// What a computer tribe can still pay from its bank this turn.
    pub fn affords(&self, cost: Mana) -> bool {
        cost <= self.bank.saturating_sub(self.debt)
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
        }
        self.incoming += self.reservoir.release();
        self.distribute(book, stores, by, update_every);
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

    /// The distribution (rev/economy.md "Mana distribution and cast cost"): the training units' `stores` making
    /// nothing give some back; then, with mana to give, those making something take their share of half of it
    /// (`production::charge`). A computer player banks the rest. A human's rest
    /// charges the spells (`SpellBook::charge`); with no spell charging, the stores take another share; what is left
    /// is lost. A debt comes out of the training stores (up to half of it), then of a computer's bank or of the mana a
    /// human poured into its spells, never of a charge; what neither covers is dropped.
    pub fn distribute(
        &mut self,
        book: &mut SpellBook,
        stores: &mut [&mut Production],
        by: Controller,
        update_every: Every,
    ) {
        for store in stores.iter_mut() {
            self.incoming += store.refund();
        }
        let (incoming, debt) = (
            self.incoming.saturating_sub(self.debt),
            self.debt.saturating_sub(self.incoming),
        );
        (self.incoming, self.debt, self.wasted) = (Mana::ZERO, Mana::ZERO, false);
        if by == Controller::Computer {
            let left = if incoming > Mana::ZERO {
                let half = Mana(incoming.0 / 2);
                incoming.saturating_sub(half) + production::charge(stores, half)
            } else {
                Mana::ZERO
            };
            let taken = production::take_back(stores, Mana(debt.0 / 2));
            self.bank = (self.bank.saturating_sub(debt.saturating_sub(taken)) + left).min(MAX_MANA);
            return;
        }
        if debt > Mana::ZERO {
            let taken = production::take_back(stores, Mana(debt.0 / 2));
            book.drain(debt.saturating_sub(taken));
            return;
        }
        if incoming == Mana::ZERO {
            return;
        }
        if let Some(eta) = advisor_eta(book, stores, incoming, update_every) {
            self.advisor_eta = eta;
        }
        let half = Mana(incoming.0 / 2);
        let half_left = production::charge(stores, half);
        let rest = incoming.saturating_sub(half) + half_left;
        let shared = book.charge(rest);
        self.used += shared.poured;
        if let Some(left) = shared.nowhere {
            let still_left = production::top_up(stores, left);
            self.wasted = half_left == half
                && still_left == left
                && left > Mana::ZERO
                && book.slots.iter().any(|s| s.is_recharging() && s.paused);
        }
    }

    /// The low charge rate the original warns about (message 605): the bar's target far above the last income.
    pub fn charges_too_slowly(&self) -> bool {
        self.advisor_eta > Mana::ZERO
            && self.advisor_eta.0 as u64 * 38 / 256 >= self.received.0 as u64
    }
}

/// The mana each income should bring for the spells charging to keep the original's pace (rev/economy.md "The mana
/// bar (HUD)"): the costliest charging spell's cost, times how many charge, over the income periods in its
/// `advisor_seconds`, plus the share of `incoming` each training unit takes. None (the target is kept) with nothing
/// charging.
fn advisor_eta(
    book: &SpellBook,
    stores: &[&mut Production],
    incoming: Mana,
    update_every: Every,
) -> Option<Mana> {
    let (n, best) = book.charging_candidate()?;
    let periods = Ticks::secs(best.stats.advisor_seconds).get() / update_every.period();
    if periods == 0 {
        return None;
    }
    let training = stores.iter().filter(|p| p.is_active()).count() as u32;
    let share = (incoming.0 / 2).checked_div(training).unwrap_or(0);
    let pace = best.advisor_cost() as u64 * n as u64 / periods as u64;
    Some(Mana(pace.min(u32::MAX as u64) as u32) + Mana(share))
}

/// No warning about slow charging before this turn (rev/economy.md "The mana bar (HUD)", message 605).
const SLOW_CHARGE_FROM: u32 = 1440;

impl GameMap {
    /// The two tips on the local player's mana, once a game each: mana wasted while a spell is paused, and spells
    /// charging too slowly; none in the tutorial (rev/economy.md "The mana bar (HUD)", "Mana distribution and cast
    /// cost").
    pub(crate) fn advise_on_mana(&mut self) {
        let Some(pool) = self
            .tribe_state
            .get(TribeId::Blue.as_usize())
            .map(|t| t.mana)
        else {
            return;
        };
        if self.tutorial {
            return;
        }
        if pool.wasted {
            self.messages.tip(TIP_MANA_WASTED, self.now);
        }
        if self.now.to_wire() >= SLOW_CHARGE_FROM && pool.charges_too_slowly() {
            self.messages.tip(TIP_SLOW_CHARGE, self.now);
        }
    }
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
    fn a_human_s_spells_charge_and_the_rest_is_lost() {
        let mut b = book(&[SpellKind::Blast]);
        let mut pool = ManaPool {
            bank: Mana::ZERO,
            ..ManaPool::default()
        };
        pool.add(Mana(1000));
        pool.distribute(&mut b, &mut [], Controller::Human, UPDATE_EVERY);
        assert_eq!(
            b.slot(SpellKind::Blast).unwrap().charges,
            4,
            "4 charges of 40"
        );
        assert_eq!(
            (pool.used, pool.bank, pool.incoming),
            (Mana(160), Mana::ZERO, Mana::ZERO)
        );
    }

    #[test]
    fn income_with_only_a_paused_spell_to_charge_is_wasted() {
        let mut b = book(&[SpellKind::Blast]);
        b.set_paused(SpellKind::Blast, true);
        let mut pool = ManaPool::default();
        pool.add(Mana(1000));
        pool.distribute(&mut b, &mut [], Controller::Human, UPDATE_EVERY);
        assert!(pool.wasted);
        pool.distribute(&mut b, &mut [], Controller::Human, UPDATE_EVERY);
        assert!(
            !pool.wasted,
            "cleared by the next distribution, with nothing to give"
        );
        b.set_paused(SpellKind::Blast, false);
        pool.add(Mana(1000));
        pool.distribute(&mut b, &mut [], Controller::Human, UPDATE_EVERY);
        assert!(!pool.wasted, "the spell took it");
    }

    #[test]
    fn full_spells_waste_income_silently() {
        let mut b = book(&[SpellKind::Blast]);
        b.fill();
        let mut pool = ManaPool::default();
        pool.add(Mana(1000));
        pool.distribute(&mut b, &mut [], Controller::Human, UPDATE_EVERY);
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
        pool.distribute(&mut b, &mut [&mut warrior], Controller::Human, UPDATE_EVERY);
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
            UPDATE_EVERY,
        );
        assert_eq!(
            (warrior.stored, pool.bank),
            (218, Mana::ZERO),
            "the rest is lost"
        );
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
            UPDATE_EVERY,
        );
        assert_eq!(
            (warrior.stored, pool.bank),
            (31, Mana(529)),
            "cost / 32 from half the income"
        );
    }

    #[test]
    fn a_store_making_nothing_goes_back_to_the_tribe() {
        let mut pool = ManaPool {
            bank: Mana::ZERO,
            ..ManaPool::default()
        };
        let mut done = Production {
            stored: 150,
            cost: 0,
            short: false,
        };
        pool.distribute(
            &mut SpellBook::new(),
            &mut [&mut done],
            Controller::Computer,
            UPDATE_EVERY,
        );
        assert_eq!((done.stored, pool.bank), (50, Mana(100)));
    }

    #[test]
    fn the_bank_is_capped() {
        let mut pool = ManaPool {
            bank: Mana(999_990),
            ..ManaPool::default()
        };
        pool.add(Mana(100));
        pool.distribute(
            &mut SpellBook::new(),
            &mut [],
            Controller::Computer,
            UPDATE_EVERY,
        );
        assert_eq!(pool.bank, MAX_MANA);
    }

    #[test]
    fn added_mana_waits_for_the_tick() {
        let mut b = book(&[SpellKind::Blast]);
        let mut pool = ManaPool::default();
        pool.add(Mana(41));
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
            "tick 1 is not an income turn: just the added 41"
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
                Controller::Computer,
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
            (Mana(480), Mana::ZERO),
            "4 swarm charges of 120, 80 lost"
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

    /// `pool` and `b` after a distribution of `mana` with `stores`, a human's.
    fn give(pool: &mut ManaPool, b: &mut SpellBook, stores: &mut [&mut Production], mana: u32) {
        pool.add(Mana(mana));
        pool.distribute(b, stores, Controller::Human, UPDATE_EVERY);
    }

    #[test]
    fn the_bar_s_target_is_the_costliest_charging_spell_s_pace_and_the_training_share() {
        let raw = pop3_format::Constants::parse(
            b"P3CONST_SPELL_BLAST = 10000\nP3CONST_SPELL_PLAGUE = 18000\n",
        )
        .unwrap();
        let mut b = book(&[SpellKind::Blast, SpellKind::Swarm]);
        b.apply_constants(&raw);
        let mut pool = ManaPool::default();
        give(&mut pool, &mut b, &mut [], 100);
        assert_eq!(
            pool.advisor_eta,
            Mana(266),
            "swarm: 18 000 x 2 spells over 45 s / 4 turns = 135 periods"
        );
        let mut warrior = Production {
            stored: 0,
            cost: 3500,
            short: false,
        };
        give(&mut pool, &mut b, &mut [&mut warrior], 100);
        assert_eq!(pool.advisor_eta, Mana(316), "plus its half of the income");
        b.fill();
        give(&mut pool, &mut b, &mut [], 100);
        assert_eq!(
            pool.advisor_eta,
            Mana(316),
            "kept while no spell is charging"
        );
    }

    #[test]
    fn our_placeholder_costs_still_give_the_bar_a_target() {
        let mut pool = ManaPool::default();
        give(&mut pool, &mut book(&[SpellKind::Blast]), &mut [], 100);
        assert_eq!(pool.advisor_eta, Mana(111), "as a Blast of 10 000");
    }

    #[test]
    fn a_human_s_debt_comes_from_training_then_from_poured_mana_never_a_charge() {
        let mut b = book(&[SpellKind::Swarm]);
        b.charge(Mana(200));
        let mut warrior = Production {
            stored: 30,
            cost: 3500,
            short: false,
        };
        let mut pool = ManaPool::default();
        pool.spend(Mana(100));
        pool.distribute(&mut b, &mut [&mut warrior], Controller::Human, UPDATE_EVERY);
        let swarm = b.slot(SpellKind::Swarm).unwrap();
        assert_eq!(
            (warrior.stored, swarm.charges, swarm.recharge),
            (0, 1, 10),
            "30 of the store's half, 70 of the 80 poured"
        );
        assert_eq!(pool.debt, Mana::ZERO);
        pool.spend(Mana(5000));
        pool.distribute(&mut b, &mut [], Controller::Human, UPDATE_EVERY);
        let swarm = b.slot(SpellKind::Swarm).unwrap();
        assert_eq!((swarm.charges, swarm.recharge), (1, 0), "the rest dropped");
    }

    #[test]
    fn a_computer_pays_from_its_bank_and_charges_no_spell() {
        let mut b = book(&[SpellKind::Blast]);
        let mut pool = ManaPool::default();
        pool.add(Mana(1000));
        assert!(!pool.affords(Mana(1000)), "not banked yet");
        pool.distribute(&mut b, &mut [], Controller::Computer, UPDATE_EVERY);
        assert_eq!(
            (pool.bank, b.slot(SpellKind::Blast).unwrap().charges),
            (Mana(1000), 0)
        );
        pool.spend(Mana(400));
        assert!(pool.affords(Mana(600)) && !pool.affords(Mana(601)));
        pool.distribute(&mut b, &mut [], Controller::Computer, UPDATE_EVERY);
        assert_eq!(pool.bank, Mana(600));
        // Its buildings that are training give back up to half first, each capped at its store.
        let making = |stored| Production {
            stored,
            cost: 3500,
            short: false,
        };
        let (mut warrior, mut spy) = (making(30), making(500));
        pool.spend(Mana(400));
        pool.distribute(
            &mut b,
            &mut [&mut warrior, &mut spy],
            Controller::Computer,
            UPDATE_EVERY,
        );
        assert_eq!((warrior.stored, spy.stored), (0, 400), "100 asked of each");
        assert_eq!(pool.bank, Mana(600 - 270));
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
                Controller::Computer,
            );
        }
        assert_eq!(
            pool.bank,
            Mana(10),
            "240 / 24 banked on the last turn of the wait"
        );
    }
}
