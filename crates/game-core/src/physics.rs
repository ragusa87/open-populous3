//! Free motion of flung or falling units, one tick at a time (rev/people.md "Person physics": gravity 32
//! per turn, velocity caps and air drag applied every step). Only units off the ground move here; walking is
//! `unit`'s.

use crate::motion::{Motion, Velocity};
use crate::terrain::Heightmap;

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

/// Taken off each horizontal axis, towards 0, every turn a blown person on the ground stands on a walkable spot
/// (rev/people.md "Blown on the ground: slope push and friction"): on plain land, and on a shore or the sea.
pub const LAND_FRICTION: i16 = 28;
pub const SHORE_FRICTION: i16 = 72;
/// Where the slope is read either side of a blown person to find a valley crease (world units).
pub const CREASE_PROBE: i32 = 76;

/// Whether a person may stand at `pos`: its quarter is gentle enough (`walkable::steep_at`; the original's
/// walkable-quarter bitmap also counts the cell's blockers, which a blown person never meets on open ground).
pub fn walkable(terrain: &Heightmap, pos: (u16, u16)) -> bool {
    !crate::walkable::steep_at(terrain, pos)
}

/// The ground's drop across a cell (512 units) along x and z at `pos`, downhill positive toward +axis (ours from
/// the bilinear ground half a cell either side; the original reads the cell's triangle).
pub fn slope(terrain: &Heightmap, pos: (u16, u16)) -> (i32, i32) {
    let h = |dx: i32, dz: i32| {
        terrain.height_at(
            pos.0.wrapping_add_signed(dx as i16) as u32,
            pos.1.wrapping_add_signed(dz as i16) as u32,
            512,
        )
    };
    (h(-256, 0) - h(256, 0), h(0, -256) - h(0, 256))
}

/// The slope push on a blown person on the ground at `pos`: 3/8 of the slope (rounded down, as an arithmetic shift),
/// none along an axis where `pos` sits in a valley crease (the slope `CREASE_PROBE` to either side points back in).
pub fn slope_push(terrain: &Heightmap, pos: (u16, u16)) -> (i16, i16) {
    let (sx, sz) = slope(terrain, pos);
    let at = |dx: i32, dz: i32| {
        slope(
            terrain,
            (
                pos.0.wrapping_add_signed(dx as i16),
                pos.1.wrapping_add_signed(dz as i16),
            ),
        )
    };
    let crease_x = at(CREASE_PROBE, 0).0 < 0 && at(-CREASE_PROBE, 0).0 > 0;
    let crease_z = at(0, CREASE_PROBE).1 < 0 && at(0, -CREASE_PROBE).1 > 0;
    let push = |s: i32, crease: bool| if crease { 0 } else { ((3 * s) >> 3) as i16 };
    (push(sx, crease_x), push(sz, crease_z))
}

/// One turn of a blown person on the ground ("Blown on the ground: slope push and friction"): the slope push,
/// friction if it stands on a walkable spot (`SHORE_FRICTION` on a cell touching water), the caps, the move; it
/// settles (returned true, its velocity zeroed) where it lands on a walkable spot slow enough for its walking
/// `speed` (`slow_enough`).
pub fn blown_ground_turn(
    terrain: &Heightmap,
    pos: (u16, u16),
    v: Velocity,
    speed: i32,
) -> ((u16, u16), Velocity, bool) {
    let (px, pz) = slope_push(terrain, pos);
    let mut v = Velocity {
        x: v.x.saturating_add(px),
        y: 0,
        z: v.z.saturating_add(pz),
    };
    if walkable(terrain, pos) {
        let (x, z) = ((pos.0 / 512) as i32, (pos.1 / 512) as i32);
        let shore = [(0, 0), (1, 0), (0, 1), (1, 1)]
            .iter()
            .any(|&(dx, dz)| terrain.is_water(x + dx, z + dz));
        v = slide_friction(v, if shore { SHORE_FRICTION } else { LAND_FRICTION });
    }
    let cap = |s: i16| s.clamp(-HORIZONTAL_SPEED_CAP, HORIZONTAL_SPEED_CAP);
    v = Velocity {
        x: cap(v.x),
        y: 0,
        z: cap(v.z),
    };
    let pos = (
        pos.0.wrapping_add_signed(v.x),
        pos.1.wrapping_add_signed(v.z),
    );
    let settled = walkable(terrain, pos) && slow_enough(v, speed);
    (pos, if settled { Velocity::ZERO } else { v }, settled)
}

