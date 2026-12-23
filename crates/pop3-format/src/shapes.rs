//! `objects/shapes.dat` (rev/buildings.md "Facing", rev/fire.md "A burning building's fire points" [exe, files]):
//! 64 records of 48 bytes, one per building shape (four facings each): its width and height, origin, walk-in and door
//! points, and up to six fire points.

pub const FILE_SIZE: usize = SHAPES * RECORD;
pub const SHAPES: usize = 64;
const RECORD: usize = 48;
const FIRE_POINTS_AT: usize = 0x1A;
pub const FIRE_POINTS: usize = 6;
/// The byte of an `objs` record holding its shape base (objects.md "Records").
pub const OBJECT_SHAPE_BASE: usize = 44;
const OBJECT_RECORD: usize = 54;

/// One fire point: offsets from the shape grid's corner in 32-unit steps, and its flame's multiplier.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct FirePoint {
    pub x: u8,
    pub mult: u8,
    pub z: u8,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Shape {
    pub width: u8,
    pub height: u8,
    pub origin: (u8, u8),
    pub walk_in: (u8, u8),
    pub door: (u8, u8),
    /// The points with a fire (an all-zero point has none), in file order.
    pub fires: [Option<FirePoint>; FIRE_POINTS],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BadSize {
    pub expected: usize,
    pub found: usize,
}

impl std::fmt::Display for BadSize {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "expected {} bytes, found {}", self.expected, self.found)
    }
}

impl std::error::Error for BadSize {}

/// The shapes of `shapes.dat`.
pub fn parse(data: &[u8]) -> Result<Vec<Shape>, BadSize> {
    if data.len() != FILE_SIZE {
        return Err(BadSize {
            expected: FILE_SIZE,
            found: data.len(),
        });
    }
    Ok(data
        .chunks_exact(RECORD)
        .map(|r| Shape {
            width: r[0],
            height: r[1],
            origin: (r[2], r[3]),
            walk_in: (r[4], r[5]),
            door: (r[6], r[7]),
            fires: std::array::from_fn(|k| {
                let p = &r[FIRE_POINTS_AT + 3 * k..FIRE_POINTS_AT + 3 * k + 3];
                (p != [0, 0, 0]).then_some(FirePoint {
                    x: p[0],
                    mult: p[1],
                    z: p[2],
                })
            }),
        })
        .collect())
}

/// Each `objs` record's shape base (`objs0-N.dat`, 54-byte records).
pub fn shape_bases(objs: &[u8]) -> Vec<u8> {
    objs.chunks_exact(OBJECT_RECORD)
        .map(|r| r[OBJECT_SHAPE_BASE])
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_record_s_points_and_fires() {
        let mut d = vec![0u8; FILE_SIZE];
        let r = RECORD * 5;
        d[r..r + 8].copy_from_slice(&[4, 4, 2, 2, 2, 3, 2, 0]);
        d[r + FIRE_POINTS_AT..r + FIRE_POINTS_AT + 3].copy_from_slice(&[10, 40, 20]);
        d[r + FIRE_POINTS_AT + 6..r + FIRE_POINTS_AT + 9].copy_from_slice(&[0, 0, 5]);
        let shapes = parse(&d).unwrap();
        assert_eq!(shapes.len(), SHAPES);
        let s = shapes[5];
        assert_eq!(
            (s.width, s.height, s.origin, s.door),
            (4, 4, (2, 2), (2, 0))
        );
        assert_eq!(
            s.fires[0],
            Some(FirePoint {
                x: 10,
                mult: 40,
                z: 20
            })
        );
        assert_eq!(s.fires[1], None, "all zero: no fire");
        assert_eq!(
            s.fires[2].map(|p| p.z),
            Some(5),
            "one zero byte is still a point"
        );
        assert!(parse(&d[..10]).is_err());
    }

    #[test]
    fn the_shape_base_is_byte_44_of_each_object() {
        let mut objs = vec![0u8; OBJECT_RECORD * 3];
        objs[OBJECT_RECORD * 2 + 44] = 9;
        assert_eq!(shape_bases(&objs), vec![0, 0, 9]);
    }
}
