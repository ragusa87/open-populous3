//! The match's result: win, lose, or a draw (docs/architecture.md), and why. A generic, "hookable into scripts"
//! entry point (`GameMap::declare_outcome`) rather than one hardcoded to elimination — the automatic check below is
//! just its first caller; Armageddon (`armageddon.rs`) is its second, and the level scripts' `TRIGGER_LEVEL_WON`/
//! `TRIGGER_LEVEL_LOST` (`ai_script.rs`) the third.

use crate::map::GameMap;
use crate::status::{SHIELD_STEPS, Timed};
use crate::time::{Every, Tick};
use crate::tribes::{Owner, TribeId};
use crate::unit::Action;

/// The tribe-out check's rhythm, from turn 32 on (rev/turn.md "Tribe-out check: every 16 turns").
pub const TRIBE_OUT_EVERY: Every = Every::new(16);

/// Whether the tribe-out check runs on turn `now`: every 16 turns, after turn 16.
pub fn tribe_out_check_at(now: Tick) -> bool {
    TRIBE_OUT_EVERY.fires(now, 0) && now.to_wire() > 16
}

/// Wear a gone-out tribe's buildings take each turn, each: this and a random part of `OUT_DECAY_ROLL` (rev/turn.md
/// "Tribe-out check: every 16 turns" [exe]), so 100 wood every 23 turns or so.
pub const OUT_DECAY: u16 = 24;
pub const OUT_DECAY_ROLL: u32 = 128;
/// They start close to their limit, `OUT_DECAY_HEAD` x 0..=15 (by id) short of it: the first 100 wood goes within 3
/// turns or so [exe].
const OUT_DECAY_HEAD: u16 = 16;

/// The life a gone-out tribe's Angels of Death are left with (the cleanup [exe]).
pub const OUT_ANGEL_LIFE: u16 = 2;

/// Why the match ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Reason {
    /// Every other side had no living person left at a tribe-out check.
    Eliminated,
    /// Armageddon's match settled it (`armageddon.rs`).
    Armageddon,
    /// A level script declared it (`TRIGGER_LEVEL_WON`/`TRIGGER_LEVEL_LOST`, `ai_script.rs`).
    Scripted,
}

/// The match's one and only result: the tribe left standing (`None`: a draw), why, and when.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Outcome {
    pub winner: Option<TribeId>,
    pub reason: Reason,
    pub at: Tick,
}

impl GameMap {
    /// Declares the match's result, once. `false` (no-op) if one was already declared — nothing can un-declare or
    /// relabel a result afterwards (the "hookable into scripts" entry point). Every unit still acting stands down to
    /// Idle right away (a death already in train — `Dying`, `Dead`, `Spirit` — finishes on its own; the shaman still
    /// doesn't get a last-stand reincarnation out of it, `GameMap::tick`'s own freeze below).
    pub fn declare_outcome(&mut self, winner: Option<TribeId>, reason: Reason) -> bool {
        if self.outcome.is_some() {
            return false;
        }
        self.outcome = Some(Outcome {
            winner,
            reason,
            at: self.now,
        });
        for u in self.units.iter_mut() {
            if !matches!(
                u.action,
                Action::Dying { .. } | Action::Dead { .. } | Action::Spirit { .. }
            ) {
                u.action = Action::Idle;
            }
        }
        true
    }

    /// No living person for `tribe`, right now (`Unit::is_person`: people inside buildings and vehicles count;
    /// wildmen, Angels of Death, ghosts and spirits do not; rev/turn.md "Tribe-out check: every 16 turns"), by
    /// current owner: a unit hypnotized away from an enemy counts for us, one hypnotized away from us doesn't.
    pub(crate) fn tribe_wiped_out(&self, tribe: TribeId) -> bool {
        !self.units.iter().any(|u| u.owner == tribe && u.is_person())
    }

