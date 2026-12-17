//! A level's trigger things (level-format.md "General (6), model 6, trigger") as a script fires them:
//! `TRIGGER_THING marker` (ai-scripts.md "Level events") gives the targets of the trigger on that marker's cell,
//! as a totem gives them when prayed at (`totem::gift`), the things it creates included.
//!
//! Some also fire on their own (`GameMap::tend_triggers`, rev/worship.md "Level triggers: walk-in, timed,
//! tribe gone, firing and re-arming"), per `Watch`: a walk-in (types 0/3/5 with `PrayTime` 0, not on a totem, which
//! fires it itself as `Totem::walk_in`, or a vault), a timed one (type 1) or a "tribe gone" one (type 2). One with `RandomValue` N fires with a 1/N chance when
//! ready; after firing it waits `REARM_TURNS` with its counters cleared; `NumOccurences` below 0 disables it for good
//! after one firing; `StartInactive` keeps it from ever firing, a script's `TRIGGER_THING` included.

use crate::building::Reward;
use crate::map::GameMap;
use crate::terrain::DirtyRect;
use crate::time::{Countdown, Every, Ticks};
use crate::tribes::{Owner, TribeId};
use pop3_format::{Level, ThingData, WORLD_UNITS_PER_CELL};

/// A walk-in's square is checked every 4 turns (types 0/3/5's own update).
pub const PRESENCE_EVERY: Every = Every::new(4);
/// A tribe's defeat timer runs every 16 turns: 1 when it is found with no people, then +16 a run.
pub const DEFEAT_EVERY: Every = Every::new(16);
/// A "tribe gone" trigger fires once the defeat timer is past 96 (about 8 s after the tribe is found gone).
pub const DEFEAT_DELAY: u16 = 96;
/// After firing: disabled, enabled again 1 turn later, its counters cleared the turn after (a timed trigger fires
/// every `TriggerCount + 2` turns).
pub const REARM_TURNS: Ticks = Ticks::new(2);

/// What makes a trigger fire on its own, besides a script's `TRIGGER_THING`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Watch {
    /// Only fired by a script (a prayer trigger with no totem, a library, or one a totem or a vault handles).
    Script,
    /// Anyone (only shamans for types 3/5), not a ghost, in the `(2 radius + 1)²` cells square around it.
    Presence { radius: u8, shamans: bool },
    /// After `turns` turns.
    Timed { turns: u16 },
    /// Once `tribe` is gone: not in play, or its defeat timer past `DEFEAT_DELAY`.
    TribeGone { tribe: Option<TribeId> },
}

/// A self-firing trigger's own counters.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct WatchState {
    /// Turns counted (timed) or the defeat timer (tribe gone).
    pub counter: u16,
    /// Re-arming after a firing: nothing counts or fires until it ends.
    pub rearm: Option<Countdown>,
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct LevelTrigger {
    /// The cell it stands on.
    pub cell: (u16, u16),
    /// The trigger thing's owner: who its gifts go to.
    pub owner: Owner,
    /// Its targets, in slot order.
    pub gifts: Vec<Reward>,
    /// How many times it can fire (`NumOccurences`; 0: no limit, as `Totem::occurrences`), and how many it did.
    pub occurrences: u8,
    pub fired: u8,
    pub watch: Watch,
    /// `RandomValue`: when not 0, a ready trigger fires with chance 1 in this.
    pub chance: u8,
    /// False once `StartInactive`, or after its one firing with `NumOccurences` below 0: it never fires again.
    pub enabled: bool,
    pub state: WatchState,
}

impl LevelTrigger {
    /// Fired only by a script, `occurrences` times at most.
    pub fn scripted(cell: (u16, u16), owner: Owner, gifts: Vec<Reward>, occurrences: u8) -> Self {
        LevelTrigger {
            cell,
            owner,
            gifts,
            occurrences,
            fired: 0,
            watch: Watch::Script,
            chance: 0,
            enabled: true,
            state: WatchState::default(),
        }
    }

    pub fn is_exhausted(&self) -> bool {
        !self.enabled || (self.occurrences > 0 && self.fired >= self.occurrences)
    }
}

