//! Unit sprite art: per kind, tribe, pose and view direction, a loop of RGBA frames anchored at
//! the feet. The shaman from the original animations when allowed (see docs/specs/animations.md),
//! everything else generated (`procedural`). Which frame to show is decided here from the simulated action.

use crate::sim_time::{SimNow, progress};
use game_core::idle;
use game_core::map::Lcg;
use game_core::time::{TICKS_PER_SECOND, Tick, Ticks};
use game_core::unit::{Action, UnitId, UnitKind};
use pop3_format::anim::{AnimBank, Outfit, SPRITE_FILE};
use pop3_format::catalog::{
    ARMS_UP_FRAME, OUTFIT_FIREWARRIOR, OUTFIT_PREACHER, OUTFIT_SPY, OUTFIT_WARRIOR, PersonAnim,
    ShamanAnim, TRIBES, WildmanAnim,
};
use pop3_format::{LevelError, Picture, SpriteBank, Theme};
use std::f32::consts::FRAC_PI_4;
use std::path::Path;

/// View directions: 0 faces the viewer, 2 screen right, 4 shows the back.
pub const DIRS: usize = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pose {
    Idle,
    Walk,
    Pray,
    Cast,
    Fall,
    Drown,
    /// Arms up, not moving: the target cannot be reached.
    Stranded,
    /// A brave cutting wood.
    Chop,
    /// A brave walking with a piece of wood.
    CarryWalk,
    /// A brave standing with a piece of wood.
    CarryIdle,
    /// A brave jumping to flatten a plan's ground.
    Jump,
    /// A brave hammering inside a building under construction.
    Hammer,
    /// Tumbling through the air, arms spread.
    Flung,
    /// Tumbling on the ground, falling down a slope.
    Tumble,
    /// Dead, its spirit rising from the body before it is gone.
    Spirit,
    /// Running in panic.
    Panic,
    /// A swinging blow in a fight, or a challenge's shove.
    Strike,
    /// A blow traded in a fight.
    Trade,
    /// A kick in a fight.
    Kick,
    /// Struck in a fight.
    Reel,
    /// Shoved away by a challenger.
    Shoved,
    /// Hacking at an enemy building.
    Hack,
    /// A firewarrior throwing fire.
    Throw,
    /// Sitting aboard a vehicle, pedalling it.
    Pedal,
    /// Sitting, listening to a preacher.
    Listen,
    /// Preaching to a sermon's listeners: a gesture with the free arm (original anim 22).
    Preach,
    /// A preacher raising its book as a round of its sermon starts (anim 20, once).
    PreachRaise,
    /// A preacher holding its book across the chest between gestures (anim 21).
    PreachHold,
    /// A preacher's other gesture, both arms up, the book held high (anim 23).
    PreachHigh,
    /// Struck by lightning, charred (combat.md "Firebolts"; `Unit::death_cause`).
    Carbonized,
    /// A challenge's waiting target hiding its eyes: one of 3 taunts (combat.md "Challenge").
    TauntHide,
    /// A challenge's waiting target waving an arm: one of 3 taunts.
    TauntWave,
    /// A challenge's waiting target crouching then punching: one of 3 taunts.
    TauntPunch,
    /// A wildman eating beside a tree (rev/people.md "Wildmen").
    Eat,
    /// A wildman drinking at the shore.
    Drink,
    /// Bored while standing: a brave scratches (`bored`).
    Scratch,
    /// Bored while standing: a warrior or a firewarrior does push-ups.
    Pushup,
    /// A spy crouched at a wall setting it on fire, firebrand in hand (arson.rs; original anim 17; our art: kneeling).
    SetFire,
    /// The winners' cheer, jumping for joy (our art only, `ours`).
    Victory,
    /// Reaching an arm towards the place it cannot get to (our art only).
    Unreachable,
    /// Aboard a balloon, pedalling backwards (our art only; `Pedal` in a boat).
    PedalBack,
    /// Shoved away: knocked onto its backside, once, then held (our art only).
    ShovedFall,
}

impl Pose {
    pub const ALL: [Pose; 42] = [
        Pose::Idle,
        Pose::Walk,
        Pose::Pray,
        Pose::Cast,
        Pose::Fall,
        Pose::Drown,
        Pose::Stranded,
        Pose::Chop,
        Pose::CarryWalk,
        Pose::CarryIdle,
        Pose::Jump,
        Pose::Hammer,
        Pose::Flung,
        Pose::Tumble,
        Pose::Spirit,
        Pose::Panic,
        Pose::Strike,
        Pose::Trade,
        Pose::Kick,
        Pose::Reel,
        Pose::Shoved,
        Pose::Hack,
        Pose::Throw,
        Pose::Pedal,
        Pose::Listen,
        Pose::Preach,
        Pose::PreachRaise,
        Pose::PreachHold,
        Pose::PreachHigh,
        Pose::Carbonized,
        Pose::TauntHide,
        Pose::TauntWave,
        Pose::TauntPunch,
        Pose::Eat,
        Pose::Drink,
        Pose::Scratch,
        Pose::Pushup,
        Pose::SetFire,
        Pose::Victory,
        Pose::Unreachable,
        Pose::PedalBack,
        Pose::ShovedFall,
    ];

    /// The pose drawn instead where a pose has no art of its own (wood poses: braves only). The one it names comes
    /// before it in `ALL`, so that `sheets::sheet_art` has filled it by then.
    pub fn fallback(self) -> Pose {
        match self {
            Pose::Chop | Pose::CarryIdle | Pose::Hammer => Pose::Idle,
            Pose::CarryWalk | Pose::Panic => Pose::Walk,
            Pose::Jump => Pose::Stranded,
            Pose::Flung | Pose::Tumble | Pose::Spirit => Pose::Fall,
            Pose::Strike | Pose::Trade | Pose::Kick | Pose::Reel | Pose::Hack => Pose::Idle,
            Pose::Throw => Pose::Cast,
            Pose::SetFire => Pose::Pray,
            Pose::Shoved => Pose::Fall,
            Pose::Pedal
            | Pose::Listen
            | Pose::Preach
            | Pose::PreachRaise
            | Pose::PreachHold
            | Pose::PreachHigh => Pose::Pray,
            Pose::Carbonized => Pose::Fall,
            Pose::TauntHide | Pose::TauntWave | Pose::TauntPunch => Pose::Idle,
            Pose::Eat | Pose::Drink => Pose::Idle,
            Pose::Scratch | Pose::Pushup => Pose::Idle,
            Pose::Victory => Pose::Stranded,
            Pose::Unreachable => Pose::Idle,
            Pose::PedalBack => Pose::Pedal,
            Pose::ShovedFall => Pose::Shoved,
            pose => pose,
        }
    }

    /// Only braves have original art for it (the wood poses, the taunt anims - unit-art.md).
    fn brave_only(self) -> bool {
        matches!(
            self,
            Pose::Chop
                | Pose::CarryWalk
                | Pose::CarryIdle
                | Pose::Hammer
                | Pose::TauntHide
                | Pose::TauntWave
                | Pose::TauntPunch
        )
    }

    /// Frames per second of looping poses.
    pub(super) fn fps(self) -> f32 {
        match self {
            Pose::Walk | Pose::CarryWalk | Pose::Pedal | Pose::PedalBack => 10.0,
            Pose::Panic | Pose::Victory => 12.0,
            Pose::Drown | Pose::Flung | Pose::Tumble => 8.0,
            Pose::Pray
            | Pose::Preach
            | Pose::PreachRaise
            | Pose::PreachHold
            | Pose::PreachHigh
            | Pose::Stranded
            | Pose::Unreachable => 4.0,
            Pose::Scratch | Pose::Pushup => 12.0,
            _ => 6.0,
        }
    }

