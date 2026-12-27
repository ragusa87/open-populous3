//! A computer shaman stationed at a point (`STATE_SPELL_DEFENCE x z ON`, rev/buildings.md "Training speed and shaman
//! stationing"): each turn the search looks at one of 9 cells round the point for an own finished drum tower she can
//! reach, and she goes in; with none, she walks to the first reachable of the 9 and stays. The search restarts every
//! `RESTART` turns.

use crate::building::{BuildingKind, Stage};
use crate::command::Command;
use crate::map::GameMap;
use crate::time::Every;
use crate::tribes::TribeId;
use crate::unit::{Order, UnitId};
use pop3_format::WORLD_UNITS_PER_CELL;

/// How often the search starts again from the point's own cell [exe].
pub const RESTART: Every = Every::new(256);

/// The cells searched, one a turn: the point's own, then the square round it [exe: a square spiral; its start and
/// direction are a guess].
const SPIRAL: [(i32, i32); 9] = [
    (0, 0),
    (1, 0),
    (1, 1),
    (0, 1),
    (-1, 1),
    (-1, 0),
    (-1, -1),
    (0, -1),
    (1, -1),
];

/// Where a tribe's shaman is stationed and how far this round's search has got.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Station {
    cell: (i32, i32),
    /// The next `SPIRAL` cell to look at; `SPIRAL.len()` once she has been sent somewhere this round.
    step: u8,
}

impl Station {
    pub fn new(cell: (i32, i32)) -> Self {
        Station { cell, step: 0 }
    }

    fn settled(self) -> bool {
        self.step as usize >= SPIRAL.len()
    }

    fn cell_at(self, k: usize, size: i32) -> (i32, i32) {
        let (dx, dz) = SPIRAL[k];
        (
            (self.cell.0 + dx).rem_euclid(size),
            (self.cell.1 + dz).rem_euclid(size),
        )
    }
}

fn centre((x, z): (i32, i32)) -> (u16, u16) {
    let c = |v: i32| (v * WORLD_UNITS_PER_CELL as i32 + WORLD_UNITS_PER_CELL as i32 / 2) as u16;
    (c(x), c(z))
}

impl GameMap {
    /// Each computer tribe with `STATE_SPELL_DEFENCE` on and its shaman free (`ai_free_shaman`): one step of its
    /// station search, paused while its get-wildmen task runs (`ai_marker::WildHunt`).
    pub(crate) fn tend_ai_stations(&mut self) {
        let restart = RESTART.fires(self.now, 0);
        for i in 0..self.ai.len() {
            if restart && let Some(s) = self.ai[i].station.as_mut() {
                s.step = 0;
            }
            let owner = self.ai[i].owner;
            let Some(station) = self.ai[i].station.filter(|s| {
                !s.settled()
                    && self.ai[i].state(crate::ai::state::SPELL_DEFENCE)
                    && self.ai[i].wild_hunt.is_none()
            }) else {
                continue;
            };
            let Some(shaman) = self
                .ai_free_shaman(owner)
                .and_then(|_| self.shaman_of(owner))
                .map(|s| (s.id, s.cell()))
            else {
                continue;
            };
            let step = self.station_step(owner, shaman, station);
            if let Some(s) = self.ai[i].station.as_mut() {
                s.step = step;
            }
        }
    }

    /// Looks at the station's current cell: an own finished drum tower there she can reach, she goes in (the first
    /// occupant out if it is full); past the last cell with none found, she walks to the first reachable one. Returns
    /// the next step.
    fn station_step(
        &mut self,
        owner: TribeId,
        (shaman, from): (UnitId, (i32, i32)),
        s: Station,
    ) -> u8 {
        let size = self.terrain.size() as i32;
        let cell = s.cell_at(s.step as usize, size);
        let tower = self
            .buildings
            .iter()
            .find(|b| {
                b.owner == owner
                    && b.kind == BuildingKind::DrumTower
                    && b.stage() == Stage::Built
                    && b.covers(centre(cell), 0)
            })
            .map(|b| (b.id, (b.x, b.z), b.door(), b.kind.capacity() as usize));
        let done = SPIRAL.len() as u8;
        if let Some((id, site, door, capacity)) = tower {
            let inside = self.unit(shaman).is_some_and(|u| {
                u.inside.is_some_and(|i| i.building == id) || u.heading_into() == Some(id)
            });
            if inside {
                return done;
            }
            if self.gets_to(shaman, door) {
                if self.people_inside(id) >= capacity {
                    self.eject(owner, id);
                }
                self.apply(&Command::OrderUnit {
                    player: owner,
                    unit: shaman,
                    order: Order::Enter { site },
                });
                return done;
            }
        }
        if s.step as usize + 1 < SPIRAL.len() {
            return s.step + 1;
        }
        if let Some(stand) = (0..SPIRAL.len())
            .map(|k| s.cell_at(k, size))
            .find(|&c| c == from || self.gets_to(shaman, centre(c)))
            && stand != from
        {
            let (x, z) = centre(stand);
            self.apply(&Command::OrderUnit {
                player: owner,
                unit: shaman,
                order: Order::MoveTo { x, z },
            });
        }
        done
    }

