//! What a manned drum tower watches over (rev/ui.md "Alerts, group numbers and tower coverage", "Watchtower sentry
//! scan and alarm"): the alert of an enemy standing in the local player's coverage, and the call to arms (`B`, the
//! scripts' `CALL_TO_ARMS`) that sends the people around a warrior's tower at an enemy there.

use crate::attack::may_attack;
use crate::building::{Building, BuildingId, BuildingKind, Stage};
use crate::map::GameMap;
use crate::time::{Every, Tick, Ticks};
use crate::tribes::TribeId;
use crate::unit::{Action, Target, Unit, UnitId, UnitKind};
use pop3_format::WORLD_UNITS_PER_CELL;

/// Each person is looked at this often, on its own turn.
const LOOK_EVERY: Every = Every::new(16);
/// How long an alert lasts.
pub const ALERT_FOR: Ticks = Ticks::new(96);

/// The player the alert is for.
const LOCAL: TribeId = TribeId::Blue;

/// An enemy was seen in the local player's coverage.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct TowerAlert {
    pub cell: (i32, i32),
    pub at: Tick,
}

/// A tower's coverage radius, cells, from its occupant's `R` and the ground height `h` it stands on (0..1024):
/// `R + floor(h R / 2048)`, so at most 1.5 R.
pub fn coverage_radius(r: i32, h: i32) -> i32 {
    r + h.clamp(0, 1024) * r / 2048
}

/// A manned drum tower and what it covers: the cells within `radius` of `cell`, as a disc [guess: the shape].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Coverage {
    pub tower: BuildingId,
    pub cell: (i32, i32),
    pub radius: i32,
    /// Its first occupant's kind.
    pub lookout: UnitKind,
}

impl Coverage {
    /// Whether it covers `cell`, on a map of `size` cells.
    pub fn covers(&self, cell: (i32, i32), size: i32) -> bool {
        let d = |a: i32, b: i32| (a - b + size / 2).rem_euclid(size) - size / 2;
        let (dx, dz) = (d(cell.0, self.cell.0), d(cell.1, self.cell.1));
        dx * dx + dz * dz <= self.radius * self.radius
    }
}

impl GameMap {
    /// What the finished drum tower `b` covers; None when nobody who watches is in it.
    pub fn coverage(&self, b: &Building) -> Option<Coverage> {
        if b.kind != BuildingKind::DrumTower || b.stage() != Stage::Built {
            return None;
        }
        let lookout = self
            .units
            .iter()
            .find(|u| u.is_alive() && u.inside.as_ref().is_some_and(|i| i.building == b.id))?
            .kind;
        let (x, z) = b.centre();
        let h = self
            .terrain
            .height_at(x as u32, z as u32, WORLD_UNITS_PER_CELL);
        let cell = WORLD_UNITS_PER_CELL as i32;
        Some(Coverage {
            tower: b.id,
            cell: (x as i32 / cell, z as i32 / cell),
            radius: coverage_radius(self.balance.detection.radius(lookout)? as i32, h),
            lookout,
        })
    }

    fn coverages(&self, tribe: TribeId) -> Vec<Coverage> {
        self.buildings
            .iter()
            .filter(|b| b.owner == tribe)
            .filter_map(|b| self.coverage(b))
            .collect()
    }

    /// The alert under way.
    pub fn tower_alert(&self) -> Option<TowerAlert> {
        self.tower_alert
            .filter(|a| (self.now.since(a.at) as u32) < ALERT_FOR.get())
    }

    /// The turn's look at the people in the local player's coverage: the last enemy found is the alert [guess: over
    /// the one before]. A spy passing for one of the player's own is seen by a spy's tower only.
    pub(crate) fn tend_tower_alert(&mut self) {
        if self.tutorial {
            return;
        }
        let towers = self.coverages(LOCAL);
        if towers.is_empty() {
            return;
        }
        let size = self.terrain.size() as i32;
        let seen = |u: &&Unit| {
            LOOK_EVERY.fires(self.now, u.id.raw())
                && u.is_alive()
                && u.owner.tribe().is_some_and(|t| t != LOCAL)
                && !self.tribes.allied(LOCAL, u.owner)
                && !u.statuses.invisible.is_on()
                && towers.iter().any(|t| {
                    t.covers(u.cell(), size) && (!u.fools(LOCAL) || t.lookout == UnitKind::Spy)
                })
        };
        if let Some(cell) = self.units.iter().filter(seen).last().map(Unit::cell) {
            self.tower_alert = Some(TowerAlert { cell, at: self.now });
        }
    }

    /// Around each of `tribe`'s towers with a warrior up it: the nearest enemy it covers, and every one of the
    /// tribe's people there sent at it, workers too, but those already fighting, preaching or praying [guess: who is
    /// left out].
    pub(crate) fn call_to_arms(&mut self, tribe: TribeId) {
        let size = self.terrain.size() as i32;
        for tower in self.coverages(tribe) {
            if tower.lookout != UnitKind::Warrior {
                continue;
            }
            let Some(enemy) = self.enemy_covered(tribe, &tower) else {
                continue;
            };
            for i in 0..self.units.len() {
                let u = &self.units[i];
                if u.owner == tribe
                    && u.is_alive()
                    && u.kind != UnitKind::Shaman
                    && u.inside.is_none()
                    && u.aboard.is_none()
                    && u.action.can_take_orders()
                    && !u.locked()
                    && !matches!(
                        u.action,
                        Action::Attacking { .. }
                            | Action::Worshipping { .. }
                            | Action::Preaching(_)
                    )
                    && tower.covers(u.cell(), size)
                    && self.unit(enemy).is_some_and(|t| may_attack(u, t))
                {
                    self.go_attack(i, Target::Unit(enemy));
                }
            }
        }
    }

