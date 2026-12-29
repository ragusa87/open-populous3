//! Firebolts (docs/specs/combat.md "Firebolts"): a firewarrior's attack. In reach of its target it throws two homing
//! bolts, one from each hand, of which only the right one hits; then it reloads. A bolt hurts every enemy in the cell
//! it lands in, the target more, throws them, sets trees and the targeted building on fire.

use crate::cast_range::{ALT_BAND_PERCENT, BAND_HEIGHT};
use crate::effect::DamageKind;
use crate::event::{PushKind, WorldEvent};
use crate::id::Id;
use crate::map::GameMap;
use crate::motion::Velocity;
use crate::time::{Countdown, Tick, Ticks};
use crate::tribes::Owner;
use crate::unit::{Action, Target, Unit, UnitId, UnitKind, isqrt, torus_delta};
use pop3_format::WORLD_UNITS_PER_CELL;

pub type FireboltId = Id<Firebolt>;

/// A firewarrior's reach in cells at the lowest altitude band's 100 %, before the band's percent ("Firewarrior
/// fire" [exe]).
pub const REACH_CELLS: u32 = 11;
/// Cells a drum tower adds to the reach ("Firewarrior fire" [exe]).
pub const TOWER_CELLS: u32 = 4;
/// A bolt's speed, world units per turn, in 3D ("Firewarrior fire" [exe]).
pub const BOLT_SPEED: i32 = 512;
/// The bolts start this far to each side of the thrower, this high over its feet ("Firewarrior fire" [exe]).
pub const BOLT_SIDE: i32 = 96;
pub const BOLT_RISE: i32 = 16;
/// The throw's length ("Firewarrior fire" [exe]).
pub const THROW_TICKS: Ticks = Ticks::new(5);
/// Turns between throws, from a drum tower, and the shift a bloodlusted thrower's reload takes (constant.dat values).
pub const RELOAD: u8 = 25;
pub const RELOAD_IN_TOWER: u8 = 36;
pub const BLOODLUST_RELOAD_SHIFT: u8 = 3;
/// Every enemy in the bolt's cell loses this; the target more, its kind's share of the second (from a drum tower, the
/// third) ("Firewarrior fire" [exe], constant.dat values).
pub const CELL_DAMAGE: u16 = 100;
pub const TARGET_DAMAGE: u16 = 100;
pub const TARGET_DAMAGE_FROM_TOWER: u16 = 400;
/// Bloodlust multiplies a bolt's damage (constant.dat value).
pub const BLOODLUST_DAMAGE: u16 = 3;
/// Those hit are thrown away from the thrower and up; a steady kind only hops ("Firewarrior fire" [exe]).
pub const THROW_OUT: i32 = 64;
pub const THROW_UP: i16 = 110;
pub const HOP: i16 = 36;
/// A shaman hit inside a building or a vehicle loses this share of her maximum life, out of 256, instead of a bolt's
/// damage ("Firewarrior fire" [exe]).
pub const SHELTERED_SHAMAN_SHARE: u16 = 128;

/// The line of fire is checked in steps of about this length, 1 to `LINE_STEPS` of them (rev/combat.md "Line of fire"
/// [exe]); ground more than `LINE_CLEARANCE` above it blocks it.
pub const LINE_STEP: i32 = 384;
pub const LINE_STEPS: i32 = 16;
pub const LINE_CLEARANCE: i32 = 140;

/// The line of fire's points from `from` to `to` (x, z, height), the last one `to` itself.
pub fn line_points(
    from: (u16, u16, i32),
    to: (u16, u16, i32),
) -> impl Iterator<Item = (u16, u16, i32)> {
    let (dx, dz) = (torus_delta(from.0, to.0), torus_delta(from.1, to.1));
    let d = isqrt((dx * dx + dz * dz) as u32) as i32;
    let n = (d / LINE_STEP).clamp(1, LINE_STEPS);
    (1..=n).map(move |k| {
        (
            from.0.wrapping_add((dx * k / n) as u16),
            from.1.wrapping_add((dz * k / n) as u16),
            from.2 + (to.2 - from.2) * k / n,
        )
    })
}

/// One firebolt in flight.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Firebolt {
    pub owner: Owner,
    pub thrower: UnitId,
    pub target: Target,
    /// Where it is: world units and height.
    pub at: (u16, u16),
    pub height: i32,
    /// Where it last aimed (kept when the target is gone).
    pub aim: (u16, u16, i32),
    /// Only one of a throw's two bolts hits.
    pub hits: bool,
    pub bloodlusted: bool,
    pub from_tower: bool,
}

