//! Units (shaman, later braves, warriors...). Integer state, advanced one tick at a time.
//! Positions are fixed-point (1 cell = 512 units, like the original), wrapping at 65536: plain
//! `u16` wrapping arithmetic walks around the torus.

use crate::building::BuildingId;
use crate::campfire;
use crate::effect::DamageKind;
use crate::health::Health;
use crate::hurt::Hurt;
use crate::id::Id;
use crate::motion::{Motion, Velocity};
use crate::path::{self, Ground, Mobility};
use crate::physics;
use crate::site::ReincarnationSite;
use crate::spell::Spell;
use crate::status::Statuses;
use crate::terrain::Heightmap;
use crate::time::{Countdown, Every, Tick, Ticks};
use crate::totem::TotemId;
use crate::tribes::{Owner, TribeId};
use pop3_format::WORLD_UNITS_PER_CELL;

pub const SHAMAN_MAX_HEALTH: u16 = UnitKind::Shaman.stats().life;
/// World units per tick on flat ground (1.24 cells per second).
pub const SHAMAN_SPEED: i32 = 53;
/// Walking speed factor change in 1/256 per 100 of slope (height per cell). Uphill: the sandbox
/// ramp (30 per cell) is ~22% slower, the steep hill (100 per cell) quarter speed. Downhill: the
/// steep hill is 1.5x faster.
pub const SLOPE_SLOWDOWN_UP: i32 = 192;
pub const SLOPE_SPEEDUP_DOWN: i32 = 128;
/// Walking speed factor bounds in 1/256 (steep climbs crawl, steep descents are capped).
pub const SLOPE_FACTOR_RANGE: (i32, i32) = (32, 384);
/// How fast someone in the sea sinks, and how deep it is dead whatever its health: 16 turns (rev/people.md
/// "Drowning": the same for every kind).
pub const DROWN_SINK: u16 = 16;
pub const DROWN_DEPTH: u16 = 256;
/// Stranded, every 8 turns at the unit's own phase: its grace timer grows, then it loses `STRANDED_DAMAGE`
/// (rev/people.md "Stranded" [exe, measured]).
pub const STRANDED_CHECK: Every = Every::new(8);
/// Life lost on each check once its grace is over [exe].
pub const STRANDED_DAMAGE: u16 = 56;
/// What a check adds to the grace timer [exe].
pub const STRANDED_GRACE_STEP: u16 = 7;
/// The grace timer's ceiling, damage starting once it is reached [exe]: 32 for wildmen (40 turns), 352 for a
/// human tribe (408 turns), 864 for a computer one (992 turns).
pub const STRANDED_GRACE_WILD: u16 = 32;
pub const STRANDED_GRACE_HUMAN: u16 = 352;
pub const STRANDED_GRACE_COMPUTER: u16 = 864;

/// The stranded grace ceiling of a unit of `owner`, whose tribe is `computer`-controlled or not.
pub fn stranded_grace(owner: Owner, computer: bool) -> u16 {
    match owner {
        Owner::Wild => STRANDED_GRACE_WILD,
        _ if computer => STRANDED_GRACE_COMPUTER,
        _ => STRANDED_GRACE_HUMAN,
    }
}

/// A unit making less than this much real headway (world units, straight-line) over `STUCK_WINDOW` counts as
/// stuck even while nominally still walking somewhere (`Action::Walking`, or `Attacking` while in the open,
/// both driving themselves towards a point every tick): treated the same as truly unreachable
/// (`Action::Stranded`) - arms up, losing life - rather than left standing in the walking pose forever with
/// no visible feedback and no way out short of a fresh order. Found live: `Action::Attacking`'s own
/// `approach` has no fallback at all once `path::route` comes back empty (an enemy walled off by new
/// construction) - `self.route` stays empty and every tick after just does nothing, silently, forever.
/// `[ours]`: a safety net over that and over whatever subtler case might still strand an ordinary walk short
/// of actually failing to plan at all, not a diagnosis of a single root cause. Guarding is deliberately left
/// out (see `stuck_watch`'s own doc).
pub const STUCK_MIN_PROGRESS: i32 = 96;
/// How often a walker's progress is checked (ticks) - comfortably more than even the slowest slope-clamped
/// walker (`SLOPE_FACTOR_RANGE` floor) would need to clear `STUCK_MIN_PROGRESS` if it is moving at all.
pub const STUCK_WINDOW: Ticks = Ticks::secs(4);
/// Turns without moving before `stood_still` (`[ours]`): a step blocked for a turn or two is not standing.
pub const STILL_TICKS: u8 = 3;
/// An attacker this close to its target (world units, two cells) is waiting at the fight, never stuck (`[ours]`).
pub const WAITING_NEAR: i64 = 1024;
/// Healing comes on every eighth turn of the game, the same for everyone (rev/people.md "Health and
/// healing" [exe, measured]); how much is the kind's (`KindStats::heal`).
pub const HEAL_EVERY: Every = Every::new(8);
/// The cast: the original's cast state.
pub const CAST_TICKS: Ticks = Ticks::new(10);
/// Into the cast, when the spell leaves her (rev/spells.md "From cast to effect": the shot flies at +6).
pub const CAST_RELEASE: Ticks = Ticks::new(6);
/// After a teleport she appears this high above the target (terrain height units, one cell) and falls
/// (`physics::step`): 5 ticks to the ground.
pub const LANDING_DROP: i32 = 256;
/// The fall when dying.
pub const DYING_TICKS: Ticks = Ticks::millis(1500);
/// A shaman's reincarnation, counted from the turn she dies (`UnitEvent::Died`): she is back on the 468th turn
/// after it, or the 333rd when she died in a drowning spot (her spirit's 467 or 332 turns of stages, started the
/// turn after her death); both measured, and mana and population do not change them (rev/people.md "Shaman
/// reincarnation timing").
pub const REINCARNATION: Ticks = Ticks::new(468);
pub const REINCARNATION_DROWNED: Ticks = Ticks::new(333);
/// Turns before she is back when her site's levelling starts (same section: "5 turns before the end of 4").
pub const SITE_LEVEL_LEAD: u32 = 5;

/// Her wait lying dead once her fall (`DYING_TICKS`) is over.
pub fn reincarnation_wait(drowned: bool) -> Ticks {
    let total = if drowned {
        REINCARNATION_DROWNED
    } else {
        REINCARNATION
    };
    Ticks::new(total.get() - DYING_TICKS.get())
}
/// Others' spirit rising from the body after the fall, before they are gone: two variants
/// (rev/people.md "Death and the spirit rise") - a brief, stationary "calm" rise, or, for a wildman
/// always and anyone else only if it died in a drowning-eligible spot, a longer "climbing" one with a real
/// sustained upward velocity (`SPIRIT_CLIMB_RATE`) [exe, confirmed].
pub const SPIRIT_CALM_TICKS: Ticks = Ticks::new(4);
pub const SPIRIT_CLIMB_TICKS: Ticks = Ticks::new(32);
/// The climbing variant's own upward speed, terrain height units per tick: no gravity, no deceleration [exe].
pub const SPIRIT_CLIMB_RATE: i32 = 40;
/// A dead shaman's spirit leaves her body this many turns after her death, its 4 turns, 128 lying and 3 more over; at
/// once when she drowned (rev/people.md "Shaman reincarnation timing" [exe]).
pub const SHAMAN_SPIRIT_AT: u32 = 4 + 128 + 3;
/// Chopping one piece of wood off a tree: the original's `CHOP_TIME` at a tree (rev/economy.md "Chopping").
pub const CHOP_TICKS: Ticks = Ticks::new(20);
/// Picking up a piece of wood lying on the ground: the original's `CHOP_TIME` at a wood pile.
pub const PICK_TICKS: Ticks = Ticks::new(3);
/// With nothing more to do, a brave holds his piece of wood this long before putting it down
/// (rev/combat.md "Pre-fight waits, settling and juggling" [exe]).
pub const HOLD_TICKS: Ticks = Ticks::new(10);
/// A brave's jump flattening one height point of a building site: 3 turns' wait, a 4-turn jump, the pull on the
/// next turn; the shaman's and a wood carrier's 6 turns' wait and a one-turn hop come to the same 8 (rev/buildings.md
/// "Flattening jobs, levelling and plans" [exe]).
pub const JUMP_TICKS: Ticks = Ticks::new(3 + 4 + 1);
/// A brave taking one piece of wood out of a building (a guess).
pub const BUILD_TICKS: Ticks = Ticks::secs(5);
/// A camp fire's guard stands once this near its ring point, world units per axis (rev/orders.md "Guard posts (the
/// camp fire)": guards arrive within 12; their walk back at 6 units off is folded into it [ours]).
pub const GUARD_ARRIVE: i32 = 12;
/// The most waypoints a route keeps; the rest is planned from the last one (rev/people.md "Route planning and
/// following" [exe]).
const ROUTE_WAYPOINTS: usize = 23;
/// A walker this near a waypoint, per axis, goes on to the next (same section [exe]).
const WAYPOINT_NEAR: i32 = 224;
/// An attacker this near its target, per axis, steers straight at it, until it has met this many blocks close together
/// [ours: the original's never plan a route, however far].
const STEER_WITHIN: i32 = 8 * WORLD_UNITS_PER_CELL as i32;
const STEER_BLOCKS: u8 = 8;
/// A guard this far from its camp fire, per axis, walks back by a planned route rather than a straight step (same
/// section: 2048 from the post).
pub const GUARD_STRAY: i32 = 2048;
/// Panic (rev/spells.md "Shared person and building states", person state 0x1A): the run's length in turns.
pub const PANIC_TICKS: Ticks = Ticks::new(64);
/// The panic run's speed, world units per tick on flat ground (rev/people.md "Walking speeds": 110).
pub const PANIC_SPEED: i32 = 110;
/// Length of a panic heading (`panic_heading`), world units: beyond a step, so a step never reaches its end.
pub(crate) const PANIC_REACH: i32 = 1024;
/// On fire (rev/fire.md "Volcano lava flow", person state 31): the run's length in turns, confirmed.
pub const BURN_TICKS: Ticks = Ticks::new(70);
/// On fire: lost a turn is its own max health divided by this, confirmed.
pub const BURN_DIVISOR: u16 = 32;
/// How long someone struck by lightning still flies about before falling dead (rev/fire.md "Lightning, from cast
/// to corpse", measured).
pub const STRUCK_TICKS: Ticks = Ticks::new(17);
/// Someone on fire turns to a fresh random heading this often.
pub const BURN_TURN: u32 = 8;
/// A trail (`Unit::trail`) has embers in its smoke while it has more than this many turns left, and what someone on
/// fire keeps it at: smoke alone.
pub const TRAIL_EMBERS: u8 = 8;
pub const BURNING_TRAIL: u8 = 4;

/// A thrown unit landing this fast or faster (vertical speed, down negative) is hurt `FALL_DAMAGE`, never on the sea
/// (rev/people.md "Person physics": "Blown, landing").
pub const HARD_LANDING: i16 = -200;
/// `FALL_OUT_OF_WW_DAMAGE` [exe, measured]: not in `constant.dat`, so no balance entry.
pub const FALL_DAMAGE: u16 = 700;

/// A unit's stable id (`GameMap::new_id_of`).
pub type UnitId = Id<Unit>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum UnitKind {
    Shaman,
    Brave,
    Warrior,
    Preacher,
    Spy,
    Firewarrior,
    /// Neutral wild people (no tribe, owner 255 in the levels): the Convert spell makes braves of them.
    Wildman,
    /// The spell's own creature (model 13, type 8, `angel_of_death.rs`), spawned flying, not in `ALL`: never
    /// trained, never a tribe's headcount, never selectable or given orders, and has no 2D sprite of its own (it
    /// is drawn client-side as a 3D object-bank mesh instead, `game-client`'s own `angel_of_death.rs`;
    /// rev/angel-of-death.md "Angel of Death mechanics", docs/todo/spells.md).
    AngelOfDeath,
}

impl UnitKind {
    pub const ALL: [UnitKind; 7] = [
        UnitKind::Shaman,
        UnitKind::Brave,
        UnitKind::Warrior,
        UnitKind::Preacher,
        UnitKind::Spy,
        UnitKind::Firewarrior,
        UnitKind::Wildman,
    ];
    /// The kinds a tribe trains (not the shaman, not wildmen).
    pub const FOLLOWERS: [UnitKind; 5] = [
        UnitKind::Brave,
        UnitKind::Warrior,
        UnitKind::Preacher,
        UnitKind::Spy,
        UnitKind::Firewarrior,
    ];

    /// The kind of a level's person thing (model 1-7), None for others.
    pub fn from_person_model(model: u8) -> Option<Self> {
        Some(match model {
            1 => UnitKind::Wildman,
            2 => UnitKind::Brave,
            3 => UnitKind::Warrior,
            4 => UnitKind::Preacher,
            5 => UnitKind::Spy,
            6 => UnitKind::Firewarrior,
            7 => UnitKind::Shaman,
            _ => return None,
        })
    }

    pub fn name(self) -> &'static str {
        match self {
            UnitKind::Shaman => "Shaman",
            UnitKind::Brave => "Brave",
            UnitKind::Warrior => "Warrior",
            UnitKind::Preacher => "Preacher",
            UnitKind::Spy => "Spy",
            UnitKind::Firewarrior => "Firewarrior",
            UnitKind::Wildman => "Wildman",
            UnitKind::AngelOfDeath => "Angel of Death",
        }
    }

    pub fn max_health(self) -> u16 {
        self.stats().life
    }

    /// World units per tick on flat ground: spies are the quickest, warriors and preachers the slowest.
    pub const fn default_speed(self) -> i32 {
        match self {
            UnitKind::Shaman | UnitKind::Brave => SHAMAN_SPEED,
            UnitKind::Spy => 60,
            UnitKind::Firewarrior => 50,
            UnitKind::Warrior | UnitKind::Preacher | UnitKind::Wildman => 47,
            // Its own flight speed (`angel_of_death::SPEED`'s single source): a guess, not traced — faster than
            // any walker, it hunts across the whole map.
            UnitKind::AngelOfDeath => 150,
        }
    }
}

/// Where `Order::Worship`/`Action::Worshipping` prays: a vault by its stored corner, a totem by its own
/// id - worship.rs's own module doc: "A vault is keyed by its stored corner, a totem by its centre:
/// never the same point", so the two addressing kinds are never collapsed into one shared point.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum WorshipAt {
    Vault { corner: (u16, u16) },
    Totem { id: TotemId },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Action {
    Idle,
    /// Following a path to `to` (replanned whenever the terrain changes).
    Walking {
        to: (u16, u16),
    },
    /// `to` cannot be reached (never the shaman, she stays idle): arms up, loses health until a
    /// path opens or the unit dies.
    Stranded {
        to: (u16, u16),
    },
    /// Jumping with the spell in her hands, `left` ticks to go.
    Casting {
        left: Countdown,
    },
    /// Just teleported: falling onto the ground (`Unit::motion`), Idle on touchdown.
    Landing,
    /// The ground under her is sea: sinking `DROWN_SINK` a tick, `sunk` so far, dead at `DROWN_DEPTH` unless the
    /// land comes back.
    Drowning {
        sunk: u16,
    },
    /// Flung through the air or rolling on the ground by a spell, moved by `Unit::velocity` at
    /// `Unit::lift`: no orders until still on the ground again.
    Tumbling,
    /// A shaman pacing inside her prison (`GameMap::tend_prisoners`).
    Imprisoned {
        pace: crate::worship::Pace,
    },
    /// A shaman just out of a prison that went (`GameMap::free_prisoners`): walking to its `door` (`None` once
    /// there), then standing locked while her braves around kneel to her, for `left`.
    Freed {
        door: Option<(u16, u16)>,
        left: Countdown,
    },
    /// Running off a guard post's cell as it is placed (rev/orders.md "Guard posts (the camp fire)"): straight along
    /// `heading` (1024ths) at its walk speed until `left` runs out or a step is refused, then idle where it stands.
    Scattering {
        heading: (i16, i16),
        left: Countdown,
    },
    /// Running in panic towards `away` (a heading, `panic_heading`) at `PANIC_SPEED`, out by the door first when
    /// inside: no orders until `left` runs out.
    Panicking {
        away: (i16, i16),
        left: Countdown,
    },
    /// On fire (rev/fire.md "Volcano lava flow", person state 31): losing `BURN_DIVISOR` of its own max
    /// health a turn for up to `BURN_TICKS`, almost always dead well before then. Moves like `Panicking` towards
    /// `away` while it burns — the trace only says "runs about", no numbers of its own, so this reuses Panic's own
    /// movement as a guess, tagged here rather than traced.
    OnFire {
        away: (i16, i16),
        left: Countdown,
    },
    /// Falling down dead; `fell`: it died landing from the air, already down, so it lies there rather than falls.
    Dying {
        left: Countdown,
        fell: bool,
    },
    /// The shaman, lying dead: waiting to reincarnate at her site.
    Dead {
        left: Countdown,
    },
    /// The shaman carrying out her site's build/rebuild ritual (`site::SiteBuildState`,
    /// rev/worship.md "Build/rebuild ritual"): settles, triggers the ground levelling, then fires
    /// one shot per pillar slot. No orders reach her until she's done (`Unit::locked`) - only ever
    /// entered for an `animated` site (`GameMap::with_shamans`, reincarnation below), never a sandbox or
    /// generated one.
    BuildingSite(crate::site::SiteBuildState),
    /// Anyone else after the fall: its spirit rises from the body, then the unit is gone from the map. `climbing`:
    /// a real sustained rise (`motion.height`, `SPIRIT_CLIMB_RATE`) rather than the brief stationary "calm" one.
    Spirit {
        left: Countdown,
        climbing: bool,
    },
    /// Guarding the camp fire at `fire` (its centre) from its ring point `point` (`campfire::ring_point`): standing
    /// there facing along the ring, `stepping` back to it when pushed off (rev/orders.md "Guard posts (the camp
    /// fire)").
    AroundFire {
        fire: (u16, u16),
        point: u8,
        #[serde(default)]
        stepping: bool,
        /// Its point now, handed out by the post's ring (`GameMap::tend_guard_rings`); before that, `ring_point`.
        #[serde(default)]
        spot: Option<(u16, u16)>,
    },
    /// A wildman eating beside a tree, or (`drink`) drinking at the shore (rev/people.md "Wildmen"), `left`
    /// ticks before it wanders off again.
    Grazing {
        drink: bool,
        at: (u16, u16),
        left: Countdown,
    },
    /// A brave cutting one piece of wood off the tree at `tree` (its position), `left` ticks to go.
    Chopping {
        tree: (u16, u16),
        left: Countdown,
    },
    /// A brave picking up the piece of wood at `at` (its position), `left` ticks to go: the original's same
    /// gather state as chopping, shorter.
    PickingUpWood {
        at: (u16, u16),
        left: Countdown,
    },
    /// Standing with a piece of wood and nothing more to do: puts it down when `left` runs out.
    Holding {
        left: Countdown,
    },
    /// A brave jumping on the height point `at` (cells) of the site it works on, to flatten it.
    Flattening {
        at: (i32, i32),
        left: Countdown,
    },
    /// A brave building one piece of wood from the pile into the building it works on.
    Building {
        left: Countdown,
    },
    /// Just seated in its vehicle (`Unit::aboard`): jumping in from `from` (where it stood), `left` turns to go
    /// (`vehicle::BOARD_JUMP`). Drawn only: it is aboard all along.
    Boarding {
        from: (u16, u16),
        left: Countdown,
    },
    /// Just off its vehicle: jumping down from `from` at height `height` (where the vehicle was) to where it stands,
    /// `left` turns to go. Drawn only: it is on the ground all along.
    Alighting {
        from: (u16, u16),
        height: u16,
        left: Countdown,
    },
    /// Walking in by the door, straight to `to` inside the building (`Unit::inside`).
    Entering {
        to: (u16, u16),
    },
    /// A brave inside a building under construction with nothing to build yet, hammering away until
    /// wood comes or it is built.
    Hammering,
    /// Praying at a vault of knowledge (`GameMap::tend_vaults`) or a totem (`GameMap::tend_totems`),
    /// `at` the one its `WorshipAt` addresses.
    Worshipping {
        at: WorshipAt,
    },
    /// On its way to attack `target`, whose place it last aimed at is `to` (`GameMap::tend_attacks` keeps it up to date).
    Attacking {
        target: Target,
        to: (u16, u16),
    },
    /// Escorting the tribe's shaman (`G` key, rev/ui.md "Guard the shaman"): orbits her at
    /// `crate::guard::ORBIT_RADIUS`, `slot` its own fixed position on the ring (`crate::guard::orbit_point`,
    /// assigned once at `GameMap::go_guard`, never reshuffled while it keeps guarding - same principle as a
    /// formation's own member slots, formation.rs); last aimed at `to` (`GameMap::tend_guards` keeps it up to
    /// date every tick, same shape as `Attacking`, walking her down within `GUARD_RANGE` of her current
    /// position if she strays, else circling); never reports itself done on its own while she lives.
    Guarding {
        shaman: UnitId,
        slot: u16,
        to: (u16, u16),
    },
    /// Its `role` in the challenge `challenge` (challenge.rs).
    Challenge {
        challenge: crate::challenge::ChallengeId,
        role: crate::challenge::Role,
    },
    /// A firewarrior throwing fire at `target` (firebolt.rs), `left` turns to go; then back to its attack.
    Throwing {
        target: Target,
        left: Countdown,
    },
    /// A spy by the tree at `tree`, setting it on fire (arson.rs): `left` turns of `stage` to go.
    TreeArson {
        tree: (u16, u16),
        stage: crate::arson::Stage,
        left: Countdown,
    },
    /// A spy at the wall of `building`, setting it on fire (arson.rs): `left` turns of `stage` to go.
    Arson {
        building: crate::building::BuildingId,
        stage: crate::arson::Stage,
        left: Countdown,
    },
    /// Hacking at the building `building` (wreck.rs), `left` turns to go; `evicting`: in its middle, without damage,
    /// before pulling one of its people out.
    Hacking {
        building: crate::building::BuildingId,
        left: Countdown,
        evicting: bool,
    },
    /// An attacker walking in by the door of the enemy `building` to its middle (`to_middle`), or round inside it,
    /// straight to the spot `to` it hacks at next (wreck.rs): its walls do not stop it, and it is not one of its
    /// people.
    BreakingIn {
        building: crate::building::BuildingId,
        to: (u16, u16),
        #[serde(default)]
        to_middle: bool,
    },
    /// Waiting in the queue of the training unit `building` (training.rs), standing at or walking to its spot `at`.
    Queuing {
        building: crate::building::BuildingId,
        at: (u16, u16),
    },
    /// Sitting, listening to `preacher` (sermon.rs): `left` to its next conversion chance, `attempts` so far
    /// missed (debug overlay); locked until converted or the sermon ends.
    Listening {
        preacher: UnitId,
        sitting: Countdown,
        left: Countdown,
        attempts: u32,
    },
    /// A preacher standing, preaching to its listeners (sermon.rs): its round, gestures and sweep.
    Preaching(crate::sermon::Pulpit),
    /// Fighting in the melee `melee` (melee.rs): its place in the ring, its stance.
    Melee {
        melee: crate::melee::MeleeId,
        place: (u16, u16),
        stance: crate::melee::Stance,
    },
    /// An Angel of Death with no target locked yet (`GameMap::tend_angels_of_death`, angel_of_death.rs).
    Hunting,
    /// An Angel of Death flying towards `target`, a rival angel or a victim to grab, locked until it is close
    /// enough, dead, or no longer eligible; `wait` ticks before it sets off (angel_of_death::ENGAGE_WAIT).
    Closing {
        target: UnitId,
        wait: Countdown,
    },
    /// An Angel of Death carrying `victim` (`Action::Grabbed`), `left` ticks before it releases it
    /// (`angel_of_death::CARRY_TICKS`).
    Carrying {
        victim: UnitId,
        left: Countdown,
    },
    /// Grabbed by the Angel of Death `by`: no orders, no movement of its own, until released to die.
    Grabbed {
        by: UnitId,
    },
    /// Lifted by the whirlwind `by`, at `step` of its spiral (`whirlwind`, `GameMap::tend_whirled` moves it): no
    /// orders, until thrown.
    Whirled {
        by: crate::id::Id<crate::effect::Effect>,
        step: u8,
    },
    /// Held by the test-only coordinator `gathering` (coordinator.rs).
    #[cfg(test)]
    Gathered {
        gathering: crate::id::Id<crate::coordinator::tests::Gathering>,
    },
}

