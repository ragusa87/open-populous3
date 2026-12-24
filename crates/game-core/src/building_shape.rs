//! Buildings' shapes from the install (rev/buildings.md "Shape records: anchor, origin, points (objects/shapes.dat)",
//! rev/fire.md "A burning building's fire points" [exe, files]): each building object's shape per facing
//! (`objs0-0.dat`), and each shape's fire points (`shapes.dat`). Without the install, `Building::fire_points`' guesses.

use crate::building::{Building, Entry, building_object};
use crate::map::GameMap;
use crate::unit::torus_delta;
use pop3_format::shapes::Shape;
use std::path::Path;

/// A spell's fire's flame multiplier + 1: a building fire of this size is drawn as one.
pub const SPELL_FIRE_SIZE: u8 = 32;

#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ShapeTable {
    shapes: Vec<Shape>,
    /// Each object's shape for facings 0-3 (bank 0 numbering).
    objects: Vec<[u8; 4]>,
}

impl ShapeTable {
    pub fn new(shapes: Vec<Shape>, objects: Vec<[u8; 4]>) -> Self {
        ShapeTable { shapes, objects }
    }

    /// `objects/shapes.dat` and `objects/objs0-0.dat` of the install holding the levels directory `levels`.
    pub fn load(levels: &Path) -> Option<Self> {
        let objects = pop3_format::install::subdir(levels.parent()?, "objects");
        let read = |name: &str| std::fs::read(pop3_format::find_file(&objects, name)?).ok();
        let shapes = pop3_format::shapes::parse(&read("shapes.dat")?).ok()?;
        let objects = pop3_format::shapes::object_shapes(&read("objs0-0.dat")?);
        Some(ShapeTable::new(shapes, objects))
    }

    /// The shape of building `b`, by its object and facing.
    pub fn shape_of(&self, b: &Building) -> Option<&Shape> {
        let object = building_object(b.kind, b.owner, b.style)?;
        let quarter = (b.facing / 2 % 4) as usize;
        let shape = *self.objects.get(object)?.get(quarter)?;
        self.shapes.get(shape as usize)
    }

    /// The door and walk-in points of building `b`, from its centre.
    pub fn entry_of(&self, b: &Building) -> Option<Entry> {
        let shape = self.shape_of(b)?;
        let anchor = (b.x & !511, b.z & !511);
        let centre = b.centre();
        let offset = |point| {
            let at = shape_point(shape, anchor, point);
            (torus_delta(centre.0, at.0), torus_delta(centre.1, at.1))
        };
        Some(Entry {
            door: offset(shape.door),
            walk_in: offset(shape.walk_in),
        })
    }
}

/// Units a step of a shape's door and walk-in points ("Shape records" [exe]).
const POINT_STEP: u16 = 64;

/// The corner of `shape`'s grid for a building anchored at `anchor` (the corner of its cell): the anchor less the
/// origin's half cells.
fn grid_corner(shape: &Shape, anchor: (u16, u16)) -> (u16, u16) {
    (
        anchor.0.wrapping_sub(shape.origin.0 as u16 * 256),
        anchor.1.wrapping_sub(shape.origin.1 as u16 * 256),
    )
}

/// The door or walk-in `point` of `shape` on the map.
fn shape_point(shape: &Shape, anchor: (u16, u16), point: (u8, u8)) -> (u16, u16) {
    let corner = grid_corner(shape, anchor);
    (
        corner.0.wrapping_add(point.0 as u16 * POINT_STEP),
        corner.1.wrapping_add(point.1 as u16 * POINT_STEP),
    )
}

/// One of a burning building's fires: where, and its flame's size (`SPELL_FIRE_SIZE` a spell fire's).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BuildingFire {
    pub at: (u16, u16),
    pub size: u8,
}

/// The fires of a building anchored at `anchor` (the corner of its cell) with `shape`: from the shape grid's corner
/// (the anchor less the origin's half cells), 32-unit steps; its multiplier + 1 the size.
pub fn shape_fires(shape: &Shape, anchor: (u16, u16)) -> Vec<BuildingFire> {
    let corner = grid_corner(shape, anchor);
    shape
        .fires
        .iter()
        .flatten()
        .map(|p| BuildingFire {
            at: (
                corner.0.wrapping_add(p.x as u16 * 32),
                corner.1.wrapping_add(p.z as u16 * 32),
            ),
            size: p.mult.saturating_add(1),
        })
        .collect()
}

impl GameMap {
    /// Building `k` takes its shape's door and walk-in points (`Building::entry`): when added, and again when its kind
    /// changes. Those inside leave by the new door.
    pub(crate) fn fit_entry(&mut self, k: usize) {
        let Some(shapes) = &self.shapes else {
            return;
        };
        let b = &mut self.buildings[k];
        b.entry = shapes.entry_of(b);
        let (id, door) = (b.id, b.door());
        for inside in self.units.iter_mut().filter_map(|u| u.inside.as_mut()) {
            if inside.building == id {
                inside.door = door;
            }
        }
    }

