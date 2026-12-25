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
    /// Who was seen: a new sighting of someone else moves the alert, its own never renews it.
    #[serde(default)]
    pub unit: Option<UnitId>,
}

/// A tower's coverage radius, cells, from its occupant's `R` and the ground height `h` it stands on (0..1024):
/// `R + floor(h R / 2048)`, so at most 1.5 R.
pub fn coverage_radius(r: i32, h: i32) -> i32 {
    r + h.clamp(0, 1024) * r / 2048
}

/// A manned drum tower and what it covers: the cells less than `radius` + 1 from `cell`, a disc (rev/ui.md "Alerts,
/// group numbers and tower coverage" [exe]).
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
        dx * dx + dz * dz < (self.radius + 1) * (self.radius + 1)
    }
}

/// Whether someone doing `action` answers a call to arms: idle, housed, working, walking, worshipping a totem; not
/// attacking, preaching, praying at a vault, nor busy (rev/ui.md "Call to arms: who answers").
fn answers(action: &Action) -> bool {
    action.can_take_orders()
        && !matches!(
            action,
            Action::Attacking { .. }
                | Action::Hacking { .. }
                | Action::BreakingIn { .. }
                | Action::Arson { .. }
                | Action::Preaching(_)
                | Action::Worshipping {
                    at: crate::unit::WorshipAt::Vault { .. }
                }
        )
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

    /// The alert under way: `ALERT_FOR` turns, over early once the one seen is gone, dead or fighting.
    pub fn tower_alert(&self) -> Option<TowerAlert> {
        self.tower_alert.filter(|a| {
            (self.now.since(a.at) as u32) < ALERT_FOR.get()
                && a.unit.is_none_or(|id| {
                    self.unit(id).is_some_and(|u| {
                        u.is_alive()
                            && !matches!(
                                self.linked(u),
                                Some(
                                    crate::coordinator::Link::Melee(_)
                                        | crate::coordinator::Link::Challenge(_)
                                )
                            )
                    })
                })
        })
    }

    /// The turn's look at the people in the local player's coverage: the last enemy found is the alert [guess: over
    /// the one before], unless it is the one the alert already holds (rev/ui.md "Alerts, group numbers and tower
    /// coverage"). A spy passing for one of the player's own is seen by a spy's tower only.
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
        let held = self.tower_alert().and_then(|a| a.unit);
        if let Some(u) = self.units.iter().rfind(seen).filter(|u| Some(u.id) != held) {
            self.tower_alert = Some(TowerAlert {
                cell: u.cell(),
                at: self.now,
                unit: Some(u.id),
            });
        }
    }

    /// Around each of `tribe`'s towers with a warrior up it, once it covers an enemy: the tribe's people there go for
    /// a fight by its door, each the enemy nearest itself (rev/ui.md "Call to arms: who answers", "How far they look"
    /// [exe]): everyone on a covered cell, the shaman too but not the tower's own, and the people of a hut standing on
    /// one, out of it; whatever they were doing, unless attacking, preaching, praying at a vault or busy (fighting,
    /// burning, thrown...). Someone with nobody to fight there is left at what it does [ours: the original drops its
    /// order all the same].
    pub(crate) fn call_to_arms(&mut self, tribe: TribeId) {
        let size = self.terrain.size() as i32;
        for tower in self.coverages(tribe) {
            if tower.lookout != UnitKind::Warrior {
                continue;
            }
            let covered = |t: &Unit| tower.covers(t.cell(), size);
            if !self
                .units
                .iter()
                .any(|t| self.called_at(tribe, t) && covered(t))
            {
                continue;
            }
            let Some(door) = self.building(tower.tower).map(|b| b.door()) else {
                continue;
            };
            let near: Vec<UnitId> = self
                .units
                .iter()
                .filter(|t| {
                    self.called_at(tribe, t) && by_the_door(t.cell(), door, tower.radius, size)
                })
                .map(|t| t.id)
                .collect();
            for i in 0..self.units.len() {
                let u = &self.units[i];
                let housed = u
                    .inside
                    .and_then(|x| self.building(x.building))
                    .filter(|b| {
                        matches!(b.kind, BuildingKind::Hut { .. })
                            && b.walled_cells(size).iter().any(|&c| tower.covers(c, size))
                    });
                let here = if u.inside.is_some() {
                    housed.is_some()
                } else {
                    u.aboard.is_none() && tower.covers(u.cell(), size)
                };
                if u.owner != tribe || !u.is_alive() || !here || !answers(&u.action) || u.locked() {
                    continue;
                }
                let enemy = near
                    .iter()
                    .filter_map(|&t| self.unit(t))
                    .filter(|t| may_attack(u, t))
                    .min_by_key(|t| (crate::map::torus_dist2((u.x, u.z), (t.x, t.z)), t.id))
                    .map(|t| t.id);
                if let Some(enemy) = enemy {
                    if housed.is_some() {
                        self.units[i].inside = None;
                    }
                    self.go_attack(i, Target::Unit(enemy));
                }
            }
        }
    }

    /// Whether `t` is someone `tribe` may be called to fight.
    fn called_at(&self, tribe: TribeId, t: &Unit) -> bool {
        t.is_alive()
            && t.owner.tribe().is_some_and(|o| o != tribe)
            && t.kind.stats().fights
            && t.inside.is_none()
            && !self.tribes.allied(tribe, t.owner)
            && !t.statuses.invisible.is_on()
            && !t.fools(tribe)
            && !t.locked()
    }
}

