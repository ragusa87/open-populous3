//! Free motion of flung or falling units, one tick at a time (pop3-rev-analysis.md "Person physics": gravity 32
//! per turn, velocity caps and air drag applied every step). Only units off the ground move here; walking is
//! `unit`'s.

use crate::motion::{Motion, Velocity};

/// Vertical speed lost per tick, in terrain height units.
pub const GRAVITY: i16 = 32;
/// Each horizontal axis never exceeds this, in world units per tick ("Person physics": 192).
pub const HORIZONTAL_SPEED_CAP: i16 = 192;
/// Vertical speed never exceeds this either way, in terrain height units per tick ("Person physics": 512).
pub const VERTICAL_SPEED_CAP: i16 = 512;
/// Lost per tick off each horizontal axis, towards 0, while airborne ("Person physics": 2, falling and blown
/// alike); gravity alone shapes the vertical axis, so it is only capped, never dragged.
pub const AIR_DRAG: i16 = 2;

/// Air drag towards 0 on `s`, never overshooting past it.
fn drag(s: i16) -> i16 {
    if s > 0 {
        s - AIR_DRAG.min(s)
    } else {
        s + AIR_DRAG.min(-s)
    }
}

/// One tick's velocity caps, then horizontal air drag ("Person physics", both applied every step while airborne).
fn decay(v: Velocity) -> Velocity {
    Velocity {
        x: drag(v.x.clamp(-HORIZONTAL_SPEED_CAP, HORIZONTAL_SPEED_CAP)),
        y: v.y.clamp(-VERTICAL_SPEED_CAP, VERTICAL_SPEED_CAP),
        z: drag(v.z.clamp(-HORIZONTAL_SPEED_CAP, HORIZONTAL_SPEED_CAP)),
    }
}

/// A unit reaching the ground: its vertical speed then (negative falling), for the landing rules to come.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Touchdown {
    pub speed: i16,
    /// Its horizontal velocity then: a blown person slides on with it (`slide`).
    pub slide: (i16, i16),
}

/// Taken off each horizontal axis, towards 0, every turn a blown person slides on the ground ("Knockback and
/// landing", "Person physics"): on plain land, and on a shore or the sea.
pub const LAND_FRICTION: i16 = 28;
pub const SHORE_FRICTION: i16 = 72;

/// One turn of a blown person's slide on the ground: friction towards 0 on each axis, then the move. (The
/// original also adds the downhill slope vector; not here yet.)
pub fn slide(pos: (u16, u16), v: Velocity, friction: i16) -> ((u16, u16), Velocity) {
    let slow = |s: i16| if s > 0 { s - friction.min(s) } else { s + friction.min(-s) };
    let v = Velocity { x: slow(v.x), y: 0, z: slow(v.z) };
    ((pos.0.wrapping_add_signed(v.x), pos.1.wrapping_add_signed(v.z)), v)
}

/// Whether a sliding person at `v` is slow enough to settle, for its walking speed `speed` ("Knockback and
/// landing": vx² + vz² <= s² + s/4).
pub fn slow_enough(v: Velocity, speed: i32) -> bool {
    (v.x as i32).pow(2) + (v.z as i32).pow(2) <= speed * speed + speed / 4
}

/// One tick from `pos` (world units, wrapping): moves by the velocity, then gravity pulls; at or below
/// `ground` (its height under a position) the unit lands, still.
pub fn step(pos: (u16, u16), motion: Motion, ground: impl Fn((u16, u16)) -> i32) -> ((u16, u16), Motion, Option<Touchdown>) {
    let Some(height) = motion.height else { return (pos, motion, None) };
    let v = decay(motion.velocity);
    let pos = (pos.0.wrapping_add_signed(v.x), pos.1.wrapping_add_signed(v.z));
    let height = height + v.y as i32;
    if height <= ground(pos) {
        return (pos, Motion::STILL, Some(Touchdown { speed: v.y, slide: (v.x, v.z) }));
    }
    (pos, Motion::flying(Velocity { y: v.y.saturating_sub(GRAVITY), ..v }, height), None)
}

