//! Computer tribes' autonomous behaviour (rev/ai.md "Native AI: how a computer-controlled
//! tribe actually decides what to do"; docs/todo/ai.md "Computer players (AI)"): the same per-tribe state a
//! script's `DO` commands tune (`ai_script.rs`) also feeds this engine, so a script and the tribe's own
//! standing behaviour are two inputs to one system, not two parallel "AI" implementations.
//!
//! Deliberately scoped down from the original's full 12-category priority list and 24 native task
//! types to the handful that matter most for a working single-player opponent: construct essential
//! buildings, train people, and post a defender — in that order, one action per sweep, exactly the
//! original's own "position 0 is always construct buildings" shape. Left out for a future session (not
//! modelled at all here): shaman positioning, garrison/vehicle tasks, and the original's own
//! muster-then-march sequence for an attack (ours launches attackers directly at their target instead
//! of gathering them at the drum tower first).
//!
//! Decoupling (docs/todo/ai.md "ideally the AI engine is well decoupled and can be switched with another one
//! easily"): every decision below reaches the simulation only through `GameMap`'s own public
//! builder/order helpers (`place_building`, `build_orders`, `send_into`, `set_patrol`, `apply`...),
//! exactly as a human player's input would — never by reaching into unit/building fields directly. A
//! different engine only has to produce the same kind of calls, so swapping this module out touches
//! nothing else in the simulation: one field on `GameMap` (`ai`), one call site in `GameMap::tick`
//! (`tend_native_ai`), and the handful of `pub(crate)` entry points `ai_script.rs` calls into.

use crate::build_book::BuildAvailability;
use crate::building::{Building, BuildingKind, Stage};
use crate::command::Command;
use crate::headcount::State as HeadcountState;
use crate::map::{GameMap, torus_dist2};
use crate::send_in::Destination;
use crate::spell::Spell;
use crate::spell_book::SpellKind;
use crate::time::{Every, Tick};
use crate::tribes::TribeId;
use crate::unit::{Order, Target, UnitId, UnitKind};
use pop3_ai_script::field::InternalVar;

/// The 48 `INT_ATTR_*` slots a script can tune (`InternalVar::ATTR_RANGE`).
const ATTR_COUNT: usize = 48;

/// How many `SET_SPELL_ENTRY` slots a tribe keeps (ai-scripts.md: "slot `entry` (from 0)"; no maximum
/// is given, this is our own guessed cap, generous next to the handful any one script actually sets).
const MAX_SPELL_ENTRIES: usize = 8;

/// The base watch's radius (cells) round the home point before the tribe's first AI building (rev/ai.md "Shaman
/// targeting, guards and the base marker").
const FIRST_BASE_RADIUS: i32 = 7;
/// `INT_ATTR_DEFENSE_RAD_INCR`'s slot (1014).
const DEFENSE_RAD_INCR: usize = 14;
/// `INT_ATTR_SHAMEN_BLAST`'s slot (1032): the period (4 x value turns) of the shaman's targeted casts, 0 none.
const SHAMEN_BLAST: usize = 32;
/// Mana the tribe keeps above a Blast's cost before its shaman blasts a firewarrior or an intruder (rev/ai.md
/// "Shaman targeting, guards and the base marker").
const BLAST_MANA_MARGIN: u32 = 50_000;
/// The task slots of a computer tribe [exe] (`ai_free_entries`).
const TASK_SLOTS: usize = 10;

/// `[DONT_]TARGET_*`'s switches (`NativeAi::targets`).
pub(crate) mod target {
    pub const FIREWARRIORS: u8 = 1;
    pub const SHAMAN: u8 = 2;
    pub const DRUM_TOWERS: u8 = 4;
}

/// `DEFEND_SHAMEN`'s types in the order their shares are filled, each with its `INT_ATTR_AWAY_*` slot (1011, 1012,
/// 1013, 1016, 1017) [guess: the fill order, the original's per-type claim order not traced].
const AWAY_SHARES: [(UnitKind, usize); 5] = [
    (UnitKind::Brave, 11),
    (UnitKind::Warrior, 12),
    (UnitKind::Preacher, 13),
    (UnitKind::Spy, 16),
    (UnitKind::Firewarrior, 17),
];

/// `SET_SPELL_ENTRY entry spell mana frequency min_people base` (ai-scripts.md "Attacks and spells"):
/// the shaman's own automatic combat spells. `mana` is read and discarded (ai_script.rs): the spell's
/// own book cost/charges already gate whether she can cast (`SpellSlot::can_cast`), and the wiki only
/// says this is "normally `INT_M_SPELL_x_COST`", not a separate threshold to store. `frequency` is
/// unknown (wiki: "?"); we read it as our own guess, a minimum tick gap between automatic casts from
/// this slot.
#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
pub(crate) struct SpellEntry {
    pub spell: SpellKind,
    pub frequency: i32,
    pub min_people: i32,
    /// `true`: only cast while the shaman is near the tribe's own base; `false`: only away from it.
    pub base: bool,
}

/// Which `STATE_*` flag (editor token `1028 + i`, ai-scripts.md "States") is which, `i` indexing
/// `NativeAi::states`. Not every bit is read by this session's engine (most aren't implemented yet,
/// see the module doc); they are still all named here since the script side (`ai_script.rs`) stores
/// every one of them regardless of whether this engine acts on it yet.
pub(crate) mod state {
    pub const CONSTRUCT_BUILDING: u32 = 0;
    pub const FETCH_WOOD: u32 = 1;
    pub const SHAMAN_GET_WILDS: u32 = 2;
    pub const HOUSE_A_PERSON: u32 = 3;
    pub const SEND_GHOSTS: u32 = 4;
    pub const BRING_NEW_PEOPLE_BACK: u32 = 5;
    pub const TRAIN_PEOPLE: u32 = 6;
    pub const POPULATE_DRUM_TOWER: u32 = 7;
    pub const DEFEND: u32 = 8;
    pub const DEFEND_BASE: u32 = 9;
    pub const SPELL_DEFENCE: u32 = 10;
    pub const PREACH: u32 = 11;
    pub const BUILD_WALLS: u32 = 12;
    pub const SABOTAGE: u32 = 13;
    pub const SPELL_OFFENSIVE: u32 = 14;
    pub const FIREWARRIOR_DEFEND: u32 = 15;
    pub const BUILD_VEHICLE: u32 = 16;
    pub const FETCH_LOST_PEOPLE: u32 = 17;
    pub const FETCH_LOST_VEHICLE: u32 = 18;
    pub const FETCH_FAR_VEHICLE: u32 = 19;
    pub const AUTO_ATTACK: u32 = 20;
    pub const FLATTEN_BASE: u32 = 22;
    pub const BUILD_OUTER_DEFENCES: u32 = 23;

    /// The bit `STATE_<name>` (an `ai_script.rs` `DO` command's editor spelling) switches, if it's one
    /// of the ones named above.
    pub fn bit_for(name: &str) -> Option<u32> {
        Some(match name {
            "STATE_CONSTRUCT_BUILDING" => CONSTRUCT_BUILDING,
            "STATE_FETCH_WOOD" => FETCH_WOOD,
            "STATE_SHAMAN_GET_WILDS" => SHAMAN_GET_WILDS,
            "STATE_HOUSE_A_PERSON" => HOUSE_A_PERSON,
            "STATE_SEND_GHOSTS" => SEND_GHOSTS,
            "STATE_STATE_BRING_NEW_PEOPLE_BACK" => BRING_NEW_PEOPLE_BACK,
            "STATE_TRAIN_PEOPLE" => TRAIN_PEOPLE,
            "STATE_POPULATE_DRUM_TOWER" => POPULATE_DRUM_TOWER,
            "STATE_DEFEND" => DEFEND,
            "STATE_DEFEND_BASE" => DEFEND_BASE,
            "STATE_SPELL_DEFENCE" => SPELL_DEFENCE,
            "STATE_PREACH" => PREACH,
            "STATE_BUILD_WALLS" => BUILD_WALLS,
            "STATE_SABOTAGE" => SABOTAGE,
            "STATE_SPELL_OFFENSIVE" => SPELL_OFFENSIVE,
            "STATE_FIREWARRIOR_DEFEND" => FIREWARRIOR_DEFEND,
            "STATE_BUILD_VEHICLE" => BUILD_VEHICLE,
            "STATE_FETCH_LOST_PEOPLE" => FETCH_LOST_PEOPLE,
            "STATE_FETCH_LOST_VEHICLE" => FETCH_LOST_VEHICLE,
            "STATE_FETCH_FAR_VEHICLE" => FETCH_FAR_VEHICLE,
            "STATE_AUTO_ATTACK" => AUTO_ATTACK,
            "STATE_FLATTEN_BASE" => FLATTEN_BASE,
            "STATE_BUILD_OUTER_DEFENCES" => BUILD_OUTER_DEFENCES,
            _ => return None,
        })
    }
}

/// One computer tribe's standing state: the script-tunable bits (ai-scripts.md "States", "attributes")
/// plus what this engine itself needs to remember between sweeps. Persistent the same way a script's
/// own settings are ("States, attributes, marker entries and spell entries are persistent AI
/// settings").
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub(crate) struct NativeAi {
    pub owner: TribeId,
    #[serde(with = "serde_big_array::BigArray")]
    pub(crate) attrs: [i32; ATTR_COUNT],
    states: u32,
    /// `SET_DRUM_TOWER_POS`/`BUILD_DRUM_TOWER`: where this tribe's base is, read-only state from the
    /// script's own setup, not something `GameMap::ai_base` ever needs to search for once it's there.
    pub(crate) drum_tower_pos: Option<(u16, u16)>,
    /// `DELAY_MAIN_DRUM_TOWER`/`BUILD_MAIN_DRUM_TOWER`: while set, `ai_next_building` never picks the
    /// drum tower on its own (ai-scripts.md: "The tower is built automatically unless
    /// `DELAY_MAIN_DRUM_TOWER` was called").
    delay_main_drum_tower: bool,
    /// `SET_SPELL_ENTRY`'s own slots, and when each last fired (`tend_ai_spellcasting`'s own cooldown).
    spell_entries: [Option<SpellEntry>; MAX_SPELL_ENTRIES],
    spell_entry_last_cast: [Option<Tick>; MAX_SPELL_ENTRIES],
    /// `DO ATTACK`'s own in-flight sorties (`ai_attack`/`tend_ai_sorties`), each tracking its target's
    /// own `damage` threshold (ai-scripts.md: "how much damage to deal before withdrawing").
    sorties: Vec<Sortie>,
    /// `DO ATTACK` forces still gathering (`ai_muster`).
    pub(crate) musters: Vec<crate::ai_muster::Muster>,
    /// `SET_TIMER_GOING`/`REMOVE_TIMER`/`HAS_TIMER_REACHED_ZERO` (ai-scripts.md "Level events"): when it
    /// reaches zero, not the client-side countdown display itself (not wired up here, docs/todo/ai.md).
    timer_end: Option<Tick>,
    /// `GIVE_UP_AND_SULK`'s confirmed force-success switch (ai-scripts.md "Other ON/OFF switches",
    /// rev/preach.md "Preacher conversion"): while on, this tribe's preacher conversions bypass
    /// the `MAX_POPULATION` cap (`sermon::tend_sermons`) instead of the roll succeeding but doing
    /// nothing. The wiki's "everyone retreats to guard the shaman" claim is still unconfirmed and not
    /// modelled - only the traced force-success half.
    give_up_and_sulk: bool,
    /// `SET_DEFENCE_RADIUS`: its settlement area's radius in cells (`settlement_radius`).
    defence_radius: i32,
    /// `SPELL_ATTACK`'s errand under way, at most one (`ai_spell_attack`).
    spell_attack: Option<SpellAttack>,
    /// Where it placed its first building, the home point once set (`ai_home`).
    first_site: Option<(u16, u16)>,
    /// `SET_BASE_MARKER`: the marker the base watch centres on (`ai_base_watch`), `RESET_BASE_MARKER` clears it.
    base_marker: Option<i32>,
    /// `SET_BASE_RADIUS`: the base watch's radius in cells while a base marker is set.
    base_radius: i32,
    /// `[DONT_]TARGET_*`: which targeted casts its shaman makes (`target` bits).
    targets: u8,
    /// `TARGET_PLAYER_DT_AND_S`: the tribe `TARGET_BLUE_SHAMAN`/`_DRUM_TOWERS` aim at, blue until set.
    target_tribe: TribeId,
    /// A firewarrior's shot hit its shaman since her last try at blasting back.
    shaman_shot: bool,
    pub(crate) guards: crate::ai_guard::Guards,
    /// `STATE_SPELL_DEFENCE x z`: where its shaman is stationed (`ai_station`).
    pub(crate) station: Option<crate::ai_station::Station>,
    /// `SET_BUCKET_USAGE`/`SET_BUCKET_COUNT_FOR_SPELL`: its recent casts per spell.
    pub(crate) buckets: crate::ai_bucket::Buckets,
    /// `NAV_CHECK ... remember`: the target the next `ATTACK` takes instead of choosing.
    pub(crate) nav_target: Option<Target>,
    /// `ATTACK_BY_BOAT`/`_BALLOON` forces under way (`ai_vehicles`).
    pub(crate) voyages: Vec<crate::ai_vehicles::Voyage>,
    /// `VEHICLE_PATROL` routes and their vehicles (`ai_vehicles`).
    pub(crate) vehicle_patrols: Vec<crate::ai_vehicles::VehiclePatrol>,
    /// `CONVERT_AT_MARKER`: the next get-wildmen task's target, taken once (`ai_marker`).
    #[serde(default)]
    pub(crate) convert_target: Option<(u16, u16)>,
    /// The get-wildmen task under way (`ai_marker::WildHunt`).
    #[serde(default)]
    pub(crate) wild_hunt: Option<crate::ai_marker::WildHunt>,
    /// The goal sweep's rotating goals and their call counts (`ai_sweep`).
    #[serde(default)]
    pub(crate) goals: crate::ai_sweep::Goals,
    /// `STATE_FETCH_WOOD`'s switch, rings and parties (`ai_wood`).
    #[serde(default)]
    pub(crate) wood: crate::ai_wood::Wood,
    /// `STATE_FETCH_LOST_VEHICLE`/`_FAR_VEHICLE` under way (`ai_fetch`).
    #[serde(default)]
    pub(crate) fetch: crate::ai_fetch::Fetching,
    /// Its search for a building site under way (`ai_site`).
    #[serde(default)]
    pub(crate) site_search: Option<crate::ai_site::SiteSearch>,
    /// `SET_BUILDING_DIRECTION`: the side of home its sites keep to (`ai_site::direction_allows`), 0 any.
    #[serde(default)]
    pub(crate) building_direction: i32,
    /// `SET_ATTACK_VARIABLE`: the script variable an `ATTACK` started now reports into, copied from its script.
    #[serde(default)]
    pub(crate) attack_var: u8,
    /// `PRAY_AT_HEAD` errands under way (`ai_pray`).
    #[serde(default)]
    pub(crate) prayers: Vec<crate::ai_pray::PrayErrand>,
}

/// A `SPELL_ATTACK` errand (rev/ai.md "SPELL_ATTACK and GET_SPELLS_CAST: scripted casts at a marker (level 10's
/// erosion)"): the shaman walks to `at`, casts `spell` there, then walks home. Done once the tribe's casts of
/// `spell` pass `casts`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
struct SpellAttack {
    spell: SpellKind,
    at: (u16, u16),
    casts: u8,
    /// Turns she still waits before setting off (`SET_OFF_WAIT`).
    #[serde(default)]
    wait: u8,
}

/// A shaman out of range of her `SPELL_ATTACK` marker sets off after waits of 3 then 5 turns [exe].
const SET_OFF_WAIT: u8 = 3 + 5;

/// The settlement area's radius (cells) around each of a tribe's buildings for a `SET_DEFENCE_RADIUS` value: 5, 7, 9
/// give 4, 6, 8, anything else `SETTLEMENT_RADIUS` (rev/orders.md "What un-disguises a spy" [exe]).
pub fn settlement_radius(script_value: i32) -> i32 {
    match script_value {
        5 | 7 | 9 => script_value - 1,
        _ => SETTLEMENT_RADIUS,
    }
}

/// The settlement area's radius (cells) of a human tribe, and a computer one's by default [exe].
pub const SETTLEMENT_RADIUS: i32 = 10;

