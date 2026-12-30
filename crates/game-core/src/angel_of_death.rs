//! The Angel of Death (rev/angel-of-death.md "Angel of Death mechanics", rev/spell-effects.md "Per spell" row 13, model 13). Cast like
//! any other spell: an invisible meteor falls (`Cast`, `FALL_TICKS`) and, the instant it crosses the ground, starts
//! a real terrain ripple (`Shockwave`, `apply_shockwave`); the turn after, the real creature
//! (`unit::UnitKind::AngelOfDeath`, person state 28 in the original) appears and runs entirely on its own from there
//! (`GameMap::tend_angels_of_death`), never through `Command`: nobody ever selects or orders it
//! (`Action::can_take_orders`'s own exclusion list keeps it, and whoever it grabs, out of reach).
//!
//! It takes `APPEAR_TURNS` to rise, shows itself to the player if it is not too far from where they look (`Viewpoint`,
//! "Scripted approach"), then hunts a rival angel first, else the nearest eligible enemy anywhere on the
//! map; waits `ENGAGE_WAIT` on a plain victim, frightens whoever stands round it (`angel_panic`), swoops down onto it
//! (`dive_step`, turning twice as fast), grabs it within `GRAB_REACH` (inside a building too, pulled out at its centre
//! or its tower post, the building worn; a passenger taken off its vehicle), climbs `CARRY_CLIMB` curving to one side
//! (or hanging still, its way ahead blocked), takes its life and throws it at countdown `RELEASE_AT` along its own
//! facing, and turns about. Two angels meeting cost each other their whole lives (`angel_fight`).
//!
//! Its end (rev/angel-of-death.md "Angel of Death: end, kills, rivals, buildings and flight constants" [exe]): once
//! `AOD_DURATION` is over or `AOD_KILL_COUNT` people are killed (`balance::Angels`), and it neither closes in nor
//! carries anyone, it leaves over `RETIRE_TURNS` and is gone; at `CRITICAL_LIFE` it goes at once in a blast.
//! Firewarriors can shoot it (`attack::may_shoot`) for 25/256 of a bolt.
//!
//! Not from the trace, tagged here rather than silently guessed at:
//! - The slow-down far off course chasing a rival is `[ours]`. The victim is held at the angel's own x/z, not at its
//!   mesh's mouth point (the simulation has no mesh); only the drop under it, `HOLD_DROP`, is kept.
//! - Its tilt (`Flight::pitch`/`bank`, drawn only) is traced but for the bank's rate back to level.
//! - The dive aims at the victim's own standing height; a drum tower's platform (`TOWER_PLATFORM`) and the building
//!   and tree tops it clears when not swooping (`BUILDING_TOP`/`TREE_TOP`) are ours: the simulation keeps no object
//!   heights.
//! - Housed victims are reached at the building's centre or the tower post; people inside are never frightened.
//! - The shadow and the smoke as it appears, and the debris as it goes: undone.
//! - Still no 2D unit sprite (`UnitKind::AngelOfDeath` is deliberately left out of `UnitKind::ALL`, so nothing in
//!   the boot job or the generated-figure fallback ever tries to draw one): it is drawn instead as a real 3D
//!   object-bank mesh, like a vehicle (`game-client`'s own `angel_of_death.rs`, rev/angel-of-death.md "Angel of
//!   Death mechanics" "Visuals").

use crate::angle::{self, Angle};
use crate::effect::{DamageKind, Effect, EffectKind};
use crate::event::WorldEvent;
use crate::map::{GameMap, torus_dist2};
use crate::terrain::Heightmap;
use crate::time::{Countdown, Ticks};
use crate::tribes::Owner;
use crate::unit::{Action, Unit, UnitId, UnitKind, torus_delta};
use pop3_format::WORLD_UNITS_PER_CELL;

/// The invisible meteor's own fall: height 2048, -256 world units/tick (rev/angel-of-death.md), so 8 ticks.
pub const FALL_TICKS: Ticks = Ticks::new(8);
/// The ground shockwave: a 9-tick (0.75 s) outward ring, amplitude 64 down to 0 in steps of 8.
pub const RIPPLE_TICKS: usize = 9;
pub const RIPPLE_AMPLITUDES: [i32; RIPPLE_TICKS] = [64, 56, 48, 40, 32, 24, 16, 8, 0];
/// How long it carries a grabbed victim (28 turns, 2.3 s, exe-confirmed).
pub const CARRY_TICKS: Ticks = Ticks::new(28);
/// It grabs a victim once both `|dx|` and `|dz|` are under `GRAB_REACH`; it hits a rival angel under `FIGHT_RANGE`,
/// world units.
pub const GRAB_REACH: i32 = 504;
pub const FIGHT_RANGE: i32 = 312;
/// What a grab jolts its victim's vehicle by, along the angel's heading, world units ("Vehicle passengers" [exe]).
pub const GRAB_VEHICLE_PUSH: i32 = 40;
/// Its roaming speed between victims (`UnitKind::AngelOfDeath::speed`'s single source), world units a turn
/// (rev/angel-of-death.md flight constants, "Roaming speed").
pub const SPEED: i32 = 160;
/// Its speed closing in on someone in the open, and on someone at a drum tower's post, someone still on a door cell or
/// a rival angel.
pub const CLOSING_SPEED: i32 = 160;
pub const CLOSING_SPEED_FAST: i32 = 200;
/// How far its heading turns in a tick, 2048 a turn, and how many times that closing in on someone.
pub const TURN_RATE: i32 = 56;
pub const CLOSING_TURN_FACTOR: i32 = 2;
/// How high above the ground it cruises, and once it is leaving, each and up to `CRUISE_ROLL` - 1 more, rolled again
/// every `CRUISE_AGAIN.0` turns and up to `CRUISE_AGAIN.1` - 1 more; how fast it gets there, terrain height units.
pub const CRUISE_HEIGHT: i32 = 600;
pub const RETIRE_HEIGHT: i32 = 500;
pub const CRUISE_ROLL: u32 = 32;
pub const CRUISE_AGAIN: (u32, u32) = (8, 16);
pub const CLIMB_RATE: i32 = 16;
pub const APPEAR_CLIMB: i32 = 8;
pub const RETIRE_CLIMB: i32 = 12;
/// How long it takes to appear, and to leave.
pub const APPEAR_TURNS: u32 = 36;
pub const RETIRE_TURNS: u32 = 16;
/// The scripted approach (rev/angel-of-death.md "Angel of Death flight pose, wing beat and dive" "Scripted approach"
/// [exe]): it flies up to `SHOW_HEIGHT` at a point of the player's view, at most `SHOW_TURNS` and unless `SHOW_FAR` or
/// more away on an axis or the camera moves; once within `SHOW_REACH` it faces the camera `FACE_TURNS` at `FACE_SPEED`, tipped
/// `FACE_PITCH`, roaring on turns `FACE_ROAR`; then it turns away for `LEAVE_TURNS`, `LEAVE_ASIDE` to a side, down
/// to `LEAVE_HEIGHT`, and hunts.
/// Over the sea, as the camera's eye is, and never under `CRUISE_HEIGHT` over the ground. [ours] The original's is 2816,
/// just over the top of our view, whose opening is not its own.
pub const SHOW_HEIGHT: i32 = 2200;
pub const SHOW_START_SPEED: i32 = 56;
pub const SHOW_TURNS: u32 = 120;
pub const SHOW_REACH: i32 = 568;
pub const SHOW_FAR: i32 = 12288;
pub const FACE_TURNS: u32 = 32;
pub const FACE_SPEED: i32 = 8;
pub const FACE_PITCH: i32 = -256;
pub const FACE_PITCH_RATE: i32 = 34;
pub const FACE_ROAR: std::ops::RangeInclusive<u32> = 14..=22;
/// It has reached its height within this much.
pub const FACE_SETTLED: i32 = 32;
pub const LEAVE_TURNS: u32 = 32;
pub const LEAVE_ASIDE: i32 = 341;
pub const LEAVE_HEIGHT: i32 = 768;
pub const LEAVE_START_SPEED: i32 = 32;
/// How far before the point looked at it shows itself, towards the camera: close up, at about the height of its eye (12190
/// back, 2265 / 256 cells up; rev/camera.md).
pub const SHOW_BEFORE: i32 = 6656;
/// Its climb and descent meanwhile, a turn: a guess, not traced.
pub const SHOW_CLIMB: i32 = 48;
/// Found below its floor, `MIN_CLEARANCE` over what stands under it (the bare ground, closing in or carrying), it rises
/// `FLOOR_RISE` a tick.
pub const MIN_CLEARANCE: i32 = 100;
pub const FLOOR_RISE: i32 = 64;
/// At this life or less it is done for: it goes in a blast.
pub const CRITICAL_LIFE: u16 = 2;
/// `[ours]`: how high a building's and a tree's tops stand over the ground, terrain height units — the floor it
/// keeps `MIN_CLEARANCE` over when neither closing in nor carrying (traced: "the tallest building/tree top
/// underneath"; the simulation keeps no object heights of its own).
pub const BUILDING_TOP: i32 = 400;
pub const TREE_TOP: i32 = 300;
/// Ticks between locking onto a plain victim and setting off (the trace's own "wait 2 ticks").
pub const ENGAGE_WAIT: Ticks = Ticks::new(2);
/// Carrying, it goes at 30/32 of the speed it grabbed at, slowing to half that (`Angel::carry_speed`), while it climbs
/// to `CARRY_CLIMB` over its height at the grab, `CARRY_CLIMB_RATE` a tick (rev/angel-of-death.md "Angel of Death
/// flight pose, wing beat and dive" "Carry turn"). With `LOOK_AHEAD_CELLS` ahead clear it curves `CARRY_TURN` a
/// tick to the side its victim's id parity picks, banked `CARRY_BANK`, whenever the way along the new heading is
/// clear too; blocked at the grab, it slows to a standstill instead, level, until it turns about.
pub const CARRY_CLIMB: i32 = 800;
pub const CARRY_CLIMB_RATE: i32 = 48;
pub const CARRY_TURN: i32 = 22;
pub const CARRY_BANK: i32 = 170;
pub const LOOK_AHEAD_CELLS: i32 = 5;
/// `[ours]`: how high a guard stands on a drum tower's platform, terrain height units (traced: the slot's height
/// from the tower's shape, which the simulation does not keep); a boat hut's and an airship hut's are traced.
pub const TOWER_PLATFORM: i32 = 250;
pub const BOAT_HUT_STANDING: i32 = 70;
pub const AIRSHIP_HUT_STANDING: i32 = 116;
/// The carry countdown it lets go at, and the one it stops at, kicked back `KICK_BACK`, to turn about (180 degrees).
pub const RELEASE_AT: u32 = 8;
pub const TURN_ABOUT_AT: u32 = 7;
pub const KICK_BACK: i32 = 256;
/// Its victim's throw (rev/angel-of-death.md "Release"): `THROW_KICK` added to its velocity along the angel's facing,
/// its vertical speed set to `THROW_UP`; the blown-person physics then clips it (`physics::HORIZONTAL_SPEED_CAP`).
pub const THROW_KICK: i32 = 400;
pub const THROW_UP: i32 = 138;
/// Turns a roar lasts (traced for the one as it turns about, `[ours]` for the others), and the chance of one, 1 in
/// this many turns, while it eyes a victim before setting off (rev/angel-of-death.md "against a non-angel locked
/// target").
pub const ROAR_TURNS: u8 = 4;
pub const ROAR_ODDS: u32 = 64;
/// How far under the angel its victim hangs (rev/angel-of-death.md state 40: the mouth point lowered by 46).
pub const HOLD_DROP: i32 = 46;
/// Those it frightens run off away from it, up to this much (2048 a turn) to either side.
pub const PANIC_SPREAD: i32 = 455;
/// How far a rival angel it hits is pushed along its heading, and up, world units.
pub const FIGHT_KNOCKBACK: i32 = 800;
pub const FIGHT_UP: i32 = 138;

/// Where the player looks (`Command::Look`): the point their camera is centred on (world units), and which way it faces.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Viewpoint {
    pub at: (u16, u16),
    pub look: Angle,
}

impl Viewpoint {
    /// Whether the camera has moved since `before`: over half a cell, or 5 degrees [ours: how much counts is not traced].
    pub fn moved_from(&self, before: &Viewpoint) -> bool {
        let half = WORLD_UNITS_PER_CELL as i32 / 2;
        let turn =
            Angle::new(self.look.steps().wrapping_sub(before.look.steps()) % crate::angle::TURN);
        torus_delta(before.at.0, self.at.0).abs() > half
            || torus_delta(before.at.1, self.at.1).abs() > half
            || turn.signed().abs() > crate::angle::TURN as i32 / 72
    }

    /// The way to the camera, seen from what it looks at.
    fn back(&self) -> Angle {
        self.look.turned(angle::TURN as i32 / 2)
    }

    /// Where an angel shows itself to it.
    fn stage(&self) -> (u16, u16) {
        let (dx, dz) = angle::rotate((SHOW_BEFORE, 0), self.back().steps());
        (
            self.at.0.wrapping_add(dx as u16),
            self.at.1.wrapping_add(dz as u16),
        )
    }
}

