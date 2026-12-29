//! The statue angel (rev/angel-of-death.md "The statue angel and its squadron (effect 91)" [exe]): a level gift,
//! released when a shaman fills the gauge of the totem it stands on (level 5's winged death totem). It claims the
//! winged death head on its cell, holds an Angel of Death of the praying tribe 600 above it, swaying more and more
//! widely while the totem breaks up, lets it rise out of the head, then hands it over: the angel cruises and calls
//! up its squadron (`angel_of_death::Phase`). Without a head on its cell, a lone angel and nothing else. Never in a
//! multiplayer game.

use crate::angel_of_death::{CRUISE_HEIGHT, Phase};
use crate::angle::{Angle, TURN};
use crate::map::GameMap;
use crate::totem::{TotemId, TotemKind};
use crate::tribes::TribeId;
use crate::unit::{Action, UnitId, UnitKind};
use pop3_format::WORLD_UNITS_PER_CELL;

/// The sway's amplitude at the start and its cap, and its growth every other turn (steps of `TURN`).
pub const SWAY_START: i32 = 5;
pub const SWAY_MAX: i32 = 170;
pub const SWAY_GROWTH: i32 = 3;
/// The rocking once the totem is gone: this much one way on even turns, back on odd ones.
pub const ROCK: i32 = 22;
/// How long the totem takes to break up: 3 stages of its breakable twin, 61, 26 and 12 turns (same section,
/// "Shatter").
pub const SHATTER_TURNS: u32 = 61 + 26 + 12;
/// The pause after the shatter, then the rise.
pub const PAUSE_TURNS: u32 = 1;
pub const RISE_TURNS: u32 = 24;
/// At the rise's start the angel jumps up this much, then climbs from `RISE_SPEED`, divided by 4 a turn, never under
/// `RISE_MIN` (the climb-out's inner steps 4 and 3).
pub const RISE_JUMP: i32 = 64;
pub const RISE_SPEED: i32 = 32;
pub const RISE_MIN: i32 = 4;
/// The cruise before the squadron launch (the climb-out's inner step 1).
pub const CRUISE_TURNS: u32 = 18;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Stage {
    /// The firing turn.
    Fired,
    /// The totem breaking up, `left` turns to go.
    Shatter {
        left: u32,
    },
    Pause {
        left: u32,
    },
    Rise {
        left: u32,
    },
}

/// One statue angel effect (`GameMap::statue_angels`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct StatueAngel {
    pub at: (u16, u16),
    pub owner: TribeId,
    pub stage: Stage,
    /// Turns since it was released (the original's class counter).
    pub turns: u32,
    pub sway: i32,
    pub angel: Option<UnitId>,
    pub head: Option<TotemId>,
}

impl StatueAngel {
    pub fn new(owner: TribeId, at: (u16, u16)) -> Self {
        StatueAngel {
            at,
            owner,
            stage: Stage::Fired,
            turns: 0,
            sway: 0,
            angel: None,
            head: None,
        }
    }
}

/// The stage after `stage`, one turn on; None when the effect ends (`Rise` done).
pub fn next_stage(stage: Stage) -> Option<Stage> {
    Some(match stage {
        Stage::Fired => Stage::Shatter {
            left: SHATTER_TURNS,
        },
        Stage::Shatter { left: 1 } => Stage::Pause { left: PAUSE_TURNS },
        Stage::Shatter { left } => Stage::Shatter { left: left - 1 },
        Stage::Pause { left: 1 } => Stage::Rise { left: RISE_TURNS },
        Stage::Pause { left } => Stage::Pause { left: left - 1 },
        Stage::Rise { left: 1 } => return None,
        Stage::Rise { left } => Stage::Rise { left: left - 1 },
    })
}

/// The angel's heading over the head this turn: facing away from the totem (`base`), swaying by up to `sway`
/// (`roll` a random draw) while the totem breaks up, rocking `ROCK` either way after.
pub fn sway_heading(
    stage: Stage,
    base: Angle,
    heading: Angle,
    sway: i32,
    turns: u32,
    roll: u32,
) -> Angle {
    match stage {
        Stage::Shatter { .. } => base.turned(roll as i32 % sway.max(1) - sway / 2),
        Stage::Pause { .. } | Stage::Rise { .. } => {
            heading.turned(if turns.is_multiple_of(2) { ROCK } else { -ROCK })
        }
        Stage::Fired => heading,
    }
}