impl NativeAi {
    pub fn new(owner: TribeId) -> Self {
        NativeAi {
            owner,
            attrs: default_attrs(),
            states: 0,
            drum_tower_pos: None,
            delay_main_drum_tower: false,
            spell_entries: [None; MAX_SPELL_ENTRIES],
            spell_entry_last_cast: [None; MAX_SPELL_ENTRIES],
            sorties: Vec::new(),
            musters: Vec::new(),
            timer_end: None,
            give_up_and_sulk: false,
            defence_radius: SETTLEMENT_RADIUS,
            spell_attack: None,
            first_site: None,
            base_marker: None,
            base_radius: 0,
            targets: 0,
            target_tribe: TribeId::Blue,
            shaman_shot: false,
            guards: crate::ai_guard::Guards::default(),
            station: None,
            buckets: crate::ai_bucket::Buckets::default(),
            nav_target: None,
            voyages: Vec::new(),
            vehicle_patrols: Vec::new(),
            convert_target: None,
            wild_hunt: None,
            goals: Default::default(),
            wood: Default::default(),
            fetch: Default::default(),
            site_search: None,
            building_direction: 0,
            attack_var: 0,
            prayers: Vec::new(),
        }
    }

    pub(crate) fn attr(&self, var: InternalVar) -> i32 {
        attr_index(var).map_or(0, |i| self.attrs[i])
    }

    pub(crate) fn set_attr(&mut self, var: InternalVar, value: i32) {
        if let Some(i) = attr_index(var) {
            self.attrs[i] = value;
        }
    }

    pub(crate) fn state(&self, bit: u32) -> bool {
        self.states & (1 << bit) != 0
    }

    pub(crate) fn set_state(&mut self, bit: u32, on: bool) {
        if on {
            self.states |= 1 << bit;
        } else {
            self.states &= !(1 << bit);
        }
    }
}

fn attr_index(var: InternalVar) -> Option<usize> {
    InternalVar::ATTR_RANGE
        .contains(&var.0)
        .then(|| (var.0 - InternalVar::ATTR_RANGE.start) as usize)
}

/// The original zeroes the `cpatr` attributes at load, so an attribute a script does not set is 0, except
/// `SPELL_DELAY` 12 and `BOAT_HOUSE_BROKEN` 1 (rev/ai.md "AI script opcodes: buckets, NAV_CHECK, one-shots,
/// head triggers, flyby end"). Indices are `INT_ATTR_*` minus 1000.
fn default_attrs() -> [i32; ATTR_COUNT] {
    let mut attrs = [0; ATTR_COUNT];
    attrs[43] = 12; // SPELL_DELAY
    attrs[45] = 1; // BOAT_HOUSE_BROKEN
    attrs
}

/// A follower the AI may give a new errand to: alive, not working, not aboard, not on a patrol, not fighting or guarding.
pub(crate) fn free_follower(u: &crate::unit::Unit) -> bool {
    u.is_alive()
        && u.is_free()
        && u.post().is_none()
        && u.work.is_none()
        && u.aboard.is_none()
        && u.queued_patrol().is_empty()
        && !matches!(
            u.action,
            crate::unit::Action::Attacking { .. } | crate::unit::Action::Guarding { .. }
        )
}

/// Whichever `DO ATTACK` command the script named as the target (ai-scripts.md "Attacks and spells").
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) enum AttackGoal {
    /// The target tribe's shaman (`ATTACK_PERSON`: "in practice always the enemy shaman").
    Shaman,
    /// The nearest building of `0` (any kind, `INT_NO_SPECIFIC_BUILDING`) or a specific kind, owned by
    /// the target tribe.
    Building(Option<BuildingKind>),
    /// `ATTACK_MARKER`: whichever of the target tribe's own units is nearest the marker's cell -
    /// "the force fights whatever is there" (ai-scripts.md "Attacks and spells"). The marker index
    /// itself (`GameMap::marker_cell`'s own `i32` argument, read back from the header's `Markers[256]`).
    Marker(usize),
}

/// What an `ATTACK` call came to, written to `SET_ATTACK_VARIABLE`'s variable (rev/ai.md "AI script opcodes: buckets,
/// NAV_CHECK, one-shots, head triggers, flyby end"): 0 queued, 1 at the attack cap, 2 no free task slot (ours has no
/// slots), 3 no target. Ours counts `STATE_AUTO_ATTACK` off and `MAX_ATTACKS` 0 as the cap [guess].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum AttackResult {
    Queued = 0,
    AtCap = 1,
    NoTarget = 3,
}

/// What a running `ATTACK` writes over its variable later (rev/ai.md "ATTACK, PUT_PERSON_IN_DT and the vehicle tasks"
/// [exe]): too few vehicles, nobody to send by vehicle, ended, nobody left to attack, a retreat home.
pub(crate) mod attack_code {
    pub const TOO_FEW_VEHICLES: i32 = 6;
    pub const NOBODY_BY_VEHICLE: i32 = 4;
    pub const ENDED: i32 = 5;
    pub const NOBODY_LEFT: i32 = 51;
    pub const RETREAT: i32 = 52;
}

/// A `DO ATTACK` sortie in progress, enough to let `tend_ai_sorties` call it off once its own `damage`
/// threshold is met: hit points dealt to a person, wear dealt to a building (`GameMap::wear`) [guess: the
/// original's unit for a building is not traced].
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
struct Sortie {
    target: Target,
    fighters: Vec<UnitId>,
    /// `ATTACK`'s `damage`: the kill score it goes home at (rev/vehicles.md "The attack's damage budget" [exe]).
    threshold: i32,
    /// Its kill score: the kill value (`kill_value`) of each person its fighters killed in a fight or with a bolt
    /// (`GameMap::ai_credit_kill`); spells and buildings add nothing.
    dealt: i32,
    /// The script variable it reports into (`SET_ATTACK_VARIABLE`).
    #[serde(default)]
    report: u8,
    /// An attack by vehicle's pilots (`bring_back`): out of the fight, home only on a retreat.
    #[serde(default)]
    pilots: Vec<UnitId>,
    /// Turns it has run, for its spies' disguise (`ai_spy.rs`).
    #[serde(default)]
    run: u32,
    /// The buildings its spies set on fire, first to last.
    #[serde(default)]
    to_burn: Vec<crate::building::BuildingId>,
}

/// What killing a person of `kind` adds to an attack's kill score (person table +0x1E, rev/vehicles.md "The attack's
/// damage budget" [exe]).
pub fn kill_value(kind: UnitKind) -> i32 {
    match kind {
        UnitKind::Brave => 1,
        UnitKind::Warrior | UnitKind::Preacher | UnitKind::Spy => 2,
        UnitKind::Firewarrior => 3,
        UnitKind::Shaman => 5,
        UnitKind::Wildman | UnitKind::AngelOfDeath => 0,
    }
}

/// `INT_ATTR_EMPTY_AT_WAYPOINT` and `INT_ATTR_DONT_USE_BOATS`, read once per `ATTACK` (`ai_take_attack_attrs`).
pub(crate) const EMPTY_AT_WAYPOINT: InternalVar = InternalVar(1026);
pub(crate) const DONT_USE_BOATS: InternalVar = InternalVar(1022);

/// What one `ATTACK` read of the tribe's one-shot attributes.
struct AttackOnce {
    empty_at_waypoint: bool,
    /// `DONT_GROUP_AT_DT` was not set: the force gathers first.
    group: bool,
}

/// `INT_ATTR_RANDOM_BUILD_SIDE`: the site spiral's rotation drawn at random (`ai_site`).
pub(crate) const RANDOM_BUILD_SIDE: InternalVar = InternalVar(1030);

/// Each training and vehicle building with the attribute saying how many of it to have (`INT_ATTR_PREF_<kind>_TRAINS`,
/// `_HUTS`), in the order they are looked at (rev/ai.md "What the computer builds next, and when it wants a hut").
const PREF_BUILDINGS: [(BuildingKind, InternalVar); 6] = [
    (BuildingKind::WarriorTraining, InternalVar(1003)),
    (BuildingKind::SpyTraining, InternalVar(1001)),
    (BuildingKind::Temple, InternalVar(1002)),
    (BuildingKind::FirewarriorTraining, InternalVar(1004)),
    (BuildingKind::BoatHut, InternalVar(1035)),
    (BuildingKind::AirshipHut, InternalVar(1036)),
];
/// `INT_ATTR_MAX_BUILDINGS_ON_GO`: sites going on at once.
const MAX_BUILDINGS_ON_GO: InternalVar = InternalVar(1009);
/// `INT_ATTR_HOUSE_PERCENTAGE`: the housing places under which another small hut is built, no percentage.
const HOUSE_PLACES: InternalVar = InternalVar(1010);

/// How often a tribe's priority sweep runs: "about once every 64 turns per tribe, a little over 5
/// seconds" (rev/ai.md "Native AI"), phased by owner so tribes sharing a cadence don't all
/// act on the same tick.
const SWEEP_EVERY: Every = Every::new(64);

/// Builders a computer's site takes at once, and the checks in a row with fewer before it takes as many more (rev/ai.md
/// "Worker selection and building sites" [exe]).
pub const AI_BUILDERS: usize = 2;
pub const AI_TOP_UP: u8 = 16;

impl GameMap {
    pub(crate) fn ai_index(&self, owner: TribeId) -> Option<usize> {
        self.ai.iter().position(|a| a.owner == owner)
    }

    pub(crate) fn ai_state(&self, owner: TribeId, bit: u32) -> bool {
        self.ai_index(owner).is_some_and(|i| self.ai[i].state(bit))
    }

    pub(crate) fn ai_set_state(&mut self, owner: TribeId, bit: u32, on: bool) {
        if let Some(i) = self.ai_index(owner) {
            self.ai[i].set_state(bit, on);
        }
    }

    /// `GIVE_UP_AND_SULK`'s force-success flag, read by `sermon::tend_sermons`.
    pub(crate) fn ai_give_up_and_sulk(&self, owner: TribeId) -> bool {
        self.ai_index(owner)
            .is_some_and(|i| self.ai[i].give_up_and_sulk)
    }

    pub(crate) fn ai_set_give_up_and_sulk(&mut self, owner: TribeId, on: bool) {
        if let Some(i) = self.ai_index(owner) {
            self.ai[i].give_up_and_sulk = on;
        }
        if on {
            self.ai_give_up_sweep(owner);
        }
    }

    /// `GIVE_UP_AND_SULK`'s other effect (ai-scripts.md "Other ON/OFF switches"): a one-shot per-tribe cleanup
    /// sweep, all six of its effects.
    fn ai_give_up_sweep(&mut self, tribe: TribeId) {
        self.ai_force_off_vehicles(tribe);
        self.ai_cripple_angels_of_death(tribe);
        self.ai_shorten_hypnotism(tribe);
        self.ai_delete_ghosts(tribe);
        self.ai_abort_conversions(tribe);
        self.units
            .iter_mut()
            .filter(|u| u.owner == tribe)
            .for_each(|u| {
                u.reveal();
            });
    }

    /// `GIVE_UP_AND_SULK`'s conversion abort: everyone listening to one of the tribe's preachers is freed, as a
    /// sermon ending frees its listeners (`sermon::tend_sermons`).
    fn ai_abort_conversions(&mut self, tribe: TribeId) {
        let preachers: Vec<UnitId> = self
            .units
            .iter()
            .filter(|u| u.owner == tribe)
            .map(|u| u.id)
            .collect();
        for u in &mut self.units {
            if matches!(u.action, crate::unit::Action::Listening { preacher, .. } if preachers.contains(&preacher))
            {
                u.action = crate::unit::Action::Idle;
            }
        }
    }

    /// `GIVE_UP_AND_SULK`'s own ghost-unit deletion (docs/plans/ghost.md): tears down every one of the tribe's
    /// own Ghost Army copies, the same `destroy_ghost` any other ghost destruction goes through (no corpse, no
    /// spirit rise).
    fn ai_delete_ghosts(&mut self, tribe: TribeId) {
        let ghosts: Vec<UnitId> = self
            .units
            .iter()
            .filter(|u| u.owner == tribe && u.is_alive() && u.statuses.ghost)
            .map(|u| u.id)
            .collect();
        for id in ghosts {
            self.destroy_ghost(id);
        }
    }

    pub(crate) fn ai_attr(&self, owner: TribeId, var: InternalVar) -> i32 {
        self.ai_index(owner).map_or(0, |i| self.ai[i].attr(var))
    }

    pub(crate) fn ai_set_attr(&mut self, owner: TribeId, var: InternalVar, value: i32) {
        if let Some(i) = self.ai_index(owner) {
            self.ai[i].set_attr(var, value);
        }
    }

    pub(crate) fn ai_set_drum_tower_pos(&mut self, owner: TribeId, at: (u16, u16)) {
        if let Some(i) = self.ai_index(owner) {
            self.ai[i].drum_tower_pos = Some(at);
        }
    }

    /// `STATE_SPELL_DEFENCE x z on`: the switch, and with it on the point her station search starts from.
    pub(crate) fn ai_set_spell_defence(&mut self, owner: TribeId, at: (u16, u16), on: bool) {
        let Some(i) = self.ai_index(owner) else {
            return;
        };
        self.ai[i].set_state(state::SPELL_DEFENCE, on);
        if on {
            let cell = (crate::unit::cell_of(at.0), crate::unit::cell_of(at.1));
            self.ai[i].station = Some(crate::ai_station::Station::new(cell));
        }
    }

    /// `SET_DEFENCE_RADIUS value`.
    pub(crate) fn ai_set_building_direction(&mut self, owner: TribeId, value: i32) {
        if let Some(i) = self.ai_index(owner) {
            self.ai[i].building_direction = value;
        }
    }

    pub(crate) fn ai_set_defence_radius(&mut self, owner: TribeId, value: i32) {
        if let Some(i) = self.ai_index(owner) {
            self.ai[i].defence_radius = settlement_radius(value);
        }
    }

    /// Whether `cell` is in `owner`'s settlement area: within its radius (`SETTLEMENT_RADIUS`, or a computer tribe's
    /// `SET_DEFENCE_RADIUS`) of one of its buildings' cells, across the map's edge. The original stamps it on the
    /// cells every 128 turns, standable ground only; ours reads it live `[ours]`.
    pub(crate) fn in_settlement(&self, owner: TribeId, cell: (i32, i32)) -> bool {
        let r = self
            .ai_index(owner)
            .map_or(SETTLEMENT_RADIUS, |i| self.ai[i].defence_radius);
        let size = self.terrain.size() as i32;
        let d = |a: i32, b: i32| (a - b).rem_euclid(size).min((b - a).rem_euclid(size));
        self.buildings.iter().filter(|b| b.owner == owner).any(|b| {
            let (bx, bz) = b.centre();
            let (dx, dz) = (
                d(cell.0, crate::unit::cell_of(bx)),
                d(cell.1, crate::unit::cell_of(bz)),
            );
            dx * dx + dz * dz <= r * r
        })
    }

    pub(crate) fn ai_set_delay_main_drum_tower(&mut self, owner: TribeId, delay: bool) {
        if let Some(i) = self.ai_index(owner) {
            self.ai[i].delay_main_drum_tower = delay;
        }
    }

    /// `SET_SPELL_ENTRY`: stores slot `entry` (clamped to `MAX_SPELL_ENTRIES`), silently dropped past
    /// that (our own guessed cap, see its doc).
    pub(crate) fn ai_set_spell_entry(
        &mut self,
        owner: TribeId,
        entry: usize,
        spell: SpellKind,
        frequency: i32,
        min_people: i32,
        base: bool,
    ) {
        if let Some(i) = self.ai_index(owner)
            && let Some(slot) = self.ai[i].spell_entries.get_mut(entry)
        {
            *slot = Some(SpellEntry {
                spell,
                frequency,
                min_people,
                base,
            });
        }
    }

    /// `SET_TIMER_GOING seconds`: the plain end tick; the screen shows it one second short (`script_timer_left`).
    pub(crate) fn ai_set_timer(&mut self, owner: TribeId, seconds: i32) {
        if let Some(i) = self.ai_index(owner) {
            self.ai[i].timer_end = Some(self.now + crate::time::Ticks::secs(seconds.max(0) as u32));
        }
    }

    pub(crate) fn ai_remove_timer(&mut self, owner: TribeId) {
        if let Some(i) = self.ai_index(owner) {
            self.ai[i].timer_end = None;
        }
    }

    /// The turns left on a script's countdown (`SET_TIMER_GOING`), 0 once reached; the soonest of any tribe's, None
    /// with none going. What the screen shows (ai-scripts.md "Level events").
    pub fn script_timer_left(&self) -> Option<u32> {
        self.ai
            .iter()
            .filter_map(|ai| ai.timer_end)
            .map(|end| end.since(self.now).max(0) as u32)
            .min()
    }

    /// `HAS_TIMER_REACHED_ZERO`: 1 once `ai_set_timer`'s end tick has passed, 0 with no timer going.
    pub(crate) fn ai_timer_reached_zero(&self, owner: TribeId) -> bool {
        self.ai_index(owner).is_some_and(|i| {
            self.ai[i]
                .timer_end
                .is_some_and(|end| self.now.since(end) >= 0)
        })
    }

