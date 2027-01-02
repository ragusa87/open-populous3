//! Where a new building may stand (the blueprint's red parts, later `Command::PlaceBuilding`):
//! never on the sea, another building, a reincarnation site's platform, a camp fire's cell or a
//! tree that still has wood, nor on ground too steep (the braves level small unevenness). A boat hut also needs the sea
//! a cell past its jetty side (local +z: the middle and a corner at least) and dry land at its door
//! (local -z): in the levels, all 11 boat huts have only sea within 2.5 cells past their +z side
//! and land past their -z side. Every other kind keeps a cell of all land around it. Footprints stay a cell apart,
//! diagonals too (`too_close`), so a walker always passes between two buildings, and off each other's doors (`door_refusal`). A new
//! plan must also stand near an own building or the tribe's reincarnation site (`too_far`) and be at most the
//! tribe's `MOST_BUILDINGS`th. Nor, for a human tribe on a level with fog of war, over land it has not
//! explored yet (`fogged`). The rules: rev/buildings.md "Building placement: spacing, facing, footprints, styles,
//! add-ons".
//! Integers only.

use crate::building::{Building, BuildingId, BuildingKind, Stage};
use crate::map::GameMap;
use crate::site::SPAWN_FLAT_RADIUS;
use crate::terrain::to_world;
use crate::unit::{cell_of, torus_delta};
use pop3_format::WORLD_UNITS_PER_CELL;

/// Largest height spread of a footprint cell's corners the braves will level: `BUILD_ALT_DIFF2` [exe].
pub const STEEP_SPREAD: u16 = 160;
/// A tribe's buildings and plans, at most [exe].
pub const MOST_BUILDINGS: usize = 80;
/// How far a new plan may stand from an own building: `NEAR_BLDG_CELLS` (file 3) and a cell; a boat hut also this
/// many cells more.
pub const NEAR_CELLS: i32 = 3;
pub const BOAT_HUT_NEAR_MORE: i32 = 3;

/// Why a ground point cannot be built on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Blocked {
    Sea,
    Building,
    Site,
    Tree,
    Campfire,
    Totem,
    /// Ashes of a destroyed building (`crate::ashes`).
    Ashes,
    /// One of the level's no-access squares (`GameMap::no_access`).
    NoAccess,
}

/// What blocks building on the world point `p`, if anything (the slope is checked per building,
/// `too_steep`). `except`: a building of its own footprint never blocks itself (a hut checking the
/// bigger footprint it would grow into, still standing on the spot - `headcount::can_grow`).
pub fn blocked_at(map: &GameMap, p: (u16, u16), except: Option<BuildingId>) -> Option<Blocked> {
    let unit = WORLD_UNITS_PER_CELL as i64;
    let cell = (
        (p.0 as u32 / WORLD_UNITS_PER_CELL) as i32,
        (p.1 as u32 / WORLD_UNITS_PER_CELL) as i32,
    );
    if map.terrain.is_water_at(p.0, p.1) {
        Some(Blocked::Sea)
    } else if map
        .buildings
        .iter()
        .any(|b| Some(b.id) != except && b.covers(p, 0))
    {
        Some(Blocked::Building)
    } else if map.sites.iter().any(|s| {
        let (dx, dz) = (torus_delta(s.x, p.0) as i64, torus_delta(s.z, p.1) as i64);
        dx * dx + dz * dz <= (SPAWN_FLAT_RADIUS as i64 * unit).pow(2)
    }) {
        Some(Blocked::Site)
    } else if map.trees.iter().any(|t| t.is_visible() && t.cell() == cell) {
        Some(Blocked::Tree)
    } else if map.campfires.iter().any(|f| f.cell() == cell) {
        Some(Blocked::Campfire)
    } else if map.totem_at(p).is_some() {
        Some(Blocked::Totem)
    } else if !map.ashes.buildable(cell) {
        Some(Blocked::Ashes)
    } else if map.no_access.as_ref().is_some_and(|n| n.contains(&cell)) {
        Some(Blocked::NoAccess)
    } else {
        None
    }
}