/// The rise's climb a turn: the speed divided by 4, never under `RISE_MIN`; the new speed is also the height gained.
pub fn rise_step(speed: i32) -> i32 {
    (speed / 4).max(RISE_MIN)
}

impl GameMap {
    /// Gift effect 91 released at `at` for `owner` (`Reward::StatueAngel`): none in a multiplayer game.
    pub fn release_statue_angel(&mut self, owner: TribeId, at: (u16, u16)) {
        if !self.multiplayer {
            self.statue_angels.push(StatueAngel::new(owner, at));
        }
    }

    /// How many turns in totem `id` is into breaking up under its statue angel, if it is.
    pub fn breaking_up(&self, id: TotemId) -> Option<u32> {
        self.statue_angels.iter().find_map(|s| match s.stage {
            Stage::Shatter { left } if s.head == Some(id) => {
                Some(SHATTER_TURNS.saturating_sub(left))
            }
            _ => None,
        })
    }

    /// Every statue angel effect, a turn: its angel (re)spawned when gone, held, swayed, raised, then let go.
    pub(crate) fn tend_statue_angels(&mut self) {
        let mut k = 0;
        while k < self.statue_angels.len() {
            if self.tend_statue_angel(k) {
                k += 1;
            } else {
                self.statue_angels.remove(k);
            }
        }
    }

    /// One turn of statue angel `k`; false once it ends.
    fn tend_statue_angel(&mut self, k: usize) -> bool {
        let mut s = self.statue_angels[k];
        let head = s
            .head
            .and_then(|h| self.totems.iter().position(|t| t.id == h && !t.removed));
        let alive = s
            .angel
            .and_then(|a| self.unit(a))
            .is_some_and(|u| u.is_alive());
        if !alive {
            let head = head.or_else(|| self.winged_head_at(s.at));
            s.head = head.map(|h| self.totems[h].id);
            let spawn = head.map_or(s.at, |h| (self.totems[h].x, self.totems[h].z));
            let id = self.spawn_statue_angel(s.owner, spawn, head.is_some());
            s.angel = Some(id);
            if head.is_none() {
                self.statue_angels[k] = s;
                return false;
            }
        }
        let base = Angle::new(TURN / 2);
        let Some(i) = s.angel.and_then(|a| self.unit_index(a)) else {
            return false;
        };
        if s.stage == Stage::Fired {
            s.sway = SWAY_START;
        } else if matches!(s.stage, Stage::Shatter { .. }) && s.turns.is_multiple_of(2) {
            s.sway = (s.sway + SWAY_GROWTH).clamp(0, SWAY_MAX);
        }
        let roll = self.rng.next_u32();
        if let Some(a) = self.units[i].angel.as_mut() {
            a.flight.heading = sway_heading(s.stage, base, a.flight.heading, s.sway, s.turns, roll);
        }
        s.turns += 1;
        let next = next_stage(s.stage);
        match (s.stage, next) {
            (Stage::Shatter { .. }, Some(Stage::Pause { .. })) => {
                if let Some(h) = s
                    .head
                    .and_then(|h| self.totems.iter_mut().find(|t| t.id == h))
                {
                    h.removed = true;
                }
            }
            (Stage::Pause { .. }, Some(Stage::Rise { .. })) => {
                if let Some(a) = self.units[i].angel.as_mut() {
                    a.flight.height += RISE_JUMP;
                    a.phase = Phase::Rising { speed: RISE_SPEED };
                }
            }
            (_, None) => {
                if let Some(a) = self.units[i].angel.as_mut() {
                    a.phase = Phase::Cruise { left: CRUISE_TURNS };
                }
            }
            _ => {}
        }
        s.stage = next.unwrap_or(s.stage);
        self.statue_angels[k] = s;
        next.is_some()
    }

    /// The winged death head standing on `at`'s cell, risen and not removed.
    fn winged_head_at(&self, at: (u16, u16)) -> Option<usize> {
        let cell = |p: (u16, u16)| {
            (
                p.0 as u32 / WORLD_UNITS_PER_CELL,
                p.1 as u32 / WORLD_UNITS_PER_CELL,
            )
        };
        self.totems.iter().position(|t| {
            t.kind == TotemKind::WingedDeath
                && !t.removed
                && !t.dormant
                && cell((t.x, t.z)) == cell(at)
        })
    }

