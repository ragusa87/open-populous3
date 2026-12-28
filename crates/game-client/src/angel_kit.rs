//! Our own Angel of Death, drawn when the original's morphs are not (`--no-original`, `--open-graphics`), built from a
//! few solids (`solids.rs`): a hooded figure flying face down, a bone mask under the hood, hands reaching ahead, its
//! robe in the tribe's colour streaming behind in tatters, and two feathered wings hinged at the shoulders.

use crate::solids::Solid::*;
use crate::solids::*;
use bevy::prelude::*;

/// How far a wing reaches from its hinge, cells.
const WING: f32 = 0.72;
/// How far ahead of its middle the mask is, cells: where it holds its victim.
pub const MOUTH: f32 = 0.33;
/// Feathers of a wing.
const FEATHERS: usize = 8;

const SHROUD: Rgb = [0.13, 0.12, 0.15];
const FEATHER: Rgb = [0.24, 0.23, 0.27];

/// `colour` darkened by `k`.
fn shade(colour: Rgb, k: f32) -> Rgb {
    colour.map(|c| c * k)
}

/// The body, its front towards −z.
pub fn body(tribe: Color) -> Mesh {
    let tribe = paint(tribe);
    let p = |solid, at, colour| part((), solid, at, colour);
    // A column lying along the way it flies, its top ahead.
    let along = |sides, back, front, length, at, colour| {
        turned(
            p(Column(sides, back, front, length), at, colour),
            90.0,
            0.0,
            0.0,
        )
    };
    let mut all = vec![
        along(6, 0.09, 0.115, 0.26, [0., 0., 0.02], tribe),
        // The hood, open ahead over the mask.
        along(6, 0.105, 0.075, 0.17, [0., 0.035, 0.22], SHROUD),
        p(Box(0.10, 0.09, 0.04), [0., 0.02, 0.305], BONE),
        p(
            Box(0.055, 0.035, 0.05),
            [0., -0.035, 0.305],
            shade(BONE, 0.8),
        ),
        // The robe narrowing behind.
        along(6, 0.055, 0.09, 0.22, [0., -0.005, -0.22], shade(tribe, 0.8)),
    ];
    all.extend(pair(p(
        Box(0.028, 0.028, 0.012),
        [0.024, 0.03, 0.325],
        HOLLOW,
    )));
    // Gold at the shoulders, where the wings are hinged.
    all.extend(pair(p(Box(0.07, 0.05, 0.10), [0.10, 0.05, 0.08], GOLD)));
    // Arms reaching ahead and down, a bony hand at each end.
    all.extend(pair(turned(
        p(Box(0.045, 0.045, 0.20), [0.105, -0.07, 0.19], SHROUD),
        22.0,
        -8.0,
        0.0,
    )));
    for finger in -1..=1 {
        all.extend(pair(turned(
            p(
                Box(0.012, 0.012, 0.08),
                [0.092 + 0.018 * finger as f32, -0.12, 0.31],
                BONE,
            ),
            30.0,
            -8.0 + 10.0 * finger as f32,
            0.0,
        )));
    }
    // The tatters: strips of the robe trailing, each its own length and dip.
    for (x, dip, length, k) in [
        (-0.055, 4.0, 0.24, 0.65),
        (-0.02, -5.0, 0.32, 0.9),
        (0.02, 6.0, 0.28, 0.7),
        (0.055, -3.0, 0.20, 0.85),
    ] {
        all.push(turned(
            p(
                Box(0.034, 0.012, length),
                [x, -0.01, -0.30 - length / 2.0],
                shade(tribe, k),
            ),
            dip,
            x * 90.0,
            0.0,
        ));
    }
    merged(&all).expect("a few parts")
}

/// The wing on `side` (−1 or 1, along x), its hinge at the origin.
pub fn wing(tribe: Color, side: f32) -> Mesh {
    let tribe = paint(tribe);
    let p = |solid, at, colour| part((), solid, at, colour);
    // The arm out and slightly ahead, then the hand sweeping back.
    let (elbow, tip) = (0.34, WING * 0.86);
    let mut all = vec![
        turned(
            p(Box(elbow, 0.045, 0.06), [elbow / 2.0, 0.0, 0.03], SHROUD),
            0.0,
            -10.0,
            0.0,
        ),
        turned(
            p(
                Box(tip - elbow, 0.03, 0.045),
                [(elbow + tip) / 2.0, 0.0, 0.03],
                SHROUD,
            ),
            0.0,
            14.0,
            0.0,
        ),
    ];
    for k in 0..FEATHERS {
        let t = k as f32 / (FEATHERS - 1) as f32;
        let length = 0.20 + 0.16 * (t * std::f32::consts::PI * 0.6).sin();
        let fan = 4.0 + 46.0 * t * t;
        let x = 0.05 + (tip - 0.07) * t;
        let back = fan.to_radians();
        let middle = [
            x + back.sin() * length / 2.0,
            -0.006 * (k % 2) as f32,
            0.02 - back.cos() * length / 2.0,
        ];
        let colour = shade(FEATHER, if k % 2 == 0 { 1.0 } else { 0.75 });
        all.push(turned(
            p(Box(0.095, 0.010, length), middle, colour),
            0.0,
            -fan,
            0.0,
        ));
        // The short feathers over their roots, in the tribe's colour.
        let short = length * 0.42;
        all.push(turned(
            p(
                Box(0.085, 0.014, short),
                [
                    x + back.sin() * short / 2.0,
                    0.012,
                    0.02 - back.cos() * short / 2.0,
                ],
                shade(tribe, if k % 2 == 0 { 1.0 } else { 0.85 }),
            ),
            0.0,
            -fan,
            0.0,
        ));
    }
    // The solids turn about in the end, so this side is the other one until then.
    if side > 0.0 {
        all = all.into_iter().map(|q| pair(q)[1]).collect();
    }
    merged(&all).expect("a few parts")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// From the mask to the robe's end, cells.
    const LENGTH: f32 = 0.95;

    fn points(mesh: &Mesh) -> Vec<Vec3> {
        let at = mesh.attribute(Mesh::ATTRIBUTE_POSITION).unwrap();
        let at = at.as_float3().unwrap();
        at.iter().map(|&p| p.into()).collect()
    }

    #[test]
    fn it_flies_towards_minus_z_mask_first() {
        let body = points(&body(Color::WHITE));
        let (front, back) = (
            body.iter().map(|p| p.z).fold(0.0, f32::min),
            body.iter().map(|p| p.z).fold(0.0, f32::max),
        );
        assert!((-MOUTH - 0.05..=-MOUTH + 0.02).contains(&front), "{front}");
        assert!((back - front - LENGTH).abs() < 0.08, "{}", back - front);
    }

    #[test]
    fn each_wing_reaches_out_on_its_own_side() {
        for side in [-1.0, 1.0] {
            let out: Vec<f32> = points(&wing(Color::WHITE, side))
                .iter()
                .map(|p| p.x * side)
                .collect();
            assert!(out.iter().all(|&x| x > -0.08), "none across the body");
            let reach = out.iter().copied().fold(0.0, f32::max);
            assert!((WING * 0.9..WING * 1.3).contains(&reach), "{reach}");
        }
    }
}