/// The heading from `from` to `to`.
fn heading_to(from: (u16, u16), to: (u16, u16)) -> Angle {
    angle::atan2(torus_delta(from.1, to.1), torus_delta(from.0, to.0))
}

/// An Angel of Death's own flight: never through the generic `Motion`/physics (no gravity, no touchdown — it
/// never lands).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Flight {
    pub heading: Angle,
    pub height: i32,
    /// World units a tick.
    pub speed: i32,
    /// Its body's tilt, drawn only (2048 a turn): nose up, and leaning into the turn (towards a growing heading).
    pub pitch: i32,
    pub bank: i32,
}

/// `heading` turned towards `want` by at most `rate`.
pub fn steer(heading: Angle, want: Angle, rate: i32) -> Angle {
    let off = Angle::new(want.steps().wrapping_sub(heading.steps()) % crate::angle::TURN).signed();
    heading.turned(off.clamp(-rate, rate))
}

/// Its tilt (rev/angel-of-death.md "Angel of Death flight pose, wing beat and dive" "Tilt"), each moved a constant
/// rate a tick: nose up by up to `PITCH_MAX` with its speed deficit at `PITCH_RATE`, back to level at `LEVEL_RATE`
/// (closing in, carrying, at full speed); leaning into turns sharper than `BANK_FROM` by up to `BANK_MAX` at
/// `BANK_RATE`, level where the pitch is but for the carry's own turn. Going back level at `BANK_RATE` is ours.
pub const PITCH_MAX: i32 = 455;
pub const PITCH_RATE: i32 = 45;
pub const LEVEL_RATE: i32 = 1;
pub const BANK_FROM: i32 = 0x200;
pub const BANK_MAX: i32 = 0x155;
pub const BANK_RATE: i32 = 0x38;

/// `angle` moved `rate` towards `target` the short way round (2048 a turn), snapping onto it within `rate`.
pub fn step_angle(angle: i32, target: i32, rate: i32) -> i32 {
    let gap = Angle::new((target - angle).rem_euclid(crate::angle::TURN as i32) as u32).signed();
    let moved = if gap.abs() > rate {
        angle + gap.signum() * rate
    } else {
        target
    };
    Angle::new(moved.rem_euclid(crate::angle::TURN as i32) as u32).signed()
}

/// How far nose up it wants to be at `speed` short of `target_speed`: the full deficit (100) at a third of it or less.
pub fn pitch_target(speed: i32, target_speed: i32) -> i32 {
    if speed >= target_speed {
        return 0;
    }
    let deficit = if speed <= target_speed / 3 {
        100
    } else {
        (target_speed - speed).clamp(0, 100)
    };
    deficit * PITCH_MAX / 100
}

/// How far it leans with its heading `error` (signed) from where it wants to go.
pub fn bank_target(error: i32) -> i32 {
    if error.abs() > BANK_FROM {
        error.signum() * BANK_MAX.min(error.abs() / 3)
    } else {
        0
    }
}

/// One tick of its tilt in `action`, `turn_error` off the heading it wants, its carry having turned `carry_turn`.
fn tilt(flight: &mut Flight, action: Action, turn_error: i32, carry_turn: i32) {
    let level =
        matches!(action, Action::Closing { .. } | Action::Carrying { .. }) || flight.speed >= SPEED;
    flight.pitch = if level {
        step_angle(flight.pitch, 0, LEVEL_RATE)
    } else {
        step_angle(flight.pitch, pitch_target(flight.speed, SPEED), PITCH_RATE)
    };
    let bank = if carry_turn != 0 {
        carry_turn.signum() * CARRY_BANK
    } else if level {
        0
    } else {
        bank_target(turn_error)
    };
    flight.bank = step_angle(flight.bank, bank, BANK_RATE);
}

/// One tick of its dive from `height` towards `target`, `dist` away at `speed` (rev/angel-of-death.md "Angel of Death
/// flight pose, wing beat and dive"): a vertical speed timed to arrive with it, halved within twice that speed of
/// the target height and halved again within once.
pub fn dive_step(height: i32, target: i32, dist: i32, speed: i32) -> i32 {
    let dh = target - height;
    let v = dh.abs() / (dist / speed.max(1)).max(1);
    let v = if dh.abs() <= v {
        v / 4
    } else if dh.abs() <= 2 * v {
        v / 2
    } else {
        v
    };
    height + dh.signum() * v.max(1).min(dh.abs())
}

/// Its speed a tick later, wanting `target`: 38/32 of it (at least 4 more) below that, 30/32 above.
pub fn accelerate(speed: i32, target: i32) -> i32 {
    if speed < target {
        (speed * 38 / 32).max(speed + 4).min(target)
    } else {
        (speed * 30 / 32).max(target)
    }
}

/// `value` brought towards `target` by at most `step`.
pub fn ease(value: i32, target: i32, step: i32) -> i32 {
    value + (target - value).clamp(-step, step)
}

/// The angle of a unit's own `facing` octant (0 = +z, 2 = +x).
/// The victim's velocity once thrown: `before` plus `THROW_KICK` along `heading`, `THROW_UP` upwards.
pub fn throw_velocity(before: crate::motion::Velocity, heading: Angle) -> crate::motion::Velocity {
    let (dx, dz) = angle::rotate((THROW_KICK, 0), heading.steps());
    let add = |v: i16, d: i32| (v as i32 + d).clamp(i16::MIN as i32, i16::MAX as i32) as i16;
    crate::motion::Velocity::new(add(before.x, dx), THROW_UP as i16, add(before.z, dz))
}

pub fn facing_angle(facing: u8) -> Angle {
    Angle::new(
        (crate::angle::TURN / 4).wrapping_sub(facing as u32 * crate::angle::TURN / 8)
            % crate::angle::TURN,
    )
}

/// Whether `at` is within its grab reach of `aim`: both `|dx|` and `|dz|` under `GRAB_REACH`.
pub fn within_reach(at: (u16, u16), aim: (u16, u16)) -> bool {
    torus_delta(at.0, aim.0).abs() < GRAB_REACH && torus_delta(at.1, aim.1).abs() < GRAB_REACH
}

/// The side a carry curves to: one way for a victim with an odd id, the other for an even one.
pub fn carry_turn(victim: UnitId) -> i32 {
    if victim.raw() % 2 == 1 {
        CARRY_TURN
    } else {
        -CARRY_TURN
    }
}

/// Where an angel is in its life: hunting, or (a statue angel and its squadron, `statue_angel.rs`, rev/angel-of-death.md
/// "The statue angel and its squadron (effect 91)" [exe]) still in its prologue, neither hunting nor panicking anyone.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Phase {
    #[default]
    Hunt,
    /// Just come, `left` turns more: rising, before it hunts.
    Appear { left: u32 },
    /// Flying up to where the player looks (`view`), to show itself, `left` turns at most.
    Show { left: u32, view: Viewpoint },
    /// Facing the player's camera, `turn` turns in.
    Face { turn: u32, view: Viewpoint },
    /// Turning away to `heading`, `left` turns, then the hunt.
    Leave { left: u32, heading: Angle },
    /// Its time or its kills used up, `left` turns more: flying on, then gone.
    Retire { left: u32 },
    /// Held over its statue, which sets its heading.
    Statue,
    /// Rising out of the statue, `speed` its last climb a turn.
    Rising { speed: i32 },
    /// Cruising before the launch, `left` turns.
    Cruise { left: u32 },
    /// The squadron launch, as its leader: `turn` turns in, its wingmen by slot 2-5.
    Launch {
        turn: u32,
        wingmen: [Option<UnitId>; 4],
    },
    /// A wingman hovering in its slot, moved by its leader.
    Escort,
    /// A wingman let go: `left` turns, then a random heading and the hunt.
    Release { left: u32 },
}

/// How long an angel a whirlwind runs over spins, from the last turn it was on its cell (rev/angel-of-death.md "Angel
/// of Death: end, kills, rivals, buildings and flight constants" [exe]), and how much it turns each of them (a guess:
/// once round), its hunt dropped meanwhile.
pub const SPIN_TURNS: u32 = 16;
const SPIN_STEP: i32 = angle::TURN as i32 / SPIN_TURNS as i32;

/// The squadron launch's turns (the leader's inner steps 0-6: 16, 8, 8, 16, 8, 8, 16): the first pair of wingmen
/// appears, slides sideways, the second pair appears off the first, slides, the wingmen are let go `RELEASE_AT_TURN`,
/// and the leader turns a quarter and hunts at the end.
pub const FIRST_PAIR_AT: u32 = 16;
pub const SECOND_PAIR_AT: u32 = 48;
pub const SLIDE_TURNS: u32 = 8;
pub const RELEASE_AT_TURN: u32 = 72;
pub const LAUNCH_TURNS: u32 = 80;
/// A wingman's sideways slide a turn, world units.
pub const SLIDE: i32 = 116;
/// A wingman waits `slot × RELEASE_WAIT` turns once let go.
pub const RELEASE_WAIT: u32 = 16;

/// What the launch does on its turn `turn` (0-based): which wingman slots appear (each off its parent: slot 2 and 3
/// off the leader, 4 off 2, 5 off 3), which slide, whether the wingmen are let go, whether it ends.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LaunchStep {
    pub spawn: Option<[(u8, u8); 2]>,
    pub slide: Option<[u8; 2]>,
    pub release: bool,
    pub done: bool,
}

pub fn launch_step(turn: u32) -> LaunchStep {
    let slide = |from: u32| (from..from + SLIDE_TURNS).contains(&turn);
    LaunchStep {
        spawn: match turn {
            FIRST_PAIR_AT => Some([(1, 2), (1, 3)]),
            SECOND_PAIR_AT => Some([(2, 4), (3, 5)]),
            _ => None,
        },
        slide: if slide(FIRST_PAIR_AT + SLIDE_TURNS) {
            Some([2, 3])
        } else if slide(SECOND_PAIR_AT + SLIDE_TURNS) {
            Some([4, 5])
        } else {
            None
        },
        release: turn == RELEASE_AT_TURN,
        done: turn + 1 >= LAUNCH_TURNS,
    }
}

/// The side a wingman of `slot` slides to: slots 2 and 4 a quarter turn left of the heading, 3 and 5 right.
pub fn slide_heading(heading: Angle, slot: u8) -> Angle {
    heading.turned(if slot.is_multiple_of(2) { -512 } else { 512 })
}

/// An Angel of Death's own state (`Unit::angel`): its flight, the kills it has made and how long it has left to
/// live (`balance::Angels`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Angel {
    pub flight: Flight,
    pub kills: u8,
    pub left: Countdown,
    /// The height it climbs to while carrying: `CARRY_CLIMB` over where it grabbed.
    pub carry_top: i32,
    /// Its way ahead was blocked when it grabbed: it stands still in the air until it turns about.
    pub carry_blocked: bool,
    /// The speed it slows to while carrying.
    pub carry_speed: i32,
    /// The heading it turns about to at the end of a carry.
    pub about: Angle,
    /// The height over the ground it cruises at, and how long until it is rolled again.
    pub cruise: i32,
    pub cruise_again: Countdown,
    #[serde(default)]
    pub phase: Phase,
    /// Turns it goes on spinning, caught by a whirlwind (`SPIN_TURNS`).
    #[serde(default)]
    pub spin: u32,
    /// Turns it goes on roaring (sound and the smoke from its mouth, for the client).
    #[serde(default)]
    pub roar: u8,
}

impl Angel {
    /// A fresh angel over ground at `ground`, cruising, to live `duration`.
    pub fn new(ground: i32, duration: crate::balance::Turns) -> Angel {
        Angel {
            flight: Flight {
                height: ground + CRUISE_HEIGHT,
                ..Flight::default()
            },
            kills: 0,
            left: Countdown::new(Ticks::new(duration.0)),
            carry_top: ground + CRUISE_HEIGHT,
            carry_blocked: false,
            carry_speed: 0,
            about: Angle::ZERO,
            cruise: CRUISE_HEIGHT,
            cruise_again: Countdown::new(Ticks::ZERO),
            phase: Phase::Hunt,
            spin: 0,
            roar: 0,
        }
    }

    /// One the spell brings: `MIN_CLEARANCE` over the ground, rising before it hunts.
    pub fn appearing(ground: i32, duration: crate::balance::Turns) -> Angel {
        let mut angel = Angel::new(ground, duration);
        angel.flight.height = ground + MIN_CLEARANCE;
        angel.phase = Phase::Appear { left: APPEAR_TURNS };
        angel
    }
}

/// The spell's own cast sequence: the meteor falling, invisible throughout. A one-shot controller, not a
/// standing effect — `FALL_TICKS` long, firing everything on its last turn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Cast {
    turn: u32,
}

/// Cast by tribe `owner` at `at` (world units): the fall, then one more turn for the angel to appear.
pub fn cast(owner: impl Into<Owner>, at: (u16, u16)) -> Effect {
    Effect::new(
        owner,
        at,
        Countdown::new(FALL_TICKS + Ticks::new(1)),
        EffectKind::AngelOfDeath(Cast::default()),
    )
}

