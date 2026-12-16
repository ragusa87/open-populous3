//! The Angel of Death (rev/angel-of-death.md "Angel of Death mechanics", rev/spell-effects.md "Per spell" row 13, model 13). Cast like
//! any other spell: an invisible meteor falls (`Cast`, `FALL_TICKS`) and, the instant it crosses the ground, starts
//! a real terrain ripple (`Shockwave`, `apply_shockwave`); the turn after, the real creature
//! (`unit::UnitKind::AngelOfDeath`, person state 28 in the original) appears in its own plain `blast::effect` (the
//! same 140/98 push a building's own destruction and Lightning share) and runs entirely on its own from there
//! (`GameMap::tend_angels_of_death`), never through `Command`: nobody ever selects or orders it
//! (`Action::can_take_orders`'s own exclusion list keeps it, and whoever it grabs, out of reach).
//!
//! It hunts a rival angel first, else the nearest eligible enemy anywhere on the map; waits `ENGAGE_WAIT` on a
//! plain victim, swoops down onto it (`dive_step`, turning twice as fast), grabs it within `GRAB_REACH`
//! (`GRAB_RANGE_HOUSED` inside a building, pulled out at its centre or its tower post, the building worn; a passenger
//! taken off its vehicle) at double speed, climbs `CARRY_CLIMB` curving to one side (or hanging still, its way ahead blocked), throws it at countdown `RELEASE_AT` along its own facing, to die
//! once down, and turns about. Every death of someone it grabbed is one of its kills; it ends after `AOD_DURATION`
//! or `AOD_KILL_COUNT` kills (`balance::Angels`), or killed by a rival angel, and is removed outright. Firewarriors
//! can shoot it (`attack::may_shoot`) for 25/256 of a bolt.
//!
//! Not from the trace, tagged here rather than silently guessed at:
//! - The rival-angel scan is map-wide (the trace says "nearby", with no radius); no roar (no audio yet).
//! - The ramps (`ACCEL`, `TURN_RATE`, `CLIMB_RATE`), `CARRY_SPEED`, `CRUISE_HEIGHT`, the
//!   throw's speed, and the slow-down far off course are `[ours]`.
//! - Its tilt (`Flight::pitch`/`bank`, drawn only) is traced but for the bank's rate back to level. The scripted
//!   approach (which needs the local player's camera) doesn't exist here.
//! - The dive aims at the victim's own standing height; a drum tower's platform (`TOWER_PLATFORM`) and the building
//!   and tree tops it clears when not swooping (`BUILDING_TOP`/`TREE_TOP`) are ours. The carry's look-ahead skips
//!   the original's untraced per-cell bitmap.
//! - The angel-vs-angel exchange (`angel_fight`) is our own reading of "both sides always take damage, scaled by
//!   the stronger side's own health, so the stronger snowballs": both lose a quarter of the winner's current
//!   health each clash, the loser reeling `FIGHT_STAGGER` while the winner closes in again.
//! - Housed victims are reached at the building's centre or the tower post, the building taking
//!   `GRAB_BUILDING_WEAR` (user-described; the trace found no building path); its area panic reaches only people in
//!   the open, so they stay inside to be grabbed. A dead angel vanishes (`destroy_ghost`) and drops its victim alive.
//! - Whether it attacks buildings for their own sake, and the shadow shattering into debris as it appears: undone.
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
/// It grabs a victim in the open once both `|dx|` and `|dz|` are under `GRAB_REACH` (rev/angel-of-death.md "Angel of
/// Death flight pose, wing beat and dive"); one inside a building within `GRAB_RANGE_HOUSED` of its `grab_point`
/// (`[ours]`: the trace's wider tower standoff); a rival angel within `FIGHT_RANGE`, world units.
pub const GRAB_REACH: i32 = 504;
pub const GRAB_RANGE_HOUSED: i32 = 200;
pub const FIGHT_RANGE: i32 = 312;
/// What a grab jolts its victim's vehicle by, along the angel's heading, world units ("Vehicle passengers" [exe]).
pub const GRAB_VEHICLE_PUSH: i32 = 40;
/// `[ours]`: the wear a building takes when an angel pulls someone out of it (blast's own `BLAST_DAMAGE_BLDG`).
pub const GRAB_BUILDING_WEAR: u16 = crate::blast::DAMAGE_BLDG;
/// `[ours]`: its own cruising speed (`UnitKind::AngelOfDeath::speed`'s single source), world units/tick.
pub const SPEED: i32 = 150;
/// `[ours]`: how much its speed changes in a tick, and how far its heading turns ("ramp speed/heading", no numbers
/// traced). Far off course (over a quarter turn) it slows to a quarter of its speed, so it turns tightly enough
/// never to circle a target it is meant to reach.
pub const ACCEL: i32 = 15;
pub const TURN_RATE: i32 = 128;
/// Its turn rate is doubled while it closes in on a victim (traced).
pub const CLOSING_TURN_FACTOR: i32 = 2;
/// `[ours]`: how high above the ground it cruises, how fast it eases back there, and the least it ever clears the
/// ground by (traced: about 100), terrain height units.
pub const CRUISE_HEIGHT: i32 = 600;
pub const CLIMB_RATE: i32 = 40;
pub const MIN_CLEARANCE: i32 = 100;
/// `[ours]`: how high a building's and a tree's tops stand over the ground, terrain height units — the floor it
/// keeps `MIN_CLEARANCE` over when neither closing in nor carrying (traced: "the tallest building/tree top
/// underneath"; the simulation keeps no object heights of its own).
pub const BUILDING_TOP: i32 = 400;
pub const TREE_TOP: i32 = 300;
/// Ticks between locking onto a plain victim and setting off (the trace's own "wait 2 ticks").
pub const ENGAGE_WAIT: Ticks = Ticks::new(2);
/// Its speed is doubled the instant it grabs, then eases down to `CARRY_SPEED` (half its own) while it climbs to
/// `CARRY_CLIMB` over its height at the grab, `CARRY_CLIMB_RATE` a tick (rev/angel-of-death.md "Angel of Death
/// flight pose, wing beat and dive" "Carry turn"). With `LOOK_AHEAD_CELLS` ahead clear it curves `CARRY_TURN` a
/// tick to the side its victim's id parity picks, banked `CARRY_BANK`, whenever the way along the new heading is
/// clear too; blocked at the grab, it slows to a standstill instead, level, until it turns about.
pub const GRAB_SPEED_FACTOR: i32 = 2;
pub const CARRY_SPEED: i32 = SPEED / 2;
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
/// The carry countdown it lets go at, and the one it turns about at (180 degrees).
pub const RELEASE_AT: u32 = 8;
pub const TURN_ABOUT_AT: u32 = 7;
/// Its victim is thrown towards a point `THROW_DISTANCE` along its own facing, at `THROW_SPEED` a tick (`[ours]`).
pub const THROW_DISTANCE: i32 = 400;
pub const THROW_SPEED: i32 = 40;
/// Forces panic on any eligible enemy this close, every tick (rev/angel-of-death.md: "area panic... every tick").
pub const PANIC_RADIUS_CELLS: i32 = 8;
/// `[ours]`: knockback distance after an angel-vs-angel exchange, world units.
pub const FIGHT_KNOCKBACK: i32 = 800;
/// How long the loser of a clash reels, neither moving nor striking (the trace's own "~11.5 s" stagger).
pub const FIGHT_STAGGER: Ticks = Ticks::millis(11_500);
/// `[ours]`: a quarter of the winner's own current health, each exchange.
pub const FIGHT_DAMAGE_DIVISOR: u16 = 4;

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