impl Action {
    pub fn name(&self) -> &'static str {
        match self {
            Action::Idle => "Idle",
            Action::Walking { .. } => "Walking",
            Action::Scattering { .. } => "Walking",
            Action::Stranded { .. } => "Stranded",
            Action::Worshipping { .. } => "Worshipping",
            Action::Casting { .. } => "Casting",
            Action::Landing => "Landing",
            Action::Drowning { .. } => "Drowning",
            Action::Tumbling => "Tumbling",
            Action::Imprisoned { .. } => "Imprisoned",
            Action::Freed { .. } => "Freed",
            Action::Panicking { .. } => "Panicking",
            Action::OnFire { .. } => "Burning",
            Action::Dying { .. } => "Dying",
            Action::Dead { .. } => "Dead",
            Action::BuildingSite(_) => "Raising stones",
            Action::Spirit { .. } => "Dead",
            Action::AroundFire { .. } => "Around the fire",
            Action::Grazing { drink: false, .. } => "Eating",
            Action::Grazing { drink: true, .. } => "Drinking",
            Action::Chopping { .. } => "Cutting wood",
            Action::PickingUpWood { .. } => "Picking up wood",
            Action::Holding { .. } => "Holding wood",
            Action::Flattening { .. } => "Flattening",
            Action::Building { .. } => "Building",
            Action::Entering { .. } => "Entering",
            Action::Boarding { .. } => "Boarding",
            Action::Alighting { .. } => "Getting off",
            Action::Hammering => "Hammering",
            Action::Attacking { .. } => "Attacking",
            Action::Guarding { .. } => "Guarding",
            Action::Challenge { .. } | Action::Melee { .. } => "Fighting",
            Action::Listening { .. } => "Listening",
            Action::Queuing { .. } => "Queuing",
            Action::Preaching(_) => "Preaching",
            Action::Hacking { .. } | Action::BreakingIn { .. } | Action::Throwing { .. } => {
                "Attacking"
            }
            Action::Arson { .. } | Action::TreeArson { .. } => "Setting fire",
            Action::Hunting | Action::Closing { .. } => "Hunting",
            Action::Carrying { .. } => "Carrying",
            Action::Grabbed { .. } => "Captured",
            Action::Whirled { .. } => "Whirled",
            #[cfg(test)]
            Action::Gathered { .. } => "Gathered",
        }
    }

    /// The coordinator this action takes part in, if any (coordinator.rs). `Listening` is locked the same way but
    /// backed by no coordinator (sermon.rs), so it never links.
    pub fn link(&self) -> Option<crate::coordinator::Link> {
        match *self {
            Action::Challenge { challenge, .. } => {
                return Some(crate::coordinator::Link::Challenge(challenge));
            }
            Action::Melee { melee, .. } => return Some(crate::coordinator::Link::Melee(melee)),
            _ => {}
        }
        #[cfg(test)]
        if let Action::Gathered { gathering } = *self {
            return Some(crate::coordinator::Link::Gathering(gathering));
        }
        None
    }

    /// The enemy building it is hacking at or walking into, whose walls it walks through.
    pub fn breaking_into(&self) -> Option<crate::building::BuildingId> {
        match *self {
            Action::Hacking { building, .. } | Action::BreakingIn { building, .. } => {
                Some(building)
            }
            _ => None,
        }
    }

    /// The countdown of a timed action (for one-shot animations), None for open-ended ones.
    pub fn countdown(&self) -> Option<Countdown> {
        match *self {
            Action::Casting { left }
            | Action::Dying { left, .. }
            | Action::Spirit { left, .. }
            | Action::Dead { left }
            | Action::Chopping { left, .. }
            | Action::PickingUpWood { left, .. }
            | Action::Holding { left }
            | Action::Flattening { left, .. }
            | Action::Building { left }
            | Action::Hacking { left, .. }
            | Action::Arson { left, .. }
            | Action::TreeArson { left, .. }
            | Action::Throwing { left, .. }
            | Action::Boarding { left, .. }
            | Action::Alighting { left, .. }
            | Action::Listening { sitting: left, .. } => Some(left),
            Action::Challenge {
                role: crate::challenge::Role::Shoving { left, .. },
                ..
            } => Some(left),
            Action::Melee {
                stance:
                    crate::melee::Stance::Striking { left, .. }
                    | crate::melee::Stance::Reeling { left, .. },
                ..
            } => Some(left),
            _ => None,
        }
    }

    pub(crate) fn can_take_orders(&self) -> bool {
        !matches!(
            self,
            Action::Drowning { .. }
                | Action::Tumbling
                | Action::Imprisoned { .. }
                | Action::Freed { .. }
                | Action::Panicking { .. }
                | Action::OnFire { .. }
                | Action::Listening { .. }
                | Action::Dying { .. }
                | Action::Dead { .. }
                | Action::BuildingSite(_)
                | Action::Spirit { .. }
                // An Angel of Death never takes orders at all; a grabbed victim moves only with its captor.
                | Action::Hunting
                | Action::Closing { .. }
                | Action::Carrying { .. }
                | Action::Grabbed { .. }
                | Action::Whirled { .. }
        )
    }
}

/// What a player tells their shaman to do (carried by `Command::Order`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Order {
    MoveTo {
        x: u16,
        z: u16,
    },
    /// Walk to point `point` of the ring of the camp fire at `fire` (its centre), then go round it.
    Campfire {
        fire: (u16, u16),
        point: u8,
    },
    Cast,
    Stop,
    /// Braves: cut one piece of wood off the tree at `tree` (its position), or the nearest tree with
    /// wood to spare if that one has none (`GameMap::start_order`).
    CutTree {
        tree: (u16, u16),
    },
    /// Braves: get one piece of wood from the nearest wood, a piece on the floor or a tree.
    FetchWood,
    /// Braves: pick up the piece of wood nearest to `at` (a pile clicked on), within `PICK_RADIUS`.
    PickUp {
        at: (u16, u16),
    },
    /// Braves: work on the building whose stored corner is `site` (`Building::x`, `z`) until it is
    /// built: flatten, fetch wood, build (`GameMap::work`).
    Build {
        site: (u16, u16),
    },
    /// Followers: walk in by the door of the hut whose stored corner is `site` and rest inside, if it
    /// has room (`GameMap::start_order`).
    Enter {
        site: (u16, u16),
    },
    /// Walk to pray at the vault of knowledge or totem `at` addresses, until it lets the shaman in
    /// (a vault) or it is exhausted (a totem) (`GameMap::go_worship`).
    Worship {
        at: WorshipAt,
    },
    /// Fighters: attack an enemy person or building (`GameMap::go_attack`, combat.md).
    Attack {
        target: Target,
    },
    /// Walk next to the vehicle `vehicle` and get on, if it has a free seat (`GameMap::go_board`, vehicles.md).
    Board {
        vehicle: crate::vehicle::VehicleId,
    },
    /// Aboard a vehicle: get off it, if there is ground to get off on (`GameMap::get_off`, vehicles.md).
    GetOff,
    /// Followers (not the shaman): escort her continuously (`G`, `GameMap::go_guard`).
    Guard,
    /// Spies: set the building `building` on fire (`GameMap::go_arson`); only the computer gives it.
    Arson {
        building: BuildingId,
    },
    /// Spies: set the tree at `tree` on fire (`GameMap::go_burn_tree`).
    BurnTree {
        tree: (u16, u16),
    },
    /// Spies: take on `tribe`'s look (`Unit::disguise_as`), whatever they are doing: it never interrupts them.
    Disguise {
        tribe: crate::tribes::TribeId,
    },
}

/// What an attack is aimed at.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Target {
    Unit(UnitId),
    /// A building, by id.
    Building(BuildingId),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum UnitEvent {
    Died,
    /// Went into the sea, or its spirit rose out of it: the caller spawns a splash where it is (`splash`).
    Splashed,
    /// Its spirit has risen: the caller removes it from the map.
    Gone,
    /// Back at her site.
    Reincarnated,
    /// `SITE_LEVEL_LEAD` turns before she is back: the caller levels her site's ground.
    LevelSiteSoon,
    /// Done holding a piece of wood: the caller puts it down where she stands.
    PutDown,
    /// Done chopping the tree at `tree`: the caller cuts it and gives the piece.
    Chopped {
        tree: (u16, u16),
    },
    /// Done picking up the piece of wood at `at`: the caller gives it.
    PickedUp {
        at: (u16, u16),
    },
    /// Landed from a jump on the height point `at` (cells): the caller flattens it a step.
    Jumped {
        at: (i32, i32),
    },
    /// Done building a piece of wood in: the caller counts it.
    Built,
    /// At the door of the building `building` (id): the caller lets her in if there is room.
    AtDoor {
        building: BuildingId,
    },
    /// Her cast jump let `spell` go, cast on the person `on` if any: the caller makes it fly (`GameMap::launch`).
    Released {
        spell: Spell,
        on: Option<UnitId>,
    },
    /// Next to the vehicle `vehicle` (id): the caller seats her if she may get on.
    AtVehicle {
        vehicle: crate::vehicle::VehicleId,
    },
    /// The build/rebuild ritual's ground levelling ticks: the caller widens its site's flattened
    /// footprint a little more (`ReincarnationSite::level_growing`), `done` of `total` (`LEVEL_TICKS`).
    SiteLevelling {
        done: Ticks,
        total: Ticks,
    },
    /// The build/rebuild ritual is firing pillar slot `slot`: the caller sends a standard shot there
    /// (`GameMap::fire_site_pillar`).
    FireSitePillar {
        slot: u8,
    },
    /// Thrown, it hit the ground hard (`HARD_LANDING`): the caller hurts it `damage`.
    HardLanding {
        damage: u16,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Unit {
    pub id: UnitId,
    pub owner: Owner,
    pub kind: UnitKind,
    pub x: u16,
    pub z: u16,
    /// Heading in eighths of a turn: 0 = +z, 2 = +x, 4 = -z, 6 = -x.
    pub facing: u8,
    pub health: Health,
    /// Walking speed, world units per turn (`Balance::speeds`, set as it is made; its kind's default until then).
    pub speed: i32,
    /// Who hurt it last, and why if that killed it (`GameMap::damage`'s own bookkeeping, `hurt.rs`).
    hurt: Hurt,
    /// The last turn it taunted while waiting in a challenge, and which of the 3 taunts
    /// (combat.md "Challenge"): a short display window for the client's pose, not cleared once it
    /// passes - `pose_of` must check recency itself.
    taunted: Option<(Tick, u8)>,
    /// Free motion when flung or falling (still while walking or standing).
    pub motion: Motion,
    pub statuses: Statuses,
    pub action: Action,
    /// Turns before a firewarrior throws again (`firebolt::reload`).
    pub reload: u8,
    /// Pieces of wood carried (braves, 0 or 1).
    pub carrying: u8,
    /// The way round an obstacle it is on, for as long (`walk_towards`, `run_in_panic`), and its blocked steps.
    #[serde(default)]
    detour: Option<((i16, i16), Countdown)>,
    #[serde(default)]
    detours: crate::steer::Detours,
    /// Waypoints left on the way to `Walking::to`, next one last.
    route: Vec<(u16, u16)>,
    /// Whether `route` was planned for the current walk; false: plan on the next tick. A ground change does not
    /// clear it: the route is kept until a step on it is refused (docs/specs/units.md "Pathfinding").
    planned: bool,
    /// Where the current cast jump takes her when it ends (Teleport).
    teleport_to: Option<(u16, u16)>,
    /// The spell she is walking into range to cast (`walk_to_cast`), or that her cast jump releases (`CAST_RELEASE`).
    spell: Option<Spell>,
    /// The camp fire (centre) and ring point she is walking to, to go round it once there.
    to_fire: Option<((u16, u16), u8)>,
    /// A wildman's own walk to eat or drink once there (`wildman::tend_wildmen`).
    to_graze: Option<crate::wildman::GrazeWalk>,
    /// A wildman looks for a tree again from this tick (`wildman::tree_rest`).
    pub(crate) tree_rest_until: Tick,
    /// A wildman looks for a shore again from this tick (`wildman::shore_rest`).
    #[serde(default)]
    pub(crate) shore_rest_until: Tick,
    /// A wildman's stroll, its walk then its stand, ends at this tick (`wildman::stroll`).
    #[serde(default)]
    pub(crate) stroll_until: Tick,
    /// The tree (position) she is walking to, to cut it once there.
    to_tree: Option<(u16, u16)>,
    /// The piece of wood (position) she is walking to, to pick it up once there.
    to_wood: Option<(u16, u16)>,
    /// The building (stored corner) she is walking to the door of, to go in once there.
    to_house: Option<BuildingId>,
    /// The vault or totem she is walking to (its door, or a free spot around it), to pray there once there.
    to_shrine: Option<WorshipAt>,
    /// The vehicle she is walking to, to get on once there.
    to_vehicle: Option<crate::vehicle::VehicleId>,
    /// Chained orders, next first: started one by one each time the unit is idle (`GameMap::tick`).
    queue: Vec<Order>,
    /// The building a spy is out to set on fire (arson.rs): kept through fights, which only interrupt it, until
    /// it burns, is gone, the spy dies or gets another order.
    pub(crate) arson: Option<BuildingId>,
    /// The tree a spy is out to set on fire, the same way.
    #[serde(default)]
    pub(crate) tree_arson: Option<(u16, u16)>,
    /// The attack order a fight (`Unit::join` into a `Challenge` or `Melee`) put on hold, to pick back up
    /// (`Unit::release`) where it left off once the fight is behind it, even a fight cut short by a blast's push
    /// (rev/combat.md "Resuming a fight cut short by a push"): entering or being flung out of a fight
    /// never clears it, only dying or changing tribe do.
    resume_attack: Option<Target>,
    /// The building (its corner) it was pulled out of to fight at the door (wreck.rs): it goes back in once the
    /// fight is behind it, unless it dies, changes tribe or drops its plans first.
    return_home: Option<(u16, u16)>,
    /// A guard gone to fight an enemy it saw: it takes up its guard order again once the fight is behind it, unless it is
    /// given another order, dies or drops its plans first.
    #[serde(default)]
    guard_after: Option<Order>,
    /// Where it was walking when panic, fire or the sea cut in (`interrupt`): it walks on there once that is over
    /// (`go_idle`), as the original never clears a unit's orders on those (units.md "Interrupted, not forgotten").
    resume_walk: Option<(u16, u16)>,
    /// Patrol points to cycle through forever once more than one is set (units.md "Patrol orders"),
    /// independent of `queue`: a point is a shared id (`crate::patrol`), not an owned `Order`.
    patrol: crate::patrol::PatrolQueue,
    /// The cell a computer's guard only stands at (`crate::ai_guard`), claimed: the computer gives it nothing else to do
    /// and it finds nothing by itself (rev/ai.md "A standing guard stays claimed"). A direct order ends it.
    post: Option<(i32, i32)>,
    /// Consecutive ticks spent genuinely idle (nothing chained, no task, no patrol): reset to 0 the moment
    /// any of that changes. Checked at the start of each tick, so it counts whole ticks, not sub-tick
    /// progress. Drives auto-housing (`GameMap::tend_hut_doors`, `tend_auto_housing`, huts-and-training.md rule
    /// 3) and plan joining (`tend_auto_work`): ours for the original's per-person idle counter (rev/buildings.md
    /// "Repairs: who rebuilds a damaged building"), which only counts in its at-rest states.
    idle_ticks: u16,
    /// The tick and position the current `STUCK_WINDOW` progress check started from; `None` outside
    /// `Action::Walking`, or `Attacking` while out in the open (also walks towards a point via `approach`)
    /// - and always for the shaman, who already just stays Idle rather than ever being stranded.
    stuck_watch: Option<(Tick, (u16, u16))>,
    /// Since when it walks to the door of the building it attacks, or, once in (true), to its middle
    /// (`wreck::GameMap::tend_wrecking`).
    #[serde(default)]
    pub(crate) siege_walk: Option<(Tick, bool)>,
    /// Turns in a row it has not moved (capped): what it is doing may say walk while it waits (`stood_still`).
    still_ticks: u8,
    /// Its stranded grace timer (`stranded_check`), 0 whenever it is not stranded.
    stranded_for: u16,
    /// The turns left of a shuffle's hold (`crate::idle`): it has turned on the spot and stands still.
    shuffle: Option<Countdown>,
    /// Kneeling to its shaman while it stands idle (`crate::kneel`).
    kneel: Option<crate::kneel::Kneel>,
    /// The building (id) this brave is assigned to, `Order::Build`.
    pub work: Option<BuildingId>,
    /// How far it has come with gathering at a plan it works on.
    pub gather: crate::work::Gather,
    /// The building the unit is in: it walks out by its door before going anywhere.
    pub inside: Option<Inside>,
    /// The vehicle carrying it (`crate::vehicle`): it stands where the vehicle is and goes nowhere on its own.
    pub aboard: Option<crate::vehicle::VehicleId>,
    /// An Angel of Death's own state, its flight, kills and remaining life: `None` for everyone else, always
    /// `Some` for one (`GameMap::tend_angels_of_death`, `angel_of_death.rs`).
    pub angel: Option<crate::angel_of_death::Angel>,
    /// Turns it still trails smoke, with embers while above `TRAIL_EMBERS` (rev/spells.md "Blast push and flight"),
    /// only seen.
    #[serde(default)]
    pub trail: u8,
    /// Struck by lightning, it falls dead when this ends (`strike`).
    #[serde(default)]
    struck: Option<Countdown>,
    /// Pushed by a simple blast this turn (`blast_pushed`): this turn's move is two steps ("Blast push and flight").
    blast_pushed: bool,
    /// Walking on a direct move order (`Unit::order`, a player's or a script's): it may count as arrived short of
    /// its point (`arrived_near`). Internal walks (work, formations, gatherings) go all the way.
    pub(crate) ordered_move: bool,
    /// Extra world units a step on its current walk (`follow_route`): a convert walking off from its preacher
    /// ("Sermon and wildmen timings" [exe]: its speed plus up to a quarter); 0 again on any new order.
    pub(crate) brisk: u8,
    /// When a preacher converted it (sermon.rs): the conversion's flash rides on it for `sermon::FLASH` turns from
    /// then (client).
    pub converted: Option<Tick>,
    /// A new convert (the Convert spell's wildman, a sermon's convert): brought home by its computer tribe's task 5,
    /// or gone after `ai_converts::FRESH_IDLE` idle turns (`GameMap::tend_converts`).
    #[serde(default)]
    pub fresh: bool,
    /// When a hut bred it, and that hut's door point: a star shines there (rev/buildings.md "Breeding", client).
    #[serde(default)]
    pub bred: Option<(Tick, (u16, u16))>,
    /// The person her cast is on (`GameMap::cast_on`): the spell's shot follows it.
    cast_on: Option<UnitId>,
    /// An attack it holds aboard a vehicle, which takes it there (`GameMap::tend_riders`).
    #[serde(default)]
    pub riding_to: Option<Target>,
    /// Her walk to cast on foot (`steer`): straight at the target, no route.
    steer: Option<crate::steer::Steer>,
    /// How its formation moves it this turn, given just before (`WorldEvent::Led`, formation.rs) and used up by
    /// this turn's own step (`follow_lead`): never held between turns.
    #[serde(skip)]
    pub(crate) lead: Option<crate::formation::Lead>,
    /// Its last led step was refused (a building, a cliff, the sea): its formation lets it go next turn, ours
    /// standing in for the original's sidestep.
    lead_refused: bool,
    /// Turns walked on its current walk (capped): `formation::WALKED_TO_JOIN` before it may join a formation.
    pub(crate) walked: u8,
    /// Turns before it may try to join a formation again (`formation::COOLDOWN` after an attempt or leaving one).
    pub(crate) formation_cooldown: u8,
}

/// A unit on the ground and not tumbling: only `Unit::pickable` makes one, so whatever takes it can
/// never pick a flung or lifted unit.
#[derive(Clone, Copy, Debug)]
pub struct PickableUnit<'a>(&'a Unit);

impl std::ops::Deref for PickableUnit<'_> {
    type Target = Unit;

    fn deref(&self) -> &Unit {
        self.0
    }
}

/// A building a unit is in (or walking into): its stored corner and its door.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Inside {
    pub building: BuildingId,
    pub door: (u16, u16),
}

impl Unit {
    pub fn shaman(id: UnitId, site: &ReincarnationSite) -> Self {
        Unit::new(id, site.owner, UnitKind::Shaman, site.spawn_point())
    }

    /// A unit standing idle at `(x, z)` (world units), at full health.
    pub fn new(id: UnitId, owner: impl Into<Owner>, kind: UnitKind, (x, z): (u16, u16)) -> Self {
        Unit {
            id,
            owner: owner.into(),
            kind,
            x,
            z,
            facing: 0,
            health: Health::full(kind.max_health()),
            speed: kind.default_speed(),
            hurt: Hurt::default(),
            trail: 0,
            struck: None,
            blast_pushed: false,
            ordered_move: false,
            brisk: 0,
            converted: None,
            fresh: false,
            bred: None,
            cast_on: None,
            riding_to: None,
            steer: None,
            lead: None,
            lead_refused: false,
            walked: 0,
            formation_cooldown: 0,
            taunted: None,
            motion: Motion::STILL,
            statuses: Statuses::default(),
            action: Action::Idle,
            carrying: 0,
            detour: None,
            detours: crate::steer::Detours::default(),
            reload: 0,
            route: Vec::new(),
            planned: false,
            teleport_to: None,
            spell: None,
            to_fire: None,
            to_graze: None,
            tree_rest_until: Tick::ZERO,
            shore_rest_until: Tick::ZERO,
            stroll_until: Tick::ZERO,
            to_tree: None,
            to_wood: None,
            to_house: None,
            to_shrine: None,
            to_vehicle: None,
            queue: Vec::new(),
            arson: None,
            tree_arson: None,
            resume_attack: None,
            return_home: None,
            guard_after: None,
            resume_walk: None,
            patrol: crate::patrol::PatrolQueue::default(),
            post: None,
            idle_ticks: 0,
            stuck_watch: None,
            siege_walk: None,
            still_ticks: 0,
            stranded_for: 0,
            kneel: None,
            shuffle: None,
            work: None,
            gather: Default::default(),
            inside: None,
            aboard: None,
            angel: None,
        }
    }

    /// Every person walks (vehicles will sail or fly).
    pub fn mobility(&self) -> Mobility {
        Mobility::Walk
    }

    /// On a task: building, carrying wood, or on the way to a tree, wood, a door, a place to pray, a
    /// camp fire or a vehicle.
    pub fn busy(&self) -> bool {
        self.work.is_some()
            || self.carrying > 0
            || self.to_tree.is_some()
            || self.to_wood.is_some()
            || self.to_house.is_some()
            || self.to_shrine.is_some()
            || self.to_fire.is_some()
            || self.to_vehicle.is_some()
    }

    /// Kneeling to its shaman (`crate::kneel`): only while it stands idle.
    pub fn kneeling(&self) -> Option<crate::kneel::Kneel> {
        self.kneel.filter(|_| self.action == Action::Idle)
    }

    pub(crate) fn kneel(&mut self, kneel: crate::kneel::Kneel) {
        (self.kneel, self.shuffle) = (Some(kneel), None);
    }

    pub(crate) fn stand_up(&mut self) {
        self.kneel = None;
    }

    /// Holding still after a shuffle's turn (`crate::idle`).
    pub fn shuffling(&self) -> bool {
        self.shuffle.is_some()
    }

    /// A follower standing idle on the ground (rev/people.md "Bored poses"): every `idle::CHECK` it may
    /// shuffle, turning ±135° on the spot and holding still; anything else to do drops the shuffle.
    fn stand_idle(&mut self, now: Tick) {
        let follower = !matches!(self.kind, UnitKind::Wildman | UnitKind::AngelOfDeath);
        if !(follower
            && self.truly_idle()
            && self.in_the_open()
            && !self.motion.airborne()
            && self.is_alive())
        {
            self.shuffle = None;
            return;
        }
        if self.kneel.is_some() {
            return;
        }
        if let Some(mut left) = self.shuffle {
            self.shuffle = (!left.tick()).then_some(left);
        } else if let Some(crate::idle::Fidget::Shuffle { hold }) = crate::idle::roll(self.id, now)
        {
            self.facing = crate::idle::turned(self.facing, hold);
            self.shuffle = Some(Countdown::new(hold));
        }
    }

    /// Genuinely idle, with nothing at all lined up: not just `Action::Idle`, but no task, nothing
    /// chained and no patrol either - the gate `idle_ticks` counts against.
    pub(crate) fn truly_idle(&self) -> bool {
        self.action == Action::Idle
            && !self.busy()
            && self.queue.is_empty()
            && self.patrol.is_empty()
    }

    /// Consecutive ticks spent genuinely idle (`truly_idle`); 0 the instant that stops being true.
    pub fn idle_ticks(&self) -> u16 {
        self.idle_ticks
    }

    /// The cell it is claimed to stand guard at, if any.
    pub fn post(&self) -> Option<(i32, i32)> {
        self.post
    }

    pub(crate) fn set_post(&mut self, post: Option<(i32, i32)>) {
        self.post = post;
    }

    /// Neither in a building nor aboard a vehicle: out where spells, fire and fighters reach it.
    pub fn in_the_open(&self) -> bool {
        self.inside.is_none() && self.aboard.is_none()
    }

    /// A living person of a tribe, for the tribe-out check: not a wildman, an Angel of Death or a ghost
    /// (rev/turn.md "Tribe-out check: every 16 turns"); housed or aboard counts.
    pub fn is_person(&self) -> bool {
        self.is_alive()
            && !self.statuses.ghost
            && !matches!(self.kind, UnitKind::Wildman | UnitKind::AngelOfDeath)
    }

    pub fn is_alive(&self) -> bool {
        !matches!(
            self.action,
            Action::Dying { .. } | Action::Dead { .. } | Action::Spirit { .. }
        )
    }

    /// The tribe that last hit it through `GameMap::damage`, if any and not healed away since.
    pub fn last_attacker(&self) -> Option<Owner> {
        self.hurt.attacker()
    }

    /// Grabbed by the Angel of Death `angel` (angel_of_death.rs): its death, however it comes, is that angel's kill.
    pub(crate) fn seized_by(&mut self, angel: UnitId) {
        self.hurt.seized_by(angel);
    }

    /// The angel that seized it, if any, forgotten once asked.
    pub(crate) fn take_seizer(&mut self) -> Option<UnitId> {
        self.hurt.take_seizer()
    }

    /// What killed it, once it has (`GameMap::damage`'s own `kind`).
    pub fn death_cause(&self) -> Option<DamageKind> {
        self.hurt.cause()
    }

    /// Flung (tumbling) or off the ground: it cannot be picked, nor taken on.
    pub fn thrown(&self) -> bool {
        matches!(self.action, Action::Tumbling | Action::Whirled { .. }) || self.motion.airborne()
    }