/// Whether a cell of `b`'s footprint has corners differing by more than `STEEP_SPREAD`.
pub fn too_steep(map: &GameMap, b: &Building) -> bool {
    b.walled_cells(map.terrain.size() as i32)
        .into_iter()
        .any(|(x, z)| {
            let corners =
                [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(dx, dz)| map.terrain.get(x + dx, z + dz));
            let (lo, hi) = corners
                .iter()
                .fold((u16::MAX, 0), |(lo, hi), &h| (lo.min(h), hi.max(h)));
            hi - lo > STEEP_SPREAD
        })
}

/// The points (world units) a cell past the middle and the corners of `b`'s side at local
/// `z_sign` (+1 the jetty side, -1 the door side): what lies right outside that side.
fn beyond_side(b: &Building, z_sign: i32) -> [(u16, u16); 3] {
    let f = b.kind.footprint();
    let unit = WORLD_UNITS_PER_CELL as i32;
    let z = f.offset.1 + z_sign * (f.half.1 + unit);
    let (cx, cz) = b.centre();
    [-f.half.0, 0, f.half.0].map(|x| {
        let (wx, wz) = to_world((f.offset.0 + x, z), b.facing / 2);
        (cx.wrapping_add(wx as u16), cz.wrapping_add(wz as u16))
    })
}

/// Whether `b` stands right by the water the way its kind needs: a boat hut with the sea past the
/// middle and at least one corner of its jetty side (a loaded level's levelling can lift one corner
/// off the sea) and no sea past its door side; any other building with all land in the cells around its footprint.
pub fn shore_ok(map: &GameMap, b: &Building) -> bool {
    if b.kind != BuildingKind::BoatHut {
        let size = map.terrain.size() as i32;
        return b.walled_cells(size).into_iter().all(|(x, z)| {
            (-1..=2).all(|dz| (-1..=2).all(|dx| !map.terrain.is_water(x + dx, z + dz)))
        });
    }
    let sea = |p: (u16, u16)| map.terrain.is_water_at(p.0, p.1);
    let [left, middle, right] = beyond_side(b, 1).map(sea);
    middle && (left || right) && !beyond_side(b, -1).into_iter().any(sea)
}

/// The facing to show a blueprint with: `preferred`, else the next quarter turn whose shore fits
/// (`shore_ok`, boat huts), else `preferred` (shown red).
pub fn best_facing(map: &GameMap, b: &Building, preferred: u8) -> u8 {
    (0..4u8)
        .map(|k| (preferred + 2 * k) % 8)
        .find(|&facing| {
            shore_ok(
                map,
                &Building {
                    facing,
                    ..b.clone()
                },
            )
        })
        .unwrap_or(preferred)
}

/// How far apart two cells are on a `size`-cell torus, along the axis they are farther on.
fn cells_apart(a: (i32, i32), b: (i32, i32), size: i32) -> i32 {
    let d = |p: i32, q: i32| (p - q).rem_euclid(size).min((q - p).rem_euclid(size));
    d(a.0, b.0).max(d(a.1, b.1))
}

/// Whether a footprint cell of `b` would be, or touch, even by a corner, another building's or plan's: a free cell
/// always runs between two. Another tribe's drum tower plan may be closer, though not under it. `except`: see
/// `blocked_at`. Public, like the others here, so the client's blueprint shows why `can_place` refuses.
pub fn too_close(map: &GameMap, b: &Building, except: Option<BuildingId>) -> bool {
    let size = map.terrain.size() as i32;
    let cells = b.walled_cells(size);
    map.buildings
        .iter()
        .filter(|o| Some(o.id) != except)
        .any(|o| {
            let exempt = o.kind == BuildingKind::DrumTower
                && o.stage() == Stage::Blueprint
                && o.owner != b.owner;
            let gap = if exempt { 1 } else { 2 };
            o.walled_cells(size)
                .iter()
                .any(|&c| cells.iter().any(|&w| cells_apart(w, c, size) < gap))
        })
}