impl Cast {
    /// One turn of the fall. On its last one the meteor crosses the ground and starts the shockwave; the turn after,
    /// once the meteor is gone, the real angel appears (`WorldEvent::SpawnAngelOfDeath`'s handler).
    pub fn turn(&mut self, at: (u16, u16), owner: Owner) -> Vec<WorldEvent> {
        let events = match self.turn + 1 {
            t if t == FALL_TICKS.get() => vec![WorldEvent::SpawnEffect(shockwave(owner, at))],
            t if t == FALL_TICKS.get() + 1 => vec![WorldEvent::SpawnAngelOfDeath { owner, at }],
            _ => Vec::new(),
        };
        self.turn += 1;
        events
    }
}

/// One ground shockwave, rippling outward from `at` for `RIPPLE_TICKS`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Shockwave {
    turn: u32,
}

fn shockwave(owner: impl Into<Owner>, at: (u16, u16)) -> Effect {
    Effect::new(
        owner,
        at,
        Countdown::new(Ticks::new(RIPPLE_TICKS as u32)),
        EffectKind::AngelOfDeathShockwave(Shockwave::default()),
    )
}

impl Shockwave {
    pub fn turn(&mut self, at: (u16, u16)) -> Vec<WorldEvent> {
        let cell = (crate::unit::cell_of(at.0), crate::unit::cell_of(at.1));
        let events = vec![WorldEvent::Terrain(
            crate::effect::TerrainChange::AngelOfDeathShockwave {
                at: cell,
                turn: self.turn,
            },
        )];
        self.turn += 1;
        events
    }
}

/// The ring `radius` cells out from `centre` (a discretized circle, wrapped): every cell whose rounded distance
/// from `centre` is `radius` (the centre itself, for `radius` 0).
fn ring_cells(centre: (i32, i32), radius: u32) -> Vec<(i32, i32)> {
    if radius == 0 {
        return vec![centre];
    }
    let r = radius as i32;
    (-r..=r)
        .flat_map(|dz| (-r..=r).map(move |dx| (dx, dz)))
        .filter(|&(dx, dz)| (((dx * dx + dz * dz) as f32).sqrt().round() as i32) == r)
        .map(|(dx, dz)| (centre.0 + dx, centre.1 + dz))
        .collect()
}

/// One tick of the shockwave: the ring at `turn` cells out rises by `RIPPLE_AMPLITUDES[turn]`, the one at
/// `turn - 1` (if any) settles back down by its own turn's amplitude — the two additive deltas exactly cancel
/// out once both have played, no snapshot needed.
pub fn apply_shockwave(
    terrain: &mut Heightmap,
    at: (i32, i32),
    turn: u32,
) -> crate::terrain::DirtyRect {
    let mut touched = Vec::new();
    if turn > 0
        && let Some(&was) = RIPPLE_AMPLITUDES.get(turn as usize - 1)
    {
        for (x, z) in ring_cells(at, turn - 1) {
            terrain.set(x, z, (terrain.get(x, z) as i32 - was).max(0) as u16);
            touched.push((x, z));
        }
    }
    if let Some(&now) = RIPPLE_AMPLITUDES.get(turn as usize) {
        for (x, z) in ring_cells(at, turn) {
            terrain.set(
                x,
                z,
                (terrain.get(x, z) as i32 + now).clamp(0, crate::terrain::MAX_HEIGHT as i32) as u16,
            );
            touched.push((x, z));
        }
    }
    crate::terrain::DirtyRect::bounding(touched)
}

impl GameMap {
    /// `GIVE_UP_AND_SULK`'s sweep (`0x41CA10`): every living Angel of Death of `tribe` has its life
    /// rerolled down to a random 32-95 (out of its full life, `balance.units.life`) — crippling, not
    /// killing (ai-scripts.md "Other ON/OFF switches", confirmed).
    pub(crate) fn ai_cripple_angels_of_death(&mut self, tribe: crate::tribes::TribeId) {
        const MIN: u32 = 32;
        const MAX: u32 = 95;
        let ids: Vec<UnitId> = self
            .units
            .iter()
            .filter(|u| u.kind == UnitKind::AngelOfDeath && u.is_alive() && u.owner == tribe)
            .map(|u| u.id)
            .collect();
        for id in ids {
            let roll = MIN + self.rng.next_u32() % (MAX - MIN + 1);
            if let Some(u) = self.unit_mut(id) {
                u.health = crate::health::Health::new(roll as u16, u.health.max());
            }
        }
    }

    /// Every Angel of Death, on its own: first those done for go; then, alive, it hunts (a rival angel first, else the
    /// nearest eligible enemy), closes in, grabs or fights - all independent of `Command`.
    pub(crate) fn tend_angels_of_death(&mut self) {
        let mut events = self.end_angels();
        events.extend(self.tend_angel_victims());
        let ids: Vec<UnitId> = self
            .units
            .iter()
            .filter(|u| u.kind == UnitKind::AngelOfDeath && u.is_alive())
            .map(|u| u.id)
            .collect();
        for id in ids {
            events.extend(self.tend_one_angel(id));
        }
        self.apply_events(events);
    }

    /// Ends the angels: one at `CRITICAL_LIFE` or less at once, in a simple blast; one whose `AOD_DURATION` has run out
    /// or that has made its `AOD_KILL_COUNT` kills leaves (`Phase::Retire`), but never while closing in or carrying:
    /// it finishes that first. Removed outright, no corpse, no spirit.
    fn end_angels(&mut self) -> Vec<WorldEvent> {
        let kill_count = self.balance.angels.kill_count;
        let (mut ended, mut blasts) = (Vec::new(), Vec::new());
        for u in self
            .units
            .iter_mut()
            .filter(|u| u.kind == UnitKind::AngelOfDeath)
        {
            let critical = !u.is_alive() || u.health.current() <= CRITICAL_LIFE;
            let hunting = u.action == Action::Hunting;
            let (id, at, owner) = (u.id, (u.x, u.z), u.owner);
            let Some(a) = u.angel.as_mut() else { continue };
            a.left.tick();
            let over = a.left.left() == Ticks::ZERO || a.kills >= kill_count;
            if critical {
                blasts.push(WorldEvent::SpawnEffect(crate::blast::effect(owner, at)));
                ended.push(id);
            } else if a.phase == (Phase::Retire { left: 0 }) {
                ended.push(id);
            } else if over && hunting && a.phase == Phase::Hunt {
                a.phase = Phase::Retire { left: RETIRE_TURNS };
            }
        }
        for id in ended {
            self.destroy_ghost(id);
        }
        blasts
    }

    /// Those an angel seized: one whose captor is gone falls from where it was held; one back on the ground and alive (its
    /// captor gone before it took its life, or bloodlusted) burns.
    fn tend_angel_victims(&mut self) -> Vec<WorldEvent> {
        let carrying = |by: UnitId, victim: UnitId| {
            self.unit(by).is_some_and(
                |a| matches!(a.action, Action::Carrying { victim: v, .. } if v == victim),
            )
        };
        let orphans: Vec<usize> =
            (0..self.units.len()).filter(|&k| matches!(self.units[k].action, Action::Grabbed { by } if !carrying(by, self.units[k].id))).collect();
        for k in orphans {
            let height = self.terrain.height_at(
                self.units[k].x as u32,
                self.units[k].z as u32,
                WORLD_UNITS_PER_CELL,
            ) + CRUISE_HEIGHT;
            self.units[k].action = Action::Tumbling;
            self.units[k].motion =
                crate::motion::Motion::flying(crate::motion::Velocity::ZERO, height);
        }
        let mut events = Vec::new();
        for u in self
            .units
            .iter_mut()
            .filter(|u| !u.thrown() && !matches!(u.action, Action::Grabbed { .. }))
        {
            if u.take_seizer().is_some() && u.is_alive() {
                events.push(WorldEvent::Ignite { unit: u.id });
            }
        }
        events
    }

    fn tend_one_angel(&mut self, id: UnitId) -> Vec<WorldEvent> {
        let Some(i) = self.unit_index(id) else {
            return Vec::new();
        };
        if let Some(a) = self.units[i].angel.as_mut() {
            a.roar = a.roar.saturating_sub(1);
        }
        if self.units[i].angel.is_some_and(|a| a.phase != Phase::Hunt) {
            self.angel_prologue(i);
            return Vec::new();
        }
        let (owner, pos) = (self.units[i].owner, (self.units[i].x, self.units[i].z));
        let ground = self
            .terrain
            .height_at(pos.0 as u32, pos.1 as u32, WORLD_UNITS_PER_CELL);
        let Some(mut angel) = self.units[i].angel else {
            return Vec::new();
        };
        // A carry goes on: its victim is let go on its own turn [ours].
        if angel.spin > 0 && !matches!(self.units[i].action, Action::Carrying { .. }) {
            angel.spin -= 1;
            angel.flight.speed = 0;
            angel.flight.heading = angel.flight.heading.turned(SPIN_STEP);
            self.units[i].action = Action::Hunting;
            self.units[i].angel = Some(angel);
            return Vec::new();
        }
        let mut flight = angel.flight;
        match self.units[i].action {
            Action::Closing { target, .. } => {
                if let Some(t) = self.unit(target) {
                    let (aim, _) = self.grab_point(t);
                    let below = t.motion.height.unwrap_or_else(|| {
                        self.terrain
                            .height_at(aim.0 as u32, aim.1 as u32, WORLD_UNITS_PER_CELL)
                            + self.standing_offset(t)
                    });
                    let dist = crate::unit::isqrt(torus_dist2(pos, aim) as _) as i32;
                    flight.height = dive_step(flight.height, below, dist, flight.speed);
                }
            }
            Action::Carrying { .. } => {
                flight.height = ease(flight.height, angel.carry_top, CARRY_CLIMB_RATE)
            }
            _ => {
                if angel.cruise_again.tick() || angel.cruise_again.left() == Ticks::ZERO {
                    let (least, more) = CRUISE_AGAIN;
                    angel.cruise = CRUISE_HEIGHT + (self.rng.next_u32() % CRUISE_ROLL) as i32;
                    angel.cruise_again =
                        Countdown::new(Ticks::new(least + self.rng.next_u32() % more));
                }
                flight.height = ease(flight.height, ground + angel.cruise, CLIMB_RATE)
            }
        }

        let mut events = Vec::new();
        let (mut grabbed, mut fought) = (false, false);
        let mut turned = 0;

        match self.units[i].action {
            Action::Hunting => {
                if let Some(target) = self.angel_target(id, owner) {
                    let rival = self
                        .unit(target)
                        .is_some_and(|t| t.kind == UnitKind::AngelOfDeath);
                    self.units[i].action = Action::Closing {
                        target,
                        wait: Countdown::new(if rival { Ticks::ZERO } else { ENGAGE_WAIT }),
                    };
                }
            }
            Action::Closing { target, mut wait } => {
                if wait.left() == Ticks::ZERO {
                    let done = self.tend_closing(i, id, owner, &mut flight, target);
                    fought = done
                        .iter()
                        .any(|e| matches!(e, WorldEvent::Damage { unit, .. } if *unit == target));
                    events.extend(done);
                    grabbed = matches!(self.units[i].action, Action::Carrying { .. });
                    // Its victim gone before it got there: a failed engagement.
                    if self.units[i].action == Action::Hunting && !fought {
                        angel.roar = ROAR_TURNS;
                    }
                } else {
                    if wait.tick() {
                        self.angel_panic(pos, target, owner);
                    }
                    if self.rng.next_u32().is_multiple_of(ROAR_ODDS) {
                        angel.roar = ROAR_TURNS;
                    }
                    self.units[i].action = Action::Closing { target, wait };
                }
            }
            Action::Carrying { victim, mut left } => {
                let done = left.tick();
                let remaining = left.left().get();
                let held = self
                    .unit(victim)
                    .is_some_and(|v| v.action == Action::Grabbed { by: id });
                if remaining > TURN_ABOUT_AT && !angel.carry_blocked {
                    let next = flight.heading.turned(carry_turn(victim));
                    if self.way_clear(pos, next) {
                        flight.heading = next;
                        turned = carry_turn(victim);
                    }
                }
                let mut wanted = if angel.carry_blocked {
                    0
                } else {
                    angel.carry_speed
                };
                if remaining == TURN_ABOUT_AT {
                    let (kx, kz) = angle::rotate((KICK_BACK, 0), flight.heading.steps());
                    let u = &mut self.units[i];
                    (u.x, u.z) = (u.x.wrapping_sub(kx as u16), u.z.wrapping_sub(kz as u16));
                    angel.about = flight.heading.turned(crate::angle::TURN as i32 / 2);
                    angel.carry_blocked = false;
                    angel.roar = ROAR_TURNS;
                    flight.speed = 0;
                    wanted = 0;
                }
                if remaining <= TURN_ABOUT_AT {
                    flight.heading =
                        steer(flight.heading, angel.about, TURN_RATE * CLOSING_TURN_FACTOR);
                }
                flight.speed = accelerate(flight.speed, wanted);
                self.fly_on(i, &flight);
                if held && let Some(vi) = self.unit_index(victim) {
                    (self.units[vi].x, self.units[vi].z) = (self.units[i].x, self.units[i].z);
                    if remaining == RELEASE_AT {
                        let v = &self.units[vi];
                        // A ghost is not counted and goes; a bloodlusted one keeps half its life.
                        if !v.statuses.ghost {
                            angel.kills = angel.kills.saturating_add(1);
                        }
                        let bloodlust = v.statuses.bloodlust.is_on() && !v.statuses.ghost;
                        let amount = if bloodlust {
                            v.health.current() / 2
                        } else {
                            u16::MAX
                        };
                        self.throw_victim(vi, flight.heading, flight.height);
                        events.push(WorldEvent::Damage {
                            unit: victim,
                            amount,
                            kind: DamageKind::AngelOfDeath,
                            from: Some(owner),
                            by: None,
                        });
                    }
                }
                self.units[i].action = if done {
                    Action::Hunting
                } else {
                    Action::Carrying { victim, left }
                };
            }
            _ => {}
        }
        let swooping = matches!(
            self.units[i].action,
            Action::Closing { .. } | Action::Carrying { .. }
        );
        let floor = MIN_CLEARANCE
            + if swooping {
                ground
            } else {
                self.top_under(pos, ground)
            };
        if flight.height < floor {
            flight.height = (flight.height + FLOOR_RISE).min(floor).max(ground);
        }
        tilt(&mut flight, self.units[i].action, 0, turned);
        if grabbed {
            angel.carry_top = flight.height + CARRY_CLIMB;
            angel.carry_speed = flight.speed / 2;
            angel.carry_blocked =
                !self.way_clear((self.units[i].x, self.units[i].z), flight.heading);
        }
        if fought {
            angel.kills = angel.kills.saturating_add(1);
        }
        angel.flight = flight;
        self.units[i].angel = Some(angel);
        events
    }