    /// Thrown, or listening to a preacher: no order reaches it and its player cannot
    /// select it.
    pub fn locked(&self) -> bool {
        self.thrown()
            || matches!(
                self.action,
                Action::Listening { .. }
                    | Action::Imprisoned { .. }
                    | Action::Freed { .. }
                    | Action::BuildingSite(_)
            )
    }

    /// Orders change what it does: not while drowning, tumbling, dying or dead, nor off the ground.
    pub(crate) fn takes_orders(&self) -> bool {
        self.action.can_take_orders() && !self.motion.airborne()
    }

    /// The unit as something the player may pick (hover, select), None while `thrown`.
    pub fn pickable(&self) -> Option<PickableUnit<'_>> {
        (!self.thrown()).then_some(PickableUnit(self))
    }

    /// Cell holding the unit.
    pub fn cell(&self) -> (i32, i32) {
        (cell_of(self.x), cell_of(self.z))
    }

    /// Teleport: the cast jump, then she is at `to` (if she can still stand there by then).
    /// Ignored while drowning, dying or dead; another order before the jump ends cancels it.
    pub fn cast_teleport(&mut self, to: (u16, u16)) {
        if self.takes_orders() {
            self.order(Order::Cast);
            self.teleport_to = Some(to);
        }
    }

    /// Moves it to `to` at once, whatever it was doing (a totem's teleport, worship.md "Gifts"): it forgets its plans
    /// and drops in from a cell up (`Action::Landing`). Not while drowning, dying or dead; the caller takes it off
    /// its vehicle first.
    pub(crate) fn teleport(&mut self, to: (u16, u16), terrain: &Heightmap) {
        if self.takes_orders() {
            self.drop_plans();
            self.land_at(to, terrain);
        }
    }

    fn land_at(&mut self, to: (u16, u16), terrain: &Heightmap) {
        (self.x, self.z) = to;
        (self.inside, self.aboard) = (None, None);
        let below = terrain.height_at(to.0 as u32, to.1 as u32, WORLD_UNITS_PER_CELL);
        self.motion = Motion::flying(Velocity::ZERO, below + LANDING_DROP);
        self.action = Action::Landing;
    }

    /// The person her coming cast is on, kept while she walks into range.
    pub(crate) fn aim_on(&mut self, on: Option<UnitId>) {
        self.cast_on = on;
    }

    pub(crate) fn aimed_on(&self) -> Option<UnitId> {
        self.cast_on
    }

    /// Her cast jump, releasing `spell`, cast on the person `on` if any, `CAST_RELEASE` into it
    /// (`UnitEvent::Released`); whether she took it. Ignored while drowning, dying or dead; another order before the
    /// release cancels it.
    pub fn cast_spell(&mut self, spell: Spell, on: Option<UnitId>) -> bool {
        if !self.takes_orders() {
            return false;
        }
        self.order(Order::Cast);
        (self.spell, self.cast_on) = (Some(spell), on);
        true
    }

    /// Walks to `to` (world units) to cast `spell` once within range (`GameMap::cast_when_in_range`); whether she
    /// took it. Another order on the way cancels it.
    pub fn walk_to_cast(&mut self, spell: Spell, to: (u16, u16), speed: i32) -> bool {
        if !self.takes_orders() {
            return false;
        }
        self.order(Order::MoveTo { x: to.0, z: to.1 });
        self.spell = Some(spell);
        self.steer = Some(crate::steer::Steer::new((self.x, self.z), to, speed));
        true
    }

    /// Aboard a vehicle, she casts `spell` once it has been brought within range (`GameMap::cast_when_in_range`);
    /// whether she took it.
    pub fn ride_to_cast(&mut self, spell: Spell) -> bool {
        if !self.takes_orders() || self.aboard.is_none() {
            return false;
        }
        self.spell = Some(spell);
        true
    }

    /// A direct move order with nothing to do at its end: it may count as arrived short of its point
    /// (`arrived_near`).
    pub(crate) fn plain_walk(&self) -> bool {
        self.ordered_move && self.spell.is_none()
    }

    /// In range on her walk to cast: she stops where she is, still holding the spell, to cast it on the next turn
    /// (`GameMap::cast_when_in_range`).
    pub fn halt_to_cast(&mut self) {
        if matches!(self.action, Action::Walking { .. }) && self.spell.is_some() {
            (self.route, self.planned, self.steer) = (Vec::new(), false, None);
            self.action = Action::Idle;
        }
    }

    /// The spell she is walking into range to cast, if any.
    pub fn walking_to_cast(&self) -> Option<Spell> {
        let uncast = self.steer.is_some_and(|s| s.uncast.is_some());
        self.spell
            .filter(|_| !uncast && !matches!(self.action, Action::Casting { .. }))
    }

    /// In range on her walk to cast, but with no charge left: she walks on towards the target `UNCAST_TURNS` more,
    /// then stops and forgets the spell (rev/spells.md "Walk-to-cast (person state 38) and move arrival").
    pub fn walk_on_uncast(&mut self) {
        let Some(to) = self.spell.and_then(|s| s.aim_point()) else {
            return;
        };
        let mut steer = crate::steer::Steer::new((self.x, self.z), to, self.speed);
        steer.uncast = Some(crate::steer::UNCAST_TURNS);
        self.steer = Some(steer);
        self.action = Action::Walking { to };
    }

    /// Where the current cast jump takes her, if anywhere.
    pub fn teleport_target(&self) -> Option<(u16, u16)> {
        self.teleport_to
    }

    /// The camp fire (centre) she is going round or walking to, if any.
    pub fn campfire(&self) -> Option<(u16, u16)> {
        match self.action {
            Action::AroundFire { fire, .. } => Some(fire),
            Action::Walking { .. } | Action::Stranded { .. } => self.to_fire.map(|(fire, _)| fire),
            _ => None,
        }
    }

    /// A direct order: replaces the chained ones and the whole patrol. Ignored while drowning, dying or dead.
    pub fn order(&mut self, order: Order) {
        if !self.takes_orders() {
            return;
        }
        self.queue.clear();
        self.patrol.clear();
        self.guard_after = None;
        self.start(order);
        self.note_ordered(&order);
    }

    /// `order` was given to it directly (a player's or a script's): a move then may count as arrived short of its
    /// point (`arrived_near`).
    pub(crate) fn note_ordered(&mut self, order: &Order) {
        self.brisk = 0;
        self.ordered_move =
            matches!(order, Order::MoveTo { .. }) && matches!(self.action, Action::Walking { .. });
    }

    /// The tree (position) she is cutting or walking to cut, if any.
    pub fn cutting(&self) -> Option<(u16, u16)> {
        match self.action {
            Action::Chopping { tree, .. } => Some(tree),
            Action::Walking { .. } | Action::Stranded { .. } => self.to_tree,
            _ => None,
        }
    }

    /// The piece of wood (position) she is walking to or picking up, if any.
    pub fn fetching(&self) -> Option<(u16, u16)> {
        match self.action {
            Action::PickingUpWood { at, .. } => Some(at),
            Action::Walking { .. } | Action::Stranded { .. } => self.to_wood,
            _ => None,
        }
    }

    /// Walks to `stand`, then cuts the tree at `tree`.
    pub fn go_cut(&mut self, tree: (u16, u16), stand: (u16, u16)) {
        self.start(Order::MoveTo {
            x: stand.0,
            z: stand.1,
        });
        if self.action.can_take_orders() {
            self.to_tree = Some(tree);
        }
    }

    /// A wildman's own walk to `at`, then eats (`drink` false) or drinks (`drink` true) there
    /// (`wildman::tend_wildmen`).
    pub fn go_graze(&mut self, walk: crate::wildman::GrazeWalk) {
        self.start(Order::MoveTo {
            x: walk.at.0,
            z: walk.at.1,
        });
        if self.action.can_take_orders() {
            self.to_graze = Some(walk);
        }
    }

    /// A wildman walks inland to `to` and does not wander off before `until` (`WorldEvent::StepInland`).
    pub(crate) fn step_inland(&mut self, to: (u16, u16), until: Tick) {
        self.start(Order::MoveTo { x: to.0, z: to.1 });
        if self.tree_rest_until.since(until) < 0 {
            self.tree_rest_until = until;
        }
        if self.shore_rest_until.since(until) < 0 {
            self.shore_rest_until = until;
        }
        self.stroll_until = until;
    }

    /// The walk to eat or drink it is on, if any.
    pub(crate) fn graze_walk(&self) -> Option<crate::wildman::GrazeWalk> {
        self.to_graze.filter(|_| {
            matches!(
                self.action,
                Action::Walking { .. } | Action::Stranded { .. }
            )
        })
    }

    /// Ends its walk to eat or drink there: it starts on the meal (`wildman::meal_ticks`, the tree rest from now)
    /// or the drink (`wildman::drink_ticks`, the shore rest from now), facing what it eats.
    pub(crate) fn start_grazing(&mut self, now: Tick) {
        let Some(walk) = self.to_graze.take() else {
            return;
        };
        let length = if walk.drink {
            crate::wildman::drink_ticks(self.id, now)
        } else {
            crate::wildman::meal_ticks(self.id, now)
        };
        if walk.drink {
            self.shore_rest_until = now + crate::wildman::shore_rest(self.id, now);
        } else {
            self.tree_rest_until = now + crate::wildman::tree_rest(self.id, now);
        }
        let (dx, dz) = (
            torus_delta(self.x, walk.at.0),
            torus_delta(self.z, walk.at.1),
        );
        if (dx, dz) != (0, 0) {
            self.facing = octant(dx, dz);
        }
        (self.route, self.planned) = (Vec::new(), false);
        self.action = Action::Grazing {
            drink: walk.drink,
            at: walk.at,
            left: Countdown::new(length),
        };
    }

    /// Gives up its walk to eat or drink, or its meal.
    pub(crate) fn stop_grazing(&mut self) {
        self.to_graze = None;
        self.go_idle();
    }

    /// Walks to `door`, then goes into the building `building` (id, `UnitEvent::AtDoor`).
    pub fn go_enter(&mut self, building: BuildingId, door: (u16, u16)) {
        self.start(Order::MoveTo {
            x: door.0,
            z: door.1,
        });
        if self.action.can_take_orders() {
            self.to_house = Some(building);
        }
    }

    /// Walks to `stand` (a vault's door, or a free spot around a totem), then prays `at` it once there
    /// (`Action::Worshipping`).
    pub fn go_worship(&mut self, at: WorshipAt, stand: (u16, u16)) {
        self.start(Order::MoveTo {
            x: stand.0,
            z: stand.1,
        });
        if self.action.can_take_orders() {
            self.to_shrine = Some(at);
        }
    }

    /// Walks to `stand`, then gets on the vehicle `vehicle` (`UnitEvent::AtVehicle`).
    pub fn go_board(&mut self, vehicle: crate::vehicle::VehicleId, stand: (u16, u16)) {
        self.start(Order::MoveTo {
            x: stand.0,
            z: stand.1,
        });
        if self.action.can_take_orders() {
            self.to_vehicle = Some(vehicle);
        }
    }

    /// Walks onto the piece of wood at `at`, then picks it up.
    pub fn go_pick(&mut self, at: (u16, u16)) {
        self.start(Order::MoveTo { x: at.0, z: at.1 });
        if self.action.can_take_orders() {
            self.to_wood = Some(at);
        }
    }

    /// The building `building` is gone: in the open if it was inside, whatever it was doing goes on from there.
    pub(crate) fn leave_removed(&mut self, building: BuildingId) {
        if self.inside.is_some_and(|i| i.building == building) {
            (self.inside, self.planned) = (None, false);
            self.route.clear();
        }
    }

    /// Standing by the door of the building `inside`, walks in straight to `to`.
    pub fn enter(&mut self, inside: Inside, to: (u16, u16)) {
        if self.action.can_take_orders() {
            self.start(Order::Stop);
            self.inside = Some(inside);
            self.action = Action::Entering { to };
        }
    }

    /// Of a vehicle hut's crew, come to the hut and with nothing to do: milling about outside or still inside.
    pub(crate) fn idle_in_crew(&self) -> bool {
        self.carrying == 0
            && self.fetching().is_none()
            && (self.is_free() || matches!(self.action, Action::Walking { .. }))
            && (self.inside.is_some() || self.gather != crate::work::Gather::New)
    }

    /// Idle, or only holding a piece of wood before putting it down: free for the next order.
    pub fn is_free(&self) -> bool {
        matches!(
            self.action,
            Action::Idle | Action::Holding { .. } | Action::Hammering
        )
    }

    /// Forgets the chained orders (a direct order replaces them).
    pub fn clear_queue(&mut self) {
        if self.action.can_take_orders() {
            self.queue.clear();
        }
    }

    /// The kind of order it is carrying out, None with nothing ordered (or something happening to it).
    pub fn errand(&self) -> Option<crate::errand::Errand> {
        use crate::errand::Errand;
        match self.action {
            Action::Attacking { .. }
            | Action::Throwing { .. }
            | Action::Hacking { .. }
            | Action::BreakingIn { .. }
            | Action::Challenge { .. }
            | Action::Melee { .. } => return Some(Errand::Attack),
            Action::Dying { .. } | Action::Dead { .. } | Action::Spirit { .. } => return None,
            _ => {}
        }
        if self.arson.is_some() || self.tree_arson.is_some() {
            return Some(Errand::Arson);
        }
        if self.work.is_some() {
            return Some(Errand::Work);
        }
        match self.action {
            Action::Walking { .. } | Action::Stranded { .. } => {
                Some(if let Some(vehicle) = self.to_vehicle {
                    Errand::Board(vehicle)
                } else if self.to_shrine.is_some() {
                    Errand::Pray
                } else if self.to_house.is_some() {
                    Errand::Enter
                } else if self.to_tree.is_some() || self.to_wood.is_some() {
                    Errand::Gather
                } else {
                    Errand::Move
                })
            }
            Action::Entering { .. } | Action::Queuing { .. } => Some(Errand::Enter),
            Action::Chopping { .. } | Action::PickingUpWood { .. } => Some(Errand::Gather),
            Action::Worshipping { .. } => Some(Errand::Pray),
            Action::AroundFire { .. } | Action::Guarding { .. } => Some(Errand::Guard),
            _ => None,
        }
    }

    /// Chained orders still to come, next first.
    pub fn queued(&self) -> &[Order] {
        &self.queue
    }

    /// Patrol points still to cycle through, next (the one just reached) first.
    pub fn queued_patrol(&self) -> &crate::patrol::PatrolQueue {
        &self.patrol
    }

    /// Forgets the whole patrol (any ordinary order, direct or chained, cancels it the same way).
    pub(crate) fn clear_patrol(&mut self) {
        if self.action.can_take_orders() {
            self.patrol.clear();
        }
    }

    /// Appends `point` to the patrol (a new point in an existing sequence, or the first one started
    /// right after); whether it fit (`PatrolQueue::push_back`, false past `PATROL_CAPACITY`).
    pub(crate) fn add_patrol_point(&mut self, point: crate::patrol::PatrolPointId) -> bool {
        self.action.can_take_orders() && self.patrol.push_back(point)
    }

    /// Drops `point` from the patrol, whatever the unit is doing.
    pub(crate) fn drop_patrol_point(&mut self, point: crate::patrol::PatrolPointId) {
        self.patrol.remove(point);
    }

    /// The point just reached moves to the back of the patrol; the new front (`GameMap::advance_patrols`).
    pub(crate) fn patrol_advance(&mut self) -> Option<crate::patrol::PatrolPointId> {
        self.patrol.advance()
    }

    /// Chains `order` after the current action and the orders already chained.
    pub fn enqueue(&mut self, order: Order) {
        if self.action.can_take_orders() {
            self.queue.push(order);
        }
    }

    /// Chains `order` before the orders matching `last` that end the chain.
    pub(crate) fn enqueue_before(&mut self, order: Order, last: impl Fn(&Order) -> bool) {
        if self.action.can_take_orders() {
            let at = self
                .queue
                .iter()
                .rposition(|o| !last(o))
                .map_or(0, |k| k + 1);
            self.queue.insert(at, order);
        }
    }

    /// Chains `order` for when it is back on its feet, thrown or not: what it was doing is over.
    pub(crate) fn chain_after_landing(&mut self, order: Order) {
        if self.is_alive() {
            self.queue = vec![order];
        }
    }

    /// The chained orders of someone it stands in for (a trainee's, given to the specialist made of it).
    pub(crate) fn take_chain_of(&mut self, other: &Unit) {
        self.queue = other.queue.clone();
    }

    /// Takes the next chained order, if any.
    pub fn pop_queued(&mut self) -> Option<Order> {
        (!self.queue.is_empty()).then(|| self.queue.remove(0))
    }

    /// Starts `order` now, keeping the chained ones. Ignored while drowning, dying or dead, and for a disguise,
    /// which never changes what it does (`GameMap::disguise`).
    pub fn start(&mut self, order: Order) {
        if !self.takes_orders() || matches!(order, Order::Disguise { .. }) {
            return;
        }
        (
            self.route,
            self.planned,
            self.teleport_to,
            self.spell,
            self.to_fire,
        ) = (Vec::new(), false, None, None, None);
        (
            self.to_tree,
            self.to_wood,
            self.to_house,
            self.to_shrine,
            self.to_vehicle,
            self.to_graze,
        ) = (None, None, None, None, None, None);
        (self.ordered_move, self.steer, self.resume_walk) = (false, None, None);
        (self.walked, self.lead_refused) = (0, false);
        self.action = match order {
            Order::MoveTo { x, z } => Action::Walking { to: (x, z) },
            Order::Campfire { fire, point } => {
                self.to_fire = Some((fire, point));
                Action::Walking {
                    to: campfire::ring_point(fire, point),
                }
            }
            Order::Cast => Action::Casting {
                left: Countdown::new(CAST_TICKS),
            },
            Order::Stop
            | Order::FetchWood
            | Order::PickUp { .. }
            | Order::Build { .. }
            | Order::Enter { .. }
            | Order::Worship { .. }
            | Order::Attack { .. }
            | Order::Board { .. }
            | Order::GetOff
            | Order::Guard
            | Order::Disguise { .. }
            | Order::Arson { .. }
            | Order::BurnTree { .. } => Action::Idle,
            Order::CutTree { tree } => {
                self.to_tree = Some(tree);
                Action::Walking { to: tree }
            }
        };
    }

    /// One simulation step. `site` is where the unit reincarnates.
    pub fn tick(
        &mut self,
        now: Tick,
        ground: &impl Ground,
        site: Option<&ReincarnationSite>,
    ) -> Option<UnitEvent> {
        if let Some(left) = &mut self.struck
            && left.tick()
        {
            self.struck = None;
            self.die(true);
            return Some(UnitEvent::Died);
        }
        let lead = self
            .lead
            .take()
            .filter(|l| *l != crate::formation::Lead::Left);
        self.walked = if matches!(self.action, Action::Walking { .. }) {
            self.walked.saturating_add(1)
        } else {
            0
        };
        self.formation_cooldown = self.formation_cooldown.saturating_sub(1);
        self.idle_ticks = if self.truly_idle() && self.post.is_none() {
            self.idle_ticks.saturating_add(1)
        } else {
            0
        };
        if !matches!(self.action, Action::Stranded { .. }) {
            self.stranded_for = 0;
        }
        if self.action != Action::Idle {
            self.kneel = None;
        }
        if self.action != Action::Idle {
            self.shuffle = None;
        }
        // Walking always counts; Attacking only while actually out in the open trying to walk somewhere
        // (`approach`) - aboard a vehicle it can legitimately sit still for good (firing from a stationary
        // boat). Guarding is deliberately NOT covered: a guard settled into its own orbit point
        // (`crate::guard::orbit_point`) is expected to stand still for a stretch between each slow nudge
        // around the ring, which this would otherwise mistake for being stuck.
        // An attacker already near its target is waiting its turn at a busy fight, not stuck.
        // A formation member waiting for its leader stands still on purpose.
        let stuck_to = match self.action {
            Action::Walking { to } if self.kind != UnitKind::Shaman && lead.is_none() => Some(to),
            Action::Attacking { to, .. }
                if self.kind != UnitKind::Shaman
                    && self.in_the_open()
                    && crate::map::torus_dist2(to, (self.x, self.z)) > WAITING_NEAR.pow(2) =>
            {
                Some(to)
            }
            _ => None,
        };
        match stuck_to {
            Some(to) => {
                let (since, mark) = *self.stuck_watch.get_or_insert((now, (self.x, self.z)));
                if now.since(since) as u32 >= STUCK_WINDOW.get() {
                    self.stuck_watch = None;
                    if crate::map::torus_dist2(mark, (self.x, self.z))
                        < (STUCK_MIN_PROGRESS as i64).pow(2)
                    {
                        self.action = Action::Stranded { to };
                    }
                }
            }
            None => self.stuck_watch = None,
        }
        let terrain = ground.terrain();
        // A climbing spirit is airborne too (`motion.height`, for the client's own existing lift-drawing) but
        // never subject to gravity or a touchdown - it has its own, simpler, ungoverned rise in its own branch
        // below instead of going through the general physics step meant for a thrown or falling person.
        let blast_pushed = std::mem::take(&mut self.blast_pushed);
        self.trail = self.trail.saturating_sub(1);
        let blown_on_ground = self.sliding();
        self.slide_if_steep(ground.terrain());
        if self.motion.airborne()
            && !matches!(self.action, Action::Spirit { .. } | Action::Whirled { .. })
        {
            let below =
                |(x, z): (u16, u16)| terrain.height_at(x as u32, z as u32, WORLD_UNITS_PER_CELL);
            let step = if blast_pushed {
                physics::launch
            } else {
                physics::step
            };
            let (from, before) = ((self.x, self.z), self.motion.velocity);
            let mut touchdown;
            ((self.x, self.z), self.motion, touchdown) = step(from, self.motion, below);
            let bounced = physics::bounce(from, (self.x, self.z), (before.x, before.z), |c| {
                ground.walled(c)
            });
            if let Some((free, (x, z))) = bounced {
                let turned = |now: i16, sign: i16| now.abs() * sign.signum();
                (self.x, self.z) = free;
                let v = &mut self.motion.velocity;
                (v.x, v.z) = (turned(v.x, x), turned(v.z, z));
                if let Some(t) = &mut touchdown {
                    t.slide = (turned(t.slide.0, x), turned(t.slide.1, z));
                }
            }
            if let Some(touchdown) = touchdown
                && let Some(event) = self.touch_down(ground, touchdown)
            {
                return Some(event);
            }
        }
        let mut settled = false;
        if blown_on_ground && self.sliding() {
            let at;
            (at, self.motion.velocity, settled) = physics::blown_ground_turn(
                terrain,
                (self.x, self.z),
                self.motion.velocity,
                self.speed,
            );
            let v = self.motion.velocity;
            let bounced = physics::bounce((self.x, self.z), at, (v.x, v.z), |c| ground.walled(c));
            let (dx, dz) = (torus_delta(self.x, at.0), torus_delta(self.z, at.1));
            if (dx, dz) != (0, 0) {
                self.facing = octant(dx, dz);
            }
            (self.x, self.z) = at;
            if let Some((free, (x, z))) = bounced {
                (self.x, self.z) = free;
                self.motion.velocity = Velocity::new(x, 0, z);
            }
        }
        if self.aboard.is_some()
            && self.is_alive()
            && !matches!(
                self.action,
                Action::Casting { .. }
                    | Action::Boarding { .. }
                    | Action::Attacking { .. }
                    | Action::Throwing { .. }
            )
        {
            // Carried: only a cast, the jump in, or a firewarrior's attack goes on aboard.
            self.action = Action::Idle;
            return None;
        }
        // An Angel of Death flies its own way (`flight`, not `motion`): never subject to the ordinary
        // drowning check. Neither is its grabbed victim: carried wherever the angel goes, including over the sea.
        if self.is_alive()
            && self.aboard.is_none()
            && !self.motion.airborne()
            && self.action != Action::Tumbling
            && self.angel.is_none()
            && !matches!(
                self.action,
                Action::Grabbed { .. } | Action::Drowning { .. }
            )
            && is_sea(terrain, self.cell())
        {
            self.interrupt();
            self.action = Action::Drowning { sunk: 0 };
        }
        match self.action {
            Action::Idle => self.stand_idle(now),
            Action::Hammering | Action::Worshipping { .. } => {}
            Action::AroundFire {
                fire, point, spot, ..
            } => self.guard_fire(fire, point, spot, ground),
            Action::Walking { to } | Action::Stranded { to } if self.inside.is_some() => {
                // Out by the door first, then on.
                let door = self.inside.map_or(to, |i| i.door);
                self.action = Action::Walking { to };
                match self.step_out(door, ground) {
                    Step::Moved => {}
                    Step::Arrived => (self.inside, self.planned) = (None, false),
                    // The door is blocked: she stays in.
                    Step::Blocked => self.action = Action::Idle,
                }
            }
            Action::Attacking { to, .. } if self.in_the_open() => self.close_in(to, ground),
            Action::Guarding { to, .. } if self.in_the_open() => self.escort(to, ground),
            Action::Queuing { at, .. } => {
                self.approach(at, ground);
                if self.route.is_empty() && (self.x, self.z) != at && self.planned {
                    self.action = Action::Stranded { to: at };
                }
            }
            Action::Attacking { .. } => {}
            Action::Guarding { .. } => {}
            Action::Hacking { .. } => {}
            Action::BreakingIn {
                building,
                to,
                to_middle,
            } => {
                if self.step_towards(to, ground, self.speed) == Step::Blocked {
                    self.action = Action::BreakingIn {
                        building,
                        to: (self.x, self.z),
                        to_middle,
                    };
                }
            }
            Action::Arson { .. } | Action::TreeArson { .. } => {}
            // All driven by `GameMap::tend_angels_of_death`, same shape as `Attacking`/`tend_attacks`.
            Action::Hunting
            | Action::Closing { .. }
            | Action::Carrying { .. }
            | Action::Grabbed { .. }
            | Action::Whirled { .. } => {}
            Action::Throwing { target, mut left } => {
                self.action = match left.tick() {
                    false => Action::Throwing { target, left },
                    true => Action::Attacking {
                        target,
                        to: (self.x, self.z),
                    },
                };
            }
            Action::Challenge { challenge, role } => {
                self.action = Action::Challenge {
                    challenge,
                    role: self.play(role, ground),
                }
            }
            Action::Melee {
                melee,
                place,
                stance,
            } => {
                self.action = Action::Melee {
                    melee,
                    place,
                    stance: self.fight(place, stance, ground),
                }
            }
            Action::Listening {
                preacher,
                mut sitting,
                left,
                attempts,
            } => {
                sitting.tick();
                self.action = Action::Listening {
                    preacher,
                    sitting,
                    left,
                    attempts,
                };
            }
            Action::Preaching(_) => {}
            Action::Entering { to } => {
                if self.step_towards(to, ground, self.speed) != Step::Moved {
                    self.action = Action::Idle;
                }
            }
            Action::Walking { to } if self.steer.is_some() => self.steer_step(now, to, ground),
            Action::Walking { .. } if let Some(lead) = lead => self.follow_lead(lead, ground),
            Action::Walking { to } | Action::Stranded { to } => {
                let stranded_check = matches!(self.action, Action::Stranded { .. })
                    && STRANDED_CHECK.fires(now, self.id.raw());
                if !self.planned && self.brisk == 0 {
                    self.brisk = walk_extra(self.id, now, self.speed);
                }
                if !self.planned || stranded_check {
                    self.plan(to, ground, true);
                }
                if let Action::Walking { .. } = self.action {
                    self.follow_route(to, ground);
                    if self.plain_walk()
                        && ARRIVAL_CHECK.fires(now, 0)
                        && arrived_near((self.x, self.z), to, self.kind)
                    {
                        (self.route, self.planned, self.action) = (Vec::new(), false, Action::Idle);
                    }
                    if self.action == Action::Idle {
                        if let Some((fire, point)) = self.to_fire.take() {
                            self.action = Action::AroundFire {
                                fire,
                                point,
                                stepping: false,
                                spot: None,
                            };
                        } else if let Some(tree) = self.to_tree.take() {
                            let (dx, dz) =
                                (torus_delta(self.x, tree.0), torus_delta(self.z, tree.1));
                            if (dx, dz) != (0, 0) {
                                self.facing = octant(dx, dz);
                            }
                            self.action = Action::Chopping {
                                tree,
                                left: Countdown::new(CHOP_TICKS),
                            };
                        } else if let Some(at) = self.to_wood.take() {
                            self.action = Action::PickingUpWood {
                                at,
                                left: Countdown::new(PICK_TICKS),
                            };
                        } else if let Some(building) = self.to_house.take() {
                            return Some(UnitEvent::AtDoor { building });
                        } else if let Some(at) = self.to_shrine.take() {
                            self.action = Action::Worshipping { at };
                        } else if let Some(vehicle) = self.to_vehicle.take() {
                            return Some(UnitEvent::AtVehicle { vehicle });
                        } else if self.to_graze.is_some() {
                            self.start_grazing(now);
                        }
                    }
                }
            }
            Action::Grazing {
                drink,
                at,
                mut left,
            } => {
                self.action = if left.tick() {
                    Action::Idle
                } else {
                    Action::Grazing { drink, at, left }
                };
            }
            Action::Holding { mut left } => {
                if left.tick() {
                    self.action = Action::Idle;
                    return Some(UnitEvent::PutDown);
                }
                self.action = Action::Holding { left };
            }
            Action::Flattening { at, mut left } => {
                if left.tick() {
                    self.action = Action::Idle;
                    return Some(UnitEvent::Jumped { at });
                }
                self.action = Action::Flattening { at, left };
            }
            Action::Building { mut left } => {
                if left.tick() {
                    self.action = Action::Idle;
                    return Some(UnitEvent::Built);
                }
                self.action = Action::Building { left };
            }
            Action::PickingUpWood { at, mut left } => {
                if left.tick() {
                    self.action = Action::Idle;
                    return Some(UnitEvent::PickedUp { at });
                }
                self.action = Action::PickingUpWood { at, left };
            }
            Action::Chopping { tree, mut left } => {
                if left.tick() {
                    self.action = Action::Idle;
                    return Some(UnitEvent::Chopped { tree });
                }
                self.action = Action::Chopping { tree, left };
            }
            Action::Casting { mut left } => {
                if !left.tick() {
                    self.action = Action::Casting { left };
                    let release = (left.done() == CAST_RELEASE)
                        .then(|| self.spell.take())
                        .flatten();
                    let on = self.cast_on;
                    return release.map(|spell| UnitEvent::Released { spell, on });
                }
                self.action = Action::Idle;
                if let Some(to) = self
                    .teleport_to
                    .take()
                    .filter(|&to| ground.passable(self.mobility(), (cell_of(to.0), cell_of(to.1))))
                {
                    self.land_at(to, terrain);
                }
            }
            Action::Landing => {}
            Action::Boarding { from, mut left } => {
                self.action = if left.tick() {
                    Action::Idle
                } else {
                    Action::Boarding { from, left }
                }
            }
            Action::Alighting {
                from,
                height,
                mut left,
            } => {
                self.action = if left.tick() {
                    Action::Idle
                } else {
                    Action::Alighting { from, height, left }
                }
            }
            Action::Scattering { heading, mut left } => {
                let to = (
                    self.x
                        .wrapping_add((heading.0 as i32 * self.speed / 1024) as u16),
                    self.z
                        .wrapping_add((heading.1 as i32 * self.speed / 1024) as u16),
                );
                self.action =
                    if left.tick() || self.step_towards(to, ground, self.speed) == Step::Blocked {
                        Action::Idle
                    } else {
                        Action::Scattering { heading, left }
                    };
            }
            Action::Panicking { away, mut left } => {
                if left.tick() {
                    self.go_idle();
                    return None;
                }
                self.run_in_panic(away, ground);
                self.action = Action::Panicking { away, left };
            }
            Action::OnFire { away, mut left } => {
                self.trail = BURNING_TRAIL;
                let bloodlust = 1 + self.statuses.bloodlust.is_on() as u16;
                if self
                    .health
                    .damage(self.health.max() / BURN_DIVISOR / bloodlust)
                {
                    self.die(false);
                    return Some(UnitEvent::Died);
                }
                if left.tick() {
                    self.go_idle();
                    return None;
                }
                self.run_in_panic(away, ground);
                self.action = Action::OnFire { away, left };
            }
            #[cfg(test)]
            Action::Gathered { .. } => {}
            Action::Tumbling => {
                if settled && self.struck.is_none() {
                    // A fatal hit taken mid-tumble is held off (`take_damage`'s own `!self.thrown()` guard,
                    // `thrown()` true for the whole of `Action::Tumbling`) rather than lost: catch up on it now
                    // that the hold-off itself is ending, instead of settling back to Idle at zero health.
                    if self.health.is_zero() {
                        self.die(true);
                        return Some(if is_sea(terrain, self.cell()) {
                            UnitEvent::Splashed
                        } else {
                            UnitEvent::Died
                        });
                    }
                    // Up at once, back to its order or to an attack a fight put on hold (`resume_attack`), else idle
                    // (rev/people.md "Knockback and landing": the state its kind has by default, its order kept).
                    self.go_idle();
                }
            }
            Action::Imprisoned { .. } => {}
            Action::Freed {
                door: Some(door), ..
            } => {
                if self.step_towards(door, ground, self.speed) != Step::Moved {
                    self.action = Action::Freed {
                        door: None,
                        left: Countdown::new(crate::worship::FREED),
                    };
                }
            }
            Action::Freed {
                door: None,
                mut left,
            } => {
                if left.tick() {
                    self.go_idle();
                } else {
                    self.action = Action::Freed { door: None, left };
                }
            }
            Action::Drowning { sunk } => {
                if !is_sea(terrain, self.cell()) {
                    self.go_idle();
                } else if sunk + DROWN_SINK >= DROWN_DEPTH {
                    self.health.damage(u16::MAX);
                    self.die(false);
                    return Some(UnitEvent::Died);
                } else {
                    self.action = Action::Drowning {
                        sunk: sunk + DROWN_SINK,
                    };
                    if sunk == 0 {
                        return Some(UnitEvent::Splashed);
                    }
                }
            }
            Action::Dying { mut left, fell } => {
                self.action = match left.tick() {
                    false => Action::Dying { left, fell },
                    true if self.kind == UnitKind::Shaman => Action::Dead {
                        left: Countdown::new(reincarnation_wait(is_sea(terrain, self.cell()))),
                    },
                    true => self.new_spirit(terrain),
                };
                // A body that fell dead into the sea already splashed landing (`touch_down`).
                if !fell
                    && matches!(self.action, Action::Spirit { climbing: true, .. })
                    && is_sea(terrain, self.cell())
                {
                    return Some(UnitEvent::Splashed);
                }
            }
            Action::Spirit { mut left, climbing } => {
                if climbing {
                    self.motion.height = self.motion.height.map(|h| h + SPIRIT_CLIMB_RATE);
                }
                if left.tick() {
                    return Some(UnitEvent::Gone);
                }
                self.action = Action::Spirit { left, climbing };
            }
            Action::BuildingSite(state) => {
                if site.is_none() {
                    // The site was disabled mid-ritual (`DO SET_REINCARNATION OFF`, rev/worship.md
                    // "Build/rebuild ritual" precondition): abort, no pillars fired from here on - a
                    // disabled tribe gets no site and no build animation at all.
                    self.action = Action::Idle;
                    return None;
                }
                match state {
                    crate::site::SiteBuildState::Settling(mut left) => {
                        self.action = Action::BuildingSite(if left.tick() {
                            crate::site::SiteBuildState::Levelling(Countdown::new(
                                crate::site::LEVEL_TICKS,
                            ))
                        } else {
                            crate::site::SiteBuildState::Settling(left)
                        });
                    }
                    crate::site::SiteBuildState::Levelling(mut left) => {
                        let total = left.total();
                        let finished = left.tick();
                        let done = left.done();
                        self.action = Action::BuildingSite(if finished {
                            crate::site::SiteBuildState::Firing { fired: 0 }
                        } else {
                            crate::site::SiteBuildState::Levelling(left)
                        });
                        return Some(UnitEvent::SiteLevelling { done, total });
                    }
                    crate::site::SiteBuildState::Firing { fired } => {
                        if (fired as usize) < crate::site::SLOTS.len() {
                            let slot = 7 - fired;
                            // Faces the slot she's about to fire at, same as a brave turning to the tree it's
                            // about to cut (`go_cut`'s own `octant` call).
                            let (dx, dz) = crate::site::SLOTS[slot as usize];
                            self.facing = octant(dx, dz);
                            self.action =
                                Action::BuildingSite(crate::site::SiteBuildState::Firing {
                                    fired: fired + 1,
                                });
                            return Some(UnitEvent::FireSitePillar { slot });
                        }
                        self.go_idle();
                    }
                }
            }
            Action::Dead { mut left } => {
                if !left.tick() {
                    self.action = Action::Dead { left };
                    return (self.kind == UnitKind::Shaman
                        && site.is_some()
                        && left.left().get() == SITE_LEVEL_LEAD)
                        .then_some(UnitEvent::LevelSiteSoon);
                }
                match site {
                    Some(site) => {
                        *self = Unit {
                            facing: self.facing,
                            ..Unit::shaman(self.id, site)
                        };
                        if site.animated {
                            self.action =
                                Action::BuildingSite(crate::site::SiteBuildState::Settling(
                                    Countdown::new(crate::site::SETTLE_TICKS),
                                ));
                        }
                        return Some(UnitEvent::Reincarnated);
                    }
                    // No reincarnation site for this owner (`DO SET_REINCARNATION OFF`,
                    // ai-scripts.md): same fallback as `Dying`'s own non-shaman case just above,
                    // instead of staying stuck in `Dead` forever.
                    None => self.action = self.new_spirit(terrain),
                }
            }
        }
        None
    }

    /// Whether it heals on a `HEAL_EVERY` turn: alive and on the ground, fighting or not, but not while drowning,
    /// stranded (losing life) or struck by lightning, nor for a kind that never heals.
    pub fn heals(&self) -> bool {
        self.kind.stats().heal.is_some()
            && self.is_alive()
            && !self.health.is_zero()
            && !self.motion.airborne()
            && !matches!(
                self.action,
                Action::Drowning { .. }
                    | Action::OnFire { .. }
                    | Action::Grabbed { .. }
                    | Action::Tumbling
                    | Action::Whirled { .. }
            )
    }

    /// Its turn of healing (`HEAL_EVERY`), if it `heals`: already full (or past it, by up to one heal, "Health and
    /// healing"), it instead forgets the last attacker (rev/people.md "Health and healing": "else: last
    /// attacker (+0xB0) = none").
    pub fn heal(&mut self) {
        if let Some(points) = self.kind.stats().heal.filter(|_| self.heals()) {
            if self.health.is_full() {
                self.hurt.healed();
                return;
            }
            self.health.heal_past_max(points);
        }
    }

    /// One stranded check (`STRANDED_CHECK`, `GameMap::tend_stranded`): the grace timer grows by
    /// `STRANDED_GRACE_STEP` until it reaches `grace`, then each check costs `STRANDED_DAMAGE`; true when that kills
    /// it. Leaving the state restarts the grace (`Unit::tick`).
    pub fn stranded_check(&mut self, grace: u16) -> bool {
        if !matches!(self.action, Action::Stranded { .. }) || !self.is_alive() {
            return false;
        }
        if self.stranded_for < grace {
            self.stranded_for += STRANDED_GRACE_STEP;
            return false;
        }
        self.take_damage(STRANDED_DAMAGE)
    }

    /// Runs off in panic towards `away` (`panic_heading`), interrupted (`interrupt`); nothing while it takes no orders
    /// (already panicking, tumbling, drowning, dead).
    pub fn panic(&mut self, away: (i16, i16)) {
        if !self.takes_orders() {
            return;
        }
        self.interrupt();
        self.action = Action::Panicking {
            away,
            left: Countdown::new(PANIC_TICKS),
        };
    }

    /// Catches fire (lava, rev/fire.md "Volcano lava flow"): interrupted (`interrupt`), it burns for a fresh
    /// `BURN_TICKS`, regardless of what it was doing — unlike `panic`, this also re-arms an already-burning unit
    /// (it is "set on fire... every turn it stays on a hot cell"), so it is gated on `is_alive` and not already
    /// falling/dead rather than on `takes_orders` (which `OnFire` itself is excluded from).
    pub fn catch_fire(&mut self, away: (i16, i16)) {
        if !self.is_alive()
            || matches!(self.action, Action::Tumbling | Action::Drowning { .. })
            || self.motion.airborne()
        {
            return;
        }
        self.interrupt();
        self.action = Action::OnFire {
            away,
            left: Countdown::new(BURN_TICKS),
        };
    }

    /// On fire, due a fresh random heading this turn (every `BURN_TURN` turns of it, `GameMap::tend_burning`).
    pub(crate) fn burning_turns(&self) -> bool {
        matches!(&self.action, Action::OnFire { left, .. }
            if left.done().get() > 0 && left.done().get().is_multiple_of(BURN_TURN))
    }

    /// On fire, it runs on towards `heading`.
    pub(crate) fn turn_burning(&mut self, heading: (i16, i16)) {
        if let Action::OnFire { away, .. } = &mut self.action {
            *away = heading;
        }
    }

    /// Leaves its coordinator, if it is in one: back to Idle (`WorldEvent::Release`, or its coordinator gone),
    /// `go_idle`.
    pub fn release(&mut self) {
        if self.action.link().is_some() {
            self.go_idle();
        }
    }

    /// Falls back to Idle - with an attack order a fight put on hold (`resume_attack`), straight back onto it
    /// instead (same target, same walk back to it), never a fresh one: shared by `release` (a coordinator drops
    /// it) and `touch_down` (it lands still holding one, e.g. a blast's push knocked it clean out of its fight
    /// first) because the original falls back to its per-type default state the same way regardless of which of
    /// the two emptied `+0x9D` (rev/combat.md "Resuming a fight cut short by a push").
    pub(crate) fn go_idle(&mut self) {
        self.action = Action::Idle;
        if let (Some(_), Some(to)) = (self.steer, self.spell.and_then(|s| s.aim_point())) {
            // A walk to cast cut short by a slide goes on.
            self.action = Action::Walking { to };
            return;
        }
        if let Some(to) = self.resume_walk.take() {
            self.action = Action::Walking { to };
            return;
        }
        if let Some(target) = self.resume_attack.take() {
            self.queue.insert(0, Order::Attack { target });
        }
        if let Some(site) = self.return_home.take() {
            self.queue.push(Order::Enter { site });
        }
        if let Some(order) = self.guard_after.take() {
            self.queue.insert(0, order);
        }
    }

    /// Joining a fight for the building `target` it attacks: back onto it once the fight is behind it.
    pub(crate) fn resume_after_fight(&mut self, target: Target) {
        self.resume_attack = Some(target);
    }

    /// Where it prays, or is walking to pray.
    pub(crate) fn prayer(&self) -> Option<WorshipAt> {
        match self.action {
            Action::Worshipping { at } => Some(at),
            Action::Walking { .. } => self.to_shrine,
            _ => None,
        }
    }

    /// The order a fight only interrupts: a prayer's (an attack of one's own outranks the order, it does not erase it,
    /// units.md "Order slots in the original"), a guard's of the shaman (rev/ui.md "A guard's own look") or a camp fire's (a guard-post order never completes). A computer's ring needs none: its patrol brings the guard
    /// back (`GameMap::advance_patrols`).
    pub(crate) fn guard_order(&self) -> Option<Order> {
        match self.action {
            Action::Guarding { .. } => Some(Order::Guard),
            Action::AroundFire { fire, point, .. } if self.patrol.is_empty() => {
                Some(Order::Campfire { fire, point })
            }
            _ => self.prayer().map(|at| Order::Worship { at }),
        }
    }

    /// Off to fight an enemy it saw: back to its `order` (`guard_order`) once the fight is behind it.
    pub(crate) fn guard_after_fight(&mut self, order: Order) {
        self.guard_after = Some(order);
    }

    /// Pulled out of its building (corner `site`) to fight: back in once the fight is behind it.
    pub(crate) fn return_after_fight(&mut self, site: (u16, u16)) {
        self.return_home = Some(site);
    }

    /// Loses `amount` health (`GameMap::damage` decides whether it is hurt at all); true when that kills it. Thrown
    /// (in the air, or still tumbling to a halt on the ground it fell on) it falls dead on: death comes once it
    /// settles (`touch_down`, the `Action::Tumbling` tick arm; rev/people.md "Health and healing").
    pub fn take_damage(&mut self, amount: u16) -> bool {
        if !self.is_alive() || self.health.is_zero() {
            return false;
        }
        let dead = self.health.damage(amount);
        if dead && !self.thrown() {
            self.die(false);
        }
        dead
    }

    /// The one way `GameMap::damage` hurts a unit: remembers who did it and, if the hit kills, what kind
    /// (`hurt.rs`), so no emitter has to track either on its own (docs/specs/coordinators.md "World events"); the
    /// health loss and death itself are `take_damage`'s, unchanged.
    pub(crate) fn take_hit(&mut self, amount: u16, kind: DamageKind, from: Option<Owner>) -> bool {
        if !self.is_alive() || self.health.is_zero() {
            return false;
        }
        self.hurt.hit(from);
        let dead = self.take_damage(amount);
        if dead {
            self.hurt.died_from(kind);
        }
        dead
    }

    /// Struck by `from`'s lightning ("Lightning, from cast to corpse"): no health left and nothing saves it, but it
    /// falls dead only `STRUCK_TICKS` turns later, wherever the strike's blast has thrown it by then. False if it
    /// was dead already.
    pub(crate) fn strike(&mut self, from: Owner) -> bool {
        if !self.is_alive() || self.health.is_zero() {
            return false;
        }
        self.drop_plans();
        self.resume_attack = None;
        self.hurt.hit(Some(from));
        self.health.damage(u16::MAX);
        self.hurt.died_from(DamageKind::Lightning);
        self.struck = Some(Countdown::new(STRUCK_TICKS));
        self.action = Action::Tumbling;
        true
    }

    /// Turns since a dead shaman's spirit left her body: it climbs for `SPIRIT_CLIMB_TICKS`, then nothing is left to see
    /// until she is back. None while she lies there.
    pub fn spirit_out(&self) -> Option<u32> {
        let Action::Dead { left } = self.action else {
            return None;
        };
        if left.total() == reincarnation_wait(true) {
            return Some(left.done().get());
        }
        (DYING_TICKS.get() + left.done().get()).checked_sub(SHAMAN_SPIRIT_AT)
    }

    /// Turns since lightning struck it, while it is still to fall dead.
    pub fn struck_for(&self) -> Option<Ticks> {
        self.struck.map(|left| left.done())
    }

    /// Which spirit-rise variant starts now (rev/people.md "Death and the spirit rise") [exe, confirmed]:
    /// a wildman always, anyone else only if it died in a drowning-eligible spot (`is_sea` on its own cell -
    /// the same test `Action::Drowning` itself starts from), gets the longer "climbing" rise with a real
    /// sustained upward velocity, set here at the body's own ground height; everyone else gets the brief,
    /// stationary "calm" one.
    fn new_spirit(&mut self, terrain: &Heightmap) -> Action {
        let climbing = self.kind == UnitKind::Wildman || is_sea(terrain, self.cell());
        let left = Countdown::new(if climbing {
            SPIRIT_CLIMB_TICKS
        } else {
            SPIRIT_CALM_TICKS
        });
        if climbing {
            let (cx, cz) = self.cell();
            self.motion = Motion::flying(
                Velocity::new(0, SPIRIT_CLIMB_RATE as i16, 0),
                terrain.get(cx, cz) as i32,
            );
        }
        Action::Spirit { left, climbing }
    }

    /// `fell`: the hit that killed it was held off while it flew, and it dies now, landed.
    fn die(&mut self, fell: bool) {
        self.drop_plans();
        self.resume_attack = None;
        self.action = Action::Dying {
            left: Countdown::new(DYING_TICKS),
            fell,
        };
    }

    /// Back on the ground after flying (`physics::Touchdown`). On ground it can stand on (by its mobility: a boat's
    /// is the sea) it stands up, or dies with no health left; in the sea it dies whatever its health. Anywhere
    /// else (a cliff, a building) it stands up for now. Landing dead in the sea splashes there and then, in place
    /// of `Died` (rev/people.md "Drowning splash": the landing routine's splash on water).
    fn touch_down(
        &mut self,
        ground: &impl Ground,
        touchdown: physics::Touchdown,
    ) -> Option<UnitEvent> {
        if !self.is_alive() {
            return None;
        }
        let cell = self.cell();
        // Blown, it stays blown on the ground (`sliding`) until it settles: its death or drowning waits for that
        // ("Knockback and landing").
        if self.action == Action::Tumbling {
            self.motion.velocity = Velocity::new(touchdown.slide.0, 0, touchdown.slide.1);
        }
        if self.action == Action::Tumbling
            && touchdown.speed <= HARD_LANDING
            && !self.health.is_zero()
            && !is_sea(ground.terrain(), cell)
        {
            return Some(UnitEvent::HardLanding {
                damage: FALL_DAMAGE,
            });
        }
        if self.sliding() {
            return None;
        }
        if self.health.is_zero() {
            self.die(true);
            return Some(if is_sea(ground.terrain(), cell) {
                UnitEvent::Splashed
            } else {
                UnitEvent::Died
            });
        }
        if is_sea(ground.terrain(), cell) {
            self.drop_plans();
            self.action = Action::Drowning { sunk: 0 };
            return None;
        }
        // A tumble ends in the `Action::Tumbling` tick arm.
        if self.action.link().is_none() && self.action != Action::Tumbling {
            self.go_idle();
        }
        None
    }

    /// Forgets where it was going, what it was to do there and its work.
    fn drop_plans(&mut self) {
        (self.steer, self.resume_walk) = (None, None);
        (
            self.route,
            self.planned,
            self.teleport_to,
            self.spell,
            self.to_fire,
        ) = (Vec::new(), false, None, None, None);
        (
            self.to_tree,
            self.to_wood,
            self.to_house,
            self.to_shrine,
            self.to_vehicle,
            self.to_graze,
        ) = (None, None, None, None, None, None);
        self.queue.clear();
        self.patrol.clear();
        self.work = None;
        self.return_home = None;
        self.guard_after = None;
    }

    /// Cut off by panic, fire, the sea or a throw, none of which clears a unit's orders in the original (units.md
    /// "Interrupted, not forgotten"): queue, patrol, work and targets stay; the walk it was on is kept for `go_idle`
    /// (planned again from where it ends up), a cast jump in progress is lost, and so is a spell unless walking to
    /// cast it. Interrupted again before it is over, the walk it first had stays.
    fn interrupt(&mut self) {
        match self.action {
            Action::Walking { to } => self.resume_walk = Some(to),
            Action::Panicking { .. }
            | Action::OnFire { .. }
            | Action::Drowning { .. }
            | Action::Tumbling
            | Action::Whirled { .. } => {}
            Action::Attacking { target, .. } => {
                (self.resume_walk, self.resume_attack) = (None, Some(target));
            }
            Action::Worshipping { at } => {
                self.resume_walk = None;
                self.queue.insert(0, Order::Worship { at });
            }
            Action::Guarding { .. } => {
                self.resume_walk = None;
                self.queue.insert(0, Order::Guard);
            }
            _ => self.resume_walk = None,
        }
        if self.resume_walk.is_none() {
            self.spell = None;
        }
        (self.route, self.planned, self.steer, self.teleport_to) = (Vec::new(), false, None, None);
    }

    /// Back to life at `site`, whole (`life`), as a fresh reincarnation but at once (Armageddon's gathering).
    pub(crate) fn revive_at(&mut self, site: &ReincarnationSite, life: Health) {
        *self = Unit {
            facing: self.facing,
            health: life,
            ..Unit::shaman(self.id, site)
        };
    }

    /// It has not moved for `STILL_TICKS` turns: an attacker waiting at a busy fight, a thrower in reach, a guard on
    /// its point - drawn standing, not walking on the spot.
    pub fn stood_still(&self) -> bool {
        self.still_ticks >= STILL_TICKS
    }

    /// One turn's movement: from `before` to where it is now.
    pub(crate) fn note_move(&mut self, before: (u16, u16)) {
        self.still_ticks = if before == (self.x, self.z) {
            self.still_ticks.saturating_add(1)
        } else {
            0
        };
    }

    /// Teleported to `at` (ground height `below`), out of any building or vehicle and with no plans: it lands there
    /// like a teleported shaman (`Action::Landing`, dropping `LANDING_DROP`).
    pub(crate) fn arrive_at(&mut self, at: (u16, u16), below: i32) {
        self.gather_at(at);
        self.motion = Motion::flying(Velocity::ZERO, below + LANDING_DROP);
        self.action = Action::Landing;
    }

    /// Set down at `at`, standing, out of any building or vehicle and with no plans (Armageddon's gathering).
    pub(crate) fn gather_at(&mut self, at: (u16, u16)) {
        self.drop_plans();
        (self.x, self.z, self.inside, self.aboard) = (at.0, at.1, None, None);
        self.motion = crate::motion::Motion::STILL;
        self.action = Action::Idle;
    }

    /// Thrown by a spell: `push` adds to its velocity, it leaves the ground (`ground`: the height under it) and
    /// tumbles, its orders kept for when it has settled (`interrupt`, rev/people.md "Knockback and landing"), as an
    /// attack a fight put on hold is (rev/combat.md "Resuming a fight cut short by a push"). Nothing for the dead.
    pub fn fling(&mut self, push: Velocity, ground: i32) {
        if !self.is_alive() {
            return;
        }
        self.interrupt();
        let v = self.motion.velocity;
        let velocity = Velocity::new(
            v.x.saturating_add(push.x),
            v.y.saturating_add(push.y),
            v.z.saturating_add(push.z),
        );
        self.motion = Motion::flying(velocity, self.motion.height.unwrap_or(ground));
        self.action = Action::Tumbling;
    }

    /// Blown and on the ground after landing (`physics::blown_ground_turn`), until it settles.
    pub fn sliding(&self) -> bool {
        self.action == Action::Tumbling && !self.motion.airborne()
    }

    /// Pushed by a simple blast this turn: this turn's move is two steps (`physics::launch`).
    pub fn blast_pushed(&mut self) {
        self.blast_pushed = self.motion.airborne();
    }

    /// Caught by the whirlwind `by` at `step` of its spiral: out of any building, its orders kept as in a throw, held where it is
    /// (`ground`: the height under it, when on the ground).
    pub(crate) fn whirled(
        &mut self,
        by: crate::id::Id<crate::effect::Effect>,
        step: u8,
        ground: i32,
    ) {
        self.interrupt();
        self.inside = None;
        self.motion = Motion::flying(Velocity::ZERO, self.motion.height.unwrap_or(ground));
        self.action = Action::Whirled { by, step };
    }

    /// Thrown out of a whirlwind's spiral at `velocity`, by tribe `by`'s spell: an ordinary tumble from there.
    pub(crate) fn thrown_by(&mut self, velocity: Velocity, by: Option<Owner>) {
        self.hurt.hit(by);
        self.motion = Motion::flying(velocity, self.motion.height.unwrap_or(0));
        self.action = Action::Tumbling;
    }

    /// Thrown in a fight: like `fling`, but it stays in its fight (a challenge's target `Shoved`).
    pub fn knock(&mut self, push: Velocity, ground: i32) {
        let Action::Challenge { challenge, .. } = self.action else {
            return self.fling(push, ground);
        };
        if !self.is_alive() {
            return;
        }
        let v = self.motion.velocity;
        let velocity = Velocity::new(
            v.x.saturating_add(push.x),
            v.y.saturating_add(push.y),
            v.z.saturating_add(push.z),
        );
        self.motion = Motion::flying(velocity, self.motion.height.unwrap_or(ground));
        self.action = Action::Challenge {
            challenge,
            role: crate::challenge::Role::Shoved,
        };
    }

    /// A preacher starts preaching where it stands at `now` (sermon.rs): no more way to go. The order it was
    /// carrying out (a move order's walk, an attack) waits at the head of its chained orders, picked up when a
    /// round ends (`sermon::ROUND`, "Sermon and wildmen timings" [exe]: the listeners released if another order
    /// waits).
    pub(crate) fn join_preaching(&mut self, now: Tick) {
        let waiting = match self.action {
            Action::Walking { to } | Action::Stranded { to } if self.ordered_move => {
                Some(Order::MoveTo { x: to.0, z: to.1 })
            }
            Action::Attacking { target, .. } => Some(Order::Attack { target }),
            _ => None,
        };
        if let Some(order) = waiting {
            self.queue.insert(0, order);
        }
        (self.route, self.planned, self.ordered_move) = (Vec::new(), false, false);
        if !matches!(self.action, Action::Preaching(_)) {
            self.action = Action::Preaching(crate::sermon::Pulpit::new(now));
        }
    }

    /// Joins `tribe`, as a new person in its place would: its plans, orders, work and wood gone, full health, no
    /// status, standing idle (combat.md "Sermon"). Keeps its kind (preacher conversion: a warrior stays a
    /// warrior) — except a wildman, which has no tribe by definition and becomes a brave (the Convert spell,
    /// `convert::effect`; the free welcome at a reincarnation site spawns its braves directly instead, never
    /// calling this on an existing wildman).
    pub fn change_owner(&mut self, tribe: TribeId) {
        self.drop_plans();
        self.arson = None;
        self.tree_arson = None;
        self.resume_attack = None;
        self.owner = Owner::Tribe(tribe);
        if self.kind == UnitKind::Wildman {
            self.kind = UnitKind::Brave;
        }
        self.health = Health::full(self.kind.max_health());
        self.speed = self.kind.default_speed();
        self.hurt = Hurt::default();
        (self.statuses, self.motion, self.carrying, self.reload) =
            (Statuses::default(), Motion::STILL, 0, 0);
        self.action = Action::Idle;
    }

    /// Like `change_owner`, but keeps its current health and carried wood (Hypnotism's own capture and revert,
    /// `hypnotism.rs`: confirmed live, 0x50EB00 — the captured person's life, max life and carried wood cross both
    /// the capture and the later revert, unlike an ordinary `change_owner`/soul-convert which starts the new
    /// person fresh). Never called on a wildman (Hypnotism never captures one), so `change_owner`'s kind-driven
    /// life reset never actually fires here.
    pub(crate) fn change_owner_keeping_body(&mut self, tribe: TribeId) {
        let (health, carrying) = (self.health, self.carrying);
        self.change_owner(tribe);
        (self.health, self.carrying) = (health, carrying);
    }

    /// Joins a coordinator, or a sermon's `Listening` (locked the same way but backed by no coordinator), with
    /// `action`, leaving its way, its chained orders and the spell it was to cast. An attacker's own standing
    /// attack order is not one of those: it goes dormant instead (`resume_attack`, picked up again by
    /// `release`), surviving the fight the same way the original's never touches it (rev/combat.md
    /// "Resuming a fight cut short by a push").
    pub(crate) fn join(&mut self, action: Action) {
        debug_assert!(action.link().is_some() || matches!(action, Action::Listening { .. }));
        if let Action::Attacking { target, .. } = self.action
            && self.resume_attack.is_none()
        {
            self.resume_attack = Some(target);
        }
        (self.route, self.planned, self.teleport_to, self.spell) = (Vec::new(), false, None, None);
        self.queue.clear();
        if matches!(action, Action::Melee { .. }) {
            self.show_itself();
        }
        self.action = action;
    }

    /// Invisible no more.
    pub(crate) fn show_itself(&mut self) {
        self.statuses.invisible = crate::status::Timed::default();
    }

    /// Its coordinator sends it to `at` (`WorldEvent::Placed`): a charger's goal, a fighter's place in its melee, or
    /// (not a coordinator: formation.rs) a walker's own slot in its formation.
    pub fn placed(&mut self, at: (u16, u16)) {
        match self.action {
            Action::Challenge {
                challenge,
                role: crate::challenge::Role::Charging { speed, .. },
            } => {
                self.action = Action::Challenge {
                    challenge,
                    role: crate::challenge::Role::Charging { to: at, speed },
                };
            }
            Action::Melee { melee, stance, .. } => {
                self.action = Action::Melee {
                    melee,
                    place: at,
                    stance,
                }
            }
            Action::Walking { to } if to != at => {
                self.action = Action::Walking { to: at };
                self.planned = false;
            }
            _ => {}
        }
    }

    /// Turns to face `at`.
    pub fn face(&mut self, at: (u16, u16)) {
        let (dx, dz) = (torus_delta(self.x, at.0), torus_delta(self.z, at.1));
        if (dx, dz) != (0, 0) {
            self.facing = octant(dx, dz);
        }
    }

    /// The book spell her cast jump releases, while she casts (read by the client for the cast shout, sound.md
    /// "Voices").
    pub fn casting(&self) -> Option<crate::spell_book::SpellKind> {
        matches!(self.action, Action::Casting { .. })
            .then_some(self.spell)
            .flatten()
            .and_then(|s| s.kind())
    }

    /// One of the 3 taunts (combat.md "Challenge"), the turn it started.
    pub fn taunted(&self) -> Option<(Tick, u8)> {
        self.taunted
    }

    pub(crate) fn taunt(&mut self, at: Tick, variant: u8) {
        self.taunted = Some((at, variant));
    }

    /// One turn of its stance in a melee: to its place, on guard, striking, reeling then thrown back.
    fn fight(
        &mut self,
        place: (u16, u16),
        stance: crate::melee::Stance,
        ground: &impl Ground,
    ) -> crate::melee::Stance {
        use crate::melee::{PLACE_REACH, Stance};
        let near = |u: &Self| {
            torus_delta(u.x, place.0).abs() <= PLACE_REACH
                && torus_delta(u.z, place.1).abs() <= PLACE_REACH
        };
        match stance {
            Stance::ToPlace | Stance::OnGuard if near(self) => Stance::OnGuard,
            Stance::ToPlace | Stance::OnGuard => {
                self.step_towards(place, ground, self.speed);
                if near(self) {
                    Stance::OnGuard
                } else {
                    Stance::ToPlace
                }
            }
            Stance::Striking { blow, on, mut left } => match left.tick() {
                false => Stance::Striking { blow, on, left },
                true => Stance::ToPlace,
            },
            Stance::Reeling { mut left, knock } => match (left.tick(), knock) {
                (false, _) => Stance::Reeling { left, knock },
                (true, None) => Stance::ToPlace,
                (true, Some(push)) => {
                    let below = ground.terrain().height_at(
                        self.x as u32,
                        self.z as u32,
                        WORLD_UNITS_PER_CELL,
                    );
                    self.motion = Motion::flying(push, below);
                    Stance::Staggering
                }
            },
            Stance::Staggering if self.motion.is_still() => Stance::ToPlace,
            Stance::Staggering => Stance::Staggering,
        }
    }

    /// One turn of its part in a challenge: running straight at the target, shoving, standing up again once still.
    fn play(
        &mut self,
        role: crate::challenge::Role,
        ground: &impl Ground,
    ) -> crate::challenge::Role {
        use crate::challenge::Role;
        match role {
            Role::Waiting => Role::Waiting,
            Role::Charging { to, speed } => {
                self.step_towards(to, ground, speed);
                role
            }
            Role::Shoving { mut left, speed } => match left.tick() {
                false => Role::Shoving { left, speed },
                true => Role::Charging {
                    to: (self.x, self.z),
                    speed,
                },
            },
            Role::Shoved if self.motion.is_still() => Role::Waiting,
            Role::Shoved => Role::Shoved,
            Role::Carried { to } if self.stroll_towards(to, crate::challenge::CARRY_SPEED) => {
                self.planned = false;
                Role::Waiting
            }
            Role::Carried { to } => Role::Carried { to },
        }
    }

    /// One step of a panic run towards `away`, out by the door first when inside. A refused step tries headings ever
    /// further to one side and the other (`steer::Detours::tries`); the first free one is run along for
    /// `Detours::hold` turns, then `away` again; it stands with none free. So it slides along walls and coasts.
    fn run_in_panic(&mut self, away: (i16, i16), ground: &impl Ground) {
        if let Some(inside) = self.inside {
            if self.step_towards(inside.door, ground, PANIC_SPEED) == Step::Arrived {
                (self.inside, self.planned) = (None, false);
            }
            return;
        }
        let mut heading = away;
        match self.detour.take() {
            Some((way, mut left)) => {
                if left.tick() {
                    self.detours.over();
                } else {
                    (heading, self.detour) = (way, Some((way, left)));
                }
            }
            None => self.detours.clear_turn(),
        }
        if self.step_along(heading, ground, PANIC_SPEED) {
            return;
        }
        let blocked = (heading.0 as i32, heading.1 as i32);
        self.detours.blocked();
        for (k, side) in self.detours.tries().into_iter().enumerate() {
            let steps = side.rem_euclid(2048) as u32 * crate::angle::TURN / 2048;
            let (x, z) = crate::angle::rotate(blocked, steps);
            let way = (x as i16, z as i16);
            if self.step_along(way, ground, PANIC_SPEED) {
                let hold = self.detours.hold(k);
                self.detour = (hold > 1).then(|| (way, Countdown::new(Ticks::new(hold - 1))));
                return;
            }
        }
        self.detour = None;
    }

    /// Whether it is already on its way to attack `target`.
    pub fn attacks(&self, target: Target) -> bool {
        matches!(self.action, Action::Attacking { target: t, .. } if t == target)
    }

    /// Sets off to attack `target`, standing at `to`; `to` follows the target (`retarget`).
    pub fn attack(&mut self, target: Target, to: (u16, u16)) {
        self.start(Order::Stop);
        if self.action.can_take_orders() {
            self.action = Action::Attacking { target, to };
        }
    }

    /// The building it is walking to the door of, to go in.
    pub fn heading_into(&self) -> Option<crate::building::BuildingId> {
        self.to_house.filter(|_| {
            matches!(
                self.action,
                Action::Walking { .. } | Action::Stranded { .. }
            )
        })
    }

    /// Joins the queue of the training unit `building`, standing where it is until given its spot (`queue_at`).
    pub(crate) fn queue_up(&mut self, building: crate::building::BuildingId) {
        self.start(Order::Stop);
        if self.action.can_take_orders() {
            self.action = Action::Queuing {
                building,
                at: (self.x, self.z),
            };
        }
    }

    /// Its spot in its queue is now `at` (the queue moved up): it walks there.
    pub(crate) fn queue_at(&mut self, at: (u16, u16)) {
        if let Action::Queuing { building, at: was } = self.action
            && was != at
        {
            self.action = Action::Queuing { building, at };
            self.planned = false;
        }
    }

    /// Walks to the door `to` of the `building` it attacks anew, its queued orders kept.
    pub(crate) fn back_to_the_door(
        &mut self,
        building: crate::building::BuildingId,
        to: (u16, u16),
    ) {
        self.action = Action::Attacking {
            target: Target::Building(building),
            to,
        };
        self.planned = false;
    }

    /// Its progress over `STUCK_WINDOW` is counted from now: standing still until then is not being stuck.
    pub fn restart_stuck_watch(&mut self) {
        self.stuck_watch = None;
    }

    /// Stops where it stands, still attacking (a thrower in reach).
    pub fn hold(&mut self) {
        if let Action::Attacking { target, .. } = self.action {
            self.action = Action::Attacking {
                target,
                to: (self.x, self.z),
            };
            self.route.clear();
        }
    }

    /// The target of its attack moved to `to`: aims there, planning again once it is a cell away from where it
    /// aimed, or once the attacker stands there and finds it gone, however near. A guard always aims at the latest point (`escort` steers straight at it), planning again likewise.
    pub fn retarget(&mut self, to: (u16, u16)) {
        let moved = |aimed: (u16, u16)| {
            torus_delta(aimed.0, to.0).abs() >= WORLD_UNITS_PER_CELL as i32
                || torus_delta(aimed.1, to.1).abs() >= WORLD_UNITS_PER_CELL as i32
        };
        match self.action {
            Action::Attacking { target, to: aimed }
                if moved(aimed) || (aimed != to && aimed == (self.x, self.z)) =>
            {
                self.action = Action::Attacking { target, to };
                self.planned = false;
            }
            Action::Guarding {
                shaman,
                slot,
                to: aimed,
            } => {
                if moved(aimed) {
                    self.planned = false;
                }
                self.action = Action::Guarding { shaman, slot, to };
            }
            _ => {}
        }
    }

    /// A guard left behind sets off for `at`, where its shaman is now.
    pub(crate) fn catch_up(&mut self, at: (u16, u16)) {
        if let Action::Guarding { shaman, slot, .. } = self.action {
            self.action = Action::Guarding {
                shaman,
                slot,
                to: at,
            };
            self.planned = false;
        }
    }

    /// One step of an attacker towards `to`: near it (`STEER_WITHIN`) straight at it, side-stepping what is in the way,
    /// no route (rev/orders.md "Kinds that walk without a route" [exe]); farther, or after `STEER_BLOCKS` blocks, by a
    /// route [ours], to its end or until the target moves.
    fn close_in(&mut self, to: (u16, u16), ground: &impl Ground) {
        let near = |d: i32| d.abs() <= STEER_WITHIN;
        if self.planned
            || !near(torus_delta(self.x, to.0))
            || !near(torus_delta(self.z, to.1))
            || self.detours.count >= STEER_BLOCKS
        {
            return self.approach(to, ground);
        }
        self.route.clear();
        self.walk_towards(to, ground, self.speed);
    }

    /// One step of the way to `to` by a route, standing once there or when no way leads there.
    /// `GameMap::tend_attacks`/`tend_guards` decide for themselves when to give up on a target nobody reaches.
    fn approach(&mut self, to: (u16, u16), ground: &impl Ground) {
        if !self.planned {
            self.route_to(to, ground, true);
        }
        let Some(&next) = self.route.last() else {
            return;
        };
        match self.step_towards(next, ground, self.speed) {
            Step::Moved => {}
            Step::Arrived => {
                self.route.pop();
                if self.route.is_empty() && self.cell() != (cell_of(to.0), cell_of(to.1)) {
                    self.planned = false;
                }
            }
            Step::Blocked => _ = self.route_to(to, ground, false),
        }
    }

    /// One step towards `to`, or along the way round it is on (rev/orders.md "How long the way round is kept" [exe]): a
    /// refused step tries headings ever further to one side and the other, then the same at twice the pace, and keeps
    /// the first free one a while; a block after a long clear walk asks for a new route. `Blocked`: none is free.
    fn walk_towards(&mut self, to: (u16, u16), ground: &impl Ground, speed: i32) -> Step {
        match self.detour.take() {
            Some((way, mut left)) => {
                if left.tick() {
                    self.detours.over();
                } else if self.step_along(way, ground, speed) {
                    self.detour = Some((way, left));
                    return Step::Moved;
                } else {
                    return self.side_step(way, Some(left), ground, speed);
                }
            }
            None => self.detours.clear_turn(),
        }
        match self.step_towards(to, ground, speed) {
            Step::Blocked => {
                let (dx, dz) = (torus_delta(self.x, to.0), torus_delta(self.z, to.1));
                let dist = isqrt((dx * dx + dz * dz) as u32).max(1) as i32;
                let cell = WORLD_UNITS_PER_CELL as i32;
                let way = ((dx * cell / dist) as i16, (dz * cell / dist) as i16);
                self.side_step(way, None, ground, speed)
            }
            step => step,
        }
    }

    /// The way round a step refused along `way`, kept for what is `left` of the one it was on.
    fn side_step(
        &mut self,
        way: (i16, i16),
        left: Option<Countdown>,
        ground: &impl Ground,
        speed: i32,
    ) -> Step {
        if self.detours.blocked() {
            self.planned = false;
        }
        for speed in [speed, 2 * speed] {
            for (k, side) in self.detours.tries().into_iter().enumerate() {
                let turn = side.rem_euclid(2048) as u32 * crate::angle::TURN / 2048;
                let (x, z) = crate::angle::rotate((way.0 as i32, way.1 as i32), turn);
                let round = (x as i16, z as i16);
                if self.step_along(round, ground, speed) {
                    let hold = self.detours.hold(k);
                    self.detour = left
                        .or_else(|| (hold > 1).then(|| Countdown::new(Ticks::new(hold - 1))))
                        .map(|left| (round, left));
                    if self.detour.is_none() {
                        self.detours.over();
                    }
                    return Step::Moved;
                }
            }
        }
        Step::Blocked
    }

    /// One step of someone inside a building towards its `door`: straight, or by a route when another building's corner
    /// is in that line (`planned` while on it).
    fn step_out(&mut self, door: (u16, u16), ground: &impl Ground) -> Step {
        if !self.planned || self.route.is_empty() {
            let step = self.step_towards(door, ground, self.speed);
            if step != Step::Blocked || !self.route_to(door, ground, true) {
                return step;
            }
        }
        let Some(&next) = self.route.last() else {
            return Step::Blocked;
        };
        match self.step_towards(next, ground, self.speed) {
            Step::Arrived if self.route.len() > 1 => {
                self.route.pop();
                Step::Moved
            }
            step => step,
        }
    }

    /// One step at `speed` along `heading`; whether it was allowed.
    fn step_along(&mut self, heading: (i16, i16), ground: &impl Ground, speed: i32) -> bool {
        let to = (
            self.x.wrapping_add(heading.0 as u16),
            self.z.wrapping_add(heading.1 as u16),
        );
        self.step_towards(to, ground, speed) != Step::Blocked
    }

    /// One step of a guard towards `to`: within `guard::GUARD_RANGE` (circling her), straight at it each tick with no
    /// path, so it follows the turning ring smoothly; a path round what blocks it (a building's corner, a cliff),
    /// followed to its end, else when it is further away.
    fn escort(&mut self, to: (u16, u16), ground: &impl Ground) {
        let near = torus_delta(self.x, to.0).abs() <= crate::guard::GUARD_RANGE
            && torus_delta(self.z, to.1).abs() <= crate::guard::GUARD_RANGE;
        if !near || !self.route.is_empty() {
            return self.approach(to, ground);
        }
        if self.walk_towards(to, ground, self.speed) == Step::Blocked {
            self.route_to(to, ground, true);
        }
    }

    /// Recomputes `self.route` for a straight walk to `to` on the current terrain, `self.planned`
    /// set either way; true when a route was found. Shared by `plan` (which also decides
    /// `self.action` from whether one was found) and `approach` (which keeps its own `Action::Attacking`/
    /// `Guarding` shape, only ever retrying route-finding here, never itself deciding to give up).
    fn route_to(&mut self, to: (u16, u16), ground: &impl Ground, straighten: bool) -> bool {
        let route = path::route(ground, self.mobility(), (self.x, self.z), to, straighten);
        let found = route.is_some();
        self.route = route
            .map(|r| {
                let mut r: Vec<_> = r.into_iter().take(ROUTE_WAYPOINTS).collect();
                r.reverse();
                r
            })
            .unwrap_or_default();
        self.planned = true;
        (self.detour, self.detours) = (None, Default::default());
        found
    }

    /// Path to `to` on the current terrain: walking if there is one, else stranded, the shaman too
    /// (rev/people.md "Stranded": any type).
    fn plan(&mut self, to: (u16, u16), ground: &impl Ground, straighten: bool) {
        let found = self.route_to(to, ground, straighten);
        let walled = ground.walled((cell_of(to.0), cell_of(to.1)));
        self.action = match found {
            true => Action::Walking { to },
            // Behind walls nobody gets to: no point waiting for the ground to open a way.
            false if walled => Action::Idle,
            false => Action::Stranded { to },
        };
    }

    /// Its walking speed on this walk: its own and what this walk rolled (`brisk`), twice that bloodlusted
    /// (rev/people.md "Walking speed" [exe]).
    pub fn pace(&self) -> i32 {
        (self.speed + self.brisk as i32) * (1 + self.statuses.bloodlust.is_on() as i32)
    }

    /// One step along the route; idle once at `to`, planning on from the end of a route cut short
    /// (`ROUTE_WAYPOINTS`). A refused step side-steps and keeps the route (rev/people.md "A refused step, replans and
    /// the failed-route cache" [exe]); [ours]: it plans again, cell by cell, when the next waypoint itself cannot be
    /// stood on any more, or no side is free.
    fn follow_route(&mut self, to: (u16, u16), ground: &impl Ground) {
        let Some(&next) = self.route.last() else {
            self.action = Action::Idle;
            return;
        };
        let met = self.detours.count;
        let step = self.walk_towards(next, ground, self.pace());
        let lost = self.detours.count != met
            && !ground.passable(self.mobility(), (cell_of(next.0), cell_of(next.1)));
        if step == Step::Blocked || lost {
            return self.plan(to, ground, false);
        }
        if step == Step::Arrived || self.passes(next, ground) {
            self.route.pop();
            if self.route.is_empty() {
                if self.cell() == (cell_of(to.0), cell_of(to.1)) {
                    self.action = Action::Idle;
                } else {
                    self.planned = false;
                }
            }
        }
    }

    /// Whether it is near enough to the waypoint `next` to go on to the one after: `WAYPOINT_NEAR` per axis [exe], when
    /// the way there is clear from here [ours].
    fn passes(&self, next: (u16, u16), ground: &impl Ground) -> bool {
        let Some(&after) = self
            .route
            .len()
            .checked_sub(2)
            .and_then(|k| self.route.get(k))
        else {
            return false;
        };
        let off = (torus_delta(self.x, next.0), torus_delta(self.z, next.1));
        off.0.abs().max(off.1.abs()) <= WAYPOINT_NEAR && {
            let here = (self.x as i32, self.z as i32);
            let there = (
                here.0 + torus_delta(self.x, after.0),
                here.1 + torus_delta(self.z, after.1),
            );
            path::leg_is_walkable(ground, self.mobility(), here, there)
        }
    }

    /// Straight towards `to` at `speed` world units a tick, whatever the ground (a prisoner pacing her prison's
    /// floor): whether it is there.
    pub(crate) fn stroll_towards(&mut self, to: (u16, u16), speed: i32) -> bool {
        let (dx, dz) = (torus_delta(self.x, to.0), torus_delta(self.z, to.1));
        if (dx, dz) == (0, 0) {
            return true;
        }
        self.facing = octant(dx, dz);
        let dist = isqrt((dx * dx + dz * dz) as u32) as i32;
        if dist <= speed {
            (self.x, self.z) = to;
            return true;
        }
        self.x = self.x.wrapping_add((dx * speed / dist) as u16);
        self.z = self.z.wrapping_add((dz * speed / dist) as u16);
        false
    }

    /// Straight towards `to` at `flat_speed` (world units per tick on flat ground), shortest way
    /// around the torus, never into a cell she cannot cross.
    /// One turn guarding the camp fire at `fire` from its point `spot` on the ring (handed out by the post's ring,
    /// `GameMap::tend_guard_rings`; before that, `ring_point`; rev/orders.md "Guard posts (the camp fire)" [exe,
    /// measured]): within `GUARD_ARRIVE` of it on both axes, stand facing along the ring, a quarter turn from the
    /// bearing to the fire; farther, steer at it (lagging behind a turning ring); strayed `GUARD_STRAY` from the
    /// fire, walk back by a route.
    fn guard_fire(
        &mut self,
        fire: (u16, u16),
        point: u8,
        spot: Option<(u16, u16)>,
        ground: &impl Ground,
    ) {
        let given = spot;
        let spot = spot.unwrap_or_else(|| campfire::ring_point(fire, point));
        let off = |a: (u16, u16), b: (u16, u16), most: i32| {
            torus_delta(a.0, b.0).abs() > most || torus_delta(a.1, b.1).abs() > most
        };
        if off((self.x, self.z), fire, GUARD_STRAY) {
            self.to_fire = Some((fire, point));
            self.planned = false;
            self.action = Action::Walking { to: spot };
        } else if off((self.x, self.z), spot, GUARD_ARRIVE) {
            let point = match (self.step_towards(spot, ground, self.speed), given) {
                (Step::Blocked, None) => (point + 1) % campfire::RING_POINTS,
                _ => point,
            };
            self.action = Action::AroundFire {
                fire,
                point,
                stepping: true,
                spot: given,
            };
        } else {
            let (dx, dz) = (torus_delta(self.x, fire.0), torus_delta(self.z, fire.1));
            if (dx, dz) != (0, 0) {
                self.facing = (octant(dx, dz) + 2) % 8;
            }
            self.action = Action::AroundFire {
                fire,
                point,
                stepping: false,
                spot: given,
            };
        }
    }

    fn step_towards(&mut self, to: (u16, u16), ground: &impl Ground, flat_speed: i32) -> Step {
        let (dx, dz) = (torus_delta(self.x, to.0), torus_delta(self.z, to.1));
        if dx == 0 && dz == 0 {
            return Step::Arrived;
        }
        self.facing = octant(dx, dz);
        let dist = isqrt((dx * dx + dz * dz) as u32) as i32;
        let speed = slope_speed(
            flat_speed,
            self.grade_ahead((dx, dz), dist, ground.terrain()),
        );
        let (sx, sz) = if dist <= speed {
            (dx, dz)
        } else {
            (dx * speed / dist, dz * speed / dist)
        };
        let (nx, nz) = (
            self.x.wrapping_add(sx as u16),
            self.z.wrapping_add(sz as u16),
        );
        if !self.may_step((self.x, self.z), (nx, nz), ground) {
            return Step::Blocked;
        }
        (self.x, self.z) = (nx, nz);
        if (nx, nz) == to {
            Step::Arrived
        } else {
            Step::Moved
        }
    }

    /// One turn led by its formation (formation.rs) instead of its route: it stands, or steps straight at its slot;
    /// a refused step is noted for the formation to let it go. Its route is dropped, planned again from wherever it
    /// stands once it walks on alone.
    fn follow_lead(&mut self, lead: crate::formation::Lead, ground: &impl Ground) {
        (self.route, self.planned) = (Vec::new(), false);
        if let crate::formation::Lead::Go { to, speed } = lead {
            self.lead_refused = self.step_towards(to, ground, speed) == Step::Blocked;
        }
    }

    /// The next point of its route, if it has planned one.
    pub(crate) fn next_waypoint(&self) -> Option<(u16, u16)> {
        self.route.last().copied()
    }

    /// Turns before it may try to join a formation again (formation.rs), for the debug overlay.
    pub fn formation_cooldown(&self) -> u8 {
        self.formation_cooldown
    }

    /// Whether its last led step was refused (`follow_lead`).
    pub(crate) fn lead_refused(&self) -> bool {
        self.lead_refused
    }

    /// Led by its formation (`WorldEvent::Led`): the lead for this turn's step, or, let go, the wait before it may
    /// join another.
    pub(crate) fn led(&mut self, lead: crate::formation::Lead) {
        match lead {
            crate::formation::Lead::Left => {
                (self.formation_cooldown, self.lead_refused) = (crate::formation::COOLDOWN, false)
            }
            lead => self.lead = Some(lead),
        }
    }

    /// One turn of her walk to cast on foot (`steer::next`): a step is allowed when it stays in her cell or enters one
    /// she can cross; slopes slow or speed it like any walk.
    fn steer_step(&mut self, now: Tick, to: (u16, u16), ground: &impl Ground) {
        let Some(mut steer) = self.steer else { return };
        if let Some(left) = steer.uncast {
            if left == 0 {
                (self.steer, self.spell) = (None, None);
                self.action = Action::Idle;
                return;
            }
            steer.uncast = Some(left - 1);
        }
        let (dx, dz) = (torus_delta(self.x, to.0), torus_delta(self.z, to.1));
        let left = isqrt((dx * dx + dz * dz) as u32) as i32;
        let here = (self.x, self.z);
        // The step as taken: its flat length scaled by the slope ahead (a step checked at its flat length could
        // be refused once lengthened downhill, and she would stand there for ever).
        let sloped = |(sx, sz): (i32, i32)| {
            let dist = isqrt((sx * sx + sz * sz) as u32).max(1) as i32;
            let length = slope_speed(dist, self.grade_ahead((sx, sz), dist, ground.terrain()));
            (sx * length / dist, sz * length / dist)
        };
        let free = |d: (i32, i32)| {
            let (sx, sz) = sloped(d);
            self.may_step(
                here,
                (
                    here.0.wrapping_add(sx as u16),
                    here.1.wrapping_add(sz as u16),
                ),
                ground,
            )
        };
        let to_target = crate::steer::heading_to(here, to);
        if let Some(d) = crate::steer::next(
            &mut steer,
            to_target,
            crate::steer::REAIM.fires(now, 0),
            left,
            free,
        ) {
            let (sx, sz) = sloped(d);
            (self.x, self.z) = (
                self.x.wrapping_add(sx as u16),
                self.z.wrapping_add(sz as u16),
            );
            self.facing = octant(sx, sz);
        }
        self.steer = Some(steer);
    }

    /// Whether a step from `from` to `to` (world units) is allowed: into a cell it can cross, and on foot never onto a
    /// quarter too steep to stand on, its own cell's too (rev/people.md "Walkable slope").
    fn may_step(&self, from: (u16, u16), to: (u16, u16), ground: &impl Ground) -> bool {
        let next = (cell_of(to.0), cell_of(to.1));
        if next != (cell_of(from.0), cell_of(from.1)) && !ground.passable(self.mobility(), next) {
            return false;
        }
        let on_foot = self.mobility() == Mobility::Walk && self.inside.is_none();
        !(on_foot
            && crate::walkable::Quarter::at(to) != crate::walkable::Quarter::at(from)
            && crate::walkable::steep_at(ground.terrain(), to))
    }

    /// Walking on foot onto, or stuck on, a quarter too steep to stand on (rev/people.md "Walkable slope"): it slides down it
    /// as a blown person does (`physics::blown_ground_turn`, no friction there) until it settles, keeping what it
    /// was doing (`go_idle` picks a walk to cast back up).
    fn slide_if_steep(&mut self, terrain: &Heightmap) -> bool {
        // Only on its way somewhere (a refused step): someone idle on steep ground stays put [ours: the original's
        // other trigger, "when its walk flags ask for it", is not traced].
        let standing = matches!(
            self.action,
            Action::Walking { .. } | Action::Stranded { .. }
        );
        let on_foot = self.mobility() == Mobility::Walk
            && self.inside.is_none()
            && self.aboard.is_none()
            && !self.motion.airborne();
        if !(standing
            && on_foot
            && self.is_alive()
            && crate::walkable::steep_at(terrain, (self.x, self.z)))
        {
            return false;
        }
        (self.route, self.planned) = (Vec::new(), false);
        (self.motion, self.action) = (Motion::STILL, Action::Tumbling);
        true
    }

    /// Slope (height per cell, positive uphill) over one flat-ground step towards `(dx, dz)`.
    fn grade_ahead(&self, (dx, dz): (i32, i32), dist: i32, terrain: &Heightmap) -> i32 {
        let (px, pz) = (
            self.x.wrapping_add((dx * SHAMAN_SPEED / dist) as u16),
            self.z.wrapping_add((dz * SHAMAN_SPEED / dist) as u16),
        );
        let h = |x: u16, z: u16| terrain.height_at(x as u32, z as u32, WORLD_UNITS_PER_CELL);
        (h(px, pz) - h(self.x, self.z)) * WORLD_UNITS_PER_CELL as i32 / SHAMAN_SPEED
    }
}

