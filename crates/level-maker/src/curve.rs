//! Smooth curves through a few points, for the shapes of a level's land: in integers, 256ths of a cell, over a map that
//! wraps. Values given at each point (a width, a height) change smoothly along the curve too.

use game_core::unit::isqrt;
use pop3_format::MAP_SIZE;

pub const CELL: i32 = 256;
const MAP: i32 = MAP_SIZE as i32 * CELL;
/// Straight pieces between two points.
const STEPS: i32 = 8;

/// A point to go through, in cells, and the values there.
pub type Knot<const N: usize> = ((i32, i32), [i32; N]);

#[derive(Clone, Copy)]
struct Dot<const N: usize> {
    /// Unwrapped: each within half a map of the one before.
    at: (i32, i32),
    values: [i32; N],
    along: i32,
}

pub struct Curve<const N: usize> {
    /// A closed curve's last dot is its first again.
    dots: Vec<Dot<N>>,
}

/// The place of a curve nearest to a point.
#[derive(Clone, Copy, Debug)]
pub struct Near<const N: usize> {
    pub distance: i32,
    /// Which side of the curve, on the picture and in the way it goes: -256 its left, 256 its right, in between past an
    /// end.
    pub side: i32,
    /// How far along the curve.
    pub along: i32,
    pub values: [i32; N],
}

impl<const N: usize> Curve<N> {
    pub fn open(knots: &[Knot<N>]) -> Self {
        assert!(knots.len() >= 2, "a curve goes through two points at least");
        Self::through(knots, false)
    }

    /// The last point leads back to the first.
    pub fn closed(knots: &[Knot<N>]) -> Self {
        assert!(knots.len() >= 3, "an outline has three points at least");
        Self::through(knots, true)
    }

    fn through(knots: &[Knot<N>], closed: bool) -> Self {
        let n = knots.len();
        let mut places = vec![(knots[0].0.0 * CELL, knots[0].0.1 * CELL)];
        for (to, _) in &knots[1..] {
            let from = places[places.len() - 1];
            let step = away((to.0 * CELL, to.1 * CELL), from);
            places.push((from.0 + step.0, from.1 + step.1));
        }
        let pick = |k: i32| {
            if closed {
                k.rem_euclid(n as i32) as usize
            } else {
                k.clamp(0, n as i32 - 1) as usize
            }
        };
        let pieces = if closed { n } else { n - 1 } as i32;
        let mut dots: Vec<Dot<N>> = Vec::new();
        for i in 0..pieces * STEPS + 1 {
            let (k, t) = (i / STEPS, i % STEPS);
            let around = [-1, 0, 1, 2].map(|d| pick(k + d));
            let at = (
                smooth(around.map(|p| places[p].0), t),
                smooth(around.map(|p| places[p].1), t),
            );
            let (a, b) = (knots[around[1]].1, knots[around[2]].1);
            let along = dots
                .last()
                .map_or(0, |d| d.along + length((at.0 - d.at.0, at.1 - d.at.1)));
            dots.push(Dot {
                at,
                values: std::array::from_fn(|v| a[v] + (b[v] - a[v]) * t / STEPS),
                along,
            });
        }
        Curve { dots }
    }

    pub fn length(&self) -> i32 {
        self.dots.last().map_or(0, |d| d.along)
    }

    /// Its place nearest to `cell`'s corner.
    pub fn near(&self, cell: (i32, i32)) -> Near<N> {
        let p = (cell.0 * CELL, cell.1 * CELL);
        let mut best: Option<Near<N>> = None;
        for w in self.dots.windows(2) {
            let v = away(p, w[0].at);
            let d = (w[1].at.0 - w[0].at.0, w[1].at.1 - w[0].at.1);
            let long = length(d).max(1);
            let t = dot(v, d) * 256 / dot(d, d).max(1);
            let t = t.clamp(0, 256) as i32;
            let off = (v.0 - d.0 * t / 256, v.1 - d.1 * t / 256);
            let distance = length(off);
            if best.is_some_and(|b| b.distance <= distance) {
                continue;
            }
            let cross = d.0 as i64 * off.1 as i64 - d.1 as i64 * off.0 as i64;
            let side = cross * 256 / (long as i64 * distance.max(1) as i64);
            best = Some(Near {
                distance,
                side: side.clamp(-256, 256) as i32,
                along: w[0].along + (w[1].along - w[0].along) * t / 256,
                values: std::array::from_fn(|k| {
                    w[0].values[k] + (w[1].values[k] - w[0].values[k]) * t / 256
                }),
            });
        }
        best.expect("a curve has a piece")
    }

