//! Camp fires: a tribe lights one in a single click (no wood, no braves) at a cell's centre, on
//! flat free ground (`can_place`). Units sent to it walk to its ring and stand guard on it
//! (`unit::Action::AroundFire`). It is the original's guard post (rev/orders.md "Guard posts (the camp fire)"):
//! its age grows every turn and it goes out past `BURN_OUT`, or once its cell is no longer all land; its guards
//! put its age back to 0 every `GUARD_RESET`, so a guarded one never goes out; a tribe keeps at most `MAX_POSTS`.
//! See docs/specs/buildings.md "Camp fire". Integers only.

use crate::map::GameMap;
use crate::placement::blocked_at;
use crate::time::{Every, Ticks};
use crate::tribes::Owner;
use pop3_format::WORLD_UNITS_PER_CELL;

/// Age past which a camp fire goes out (rev/orders.md "Guard posts (the camp fire)": 3000 turns, about 250 s).
pub const BURN_OUT: Ticks = Ticks::new(3000);
/// How often a guarded camp fire's age goes back to 0 (same section).
pub const GUARD_RESET: Every = Every::new(256);
/// Camp fires one tribe keeps: lighting one more puts out its oldest (same section; the original counts the local
/// player's, the only ones it creates).
pub const MAX_POSTS: usize = 64;
/// Posts a unit holds at once, the one it guards and those chained after it with Ctrl (rev/orders.md "Vault order,
/// guard-post groups and the multiplayer flag": up to 8).
pub const CHAINED_POSTS: usize = 8;
/// Radius (world units) of the ring its guards stand on [ours: a guess; the original's is emergent, a `[spec]`
/// question in docs/todo/campfire.md].
pub const RING: i32 = 400;
/// Points on the ring, evenly spread (`RING_DIRS`).
pub const RING_POINTS: u8 = 16;
/// How far (world units) its own people standing on its cell run off when it is lit: a cell and a half [ours: the
/// original's run is a 12-turn state, rev/orders.md "Guard posts (the camp fire)", its distance not traced, a `[spec]` question in docs/todo/campfire.md].
pub const SCATTER: i32 = 768;

/// The ring's directions, cos and sin of k/16 of a turn in 1024ths (+x first, towards +z).
const RING_DIRS: [(i32, i32); RING_POINTS as usize] = [
    (1024, 0),
    (946, 392),
    (724, 724),
    (392, 946),
    (0, 1024),
    (-392, 946),
    (-724, 724),
    (-946, 392),
    (-1024, 0),
    (-946, -392),
    (-724, -724),
    (-392, -946),
    (0, -1024),
    (392, -946),
    (724, -724),
    (946, -392),
];

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Campfire {
    /// Unique on its map (`GameMap::place_campfire`).
    pub id: u32,
    pub owner: Owner,
    /// World units, a cell's centre.
    pub x: u16,
    pub z: u16,
    /// Turns since it was lit or its guards last put it back to 0 (`GUARD_RESET`).
    #[serde(alias = "unattended")]
    pub age: u16,
}

impl Campfire {
    /// A camp fire at the centre of `cell`.
    pub fn new(id: u32, owner: impl Into<Owner>, (cx, cz): (i32, i32)) -> Self {
        let owner = owner.into();
        let centre = |c: i32| {
            (c.rem_euclid(128) as u32 * WORLD_UNITS_PER_CELL + WORLD_UNITS_PER_CELL / 2) as u16
        };
        Campfire {
            id,
            owner,
            x: centre(cx),
            z: centre(cz),
            age: 0,
        }
    }

    pub fn cell(&self) -> (i32, i32) {
        cell_of((self.x, self.z))
    }

    pub fn centre(&self) -> (u16, u16) {
        (self.x, self.z)
    }

    /// Burnt out: older than `BURN_OUT`.
    pub fn is_out(&self) -> bool {
        self.age as u32 > BURN_OUT.get()
    }
}

