//! Where a person can stand (rev/people.md "Walkable slope"): per quarter cell (256 × 256 units), the corner
//! heights of the cell's triangle it lies in spread at most `WALK_ALT_DIFF2`. A cell is split into two triangles
//! along one of its diagonals (`Diagonal::of`, from its corner heights); the two quarters the fold crosses take all
//! four corners. Computed from the heights when asked, so always current: the original caches it as a bitmap rebuilt
//! locally whenever the ground changes, which gives the same answers. Whole cells blocked by objects or the level's
//! no-access squares are `path::Blocker`s, on top of this.

use crate::terrain::Heightmap;
use pop3_format::WORLD_UNITS_PER_CELL;

/// `WALK_ALT_DIFF2`: the most a quarter's corners may spread for a person to stand on it.
pub const WALK_ALT_DIFF2: u16 = 384;
/// `WALK_ALT_DIFF2_SHALLOW`: the spread of the gentle ground a route is first looked for over (rev/people.md "Route
/// planning and following").
pub const WALK_ALT_DIFF2_SHALLOW: u16 = 210;
/// A quarter cell's side, world units.
pub const QUARTER_SIZE: u32 = WORLD_UNITS_PER_CELL / 2;

/// A cell's corner heights, by compass (−z is north, +x east). The spec's A, B, C, D are `nw` (x, z), `ne` (x+1, z),
/// `sw` (x, z+1) and `se` (x+1, z+1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Corners {
    pub nw: u16,
    pub ne: u16,
    pub sw: u16,
    pub se: u16,
}

impl Corners {
    pub fn of(terrain: &Heightmap, (x, z): (i32, i32)) -> Self {
        Corners {
            nw: terrain.get(x, z),
            ne: terrain.get(x + 1, z),
            sw: terrain.get(x, z + 1),
            se: terrain.get(x + 1, z + 1),
        }
    }
}

/// The fold a cell is split along into two triangles (the original's cell bit 0x1, recomputed with the cell's other
/// terrain fields whenever its corners change).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Diagonal {
    /// From the north-east corner to the south-west one (the spec's "B–C").
    NorthEastSouthWest,
    /// From the north-west corner to the south-east one ("A–D").
    NorthWestSouthEast,
}

impl Diagonal {
    /// The fold that leaves the corner sticking out most from the cell's average in a triangle of its own: north-east
    /// to south-west when that corner is the north-west or south-east one (ties included, so a flat cell too).
    pub fn of(c: &Corners) -> Self {
        let avg = (c.nw as i32 + c.ne as i32 + c.sw as i32 + c.se as i32) >> 2;
        let off = |h: u16| (h as i32 - avg).abs();
        let most = off(c.nw).max(off(c.ne)).max(off(c.sw)).max(off(c.se));
        if off(c.nw) == most || off(c.se) == most {
            Diagonal::NorthEastSouthWest
        } else {
            Diagonal::NorthWestSouthEast
        }
    }
}

/// A cell's four quarters.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Quarter {
    NorthWest,
    NorthEast,
    SouthWest,
    SouthEast,
}

impl Quarter {
    pub const ALL: [Quarter; 4] = [
        Quarter::NorthWest,
        Quarter::NorthEast,
        Quarter::SouthWest,
        Quarter::SouthEast,
    ];

    /// The cell and quarter a position (world units) lies in.
    pub fn at(pos: (u16, u16)) -> ((i32, i32), Quarter) {
        let cell = (
            (pos.0 as u32 / WORLD_UNITS_PER_CELL) as i32,
            (pos.1 as u32 / WORLD_UNITS_PER_CELL) as i32,
        );
        let west = (pos.0 as u32 % WORLD_UNITS_PER_CELL) < QUARTER_SIZE;
        let north = (pos.1 as u32 % WORLD_UNITS_PER_CELL) < QUARTER_SIZE;
        let quarter = match (north, west) {
            (true, true) => Quarter::NorthWest,
            (true, false) => Quarter::NorthEast,
            (false, true) => Quarter::SouthWest,
            (false, false) => Quarter::SouthEast,
        };
        (cell, quarter)
    }
}

