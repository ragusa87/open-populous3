//! `STATE_HOUSE_A_PERSON`, native task 3 (rev/ai.md "Wood, housing, converts and spare defenders (tasks 1, 3, 5,
//! 15)" [exe]): on the goal sweep, one person is put into a hut, or a lone one moved to a fuller hut nearby.
//! Independent of every tribe's own idle hut search (`tend_auto_housing`).

use crate::ai::state;
use crate::building::{BuildingId, BuildingKind, Stage};
use crate::command::Command;
use crate::map::GameMap;
use crate::tribes::TribeId;
use crate::unit::{Order, Unit, UnitId, UnitKind};

/// How near a small or medium hut must be (squared cells) to be preferred.
pub const NEAR_HUT: i32 = 100;

/// A hut that could take one more: its id, place in the building list, size, free places and squared cell distance.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HutRoom {
    pub id: BuildingId,
    pub size: u8,
    pub free: usize,
    pub d2: i32,
}

/// The hut task 3 takes for someone, among `huts` with room in the tribe's building order: the last small or medium
/// one within `NEAR_HUT` with exactly one place left; else the nearest small or medium one within it (ties: the
/// later); else the last of any size.
pub fn pick_hut(huts: &[HutRoom]) -> Option<BuildingId> {
    let small = |h: &&HutRoom| h.size < 3 && h.d2 <= NEAR_HUT;
    huts.iter()
        .rev()
        .filter(small)
        .find(|h| h.free == 1)
        .or_else(|| {
            huts.iter()
                .filter(small)
                .fold(None, |best: Option<&HutRoom>, h| match best {
                    Some(b) if b.d2 < h.d2 => Some(b),
                    _ => Some(h),
                })
        })
        .or_else(|| huts.last())
        .map(|h| h.id)
}

impl GameMap {
    /// The tribe's finished huts with room, as seen from `at`, a walk away from it [ours: the original's check, if any,
    /// is not traced].
    fn huts_with_room(&self, owner: TribeId, at: (u16, u16)) -> Vec<HutRoom> {
        let cell = (crate::unit::cell_of(at.0), crate::unit::cell_of(at.1));
        let size = self.terrain.size() as i32;
        let d = |a: i32, b: i32| (a - b).rem_euclid(size).min((b - a).rem_euclid(size));
        self.buildings
            .iter()
            .filter(|b| b.owner == owner && b.stage() == Stage::Built)
            .filter(|b| matches!(b.kind, BuildingKind::Hut { .. }) && self.walk_leads_in(at, b))
            .filter_map(|b| {
                let BuildingKind::Hut { size: s } = b.kind else {
                    return None;
                };
                let free = (b.kind.capacity() as usize).saturating_sub(self.people_inside(b.id));
                let (x, z) = b.centre();
                let (dx, dz) = (
                    d(crate::unit::cell_of(x), cell.0),
                    d(crate::unit::cell_of(z), cell.1),
                );
                (free > 0).then_some(HutRoom {
                    id: b.id,
                    size: s,
                    free,
                    d2: dx * dx + dz * dz,
                })
            })
            .collect()
    }

    /// Whether a walk leads from `from` to the very door of `b`.
    pub(crate) fn walk_leads_in(&self, from: (u16, u16), b: &crate::building::Building) -> bool {
        self.walk_leads_to(from, b.door())
    }

    /// Whether a walk leads from `from` to the very point `to`.
    pub(crate) fn walk_leads_to(&self, from: (u16, u16), to: (u16, u16)) -> bool {
        self.regions.points_joined(&self.ground(), from, to)
    }

    /// Where `u` sets off from: its place, or the door of the building it is in.
    pub(crate) fn sets_off_from(u: &Unit) -> (u16, u16) {
        u.inside.map_or((u.x, u.z), |i| i.door)
    }

    /// Task 3's person: the first homeless one at rest with a hut to walk to (not the shaman, a ghost, someone at work or aboard, or a standing guard); with
    /// none, the first housed in a hut who is alone there or in a large hut.
    fn person_to_house(&self, owner: TribeId) -> Option<UnitId> {
        let ours = |u: &Unit| {
            u.owner == owner && u.is_person() && !u.statuses.ghost && u.kind != UnitKind::Shaman
        };
        self.units
            .iter()
            .find(|u| {
                ours(u)
                    && u.inside.is_none()
                    && u.aboard.is_none()
                    && u.work.is_none()
                    && u.post().is_none()
                    && u.is_free()
                    && !self.huts_with_room(owner, (u.x, u.z)).is_empty()
            })
            .or_else(|| {
                self.units.iter().find(|u| {
                    ours(u)
                        && u.post().is_none()
                        && u.inside.is_some_and(|i| {
                            self.building(i.building).is_some_and(|b| match b.kind {
                                BuildingKind::Hut { size } => {
                                    size == 3 || self.people_inside(b.id) == 1
                                }
                                _ => false,
                            })
                        })
                })
            })
            .map(|u| u.id)
    }