fn cell_of((x, z): (u16, u16)) -> (i32, i32) {
    (
        (x as u32 / WORLD_UNITS_PER_CELL) as i32,
        (z as u32 / WORLD_UNITS_PER_CELL) as i32,
    )
}

/// Point `k` (any value, taken modulo `RING_POINTS`) of the ring around `centre`.
pub fn ring_point(centre: (u16, u16), k: u8) -> (u16, u16) {
    let (dx, dz) = RING_DIRS[(k % RING_POINTS) as usize];
    (
        centre.0.wrapping_add((dx * RING / 1024) as u16),
        centre.1.wrapping_add((dz * RING / 1024) as u16),
    )
}

/// The ring point of `centre` closest to `from` (shortest way around the torus).
pub fn nearest_point(centre: (u16, u16), from: (u16, u16)) -> u8 {
    let (dx, dz) = (
        crate::unit::torus_delta(centre.0, from.0) as i64,
        crate::unit::torus_delta(centre.1, from.1) as i64,
    );
    (0..RING_POINTS)
        .max_by_key(|&k| {
            let (cx, cz) = RING_DIRS[k as usize];
            cx as i64 * dx + cz as i64 * dz
        })
        .unwrap_or(0)
}

/// The cell a camp fire lit at world point `p` takes.
pub fn cell_at(p: (u16, u16)) -> (i32, i32) {
    cell_of(p)
}

/// Whether every corner of `cell` is above sea level: a camp fire needs all land, and goes out once its cell is not
/// (rev/orders.md "Guard posts (the camp fire)").
pub fn all_land(terrain: &crate::terrain::Heightmap, (cx, cz): (i32, i32)) -> bool {
    [(0, 0), (1, 0), (0, 1), (1, 1)]
        .iter()
        .all(|&(dx, dz)| terrain.get(cx + dx, cz + dz) > crate::terrain::SEA_LEVEL)
}

/// Whether the camp fire on `cell` can still be guarded, the original's per-turn check of a guard-post group
/// (rev/orders.md "Vault order, guard-post groups and the multiplayer flag"): all land, all 4 quarter-cells walkable,
/// and no building, plan or site platform put on it since.
pub fn still_usable(map: &GameMap, cell: (i32, i32)) -> bool {
    flat_land(map, cell)
        && points(cell).into_iter().all(|p| {
            use crate::placement::Blocked;
            !matches!(
                blocked_at(map, p, None),
                Some(Blocked::Building | Blocked::Site | Blocked::Sea)
            )
        })
}

/// Land on all its corners and its 4 quarter-cells walkable (the 384 slope rule, `walkable::steep`).
fn flat_land(map: &GameMap, (cx, cz): (i32, i32)) -> bool {
    let slope = crate::walkable::Corners::of(&map.terrain, (cx, cz));
    all_land(&map.terrain, (cx, cz))
        && !crate::walkable::Quarter::ALL
            .iter()
            .any(|&q| crate::walkable::steep(&slope, q))
}

/// The points of `cell` checked for things on it: its centre and a quarter cell in from each corner.
fn points((cx, cz): (i32, i32)) -> [(u16, u16); 5] {
    let unit = WORLD_UNITS_PER_CELL as i32;
    let at = |fx: i32, fz: i32| {
        (
            ((cx * unit + fx).rem_euclid(128 * unit)) as u16,
            ((cz * unit + fz).rem_euclid(128 * unit)) as u16,
        )
    };
    let q = unit / 4;
    [
        at(unit / 2, unit / 2),
        at(q, q),
        at(unit - q, q),
        at(q, unit - q),
        at(unit - q, unit - q),
    ]
}