    fn original(self) -> ShamanAnim {
        match self {
            Pose::Idle | Pose::Stranded | Pose::Chop | Pose::CarryIdle | Pose::Hammer => {
                ShamanAnim::Idle
            }
            Pose::Walk | Pose::CarryWalk | Pose::Panic | Pose::Drown => ShamanAnim::Walk,
            Pose::Pray
            | Pose::Pedal
            | Pose::Listen
            | Pose::Preach
            | Pose::PreachRaise
            | Pose::PreachHold
            | Pose::PreachHigh => ShamanAnim::Kneel,
            Pose::Cast | Pose::Jump => ShamanAnim::Cast,
            Pose::Fall | Pose::Spirit => ShamanAnim::Fall,
            Pose::Flung => ShamanAnim::Flying,
            Pose::Tumble => ShamanAnim::Tumble,
            Pose::Strike | Pose::Trade => ShamanAnim::Strike,
            Pose::Kick => ShamanAnim::Kick,
            Pose::Reel | Pose::Shoved | Pose::Hack | Pose::Carbonized => ShamanAnim::Idle,
            Pose::Throw | Pose::SetFire => ShamanAnim::Cast,
            // She has no art of her own for these brave-only anims (unit-art.md): `pose_of` never actually
            // puts her in one, but every pose still needs a loop to build (`Originals::art`'s own check).
            Pose::TauntHide | Pose::TauntWave | Pose::TauntPunch => ShamanAnim::Idle,
            // Never actually shown for her either (wildman-only, `pose_of`): exhaustiveness only.
            Pose::Eat | Pose::Drink => ShamanAnim::Idle,
            // Never actually shown for her either (follower-kind-specific, `bored`): exhaustiveness only.
            Pose::Scratch | Pose::Pushup => ShamanAnim::Idle,
            // Our art's own poses: never asked of the original's.
            Pose::Victory | Pose::Unreachable | Pose::PedalBack | Pose::ShovedFall => {
                self.fallback().original()
            }
        }
    }
}

/// The pose for a stance in a melee.
fn melee_pose(stance: game_core::melee::Stance, airborne: bool) -> Pose {
    use game_core::combat::Blow;
    use game_core::melee::Stance;
    match stance {
        Stance::ToPlace => Pose::Walk,
        Stance::OnGuard => Pose::Idle,
        Stance::Striking {
            blow: Blow::Knock, ..
        } => Pose::Strike,
        Stance::Striking {
            blow: Blow::Trade, ..
        } => Pose::Trade,
        Stance::Striking {
            blow: Blow::Clean, ..
        } => Pose::Kick,
        Stance::Reeling { .. } => Pose::Reel,
        Stance::Staggering if airborne => Pose::Flung,
        Stance::Staggering => Pose::Walk,
    }
}

/// The pose for a part in a challenge.
fn challenge_pose(role: game_core::challenge::Role, carrying: bool) -> Pose {
    use game_core::challenge::Role;
    match role {
        Role::Waiting if carrying => Pose::CarryIdle,
        Role::Waiting => Pose::Idle,
        Role::Charging { .. } if carrying => Pose::CarryWalk,
        Role::Charging { .. } => Pose::Walk,
        Role::Shoving { .. } => Pose::Strike,
        Role::Shoved | Role::Carried { .. } => Pose::Shoved,
    }
}

/// How long a taunt (combat.md "Challenge") holds its pose once it fires: a guess, roughly the length
/// of the shortest of the 3 original anims (animations.md 48-50) at an ordinary 6 fps.
pub(super) const TAUNT_DISPLAY: Ticks = Ticks::new(12);

/// The pose of a `kind` struck by lightning `turns` ago: carbonized for one turn before the strike's blast tumbles it,
/// but for a shaman, walking then, and a wildman, standing (rev/fire.md "Lightning, from cast to corpse").
fn struck_pose(kind: UnitKind, turns: Ticks) -> Option<Pose> {
    match (turns.get(), kind) {
        (0 | 1, _) | (2, UnitKind::Wildman) => Some(Pose::Idle),
        (2, UnitKind::Shaman) => Some(Pose::Walk),
        (2, _) => Some(Pose::Carbonized),
        _ => None,
    }
}

/// The pose `u` is drawn in: aboard a vehicle and idle or waiting to throw, pedalling it; struck by
/// lightning (`struck_pose`); waiting in a challenge and recently taunted, one of 3;
/// else by its action (`pose_for`). `kind`: the kind it is shown as (`Unit::shown_kind`), for its bored pose.
/// `now`: the drawn moment, for the taunt's own short display window.
pub fn pose_of(u: &game_core::unit::Unit, kind: UnitKind, now: Tick) -> Pose {
    if u.spirit_out().is_some() {
        return Pose::Spirit;
    }
    if u.aboard.is_some() && matches!(u.action, Action::Idle | Action::Attacking { .. }) {
        return Pose::Pedal;
    }
    if let Action::Queuing { at, .. } = u.action
        && (u.x, u.z) != at
    {
        return if u.carrying > 0 {
            Pose::CarryWalk
        } else {
            Pose::Walk
        };
    }
    if matches!(u.action, Action::Attacking { .. } | Action::Guarding { .. }) && u.stood_still() {
        return if u.carrying > 0 {
            Pose::CarryIdle
        } else {
            Pose::Idle
        };
    }
    if let Some(pose) = u.struck_for().and_then(|t| struck_pose(kind, t)) {
        return pose;
    }
    if let Action::Challenge {
        role: game_core::challenge::Role::Waiting,
        ..
    } = u.action
        && let Some((at, variant)) = u.taunted()
        && (0..TAUNT_DISPLAY.get() as i32).contains(&now.since(at))
    {
        return [Pose::TauntHide, Pose::TauntWave, Pose::TauntPunch][variant as usize % 3];
    }
    if let Action::Preaching(pulpit) = u.action {
        return sermon_pose(&pulpit, now).0;
    }
    if u.action == Action::Idle
        && let Some(b) = bored(kind, u.id, now)
    {
        return b.pose;
    }
    pose_for(&u.action, u.carrying > 0, u.motion.airborne())
}

/// Turns the book's raise (anim 20) and each gesture (22, 23) take, one turn a frame [guess: the frame rate is not
/// traced; the frame counts are the sprite runs of animations.md "`HSPR0-0.DAT` by index", by eye].
pub const PREACH_RAISE_TURNS: u32 = 11;
pub const PREACH_GESTURE_TURNS: u32 = 11;
pub const PREACH_HIGH_TURNS: u32 = 8;

/// A preacher's pose at `now` in its sermon (combat.md "Sermon", rev/preach.md "Sermon and wildmen timings"):
/// the book raised as its round starts, then held across the chest, a gesture played once from its start; and how
/// many turns into a one-shot pose (raise, gesture) it is.
pub fn sermon_pose(pulpit: &game_core::sermon::Pulpit, now: Tick) -> (Pose, u32) {
    let into = pulpit.into_round(now);
    if into < PREACH_RAISE_TURNS {
        return (Pose::PreachRaise, into);
    }
    if let Some((gesture, at, _)) = pulpit.gesture {
        let (pose, length) = match gesture {
            game_core::sermon::Gesture::First => (Pose::Preach, PREACH_GESTURE_TURNS),
            game_core::sermon::Gesture::Second => (Pose::PreachHigh, PREACH_HIGH_TURNS),
        };
        let since = now.since(at);
        if (0..length as i32).contains(&since) {
            return (pose, since as u32);
        }
    }
    (Pose::PreachHold, 0)
}

/// A bored pose under way: which, and how many ticks into it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bored {
    pub pose: Pose,
    pub elapsed: u32,
}

impl Bored {
    /// The frame it shows: one loop of the animation, not repeated.
    pub fn frame(self, kind: UnitKind) -> usize {
        (self.elapsed / turns_per_frame(kind)) as usize
    }
}

/// Turns per frame of an animation played once: 2 for a firewarrior, 1 for the others ("Bored poses").
fn turns_per_frame(kind: UnitKind) -> u32 {
    if kind == UnitKind::Firewarrior { 2 } else { 1 }
}

/// The bored pose for `kind` and how long it lasts (ticks): one loop of its animation, cut by the
/// original's timer of anim 89's 12 frames x turns per frame + 1 ("Bored poses"). A brave scratches (89, 12 frames), a
/// warrior (91) or a firewarrior (90) does push-ups (14 frames). The spy has none: its juggling (92) is never played
/// by the original.
fn bored_pose(kind: UnitKind) -> Option<(Pose, u32)> {
    let timer = |frames: u32| (frames * turns_per_frame(kind)).min(12 * turns_per_frame(kind) + 1);
    match kind {
        UnitKind::Brave => Some((Pose::Scratch, timer(12))),
        UnitKind::Warrior | UnitKind::Firewarrior => Some((Pose::Pushup, timer(14))),
        _ => None,
    }
}

