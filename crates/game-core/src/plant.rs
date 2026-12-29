//! A level's plants (scenery 7 and 8, rev/camera.md "Scenery looks: plants and prayer heads"): decoration
//! only, each drawn as one camera-facing sprite. Nothing ticks them.

use crate::map::Lcg;
use crate::path::Mobility;
use crate::terrain::Heightmap;
use crate::unit::is_sea;
use pop3_format::Level;
use pop3_format::level::KIND_SCENERY;

/// A plant's look: scenery 7 a tuft of dry reeds, 8 reeds with flower heads (bulrushes) [exe].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum PlantKind {
    Reeds,
    Bulrushes,
}

impl PlantKind {
    /// The scenery model of a plant, None for any other.
    pub fn from_model(model: u8) -> Option<Self> {
        match model {
            7 => Some(PlantKind::Reeds),
            8 => Some(PlantKind::Bulrushes),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Plant {
    pub kind: PlantKind,
    /// World units (512 per cell).
    pub x: u16,
    pub z: u16,
}

/// Every plant of `level`, in file order.
pub fn plants_from_level(level: &Level) -> Vec<Plant> {
    level
        .things
        .iter()
        .filter(|t| t.kind == KIND_SCENERY)
        .filter_map(|t| {
            PlantKind::from_model(t.model).map(|kind| Plant {
                kind,
                x: t.x,
                z: t.z,
            })
        })
        .collect()
}

/// How far from the sea bulrushes still grow, cells, and how clear of the `sites` plants stay.
const SHORE: i32 = 2;
const SITE_CLEARANCE: i32 = 3;
/// The most plants of a patch, and how far from its middle they grow, cells.
const PATCH: u32 = 5;
const PATCH_REACH: u32 = 2;

/// Plants for a map without any [ours], `patches` of them from `seed`: on ground units can walk, clear of `sites` and off
/// the cells `taken` (trees), one a cell at most; bulrushes by the water, tufts elsewhere. Same seed, same plants.
pub fn scatter(
    terrain: &Heightmap,
    seed: u32,
    patches: usize,
    sites: &[(i32, i32)],
    taken: &[(i32, i32)],
) -> Vec<Plant> {
    let size = terrain.size() as i32;
    // Its own draw: the trees' are untouched.
    let mut rng = Lcg((seed ^ 0x504C_4E54).max(1));
    let mut used: std::collections::BTreeSet<(i32, i32)> = taken.iter().copied().collect();
    let torus = |a: i32, b: i32| {
        let d = (a - b).rem_euclid(size);
        d.min(size - d)
    };
    let mut plants = Vec::new();
    for _ in 0..patches {
        let mut draw = |n: u32| (rng.next_u32() % n) as i32;
        let centre = (draw(size as u32), draw(size as u32));
        for _ in 0..1 + draw(PATCH) {
            let near = |c: i32, d: i32| (c + d - PATCH_REACH as i32).rem_euclid(size);
            let across = 2 * PATCH_REACH + 1;
            let cell = (near(centre.0, draw(across)), near(centre.1, draw(across)));
            let within = (draw(384) + 64, draw(384) + 64);
            let clear = sites
                .iter()
                .all(|s| torus(cell.0, s.0).max(torus(cell.1, s.1)) > SITE_CLEARANCE);
            // Out of the water where it stands, in the middle of its cell, where a level's file puts it, and at its corner.
            let dry = [within, (256, 256), (0, 0)].iter().all(|w| {
                let at = |c: i32, w: i32| (c * 512 + w) as u32;
                terrain.height_at(at(cell.0, w.0), at(cell.1, w.1), 512) > 0
            });
            if !clear || !dry || !Mobility::Walk.passable(terrain, cell) || !used.insert(cell) {
                continue;
            }
            let by_water = (-SHORE..=SHORE)
                .flat_map(|dz| (-SHORE..=SHORE).map(move |dx| (cell.0 + dx, cell.1 + dz)))
                .any(|c| is_sea(terrain, c));
            plants.push(Plant {
                kind: if by_water {
                    PlantKind::Bulrushes
                } else {
                    PlantKind::Reeds
                },
                x: (cell.0 * 512 + within.0) as u16,
                z: (cell.1 * 512 + within.1) as u16,
            });
        }
    }
    plants
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scattered_plants_stand_on_land_clear_of_trees_and_sites_the_reeds_by_the_water() {
        let map = crate::map::GameMap::generate(42);
        assert!(map.plants.len() > 60, "{}", map.plants.len());
        assert_eq!(map.plants, crate::map::GameMap::generate(42).plants);
        let cell = |p: &Plant| crate::tree::cell_at((p.x, p.z));
        for p in &map.plants {
            assert!(Mobility::Walk.passable(&map.terrain, cell(p)));
            assert!(map.trees.iter().all(|t| t.cell() != cell(p)));
            assert!(map.sites.iter().all(|s| s.cell() != cell(p)));
        }
        let kinds = |k| map.plants.iter().filter(|p| p.kind == k).count();
        assert!(kinds(PlantKind::Reeds) > 0 && kinds(PlantKind::Bulrushes) > 0);
    }

    #[test]
    fn a_building_started_on_plants_treads_them_down() {
        let mut map = crate::map::GameMap::sandbox_buildings();
        let (x, z) = map.buildings[0].centre();
        let plant = |x| Plant {
            kind: PlantKind::Reeds,
            x,
            z,
        };
        let far = plant(x.wrapping_add(20 * 512));
        map.plants = vec![plant(x), far];
        map.clear_plants_under(0);
        assert_eq!(map.plants, [far]);
    }

    #[test]
    fn scenery_7_and_8_are_the_plants() {
        assert_eq!(PlantKind::from_model(7), Some(PlantKind::Reeds));
        assert_eq!(PlantKind::from_model(8), Some(PlantKind::Bulrushes));
        assert_eq!(PlantKind::from_model(9), None, "a totem");
        assert_eq!(PlantKind::from_model(1), None, "a tree");
    }
}