/// What makes `trigger` fire on its own; `on_object`: a totem or a vault stands on its cell and handles it.
pub fn watch_of(trigger: &pop3_format::level::Trigger, on_object: bool) -> Watch {
    match trigger.trigger_type {
        0 | 3 | 5 if trigger.pray_time == 0 && !on_object => Watch::Presence {
            radius: trigger.cell_radius,
            shamans: trigger.trigger_type != 0,
        },
        1 => Watch::Timed {
            turns: trigger.count,
        },
        2 => Watch::TribeGone {
            tribe: u8::try_from(trigger.count).ok().and_then(TribeId::from_u8),
        },
        _ => Watch::Script,
    }
}

/// Every trigger thing of `level`, in slot order.
/// A trigger that is another one's target is not on the map until that one fires: it never fires on its own.
pub fn triggers_from_level(level: &Level) -> Vec<LevelTrigger> {
    let targeted = crate::totem::targeted(level);
    let cell = |t: &pop3_format::Thing| {
        (
            (t.x as u32 / WORLD_UNITS_PER_CELL) as u16,
            (t.z as u32 / WORLD_UNITS_PER_CELL) as u16,
        )
    };
    let objects: Vec<(u16, u16)> = level
        .things
        .iter()
        .filter(|t| {
            (t.kind == pop3_format::level::KIND_SCENERY && t.model == crate::totem::SCENERY_TOTEM)
                || t.kind == pop3_format::level::KIND_BUILDING
        })
        .map(cell)
        .collect();
    level
        .things
        .iter()
        .filter_map(|t| match t.data() {
            ThingData::Trigger(trigger) => Some(LevelTrigger {
                cell: cell(t),
                owner: Owner::from_u8(t.owner),
                gifts: trigger
                    .targets
                    .iter()
                    .filter_map(|&slot| level.slot(slot))
                    .map(|target| crate::totem::gift(target, trigger.create_player_owned != 0))
                    .collect(),
                occurrences: if trigger.occurrences < 0 {
                    1
                } else {
                    trigger.occurrences as u8
                },
                fired: 0,
                watch: if targeted.contains(&t.slot) {
                    Watch::Script
                } else {
                    watch_of(&trigger, objects.contains(&cell(t)))
                },
                chance: trigger.random_value,
                enabled: trigger.start_inactive == 0,
                state: WatchState::default(),
            }),
            _ => None,
        })
        .collect()
}

/// The tribe driving a trigger from each tribe's count: the most, the lowest tribe on a tie, none when nobody
/// counts (rev/worship.md "The gauge").
pub fn driver(counts: &[u32]) -> Option<TribeId> {
    let (best, &n) = counts
        .iter()
        .enumerate()
        .max_by_key(|&(i, n)| (*n, std::cmp::Reverse(i)))?;
    (n > 0).then(|| TribeId::from_u8(best as u8)).flatten()
}

/// Whether a ready trigger fires: always without a `chance`, else when `roll` falls on 1 in `chance`.
pub fn fires(chance: u8, roll: u32) -> bool {
    chance == 0 || roll.is_multiple_of(chance as u32)
}

impl GameMap {
    /// `TRIGGER_THING`: the first trigger on `cell` not exhausted gives its gifts, to its owner (`by` for a wild
    /// one [ours]). The ground they reshaped.
    pub(crate) fn fire_trigger_at(&mut self, cell: (u8, u8), by: TribeId) -> Vec<DirtyRect> {
        let cell = (cell.0 as u16, cell.1 as u16);
        let Some(t) = self
            .triggers
            .iter_mut()
            .find(|t| t.cell == cell && !t.is_exhausted())
        else {
            return Vec::new();
        };
        t.fired = t.fired.saturating_add(1);
        let (owner, gifts) = (t.owner.tribe().unwrap_or(by), t.gifts.clone());
        gifts
            .into_iter()
            .filter_map(|g| self.give(owner, g))
            .collect()
    }

    /// Every self-firing trigger's turn (`Watch`); the ground their gifts reshaped.
    pub(crate) fn tend_triggers(&mut self) -> Vec<DirtyRect> {
        let mut dirty = Vec::new();
        for i in 0..self.triggers.len() {
            let t = &self.triggers[i];
            if t.watch == Watch::Script || t.is_exhausted() {
                continue;
            }
            if let Some(mut rearm) = t.state.rearm {
                let done = rearm.tick();
                self.triggers[i].state = if done {
                    WatchState::default()
                } else {
                    WatchState {
                        rearm: Some(rearm),
                        ..t.state
                    }
                };
                continue;
            }
            let Some(driver) = self.trigger_ready(i) else {
                continue;
            };
            if !fires(self.triggers[i].chance, self.rng.next_u32()) {
                continue;
            }
            dirty.extend(self.fire_trigger(i, driver));
        }
        dirty
    }