/// How far a firewarrior at `height` reaches on each axis, world units: its cells by the altitude band's percent,
/// a drum tower's more, made odd ("Firewarrior fire" [exe]).
pub fn bolt_reach(height: u16, in_tower: bool) -> i32 {
    let band = (height as u32 / BAND_HEIGHT).min(7) as usize;
    let cells =
        (REACH_CELLS * ALT_BAND_PERCENT[band] / 100 + if in_tower { TOWER_CELLS } else { 0 }) | 1;
    (cells * WORLD_UNITS_PER_CELL / 2 + 56) as i32
}

/// The reach in whole cells across, as the spotting square counts them.
pub fn reach_cells(height: u16, in_tower: bool) -> u8 {
    ((bolt_reach(height, in_tower) - 56) * 2 / WORLD_UNITS_PER_CELL as i32) as u8
}

/// Whether `to` is within `reach` of `from` on both axes.
pub fn in_reach(from: (u16, u16), to: (u16, u16), reach: i32) -> bool {
    torus_delta(from.0, to.0).abs() <= reach && torus_delta(from.1, to.1).abs() <= reach
}

/// A thrower's turns to reload: shorter bloodlusted, longer from a tower.
pub fn reload(bloodlusted: bool, in_tower: bool) -> u8 {
    let base = if in_tower { RELOAD_IN_TOWER } else { RELOAD };
    if bloodlusted {
        base >> BLOODLUST_RELOAD_SHIFT
    } else {
        base
    }
}

/// One turn of a reload at `now`: down by one, its last step only on a turn of four ("Firewarrior fire" [exe]).
pub fn reload_step(left: u8, now: Tick) -> u8 {
    match left {
        0 => 0,
        1 if now.to_wire() & 3 != 0 => 1,
        n => n - 1,
    }
}

/// A target's share of `TARGET_DAMAGE`, out of 256 (constant.dat values; the warrior's 5 % kept as 12/256; the
/// Angel of Death's 25/256, `SW_BLAST_DAMAGE_AOD`, the exe's own per-type table, rev/angel-of-death.md "Angel of
/// Death mechanics").
pub fn bolt_share(kind: UnitKind) -> u16 {
    match kind {
        UnitKind::Warrior => 12,
        UnitKind::AngelOfDeath => 25,
        _ => 256,
    }
}

/// Kinds that are only nudged, alive, by a bolt (warrior and preacher, "Firewarrior fire" [exe]).
pub fn steady(kind: UnitKind) -> bool {
    matches!(kind, UnitKind::Warrior | UnitKind::Preacher)
}

/// Whether a firewarrior hit by a bolt fires back: unless it is already attacking, in a fight or past orders
/// (whatever else it does, walking or working, it drops).
pub fn fires_back(u: &Unit) -> bool {
    u.kind == UnitKind::Firewarrior
        && u.is_alive()
        && u.action.link().is_none()
        && u.action.can_take_orders()
        && !matches!(u.action, Action::Attacking { .. } | Action::Throwing { .. })
}

/// The step a bolt at `at` (height `h`) makes towards `aim`: its next place, and whether it got there.
pub fn fly(at: (u16, u16), h: i32, aim: (u16, u16, i32)) -> ((u16, u16), i32, bool) {
    let (dx, dz, dy) = (
        torus_delta(at.0, aim.0),
        torus_delta(at.1, aim.1),
        aim.2 - h,
    );
    let d2 = (dx as i64).pow(2) + (dz as i64).pow(2) + (dy as i64).pow(2);
    if d2 <= (BOLT_SPEED as i64).pow(2) {
        return ((aim.0, aim.1), aim.2, true);
    }
    let d = isqrt(d2.min(u32::MAX as i64) as u32).max(1) as i32;
    let step = |v: i32| v * BOLT_SPEED / d;
    (
        (
            at.0.wrapping_add(step(dx) as u16),
            at.1.wrapping_add(step(dz) as u16),
        ),
        h + step(dy),
        false,
    )
}

impl GameMap {
    /// Where a bolt aimed at `target` goes: the person's middle, a building's door on the ground.
    fn bolt_aim(&self, target: Target) -> Option<(u16, u16, i32)> {
        let ground = |p: (u16, u16)| {
            self.terrain
                .height_at(p.0 as u32, p.1 as u32, WORLD_UNITS_PER_CELL)
        };
        match target {
            Target::Unit(id) => self.unit(id).map(|u| {
                (
                    u.x,
                    u.z,
                    u.motion.height.unwrap_or_else(|| ground((u.x, u.z))) + BOLT_RISE,
                )
            }),
            Target::Building(id) => self.building(id).map(|b| {
                let door = b.door();
                (door.0, door.1, ground(door))
            }),
        }
    }

