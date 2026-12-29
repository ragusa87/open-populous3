//! What can be done on a level's land, asked with the game's own rules, for the tests of the level: walks, bridges, room
//! to build. What stands on it counts: buildings and trees are in the way.

use game_core::balance::Balance;
use game_core::building::{Building, BuildingKind};
use game_core::cast_range::{range, within};
use game_core::map::GameMap;
use game_core::placement::can_plan;
use game_core::slots::cell_centre;
use game_core::spell_book::{SpellKind, SpellStats};
use game_core::tribes::TribeId;
use game_core::unit::is_sea;
use game_core::walkable::height_at;
use pop3_format::{Level, MAP_SIZE};

pub struct Checks {
    map: GameMap,
}

impl Checks {
    pub fn new(level: &Level) -> Self {
        let mut map = GameMap::from_level(level, "", None, Balance::ours());
        map.build_anywhere = true;
        Checks { map }
    }

    /// Whether people get from one cell to another on foot.
    pub fn walk(&self, from: (i32, i32), to: (i32, i32)) -> bool {
        self.map.walk_leads(from, to)
    }

    /// Whether a shaman gets there on foot and with Land Bridge, cast as often as it takes, over islets too; from drum
    /// towers, which reach a third further, or not.
    pub fn bridge(&self, from: (i32, i32), to: (i32, i32), towers: bool) -> bool {
        let size = MAP_SIZE as i32;
        let base = SpellStats::default_for(SpellKind::LandBridge)
            .range
            .expect("Land Bridge has a range");
        let cells = || (0..size * size).map(move |i| (i % size, i / size));
        let mut open: Vec<_> = cells().filter(|&c| self.walk(from, c)).collect();
        let mut land: Vec<_> = cells()
            .filter(|&c| !is_sea(&self.map.terrain, c) && !self.walk(from, c))
            .collect();
        while let Some(here) = open.pop() {
            if self.walk(here, to) {
                return true;
            }
            let at = cell_centre(here);
            let reach = range(base, height_at(&self.map.terrain, at), towers);
            let landed: Vec<_> = land
                .iter()
                .copied()
                .filter(|&c| within(at, cell_centre(c), reach))
                .collect();
            if landed.is_empty() {
                continue;
            }
            // The bridge ends there, and whoever crosses it goes on from there.
            land.retain(|&c| {
                let crossed = landed.contains(&c) || landed.iter().any(|&l| self.walk(l, c));
                if crossed {
                    open.push(c);
                }
                !crossed
            });
        }
        false
    }

    /// How many more buildings of `kind` fit with their middle within `radius` cells of `centre`, set down one after
    /// the other from the middle: a player who takes care fits as many.
    pub fn room(&self, kind: BuildingKind, centre: (i32, i32), radius: i32) -> usize {
        let mut map = self.map.clone();
        let mut spots: Vec<(i32, i32)> = (-radius..=radius)
            .flat_map(|z| (-radius..=radius).map(move |x| (x, z)))
            .filter(|(x, z)| x * x + z * z <= radius * radius)
            .collect();
        spots.sort_by_key(|&(x, z)| (x * x + z * z, z, x));
        let mut built = 0;
        for (x, z) in spots {
            let at = |v: i32| (v.rem_euclid(MAP_SIZE as i32) * 512) as u16;
            let (x, z) = (at(centre.0 + x), at(centre.1 + z));
            let fits = (0..4)
                .map(|quarter| Building::new(kind, TribeId::Blue, x, z, quarter * 2))
                .find(|b| can_plan(&map, b));
            if let Some(building) = fits {
                map.buildings.push(building);
                built += 1;
            }
        }
        built
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HUT: BuildingKind = BuildingKind::Hut { size: 1 };

    /// Squares of land, `half` cells round their middles, 100 high.
    fn squares(middles: &[(usize, usize, usize)]) -> Checks {
        let mut level = Level::empty();
        for &(x, z, half) in middles {
            for z in z - half..=z + half {
                for x in x - half..=x + half {
                    level.heights[z * MAP_SIZE + x] = 100;
                }
            }
        }
        Checks::new(&level)
    }

    #[test]
    fn nobody_walks_over_the_sea() {
        let c = squares(&[(40, 40, 5), (60, 40, 5)]);
        assert!(c.walk((37, 40), (43, 42)));
        assert!(!c.walk((40, 40), (60, 40)));
    }

    #[test]
    fn a_strait_is_bridged_when_it_is_narrow_enough_or_has_an_islet() {
        let (from, to) = ((40, 40), (70, 40));
        let near = squares(&[(40, 40, 5), (57, 40, 5)]);
        assert!(near.bridge(from, (57, 40), false), "7 cells");
        let far = squares(&[(40, 40, 5), (70, 40, 5)]);
        assert!(!far.bridge(from, to, true), "20 cells");
        let islet = squares(&[(40, 40, 5), (55, 40, 1), (70, 40, 5)]);
        assert!(islet.bridge(from, to, true));
        // About 8 cells of range at that height, 11 from a tower.
        let between = squares(&[(40, 40, 5), (62, 40, 5)]);
        assert_eq!(
            [false, true].map(|t| between.bridge(from, (62, 40), t)),
            [false, true]
        );
    }

    #[test]
    fn a_larger_square_has_room_for_more_huts() {
        let room = |half| squares(&[(64, 64, half)]).room(HUT, (64, 64), 12);
        assert_eq!(room(1), 0, "the shore is too close");
        assert!(room(4) >= 1);
        assert!(room(12) > room(6) && room(6) > room(3));
    }
}