    /// `BUILD_DRUM_TOWER x z` (and any other direct scripted placement, same shape): places `kind`
    /// exactly at `at`, if it can stand there, and sets idle braves to building it right away — unlike
    /// `ai_construct_building`'s own randomized site search, the script already chose the spot.
    pub(crate) fn ai_build_at(
        &mut self,
        owner: TribeId,
        kind: BuildingKind,
        at: (u16, u16),
    ) -> bool {
        let Some(id) = self.place_building(owner, kind, at, 0) else {
            return false;
        };
        self.ai_note_site(owner, at);
        let Some(site) = self.building_index(id) else {
            return false;
        };
        self.ai_add_builders(owner, site);
        true
    }

    /// `TRAIN_PEOPLE_NOW n model`: sends up to `n` idle braves into a built training building for
    /// `kind` right away, overriding the sweep's own `INT_ATTR_PREF_*_PEOPLE` pacing for this one call.
    pub(crate) fn ai_train_now(&mut self, owner: TribeId, kind: UnitKind, n: usize) {
        let Some(building_kind) = training_building_for(kind) else {
            return;
        };
        let workers: Vec<UnitId> = self.idle_braves(owner).into_iter().take(n).collect();
        if workers.is_empty() {
            return;
        }
        for c in self.send_into(owner, &workers, Destination::Kind(building_kind)) {
            self.apply(&c);
        }
    }

    /// Where this tribe's base is, for siting new buildings and posting defenders: its scripted drum
    /// tower spot if one was set, else its reincarnation site, else any building it already owns.
    /// `None` only for a computer tribe with nothing placed at all yet (just spawned, no script setup
    /// ran) — `construct_building`/`post_defender` simply do nothing that sweep.
    pub(crate) fn ai_base(&self, owner: TribeId) -> Option<(u16, u16)> {
        let drum_tower = self.ai_index(owner).and_then(|i| self.ai[i].drum_tower_pos);
        drum_tower
            .or_else(|| self.site_of(owner).map(|s| (s.x, s.z)))
            .or_else(|| {
                self.buildings
                    .iter()
                    .find(|b| b.owner == owner)
                    .map(|b| (b.x, b.z))
            })
            .map(|at| self.outdoors(at))
    }

    /// `at`, or when a building stands on it its door: nobody walks to or from inside its walls [ours].
    fn outdoors(&self, at: (u16, u16)) -> (u16, u16) {
        if !self.behind_walls(at) {
            return at;
        }
        let there = self.buildings.iter().find(|b| {
            let cell = |p: u16| crate::unit::cell_of(p);
            b.walled_cells(self.terrain.size() as i32)
                .contains(&(cell(at.0), cell(at.1)))
        });
        there.map_or(at, Building::door)
    }

    /// The home point (rev/ai.md "Shaman targeting, guards and the base marker"): where the tribe placed its first
    /// building, else its start point (its reincarnation site's, enabled or not [guess: the original's start point
    /// is likely the site]), else its shaman. In front of that building's door once it has walls (`outdoors`).
    pub(crate) fn ai_home(&self, owner: TribeId) -> Option<(u16, u16)> {
        self.ai_index(owner)
            .and_then(|i| self.ai[i].first_site)
            .or_else(|| {
                self.sites
                    .iter()
                    .find(|s| s.owner == owner)
                    .map(|s| (s.x, s.z))
            })
            .or_else(|| self.shaman_of(owner).map(|s| (s.x, s.z)))
            .map(|at| self.outdoors(at))
    }

    /// Remembers `at` as the tribe's first building site, if it has none yet.
    fn ai_note_site(&mut self, owner: TribeId, at: (u16, u16)) {
        if let Some(i) = self.ai_index(owner) {
            self.ai[i].first_site.get_or_insert(at);
        }
    }

    pub(crate) fn ai_set_base_marker(&mut self, owner: TribeId, marker: Option<i32>) {
        if let Some(i) = self.ai_index(owner) {
            self.ai[i].base_marker = marker;
        }
    }

    pub(crate) fn ai_set_base_radius(&mut self, owner: TribeId, cells: i32) {
        if let Some(i) = self.ai_index(owner) {
            self.ai[i].base_radius = cells;
        }
    }

    /// The area the tribe watches for intruders, centre and radius in world units (rev/ai.md "Shaman targeting,
    /// guards and the base marker"): the base marker's cell and `SET_BASE_RADIUS` while one is set; else the home
    /// point, `FIRST_BASE_RADIUS` before its first building, then half the farthest of its buildings from the
    /// first site plus `DEFENSE_RAD_INCR`, at least 1 cell [guess: straight-line distance, rounded down].
    pub(crate) fn ai_base_watch(&self, owner: TribeId) -> Option<((u16, u16), i32)> {
        let i = self.ai_index(owner)?;
        let ai = &self.ai[i];
        if let Some(centre) = ai.base_marker.and_then(|m| self.marker_pos(m)) {
            return Some((centre, ai.base_radius.max(0) * 512));
        }
        let home = self.ai_home(owner)?;
        let cells = match ai.first_site {
            None => FIRST_BASE_RADIUS,
            Some(_) => {
                let farthest = self.ai_farthest_building(owner);
                (farthest / 2 + ai.attrs[DEFENSE_RAD_INCR]).max(1)
            }
        };
        Some((home, cells * 512))
    }

    /// How far, in cells, the farthest of `owner`'s buildings is from its first site; 0 with none.
    pub(crate) fn ai_farthest_building(&self, owner: TribeId) -> i32 {
        let Some(first) = self.ai_index(owner).and_then(|i| self.ai[i].first_site) else {
            return 0;
        };
        self.buildings
            .iter()
            .filter(|b| b.owner == owner)
            .map(|b| torus_dist2(first, (b.x, b.z)).isqrt() as i32 / 512)
            .max()
            .unwrap_or(0)
    }

    /// Whether `at` lies within the tribe's base watch (`ai_base_watch`).
    pub(crate) fn in_base_watch(&self, owner: TribeId, at: (u16, u16)) -> bool {
        self.ai_base_watch(owner)
            .is_some_and(|(c, r)| torus_dist2(c, at) <= (r as i64).pow(2))
    }

    /// Every computer tribe's priority sweep, one line in `GameMap::tick` next to `tend_ai_scripts`
    /// (ai-scripts.md's own "a script never bypasses the engine's own continuous economy/AI loop"): the
    /// first category below that can act, does — construction always tried first, matching "position 0
    /// is always construct essential buildings" (rev/ai.md "Native AI").
    pub(crate) fn tend_native_ai(&mut self) {
        let owners: Vec<TribeId> = self.ai.iter().map(|a| a.owner).collect();
        for owner in owners {
            if !SWEEP_EVERY.fires(self.now, owner.as_u8() as u32) {
                continue;
            }
            self.ai_spare_defence(owner);
            if !self.ai_construct_building(owner) && !self.ai_rotating_goals(owner) {
                self.ai_bring_new_people_back(owner);
            }
            if let Some(i) = self.ai_index(owner) {
                self.ai[i].goals.bubble();
            }
        }
    }

    /// The sweep's rotating goals in their current order, each asked counted, up to the first that acts
    /// (rev/ai.md "The goal sweep's order" [exe]); whether one did.
    fn ai_rotating_goals(&mut self, owner: TribeId) -> bool {
        use crate::ai_sweep::Goal;
        let Some(i) = self.ai_index(owner) else {
            return false;
        };
        for goal in self.ai[i].goals.order() {
            self.ai[i].goals.asked(goal);
            let acted = match goal {
                Goal::GetWildmen => self.ai_get_wildmen(owner),
                Goal::Train => self.ai_train_people(owner),
                Goal::BuildVehicle => self.ai_build_vehicle(owner),
                Goal::HouseAPerson => self.ai_house_a_person(owner),
                Goal::FetchLostVehicle => self.ai_fetch_lost_vehicle(owner),
                Goal::FetchFarVehicle => self.ai_fetch_far_vehicle(owner),
                Goal::PopulateDrumTower => self.ai_populate_drum_tower(owner),
                Goal::FetchWood => self.ai_extra_wood(owner),
                Goal::FetchLostPeople | Goal::Sabotage => false,
            };
            if acted {
                return true;
            }
        }
        false
    }

    /// How often a tribe's shaman checks her `SET_SPELL_ENTRY` slots, and how often the base-defence
    /// scan below runs: both far more often than `SWEEP_EVERY`'s build/train/defend-quota sweep, since
    /// both only act in response to an enemy already in range — waiting a full 64 ticks would let an
    /// attack finish before either ever reacts. Not traced, our own guess at "fairly responsive".
    const REACTIVE_EVERY: Every = Every::new(8);

    /// `SET_SPELL_ENTRY` (ai-scripts.md "Attacks and spells"): casts at most one spell per tribe per
    /// sweep, the first configured slot (in order) whose conditions are all met.
    pub(crate) fn tend_ai_spellcasting(&mut self) {
        let owners: Vec<TribeId> = self.ai.iter().map(|a| a.owner).collect();
        for owner in owners {
            if self.ai_shaman_targeting(owner) {
                continue;
            }
            if Self::REACTIVE_EVERY.fires(self.now, owner.as_u8() as u32) {
                self.ai_cast_if_ready(owner);
            }
        }
    }

    fn ai_cast_if_ready(&mut self, owner: TribeId) {
        let Some(i) = self.ai_index(owner) else {
            return;
        };
        if self.ai[i].spell_attack.is_some() {
            // [ours]: the scripted errand keeps her; the original's task order between the two is not traced.
            return;
        }
        let Some(shaman) = self.shaman_of(owner) else {
            return;
        };
        if !shaman.is_alive() || self.shaman_locked(owner) {
            return;
        }
        let shaman_pos = (shaman.x, shaman.z);
        let near_base = self.in_base_watch(owner, shaman_pos);
        for entry in 0..MAX_SPELL_ENTRIES {
            let Some(e) = self.ai[i].spell_entries[entry] else {
                continue;
            };
            if e.base != near_base || !self.ai_bucket_allows(owner, e.spell) {
                continue;
            }
            if self.ai[i].spell_entry_last_cast[entry]
                .is_some_and(|t| self.now.since(t) < e.frequency.max(1))
            {
                continue;
            }
            let Some(range) = self.cast_range(owner, e.spell) else {
                continue;
            };
            let enemies: Vec<(u16, u16)> = self
                .units
                .iter()
                .filter(|u| {
                    u.is_alive()
                        && !self.tribes.friendly(owner, u.owner)
                        && !u.fools(owner)
                        && crate::cast_range::within(shaman_pos, (u.x, u.z), range)
                })
                .map(|u| (u.x, u.z))
                .collect();
            if (enemies.len() as i32) < e.min_people.max(1) {
                continue;
            }
            if !self.has_cast(owner, e.spell) {
                continue;
            }
            // The nearest one in range, guaranteeing the cast point stays within range too (a centroid
            // of several, on a torus, is not guaranteed to).
            let at = *enemies
                .iter()
                .min_by_key(|&&p| torus_dist2(shaman_pos, p))
                .unwrap();
            let Some(spell) = Spell::at_point(e.spell, at) else {
                continue;
            };
            let on = self.person_at(at);
            self.apply(&Command::Cast {
                player: owner,
                spell,
                on,
            });
            if let Some(i) = self.ai_index(owner) {
                self.ai[i].spell_entry_last_cast[entry] = Some(self.now);
            }
            return;
        }
    }

    /// `INT_CP_FREE_ENTRIES`: how many of a computer tribe's 10 task slots are free. [guess] from the name, and ours has
    /// no slots: its raids, gatherings, prayers, vehicle patrols and the shaman's own errands count as one each.
    pub(crate) fn ai_free_entries(&self, owner: TribeId) -> i32 {
        let busy = self.ai_index(owner).map_or(0, |i| {
            let ai = &self.ai[i];
            ai.sorties.len()
                + ai.musters.len()
                + ai.prayers.len()
                + ai.vehicle_patrols.len()
                + usize::from(ai.spell_attack.is_some())
                + usize::from(ai.wild_hunt.is_some())
        });
        TASK_SLOTS.saturating_sub(busy) as i32
    }

    pub(crate) fn ai_set_target(&mut self, owner: TribeId, bit: u8, on: bool) {
        if let Some(i) = self.ai_index(owner) {
            if on {
                self.ai[i].targets |= bit;
            } else {
                self.ai[i].targets &= !bit;
            }
        }
    }

    pub(crate) fn ai_set_target_tribe(&mut self, owner: TribeId, tribe: TribeId) {
        if let Some(i) = self.ai_index(owner) {
            self.ai[i].target_tribe = tribe;
        }
    }

    /// A firewarrior's shot hit `owner`'s shaman (`TARGET_FIREWARRIORS`'s trigger); nothing for a human tribe.
    pub(crate) fn ai_shaman_shot(&mut self, owner: TribeId) {
        if let Some(i) = self.ai_index(owner) {
            self.ai[i].shaman_shot = true;
        }
    }

    /// Whether the tribe has mana to spare for a Blast at a firewarrior or an intruder: more than its cost plus
    /// `BLAST_MANA_MARGIN`.
    fn ai_blast_mana(&self, owner: TribeId) -> bool {
        self.tribe_state.get(owner as usize).is_some_and(|t| {
            t.spells
                .slot(SpellKind::Blast)
                .is_some_and(|s| t.mana.bank.0 > s.stats.cost.saturating_add(BLAST_MANA_MARGIN))
        })
    }

    /// `owner`'s shaman, alive, free to cast and not on an errand: where she stands.
    pub(crate) fn ai_free_shaman(&self, owner: TribeId) -> Option<(u16, u16)> {
        let busy = self
            .ai_index(owner)
            .is_none_or(|i| self.ai[i].spell_attack.is_some());
        self.shaman_of(owner)
            .filter(|s| {
                !busy
                    && s.is_alive()
                    && s.walking_to_cast().is_none()
                    && s.casting().is_none()
                    && !self.shaman_locked(owner)
            })
            .map(|s| (s.x, s.z))
    }

    /// Casts `kind` at `at` unless its bucket is full; whether it did.
    pub(crate) fn ai_cast_at(&mut self, owner: TribeId, kind: SpellKind, at: (u16, u16)) -> bool {
        if !self.ai_bucket_allows(owner, kind) {
            return false;
        }
        let Some(spell) = Spell::at_point(kind, at) else {
            return false;
        };
        let on = self.person_at(at);
        self.apply(&Command::Cast {
            player: owner,
            spell,
            on,
        });
        true
    }

    /// The shaman's targeted casts, every turn before her `SET_SPELL_ENTRY` slots (rev/ai.md "Shaman targeting,
    /// guards and the base marker"), with `n` its `SHAMEN_BLAST` (0: none): in a fight, a Blast on her own cell
    /// every 4n turns; after a firewarrior's shot hit her (`TARGET_FIREWARRIORS`) and with mana to spare, a Blast at
    /// the nearest enemy person in range (not a wildman, not the Angel); every 4n turns, Lightning at the target
    /// tribe's shaman in range (`TARGET_BLUE_SHAMAN`), and half a period later at its first finished drum tower
    /// held by a firewarrior or a preacher (`TARGET_BLUE_DRUM_TOWERS`). At most one a turn; whether one went.
    fn ai_shaman_targeting(&mut self, owner: TribeId) -> bool {
        let Some(i) = self.ai_index(owner) else {
            return false;
        };
        let n = self.ai[i].attrs[SHAMEN_BLAST];
        if n <= 0 {
            return false;
        }
        let Some(at) = self.ai_free_shaman(owner) else {
            return false;
        };
        let (mask, t, tribe) = (4 * n as u32 - 1, self.now.to_wire(), owner as u32);
        let (targets, aim) = (self.ai[i].targets, self.ai[i].target_tribe);
        let in_range = |map: &GameMap, kind, to| {
            map.cast_range(owner, kind)
                .is_some_and(|r| crate::cast_range::within(at, to, r))
        };
        let fighting = self
            .shaman_of(owner)
            .is_some_and(|s| matches!(s.action, crate::unit::Action::Melee { .. }));
        if fighting && t & mask == 0 && self.ai_cast_at(owner, SpellKind::Blast, at) {
            return true;
        }
        if targets & target::FIREWARRIORS != 0
            && self.ai[i].shaman_shot
            && self.ai_blast_mana(owner)
        {
            self.ai[i].shaman_shot = false;
            let enemy = self
                .units
                .iter()
                .filter(|u| {
                    u.is_alive()
                        && u.owner.tribe().is_some()
                        && u.kind != UnitKind::AngelOfDeath
                        && u.in_the_open()
                        && !self.tribes.friendly(owner, u.owner)
                        && !u.fools(owner)
                        && in_range(self, SpellKind::Blast, (u.x, u.z))
                })
                .min_by_key(|u| torus_dist2(at, (u.x, u.z)))
                .map(|u| (u.x, u.z));
            if let Some(to) = enemy
                && self.ai_cast_at(owner, SpellKind::Blast, to)
            {
                return true;
            }
        }
        let lightning = self.has_cast(owner, SpellKind::Lightning);
        if lightning && targets & target::SHAMAN != 0 && (t + tribe) & mask == 0 {
            let victim = self
                .shaman_of(aim)
                .filter(|s| {
                    s.is_alive()
                        && s.in_the_open()
                        && !s.statuses.invisible.is_on()
                        && !self.tribes.friendly(owner, s.owner)
                        && in_range(self, SpellKind::Lightning, (s.x, s.z))
                })
                .map(|s| (s.x, s.z));
            if let Some(to) = victim
                && self.ai_cast_at(owner, SpellKind::Lightning, to)
            {
                return true;
            }
        }
        if lightning && targets & target::DRUM_TOWERS != 0 && (t + tribe + 2 * n as u32) & mask == 0
        {
            let tower = self
                .buildings
                .iter()
                .filter(|b| {
                    b.owner == aim && b.kind == BuildingKind::DrumTower && b.stage() == Stage::Built
                })
                .find(|b| {
                    self.units
                        .iter()
                        .find(|u| u.inside.as_ref().is_some_and(|x| x.building == b.id))
                        .is_some_and(|u| {
                            matches!(u.kind, UnitKind::Firewarrior | UnitKind::Preacher)
                        })
                })
                .map(|b| b.centre())
                .filter(|&c| in_range(self, SpellKind::Lightning, c));
            if let Some(to) = tower
                && self.ai_cast_at(owner, SpellKind::Lightning, to)
            {
                return true;
            }
        }
        false
    }

