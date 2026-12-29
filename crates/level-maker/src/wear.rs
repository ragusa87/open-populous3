//! The small shapes of the land, which nobody draws: unevenness, and the marks of rain.

use crate::land::{KEPT, Land};
use game_core::unit::isqrt;
use pop3_format::MAP_SIZE;

/// Ground dropping more than this to a point beside it is rock: rain leaves it alone, so that cliffs stay cliffs.
const ROCK: i32 = 300;
/// How fast water digs: this many 256ths of the drop to the lowest neighbour, times the root of the ground it drains.
const DIG: i32 = 16;

const AROUND: [(i32, i32); 8] = [
    (-1, 0),
    (1, 0),
    (0, -1),
    (0, 1),
    (-1, -1),
    (1, -1),
    (-1, 1),
    (1, 1),
];

/// Smooth noise at a grid point, -256 to 256, a new value every `step` cells (a divisor of the map's size: it joins at
/// the edges).
pub fn noise(seed: u32, step: i32, (x, z): (i32, i32)) -> i32 {
    let size = MAP_SIZE as i32;
    let steps = size / step;
    let (x, z) = (x.rem_euclid(size), z.rem_euclid(size));
    let value = |i: i32, k: i32| {
        let n = (i.rem_euclid(steps) + k.rem_euclid(steps) * steps) as u32;
        let mut v = (n ^ seed ^ (step as u32) << 20).wrapping_mul(0x9E37_79B9);
        v ^= v >> 15;
        v = v.wrapping_mul(0x85EB_CA6B);
        v ^= v >> 13;
        (v % 513) as i32 - 256
    };
    let (i, k, u, w) = (x / step, z / step, x % step, z % step);
    let mix = |a: i32, b: i32, t: i32| a + (b - a) * crate::land::eased(t, step, 256) / 256;
    mix(
        mix(value(i, k), value(i + 1, k), u),
        mix(value(i, k + 1), value(i + 1, k + 1), u),
        w,
    )
}

/// How far a drawn edge is off at a point, 256ths of a cell, up to four cells and mostly under two: large curves with small ones on them.
pub fn ragged(seed: u32, p: (i32, i32)) -> i32 {
    noise(seed, 16, p) * 3 / 2 + noise(seed, 8, p) * 3 / 2 + noise(seed, 4, p)
}

impl Land {
    /// Unevenness at several sizes, up to about half of `amount` on low ground and twice it on hills 450 high; none
    /// where it is kept (villages, ramps), and the coast stays in place.
    pub fn roughen(&mut self, amount: i32) -> &mut Self {
        for p in Self::points() {
            let i = Self::index(p);
            let h = self.heights[i];
            if h <= 0 {
                continue;
            }
            let of = |step| noise(self.seed ^ 0x524F, step, p);
            let uneven = (of(8) * 4 + of(4) * 2 + of(2)) / 7;
            let share = amount * (64 + h) / 256 * (KEPT - self.kept[i]) / KEPT;
            self.heights[i] = (h + uneven * share / 256).max(h / 2).max(1);
        }
        self
    }

    /// `years` of rain: water runs down from point to point and digs where much of it meets, so that slopes get gullies
    /// and valleys, and what is left softens. Not where the ground is kept, nor on cliffs; the coast stays in place.
    pub fn weather(&mut self, years: u32) -> &mut Self {
        for _ in 0..years {
            self.rain();
            self.soften();
        }
        self
    }

    /// The heights beside `p`, sea included.
    fn beside(&self, p: (i32, i32)) -> [(usize, i32); 8] {
        AROUND.map(|(dx, dz)| {
            let i = Self::index((p.0 + dx, p.1 + dz));
            (i, self.heights[i])
        })
    }

    /// How much of the point `p` may change, 0 to `KEPT`.
    fn loose(&self, p: (i32, i32)) -> i32 {
        let i = Self::index(p);
        let h = self.heights[i];
        let rock = self
            .beside(p)
            .iter()
            .any(|&(_, other)| (h - other).abs() > ROCK);
        if h <= 0 || rock {
            0
        } else {
            KEPT - self.kept[i]
        }
    }

    fn rain(&mut self) {
        let mut down: Vec<(i32, i32)> = Self::points().filter(|&p| self.height(p) > 0).collect();
        // The highest first; those as high in the map's order, for the same land everywhere.
        down.sort_by_key(|&p| (-self.height(p), Self::index(p)));
        let mut water = vec![1u32; self.heights.len()];
        let mut after = self.heights.clone();
        for p in down {
            let i = Self::index(p);
            let (next, lowest) = self
                .beside(p)
                .into_iter()
                .min_by_key(|&(_, h)| h)
                .expect("eight points beside each");
            let drop = self.heights[i] - lowest;
            if drop <= 0 {
                continue;
            }
            water[next] += water[i];
            let dug = drop * (isqrt(water[i]) as i32 * DIG).min(128) / 256;
            after[i] = (after[i] - dug * self.loose(p) / KEPT).max(1);
        }
        self.heights = after;
    }

    fn soften(&mut self) {
        let mut after = self.heights.clone();
        for p in Self::points() {
            let loose = self.loose(p);
            if loose == 0 {
                continue;
            }
            let (sum, land) = self
                .beside(p)
                .iter()
                .filter(|(_, h)| *h > 0)
                .fold((0, 0), |(sum, n), (_, h)| (sum + h, n + 1));
            if land > 0 {
                let i = Self::index(p);
                let h = self.heights[i];
                after[i] = (h + (sum / land - h) * loose / KEPT / 8).max(1);
            }
        }
        self.heights = after;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::land::Shore::Beach;

    fn island() -> Land {
        let mut land = Land::sea(9);
        let shore = [(50, 50), (78, 50), (78, 78), (50, 78)].map(|p| (p, Beach(10)));
        land.coast(&shore, 300);
        land
    }

    #[test]
    fn the_noise_joins_at_the_edges_and_changes_with_the_seed() {
        for step in [2, 8, 16] {
            let of = |seed| {
                (0..128)
                    .map(|x| noise(seed, step, (x, 5)))
                    .collect::<Vec<_>>()
            };
            assert_eq!(noise(1, step, (128, 5)), noise(1, step, (0, 5)));
            assert_ne!(of(1), of(2));
            assert!(of(1).iter().all(|n| n.abs() <= 256));
        }
        assert!((noise(1, 16, (127, 9)) - noise(1, 16, (0, 9))).abs() < 100);
    }

    #[test]
    fn neither_roughening_nor_rain_moves_the_coast() {
        let mut land = island();
        let sea: Vec<bool> = land.heights.iter().map(|&h| h == 0).collect();
        land.roughen(120).weather(10);
        let now: Vec<bool> = land.heights.iter().map(|&h| h == 0).collect();
        assert_eq!(sea, now);
    }

    #[test]
    fn rain_digs_gullies_where_the_water_meets() {
        // A slope down to z = 40, with a slight fold at x = 64.
        let mut land = Land::sea(1);
        for z in 20..40 {
            for x in 50..79 {
                let fold = (x - 64i32).abs().min(4) * 6;
                land.heights[Land::index((x, z))] = (40 - z) * 20 + fold;
            }
        }
        let depth = |l: &Land| l.height((68, 34)) - l.height((64, 34));
        let before = depth(&land);
        land.weather(4);
        assert!(depth(&land) > before, "{} {before}", depth(&land));
    }

    #[test]
    fn the_same_land_every_time() {
        let make = || {
            let mut land = island();
            land.roughen(60).weather(5);
            land.heights
        };
        assert_eq!(make(), make());
    }
}