/// Why the plan `b`'s door refuses it (rev/buildings.md "Building placement: spacing, facing, footprints, styles,
/// add-ons", "door point cell"): on another building or plan, on an object that blocks walkers, on ground nobody can
/// stand on, or on the coast; nobody could go in or bring wood there. `[ours]`: neither may `b` stand on another's
/// door, which the original's wider footprints rule out (a shape's door can be two cells from our walls).
pub fn door_refusal(map: &GameMap, b: &Building) -> Option<Refusal> {
    let size = map.terrain.size() as i32;
    let door_cell = |o: &Building| {
        let (x, z) = o.door();
        (o.kind != BuildingKind::WallPiece).then_some((cell_of(x), cell_of(z)))
    };
    let mut plan = b.clone();
    if let Some(shapes) = &map.shapes {
        plan.entry = shapes.entry_of(b);
    }
    let (door, cells) = (door_cell(&plan)?, plan.walled_cells(size));
    if map.buildings.iter().any(|o| {
        o.walled_cells(size).contains(&door) || door_cell(o).is_some_and(|d| cells.contains(&d))
    }) {
        return Some(Refusal::TooClose);
    }
    if map.blockers.at(door).is_some() {
        return Some(Refusal::Obstacle);
    }
    if !crate::convert::all_land(&map.terrain, door) {
        return Some(Refusal::Water);
    }
    (!crate::walkable::any_gentle(&map.terrain, door)).then_some(Refusal::TooSteep)
}

/// Whether a new plan `b` stands too far from its tribe's own: none of its footprint cells has, exactly `NEAR_CELLS` + 1
/// cells away, an own building's (complete, or a medium or large hut still building) or the tribe's reincarnation
/// site. A drum tower or a wall piece may stand anywhere, a boat hut `BOAT_HUT_NEAR_MORE` farther.
pub fn too_far(map: &GameMap, b: &Building) -> bool {
    if map.build_anywhere || matches!(b.kind, BuildingKind::DrumTower | BuildingKind::WallPiece) {
        return false;
    }
    let size = map.terrain.size() as i32;
    let cells = b.walled_cells(size);
    let near = |c: (i32, i32)| {
        cells.iter().any(|&w| {
            let d = cells_apart(w, c, size) - 1;
            d == NEAR_CELLS
                || (b.kind == BuildingKind::BoatHut && d == NEAR_CELLS + BOAT_HUT_NEAR_MORE)
        })
    };
    let own = map.buildings.iter().filter(|o| {
        o.owner == b.owner
            && o.kind != BuildingKind::WallPiece
            && (o.stage() == Stage::Built
                || (matches!(o.kind, BuildingKind::Hut { size } if size > 1)
                    && matches!(o.stage(), Stage::UnderConstruction { .. })))
    });
    let r = SPAWN_FLAT_RADIUS;
    let site_cells = map
        .sites
        .iter()
        .filter(|s| b.owner == s.owner)
        .flat_map(|s| {
            let (x, z) = (cell_of(s.x), cell_of(s.z));
            (-r..=r)
                .flat_map(move |dz| (-r..=r).map(move |dx| (dx, dz)))
                .filter(move |&(dx, dz)| dx * dx + dz * dz <= r * r)
                .map(move |(dx, dz)| ((x + dx).rem_euclid(size), (z + dz).rem_euclid(size)))
        });
    !own.flat_map(|o| o.walled_cells(size))
        .chain(site_cells)
        .any(near)
}

/// Whether `b`'s tribe already has as many buildings and plans as it may.
pub fn at_most(map: &GameMap, b: &Building) -> bool {
    !map.build_anywhere
        && map.buildings.iter().filter(|o| o.owner == b.owner).count() >= MOST_BUILDINGS
}

/// Why a plan may not be placed, as told to the player (rev/buildings.md "Building placement: spacing, facing,
/// footprints, styles, add-ons").
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    TooMany,
    TooClose,
    TooFar,
    Water,
    TooSteep,
    Obstacle,
    Site,
    Ashes,
    Fog,
}