    /// `SPELL_ATTACK spell marker direction` (rev/ai.md "SPELL_ATTACK and GET_SPELLS_CAST"): queues the errand
    /// and sends the shaman (`Command::Cast` walks her into range). Dropped while one is under way, when the
    /// spell is not charged, or with no living shaman.
    pub(crate) fn ai_spell_attack(&mut self, owner: TribeId, spell: SpellKind, at: (u16, u16)) {
        let Some(i) = self.ai_index(owner) else {
            return;
        };
        if self.ai[i].spell_attack.is_some()
            || !self.has_cast(owner, spell)
            || !self.ai_bucket_allows(owner, spell)
            || !self.shaman_of(owner).is_some_and(|s| s.is_alive())
        {
            return;
        }
        let in_range = self
            .shaman_of(owner)
            .map(|s| (s.x, s.z))
            .zip(self.cast_range(owner, spell))
            .is_some_and(|(from, range)| crate::cast_range::within(from, at, range));
        self.ai[i].spell_attack = Some(SpellAttack {
            spell,
            at,
            casts: self.casts(owner, spell),
            wait: if in_range { 0 } else { SET_OFF_WAIT },
        });
        if in_range {
            self.ai_send_spell_attack(owner, spell, at);
        }
    }

    fn ai_send_spell_attack(&mut self, owner: TribeId, spell: SpellKind, at: (u16, u16)) {
        let origin = self.shaman_of(owner).map_or(at, |s| (s.x, s.z));
        if let Some(spell) = Spell::aimed(spell, at, origin) {
            let on = self.person_at(at);
            self.apply(&Command::Cast {
                player: owner,
                spell,
                on,
            });
        }
    }

    /// Each computer tribe's `SPELL_ATTACK` errand, every turn: once its cast is counted and her cast is over, she
    /// is sent home (`ai_base` [ours: the original's home point, the first AI building site, else the start
    /// point]); while it is not, a shaman no longer on her way, nor in a fight, is sent again if the spell is still charged, else
    /// the errand is given up; it ends with her death.
    pub(crate) fn tend_ai_spell_attacks(&mut self) {
        for i in 0..self.ai.len() {
            let (owner, Some(e)) = (self.ai[i].owner, self.ai[i].spell_attack) else {
                continue;
            };
            let Some(shaman) = self.shaman_of(owner).filter(|s| s.is_alive()) else {
                self.ai[i].spell_attack = None;
                continue;
            };
            if e.wait > 0 {
                self.ai[i].spell_attack = Some(SpellAttack {
                    wait: e.wait - 1,
                    ..e
                });
                continue;
            }
            // Drawn into a fight she fights it out: ordered on each turn, she would slip out of every challenge.
            let (busy, casting) = (
                shaman.walking_to_cast().is_some() || self.linked(shaman).is_some(),
                shaman.casting().is_some(),
            );
            if self.casts(owner, e.spell) != e.casts {
                if !casting {
                    self.ai[i].spell_attack = None;
                    if let Some((x, z)) = self.ai_home(owner) {
                        self.apply(&Command::Order {
                            player: owner,
                            order: Order::MoveTo { x, z },
                        });
                    }
                }
            } else if !busy && !casting {
                if self.has_cast(owner, e.spell) && self.ai_bucket_allows(owner, e.spell) {
                    self.ai_send_spell_attack(owner, e.spell, e.at);
                } else {
                    self.ai[i].spell_attack = None;
                }
            }
        }
    }

    /// The counter-attack's Blast (rev/ai.md "Shaman targeting, guards and the base marker"): with `SHAMEN_BLAST`
    /// set and mana to spare, a free shaman with the intruder in Blast range blasts it.
    fn ai_blast_intruder(&mut self, owner: TribeId, intruder: UnitId) {
        let set = self
            .ai_index(owner)
            .is_some_and(|i| self.ai[i].attrs[SHAMEN_BLAST] > 0);
        let (Some(at), Some(to)) = (
            self.ai_free_shaman(owner),
            self.unit(intruder).map(|u| (u.x, u.z)),
        ) else {
            return;
        };
        let in_range = self
            .cast_range(owner, SpellKind::Blast)
            .is_some_and(|r| crate::cast_range::within(at, to, r));
        if set && in_range && self.ai_blast_mana(owner) {
            self.ai_cast_at(owner, SpellKind::Blast, to);
        }
    }

    /// `DEFEND_SHAMEN n` (rev/ai.md "Shaman targeting, guards and the base marker"): `n` of the tribe's free
    /// followers guard its shaman (our G key, `Order::Guard`), each type up to its `AWAY_*` share of `n` (share x n /
    /// 100), then any type for the rest, in id order. Nothing when fewer than `n` are free [guess: the original's
    /// check for enough free people is not traced exactly] or with no living shaman. Ours sends them at once: no
    /// held wait, so never a second request queued.
    pub(crate) fn ai_defend_shaman(&mut self, owner: TribeId, n: i32) {
        let Some(shaman) = self
            .shaman_of(owner)
            .filter(|s| s.is_alive())
            .map(|s| (s.x, s.z))
        else {
            return;
        };
        if n <= 0 {
            return;
        }
        let n = n as usize;
        let free = self
            .units
            .iter()
            .filter(|u| u.owner == owner && u.kind != UnitKind::Shaman && free_follower(u))
            .count();
        if free < n {
            return;
        }
        let picked = self.ai_recruit(owner, shaman, n, |u| {
            u.kind != UnitKind::Shaman && free_follower(u)
        });
        for unit in picked {
            self.apply(&Command::OrderUnit {
                player: owner,
                unit,
                order: Order::Guard,
            });
        }
    }

    /// Up to `n` of `owner`'s people `eligible` for a task anchored at `anchor` (rev/ai.md "ATTACK, PUT_PERSON_IN_DT
    /// and the vehicle tasks", "Worker selection and building sites" [exe]): each type its `AWAY_*` share of `n`
    /// (share x n / 100), the nearest first (`ai_pick`), then any type for the rest.
    pub(crate) fn ai_recruit(
        &self,
        owner: TribeId,
        anchor: (u16, u16),
        n: usize,
        eligible: impl Fn(&crate::unit::Unit) -> bool,
    ) -> Vec<UnitId> {
        let Some(i) = self.ai_index(owner) else {
            return Vec::new();
        };
        let skip = crate::ai_pick::Skip::default();
        let mut picked: Vec<UnitId> = Vec::new();
        for (kind, share) in AWAY_SHARES {
            let quota = (self.ai[i].attrs[share].max(0) as usize * n / 100).min(n - picked.len());
            if quota == 0 {
                continue;
            }
            let found = self.ai_pick(anchor, quota, skip, |u| {
                u.owner == owner && u.kind == kind && !picked.contains(&u.id) && eligible(u)
            });
            picked.extend(found);
        }
        if picked.len() < n {
            let rest = self.ai_pick(anchor, n - picked.len(), skip, |u| {
                u.owner == owner && !picked.contains(&u.id) && eligible(u)
            });
            picked.extend(rest);
        }
        picked
    }

    /// `SEND_SHAMEN_DEFENDERS_HOME` (same section): every one of the tribe's people guarding its shaman walks to the
    /// home point (`ai_home`).
    pub(crate) fn ai_send_shaman_defenders_home(&mut self, owner: TribeId) {
        let Some((x, z)) = self.ai_home(owner) else {
            return;
        };
        let guards: Vec<UnitId> = self
            .units
            .iter()
            .filter(|u| {
                u.owner == owner && matches!(u.action, crate::unit::Action::Guarding { .. })
            })
            .map(|u| u.id)
            .collect();
        for unit in guards {
            self.apply(&Command::OrderUnit {
                player: owner,
                unit,
                order: Order::MoveTo { x, z },
            });
        }
    }

    /// Reactive base defence (ai-scripts.md "DEFEND"/"DEFEND_BASE": "every follower not at a marker or
    /// in a hut defends the shaman" / defenders "circle the reincarnation site"), the native engine's
    /// own "reactive counter-attack" (module doc), previously entirely unmodelled: distinct from
    /// `spotting.rs`'s own always-on per-unit auto-engage (which only looks a handful of cells around an
    /// already-idle unit), this pulls an idle fighter from anywhere to the nearest intruder within the
    /// tribe's whole guessed base radius, one per sweep so a determined raid draws defenders down over
    /// several sweeps rather than emptying the base at once.
    pub(crate) fn tend_ai_defense(&mut self) {
        let owners: Vec<TribeId> = self.ai.iter().map(|a| a.owner).collect();
        for owner in owners {
            if Self::REACTIVE_EVERY.fires(self.now, owner.as_u8() as u32) {
                self.ai_defend_base(owner);
            }
        }
    }

    /// The enemy nearest the middle of `owner`'s base watch and within it, if its defence is on.
    pub(crate) fn ai_intruder(&self, owner: TribeId) -> Option<UnitId> {
        self.ai_intruders(owner).first().copied()
    }

    /// The enemies within `owner`'s base watch, the nearest to its middle first, if its defence is on.
    fn ai_intruders(&self, owner: TribeId) -> Vec<UnitId> {
        if !self.ai_state(owner, state::DEFEND) && !self.ai_state(owner, state::DEFEND_BASE) {
            return Vec::new();
        }
        let Some((base, _)) = self.ai_base_watch(owner) else {
            return Vec::new();
        };
        let mut intruders: Vec<&crate::unit::Unit> = self
            .units
            .iter()
            .filter(|u| {
                u.is_alive()
                    && !self.tribes.friendly(owner, u.owner)
                    && !u.fools(owner)
                    && self.in_base_watch(owner, (u.x, u.z))
            })
            .collect();
        intruders.sort_by_key(|u| torus_dist2(base, (u.x, u.z)));
        intruders.into_iter().map(|u| u.id).collect()
    }

    /// Whether `u` can get at `intruder`: a walk leads there (to the door of the building it is in), and only who
    /// throws goes for someone in a vehicle [ours: whoever else is sent stands stranded under a passing balloon].
    fn ai_can_go_at(&self, u: &crate::unit::Unit, intruder: &crate::unit::Unit) -> bool {
        let cell = |p: (u16, u16)| (crate::unit::cell_of(p.0), crate::unit::cell_of(p.1));
        if intruder.aboard.is_some() && !u.kind.stats().throws {
            return false;
        }
        let from = u.inside.map_or(u.cell(), |i| cell(i.door));
        let to = self
            .walls
            .at(intruder.cell())
            .and_then(|b| self.building(b))
            .map_or(intruder.cell(), |b| cell(b.door()));
        from == to || self.walk_leads(from, to)
    }

    fn ai_defend_base(&mut self, owner: TribeId) -> bool {
        let intruders = self.ai_intruders(owner);
        let Some(&nearest) = intruders.first() else {
            return false;
        };
        self.ai_blast_intruder(owner, nearest);
        let ready = |u: &&crate::unit::Unit| {
            u.owner == owner
                && u.is_alive()
                && u.kind.stats().fights
                && u.is_free()
                && u.post().is_none()
                && u.work.is_none()
                && u.queued_patrol().is_empty()
        };
        // Whoever is out already, else someone at home in a hut; a garrison and those in training stay.
        let (out, housed): (Vec<_>, Vec<_>) = (self.units.iter())
            .filter(|u| ready(u) && (u.in_the_open() || self.housed(u)))
            .partition(|u| u.in_the_open());
        let sent = intruders.iter().find_map(|&t| {
            let intruder = self.unit(t)?;
            (out.iter().chain(&housed))
                .find(|u| self.ai_can_go_at(u, intruder))
                .map(|u| (u.id, t))
        });
        let Some((defender, intruder)) = sent else {
            return false;
        };
        self.ai_bring_out(defender);
        self.apply(&Command::OrderUnit {
            player: owner,
            unit: defender,
            order: Order::Attack {
                target: Target::Unit(intruder),
            },
        });
        true
    }

    /// Idle braves of `owner`: alive, nothing to do, not aboard a vehicle — the pool every task below
    /// draws from (rev/ai.md "one shared 'find N eligible idle workers' search", our own
    /// simplified version of it: no "borrow from a building with some to spare" case yet).
    fn idle_braves(&self, owner: TribeId) -> Vec<UnitId> {
        self.units
            .iter()
            .filter(|u| {
                u.owner == owner
                    && u.kind == UnitKind::Brave
                    && u.is_alive()
                    && u.is_free()
                    && u.post().is_none()
                    && u.work.is_none()
                    && u.aboard.is_none()
                    && u.queued_patrol().is_empty()
            })
            .map(|u| u.id)
            .collect()
    }

    /// Task 0, "construct essential buildings" (rev/ai.md "What the computer builds next, and when it wants a hut"):
    /// a building that lost wood is repaired first; else the sites going on keep their builders, and while fewer than
    /// `MAX_BUILDINGS_ON_GO` do, the next building this tribe wants gets a plan. Whether it repaired or planned.
    fn ai_construct_building(&mut self, owner: TribeId) -> bool {
        if !self.ai_state(owner, state::CONSTRUCT_BUILDING) {
            return false;
        }
        if let Some(site) = self.ai_worn_building(owner) {
            self.ai_send_builders(owner, site);
            return true;
        }
        let sites: Vec<usize> = (0..self.buildings.len())
            .filter(|&k| {
                let b = &self.buildings[k];
                b.owner == owner && b.stage() != Stage::Built && !b.dismantling
            })
            .collect();
        for &site in &sites {
            if self.buildings[site].repair_delay.is_none() {
                self.ai_send_builders(owner, site);
            }
        }
        if sites.len() as i32 >= self.ai_attr(owner, MAX_BUILDINGS_ON_GO) {
            return false;
        }
        let Some(site) = self
            .ai_next_building(owner)
            .and_then(|kind| self.ai_place_building(owner, kind))
        else {
            return false;
        };
        self.ai_send_builders(owner, site);
        true
    }

    /// Building or repairing `site` (rev/ai.md "Worker selection and building sites" [exe]): the first check sends
    /// its `AI_BUILDERS` nearest braves; after that, `AI_TOP_UP` checks in a row with fewer than that many on it send
    /// as many more.
    fn ai_send_builders(&mut self, owner: TribeId, site: usize) {
        let id = self.buildings[site].id;
        let on = self
            .units
            .iter()
            .filter(|u| u.is_alive() && u.work == Some(id))
            .count();
        if on >= AI_BUILDERS {
            self.buildings[site].ai_short = 0;
            return;
        }
        let short = self.buildings[site].ai_short;
        if short > 0 && short < AI_TOP_UP {
            self.buildings[site].ai_short = short + 1;
            return;
        }
        self.buildings[site].ai_short = 1;
        self.ai_add_builders(owner, site);
    }