    /// Where building `b`'s fires burn: its shape's fire points with the install's shapes (none for a shape
    /// without), else our guesses at a spell fire's size.
    pub fn building_fires(&self, b: &Building) -> Vec<BuildingFire> {
        if let Some(shape) = self.shapes.as_ref().and_then(|t| t.shape_of(b)) {
            return shape_fires(shape, (b.x & !511, b.z & !511));
        }
        b.fire_points()
            .into_iter()
            .map(|at| BuildingFire {
                at,
                size: SPELL_FIRE_SIZE,
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::building::BuildingKind;
    use crate::tribes::TribeId;
    use pop3_format::shapes::FirePoint;

    fn shape() -> Shape {
        let mut fires = [None; 6];
        fires[0] = Some(FirePoint {
            x: 16,
            mult: 40,
            z: 48,
        });
        fires[3] = Some(FirePoint {
            x: 0,
            mult: 0,
            z: 8,
        });
        Shape {
            width: 3,
            height: 3,
            origin: (2, 2),
            fires,
            ..Shape::default()
        }
    }

    #[test]
    fn fires_count_from_the_grid_corner_in_32_unit_steps() {
        let fires = shape_fires(&shape(), (10 * 512, 20 * 512));
        assert_eq!(
            fires,
            vec![
                BuildingFire {
                    at: (9 * 512 + 512, 19 * 512 + 3 * 512),
                    size: 41
                },
                BuildingFire {
                    at: (9 * 512, 19 * 512 + 256),
                    size: 1
                },
            ]
        );
    }

    #[test]
    fn a_building_s_door_and_walk_in_points_are_its_shape_s() {
        let mut map = GameMap::sandbox_walk();
        let (x, z) = (10 * 512, 10 * 512);
        let plain = Building::new(BuildingKind::WarriorTraining, TribeId::Blue, x, z, 2);
        let object = building_object(plain.kind, plain.owner, 0).unwrap();
        let mut objects = vec![[0; 4]; object + 1];
        objects[object] = [0, 1, 0, 0];
        let mut shapes = vec![Shape::default(); 2];
        shapes[1] = Shape {
            origin: (4, 4),
            door: (2, 22),
            walk_in: (20, 18),
            ..shape()
        };
        map.shapes = Some(ShapeTable::new(shapes, objects));
        let id = map.add_building(plain);
        let b = map.building(id).unwrap();
        let corner = (x - 1024, z - 1024);
        assert_eq!(b.door(), (corner.0 + 2 * 64, corner.1 + 22 * 64));
        assert_eq!(b.middle(), (corner.0 + 20 * 64, corner.1 + 18 * 64));
        assert_eq!(b.pile_point(1), b.door(), "the pile lies there");
    }

    /// The door is on the -z, -x, +z, +x side for facings 0-3, outside the walls, for every kind, ours and the
    /// install's alike (rev/buildings.md "Building placement: spacing, facing, footprints, styles, add-ons").
    #[test]
    fn every_door_is_on_its_facing_s_side_outside_the_walls() {
        let shapes = pop3_format::install::find_install()
            .and_then(|i| ShapeTable::load(&pop3_format::install::subdir(&i, "levels")));
        let kinds = [1, 2, 3, 4, 5, 6, 7, 8, 13, 15, 18, 19].map(BuildingKind::from_model);
        for (kind, style, facing) in kinds
            .into_iter()
            .flat_map(|k| (0..3).flat_map(move |s| (0..4u8).map(move |f| (k, s, f))))
        {
            let ours = Building {
                style,
                ..Building::new(kind, TribeId::Blue, 40 * 512, 40 * 512, facing * 2)
            };
            let entry = shapes.as_ref().and_then(|t| t.entry_of(&ours));
            for b in [ours.clone(), Building { entry, ..ours }] {
                let (door, centre) = (b.door(), b.centre());
                let d = (torus_delta(centre.0, door.0), torus_delta(centre.1, door.1));
                let side = [-d.1, -d.0, d.1, d.0][facing as usize];
                assert_eq!(side, d.0.abs().max(d.1.abs()), "{kind:?} {facing}: {d:?}");
                let cell = (door.0 as i32 / 512, door.1 as i32 / 512);
                assert!(!b.walled_cells(128).contains(&cell), "{kind:?} {facing}");
            }
        }
    }

    #[test]
    fn a_building_takes_its_object_s_shape_for_its_facing() {
        let mut map = GameMap::sandbox_walk();
        let hut = Building::new(
            BuildingKind::DrumTower,
            TribeId::Blue,
            10 * 512,
            10 * 512,
            2,
        );
        let guessed = map.building_fires(&hut);
        assert!(
            guessed.iter().all(|f| f.size == SPELL_FIRE_SIZE),
            "no table: guesses"
        );
        let object = building_object(hut.kind, hut.owner, 0).unwrap();
        let mut objects = vec![[0; 4]; object + 1];
        objects[object] = [0, 1, 0, 0];
        let mut shapes = vec![Shape::default(); 2];
        shapes[1] = shape();
        map.shapes = Some(ShapeTable::new(shapes, objects));
        assert_eq!(
            map.building_fires(&hut).len(),
            2,
            "facing 2: its second shape"
        );
        let facing_0 = Building { facing: 0, ..hut };
        assert!(
            map.building_fires(&facing_0).is_empty(),
            "a shape without fires"
        );
    }
}