/// Why `can_plan` refuses `b`, None when it does not: the first reason in the original's order.
pub fn refusal(map: &GameMap, b: &Building) -> Option<Refusal> {
    if at_most(map, b) {
        return Some(Refusal::TooMany);
    }
    if can_plan(map, b) {
        return None;
    }
    let size = map.terrain.size() as i32;
    let on = b.walled_cells(size).into_iter().find_map(|c| {
        let p = crate::slots::cell_centre(c);
        match blocked_at(map, p, None) {
            Some(Blocked::Building) => Some(Refusal::TooClose),
            Some(Blocked::Site) => Some(Refusal::Site),
            Some(Blocked::Ashes) => Some(Refusal::Ashes),
            Some(Blocked::Tree | Blocked::Campfire | Blocked::Totem | Blocked::NoAccess) => {
                Some(Refusal::Obstacle)
            }
            // A boat hut stands partly in it: `shore_ok` below.
            Some(Blocked::Sea) => None,
            None => fogged(map, b, p).then_some(Refusal::Fog),
        }
    });
    on.or_else(|| too_steep(map, b).then_some(Refusal::TooSteep))
        .or_else(|| too_close(map, b, None).then_some(Refusal::TooClose))
        .or_else(|| (!shore_ok(map, b)).then_some(Refusal::Water))
        .or_else(|| too_far(map, b).then_some(Refusal::TooFar))
        .or_else(|| door_refusal(map, b))
        // Only a point between the cells' centres is taken.
        .or(Some(Refusal::Obstacle))
}

/// Whether something about the whole plan `b` refuses it, not the ground at one of its points: too steep, the shore,
/// too close to another building, its door refused, or too far from its tribe's, or one too many.
pub fn plan_refused(map: &GameMap, b: &Building) -> bool {
    too_steep(map, b)
        || !shore_ok(map, b)
        || too_close(map, b, None)
        || door_refusal(map, b).is_some()
        || too_far(map, b)
        || at_most(map, b)
}

/// Whether the plan `b` may be placed: `can_place`, no door shut by it, near enough to its tribe's own, and not one too
/// many.
pub fn can_plan(map: &GameMap, b: &Building) -> bool {
    can_place(map, b, None)
        && door_refusal(map, b).is_none()
        && !too_far(map, b)
        && !at_most(map, b)
}

/// Whether the world point `p` is unexplored land to `b`'s owner (rev/fog-of-war.md "Fog of war": a human tribe
/// cannot build over the fog).
pub fn fogged(map: &GameMap, b: &Building, p: (u16, u16)) -> bool {
    b.owner
        .tribe()
        .is_some_and(|t| map.fogged(t, (cell_of(p.0), cell_of(p.1))))
}