    /// The enemy nearest `tower` among those it covers and may be fought, the lowest id on a tie.
    fn enemy_covered(&self, tribe: TribeId, tower: &Coverage) -> Option<UnitId> {
        let size = self.terrain.size() as i32;
        let d = |a: i32, b: i32| (a - b + size / 2).rem_euclid(size) - size / 2;
        self.units
            .iter()
            .filter(|t| {
                t.is_alive()
                    && t.owner.tribe().is_some_and(|o| o != tribe)
                    && t.kind.stats().fights
                    && t.inside.is_none()
                    && !self.tribes.allied(tribe, t.owner)
                    && !t.statuses.invisible.is_on()
                    && !t.fools(tribe)
                    && !t.locked()
                    && tower.covers(t.cell(), size)
            })
            .min_by_key(|t| {
                let c = t.cell();
                (
                    d(c.0, tower.cell.0).pow(2) + d(c.1, tower.cell.1).pow(2),
                    t.id,
                )
            })
            .map(|t| t.id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::command::Command;

    /// A flat map with a drum tower of blue's manned by a `lookout`, its cell, and its coverage.
    fn watched(lookout: UnitKind) -> (GameMap, Coverage) {
        let mut map = GameMap::sandbox_buildings();
        map.units.clear();
        map.buildings.clear();
        let corner = (60 * 512, 60 * 512);
        let b = Building::new(
            BuildingKind::DrumTower,
            TribeId::Blue,
            corner.0,
            corner.1,
            0,
        );
        let tower = map.add_building(b);
        let door = map.building(tower).unwrap().door();
        let who = map.spawn(TribeId::Blue, lookout, door).id;
        map.unit_mut(who).unwrap().inside = Some(crate::unit::Inside {
            building: tower,
            door,
        });
        let cover = map.coverage(map.building(tower).unwrap()).unwrap();
        (map, cover)
    }

    fn at(c: &Coverage, dx: i32) -> (u16, u16) {
        (
            ((c.cell.0 + dx) * 512 + 256) as u16,
            (c.cell.1 * 512 + 256) as u16,
        )
    }

    #[test]
    fn an_enemy_in_a_towers_coverage_raises_an_alert_for_96_turns() {
        let (mut map, cover) = watched(UnitKind::Brave);
        let enemy = map
            .spawn(TribeId::Red, UnitKind::Brave, at(&cover, cover.radius + 1))
            .id;
        let look = |map: &mut GameMap| {
            for _ in 0..16 {
                map.now = map.now.next();
                map.tend_tower_alert();
            }
        };
        look(&mut map);
        assert_eq!(map.tower_alert(), None, "out of its coverage");
        let u = map.unit_mut(enemy).unwrap();
        (u.x, u.z) = at(&cover, cover.radius);
        look(&mut map);
        let seen = map.tower_alert().expect("seen");
        assert_eq!(seen.cell, (cover.cell.0 + cover.radius, cover.cell.1));
        map.units.retain(|u| u.id != enemy);
        for _ in 0..ALERT_FOR.get() {
            map.now = map.now.next();
        }
        assert_eq!(map.tower_alert(), None, "over");
    }

    #[test]
    fn a_disguised_spy_is_seen_by_a_spys_tower_only() {
        for (lookout, sees) in [(UnitKind::Brave, false), (UnitKind::Spy, true)] {
            let (mut map, cover) = watched(lookout);
            let spy = map.spawn(TribeId::Red, UnitKind::Spy, at(&cover, 2)).id;
            map.unit_mut(spy).unwrap().statuses.disguise =
                Some(crate::disguise::Disguise::new(TribeId::Blue, Ticks::ZERO));
            assert!(map.unit(spy).unwrap().fools(TribeId::Blue));
            for _ in 0..16 {
                map.now = map.now.next();
                map.tend_tower_alert();
            }
            assert_eq!(map.tower_alert().is_some(), sees, "{lookout:?}");
        }
    }

    #[test]
    fn a_call_to_arms_sends_the_people_round_a_warriors_tower_at_the_enemy() {
        for (lookout, goes) in [(UnitKind::Brave, false), (UnitKind::Warrior, true)] {
            let (mut map, cover) = watched(lookout);
            let near = map.spawn(TribeId::Blue, UnitKind::Brave, at(&cover, 3)).id;
            let far = map
                .spawn(TribeId::Blue, UnitKind::Brave, at(&cover, cover.radius + 3))
                .id;
            let enemy = map.spawn(TribeId::Red, UnitKind::Brave, at(&cover, -3)).id;
            map.apply(&Command::CallToArms {
                player: TribeId::Blue,
            });
            let attacks = |id| map.unit(id).unwrap().attacks(Target::Unit(enemy));
            assert_eq!(attacks(near), goes, "{lookout:?}");
            assert!(!attacks(far));
        }
    }
}