    /// The tribe-out check, on its turns only (`tribe_out_check_at`): a lone human player without people has lost,
    /// whoever is left; else the tribes left win once all allied (rev/turn.md "Tribe-out check: every 16 turns"). A no-op once `outcome` is set, and on
    /// single-tribe maps (every sandbox/editor map), where "elimination" isn't a meaningful event.
    pub(crate) fn check_elimination(&mut self) {
        if self.outcome.is_some() || self.tribes.count() < 2 || !tribe_out_check_at(self.now) {
            return;
        }
        let going: Vec<TribeId> = self
            .tribes
            .all()
            .filter(|&t| self.tribe_state[t.as_usize()].out.is_none() && self.tribe_wiped_out(t))
            .collect();
        for t in going {
            self.tribe_goes_out(t);
        }
        let left: Vec<TribeId> = self
            .tribes
            .all()
            .filter(|&t| !self.tribe_wiped_out(t))
            .collect();
        if let Some(human) = self.tribes.only_human().filter(|h| !left.contains(h)) {
            let winner = left
                .into_iter()
                .chain(self.tribes.all().filter(|&t| t != human))
                .next();
            self.declare_outcome(winner, Reason::Eliminated);
        } else if self.tribes.win_together(&left) {
            self.declare_outcome(left.first().copied(), Reason::Eliminated);
        }
    }

    /// The cleanup of a tribe going out (rev/turn.md "Tribe-out check: every 16 turns" [exe]): its site's pillars
    /// sink (unless already off), its buildings go on the fast decay clock (`decay_gone_tribes`), its Angels of
    /// Death are left with `OUT_ANGEL_LIFE`. Its shaman's spirit never comes back already (`GameMap::tick`: no
    /// rebirth to a tribe without people).
    pub(crate) fn tribe_goes_out(&mut self, tribe: TribeId) {
        let now = self.now;
        self.tribe_state[tribe.as_usize()].out = Some(now);
        if let Some(s) = self
            .sites
            .iter_mut()
            .find(|s| s.owner == tribe && s.enabled)
        {
            s.enabled = false;
            s.sunk = Some(now);
        }
        for b in self.buildings.iter_mut().filter(|b| b.owner == tribe) {
            if let Some(limit) = crate::wreck::wear_limit(b.kind) {
                b.wear = limit - OUT_DECAY_HEAD * (b.id.raw() % 16) as u16;
            }
        }
        for u in self.units.iter_mut().filter(|u| {
            u.owner == tribe && u.kind == crate::unit::UnitKind::AngelOfDeath && u.is_alive()
        }) {
            let excess = u.health.current().saturating_sub(OUT_ANGEL_LIFE);
            u.take_damage(excess);
        }
    }

    /// Every gone-out tribe's buildings wear down on the fast clock (`OUT_DECAY`).
    pub(crate) fn decay_gone_tribes(&mut self) {
        let gone: Vec<crate::building::BuildingId> = self
            .buildings
            .iter()
            .filter(|b| {
                b.owner
                    .tribe()
                    .is_some_and(|t| self.tribe_state[t.as_usize()].out.is_some())
                    && crate::wreck::wear_limit(b.kind).is_some()
            })
            .map(|b| b.id)
            .collect();
        for b in gone {
            let wear = OUT_DECAY + (self.rng.next_u32() % OUT_DECAY_ROLL) as u16;
            self.wear(b, wear);
        }
    }

    /// Whether `tribe` is on the winning side once the match has ended: the winner itself, or a tribe allied with it
    /// both ways that is not out (rev/multiplayer.md "During the match" [exe]). `false` before `outcome` is set and after a draw (`winner: None`) — a draw is a win
    /// for nobody. The one place a client-side "victory lap" effect (the happy jump, the celebrating pose) should
    /// read to decide who gets to celebrate.
    pub fn on_winning_side(&self, tribe: impl Into<Owner>) -> bool {
        self.outcome.and_then(|o| o.winner).is_some_and(|winner| {
            let tribe = tribe.into();
            tribe == winner
                || self.tribes.allied_both_ways(tribe, winner)
                    && tribe.tribe().is_some_and(|t| !self.tribe_wiped_out(t))
        })
    }