    /// The `AI_BUILDERS` braves nearest `site`, idle or housed (`ai_pick`), sent to build it.
    fn ai_add_builders(&mut self, owner: TribeId, site: usize) {
        let (id, centre) = (self.buildings[site].id, self.buildings[site].centre());
        let workers = self.ai_pick(centre, AI_BUILDERS, crate::ai_pick::Skip::default(), |u| {
            u.owner == owner
                && u.kind == UnitKind::Brave
                && u.aboard.is_none()
                && u.work != Some(id)
                && self.walk_leads_in(Self::sets_off_from(u), &self.buildings[site])
                && u.queued_patrol().is_empty()
                && (u.is_free() || u.inside.is_some())
        });
        for &w in &workers {
            self.ai_bring_out(w);
        }
        if !workers.is_empty() {
            for c in self.build_orders(owner, &workers, site) {
                self.apply(&c);
            }
        }
    }

    /// An own building that lost wood (under construction again, buildings.md "Damage and repair"), past its repair
    /// delay and with nobody working on it: the first to repair [guess: the original's repair choice is not traced].
    fn ai_worn_building(&self, owner: TribeId) -> Option<usize> {
        self.buildings.iter().position(|b| {
            b.owner == owner
                && b.flat
                && !b.dismantling
                && b.repair_delay.is_none()
                && b.used > 0
                && matches!(b.stage(), Stage::UnderConstruction { .. })
                && !self
                    .units
                    .iter()
                    .any(|u| u.work == Some(b.id) && u.is_alive())
        })
    }

    /// The next building to plan (rev/ai.md "What the computer builds next, and when it wants a hut" [exe]), plans
    /// counted as buildings: the drum tower unless it is delayed; then of the kinds the tribe may build, the first of
    /// `PREF_BUILDINGS` it has fewer of than it wants; last a small hut, while its housing offers fewer places than
    /// `HOUSE_PLACES`, whatever its population.
    fn ai_next_building(&self, owner: TribeId) -> Option<BuildingKind> {
        let own = || {
            self.buildings
                .iter()
                .filter(|b| b.owner == owner && !b.dismantling)
        };
        let count = |k: BuildingKind| own().filter(|b| b.kind == k).count() as i32;
        let delayed_drum_tower = self
            .ai_index(owner)
            .is_some_and(|i| self.ai[i].delay_main_drum_tower);
        if !delayed_drum_tower && count(BuildingKind::DrumTower) == 0 {
            return Some(BuildingKind::DrumTower);
        }
        let may_build = |k: BuildingKind| {
            self.tribe_state[owner.as_u8() as usize]
                .buildings
                .slot(k)
                .is_some_and(|s| s.availability == BuildAvailability::Available)
        };
        let hut = BuildingKind::Hut { size: 1 };
        let places: i32 = own()
            .filter(|b| matches!(b.kind, BuildingKind::Hut { .. } | BuildingKind::DrumTower))
            .map(|b| b.kind.capacity() as i32)
            .sum();
        PREF_BUILDINGS
            .into_iter()
            .find(|&(kind, pref)| may_build(kind) && count(kind) < self.ai_attr(owner, pref))
            .map(|(kind, _)| kind)
            .or_else(|| {
                (may_build(hut) && places < self.ai_attr(owner, HOUSE_PLACES)).then_some(hut)
            })
    }

    /// A site for `kind` round this tribe's home point (`ai_site`): its plan once placed, None while the search
    /// goes on over the next calls.
    fn ai_place_building(&mut self, owner: TribeId, kind: BuildingKind) -> Option<usize> {
        let site = self.ai_search_site(owner, kind)?;
        let at = (self.buildings[site].x, self.buildings[site].z);
        self.ai_note_site(owner, at);
        Some(site)
    }

    /// Task 26, "train people" (rev/ai.md): tops idle braves up into whichever trained kind
    /// is furthest under its `INT_ATTR_PREF_*_PEOPLE` share of the tribe's population, through a built
    /// training building of the matching kind — the same `send_into` a human's Build-tab click uses.
    fn ai_train_people(&mut self, owner: TribeId) -> bool {
        if !self.ai_state(owner, state::TRAIN_PEOPLE) {
            return false;
        }
        let Some(kind) = self.ai_next_trainee(owner) else {
            return false;
        };
        let Some(building_kind) = training_building_for(kind) else {
            return false;
        };
        let workers: Vec<UnitId> = self.idle_braves(owner).into_iter().take(2).collect();
        if workers.is_empty() {
            return false;
        }
        let commands = self.send_into(owner, &workers, Destination::Kind(building_kind));
        if commands.is_empty() {
            return false;
        }
        for c in commands {
            self.apply(&c);
        }
        true
    }

    fn ai_next_trainee(&self, owner: TribeId) -> Option<UnitKind> {
        let i = self.ai_index(owner)?;
        let headcount = self.headcount(owner);
        let population = headcount.total().max(1) as i32;
        let count = |k: UnitKind| {
            HeadcountState::ALL
                .iter()
                .map(|&s| headcount.get(s, k) as i32)
                .sum::<i32>()
        };
        let wants = [
            (InternalVar(1007), UnitKind::Warrior), // INT_ATTR_PREF_WARRIOR_PEOPLE
            (InternalVar(1008), UnitKind::Firewarrior), // INT_ATTR_PREF_FIREWARRIOR_PEOPLE
            (InternalVar(1006), UnitKind::Preacher), // INT_ATTR_PREF_RELIGIOUS_PEOPLE
            (InternalVar(1005), UnitKind::Spy),     // INT_ATTR_PREF_SPY_PEOPLE
        ];
        wants
            .into_iter()
            .find(|&(var, kind)| {
                count(kind) * 100 < self.ai[i].attr(var).clamp(0, 100) * population
            })
            .map(|(_, kind)| kind)
    }

    /// The base watch's spare defence, on a pass that found no intruder with `INT_ATTR_USE_PREACHER_FOR_DEFENCE` set
    /// (rev/ai.md "Wood, housing, converts and spare defenders (tasks 1, 3, 5, 15)" [exe]): a 1-in-2 roll sends a
    /// preacher (task 11, `ai_preacher_patrol`), else posts a defender (task 15, `ai_post_defender`).
    fn ai_spare_defence(&mut self, owner: TribeId) {
        let Some(i) = self.ai_index(owner) else {
            return;
        };
        if self.ai[i].attr(crate::ai_marker::USE_PREACHER_FOR_DEFENCE) == 0
            || self.ai_intruder(owner).is_some()
        {
            return;
        }
        if self.rng.next_u32().is_multiple_of(2) {
            self.ai_preacher_patrol(owner);
        } else {
            self.ai_post_defender(owner);
        }
    }

    /// `STATE_FIREWARRIOR_DEFEND`, task 15 (rev/ai.md "Wood, housing, converts and spare defenders (tasks 1, 3, 5,
    /// 15)" [exe]), with `DEFEND_BASE` on too (the base watch spawns it): while fewer than half the tribe's warriors
    /// and firewarriors stand guard, the nearest of them to a point near home goes on guard there: home plus a random
    /// offset of up to (settlement radius - `DEFENSE_RAD_INCR`) cells per axis (3 cells when that is 0), then the
    /// first of `RALLY_TRIES` cells of the spiral round it on plain walkable land inside the settlement area (none:
    /// nobody this time), on a guard ring (`campfire::GuardRing`).
    fn ai_post_defender(&mut self, owner: TribeId) -> bool {
        if !self.ai_state(owner, state::DEFEND_BASE)
            || !self.ai_state(owner, state::FIREWARRIOR_DEFEND)
        {
            return false;
        }
        let Some(i) = self.ai_index(owner) else {
            return false;
        };
        let fighter = |u: &crate::unit::Unit| {
            u.owner == owner
                && u.is_alive()
                && matches!(u.kind, UnitKind::Warrior | UnitKind::Firewarrior)
        };
        let fighters = self.units.iter().filter(|u| fighter(u)).count() as i32;
        let posted = self
            .units
            .iter()
            .filter(|u| fighter(u) && !u.queued_patrol().is_empty())
            .count() as i32;
        if fighters / 2 - posted <= 0 {
            return false;
        }
        let Some(home) = self.ai_home(owner) else {
            return false;
        };
        let reach = (self.ai[i].defence_radius - self.ai[i].attrs[DEFENSE_RAD_INCR]).max(0);
        let r = if reach == 0 { 12 } else { reach * 4 } as u32;
        let mut offset = || (self.rng.next_u32() % r) as i32 - r as i32 / 2;
        let (dx, dz) = (offset() / 2, offset() / 2);
        let size = self.terrain.size() as i32;
        let centre = (
            (crate::unit::cell_of(home.0) + dx).rem_euclid(size),
            (crate::unit::cell_of(home.1) + dz).rem_euclid(size),
        );
        let Some(cell) = (0..crate::ai_marker::RALLY_TRIES as u32)
            .map(|k| crate::ai_site::spiral(k, 0))
            .map(|(x, z)| {
                (
                    (centre.0 + x).rem_euclid(size),
                    (centre.1 + z).rem_euclid(size),
                )
            })
            .find(|&c| {
                self.rally_ground(c)
                    && self.in_settlement(owner, c)
                    && self.walk_leads_to(home, crate::slots::cell_centre(c))
            })
        else {
            return false;
        };
        let at = crate::slots::cell_centre(cell);
        let skip = crate::ai_pick::Skip {
            buildings: true,
            training: true,
        };
        let Some(defender) = self.ai_pick_one(at, skip, |u| {
            fighter(u)
                && u.aboard.is_none()
                && u.queued_patrol().is_empty()
                && u.work.is_none()
                && self.walk_leads_to(Self::sets_off_from(u), at)
        }) else {
            return false;
        };
        self.guard_cells(owner, &[defender], [cell]);
        true
    }

    /// `DO ATTACK` (ai-scripts.md "Attacks and spells"): the only task the native engine never enqueues
    /// on its own (rev/ai.md: "the native AI genuinely never decides to attack on its own").
    /// The chosen fighters gather first (`ai_muster`). `damage` (0..999, "how much damage to deal before
    /// withdrawing") is counted in hit points or building wear (`Sortie`'s own doc). Returns what
    /// `SET_ATTACK_VARIABLE`'s variable gets.
    #[cfg(test)]
    pub(crate) fn ai_attack(
        &mut self,
        owner: TribeId,
        target_team: TribeId,
        count: i32,
        goal: AttackGoal,
        damage: i32,
    ) -> AttackResult {
        self.ai_attack_via(owner, target_team, count, goal, damage, None, None)
    }

    /// `ai_attack`, the force gathering again at `regroup` (`m1`) on its way, or going by `voyage`'s vehicles
    /// (`ATTACK_BY_BOAT`/`_BALLOON`, with `bring_back`).
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn ai_attack_via(
        &mut self,
        owner: TribeId,
        target_team: TribeId,
        count: i32,
        goal: AttackGoal,
        damage: i32,
        regroup: Option<(u16, u16)>,
        voyage: Option<(crate::vehicle::VehicleKind, bool)>,
    ) -> AttackResult {
        if !self.ai_state(owner, state::AUTO_ATTACK) || self.ai_attr(owner, InternalVar(1025)) <= 0
        {
            return AttackResult::AtCap; // STATE_AUTO_ATTACK off, or INT_ATTR_MAX_ATTACKS 0 ("0 ignores every attack")
        }
        let remembered = self
            .ai_take_nav_target(owner)
            .filter(|&t| self.target_alive(t));
        let Some(target) = remembered.or_else(|| self.ai_attack_target(owner, target_team, goal))
        else {
            return AttackResult::NoTarget;
        };
        let once = self.ai_take_attack_attrs(owner);
        let count = count.max(0) as usize;
        if let Some((kind, bring_back)) = voyage {
            let trip = crate::ai_vehicles::Trip {
                kind,
                bring_back,
                waypoint: regroup,
                empty_at_waypoint: once.empty_at_waypoint,
            };
            self.ai_embark(owner, trip, target, count, damage);
            return AttackResult::Queued;
        }
        let there = self.target_point(target);
        let fighters = self.ai_attack_recruits(owner, count, &[], there);
        if fighters.is_empty() {
            return AttackResult::Queued;
        }
        let report = self.ai_index(owner).map_or(0, |i| self.ai[i].attack_var);
        let gather = if once.group {
            self.ai_gather_point(owner)
        } else {
            None
        };
        match (gather, regroup) {
            (Some(at), then) => self.ai_muster(owner, at, target, fighters, damage, then, report),
            (None, Some(at)) => self.ai_muster(owner, at, target, fighters, damage, None, report),
            (None, None) => self.ai_launch(owner, target, fighters, damage, report),
        }
        AttackResult::Queued
    }

    /// Up to `count` of `owner`'s fighters for an `ATTACK` (`ai_recruit`), none of `except`, nor those who can walk
    /// neither home nor to the target of an attack on foot, `there` [ours: on another island they would stand
    /// stranded, never at the boats or the rally point; those landed on the target's go on with it].
    pub(crate) fn ai_attack_recruits(
        &self,
        owner: TribeId,
        count: usize,
        except: &[UnitId],
        there: Option<(u16, u16)>,
    ) -> Vec<UnitId> {
        let anchor = self.ai_home(owner).unwrap_or((0, 0));
        let cell = |p: (u16, u16)| (crate::unit::cell_of(p.0), crate::unit::cell_of(p.1));
        let home = cell(anchor);
        let there = there.map(|p| cell(self.outdoors(p)));
        use crate::path::Ground;
        let cut_off = |u: &crate::unit::Unit| {
            self.ground().passable(crate::path::Mobility::Walk, home)
                && u.cell() != home
                && !self.walk_leads(u.cell(), home)
                && !there.is_some_and(|t| u.cell() == t || self.walk_leads(u.cell(), t))
        };
        self.ai_recruit(owner, anchor, count, |u| {
            u.kind != UnitKind::Shaman
                && u.kind.stats().fights
                && u.is_free()
                && u.work.is_none()
                && u.aboard.is_none()
                && u.queued_patrol().is_empty()
                && !except.contains(&u.id)
                && !cut_off(u)
        })
    }

    /// The three attributes an `ATTACK` reads once and resets to 0 in the tribe, so a script sets them again before
    /// each attack they apply to: `EMPTY_AT_WAYPOINT`, `DONT_USE_BOATS` and `DONT_GROUP_AT_DT` (rev/vehicles.md
    /// "ATTACK_BY_BOAT / ATTACK_BY_BALLOON (task 20's vehicle part, 0x4CCEB0)" [exe]).
    fn ai_take_attack_attrs(&mut self, owner: TribeId) -> AttackOnce {
        let once = AttackOnce {
            empty_at_waypoint: self.ai_attr(owner, EMPTY_AT_WAYPOINT) > 0,
            group: self.ai_attr(owner, crate::ai_muster::DONT_GROUP_AT_DT) <= 0,
        };
        for var in [
            EMPTY_AT_WAYPOINT,
            DONT_USE_BOATS,
            crate::ai_muster::DONT_GROUP_AT_DT,
        ] {
            self.ai_set_attr(owner, var, 0);
        }
        once
    }

    /// A `DO ATTACK` force with a `damage` threshold under 999: its sortie, to call it home.
    pub(crate) fn ai_record_sortie(
        &mut self,
        owner: TribeId,
        target: Target,
        fighters: Vec<UnitId>,
        damage: i32,
        report: u8,
        pilots: Vec<UnitId>,
    ) {
        let to_burn = self.ai_to_burn(target);
        if let Some(i) = self.ai_index(owner) {
            self.ai[i].sorties.push(Sortie {
                target,
                fighters,
                threshold: damage,
                dealt: 0,
                report,
                pilots,
                run: 0,
                to_burn,
            });
        }
    }

    /// `owner`'s script variable `var` set to `code`: what a running `ATTACK` came to (`attack_code`).
    /// `ENDED` never writes over another code (rev/ai.md "ATTACK, PUT_PERSON_IN_DT and the vehicle tasks" [exe]).
    pub(crate) fn ai_report(&mut self, owner: TribeId, var: u8, code: i32) {
        if let Some(ts) = self.tribe_scripts.iter_mut().find(|t| t.owner == owner)
            && (code != attack_code::ENDED || ts.var(var as usize) == 0)
        {
            ts.set_var(var as usize, code);
        }
    }

    /// `killer` killed a `victim` in a fight or with a bolt: the `ATTACK` that took it scores the victim's kill
    /// value (rev/vehicles.md "The attack's damage budget" [exe]).
    pub(crate) fn ai_credit_kill(&mut self, killer: UnitId, victim: UnitKind) {
        let Some(owner) = self.unit(killer).and_then(|u| u.owner.tribe()) else {
            return;
        };
        if let Some(i) = self.ai_index(owner) {
            for sortie in self.ai[i]
                .sorties
                .iter_mut()
                .filter(|s| s.fighters.contains(&killer))
            {
                sortie.dealt = sortie.dealt.saturating_add(kill_value(victim));
            }
        }
    }

