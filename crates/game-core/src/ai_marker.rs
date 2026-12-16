//! A computer tribe's marker tasks (rev/ai.md "Rally, preach and convert at a marker (tasks 25, 11, 2)",
//! ai-scripts.md "People, buildings and orders"): `SEND_ALL_PEOPLE_TO_MARKER` rallies the whole tribe at one point
//! found round the marker.

use crate::map::GameMap;
use crate::path::Ground;
use crate::tribes::TribeId;
use crate::unit::{Action, UnitId, UnitKind};
use pop3_format::WORLD_UNITS_PER_CELL;

/// Cells tried round a marker for a rally point (task 25's 23 tries).
pub const RALLY_TRIES: usize = 23;

/// The first `n` offsets of an outward square spiral: the centre, then legs of 1, 1, 2, 2, 3, 3... cells turning
/// east, +z, west, -z [the original's turn order is not given: rev/ai.md names only an outward square spiral].
pub fn square_spiral(n: usize) -> Vec<(i32, i32)> {
    let mut out = Vec::with_capacity(n);
    let (mut x, mut z) = (0i32, 0i32);
    let mut leg = 1;
    let dirs = [(1, 0), (0, 1), (-1, 0), (0, -1)];
    let mut d = 0;
    out.push((0, 0));
    while out.len() < n {
        for _ in 0..2 {
            let (dx, dz) = dirs[d % 4];
            for _ in 0..leg {
                if out.len() >= n {
                    return out;
                }
                x += dx;
                z += dz;
                out.push((x, z));
            }
            d += 1;
        }
        leg += 1;
    }
    out
}

fn cell_of((x, z): (u16, u16)) -> (i32, i32) {
    (
        (x as u32 / WORLD_UNITS_PER_CELL) as i32,
        (z as u32 / WORLD_UNITS_PER_CELL) as i32,
    )
}

fn centre_of((cx, cz): (i32, i32), size: i32) -> (u16, u16) {
    let c = |v: i32| {
        (v.rem_euclid(size) as u32 * WORLD_UNITS_PER_CELL + WORLD_UNITS_PER_CELL / 2) as u16
    };
    (c(cx), c(cz))
}

impl GameMap {
    /// Plain walkable land for a rally point (the original's ground kind 0): no corner at sea level (not coast or
    /// sea), a quarter gentle enough to stand on, no building and nothing blocking it.
    pub(crate) fn rally_ground(&self, cell: (i32, i32)) -> bool {
        let (x, z) = cell;
        let dry = [(0, 0), (1, 0), (0, 1), (1, 1)]
            .iter()
            .all(|&(dx, dz)| !self.terrain.is_water(x + dx, z + dz));
        let ground = self.ground();
        dry && crate::walkable::any_gentle(&self.terrain, cell)
            && !ground.walled(cell)
            && ground.blocked(cell).is_none()
    }

    /// The rally point round `at`: the centre of the first cell of `RALLY_TRIES` along the square spiral round its
    /// cell that is plain walkable land (`rally_ground`).
    pub fn rally_point(&self, at: (u16, u16)) -> Option<(u16, u16)> {
        let (cx, cz) = cell_of(at);
        let size = self.terrain.size() as i32;
        square_spiral(RALLY_TRIES)
            .into_iter()
            .map(|(dx, dz)| (cx + dx, cz + dz))
            .find(|&c| self.rally_ground(c))
            .map(|c| centre_of(c, size))
    }