/// The bored pose a standing `kind` plays at `now`, if any: the roll of its last standing check
/// (`game_core::idle::roll`, the same the simulation's shuffle reads), the pose played once from there.
pub fn bored(kind: UnitKind, id: UnitId, now: Tick) -> Option<Bored> {
    let (pose, length) = bored_pose(kind)?;
    let check = idle::last_check(id, now);
    let elapsed = now.since(check) as u32;
    (elapsed < length && idle::roll(id, check) == Some(idle::Fidget::Bored))
        .then_some(Bored { pose, elapsed })
}

/// The frame of `Pose::Jump` a guard shows as the dance goes round its post's ring, `danced` turns after its go
/// (`GameMap::guard_dance`): the jump once, a firewarrior's half as fast; none for a wood carrier nor the shaman, who just
/// stand (rev/orders.md "Guard posts (the camp fire)" [exe]).
pub fn dance_frame(kind: UnitKind, carrying: bool, danced: Option<u8>) -> Option<usize> {
    const FRAMES: usize = 4;
    if carrying || kind == UnitKind::Shaman {
        return None;
    }
    let frame = danced? as usize / turns_per_frame(kind) as usize;
    (frame < FRAMES).then_some(frame)
}

/// The pose for an action; `carrying` wood changes standing and walking, `airborne` (lift above
/// the ground) tumbling.
pub fn pose_for(action: &Action, carrying: bool, airborne: bool) -> Pose {
    match action {
        Action::Idle
        | Action::Landing
        | Action::AroundFire {
            stepping: false, ..
        } if carrying => Pose::CarryIdle,
        Action::Idle
        | Action::Landing
        | Action::AroundFire {
            stepping: false, ..
        } => Pose::Idle,
        Action::Walking { .. }
        | Action::Scattering { .. }
        | Action::AroundFire { stepping: true, .. }
        | Action::Attacking { .. }
        | Action::Guarding { .. }
            if carrying =>
        {
            Pose::CarryWalk
        }
        Action::Walking { .. }
        | Action::Scattering { .. }
        | Action::AroundFire { stepping: true, .. }
        | Action::Entering { .. }
        | Action::Attacking { .. }
        | Action::BreakingIn { .. }
        | Action::Guarding { .. } => Pose::Walk,
        Action::Panicking { .. } => Pose::Panic,
        // No burning pose traced or drawn yet (unit-art.md): Panic's own stands in, since OnFire reuses its movement.
        Action::OnFire { .. } => Pose::Panic,
        Action::Hacking { .. } => Pose::Hack,
        Action::Throwing { .. } => Pose::Throw,
        Action::Arson { .. } | Action::TreeArson { .. } => Pose::SetFire,
        Action::Listening { .. } => Pose::Listen,
        Action::Queuing { .. } if carrying => Pose::CarryIdle,
        Action::Queuing { .. } => Pose::Idle,
        Action::Preaching(_) => Pose::Preach,
        Action::Challenge { role, .. } => challenge_pose(*role, carrying),
        Action::Melee { stance, .. } => melee_pose(*stance, airborne),
        Action::Chopping { .. } | Action::PickingUpWood { .. } => Pose::Chop,
        // Holding the wood he brought to a building.
        Action::Building { .. } if carrying => Pose::CarryIdle,
        Action::Building { .. } | Action::Hammering => Pose::Hammer,
        Action::Flattening { .. } | Action::Boarding { .. } | Action::Alighting { .. } => {
            Pose::Jump
        }
        Action::Holding { .. } => Pose::CarryIdle,
        // Nothing special to show for it, as the original (rev/spell-art.md "Poses, invisibility, cursors and spell
        // art"); `Pose::Stranded` is the cheer of a won match (`UnitSprites::frame_for`), our art's own pose for this is
        // `Pose::Unreachable` (`ours::pose`).
        Action::Stranded { .. } if carrying => Pose::CarryIdle,
        Action::Stranded { .. } => Pose::Idle,
        Action::Worshipping { .. } => Pose::Pray,
        Action::Casting { .. } => Pose::Cast,
        // The build/rebuild ritual (rev/worship.md "Build/rebuild ritual"): standing through the
        // settle/face-the-site wait and the ground levelling, firing the pillars' own shots as a cast -
        // no sprite traced for this ritual specifically, `[ours]`.
        Action::BuildingSite(game_core::site::SiteBuildState::Firing { .. }) => Pose::Cast,
        Action::BuildingSite(_) => Pose::Idle,
        Action::Drowning { .. } => Pose::Drown,
        Action::Tumbling if airborne => Pose::Flung,
        Action::Whirled { .. } => Pose::Flung,
        Action::Tumbling => Pose::Tumble,
        Action::Imprisoned {
            pace: game_core::worship::Pace::Strolling(_),
        }
        | Action::Freed { door: Some(_), .. } => Pose::Walk,
        Action::Imprisoned { .. } | Action::Freed { .. } => Pose::Idle,
        Action::Dying { .. } | Action::Dead { .. } => Pose::Fall,
        // The calm spirit (most deaths) shows the body lying, the fall's last frame (VSTART 38, the shaman's 85); the
        // climbing one (a wildman always, anyone dying where they could drown) its own pose (rev/people.md
        // "Death and the spirit rise").
        Action::Spirit {
            climbing: false, ..
        } => Pose::Fall,
        Action::Spirit { climbing: true, .. } => Pose::Spirit,
        Action::Grazing { drink: false, .. } => Pose::Eat,
        Action::Grazing { drink: true, .. } => Pose::Drink,
        // An Angel of Death is never drawn (no sprite of its own yet, docs/todo/spells.md "Angel of Death"), so its own 4
        // states never reach here in practice; its grabbed victim has no dedicated "held" pose either (the
        // trace: "it sets no pose of any kind on the victim") — `[ours]`, Idle stands in for both.
        Action::Hunting
        | Action::Closing { .. }
        | Action::Carrying { .. }
        | Action::Grabbed { .. } => Pose::Idle,
    }
}

/// RGBA pixels with the feet at `origin` (pixels from the top-left corner), `scale` pixels per base
/// pixel (1 for pixel art, upscaled when uploaded; more for detailed art, drawn as is).
#[derive(Clone, Debug, PartialEq)]
pub struct Frame {
    pub width: usize,
    pub height: usize,
    pub origin: (usize, usize),
    pub rgba: Vec<u8>,
    pub scale: usize,
}

/// `poses[pose as usize][dir]`: the frame loop for that pose seen from that direction.
#[derive(Clone, Debug, Default)]
pub struct TribeArt {
    pub poses: Vec<Vec<Vec<Frame>>>,
}

impl TribeArt {
    pub fn frames(&self, pose: Pose, dir: usize) -> &[Frame] {
        self.poses
            .get(pose as usize)
            .and_then(|d| d.get(dir % DIRS))
            .map_or(&[], Vec::as_slice)
    }
}

/// Which of the 8 drawn directions shows a unit with heading `facing` (eighths of a turn in the game's
/// frame, 0 = +z, 2 = +x) to a camera at render `yaw` (the eye sits towards `(sin yaw, cos yaw)`). The
/// game's +z is drawn towards -z (`game_frame`): the heading's render angle is π minus its game angle.
pub fn sprite_dir(facing: u8, yaw: f32) -> usize {
    turned_dir(facing as f32, yaw)
}

/// `sprite_dir` for a facing between the eight (in eighths of a turn).
fn turned_dir(facing: f32, yaw: f32) -> usize {
    let a = std::f32::consts::PI - facing * FRAC_PI_4 - yaw;
    ((a / FRAC_PI_4).round() as i32).rem_euclid(DIRS as i32) as usize
}

/// A wildman's climbing spirit spins this much a turn, out of 2048 (rev/people.md "Death and the spirit rise").
pub const WILD_SPIRIT_SPIN: f32 = 91.0;

/// A thrown person spins this much a turn in the air, out of 2048 (rev/people.md "Person physics").
pub const FLUNG_SPIN: f32 = 147.0;

/// The drawn direction of a person thrown in the air at `now`, spinning from its `facing`.
pub fn spun_dir(facing: u8, now: Tick, yaw: f32) -> usize {
    let turned = now.to_wire() % 2048 * FLUNG_SPIN as u32 % 2048;
    turned_dir(facing as f32 + turned as f32 * DIRS as f32 / 2048.0, yaw)
}