    /// The tribe that sets trigger `i` off this turn, if it is ready: the tribe with the most people in a walk-in's
    /// square (the lowest on a tie), the trigger's owner for the others. Counts its turns and defeat timer.
    fn trigger_ready(&mut self, i: usize) -> Option<TribeId> {
        let (now, t) = (self.now, &self.triggers[i]);
        let owner = t.owner.tribe().unwrap_or(TribeId::Blue);
        match t.watch {
            Watch::Script => None,
            Watch::Presence { radius, shamans } => {
                if !PRESENCE_EVERY.fires(now, 0) {
                    return None;
                }
                let (r, size, c) = (
                    radius as i32,
                    self.terrain.size() as i32,
                    (t.cell.0 as i32, t.cell.1 as i32),
                );
                let near =
                    |a: i32, b: i32| (a - b).rem_euclid(size).min((b - a).rem_euclid(size)) <= r;
                let mut counts = [0u32; crate::totem::TRIBES];
                for u in self.units.iter().filter(|u| {
                    u.is_alive()
                        && !u.statuses.ghost
                        && (!shamans || u.kind == crate::unit::UnitKind::Shaman)
                        && near(u.cell().0, c.0)
                        && near(u.cell().1, c.1)
                }) {
                    if let Some(t) = u.owner.tribe().filter(|t| t.as_usize() < counts.len()) {
                        counts[t.as_usize()] += 1;
                    }
                }
                driver(&counts)
            }
            Watch::Timed { turns } => {
                let counter = t.state.counter.saturating_add(1);
                self.triggers[i].state.counter = counter;
                (counter >= turns).then_some(owner)
            }
            Watch::TribeGone { tribe } => {
                let Some(tribe) = tribe.filter(|&tribe| self.tribes.all().any(|t| t == tribe))
                else {
                    return Some(owner);
                };
                if DEFEAT_EVERY.fires(now, 0) {
                    let gone = !self.units.iter().any(|u| u.owner == tribe && u.is_alive());
                    let timer = &mut self.triggers[i].state.counter;
                    *timer = match (gone, *timer) {
                        (false, _) => 0,
                        (true, 0) => 1,
                        (true, n) => n.saturating_add(DEFEAT_EVERY.period() as u16),
                    };
                }
                (self.triggers[i].state.counter > DEFEAT_DELAY).then_some(owner)
            }
        }
    }