/// Whether `cell` is where a call to arms looks for a fight: the square of cells round the tower's `door`, 2 less each
/// way than its coverage radius (rev/ui.md "How far they look" [exe]).
fn by_the_door(cell: (i32, i32), door: (u16, u16), radius: i32, size: i32) -> bool {
    let d = |a: i32, b: i32| ((a - b + size / 2).rem_euclid(size) - size / 2).abs();
    let door = (crate::unit::cell_of(door.0), crate::unit::cell_of(door.1));
    d(cell.0, door.0).max(d(cell.1, door.1)) <= radius - 2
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
    fn the_one_seen_never_renews_its_alert_which_ends_when_it_is_gone() {
        let (mut map, cover) = watched(UnitKind::Brave);
        let enemy = map.spawn(TribeId::Red, UnitKind::Brave, at(&cover, 1)).id;
        let look = |map: &mut GameMap, turns: u32| {
            for _ in 0..turns {
                map.now = map.now.next();
                map.tend_tower_alert();
            }
        };
        look(&mut map, 16);
        let first = map.tower_alert().expect("seen").at;
        let left = ALERT_FOR.get() - 1 - map.now.since(first) as u32;
        look(&mut map, left);
        assert_eq!(map.tower_alert().unwrap().at, first, "not renewed while up");
        map.units.retain(|u| u.id != enemy);
        assert_eq!(map.tower_alert(), None, "ends when it is gone");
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

    #[test]
    fn those_called_to_arms_each_take_the_enemy_nearest_them_by_the_door() {
        let (mut map, cover) = watched(UnitKind::Warrior);
        let ours: Vec<UnitId> = [-3, 3]
            .map(|dx| map.spawn(TribeId::Blue, UnitKind::Brave, at(&cover, dx)).id)
            .into();
        let theirs: Vec<UnitId> = [-4, 4]
            .map(|dx| map.spawn(TribeId::Red, UnitKind::Brave, at(&cover, dx)).id)
            .into();
        map.call_to_arms(TribeId::Blue);
        for (o, t) in ours.iter().zip(&theirs) {
            assert!(map.unit(*o).unwrap().attacks(Target::Unit(*t)));
        }
        let door = map.building(cover.tower).unwrap().door();
        let c = (crate::unit::cell_of(door.0), crate::unit::cell_of(door.1));
        assert!(by_the_door((c.0 + 5, c.1 - 5), door, 7, 128));
        assert!(!by_the_door((c.0 + 6, c.1), door, 7, 128));
    }

    #[test]
    fn the_coverage_disc_reaches_its_radius_and_not_one_more() {
        let c = Coverage {
            tower: crate::id::Id::from_raw(1),
            cell: (10, 10),
            radius: 3,
            lookout: UnitKind::Warrior,
        };
        assert!(c.covers((13, 10), 128));
        assert!(c.covers((13, 11), 128), "9 + 1 < 16");
        assert!(!c.covers((14, 10), 128));
        assert!(!c.covers((13, 13), 128), "18 >= 16");
    }

    #[test]
    fn the_shaman_worshippers_and_hut_people_answer_a_call_to_arms() {
        let (mut map, cover) = watched(UnitKind::Warrior);
        let enemy = map.spawn(TribeId::Red, UnitKind::Brave, at(&cover, -3)).id;
        let shaman = map.spawn(TribeId::Blue, UnitKind::Shaman, at(&cover, 2)).id;
        let corner = at(&cover, 3);
        let hut = map.add_building(Building::new(
            BuildingKind::Hut { size: 1 },
            TribeId::Blue,
            corner.0,
            corner.1,
            0,
        ));
        let door = map.building(hut).unwrap().door();
        let housed = map.spawn(TribeId::Blue, UnitKind::Brave, door).id;
        map.unit_mut(housed).unwrap().inside = Some(crate::unit::Inside {
            building: hut,
            door,
        });
        let lookout = map
            .units
            .iter()
            .find(|u| u.inside.is_some_and(|i| i.building == cover.tower))
            .unwrap()
            .id;
        map.apply(&Command::CallToArms {
            player: TribeId::Blue,
        });
        let attacks = |id| map.unit(id).unwrap().attacks(Target::Unit(enemy));
        assert!(attacks(shaman), "the shaman");
        assert!(attacks(housed), "out of the hut");
        assert!(map.unit(housed).unwrap().inside.is_none());
        assert!(!attacks(lookout), "not the tower's warrior");
    }
}
