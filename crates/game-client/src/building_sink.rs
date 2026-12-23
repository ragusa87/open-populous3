//! How a flooded building goes down (`game_core::foundation::Collapse::Sinking`; rev/combat.md "Burning, flooding,
//! attacks and moving ground"): sinking faster and faster, swinging about, toppling towards the side with the most
//! land and sliding off that way. A pure function of the turns since it was flooded.

use crate::game_frame::GameYaw;
use bevy::prelude::*;
use game_core::angle::{self, TURN};
use game_core::building::Building;
use game_core::terrain::{Heightmap, SEA_LEVEL};
use game_core::unit::torus_delta;
use pop3_format::WORLD_UNITS_PER_CELL;

/// Height units a turn it sinks: from 1, `SINK_GAIN` more every `SINK_EVERY` turns, up to `SINK_MOST`.
const SINK_GAIN: i32 = 2;
const SINK_EVERY: i32 = 8;
const SINK_MOST: i32 = 20;
/// Its swing about itself (2048ths of a turn a turn): gains towards the lean, loses away from it, at most `SWING_MOST`.
const SWING_GAIN: i32 = 2;
const SWING_LOSS: i32 = 6;
const SWING_MOST: i32 = 56;
/// Its tilt a turn along the lean and at most per axis (2048ths of a turn).
const TILT_STEP: i32 = 8;
const TILT_MOST: i32 = 625;
/// Tilted more than this on an axis it slides along the lean, `SLIDE_GAIN` faster each turn up to `SLIDE_MOST` world
/// units.
const SLIDE_FROM: i32 = 56;
const SLIDE_GAIN: i32 = 2;
const SLIDE_MOST: i32 = 26;

/// Where it is and how it stands, relative to its place, in the game's frame: world units and 2048ths of a turn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Sunk {
    pub drop: i32,
    pub yaw: i32,
    pub tilt: (i32, i32),
    pub slide: (i32, i32),
}

/// The direction it leans in, an eighth of a turn from +x towards +z: of the 8 round it, the one with the most land by
/// its walls, counting both neighbours of each; the first of equals. The land does not change while it goes down, or
/// hardly: read as it is now, not kept.
pub fn lean(b: &Building, terrain: &Heightmap) -> u32 {
    let size = terrain.size() as i32;
    let walls = b.walled_cells(size);
    let mut round: Vec<(i32, i32)> = walls
        .iter()
        .flat_map(|&(x, z)| {
            (-1..=1).flat_map(move |dz| {
                (-1..=1).map(move |dx| ((x + dx).rem_euclid(size), (z + dz).rem_euclid(size)))
            })
        })
        .filter(|c| !walls.contains(c))
        .collect();
    round.sort_unstable();
    round.dedup();
    let centre = b.centre();
    let mut land = [0u32; 8];
    for (x, z) in round {
        if terrain.get(x, z) == SEA_LEVEL {
            continue;
        }
        let at = game_core::slots::cell_centre((x, z));
        let dir = angle::atan2(torus_delta(centre.1, at.1), torus_delta(centre.0, at.0)).steps();
        land[((dir + TURN / 16) % TURN / (TURN / 8)) as usize] += 1;
    }
    let score = |d: usize| land[(d + 7) % 8] + land[d] + land[(d + 1) % 8];
    (0..8)
        .max_by_key(|&d| (score(d), std::cmp::Reverse(d)))
        .unwrap_or(0) as u32
}

/// `turns` after it was flooded, leaning to the eighth `lean`, its front at `heading`.
pub fn sunk(lean: u32, heading: u32, turns: u32) -> Sunk {
    let to = lean * (TURN / 8);
    let along = |by: i32| angle::rotate((by, 0), to);
    let mut s = Sunk::default();
    let (mut swing, mut way, mut slide) = (0, 1, 0);
    for turn in 0..turns as i32 {
        s.drop += (1 + SINK_GAIN * (turn / SINK_EVERY)).min(SINK_MOST);
        let off = game_core::angle::Angle::new(
            (to as i32 - heading as i32 - s.yaw).rem_euclid(TURN as i32) as u32,
        )
        .signed();
        if off * way > 0 {
            swing = (swing + SWING_GAIN).min(SWING_MOST);
        } else {
            swing -= SWING_LOSS;
            if swing <= 0 {
                (swing, way) = (0, -way);
            }
        }
        s.yaw += way * swing;
        let step = along(TILT_STEP);
        s.tilt.0 = (s.tilt.0 + step.0).clamp(-TILT_MOST, TILT_MOST);
        s.tilt.1 = (s.tilt.1 + step.1).clamp(-TILT_MOST, TILT_MOST);
        if s.tilt.0.abs().max(s.tilt.1.abs()) > SLIDE_FROM {
            slide = (slide + SLIDE_GAIN).min(SLIDE_MOST);
            let step = along(slide);
            s.slide = (s.slide.0 + step.0, s.slide.1 + step.1);
        }
    }
    s
}

