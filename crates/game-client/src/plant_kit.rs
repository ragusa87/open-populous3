//! Our own plants and stones (`--no-original`, `--open-graphics`), built from a few solids (`solids.rs`): what a level's
//! two kinds of plants (`PlantKind`) look like in each landscape, a tuft of the open ground and one of the water's edge,
//! each in `VARIANTS`.

use crate::solids::Solid::*;
use crate::solids::*;
use bevy::prelude::*;
use game_core::landscape::Landscape;
use game_core::plant::PlantKind;
use std::f32::consts::TAU;

pub const VARIANTS: usize = 3;
/// How much larger than written below they are drawn.
const SIZE: f32 = 1.3;

const GREY: Rgb = [0.46, 0.46, 0.47];
const FROST: Rgb = [0.86, 0.91, 0.95];
const STRAW: Rgb = [0.72, 0.60, 0.34];
const HEAD: Rgb = [0.36, 0.21, 0.11];

type Parts = Vec<Part<()>>;

/// `variant` (any value, taken modulo `VARIANTS`) of `kind` in `landscape`, standing on its origin.
pub fn mesh(kind: PlantKind, landscape: Landscape, variant: usize) -> Mesh {
    let v = variant % VARIANTS;
    let parts = match kind {
        PlantKind::Reeds => open_ground(landscape, v),
        PlantKind::Bulrushes => shore(landscape, v),
    };
    let mesh = merged(&parts).expect("a few parts");
    mesh.scaled_by(Vec3::splat(SIZE))
}

/// The `k`th of a few numbers in 0..1, the same for a `salt`.
fn draw(salt: usize, k: usize) -> f32 {
    crate::sim_time::seed((salt * 131 + k * 17 + 5) as u32)
}

/// A tapering stalk from `foot` leaning `lean` (degrees) towards `heading` (turns), and its tip.
fn stalk(
    foot: Vec3,
    lean: f32,
    heading: f32,
    length: f32,
    radius: (f32, f32),
    colour: Rgb,
) -> (Part<()>, Vec3) {
    let (l, h) = (lean.to_radians(), heading * TAU);
    let up = Vec3::new(l.sin() * h.sin(), l.cos(), l.sin() * h.cos());
    let middle = foot + up * length / 2.0;
    let p = part(
        (),
        Column(4, radius.0, radius.1, length),
        middle.into(),
        colour,
    );
    (turned(p, lean, heading * 360.0, 0.0), foot + up * length)
}

/// `n` blades spreading from the middle, `length` long, their colours between `a` and `b`.
fn tuft(salt: usize, n: usize, length: f32, spread: f32, a: Rgb, b: Rgb) -> Parts {
    (0..n)
        .map(|k| {
            let r = |i: usize| draw(salt, k * 4 + i);
            let heading = (k as f32 + 0.6 * r(0)) / n as f32;
            let foot = Vec3::new((heading * TAU).sin(), 0.0, (heading * TAU).cos()) * 0.035;
            let colour = std::array::from_fn(|c| a[c] + (b[c] - a[c]) * r(1));
            stalk(
                foot,
                spread * (0.35 + 0.65 * r(2)),
                heading,
                length * (0.65 + 0.35 * r(3)),
                (0.022, 0.004),
                colour,
            )
            .0
        })
        .collect()
}

/// Flower heads on thin stems.
fn flowers(salt: usize, n: usize, height: f32, stem: Rgb, petals: Rgb, size: f32) -> Parts {
    (0..n)
        .flat_map(|k| {
            let r = |i: usize| draw(salt + 7, k * 3 + i);
            let heading = (k as f32 + r(0)) / n as f32;
            let (s, tip) = stalk(
                Vec3::ZERO,
                8.0 + 18.0 * r(1),
                heading,
                height * (0.75 + 0.25 * r(2)),
                (0.009, 0.008),
                stem,
            );
            let head = part((), Column(6, size, size * 0.5, size), tip.into(), petals);
            [s, head]
        })
        .collect()
}

