//! Where the computer puts a building (rev/ai.md "Worker selection and building sites", task 0 [exe]): the first
//! acceptable cell on a fixed square spiral out from its home point, on the side `SET_BUILDING_DIRECTION` allows,
//! reachable on foot from home, the search spread over several calls.

use crate::building::BuildingKind;
use crate::map::GameMap;
use crate::tribes::TribeId;

/// Cells a search tries in all, and a call; a boat hut's are its own.
pub const BUDGET: u32 = 2000;
pub const PER_CALL: u32 = 40;
pub const BOAT_BUDGET: u32 = 3500;
pub const BOAT_PER_CALL: u32 = 10;
/// Route tests a call at most.
pub const ROUTES_PER_CALL: u32 = 5;

/// The cell offset at `index` on the spiral turned `turn` quarter turns: ring r is the smallest r >= 1 with
/// 4r(r + 1) > index; it starts at (-r, +r) and goes 2r steps along +x, then -z, -x and +z.
pub fn spiral(index: u32, turn: u8) -> (i32, i32) {
    let r = (1..)
        .find(|&r: &u32| 4 * r * (r + 1) > index)
        .expect("a ring");
    let side = 2 * r as i32;
    let step = (index - 4 * r * (r - 1)) as i32;
    let r = r as i32;
    let (dx, dz) = match step / side {
        0 => (-r + step, r),
        1 => (r, r - (step - side)),
        2 => (r - (step - 2 * side), -r),
        _ => (-r, -r + (step - 3 * side)),
    };
    match turn % 4 {
        0 => (dx, dz),
        1 => (dz, -dx),
        2 => (-dx, -dz),
        _ => (-dz, dx),
    }
}

/// Whether `SET_BUILDING_DIRECTION`'s `direction` lets a site lie `(dx, dz)` cells from home.
pub fn direction_allows(direction: i32, (dx, dz): (i32, i32)) -> bool {
    match direction {
        0 => true,
        1 => dz >= 0,
        2 => dz <= 0,
        3 => dx >= 0,
        4 => dx <= 0,
        5 => dz >= dx,
        6 => -dz <= dx,
        7 => -dz >= dx,
        8 => dz <= dx,
        _ => false,
    }
}

/// A computer tribe's search for a site under way.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SiteSearch {
    pub kind: BuildingKind,
    pub index: u32,
    pub turn: u8,
    /// Quarter turns, one draw for the search; a boat hut tries all four at each cell.
    pub facing: u8,
}

impl SiteSearch {
    fn budget(&self) -> (u32, u32) {
        if self.kind == BuildingKind::BoatHut {
            (BOAT_BUDGET, BOAT_PER_CALL)
        } else {
            (BUDGET, PER_CALL)
        }
    }
}

impl GameMap {
    /// One call of `owner`'s search for a site for `kind` round its home point: its plan's index once placed. None
    /// while still searching, or when the search has failed (it starts again on the next call).
    pub(crate) fn ai_search_site(&mut self, owner: TribeId, kind: BuildingKind) -> Option<usize> {
        let home = self.ai_home(owner)?;
        let i = self.ai_index(owner)?;
        let search = match self.ai[i].site_search.filter(|s| s.kind == kind) {
            Some(s) => s,
            None => {
                let random = self.ai_attr(owner, crate::ai::RANDOM_BUILD_SIDE) != 0;
                let turn = if random {
                    (self.rng.next_u32() % 4) as u8
                } else {
                    1
                };
                let facing = (self.rng.next_u32() % 4) as u8;
                SiteSearch {
                    kind,
                    index: 0,
                    turn,
                    facing,
                }
            }
        };
        let (budget, per_call) = search.budget();
        let direction = self.ai[i].building_direction;
        let size = self.terrain.size() as i32;
        let home_cell = (crate::unit::cell_of(home.0), crate::unit::cell_of(home.1));
        let mut index = search.index;
        let mut routes = 0;
        let mut found = None;
        for _ in 0..per_call {
            if index >= budget || routes >= ROUTES_PER_CALL {
                break;
            }
            let d = spiral(index, search.turn);
            index += 1;
            if !direction_allows(direction, d) {
                continue;
            }
            let cell = (
                (home_cell.0 + d.0).rem_euclid(size),
                (home_cell.1 + d.1).rem_euclid(size),
            );
            let at = ((cell.0 * 512) as u16, (cell.1 * 512) as u16);
            let facings: Vec<u8> = if kind == BuildingKind::BoatHut {
                (0..4).collect()
            } else {
                vec![search.facing]
            };
            let Some(facing) = facings.into_iter().find(|&f| {
                let b = crate::building::Building::placed(
                    kind,
                    owner,
                    at.0,
                    at.1,
                    f * 2,
                    &self.terrain,
                );
                crate::placement::can_plan(self, &b)
            }) else {
                continue;
            };
            routes += 1;
            let centre = (at.0 + 256, at.1 + 256);
            if crate::path::route(
                &self.ground(),
                crate::path::Mobility::Walk,
                home,
                centre,
                false,
            )
            .is_none()
            {
                continue;
            }
            found = self.place_building(owner, kind, at, facing * 2);
            if found.is_some() {
                break;
            }
        }
        self.ai[i].site_search =
            (found.is_none() && index < budget).then_some(SiteSearch { index, ..search });
        found.and_then(|id| self.building_index(id))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_spiral_walks_each_ring_from_its_corner() {
        let ring1: Vec<_> = (0..8).map(|k| spiral(k, 0)).collect();
        assert_eq!(
            ring1,
            [
                (-1, 1),
                (0, 1),
                (1, 1),
                (1, 0),
                (1, -1),
                (0, -1),
                (-1, -1),
                (-1, 0)
            ]
        );
        assert_eq!(spiral(8, 0), (-2, 2), "ring 2 from its own corner");
        assert_eq!(spiral(0, 1), (1, 1), "turned a quarter: (dz, -dx)");
        assert_eq!(spiral(0, 2), (1, -1));
        let ring = |i: u32| {
            let (x, z) = spiral(i, 0);
            x.abs().max(z.abs())
        };
        assert_eq!(ring(BUDGET - 1), 22, "2000 cells: 22 rings");
        assert_eq!(ring(BOAT_BUDGET - 1), 30);
    }

    #[test]
    fn the_building_direction_keeps_sites_on_one_side() {
        assert!(direction_allows(0, (-5, -5)));
        assert!(direction_allows(1, (0, 3)) && !direction_allows(1, (0, -1)));
        assert!(direction_allows(4, (-2, 9)) && !direction_allows(4, (1, 0)));
        assert!(direction_allows(5, (1, 2)) && !direction_allows(5, (2, 1)));
        assert!(!direction_allows(9, (0, 0)), "other values: nowhere");
    }
}