    /// One turn of angel `i` neither hunting nor fighting (`Phase`): it appears, leaves, or in its prologue rises, cruises, launches its squadron or waits as a wingman,
    /// in place [guess: whether it moves sideways meanwhile is not traced].
    fn angel_prologue(&mut self, i: usize) {
        let Some(mut a) = self.units[i].angel else {
            return;
        };
        let speed = std::mem::take(&mut a.flight.speed);
        let ground = self.terrain.height_at(
            self.units[i].x as u32,
            self.units[i].z as u32,
            WORLD_UNITS_PER_CELL,
        );
        match a.phase {
            Phase::Hunt | Phase::Statue | Phase::Escort => {}
            Phase::Appear { left } => {
                a.flight.height = ease(a.flight.height, ground + CRUISE_HEIGHT, APPEAR_CLIMB);
                a.phase = match self.viewpoint {
                    _ if left > 1 => Phase::Appear { left: left - 1 },
                    Some(view) => {
                        a.flight.speed = SHOW_START_SPEED;
                        Phase::Show {
                            left: SHOW_TURNS,
                            view,
                        }
                    }
                    None => Phase::Hunt,
                };
            }
            Phase::Show { left, view } => {
                a.flight.speed = accelerate(speed, SPEED);
                let stage = view.stage();
                let height = SHOW_HEIGHT.max(ground + CRUISE_HEIGHT);
                let off = |at: (u16, u16)| {
                    torus_delta(at.0, stage.0)
                        .abs()
                        .max(torus_delta(at.1, stage.1).abs())
                };
                let at = (self.units[i].x, self.units[i].z);
                let want = heading_to(at, stage);
                self.glide(i, &mut a.flight, want, height);
                let off = off((self.units[i].x, self.units[i].z));
                let moved = self.viewpoint.is_none_or(|v| v.moved_from(&view));
                a.phase = if off < SHOW_REACH {
                    Phase::Face { turn: 0, view }
                } else if left <= 1 || off > SHOW_FAR || moved {
                    self.leave(i, &mut a.flight)
                } else {
                    Phase::Show {
                        left: left - 1,
                        view,
                    }
                };
            }
            Phase::Face { turn, view } => {
                a.flight.speed = accelerate(speed, FACE_SPEED);
                let pitch = a.flight.pitch;
                let height = SHOW_HEIGHT.max(ground + CRUISE_HEIGHT);
                self.glide(i, &mut a.flight, view.back(), height);
                a.flight.pitch = step_angle(pitch, FACE_PITCH, FACE_PITCH_RATE);
                if FACE_ROAR.contains(&turn) {
                    a.roar = 1;
                }
                let settled = (height - a.flight.height).abs() < FACE_SETTLED;
                a.phase = if turn + 1 >= FACE_TURNS && settled {
                    self.leave(i, &mut a.flight)
                } else {
                    Phase::Face {
                        turn: turn + 1,
                        view,
                    }
                };
            }
            Phase::Leave { left, heading } => {
                a.flight.speed = accelerate(speed, SPEED);
                self.glide(i, &mut a.flight, heading, ground + LEAVE_HEIGHT);
                a.phase = if left <= 1 {
                    Phase::Hunt
                } else {
                    Phase::Leave {
                        left: left - 1,
                        heading,
                    }
                };
            }
            Phase::Retire { left } => {
                a.flight.speed = accelerate(speed, SPEED);
                a.flight.height = ease(a.flight.height, ground + RETIRE_HEIGHT, RETIRE_CLIMB);
                self.fly_on(i, &a.flight);
                a.phase = Phase::Retire {
                    left: left.saturating_sub(1),
                };
            }
            Phase::Rising { speed } => {
                let step = crate::statue_angel::rise_step(speed);
                a.flight.height += step;
                a.phase = Phase::Rising { speed: step };
            }
            Phase::Cruise { left } => {
                a.phase = if left <= 1 {
                    Phase::Launch {
                        turn: 0,
                        wingmen: [None; 4],
                    }
                } else {
                    Phase::Cruise { left: left - 1 }
                };
            }
            Phase::Launch { turn, mut wingmen } => {
                let step = launch_step(turn);
                let leader = self.units[i].id;
                let by_slot = |slot: u8, w: &[Option<UnitId>; 4]| {
                    if slot == 1 {
                        Some(leader)
                    } else {
                        w[slot as usize - 2]
                    }
                };
                for (parent, slot) in step.spawn.into_iter().flatten() {
                    if let Some(p) = by_slot(parent, &wingmen) {
                        wingmen[slot as usize - 2] = self.spawn_wingman(p, a);
                    }
                }
                for slot in step.slide.into_iter().flatten() {
                    if let Some(w) = by_slot(slot, &wingmen).and_then(|w| self.unit_index(w)) {
                        let (dx, dz) = angle::rotate(
                            (SLIDE, 0),
                            slide_heading(a.flight.heading, slot).steps(),
                        );
                        let u = &mut self.units[w];
                        u.x = u.x.wrapping_add(dx as u16);
                        u.z = u.z.wrapping_add(dz as u16);
                    }
                }
                if step.release {
                    for (k, w) in wingmen.iter().enumerate() {
                        let slot = k as u32 + 2;
                        if let Some(wa) = w
                            .and_then(|w| self.unit_mut(w))
                            .and_then(|u| u.angel.as_mut())
                        {
                            wa.phase = Phase::Release {
                                left: slot * RELEASE_WAIT,
                            };
                        }
                    }
                }
                a.phase = if step.done {
                    a.flight.heading = a.flight.heading.turned(512);
                    Phase::Hunt
                } else {
                    Phase::Launch {
                        turn: turn + 1,
                        wingmen,
                    }
                };
            }
            Phase::Release { left } => {
                a.phase = if left <= 1 {
                    a.flight.heading = Angle::new(self.rng.next_u32() % angle::TURN);
                    Phase::Hunt
                } else {
                    Phase::Release { left: left - 1 }
                };
            }
        }
        self.units[i].angel = Some(a);
    }

    /// Angel `i` turns away: about, and to one side or the other by its id.
    fn leave(&self, i: usize, flight: &mut Flight) -> Phase {
        let aside = if self.units[i].id.raw().is_multiple_of(2) {
            LEAVE_ASIDE
        } else {
            -LEAVE_ASIDE
        };
        flight.speed = LEAVE_START_SPEED;
        Phase::Leave {
            left: LEAVE_TURNS,
            heading: flight.heading.turned(angle::TURN as i32 / 2 + aside),
        }
    }

    /// One turn of angel `i` flying at its speed towards heading `want` and `height`, tilted as it does.
    fn glide(&mut self, i: usize, flight: &mut Flight, want: Angle, height: i32) {
        let error =
            Angle::new(want.steps().wrapping_sub(flight.heading.steps()) % angle::TURN).signed();
        flight.heading = steer(flight.heading, want, TURN_RATE);
        flight.height = ease(flight.height, height, SHOW_CLIMB);
        self.fly_on(i, flight);
        tilt(flight, Action::Hunting, error, 0);
    }

    /// A wingman off angel `parent` (its whole state copied: the time it has left and its kills), escorting.
    fn spawn_wingman(&mut self, parent: UnitId, leader: Angel) -> Option<UnitId> {
        let p = self.unit(parent)?;
        let (owner, at, health) = (p.owner, (p.x, p.z), p.health);
        let mut angel = p.angel.unwrap_or(leader);
        angel.phase = Phase::Escort;
        let u = self.spawn(owner, UnitKind::AngelOfDeath, at);
        u.action = Action::Hunting;
        u.health = health;
        u.angel = Some(angel);
        Some(u.id)
    }

    /// The top of whatever stands at `pos` over `ground`: the tallest building covering it or tree on its cell, else the
    /// ground itself.
    fn top_under(&self, pos: (u16, u16), ground: i32) -> i32 {
        let building = self.buildings.iter().any(|b| b.covers(pos, 0));
        let cell = crate::tree::cell_at(pos);
        let tree = self
            .trees
            .iter()
            .any(|t| t.is_visible() && t.cell() == cell);
        ground
            + if building {
                BUILDING_TOP
            } else if tree {
                TREE_TOP
            } else {
                0
            }
    }

    /// How high `t` stands over the ground on the building it is in: a drum tower's platform, a boat or airship
    /// hut's own height, 0 anywhere else (the original's `+0x1C`, rev/angel-of-death.md "Dive to grab").
    fn standing_offset(&self, t: &Unit) -> i32 {
        use crate::building::BuildingKind;
        match t
            .inside
            .and_then(|inside| self.building(inside.building))
            .map(|b| b.kind)
        {
            Some(BuildingKind::DrumTower) => TOWER_PLATFORM,
            Some(BuildingKind::BoatHut) => BOAT_HUT_STANDING,
            Some(BuildingKind::AirshipHut) => AIRSHIP_HUT_STANDING,
            _ => 0,
        }
    }

    /// Whether the `LOOK_AHEAD_CELLS` cells ahead of `from` along `heading` hold no building and no vehicle (the
    /// original also checks a per-cell map bitmap whose meaning is not traced).
    fn way_clear(&self, from: (u16, u16), heading: Angle) -> bool {
        (1..=LOOK_AHEAD_CELLS).all(|k| {
            let (dx, dz) = angle::rotate((k * WORLD_UNITS_PER_CELL as i32, 0), heading.steps());
            let p = (
                from.0.wrapping_add(dx as u16),
                from.1.wrapping_add(dz as u16),
            );
            let cell = (
                (p.0 as u32 / WORLD_UNITS_PER_CELL) as i32,
                (p.1 as u32 / WORLD_UNITS_PER_CELL) as i32,
            );
            !self.buildings.iter().any(|b| b.covers(p, 0))
                && !self.vehicles.iter().any(|(_, v)| v.cell() == cell)
        })
    }

    /// Lets go of victim `vi` held under an angel at `height`: it tumbles off along the angel's `heading`, `HOLD_DROP`
    /// under it but never under the ground, a lethal hit held off until it lands (`Unit::take_damage`'s own hold-off
    /// while thrown).
    fn throw_victim(&mut self, vi: usize, heading: Angle, height: i32) {
        let v = &self.units[vi];
        let ground = self
            .terrain
            .height_at(v.x as u32, v.z as u32, WORLD_UNITS_PER_CELL);
        let v = &mut self.units[vi];
        v.action = Action::Tumbling;
        v.motion = crate::motion::Motion::flying(
            throw_velocity(v.motion.velocity, heading),
            (height - HOLD_DROP).max(ground),
        );
    }

    /// How fast it closes in on `t`: `CLOSING_SPEED_FAST` for a rival, someone at a tower's post and someone still on a
    /// building's door cell.
    fn closing_speed(&self, t: &Unit, housed: Option<crate::building::BuildingId>) -> i32 {
        let on_a_door = || {
            t.action == Action::Idle
                && self.buildings.iter().any(|b| {
                    let door = b.door();
                    (crate::unit::cell_of(door.0), crate::unit::cell_of(door.1)) == t.cell()
                })
        };
        let in_a_tower = housed
            .and_then(|b| self.building(b))
            .is_some_and(|b| b.kind == crate::building::BuildingKind::DrumTower);
        if t.kind == UnitKind::AngelOfDeath || in_a_tower || on_a_door() {
            CLOSING_SPEED_FAST
        } else {
            CLOSING_SPEED
        }
    }