/// How far a step into a building is taken back at a time, world units.
const BOUNCE_BACK: i32 = 8;

/// Someone blown from `from` into a building's cell at `to` with horizontal velocity `v` bounces off its side
/// (rev/fire.md "Lightning, from cast to corpse", the collision): stepped back against the velocity until out, then
/// turned round on x if that crossed a cell column, else on z. A building stops anyone however high (no height test).
/// `None` when nothing is in the way, or they were in the building to begin with.
pub fn bounce(
    from: (u16, u16),
    to: (u16, u16),
    v: (i16, i16),
    walled: impl Fn((i32, i32)) -> bool,
) -> Option<((u16, u16), (i16, i16))> {
    let cell = |(x, z): (u16, u16)| ((x / 512) as i32, (z / 512) as i32);
    if !walled(cell(to)) || walled(cell(from)) || v == (0, 0) {
        return None;
    }
    let back = |k: i32| {
        let axis = |a: u16, s: i16| a.wrapping_sub((s.signum() as i32 * BOUNCE_BACK * k) as u16);
        (axis(to.0, v.0), axis(to.1, v.1))
    };
    let most = 2 * VERTICAL_SPEED_CAP as i32 / BOUNCE_BACK;
    let free = (1..most)
        .map(back)
        .find(|&p| !walled(cell(p)))
        .unwrap_or(from);
    let v = if cell(free).0 != cell(to).0 {
        (-v.0, v.1)
    } else {
        (v.0, -v.1)
    };
    Some((free, v))
}

/// Friction `d` on each horizontal axis: under it, 0; else `d` less, never past 0.
fn slide_friction(v: Velocity, d: i16) -> Velocity {
    let slow = |s: i16| if s.abs() < d { 0 } else { s - s.signum() * d };
    Velocity {
        x: slow(v.x),
        y: 0,
        z: slow(v.z),
    }
}

/// Whether a sliding person at `v` is slow enough to settle, for its walking speed `speed` ("Knockback and
/// landing": vx² + vz² <= s² + s/4).
pub fn slow_enough(v: Velocity, speed: i32) -> bool {
    (v.x as i32).pow(2) + (v.z as i32).pow(2) <= speed * speed + speed / 4
}

/// One tick from `pos` (world units, wrapping): moves by the velocity, then gravity pulls; at or below
/// `ground` (its height under a position) the unit lands, still.
pub fn step(
    pos: (u16, u16),
    motion: Motion,
    ground: impl Fn((u16, u16)) -> i32,
) -> ((u16, u16), Motion, Option<Touchdown>) {
    let Some(height) = motion.height else {
        return (pos, motion, None);
    };
    let v = decay(motion.velocity);
    let pos = (
        pos.0.wrapping_add_signed(v.x),
        pos.1.wrapping_add_signed(v.z),
    );
    let height = height + v.y as i32;
    if height <= ground(pos) {
        return (
            pos,
            Motion::STILL,
            Some(Touchdown {
                speed: v.y,
                slide: (v.x, v.z),
            }),
        );
    }
    (
        pos,
        Motion::flying(
            Velocity {
                y: v.y.saturating_sub(GRAVITY),
                ..v
            },
            height,
        ),
        None,
    )
}

