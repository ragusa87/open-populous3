//! The shade buildings and scenery leave on the ground they stand on (rev/terrain.md "Terrain shading, footprints, sky
//! and water scroll", "Object shadow on a cell"): 0-15 a cell, no direction nor falloff, read by `shading::cell_light`.
//! Only drawn, derived from the map.

use crate::building::{Building, BuildingKind, Stage};
use crate::map::GameMap;
use crate::unit::cell_of;
use std::collections::BTreeMap;

pub const MAX_SHADE: u8 = 15;
const BUILDING: u8 = 6;
/// The stages a building's model goes through while it is built.
const STAGES: u32 = 3;
const TREE: u8 = 6;
/// Ours for every kind of totem [guess: which scenery types 17-19 they are is not traced; all of those are 6].
const TOTEM: u8 = 6;
const PLANT: u8 = 4;

/// What building `b` leaves on each cell of its footprint: less while built, a medium or large hut apart.
fn building_shade(b: &Building) -> u8 {
    match (b.kind, b.stage()) {
        (BuildingKind::GuardPost, _) | (_, Stage::Blueprint) => 0,
        (BuildingKind::Hut { size: 2.. }, _) | (_, Stage::Built) => BUILDING,
        (_, Stage::UnderConstruction { used, of } | Stage::Dismantling { used, of }) => {
            let stage = STAGES * used as u32 / of.max(1) as u32;
            (BUILDING as u32 * stage / STAGES) as u8
        }
    }
}

/// Everything the shaded cells depend on, to work them out again only when some of it changed.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Standing {
    buildings: Vec<(BuildingKind, (u16, u16), u8, u8)>,
    trees: Vec<(i32, i32)>,
    others: (usize, usize),
}

impl Standing {
    pub fn on(map: &GameMap) -> Self {
        Standing {
            buildings: map
                .buildings
                .iter()
                .map(|b| (b.kind, (b.x, b.z), b.facing, building_shade(b)))
                .collect(),
            trees: map.trees.iter().map(|t| t.cell()).collect(),
            others: (map.totems.len(), map.plants.len()),
        }
    }
}

/// The shaded cells of `map`. Buildings, trees and totems shade the cells they stand on; plants only add to one of those.
pub fn shaded_cells(map: &GameMap) -> BTreeMap<(i32, i32), u8> {
    let size = map.terrain.size() as i32;
    let mut cells = BTreeMap::new();
    let mut shade = |cell: (i32, i32), by: u8| {
        let s = cells
            .entry((cell.0.rem_euclid(size), cell.1.rem_euclid(size)))
            .or_insert(0u8);
        *s = (*s + by).min(MAX_SHADE);
    };
    for b in &map.buildings {
        let by = building_shade(b);
        if by > 0 {
            b.walled_cells(size).into_iter().for_each(|c| shade(c, by));
        }
    }
    map.trees.iter().for_each(|t| shade(t.cell(), TREE));
    let at = |x: u16, z: u16| (cell_of(x), cell_of(z));
    for t in &map.totems {
        shade(at(t.x, t.z), TOTEM);
    }
    for p in &map.plants {
        if let Some(s) = cells.get_mut(&at(p.x, p.z)) {
            *s = (*s + PLANT).min(MAX_SHADE);
        }
    }
    cells
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plant::{Plant, PlantKind};
    use crate::terrain::Heightmap;
    use crate::tree::{MAX_SIZE, Tree};
    use crate::tribes::TribeId;

    fn land() -> GameMap {
        let mut terrain = Heightmap::new(32);
        for i in 0..32 * 32 {
            terrain.set(i % 32, i / 32, 100);
        }
        GameMap::bare("t", terrain, Vec::new())
    }

    fn hut(size: u8) -> Building {
        Building::new(
            BuildingKind::Hut { size },
            TribeId::Blue,
            10 * 512,
            10 * 512,
            0,
        )
    }

    #[test]
    fn a_building_shades_its_footprint_and_nothing_else() {
        let mut map = land();
        let id = map.add_building(hut(1));
        let mut under = map.building(id).unwrap().walled_cells(32);
        under.sort();
        let shaded = shaded_cells(&map);
        assert_eq!(shaded.keys().copied().collect::<Vec<_>>(), under);
        assert!(shaded.values().all(|&s| s == BUILDING));
    }

    #[test]
    fn it_grows_with_the_building_but_a_large_hut_s() {
        let shade = |size, used| {
            let mut b = hut(size);
            (b.used, b.flat) = (used, true);
            assert_eq!(b.stage(), Stage::UnderConstruction { used, of: b.cost });
            building_shade(&b)
        };
        assert_eq!((shade(1, 0), shade(3, 0)), (0, BUILDING));
        assert!((1..BUILDING).contains(&shade(1, 2)));
    }

    #[test]
    fn a_plant_adds_to_a_tree_s_cell_but_leaves_none_alone() {
        let mut map = land();
        map.trees.push(Tree::new((3, 4), 0, MAX_SIZE));
        for cell in [3, 20] {
            map.plants.push(Plant {
                kind: PlantKind::Reeds,
                x: cell * 512 + 256,
                z: 4 * 512 + 256,
            });
        }
        let shaded: Vec<_> = shaded_cells(&map).into_iter().collect();
        assert_eq!(shaded, [((3, 4), TREE + PLANT)]);
    }

    #[test]
    fn the_ground_darkens_when_a_tree_stands_and_is_lit_again_when_it_is_gone() {
        let mut map = land().with_shading();
        let light = |m: &GameMap| m.shading.light(3, 4);
        let bare = light(&map);
        map.trees.push(Tree::new((3, 4), 0, MAX_SIZE));
        let drawn_again = map.tick();
        assert_eq!(light(&map), bare + 16 * TREE, "higher is darker");
        assert!(!drawn_again.is_empty());
        assert!(map.tick().is_empty(), "nothing changed since");
        map.trees.clear();
        map.tick();
        assert_eq!(light(&map), bare);
    }
}
