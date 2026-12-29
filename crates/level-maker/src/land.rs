//! Shaping a level's ground over the sea: the large shapes are drawn through a few points, by hand, the small ones added
//! by `wear`. In integers, so that the files come out the same on every machine. Points and widths are in cells, x to
//! the right and z down on the picture (`picture`), heights 0 (sea) to 1024. Called in this order: coasts, ridges,
//! valleys and plateaus, then villages and ramps, then `roughen` and `weather`.

use crate::curve::{CELL, Curve, away, length};
use crate::wear::{noise, ragged};
use game_core::walkable::WALK_ALT_DIFF2_SHALLOW;
use pop3_format::{Level, MAP_SIZE};

/// `kept` of ground nothing small may change.
pub const KEPT: i32 = 256;

/// The heights being shaped, one per grid point.
pub struct Land {
    pub(crate) heights: Vec<i32>,
    /// How much of each point `roughen` and `weather` leave as it is, 0 to `KEPT`: villages and ramps.
    pub(crate) kept: Vec<i32>,
    /// Which small shapes it takes.
    pub(crate) seed: u32,
}

/// A coast at one of its points.
#[derive(Clone, Copy, Debug)]
pub enum Shore {
    /// Rising from the water to the land's height over so many cells.
    Beach(i32),
    /// Straight up. It stops people where the land is higher than `WALK_ALT_DIFF2` (384), else it only looks steep.
    Cliff,
}

/// A ridge at one of its points: `height` more than the ground, down to nothing `left` and `right` cells from its
/// crest, as seen walking along it.
#[derive(Clone, Copy, Debug)]
pub struct Crest {
    pub at: (i32, i32),
    pub height: i32,
    pub left: i32,
    pub right: i32,
}

/// A valley at one of its points: the ground no higher than `floor` in its middle, itself again `left` and `right` cells
/// away. A floor of 0 is water.
#[derive(Clone, Copy, Debug)]
pub struct Bed {
    pub at: (i32, i32),
    pub floor: i32,
    pub left: i32,
    pub right: i32,
}

pub fn crest(at: (i32, i32), height: i32, left: i32, right: i32) -> Crest {
    Crest {
        at,
        height,
        left,
        right,
    }
}

/// As wide on both sides.
pub fn bed(at: (i32, i32), floor: i32, half: i32) -> Bed {
    Bed {
        at,
        floor,
        left: half,
        right: half,
    }
}

impl Land {
    pub fn sea(seed: u32) -> Self {
        Land {
            heights: vec![0; MAP_SIZE * MAP_SIZE],
            kept: vec![0; MAP_SIZE * MAP_SIZE],
            seed,
        }
    }

    pub(crate) fn index((x, z): (i32, i32)) -> usize {
        let wrap = |v: i32| v.rem_euclid(MAP_SIZE as i32) as usize;
        wrap(z) * MAP_SIZE + wrap(x)
    }

    pub fn height(&self, cell: (i32, i32)) -> i32 {
        self.heights[Self::index(cell)]
    }

    /// Every point of the map.
    pub(crate) fn points() -> impl Iterator<Item = (i32, i32)> {
        let size = MAP_SIZE as i32;
        (0..size * size).map(move |i| (i % size, i / size))
    }

    /// Land `height` high inside the outline through `points`, a little ragged. Joined to what is there: the higher of
    /// both.
    pub fn coast(&mut self, points: &[((i32, i32), Shore)], height: i32) -> &mut Self {
        let outline = Curve::closed(
            &points
                .iter()
                .map(|&(at, shore)| {
                    let beach = match shore {
                        Shore::Beach(cells) => cells.max(1) * CELL,
                        Shore::Cliff => 1,
                    };
                    (at, [beach])
                })
                .collect::<Vec<_>>(),
        );
        for p in Self::points() {
            let (depth, [beach]) = outline.depth(p);
            let h = eased(depth + ragged(self.seed, p), beach, height);
            let here = &mut self.heights[Self::index(p)];
            *here = h.max(*here);
        }
        self
    }

    /// Higher ground along a crest; on land only, and less by the water, whose coast it leaves in place.
    pub fn ridge(&mut self, crest: &[Crest]) -> &mut Self {
        let line = Curve::open(
            &crest
                .iter()
                .map(|c| (c.at, [c.height, c.left * CELL, c.right * CELL]))
                .collect::<Vec<_>>(),
        );
        for p in Self::points() {
            let near = line.near(p);
            let [height, left, right] = near.values;
            let width = between(left, right, near.side).max(1);
            let up = (width - near.distance).max(0);
            // Between a cone and a round hill: a crest that shows.
            let rise = (eased(up, width, height) + height * up / width) / 2;
            let h = &mut self.heights[Self::index(p)];
            *h += rise * (*h).clamp(0, FULL_LAND) / FULL_LAND;
        }
        self
    }