    /// Unit `i`, a firewarrior in reach of `target`, throws: two bolts, the right one hitting; then it reloads.
    pub(crate) fn throw_fire(&mut self, i: usize, target: Target) {
        let Some(aim) = self.bolt_aim(target) else {
            return;
        };
        let u = &self.units[i];
        let (dx, dz) = (torus_delta(u.x, aim.0), torus_delta(u.z, aim.1));
        let d = isqrt((dx * dx + dz * dz) as u32).max(1) as i32;
        let side = (-dz * BOLT_SIDE / d, dx * BOLT_SIDE / d);
        let height = self.altitude(u) as i32 + BOLT_RISE;
        let (bloodlusted, from_tower) = (u.statuses.bloodlust.is_on(), self.in_tower(u));
        let (owner, thrower, at) = (u.owner, u.id, (u.x, u.z));
        self.units[i].show_itself();
        self.spread_throws(i);
        for (sign, hits) in [(1, false), (-1, true)] {
            let start = (
                at.0.wrapping_add((sign * side.0) as u16),
                at.1.wrapping_add((sign * side.1) as u16),
            );
            let id = self.new_id_of();
            self.bolts.insert(
                id,
                Firebolt {
                    owner,
                    thrower,
                    target,
                    at: start,
                    height,
                    aim,
                    hits,
                    bloodlusted,
                    from_tower,
                },
            );
        }
        let u = &mut self.units[i];
        u.face((aim.0, aim.1));
        u.reload = reload(bloodlusted, from_tower);
        u.action = Action::Throwing {
            target,
            left: Countdown::new(THROW_TICKS),
        };
    }

    /// Whether `u` has a line of fire to `target`: the ground nowhere more than `LINE_CLEARANCE` above the straight
    /// line between them, a building's measured to its middle; no building ever blocks it (rev/combat.md "Line of
    /// fire" [exe]). From a drum tower the line starts at its platform [ours].
    pub fn line_of_fire(&self, u: &Unit, target: Target) -> bool {
        let to = match target {
            Target::Unit(id) => self.unit(id).map(|t| (t.x, t.z, self.body_height(t))),
            Target::Building(id) => self.building(id).map(|b| {
                let (x, z) = b.centre();
                (x, z, self.ground_height((x, z)))
            }),
        };
        let Some(to) = to else {
            return false;
        };
        line_points((u.x, u.z, self.body_height(u)), to)
            .all(|(x, z, h)| self.ground_height((x, z)) <= h + LINE_CLEARANCE)
    }

    fn ground_height(&self, p: (u16, u16)) -> i32 {
        self.terrain
            .height_at(p.0 as u32, p.1 as u32, WORLD_UNITS_PER_CELL)
    }

    /// How high `u`'s feet are: in flight, up a drum tower, aboard, or on the ground.
    fn body_height(&self, u: &Unit) -> i32 {
        let platform = if self.in_tower(u) {
            crate::angel_of_death::TOWER_PLATFORM
        } else {
            0
        };
        u.motion
            .height
            .unwrap_or(self.altitude(u) as i32 + platform)
    }

    /// Unit `i` starts a throw: the other firewarriors of its tribe on its cell reload 0, 1, 2... turns sooner, in
    /// order, which spreads their throws (rev/combat.md "Firewarriors standing together" [exe]); never below 0
    /// [ours: the original wraps round to a 21 s wait].
    fn spread_throws(&mut self, i: usize) {
        let (owner, cell) = (self.units[i].owner, self.units[i].cell());
        let others = self.units.iter_mut().enumerate().filter(|(j, u)| {
            *j != i
                && u.kind == UnitKind::Firewarrior
                && u.owner == owner
                && u.is_alive()
                && u.cell() == cell
        });
        for (sooner, (_, u)) in others.enumerate() {
            u.reload = u.reload.saturating_sub(sooner.min(u8::MAX as usize) as u8);
        }
    }

    /// Whether `u` is in a finished drum tower: it throws further, harder, slower ("Firewarrior fire" [exe]).
    pub fn in_tower(&self, u: &Unit) -> bool {
        u.inside
            .and_then(|i| self.building(i.building))
            .is_some_and(|b| {
                b.kind == crate::building::BuildingKind::DrumTower
                    && b.stage() == crate::building::Stage::Built
            })
    }

    /// How far `u` throws on each axis from where it is: its altitude (aboard: its vehicle's), a drum tower's more.
    pub fn bolt_reach_of(&self, u: &Unit) -> i32 {
        bolt_reach(self.altitude(u), self.in_tower(u))
    }

