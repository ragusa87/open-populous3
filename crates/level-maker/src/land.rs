//! Shaping a level's ground: islands, hills and hollows over the sea, in integers so that the files come out the same
//! on every machine. Lengths are in 256ths of a cell.

use game_core::unit::isqrt;
use pop3_format::{Level, MAP_SIZE};

const CELL: i32 = 256;

/// The heights being shaped, one per grid point.
pub struct Land {
    heights: Vec<i32>,
    /// Which wobble its coasts take.
    seed: u32,
}

impl Land {
    pub fn sea(seed: u32) -> Self {
        Land {
            heights: vec![0; MAP_SIZE * MAP_SIZE],
            seed,
        }
    }

    /// `f` of each height and the wobbled distance of its point from `centre`.
    fn shape(&mut self, centre: (i32, i32), wobble: i32, f: impl Fn(i32, i32) -> i32) {
        for z in 0..MAP_SIZE as i32 {
            for x in 0..MAP_SIZE as i32 {
                let (dx, dz) = (away(x, centre.0) * CELL, away(z, centre.1) * CELL);
                let distance = isqrt((dx * dx + dz * dz) as u32) as i32;
                let distance = distance + self.noise(x, z) * wobble / CELL;
                let h = &mut self.heights[z as usize * MAP_SIZE + x as usize];
                *h = f(*h, distance);
            }
        }
    }

    /// Land up to `radius` cells round `centre`, `height` high inside a beach of `beach` cells, its coast in or out by
    /// up to a cell and a half. Joined to what is there: the higher of both.
    pub fn island(
        &mut self,
        centre: (i32, i32),
        radius: i32,
        height: i32,
        beach: i32,
    ) -> &mut Self {
        self.shape(centre, CELL * 3 / 2, |h, d| {
            h.max(slope(radius * CELL - d, beach * CELL, height))
        });
        self
    }

    /// `height` more at `centre`, down to nothing at `radius` cells; on land only.
    pub fn hill(&mut self, centre: (i32, i32), radius: i32, height: i32) -> &mut Self {
        self.shape(centre, CELL / 2, |h, d| {
            h + if h > 0 {
                slope(radius * CELL - d, radius * CELL, height)
            } else {
                0
            }
        });
        self
    }

    /// Water in the middle of the land, `radius` cells round `centre`, its banks rising over two cells.
    pub fn lake(&mut self, centre: (i32, i32), radius: i32) -> &mut Self {
        self.shape(centre, CELL / 2, |h, d| {
            h.min(slope(d - radius * CELL, 2 * CELL, h))
        });
        self
    }

    /// Level ground to build on: the height of `cell` for `half` cells on each side.
    pub fn level(&mut self, cell: (i32, i32), half: i32) -> &mut Self {
        let at = |x: i32, z: i32| {
            let wrap = |v: i32| v.rem_euclid(MAP_SIZE as i32) as usize;
            wrap(z) * MAP_SIZE + wrap(x)
        };
        let height = self.heights[at(cell.0, cell.1)];
        for z in -half..=half {
            for x in -half..=half {
                self.heights[at(cell.0 + x, cell.1 + z)] = height;
            }
        }
        self
    }

    /// Smooth noise at a grid point, -256 to 256, a new value every 6 cells or so.
    fn noise(&self, x: i32, z: i32) -> i32 {
        // 128 = 16 steps of 8 cells: it joins at the map's edges.
        const STEP: i32 = 8;
        const STEPS: i32 = MAP_SIZE as i32 / STEP;
        let value = |i: i32, k: i32| {
            let n = (i.rem_euclid(STEPS) + k.rem_euclid(STEPS) * STEPS) as u32;
            let mut v = (n ^ self.seed).wrapping_mul(0x9E37_79B9);
            v ^= v >> 15;
            v = v.wrapping_mul(0x85EB_CA6B);
            v ^= v >> 13;
            (v % 513) as i32 - 256
        };
        let (i, k, u, w) = (x / STEP, z / STEP, x % STEP, z % STEP);
        let mix = |a: i32, b: i32, t: i32| a + (b - a) * slope(t, STEP, 256) / 256;
        mix(
            mix(value(i, k), value(i + 1, k), u),
            mix(value(i, k + 1), value(i + 1, k + 1), u),
            w,
        )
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

/// The short way round the torus from `b` to `a`, cells.
fn away(a: i32, b: i32) -> i32 {
    let size = MAP_SIZE as i32;
    (a - b + size / 2).rem_euclid(size) - size / 2
}

/// 0 up to `inside` 0, `height` from `width` on, eased at both ends.
fn slope(inside: i32, width: i32, height: i32) -> i32 {
    let t = inside.clamp(0, width) * 256 / width;
    height * (t * t * (768 - 2 * t) / 65536) / 256
}

#[cfg(test)]
mod tests {
    use super::*;

    fn height(level: &Level, x: usize, z: usize) -> u16 {
        level.height(x, z)
    }

    #[test]
    fn a_slope_goes_from_nothing_to_its_height() {
        assert_eq!(
            [-5, 0, 50, 100, 500].map(|i| slope(i, 100, 80)),
            [0, 0, 40, 80, 80]
        );
    }

    #[test]
    fn an_island_is_flat_inside_with_the_sea_around_it() {
        let mut land = Land::sea(3);
        land.island((2, 64), 12, 100, 3);
        let level = land.into_level();
        assert_eq!((height(&level, 2, 64), height(&level, 125, 64)), (100, 100));
        assert_eq!((height(&level, 17, 64), height(&level, 64, 64)), (0, 0));
    }

    #[test]
    fn hills_rise_from_land_only_and_lakes_sink_to_the_sea() {
        let mut land = Land::sea(3);
        land.island((64, 64), 14, 100, 3)
            .hill((60, 64), 5, 300)
            .hill((100, 100), 5, 300)
            .lake((70, 64), 2);
        let level = land.into_level();
        assert!(height(&level, 60, 64) > 350);
        assert_eq!((height(&level, 100, 100), height(&level, 70, 64)), (0, 0));
    }

    #[test]
    fn levelled_ground_is_flat() {
        let mut land = Land::sea(3);
        land.island((64, 64), 14, 100, 3)
            .hill((64, 64), 6, 200)
            .level((61, 64), 2);
        let level = land.into_level();
        let at: Vec<u16> = (59..=63).map(|x| height(&level, x, 65)).collect();
        assert!(at.iter().all(|&h| h == at[0] && h > 100), "{at:?}");
    }

    #[test]
    fn the_noise_joins_at_the_edges_and_changes_with_the_seed() {
        let land = Land::sea(1);
        assert!((land.noise(127, 9) - land.noise(0, 9)).abs() < 100);
        let of = |l: &Land| (0..128).map(|x| l.noise(x, 5)).collect::<Vec<_>>();
        assert_ne!(of(&land), of(&Land::sea(2)));
        assert!(of(&land).iter().all(|n| n.abs() <= 256));
    }
}