/// The ground's height at `pos` (world units), on the cell triangle it lies in (rev/spells.md "Range", "Height").
pub fn height_at(terrain: &Heightmap, pos: (u16, u16)) -> u16 {
    let side = WORLD_UNITS_PER_CELL as i32;
    let (cell, _) = Quarter::at(pos);
    let c = Corners::of(terrain, cell);
    let [nw, ne, sw, se] = [c.nw, c.ne, c.sw, c.se].map(i32::from);
    let (x, z) = (pos.0 as i32 % side, pos.1 as i32 % side);
    let sum = match Diagonal::of(&c) {
        Diagonal::NorthEastSouthWest if x + z <= side => nw * (side - x - z) + ne * x + sw * z,
        Diagonal::NorthEastSouthWest => se * (x + z - side) + sw * (side - x) + ne * (side - z),
        Diagonal::NorthWestSouthEast if x >= z => nw * (side - x) + ne * (x - z) + se * z,
        Diagonal::NorthWestSouthEast => nw * (side - z) + sw * (z - x) + se * x,
    };
    (sum / side) as u16
}

/// The spread of the corner heights that decide a quarter: its triangle's three, or all four when the fold crosses
/// it.
fn spread(c: &Corners, quarter: Quarter) -> u16 {
    let span = |hs: &[u16]| hs.iter().max().unwrap() - hs.iter().min().unwrap();
    match (Diagonal::of(c), quarter) {
        (Diagonal::NorthEastSouthWest, Quarter::NorthWest) => span(&[c.nw, c.ne, c.sw]),
        (Diagonal::NorthEastSouthWest, Quarter::SouthEast) => span(&[c.ne, c.sw, c.se]),
        (Diagonal::NorthWestSouthEast, Quarter::NorthEast) => span(&[c.nw, c.ne, c.se]),
        (Diagonal::NorthWestSouthEast, Quarter::SouthWest) => span(&[c.nw, c.sw, c.se]),
        _ => span(&[c.nw, c.ne, c.sw, c.se]),
    }
}

/// The four quarters of `cell`, by their place on the map's half-cell grid, each with its spread.
pub fn half_cells(terrain: &Heightmap, (x, z): (i32, i32)) -> [((i32, i32), u16); 4] {
    let corners = Corners::of(terrain, (x, z));
    [
        ((0, 0), Quarter::NorthWest),
        ((1, 0), Quarter::NorthEast),
        ((0, 1), Quarter::SouthWest),
        ((1, 1), Quarter::SouthEast),
    ]
    .map(|((dx, dz), q)| ((2 * x + dx, 2 * z + dz), spread(&corners, q)))
}

/// The spread of the half cell `(x, z)` of the map's half-cell grid.
pub fn half_spread(terrain: &Heightmap, (x, z): (i32, i32)) -> u16 {
    half_cells(terrain, (x / 2, z / 2))[(z % 2 * 2 + x % 2) as usize].1
}

/// Whether `quarter` of a cell with `corners` is too steep to stand on.
pub fn steep(corners: &Corners, quarter: Quarter) -> bool {
    spread(corners, quarter) > WALK_ALT_DIFF2
}

/// Whether the ground at `pos` (world units) is too steep to stand on.
pub fn steep_at(terrain: &Heightmap, pos: (u16, u16)) -> bool {
    let (cell, quarter) = Quarter::at(pos);
    steep(&Corners::of(terrain, cell), quarter)
}

/// Whether any quarter of `cell` is gentle enough to stand on.
pub fn any_gentle(terrain: &Heightmap, cell: (i32, i32)) -> bool {
    let corners = Corners::of(terrain, cell);
    Quarter::ALL.iter().any(|&q| !steep(&corners, q))
}