    /// Every bolt flies a turn towards its target; those arriving hit and are gone. The events of the hits.
    pub(crate) fn tend_bolts(&mut self) -> Vec<WorldEvent> {
        let mut bolts = std::mem::take(&mut self.bolts);
        let mut arrived = Vec::new();
        for (id, b) in bolts.iter_mut() {
            if let Some(aim) = self.bolt_aim(b.target) {
                b.aim = aim;
            }
            let (at, height, there) = fly(b.at, b.height, b.aim);
            (b.at, b.height) = (at, height.max(self.ground_height(at)));
            if there {
                arrived.push(id);
            }
        }
        let hits: Vec<Firebolt> = bolts
            .iter()
            .filter(|(id, b)| arrived.contains(id) && b.hits)
            .map(|(_, b)| b.clone())
            .collect();
        bolts.retain(|id, _| !arrived.contains(&id));
        self.bolts = bolts;
        hits.iter().flat_map(|b| self.bolt_hit(b)).collect()
    }

    /// What a hitting bolt does where it lands.
    fn bolt_hit(&mut self, b: &Firebolt) -> Vec<WorldEvent> {
        // A ghost firewarrior's own shots are cosmetic only (docs/plans/ghost.md, rev/spell-effects.md: "their
        // shots do nothing"): the throw animation already played (`throw_fire`), nothing follows on arrival.
        if self.unit(b.thrower).is_some_and(|t| t.statuses.ghost) {
            return Vec::new();
        }
        let cell = (
            (b.at.0 as u32 / WORLD_UNITS_PER_CELL) as i32,
            (b.at.1 as u32 / WORLD_UNITS_PER_CELL) as i32,
        );
        let thrower = self.unit(b.thrower).map_or(b.at, |t| (t.x, t.z));
        let boost = if b.bloodlusted { BLOODLUST_DAMAGE } else { 1 };
        let mut events = vec![WorldEvent::BurnCell { cell }];
        let vehicles = self
            .vehicles
            .iter()
            .filter(|(_, v)| !self.tribes.friendly(b.owner, v.owner) && v.cell() == cell);
        events.extend(vehicles.map(|(vehicle, _)| WorldEvent::DamageVehicle {
            vehicle,
            amount: CELL_DAMAGE,
            from: b.owner,
        }));
        let aimed = match b.target {
            Target::Building(id) => self.building_index(id).map(|i| self.buildings[i].owner),
            Target::Unit(id) => self.unit(id).map(|u| u.owner),
        };
        if let Some(owner) = aimed {
            self.alert_battle(
                crate::message::MessageKind::FireboltAlert,
                b.at,
                owner,
                b.owner,
            );
        }
        let hit: Vec<&Unit> = self
            .units
            .iter()
            .filter(|u| {
                u.is_alive()
                    && u.in_the_open()
                    && !self.tribes.friendly(b.owner, u.owner)
                    && u.cell() == cell
            })
            .collect();
        let mut shot_shamans: Vec<crate::tribes::TribeId> = hit
            .iter()
            .filter(|u| u.kind == UnitKind::Shaman)
            .filter_map(|u| u.owner.tribe())
            .collect();
        for u in hit {
            // An Angel of Death flies above the cell: only a bolt aimed at it reaches it, for its share alone, and it
            // is never thrown (`[ours]`: the trace gives only the share, "about a tenth" of a bolt's damage).
            if u.kind == UnitKind::AngelOfDeath {
                if b.target == Target::Unit(u.id) {
                    let amount = (TARGET_DAMAGE as u32 * bolt_share(u.kind) as u32 / 256) as u16;
                    events.push(WorldEvent::Damage {
                        unit: u.id,
                        amount,
                        kind: DamageKind::Fire,
                        from: Some(b.owner),
                        by: Some(b.thrower),
                    });
                }
                continue;
            }
            let mut amount = CELL_DAMAGE.saturating_mul(boost);
            if b.target == Target::Unit(u.id) {
                let full = if b.from_tower {
                    TARGET_DAMAGE_FROM_TOWER
                } else {
                    TARGET_DAMAGE
                };
                amount =
                    amount.saturating_add((full as u32 * bolt_share(u.kind) as u32 / 256) as u16);
            }
            events.push(WorldEvent::Damage {
                unit: u.id,
                amount,
                kind: DamageKind::Fire,
                from: Some(b.owner),
                by: Some(b.thrower),
            });
            let survives = amount < u.health.current()
                || !crate::effect::hurts(u, DamageKind::Fire, Some(b.owner));
            let vel = if steady(u.kind) && survives {
                Velocity::new(0, HOP, 0)
            } else {
                let (dx, dz) = (torus_delta(thrower.0, u.x), torus_delta(thrower.1, u.z));
                let d = isqrt((dx * dx + dz * dz) as u32).max(1) as i32;
                Velocity::new(
                    (dx * THROW_OUT / d) as i16,
                    THROW_UP,
                    (dz * THROW_OUT / d) as i16,
                )
            };
            events.push(WorldEvent::Push {
                unit: u.id,
                vel,
                kind: PushKind::Bolt,
            });
        }
        match b.target {
            Target::Building(id) => {
                if self.building_index(id).is_some() {
                    let amount = if b.from_tower {
                        TARGET_DAMAGE_FROM_TOWER
                    } else {
                        TARGET_DAMAGE
                    };
                    self.wear(id, amount);
                    events.push(WorldEvent::SetFire {
                        building: id,
                        by: b.owner,
                    });
                }
            }
            Target::Unit(id) => {
                // A shaman inside a building or aboard, in the bolt's cell, loses half her maximum life instead
                // ("Firewarrior fire" [exe]: 128/256); she is not thrown.
                if let Some(s) = self.unit(id).filter(|s| {
                    s.kind == UnitKind::Shaman
                        && s.is_alive()
                        && !s.in_the_open()
                        && s.owner != b.owner
                        && s.cell() == cell
                }) {
                    shot_shamans.extend(s.owner.tribe());
                    let amount =
                        (s.health.max() as u32 * SHELTERED_SHAMAN_SHARE as u32 / 256) as u16;
                    events.push(WorldEvent::Damage {
                        unit: id,
                        amount,
                        kind: DamageKind::Fire,
                        from: Some(b.owner),
                        by: Some(b.thrower),
                    });
                }
                if self.unit(id).is_some_and(fires_back) {
                    events.push(WorldEvent::StrikeBack {
                        unit: id,
                        at: b.thrower,
                    });
                }
            }
        }
        for tribe in shot_shamans {
            self.ai_shaman_shot(tribe);
        }
        events
    }