#[derive(PartialEq, Eq)]
enum Step {
    Moved,
    Arrived,
    Blocked,
}

/// A plain move counts as arrived on these turns when near enough its point (`arrived_near`; rev/spells.md
/// "Walk-to-cast (person state 38) and move arrival": every 4th turn).
pub const ARRIVAL_CHECK: Every = Every::new(4);
/// How near its point a plain move counts as arrived, per axis (world units; the person table's byte × 32 + 56).
pub const SHAMAN_ARRIVAL: i32 = 216;
pub const PERSON_ARRIVAL: i32 = 440;

/// Whether a walker of `kind` at `at` is near enough `to` to count as arrived, per axis.
pub fn arrived_near(at: (u16, u16), to: (u16, u16), kind: UnitKind) -> bool {
    let tolerance = if kind == UnitKind::Shaman {
        SHAMAN_ARRIVAL
    } else {
        PERSON_ARRIVAL
    };
    torus_delta(at.0, to.0).abs() <= tolerance && torus_delta(at.1, to.1).abs() <= tolerance
}

/// Walking speed on a slope (height per cell, positive uphill): slower up, faster down, clamped.
pub fn slope_speed(flat: i32, grade: i32) -> i32 {
    (flat * slope_factor(grade) / 256).max(1)
}