/// A few stones leaning on each other, the tallest `size` high, `cap` lying on them if any.
fn stones(salt: usize, size: f32, colour: Rgb, cap: Option<Rgb>) -> Parts {
    let mut all = Vec::new();
    for k in 0..3 {
        let r = |i: usize| draw(salt + 13, k * 4 + i);
        let s = size * [1.0, 0.62, 0.4][k];
        let heading = (k as f32 + 0.5 * r(0)) / 3.0 * TAU;
        let out = if k == 0 { 0.0 } else { size * 0.72 };
        let at = Vec3::new(heading.sin() * out, s * 0.38, heading.cos() * out);
        let tone = 0.85 + 0.3 * r(1);
        let stone = part(
            (),
            Column(5, s * 0.62, s * 0.34, s),
            at.into(),
            colour.map(|c| c * tone),
        );
        let turn = (12.0 * (r(2) - 0.5), 360.0 * r(3), 14.0 * (r(1) - 0.5));
        all.push(turned(stone, turn.0, turn.1, turn.2));
        if let Some(cap) = cap {
            let on = at + Vec3::Y * s * 0.5;
            let snow = part((), Column(5, s * 0.40, s * 0.22, s * 0.12), on.into(), cap);
            all.push(turned(snow, turn.0, turn.1, turn.2));
        }
    }
    all
}

/// Broad leaves arching out, each two flat pieces, the outer one drooping.
fn fern(salt: usize, n: usize, length: f32, colour: Rgb) -> Parts {
    (0..n)
        .flat_map(|k| {
            let r = |i: usize| draw(salt + 19, k * 3 + i);
            let heading = (k as f32 + 0.4 * r(0)) / n as f32;
            let tone = 0.8 + 0.4 * r(1);
            let colour = colour.map(|c| c * tone);
            let piece = |from: Vec3, lean: f32, length: f32, width: f32| {
                let (l, h) = (lean.to_radians(), heading * TAU);
                let along = Vec3::new(l.sin() * h.sin(), l.cos(), l.sin() * h.cos());
                let p = part(
                    (),
                    Box(width, length, 0.008),
                    (from + along * length / 2.0).into(),
                    colour,
                );
                (
                    turned(p, lean, heading * 360.0, 0.0),
                    from + along * length * 0.96,
                )
            };
            let length = length * (0.8 + 0.2 * r(2));
            let (inner, bend) = piece(Vec3::ZERO, 38.0, length * 0.55, 0.05);
            let (outer, _) = piece(bend, 82.0, length * 0.45, 0.034);
            [inner, outer]
        })
        .collect()
}

fn cactus() -> Parts {
    let green = [0.33, 0.50, 0.27];
    let p = |solid, at| part((), solid, at, green);
    vec![
        p(Column(7, 0.055, 0.045, 0.40), [0., 0.20, 0.]),
        p(Box(0.12, 0.045, 0.045), [0.08, 0.17, 0.]),
        p(Column(6, 0.03, 0.022, 0.15), [0.13, 0.225, 0.]),
        p(Box(0.10, 0.04, 0.04), [-0.07, 0.24, 0.]),
        p(Column(6, 0.027, 0.02, 0.12), [-0.115, 0.28, 0.]),
        part(
            (),
            Column(6, 0.028, 0.012, 0.03),
            [0., 0.41, 0.],
            [0.86, 0.32, 0.42],
        ),
    ]
}

fn open_ground(landscape: Landscape, v: usize) -> Parts {
    let green = ([0.27, 0.42, 0.14], [0.50, 0.58, 0.22]);
    match (landscape, v) {
        (Landscape::Meadow, 0) => tuft(1, 11, 0.26, 42.0, green.0, green.1),
        (Landscape::Meadow, 1) => {
            let mut all = tuft(2, 8, 0.20, 46.0, green.0, green.1);
            all.extend(flowers(2, 4, 0.25, green.0, [0.93, 0.80, 0.25], 0.024));
            all
        }
        (Landscape::Meadow, _) => {
            let mut all = tuft(3, 7, 0.18, 50.0, green.0, green.1);
            all.extend(flowers(3, 5, 0.22, green.0, [0.84, 0.86, 0.90], 0.02));
            all
        }
        (Landscape::Jungle, 0) => fern(1, 8, 0.42, [0.16, 0.42, 0.17]),
        (Landscape::Jungle, 1) => fern(2, 6, 0.32, [0.27, 0.50, 0.16]),
        (Landscape::Jungle, _) => {
            let mut all = fern(3, 6, 0.30, [0.14, 0.38, 0.22]);
            all.extend(flowers(3, 2, 0.30, green.0, [0.82, 0.16, 0.24], 0.036));
            all
        }
        (Landscape::Desert, 0) => tuft(4, 10, 0.20, 58.0, STRAW, [0.60, 0.46, 0.24]),
        (Landscape::Desert, 1) => cactus(),
        (Landscape::Desert, _) => stones(4, 0.17, [0.68, 0.47, 0.31], None),
        (Landscape::Snow, 0) => tuft(5, 8, 0.19, 48.0, [0.56, 0.62, 0.62], FROST),
        (Landscape::Snow, _) => stones(5 + v, 0.15 + 0.05 * v as f32, GREY, Some(FROST)),
        (Landscape::Highland, 0) => stones(7, 0.20, [0.44, 0.43, 0.41], None),
        (Landscape::Highland, 1) => {
            let mut all = tuft(8, 9, 0.17, 52.0, [0.30, 0.34, 0.20], [0.42, 0.44, 0.27]);
            all.extend(flowers(8, 9, 0.19, HEAD, [0.52, 0.30, 0.54], 0.022));
            all
        }
        (Landscape::Highland, _) => tuft(9, 10, 0.23, 44.0, [0.44, 0.44, 0.26], STRAW),
        (Landscape::Lava, 0) => stones(10, 0.22, [0.17, 0.15, 0.17], None),
        (Landscape::Lava, 1) => charred(11, 5, 0.24, false),
        (Landscape::Lava, _) => charred(12, 7, 0.16, true),
    }
}