    /// Trigger `i` fires, set off by `driver` (who takes the player-owned gifts): its gifts given, then it re-arms,
    /// or is spent.
    fn fire_trigger(&mut self, i: usize, driver: TribeId) -> Vec<DirtyRect> {
        let t = &mut self.triggers[i];
        t.fired = t.fired.saturating_add(1);
        t.state = WatchState {
            counter: 0,
            rearm: Some(Countdown::new(REARM_TURNS)),
        };
        let gifts = t.gifts.clone();
        gifts
            .into_iter()
            .filter_map(|g| self.give(driver, g))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::totem::SCENERY_TOTEM;
    use pop3_format::level::{DAT_SIZE, KIND_GENERAL, KIND_PERSON, KIND_SCENERY};

    fn level_with(things: &[[u8; 55]]) -> Level {
        let mut d = vec![0u8; DAT_SIZE];
        for (i, t) in things.iter().enumerate() {
            d[81_987 + i * 55..][..55].copy_from_slice(t);
        }
        Level::parse(&d).unwrap()
    }

    fn thing(model: u8, kind: u8, owner: u8, (cx, cz): (u16, u16)) -> [u8; 55] {
        let mut t = [0u8; 55];
        let (x, z) = (
            (cx * 512 + 256).to_le_bytes(),
            (cz * 512 + 256).to_le_bytes(),
        );
        t[..7].copy_from_slice(&[model, kind, owner, x[0], x[1], z[0], z[1]]);
        t
    }

    /// A prayer trigger (type 0, `PrayTime` 1) firing `occurrences` times at most, with these 1-based target slots.
    fn trigger(cell: (u16, u16), occurrences: u8, targets: &[u16]) -> [u8; 55] {
        let mut t = thing(6, KIND_GENERAL, 0, cell);
        t[7..12].copy_from_slice(&[0, 1, 0, occurrences, 1]);
        for (i, s) in targets.iter().enumerate() {
            t[13 + 2 * i..][..2].copy_from_slice(&s.to_le_bytes());
        }
        t[33..35].copy_from_slice(&1i16.to_le_bytes());
        t
    }

    /// A trigger of `kind` with `radius`, `count` (`TriggerCount`), `PrayTime` 0, unlimited, targeting slot 2.
    fn watching(kind: u8, cell: (u16, u16), radius: u8, count: u16, occurrences: i8) -> [u8; 55] {
        let mut t = thing(6, KIND_GENERAL, 0, cell);
        t[7..10].copy_from_slice(&[kind, radius, 0]);
        t[10] = occurrences as u8;
        t[11..13].copy_from_slice(&count.to_le_bytes());
        t[13..15].copy_from_slice(&2u16.to_le_bytes());
        t
    }

    fn warriors(m: &GameMap) -> usize {
        m.units
            .iter()
            .filter(|u| u.kind == crate::unit::UnitKind::Warrior)
            .count()
    }

    fn map_of(things: &[[u8; 55]]) -> GameMap {
        let mut level = level_with(things);
        level.heights.iter_mut().for_each(|h| *h = 300);
        GameMap::from_level(&level, "test", None, crate::balance::Balance::ours())
    }

    #[test]
    fn a_walk_in_fires_once_someone_stands_in_its_square_and_re_arms() {
        let mut map = map_of(&[
            watching(0, (20, 20), 2, 0, 0),
            thing(3, KIND_PERSON, 1, (60, 60)),
        ]);
        assert!(matches!(
            map.triggers[0].watch,
            Watch::Presence {
                radius: 2,
                shamans: false
            }
        ));
        map.run(Ticks::new(8));
        assert_eq!(warriors(&map), 0, "nobody there");
        let brave = map
            .spawn(
                TribeId::Yellow,
                crate::unit::UnitKind::Brave,
                (22 * 512 + 100, 18 * 512 + 100),
            )
            .id;
        map.run(Ticks::new(4));
        assert_eq!(warriors(&map), 1);
        assert_eq!(
            map.units
                .iter()
                .find(|u| u.kind == crate::unit::UnitKind::Warrior)
                .unwrap()
                .owner,
            Owner::Tribe(TribeId::Red),
            "not player-owned: its own tribe, not the walker's"
        );
        map.unit_mut(brave).unwrap().x = 30 * 512;
        map.run(Ticks::new(16));
        assert_eq!(warriors(&map), 1, "left the square");
    }

    #[test]
    fn a_timed_trigger_repeats_every_count_plus_two_turns() {
        let mut map = map_of(&[
            watching(1, (20, 20), 0, 10, 0),
            thing(3, KIND_PERSON, 1, (60, 60)),
        ]);
        map.run(Ticks::new(9));
        assert_eq!(warriors(&map), 0);
        map.run(Ticks::new(1));
        assert_eq!(warriors(&map), 1, "turn 10");
        map.run(Ticks::new(11));
        assert_eq!(warriors(&map), 1);
        map.run(Ticks::new(1));
        assert_eq!(warriors(&map), 2, "turn 22");
    }

    #[test]
    fn a_tribe_gone_trigger_fires_about_96_turns_after_and_at_once_for_a_tribe_not_in_play() {
        let mut map = map_of(&[
            watching(2, (20, 20), 0, 1, 1),
            thing(3, KIND_PERSON, 1, (60, 60)),
        ]);
        map.tribes =
            crate::tribes::Tribes::from_owners([TribeId::Blue, TribeId::Red, TribeId::Yellow]);
        map.spawn(
            TribeId::Blue,
            crate::unit::UnitKind::Brave,
            (80 * 512, 80 * 512),
        );
        map.spawn(
            TribeId::Yellow,
            crate::unit::UnitKind::Brave,
            (90 * 512, 90 * 512),
        );
        let red = map
            .spawn(
                TribeId::Red,
                crate::unit::UnitKind::Brave,
                (40 * 512, 40 * 512),
            )
            .id;
        map.run(Ticks::new(200));
        assert_eq!(warriors(&map), 0, "red still has people");
        map.units.retain(|u| u.id != red);
        map.run(Ticks::new(96));
        assert_eq!(warriors(&map), 0);
        map.run(Ticks::new(32));
        assert_eq!(warriors(&map), 1);
        assert!(map.triggers[0].is_exhausted());
        let mut away = map_of(&[
            watching(2, (20, 20), 0, 3, 1),
            thing(3, KIND_PERSON, 1, (60, 60)),
        ]);
        away.tribes = crate::tribes::Tribes::from_owners([TribeId::Blue, TribeId::Red]);
        away.spawn(
            TribeId::Blue,
            crate::unit::UnitKind::Brave,
            (80 * 512, 80 * 512),
        );
        away.spawn(
            TribeId::Red,
            crate::unit::UnitKind::Brave,
            (90 * 512, 90 * 512),
        );
        away.tick();
        assert_eq!(warriors(&away), 1, "green is not in play");
    }

    #[test]
    fn negative_occurrences_fire_once_start_inactive_never_and_a_target_trigger_waits_for_its_own_firing()
     {
        let mut map = map_of(&[
            watching(1, (20, 20), 0, 1, -1),
            thing(3, KIND_PERSON, 1, (60, 60)),
        ]);
        map.run(Ticks::new(20));
        assert_eq!(warriors(&map), 1);
        let mut inactive = watching(1, (20, 20), 0, 1, 0);
        inactive[35] = 1;
        let mut map = map_of(&[inactive, thing(3, KIND_PERSON, 1, (60, 60))]);
        map.run(Ticks::new(20));
        map.fire_trigger_at((20, 20), TribeId::Red);
        assert_eq!(warriors(&map), 0);
        let targeted = watching(1, (20, 20), 0, 1, 0);
        let mut parent = trigger((5, 5), 1, &[1]);
        parent[13..15].copy_from_slice(&1u16.to_le_bytes());
        let map = map_of(&[targeted, parent]);
        assert_eq!(map.triggers[0].watch, Watch::Script);
    }

    #[test]
    fn a_walk_in_on_a_totem_is_the_totems_and_chance_is_one_in_n() {
        let level = level_with(&[watching(0, (9, 9), 1, 0, 0), totem_at((9, 9))]);
        assert_eq!(triggers_from_level(&level)[0].watch, Watch::Script);
        assert!(fires(0, 7) && fires(3, 6) && !fires(3, 7));
        assert_eq!(
            driver(&[0, 2, 2, 1]),
            Some(TribeId::Red),
            "most, lowest on a tie"
        );
        assert_eq!(driver(&[0, 0, 0, 0]), None);
    }

    #[test]
    fn a_level_trigger_keeps_its_cell_owner_and_gifts() {
        let level = level_with(&[
            trigger((5, 6), 1, &[2, 3]),
            totem_at((9, 9)),
            thing(3, KIND_PERSON, 1, (9, 10)),
        ]);
        let t = triggers_from_level(&level);
        assert_eq!(t.len(), 1);
        assert_eq!(
            (t[0].cell, t[0].owner, t[0].occurrences),
            ((5, 6), Owner::Tribe(TribeId::Blue), 1)
        );
        assert!(matches!(
            t[0].gifts[..],
            [Reward::WakeTotem { .. }, Reward::Person { .. }]
        ));
    }

    fn totem_at(cell: (u16, u16)) -> [u8; 55] {
        thing(SCENERY_TOTEM, KIND_SCENERY, 255, cell)
    }

    #[test]
    fn firing_wakes_the_head_it_targets_once() {
        let level = level_with(&[trigger((5, 6), 1, &[2]), totem_at((9, 9))]);
        let mut map = GameMap::from_level(&level, "test", None, crate::balance::Balance::ours());
        assert!(
            map.totems[0].dormant,
            "a targeted head waits for its trigger"
        );
        map.fire_trigger_at((9, 9), TribeId::Red);
        assert!(map.totems[0].dormant, "nothing on that cell");
        map.fire_trigger_at((5, 6), TribeId::Red);
        assert!(!map.totems[0].dormant);
        assert!(map.triggers[0].is_exhausted());
    }

    #[test]
    fn a_trigger_without_a_limit_brings_its_people_each_time() {
        let level = level_with(&[trigger((5, 6), 0, &[2]), thing(3, KIND_PERSON, 1, (9, 10))]);
        let mut map = GameMap::from_level(&level, "test", None, crate::balance::Balance::ours());
        let warriors = |m: &GameMap| {
            m.units
                .iter()
                .filter(|u| u.kind == crate::unit::UnitKind::Warrior)
                .count()
        };
        assert_eq!(warriors(&map), 0, "not placed at load");
        map.fire_trigger_at((5, 6), TribeId::Red);
        map.fire_trigger_at((5, 6), TribeId::Red);
        assert_eq!(warriors(&map), 2);
    }
}