/// Walking speed factor in 1/256 on a slope (see `slope_speed`).
pub fn slope_factor(grade: i32) -> i32 {
    let per_100 = if grade > 0 {
        SLOPE_SLOWDOWN_UP
    } else {
        SLOPE_SPEEDUP_DOWN
    };
    (256 - grade * per_100 / 100).clamp(SLOPE_FACTOR_RANGE.0, SLOPE_FACTOR_RANGE.1)
}

pub(crate) fn cell_of(v: u16) -> i32 {
    (v as u32 / WORLD_UNITS_PER_CELL) as i32
}

/// Open sea: all four corners of the cell are at sea level (shore cells are still walkable).
pub fn is_sea(terrain: &Heightmap, (x, z): (i32, i32)) -> bool {
    [(0, 0), (1, 0), (0, 1), (1, 1)]
        .iter()
        .all(|&(dx, dz)| terrain.is_water(x + dx, z + dz))
}

/// Signed shortest offset from `a` to `b` on the 65536-wide torus.
///
/// Half the way round is given as one unit less, so that the squares of two deltas always add up in an `i32`.
pub fn torus_delta(a: u16, b: u16) -> i32 {
    (b.wrapping_sub(a) as i16).max(-i16::MAX) as i32
}

/// A panic run's heading from two random numbers: any direction, `PANIC_REACH` long.
pub fn panic_heading(a: u32, b: u32) -> (i16, i16) {
    let (dx, dz) = ((a % 2049) as i32 - 1024, (b % 2049) as i32 - 1024);
    let len = isqrt((dx * dx + dz * dz) as u32) as i32;
    if len == 0 {
        return (PANIC_REACH as i16, 0);
    }
    (
        (dx * PANIC_REACH / len) as i16,
        (dz * PANIC_REACH / len) as i16,
    )
}