/// The drawn direction of a unit of kind `kind` doing `action` (`sprite_dir`), but for a drowning one, always facing
/// the camera (rev/people.md "Drowning splash": turned every turn to face its tribe's camera, here the
/// player's own), and a wildman's climbing spirit spinning `WILD_SPIRIT_SPIN` a turn from its facing.
pub fn shown_dir(kind: UnitKind, action: &Action, facing: u8, yaw: f32) -> usize {
    match action {
        Action::Drowning { .. } => FRONT,
        Action::Spirit {
            left,
            climbing: true,
        } if kind == UnitKind::Wildman => turned_dir(
            facing as f32 + left.done().get() as f32 * WILD_SPIRIT_SPIN * DIRS as f32 / 2048.0,
            yaw,
        ),
        _ => sprite_dir(facing, yaw),
    }
}

/// The drawn direction facing the camera (`sprite_dir`).
pub const FRONT: usize = 0;

/// Frame to show: timed actions play once in step with the simulation (`alpha` = fraction of
/// the current tick), the fall and the spirit after it hold the lying frame (second to last,
/// unit-art.md "Death last frame": the transformation finished during the fall, so the spirit
/// (calm or climbing) never replays it - it only ever rises or sinks, never animates again);
/// others loop on the drawn moment `now` (a loop of `frames` seconds holds whole loops at any fps).
/// Anim 17's crouched frames (holding the flame out), looped once down: 0-4 strike a light standing and bend
/// down, 11 stands back up (never shown: the spy stays crouched to the end of its order).
pub const SET_FIRE_CROUCHED: std::ops::Range<usize> = 5..11;

/// The frame of anim 17 at arson `stage`: bending down over the aim (`bending`, its frame of 0-4 by the stage's
/// progress), then the crouched frames looping.
pub fn set_fire_frame(stage: game_core::arson::Stage, bending: usize, now: SimNow) -> usize {
    match stage {
        game_core::arson::Stage::Aim => bending,
        _ => {
            let n = SET_FIRE_CROUCHED.len();
            SET_FIRE_CROUCHED.start
                + (now.secs_in(Tick::ZERO, Ticks::secs(n as u32)) * Pose::SetFire.fps()) as usize
                    % n
        }
    }
}

/// Turns into the current hammer swing `elapsed` turns into a building stint, for a brave of `id`
/// (rev/buildings.md "The hammering pose" [exe]): one swing of the axe (anim 11) every `16 + rand & 15` turns,
/// each cycle's length seeded by the id and the cycle.
pub fn hammer_turn(elapsed: u32, id: u32) -> u32 {
    let (mut t, mut n) = (elapsed, 0u32);
    loop {
        let period = HAMMER_EVERY
            + Lcg(id.wrapping_mul(2_654_435_761) ^ n.wrapping_mul(0x85EB_CA6B)).next_u32()
                % HAMMER_SPREAD;
        if t < period {
            return t;
        }
        (t, n) = (t - period, n + 1);
    }
}

/// The hammer pose's frame (of `frames`) `turn` turns into its swing (`hammer_turn`): the swing once, at the pose's
/// rate, then still on its first frame until the next.
pub fn hammer_frame(frames: usize, turn: u32) -> usize {
    let per_frame = (TICKS_PER_SECOND as f32 / Pose::Hammer.fps())
        .round()
        .max(1.0) as u32;
    let k = (turn / per_frame) as usize;
    if k < frames { k } else { 0 }
}

/// A building brave swings its axe once every `HAMMER_EVERY` to `HAMMER_EVERY + HAMMER_SPREAD - 1` turns [exe].
pub const HAMMER_EVERY: u32 = 16;
pub const HAMMER_SPREAD: u32 = 16;

pub fn frame_index(pose: Pose, frames: usize, action: &Action, now: SimNow, alpha: f32) -> usize {
    if frames == 0 {
        return 0;
    }
    let lying = frames.saturating_sub(2);
    let done = |n: usize| {
        action
            .countdown()
            .map_or(0, |c| ((progress(c, alpha) * n as f32) as usize).min(n - 1))
    };
    match action {
        Action::Arson { stage, .. } | Action::TreeArson { stage, .. }
            if pose == Pose::SetFire && frames > SET_FIRE_CROUCHED.end =>
        {
            set_fire_frame(*stage, done(SET_FIRE_CROUCHED.start), now)
        }
        Action::Casting { .. }
        | Action::Flattening { .. }
        | Action::Throwing { .. }
        | Action::Challenge { .. }
        | Action::Melee { .. }
        | Action::Listening { .. }
            if action.countdown().is_some() =>
        {
            done(frames)
        }
        Action::Dying { fell: false, .. } => done(lying + 1),
        Action::Dying { fell: true, .. } | Action::Spirit { .. } | Action::Dead { .. } => lying,
        Action::Preaching(pulpit) if pose != Pose::PreachHold => {
            (sermon_pose(pulpit, now.tick).1 as usize).min(frames - 1)
        }
        _ => (now.secs_in(Tick::ZERO, Ticks::secs(frames as u32)) * pose.fps()) as usize % frames,
    }
}

/// Scale2x (EPX) pixel-art upscale: doubles the size, rounding diagonal staircases instead of
/// making blocks. Origin doubles too.
pub fn scale2x(f: &Frame) -> Frame {
    let (w, h) = (f.width as i32, f.height as i32);
    let px = |x: i32, y: i32| -> [u8; 4] {
        if (0..w).contains(&x) && (0..h).contains(&y) {
            let i = (y * w + x) as usize * 4;
            [f.rgba[i], f.rgba[i + 1], f.rgba[i + 2], f.rgba[i + 3]]
        } else {
            [0; 4]
        }
    };
    let (w2, h2) = (f.width * 2, f.height * 2);
    let mut rgba = vec![0u8; w2 * h2 * 4];
    for y in 0..h {
        for x in 0..w {
            let (p, a, b, c, d) = (
                px(x, y),
                px(x, y - 1),
                px(x + 1, y),
                px(x - 1, y),
                px(x, y + 1),
            );
            let pick = |n1: [u8; 4], n2: [u8; 4], o1: [u8; 4], o2: [u8; 4]| {
                if n1 == n2 && n1 != o1 && n2 != o2 {
                    n1
                } else {
                    p
                }
            };
            let out = [
                pick(c, a, d, b),
                pick(a, b, c, d),
                pick(d, c, b, a),
                pick(b, d, a, c),
            ];
            for (k, v) in out.iter().enumerate() {
                let (ox, oy) = (x as usize * 2 + k % 2, y as usize * 2 + k / 2);
                rgba[(oy * w2 + ox) * 4..][..4].copy_from_slice(v);
            }
        }
    }
    Frame {
        width: w2,
        height: h2,
        origin: (f.origin.0 * 2, f.origin.1 * 2),
        rgba,
        scale: f.scale * 2,
    }
}

/// Give transparent pixels the colour of an opaque neighbour (alpha stays 0), so linear
/// filtering does not darken the edges.
pub fn bleed_edges(f: &mut Frame) {
    let (w, h) = (f.width, f.height);
    let src = f.rgba.clone();
    for y in 0..h {
        for x in 0..w {
            let i = (y * w + x) * 4;
            if src[i + 3] != 0 {
                continue;
            }
            let near = [
                (x.wrapping_sub(1), y),
                (x + 1, y),
                (x, y.wrapping_sub(1)),
                (x, y + 1),
            ];
            if let Some(j) = near
                .iter()
                .filter(|&&(nx, ny)| nx < w && ny < h)
                .map(|&(nx, ny)| (ny * w + nx) * 4)
                .find(|&j| src[j + 3] != 0)
            {
                f.rgba[i..i + 3].copy_from_slice(&src[j..j + 3]);
            }
        }
    }
}

pub fn picture_frame(p: &Picture, palette: &[[u8; 3]]) -> Frame {
    let rgba = p
        .sprite
        .pixels
        .iter()
        .flat_map(|px| match px.and_then(|i| palette.get(i as usize)) {
            Some(&[r, g, b]) => [r, g, b, 255],
            None => [0, 0, 0, 0],
        })
        .collect();
    Frame {
        width: p.sprite.width,
        height: p.sprite.height,
        origin: p.origin,
        rgba,
        scale: 1,
    }
}