    /// Lower ground along a bed, flat over its middle third.
    pub fn valley(&mut self, bed: &[Bed]) -> &mut Self {
        let line = Curve::open(
            &bed.iter()
                .map(|b| (b.at, [b.floor, b.left * CELL, b.right * CELL]))
                .collect::<Vec<_>>(),
        );
        for p in Self::points() {
            let near = line.near(p);
            let [floor, left, right] = near.values;
            let width = between(left, right, near.side).max(3);
            let share = eased(width - near.distance, width * 2 / 3, 256);
            let h = &mut self.heights[Self::index(p)];
            *h -= (*h - floor).max(0) * share / 256;
        }
        self
    }

    /// Ground `height` high inside the outline through `points`, with a straight edge: a cliff nobody climbs where it
    /// stands more than `WALK_ALT_DIFF2` (384) over the ground around. `ramp` leads up.
    pub fn plateau(&mut self, points: &[(i32, i32)], height: i32) -> &mut Self {
        let outline = Curve::closed(&points.iter().map(|&p| (p, [])).collect::<Vec<_>>());
        for p in Self::points() {
            if outline.depth(p).0 + ragged(self.seed, p) / 2 > 0 {
                let h = &mut self.heights[Self::index(p)];
                *h = height.max(*h);
            }
        }
        self
    }

    /// A way `width` cells wide (3 at least) along `points`, rising evenly from the ground at the first to the ground at
    /// the last, gentle enough to walk. Panics when it is too short for that, saying how long it has to be.
    pub fn ramp(&mut self, points: &[(i32, i32)], width: i32) -> &mut Self {
        assert!(width >= 3, "a ramp is 3 cells wide at least");
        let line = Curve::open(&points.iter().map(|&p| (p, [])).collect::<Vec<_>>());
        let (from, to) = (
            self.height(points[0]),
            self.height(points[points.len() - 1]),
        );
        // A cell's corners differ by its rise both ways when the ramp goes across the grid.
        let cells =
            ((to - from).unsigned_abs() * 3 / 2).div_ceil(WALK_ALT_DIFF2_SHALLOW as u32) as i32;
        assert!(
            line.length() >= cells * CELL,
            "a ramp from {from} to {to} needs {cells} cells"
        );
        for p in Self::points() {
            let near = line.near(p);
            if near.distance <= width * CELL / 2 {
                let i = Self::index(p);
                self.heights[i] = from + (to - from) * near.along / line.length();
                self.kept[i] = KEPT;
            }
        }
        self
    }

    /// Ground to build on: the height of `centre` over `radius` cells and unevenly a little further, eased into the land
    /// around it; the beaches stay.
    pub fn village(&mut self, centre: (i32, i32), radius: i32) -> &mut Self {
        let height = self.height(centre);
        let middle = (centre.0 * CELL, centre.1 * CELL);
        for p in Self::points() {
            let distance = length(away((p.0 * CELL, p.1 * CELL), middle));
            let further = (noise(self.seed ^ 0x56, 4, p) + 256) * radius / 8;
            let share = eased(
                radius * CELL * 3 / 2 + further - distance,
                radius * CELL / 2,
                KEPT,
            );
            let i = Self::index(p);
            let h = self.heights[i];
            let share = share * (h * 2).clamp(0, height) / height.max(1);
            self.heights[i] = h + (height - h) * share / KEPT;
            self.kept[i] = self.kept[i].max(share);
        }
        self
    }

    pub fn into_level(self) -> Level {
        Level {
            heights: self
                .heights
                .iter()
                .map(|&h| h.clamp(0, 1024) as u16)
                .collect(),
            ..Level::empty()
        }
    }
}

/// The land from which a ridge has its whole height.
const FULL_LAND: i32 = 80;

/// From `left` at side -256 to `right` at 256.
fn between(left: i32, right: i32, side: i32) -> i32 {
    (left + right) / 2 + (right - left) * side / 512
}