/// The turn after a blast's push ("Blast push and flight": two movement-and-gravity steps in one turn, measured): it
/// moves twice its velocity after one turn's caps, drag and gravity, and leaves with two turns of gravity
/// (pushed 196 up: rises 328, leaves at 132). Why the original runs two steps is not traced.
pub fn launch(pos: (u16, u16), motion: Motion, ground: impl Fn((u16, u16)) -> i32) -> ((u16, u16), Motion, Option<Touchdown>) {
    let Some(height) = motion.height else { return (pos, motion, None) };
    let v = decay(motion.velocity);
    let rise = v.y.saturating_sub(GRAVITY);
    let pos = (pos.0.wrapping_add_signed(v.x.saturating_mul(2)), pos.1.wrapping_add_signed(v.z.saturating_mul(2)));
    let height = height + 2 * rise as i32;
    if height <= ground(pos) {
        return (pos, Motion::STILL, Some(Touchdown { speed: rise, slide: (v.x, v.z) }));
    }
    let after = decay(v);
    (pos, Motion::flying(Velocity { x: after.x, y: rise.saturating_sub(GRAVITY), z: after.z }, height), None)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flat(_: (u16, u16)) -> i32 {
        100
    }

    #[test]
    fn a_launch_moves_twice_its_velocity_and_falls_two_turns_of_gravity() {
        let (pos, m, down) = launch((1000, 1000), Motion::flying(Velocity::new(0, 196, -200), 100), flat);
        assert_eq!(down, None);
        assert_eq!(m.height, Some(100 + 328), "measured: rose 328");
        assert_eq!(m.velocity.y, 132, "measured: leaves at 132");
        assert_eq!(pos, (1000, 1000 - 380), "capped at 192, dragged to 190, twice");
    }

    #[test]
    fn a_weak_launch_is_only_a_slide() {
        let (pos, m, down) = launch((1000, 1000), Motion::flying(Velocity::new(60, 20, 0), 100), flat);
        assert!(down.is_some() && m == Motion::STILL);
        assert_eq!(pos, (1116, 1000));
    }

    #[test]
    fn a_slide_loses_its_friction_each_turn_then_is_slow_enough() {
        let (pos, v) = slide((1000, 1000), Velocity::new(0, 0, -191), SHORE_FRICTION);
        assert_eq!((pos, v.z), ((1000, 881), -119), "measured: -116 after a -191 landing in the sea");
        let (_, v) = slide(pos, v, SHORE_FRICTION);
        assert_eq!(v.z, -47);
        assert!(!slow_enough(v, 40) && slow_enough(slide(pos, v, SHORE_FRICTION).1, 40));
        assert_eq!(slide((0, 0), Velocity::new(-10, 0, 20), LAND_FRICTION).1, Velocity::ZERO, "never past 0");
    }

    #[test]
    fn on_the_ground_nothing_moves() {
        let m = Motion { velocity: Velocity::new(5, 0, 0), height: None };
        assert_eq!(step((10, 10), m, flat), ((10, 10), m, None));
    }

    #[test]
    fn rises_slows_falls_and_lands() {
        let (mut pos, mut m) = ((0, 65530), Motion::flying(Velocity::new(140, 98, -20), 100));
        let mut heights = Vec::new();
        let touchdown = loop {
            let (p, next, down) = step(pos, m, flat);
            (pos, m) = (p, next);
            if down.is_some() {
                break down;
            }
            heights.push(m.height.unwrap());
        };
        assert_eq!(heights, [198, 264, 298, 300, 270, 208, 114], "air drag doesn't touch the vertical axis");
        assert_eq!(touchdown, Some(Touchdown { speed: -126, slide: (124, -4) }));
        assert_eq!((pos, m), ((1048, 65442), Motion::STILL), "moved every tick, wrapping, horizontal drag slowing it down each step");
    }

    #[test]
    fn velocity_caps_clamp_every_axis_every_step() {
        let m = Motion::flying(Velocity::new(300, 600, -300), 1000);
        let (_, m, _) = step((0, 0), m, flat);
        assert_eq!((m.velocity.x, m.velocity.z), (HORIZONTAL_SPEED_CAP - AIR_DRAG, -(HORIZONTAL_SPEED_CAP - AIR_DRAG)), "capped, then dragged");
        assert_eq!(m.velocity.y, VERTICAL_SPEED_CAP - GRAVITY, "capped, then gravity for the next step");
        let m = Motion::flying(Velocity::new(-300, -600, 300), 1000);
        let (_, m, _) = step((0, 0), m, flat);
        assert_eq!((m.velocity.x, m.velocity.z), (-(HORIZONTAL_SPEED_CAP - AIR_DRAG), HORIZONTAL_SPEED_CAP - AIR_DRAG));
        assert_eq!(m.velocity.y, -VERTICAL_SPEED_CAP - GRAVITY, "a downward cap keeps falling under gravity, no cap on that direction's growth here");
    }

    #[test]
    fn air_drag_settles_at_zero_without_overshooting() {
        let m = Motion::flying(Velocity::new(3, 0, -3), 1000);
        let (_, m, _) = step((0, 0), m, flat);
        assert_eq!((m.velocity.x, m.velocity.z), (1, -1));
        let (_, m, _) = step((0, 0), m, flat);
        assert_eq!((m.velocity.x, m.velocity.z), (0, 0), "down to zero, not past it");
        let (_, m, _) = step((0, 0), m, flat);
        assert_eq!((m.velocity.x, m.velocity.z), (0, 0), "stays there");
    }

    #[test]
    fn lands_on_higher_ground_in_its_way() {
        let wall = |(x, _): (u16, u16)| if x >= 200 { 500 } else { 0 };
        let (pos, m, down) = step((100, 0), Motion::flying(Velocity::new(150, 0, 0), 300), wall);
        assert_eq!((pos, m, down), ((248, 0), Motion::STILL, Some(Touchdown { speed: 0, slide: (148, 0) })), "148 after drag, still past the wall's x");
    }
}
