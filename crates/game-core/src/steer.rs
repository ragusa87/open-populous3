//! A shaman's walk to cast on foot (rev/spells.md "Walk-to-cast (person state 38) and move arrival"): no
//! route, she heads straight at the target, aimed once and re-aimed every `REAIM` turns, turning at most
//! `TURN_RATE` a turn; a blocked step either waits for her turn to finish or tries the sidesteps (`SIDESTEPS`, at
//! her speed then twice it), the first free one held `SIDESTEP_HOLD` turns. She never gives up on her own.

use crate::angle::{Angle, ONE, atan2, cos, sin};
use crate::time::Every;

/// She re-aims at the target on these turns.
pub const REAIM: Every = Every::new(4);
/// The most she turns in a turn, in 2048ths (every person profile).
pub const TURN_RATE: i32 = 256;
/// The headings tried when the way ahead is blocked, off her own, in 2048ths, in order.
pub const SIDESTEPS: [i32; 12] = [
    170, -170, 340, -340, 510, -510, 680, -680, 850, -850, 1020, -1020,
];
/// How long she walks on once in range with no charge left to cast.
pub const UNCAST_TURNS: u8 = 8;
/// How long a sidestep found is held before she re-aims (turns; "a few turns" in the trace, a guess).
pub const SIDESTEP_HOLD: u8 = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Steer {
    /// Where she is heading now, and where she turns to.
    pub heading: Angle,
    pub aim: Angle,
    /// World units a turn on flat ground, drawn once when she sets off (`speed`).
    pub speed: i32,
    /// A sidestep being held: its heading, turns left, at twice her speed.
    pub sidestep: Option<(Angle, u8, bool)>,
    /// In range with no charge left: turns she still walks on (`UNCAST_TURNS`), then she stops, the spell uncast.
    pub uncast: Option<u8>,
}

impl Steer {
    /// Setting off from `from` towards `to` at `speed`, already facing it.
    pub fn new(from: (u16, u16), to: (u16, u16), speed: i32) -> Self {
        let aim = heading_to(from, to);
        Steer {
            heading: aim,
            aim,
            speed,
            sidestep: None,
            uncast: None,
        }
    }
}

/// Her speed for this walk: her walking speed and a random part of up to a quarter of it.
pub fn speed(walk: i32, roll: u32) -> i32 {
    walk + (roll % (walk / 4).max(1) as u32) as i32
}

/// The heading from `from` to `to`, the short way round the map.
pub fn heading_to(from: (u16, u16), to: (u16, u16)) -> Angle {
    atan2(
        crate::unit::torus_delta(from.1, to.1),
        crate::unit::torus_delta(from.0, to.0),
    )
}

/// `heading` turned towards `aim` by at most `TURN_RATE`.
pub fn turn_toward(heading: Angle, aim: Angle) -> Angle {
    let off = aim.turned(-(heading.steps() as i32)).signed();
    heading.turned(off.clamp(-TURN_RATE, TURN_RATE))
}

/// A step of `length` along `heading`.
pub fn step(heading: Angle, length: i32) -> (i32, i32) {
    (
        length * cos(heading.steps()) / ONE,
        length * sin(heading.steps()) / ONE,
    )
}

/// One turn's move: re-aim on a `REAIM` turn (`now_reaims`), then the step she takes (None: she stands), given
/// `free(dx, dz)`, whether a step is allowed, and `left`, how far the target still is (she never steps past it).
pub fn next(
    steer: &mut Steer,
    to_target: Angle,
    now_reaims: bool,
    left: i32,
    free: impl Fn((i32, i32)) -> bool,
) -> Option<(i32, i32)> {
    if let Some((heading, turns, double)) = steer.sidestep {
        steer.sidestep = (turns > 1).then_some((heading, turns - 1, double));
        let length = if double { 2 * steer.speed } else { steer.speed };
        let d = step(heading, length);
        if free(d) {
            return Some(d);
        }
        steer.sidestep = None;
    }
    if now_reaims {
        steer.aim = to_target;
    }
    steer.heading = turn_toward(steer.heading, steer.aim);
    let d = step(steer.heading, steer.speed.min(left));
    if d == (0, 0) || free(d) {
        return (d != (0, 0)).then_some(d);
    }
    if steer.heading != steer.aim {
        return None;
    }
    for double in [false, true] {
        let length = if double { 2 * steer.speed } else { steer.speed };
        for off in SIDESTEPS {
            let heading = steer.heading.turned(off);
            let d = step(heading, length);
            if free(d) {
                steer.sidestep =
                    Some((heading, SIDESTEP_HOLD - 1, double)).filter(|_| SIDESTEP_HOLD > 1);
                return Some(d);
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_speed_adds_up_to_a_quarter_more() {
        assert_eq!(
            (speed(56, 0), speed(56, 13), speed(56, 14)),
            (56, 69, 56),
            "the shaman: 56 to 69"
        );
        assert_eq!(speed(3, 7), 3, "never a division by zero");
    }

    #[test]
    fn she_turns_at_most_256_a_turn_the_short_way() {
        assert_eq!(
            turn_toward(Angle::new(0), Angle::new(1000)),
            Angle::new(256)
        );
        assert_eq!(
            turn_toward(Angle::new(100), Angle::new(2000)),
            Angle::new(2000),
            "148 the other way round"
        );
        assert_eq!(
            turn_toward(Angle::new(0), Angle::new(1500)),
            Angle::new(2048 - 256)
        );
    }

    #[test]
    fn heads_straight_and_stops_on_the_target() {
        let mut s = Steer::new((0, 0), (1000, 0), 60);
        assert_eq!(
            next(&mut s, Angle::ZERO, false, 1000, |_| true),
            Some((60, 0))
        );
        assert_eq!(
            next(&mut s, Angle::ZERO, false, 25, |_| true),
            Some((25, 0)),
            "never past it"
        );
        assert_eq!(
            next(&mut s, Angle::ZERO, false, 0, |_| true),
            None,
            "on it: stands"
        );
    }

    #[test]
    fn blocked_she_waits_while_turning_else_sidesteps_and_holds_it() {
        let mut s = Steer::new((0, 0), (1000, 0), 60);
        s.aim = Angle::new(512);
        assert_eq!(
            next(&mut s, Angle::new(512), false, 1000, |_| false),
            None,
            "still turning: no move"
        );
        let mut s = Steer::new((0, 0), (1000, 0), 60);
        let not_east = |(dx, dz): (i32, i32)| dx < 50 || dz != 0;
        let d = next(&mut s, Angle::ZERO, false, 1000, not_east).expect("a sidestep");
        assert_eq!(d, step(Angle::new(170), 60), "the first one: 170 off");
        assert!(s.sidestep.is_some());
        assert_eq!(
            next(&mut s, Angle::ZERO, true, 1000, not_east),
            Some(d),
            "held, not re-aimed"
        );
        let mut s = Steer::new((0, 0), (1000, 0), 60);
        let only_far = |(dx, dz): (i32, i32)| dx * dx + dz * dz > 100 * 100;
        assert_eq!(
            next(&mut s, Angle::ZERO, false, 1000, only_far),
            Some(step(Angle::new(170), 120)),
            "then at twice her speed"
        );
        let mut s = Steer::new((0, 0), (1000, 0), 60);
        assert_eq!(
            next(&mut s, Angle::ZERO, false, 1000, |_| false),
            None,
            "nothing free: she stands"
        );
    }
}