    /// Calls a sortie home once its kill score reaches its `damage` (code 52), drops it once its target is gone
    /// (code 5) or nobody of it is left to attack (code 51) — run every tick, cheap at the handful of sorties any one
    /// tribe has in flight at once.
    pub(crate) fn tend_ai_sorties(&mut self) {
        for i in 0..self.ai.len() {
            let owner = self.ai[i].owner;
            let base = self.ai_base(owner);
            let mut sorties = std::mem::take(&mut self.ai[i].sorties);
            let mut reports = Vec::new();
            sorties.retain(|sortie| {
                let target_alive = self.target_alive(sortie.target);
                let retreat = sortie.dealt >= sortie.threshold;
                let withdraw = !target_alive || retreat;
                let survivors: Vec<UnitId> = sortie
                    .fighters
                    .iter()
                    .copied()
                    .filter(|&u| self.unit(u).is_some_and(crate::unit::Unit::is_alive))
                    .collect();
                let code = if retreat {
                    attack_code::RETREAT
                } else if !target_alive {
                    attack_code::ENDED
                } else {
                    attack_code::NOBODY_LEFT
                };
                if withdraw || survivors.is_empty() {
                    reports.push((sortie.report, code));
                }
                if retreat && let Some(base) = base {
                    self.ai_pilots_home(owner, &sortie.pilots, base);
                }
                if withdraw {
                    if let Some(base) = base {
                        for unit in &survivors {
                            if matches!(
                                self.unit(*unit).map(|u| &u.action),
                                Some(
                                    crate::unit::Action::Attacking { .. }
                                        | crate::unit::Action::Hacking { .. }
                                )
                            ) {
                                self.apply(&Command::OrderUnit {
                                    player: owner,
                                    unit: *unit,
                                    order: Order::MoveTo {
                                        x: base.0,
                                        z: base.1,
                                    },
                                });
                            }
                        }
                    }
                    false
                } else {
                    !survivors.is_empty()
                }
            });
            for sortie in &mut sorties {
                self.ai_tend_party_spies(owner, &sortie.fighters, &sortie.to_burn, sortie.run);
                sortie.run = sortie.run.wrapping_add(1);
            }
            self.ai[i].sorties = sorties;
            for (var, code) in reports {
                self.ai_report(owner, var, code);
            }
        }
    }

    /// The target a `NAV_CHECK ... remember` left for the next `ATTACK`, taken.
    pub(crate) fn ai_take_nav_target(&mut self, owner: TribeId) -> Option<Target> {
        let i = self.ai_index(owner)?;
        self.ai[i].nav_target.take()
    }

    fn target_alive(&self, target: Target) -> bool {
        match target {
            Target::Unit(u) => self.unit(u).is_some_and(crate::unit::Unit::is_alive),
            Target::Building(b) => self.building(b).is_some(),
        }
    }

    pub(crate) fn ai_attack_target(
        &self,
        owner: TribeId,
        target_team: TribeId,
        goal: AttackGoal,
    ) -> Option<Target> {
        match goal {
            // Never a Ghost Army copy (docs/plans/ghost.md): a scripted "attack the enemy shaman" goal means the real one.
            AttackGoal::Shaman => self
                .units
                .iter()
                .find(|u| {
                    u.owner == target_team
                        && u.kind == UnitKind::Shaman
                        && !u.statuses.ghost
                        && u.is_alive()
                })
                .map(|u| Target::Unit(u.id)),
            AttackGoal::Building(kind) => {
                let base = self.ai_base(owner).unwrap_or((0, 0));
                self.buildings
                    .iter()
                    .filter(|b| {
                        b.owner == target_team && crate::wreck::wear_limit(b.kind).is_some()
                    })
                    .filter(|b| kind.is_none_or(|k| b.kind == k))
                    .min_by_key(|b| torus_dist2(base, (b.x, b.z)))
                    .map(|b| Target::Building(b.id))
            }
            AttackGoal::Marker(index) => {
                let at = self.marker_pos(index as i32)?;
                self.units
                    .iter()
                    .filter(|u| u.owner == target_team && u.is_alive() && !u.fools(owner))
                    .min_by_key(|u| torus_dist2(at, (u.x, u.z)))
                    .map(|u| Target::Unit(u.id))
            }
        }
    }
}

