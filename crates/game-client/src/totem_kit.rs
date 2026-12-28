//! Our own totems, drawn when the original's models are not (`--no-original`, `--open-graphics`): one design per look
//! (worship.md "Totems"), built from a few solids (`solids.rs`). Each part belongs to
//! what moves it: nothing, a ring of the stone totem turning, or the stone head nodding. A reincarnation site's stones
//! too.

use crate::solids::*;
use bevy::prelude::*;
use game_core::totem::{Rise, TotemKind};

/// What a part moves with.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Group {
    /// Stands still (but for the whole totem rising and sinking).
    Still,
    /// The stone totem's ring, 0 the lowest: they turn once it gave.
    Ring(usize),
    /// The stone head, nodding about its neck (`NECK` high); its parts are placed from there.
    Head,
}

/// Where the stone head's head turns, cells over the ground: its pedestal's top.
pub const NECK: f32 = 0.5;

fn parts(kind: TotemKind) -> Vec<Part<Group>> {
    use Group::*;
    use Solid::*;
    match kind {
        // Rings of standing stones round a core, narrowing to a gold cap.
        TotemKind::Totem => {
            let mut all = vec![
                part(Still, Column(8, 0.38, 0.34, 0.16), [0., 0.08, 0.], DARK),
                part(Still, Column(8, 0.10, 0.08, 1.05), [0., 0.60, 0.], DARK),
            ];
            for k in 0..4 {
                let (r, y) = (0.26 - 0.045 * k as f32, 0.28 + 0.25 * k as f32);
                let colour = if k % 2 == 0 { STONE } else { PALE };
                for s in 0..5 {
                    let a = (s as f32 + 0.5 * k as f32) * 72.0;
                    let (sin, cos) = a.to_radians().sin_cos();
                    let stone = Box(r * 0.85, 0.22, 0.10);
                    all.push(turned(
                        part(Ring(k), stone, [r * sin * 0.85, y, r * cos * 0.85], colour),
                        -6.0,
                        a,
                        0.0,
                    ));
                }
            }
            all.push(part(
                Ring(3),
                Column(4, 0.11, 0.0, 0.16),
                [0., 1.22, 0.],
                GOLD,
            ));
            all
        }
        // A pole with a great bird on it, its wings half open.
        TotemKind::WingedDeath => {
            let mut all = vec![
                part(Still, Column(6, 0.26, 0.20, 0.10), [0., 0.05, 0.], DARK),
                part(Still, Column(6, 0.11, 0.09, 0.55), [0., 0.35, 0.], WOOD),
                part(Still, Box(0.46, 0.06, 0.08), [0., 0.62, 0.], PALE_WOOD),
                turned(
                    part(Still, Column(6, 0.12, 0.08, 0.30), [0., 0.78, 0.], HOLLOW),
                    12.0,
                    0.0,
                    0.0,
                ),
                part(Still, Box(0.13, 0.12, 0.14), [0., 0.96, 0.05], DARK),
                turned(
                    part(Still, Column(4, 0.045, 0.0, 0.13), [0., 0.94, 0.17], GOLD),
                    100.0,
                    0.0,
                    0.0,
                ),
            ];
            all.extend(pair(turned(
                part(Still, Box(0.34, 0.20, 0.03), [0.22, 0.84, -0.03], HOLLOW),
                0.0,
                25.0,
                32.0,
            )));
            all.extend(pair(turned(
                part(Still, Box(0.20, 0.12, 0.03), [0.36, 0.83, -0.10], DARK),
                0.0,
                25.0,
                10.0,
            )));
            all.extend(pair(part(
                Still,
                Box(0.03, 0.03, 0.02),
                [0.045, 0.98, 0.125],
                RED,
            )));
            all
        }
        // A tall slab with a niche, two steps before it and a bowl on each side.
        TotemKind::Prayer => {
            let mut all = vec![
                part(Still, Box(0.74, 0.08, 0.60), [0., 0.04, 0.03], DARK),
                part(Still, Box(0.58, 0.08, 0.42), [0., 0.12, 0.0], STONE),
                part(Still, Box(0.40, 0.70, 0.18), [0., 0.51, -0.04], PALE),
                part(Still, Box(0.48, 0.09, 0.24), [0., 0.90, -0.04], STONE),
                part(Still, Box(0.18, 0.34, 0.02), [0., 0.50, 0.055], HOLLOW),
                part(Still, Column(4, 0.05, 0.0, 0.16), [0., 0.46, 0.08], GOLD),
                part(Still, Column(4, 0.08, 0.02, 0.10), [0., 0.99, -0.04], TEAL),
            ];
            all.extend(pair(part(
                Still,
                Column(6, 0.03, 0.05, 0.12),
                [0.29, 0.14, 0.24],
                BONE,
            )));
            all
        }
        // A heavy-browed head on a pedestal.
        TotemKind::StoneHead => {
            let mut all = vec![
                part(Still, Column(6, 0.36, 0.30, 0.14), [0., 0.07, 0.], DARK),
                part(
                    Still,
                    Column(6, 0.25, 0.22, NECK - 0.14),
                    [0., 0.32, 0.],
                    STONE,
                ),
                part(Head, Box(0.42, 0.50, 0.36), [0., 0.27, 0.0], PALE),
                part(Head, Box(0.48, 0.09, 0.14), [0., 0.40, 0.16], STONE),
                part(Head, Box(0.10, 0.22, 0.12), [0., 0.26, 0.21], STONE),
                part(Head, Box(0.24, 0.04, 0.04), [0., 0.11, 0.17], HOLLOW),
                part(Head, Box(0.30, 0.08, 0.10), [0., 0.045, 0.16], STONE),
                part(Head, Box(0.46, 0.08, 0.40), [0., 0.55, 0.0], DARK),
            ];
            all.extend(pair(part(
                Head,
                Box(0.09, 0.05, 0.02),
                [0.115, 0.32, 0.18],
                HOLLOW,
            )));
            all.extend(pair(part(
                Head,
                Box(0.05, 0.22, 0.12),
                [0.235, 0.26, 0.0],
                STONE,
            )));
            all
        }
        // A carved pole: painted faces, then what tells the three apart.
        TotemKind::Pole(k) => {
            let paints = [[RED, TEAL], [TEAL, GOLD], [GOLD, RED]][k as usize % 3];
            let mut all = vec![
                part(Still, Column(6, 0.22, 0.18, 0.08), [0., 0.04, 0.], DARK),
                part(Still, Column(8, 0.12, 0.10, 0.80), [0., 0.44, 0.], WOOD),
            ];
            for (f, paint) in paints.into_iter().enumerate() {
                let y = 0.26 + 0.32 * f as f32;
                all.push(part(Still, Box(0.27, 0.25, 0.25), [0., y, 0.], PALE_WOOD));
                all.push(part(
                    Still,
                    Box(0.29, 0.07, 0.27),
                    [0., y + 0.10, 0.],
                    paint,
                ));
                all.push(part(Still, Box(0.06, 0.09, 0.08), [0., y, 0.14], paint));
                all.push(part(
                    Still,
                    Box(0.15, 0.03, 0.02),
                    [0., y - 0.08, 0.125],
                    HOLLOW,
                ));
                all.extend(pair(part(
                    Still,
                    Box(0.05, 0.04, 0.02),
                    [0.075, y + 0.03, 0.125],
                    BONE,
                )));
            }
            match k % 3 {
                0 => all.extend(pair(turned(
                    part(Still, Box(0.26, 0.10, 0.04), [0.24, 0.82, 0.0], paints[0]),
                    0.0,
                    0.0,
                    18.0,
                ))),
                1 => all.extend(pair(turned(
                    part(Still, Column(5, 0.035, 0.0, 0.26), [0.13, 0.90, 0.0], BONE),
                    0.0,
                    0.0,
                    -30.0,
                ))),
                _ => all.push(turned(
                    part(Still, Column(10, 0.15, 0.15, 0.05), [0., 0.90, 0.0], GOLD),
                    90.0,
                    0.0,
                    0.0,
                )),
            }
            all
        }
    }
}