/// The turn after a blast's push ("Blast push and flight": two movement-and-gravity steps in one turn, measured): it
/// moves twice its velocity after one turn's caps, drag and gravity, and leaves with two turns of gravity
/// (pushed 196 up: rises 328, leaves at 132). Why the original runs two steps is not traced.
pub fn launch(
    pos: (u16, u16),
    motion: Motion,
    ground: impl Fn((u16, u16)) -> i32,
) -> ((u16, u16), Motion, Option<Touchdown>) {
    let Some(height) = motion.height else {
        return (pos, motion, None);
    };
    let v = decay(motion.velocity);
    let rise = v.y.saturating_sub(GRAVITY);
    let pos = (
        pos.0.wrapping_add_signed(v.x.saturating_mul(2)),
        pos.1.wrapping_add_signed(v.z.saturating_mul(2)),
    );
    let height = height + 2 * rise as i32;
    if height <= ground(pos) {
        return (
            pos,
            Motion::STILL,
            Some(Touchdown {
                speed: rise,
                slide: (v.x, v.z),
            }),
        );
    }
    let after = decay(v);
    (
        pos,
        Motion::flying(
            Velocity {
                x: after.x,
                y: rise.saturating_sub(GRAVITY),
                z: after.z,
            },
            height,
        ),
        None,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flat(_: (u16, u16)) -> i32 {
        100
    }

    #[test]
    fn a_building_turns_back_whoever_is_blown_into_its_side() {
        let walled = |c: (i32, i32)| c == (5, 5);
        let at = |x: u16, z: u16| (x, z);
        assert_eq!(
            bounce(at(2500, 2700), at(2580, 2700), (80, 0), walled),
            Some(((2556, 2700), (-80, 0))),
            "off its west side"
        );
        assert_eq!(
            bounce(at(2700, 3100), at(2710, 3060), (10, -40), walled),
            Some(((2694, 3076), (10, 40))),
            "off its south side"
        );
        assert_eq!(
            bounce(at(2500, 2700), at(2540, 2700), (40, 0), walled),
            None
        );
        assert_eq!(
            bounce(at(2600, 2700), at(2640, 2700), (40, 0), walled),
            None,
            "already in it: out it goes"
        );
    }

    #[test]
    fn a_launch_moves_twice_its_velocity_and_falls_two_turns_of_gravity() {
        let (pos, m, down) = launch(
            (1000, 1000),
            Motion::flying(Velocity::new(0, 196, -200), 100),
            flat,
        );
        assert_eq!(down, None);
        assert_eq!(m.height, Some(100 + 328), "measured: rose 328");
        assert_eq!(m.velocity.y, 132, "measured: leaves at 132");
        assert_eq!(
            pos,
            (1000, 1000 - 380),
            "capped at 192, dragged to 190, twice"
        );
    }

    #[test]
    fn a_weak_launch_is_only_a_slide() {
        let (pos, m, down) = launch(
            (1000, 1000),
            Motion::flying(Velocity::new(60, 20, 0), 100),
            flat,
        );
        assert!(down.is_some() && m == Motion::STILL);
        assert_eq!(pos, (1116, 1000));
    }

    fn sea() -> Heightmap {
        Heightmap::new(pop3_format::MAP_SIZE)
    }

    #[test]
    fn a_blown_person_on_flat_ground_loses_its_friction_each_turn_then_settles() {
        let (pos, v, settled) =
            blown_ground_turn(&sea(), (1000, 1000), Velocity::new(0, 0, -191), 40);
        assert_eq!(
            (pos, v.z, settled),
            ((1000, 881), -119, false),
            "measured: -116 after a -191 landing in the sea"
        );
        let (pos, v, settled) = blown_ground_turn(&sea(), pos, v, 40);
        assert_eq!((v.z, settled), (-47, false));
        assert!(blown_ground_turn(&sea(), pos, v, 40).2, "then slow enough");
        assert_eq!(
            slide_friction(Velocity::new(-10, 0, 20), LAND_FRICTION),
            Velocity::ZERO,
            "never past 0"
        );
    }

    #[test]
    fn on_a_slope_it_is_pushed_downhill_but_not_out_of_a_valley() {
        let mut t = Heightmap::new(pop3_format::MAP_SIZE);
        for z in 0..20 {
            for x in 0..20 {
                t.set(x, z, 100 * (10 - x).unsigned_abs() as u16);
            }
        }
        let on = |x: u16| (x * 512 + 256, 5 * 512 + 256);
        assert_eq!(slope(&t, on(4)), (100, 0), "100 down per cell toward +x");
        assert_eq!(slope_push(&t, on(4)), (37, 0), "3/8 of it");
        assert_eq!(
            slope_push(&t, on(15)),
            (-38, 0),
            "the other side, rounded down"
        );
        assert_eq!(slope_push(&t, (10 * 512, 5 * 512)).0, 0, "in the crease");
        let (pos, v, settled) = blown_ground_turn(&t, on(4), Velocity::ZERO, 40);
        assert_eq!(
            (pos.0, v, settled),
            (on(4).0 + 9, Velocity::ZERO, true),
            "37 less friction: a 9-unit nudge, then settled"
        );
        let mut cliff = Heightmap::new(pop3_format::MAP_SIZE);
        for z in 0..20 {
            for x in 0..20 {
                cliff.set(x, z, 1000u16.saturating_sub(500 * x as u16));
            }
        }
        let (_, v, settled) = blown_ground_turn(&cliff, on(1), Velocity::ZERO, 40);
        assert_eq!(
            (v.x, settled),
            (187, false),
            "too steep to stand: no friction, it slides on down"
        );
    }

    #[test]
    fn on_the_ground_nothing_moves() {
        let m = Motion {
            velocity: Velocity::new(5, 0, 0),
            height: None,
        };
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
        assert_eq!(
            heights,
            [198, 264, 298, 300, 270, 208, 114],
            "air drag doesn't touch the vertical axis"
        );
        assert_eq!(
            touchdown,
            Some(Touchdown {
                speed: -126,
                slide: (124, -4)
            })
        );
        assert_eq!(
            (pos, m),
            ((1048, 65442), Motion::STILL),
            "moved every tick, wrapping, horizontal drag slowing it down each step"
        );
    }

    #[test]
    fn velocity_caps_clamp_every_axis_every_step() {
        let m = Motion::flying(Velocity::new(300, 600, -300), 1000);
        let (_, m, _) = step((0, 0), m, flat);
        assert_eq!(
            (m.velocity.x, m.velocity.z),
            (
                HORIZONTAL_SPEED_CAP - AIR_DRAG,
                -(HORIZONTAL_SPEED_CAP - AIR_DRAG)
            ),
            "capped, then dragged"
        );
        assert_eq!(
            m.velocity.y,
            VERTICAL_SPEED_CAP - GRAVITY,
            "capped, then gravity for the next step"
        );
        let m = Motion::flying(Velocity::new(-300, -600, 300), 1000);
        let (_, m, _) = step((0, 0), m, flat);
        assert_eq!(
            (m.velocity.x, m.velocity.z),
            (
                -(HORIZONTAL_SPEED_CAP - AIR_DRAG),
                HORIZONTAL_SPEED_CAP - AIR_DRAG
            )
        );
        assert_eq!(
            m.velocity.y,
            -VERTICAL_SPEED_CAP - GRAVITY,
            "a downward cap keeps falling under gravity, no cap on that direction's growth here"
        );
    }

    #[test]
    fn air_drag_settles_at_zero_without_overshooting() {
        let m = Motion::flying(Velocity::new(3, 0, -3), 1000);
        let (_, m, _) = step((0, 0), m, flat);
        assert_eq!((m.velocity.x, m.velocity.z), (1, -1));
        let (_, m, _) = step((0, 0), m, flat);
        assert_eq!(
            (m.velocity.x, m.velocity.z),
            (0, 0),
            "down to zero, not past it"
        );
        let (_, m, _) = step((0, 0), m, flat);
        assert_eq!((m.velocity.x, m.velocity.z), (0, 0), "stays there");
    }

    #[test]
    fn lands_on_higher_ground_in_its_way() {
        let wall = |(x, _): (u16, u16)| if x >= 200 { 500 } else { 0 };
        let (pos, m, down) = step(
            (100, 0),
            Motion::flying(Velocity::new(150, 0, 0), 300),
            wall,
        );
        assert_eq!(
            (pos, m, down),
            (
                (248, 0),
                Motion::STILL,
                Some(Touchdown {
                    speed: 0,
                    slide: (148, 0)
                })
            ),
            "148 after drag, still past the wall's x"
        );
    }
}