fn training_building_for(kind: UnitKind) -> Option<BuildingKind> {
    match kind {
        UnitKind::Warrior => Some(BuildingKind::WarriorTraining),
        UnitKind::Firewarrior => Some(BuildingKind::FirewarriorTraining),
        UnitKind::Preacher => Some(BuildingKind::Temple),
        UnitKind::Spy => Some(BuildingKind::SpyTraining),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::terrain::Heightmap;

    fn map_with_ai(owner: TribeId) -> GameMap {
        let mut terrain = Heightmap::new(64);
        for dz in -10..=10 {
            for dx in -10..=10 {
                terrain.set(32 + dx, 32 + dz, 100);
            }
        }
        let mut map = GameMap::bare(
            "ai-test",
            terrain,
            vec![crate::site::ReincarnationSite::at_cell(
                owner,
                (32, 32),
                100,
            )],
        );
        map.ai.push(NativeAi::new(owner));
        map.ai_set_state(owner, state::CONSTRUCT_BUILDING, true);
        map.ai_set_state(owner, state::TRAIN_PEOPLE, true);
        map.ai_set_state(owner, state::DEFEND_BASE, true);
        map.ai_set_state(owner, state::AUTO_ATTACK, true);
        map.ai_set_attr(owner, InternalVar(1025), 999); // INT_ATTR_MAX_ATTACKS
        map.ai_set_attr(owner, MAX_BUILDINGS_ON_GO, 1);
        map
    }

    #[test]
    fn it_goes_on_building_once_its_first_building_stands() {
        let mut map = map_with_ai(TribeId::Blue);
        map.tribe_state[0].buildings =
            crate::build_book::BuildBook::all(BuildAvailability::Available);
        map.ai_set_delay_main_drum_tower(TribeId::Blue, true);
        map.ai_set_attr(TribeId::Blue, HOUSE_PLACES, 10);
        let first = (26 * 512, 26 * 512);
        map.add_building(Building::new(
            BuildingKind::Hut { size: 1 },
            TribeId::Blue,
            first.0,
            first.1,
            0,
        ));
        map.update_walls();
        map.ai_note_site(TribeId::Blue, first);
        assert!(map.behind_walls(first));
        let home = map.ai_home(TribeId::Blue).unwrap();
        assert!(!map.behind_walls(home), "its door, where people can stand");
        map.spawn(TribeId::Blue, UnitKind::Brave, (31 * 512, 28 * 512));
        for _ in 0..SWEEP_EVERY.period() * 20 {
            map.tick();
        }
        assert!(map.buildings.len() > 1, "a second hut planned");
    }

    #[test]
    fn the_base_watch_is_the_home_point_then_the_settlement_then_the_base_marker() {
        let mut map = map_with_ai(TribeId::Blue);
        let site = (32 * 512 + 256, 32 * 512 + 256);
        assert_eq!(map.ai_home(TribeId::Blue), Some(site));
        assert_eq!(map.ai_base_watch(TribeId::Blue), Some((site, 7 * 512)));
        let first = (26 * 512, 26 * 512);
        assert!(map.ai_build_at(TribeId::Blue, BuildingKind::Hut { size: 1 }, first));
        assert_eq!(map.ai_home(TribeId::Blue), Some(first), "its first site");
        assert_eq!(
            map.ai_base_watch(TribeId::Blue),
            Some((first, 512)),
            "no farther building yet: at least 1"
        );
        assert!(map.ai_build_at(
            TribeId::Blue,
            BuildingKind::Hut { size: 1 },
            (34 * 512, 26 * 512)
        ));
        map.ai_set_attr(TribeId::Blue, InternalVar(1014), 2);
        assert_eq!(map.ai_home(TribeId::Blue), Some(first), "the first stays");
        assert_eq!(
            map.ai_base_watch(TribeId::Blue),
            Some((first, (8 / 2 + 2) * 512))
        );
        let mut markers = [(0u8, 0u8); pop3_format::header::MARKERS];
        markers[3] = (40, 20);
        map.markers = Some(markers);
        map.ai_set_base_marker(TribeId::Blue, Some(3));
        map.ai_set_base_radius(TribeId::Blue, 5);
        assert_eq!(
            map.ai_base_watch(TribeId::Blue),
            Some(((40 * 512, 20 * 512), 5 * 512))
        );
        assert_eq!(
            map.ai_home(TribeId::Blue),
            Some(first),
            "not moved by the marker"
        );
        map.ai_set_base_marker(TribeId::Blue, None);
        assert_eq!(map.ai_base_watch(TribeId::Blue).unwrap().0, first);
    }

    #[test]
    fn defend_shamen_sends_n_free_followers_by_their_away_shares_then_home() {
        let mut map = map_with_ai(TribeId::Blue);
        map.ai_set_state(TribeId::Blue, state::CONSTRUCT_BUILDING, false);
        map.ai_set_state(TribeId::Blue, state::TRAIN_PEOPLE, false);
        if map.shaman_of(TribeId::Blue).is_none() {
            map.spawn(TribeId::Blue, UnitKind::Shaman, (32 * 512, 32 * 512));
        }
        for k in [
            UnitKind::Brave,
            UnitKind::Brave,
            UnitKind::Brave,
            UnitKind::Warrior,
            UnitKind::Warrior,
        ] {
            map.spawn(TribeId::Blue, k, (30 * 512, 30 * 512));
        }
        let guards = |map: &GameMap| -> Vec<UnitKind> {
            map.units
                .iter()
                .filter(|u| matches!(u.action, crate::unit::Action::Guarding { .. }))
                .map(|u| u.kind)
                .collect()
        };
        map.ai_defend_shaman(TribeId::Blue, 6);
        assert!(guards(&map).is_empty(), "only 5 free");
        map.ai_set_attr(TribeId::Blue, InternalVar(1012), 50); // INT_ATTR_AWAY_WARRIOR
        map.ai_defend_shaman(TribeId::Blue, 3);
        let mut sent = guards(&map);
        sent.sort_by_key(|k| *k as u8);
        let warriors = sent.iter().filter(|&&k| k == UnitKind::Warrior).count();
        assert_eq!(
            (sent.len(), warriors),
            (3, 1),
            "3 x 50 / 100 warriors, braves for the rest"
        );
        map.ai_send_shaman_defenders_home(TribeId::Blue);
        assert!(guards(&map).is_empty());
        let walking = map
            .units
            .iter()
            .filter(|u| matches!(u.action, crate::unit::Action::Walking { .. }))
            .count();
        assert_eq!(walking, 3, "the three guards walk home");
    }

    /// Red's AI shaman at (32, 32) with Lightning and Blast charged and mana to spare, Blue's shaman 3 cells east,
    /// `SHAMEN_BLAST` 32 (a period of 128 turns).
    fn targeting_map() -> GameMap {
        let mut map = map_with_ai(TribeId::Red);
        for bit in [
            state::CONSTRUCT_BUILDING,
            state::TRAIN_PEOPLE,
            state::DEFEND_BASE,
        ] {
            map.ai_set_state(TribeId::Red, bit, false);
        }
        if map.shaman_of(TribeId::Red).is_none() {
            map.spawn(
                TribeId::Red,
                UnitKind::Shaman,
                (32 * 512 + 256, 32 * 512 + 256),
            );
        }
        map.spawn(
            TribeId::Blue,
            UnitKind::Shaman,
            (35 * 512 + 256, 32 * 512 + 256),
        );
        let t = &mut map.tribe_state[TribeId::Red as usize];
        for k in [SpellKind::Lightning, SpellKind::Blast] {
            t.spells
                .set(k, crate::spell_book::Availability::Provided { shots: 9 });
        }
        t.mana.bank = crate::mana::Mana(10_000_000);
        map.ai_set_attr(TribeId::Red, InternalVar(1032), 32);
        map
    }

    fn casts_in(map: &mut GameMap, ticks: u32, kind: SpellKind) -> u8 {
        for _ in 0..ticks {
            map.tick();
        }
        map.casts(TribeId::Red, kind)
    }

    #[test]
    fn targeted_casts_need_both_their_switch_and_shamen_blast() {
        let mut map = targeting_map();
        assert_eq!(
            casts_in(&mut map, 300, SpellKind::Lightning),
            0,
            "no switch"
        );
        map.ai_set_target(TribeId::Red, target::SHAMAN, true);
        map.ai_set_attr(TribeId::Red, InternalVar(1032), 0);
        assert_eq!(
            casts_in(&mut map, 300, SpellKind::Lightning),
            0,
            "SHAMEN_BLAST 0"
        );
    }

    #[test]
    fn target_blue_shaman_strikes_her_with_lightning_once_a_period() {
        let mut map = targeting_map();
        map.ai_set_target(TribeId::Red, target::SHAMAN, true);
        let first = (0..300)
            .find(|_| {
                map.tick();
                map.casts(TribeId::Red, SpellKind::Lightning) > 0
            })
            .expect("a strike");
        assert!(first < 128 + 40, "within a period, at {first}");
    }

    #[test]
    fn target_blue_drum_towers_strikes_a_tower_held_by_a_preacher() {
        let mut map = targeting_map();
        let blue = map.shaman_of(TribeId::Blue).unwrap().id;
        map.units.retain(|u| u.id != blue);
        map.ai_set_target(TribeId::Red, target::DRUM_TOWERS, true);
        assert_eq!(casts_in(&mut map, 300, SpellKind::Lightning), 0, "no tower");
        let tower = map.add_building(crate::building::Building::new(
            BuildingKind::DrumTower,
            TribeId::Blue,
            36 * 512,
            32 * 512,
            0,
        ));
        let b = map.building_index(tower).unwrap();
        map.buildings[b].flat = true;
        map.buildings[b].used = map.buildings[b].cost;
        assert_eq!(map.buildings[b].stage(), Stage::Built);
        let fw = map
            .spawn(TribeId::Blue, UnitKind::Preacher, (36 * 512, 32 * 512))
            .id;
        map.units.iter_mut().find(|u| u.id == fw).unwrap().inside = Some(crate::unit::Inside {
            building: tower,
            door: (0, 0),
        });
        assert!(casts_in(&mut map, 300, SpellKind::Lightning) > 0);
    }

    #[test]
    fn target_firewarriors_blasts_back_once_a_shot_hit_her() {
        let mut map = targeting_map();
        map.ai_set_target(TribeId::Red, target::FIREWARRIORS, true);
        assert_eq!(casts_in(&mut map, 20, SpellKind::Blast), 0, "not hit yet");
        map.ai_shaman_shot(TribeId::Red);
        assert_eq!(casts_in(&mut map, 60, SpellKind::Blast), 1);
    }

    #[test]
    fn give_up_and_sulk_runs_its_own_cleanup_sweep() {
        let mut map = map_with_ai(TribeId::Blue).seeded(1);
        let angel = map
            .spawn(TribeId::Blue, UnitKind::AngelOfDeath, (32 * 512, 32 * 512))
            .id;
        let full = map.unit(angel).unwrap().health.max();
        let ghost = map
            .spawn(TribeId::Blue, UnitKind::Brave, (32 * 512, 32 * 512))
            .id;
        map.unit_mut(ghost).unwrap().statuses.ghost = true;
        map.ai_set_give_up_and_sulk(TribeId::Blue, true);
        let crippled = map.unit(angel).unwrap().health.current();
        assert!(
            (32..=95).contains(&crippled),
            "the sweep reached the Angel of Death: {crippled} out of range"
        );
        assert_ne!(crippled, full);
        assert!(
            map.unit(ghost).is_none(),
            "the sweep also tears down the tribe's own ghosts (docs/plans/ghost.md)"
        );
    }

    #[test]
    fn give_up_and_sulk_frees_everyone_listening_to_its_preachers() {
        use crate::time::{Countdown, Ticks};
        let mut map = map_with_ai(TribeId::Blue);
        let preacher = map
            .spawn(TribeId::Blue, UnitKind::Preacher, (32 * 512, 32 * 512))
            .id;
        let other = map
            .spawn(TribeId::Green, UnitKind::Preacher, (40 * 512, 32 * 512))
            .id;
        let listening = |preacher| crate::unit::Action::Listening {
            preacher,
            sitting: Countdown::new(Ticks::new(10)),
            left: Countdown::new(Ticks::new(100)),
            attempts: 0,
        };
        let mine = map
            .spawn(TribeId::Red, UnitKind::Brave, (33 * 512, 32 * 512))
            .id;
        map.unit_mut(mine).unwrap().action = listening(preacher);
        let theirs = map
            .spawn(TribeId::Red, UnitKind::Brave, (41 * 512, 32 * 512))
            .id;
        map.unit_mut(theirs).unwrap().action = listening(other);
        map.ai_set_give_up_and_sulk(TribeId::Blue, true);
        assert!(matches!(
            map.unit(mine).unwrap().action,
            crate::unit::Action::Idle
        ));
        assert!(matches!(
            map.unit(theirs).unwrap().action,
            crate::unit::Action::Listening { .. }
        ));
    }

    #[test]
    fn a_state_off_by_default_keeps_the_sweep_from_acting() {
        let mut map = map_with_ai(TribeId::Blue);
        map.ai_set_state(TribeId::Blue, state::CONSTRUCT_BUILDING, false);
        let before = map.buildings.len();
        for _ in 0..200 {
            map.tick();
        }
        assert_eq!(
            map.buildings.len(),
            before,
            "construction never starts with the state off"
        );
    }

    #[test]
    fn a_computer_tribe_builds_a_drum_tower_and_assigns_idle_braves() {
        let mut map = map_with_ai(TribeId::Blue);
        for _ in 0..5 {
            map.spawn(TribeId::Blue, UnitKind::Brave, (32 * 512, 32 * 512));
        }
        for _ in 0..SWEEP_EVERY.period() as usize + 5 {
            map.tick();
        }
        let tower = map
            .buildings
            .iter()
            .find(|b| b.owner == TribeId::Blue && b.kind == BuildingKind::DrumTower);
        assert!(tower.is_some(), "a drum tower plan appears");
        assert!(
            map.workers(tower.unwrap().id).count() > 0,
            "idle braves were put to work on it"
        );
    }

    #[test]
    fn a_computer_s_site_is_the_first_cell_on_its_side_of_home() {
        let mut map = map_with_ai(TribeId::Blue);
        map.ai_set_building_direction(TribeId::Blue, 1);
        let home = map.ai_home(TribeId::Blue).unwrap();
        let site = (0..20)
            .find_map(|_| map.ai_search_site(TribeId::Blue, BuildingKind::Hut { size: 1 }))
            .expect("placed");
        let b = &map.buildings[site];
        let dz = crate::unit::torus_delta(home.1 & !511, b.z);
        assert!(dz >= 0, "south of home: {dz}");
        assert!(dz <= 8 * 512, "near: an inner ring");
    }

    #[test]
    fn a_recruit_takes_each_type_s_share_nearest_first_then_any_type() {
        let mut map = map_with_ai(TribeId::Blue);
        let at = |dx: u16| (32 * 512 + dx * 512, 32 * 512);
        let far_warrior = map.spawn(TribeId::Blue, UnitKind::Warrior, at(9)).id;
        let near_warrior = map.spawn(TribeId::Blue, UnitKind::Warrior, at(3)).id;
        let brave = map.spawn(TribeId::Blue, UnitKind::Brave, at(1)).id;
        map.ai_set_attr(TribeId::Blue, InternalVar(1012), 50);
        let picked = map.ai_recruit(TribeId::Blue, at(0), 2, |u| u.kind != UnitKind::Shaman);
        assert_eq!(
            picked,
            [near_warrior, brave],
            "half warriors, the nearest; then the nearest of any type"
        );
        assert!(!picked.contains(&far_warrior));
    }

    #[test]
    fn a_site_takes_its_two_nearest_braves_then_two_more_after_sixteen_short_checks() {
        let mut map = map_with_ai(TribeId::Blue);
        let at = |dx: u16| (32 * 512 + dx * 512, 32 * 512);
        let near: Vec<UnitId> = (2..4)
            .map(|k| map.spawn(TribeId::Blue, UnitKind::Brave, at(k)).id)
            .collect();
        for k in 12..14 {
            map.spawn(TribeId::Blue, UnitKind::Brave, at(k));
        }
        let id = map.add_building(crate::building::Building::new(
            BuildingKind::DrumTower,
            TribeId::Blue,
            at(0).0,
            at(0).1,
            0,
        ));
        let site = map.building_index(id).unwrap();
        map.buildings[site].used = 0;
        map.ai_send_builders(TribeId::Blue, site);
        let on = |m: &GameMap| {
            m.units
                .iter()
                .filter(|u| u.work == Some(id))
                .map(|u| u.id)
                .collect::<Vec<_>>()
        };
        assert_eq!(on(&map), near, "the two nearest");
        for &u in &near {
            map.unit_mut(u).unwrap().work = None;
        }
        for _ in 1..AI_TOP_UP {
            map.ai_send_builders(TribeId::Blue, site);
            assert!(on(&map).is_empty(), "waits 16 short checks");
        }
        map.ai_send_builders(TribeId::Blue, site);
        assert_eq!(on(&map).len(), 2, "then two more");
    }

    #[test]
    fn attributes_a_script_does_not_set_are_0_but_spell_delay_and_boat_house_broken() {
        let ai = NativeAi::new(TribeId::Red);
        assert_eq!(ai.attr(InternalVar(1007)), 0, "PREF_WARRIOR_PEOPLE");
        assert_eq!(ai.attr(InternalVar(1043)), 12, "SPELL_DELAY");
        assert_eq!(ai.attr(InternalVar(1045)), 1, "BOAT_HOUSE_BROKEN");
        assert_eq!(ai.attrs.iter().filter(|&&a| a != 0).count(), 2);
    }

    #[test]
    fn pref_trains_says_which_training_buildings_to_have() {
        let mut map = map_with_ai(TribeId::Blue);
        map.add_building(crate::building::Building::new(
            BuildingKind::DrumTower,
            TribeId::Blue,
            36 * 512,
            32 * 512,
            0,
        ));
        assert_eq!(map.ai_next_building(TribeId::Blue), None, "all 0: none");
        map.ai_set_attr(TribeId::Blue, InternalVar(1002), 1); // PREF_RELIGIOUS_TRAINS
        assert_eq!(
            map.ai_next_building(TribeId::Blue),
            Some(BuildingKind::Temple)
        );
        map.add_building(crate::building::Building::new(
            BuildingKind::Temple,
            TribeId::Blue,
            28 * 512,
            32 * 512,
            0,
        ));
        assert_eq!(
            map.ai_next_building(TribeId::Blue),
            None,
            "has its one temple"
        );
        map.ai_set_attr(TribeId::Blue, InternalVar(1001), 2); // PREF_SPY_TRAINS
        assert_eq!(
            map.ai_next_building(TribeId::Blue),
            Some(BuildingKind::SpyTraining)
        );
        map.ai_set_attr(TribeId::Blue, InternalVar(1004), 1); // PREF_FIREWARRIOR_TRAINS
        map.ai_set_attr(TribeId::Blue, InternalVar(1003), 1); // PREF_WARRIOR_TRAINS
        assert_eq!(
            map.ai_next_building(TribeId::Blue),
            Some(BuildingKind::WarriorTraining),
            "warriors before spies"
        );
        map.tribe_state[TribeId::Blue.as_u8() as usize]
            .buildings
            .set(BuildingKind::WarriorTraining, BuildAvailability::Hidden);
        assert_eq!(
            map.ai_next_building(TribeId::Blue),
            Some(BuildingKind::SpyTraining),
            "only what it may build"
        );
    }

    #[test]
    fn a_hut_is_wanted_for_its_places_not_for_the_population_and_last() {
        let mut map = map_with_ai(TribeId::Blue);
        let at = |k: u16| (k * 512, 32 * 512);
        let add = |map: &mut GameMap, kind, x: u16| {
            map.add_building(crate::building::Building::new(
                kind,
                TribeId::Blue,
                at(x).0,
                at(x).1,
                0,
            ))
        };
        add(&mut map, BuildingKind::DrumTower, 36);
        for _ in 0..30 {
            map.spawn(TribeId::Blue, UnitKind::Brave, at(32));
        }
        let hut = Some(BuildingKind::Hut { size: 1 });
        assert_eq!(map.ai_next_building(TribeId::Blue), None, "0: never");
        map.ai_set_attr(TribeId::Blue, HOUSE_PLACES, 5);
        assert_eq!(map.ai_next_building(TribeId::Blue), hut, "the tower's 1");
        map.ai_set_attr(TribeId::Blue, InternalVar(1035), 1); // PREF_BOAT_HUTS
        assert_eq!(
            map.ai_next_building(TribeId::Blue),
            Some(BuildingKind::BoatHut),
            "huts last"
        );
        map.ai_set_attr(TribeId::Blue, InternalVar(1035), 0);
        let first = add(&mut map, BuildingKind::Hut { size: 1 }, 28);
        assert_eq!(map.ai_next_building(TribeId::Blue), hut, "4 of 5");
        let first = map.building_index(first).unwrap();
        map.buildings[first].used = 0;
        add(&mut map, BuildingKind::Hut { size: 1 }, 24);
        assert_eq!(
            map.ai_next_building(TribeId::Blue),
            None,
            "7 places with the plan's, however many people"
        );
    }

    #[test]
    fn no_more_sites_are_opened_than_max_buildings_on_go() {
        let mut map = map_with_ai(TribeId::Blue);
        map.ai_set_attr(TribeId::Blue, HOUSE_PLACES, 50);
        let sites = |m: &GameMap| {
            m.buildings
                .iter()
                .filter(|b| b.owner == TribeId::Blue)
                .count()
        };
        for _ in 0..40 {
            map.ai_construct_building(TribeId::Blue);
        }
        assert_eq!(sites(&map), 1);
        map.ai_set_attr(TribeId::Blue, MAX_BUILDINGS_ON_GO, 2);
        for _ in 0..40 {
            map.ai_construct_building(TribeId::Blue);
        }
        assert_eq!(sites(&map), 2);
    }

    #[test]
    fn a_computer_tribe_sends_braves_to_repair_a_building_that_lost_wood() {
        let mut map = map_with_ai(TribeId::Blue);
        let tower = map.add_building(crate::building::Building::new(
            BuildingKind::DrumTower,
            TribeId::Blue,
            36 * 512,
            32 * 512,
            0,
        ));
        let b = map.building_index(tower).unwrap();
        map.buildings[b].used -= 1;
        for _ in 0..2 {
            map.spawn(TribeId::Blue, UnitKind::Brave, (30 * 512, 30 * 512));
        }
        map.run(crate::time::Ticks::new(SWEEP_EVERY.period() + 1));
        assert!(
            map.units.iter().any(|u| u.work == Some(tower)),
            "a builder sent"
        );
        assert_eq!(
            map.buildings
                .iter()
                .filter(|b| b.kind == BuildingKind::DrumTower)
                .count(),
            1,
            "no second tower planned"
        );
    }

    #[test]
    fn a_computer_tribe_trains_towards_its_preferred_people_once_housed() {
        let mut map = map_with_ai(TribeId::Blue);
        map.ai_set_state(TribeId::Blue, state::CONSTRUCT_BUILDING, false); // isolate training from the construction category
        map.ai_set_attr(TribeId::Blue, InternalVar(1007), 20); // PREF_WARRIOR_PEOPLE
        map.terrain.set(40, 32, 100);
        let tower = map
            .place_building(
                TribeId::Blue,
                BuildingKind::WarriorTraining,
                (40 * 512, 32 * 512),
                0,
            )
            .unwrap();
        let b = map.building_index(tower).unwrap();
        map.buildings[b].flat = true;
        map.buildings[b].used = map.buildings[b].cost;
        for _ in 0..5 {
            map.spawn(TribeId::Blue, UnitKind::Brave, (32 * 512, 32 * 512));
        }
        for _ in 0..SWEEP_EVERY.period() as usize + 400 {
            map.tick();
        }
        assert!(
            map.units
                .iter()
                .any(|u| u.owner == TribeId::Blue && u.inside.is_some_and(|i| i.building == tower)),
            "a brave went in to train"
        );
    }

    #[test]
    fn task_15_posts_half_the_warriors_inside_the_settlement_area() {
        let mut map = map_with_ai(TribeId::Blue);
        map.ai_set_state(TribeId::Blue, state::CONSTRUCT_BUILDING, false);
        map.ai_set_state(TribeId::Blue, state::TRAIN_PEOPLE, false);
        map.ai_set_state(TribeId::Blue, state::DEFEND_BASE, true);
        map.ai_set_attr(TribeId::Blue, crate::ai_marker::USE_PREACHER_FOR_DEFENCE, 1);
        map.add_building(crate::building::Building::new(
            crate::building::BuildingKind::Hut { size: 1 },
            TribeId::Blue,
            30 * 512,
            30 * 512,
            0,
        ));
        for _ in 0..4 {
            map.spawn(TribeId::Blue, UnitKind::Warrior, (32 * 512, 32 * 512));
        }
        let posted = |m: &GameMap| {
            m.units
                .iter()
                .filter(|u| u.owner == TribeId::Blue && !u.queued_patrol().is_empty())
                .count()
        };
        map.run(crate::time::Ticks::new(SWEEP_EVERY.period() * 12));
        assert_eq!(posted(&map), 0, "its own state off");
        map.ai_set_state(TribeId::Blue, state::FIREWARRIOR_DEFEND, true);
        map.run(crate::time::Ticks::new(SWEEP_EVERY.period() * 24));
        assert_eq!(posted(&map), 2, "half of the four");
    }

    #[test]
    fn ai_attack_sends_fighters_at_the_target_tribes_shaman() {
        let mut map = map_with_ai(TribeId::Blue);
        map.ai_set_attr(TribeId::Blue, crate::ai_muster::DONT_GROUP_AT_DT, 1);
        let mut terrain = Heightmap::new(64);
        terrain.set(32, 32, 100);
        terrain.set(40, 32, 100);
        map.terrain = terrain;
        map.sites.push(crate::site::ReincarnationSite::at_cell(
            TribeId::Red,
            (40, 32),
            100,
        ));
        map.tribes = crate::tribes::Tribes::from_sites(&map.sites);
        let enemy_shaman = map
            .spawn(TribeId::Red, UnitKind::Shaman, (40 * 512, 32 * 512))
            .id;
        map.spawn(TribeId::Blue, UnitKind::Warrior, (32 * 512, 32 * 512));
        map.ai_attack(TribeId::Blue, TribeId::Red, 1, AttackGoal::Shaman, 999);
        let attacker = map
            .units
            .iter()
            .find(|u| u.owner == TribeId::Blue && u.kind == UnitKind::Warrior)
            .unwrap();
        assert!(
            matches!(attacker.action, crate::unit::Action::Attacking { target: Target::Unit(id), .. } if id == enemy_shaman),
            "{:?}",
            attacker.action
        );
    }

    #[test]
    fn ai_attack_does_nothing_without_auto_attack_or_max_attacks() {
        let mut map = map_with_ai(TribeId::Blue);
        map.sites.push(crate::site::ReincarnationSite::at_cell(
            TribeId::Red,
            (40, 32),
            100,
        ));
        map.tribes = crate::tribes::Tribes::from_sites(&map.sites);
        map.spawn(TribeId::Red, UnitKind::Shaman, (40 * 512, 32 * 512));
        map.spawn(TribeId::Blue, UnitKind::Warrior, (32 * 512, 32 * 512));
        map.ai_set_state(TribeId::Blue, state::AUTO_ATTACK, false);
        assert_eq!(
            map.ai_attack(TribeId::Blue, TribeId::Red, 5, AttackGoal::Shaman, 999),
            AttackResult::AtCap
        );
        assert!(
            map.units
                .iter()
                .all(|u| !matches!(u.action, crate::unit::Action::Attacking { .. })),
            "state off: nothing happens"
        );
        map.ai_set_state(TribeId::Blue, state::AUTO_ATTACK, true);
        map.ai_set_attr(TribeId::Blue, InternalVar(1025), 0);
        assert_eq!(
            map.ai_attack(TribeId::Blue, TribeId::Red, 5, AttackGoal::Shaman, 999),
            AttackResult::AtCap
        );
        assert!(
            map.units
                .iter()
                .all(|u| !matches!(u.action, crate::unit::Action::Attacking { .. })),
            "MAX_ATTACKS 0: nothing happens"
        );
        map.ai_set_attr(TribeId::Blue, InternalVar(1025), 1);
        assert_eq!(
            map.ai_attack(TribeId::Blue, TribeId::Yellow, 5, AttackGoal::Shaman, 999),
            AttackResult::NoTarget,
            "yellow has no shaman"
        );
    }

    #[test]
    fn ai_attack_withdraws_its_surviving_fighters_once_the_damage_threshold_is_dealt() {
        let mut map = map_with_ai(TribeId::Blue);
        map.ai_set_attr(TribeId::Blue, crate::ai_muster::DONT_GROUP_AT_DT, 1);
        let mut terrain = Heightmap::new(64);
        terrain.set(32, 32, 100);
        terrain.set(40, 32, 100);
        map.terrain = terrain;
        map.sites.push(crate::site::ReincarnationSite::at_cell(
            TribeId::Red,
            (40, 32),
            100,
        ));
        map.tribes = crate::tribes::Tribes::from_sites(&map.sites);
        map.spawn(TribeId::Red, UnitKind::Shaman, (40 * 512, 32 * 512));
        let attacker = map
            .spawn(TribeId::Blue, UnitKind::Warrior, (32 * 512, 32 * 512))
            .id;
        map.ai_attack(TribeId::Blue, TribeId::Red, 1, AttackGoal::Shaman, 1);
        assert!(
            matches!(
                map.unit(attacker).unwrap().action,
                crate::unit::Action::Attacking { .. }
            ),
            "sortie launched"
        );
        let brave = map
            .spawn(TribeId::Red, UnitKind::Brave, (36 * 512, 32 * 512))
            .id;
        let blow = |by| crate::event::WorldEvent::Damage {
            unit: brave,
            amount: u16::MAX,
            kind: crate::effect::DamageKind::Melee,
            from: Some(crate::tribes::Owner::Tribe(TribeId::Blue)),
            by,
        };
        map.apply_events(vec![blow(None)]);
        map.tend_ai_sorties();
        assert!(
            matches!(
                map.unit(attacker).unwrap().action,
                crate::unit::Action::Attacking { .. }
            ),
            "a kill by none of its fighters"
        );
        let brave = map
            .spawn(TribeId::Red, UnitKind::Brave, (36 * 512, 32 * 512))
            .id;
        map.apply_events(vec![crate::event::WorldEvent::Damage {
            unit: brave,
            amount: u16::MAX,
            kind: crate::effect::DamageKind::Melee,
            from: Some(crate::tribes::Owner::Tribe(TribeId::Blue)),
            by: Some(attacker),
        }]);
        map.tend_ai_sorties();
        assert!(
            !matches!(
                map.unit(attacker).unwrap().action,
                crate::unit::Action::Attacking { .. }
            ),
            "its fighter killed a brave: 1 >= 1, called home"
        );
    }

    #[test]
    fn a_running_attack_writes_its_later_code_to_its_variable() {
        let start = |damage| {
            let mut map = map_with_ai(TribeId::Blue);
            map.ai_set_attr(TribeId::Blue, crate::ai_muster::DONT_GROUP_AT_DT, 1);
            map.tribe_scripts
                .push(crate::ai_script::TribeScript::empty(TribeId::Blue));
            let i = map.ai_index(TribeId::Blue).unwrap();
            map.ai[i].attack_var = 7;
            map.sites.push(crate::site::ReincarnationSite::at_cell(
                TribeId::Red,
                (40, 32),
                100,
            ));
            map.tribes = crate::tribes::Tribes::from_sites(&map.sites);
            let shaman = map
                .spawn(TribeId::Red, UnitKind::Shaman, (40 * 512, 32 * 512))
                .id;
            let attacker = map
                .spawn(TribeId::Blue, UnitKind::Warrior, (32 * 512, 32 * 512))
                .id;
            map.ai_attack(TribeId::Blue, TribeId::Red, 1, AttackGoal::Shaman, damage);
            (map, shaman, attacker)
        };
        let var = |m: &GameMap| m.tribe_scripts[0].var(7);
        let (mut map, _, attacker) = start(1);
        map.ai_credit_kill(attacker, UnitKind::Brave);
        map.tend_ai_sorties();
        assert_eq!(var(&map), attack_code::RETREAT);
        let (mut map, shaman, _) = start(999);
        map.units.retain(|u| u.id != shaman);
        map.tend_ai_sorties();
        assert_eq!(var(&map), attack_code::ENDED, "its target gone");
        map.ai_report(TribeId::Blue, 7, attack_code::RETREAT);
        map.ai_report(TribeId::Blue, 7, attack_code::ENDED);
        assert_eq!(var(&map), attack_code::RETREAT, "an earlier code stays");
        let (mut map, _, attacker) = start(999);
        map.units.retain(|u| u.id != attacker);
        map.tend_ai_sorties();
        assert_eq!(var(&map), attack_code::NOBODY_LEFT);
    }

    #[test]
    fn a_sortie_goes_home_on_its_kill_score_not_on_building_wear() {
        let mut map = map_with_ai(TribeId::Blue);
        map.ai_set_attr(TribeId::Blue, crate::ai_muster::DONT_GROUP_AT_DT, 1);
        map.sites.push(crate::site::ReincarnationSite::at_cell(
            TribeId::Red,
            (40, 32),
            100,
        ));
        map.tribes = crate::tribes::Tribes::from_sites(&map.sites);
        let hut = map.add_building(crate::building::Building::new(
            BuildingKind::Hut { size: 1 },
            TribeId::Red,
            40 * 512 + 256,
            32 * 512 + 256,
            0,
        ));
        let attacker = map
            .spawn(TribeId::Blue, UnitKind::Warrior, (32 * 512, 32 * 512))
            .id;
        map.ai_attack(
            TribeId::Blue,
            TribeId::Red,
            1,
            AttackGoal::Building(None),
            3,
        );
        let attacking = |map: &GameMap| {
            matches!(
                map.unit(attacker).unwrap().action,
                crate::unit::Action::Attacking { .. } | crate::unit::Action::Hacking { .. }
            )
        };
        assert!(attacking(&map), "sortie launched");
        map.wear(hut, 1500);
        map.tend_ai_sorties();
        assert!(attacking(&map), "a building's wear scores nothing");
        map.ai_credit_kill(attacker, UnitKind::Warrior);
        map.tend_ai_sorties();
        assert!(attacking(&map), "a warrior: 2 of 3");
        map.ai_credit_kill(attacker, UnitKind::Brave);
        map.tend_ai_sorties();
        assert!(!attacking(&map), "3 of 3: called home");
        assert_eq!(
            [UnitKind::Wildman, UnitKind::Firewarrior, UnitKind::Shaman].map(kill_value),
            [0, 3, 5]
        );
    }

    #[test]
    fn ai_attack_fights_to_the_death_at_the_999_threshold() {
        let mut map = map_with_ai(TribeId::Blue);
        map.ai_set_attr(TribeId::Blue, crate::ai_muster::DONT_GROUP_AT_DT, 1);
        let mut terrain = Heightmap::new(64);
        terrain.set(32, 32, 100);
        terrain.set(40, 32, 100);
        map.terrain = terrain;
        map.sites.push(crate::site::ReincarnationSite::at_cell(
            TribeId::Red,
            (40, 32),
            100,
        ));
        map.tribes = crate::tribes::Tribes::from_sites(&map.sites);
        let enemy_shaman = map
            .spawn(TribeId::Red, UnitKind::Shaman, (40 * 512, 32 * 512))
            .id;
        let attacker = map
            .spawn(TribeId::Blue, UnitKind::Warrior, (32 * 512, 32 * 512))
            .id;
        map.ai_attack(TribeId::Blue, TribeId::Red, 1, AttackGoal::Shaman, 999);
        map.apply_events(vec![crate::event::WorldEvent::Damage {
            unit: enemy_shaman,
            amount: 900,
            kind: crate::effect::DamageKind::Melee,
            from: Some(crate::tribes::Owner::Tribe(TribeId::Blue)),
            by: None,
        }]);
        map.tend_ai_sorties();
        assert!(
            matches!(
                map.unit(attacker).unwrap().action,
                crate::unit::Action::Attacking { .. }
            ),
            "999 never withdraws"
        );
    }

    #[test]
    fn spell_entry_casts_once_enough_enemies_are_in_the_shamans_cast_range() {
        let mut map = map_with_ai(TribeId::Blue);
        map.spawn(TribeId::Blue, UnitKind::Shaman, (32 * 512, 32 * 512));
        map.sites.push(crate::site::ReincarnationSite::at_cell(
            TribeId::Red,
            (34, 32),
            100,
        ));
        map.tribes = crate::tribes::Tribes::from_sites(&map.sites);
        for i in 0..3 {
            map.spawn(
                TribeId::Red,
                UnitKind::Brave,
                ((34 * 512) as u16, (32 * 512 + i * 100) as u16),
            );
        }
        map.ai_set_spell_entry(
            TribeId::Blue,
            0,
            crate::spell_book::SpellKind::Blast,
            1,
            2,
            true,
        );
        let before = map.tribe_state[TribeId::Blue as usize]
            .spells
            .slot(crate::spell_book::SpellKind::Blast)
            .unwrap()
            .charges;
        for _ in 0..20 {
            map.tick();
        }
        let after = map.tribe_state[TribeId::Blue as usize]
            .spells
            .slot(crate::spell_book::SpellKind::Blast)
            .unwrap()
            .charges;
        assert!(after < before, "the shaman cast at the enemy concentration");
    }

    #[test]
    fn a_full_bucket_holds_back_the_spell_entrys_cast_and_casts_fill_it() {
        use crate::spell_book::SpellKind;
        let mut map = map_with_ai(TribeId::Blue);
        map.spawn(TribeId::Blue, UnitKind::Shaman, (32 * 512, 32 * 512));
        map.sites.push(crate::site::ReincarnationSite::at_cell(
            TribeId::Red,
            (34, 32),
            100,
        ));
        map.tribes = crate::tribes::Tribes::from_sites(&map.sites);
        map.spawn(TribeId::Red, UnitKind::Brave, (34 * 512, 32 * 512));
        map.ai_set_spell_entry(TribeId::Blue, 0, SpellKind::Blast, 1, 1, true);
        let b = map.ai_buckets_mut(TribeId::Blue).unwrap();
        b.set_usage(true);
        b.set_count(SpellKind::Blast, 100);
        let max = map.tribe_state[TribeId::Blue as usize]
            .spells
            .slot(SpellKind::Blast)
            .unwrap()
            .stats
            .max_charges;
        for _ in 0..max - 1 {
            map.ai_bucket_note_cast(TribeId::Blue, SpellKind::Blast);
        }
        for _ in 0..20 {
            map.tick();
        }
        assert_eq!(
            map.casts(TribeId::Blue, SpellKind::Blast),
            1,
            "one more fills it"
        );
        assert!(!map.ai_bucket_allows(TribeId::Blue, SpellKind::Blast));
        for _ in 0..40 {
            map.tick();
        }
        assert_eq!(
            map.casts(TribeId::Blue, SpellKind::Blast),
            1,
            "held back while full"
        );
    }

    #[test]
    fn spell_entry_does_nothing_below_its_min_people() {
        let mut map = map_with_ai(TribeId::Blue);
        map.spawn(TribeId::Blue, UnitKind::Shaman, (32 * 512, 32 * 512));
        map.sites.push(crate::site::ReincarnationSite::at_cell(
            TribeId::Red,
            (34, 32),
            100,
        ));
        map.tribes = crate::tribes::Tribes::from_sites(&map.sites);
        map.spawn(TribeId::Red, UnitKind::Brave, (34 * 512, 32 * 512));
        map.ai_set_spell_entry(
            TribeId::Blue,
            0,
            crate::spell_book::SpellKind::Blast,
            1,
            2,
            true,
        );
        let before = map.tribe_state[TribeId::Blue as usize]
            .spells
            .slot(crate::spell_book::SpellKind::Blast)
            .unwrap()
            .charges;
        for _ in 0..20 {
            map.tick();
        }
        let after = map.tribe_state[TribeId::Blue as usize]
            .spells
            .slot(crate::spell_book::SpellKind::Blast)
            .unwrap()
            .charges;
        assert!(
            after >= before,
            "only one enemy in range, min_people 2: no cast"
        );
    }

    #[test]
    fn an_idle_defender_goes_for_an_intruder_within_the_base_radius() {
        let mut map = map_with_ai(TribeId::Blue);
        let mut terrain = Heightmap::new(64);
        for dz in -10..=10 {
            for dx in -10..=10 {
                terrain.set(32 + dx, 32 + dz, 100);
            }
        }
        map.terrain = terrain;
        map.sites.push(crate::site::ReincarnationSite::at_cell(
            TribeId::Red,
            (36, 32),
            100,
        ));
        map.tribes = crate::tribes::Tribes::from_sites(&map.sites);
        let intruder = map
            .spawn(TribeId::Red, UnitKind::Warrior, (36 * 512, 32 * 512))
            .id;
        let defender = map
            .spawn(TribeId::Blue, UnitKind::Warrior, (32 * 512, 32 * 512))
            .id;
        for _ in 0..20 {
            map.tick();
        }
        assert!(
            matches!(map.unit(defender).unwrap().action, crate::unit::Action::Attacking { target: Target::Unit(id), .. } if id == intruder),
            "{:?}",
            map.unit(defender).unwrap().action
        );
    }

    #[test]
    fn a_defender_housed_in_a_hut_comes_out_to_fight_but_only_when_nobody_is_out() {
        let mut map = map_with_ai(TribeId::Blue);
        for dz in -14..=14 {
            for dx in -14..=14 {
                map.terrain.set(32 + dx, 32 + dz, 100);
            }
        }
        map.sites.push(crate::site::ReincarnationSite::at_cell(
            TribeId::Red,
            (44, 32),
            100,
        ));
        map.tribes = crate::tribes::Tribes::from_sites(&map.sites);
        let hut = map.add_building(Building::new(
            BuildingKind::Hut { size: 1 },
            TribeId::Blue,
            32 * 512,
            32 * 512,
            0,
        ));
        let (door, middle) = map.building(hut).map(|b| (b.door(), b.middle())).unwrap();
        let housed = map.spawn(TribeId::Blue, UnitKind::Warrior, middle).id;
        map.unit_mut(housed).unwrap().inside = Some(crate::unit::Inside {
            building: hut,
            door,
        });
        let outside = map
            .spawn(TribeId::Blue, UnitKind::Warrior, (32 * 512, 38 * 512))
            .id;
        let intruder = map
            .spawn(TribeId::Red, UnitKind::Warrior, (36 * 512, 32 * 512))
            .id;
        let goes = |map: &GameMap, id| map.unit(id).unwrap().attacks(Target::Unit(intruder));
        assert!(map.ai_defend_base(TribeId::Blue));
        assert!(goes(&map, outside) && !goes(&map, housed));
        assert!(map.ai_defend_base(TribeId::Blue));
        assert!(goes(&map, housed));
        assert!(map.unit(housed).unwrap().in_the_open(), "out by the door");
    }

    #[test]
    fn a_defender_on_foot_leaves_the_nearest_intruder_in_a_balloon_for_one_it_can_get_at() {
        let mut map = map_with_ai(TribeId::Blue);
        for dz in -14..=14 {
            for dx in -14..=14 {
                map.terrain.set(32 + dx, 32 + dz, 100);
            }
        }
        map.sites.push(crate::site::ReincarnationSite::at_cell(
            TribeId::Red,
            (44, 32),
            100,
        ));
        map.tribes = crate::tribes::Tribes::from_sites(&map.sites);
        let mut spawn = |tribe, kind, x: u16| map.spawn(tribe, kind, (x * 512, 34 * 512)).id;
        let warrior = spawn(TribeId::Blue, UnitKind::Warrior, 30);
        let flying = spawn(TribeId::Red, UnitKind::Warrior, 33);
        let walking = spawn(TribeId::Red, UnitKind::Warrior, 37);
        map.unit_mut(flying).unwrap().aboard = Some(crate::vehicle::VehicleId::from_raw(9999));
        assert_eq!(map.ai_intruder(TribeId::Blue), Some(flying));
        assert!(map.ai_defend_base(TribeId::Blue));
        let after = |map: &GameMap, u, t| map.unit(u).unwrap().attacks(Target::Unit(t));
        assert!(after(&map, warrior, walking));
        let thrower = map
            .spawn(TribeId::Blue, UnitKind::Firewarrior, (30 * 512, 30 * 512))
            .id;
        assert!(map.ai_defend_base(TribeId::Blue));
        assert!(after(&map, thrower, flying));
    }

    #[test]
    fn fighters_on_another_island_are_not_recruited_for_an_attack() {
        let mut map = map_with_ai(TribeId::Blue);
        for z in 22..42 {
            for x in 4..14 {
                map.terrain.set(x, z, 100);
            }
        }
        let mut warrior = |x: u16| {
            map.spawn(TribeId::Blue, UnitKind::Warrior, (x * 512, 34 * 512))
                .id
        };
        let (away, home) = (warrior(9), warrior(30));
        map.ai_note_site(TribeId::Blue, (34 * 512, 32 * 512));
        let recruits = |there| map.ai_attack_recruits(TribeId::Blue, 5, &[], there);
        assert_eq!(recruits(None), vec![home]);
        assert_eq!(recruits(Some((36 * 512, 30 * 512))), vec![home]);
        let mut both = recruits(Some((7 * 512, 30 * 512)));
        both.sort();
        assert_eq!(both, vec![away, home], "landed by the target");
    }
}