    /// Once the match has ended, nothing can hurt the winning side's units any more: every one of theirs still alive
    /// gets its Magical Shield kept topped up, every tick, for as long as the game keeps running past that point —
    /// a no-op before `outcome` is set, and on a draw, nobody is shielded. "Permanent" by being continuously
    /// refreshed, the same trick a real Armageddon shield will need (`docs/plans/spells.md` "Armageddon"), not a
    /// new status kind.
    pub(crate) fn shield_everyone_once_ended(&mut self) {
        let Some(winner) = self.outcome.and_then(|o| o.winner) else {
            return;
        };
        let tribes = &self.tribes;
        for u in self
            .units
            .iter_mut()
            .filter(|u| u.is_alive() && tribes.allied_both_ways(u.owner, winner))
        {
            u.statuses.shield = Timed::steps(SHIELD_STEPS);
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::map::GameMap;
    use crate::tribes::{TribeId, Tribes};
    use crate::unit::{Action, UnitKind};

    /// `GameMap::generate` already gives two real tribes (0 and 1), each with a living shaman and `tribes` set
    /// from their sites.
    fn two_tribes() -> GameMap {
        GameMap::generate(1)
    }

    /// Ticks up to and through the next tribe-out check.
    fn to_next_check(map: &mut GameMap) {
        map.tick();
        while !super::tribe_out_check_at(map.now) {
            map.tick();
        }
    }

    #[test]
    fn the_check_runs_every_16_turns_after_turn_16() {
        let at = |n| super::tribe_out_check_at(crate::time::Tick::from_wire(n));
        assert!(!at(0) && !at(16) && !at(31));
        assert!(at(32) && at(48) && at(64));
    }

    #[test]
    fn a_tribe_wiped_out_between_checks_ends_the_match_only_at_the_next() {
        let mut map = two_tribes();
        while map.now.to_wire() < 33 {
            map.tick();
        }
        let shaman = map.shaman_of(TribeId::Red).unwrap().id;
        map.unit_mut(shaman).unwrap().take_damage(u16::MAX);
        map.tick();
        assert!(map.outcome.is_none(), "turn 34: no check");
        to_next_check(&mut map);
        assert_eq!(map.now.to_wire(), 48);
        assert_eq!(map.outcome.unwrap().winner, Some(TribeId::Blue));
    }

    #[test]
    fn a_tribe_going_out_sinks_its_pillars_decays_its_buildings_and_weakens_its_angels() {
        let mut map = two_tribes();
        let at = map.shaman_of(TribeId::Red).map(|s| (s.x, s.z)).unwrap();
        let angel = map.spawn(TribeId::Red, UnitKind::AngelOfDeath, at).id;
        map.buildings.push(crate::building::Building::new(
            crate::building::BuildingKind::Hut { size: 1 },
            TribeId::Red,
            at.0.wrapping_add(4096),
            at.1,
            0,
        ));
        let hut = map.buildings.last().unwrap().id;
        let shaman = map.shaman_of(TribeId::Red).unwrap().id;
        map.unit_mut(shaman).unwrap().take_damage(u16::MAX);
        to_next_check(&mut map);
        let out = map.now;
        assert_eq!(map.tribe_state[TribeId::Red as usize].out, Some(out));
        assert!(map.tribe_state[TribeId::Blue as usize].out.is_none());
        let site = map.sites.iter().find(|s| s.owner == TribeId::Red).unwrap();
        assert_eq!((site.enabled, site.sunk), (false, Some(out)));
        assert_eq!(
            map.unit(angel).map(|u| u.health.current()),
            Some(super::OUT_ANGEL_LIFE)
        );
        let wear = map.building(hut).map_or(0, |b| b.wear);
        assert!(wear > 1700, "nearly worn out from the start: {wear}");
    }

    #[test]
    fn housed_people_count_wildmen_and_ghosts_do_not() {
        let mut map = two_tribes();
        let shaman = map.shaman_of(TribeId::Red).unwrap().id;
        map.unit_mut(shaman).unwrap().take_damage(u16::MAX);
        let ghost = map.spawn(TribeId::Red, UnitKind::Brave, (9_000, 9_000)).id;
        map.unit_mut(ghost).unwrap().statuses.ghost = true;
        map.spawn(
            crate::tribes::Owner::Wild,
            UnitKind::Wildman,
            (9_500, 9_000),
        );
        assert!(map.tribe_wiped_out(TribeId::Red), "a ghost is no person");
        let housed = map.spawn(TribeId::Red, UnitKind::Brave, (9_000, 9_500)).id;
        map.unit_mut(housed).unwrap().inside = Some(crate::unit::Inside {
            building: crate::building::BuildingId::from_raw(1),
            door: (0, 0),
        });
        assert!(
            !map.tribe_wiped_out(TribeId::Red),
            "inside a building still counts"
        );
    }

    #[test]
    fn tribe_wiped_out_is_true_the_instant_its_only_unit_starts_dying() {
        let mut map = two_tribes();
        let shaman = map.shaman_of(TribeId::Blue).unwrap().id;
        map.unit_mut(shaman).unwrap().take_damage(u16::MAX);
        assert!(map.tribe_wiped_out(TribeId::Blue));
        assert!(!map.tribe_wiped_out(TribeId::Red));
    }

    #[test]
    fn declare_outcome_is_a_one_shot_latch() {
        let mut map = two_tribes();
        assert!(map.declare_outcome(Some(TribeId::Blue), super::Reason::Eliminated));
        assert!(!map.declare_outcome(Some(TribeId::Red), super::Reason::Armageddon));
        assert_eq!(map.outcome.unwrap().winner, Some(TribeId::Blue));
    }

    #[test]
    fn check_elimination_never_fires_on_a_single_tribe_map() {
        let mut map = GameMap::sandbox_units();
        map.run(crate::time::Ticks::new(5));
        assert!(map.outcome.is_none());
    }

    #[test]
    fn a_three_tribe_map_waits_for_every_other_tribe_before_declaring() {
        let mut map = two_tribes();
        let dry = map.shaman_of(TribeId::Red).map(|s| (s.x, s.z)).unwrap();
        map.spawn(TribeId::Yellow, UnitKind::Brave, dry);
        map.tribes = Tribes::from_owners([TribeId::Blue, TribeId::Red, TribeId::Yellow]);
        map.unit_mut(map.shaman_of(TribeId::Red).unwrap().id)
            .unwrap()
            .take_damage(u16::MAX);
        to_next_check(&mut map);
        assert!(map.outcome.is_none(), "tribe 2 still alive");
        let brave2 = map
            .units
            .iter()
            .find(|u| u.owner == TribeId::Yellow)
            .unwrap()
            .id;
        map.unit_mut(brave2).unwrap().take_damage(u16::MAX);
        to_next_check(&mut map);
        assert_eq!(map.outcome.unwrap().winner, Some(TribeId::Blue));
    }

    #[test]
    fn the_only_human_out_loses_though_the_computers_left_are_enemies() {
        for red_too in [false, true] {
            let mut map = two_tribes();
            let at = map.shaman_of(TribeId::Red).map(|s| (s.x, s.z)).unwrap();
            map.spawn(TribeId::Yellow, UnitKind::Brave, at);
            map.tribes = Tribes::from_owners([TribeId::Blue, TribeId::Red, TribeId::Yellow])
                .with_ai_scripts([0, 1, 1, 0]);
            for u in map.units.iter_mut() {
                if u.owner == TribeId::Blue || red_too && u.owner == TribeId::Red {
                    u.take_damage(u16::MAX);
                }
            }
            to_next_check(&mut map);
            let winner = if red_too {
                TribeId::Yellow
            } else {
                TribeId::Red
            };
            assert_eq!(map.outcome.unwrap().winner, Some(winner));
            assert!(!map.on_winning_side(TribeId::Blue));
        }
    }

    #[test]
    fn a_simultaneous_double_wipe_declares_a_draw() {
        let mut map = two_tribes();
        for owner in [TribeId::Blue, TribeId::Red] {
            let id = map.shaman_of(owner).unwrap().id;
            map.unit_mut(id).unwrap().take_damage(u16::MAX);
        }
        to_next_check(&mut map);
        assert_eq!(map.outcome.unwrap().winner, None);
    }

    #[test]
    fn further_ticks_never_change_an_already_declared_outcome() {
        let mut map = two_tribes();
        map.declare_outcome(Some(TribeId::Blue), super::Reason::Eliminated);
        map.run(crate::time::Ticks::new(5));
        assert_eq!(map.outcome.unwrap().winner, Some(TribeId::Blue));
    }

    #[test]
    fn nobody_is_shielded_before_the_match_ends() {
        let map = two_tribes();
        assert!(map.units.iter().all(|u| !u.statuses.shield.is_on()));
    }

    #[test]
    fn the_winning_sides_living_units_are_shielded_once_the_match_ends_and_stay_shielded() {
        let mut map = two_tribes();
        map.declare_outcome(Some(TribeId::Blue), super::Reason::Eliminated);
        map.run(crate::time::Ticks::new(1));
        assert!(
            map.units
                .iter()
                .filter(|u| u.owner == TribeId::Blue && u.is_alive())
                .all(|u| u.statuses.shield.is_on())
        );
        assert!(
            map.units
                .iter()
                .filter(|u| u.owner == TribeId::Red && u.is_alive())
                .all(|u| !u.statuses.shield.is_on()),
            "the losing side gets no victory shield"
        );
        map.run(crate::time::Ticks::secs(130)); // longer than SHIELD_STEPS' own duration
        assert!(
            map.units
                .iter()
                .filter(|u| u.owner == TribeId::Blue && u.is_alive())
                .all(|u| u.statuses.shield.is_on()),
            "continuously refreshed, not a one-shot"
        );
    }

    #[test]
    fn nobody_is_shielded_on_a_draw() {
        let mut map = two_tribes();
        map.declare_outcome(None, super::Reason::Eliminated);
        map.run(crate::time::Ticks::new(1));
        assert!(
            map.units.iter().all(|u| !u.statuses.shield.is_on()),
            "a draw is a win for nobody"
        );
    }

    #[test]
    fn an_allys_units_are_shielded_too() {
        let mut map = two_tribes();
        map.tribes =
            Tribes::from_owners([TribeId::Blue, TribeId::Red]).with_allies([0b11, 0b11, 0, 0]);
        map.declare_outcome(Some(TribeId::Blue), super::Reason::Eliminated);
        map.run(crate::time::Ticks::new(1));
        assert!(
            map.units
                .iter()
                .filter(|u| u.is_alive())
                .all(|u| u.statuses.shield.is_on()),
            "tribe 1 is allied with the winner"
        );
    }

    #[test]
    fn declaring_the_outcome_stands_every_acting_unit_down_to_idle() {
        let mut map = two_tribes();
        let brave = map
            .spawn(TribeId::Blue, UnitKind::Brave, (10_000, 10_000))
            .id;
        map.unit_mut(brave).unwrap().action = Action::Walking {
            to: (20_000, 20_000),
        };
        map.declare_outcome(Some(TribeId::Blue), super::Reason::Eliminated);
        assert_eq!(map.unit(brave).unwrap().action, Action::Idle);
    }

    #[test]
    fn a_lone_shaman_never_reincarnates_once_the_match_has_ended() {
        let mut map = two_tribes();
        let shaman = map.shaman_of(TribeId::Red).unwrap().id;
        map.unit_mut(shaman).unwrap().take_damage(u16::MAX);
        to_next_check(&mut map);
        assert_eq!(
            map.outcome.unwrap().winner,
            Some(TribeId::Blue),
            "tribe 1 had no other unit left"
        );
        map.run(crate::time::Ticks::secs(10)); // well past her dying + respawn countdowns
        assert!(
            matches!(map.unit(shaman).unwrap().action, Action::Dead { .. }),
            "no last-stand comeback once the match is over"
        );
    }

    #[test]
    fn every_command_is_rejected_once_the_match_has_ended_even_without_an_active_armageddon() {
        let mut map = two_tribes();
        let before = map.units.clone();
        map.declare_outcome(Some(TribeId::Blue), super::Reason::Eliminated);
        map.apply(&crate::command::Command::Order {
            player: TribeId::Blue,
            order: crate::unit::Order::Stop,
        });
        assert_eq!(map.units, before);
    }
}