/// `s` as drawn in the frame of a building facing `quarter` turns (render units, a cell each).
pub fn drawn(s: Sunk, quarter: u8) -> Transform {
    let cell = WORLD_UNITS_PER_CELL as f32;
    let local = |(x, z): (i32, i32)| {
        let (x, z) = game_core::terrain::to_local((x, z), quarter);
        Vec2::new(x as f32, z as f32)
    };
    let (slide, tilt) = (local(s.slide) / cell, local(s.tilt));
    // The game's z mirrors into render z: toppling towards (x, z) turns about (-z, -x).
    let topple = if tilt == Vec2::ZERO {
        Quat::IDENTITY
    } else {
        let axis = Vec3::new(-tilt.y, 0.0, -tilt.x).normalize();
        Quat::from_axis_angle(axis, tilt.length() * std::f32::consts::TAU / TURN as f32)
    };
    // From +x towards +z, against the sense of the game's own yaw.
    let yaw = GameYaw(-s.yaw as f32 * std::f32::consts::TAU / TURN as f32);
    Transform::from_translation(Vec3::new(slide.x, -s.drop as f32 / cell, -slide.y))
        .with_rotation(topple * Quat::from(yaw))
}

#[cfg(test)]
mod tests {
    use super::*;
    use game_core::building::BuildingKind;
    use game_core::foundation::SINK_TICKS;
    use game_core::tribes::TribeId;

    #[test]
    fn sinks_faster_and_faster_and_is_well_under_at_the_end() {
        let drop = |t| sunk(0, 0, t).drop;
        assert_eq!([0, 1, 8, 9, 16].map(drop), [0, 1, 8, 11, 32]);
        assert_eq!(
            drop(SINK_TICKS.get()),
            8 * (1 + 3 + 5 + 7 + 9 + 11 + 13 + 15 + 17 + 19)
        );
    }

    #[test]
    fn topples_along_the_lean_to_its_limit_and_slides_that_way() {
        let end = sunk(0, 0, SINK_TICKS.get());
        assert_eq!(end.tilt, (TILT_MOST, 0));
        assert!(end.slide.0 > 512 && end.slide.1 == 0, "{end:?}");
        assert_eq!(sunk(0, 0, 7).slide, (0, 0), "not tilted enough yet");
        assert!(sunk(0, 0, 8).slide.0 > 0);
        let up = drawn(end, 0).rotation * Vec3::Y;
        assert!(up.x > 0.5, "its top goes towards +x: {up}");
        let up = drawn(sunk(2, 0, 40), 0).rotation * Vec3::Y;
        assert!(up.z < -0.5, "the game's +z is drawn towards -z: {up}");
    }

    #[test]
    fn swings_towards_the_lean_and_back() {
        let yaws: Vec<i32> = (0..=SINK_TICKS.get()).map(|t| sunk(1, 0, t).yaw).collect();
        assert!(yaws[10] > 0);
        assert!(yaws.windows(2).all(|w| (w[1] - w[0]).abs() <= SWING_MOST));
        assert!(yaws.windows(2).any(|w| w[1] < w[0]), "and back");
    }

    #[test]
    fn leans_to_the_side_with_the_most_land() {
        let mut map = game_core::map::GameMap::sandbox_walk();
        let hut = Building::new(
            BuildingKind::Hut { size: 1 },
            TribeId::Blue,
            40 * 512,
            40 * 512,
            0,
        );
        for z in 30..50 {
            for x in 30..50 {
                map.terrain.set(x, z, if x >= 41 { 100 } else { 0 });
            }
        }
        assert_eq!(lean(&hut, &map.terrain), 0, "+x");
        for z in 30..50 {
            for x in 30..50 {
                map.terrain.set(x, z, if z <= 39 { 100 } else { 0 });
            }
        }
        assert_eq!(lean(&hut, &map.terrain), 6, "-z");
    }
}