    /// A fresh Angel of Death of `owner` 600 over the ground at `at`, facing away from the totem's front: held over
    /// its statue, or a lone one that goes straight to its cruise.
    fn spawn_statue_angel(&mut self, owner: TribeId, at: (u16, u16), held: bool) -> UnitId {
        let ground = self
            .terrain
            .height_at(at.0 as u32, at.1 as u32, WORLD_UNITS_PER_CELL);
        let duration = self.balance.angels.duration;
        let u = self.spawn(owner, UnitKind::AngelOfDeath, at);
        u.action = Action::Hunting;
        let mut angel = crate::angel_of_death::Angel::new(ground, duration);
        angel.flight.height = ground + CRUISE_HEIGHT;
        angel.flight.heading = Angle::new(TURN / 2);
        angel.phase = if held {
            Phase::Statue
        } else {
            Phase::Cruise { left: CRUISE_TURNS }
        };
        u.angel = Some(angel);
        u.id
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_stages_run_shatter_pause_rise_then_end() {
        let mut stage = Stage::Fired;
        let mut turns = 0;
        while let Some(next) = next_stage(stage) {
            stage = next;
            turns += 1;
        }
        assert_eq!(turns, SHATTER_TURNS + PAUSE_TURNS + RISE_TURNS);
    }

    #[test]
    fn the_sway_stays_within_its_amplitude_and_rocks_after() {
        let base = Angle::new(512);
        let shatter = Stage::Shatter { left: 3 };
        for roll in 0..200 {
            let h = sway_heading(shatter, base, base, 20, 0, roll).signed() - base.signed();
            assert!((-10..10).contains(&h), "{h}");
        }
        let rise = Stage::Rise { left: 3 };
        assert_eq!(sway_heading(rise, base, base, 20, 2, 0), base.turned(ROCK));
        assert_eq!(sway_heading(rise, base, base, 20, 3, 0), base.turned(-ROCK));
    }

    #[test]
    fn the_rise_slows_to_its_floor() {
        assert_eq!(rise_step(RISE_SPEED), 8);
        assert_eq!(rise_step(8), 4);
        assert_eq!(rise_step(4), 4);
    }
}

#[cfg(test)]
mod map_tests {
    use super::*;
    use crate::angel_of_death::LAUNCH_TURNS;

    fn angels(map: &GameMap) -> Vec<&crate::unit::Unit> {
        map.units
            .iter()
            .filter(|u| u.kind == UnitKind::AngelOfDeath && u.is_alive())
            .collect()
    }

    #[test]
    fn the_statue_gives_a_squadron_of_five_hunting_angels_and_breaks_up() {
        let mut map = GameMap::sandbox_worship();
        let k = map
            .totems
            .iter()
            .position(|t| t.kind == TotemKind::WingedDeath)
            .expect("a winged death totem in the worship sandbox");
        let at = (map.totems[k].x, map.totems[k].z);
        map.release_statue_angel(TribeId::Blue, at);
        map.tick();
        let held = angels(&map);
        assert_eq!(held.len(), 1);
        assert_eq!(held[0].angel.unwrap().phase, Phase::Statue);
        let prologue = SHATTER_TURNS + PAUSE_TURNS + RISE_TURNS + CRUISE_TURNS + LAUNCH_TURNS;
        for _ in 0..prologue {
            map.tick();
        }
        assert!(map.totems[k].removed, "the totem broke up");
        assert!(map.statue_angels.is_empty());
        let squadron = angels(&map);
        assert_eq!(squadron.len(), 5);
        for _ in 0..5 * crate::angel_of_death::RELEASE_WAIT + 2 {
            map.tick();
        }
        assert!(
            angels(&map)
                .iter()
                .all(|u| u.angel.unwrap().phase == Phase::Hunt),
            "all let go"
        );
    }

    #[test]
    fn without_a_head_a_lone_angel_and_none_in_multiplayer() {
        let mut map = GameMap::sandbox_worship();
        map.release_statue_angel(TribeId::Blue, (100, 100));
        map.tick();
        assert!(map.statue_angels.is_empty());
        assert_eq!(
            angels(&map)
                .iter()
                .map(|u| u.angel.unwrap().phase)
                .collect::<Vec<_>>(),
            vec![Phase::Cruise {
                left: CRUISE_TURNS - 1
            }]
        );
        let mut map = GameMap::sandbox_worship();
        map.multiplayer = true;
        map.release_statue_angel(TribeId::Blue, (100, 100));
        assert!(map.statue_angels.is_empty());
    }
}