/// A blended sprite (`pop3_format::blend`): each pixel's RGBA from the theme's alpha table
/// (`AlphaTable::rgba`), so it is blended over whatever is behind it instead of drawn as colours.
pub fn alpha_picture_frame(p: &Picture, rgba: &[[u8; 4]; 256]) -> Frame {
    let rgba = p
        .sprite
        .pixels
        .iter()
        .flat_map(|px| px.map_or([0, 0, 0, 0], |i| rgba[i as usize]))
        .collect();
    Frame {
        width: p.sprite.width,
        height: p.sprite.height,
        origin: p.origin,
        rgba,
        scale: 1,
    }
}

/// Whether a frame has see-through pixels that are not fully transparent (drawn blended).
pub fn has_partial_alpha(f: &Frame) -> bool {
    f.rgba
        .as_chunks::<4>()
        .0
        .iter()
        .any(|px| px[3] != 0 && px[3] != 255)
}

/// Which original animation shows `kind` in `pose` for `tribe`, with which outfit layer, and
/// which single frame to hold if any. The shaman has an animation per tribe; the others are
/// coloured by layers (docs/specs/animations.md).
pub fn original_anim(
    kind: UnitKind,
    pose: Pose,
    tribe: u8,
) -> (usize, Option<Outfit>, Option<usize>) {
    // Our art's own poses are never asked of the original's: what they fall back on, to have a loop for each.
    let pose = match pose {
        Pose::Victory | Pose::Unreachable | Pose::PedalBack | Pose::ShovedFall => pose.fallback(),
        pose => pose,
    };
    match kind {
        UnitKind::Shaman => (pose.original().anim(tribe), None, None),
        UnitKind::Wildman => {
            let anim = match pose {
                Pose::Idle
                | Pose::Cast
                | Pose::Stranded
                | Pose::Chop
                | Pose::CarryIdle
                | Pose::Jump
                | Pose::Carbonized
                | Pose::Hammer => WildmanAnim::Stand,
                Pose::Walk | Pose::CarryWalk | Pose::Panic | Pose::Drown => WildmanAnim::Walk,
                Pose::Pray
                | Pose::Pedal
                | Pose::Listen
                | Pose::Preach
                | Pose::PreachRaise
                | Pose::PreachHold
                | Pose::PreachHigh => WildmanAnim::Sit,
                Pose::Fall | Pose::Tumble => WildmanAnim::Tumble,
                // Its death is the spirit's climbing pose, VSTART 31 (rev/spell-art.md "Poses, invisibility,
                // cursors and spell art"), turned by `shown_dir` as it climbs.
                Pose::Flung | Pose::Shoved | Pose::Spirit => WildmanAnim::Flung,
                Pose::Strike
                | Pose::Trade
                | Pose::Kick
                | Pose::Reel
                | Pose::Hack
                | Pose::Throw
                | Pose::SetFire => WildmanAnim::Stand,
                Pose::TauntHide | Pose::TauntWave | Pose::TauntPunch => WildmanAnim::Stand,
                Pose::Eat => WildmanAnim::Eat,
                Pose::Drink => WildmanAnim::Drink,
                // Never actually shown for a wildman (follower-kind-specific, `bored`): exhaustiveness only.
                Pose::Scratch | Pose::Pushup => WildmanAnim::Stand,
                Pose::Victory | Pose::Unreachable | Pose::PedalBack | Pose::ShovedFall => {
                    unreachable!("replaced above")
                }
            };
            (anim.anim(), None, None)
        }
        _ => {
            let outfit = match kind {
                UnitKind::Warrior => Some(OUTFIT_WARRIOR),
                UnitKind::Firewarrior => Some(OUTFIT_FIREWARRIOR),
                UnitKind::Spy => Some(OUTFIT_SPY),
                UnitKind::Preacher => Some(OUTFIT_PREACHER),
                _ => None,
            };
            let pose = if kind == UnitKind::Brave || !pose.brave_only() {
                pose
            } else {
                pose.fallback()
            };
            let anim = match pose {
                Pose::Idle | Pose::Cast => PersonAnim::Stand,
                Pose::Walk => PersonAnim::Walk,
                Pose::Panic | Pose::Drown => PersonAnim::RunAway,
                Pose::Pray => PersonAnim::Kneel,
                Pose::Fall => PersonAnim::Fall,
                Pose::Spirit => PersonAnim::Drown,
                Pose::Flung => PersonAnim::Flung,
                Pose::Tumble => PersonAnim::Tumble,
                Pose::Stranded => PersonAnim::ArmsUp,
                Pose::Chop => PersonAnim::Chop,
                Pose::CarryWalk => PersonAnim::CarryWalk,
                Pose::CarryIdle => PersonAnim::CarryStand,
                Pose::Jump => PersonAnim::ArmsUp,
                // The original's hammering is the axe swing itself (rev/buildings.md "The hammering pose").
                Pose::Hammer => PersonAnim::Chop,
                Pose::Strike => PersonAnim::Strike,
                Pose::Trade => PersonAnim::Trade,
                Pose::Kick => PersonAnim::Kick,
                Pose::Reel => PersonAnim::Hit,
                Pose::Shoved => PersonAnim::Shoved,
                Pose::Hack => PersonAnim::Chop,
                Pose::Throw => PersonAnim::Throw,
                // Anim 17 (animations.md): the spy's outfit, or plain for a spy other tribes see as a brave.
                Pose::SetFire
                    if matches!(
                        kind,
                        UnitKind::Spy | UnitKind::Firewarrior | UnitKind::Brave
                    ) =>
                {
                    PersonAnim::SetFire
                }
                Pose::SetFire => PersonAnim::Throw,
                Pose::Pedal => PersonAnim::Pedal,
                Pose::Listen => PersonAnim::Listen,
                Pose::Preach => PersonAnim::Preach,
                Pose::PreachRaise => PersonAnim::PreachRaise,
                Pose::PreachHold => PersonAnim::PreachHold,
                Pose::PreachHigh => PersonAnim::PreachHigh,
                Pose::Carbonized => PersonAnim::Carbonized,
                Pose::TauntHide => PersonAnim::TauntHide,
                Pose::TauntWave => PersonAnim::TauntWave,
                Pose::TauntPunch => PersonAnim::TauntPunch,
                // Wildman-only (`pose_of`): never actually shown for any other kind.
                Pose::Eat | Pose::Drink => PersonAnim::Stand,
                Pose::Scratch => PersonAnim::Scratch,
                Pose::Pushup if kind == UnitKind::Warrior => PersonAnim::PushupHeadband,
                Pose::Pushup => PersonAnim::Pushup,
                Pose::Victory | Pose::Unreachable | Pose::PedalBack | Pose::ShovedFall => {
                    unreachable!("replaced above")
                }
            };
            (
                anim.anim(),
                outfit,
                (pose == Pose::Stranded).then_some(ARMS_UP_FRAME),
            )
        }
    }
}

/// The original person animations and sprites (palette `pal0-0`), loaded once.
pub struct Originals {
    bank: AnimBank,
    sprites: SpriteBank,
    palette: Vec<[u8; 3]>,
}

impl Originals {
    pub fn load(data_dir: &Path) -> Result<Self, String> {
        let err = |e: LevelError| e.to_string();
        Ok(Originals {
            bank: AnimBank::load(data_dir).map_err(err)?,
            sprites: SpriteBank::load(data_dir, SPRITE_FILE).map_err(err)?,
            palette: Theme::load(data_dir, 0).map_err(err)?.palette,
        })
    }

    /// Every tribe's art for a unit kind.
    pub fn art(&self, kind: UnitKind) -> Result<Vec<TribeArt>, String> {
        let bank = &self.bank;
        let art = (0..TRIBES)
            .map(|tribe| TribeArt {
                poses: Pose::ALL
                    .iter()
                    .map(|&pose| {
                        let (anim, outfit, held) = original_anim(kind, pose, tribe);
                        let layer_tribe = if matches!(kind, UnitKind::Shaman | UnitKind::Wildman) {
                            0
                        } else {
                            tribe
                        };
                        (0..DIRS)
                            .map(|dir| {
                                let mirrored = bank.start(anim, dir).is_some_and(|s| s.mirrored);
                                let frames = bank.frame_loop(anim, dir);
                                let frames = match held {
                                    Some(i) => frames.get(i).map_or(&[][..], std::slice::from_ref),
                                    None => &frames[..],
                                };
                                frames
                                    .iter()
                                    .map(|&f| {
                                        picture_frame(
                                            &bank.compose_as(
                                                &self.sprites,
                                                f,
                                                mirrored,
                                                layer_tribe,
                                                outfit,
                                            ),
                                            &self.palette,
                                        )
                                    })
                                    .collect()
                            })
                            .collect()
                    })
                    .collect(),
            })
            .collect::<Vec<_>>();
        let complete = art.iter().all(|t| {
            Pose::ALL
                .iter()
                .all(|&p| (0..DIRS).all(|d| !t.frames(p, d).is_empty()))
        });
        if complete {
            Ok(art)
        } else {
            Err(format!(
                "{kind:?} animations missing ({} in the file)",
                bank.starts.len()
            ))
        }
    }
}