/// Whether a camp fire can be lit in `cell`, the original's guard-post rule (rev/orders.md "Guard posts (the camp
/// fire)"): land on all its corners, all 4 quarter-cells walkable (the 384 slope rule, `walkable::steep`), and
/// nothing on it (a building or plan, a site's platform, scenery but a stump: a tree with wood, a totem; another
/// camp fire), checked at its centre and a quarter cell in from each corner.
pub fn can_place(map: &GameMap, cell: (i32, i32)) -> bool {
    flat_land(map, cell)
        && points(cell)
            .into_iter()
            .all(|p| blocked_at(map, p, None).is_none())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::building::{Building, BuildingKind};
    use crate::tree::Tree;
    use crate::tribes::TribeId;

    /// Flat land at height 100, sea for x < 10, no buildings nor trees.
    fn map() -> GameMap {
        let mut m = GameMap::sandbox_buildings();
        m.buildings.clear();
        m.trees.clear();
        m.campfires.clear();
        for z in 0..128 {
            for x in 0..128 {
                m.terrain.set(x, z, if x < 10 { 0 } else { 100 });
            }
        }
        m
    }

    #[test]
    fn the_ring_is_a_circle_of_its_radius() {
        for (cx, cz) in RING_DIRS {
            let r = ((cx * cx + cz * cz) as f64).sqrt();
            assert!((r - 1024.0).abs() < 1.5, "{cx},{cz}");
        }
        let c = (1000, 1000);
        assert_eq!(ring_point(c, 0), (1000 + RING as u16, 1000));
        assert_eq!(ring_point(c, 4), (1000, 1000 + RING as u16));
        assert_eq!(ring_point(c, 20), ring_point(c, 4), "wraps around the ring");
        assert_eq!(
            ring_point((10, 10), 8).0,
            10u16.wrapping_sub(RING as u16),
            "wraps around the map"
        );
    }

    #[test]
    fn nearest_point_faces_the_unit() {
        let c = (5000, 5000);
        assert_eq!(nearest_point(c, (9000, 5000)), 0);
        assert_eq!(nearest_point(c, (5000, 1000)), 12);
        assert_eq!(nearest_point(c, (2000, 8000)), 6);
    }

    #[test]
    fn lit_at_a_cell_centre() {
        let f = Campfire::new(1, TribeId::Blue, (30, 40));
        assert_eq!(
            (f.x, f.z, f.cell()),
            (30 * 512 + 256, 40 * 512 + 256, (30, 40))
        );
        assert_eq!(
            Campfire::new(1, TribeId::Blue, (-1, 128)).cell(),
            (127, 0),
            "wraps"
        );
        assert_eq!(cell_at((30 * 512 + 511, 40 * 512)), (30, 40));
    }

    #[test]
    fn needs_flat_free_land() {
        let mut m = map();
        assert!(can_place(&m, (30, 30)));
        assert!(!can_place(&m, (5, 30)), "sea");
        assert!(!can_place(&m, (9, 30)), "a corner on the shore");
        m.terrain.set(41, 30, 100 + crate::walkable::WALK_ALT_DIFF2);
        assert!(can_place(&m, (40, 30)), "a slope still walkable");
        m.terrain
            .set(41, 30, 100 + crate::walkable::WALK_ALT_DIFF2 + 1);
        assert!(!can_place(&m, (40, 30)), "a quarter too steep");
        assert!(can_place(&m, (42, 32)), "away from it");
        m.trees.push(Tree::new((50, 50), 0, 3));
        assert!(!can_place(&m, (50, 50)), "a tree");
        m.add_building(Building::new(
            BuildingKind::Hut { size: 1 },
            TribeId::Blue,
            60 * 512,
            60 * 512,
            0,
        ));
        assert!(!can_place(&m, (60, 60)), "a building");
        let (sx, sz) = (m.sites[0].x / 512, m.sites[0].z / 512);
        assert!(!can_place(&m, (sx as i32, sz as i32)), "the site");
        m.campfires.push(Campfire::new(1, TribeId::Blue, (70, 70)));
        assert!(!can_place(&m, (70, 70)), "another camp fire");
        assert!(can_place(&m, (71, 70)), "next to it");
    }
}