    /// `SEND_ALL_PEOPLE_TO_MARKER`: every living person of the tribe but the drowning and ghosts (the shaman, the
    /// busy, the housed and the boarded too) is sent to one rally point round `at` (`rally_point`; none: nobody
    /// moves). No state gate and no return: each call is one more rally. Those inside a building come out at its
    /// door first [guess: what the original's held move does to them is not traced].
    pub(crate) fn ai_send_all_to(&mut self, owner: TribeId, at: (u16, u16)) {
        let Some(point) = self.rally_point(at) else {
            return;
        };
        let people: Vec<UnitId> = self
            .units
            .iter()
            .filter(|u| {
                u.owner == owner
                    && u.is_person()
                    && !matches!(u.action, Action::Drowning { .. })
                    && u.kind != UnitKind::Wildman
            })
            .map(|u| u.id)
            .collect();
        for &id in &people {
            if let Some(i) = self.unit_index(id)
                && let Some(inside) = self.units[i].inside.take()
            {
                (self.units[i].x, self.units[i].z) = inside.door;
                self.units[i].action = Action::Idle;
            }
        }
        for command in self.move_orders(owner, &people, point) {
            self.apply(&command);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::NativeAi;
    use crate::site::ReincarnationSite;
    use crate::terrain::Heightmap;

    fn red_land() -> GameMap {
        let mut terrain = Heightmap::new(64);
        for z in 0..64 {
            for x in 0..64 {
                terrain.set(x, z, 100);
            }
        }
        let sites = vec![ReincarnationSite::at_cell(TribeId::Red, (20, 20), 100)];
        let mut map = GameMap::bare("t", terrain, sites).with_shamans();
        map.ai.push(NativeAi::new(TribeId::Red));
        map
    }

    fn moving(map: &GameMap, u: UnitId) -> bool {
        !matches!(map.unit(u).unwrap().action, Action::Idle)
    }

    #[test]
    fn the_spiral_goes_round_the_centre_ring_by_ring() {
        assert_eq!(
            square_spiral(10),
            [
                (0, 0),
                (1, 0),
                (1, 1),
                (0, 1),
                (-1, 1),
                (-1, 0),
                (-1, -1),
                (0, -1),
                (1, -1),
                (2, -1)
            ]
        );
        assert_eq!(square_spiral(RALLY_TRIES).len(), RALLY_TRIES);
        assert_eq!(square_spiral(25).last(), Some(&(2, -2)));
    }

    #[test]
    fn the_rally_point_skips_the_sea_and_coast_round_the_marker() {
        let mut map = red_land();
        for z in 29..=31 {
            for x in 29..=31 {
                map.terrain.set(x, z, 0);
            }
        }
        let point = map.rally_point((30 * 512 + 256, 30 * 512 + 256)).unwrap();
        let cell = cell_of(point);
        assert!(map.rally_ground(cell));
        assert_ne!(cell, (30, 30));
        let mut sea = red_land();
        for z in 0..64 {
            for x in 0..64 {
                sea.terrain.set(x, z, 0);
            }
        }
        assert_eq!(sea.rally_point((30 * 512, 30 * 512)), None);
    }

    #[test]
    fn everyone_rallies_the_shaman_and_the_housed_too_ghosts_do_not() {
        let mut map = red_land();
        let shaman = map.shaman_of(TribeId::Red).unwrap().id;
        let brave = map
            .spawn(TribeId::Red, UnitKind::Brave, (10 * 512, 10 * 512))
            .id;
        let ghost = map
            .spawn(TribeId::Red, UnitKind::Brave, (11 * 512, 10 * 512))
            .id;
        map.unit_mut(ghost).unwrap().statuses.ghost = true;
        let housed = map
            .spawn(TribeId::Red, UnitKind::Brave, (12 * 512, 10 * 512))
            .id;
        map.unit_mut(housed).unwrap().inside = Some(crate::unit::Inside {
            building: crate::building::BuildingId::from_raw(99),
            door: (12 * 512, 11 * 512),
        });
        let blue = map
            .spawn(TribeId::Blue, UnitKind::Brave, (13 * 512, 10 * 512))
            .id;
        map.ai_send_all_to(TribeId::Red, (40 * 512 + 256, 40 * 512 + 256));
        assert!(moving(&map, shaman) && moving(&map, brave) && moving(&map, housed));
        assert!(map.unit(housed).unwrap().inside.is_none());
        assert!(!moving(&map, ghost), "a ghost gets no order");
        assert!(!moving(&map, blue));
    }

    #[test]
    fn no_rally_point_nobody_moves() {
        let mut map = red_land();
        let brave = map
            .spawn(TribeId::Red, UnitKind::Brave, (10 * 512, 10 * 512))
            .id;
        for z in 30..50 {
            for x in 30..50 {
                map.terrain.set(x, z, 0);
            }
        }
        map.ai_send_all_to(TribeId::Red, (40 * 512, 40 * 512));
        assert!(!moving(&map, brave));
    }
}
