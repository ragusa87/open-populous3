//! A shaman's walk to cast on foot (rev/spells.md "Walk-to-cast (person state 38) and move arrival"): no
//! route, she heads straight at the target, aimed once and re-aimed every `REAIM` turns, turning at most
//! `TURN_RATE` a turn; a blocked step either waits for her turn to finish or tries the sidesteps (`Detours::tries`,
//! at her speed then twice it), the first free one held `Detours::hold` turns. She never gives up on her own.
//! `Detours` is any walker's way round (rev/orders.md "How long the way round is kept"), the panic run's too.

use crate::angle::{Angle, ONE, atan2, cos, sin};
use crate::time::Every;

/// She re-aims at the target on these turns.
pub const REAIM: Every = Every::new(4);
/// The most she turns in a turn, in 2048ths (every person profile).
pub const TURN_RATE: i32 = 256;
/// The way round a refused step tries, off the heading in 2048ths: `SIDESTEP` × 1 to 6, one side then the other,
/// 11 tries, the last (± 1020) on one side only (rev/orders.md "How long the way round is kept" [exe]).
pub const SIDESTEP: i32 = 170;
pub const TRIES: usize = 11;
/// The block count's cap, and the clear walk turns after which a block starts it again.
pub const MAX_BLOCKS: u8 = 48;
pub const CLEAR_RESET: u8 = 64;
const CLEAR_CAP: u8 = 100;
/// How long she walks on once in range with no charge left to cast.
pub const UNCAST_TURNS: u8 = 8;

/// A walker's record of its blocked steps (rev/orders.md "How long the way round is kept" [exe]): how many it met
/// lately, and the walk turns since its last way round ended.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Detours {
    pub count: u8,
    pub clear: u8,
}

impl Detours {
    /// A refused step: the count goes up (to `MAX_BLOCKS`), or starts again after `CLEAR_RESET` clear turns, which
    /// also asks for a new route (true).
    pub fn blocked(&mut self) -> bool {
        if self.clear > CLEAR_RESET {
            self.count = 0;
            true
        } else {
            self.count = (self.count + 1).min(MAX_BLOCKS);
            false
        }
    }

    /// The headings to try off the blocked one, in order: the first side by the count's parity (even: -).
    pub fn tries(&self) -> [i32; TRIES] {
        let first = if self.count.is_multiple_of(2) { -1 } else { 1 };
        std::array::from_fn(|k| {
            let side = if k.is_multiple_of(2) { first } else { -first };
            side * SIDESTEP * (k as i32 / 2 + 1)
        })
    }

    /// How many walk turns the way round found at try `k` is kept: (count + 1) × (k / 2 + 1) / 2.
    pub fn hold(&self, k: usize) -> u32 {
        (self.count as u32 + 1) * (k as u32 / 2 + 1) / 2
    }

    /// A walk turn not on a way round.
    pub fn clear_turn(&mut self) {
        self.clear = (self.clear + 1).min(CLEAR_CAP);
    }

    /// A way round is over.
    pub fn over(&mut self) {
        self.clear = 0;
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Steer {
    /// Where she is heading now, and where she turns to.
    pub heading: Angle,
    pub aim: Angle,
    /// World units a turn on flat ground, drawn once when she sets off (`speed`).
    pub speed: i32,
    /// A sidestep being held: its heading, turns left, at twice her speed.
    pub sidestep: Option<(Angle, u32, bool)>,
    /// Her blocked steps.
    #[serde(default)]
    pub detours: Detours,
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
            detours: Detours::default(),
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
        steer.sidestep = (turns > 1).then(|| (heading, turns - 1, double));
        if steer.sidestep.is_none() {
            steer.detours.over();
        }
        let length = if double { 2 * steer.speed } else { steer.speed };
        let d = step(heading, length);
        if free(d) {
            return Some(d);
        }
        steer.sidestep = None;
        steer.detours.over();
    } else {
        steer.detours.clear_turn();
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
    steer.detours.blocked();
    for double in [false, true] {
        let length = if double { 2 * steer.speed } else { steer.speed };
        for (k, off) in steer.detours.tries().into_iter().enumerate() {
            let heading = steer.heading.turned(off);
            let d = step(heading, length);
            if free(d) {
                let hold = steer.detours.hold(k);
                steer.sidestep = (hold > 1).then(|| (heading, hold - 1, double));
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
    fn the_way_round_alternates_by_the_count_and_lasts_with_it() {
        let mut d = Detours::default();
        d.blocked();
        assert_eq!(d.count, 1);
        assert_eq!(
            d.tries(),
            [170, -170, 340, -340, 510, -510, 680, -680, 850, -850, 1020]
        );
        assert_eq!((d.hold(0), d.hold(10)), (1, 6), "count 1: k / 2 + 1");
        d.blocked();
        assert_eq!(d.tries()[0], -170, "even: - first");
        assert_eq!(
            (0..TRIES).step_by(2).map(|k| d.hold(k)).collect::<Vec<_>>(),
            [1, 3, 4, 6, 7, 9]
        );
        d.count = 60;
        d.blocked();
        assert_eq!(d.count, MAX_BLOCKS);
        assert_eq!((d.hold(0), d.hold(10)), (24, 147));
        for _ in 0..=CLEAR_RESET {
            d.clear_turn();
        }
        assert!(d.blocked(), "a replan after 64 clear turns");
        assert_eq!(d.count, 0);
    }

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
        s.detours.count = 2;
        let d = next(&mut s, Angle::ZERO, false, 1000, not_east).expect("a sidestep");
        assert_eq!(d, step(Angle::new(170), 60), "count 3, odd: + first");
        assert!(s.sidestep.is_some(), "held (3 + 1) / 2 = 2 turns");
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
            "then at twice her speed (count 1, odd: + first)"
        );
        let mut s = Steer::new((0, 0), (1000, 0), 60);
        s.detours.clear = CLEAR_RESET;
        assert!(next(&mut s, Angle::ZERO, false, 1000, not_east).is_some());
        assert_eq!(
            s.sidestep, None,
            "the count starts again: (0 + 1) / 2 = 0 turns held"
        );
        let mut s = Steer::new((0, 0), (1000, 0), 60);
        assert_eq!(
            next(&mut s, Angle::ZERO, false, 1000, |_| false),
            None,
            "nothing free: she stands"
        );
    }
}