    fn gets_to(&self, shaman: UnitId, to: (u16, u16)) -> bool {
        self.unit(shaman).is_some_and(|u| self.on_foot_to(u, to))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::{NativeAi, state};
    use crate::building::Building;
    use crate::site::ReincarnationSite;
    use crate::terrain::Heightmap;
    use crate::time::Ticks;
    use crate::unit::UnitKind;

    fn red_map() -> (GameMap, UnitId) {
        let mut terrain = Heightmap::new(32);
        for z in 0..32 {
            for x in 0..32 {
                terrain.set(x, z, 100);
            }
        }
        let mut map = GameMap::bare(
            "t",
            terrain,
            vec![ReincarnationSite::at_cell(TribeId::Red, (10, 10), 100)],
        );
        map.ai.push(NativeAi::new(TribeId::Red));
        let her = map
            .spawn(
                TribeId::Red,
                UnitKind::Shaman,
                (10 * 512 + 256, 10 * 512 + 256),
            )
            .id;
        (map, her)
    }

    fn station(map: &mut GameMap, cell: (i32, i32), on: bool) {
        map.ai_set_spell_defence(TribeId::Red, centre(cell), on);
    }

    fn her_cell(map: &GameMap, her: UnitId) -> (i32, i32) {
        map.unit(her).unwrap().cell()
    }

    #[test]
    fn with_no_tower_she_walks_to_the_point_and_stays() {
        let (mut map, her) = red_map();
        station(&mut map, (20, 12), true);
        map.run(Ticks::new(300));
        assert_eq!(her_cell(&map, her), (20, 12));
    }

    #[test]
    fn a_point_across_the_water_leaves_her_home() {
        let (mut map, her) = red_map();
        for z in 0..32 {
            for x in (14..18).chain(26..30) {
                map.terrain.set(x, z, 0);
            }
        }
        station(&mut map, (22, 12), true);
        map.run(Ticks::new(300));
        assert_eq!(her_cell(&map, her), (10, 10));
    }

    #[test]
    fn switched_off_she_stays_home() {
        let (mut map, her) = red_map();
        station(&mut map, (20, 12), false);
        map.run(Ticks::new(300));
        assert_eq!(her_cell(&map, her), (10, 10));
    }

    #[test]
    fn she_goes_into_an_own_finished_drum_tower_next_to_the_point() {
        let (mut map, her) = red_map();
        let tower = map.add_building(Building::new(
            BuildingKind::DrumTower,
            TribeId::Red,
            21 * 512 + 256,
            12 * 512 + 256,
            0,
        ));
        station(&mut map, (20, 12), true);
        map.run(Ticks::new(400));
        assert_eq!(
            map.unit(her).unwrap().inside.map(|i| i.building),
            Some(tower)
        );
    }

    #[test]
    fn the_search_restarts_and_brings_her_back() {
        let (mut map, her) = red_map();
        station(&mut map, (20, 12), true);
        map.run(Ticks::new(300));
        map.apply(&Command::OrderUnit {
            player: TribeId::Red,
            unit: her,
            order: Order::MoveTo {
                x: 10 * 512 + 256,
                z: 10 * 512 + 256,
            },
        });
        map.run(Ticks::new(RESTART.period() + 200));
        assert_eq!(her_cell(&map, her), (20, 12));
        assert!(map.ai[0].state(state::SPELL_DEFENCE));
    }
}