/// Burnt stalks, their tips glowing if `embers`.
fn charred(salt: usize, n: usize, length: f32, embers: bool) -> Parts {
    let mut all = Vec::new();
    for k in 0..n {
        let r = |i: usize| draw(salt + 23, k * 3 + i);
        let heading = (k as f32 + 0.6 * r(0)) / n as f32;
        let (s, tip) = stalk(
            Vec3::ZERO,
            10.0 + 30.0 * r(1),
            heading,
            length * (0.6 + 0.4 * r(2)),
            (0.016, 0.005),
            [0.12, 0.10, 0.10],
        );
        all.push(s);
        if embers {
            all.push(part(
                (),
                Box(0.016, 0.016, 0.016),
                tip.into(),
                [1.0, 0.45, 0.10],
            ));
        }
    }
    all
}

/// Tall stalks among blades, a dark head near the top of each.
fn shore(landscape: Landscape, v: usize) -> Parts {
    let (a, b, head) = match landscape {
        Landscape::Meadow => ([0.24, 0.40, 0.16], [0.44, 0.54, 0.24], HEAD),
        Landscape::Jungle => ([0.13, 0.38, 0.18], [0.30, 0.52, 0.20], [0.74, 0.34, 0.16]),
        Landscape::Desert => ([0.52, 0.52, 0.26], STRAW, HEAD),
        Landscape::Snow => ([0.54, 0.55, 0.50], FROST, [0.40, 0.33, 0.30]),
        Landscape::Highland => ([0.34, 0.38, 0.22], [0.50, 0.50, 0.30], HEAD),
        Landscape::Lava => return charred(30 + v, 6 + v, 0.34, v == 1),
    };
    let mut all = tuft(20 + v, 7 + v, 0.30, 26.0, a, b);
    for k in 0..3 + v {
        let r = |i: usize| draw(40 + v, k * 3 + i);
        let heading = (k as f32 + 0.7 * r(0)) / (3 + v) as f32;
        let foot = Vec3::new((heading * TAU).sin(), 0.0, (heading * TAU).cos()) * 0.05;
        let (lean, length) = (4.0 + 9.0 * r(1), 0.34 + 0.12 * r(2));
        all.push(stalk(foot, lean, heading, length, (0.011, 0.009), a).0);
        let (_, at) = stalk(foot, lean, heading, length - 0.10, (0.0, 0.0), a);
        all.push(stalk(at, lean, heading, 0.085, (0.024, 0.022), head).0);
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_plant_stands_on_the_ground_lower_than_a_person_and_a_half() {
        for l in Landscape::ALL {
            for kind in [PlantKind::Reeds, PlantKind::Bulrushes] {
                for v in 0..VARIANTS {
                    let mesh = mesh(kind, l, v);
                    let top = highest(&mesh).unwrap();
                    assert!((0.15..0.7).contains(&top), "{l:?} {kind:?} {v}: {top}");
                    let points = mesh.attribute(Mesh::ATTRIBUTE_POSITION).unwrap();
                    let points = points.as_float3().unwrap();
                    let foot = points.iter().map(|p| p[1]).fold(f32::MAX, f32::min);
                    assert!((-0.1..0.02).contains(&foot), "{l:?} {kind:?} {v}: {foot}");
                }
            }
        }
    }

    #[test]
    fn a_stalk_leans_towards_its_heading() {
        let (_, tip) = stalk(Vec3::ZERO, 90.0, 0.25, 1.0, (0.1, 0.0), GREY);
        assert!(tip.distance(Vec3::X) < 1e-5, "{tip}");
        let (_, tip) = stalk(Vec3::ZERO, 0.0, 0.3, 2.0, (0.1, 0.0), GREY);
        assert!(tip.distance(Vec3::Y * 2.0) < 1e-5);
    }
}