    /// Flies towards `target` (its `grab_point`); grabs it (a plain enemy) or starts a fight (a rival angel) once
    /// in range; gives up if it is no longer eligible.
    fn tend_closing(
        &mut self,
        i: usize,
        id: UnitId,
        owner: Owner,
        flight: &mut Flight,
        target: UnitId,
    ) -> Vec<WorldEvent> {
        let Some(t) = self
            .unit(target)
            .filter(|t| angel_target_eligible(owner, t))
        else {
            self.units[i].action = Action::Hunting;
            return Vec::new();
        };
        let (aim, housed) = self.grab_point(t);
        let rival_angel = t.kind == UnitKind::AngelOfDeath;
        let pos = (self.units[i].x, self.units[i].z);
        let speed = self.closing_speed(t, housed);
        let near = if rival_angel {
            torus_delta(pos.0, aim.0).abs() < FIGHT_RANGE
                && torus_delta(pos.1, aim.1).abs() < FIGHT_RANGE
        } else {
            within_reach(pos, aim)
        };
        if !near {
            self.fly_towards(i, flight, aim, speed, rival_angel);
            return Vec::new();
        }
        if rival_angel {
            self.units[i].action = Action::Hunting;
            return self.angel_fight(i, target, flight.heading);
        }
        self.units[i].action = Action::Carrying {
            victim: target,
            left: Countdown::new(CARRY_TICKS),
        };
        flight.speed = flight.speed * 30 / 32;
        self.grab(id, target, aim, housed)
    }

    /// Where an angel grabs `t`, and the building it is pulled out of, if any: a unit in a drum tower where it
    /// stands at its post, one in any other building at the building's centre — never by the door (user-described,
    /// `[ours]`: the trace found no building path) — anyone else where it is.
    fn grab_point(&self, t: &Unit) -> ((u16, u16), Option<crate::building::BuildingId>) {
        match t.inside.and_then(|inside| self.building(inside.building)) {
            Some(b) if b.kind == crate::building::BuildingKind::DrumTower => {
                ((t.x, t.z), Some(b.id))
            }
            Some(b) => (b.centre(), Some(b.id)),
            None => ((t.x, t.z), None),
        }
    }

    /// Vehicle `id` moved `(dx, dz)` (world units), unless that puts it on ground it cannot be on: the original's
    /// push is slope-scaled, ours is not `[ours]`.
    fn push_vehicle(&mut self, id: crate::vehicle::VehicleId, (dx, dz): (i32, i32)) {
        let Some(v) = self.vehicles.get(id) else {
            return;
        };
        let to = (v.x.wrapping_add(dx as u16), v.z.wrapping_add(dz as u16));
        let cell = (crate::unit::cell_of(to.0), crate::unit::cell_of(to.1));
        let ground = crate::path::Walled {
            terrain: &self.terrain,
            walls: &self.walls,
            blockers: &self.blockers,
            inside: None,
            failed: None,
            regions: None,
        };
        if crate::path::Ground::passable(&ground, v.kind.mobility(), cell) {
            let v = self.vehicles.get_mut(id).unwrap();
            (v.x, v.z) = to;
        }
    }

    /// Angel `by` takes `victim` at `at`: out of its building there (which takes a step of wear) or out of
    /// its vehicle, which it jolts `GRAB_VEHICLE_PUSH` along its own heading, held from now on (rev/angel-of-death.md:
    /// state 40's ENTER case evicts a housed victim; "Vehicle passengers").
    fn grab(
        &mut self,
        by: UnitId,
        victim: UnitId,
        at: (u16, u16),
        housed: Option<crate::building::BuildingId>,
    ) -> Vec<WorldEvent> {
        if let Some(vehicle) = self.unit(victim).and_then(|v| v.aboard) {
            self.evict(vehicle, &[victim]);
            let heading = self
                .unit(by)
                .and_then(|u| u.angel)
                .map_or(Angle::ZERO, |a| a.flight.heading);
            self.push_vehicle(
                vehicle,
                angle::rotate((GRAB_VEHICLE_PUSH, 0), heading.steps()),
            );
        }
        let Some(v) = self.unit_mut(victim) else {
            return Vec::new();
        };
        v.inside = None;
        (v.x, v.z) = at;
        v.action = Action::Grabbed { by };
        v.seized_by(by);
        let from = self.unit(by).map(|u| u.owner);
        // One step of wear: a chunk of the building's wood.
        housed
            .and_then(|b| self.building(b))
            .and_then(|b| Some((b.id, crate::wreck::wear_limit(b.kind)?)))
            .map(|(building, amount)| WorldEvent::Wear {
                building,
                amount,
                from,
            })
            .into_iter()
            .collect()
    }

    /// One tick of flight of angel `i` closing in on `to`, wanting `speed`: turning and speeding up as fast as it can;
    /// `[ours]`: after a `rival`, whose reach is shorter than its own turn is wide, slowing right down while it is over a
    /// quarter turn off course.
    fn fly_towards(
        &mut self,
        i: usize,
        flight: &mut Flight,
        to: (u16, u16),
        speed: i32,
        rival: bool,
    ) {
        let pos = (self.units[i].x, self.units[i].z);
        let want = angle::atan2(torus_delta(pos.1, to.1), torus_delta(pos.0, to.0));
        flight.heading = steer(flight.heading, want, TURN_RATE * CLOSING_TURN_FACTOR);
        let off =
            Angle::new(want.steps().wrapping_sub(flight.heading.steps()) % crate::angle::TURN)
                .signed()
                .abs();
        let speed = if rival && off > crate::angle::TURN as i32 / 4 {
            speed / 4
        } else {
            speed
        };
        flight.speed = accelerate(flight.speed, speed);
        self.fly_on(i, flight);
    }

    /// Angel `i` moves one tick along its own heading at its own speed.
    fn fly_on(&mut self, i: usize, flight: &Flight) {
        let (mx, mz) = angle::rotate((flight.speed, 0), flight.heading.steps());
        let u = &mut self.units[i];
        (u.x, u.z) = (u.x.wrapping_add(mx as u16), u.z.wrapping_add(mz as u16));
    }

    /// The rival angel nearest `id` if any, else the nearest other eligible enemy anywhere on the map
    /// (rev/angel-of-death.md: "hunts a rival angel first").
    fn angel_target(&self, id: UnitId, owner: Owner) -> Option<UnitId> {
        let pos = self.unit(id).map(|u| (u.x, u.z))?;
        let nearest = |rival_only: bool| {
            self.units
                .iter()
                .filter(|u| {
                    u.id != id
                        && angel_target_eligible(owner, u)
                        && (u.kind == UnitKind::AngelOfDeath) == rival_only
                })
                .min_by_key(|u| torus_dist2(pos, (u.x, u.z)))
                .map(|u| u.id)
        };
        nearest(true).or_else(|| nearest(false))
    }

    /// The angel at `pos` sets off for `target`: every enemy person in the open on the 3 x 3 cells round it, no shaman nor
    /// angel, runs off away from the angel, `PANIC_SPREAD` to either side at most. Those aboard keep their seats, but
    /// a frightened driver sets the vehicle off (`driver_panics`).
    fn angel_panic(&mut self, pos: (u16, u16), target: UnitId, owner: Owner) {
        let Some(at) = self.unit(target).map(Unit::cell) else {
            return;
        };
        let size = self.terrain.size() as i32;
        let near = |a: i32, b: i32| {
            let d = (a - b).rem_euclid(size);
            d.min(size - d) <= 1
        };
        let scared: Vec<usize> = (0..self.units.len())
            .filter(|&k| {
                let (u, cell) = (&self.units[k], self.units[k].cell());
                u.is_alive()
                    && (u.in_the_open() || self.drives(u).is_some())
                    && !matches!(u.kind, UnitKind::Shaman | UnitKind::AngelOfDeath)
                    && u.owner != owner
                    && !self.tribes.allied(owner, u.owner)
                    && near(cell.0, at.0)
                    && near(cell.1, at.1)
            })
            .collect();
        for k in scared {
            if let Some(vehicle) = self.units[k].aboard {
                self.driver_panics(vehicle);
                continue;
            }
            let u = &self.units[k];
            let away = angle::atan2(torus_delta(pos.1, u.z), torus_delta(pos.0, u.x));
            let aside = (self.rng.next_u32() % (2 * PANIC_SPREAD as u32 + 1)) as i32 - PANIC_SPREAD;
            let (dx, dz) = angle::rotate((crate::unit::PANIC_REACH, 0), away.turned(aside).steps());
            self.units[k].panic((dx as i16, dz as i16));
        }
    }

    /// Angel `i`, heading `heading`, hits its rival `rival`, once: each loses the other's whole life, so the weaker (both
    /// when equal) is done for (`end_angels`); the rival is pushed `FIGHT_KNOCKBACK` along `heading`.
    fn angel_fight(&mut self, i: usize, rival: UnitId, heading: Angle) -> Vec<WorldEvent> {
        let Some(ri) = self.unit_index(rival) else {
            return Vec::new();
        };
        let (kx, kz) = angle::rotate((FIGHT_KNOCKBACK, 0), heading.steps());
        let r = &mut self.units[ri];
        (r.x, r.z) = (r.x.wrapping_add(kx as u16), r.z.wrapping_add(kz as u16));
        if let Some(a) = r.angel.as_mut() {
            a.flight.height += FIGHT_UP;
        }
        let hit = |hurt: usize, by: usize| WorldEvent::Damage {
            unit: self.units[hurt].id,
            amount: self.units[by].health.current(),
            kind: DamageKind::AngelOfDeath,
            from: Some(self.units[by].owner),
            by: None,
        };
        vec![hit(i, ri), hit(ri, i)]
    }
}