/// `value` brought towards `target` by at most `step`.
pub fn ease(value: i32, target: i32, step: i32) -> i32 {
    value + (target - value).clamp(-step, step)
}

/// The angle of a unit's own `facing` octant (0 = +z, 2 = +x).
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
    #[serde(default)]
    pub phase: Phase,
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
            phase: Phase::Hunt,
        }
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
    /// once the meteor is gone, the real angel appears (`create_aod`), bringing its own spawn blast with it
    /// (`WorldEvent::SpawnAngelOfDeath`'s handler).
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

    /// Every Angel of Death, on its own: first its kills are counted and it ends if its time or kill count is up
    /// (or it died); then, alive, it hunts (a rival angel first, else the nearest eligible enemy), closes in, grabs
    /// or fights, and panics anyone eligible nearby — all independent of `Command`.
    pub(crate) fn tend_angels_of_death(&mut self) {
        self.credit_angel_kills();
        self.end_angels();
        self.drop_orphaned_victims();
        let ids: Vec<UnitId> = self
            .units
            .iter()
            .filter(|u| u.kind == UnitKind::AngelOfDeath && u.is_alive())
            .map(|u| u.id)
            .collect();
        let mut events = Vec::new();
        for id in ids {
            events.extend(self.tend_one_angel(id));
        }
        self.apply_events(events);
    }

    /// Every dead unit an angel once grabbed counts as one kill of that angel, whatever it died of.
    fn credit_angel_kills(&mut self) {
        let mut credited = Vec::new();
        for u in self.units.iter_mut().filter(|u| !u.is_alive()) {
            credited.extend(u.take_seizer());
        }
        for angel in credited {
            if let Some(a) = self.unit_mut(angel).and_then(|u| u.angel.as_mut()) {
                a.kills = a.kills.saturating_add(1);
            }
        }
    }

    /// Ends every angel whose `AOD_DURATION` has run out, that has made its `AOD_KILL_COUNT` kills, or that died
    /// (a lost fight): removed outright, like a ghost — no corpse, no spirit, it has no body on the ground (`[ours]`:
    /// how the original's own "death-path effect" plays is not traced).
    fn end_angels(&mut self) {
        let kill_count = self.balance.angels.kill_count;
        let mut ended = Vec::new();
        for u in self
            .units
            .iter_mut()
            .filter(|u| u.kind == UnitKind::AngelOfDeath)
        {
            let alive = u.is_alive();
            let Some(a) = u.angel.as_mut() else { continue };
            if a.left.tick() || a.kills >= kill_count || !alive {
                ended.push(u.id);
            }
        }
        for id in ended {
            self.destroy_ghost(id);
        }
    }

    /// A victim whose captor is gone, or no longer carrying it, is dropped from where it was held: it falls, alive
    /// (`[ours]`: the trace never has an angel die mid-carry).
    fn drop_orphaned_victims(&mut self) {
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
    }

    fn tend_one_angel(&mut self, id: UnitId) -> Vec<WorldEvent> {
        let Some(i) = self.unit_index(id) else {
            return Vec::new();
        };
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
            _ => flight.height = ease(flight.height, ground + CRUISE_HEIGHT, CLIMB_RATE),
        }

        let mut events = self.angel_panic(pos, owner);
        let mut grabbed = false;
        let mut turn_error = 0;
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
                    events.extend(self.tend_closing(i, id, owner, &mut flight, target));
                    grabbed = matches!(self.units[i].action, Action::Carrying { .. });
                } else {
                    wait.tick();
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
                if remaining == TURN_ABOUT_AT {
                    flight.heading = flight.heading.turned(crate::angle::TURN as i32 / 2);
                    angel.carry_blocked = false;
                }
                flight.speed = ease(
                    flight.speed,
                    if angel.carry_blocked { 0 } else { CARRY_SPEED },
                    ACCEL,
                );
                self.fly_on(i, &flight);
                if held && let Some(vi) = self.unit_index(victim) {
                    (self.units[vi].x, self.units[vi].z) = (self.units[i].x, self.units[i].z);
                    if remaining == RELEASE_AT {
                        if self.units[vi].statuses.ghost {
                            angel.kills = angel.kills.saturating_add(1);
                        }
                        self.throw_victim(vi, flight.height);
                        events.push(WorldEvent::Damage {
                            unit: victim,
                            amount: u16::MAX,
                            kind: DamageKind::AngelOfDeath,
                            from: Some(owner),
                        });
                    }
                }
                self.units[i].action = if done {
                    Action::Hunting
                } else {
                    Action::Carrying { victim, left }
                };
            }
            Action::Fighting { rival, mut stagger } => {
                if !stagger.tick() {
                    self.units[i].action = Action::Fighting { rival, stagger };
                } else if let Some(r) = self
                    .unit(rival)
                    .filter(|r| r.is_alive())
                    .map(|r| (r.x, r.z))
                {
                    if torus_dist2(pos, r) <= (FIGHT_RANGE as i64).pow(2) {
                        events.extend(self.angel_fight(i, rival));
                    } else {
                        turn_error = self.fly_towards(i, &mut flight, r, TURN_RATE);
                    }
                } else {
                    self.units[i].action = Action::Hunting;
                }
            }
            _ => {}
        }
        let swooping = matches!(
            self.units[i].action,
            Action::Closing { .. } | Action::Carrying { .. }
        );
        flight.height = flight.height.max(
            if swooping {
                ground
            } else {
                self.top_under(pos, ground)
            } + MIN_CLEARANCE,
        );
        tilt(&mut flight, self.units[i].action, turn_error, turned);
        if grabbed {
            angel.carry_top = flight.height + CARRY_CLIMB;
            angel.carry_blocked =
                !self.way_clear((self.units[i].x, self.units[i].z), flight.heading);
        }
        angel.flight = flight;
        self.units[i].angel = Some(angel);
        events
    }

    /// One turn of angel `i`'s prologue (`Phase`): it rises, cruises, launches its squadron or waits as a wingman,
    /// in place [guess: whether it moves sideways meanwhile is not traced].
    fn angel_prologue(&mut self, i: usize) {
        let Some(mut a) = self.units[i].angel else {
            return;
        };
        a.flight.speed = 0;
        match a.phase {
            Phase::Hunt | Phase::Statue | Phase::Escort => {}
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

    /// Lets go of victim `vi` from `height`: it tumbles off towards a point `THROW_DISTANCE` along its own facing, its
    /// lethal hit held off until it lands (`Unit::take_damage`'s own hold-off while thrown).
    fn throw_victim(&mut self, vi: usize, height: i32) {
        let (dx, dz) = angle::rotate(
            (THROW_SPEED, 0),
            facing_angle(self.units[vi].facing).steps(),
        );
        let v = &mut self.units[vi];
        v.action = Action::Tumbling;
        v.motion = crate::motion::Motion::flying(
            crate::motion::Velocity::new(dx as i16, 0, dz as i16),
            height,
        );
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
        let near = match (rival_angel, housed) {
            (true, _) => torus_dist2(pos, aim) <= (FIGHT_RANGE as i64).pow(2),
            (false, Some(_)) => torus_dist2(pos, aim) <= (GRAB_RANGE_HOUSED as i64).pow(2),
            (false, None) => within_reach(pos, aim),
        };
        if !near {
            let _ = self.fly_towards(
                i,
                flight,
                aim,
                if rival_angel {
                    TURN_RATE
                } else {
                    TURN_RATE * CLOSING_TURN_FACTOR
                },
            );
            return Vec::new();
        }
        if rival_angel {
            self.units[i].action = Action::Fighting {
                rival: target,
                stagger: Countdown::new(Ticks::ZERO),
            };
            return Vec::new();
        }
        self.units[i].action = Action::Carrying {
            victim: target,
            left: Countdown::new(CARRY_TICKS),
        };
        flight.speed *= GRAB_SPEED_FACTOR;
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
        };
        if crate::path::Ground::passable(&ground, v.kind.mobility(), cell) {
            let v = self.vehicles.get_mut(id).unwrap();
            (v.x, v.z) = to;
        }
    }

    /// Angel `by` takes `victim` at `at`: out of its building there (which takes `GRAB_BUILDING_WEAR`) or out of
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
        housed
            .map(|building| WorldEvent::Wear {
                building,
                amount: GRAB_BUILDING_WEAR,
                from,
            })
            .into_iter()
            .collect()
    }

    /// One tick of flight of angel `i` towards `to`: turning and speeding up as fast as it can, slowing right down
    /// while far off course.
    /// Returns its heading error (signed, before turning).
    fn fly_towards(
        &mut self,
        i: usize,
        flight: &mut Flight,
        to: (u16, u16),
        turn_rate: i32,
    ) -> i32 {
        let pos = (self.units[i].x, self.units[i].z);
        let want = angle::atan2(torus_delta(pos.1, to.1), torus_delta(pos.0, to.0));
        let error =
            Angle::new(want.steps().wrapping_sub(flight.heading.steps()) % crate::angle::TURN)
                .signed();
        flight.heading = steer(flight.heading, want, turn_rate);
        let off =
            Angle::new(want.steps().wrapping_sub(flight.heading.steps()) % crate::angle::TURN)
                .signed()
                .abs();
        let cruise = if off > crate::angle::TURN as i32 / 4 {
            SPEED / 4
        } else {
            SPEED
        };
        flight.speed = ease(flight.speed, cruise, ACCEL);
        self.fly_on(i, flight);
        error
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

    /// Any eligible enemy within `PANIC_RADIUS_CELLS` of `pos` panics, independent of whatever it is targeting
    /// (rev/angel-of-death.md: "every tick, regardless of... area panic"); same exclusions Insect Plague's own
    /// sting uses (shamans and angels, docs/todo/units.md "Units"). Only people in the open: someone inside a building or
    /// aboard a vehicle stays put, to be pulled out by the grab itself (`grab_point`) — `[ours]`, the trace doesn't
    /// say whether the original's panic reaches them.
    fn angel_panic(&self, pos: (u16, u16), owner: Owner) -> Vec<WorldEvent> {
        let r2 = (PANIC_RADIUS_CELLS as i64 * WORLD_UNITS_PER_CELL as i64).pow(2);
        self.units
            .iter()
            .filter(|u| {
                u.is_alive()
                    && u.in_the_open()
                    && !matches!(u.kind, UnitKind::Shaman | UnitKind::AngelOfDeath)
                    && u.owner != owner
                    && !self.tribes.allied(owner, u.owner)
                    && torus_dist2(pos, (u.x, u.z)) <= r2
            })
            .map(|u| WorldEvent::Panic { unit: u.id })
            .collect()
    }

    /// One exchange between angel `i` and its rival `rival`, both in range: both take a quarter of the stronger
    /// one's own current health; the weaker is knocked back `FIGHT_KNOCKBACK` along the stronger's own heading and
    /// reels for `FIGHT_STAGGER`, while the stronger is free to close in again at once. Whichever side processes
    /// first this tick resolves it: the knockback leaves the other out of range, so it never double-applies.
    fn angel_fight(&mut self, i: usize, rival: UnitId) -> Vec<WorldEvent> {
        let Some(ri) = self.unit_index(rival) else {
            self.units[i].action = Action::Hunting;
            return Vec::new();
        };
        let id = self.units[i].id;
        let (my_health, rival_health) = (
            self.units[i].health.current(),
            self.units[ri].health.current(),
        );
        let (winner, loser) = if my_health >= rival_health {
            (i, ri)
        } else {
            (ri, i)
        };
        let hit = self.units[winner].health.current() / FIGHT_DAMAGE_DIVISOR;
        let heading = self.units[winner]
            .angel
            .map_or(Angle::ZERO, |a| a.flight.heading);
        let (kx, kz) = angle::rotate((FIGHT_KNOCKBACK, 0), heading.steps());
        let lp = (self.units[loser].x, self.units[loser].z);
        (self.units[loser].x, self.units[loser].z) =
            (lp.0.wrapping_add(kx as u16), lp.1.wrapping_add(kz as u16));
        let stagger = |side: usize| {
            Countdown::new(if side == loser {
                FIGHT_STAGGER
            } else {
                Ticks::ZERO
            })
        };
        (self.units[i].action, self.units[ri].action) = (
            Action::Fighting {
                rival,
                stagger: stagger(i),
            },
            Action::Fighting {
                rival: id,
                stagger: stagger(ri),
            },
        );
        vec![
            WorldEvent::Damage {
                unit: self.units[i].id,
                amount: hit,
                kind: DamageKind::AngelOfDeath,
                from: Some(self.units[ri].owner),
            },
            WorldEvent::Damage {
                unit: self.units[ri].id,
                amount: hit,
                kind: DamageKind::AngelOfDeath,
                from: Some(self.units[i].owner),
            },
        ]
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
    fn the_fall_ripples_the_ground_then_the_angel_appears_in_its_own_blast() {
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
        assert!(
            !has(&map, |k| matches!(k, EffectKind::SimpleBlast(_))),
            "no blast before the angel"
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
        let blast = map
            .effects
            .entries()
            .find(|(_, e)| matches!(e.kind, EffectKind::SimpleBlast(_)))
            .map(|(_, e)| (e.x, e.z));
        assert_eq!(
            blast,
            Some((angel.x, angel.z)),
            "its own blast, where it appeared"
        );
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
        });
        map.run(crate::unit::CAST_RELEASE);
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
            (
                ease(0, 150, ACCEL),
                ease(140, 150, ACCEL),
                ease(300, 75, ACCEL)
            ),
            (ACCEL, 150, 300 - ACCEL)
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
        assert!(f.speed < SPEED / 4, "slowing to a standstill: {}", f.speed);
        map.run(Ticks::new(2));
        let a = angel_state(&map, angel);
        assert_eq!(a.flight.heading, heading.turned(1024), "turned about");
        assert!(!a.carry_blocked && a.flight.speed > 0, "and off again");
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
            angel_state(&map, angel).flight.height >= ground + BUILDING_TOP + MIN_CLEARANCE,
            "over the tower"
        );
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
    fn the_carry_doubles_its_speed_climbs_curves_throws_along_the_victims_facing_and_turns_about() {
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
        map.unit_mut(victim).unwrap().facing = 2;
        let at_grab = angel_state(&map, angel).flight;
        assert!(
            at_grab.speed > SPEED,
            "sped up at the grab: {}",
            at_grab.speed
        );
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
        assert!(
            v.motion.velocity.x > 0 && v.motion.velocity.z == 0,
            "thrown along its own facing (+x)"
        );
        let before_turn = angel_state(&map, angel).flight.heading;
        map.tick();
        assert_eq!(
            angel_state(&map, angel).flight.heading,
            before_turn.turned(1024),
            "turned about at countdown {TURN_ABOUT_AT}"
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
            torus_dist2(post, (angel.x, angel.z)) <= (GRAB_RANGE_HOUSED as i64).pow(2),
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
    fn it_ends_once_its_time_is_up() {
        let mut map = bare();
        let angel = spawn_angel(&mut map, TribeId::Blue, AT);
        map.unit_mut(angel).unwrap().angel.as_mut().unwrap().left = Countdown::new(Ticks::new(3));
        map.run(Ticks::new(2));
        assert!(map.unit(angel).is_some(), "still there");
        map.tick();
        assert!(map.unit(angel).is_none(), "gone, removed outright");
    }

    #[test]
    fn every_death_of_someone_it_grabbed_counts_as_its_kill_whatever_the_cause_once() {
        let mut map = bare();
        let angel = spawn_angel(&mut map, TribeId::Blue, AT);
        let victim = map
            .spawn(
                TribeId::Red,
                UnitKind::Brave,
                (AT.0.wrapping_add(30000), AT.1),
            )
            .id;
        map.unit_mut(victim).unwrap().seized_by(angel);
        map.apply_events(vec![WorldEvent::Damage {
            unit: victim,
            amount: u16::MAX,
            kind: DamageKind::Swamp,
            from: None,
        }]);
        map.run(Ticks::new(3));
        assert_eq!(
            angel_state(&map, angel).kills,
            1,
            "drowned after being dropped: still its kill, counted once"
        );
    }

    #[test]
    fn it_ends_at_its_last_allowed_kill() {
        let mut map = bare();
        let angel = spawn_angel(&mut map, TribeId::Blue, AT);
        let last = map.balance.angels.kill_count - 1;
        map.unit_mut(angel).unwrap().angel.as_mut().unwrap().kills = last;
        let victim = map
            .spawn(
                TribeId::Red,
                UnitKind::Brave,
                (AT.0.wrapping_add(2000), AT.1),
            )
            .id;
        assert!(until_grabbed(&mut map, victim));
        assert!(until_dead(&mut map, victim), "its last victim");
        map.tick();
        assert!(map.unit(angel).is_none(), "gone after its last kill");
    }

    #[test]
    fn an_angel_killed_in_a_fight_is_removed_and_its_victim_dropped_alive() {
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
        map.apply_events(vec![WorldEvent::Damage {
            unit: angel,
            amount: u16::MAX,
            kind: DamageKind::AngelOfDeath,
            from: None,
        }]);
        map.tick();
        assert!(map.unit(angel).is_none(), "removed, no corpse");
        let v = map.unit(victim).unwrap();
        assert!(
            v.is_alive() && v.motion.airborne(),
            "dropped, falling, alive"
        );
    }

    /// An angel held still (reeling) and an enemy firewarrior posted in a drum tower 6 cells off, alone on the map:
    /// out on the ground
    /// it would panic within `PANIC_RADIUS_CELLS`, past its own reach; in a tower it holds and reaches further.
    fn angel_and_firewarrior() -> (GameMap, UnitId, UnitId) {
        use crate::building::{Building, BuildingKind};
        let mut map = bare();
        let at = AT;
        let angel = spawn_angel(&mut map, TribeId::Red, at);
        map.unit_mut(angel).unwrap().action = Action::Fighting {
            rival: angel,
            stagger: Countdown::new(Ticks::new(5000)),
        };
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

    fn staggered(map: &GameMap, id: UnitId) -> bool {
        matches!(map.unit(id).unwrap().action, Action::Fighting { stagger, .. } if stagger.left() > Ticks::ZERO)
    }

    /// Two rival angels a little apart, `a` the stronger, run until their first clash.
    fn first_clash() -> (GameMap, UnitId, UnitId) {
        let mut map = bare();
        let a = spawn_angel(&mut map, TribeId::Blue, AT);
        let b = spawn_angel(
            &mut map,
            TribeId::Red,
            (AT.0.wrapping_add(FIGHT_RANGE as u16 / 2), AT.1),
        );
        map.unit_mut(b).unwrap().health = crate::health::Health::new(5_000, 10_000);
        for _ in 0..10 {
            map.tick();
            if health(&map, a) < 10_000 {
                return (map, a, b);
            }
        }
        panic!("never clashed");
    }

    #[test]
    fn two_rival_angels_clash_by_health_both_hurt_the_weaker_knocked_away_and_reeling() {
        let (map, a, b) = first_clash();
        let hit = 10_000 / FIGHT_DAMAGE_DIVISOR;
        assert_eq!(
            (health(&map, a), health(&map, b)),
            (10_000 - hit, 5_000 - hit),
            "both lose a quarter of the stronger's health"
        );
        assert!(staggered(&map, b), "the loser reels");
        assert!(!staggered(&map, a), "the winner doesn't");
        let (pa, pb) = (
            (map.unit(a).unwrap().x, map.unit(a).unwrap().z),
            (map.unit(b).unwrap().x, map.unit(b).unwrap().z),
        );
        assert!(
            torus_dist2(pa, pb) > (FIGHT_RANGE as i64).pow(2),
            "knocked out of range"
        );
    }

    #[test]
    fn the_winner_closes_in_again_and_strikes_the_reeling_loser_who_never_moves() {
        let (mut map, _, b) = first_clash();
        let at = (map.unit(b).unwrap().x, map.unit(b).unwrap().z);
        let before = health(&map, b);
        map.tick();
        assert_eq!(health(&map, b), before, "no clash from out of range");
        for _ in 0..20 {
            assert_eq!(
                (map.unit(b).unwrap().x, map.unit(b).unwrap().z),
                at,
                "the reeling loser never moves"
            );
            map.tick();
            if health(&map, b) < before {
                break;
            }
        }
        assert!(
            health(&map, b) < before,
            "struck again once the winner closed in"
        );
        assert!(
            FIGHT_STAGGER.get() > 20,
            "test setup: still reeling throughout"
        );
    }

    #[test]
    fn a_rival_that_dies_ends_the_fight() {
        let (mut map, a, b) = first_clash();
        map.apply_events(vec![WorldEvent::Damage {
            unit: b,
            amount: u16::MAX,
            kind: DamageKind::Blast,
            from: None,
        }]);
        map.tick();
        assert_eq!(map.unit(a).unwrap().action, Action::Hunting);
    }

    #[test]
    fn rival_angels_fight_to_the_death_the_weaker_dying() {
        let (mut map, a, b) = first_clash();
        for _ in 0..2000 {
            map.tick();
            if !map.unit(b).is_some_and(|u| u.is_alive()) {
                break;
            }
        }
        assert!(
            !map.unit(b).is_some_and(|u| u.is_alive()),
            "the weaker died"
        );
        assert!(map.unit(a).unwrap().is_alive(), "the stronger survived");
    }

    #[test]
    fn forces_eligible_enemies_within_reach_to_panic_every_tick_sparing_shamans_angels_and_allies()
    {
        let mut map = bare();
        let angel = spawn_angel(&mut map, TribeId::Blue, AT);
        let enemy = map.spawn(TribeId::Red, UnitKind::Brave, AT).id;
        let shaman = map.spawn(TribeId::Red, UnitKind::Shaman, AT).id;
        let own = map.spawn(TribeId::Blue, UnitKind::Brave, AT).id;
        map.tick();
        assert_eq!(map.unit(enemy).unwrap().action.name(), "Panicking");
        for id in [shaman, own, angel] {
            assert_ne!(map.unit(id).unwrap().action.name(), "Panicking", "{id:?}");
        }
        // A rival angel is immune to panic too (same exclusion as a shaman) — checked on its own: it is itself
        // processed every tick (kind regardless of action), and would otherwise legitimately panic `own` as
        // Red's own enemy, which this assertion isn't about.
        let rival = spawn_angel(&mut map, TribeId::Red, AT);
        map.tick();
        assert_ne!(map.unit(rival).unwrap().action.name(), "Panicking");
    }
}