/// The totem's meshes, one for each group it has.
pub fn meshes(kind: TotemKind) -> Vec<(Group, Mesh)> {
    let mut groups: Vec<(Group, Mesh)> = Vec::new();
    for p in parts(kind) {
        let mesh = mesh_of(&p);
        match groups.iter_mut().find(|(g, _)| *g == p.group) {
            Some((_, all)) => all.merge(&mesh).expect("the same attributes"),
            None => groups.push((p.group, mesh)),
        }
    }
    groups
}

/// How high it stands, cells: under how deep it starts when a trigger raises it, so nothing of it shows before.
pub fn top(kind: TotemKind) -> f32 {
    let depth = Rise::of(kind).from as f32 / pop3_format::WORLD_UNITS_PER_CELL as f32;
    meshes(kind)
        .iter()
        .filter_map(|(g, m)| {
            let base = if *g == Group::Head { NECK } else { 0.0 };
            Some(highest(m)? + base)
        })
        .fold(0.0, f32::max)
        .min(depth)
}

/// One of the eight stones of a reincarnation site, a band and a mark in its tribe's `colour`, its foot at the ground,
/// the mark towards the site's middle.
pub fn site_stone(colour: Color) -> Mesh {
    use Solid::*;
    let paint = paint(colour);
    let still = |solid, at, colour| part((), solid, at, colour);
    let parts = [
        still(Column(6, 0.19, 0.16, 0.07), [0., 0.035, 0.], DARK),
        still(Column(5, 0.14, 0.10, 0.52), [0., 0.33, 0.], STONE),
        still(Column(5, 0.125, 0.12, 0.05), [0., 0.36, 0.], paint),
        still(Column(5, 0.115, 0.05, 0.10), [0., 0.64, 0.], PALE),
        turned(
            still(Box(0.07, 0.07, 0.03), [0., 0.49, -0.085], paint),
            0.0,
            0.0,
            45.0,
        ),
    ];
    merged(&parts).expect("a few parts")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_look_is_its_own_and_hidden_before_it_rises() {
        let mut sizes = std::collections::BTreeSet::new();
        for kind in TotemKind::ALL {
            let depth = Rise::of(kind).from as f32 / 512.0;
            let all = meshes(kind);
            for (group, mesh) in &all {
                let base = if *group == Group::Head { NECK } else { 0.0 };
                let top = highest(mesh).unwrap() + base;
                assert!(top <= depth, "{kind:?} {group:?}: {top} over {depth}");
            }
            assert!(top(kind) > 0.9, "{kind:?}");
            let points: Vec<_> = parts(kind).iter().map(|p| format!("{p:?}")).collect();
            assert!(sizes.insert(points), "{kind:?} looks like another");
        }
    }

    #[test]
    fn a_sites_stone_stands_on_the_ground_lower_than_the_originals() {
        let stone = site_stone(Color::srgb(0.1, 0.2, 0.9));
        let top = highest(&stone).unwrap();
        assert!((0.6..0.78).contains(&top), "{top}");
    }

    #[test]
    fn only_the_stone_totem_turns_and_only_the_head_nods() {
        let groups = |k| meshes(k).into_iter().map(|(g, _)| g).collect::<Vec<_>>();
        use Group::*;
        let rings = [Still, Ring(0), Ring(1), Ring(2), Ring(3)];
        assert_eq!(groups(TotemKind::Totem), rings);
        assert_eq!(groups(TotemKind::StoneHead), [Still, Head]);
        for k in [
            TotemKind::WingedDeath,
            TotemKind::Prayer,
            TotemKind::Pole(1),
        ] {
            assert_eq!(groups(k), [Still]);
        }
    }
}
