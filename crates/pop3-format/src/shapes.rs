//! `objects/shapes.dat` (rev/buildings.md "Facing", rev/fire.md "A burning building's fire points" [exe, files]):
//! 64 records of 48 bytes, one per building shape and facing (points in world axes, no rotation): its width and height,
//! origin, walk-in and door points, and up to six fire points; the footprint masks follow the records (the shipped file
//! is 4604 bytes; rev/buildings.md "Shape records: anchor, origin, points (objects/shapes.dat)").

/// The records' bytes; the masks after them are not read.
pub const RECORDS_SIZE: usize = SHAPES * RECORD;
pub const SHAPES: usize = 64;
const RECORD: usize = 48;
const FIRE_POINTS_AT: usize = 0x1A;
pub const FIRE_POINTS: usize = 6;
/// The bytes of an `objs` record holding its shape for each of the 4 facings (objects.md "Records").
pub const OBJECT_SHAPES: usize = 44;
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
    /// Cells.
    pub width: u8,
    pub height: u8,
    /// Half cells from the grid's corner (lowest x, z) to the building's anchor.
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
    if data.len() < RECORDS_SIZE {
        return Err(BadSize {
            expected: RECORDS_SIZE,
            found: data.len(),
        });
    }
    Ok(data[..RECORDS_SIZE]
        .as_chunks::<RECORD>()
        .0
        .iter()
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

/// Each `objs` record's shape for each facing (`objs0-N.dat`, 54-byte records from offset 0).
pub fn object_shapes(objs: &[u8]) -> Vec<[u8; 4]> {
    objs.as_chunks::<OBJECT_RECORD>()
        .0
        .iter()
        .map(|r| std::array::from_fn(|f| r[OBJECT_SHAPES + f]))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_record_s_points_and_fires() {
        let mut d = vec![0u8; 4604];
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
    fn an_object_has_a_shape_per_facing_from_byte_44() {
        let mut objs = vec![0u8; OBJECT_RECORD * 3];
        objs[OBJECT_RECORD * 2 + 44..OBJECT_RECORD * 2 + 48].copy_from_slice(&[39, 40, 41, 42]);
        assert_eq!(object_shapes(&objs)[2], [39, 40, 41, 42]);
    }
}