/// Whether `b` could stand there, whatever its tribe has elsewhere: steady ground and every point of its footprint free (sampled every
/// quarter cell). `except`: see `blocked_at`.
pub fn can_place(map: &GameMap, b: &Building, except: Option<BuildingId>) -> bool {
    let f = b.kind.footprint();
    let step = WORLD_UNITS_PER_CELL as i32 / 4;
    let (cx, cz) = b.centre();
    let span = (f.half.0.abs() + f.offset.0.abs()).max(f.half.1.abs() + f.offset.1.abs());
    let points = (-span..=span).step_by(step as usize).flat_map(|dz| {
        (-span..=span)
            .step_by(step as usize)
            .map(move |dx| (dx, dz))
    });
    let mut free = points
        .map(|(dx, dz)| (cx.wrapping_add(dx as u16), cz.wrapping_add(dz as u16)))
        .filter(|&p| b.covers(p, 0))
        .all(|p| blocked_at(map, p, except).is_none() && !fogged(map, b, p));
    free &= !too_steep(map, b) && shore_ok(map, b) && !too_close(map, b, except);
    free
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::building::BuildingKind;
    use crate::tree::Tree;
    use crate::tribes::TribeId;

    fn hut(cell: (u16, u16)) -> Building {
        Building::new(
            BuildingKind::Hut { size: 1 },
            TribeId::Blue,
            cell.0 * 512,
            cell.1 * 512,
            0,
        )
    }

    /// Flat land at height 100 except a sea strip x < 10; the site at the centre.
    fn map() -> GameMap {
        let mut m = GameMap::sandbox_buildings();
        m.buildings.clear();
        m.trees.clear();
        for z in 0..128 {
            for x in 0..128 {
                m.terrain.set(x, z, if x < 10 { 0 } else { 100 });
            }
        }
        m
    }

    #[test]
    fn free_flat_land_takes_a_building() {
        let m = map();
        assert!(can_place(&m, &hut((30, 30)), None));
        assert_eq!(blocked_at(&m, (30 * 512, 30 * 512), None), None);
    }

    #[test]
    fn a_human_tribe_cannot_build_over_land_it_has_not_explored() {
        let mut m = map();
        assert!(can_place(&m, &hut((30, 30)), None));
        m.enable_fog();
        assert!(
            !can_place(&m, &hut((30, 30)), None),
            "far from the site: unexplored"
        );
        m.fog
            .as_mut()
            .unwrap()
            .reveal(TribeId::Blue, (30, 30), crate::fog::SIGHT);
        assert!(can_place(&m, &hut((30, 30)), None));
    }

    #[test]
    fn sea_buildings_sites_trees_fires_and_totems_block() {
        let mut m = map();
        assert_eq!(
            blocked_at(&m, (5 * 512, 30 * 512), None),
            Some(Blocked::Sea)
        );
        assert!(!can_place(&m, &hut((9, 30)), None), "half on the sea");
        m.add_building(hut((40, 40)));
        assert_eq!(
            blocked_at(&m, (40 * 512 + 256, 40 * 512 + 256), None),
            Some(Blocked::Building)
        );
        assert!(!can_place(&m, &hut((41, 41)), None), "overlaps");
        let (sx, sz) = (m.sites[0].x, m.sites[0].z);
        assert_eq!(blocked_at(&m, (sx + 512, sz), None), Some(Blocked::Site));
        m.trees.push(Tree::new((50, 50), 0, 2));
        assert_eq!(
            blocked_at(&m, (50 * 512 + 100, 50 * 512 + 100), None),
            Some(Blocked::Tree)
        );
        m.trees[0] = Tree::new((50, 50), 0, 0);
        assert_eq!(
            blocked_at(&m, (50 * 512 + 100, 50 * 512 + 100), None),
            None,
            "a cut down tree does not block"
        );
        m.campfires
            .push(crate::campfire::Campfire::new(1, TribeId::Blue, (60, 60)));
        assert_eq!(
            blocked_at(&m, (60 * 512 + 10, 60 * 512 + 500), None),
            Some(Blocked::Campfire)
        );
        assert!(!can_place(&m, &hut((60, 60)), None), "over a camp fire");
        m.add_totem(crate::totem::Totem::new(
            crate::totem::TotemKind::Totem,
            (70 * 512 + 256, 70 * 512 + 256),
        ));
        assert_eq!(
            blocked_at(&m, (70 * 512 + 300, 70 * 512 + 200), None),
            Some(Blocked::Totem)
        );
        assert!(!can_place(&m, &hut((70, 70)), None), "over a totem");
        assert!(
            !crate::campfire::can_place(&m, (70, 70)),
            "no camp fire on a totem"
        );
    }

    #[test]
    fn a_plan_never_shuts_a_door_two_cells_out_nor_has_its_own_shut() {
        let far_door = || Building {
            entry: Some(crate::building::Entry {
                door: (0, -1344),
                walk_in: (0, 0),
            }),
            ..Building::site(
                BuildingKind::FirewarriorTraining,
                TribeId::Blue,
                40 * 512,
                40 * 512,
                0,
            )
        };
        let mut m = map();
        m.build_anywhere = true;
        m.add_building(hut((40, 36)));
        assert!(
            !too_close(&m, &far_door(), None),
            "a free cell between them"
        );
        assert_eq!(
            door_refusal(&m, &far_door()),
            Some(Refusal::TooClose),
            "its door is on the hut"
        );
        assert!(!can_plan(&m, &far_door()));
        assert_eq!(refusal(&m, &far_door()), Some(Refusal::TooClose));
        m.buildings.clear();
        m.add_building(far_door());
        assert!(!can_plan(&m, &hut((40, 36))), "the hut would shut it");
        assert!(can_plan(&m, &hut((40, 35))), "a cell farther, it does not");
    }

    #[test]
    fn a_door_nobody_could_stand_at_refuses_the_plan() {
        let plan = hut((40, 40));
        let door = plan.door();
        let (x, z) = (cell_of(door.0), cell_of(door.1));
        let refused = |change: &dyn Fn(&mut GameMap)| {
            let mut m = map();
            m.build_anywhere = true;
            assert_eq!(door_refusal(&m, &plan), None);
            change(&mut m);
            let why = door_refusal(&m, &plan);
            assert_eq!(can_plan(&m, &plan), why.is_none());
            why
        };
        let cliff = |m: &mut GameMap| {
            for (k, dx) in (-1..3).enumerate() {
                m.terrain
                    .set(x + dx, z, if k % 2 == 0 { 100 } else { 1000 });
                m.terrain
                    .set(x + dx, z + 1, if k % 2 == 0 { 1000 } else { 100 });
            }
        };
        assert_eq!(refused(&cliff), Some(Refusal::TooSteep));
        let sea = |m: &mut GameMap| {
            for dz in -3..=1 {
                for dx in -2..=3 {
                    m.terrain.set(x + dx, z + dz, 0);
                }
            }
        };
        assert_eq!(refused(&sea), Some(Refusal::Water));
        let totem = |m: &mut GameMap| {
            let cells = [((x, z), crate::path::Blocker::NoAccess)];
            m.blockers.set(cells.into_iter().collect());
        };
        assert_eq!(refused(&totem), Some(Refusal::Obstacle));
    }

    #[test]
    fn a_free_cell_always_runs_between_two_buildings_corners_too() {
        let mut m = map();
        m.add_building(hut((40, 40)));
        for (x, z) in [(43, 40), (40, 43), (43, 43), (40, 37)] {
            assert!(!can_place(&m, &hut((x, z)), None), "({x}, {z}) touches it");
        }
        for (x, z) in [(44, 40), (40, 44), (44, 44), (40, 36)] {
            assert!(
                can_place(&m, &hut((x, z)), None),
                "({x}, {z}) leaves a cell"
            );
        }
        m.buildings.clear();
        let plan = |m: &GameMap, kind, owner| {
            Building::placed(kind, owner, 40 * 512, 40 * 512, 0, &m.terrain)
        };
        let p = plan(&m, BuildingKind::Hut { size: 1 }, TribeId::Blue);
        m.add_building(p);
        assert!(
            !can_place(&m, &hut((43, 40)), None),
            "a plan's future walls count too"
        );
        m.buildings.clear();
        let p = plan(&m, BuildingKind::DrumTower, TribeId::Red);
        m.add_building(p);
        assert!(can_place(&m, &hut((41, 41)), None) || can_place(&m, &hut((42, 42)), None));
        assert!(!can_place(&m, &hut((40, 40)), None), "not over it");
    }

    #[test]
    fn a_new_plan_stands_near_an_own_building_or_the_site_and_is_at_most_the_80th() {
        let mut m = map();
        m.sites.clear();
        m.build_anywhere = false;
        assert!(!can_plan(&m, &hut((40, 40))), "nothing of its own yet");
        let tower = Building {
            kind: BuildingKind::DrumTower,
            ..hut((40, 40))
        };
        assert!(can_plan(&m, &tower), "a drum tower may stand anywhere");
        m.add_building(hut((40, 40)));
        assert!(can_plan(&m, &hut((44, 40))) && can_plan(&m, &hut((46, 40))));
        assert!(!can_plan(&m, &hut((47, 40))), "too far");
        let mut theirs = hut((44, 40));
        theirs.owner = TribeId::Red.into();
        assert!(!can_plan(&m, &theirs), "another tribe's does not count");
        while m.buildings.len() < MOST_BUILDINGS {
            m.add_building(hut((40, 40)));
        }
        assert!(!can_plan(&m, &hut((44, 40))));
    }

    #[test]
    fn except_lets_a_building_stand_where_itself_already_does() {
        // Every hut size shares one footprint today (`BuildingKind::footprint`), so growing a hut in place
        // checks the very same ground its smaller self already stands on - `except` is what makes that possible.
        let mut m = map();
        let id = m.add_building(hut((40, 40)));
        let grown = Building {
            kind: BuildingKind::Hut { size: 2 },
            ..hut((40, 40))
        };
        assert!(
            !can_place(&m, &grown, None),
            "its own self still blocks without except"
        );
        assert!(
            can_place(&m, &grown, Some(id)),
            "excluded, so it does not block itself"
        );
        m.add_building(hut((41, 41)));
        assert!(
            !can_place(&m, &grown, Some(id)),
            "a different building still blocks"
        );
    }

    fn boat_hut(cell: (u16, u16), facing: u8) -> Building {
        Building {
            kind: BuildingKind::BoatHut,
            facing,
            ..hut(cell)
        }
    }

    #[test]
    fn boat_huts_need_the_sea_past_the_jetty_and_land_at_the_door() {
        let m = map();
        assert!(!shore_ok(&m, &boat_hut((40, 30), 0)), "inland");
        assert!(shore_ok(&m, &hut((40, 30))), "other kinds do not care");
        // The sea is at x < 10: the jetty (+z) must point to -x, a quarter turn the other way.
        assert!(
            shore_ok(&m, &boat_hut((10, 30), 6)),
            "jetty to -x, door to +x"
        );
        assert!(!shore_ok(&m, &boat_hut((10, 30), 2)), "door on the water");
        assert!(
            can_place(&m, &boat_hut((10, 30), 6), None),
            "the hut itself on the shore"
        );
        assert_eq!(
            best_facing(&m, &boat_hut((10, 30), 0), 0),
            6,
            "turned to the water"
        );
        assert_eq!(
            best_facing(&m, &boat_hut((10, 30), 6), 6),
            6,
            "kept when it fits"
        );
        assert_eq!(
            best_facing(&m, &boat_hut((40, 30), 2), 2),
            2,
            "nothing fits: as asked"
        );
        assert_eq!(
            to_world(crate::terrain::to_local((300, -700), 3), 3),
            (300, -700)
        );
    }

    /// Land at height 100 inside x 20..=60, z 20..=60 (vertices), sea all around.
    fn island() -> GameMap {
        let mut m = map();
        for z in 0..128 {
            for x in 0..128 {
                let land = (20..=60).contains(&x) && (20..=60).contains(&z);
                m.terrain.set(x, z, if land { 100 } else { 0 });
            }
        }
        m.sites.clear();
        m
    }

    #[test]
    fn a_boat_hut_fits_each_coast_with_its_jetty_out_to_sea() {
        let m = island();
        // Corner cells right inside each coast, and the facing that points the jetty (+z) to sea.
        let coasts = [((40, 59), 0), ((59, 40), 2), ((40, 20), 4), ((20, 40), 6)];
        for ((x, z), facing) in coasts {
            let b = boat_hut((x, z), facing);
            assert!(
                can_place(&m, &b, None),
                "coast at ({x}, {z}) facing {facing}"
            );
            for wrong in [0, 2, 4, 6].into_iter().filter(|&f| f != facing) {
                assert!(
                    !can_place(&m, &boat_hut((x, z), wrong), None),
                    "({x}, {z}) facing {wrong}: jetty on land or door in the sea"
                );
            }
            for start in [0, 2, 4, 6] {
                assert_eq!(
                    best_facing(&m, &boat_hut((x, z), start), start),
                    facing,
                    "turns itself from {start}"
                );
            }
        }
    }

    #[test]
    fn a_boat_hut_is_refused_inland_in_the_sea_and_on_a_thin_spit() {
        let mut m = island();
        assert!(
            !can_place(&m, &boat_hut((40, 40), 0), None),
            "inland: no sea past the jetty"
        );
        assert!(!can_place(&m, &boat_hut((40, 70), 0), None), "in the sea");
        assert!(
            !can_place(&m, &boat_hut((40, 61), 0), None),
            "the hut itself off the coast"
        );
        // A spit one cell wide: sea on both ends of every turn, the door always gets wet.
        for z in 20..=60 {
            for x in 20..=60 {
                m.terrain
                    .set(x, z, if x == 40 || x == 41 { 100 } else { 0 });
            }
        }
        for facing in [0, 2, 4, 6] {
            assert!(
                !shore_ok(&m, &boat_hut((40, 40), facing)),
                "spit, facing {facing}"
            );
        }
    }

    #[test]
    fn the_jetty_needs_its_middle_and_one_corner_over_the_sea() {
        let b = boat_hut((40, 59), 0);
        // The height point nearest each test point: raising it puts that point on land only.
        let [left, middle, right] = beyond_side(&b, 1).map(|p| {
            (
                ((p.0 as u32 + 256) / 512) as i32,
                ((p.1 as u32 + 256) / 512) as i32,
            )
        });
        let raise = |m: &mut GameMap, (x, z): (i32, i32)| m.terrain.set(x, z, 100);
        let mut m = island();
        raise(&mut m, left);
        assert!(shore_ok(&m, &b), "one corner on land is fine");
        raise(&mut m, right);
        assert!(!shore_ok(&m, &b), "both corners on land");
        let mut m = island();
        raise(&mut m, middle);
        assert!(!shore_ok(&m, &b), "the middle on land");
    }

    #[test]
    fn a_boat_hut_on_the_shore_still_minds_other_blockers() {
        let mut m = island();
        assert!(can_place(&m, &boat_hut((40, 59), 0), None));
        m.add_building(hut((41, 57)));
        assert!(
            !can_place(&m, &boat_hut((40, 59), 0), None),
            "overlaps a hut"
        );
        m.buildings.clear();
        m.trees.push(Tree::new((40, 59), 0, 3));
        assert!(
            !can_place(&m, &boat_hut((40, 59), 0), None),
            "a tree with wood"
        );
        assert!(
            shore_ok(&m, &boat_hut((40, 59), 0)),
            "the shore itself is fine"
        );
    }

    /// Every boat hut of the original levels fits the rule (skipped without an install).
    #[test]
    fn the_original_levels_boat_huts_fit_the_shore_rule() {
        let Some(levels) = pop3_format::install::find_install()
            .map(|i| pop3_format::install::subdir(&i, "levels"))
        else {
            return;
        };
        let Ok(dir) = std::fs::read_dir(&levels) else {
            return;
        };
        let mut checked = 0;
        for path in dir.flatten().map(|e| e.path()) {
            let name = path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_lowercase();
            if !(name.starts_with("levl") && name.ends_with(".dat")) {
                continue;
            }
            let Ok(m) = GameMap::load_original(&path) else {
                continue;
            };
            for b in m
                .buildings
                .iter()
                .filter(|b| b.kind == BuildingKind::BoatHut)
            {
                assert!(
                    shore_ok(&m, b),
                    "{name}: boat hut at {:?} facing {}",
                    (b.x / 512, b.z / 512),
                    b.facing
                );
                assert_eq!(
                    best_facing(&m, b, b.facing),
                    b.facing,
                    "{name}: the level's facing is kept"
                );
                checked += 1;
            }
        }
        // The levels' eleventh is on level 10's island, sunk at the start (`crate::sunken`).
        assert!(checked == 0 || checked >= 10, "found {checked} boat huts");
    }

    #[test]
    fn a_refused_plan_says_why() {
        let mut m = map();
        m.build_anywhere = false;
        m.sites.clear();
        m.buildings.clear();
        m.trees.clear();
        assert_eq!(refusal(&m, &hut((30, 30))), Some(Refusal::TooFar));
        m.build_anywhere = true;
        assert_eq!(refusal(&m, &hut((30, 30))), None);
        m.terrain.set(31, 31, 100 + STEEP_SPREAD + 1);
        assert_eq!(refusal(&m, &hut((30, 30))), Some(Refusal::TooSteep));
        for z in 26..=34 {
            (26..=31).for_each(|x| m.terrain.set(x, z, 0));
        }
        assert_eq!(refusal(&m, &hut((32, 30))), Some(Refusal::Water));
        m.add_building(hut((50, 50)));
        assert_eq!(refusal(&m, &hut((50, 50))), Some(Refusal::TooClose));
        assert_eq!(refusal(&m, &hut((53, 50))), Some(Refusal::TooClose));
    }

    #[test]
    fn steep_ground_blocks_the_whole_building() {
        let mut m = map();
        assert!(!too_steep(&m, &hut((30, 30))));
        m.terrain.set(31, 31, 100 + STEEP_SPREAD + 1);
        assert!(too_steep(&m, &hut((30, 30))));
        assert!(!can_place(&m, &hut((30, 30)), None));
    }
}