/// What a walk started at `now` adds to a walking `speed`: up to a quarter of it (rev/people.md "Walking speed" [exe]),
/// drawn from the unit's id and the tick, as `idle::roll`.
fn walk_extra(id: UnitId, now: Tick, speed: i32) -> u8 {
    let mut rng = crate::map::Lcg(id.raw().wrapping_mul(2_654_435_761) ^ now.to_wire());
    rng.next_u32();
    (rng.next_u32() % (speed / 4).max(1) as u32) as u8
}

/// Nearest of 8 headings for a direction (0 = +z, 2 = +x, 4 = -z, 6 = -x), integers only.
pub fn octant(dx: i32, dz: i32) -> u8 {
    // tan(22.5 deg) ~ 29/70.
    let (ax, az) = (dx.abs() as i64, dz.abs() as i64);
    if ax * 70 < az * 29 {
        if dz >= 0 { 0 } else { 4 }
    } else if az * 70 < ax * 29 {
        if dx > 0 { 2 } else { 6 }
    } else {
        match (dx > 0, dz > 0) {
            (true, true) => 1,
            (true, false) => 3,
            (false, false) => 5,
            (false, true) => 7,
        }
    }
}

pub fn isqrt(n: u32) -> u32 {
    if n < 2 {
        return n;
    }
    let mut x = n;
    let mut y = x.div_ceil(2);
    while y < x {
        x = y;
        y = (x + n / x) / 2;
    }
    x
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dead_shamans_spirit_leaves_after_lying_a_while_at_once_when_she_drowned() {
        let mut u = Unit::new(UnitId::from_raw(1), TribeId::Blue, UnitKind::Shaman, (0, 0));
        let mut out = |total: Ticks, done: u32| {
            u.action = Action::Dead {
                left: Countdown::with_left(total, Ticks::new(total.get() - done)),
            };
            u.spirit_out()
        };
        let land = reincarnation_wait(false);
        assert_eq!(out(land, 0), None);
        assert_eq!(out(land, SHAMAN_SPIRIT_AT - DYING_TICKS.get()), Some(0));
        assert_eq!(
            out(land, SHAMAN_SPIRIT_AT - DYING_TICKS.get() + 40),
            Some(40)
        );
        assert_eq!(out(reincarnation_wait(true), 0), Some(0));
    }

    #[test]
    fn the_squares_of_two_deltas_add_up_from_one_side_of_the_map_to_the_other() {
        let d = torus_delta(100, 100 + 32768);
        assert_eq!(d, -32767);
        assert!((d * d).checked_add(d * d).is_some());
        assert_eq!(torus_delta(65535, 1), 2, "across the edge");
    }

    #[test]
    fn change_owner_keeps_a_kind_but_turns_a_wildman_into_a_brave() {
        let mut warrior = Unit::new(Id::from_raw(1), Owner::Wild, UnitKind::Warrior, (0, 0));
        warrior.change_owner(TribeId::Blue);
        assert_eq!(
            (warrior.owner, warrior.kind),
            (Owner::Tribe(TribeId::Blue), UnitKind::Warrior),
            "keeps its kind"
        );
        let mut wildman = Unit::new(Id::from_raw(2), Owner::Wild, UnitKind::Wildman, (0, 0));
        wildman.change_owner(TribeId::Red);
        assert_eq!(
            (wildman.owner, wildman.kind),
            (Owner::Tribe(TribeId::Red), UnitKind::Brave),
            "a wildman has no tribe of its own: becomes a brave"
        );
        assert!(
            wildman.health.is_full() && wildman.health.max() == UnitKind::Brave.max_health(),
            "health set from its new kind"
        );
    }

    /// Bare terrain plus a set of walled cells (a stand-in building footprint), for exercising `approach`
    /// around an obstacle without needing a real `Building`/`GameMap`.
    struct WalledGround {
        terrain: Heightmap,
        walls: std::collections::BTreeSet<(i32, i32)>,
    }
    impl Ground for WalledGround {
        fn terrain(&self) -> &Heightmap {
            &self.terrain
        }
        fn walled(&self, cell: (i32, i32)) -> bool {
            self.walls.contains(&cell)
        }
    }

    #[test]
    fn an_attacker_still_reaches_its_target_around_a_wall_in_the_way() {
        let mut walls = std::collections::BTreeSet::new();
        for dz in 0..5 {
            walls.insert((15, 10 + dz));
        }
        let g = WalledGround {
            terrain: land(),
            walls,
        };
        let (u, site) = shaman_at((10, 10));
        let to = (20 * 512 + 256, 10 * 512 + 256);
        let mut u = Unit {
            kind: UnitKind::Brave,
            ..u
        };
        u.attack(Target::Unit(Id::from_raw(2)), to);
        for k in 1..400u32 {
            u.tick(Tick::from_wire(k), &g, Some(&site));
            assert!(
                !matches!(u.action, Action::Stranded { .. }),
                "tick {k}: a wall in the way, not an unreachable target"
            );
            if (u.x, u.z) == to {
                return;
            }
        }
        panic!("never reached the target in 400 ticks: {:?}", (u.x, u.z));
    }

    fn land() -> Heightmap {
        let mut t = Heightmap::new(128);
        for z in 0..128 {
            for x in 0..128 {
                t.set(x, z, 100);
            }
        }
        t
    }

    fn shaman_at(cell: (i32, i32)) -> (Unit, ReincarnationSite) {
        let site = ReincarnationSite::at_cell(TribeId::Blue, cell, 0);
        (Unit::shaman(Id::from_raw(1), &site), site)
    }

    fn run(u: &mut Unit, t: &Heightmap, site: &ReincarnationSite, ticks: usize) -> Vec<UnitEvent> {
        (1..=ticks)
            .filter_map(|k| u.tick(Tick::from_wire(k as u32), t, Some(site)))
            .collect()
    }

    fn run_until(
        u: &mut Unit,
        t: &Heightmap,
        site: &ReincarnationSite,
        done: impl Fn(&Unit) -> bool,
    ) -> usize {
        (1..500)
            .find(|_| {
                u.tick(Tick::ZERO, t, Some(site));
                done(u)
            })
            .unwrap()
    }

    #[test]
    fn a_follower_standing_idle_turns_on_the_spot_and_a_wildman_does_not() {
        let t = land();
        let start = crate::slots::cell_centre((10, 10));
        let stand = |kind| {
            let mut u = Unit::new(Id::from_raw(7), TribeId::Blue, kind, start);
            let mut seen = Vec::new();
            for k in 1..32 * 64 {
                u.tick(Tick::from_wire(k), &t, None);
                seen.push(((u.x, u.z), u.facing, u.shuffling(), u.action));
            }
            seen
        };
        let brave = stand(UnitKind::Brave);
        assert!(
            brave
                .iter()
                .all(|&(at, _, _, a)| at == start && a == Action::Idle),
            "never steps"
        );
        assert!(
            brave.iter().any(|&(.., holding, _)| holding)
                && brave.iter().any(|&(.., holding, _)| !holding)
        );
        let turns: Vec<u8> = brave
            .windows(2)
            .filter(|w| w[0].1 != w[1].1)
            .map(|w| (w[1].1 + 8 - w[0].1) % 8)
            .collect();
        assert!(
            !turns.is_empty() && turns.iter().all(|&d| d == 3 || d == 5),
            "±135°: {turns:?}"
        );
        assert!(
            brave.windows(2).all(|w| w[0].1 == w[1].1 || !w[0].2),
            "turns only when a hold starts"
        );
        assert!(
            stand(UnitKind::Wildman)
                .iter()
                .all(|&(at, f, holding, _)| at == start && f == 0 && !holding)
        );
    }

    #[test]
    fn walking_off_drops_the_spot() {
        let t = land();
        let mut u = Unit::new(
            Id::from_raw(7),
            TribeId::Blue,
            UnitKind::Brave,
            crate::slots::cell_centre((10, 10)),
        );
        let k = (1..32 * 64)
            .find(|&k| {
                u.tick(Tick::from_wire(k), &t, None);
                u.shuffling()
            })
            .unwrap();
        u.action = Action::Walking {
            to: crate::slots::cell_centre((14, 10)),
        };
        u.tick(Tick::from_wire(k + 1), &t, None);
        assert_eq!(u.shuffle, None);
    }

    #[test]
    fn jumps_and_builds_then_tells_the_caller() {
        let t = land();
        let (mut u, site) = shaman_at((10, 10));
        u.action = Action::Flattening {
            at: (10, 11),
            left: Countdown::new(JUMP_TICKS),
        };
        assert_eq!(u.action.countdown().map(Countdown::done), Some(Ticks::ZERO));
        assert_eq!(
            run(&mut u, &t, &site, JUMP_TICKS.get() as usize),
            vec![UnitEvent::Jumped { at: (10, 11) }]
        );
        u.action = Action::Building {
            left: Countdown::new(BUILD_TICKS),
        };
        assert_eq!(
            run(&mut u, &t, &site, BUILD_TICKS.get() as usize - 1),
            vec![]
        );
        assert_eq!(run(&mut u, &t, &site, 1), vec![UnitEvent::Built]);
        assert_eq!(u.action, Action::Idle);
    }

    /// A cell with its north-east corner raised: only its south-west quarter is gentle enough to stand on.
    fn one_gentle_quarter() -> Heightmap {
        let mut t = land();
        t.set(11, 10, 600);
        t
    }

    #[test]
    fn a_step_onto_a_steep_quarter_is_refused_even_in_its_own_cell() {
        let t = one_gentle_quarter();
        let (mut u, site) = shaman_at((10, 10));
        let start = (10 * 512 + 100, 10 * 512 + 400);
        (u.x, u.z) = start;
        assert!(
            !crate::walkable::steep_at(&t, start)
                && crate::walkable::steep_at(&t, (10 * 512 + 400, 10 * 512 + 100))
        );
        u.start(Order::MoveTo {
            x: 10 * 512 + 400,
            z: 10 * 512 + 100,
        });
        run(&mut u, &t, &site, 20);
        assert_eq!(
            crate::walkable::Quarter::at((u.x, u.z)).1,
            crate::walkable::Quarter::SouthWest,
            "never onto the steep quarters"
        );
    }

    #[test]
    fn walking_on_a_steep_quarter_it_slides_down_then_walks_on_to_cast() {
        let t = one_gentle_quarter();
        let (mut u, site) = shaman_at((10, 10));
        let start = (10 * 512 + 450, 10 * 512 + 60);
        (u.x, u.z) = start;
        let to = (40 * 512, 10 * 512);
        assert!(u.walk_to_cast(Spell::Blast { at: to }, to, SHAMAN_SPEED));
        run(&mut u, &t, &site, 1);
        assert!(u.sliding(), "on a steep quarter: it slides, {:?}", u.action);
        run_until(&mut u, &t, &site, |u| !u.sliding());
        assert!(
            !crate::walkable::steep_at(&t, (u.x, u.z)) && (u.x, u.z) != start,
            "settled on gentle ground"
        );
        assert_eq!(
            (u.action, u.walking_to_cast()),
            (Action::Walking { to }, Some(Spell::Blast { at: to })),
            "the walk to cast goes on at once"
        );
    }

    #[test]
    fn walks_to_the_target_then_idles() {
        let t = land();
        let (mut u, site) = shaman_at((10, 10));
        let to = (u.x + 3 * 512, u.z);
        u.order(Order::MoveTo { x: to.0, z: to.1 });
        run(&mut u, &t, &site, 20);
        assert_eq!(u.action, Action::Walking { to });
        assert_eq!(u.facing, 2, "heading +x");
        run_until(&mut u, &t, &site, |u| u.action == Action::Idle);
        assert!(
            arrived_near((u.x, u.z), to, u.kind) && u.x < to.0,
            "a move order counts as arrived within 216 on a check turn: {}",
            to.0 - u.x
        );
        let (mut u, _) = shaman_at((10, 10));
        u.start(Order::MoveTo { x: to.0, z: to.1 });
        run_until(&mut u, &t, &site, |u| u.action == Action::Idle);
        assert_eq!((u.x, u.z), to, "an internal walk goes all the way");
    }

    #[test]
    fn arrival_is_per_axis_and_wider_for_other_people() {
        let to = (10_000, 10_000);
        assert!(
            arrived_near((10_216, 9_784), to, UnitKind::Shaman)
                && !arrived_near((10_217, 10_000), to, UnitKind::Shaman)
        );
        assert!(
            arrived_near((10_440, 10_440), to, UnitKind::Brave),
            "a corner of the square"
        );
    }

    #[test]
    fn panic_headings_are_full_length_in_any_direction() {
        for (a, b) in [(0, 0), (2048, 1024), (1024, 1024), (7, 1500), (u32::MAX, 3)] {
            let (dx, dz) = panic_heading(a, b);
            let len = isqrt((dx as i32 * dx as i32 + dz as i32 * dz as i32) as u32) as i32;
            assert!(
                (PANIC_REACH - 2..=PANIC_REACH).contains(&len),
                "{a},{b}: {len}"
            );
        }
        assert_eq!(
            panic_heading(1024, 1024),
            (PANIC_REACH as i16, 0),
            "no direction: +x"
        );
    }

    #[test]
    fn panics_runs_straight_at_its_speed_without_orders_then_walks_on() {
        let t = land();
        let (mut u, site) = shaman_at((10, 10));
        let start = u.x;
        let to = (u.x, u.z + 2048);
        u.order(Order::MoveTo { x: to.0, z: to.1 });
        u.panic((PANIC_REACH as i16, 0));
        u.order(Order::MoveTo {
            x: u.x,
            z: u.z + 2048,
        });
        run(&mut u, &t, &site, 10);
        assert_eq!(
            (u.x - start, u.facing),
            (10 * PANIC_SPEED as u16, 2),
            "ignores orders, runs +x"
        );
        u.panic((0, PANIC_REACH as i16));
        assert_eq!(u.facing, 2, "panicking already: no new run");
        run(&mut u, &t, &site, PANIC_TICKS.get() as usize - 11);
        assert!(matches!(u.action, Action::Panicking { .. }));
        run(&mut u, &t, &site, 1);
        assert_eq!(
            u.action,
            Action::Walking { to },
            "the first walk, not the order given while panicking"
        );
    }

    #[test]
    fn a_panic_run_slides_along_a_coast_and_never_stands() {
        // Sea from x 20 on: it runs at it aslant and is turned along it.
        let mut t = land();
        for z in 0..t.size() as i32 {
            for x in 20..t.size() as i32 {
                t.set(x, z, 0);
            }
        }
        let (mut u, site) = shaman_at((18, 10));
        u.panic((900, 480));
        let mut at = (u.x, u.z);
        for _ in 0..PANIC_TICKS.get() - 1 {
            run(&mut u, &t, &site, 1);
            assert!((u.x, u.z) != at, "it never stands");
            assert!(!is_sea(&t, u.cell()));
            at = (u.x, u.z);
        }
        assert!(u.z > 16 * 512, "on along the coast");
    }

    #[test]
    fn panic_and_fire_keep_the_queue_and_work_and_a_new_order_drops_the_walk() {
        let t = land();
        let (mut u, site) = shaman_at((10, 10));
        let to = (u.x + 2048, u.z);
        u.order(Order::MoveTo { x: to.0, z: to.1 });
        u.queue.push(Order::Guard);
        u.work = Some(BuildingId::from_raw(7));
        u.panic((0, PANIC_REACH as i16));
        let mut burning = u.clone();
        burning.catch_fire((PANIC_REACH as i16, 0));
        for u in [&u, &burning] {
            assert_eq!(
                (u.queued(), u.work, u.resume_walk),
                (&[Order::Guard][..], Some(BuildingId::from_raw(7)), Some(to))
            );
        }
        run(&mut u, &t, &site, PANIC_TICKS.get() as usize);
        assert_eq!(u.action, Action::Walking { to });
        u.order(Order::MoveTo { x: u.x, z: u.z });
        u.panic((0, PANIC_REACH as i16));
        run(&mut u, &t, &site, PANIC_TICKS.get() as usize);
        assert_ne!(
            u.action,
            Action::Walking { to },
            "the walk given after it is the one resumed"
        );
    }

    #[test]
    fn a_panic_run_turns_away_from_the_sea_and_leaves_by_the_door_first() {
        let mut t = land();
        let (mut u, site) = shaman_at((10, 10));
        sea_cell(&mut t, (11, 10));
        u.panic((PANIC_REACH as i16, 0));
        run(&mut u, &t, &site, 6);
        assert_eq!(
            u.cell(),
            (11, 11),
            "blocked going +x, round the sea on the +z side"
        );

        let t = land();
        let (mut u, _) = shaman_at((10, 10));
        let door = (u.x, u.z - 1024);
        u.inside = Some(Inside {
            building: Id::from_raw(7),
            door,
        });
        u.panic((PANIC_REACH as i16, 0));
        run(&mut u, &t, &site, 10);
        assert_eq!(
            (u.inside, u.x),
            (None, door.0),
            "out by the door, then the run"
        );
        u.tick(Tick::ZERO, &t, Some(&site));
        assert_eq!(u.x, door.0 + PANIC_SPEED as u16);
    }

    #[test]
    fn someone_inside_goes_round_a_neighbour_s_corner_to_the_door() {
        let t = land();
        let (own, other) = (Id::from_raw(7), Id::from_raw(8));
        let mut walls = path::Walls::default();
        walls.set([((10, 11), own), ((11, 11), other)].into_iter().collect());
        let blockers = path::Blockers::default();
        let (mut u, _) = shaman_at((10, 11));
        (u.x, u.z) = (10 * 512 + 460, 11 * 512 + 190);
        let door = (11 * 512 + 200, 10 * 512 + 430);
        u.order(Order::MoveTo {
            x: 14 * 512,
            z: 8 * 512,
        });
        u.inside = Some(Inside {
            building: own,
            door,
        });
        let ground = path::Walled {
            terrain: &t,
            walls: &walls,
            blockers: &blockers,
            inside: Some(own),
            failed: None,
            regions: None,
        };
        assert!(
            !u.may_step((u.x, u.z), (11 * 512 + 20, 11 * 512 + 80), &ground),
            "the straight line clips the neighbour"
        );
        let out = (0..60).any(|k| {
            u.tick(Tick::from_wire(k), &ground, None);
            assert_ne!(walls.at(u.cell()), Some(other));
            u.inside.is_none()
        });
        assert!(out, "at {:?}, {:?}", (u.x, u.z), u.action);
        assert_eq!((u.x, u.z), door);
    }

    #[test]
    fn walks_the_short_way_across_the_map_edge() {
        let t = land();
        let (mut u, site) = shaman_at((127, 0));
        u.order(Order::MoveTo { x: 256, z: u.z });
        u.tick(Tick::ZERO, &t, Some(&site));
        let stepped = (u.x - (127 * 512 + 256)) as i32;
        assert!((SHAMAN_SPEED..=SHAMAN_SPEED * 5 / 4).contains(&stepped));
        assert_eq!(u.facing, 2);
    }

    #[test]
    fn slower_uphill_faster_downhill() {
        assert_eq!(slope_speed(SHAMAN_SPEED, 0), SHAMAN_SPEED);
        assert_eq!(
            slope_speed(SHAMAN_SPEED, 100),
            SHAMAN_SPEED / 4,
            "steep hill: quarter speed"
        );
        assert_eq!(
            slope_speed(SHAMAN_SPEED, 30),
            41,
            "gentle ramp: ~22% slower"
        );
        assert_eq!(
            slope_speed(SHAMAN_SPEED, -100),
            SHAMAN_SPEED * 3 / 2,
            "steep descent: 1.5x"
        );
        assert!(
            slope_speed(SHAMAN_SPEED, 30) < SHAMAN_SPEED
                && slope_speed(SHAMAN_SPEED, -30) > SHAMAN_SPEED,
            "gentle ramp"
        );
        assert_eq!(
            slope_speed(SHAMAN_SPEED, 1000),
            SHAMAN_SPEED / 8,
            "cliffs: clamped, never stuck"
        );
        assert_eq!(slope_speed(SHAMAN_SPEED, -1000), SHAMAN_SPEED * 3 / 2);
    }

    #[test]
    fn climbing_a_ramp_takes_longer_than_coming_down() {
        let mut t = land();
        for z in 0..128 {
            for x in 10..=20 {
                t.set(x, z, 100 + (x as u16 - 10) * 50);
            }
            for x in 21..30 {
                t.set(x, z, 600);
            }
        }
        let ticks_to = |from: (i32, i32), to_cell: i32| {
            let (mut u, site) = shaman_at(from);
            let to = (to_cell as u16 * 512 + 256, u.z);
            u.order(Order::MoveTo { x: to.0, z: to.1 });
            (1..500).find(|_| {
                u.tick(Tick::ZERO, &t, Some(&site));
                u.action == Action::Idle
            })
        };
        let (up, down, flat) = (
            ticks_to((10, 5), 20).unwrap(),
            ticks_to((20, 5), 10).unwrap(),
            ticks_to((40, 5), 50).unwrap(),
        );
        assert!(
            down < flat && flat < up,
            "down {down} < flat {flat} < up {up}"
        );
    }

    /// Makes the cell open sea: its corners and their neighbours at sea level (a sea point's 3 × 3 rule).
    fn sea_cell(t: &mut Heightmap, (x, z): (i32, i32)) {
        for dz in -1..=2 {
            for dx in -1..=2 {
                t.set(x + dx, z + dz, 0);
            }
        }
    }

    /// Ticks until idle at `to` (None if not within `max`), asserting she never stands in the sea.
    fn walk(
        u: &mut Unit,
        t: &Heightmap,
        site: &ReincarnationSite,
        to: (u16, u16),
        max: usize,
    ) -> Option<usize> {
        u.order(Order::MoveTo { x: to.0, z: to.1 });
        (1..=max).find(|_| {
            u.tick(Tick::ZERO, t, Some(site));
            assert!(!is_sea(t, u.cell()), "in the sea at {:?}", u.cell());
            u.action == Action::Idle
        })
    }

    #[test]
    fn walks_around_a_lake() {
        let mut t = land();
        for z in 6..15 {
            for x in 13..17 {
                sea_cell(&mut t, (x, z));
            }
        }
        let (mut u, site) = shaman_at((10, 10));
        let to = (20 * 512 + 256, u.z);
        let ticks = walk(&mut u, &t, &site, to, 300).expect("arrives");
        assert!(
            arrived_near((u.x, u.z), to, u.kind),
            "arrived: {:?} for {to:?}",
            (u.x, u.z)
        );
        assert!(ticks > 10 * 8, "longer than straight across: {ticks}");
    }

    #[test]
    fn walks_around_a_cliff() {
        let mut t = land();
        for z in 6..15 {
            for x in 14..17 {
                t.set(x, z, 500);
            }
        }
        let (mut u, site) = shaman_at((10, 10));
        let to = (20 * 512 + 256, u.z);
        assert!(walk(&mut u, &t, &site, to, 300).is_some());
        assert!(
            arrived_near((u.x, u.z), to, u.kind),
            "arrived: {:?} for {to:?}",
            (u.x, u.z)
        );
        let (mut u, site) = shaman_at((10, 10));
        let start = (u.x, u.z);
        let top = (15 * 512 + 256, start.1);
        walk(&mut u, &t, &site, top, 10);
        assert_eq!(
            (u.action, u.x, u.z),
            (Action::Stranded { to: top }, start.0, start.1),
            "top of the cliff: unreachable"
        );
    }

    #[test]
    fn replans_when_the_terrain_changes_on_the_way() {
        let mut t = land();
        let (mut u, site) = shaman_at((10, 10));
        let to = (30 * 512 + 256, u.z);
        u.order(Order::MoveTo { x: to.0, z: to.1 });
        run(&mut u, &t, &site, 20);
        for z in 0..20 {
            sea_cell(&mut t, (22, z));
        }
        assert!(walk(&mut u, &t, &site, to, 600).is_some());
        assert!(
            arrived_near((u.x, u.z), to, u.kind),
            "arrived: {:?} for {to:?}",
            (u.x, u.z)
        );
    }

    #[test]
    fn a_blocked_walker_goes_round_and_keeps_its_route() {
        let t = land();
        let (mut u, site) = shaman_at((10, 10));
        let to = (30 * 512 + 256, u.z);
        u.order(Order::MoveTo { x: to.0, z: to.1 });
        run(&mut u, &t, &site, 3);
        let route = u.route.clone();
        let g = WalledGround {
            terrain: t,
            walls: [(15, 10)].into(),
        };
        let mut stepped_aside = false;
        for k in 4..600 {
            u.tick(Tick::from_wire(k), &g, Some(&site));
            stepped_aside |= u.detour.is_some();
            if u.action == Action::Idle {
                break;
            }
            assert_eq!(u.route, route, "turn {k}");
        }
        assert!(stepped_aside);
        assert!(arrived_near((u.x, u.z), to, u.kind), "{:?}", (u.x, u.z));
    }

    #[test]
    fn an_attacker_near_its_target_steers_straight_a_far_one_takes_a_route() {
        let t = land();
        for (cells, routed) in [(6, false), (20, true)] {
            let (u, site) = shaman_at((10, 10));
            let mut u = Unit {
                kind: UnitKind::Brave,
                ..u
            };
            u.attack(
                Target::Unit(Id::from_raw(2)),
                ((10 + cells) * 512 + 256, 10 * 512 + 256),
            );
            run(&mut u, &t, &site, 3);
            assert_eq!(!u.route.is_empty(), routed, "{cells} cells");
        }
    }

    #[test]
    fn a_walker_keeps_its_route_when_the_ground_changes_but_does_not_block_it() {
        let mut t = land();
        for z in 0..20 {
            sea_cell(&mut t, (20, z));
        }
        let (mut u, site) = shaman_at((10, 10));
        let to = (30 * 512 + 256, u.z);
        u.order(Order::MoveTo { x: to.0, z: to.1 });
        run(&mut u, &t, &site, 3);
        let detour = u.route.clone();
        assert!(detour.len() > 1, "around the lake: {detour:?}");
        for z in -1..22 {
            for x in 19..23 {
                t.set(x, z, 100);
            }
        }
        run(&mut u, &t, &site, 1);
        assert!(
            u.route == detour || u.route[..] == detour[..detour.len() - 1],
            "no new search for a shortcut: {:?}",
            u.route
        );
        assert!(walk(&mut u, &t, &site, to, 600).is_some());
    }

    #[test]
    fn unreachable_target_strands_her_until_a_path_opens() {
        let mut t = land();
        for z in 0..128 {
            sea_cell(&mut t, (15, z));
            sea_cell(&mut t, (5, z));
        }
        let (u, site) = shaman_at((10, 10));
        let mut u = Unit {
            kind: UnitKind::Brave,
            ..u
        };
        let start = (u.x, u.z);
        let to = (20 * 512 + 256, u.z);
        u.order(Order::MoveTo { x: to.0, z: to.1 });
        run(&mut u, &t, &site, 3 * STRANDED_CHECK.period() as usize);
        assert_eq!(
            (u.action, u.x, u.z),
            (Action::Stranded { to }, start.0, start.1),
            "arms up, not moving"
        );
        for z in 0..128 {
            for x in 15..17 {
                t.set(x, z, 100);
            }
        }
        assert!(
            walk(&mut u, &t, &site, to, 200).is_some(),
            "bridge built: walks over"
        );
    }

    #[test]
    fn an_attacker_whose_target_is_walled_off_is_stranded_instead_of_stuck_forever() {
        // `Action::Attacking`'s own `approach` has no fallback at all once `path::route` comes back empty:
        // `self.route` stays empty and every tick after does nothing, silently - the exact "stuck in the
        // walking pose, never losing life, nothing to see" bug this guards against (`STUCK_MIN_PROGRESS`'s
        // own doc).
        let mut t = land();
        for z in 0..128 {
            sea_cell(&mut t, (15, z));
            sea_cell(&mut t, (5, z));
        }
        let (u, site) = shaman_at((10, 10));
        let mut u = Unit {
            kind: UnitKind::Brave,
            ..u
        };
        let start = (u.x, u.z);
        let to = (20 * 512 + 256, u.z);
        u.attack(Target::Unit(Id::from_raw(2)), to);
        // `run` always starts counting ticks at 1, so advance `now` by hand here to keep it continuous
        // across both checks below (unlike the other tests in this module, which only ever check the end
        // state of one single `run`).
        for k in 1..STUCK_WINDOW.get() {
            u.tick(Tick::from_wire(k), &t, Some(&site));
        }
        assert_eq!(
            (u.action, u.x, u.z),
            (
                Action::Attacking {
                    target: Target::Unit(Id::from_raw(2)),
                    to
                },
                start.0,
                start.1
            ),
            "not yet: still within the window"
        );
        u.tick(Tick::from_wire(STUCK_WINDOW.get()), &t, Some(&site));
        u.tick(Tick::from_wire(STUCK_WINDOW.get() + 1), &t, Some(&site));
        assert_eq!(
            (u.action, u.x, u.z),
            (Action::Stranded { to }, start.0, start.1),
            "stuck the whole window: arms up instead of frozen forever"
        );
    }

    #[test]
    fn a_genuinely_moving_attacker_is_never_mistaken_for_stuck() {
        let t = land();
        let (u, site) = shaman_at((10, 10));
        let mut u = Unit {
            kind: UnitKind::Brave,
            ..u
        };
        let to = (40 * 512 + 256, u.z);
        u.attack(Target::Unit(Id::from_raw(2)), to);
        run(&mut u, &t, &site, STUCK_WINDOW.get() as usize * 3);
        assert!(
            matches!(u.action, Action::Attacking { .. }),
            "clear open ground the whole way: never flagged stuck"
        );
        assert_ne!(
            (u.x, u.z),
            (10 * 512 + 256, u.z),
            "and it actually did walk"
        );
    }

    #[test]
    fn stranded_it_waits_out_its_grace_then_loses_56_a_check_and_leaving_restarts_it() {
        let mut t = land();
        sea_cell(&mut t, (20, 10));
        let (u, site) = shaman_at((10, 10));
        let mut u = Unit {
            kind: UnitKind::Brave,
            health: Health::full(1000),
            ..u
        };
        u.order(Order::MoveTo {
            x: 20 * 512 + 256,
            z: u.z,
        });
        run(&mut u, &t, &site, 1);
        let checks_free = (1..)
            .find(|_| u.stranded_check(STRANDED_GRACE_HUMAN) || u.health.current() < 1000)
            .unwrap();
        assert_eq!(
            checks_free, 52,
            "51 checks of grace (408 turns), the 52nd hurts"
        );
        assert_eq!(u.health.current(), 1000 - STRANDED_DAMAGE);
        u.order(Order::Stop);
        run(&mut u, &t, &site, 1);
        assert_eq!(u.stranded_for, 0, "leaving restarts the grace");
        u.order(Order::MoveTo {
            x: 20 * 512 + 256,
            z: u.z,
        });
        run(&mut u, &t, &site, 1);
        assert!(
            (0..51).all(|_| !u.stranded_check(STRANDED_GRACE_HUMAN))
                && u.health.current() == 1000 - STRANDED_DAMAGE
        );
        let kills = (0..20)
            .position(|_| u.stranded_check(STRANDED_GRACE_HUMAN))
            .unwrap();
        assert_eq!(
            (kills, u.is_alive()),
            (16, false),
            "17 more hits: 1000 = 18 × 56 - 8"
        );
        assert_eq!(
            (
                stranded_grace(Owner::Wild, false),
                stranded_grace(Owner::Tribe(TribeId::Red), true)
            ),
            (STRANDED_GRACE_WILD, STRANDED_GRACE_COMPUTER)
        );
    }

    #[test]
    fn the_shaman_is_stranded_by_an_unreachable_target_too() {
        let mut t = land();
        sea_cell(&mut t, (20, 10));
        let (mut u, site) = shaman_at((10, 10));
        let start = (u.x, u.z);
        let to = (20 * 512 + 256, u.z);
        u.order(Order::MoveTo { x: to.0, z: to.1 });
        run(&mut u, &t, &site, 10);
        assert_eq!(
            (u.action, u.x, u.z),
            (Action::Stranded { to }, start.0, start.1)
        );
    }

    #[test]
    fn cast_jump_ends_back_idle() {
        let t = land();
        let (mut u, site) = shaman_at((10, 10));
        u.order(Order::Cast);
        assert_eq!(u.action.countdown().map(Countdown::done), Some(Ticks::ZERO));
        run(&mut u, &t, &site, CAST_TICKS.get() as usize - 1);
        assert!(matches!(u.action, Action::Casting { left } if left.left() == Ticks::new(1)));
        run(&mut u, &t, &site, 1);
        assert_eq!(u.action, Action::Idle);
    }

    #[test]
    fn the_spell_leaves_her_into_the_jump_unless_an_order_comes_first() {
        let t = land();
        let (mut u, site) = shaman_at((10, 10));
        let spell = Spell::Blast { at: (100, 100) };
        assert!(u.cast_spell(spell, None));
        let events: Vec<_> = (1..=CAST_TICKS.get())
            .map(|n| (n, u.tick(Tick::ZERO, &t, Some(&site))))
            .filter(|e| e.1.is_some())
            .collect();
        assert_eq!(
            events,
            [(
                CAST_RELEASE.get(),
                Some(UnitEvent::Released { spell, on: None })
            )]
        );
        assert!(u.cast_spell(spell, None));
        u.order(Order::Stop);
        run(&mut u, &t, &site, CAST_TICKS.get() as usize);
        assert_eq!(u.action, Action::Idle, "cancelled, nothing released");
    }

    #[test]
    fn pulled_into_a_fight_she_drops_the_spell_she_held() {
        let (mut u, _) = shaman_at((10, 10));
        assert!(u.cast_spell(Spell::Blast { at: (100, 100) }, None));
        u.join(Action::Melee {
            melee: crate::id::Id::from_raw(1),
            place: (u.x, u.z),
            stance: crate::melee::Stance::ToPlace,
        });
        assert_eq!(u.walking_to_cast(), None, "not cast again once out of it");
    }

    #[test]
    fn teleport_jumps_first_then_moves() {
        let mut t = land();
        let (mut u, site) = shaman_at((10, 10));
        let (start, to) = ((u.x, u.z), (30 * 512 + 100, 40 * 512 + 7));
        u.cast_teleport(to);
        run(&mut u, &t, &site, CAST_TICKS.get() as usize - 1);
        assert_eq!((u.x, u.z), start, "still jumping where she was");
        assert!(matches!(u.action, Action::Casting { left } if left.left() == Ticks::new(1)));
        run(&mut u, &t, &site, 1);
        assert_eq!(
            (u.x, u.z, u.action),
            (to.0, to.1, Action::Landing),
            "at the target, up in the air"
        );
        assert_eq!(u.motion, Motion::flying(Velocity::ZERO, 100 + LANDING_DROP));
        u.order(Order::Stop);
        run(&mut u, &t, &site, 4);
        assert_eq!(
            (u.action, u.motion.height),
            (Action::Landing, Some(100 + LANDING_DROP - 192)),
            "falling, no orders"
        );
        run(&mut u, &t, &site, 1);
        assert_eq!(
            (u.action, u.motion),
            (Action::Idle, Motion::STILL),
            "landed"
        );
        sea_cell(&mut t, (5, 5));
        u.cast_teleport((5 * 512, 5 * 512));
        run(&mut u, &t, &site, CAST_TICKS.get() as usize);
        assert_eq!((u.x, u.z), to, "the target became sea meanwhile: stays");
        u.cast_teleport(start);
        u.order(Order::Stop);
        run(&mut u, &t, &site, CAST_TICKS.get() as usize);
        assert_eq!((u.x, u.z), to, "an order cancels it");
    }

    #[test]
    fn drowns_dies_and_reincarnates_at_the_site() {
        let mut t = land();
        let (mut u, site) = shaman_at((10, 10));
        u.order(Order::Stop);
        u.x += 20 * 512;
        sea_cell(&mut t, u.cell());
        u.tick(Tick::ZERO, &t, Some(&site));
        assert_eq!(
            (u.action, u.health.current()),
            (Action::Drowning { sunk: DROWN_SINK }, SHAMAN_MAX_HEALTH),
            "sinking, its health untouched"
        );
        u.order(Order::MoveTo { x: 0, z: 0 });
        assert!(
            matches!(u.action, Action::Drowning { .. }),
            "no orders while drowning"
        );
        let events = run(&mut u, &t, &site, (DROWN_DEPTH / DROWN_SINK - 2) as usize);
        assert_eq!(
            (events, u.action),
            (
                vec![],
                Action::Drowning {
                    sunk: DROWN_DEPTH - DROWN_SINK
                }
            ),
            "full health or not"
        );
        let events = run(&mut u, &t, &site, 1);
        assert_eq!(
            (events, u.health.current(), u.is_alive()),
            (vec![UnitEvent::Died], 0, false)
        );
        let events = run(&mut u, &t, &site, REINCARNATION_DROWNED.get() as usize - 1);
        assert_eq!(
            events,
            vec![UnitEvent::LevelSiteSoon],
            "only the site's levelling before the 333rd turn from a drowning spot"
        );
        let events = run(&mut u, &t, &site, 1);
        assert_eq!(events, vec![UnitEvent::Reincarnated]);
        assert_eq!(
            (u.x, u.z, u.health.current(), u.action),
            (site.x, site.z, SHAMAN_MAX_HEALTH, Action::Idle)
        );
    }

    #[test]
    fn only_the_shaman_reincarnates() {
        let mut t = land();
        let (shaman, site) = shaman_at((10, 10));
        let mut brave = Unit::new(
            Id::from_raw(7),
            TribeId::Blue,
            UnitKind::Brave,
            (shaman.x + 20 * 512, shaman.z),
        );
        assert_eq!(brave.health, Health::full(UnitKind::Brave.max_health()));
        sea_cell(&mut t, brave.cell());
        let ticks = run_until(&mut brave, &t, &site, |u| !u.is_alive());
        assert!(
            matches!(brave.action, Action::Dying { fell: false, .. }),
            "drowned standing: falls down as usual"
        );
        run(&mut brave, &t, &site, DYING_TICKS.get() as usize);
        assert!(
            matches!(brave.action, Action::Spirit { climbing: true, .. }),
            "its spirit rises (climbing: died on a sea cell), no reincarnation"
        );
        assert_eq!(
            run(&mut brave, &t, &site, SPIRIT_CLIMB_TICKS.get() as usize),
            [UnitEvent::Gone]
        );
        assert!(ticks > 1 && brave.kind == UnitKind::Brave);
    }

    #[test]
    fn a_dead_shaman_with_no_site_rises_as_a_spirit_instead_of_staying_stuck() {
        // `DO SET_REINCARNATION OFF` (ai-scripts.md) reaches exactly this: no site for this owner.
        let t = land();
        let (mut u, site) = shaman_at((10, 10));
        u.action = Action::Dead {
            left: Countdown::new(Ticks::new(1)),
        };
        assert_eq!(u.tick(Tick::ZERO, &t, None), None);
        assert!(
            matches!(
                u.action,
                Action::Spirit {
                    climbing: false,
                    ..
                }
            ),
            "falls through to Spirit (calm: on dry land), not stuck in Dead"
        );
        assert_eq!(
            run(&mut u, &t, &site, SPIRIT_CALM_TICKS.get() as usize),
            [UnitEvent::Gone]
        );
    }

    #[test]
    fn a_wildman_always_climbs_even_dying_on_dry_land() {
        let t = land();
        let (mut u, site) = shaman_at((10, 10));
        u.kind = UnitKind::Wildman;
        u.die(false);
        run(&mut u, &t, &site, DYING_TICKS.get() as usize);
        assert!(
            matches!(u.action, Action::Spirit { climbing: true, .. }),
            "a wildman always climbs, whatever killed it or where"
        );
    }

    #[test]
    fn a_follower_dying_on_dry_land_gets_the_calm_rise_not_climbing() {
        let t = land();
        let (mut u, site) = shaman_at((10, 10));
        u.kind = UnitKind::Brave;
        u.die(false);
        run(&mut u, &t, &site, DYING_TICKS.get() as usize);
        assert!(matches!(
            u.action,
            Action::Spirit {
                climbing: false,
                ..
            }
        ));
    }

    #[test]
    fn climbing_rises_at_a_steady_rate_with_no_gravity_calm_never_leaves_the_ground() {
        let t = land();
        let (mut u, site) = shaman_at((10, 10));
        u.kind = UnitKind::Wildman;
        u.die(false);
        run(&mut u, &t, &site, DYING_TICKS.get() as usize);
        let ground = u
            .motion
            .height
            .expect("already rising, set at its own ground height");
        run(&mut u, &t, &site, 5);
        assert_eq!(
            u.motion.height,
            Some(ground + 5 * SPIRIT_CLIMB_RATE),
            "steady rate, no gravity to slow it"
        );

        u.kind = UnitKind::Brave;
        u.die(false);
        run(&mut u, &t, &site, DYING_TICKS.get() as usize + 3);
        assert_eq!(
            u.motion.height, None,
            "the calm variant never leaves the ground"
        );
    }

    #[test]
    fn kinds_walk_at_their_own_speed() {
        let t = land();
        let ticks = |kind: UnitKind| {
            let (s, site) = shaman_at((10, 10));
            // Each walk rolls its own pace: many of them, together.
            (2..42)
                .map(|id| {
                    let mut u = Unit::new(Id::from_raw(id), TribeId::Blue, kind, (s.x, s.z));
                    walk(&mut u, &t, &site, (s.x + 10 * 512, s.z), 500).unwrap()
                })
                .sum::<usize>()
        };
        assert!(
            ticks(UnitKind::Spy) < ticks(UnitKind::Brave)
                && ticks(UnitKind::Brave) < ticks(UnitKind::Warrior)
        );
    }

    #[test]
    fn tumbling_takes_no_orders_and_ends_once_still_on_the_ground() {
        let t = land();
        let (mut u, site) = shaman_at((10, 10));
        let (x, z) = (u.x, u.z);
        u.action = Action::Tumbling;
        u.motion = Motion::flying(Velocity::new(10, 40, 0), 100);
        u.order(Order::MoveTo { x: 0, z: 0 });
        run(&mut u, &t, &site, 2);
        assert_eq!(
            (u.action, u.motion.height, u.x),
            (Action::Tumbling, Some(148), x + 14),
            "no orders, flying, air drag slowing the horizontal speed each tick"
        );
        run(&mut u, &t, &site, 3);
        assert_eq!(
            (u.motion, (u.x, u.z)),
            (Motion::STILL, (x + 20, z)),
            "landed, no longer moving"
        );
        assert_eq!(u.action, Action::Idle);
        assert!(!u.locked() && u.takes_orders(), "no wait to get up");
        (u.action, u.motion.velocity) = (Action::Tumbling, Velocity::new(5, 0, 0));
        run(&mut u, &t, &site, 1);
        assert_eq!(
            u.x,
            x + 20,
            "rolling on the ground: friction stops it at once"
        );
        assert_eq!(u.action, Action::Idle, "then it is up");
    }

    #[test]
    fn locked_and_not_pickable_while_tumbling_or_lifted() {
        let (mut u, _) = shaman_at((10, 10));
        assert_eq!(u.pickable().map(|p| p.id), Some(u.id));
        u.motion.height = Some(1000);
        assert!(u.locked() && u.pickable().is_none(), "lifted");
        (u.motion.height, u.action) = (None, Action::Tumbling);
        assert!(
            u.locked() && u.pickable().is_none(),
            "rolling on the ground"
        );
    }

    #[test]
    fn flung_it_flies_slides_settles_then_walks_on() {
        let t = land();
        let (mut u, site) = shaman_at((10, 10));
        u.order(Order::MoveTo {
            x: u.x + 5 * 512,
            z: u.z,
        });
        u.fling(Velocity::new(70, 49, 0), 100);
        assert_eq!(
            (u.action, u.motion),
            (
                Action::Tumbling,
                Motion::flying(Velocity::new(70, 49, 0), 100)
            )
        );
        u.fling(Velocity::new(10, 10, 0), 0);
        assert_eq!(
            u.motion,
            Motion::flying(Velocity::new(80, 59, 0), 100),
            "pushes add up, the height is kept"
        );
        let x = u.x;
        let ticks = run_until(&mut u, &t, &site, |u| !u.motion.airborne());
        assert_eq!(
            (ticks, u.x),
            (5, x + 370),
            "flew, landed (370, not 5 * 80: air drag)"
        );
        assert_eq!(u.motion.velocity.x, 70, "landed sliding at its speed then");
        run_until(&mut u, &t, &site, |u| !u.sliding());
        assert_eq!(
            u.x,
            x + 370 + 42,
            "slid on: 70 - 28 = 42, then 14 is slow enough"
        );
        assert!(
            matches!(u.action, Action::Walking { .. }),
            "its order kept: {:?}",
            u.action
        );
        let mut dead = Unit {
            action: Action::Dead {
                left: Countdown::new(REINCARNATION),
            },
            ..u.clone()
        };
        dead.fling(Velocity::new(10, 10, 0), 100);
        assert!(matches!(dead.action, Action::Dead { .. }) && dead.motion == Motion::STILL);
    }

    #[test]
    fn landing_in_the_sea_drowns_whatever_the_health() {
        let mut t = land();
        let (mut u, site) = shaman_at((10, 10));
        for z in -1..=1 {
            for x in 1..=4 {
                sea_cell(&mut t, (u.cell().0 + x, u.cell().1 + z));
            }
        }
        u.fling(Velocity::new(120, 60, 0), 100);
        let mut events = Vec::new();
        while !matches!(u.action, Action::Drowning { .. }) {
            assert!(
                u.motion.airborne() || u.sliding() || u.action == Action::Idle,
                "flies, slides on the sea, settles: {:?}",
                u.action
            );
            events.extend(u.tick(Tick::ZERO, &t, Some(&site)));
        }
        assert_eq!(
            (is_sea(&t, u.cell()), events, u.action),
            (
                true,
                vec![UnitEvent::Splashed],
                Action::Drowning { sunk: DROWN_SINK }
            ),
            "then the same drowning as walking in, with its splash"
        );
        let events = run(&mut u, &t, &site, (DROWN_DEPTH / DROWN_SINK - 1) as usize);
        assert_eq!(
            events,
            vec![UnitEvent::Died],
            "16 turns later, whatever its health"
        );
    }

    #[test]
    fn landing_dead_in_the_sea_splashes_on_landing_not_when_its_spirit_rises() {
        let mut t = land();
        let (_, site) = shaman_at((10, 10));
        let mut u = Unit::new(
            Id::from_raw(7),
            TribeId::Blue,
            UnitKind::Brave,
            (10 * 512 + 256, 10 * 512 + 256),
        );
        sea_cell(&mut t, u.cell());
        u.health = Health::new(0, u.health.max());
        u.fling(Velocity::new(0, 40, 0), 100);
        let mut events = Vec::new();
        while u.motion.airborne() || u.sliding() {
            events.extend(u.tick(Tick::ZERO, &t, Some(&site)));
        }
        assert_eq!(
            (events, matches!(u.action, Action::Dying { fell: true, .. })),
            (vec![UnitEvent::Splashed], true),
            "its splash the turn it settles"
        );
        let events = run(&mut u, &t, &site, DYING_TICKS.get() as usize);
        assert!(
            matches!(u.action, Action::Spirit { climbing: true, .. }) && events.is_empty(),
            "no second splash as its spirit rises: {events:?}"
        );
    }

    #[test]
    fn landing_on_ground_stands_up_unless_no_health_is_left() {
        let mut t = land();
        let (mut u, site) = shaman_at((10, 10));
        u.fling(Velocity::new(0, 40, 0), 100);
        assert_eq!(run_until(&mut u, &t, &site, |u| !u.motion.airborne()), 4);
        assert!(
            u.sliding(),
            "landed, still blown for its turn on the ground"
        );
        run(&mut u, &t, &site, 1);
        assert!(u.action == Action::Idle, "then stands up");
        u.health = Health::new(0, SHAMAN_MAX_HEALTH);
        u.fling(Velocity::new(0, 40, 0), 100);
        assert_eq!(run(&mut u, &t, &site, 5), [UnitEvent::Died]);
        assert!(
            matches!(u.action, Action::Dying { fell: true, .. }),
            "already down: lies there rather than falls"
        );
        let (mut u, _) = shaman_at((20, 20));
        t.set(u.cell().0 + 1, u.cell().1, 1000);
        u.fling(Velocity::new(0, 40, 0), 100);
        run_until(&mut u, &t, &site, |u| !u.sliding() && !u.motion.airborne());
        assert!(
            u.action == Action::Idle,
            "on a cliff: slides off it, then stands up"
        );
        assert!(physics::walkable(&t, (u.x, u.z)));
    }

    #[test]
    fn a_unit_whose_death_is_held_off_on_landing_does_not_heal_back_to_life() {
        let mut u = Unit {
            motion: Motion::STILL,
            action: Action::Tumbling,
            ..shaman_at((10, 10)).0
        };
        u.health = Health::new(0, SHAMAN_MAX_HEALTH);
        assert!(
            !u.heals(),
            "no life left: dies at its next turn, whatever the heal turn"
        );
        u.health = Health::new(10, SHAMAN_MAX_HEALTH);
        assert!(!u.heals(), "still tumbling");
    }

    #[test]
    fn a_hard_landing_off_the_sea_is_reported_once_a_soft_one_is_not() {
        let mut t = land();
        let (mut u, site) = shaman_at((10, 10));
        u.fling(Velocity::new(0, 230, 0), 100);
        let events = run(&mut u, &t, &site, 20);
        assert!(
            matches!(
                events[..],
                [UnitEvent::HardLanding {
                    damage: FALL_DAMAGE
                }]
            ),
            "thrown up 230: lands at about -230, flat"
        );
        assert_eq!(u.action, Action::Idle, "then up as usual");
        let (mut u, _) = shaman_at((10, 10));
        u.fling(Velocity::new(0, 120, 0), 100);
        assert!(run(&mut u, &t, &site, 20).is_empty(), "too slow to hurt");
        let (mut u, _) = shaman_at((30, 30));
        sea_cell(&mut t, u.cell());
        u.fling(Velocity::new(0, 230, 0), 100);
        assert!(
            !run(&mut u, &t, &site, 20)
                .iter()
                .any(|e| matches!(e, UnitEvent::HardLanding { .. })),
            "never on the sea"
        );
    }

    #[test]
    fn landing_with_no_health_left_dies_even_on_a_cliff() {
        // A fatal hit taken mid-flight (`take_damage`'s `!airborne` guard) only calls `die` on landing
        // (`touch_down`): landing anywhere neither standing ground nor sea must still kill it, not just
        // the two terrain-specific cases, or a zero-health unit silently comes back to life as Idle.
        let mut t = land();
        let (mut u, site) = shaman_at((20, 20));
        t.set(u.cell().0 + 1, u.cell().1, 1000);
        u.health = Health::new(0, SHAMAN_MAX_HEALTH);
        u.fling(Velocity::new(0, 40, 0), 100);
        run_until(&mut u, &t, &site, |u| !u.sliding() && !u.motion.airborne());
        assert!(
            matches!(u.action, Action::Dying { fell: true, .. }),
            "slides off the cliff, then dies where it settles"
        );
    }

    #[test]
    fn no_drowning_in_the_air_over_the_sea() {
        let mut t = land();
        let (mut u, site) = shaman_at((10, 10));
        sea_cell(&mut t, u.cell());
        (u.action, u.motion) = (Action::Tumbling, Motion::flying(Velocity::ZERO, 50));
        run(&mut u, &t, &site, 1);
        assert_eq!((u.action, u.health.is_full()), (Action::Tumbling, true));
        u.motion = Motion::STILL;
        run(&mut u, &t, &site, 1);
        assert!(
            u.action == Action::Idle,
            "settles first (\"Knockback and landing\")"
        );
        run(&mut u, &t, &site, 1);
        assert!(matches!(u.action, Action::Drowning { .. }));
    }

    #[test]
    fn each_kind_heals_its_own_amount() {
        let (s, _) = shaman_at((10, 10));
        let healed = |kind: UnitKind| {
            let mut u = Unit {
                kind,
                health: Health::new(10, kind.max_health()),
                ..s.clone()
            };
            u.heal();
            u.health.current() - 10
        };
        assert_eq!(UnitKind::ALL.map(healed), [32, 4, 6, 4, 4, 6, 0]);
        let mut full = s.clone();
        full.heal();
        assert!(full.health.is_full());
    }

    #[test]
    fn healing_can_overshoot_full_by_one_heal() {
        let (s, _) = shaman_at((10, 10));
        let mut u = Unit {
            health: Health::new(SHAMAN_MAX_HEALTH - 1, SHAMAN_MAX_HEALTH),
            ..s
        };
        u.heal();
        assert_eq!(
            u.health.current(),
            SHAMAN_MAX_HEALTH + 31,
            "one heal's worth over max, like the original"
        );
        u.heal();
        assert_eq!(
            u.health.current(),
            SHAMAN_MAX_HEALTH + 31,
            "already full-and-over: heals no further"
        );
    }

    #[test]
    fn struck_by_lightning_it_dies_17_turns_later_in_the_air_or_at_sea() {
        let mut t = land();
        for (x, z) in (0..30).flat_map(|z| (0..30).map(move |x| (x, z))) {
            t.set(x, z, 0);
        }
        for airborne in [true, false] {
            let (mut u, site) = shaman_at((10, 10));
            assert!(u.strike(Owner::Tribe(TribeId::Red)));
            assert!(!u.strike(Owner::Tribe(TribeId::Red)), "once");
            assert!(!u.take_hit(100, DamageKind::Blast, None), "killed already");
            if airborne {
                u.fling(Velocity::new(0, 512, 0), 0);
            }
            for k in 1..STRUCK_TICKS.get() {
                assert_eq!(u.tick(Tick::from_wire(k), &t, Some(&site)), None);
                assert!(u.is_alive() && !u.heals(), "turn {k}: {:?}", u.action);
            }
            let end = u.tick(Tick::from_wire(17), &t, Some(&site));
            assert_eq!(end, Some(UnitEvent::Died), "airborne {airborne}");
            assert!(!u.is_alive());
            assert_eq!(
                (u.last_attacker(), u.death_cause()),
                (
                    Some(Owner::Tribe(TribeId::Red)),
                    Some(DamageKind::Lightning)
                )
            );
        }
    }

    #[test]
    fn stood_still_after_a_few_turns_without_moving() {
        let mut u = Unit::new(Id::from_raw(1), TribeId::Blue, UnitKind::Brave, (100, 100));
        for _ in 0..STILL_TICKS - 1 {
            u.note_move((100, 100));
        }
        assert!(!u.stood_still(), "a blocked step or two is not standing");
        u.note_move((100, 100));
        assert!(u.stood_still());
        u.note_move((90, 100));
        assert!(!u.stood_still(), "moved");
    }

    #[test]
    fn healing_back_to_full_forgets_the_last_attacker() {
        let (s, _) = shaman_at((10, 10));
        let mut u = Unit {
            health: Health::new(SHAMAN_MAX_HEALTH - 1, SHAMAN_MAX_HEALTH),
            ..s
        };
        u.take_hit(0, DamageKind::Melee, Some(Owner::Tribe(TribeId::Red)));
        assert_eq!(u.last_attacker(), Some(Owner::Tribe(TribeId::Red)));
        u.heal();
        assert!(u.health.is_full(), "one heal step was enough to top it up");
        assert_eq!(
            u.last_attacker(),
            Some(Owner::Tribe(TribeId::Red)),
            "still remembered: it only just became full"
        );
        u.heal();
        assert_eq!(
            u.last_attacker(),
            None,
            "already full: the next heal step forgets the attacker"
        );
    }

    #[test]
    fn no_healing_in_the_air_drowning_or_dead_but_stranded_yes() {
        let (s, _) = shaman_at((10, 10));
        let hurt = Unit {
            health: Health::new(100, SHAMAN_MAX_HEALTH),
            ..s
        };
        let flung = Unit {
            motion: Motion::flying(Velocity::ZERO, 50),
            action: Action::Tumbling,
            ..hurt.clone()
        };
        let drowning = Unit {
            action: Action::Drowning { sunk: 0 },
            ..hurt.clone()
        };
        let stranded = Unit {
            action: Action::Stranded { to: (0, 0) },
            ..hurt.clone()
        };
        let dying = Unit {
            action: Action::Dying {
                left: Countdown::new(DYING_TICKS),
                fell: false,
            },
            ..hurt.clone()
        };
        let burning = Unit {
            action: Action::OnFire {
                away: (0, 0),
                left: Countdown::new(BURN_TICKS),
            },
            ..hurt.clone()
        };
        assert!(
            hurt.heals() && stranded.heals(),
            "the life step runs while stranded [exe]"
        );
        assert!([flung, drowning, dying, burning].iter().all(|u| !u.heals()));
    }

    #[test]
    fn catching_fire_loses_max_over_32_health_a_turn_ignoring_orders_until_dead() {
        let t = land();
        let (mut u, site) = shaman_at((10, 10));
        u.catch_fire((PANIC_REACH as i16, 0));
        assert_eq!(
            u.action,
            Action::OnFire {
                away: (PANIC_REACH as i16, 0),
                left: Countdown::new(BURN_TICKS)
            }
        );
        u.order(Order::MoveTo { x: 0, z: 0 });
        run(&mut u, &t, &site, 1);
        assert_eq!(
            u.health.current(),
            SHAMAN_MAX_HEALTH - SHAMAN_MAX_HEALTH / BURN_DIVISOR,
            "no orders while burning"
        );
        let events = run(&mut u, &t, &site, BURN_TICKS.get() as usize);
        assert_eq!(
            (events, u.health.current(), u.is_alive()),
            (vec![UnitEvent::Died], 0, false),
            "dead well before the 70 turns run out"
        );
    }

    #[test]
    fn burning_halves_its_harm_under_bloodlust_and_smokes_without_embers() {
        let t = land();
        let (mut u, site) = shaman_at((10, 10));
        u.statuses.bloodlust = crate::status::Timed::steps(crate::status::BLOODLUST_STEPS);
        u.catch_fire((PANIC_REACH as i16, 0));
        run(&mut u, &t, &site, 1);
        assert_eq!(
            u.health.current(),
            SHAMAN_MAX_HEALTH - SHAMAN_MAX_HEALTH / BURN_DIVISOR / 2
        );
        assert_eq!(u.trail, BURNING_TRAIL);
        const { assert!(BURNING_TRAIL <= TRAIL_EMBERS) };
    }

    #[test]
    fn burns_out_on_its_own_once_the_countdown_ends_if_kept_alive() {
        // 70 turns losing max/32 a turn is always fatal first (confirmed: "dies in about 32 turns") — so this
        // isolates the countdown's own end from the damage by topping health back up externally each turn.
        let t = land();
        let (mut u, site) = shaman_at((10, 10));
        u.catch_fire((PANIC_REACH as i16, 0));
        for k in 1..=BURN_TICKS.get() {
            u.health = Health::full(SHAMAN_MAX_HEALTH);
            u.tick(Tick::from_wire(k), &t, Some(&site));
        }
        assert_eq!(u.action, Action::Idle, "the countdown ran out on its own");
    }

    #[test]
    fn re_ignites_an_already_burning_unit_instead_of_being_ignored() {
        let (mut u, _) = shaman_at((10, 10));
        u.catch_fire((PANIC_REACH as i16, 0));
        let Action::OnFire { mut left, .. } = u.action else {
            unreachable!()
        };
        left.tick();
        u.action = Action::OnFire {
            away: (PANIC_REACH as i16, 0),
            left,
        };
        u.catch_fire((0, PANIC_REACH as i16));
        assert_eq!(
            u.action,
            Action::OnFire {
                away: (0, PANIC_REACH as i16),
                left: Countdown::new(BURN_TICKS)
            },
            "re-armed, not left alone"
        );
    }

    #[test]
    fn hurt_to_death_in_the_air_it_dies_on_landing() {
        let t = land();
        let (mut u, site) = shaman_at((10, 10));
        let ground = t.height_at(u.x as u32, u.z as u32, WORLD_UNITS_PER_CELL);
        u.fling(Velocity::new(0, 40, 0), ground);
        assert!(u.take_damage(SHAMAN_MAX_HEALTH), "a deadly blow");
        assert_eq!(u.action, Action::Tumbling, "still flying");
        let fall = run_until(&mut u, &t, &site, |u| !u.is_alive());
        assert!(
            fall > 1 && !u.motion.airborne(),
            "dead once landed, after {fall} ticks"
        );
    }

    #[test]
    fn death_held_off_while_still_tumbling_on_the_ground() {
        // Landing can leave a unit grounded (not airborne) but still in `Action::Tumbling`, settling to a halt -
        // a fatal hit arriving in that window must not cut the pose short, same as one taken mid-flight.
        let (mut u, _) = shaman_at((10, 10));
        u.motion = Motion::STILL;
        u.action = Action::Tumbling;
        assert!(u.take_damage(SHAMAN_MAX_HEALTH), "a fatal hit");
        assert_eq!(
            (u.action, u.health.is_zero()),
            (Action::Tumbling, true),
            "still tumbling, dying held off"
        );
    }

    #[test]
    fn a_held_off_death_catches_up_once_tumbling_actually_settles_not_lost_to_idle() {
        let t = land();
        let (mut u, site) = shaman_at((10, 10));
        u.motion = Motion::STILL;
        u.action = Action::Tumbling;
        assert!(
            u.take_damage(SHAMAN_MAX_HEALTH),
            "a fatal hit, held off while tumbling"
        );
        let events = run(&mut u, &t, &site, 1);
        assert_eq!(
            events,
            [UnitEvent::Died],
            "caught up now that it has actually settled, not silently dropped"
        );
        assert!(
            matches!(u.action, Action::Dying { fell: true, .. }),
            "not left idle at zero health"
        );
    }

    #[test]
    fn take_hit_remembers_the_attacker_and_only_the_cause_that_kills() {
        let (mut u, _) = shaman_at((10, 10));
        assert_eq!((u.last_attacker(), u.death_cause()), (None, None));
        assert!(
            !u.take_hit(10, DamageKind::Melee, Some(Owner::Tribe(TribeId::Red))),
            "hurt, not killed"
        );
        assert_eq!(
            (u.last_attacker(), u.death_cause()),
            (Some(Owner::Tribe(TribeId::Red)), None),
            "no cause recorded: it survived"
        );
        assert!(
            u.take_hit(
                u16::MAX,
                DamageKind::Lightning,
                Some(Owner::Tribe(TribeId::Blue))
            ),
            "the kill"
        );
        assert_eq!(
            (u.last_attacker(), u.death_cause()),
            (
                Some(Owner::Tribe(TribeId::Blue)),
                Some(DamageKind::Lightning)
            )
        );
    }

    #[test]
    fn octants_and_sqrt() {
        assert_eq!(
            [octant(0, 5), octant(5, 5), octant(5, 0), octant(5, -5)],
            [0, 1, 2, 3]
        );
        assert_eq!(
            [octant(0, -5), octant(-5, -5), octant(-5, 0), octant(-5, 5)],
            [4, 5, 6, 7]
        );
        assert_eq!(octant(10, 3), 2);
        assert_eq!(
            (isqrt(0), isqrt(15), isqrt(16), isqrt(u32::MAX)),
            (0, 3, 4, 65535)
        );
        assert_eq!(torus_delta(65000, 100), 636);
    }
}