    /// `STATE_HOUSE_A_PERSON`, one sweep: the person (`person_to_house`) goes into the hut `pick_hut` takes, unless it
    /// is the one it is in; whether one was sent.
    pub(crate) fn ai_house_a_person(&mut self, owner: TribeId) -> bool {
        if !self.ai_state(owner, state::HOUSE_A_PERSON) {
            return false;
        }
        let Some(id) = self.person_to_house(owner) else {
            return false;
        };
        let Some(u) = self.unit(id) else {
            return false;
        };
        let (from, current) = (Self::sets_off_from(u), u.inside.map(|i| i.building));
        let Some(hut) = pick_hut(&self.huts_with_room(owner, from)) else {
            return false;
        };
        if current == Some(hut) {
            return false;
        }
        let Some(site) = self.building(hut).map(|b| (b.x, b.z)) else {
            return false;
        };
        self.ai_bring_out(id);
        self.apply(&Command::OrderUnit {
            player: owner,
            unit: id,
            order: Order::Enter { site },
        });
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::NativeAi;
    use crate::building::Building;
    use crate::site::ReincarnationSite;
    use crate::terrain::Heightmap;
    use crate::time::Ticks;

    fn room(id: u32, size: u8, free: usize, d2: i32) -> HutRoom {
        HutRoom {
            id: BuildingId::from_raw(id),
            size,
            free,
            d2,
        }
    }

    #[test]
    fn the_hut_picked_fills_a_near_small_one_first() {
        let huts = [
            room(1, 1, 2, 4),
            room(2, 2, 1, 50),
            room(3, 1, 1, 30),
            room(4, 3, 5, 1),
        ];
        assert_eq!(
            pick_hut(&huts),
            Some(BuildingId::from_raw(3)),
            "the last with one place left"
        );
        let huts = [room(1, 1, 2, 40), room(2, 2, 3, 9), room(3, 3, 5, 1)];
        assert_eq!(
            pick_hut(&huts),
            Some(BuildingId::from_raw(2)),
            "else the nearest small"
        );
        let huts = [room(1, 1, 2, 400), room(2, 3, 5, 900)];
        assert_eq!(
            pick_hut(&huts),
            Some(BuildingId::from_raw(2)),
            "else the last of any size"
        );
        assert_eq!(pick_hut(&[]), None);
    }

    #[test]
    fn a_homeless_brave_goes_into_the_hut_and_only_with_the_state_on() {
        let mut terrain = Heightmap::new(64);
        for z in 0..64 {
            for x in 0..64 {
                terrain.set(x, z, 100);
            }
        }
        let sites = vec![ReincarnationSite::at_cell(TribeId::Red, (20, 20), 100)];
        let mut map = GameMap::bare("t", terrain, sites);
        map.ai.push(NativeAi::new(TribeId::Red));
        let hut = map.add_building(Building::new(
            BuildingKind::Hut { size: 1 },
            TribeId::Red,
            24 * 512,
            20 * 512,
            0,
        ));
        let brave = map
            .spawn(TribeId::Red, UnitKind::Brave, (22 * 512, 22 * 512))
            .id;
        assert!(!map.ai_house_a_person(TribeId::Red), "off by default");
        map.ai_set_state(TribeId::Red, state::HOUSE_A_PERSON, true);
        assert!(map.ai_house_a_person(TribeId::Red));
        map.run(Ticks::new(200));
        assert!(
            map.unit(brave)
                .unwrap()
                .inside
                .is_some_and(|i| i.building == hut)
        );
        assert!(
            !map.ai_house_a_person(TribeId::Red),
            "alone in the only hut: nowhere better"
        );
    }

    #[test]
    fn whoever_the_sea_parts_from_the_huts_is_passed_over_for_the_next() {
        let mut terrain = Heightmap::new(64);
        for z in 0..64 {
            for x in 0..64 {
                // Two islands, the first person on the one without a hut.
                let land = (5..15).contains(&x) || (25..40).contains(&x);
                terrain.set(x, z, if land { 100 } else { 0 });
            }
        }
        let sites = vec![ReincarnationSite::at_cell(TribeId::Red, (30, 20), 100)];
        let mut map = GameMap::bare("t", terrain, sites);
        map.ai.push(NativeAi::new(TribeId::Red));
        map.ai_set_state(TribeId::Red, state::HOUSE_A_PERSON, true);
        map.add_building(Building::new(
            BuildingKind::Hut { size: 1 },
            TribeId::Red,
            34 * 512,
            20 * 512,
            0,
        ));
        let mut brave = |x: u16| {
            map.spawn(TribeId::Red, UnitKind::Brave, (x * 512, 22 * 512))
                .id
        };
        let (away, home) = (brave(10), brave(29));
        assert!(map.ai_house_a_person(TribeId::Red));
        assert!(map.unit(away).unwrap().is_free());
        assert!(!map.unit(home).unwrap().is_free());
    }
}
