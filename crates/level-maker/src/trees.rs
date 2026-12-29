//! Where a wood's trees stand.

use crate::curve::Curve;
use crate::wear::noise;
use crate::{Cell, Made};
use game_core::placement::STEEP_SPREAD;
use game_core::terrain::Heightmap;
use game_core::walkable::any_within;
use pop3_format::level::{KIND_BUILDING, KIND_SCENERY};
use pop3_format::{Level, MAP_SIZE};

/// No tree this near the sea, cells, nor above this height.
const SHORE: i32 = 2;
const TREE_LINE: i32 = 600;
/// How far it stays from a building's middle, and from people and other things, cells.
const FROM_BUILDINGS: i32 = 3;
const FROM_OTHERS: i32 = 1;

impl Made {
    /// `count` trees inside the outline through `points`: in clumps with clearings, fewer the higher, on gentle ground
    /// away from the sea and from everything already placed. Panics when there is no room for them all, as a level
    /// counts on its wood.
    pub fn wood(&mut self, points: &[(i32, i32)], count: usize, seed: u32) {
        let cells = places(&self.level, points, count, seed);
        assert_eq!(cells.len(), count, "no room for {count} trees");
        self.grove(&cells);
    }
}

fn places(level: &Level, points: &[(i32, i32)], count: usize, seed: u32) -> Vec<Cell> {
    let size = MAP_SIZE as i32;
    let terrain = Heightmap::from_heights(MAP_SIZE, level.heights.clone());
    let outline = Curve::closed(&points.iter().map(|&p| (p, [])).collect::<Vec<_>>());
    let apart = |a: i32, b: i32| (a - b).rem_euclid(size).min((b - a).rem_euclid(size));
    let near = |a: (i32, i32), b: (i32, i32)| apart(a.0, b.0).max(apart(a.1, b.1));
    let taken: Vec<((i32, i32), i32)> = level
        .things
        .iter()
        .map(|t| {
            let clear = match t.kind {
                KIND_BUILDING => FROM_BUILDINGS,
                KIND_SCENERY => 0,
                _ => FROM_OTHERS,
            };
            ((t.x as i32 / 512, t.z as i32 / 512), clear)
        })
        .collect();
    let dry = |(x, z): (i32, i32)| {
        (-SHORE..=SHORE + 1)
            .all(|dz| (-SHORE..=SHORE + 1).all(|dx| terrain.get(x + dx, z + dz) > 0))
    };
    let mut best: Vec<(i32, (i32, i32))> = (0..size * size)
        .map(|i| (i % size, i / size))
        .filter(|&c| outline.holds(c))
        .filter(|&c| (terrain.get(c.0, c.1) as i32) < TREE_LINE && dry(c))
        .filter(|&c| any_within(&terrain, c, STEEP_SPREAD))
        .filter(|&c| taken.iter().all(|&(t, clear)| near(c, t) > clear))
        .map(|c| {
            // Clumps, then each tree's own luck.
            let score = noise(seed, 8, c) + noise(seed, 1, c) - terrain.get(c.0, c.1) as i32 / 2;
            (-score, (c.1, c.0))
        })
        .collect();
    best.sort_unstable();
    let mut out: Vec<Cell> = Vec::new();
    for (_, (z, x)) in best {
        // Side by side only at the corners.
        let touches = |&(a, b): &Cell| apart(a as i32, x) + apart(b as i32, z) < 2;
        if out.len() < count && !out.iter().any(touches) {
            out.push((x as u8, z as u8));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::land::{Land, Shore::Beach};
    use pop3_format::Thing;
    use pop3_format::write::NEUTRAL;

    const ALL: [(i32, i32); 4] = [(40, 40), (88, 40), (88, 88), (40, 88)];

    fn island() -> Level {
        let mut land = Land::sea(5);
        land.coast(
            &[(50, 50), (78, 50), (78, 78), (50, 78)].map(|p| (p, Beach(3))),
            100,
        );
        land.into_level()
    }

    #[test]
    fn a_wood_stands_on_dry_land_clear_of_what_is_there() {
        let mut level = island();
        level.push(Thing::at_cell(KIND_BUILDING, 1, NEUTRAL, (64, 64)));
        let trees = places(&level, &ALL, 60, 1);
        assert_eq!(trees.len(), 60);
        for (x, z) in trees {
            assert!(level.height(x as usize, z as usize) > 0);
            assert!(x.abs_diff(64).max(z.abs_diff(64)) > 3, "{x},{z}");
        }
    }

    #[test]
    fn it_stays_inside_its_outline_and_changes_with_the_seed() {
        let level = island();
        let corner = [(52, 52), (62, 52), (62, 62), (52, 62)];
        let trees = places(&level, &corner, 12, 1);
        assert_eq!(trees.len(), 12);
        assert!(trees.iter().all(|t| t.0 < 65 && t.1 < 65), "{trees:?}");
        assert_ne!(trees, places(&level, &corner, 12, 2));
    }

    #[test]
    fn it_has_no_more_trees_than_there_is_room_for() {
        let level = island();
        assert!(places(&level, &[(60, 60), (64, 60), (64, 64)], 100, 1).len() < 20);
        assert!(places(&level, &[(2, 2), (9, 2), (9, 9)], 5, 1).is_empty());
    }
}