    /// Whether `cell`'s corner is inside a closed curve (less than a map wide).
    pub fn holds(&self, cell: (i32, i32)) -> bool {
        let range = |of: fn(&Dot<N>) -> i32| {
            let all = self.dots.iter().map(of);
            (all.clone().min().unwrap_or(0) + all.max().unwrap_or(0)) / 2
        };
        let centre = (range(|d| d.at.0), range(|d| d.at.1));
        let off = away((cell.0 * CELL, cell.1 * CELL), centre);
        let (x, z) = ((centre.0 + off.0) as i64, (centre.1 + off.1) as i64);
        let crossed = |w: &&[Dot<N>]| {
            let (ax, az) = (w[0].at.0 as i64, w[0].at.1 as i64);
            let (bx, bz) = (w[1].at.0 as i64, w[1].at.1 as i64);
            // The piece's x at z, compared without dividing.
            (az > z) != (bz > z) && ((x - ax) * (bz - az) < (bx - ax) * (z - az)) == (bz > az)
        };
        self.dots.windows(2).filter(crossed).count() % 2 == 1
    }

    /// The distance of `cell`'s corner to a closed curve, negative outside it, and the values there.
    pub fn depth(&self, cell: (i32, i32)) -> (i32, [i32; N]) {
        let near = self.near(cell);
        let sign = if self.holds(cell) { 1 } else { -1 };
        (sign * near.distance, near.values)
    }
}

/// A Catmull-Rom curve's value `t` steps from the second of four points towards the third.
fn smooth([a, b, c, d]: [i32; 4], t: i32) -> i32 {
    // Around `b`, for small numbers.
    let (a, c, d) = (a - b, c - b, d - b);
    b + ((c - a) * t * STEPS * STEPS
        + (2 * a + 4 * c - d) * t * t * STEPS
        + (d - a - 3 * c) * t * t * t)
        .div_euclid(2 * STEPS * STEPS * STEPS)
}

/// The short way round the map from `b` to `a`.
pub fn away(a: (i32, i32), b: (i32, i32)) -> (i32, i32) {
    let short = |d: i32| (d + MAP / 2).rem_euclid(MAP) - MAP / 2;
    (short(a.0 - b.0), short(a.1 - b.1))
}

pub fn length((x, z): (i32, i32)) -> i32 {
    isqrt((x * x + z * z) as u32) as i32
}

fn dot(a: (i32, i32), b: (i32, i32)) -> i64 {
    a.0 as i64 * b.0 as i64 + a.1 as i64 * b.1 as i64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_curve_goes_through_its_points_and_bends_between_them() {
        let c = Curve::open(&[((10, 10), [0]), ((20, 10), [100]), ((20, 20), [0])]);
        for p in [(10, 10), (20, 10), (20, 20)] {
            assert!(c.near(p).distance <= 1, "{p:?}");
        }
        assert_eq!(c.near((20, 10)).values, [100]);
        assert!(c.near((15, 10)).distance > 50, "not the straight way");
        assert!(c.length() > 20 * CELL && c.length() < 24 * CELL);
    }

    #[test]
    fn the_sides_are_those_of_someone_walking_along() {
        let c = Curve::open(&[((10, 10), []), ((20, 10), [])]);
        assert_eq!((c.near((15, 8)).side, c.near((15, 12)).side), (-256, 256));
        assert_eq!(c.near((22, 10)).side, 0, "past its end");
        assert_eq!(c.near((15, 12)).distance, 2 * CELL);
        assert_eq!(c.near((15, 12)).along, 5 * CELL);
    }

    #[test]
    fn an_outline_over_the_map_s_edge_knows_its_inside() {
        let c = Curve::closed(&[
            ((120, 60), []),
            ((8, 60), []),
            ((8, 76), []),
            ((120, 76), []),
        ]);
        assert!(c.holds((0, 68)) && c.holds((127, 68)));
        assert!(!c.holds((64, 68)) && !c.holds((0, 50)));
        assert!(c.depth((0, 68)).0 > 7 * CELL && c.depth((30, 68)).0 < -18 * CELL);
    }
}