/// 0 up to `inside` 0, `height` from `width` on, eased at both ends.
pub(crate) fn eased(inside: i32, width: i32, height: i32) -> i32 {
    let t = inside.clamp(0, width) * 256 / width;
    height * (t * t * (768 - 2 * t) / 65536) / 256
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::checks::Checks;
    use Shore::{Beach, Cliff};

    /// Land 100 high round (64, 64), 14 cells or so each way, a cliff to its left.
    fn island() -> Land {
        let mut land = Land::sea(3);
        land.coast(
            &[
                ((50, 54), Cliff),
                ((64, 50), Beach(4)),
                ((78, 54), Beach(4)),
                ((78, 74), Beach(4)),
                ((64, 78), Beach(4)),
                ((50, 74), Cliff),
            ],
            100,
        );
        land
    }

    #[test]
    fn a_rise_goes_from_nothing_to_its_height() {
        assert_eq!(
            [-5, 0, 50, 100, 500].map(|i| eased(i, 100, 80)),
            [0, 0, 40, 80, 80]
        );
    }

    #[test]
    fn a_coast_has_its_beaches_and_its_cliffs() {
        let land = island();
        let row: Vec<i32> = (40..90).map(|x| land.height((x, 64))).collect();
        assert_eq!((row[0], row[24], row[49]), (0, 100, 0));
        let on_the_way = |half: &[i32]| half.iter().filter(|h| (1..100).contains(*h)).count();
        assert_eq!(on_the_way(&row[..24]), 0, "straight up: {row:?}");
        assert!(on_the_way(&row[24..]) >= 3, "a beach: {row:?}");
    }

    #[test]
    fn a_ridge_is_steeper_on_its_narrow_side_and_leaves_the_sea_alone() {
        let mut land = island();
        let before = land.heights.clone();
        let crest = |x| Crest {
            at: (x, 64),
            height: 300,
            left: 3,
            right: 9,
        };
        land.ridge(&[crest(40), crest(72)]);
        assert!((390..=400).contains(&land.height((64, 64))));
        assert_eq!(
            land.height((64, 60)),
            100,
            "left of the way: up on the picture"
        );
        assert!(land.height((64, 68)) > 200);
        for (h, b) in land.heights.iter().zip(before) {
            assert_eq!(*h == 0, b == 0);
        }
    }

    #[test]
    fn a_valley_lowers_and_never_raises_and_at_0_lets_the_sea_in() {
        let mut land = island();
        let bed = |x, floor| Bed {
            at: (x, 64),
            floor,
            left: 4,
            right: 4,
        };
        land.valley(&[bed(60, 50), bed(70, 50)]);
        assert_eq!((land.height((65, 64)), land.height((65, 70))), (50, 100));
        land.valley(&[bed(60, 90), bed(70, 90)]);
        assert_eq!(land.height((65, 64)), 50);
        land.valley(&[bed(66, 0), bed(80, 0)]);
        assert_eq!(land.height((70, 64)), 0);
    }

    #[test]
    fn a_plateau_is_reached_by_its_ramp_only_worn_or_not() {
        let build = |ramp: bool, worn: bool| {
            let mut land = island();
            land.plateau(&[(58, 56), (70, 56), (70, 68), (58, 68)], 700);
            if ramp {
                land.ramp(&[(64, 74), (56, 73), (54, 62), (61, 62)], 4);
            }
            if worn {
                land.roughen(60).weather(6);
            }
            Checks::new(&land.into_level()).walk((74, 72), (66, 60))
        };
        assert_eq!([build(false, false), build(false, true)], [false, false]);
        assert_eq!([build(true, false), build(true, true)], [true, true]);
    }

    #[test]
    #[should_panic(expected = "needs 5 cells")]
    fn a_ramp_too_steep_to_walk_is_refused() {
        let mut land = island();
        land.plateau(&[(58, 56), (70, 56), (70, 68), (58, 68)], 700);
        land.ramp(&[(66, 71), (66, 67)], 4);
    }

    #[test]
    fn a_village_is_level_and_eased_into_the_land_round_it() {
        let mut land = island();
        let crest = |x, height| Crest {
            at: (x, 60),
            height,
            left: 12,
            right: 12,
        };
        land.ridge(&[crest(54, 100), crest(74, 400)]);
        let at = land.height((66, 66));
        land.village((66, 66), 4).roughen(80).weather(6);
        for (dx, dz) in [(0, 0), (4, 0), (-4, 0), (0, 4), (2, -3)] {
            assert_eq!(land.height((66 + dx, 66 + dz)), at);
        }
        let row: Vec<i32> = (66..80).map(|x| land.height((x, 66))).collect();
        assert!(row.windows(2).all(|w| (w[0] - w[1]).abs() < 160), "{row:?}");
    }
}