/// Whether any quarter of `cell` spreads at most `limit`.
pub fn any_within(terrain: &Heightmap, cell: (i32, i32), limit: u16) -> bool {
    let corners = Corners::of(terrain, cell);
    Quarter::ALL.iter().any(|&q| spread(&corners, q) <= limit)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn corners(nw: u16, ne: u16, sw: u16, se: u16) -> Corners {
        Corners { nw, ne, sw, se }
    }

    #[test]
    fn the_fold_isolates_the_corner_that_sticks_out_most() {
        assert_eq!(
            Diagonal::of(&corners(400, 0, 0, 0)),
            Diagonal::NorthEastSouthWest,
            "the north-west corner alone"
        );
        assert_eq!(
            Diagonal::of(&corners(0, 400, 0, 0)),
            Diagonal::NorthWestSouthEast,
            "the north-east one"
        );
        assert_eq!(
            Diagonal::of(&corners(0, 0, 0, 400)),
            Diagonal::NorthEastSouthWest
        );
        assert_eq!(
            Diagonal::of(&corners(100, 100, 100, 100)),
            Diagonal::NorthEastSouthWest,
            "flat: a tie, set"
        );
        assert_eq!(
            Diagonal::of(&corners(0, 100, 100, 0)),
            Diagonal::NorthEastSouthWest,
            "a tie with nw counts"
        );
    }

    #[test]
    fn the_height_follows_the_fold() {
        let at = |c: [u16; 4], pos| {
            let mut t = Heightmap::new(8);
            for (k, h) in c.into_iter().enumerate() {
                t.set(2 + k as i32 % 2, 2 + k as i32 / 2, h);
            }
            height_at(&t, pos)
        };
        let middle = (2 * 512 + 256, 2 * 512 + 256);
        assert_eq!(at([400, 0, 0, 0], middle), 0, "the fold runs under it");
        assert_eq!(at([0, 400, 400, 400], middle), 400, "a fold up on a ridge");
        assert_eq!(at([0, 400, 0, 0], middle), 0, "the other fold");
        for c in [[10, 20, 30, 300], [10, 300, 20, 30]] {
            for (k, h) in c.into_iter().enumerate() {
                let pos = (1024 + k as u16 % 2 * 511, 1024 + k as u16 / 2 * 511);
                assert!(at(c, pos).abs_diff(h) <= 2, "corner {k} of {c:?}");
            }
        }
        assert_eq!(at([100, 200, 300, 400], (1024 + 128, 1024 + 64)), 150);
    }

    #[test]
    fn a_cell_with_one_high_corner_keeps_the_opposite_quarters_gentle() {
        let c = corners(500, 100, 100, 0);
        assert_eq!(Diagonal::of(&c), Diagonal::NorthEastSouthWest);
        assert!(steep(&c, Quarter::NorthWest), "500 to 100 in its triangle");
        assert!(!steep(&c, Quarter::SouthEast), "100, 100, 0");
        assert!(
            steep(&c, Quarter::NorthEast) && steep(&c, Quarter::SouthWest),
            "the fold crosses them: all four corners"
        );
    }

    #[test]
    fn the_quarter_of_a_position() {
        assert_eq!(Quarter::at((10, 10)), ((0, 0), Quarter::NorthWest));
        assert_eq!(Quarter::at((512 + 300, 100)), ((1, 0), Quarter::NorthEast));
        assert_eq!(
            Quarter::at((100, 3 * 512 + 256)),
            ((0, 3), Quarter::SouthWest)
        );
        assert_eq!(Quarter::at((511, 511)), ((0, 0), Quarter::SouthEast));
    }

    #[test]
    fn follows_the_ground_at_once() {
        let mut t = Heightmap::new(pop3_format::MAP_SIZE);
        let at = (10 * 512 + 100, 10 * 512 + 100);
        assert!(!steep_at(&t, at));
        t.set(10, 10, 1000);
        assert!(steep_at(&t, at), "no cache to refresh");
        assert!(any_gentle(&t, (10, 10)), "the far quarter stays gentle");
    }
}