    /// Every thrower's reload goes on.
    pub(crate) fn tend_reloads(&mut self) {
        let now = self.now;
        self.units
            .iter_mut()
            .filter(|u| u.reload > 0)
            .for_each(|u| u.reload = reload_step(u.reload, now));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::command::Command;
    use crate::tribes::TribeId;
    use crate::unit::Order;

    #[test]
    fn reach_by_altitude_band() {
        let cells: Vec<u8> = (0..8).map(|b| reach_cells(b * 128, false)).collect();
        assert_eq!(cells, [9, 9, 11, 13, 13, 15, 15, 17]);
        assert_eq!(
            (bolt_reach(0, false), bolt_reach(7 * 128, false)),
            (2360, 4408),
            "cells × 256 + 56"
        );
        assert_eq!(
            reach_cells(0, true),
            13,
            "a drum tower adds 4 before the odd step"
        );
    }

    #[test]
    fn a_reload_takes_25_to_28_turns() {
        let length = |start: u32| {
            let mut left = RELOAD;
            (start..)
                .take_while(|&t| {
                    left = reload_step(left, Tick::from_wire(t));
                    left > 0
                })
                .count()
                + 1
        };
        let lengths: Vec<usize> = (0..4).map(length).collect();
        assert!(
            lengths.iter().all(|&n| (25..=28).contains(&n)),
            "{lengths:?}"
        );
        assert_eq!(reload(true, false), 3, "bloodlusted");
    }

    #[test]
    fn a_bolt_homes_in_one_cell_a_turn() {
        let (at, h, there) = fly((0, 0), 0, (2048, 0, 0));
        assert_eq!((at, h, there), ((512, 0), 0, false));
        assert!(
            fly((65500, 0), 0, (100, 0, 30)).2,
            "across the edge, within a turn"
        );
    }

    /// A firewarrior of tribe 0 and a `kind` of tribe 1 `gap` cells east, away from the sandbox's people.
    fn duel(kind: UnitKind, gap: i32) -> (GameMap, UnitId, UnitId) {
        let mut map = GameMap::sandbox_units().seeded(4);
        let s = map.shaman_of(TribeId::Blue).unwrap();
        let at = (s.x.wrapping_add(1024), s.z.wrapping_sub(15 * 512));
        let a = map.spawn(TribeId::Blue, UnitKind::Firewarrior, at).id;
        let t = map
            .spawn(
                TribeId::Red,
                kind,
                (at.0.wrapping_add((gap * 512) as u16), at.1),
            )
            .id;
        map.apply(&Command::OrderUnit {
            player: TribeId::Blue,
            unit: a,
            order: Order::Attack {
                target: Target::Unit(t),
            },
        });
        (map, a, t)
    }

    fn life(map: &GameMap, u: UnitId) -> u16 {
        map.unit(u).map_or(0, |u| u.health.current())
    }

    #[test]
    fn a_brave_loses_200_a_warrior_104_and_the_target_is_thrown() {
        for (kind, lost) in [(UnitKind::Brave, 200), (UnitKind::Warrior, 104)] {
            let (mut map, a, t) = duel(kind, 3);
            let full = life(&map, t);
            let hit = (1..60).find(|_| {
                map.tick();
                life(&map, t) < full
            });
            assert!(hit.is_some(), "{kind:?} hit");
            assert_eq!(full - life(&map, t), lost, "{kind:?}");
            assert!(map.unit(a).unwrap().reload > 0);
        }
    }

    #[test]
    fn a_shielded_target_is_thrown_without_the_bolts_damage() {
        let (mut map, _, t) = duel(UnitKind::Brave, 3);
        map.unit_mut(t).unwrap().statuses.shield =
            crate::status::Timed::steps(crate::status::SHIELD_STEPS);
        let full = life(&map, t);
        let thrown = (1..60).any(|_| {
            map.tick();
            map.unit(t).unwrap().motion.airborne()
        });
        assert!(thrown);
        assert_eq!(life(&map, t), full);
    }

    #[test]
    fn a_ghost_firewarriors_own_bolts_do_nothing_on_arrival() {
        let (mut map, a, t) = duel(UnitKind::Brave, 3);
        map.unit_mut(a).unwrap().statuses.ghost = true;
        let full = life(&map, t);
        map.run(Ticks::new(60));
        assert_eq!(life(&map, t), full, "no damage follows a ghost's own throw");
        assert!(
            !map.unit(t).unwrap().motion.airborne(),
            "no knockback either"
        );
    }

    #[test]
    fn from_a_drum_tower_it_throws_further_harder_and_slower() {
        let (mut map, a, t) = duel(UnitKind::Brave, 6);
        let at = map.unit(a).map(|u| (u.x, u.z)).unwrap();
        let tower = map.add_building(crate::building::Building::new(
            crate::building::BuildingKind::DrumTower,
            TribeId::Blue,
            at.0.wrapping_sub(256),
            at.1.wrapping_sub(256),
            0,
        ));
        let door = map.building(tower).unwrap().door();
        map.unit_mut(a).unwrap().inside = Some(crate::unit::Inside {
            building: tower,
            door,
        });
        let u = map.unit(a).unwrap().clone();
        assert!(map.in_tower(&u));
        assert_eq!(
            map.bolt_reach_of(&u),
            bolt_reach(map.altitude(&u), false) + 4 * 256,
            "4 cells more across"
        );
        map.apply(&Command::OrderUnit {
            player: TribeId::Blue,
            unit: a,
            order: Order::Attack {
                target: Target::Unit(t),
            },
        });
        let full = life(&map, t);
        (1..60)
            .find(|_| {
                map.tick();
                life(&map, t) < full
            })
            .expect("hit from the tower, 6 cells away");
        assert_eq!(full - life(&map, t), CELL_DAMAGE + TARGET_DAMAGE_FROM_TOWER);
        assert!(
            map.unit(a).unwrap().inside.is_some(),
            "it never left the tower"
        );
        assert!(
            map.unit(a).unwrap().reload > RELOAD,
            "a tower's slower reload"
        );
    }

    #[test]
    fn from_a_boat_it_throws_at_the_shore() {
        let mut map = GameMap::sandbox_vehicles();
        let (boat, at) = map
            .vehicles
            .iter()
            .find(|(_, v)| v.kind == crate::vehicle::VehicleKind::Boat && !v.passengers.is_empty())
            .map(|(id, v)| (id, (v.x, v.z)))
            .unwrap();
        let crew = map.vehicle(boat).unwrap().passengers[0];
        map.unit_mut(crew).unwrap().kind = UnitKind::Firewarrior;
        let foe = map
            .spawn(
                TribeId::Red,
                UnitKind::Brave,
                (at.0, at.1.wrapping_sub(2 * 512)),
            )
            .id;
        map.apply(&Command::OrderUnit {
            player: TribeId::Blue,
            unit: crew,
            order: Order::Attack {
                target: Target::Unit(foe),
            },
        });
        let full = life(&map, foe);
        (1..60)
            .find(|_| {
                map.tick();
                life(&map, foe) < full
            })
            .expect("hit from the boat");
        assert_eq!(map.unit(crew).unwrap().aboard, Some(boat), "still aboard");
    }

    #[test]
    fn a_shaman_hit_inside_a_building_loses_half_her_life() {
        let (mut map, _, t) = duel(UnitKind::Shaman, 3);
        let at = map.unit(t).map(|u| (u.x, u.z)).unwrap();
        let hut = map.add_building(crate::building::Building::new(
            crate::building::BuildingKind::Hut { size: 1 },
            TribeId::Red,
            at.0,
            at.1,
            0,
        ));
        let door = map.building(hut).unwrap().door();
        let s = map.unit_mut(t).unwrap();
        s.inside = Some(crate::unit::Inside {
            building: hut,
            door,
        });
        let (full, max) = (s.health.current(), s.health.max());
        (1..60)
            .find(|_| {
                map.tick();
                life(&map, t) < full
            })
            .expect("hit inside");
        assert_eq!(
            full - life(&map, t),
            max / 2,
            "half her maximum, not a bolt's damage"
        );
        assert!(
            !map.unit(t).unwrap().motion.airborne(),
            "not thrown out of it"
        );
    }

    #[test]
    fn line_points_in_about_384_unit_steps_up_to_the_target() {
        let pts: Vec<_> = line_points((0, 100, 0), (1200, 100, 90)).collect();
        assert_eq!(pts, vec![(400, 100, 30), (800, 100, 60), (1200, 100, 90)]);
        assert_eq!(
            line_points((65400, 0, 0), (200, 0, 0)).collect::<Vec<_>>(),
            vec![(200, 0, 0)],
            "a short hop across the edge: the target alone"
        );
        assert_eq!(line_points((0, 0, 0), (12_000, 0, 0)).count(), 16);
    }

    /// Ground `h` higher than at `at`, `cells` cells east of it, across the way.
    fn ridge(map: &mut GameMap, at: (u16, u16), cells: i32, h: i32) {
        let base = map.ground_height(at);
        let (x, z) = ((at.0 / 512) as i32 + cells, (at.1 / 512) as i32);
        for dz in -2..=3 {
            for dx in 0..=1 {
                map.terrain.set(x + dx, z + dz, (base + h) as u16);
            }
        }
    }

    #[test]
    fn the_ground_blocks_the_line_of_fire_a_building_never() {
        let (mut map, a, t) = duel(UnitKind::Brave, 6);
        let at = map.unit(a).map(|u| (u.x, u.z)).unwrap();
        map.add_building(crate::building::Building::new(
            crate::building::BuildingKind::Hut { size: 3 },
            TribeId::Red,
            at.0.wrapping_add(3 * 512 - 256),
            at.1.wrapping_sub(256),
            0,
        ));
        map.update_walls();
        let clear = |map: &GameMap| map.line_of_fire(map.unit(a).unwrap(), Target::Unit(t));
        assert!(clear(&map), "over the hut");
        ridge(&mut map, at, 3, LINE_CLEARANCE - 20);
        assert!(clear(&map), "a low rise");
        ridge(&mut map, at, 3, LINE_CLEARANCE + 200);
        assert!(!clear(&map), "a hill");
    }

    #[test]
    fn a_throw_brings_the_others_on_the_cell_on_without_wrapping() {
        let (mut map, a, t) = duel(UnitKind::Brave, 4);
        let at = map.unit(a).map(|u| (u.x, u.z)).unwrap();
        let mates: Vec<UnitId> = [20, 20, 1]
            .into_iter()
            .map(|reload| {
                let u = map.spawn(TribeId::Blue, UnitKind::Firewarrior, at);
                u.reload = reload;
                u.id
            })
            .collect();
        let apart = map
            .spawn(
                TribeId::Blue,
                UnitKind::Firewarrior,
                (at.0.wrapping_add(1024), at.1),
            )
            .id;
        map.unit_mut(apart).unwrap().reload = 20;
        let i = map.units.iter().position(|u| u.id == a).unwrap();
        map.throw_fire(i, Target::Unit(t));
        let left: Vec<u8> = mates.iter().map(|&m| map.unit(m).unwrap().reload).collect();
        assert_eq!(left, [20, 19, 0]);
        assert_eq!(map.unit(apart).unwrap().reload, 20);
    }

    #[test]
    fn a_driving_firewarrior_steers_its_balloon_towards_a_target_out_of_reach() {
        let mut map = GameMap::sandbox_vehicles();
        let (balloon, at) = map
            .vehicles
            .iter()
            .find(|(_, v)| {
                v.kind == crate::vehicle::VehicleKind::Balloon && v.passengers.is_empty()
            })
            .map(|(id, v)| (id, (v.x, v.z)))
            .unwrap();
        let driver = map.spawn(TribeId::Blue, UnitKind::Firewarrior, at).id;
        map.board(map.unit_index(driver).unwrap(), balloon);
        map.run(Ticks::new(40));
        assert_eq!(
            map.vehicle(balloon).unwrap().state,
            crate::vehicle::State::Parked
        );
        let foe = map
            .spawn(
                TribeId::Red,
                UnitKind::Brave,
                (at.0, at.1.wrapping_sub(14 * 512)),
            )
            .id;
        map.unit_mut(foe).unwrap().action = Action::Idle;
        let gap = |map: &GameMap| {
            map.vehicle(balloon)
                .map(|v| torus_delta(v.z, at.1.wrapping_sub(14 * 512)).abs())
                .unwrap()
        };
        let before = gap(&map);
        map.apply(&Command::OrderUnit {
            player: TribeId::Blue,
            unit: driver,
            order: Order::Attack {
                target: Target::Unit(foe),
            },
        });
        assert!(
            map.vehicle(balloon).unwrap().chasing.is_none(),
            "{:?}",
            map.vehicle(balloon).unwrap().state
        );
        let full = life(&map, foe);
        map.run(Ticks::new(1));
        assert!(
            map.vehicle(balloon).unwrap().chasing.is_some(),
            "out of reach: it drives"
        );
        (1..300)
            .find(|_| {
                map.tick();
                life(&map, foe) < full
            })
            .expect("in reach in the end");
        assert!(gap(&map) < before, "the balloon came closer");
        assert_eq!(
            map.unit(driver).unwrap().aboard,
            Some(balloon),
            "still aboard"
        );
        map.run(Ticks::new(2));
        assert!(
            map.vehicle(balloon).unwrap().chasing.is_none(),
            "in reach: the chase is over"
        );
    }

    #[test]
    fn two_firewarriors_on_one_brave_take_400() {
        let (mut map, a, t) = duel(UnitKind::Brave, 3);
        let at = map.unit(a).map(|u| (u.x, u.z.wrapping_add(200))).unwrap();
        let b = map.spawn(TribeId::Blue, UnitKind::Firewarrior, at).id;
        map.apply(&Command::OrderUnit {
            player: TribeId::Blue,
            unit: b,
            order: Order::Attack {
                target: Target::Unit(t),
            },
        });
        let full = life(&map, t);
        let taken = (0..20)
            .map(|_| {
                map.tick();
                full - life(&map, t)
            })
            .take_while(|&lost| lost <= 400)
            .last();
        assert_eq!(
            taken,
            Some(400),
            "both bolts' damage; their stacked knockbacks then land it hard"
        );
    }

    #[test]
    fn out_of_reach_it_walks_closer_and_throws_twice_a_reload_apart() {
        let (mut map, a, _) = duel(UnitKind::Spy, 12);
        let mut throws = Vec::new();
        let mut last = 0;
        for turn in 0..120 {
            map.tick();
            let reload = map.unit(a).unwrap().reload;
            if reload > last {
                throws.push(turn);
            }
            last = reload;
        }
        assert!(throws.len() >= 2, "{throws:?}");
        assert!((25..=29).contains(&(throws[1] - throws[0])), "{throws:?}");
    }

    #[test]
    fn a_firewarrior_hit_fires_back_even_walking() {
        for walking in [false, true] {
            let (mut map, a, t) = duel(UnitKind::Firewarrior, 5);
            if walking {
                let to = map
                    .unit(t)
                    .map(|u| (u.x, u.z.wrapping_add(8 * 512)))
                    .unwrap();
                map.apply(&Command::OrderUnit {
                    player: TribeId::Red,
                    unit: t,
                    order: Order::MoveTo { x: to.0, z: to.1 },
                });
            }
            let full = life(&map, t);
            assert!(
                (0..100).any(|_| {
                    map.tick();
                    map.unit(t).unwrap().thrown()
                }),
                "hit and thrown"
            );
            // One hit only: `a`'s own reload (~27-28 turns) can otherwise land again while `t` is still in its own
            // ground-recovery grace period (`unit::settle_ticks`) and knock it right back down - a real possibility
            // this fix introduces, not a bug, but not what this test is about (retaliation triggering at all).
            map.apply(&Command::OrderUnit {
                player: TribeId::Blue,
                unit: a,
                order: Order::Stop,
            });
            let fired_back = (0..200).any(|_| {
                map.tick();
                life(&map, t) < full && matches!(map.unit(t).map(|u| u.action), Some(Action::Attacking { target: Target::Unit(x), .. } | Action::Throwing { target: Target::Unit(x), .. }) if x == a)
            });
            assert!(fired_back, "walking: {walking}");
        }
    }

    #[test]
    fn the_same_seed_gives_the_same_bolts() {
        let run = || {
            let (mut map, _, _) = duel(UnitKind::Warrior, 5);
            map.run(Ticks::new(80));
            (map.units, map.bolts, map.rng)
        };
        assert_eq!(run(), run());
    }
}