/// Whether `t` is a valid Angel of Death target (rival or victim) for `owner`: alive, not its own tribe nor an
/// ally, and — unless it is itself a rival angel — neither already grabbed by someone else, nor flying through the
/// air (a victim just thrown, someone a blast flung), nor being preached to (state 23, skipped by the trace's scan).
fn angel_target_eligible(owner: Owner, t: &Unit) -> bool {
    t.is_alive()
        && t.owner != owner
        && !t.fools(owner)
        && (t.kind == UnitKind::AngelOfDeath
            || !(t.thrown()
                || matches!(t.action, Action::Grabbed { .. } | Action::Listening { .. })))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::command::Command;
    use crate::spell::Spell;
    use crate::spell_book::{Availability, SpellKind};
    use crate::terrain::Heightmap;
    use crate::tribes::TribeId;
    use crate::unit::Action;

    fn bare() -> GameMap {
        let mut terrain = Heightmap::new(128);
        for z in 0..128 {
            for x in 0..128 {
                terrain.set(x, z, 500);
            }
        }
        GameMap::bare("angel-of-death-test", terrain, Vec::new())
    }

    const AT: (u16, u16) = (
        64 * WORLD_UNITS_PER_CELL as u16 + 256,
        64 * WORLD_UNITS_PER_CELL as u16 + 256,
    );

    /// An angel as `WorldEvent::SpawnAngelOfDeath`'s own handler (map.rs) makes one: hunting, already flying.
    fn spawn_angel(map: &mut GameMap, owner: TribeId, at: (u16, u16)) -> UnitId {
        let u = map.spawn(owner, UnitKind::AngelOfDeath, at);
        let id = u.id;
        u.action = Action::Hunting;
        u.angel = Some(Angel {
            flight: Flight {
                height: 2000,
                ..Flight::default()
            },
            ..Angel::new(0, crate::balance::Balance::ours().angels.duration)
        });
        id
    }

    #[test]
    fn give_up_and_sulk_cripples_its_own_angels_only() {
        let mut map = bare().seeded(1);
        let mine = spawn_angel(&mut map, TribeId::Blue, AT);
        let theirs = spawn_angel(&mut map, TribeId::Red, (AT.0.wrapping_add(20), AT.1));
        let full = map.unit(mine).unwrap().health.max();
        map.ai_cripple_angels_of_death(TribeId::Blue);
        let crippled = map.unit(mine).unwrap().health.current();
        assert!((32..=95).contains(&crippled), "{crippled} out of range");
        assert_eq!(
            map.unit(theirs).unwrap().health.current(),
            full,
            "a different tribe's own angel is untouched"
        );
    }

    #[test]
    fn the_fall_ripples_the_ground_then_the_angel_rises_and_hunts() {
        let mut map = bare();
        map.add_effect(cast(TribeId::Blue, AT));
        map.run(FALL_TICKS);
        let has = |map: &GameMap, f: fn(&EffectKind) -> bool| {
            map.effects.entries().any(|(_, e)| f(&e.kind))
        };
        assert!(
            has(&map, |k| matches!(k, EffectKind::AngelOfDeathShockwave(_))),
            "the meteor crossed the ground: the ripple"
        );
        assert!(
            !map.units.iter().any(|u| u.kind == UnitKind::AngelOfDeath),
            "not yet: the meteor is still there"
        );
        map.tick();
        let angel = map
            .units
            .iter()
            .find(|u| u.kind == UnitKind::AngelOfDeath)
            .expect("the angel appears");
        assert_eq!(
            (angel.owner, angel.action),
            (Owner::Tribe(TribeId::Blue), Action::Hunting)
        );
        assert!(angel.angel.is_some(), "already flying, not on the ground");
        assert!(
            !has(&map, |k| matches!(k, EffectKind::SimpleBlast(_))),
            "no blast of its own"
        );
        let (id, low) = (angel.id, angel.angel.unwrap().flight.height);
        assert!(matches!(angel_state(&map, id).phase, Phase::Appear { .. }));
        map.run(Ticks::new(APPEAR_TURNS));
        let a = angel_state(&map, id);
        assert_eq!(a.phase, Phase::Hunt);
        assert!(a.flight.height > low + 200, "risen: {}", a.flight.height);
    }

    #[test]
    fn it_shows_itself_to_the_player_before_it_hunts() {
        let mut map = bare();
        let view = Viewpoint {
            at: (AT.0.wrapping_add(6 * 512), AT.1),
            look: Angle::ZERO,
        };
        map.viewpoint = Some(view);
        map.add_effect(cast(TribeId::Blue, AT));
        map.run(FALL_TICKS + Ticks::new(1 + APPEAR_TURNS));
        let id = map
            .units
            .iter()
            .find(|u| u.kind == UnitKind::AngelOfDeath)
            .unwrap()
            .id;
        assert!(matches!(angel_state(&map, id).phase, Phase::Show { .. }));
        let mut turns = 0;
        while matches!(angel_state(&map, id).phase, Phase::Show { .. }) {
            map.tick();
            turns += 1;
            assert!(turns < SHOW_TURNS);
        }
        assert!(matches!(angel_state(&map, id).phase, Phase::Face { .. }));
        let mut roared = 0;
        while matches!(angel_state(&map, id).phase, Phase::Face { .. }) {
            map.tick();
            roared += u32::from(angel_state(&map, id).roar > 0);
        }
        assert_eq!(roared, 9, "turns 14 to 22");
        let a = angel_state(&map, id);
        assert_eq!(a.flight.pitch, FACE_PITCH);
        let off = a.flight.heading.steps() as i32 - 1024;
        assert!(off.abs() < 64, "faces the camera: {off}");
        assert!(matches!(a.phase, Phase::Leave { .. }));
        map.run(Ticks::new(LEAVE_TURNS));
        assert_eq!(angel_state(&map, id).phase, Phase::Hunt);
    }

    #[test]
    fn it_does_not_go_and_show_itself_far_off_or_to_a_camera_that_moves() {
        let start = |dx: u16| {
            let mut map = bare();
            map.viewpoint = Some(Viewpoint {
                at: (AT.0.wrapping_add(dx), AT.1),
                look: Angle::ZERO,
            });
            map.add_effect(cast(TribeId::Blue, AT));
            map.run(FALL_TICKS + Ticks::new(1 + APPEAR_TURNS));
            map
        };
        let phase = |map: &GameMap| {
            let angel = |u: &&Unit| u.kind == UnitKind::AngelOfDeath;
            map.units.iter().find(angel).unwrap().angel.unwrap().phase
        };
        let mut far = start(40 * 512);
        far.tick();
        assert!(matches!(phase(&far), Phase::Leave { .. }));
        let mut near = start(0);
        near.tick();
        assert!(matches!(phase(&near), Phase::Show { .. }));
        near.apply(&crate::command::Command::Look {
            player: TribeId::Blue,
            view: Viewpoint {
                at: AT,
                look: Angle::new(512),
            },
        });
        near.tick();
        assert!(matches!(phase(&near), Phase::Leave { .. }));
    }

    #[test]
    fn the_ground_rises_then_settles_back_down_as_the_ripple_travels_out() {
        let mut map = bare();
        let cell = (crate::unit::cell_of(AT.0), crate::unit::cell_of(AT.1));
        let ground = map.terrain.get(cell.0, cell.1);
        map.add_effect(shockwave(TribeId::Blue, AT));
        map.tick();
        assert_eq!(
            map.terrain.get(cell.0, cell.1),
            ground + RIPPLE_AMPLITUDES[0] as u16,
            "the centre rises first"
        );
        map.tick();
        assert_eq!(
            map.terrain.get(cell.0, cell.1),
            ground,
            "back down once the ring has moved past it"
        );
        assert_eq!(
            map.terrain.get(cell.0 + 1, cell.1),
            ground + RIPPLE_AMPLITUDES[1] as u16,
            "the ring now one cell out"
        );
        map.run(Ticks::new(RIPPLE_TICKS as u32));
        for d in 0..RIPPLE_TICKS as i32 {
            assert_eq!(
                map.terrain.get(cell.0 + d, cell.1),
                ground,
                "every ring settled back to flat once it's all over: {d}"
            );
        }
    }

    #[test]
    fn casting_it_through_the_spell_book_adds_the_controller_effect() {
        let mut map = GameMap::sandbox_walk();
        map.tribe_state[0]
            .spells
            .set(SpellKind::AngelOfDeath, Availability::Unlimited);
        let at = (map.units[0].x, map.units[0].z);
        map.apply(&Command::Cast {
            player: TribeId::Blue,
            spell: Spell::AngelOfDeath { at },
            on: None,
        });
        map.run_cast();
        assert!(
            map.effects
                .entries()
                .any(|(_, e)| matches!(e.kind, EffectKind::AngelOfDeath(_)))
        );
    }

    #[test]
    fn hunts_the_nearest_enemy_closes_in_and_grabs_it_then_releases_it_dead() {
        let mut map = bare();
        let angel = spawn_angel(&mut map, TribeId::Blue, AT);
        let far = (AT.0.wrapping_add(50 * WORLD_UNITS_PER_CELL as u16), AT.1);
        let victim = map.spawn(TribeId::Red, UnitKind::Brave, far).id;
        let own = map.spawn(TribeId::Blue, UnitKind::Brave, AT).id;
        for _ in 0..2000 {
            map.tick();
            if map.unit(victim).unwrap().action == (Action::Grabbed { by: angel }) {
                break;
            }
        }
        assert_eq!(
            map.unit(victim).unwrap().action,
            Action::Grabbed { by: angel },
            "grabbed"
        );
        assert!(
            matches!(map.unit(angel).unwrap().action, Action::Carrying { victim: v, .. } if v == victim)
        );
        assert!(
            map.unit(own).unwrap().is_alive(),
            "its own tribe is never targeted"
        );
        map.run(Ticks::new(CARRY_TICKS.get() - RELEASE_AT - 1));
        assert_eq!(
            map.unit(victim).unwrap().action,
            Action::Grabbed { by: angel },
            "still held"
        );
        map.tick();
        let v = map.unit(victim).unwrap();
        assert!(
            v.motion.airborne() && v.action == Action::Tumbling,
            "let go at countdown {RELEASE_AT}, thrown"
        );
        map.tick();
        let roar = |map: &GameMap| map.unit(angel).unwrap().angel.unwrap().roar;
        assert_eq!(roar(&map), ROAR_TURNS, "roaring as it turns about");
        map.run(Ticks::new(ROAR_TURNS as u32 - 1));
        assert_eq!(roar(&map), 1);
        map.tick();
        assert_eq!(roar(&map), 0, "4 turns of it");
        assert!(until_dead(&mut map, victim), "dies once down");
        map.run(Ticks::new(RELEASE_AT));
        assert!(
            !matches!(map.unit(angel).unwrap().action, Action::Carrying { .. }),
            "the carry ends, back to hunting"
        );
    }

    #[test]
    fn steering_turns_at_most_its_rate_the_short_way_and_speed_eases() {
        assert_eq!(
            steer(Angle::new(0), Angle::new(50), TURN_RATE),
            Angle::new(50),
            "within its rate: straight there"
        );
        assert_eq!(
            steer(Angle::new(0), Angle::new(1000), TURN_RATE),
            Angle::new(TURN_RATE as u32),
            "at most its rate"
        );
        assert_eq!(
            steer(Angle::new(0), Angle::new(2000), TURN_RATE),
            Angle::new(2000),
            "the short way round"
        );
        assert_eq!(
            steer(Angle::new(0), Angle::new(1100), TURN_RATE),
            Angle::new(2048 - TURN_RATE as u32)
        );
        assert_eq!(
            (ease(0, 150, 15), ease(140, 150, 15), ease(300, 75, 15)),
            (15, 150, 300 - 15)
        );
    }

    #[test]
    fn the_dive_is_timed_to_arrive_with_the_victim_and_eases_in() {
        assert_eq!(
            dive_step(1000, 100, 3000, 150),
            1000 - 900 / 20,
            "900 to lose over 20 ticks"
        );
        assert_eq!(
            dive_step(100, 1000, 3000, 150),
            100 + 900 / 20,
            "climbs the same way"
        );
        assert_eq!(
            dive_step(1000, 100, 150, 150),
            1000 - 900 / 4,
            "within once its own speed: a quarter"
        );
        assert_eq!(
            dive_step(1000, 100, 300, 150),
            1000 - 450 / 2,
            "within twice: halved"
        );
        assert_eq!(dive_step(101, 100, 0, 150), 100, "never overshoots");
        assert_eq!(dive_step(100, 100, 3000, 150), 100);
    }

    #[test]
    fn tilt_moves_a_constant_rate_the_short_way_and_snaps_the_last_part() {
        assert_eq!(step_angle(0, 455, PITCH_RATE), PITCH_RATE);
        assert_eq!(
            step_angle(440, 455, PITCH_RATE),
            455,
            "within its rate: snaps"
        );
        assert_eq!(step_angle(300, 0, LEVEL_RATE), 299);
        assert_eq!(
            step_angle(-980, 1000, BANK_RATE),
            2048 - 980 - BANK_RATE,
            "the short way, across the half turn"
        );
        assert_eq!(
            step_angle(-1000, 1000, BANK_RATE),
            1000,
            "snapping across it"
        );
        assert_eq!(step_angle(5, 5, 45), 5);
    }

    #[test]
    fn nose_up_with_the_speed_deficit_and_lean_only_into_sharp_turns() {
        assert_eq!(pitch_target(SPEED, SPEED), 0);
        assert_eq!(
            pitch_target(SPEED / 3, SPEED),
            PITCH_MAX,
            "a third or less: the full deficit"
        );
        assert_eq!(pitch_target(SPEED - 30, SPEED), 30 * PITCH_MAX / 100);
        assert_eq!(bank_target(BANK_FROM), 0, "90 degrees: still level");
        assert_eq!(bank_target(600), 200);
        assert_eq!(bank_target(-1023), -BANK_MAX, "capped, the other way");
    }

    #[test]
    fn closing_in_it_keeps_its_pitch_levelling_a_step_a_tick_and_banks_only_into_the_carry_turn() {
        let closing = Action::Closing {
            target: UnitId::from_raw(1),
            wait: Countdown::new(Ticks::ZERO),
        };
        let carrying = Action::Carrying {
            victim: UnitId::from_raw(1),
            left: Countdown::new(CARRY_TICKS),
        };
        let mut f = Flight {
            pitch: 300,
            bank: 300,
            ..Flight::default()
        };
        tilt(&mut f, closing, 1000, 0);
        assert_eq!(
            (f.pitch, f.bank),
            (300 - LEVEL_RATE, 300 - BANK_RATE),
            "closing in: back to level, the pitch hardly"
        );
        let mut f = Flight::default();
        tilt(&mut f, Action::Hunting, 1000, 0);
        assert_eq!(
            (f.pitch, f.bank),
            (PITCH_RATE, BANK_RATE),
            "slow and turning hard: nose up, leaning in"
        );
        let mut f = Flight {
            speed: SPEED,
            ..Flight::default()
        };
        tilt(&mut f, Action::Hunting, 1000, 0);
        assert_eq!((f.pitch, f.bank), (0, 0), "at full speed: level");
        let mut f = Flight::default();
        tilt(&mut f, carrying, 0, -CARRY_TURN);
        assert_eq!(f.bank, -BANK_RATE, "into the carry's own turn");
        (0..10).for_each(|_| tilt(&mut f, carrying, 0, -CARRY_TURN));
        assert_eq!(f.bank, -CARRY_BANK);
        tilt(&mut f, carrying, 0, 0);
        assert_eq!(
            f.bank,
            -CARRY_BANK + BANK_RATE,
            "back towards level on a tick it kept its heading"
        );
    }

    #[test]
    fn a_guard_on_a_tower_or_at_a_boat_or_airship_hut_stands_above_the_ground() {
        use crate::building::BuildingKind;
        for (kind, offset) in [
            (BuildingKind::DrumTower, TOWER_PLATFORM),
            (BuildingKind::BoatHut, BOAT_HUT_STANDING),
            (BuildingKind::AirshipHut, AIRSHIP_HUT_STANDING),
            (BuildingKind::Hut { size: 1 }, 0),
        ] {
            let (map, victim, _) = housed_in(kind);
            assert_eq!(
                map.standing_offset(map.unit(victim).unwrap()),
                offset,
                "{kind:?}"
            );
        }
        let mut map = bare();
        let open = map.spawn(TribeId::Red, UnitKind::Brave, AT).id;
        assert_eq!(map.standing_offset(map.unit(open).unwrap()), 0);
    }

    #[test]
    fn the_way_ahead_is_blocked_by_a_building_or_a_vehicle_within_five_cells() {
        use crate::building::{Building, BuildingKind};
        let mut map = bare();
        assert!(map.way_clear(AT, Angle::ZERO));
        let ahead = AT.0.wrapping_add(4 * WORLD_UNITS_PER_CELL as u16);
        let shift = BuildingKind::DrumTower.centre_shift();
        map.buildings.push(Building::new(
            BuildingKind::DrumTower,
            TribeId::Red,
            ahead.wrapping_sub(shift),
            AT.1.wrapping_sub(shift),
            0,
        ));
        assert!(
            !map.way_clear(AT, Angle::ZERO),
            "a building 4 cells along +x"
        );
        assert!(
            map.way_clear(AT, Angle::new(1024)),
            "the other way is clear"
        );
        let far = AT.0.wrapping_add(7 * WORLD_UNITS_PER_CELL as u16);
        map.buildings.clear();
        map.buildings.push(Building::new(
            BuildingKind::DrumTower,
            TribeId::Red,
            far.wrapping_sub(shift),
            AT.1.wrapping_sub(shift),
            0,
        ));
        assert!(map.way_clear(AT, Angle::ZERO), "beyond 5 cells");
    }

    #[test]
    fn blocked_at_the_grab_it_hangs_still_and_level_until_it_turns_about() {
        let mut map = bare();
        let angel = spawn_angel(&mut map, TribeId::Blue, AT);
        let victim = map
            .spawn(
                TribeId::Red,
                UnitKind::Brave,
                (AT.0.wrapping_add(2000), AT.1),
            )
            .id;
        assert!(until_grabbed(&mut map, victim));
        map.unit_mut(angel)
            .unwrap()
            .angel
            .as_mut()
            .unwrap()
            .carry_blocked = true;
        let heading = angel_state(&map, angel).flight.heading;
        map.run(Ticks::new(CARRY_TICKS.get() - RELEASE_AT - 1));
        let f = angel_state(&map, angel).flight;
        assert_eq!((f.heading, f.bank), (heading, 0), "no curve, no lean");
        assert!(f.speed < SPEED / 3, "slowing to a standstill: {}", f.speed);
        map.run(Ticks::new(2));
        let a = angel_state(&map, angel);
        assert_ne!(a.flight.heading, heading, "turning about");
        assert!(
            !a.carry_blocked && a.flight.speed == 0,
            "stopped, to be off again"
        );
        map.tick();
        assert!(angel_state(&map, angel).flight.speed > 0);
    }

    #[test]
    fn cruising_it_clears_building_and_tree_tops_swooping_only_the_ground() {
        use crate::building::{Building, BuildingKind};
        let mut map = bare();
        let angel = spawn_angel(&mut map, TribeId::Blue, AT);
        let ground = map
            .terrain
            .height_at(AT.0 as u32, AT.1 as u32, WORLD_UNITS_PER_CELL);
        let corner = (
            AT.0.wrapping_sub(BuildingKind::DrumTower.centre_shift()),
            AT.1.wrapping_sub(BuildingKind::DrumTower.centre_shift()),
        );
        map.buildings.push(Building::new(
            BuildingKind::DrumTower,
            TribeId::Red,
            corner.0,
            corner.1,
            0,
        ));
        assert_eq!(map.top_under(AT, ground), ground + BUILDING_TOP);
        map.unit_mut(angel)
            .unwrap()
            .angel
            .as_mut()
            .unwrap()
            .flight
            .height = ground;
        map.tick();
        assert!(
            angel_state(&map, angel).flight.height >= ground + FLOOR_RISE,
            "rising over the tower"
        );
        map.run(Ticks::new(10));
        assert!(angel_state(&map, angel).flight.height >= ground + BUILDING_TOP + MIN_CLEARANCE);
        map.buildings.clear();
        map.trees
            .push(crate::tree::Tree::new(crate::tree::cell_at(AT), 0, 3));
        assert_eq!(map.top_under(AT, ground), ground + TREE_TOP);
        map.trees.clear();
        assert_eq!(map.top_under(AT, ground), ground);
    }

    #[test]
    fn it_grabs_within_a_square_reach() {
        let at = (10_000, 10_000);
        assert!(within_reach(at, (10_503, 9_497)));
        assert!(!within_reach(at, (10_504, 10_000)));
        assert!(within_reach((10, 10), (65_530, 65_530)), "across the seam");
    }

    #[test]
    fn it_dives_onto_its_victim_then_climbs_with_it() {
        let mut map = bare();
        let angel = spawn_angel(&mut map, TribeId::Blue, AT);
        map.unit_mut(angel)
            .unwrap()
            .angel
            .as_mut()
            .unwrap()
            .flight
            .height = map
            .terrain
            .height_at(AT.0 as u32, AT.1 as u32, WORLD_UNITS_PER_CELL)
            + CRUISE_HEIGHT;
        let victim = map
            .spawn(
                TribeId::Red,
                UnitKind::Brave,
                (AT.0.wrapping_add(4000), AT.1),
            )
            .id;
        assert!(until_grabbed(&mut map, victim));
        let v = map.unit(victim).unwrap();
        let ground = map
            .terrain
            .height_at(v.x as u32, v.z as u32, WORLD_UNITS_PER_CELL);
        let at_grab = angel_state(&map, angel).flight.height;
        assert!(
            at_grab - ground < CRUISE_HEIGHT / 2,
            "swooped down: {} over the ground",
            at_grab - ground
        );
        map.tick();
        assert_eq!(
            angel_state(&map, angel).flight.height,
            at_grab + CARRY_CLIMB_RATE,
            "climbs {CARRY_CLIMB_RATE} a tick"
        );
        map.run(Ticks::new(CARRY_TICKS.get() - RELEASE_AT - 2));
        assert_eq!(
            angel_state(&map, angel).flight.height,
            at_grab + CARRY_CLIMB,
            "up to {CARRY_CLIMB} over the grab"
        );
    }

    #[test]
    fn facing_octants_map_onto_flight_angles() {
        let unit = |facing| angle::rotate((100, 0), facing_angle(facing).steps());
        assert_eq!(unit(0), (0, 100), "0 is +z");
        assert_eq!(unit(2), (100, 0), "2 is +x");
        assert_eq!(unit(4), (0, -100), "4 is -z");
        assert_eq!(unit(6), (-100, 0), "6 is -x");
    }

    #[test]
    fn the_carry_curves_to_the_side_its_victims_id_parity_picks() {
        assert_eq!(carry_turn(UnitId::from_raw(7)), CARRY_TURN);
        assert_eq!(carry_turn(UnitId::from_raw(8)), -CARRY_TURN);
    }

    #[test]
    fn it_reaches_a_victim_right_behind_it_without_circling() {
        let mut map = bare();
        let angel = spawn_angel(&mut map, TribeId::Blue, AT);
        map.unit_mut(angel)
            .unwrap()
            .angel
            .as_mut()
            .unwrap()
            .flight
            .speed = SPEED;
        let victim = map
            .spawn(
                TribeId::Red,
                UnitKind::Brave,
                (AT.0.wrapping_sub(600), AT.1),
            )
            .id;
        assert!((0..60).any(|_| {
            map.tick();
            matches!(map.unit(victim).unwrap().action, Action::Grabbed { .. })
        }));
    }

    #[test]
    fn it_waits_two_ticks_on_a_victim_before_setting_off() {
        let mut map = bare();
        let angel = spawn_angel(&mut map, TribeId::Blue, AT);
        map.spawn(
            TribeId::Red,
            UnitKind::Brave,
            (AT.0.wrapping_add(5000), AT.1),
        );
        map.tick();
        assert!(
            matches!(map.unit(angel).unwrap().action, Action::Closing { .. }),
            "locked on"
        );
        map.run(ENGAGE_WAIT);
        assert_eq!(
            (map.unit(angel).unwrap().x, map.unit(angel).unwrap().z),
            AT,
            "still waiting"
        );
        map.tick();
        assert_ne!(
            (map.unit(angel).unwrap().x, map.unit(angel).unwrap().z),
            AT,
            "off"
        );
    }

    #[test]
    fn the_carry_slows_climbs_curves_throws_along_the_angels_facing_and_turns_about() {
        let mut map = bare();
        let angel = spawn_angel(&mut map, TribeId::Blue, AT);
        let victim = map
            .spawn(
                TribeId::Red,
                UnitKind::Brave,
                (AT.0.wrapping_add(2000), AT.1),
            )
            .id;
        assert!(until_grabbed(&mut map, victim));
        let at_grab = angel_state(&map, angel).flight;
        let mut headings = Vec::new();
        for _ in 0..CARRY_TICKS.get() - RELEASE_AT - 1 {
            map.tick();
            headings.push(angel_state(&map, angel).flight.heading);
        }
        let before_release = angel_state(&map, angel).flight;
        assert!(
            before_release.height > at_grab.height + CARRY_CLIMB / 2,
            "climbing"
        );
        assert!(before_release.speed < at_grab.speed, "slowing down");
        assert!(
            headings
                .windows(2)
                .all(|w| w[1] == w[0].turned(carry_turn(victim))),
            "a steady curve to one side"
        );
        map.tick();
        let v = map.unit(victim).unwrap();
        let heading = angel_state(&map, angel).flight.heading;
        let (dx, dz) = angle::rotate((THROW_KICK, 0), heading.steps());
        let (vx, vz) = (v.motion.velocity.x as i32, v.motion.velocity.z as i32);
        let cap = crate::physics::HORIZONTAL_SPEED_CAP as i32;
        let along = |v: i32, d: i32| {
            v.signum() == d.signum() && v.abs() <= cap && v.abs() >= d.abs().min(cap) - 8
        };
        assert!(
            along(vx, dx) && along(vz, dz),
            "thrown along its facing, clipped to the cap: {vx}, {vz}, from {dx}, {dz}"
        );
        assert!(v.motion.velocity.y > 0, "and up");
        assert_eq!(angel_state(&map, angel).kills, 1, "counted at once");
        map.tick();
        let stopped = angel_state(&map, angel);
        assert_eq!(
            (stopped.about, stopped.flight.speed),
            (heading.turned(1024), 0)
        );
        map.run(Ticks::new(TURN_ABOUT_AT));
        let off = (angel_state(&map, angel).flight.heading.steps() as i32 - heading.steps() as i32)
            .rem_euclid(2048);
        assert!((600..=1448).contains(&off), "turning about: {off}");
    }

    #[test]
    fn the_throw_kicks_the_victims_own_velocity() {
        use crate::motion::Velocity;
        let east = Angle::new(0);
        let (dx, dz) = angle::rotate((THROW_KICK, 0), east.steps());
        assert_eq!(
            throw_velocity(Velocity::ZERO, east),
            Velocity::new(dx as i16, THROW_UP as i16, dz as i16)
        );
        assert_eq!(
            throw_velocity(Velocity::new(10, -50, -20), east),
            Velocity::new(dx as i16 + 10, THROW_UP as i16, dz as i16 - 20),
            "added to what it had, the vertical set"
        );
    }

    /// Runs until `unit` is dead, at most 500 ticks.
    fn until_dead(map: &mut GameMap, unit: UnitId) -> bool {
        (0..500).any(|_| {
            map.tick();
            !map.unit(unit).unwrap().is_alive()
        })
    }

    /// Runs until `victim` is grabbed by anyone, at most 2000 ticks.
    fn until_grabbed(map: &mut GameMap, victim: UnitId) -> bool {
        (0..2000).any(|_| {
            map.tick();
            matches!(map.unit(victim).unwrap().action, Action::Grabbed { .. })
        })
    }

    fn housed_in(
        kind: crate::building::BuildingKind,
    ) -> (GameMap, UnitId, crate::building::BuildingId) {
        use crate::building::Building;
        let mut map = bare();
        spawn_angel(&mut map, TribeId::Blue, AT);
        let corner = (AT.0.wrapping_add(20 * WORLD_UNITS_PER_CELL as u16), AT.1);
        let building = map.add_building(Building::new(kind, TribeId::Red, corner.0, corner.1, 0));
        let b = map.building(building).unwrap().clone();
        let post = crate::work::work_point(&b, crate::id::Id::from_raw(7));
        let victim = map.spawn(TribeId::Red, UnitKind::Brave, post).id;
        map.unit_mut(victim).unwrap().enter(
            crate::unit::Inside {
                building,
                door: b.door(),
            },
            post,
        );
        (map, victim, building)
    }

    #[test]
    fn a_housed_victim_is_pulled_out_at_the_buildings_centre_which_takes_wear() {
        let (mut map, victim, building) = housed_in(crate::building::BuildingKind::Hut { size: 1 });
        let centre = map.building(building).unwrap().centre();
        assert!(until_grabbed(&mut map, victim));
        let v = map.unit(victim).unwrap();
        assert_eq!(
            (v.inside, (v.x, v.z)),
            (None, centre),
            "out, at the centre, never by the door"
        );
        assert!(
            map.building(building).unwrap().wear > 0,
            "the building took wear"
        );
    }

    #[test]
    fn a_drum_tower_guard_is_grabbed_where_it_stands_at_its_post() {
        let (mut map, victim, _) = housed_in(crate::building::BuildingKind::DrumTower);
        let post = (map.unit(victim).unwrap().x, map.unit(victim).unwrap().z);
        assert!(until_grabbed(&mut map, victim));
        let v = map.unit(victim).unwrap();
        assert_eq!(v.inside, None);
        let angel = map
            .units
            .iter()
            .find(|u| u.kind == UnitKind::AngelOfDeath)
            .unwrap();
        assert!(
            torus_dist2(post, (angel.x, angel.z)) <= (2 * GRAB_REACH as i64).pow(2),
            "taken at its post"
        );
    }

    #[test]
    fn a_passenger_is_taken_off_its_vehicle() {
        let mut map = bare();
        spawn_angel(&mut map, TribeId::Blue, AT);
        let at = (AT.0.wrapping_add(20 * WORLD_UNITS_PER_CELL as u16), AT.1);
        let vehicle = map.add_vehicle(crate::vehicle::Vehicle::new(
            crate::vehicle::VehicleKind::Balloon,
            TribeId::Red,
            at,
            Angle::ZERO,
        ));
        let victim = map.spawn(TribeId::Red, UnitKind::Brave, at).id;
        map.unit_mut(victim).unwrap().aboard = Some(vehicle);
        map.vehicles
            .get_mut(vehicle)
            .unwrap()
            .passengers
            .push(victim);
        assert!(until_grabbed(&mut map, victim));
        assert_eq!(map.unit(victim).unwrap().aboard, None);
        let v = map.vehicles.get(vehicle).unwrap();
        assert!(!v.passengers.contains(&victim));
        assert_eq!(
            torus_dist2((v.x, v.z), at),
            (GRAB_VEHICLE_PUSH as i64).pow(2),
            "jolted along the angel's heading"
        );
    }

    #[test]
    fn someone_being_preached_to_is_never_a_target() {
        let mut map = bare();
        let id = map.spawn(TribeId::Red, UnitKind::Brave, AT).id;
        let preacher = map.spawn(TribeId::Green, UnitKind::Preacher, AT).id;
        let owner = Owner::Tribe(TribeId::Blue);
        assert!(angel_target_eligible(owner, map.unit(id).unwrap()));
        map.unit_mut(id).unwrap().action = Action::Listening {
            preacher,
            sitting: Countdown::new(Ticks::new(5)),
            left: Countdown::new(Ticks::new(5)),
            attempts: 0,
        };
        assert!(!angel_target_eligible(owner, map.unit(id).unwrap()));
    }

    fn angel_state(map: &GameMap, id: UnitId) -> Angel {
        map.unit(id).unwrap().angel.unwrap()
    }

    #[test]
    fn a_whirlwind_spins_it_once_round_on_the_spot_then_it_hunts_again() {
        let mut map = bare();
        let angel = spawn_angel(&mut map, TribeId::Red, (30000, 30000));
        map.spawn(TribeId::Blue, UnitKind::Brave, (34000, 30000));
        for _ in 0..12 {
            map.tick();
        }
        assert!(matches!(
            map.unit(angel).unwrap().action,
            Action::Closing { .. }
        ));
        let (at, heading) = {
            let u = map.unit(angel).unwrap();
            ((u.x, u.z), u.angel.unwrap().flight.heading)
        };
        map.apply_events(vec![WorldEvent::SpinAngel { unit: angel }]);
        for k in 1..=SPIN_TURNS {
            map.tick();
            let u = map.unit(angel).unwrap();
            assert_eq!((u.x, u.z), at);
            let turned = heading.turned(SPIN_STEP * k as i32);
            assert_eq!(u.angel.unwrap().flight.heading, turned);
        }
        map.tick();
        assert!(matches!(
            map.unit(angel).unwrap().action,
            Action::Closing { .. }
        ));
    }

    #[test]
    fn it_leaves_over_16_turns_once_its_time_is_up() {
        let mut map = bare();
        let angel = spawn_angel(&mut map, TribeId::Blue, AT);
        map.unit_mut(angel).unwrap().angel.as_mut().unwrap().left = Countdown::new(Ticks::new(3));
        map.run(Ticks::new(3));
        assert!(matches!(
            angel_state(&map, angel).phase,
            Phase::Retire { .. }
        ));
        map.run(Ticks::new(RETIRE_TURNS - 1));
        assert!(map.unit(angel).is_some(), "still leaving");
        map.tick();
        assert!(map.unit(angel).is_none(), "gone, removed outright");
        assert!(map.effects.iter().next().is_none(), "without a blast");
    }

    #[test]
    fn it_finishes_the_carry_before_it_leaves() {
        let mut map = bare();
        let angel = spawn_angel(&mut map, TribeId::Blue, AT);
        let victim = map
            .spawn(
                TribeId::Red,
                UnitKind::Brave,
                (AT.0.wrapping_add(2000), AT.1),
            )
            .id;
        assert!(until_grabbed(&mut map, victim));
        map.unit_mut(angel).unwrap().angel.as_mut().unwrap().left = Countdown::new(Ticks::new(1));
        map.run(Ticks::new(CARRY_TICKS.get() - 1));
        assert!(matches!(
            map.unit(angel).unwrap().action,
            Action::Carrying { .. }
        ));
        map.run(Ticks::new(2));
        assert!(matches!(
            angel_state(&map, angel).phase,
            Phase::Retire { .. }
        ));
    }

    #[test]
    fn it_leaves_after_its_last_allowed_kill() {
        let mut map = bare();
        let angel = spawn_angel(&mut map, TribeId::Blue, AT);
        let last = map.balance.angels.kill_count - 1;
        map.unit_mut(angel).unwrap().angel.as_mut().unwrap().kills = last;
        let at = (AT.0.wrapping_add(2000), AT.1);
        let victim = map.spawn(TribeId::Red, UnitKind::Brave, at).id;
        assert!(until_grabbed(&mut map, victim));
        map.run(CARRY_TICKS + Ticks::new(1));
        assert!(matches!(
            angel_state(&map, angel).phase,
            Phase::Retire { .. }
        ));
    }

    #[test]
    fn one_done_for_goes_in_a_blast_and_its_victim_falls_and_burns() {
        let mut map = bare();
        let angel = spawn_angel(&mut map, TribeId::Blue, AT);
        let victim = map
            .spawn(
                TribeId::Red,
                UnitKind::Brave,
                (AT.0.wrapping_add(2000), AT.1),
            )
            .id;
        assert!(until_grabbed(&mut map, victim));
        map.unit_mut(angel).unwrap().health = crate::health::Health::new(CRITICAL_LIFE, 1000);
        map.tick();
        assert!(map.unit(angel).is_none(), "removed, no corpse");
        assert!(
            map.effects
                .iter()
                .any(|(_, e)| matches!(e.kind, EffectKind::SimpleBlast(_)))
        );
        let v = map.unit(victim).unwrap();
        assert!(v.is_alive() && v.motion.airborne(), "dropped, falling");
        assert!(
            (0..200).any(|_| {
                map.tick();
                let v = map.unit(victim).unwrap();
                matches!(v.action, Action::OnFire { .. }) || !v.is_alive()
            }),
            "on fire once down, unless the fall kills it"
        );
    }

    #[test]
    fn a_bloodlusted_victim_keeps_half_its_life_and_burns() {
        let mut map = bare();
        let angel = spawn_angel(&mut map, TribeId::Blue, AT);
        let at = (AT.0.wrapping_add(2000), AT.1);
        let victim = map.spawn(TribeId::Red, UnitKind::Brave, at).id;
        assert!(until_grabbed(&mut map, victim));
        map.unit_mut(victim).unwrap().statuses.bloodlust =
            crate::status::Timed::steps(crate::status::BLOODLUST_STEPS);
        let full = health(&map, victim);
        map.run(Ticks::new(CARRY_TICKS.get() - RELEASE_AT));
        assert_eq!(health(&map, victim), full - full / 2);
        assert_eq!(angel_state(&map, angel).kills, 1);
    }

    /// An angel held still (as a wingman) and an enemy firewarrior posted in a drum tower 6 cells off, alone on the map:
    /// it holds there and reaches further.
    fn angel_and_firewarrior() -> (GameMap, UnitId, UnitId) {
        use crate::building::{Building, BuildingKind};
        let mut map = bare();
        let at = AT;
        let angel = spawn_angel(&mut map, TribeId::Red, at);
        map.unit_mut(angel).unwrap().angel.as_mut().unwrap().phase = Phase::Escort;
        let post = (at.0.wrapping_sub(6 * WORLD_UNITS_PER_CELL as u16), at.1);
        let tower = map.add_building(Building::new(
            BuildingKind::DrumTower,
            TribeId::Blue,
            post.0.wrapping_sub(256),
            post.1.wrapping_sub(256),
            0,
        ));
        let door = map.building(tower).unwrap().door();
        let fw = map.spawn(TribeId::Blue, UnitKind::Firewarrior, post).id;
        map.unit_mut(fw).unwrap().inside = Some(crate::unit::Inside {
            building: tower,
            door,
        });
        (map, angel, fw)
    }

    #[test]
    fn an_ordered_firewarrior_shoots_an_angel_for_about_a_tenth_of_a_bolt_never_throwing_it_nor_coming_to_blows()
     {
        let (mut map, angel, fw) = angel_and_firewarrior();
        map.apply(&Command::OrderUnit {
            player: TribeId::Blue,
            unit: fw,
            order: crate::unit::Order::Attack {
                target: crate::unit::Target::Unit(angel),
            },
        });
        let full = health(&map, angel);
        for _ in 0..300 {
            map.tick();
            assert!(
                !matches!(
                    map.unit(fw).unwrap().action,
                    Action::Challenge { .. } | Action::Melee { .. }
                ),
                "never comes to blows"
            );
            assert!(!map.unit(angel).unwrap().motion.airborne(), "never thrown");
            if health(&map, angel) < full {
                break;
            }
        }
        let share = crate::firebolt::TARGET_DAMAGE * 25 / 256;
        assert_eq!(
            health(&map, angel),
            full - share,
            "one bolt: about a tenth of its damage"
        );
    }

    #[test]
    fn an_idle_firewarrior_spots_an_angel_on_its_own() {
        let (mut map, angel, fw) = angel_and_firewarrior();
        let full = health(&map, angel);
        map.run(Ticks::new(300));
        assert!(
            health(&map, angel) < full,
            "shot at: {:?}",
            map.unit(fw).unwrap().action
        );
        assert!(map.unit(fw).unwrap().inside.is_some(), "from its tower");
    }

    fn health(map: &GameMap, id: UnitId) -> u16 {
        map.unit(id).unwrap().health.current()
    }

    /// Two rival angels a little apart, of lives `a` and `b`, run until they hit each other.
    fn clash(a: u16, b: u16) -> (GameMap, UnitId, UnitId) {
        let mut map = bare();
        let blue = spawn_angel(&mut map, TribeId::Blue, AT);
        let near = (AT.0.wrapping_add(FIGHT_RANGE as u16 / 2), AT.1);
        let red = spawn_angel(&mut map, TribeId::Red, near);
        map.unit_mut(blue).unwrap().health = crate::health::Health::new(a, 10_000);
        map.unit_mut(red).unwrap().health = crate::health::Health::new(b, 10_000);
        for _ in 0..10 {
            map.tick();
            if map.unit(blue).is_none_or(|u| u.health.current() < a) {
                map.tick();
                return (map, blue, red);
            }
        }
        panic!("never clashed");
    }

    #[test]
    fn two_rival_angels_cost_each_other_their_whole_lives_the_weaker_gone_in_a_blast() {
        let (map, a, b) = clash(9_000, 5_000);
        assert_eq!(health(&map, a), 4_000, "what is left");
        assert!(map.unit(b).is_none(), "the weaker is gone");
        assert!(
            map.effects
                .iter()
                .any(|(_, e)| matches!(e.kind, EffectKind::SimpleBlast(_)))
        );
        assert_eq!(angel_state(&map, a).kills, 1);
        let (map, a, b) = clash(5_000, 5_000);
        assert!(map.unit(a).is_none() && map.unit(b).is_none(), "both");
    }

    #[test]
    fn setting_off_it_frightens_enemies_round_its_target_once_away_from_it() {
        let mut map = bare();
        let angel = spawn_angel(&mut map, TribeId::Blue, AT);
        let cells = |n: u16| (AT.0.wrapping_add(n * 512), AT.1);
        let target = map.spawn(TribeId::Red, UnitKind::Brave, cells(10)).id;
        let beside = map.spawn(TribeId::Red, UnitKind::Brave, cells(11)).id;
        let shaman = map.spawn(TribeId::Red, UnitKind::Shaman, cells(11)).id;
        let own = map.spawn(TribeId::Blue, UnitKind::Brave, cells(11)).id;
        let off = map.spawn(TribeId::Red, UnitKind::Brave, cells(13)).id;
        map.tick();
        let panicking = |map: &GameMap, u| matches!(map.unit(u).unwrap().action, Action::Panicking { away, .. } if away.0 > 0);
        assert!(!panicking(&map, target), "not before it sets off");
        map.run(ENGAGE_WAIT);
        assert!(panicking(&map, target) && panicking(&map, beside));
        for id in [shaman, own, off, angel] {
            assert!(!panicking(&map, id), "{id:?}");
        }
    }

    #[test]
    fn it_speeds_up_by_38_32_and_slows_by_30_32() {
        assert_eq!(accelerate(0, 160), 4);
        assert_eq!(accelerate(64, 160), 76);
        assert_eq!(accelerate(150, 160), 160);
        assert_eq!(accelerate(150, 75), 140);
        assert_eq!(accelerate(76, 75), 75);
        assert_eq!(accelerate(1, 0), 0);
    }
}
