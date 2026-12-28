//! Our own boat and balloon, drawn when the original's models are not (`--no-original`, `--open-graphics`), built from
//! a few solids (`solids.rs`): a plank boat with raised ends and the tribe's shields along its sides, a balloon in the
//! tribe's colour with a wicker basket. Their front is the bow.

use crate::solids::Solid::*;
use crate::solids::*;
use bevy::prelude::*;
use game_core::vehicle::VehicleKind;

/// The height the balloon's envelope starts at, cells: over the heads of the people in the basket's front row.
const ENVELOPE: f32 = 0.47;

pub fn mesh(kind: VehicleKind, tribe: Color) -> Mesh {
    let parts = match kind {
        VehicleKind::Boat => boat(paint(tribe)),
        VehicleKind::Balloon => balloon(paint(tribe)),
    };
    merged(&parts).expect("a few parts")
}

fn boat(tribe: Rgb) -> Vec<Part<()>> {
    let p = |solid, at, colour| part((), solid, at, colour);
    let mut all = vec![
        p(Box(0.22, 0.05, 0.66), [0., 0.025, 0.], WOOD),
        // Benches.
        p(Box(0.26, 0.02, 0.06), [0., 0.09, 0.16], PALE_WOOD),
        p(Box(0.26, 0.02, 0.06), [0., 0.09, -0.16], PALE_WOOD),
    ];
    // Two strakes a side, leaning out, then the ends closing in towards the posts.
    all.extend(pair(turned(
        p(Box(0.03, 0.10, 0.60), [0.13, 0.07, 0.], WOOD),
        0.0,
        0.0,
        -14.0,
    )));
    all.extend(pair(turned(
        p(Box(0.035, 0.04, 0.62), [0.15, 0.13, 0.], PALE_WOOD),
        0.0,
        0.0,
        -14.0,
    )));
    for end in [1.0, -1.0] {
        all.extend(pair(turned(
            p(Box(0.03, 0.13, 0.19), [0.085, 0.09, 0.36 * end], WOOD),
            0.0,
            -48.0 * end,
            0.0,
        )));
        all.push(turned(
            p(Column(5, 0.045, 0.03, 0.30), [0., 0.17, 0.44 * end], WOOD),
            22.0 * end,
            0.0,
            0.0,
        ));
    }
    // The figurehead, looking ahead, and the stern's knob.
    all.push(p(Box(0.07, 0.07, 0.12), [0., 0.33, 0.53], tribe));
    all.push(turned(
        p(Column(4, 0.03, 0.0, 0.08), [0., 0.32, 0.62], GOLD),
        90.0,
        0.0,
        0.0,
    ));
    all.push(p(Box(0.06, 0.06, 0.06), [0., 0.33, -0.50], tribe));
    // Shields hung along the sides.
    for k in -1..=1 {
        let z = 0.19 * k as f32;
        all.extend(pair(turned(
            p(Column(8, 0.065, 0.065, 0.025), [0.175, 0.11, z], tribe),
            0.0,
            0.0,
            76.0,
        )));
        all.extend(pair(turned(
            p(Column(6, 0.025, 0.015, 0.02), [0.193, 0.114, z], GOLD),
            0.0,
            0.0,
            -104.0,
        )));
    }
    all
}

fn balloon(tribe: Rgb) -> Vec<Part<()>> {
    let p = |solid, at, colour| part((), solid, at, colour);
    let mut all = vec![
        p(Box(0.26, 0.03, 0.22), [0., 0.015, 0.], WOOD),
        p(Box(0.32, 0.03, 0.03), [0., 0.17, 0.125], PALE_WOOD),
        p(Box(0.32, 0.03, 0.03), [0., 0.17, -0.125], PALE_WOOD),
        p(Box(0.28, 0.14, 0.02), [0., 0.09, 0.12], WOOD),
        p(Box(0.28, 0.14, 0.02), [0., 0.09, -0.12], WOOD),
    ];
    all.extend(pair(p(Box(0.02, 0.14, 0.24), [0.145, 0.09, 0.], WOOD)));
    all.extend(pair(p(Box(0.03, 0.03, 0.28), [0.145, 0.17, 0.], PALE_WOOD)));
    for z in [0.12, -0.12] {
        let rope = p(Box(0.012, 0.36, 0.012), [0.145, 0.35, z], BONE);
        all.extend(pair(rope));
    }
    // The envelope from its mouth up: how high each ring is, its radius at the foot and at the top.
    let rings = [
        (0.05, 0.19, 0.19, GOLD),
        (0.15, 0.17, 0.35, tribe),
        (0.11, 0.35, 0.41, tribe),
        (0.09, 0.42, 0.42, BONE),
        (0.11, 0.41, 0.34, tribe),
        (0.10, 0.34, 0.20, tribe),
        (0.05, 0.20, 0.0, GOLD),
    ];
    let mut y = ENVELOPE;
    for (high, foot, top, colour) in rings {
        all.push(p(
            Column(10, foot, top, high),
            [0., y + high / 2.0, 0.],
            colour,
        ));
        y += high;
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_is_as_high_as_its_hover_box() {
        for (kind, box_top) in [
            (VehicleKind::Boat, crate::vehicles::BOAT_TOP),
            (VehicleKind::Balloon, crate::vehicles::BALLOON_TOP),
        ] {
            let top = highest(&mesh(kind, Color::WHITE)).unwrap();
            assert!(top > 0.3 && top <= box_top + 0.05, "{kind:?}: {top}");
        }
    }
}