pub fn generated_art(kind: UnitKind) -> Vec<TribeArt> {
    (0..TRIBES)
        .map(|tribe| TribeArt {
            poses: Pose::ALL
                .iter()
                .map(|&pose| {
                    (0..DIRS)
                        .map(|dir| super::procedural::frames(kind, tribe, pose, dir))
                        .collect()
                })
                .collect(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The drawn moment `secs` into the game.
    fn at(secs: f32) -> SimNow {
        let ticks = secs * game_core::time::TICKS_PER_SECOND as f32;
        SimNow {
            tick: Tick::from_wire(ticks as u32),
            frac: ticks.fract(),
        }
    }

    #[test]
    fn setting_fire_bends_down_once_then_stays_crouched_never_standing_up() {
        use game_core::arson::Stage;
        let at = |n: u32| SimNow {
            tick: Tick::from_wire(n),
            frac: 0.0,
        };
        assert_eq!(set_fire_frame(Stage::Aim, 3, at(0)), 3);
        for stage in [Stage::Windup, Stage::Flight, Stage::Withdraw] {
            assert!((0..200).all(|n| SET_FIRE_CROUCHED.contains(&set_fire_frame(stage, 0, at(n)))));
        }
        assert!(
            !SET_FIRE_CROUCHED.contains(&11),
            "the frame standing back up"
        );
    }

    #[test]
    fn alpha_sprites_keep_their_strength() {
        let mut lut = [[0u8; 4]; 256];
        lut[0x18] = [10, 20, 30, 136];
        let sprite = pop3_format::Sprite {
            width: 2,
            height: 1,
            pixels: vec![Some(0x18), None],
        };
        let f = alpha_picture_frame(
            &Picture {
                sprite,
                origin: (1, 0),
            },
            &lut,
        );
        assert_eq!(f.rgba, vec![10, 20, 30, 136, 0, 0, 0, 0]);
        assert!(has_partial_alpha(&f));
        let opaque = Frame {
            rgba: vec![1, 2, 3, 255, 0, 0, 0, 0],
            ..f
        };
        assert!(!has_partial_alpha(&opaque));
    }
    use std::f32::consts::PI;

    #[test]
    fn direction_relative_to_the_camera() {
        assert_eq!(
            sprite_dir(0, 0.0),
            4,
            "the game's +z is drawn away from a camera at yaw 0: back"
        );
        assert_eq!(sprite_dir(4, 0.0), 0, "towards the camera: front");
        assert_eq!(sprite_dir(2, 0.0), 2, "+x is screen right at yaw 0");
        assert_eq!(
            sprite_dir(2, PI / 2.0),
            0,
            "camera moved to +x: she faces it"
        );
        assert_eq!(sprite_dir(4, PI / 4.0), 7);
        assert_eq!(spun_dir(2, Tick::from_wire(2048), 0.0), 2);
        assert_eq!(
            spun_dir(2, Tick::from_wire(7), 0.0),
            sprite_dir(6, 0.0),
            "half a turn in 7 turns"
        );
        let drowning = Action::Drowning { sunk: 32 };
        assert_eq!(
            shown_dir(UnitKind::Brave, &drowning, 2, 1.0),
            FRONT,
            "drowning: always to the camera"
        );
        assert_eq!(
            shown_dir(UnitKind::Brave, &Action::Idle, 2, 0.0),
            sprite_dir(2, 0.0)
        );
        let climbing = |done: u32| Action::Spirit {
            left: game_core::time::Countdown::with_left(
                game_core::unit::SPIRIT_CLIMB_TICKS,
                Ticks::new(game_core::unit::SPIRIT_CLIMB_TICKS.get() - done),
            ),
            climbing: true,
        };
        assert_eq!(
            shown_dir(UnitKind::Wildman, &climbing(0), 2, 0.0),
            sprite_dir(2, 0.0)
        );
        assert_eq!(
            shown_dir(UnitKind::Wildman, &climbing(6), 2, 0.0),
            sprite_dir(4, 0.0),
            "6 turns: about a quarter turn on"
        );
        assert_eq!(
            shown_dir(UnitKind::Brave, &climbing(6), 2, 0.0),
            sprite_dir(2, 0.0),
            "only a wildman spins"
        );
    }

    #[test]
    fn a_listener_sits_down_once_then_stays_seated() {
        use game_core::sermon::SIT_TICKS;
        use game_core::time::{Countdown, Ticks};
        let listening = |left| Action::Listening {
            preacher: game_core::id::Id::from_raw(1),
            sitting: Countdown::with_left(SIT_TICKS, Ticks::new(left)),
            left: Countdown::new(Ticks::new(1)),
            attempts: 0,
        };
        assert_eq!(
            frame_index(Pose::Listen, 6, &listening(SIT_TICKS.get()), at(0.0), 0.0),
            0,
            "starting to sit"
        );
        for secs in [0.0, 1.3, 7.0, 42.5] {
            assert_eq!(
                frame_index(Pose::Listen, 6, &listening(0), at(secs), 0.5),
                5,
                "seated, never up again"
            );
        }
    }

    #[test]
    fn timed_actions_play_once_in_step_with_ticks() {
        use game_core::time::{Countdown, Ticks};
        use game_core::unit::{CAST_TICKS, DYING_TICKS, REINCARNATION};
        let cast = |left| Action::Casting {
            left: Countdown::with_left(CAST_TICKS, Ticks::new(left)),
        };
        assert_eq!(
            frame_index(Pose::Cast, 12, &cast(CAST_TICKS.get()), at(5.0), 0.0),
            0
        );
        assert_eq!(frame_index(Pose::Cast, 12, &cast(5), at(0.0), 0.0), 6);
        assert_eq!(frame_index(Pose::Cast, 12, &cast(1), at(0.0), 0.99), 11);
        assert_eq!(
            frame_index(
                Pose::Fall,
                8,
                &Action::Dying {
                    left: Countdown::with_left(DYING_TICKS, Ticks::new(1)),
                    fell: false
                },
                at(0.0),
                0.99
            ),
            6
        );
        assert_eq!(
            frame_index(
                Pose::Fall,
                8,
                &Action::Dying {
                    left: Countdown::new(DYING_TICKS),
                    fell: true
                },
                at(0.0),
                0.0
            ),
            6,
            "landed dead: lying at once, no standing up to fall"
        );
        assert_eq!(
            frame_index(
                Pose::Fall,
                8,
                &Action::Dead {
                    left: Countdown::new(REINCARNATION)
                },
                at(0.0),
                0.0
            ),
            6,
            "lies still"
        );
    }

    #[test]
    fn bored_is_none_for_kinds_with_no_pose_of_their_own() {
        for kind in [
            UnitKind::Shaman,
            UnitKind::Preacher,
            UnitKind::Wildman,
            UnitKind::Spy,
        ] {
            assert!(
                (0..4096u32)
                    .all(|t| bored(kind, UnitId::from_raw(7), Tick::from_wire(t)).is_none()),
                "{kind:?}"
            );
        }
    }

    #[test]
    fn bored_picks_each_kind_s_own_pose() {
        let hit = |kind| {
            (0..8192u32)
                .find_map(|t| bored(kind, UnitId::from_raw(7), Tick::from_wire(t)))
                .map(|b| b.pose)
        };
        assert_eq!(hit(UnitKind::Brave), Some(Pose::Scratch));
        assert_eq!(hit(UnitKind::Warrior), Some(Pose::Pushup));
        assert_eq!(hit(UnitKind::Firewarrior), Some(Pose::Pushup));
    }

    #[test]
    fn bored_plays_one_loop_from_its_first_frame_at_the_traced_odds() {
        let runs = |kind| {
            let shown: Vec<Option<Bored>> = (0..idle::CHECK.period() * 4096)
                .map(|t| bored(kind, UnitId::from_raw(3), Tick::from_wire(t)))
                .collect();
            let starts: Vec<usize> = (1..shown.len())
                .filter(|&i| shown[i].is_some() && shown[i - 1].is_none())
                .collect();
            (shown, starts)
        };
        let (shown, starts) = runs(UnitKind::Brave);
        for &i in &starts {
            assert_eq!(shown[i].unwrap().elapsed, 0);
            assert_eq!(
                (i..i + 12)
                    .filter_map(|j| shown[j])
                    .map(|b| b.frame(UnitKind::Brave))
                    .collect::<Vec<_>>(),
                (0..12).collect::<Vec<_>>()
            );
            assert!(shown[i + 12].is_none(), "one loop, then standing again");
        }
        let rate = starts.len() as f32 / 4096.0;
        assert!((0.02..0.08).contains(&rate), "about 3/64 rolls win: {rate}");
        let (shown, starts) = runs(UnitKind::Firewarrior);
        let i = starts[0];
        assert_eq!(
            shown[i + 24].unwrap().frame(UnitKind::Firewarrior),
            12,
            "2 turns a frame, cut by the timer"
        );
        assert!(shown[i + 25].is_none());
    }

    #[test]
    fn bored_shows_only_while_idle_wood_or_not() {
        let u = |action, carrying| {
            let mut u = game_core::unit::Unit::new(
                game_core::id::Id::from_raw(1),
                game_core::tribes::TribeId::Blue,
                UnitKind::Brave,
                (0, 0),
            );
            u.action = action;
            u.carrying = carrying;
            u
        };
        let scratches = |u: &game_core::unit::Unit| {
            (0..4096u32)
                .any(|raw| pose_of(u, UnitKind::Brave, Tick::from_wire(raw)) == Pose::Scratch)
        };
        assert!(
            scratches(&u(Action::Idle, 1)),
            "a wood-carrying brave scratches too"
        );
        assert!(
            !scratches(&u(Action::Walking { to: (0, 0) }, 0)),
            "not idle"
        );
    }

    #[test]
    fn open_actions_loop() {
        assert_eq!(
            frame_index(
                Pose::Walk,
                8,
                &Action::Walking { to: (0, 0) },
                at(0.95),
                0.0
            ),
            1
        );
        assert_eq!(
            frame_index(
                Pose::Walk,
                8,
                &Action::Walking { to: (0, 0) },
                at(1.05),
                0.0
            ),
            2
        );
        assert_eq!(frame_index(Pose::Idle, 0, &Action::Idle, at(1.0), 0.0), 0);
    }

    #[test]
    fn lightning_carbonizes_all_but_the_shaman_and_wildmen() {
        let at = |kind, turn| struck_pose(kind, Ticks::new(turn));
        for kind in [UnitKind::Brave, UnitKind::Warrior, UnitKind::Spy] {
            assert_eq!(at(kind, 1), Some(Pose::Idle));
            assert_eq!(at(kind, 2), Some(Pose::Carbonized));
            assert_eq!(at(kind, 3), None, "tumbling by then");
            assert_eq!(original_anim(kind, Pose::Carbonized, 1).0, 97);
        }
        assert_eq!(at(UnitKind::Shaman, 2), Some(Pose::Walk));
        assert_eq!(at(UnitKind::Wildman, 2), Some(Pose::Idle));
    }

    #[test]
    fn every_follower_has_the_whole_jump_not_the_arms_held_up() {
        for kind in [
            UnitKind::Warrior,
            UnitKind::Preacher,
            UnitKind::Spy,
            UnitKind::Firewarrior,
        ] {
            let (anim, outfit, frame) = original_anim(kind, Pose::Jump, 1);
            assert_eq!((anim, frame), (12, None), "{kind:?}");
            assert!(outfit.is_some(), "{kind:?}");
        }
    }

    #[test]
    fn stranded_tribesmen_hold_their_arms_up() {
        assert_eq!(
            [false, true].map(|carrying| pose_for(
                &Action::Stranded { to: (0, 0) },
                carrying,
                false
            )),
            [Pose::Idle, Pose::CarryIdle]
        );
        assert_eq!(
            pose_for(
                &Action::Panicking {
                    away: (1024, 0),
                    left: game_core::time::Countdown::new(game_core::unit::PANIC_TICKS)
                },
                true,
                false
            ),
            Pose::Panic
        );
        assert_eq!(
            pose_for(
                &Action::Chopping {
                    tree: (0, 0),
                    left: game_core::time::Countdown::new(game_core::time::Ticks::new(3))
                },
                false,
                false
            ),
            Pose::Chop
        );
        assert_eq!(
            pose_for(&Action::Walking { to: (0, 0) }, true, false),
            Pose::CarryWalk
        );
        assert_eq!(pose_for(&Action::Idle, true, false), Pose::CarryIdle);
        assert_eq!(
            pose_for(
                &Action::Holding {
                    left: game_core::time::Countdown::new(game_core::time::Ticks::new(5))
                },
                true,
                false
            ),
            Pose::CarryIdle
        );
        assert_eq!(
            original_anim(UnitKind::Brave, Pose::Chop, 1),
            (11, None, None),
            "cutting wood"
        );
        assert_eq!(
            original_anim(UnitKind::Brave, Pose::CarryWalk, 0),
            (9, None, None)
        );
        assert_eq!(
            original_anim(UnitKind::Brave, Pose::CarryIdle, 0),
            (10, None, None)
        );
        assert_eq!(
            original_anim(UnitKind::Warrior, Pose::Chop, 0),
            original_anim(UnitKind::Warrior, Pose::Idle, 0),
            "braves only"
        );
        assert_eq!(
            original_anim(UnitKind::Shaman, Pose::CarryWalk, 2),
            original_anim(UnitKind::Shaman, Pose::Walk, 2)
        );
        assert_eq!(
            original_anim(UnitKind::Brave, Pose::Stranded, 2),
            (12, None, Some(ARMS_UP_FRAME))
        );
        assert_eq!(
            original_anim(UnitKind::Spy, Pose::Panic, 1),
            (52, Some(OUTFIT_SPY), None),
            "running away"
        );
        assert_eq!(
            original_anim(UnitKind::Shaman, Pose::Panic, 1),
            original_anim(UnitKind::Shaman, Pose::Walk, 1)
        );
        assert_eq!(
            original_anim(UnitKind::Brave, Pose::Jump, 1),
            (12, None, None),
            "the whole flattening jump"
        );
        assert_eq!(
            pose_for(
                &Action::Flattening {
                    at: (0, 0),
                    left: game_core::time::Countdown::new(game_core::time::Ticks::new(3))
                },
                false,
                false
            ),
            Pose::Jump
        );
        assert_eq!(pose_for(&Action::Hammering, false, false), Pose::Hammer);
        assert_eq!(
            original_anim(UnitKind::Brave, Pose::Hammer, 0).0,
            11,
            "the axe swing is the hammering"
        );
        let melee = |stance| Action::Melee {
            melee: game_core::id::Id::from_raw(1),
            place: (0, 0),
            stance,
        };
        let left = game_core::time::Countdown::new(game_core::time::Ticks::new(6));
        assert_eq!(
            pose_for(
                &melee(game_core::melee::Stance::Striking {
                    blow: game_core::combat::Blow::Clean,
                    on: game_core::id::Id::from_raw(2),
                    left
                }),
                false,
                false
            ),
            Pose::Kick
        );
        assert_eq!(
            pose_for(
                &melee(game_core::melee::Stance::Reeling { left, knock: None }),
                false,
                false
            ),
            Pose::Reel
        );
        assert_eq!(
            [
                Pose::Strike,
                Pose::Trade,
                Pose::Kick,
                Pose::Reel,
                Pose::Shoved
            ]
            .map(|p| original_anim(UnitKind::Warrior, p, 0).0),
            [15, 13, 25, 14, 16]
        );
        assert_eq!(
            [Pose::Strike, Pose::Kick, Pose::Reel].map(|p| original_anim(UnitKind::Shaman, p, 0).0),
            [57, 69, 53],
            "staff, kick, no hit of her own"
        );
        assert_eq!(
            original_anim(UnitKind::Warrior, Pose::Stranded, 0),
            (12, Some(OUTFIT_WARRIOR), Some(ARMS_UP_FRAME))
        );
        assert_eq!(
            original_anim(UnitKind::Preacher, Pose::Pray, 1),
            (8, Some(OUTFIT_PREACHER), None),
            "the monk on the tribesman body"
        );
        assert_eq!(
            pose_for(
                &Action::Preaching(game_core::sermon::Pulpit::new(game_core::time::Tick::ZERO)),
                false,
                false
            ),
            Pose::Preach,
            "the monk takes its own sermon gesture, not idle"
        );
        assert_eq!(
            original_anim(UnitKind::Preacher, Pose::PreachRaise, 0).0,
            20
        );
        assert_eq!(original_anim(UnitKind::Preacher, Pose::PreachHold, 0).0, 21);
        assert_eq!(original_anim(UnitKind::Preacher, Pose::PreachHigh, 0).0, 23);
        assert_eq!(
            original_anim(UnitKind::Preacher, Pose::Preach, 0),
            (22, Some(OUTFIT_PREACHER), None)
        );
        assert_eq!(
            original_anim(UnitKind::Spy, Pose::Drown, 0),
            (52, Some(OUTFIT_SPY), None),
            "running, as in a panic"
        );
        for kind in [UnitKind::Shaman, UnitKind::Wildman] {
            assert_eq!(
                original_anim(kind, Pose::Drown, 1),
                original_anim(kind, Pose::Walk, 1)
            );
        }
        assert_eq!(
            original_anim(UnitKind::Shaman, Pose::Stranded, 1),
            original_anim(UnitKind::Shaman, Pose::Idle, 1)
        );
    }

    #[test]
    fn the_spirit_rises_from_the_body() {
        use game_core::time::{Countdown, Ticks};
        let spirit = |left| Action::Spirit {
            left: Countdown::with_left(Ticks::new(10), Ticks::new(left)),
            climbing: false,
        };
        assert_eq!(
            pose_for(&spirit(10), false, false),
            Pose::Fall,
            "calm: the body lies, VSTART 38"
        );
        assert_eq!(
            pose_for(
                &Action::Spirit {
                    left: Countdown::new(Ticks::new(10)),
                    climbing: true
                },
                false,
                false
            ),
            Pose::Spirit
        );
        assert_eq!(
            original_anim(UnitKind::Warrior, Pose::Spirit, 0),
            (40, Some(OUTFIT_WARRIOR), None),
            "lying, its spirit climbing"
        );
        assert_eq!(
            original_anim(UnitKind::Wildman, Pose::Spirit, 0),
            (31, None, None),
            "a wildman's: VSTART 31"
        );
        assert_eq!(
            (
                frame_index(Pose::Spirit, 5, &spirit(10), at(0.0), 0.0),
                frame_index(Pose::Spirit, 5, &spirit(1), at(0.0), 1.0)
            ),
            (3, 3),
            "holds the lying frame the fall already reached (unit-art.md \"Death last frame\"), climbing or not: no replay"
        );
    }

    #[test]
    fn tumbling_in_the_air_or_down_a_slope() {
        assert_eq!(
            (
                pose_for(&Action::Tumbling, false, true),
                pose_for(&Action::Tumbling, true, false)
            ),
            (Pose::Flung, Pose::Tumble)
        );
        assert_eq!(
            (
                original_anim(UnitKind::Brave, Pose::Flung, 0),
                original_anim(UnitKind::Brave, Pose::Tumble, 0)
            ),
            ((19, None, None), (37, None, None))
        );
        assert_eq!(
            original_anim(UnitKind::Warrior, Pose::Flung, 0),
            (19, Some(OUTFIT_WARRIOR), None),
            "every outfit has them"
        );
        assert_eq!(
            (
                original_anim(UnitKind::Shaman, Pose::Flung, 1).0,
                original_anim(UnitKind::Shaman, Pose::Tumble, 1).0
            ),
            (62, 74)
        );
        assert_eq!(
            (
                original_anim(UnitKind::Wildman, Pose::Flung, 0).0,
                original_anim(UnitKind::Wildman, Pose::Tumble, 0).0
            ),
            (31, 47)
        );
    }

    #[test]
    fn generated_art_covers_every_pose_and_direction() {
        let art = generated_art(UnitKind::Warrior);
        assert_eq!(art.len(), TRIBES as usize);
        for pose in Pose::ALL {
            for dir in 0..DIRS {
                let frames = art[1].frames(pose, dir);
                assert!(!frames.is_empty(), "{pose:?} {dir}");
                assert!(
                    frames
                        .iter()
                        .all(|f| f.rgba.len() == f.width * f.height * 4)
                );
            }
        }
        assert_ne!(
            art[0].frames(Pose::Idle, 0)[0].rgba,
            art[1].frames(Pose::Idle, 0)[0].rgba,
            "tribe colour"
        );
    }

    fn frame(w: usize, h: usize, on: &[(usize, usize)]) -> Frame {
        let mut rgba = vec![0u8; w * h * 4];
        for &(x, y) in on {
            rgba[(y * w + x) * 4..][..4].copy_from_slice(&[255, 255, 255, 255]);
        }
        Frame {
            width: w,
            height: h,
            origin: (1, 2),
            rgba,
            scale: 1,
        }
    }

    #[test]
    fn scale2x_rounds_diagonals() {
        let f = scale2x(&frame(2, 2, &[(0, 0), (1, 1)]));
        assert_eq!((f.width, f.height, f.origin), (4, 4, (2, 4)));
        let on = |x: usize, y: usize| f.rgba[(y * 4 + x) * 4 + 3] != 0;
        assert!(on(0, 0) && on(1, 1) && on(2, 2) && on(3, 3));
        assert!(on(2, 1) && on(1, 2), "the staircase gets filled in");
        assert!(!on(3, 0) && !on(0, 3));
        let single = scale2x(&frame(1, 1, &[(0, 0)]));
        assert!(
            single.rgba.chunks(4).all(|p| p[3] == 255),
            "a lone pixel becomes a block"
        );
    }

    #[test]
    fn bleeding_colours_keeps_transparency() {
        let mut f = frame(2, 1, &[(0, 0)]);
        f.rgba[0..3].copy_from_slice(&[10, 20, 30]);
        bleed_edges(&mut f);
        assert_eq!(&f.rgba[4..8], &[10, 20, 30, 0]);
    }

    #[test]
    fn picture_uses_palette_and_transparency() {
        let p = Picture {
            sprite: pop3_format::Sprite {
                width: 2,
                height: 1,
                pixels: vec![Some(1), None],
            },
            origin: (1, 1),
        };
        let f = picture_frame(&p, &[[0, 0, 0], [9, 8, 7]]);
        assert_eq!(f.rgba, vec![9, 8, 7, 255, 0, 0, 0, 0]);
    }

    #[test]
    fn a_swing_every_16_to_31_turns_still_between() {
        let starts: Vec<u32> = (0..2000).filter(|&t| hammer_turn(t, 7) == 0).collect();
        let gaps: Vec<u32> = starts.windows(2).map(|w| w[1] - w[0]).collect();
        assert!(
            gaps.iter().all(|g| (16..32).contains(g)) && gaps.iter().any(|&g| g != gaps[0]),
            "{gaps:?}"
        );
        assert_eq!(
            (
                hammer_frame(5, 0),
                hammer_frame(5, 3),
                hammer_frame(5, 9),
                hammer_frame(5, 10)
            ),
            (0, 1, 4, 0),
            "2 turns a frame, then still"
        );
    }

    #[test]
    fn a_preacher_raises_its_book_holds_it_and_plays_each_gesture_once() {
        use game_core::sermon::{Gesture, Pulpit};
        let start = Tick::from_wire(100);
        let mut pulpit = Pulpit::new(start);
        let at = |n: u32| Tick::from_wire(100 + n);
        assert_eq!(sermon_pose(&pulpit, at(0)), (Pose::PreachRaise, 0));
        assert_eq!(sermon_pose(&pulpit, at(5)), (Pose::PreachRaise, 5));
        assert_eq!(sermon_pose(&pulpit, at(12)).0, Pose::PreachHold);
        pulpit.gesture = Some((Gesture::Second, at(32), true));
        assert_eq!(sermon_pose(&pulpit, at(33)), (Pose::PreachHigh, 1));
        assert_eq!(
            sermon_pose(&pulpit, at(32 + PREACH_HIGH_TURNS)).0,
            Pose::PreachHold,
            "once, then held again"
        );
        pulpit.gesture = Some((Gesture::First, at(48), true));
        assert_eq!(sermon_pose(&pulpit, at(50)), (Pose::Preach, 2));
    }
}
