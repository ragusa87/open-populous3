//! A computer tribe's own script (`cpscrNNN.dat`, docs/specs/ai-scripts.md), bridged to `GameMap`
//! through `pop3_ai_script::interp::Env`. `SET_REINCARNATION`/`SET_NO_BLUE_REINC`,
//! `FLYBY_CREATE_NEW..=FLYBY_START` (`ScriptEnv::on_flyby`), every `STATE_*` toggle, `SET_DRUM_TOWER_POS`/
//! `BUILD_DRUM_TOWER`/`DELAY_MAIN_DRUM_TOWER`/`BUILD_MAIN_DRUM_TOWER`, `TRAIN_PEOPLE_NOW`, `ATTACK`
//! (including its own `damage` withdraw threshold, `ai.rs`'s `Sortie`, and its `ATTACK_MARKER` case
//! through `GameMap::marker_cell`/`marker_pos`), `SET_SPELL_ENTRY`, the level-event
//! gifts (`GIVE_MANA_TO_PLAYER`/`GIVE_ONE_SHOT`/`GIVE_PLAYER_SPELL`/`REMOVE_PLAYER_THING`),
//! `TRIGGER_LEVEL_WON/LOST`, `SET_BUCKET_USAGE`/`SET_BUCKET_COUNT_FOR_SPELL` (`ai_bucket`), `DISABLE_USER_INPUTS`/`ENABLE_USER_INPUTS` (`GameMap::user_inputs_disabled`,
//! read by the client next to `active_flyby` and the reincarnation-site build ritual - `game-core` itself
//! never gates anything on it), `GIVE_UP_AND_SULK`'s confirmed force-success switch
//! (`ai::NativeAi::give_up_and_sulk`, read by `sermon::tend_sermons` to bypass the preacher-conversion
//! population cap - the wiki's "everyone retreats to guard the shaman" claim stays unconfirmed and
//! unmodelled), the timer trio and a handful of queries
//! (`I_HAVE_ONE_SHOT`/`NAV_CHECK`/`IS_SHAMAN_AVAILABLE_FOR_ATTACK`/`COUNT_ANGELS`/`IS_BUILDING_NEAR`/
//! `GET_HEIGHT_AT_POS`/`COUNT_PEOPLE_IN_MARKER`/`IS_SHAMAN_IN_AREA`/`COUNT_BLUE_IN_HOUSES`/`IS_PLAYER_IN_WORLD_VIEW`/
//! `COUNT_BLUE_WITH_BUILD_COMMAND`) and the messages (`CREATE_MSG_*`,
//! `SET_MSG_*`, `OPEN_DIALOG`, `CLEAR_ALL_MSG`, `AUTO_MESSAGES`: `crate::message`) have real
//! behaviour; every other `DO` command (guard groups, vehicles, camera/tutorial UI)
//! still reaches the bridge and is deliberately ignored (docs/todo/ai.md "Computer players (AI)"). A query
//! command returns its result instead (`Env::do_call`'s own `Option<i32>`): the interpreter writes it
//! into the script's own `var_field` user variable, since `Env` owns no variable storage itself.
//! `INT_ATTR_*` attributes round-trip through `crate::ai::NativeAi` (`write_attr`/`int_var`); any other
//! internal variable this bridge doesn't model game state for (`int_var`'s fallback) reads back as its
//! own numeric token id rather than 0 — a safe, never-colliding default for the many purely
//! identifier-like ones (`INT_WARRIOR`, `INT_TEMPLE`, `INT_NO_SPECIFIC_BUILDING`...), which is what lets
//! `do_call` below recover "which model/unit kind was named" from an already-resolved `Field::Const`
//! (the interpreter resolves every `Field` before `do_call` ever sees it, so a raw `InternalVar` is
//! never available there to match by name).

use crate::ai::AttackGoal;
use crate::ai_guard::GuardGroup;
use crate::build_book::BuildAvailability;
use crate::building::BuildingKind;
use crate::mana::Mana;
use crate::map::GameMap;
use crate::outcome::Reason;
use crate::script_ui::{PanelPage, Stamped};
use crate::spell_book::{Availability, SpellKind};
use crate::time::Tick;
use crate::tribes::TribeId;
use crate::unit::UnitKind;
use pop3_ai_script::ast::{self, Call, Script};
use pop3_ai_script::field::{Field, InternalVar};
use pop3_ai_script::interp::{Env, Interpreter, ResolvedFlyby};
use pop3_ai_script::raw::RawScript;
use pop3_ai_script::token::{
    Arg, AttackType, GuardType, OneShotType, TargetType, Team, VehicleType,
};
use pop3_format::header::TRIBES;
use std::path::Path;

/// Non-attribute internal variables `ScriptEnv` backs with real state (field.rs's `INTERNAL_VAR_NAMES`); the mana, costs
/// and other counts are in `stock`.
const INT_GAME_TURN: InternalVar = InternalVar(0);
const INT_MY_NUM_PEOPLE: InternalVar = InternalVar(1);
const INT_BLUE_PEOPLE: InternalVar = InternalVar(2);
const INT_RED_PEOPLE: InternalVar = InternalVar(3);
const INT_YELLOW_PEOPLE: InternalVar = InternalVar(4);
const INT_GREEN_PEOPLE: InternalVar = InternalVar(5);
const INT_MY_NUM_KILLED_BY_HUMAN: InternalVar = InternalVar(6);
const INT_RED_KILLED_BY_HUMAN: InternalVar = InternalVar(7);
const INT_YELLOW_KILLED_BY_HUMAN: InternalVar = InternalVar(8);
const INT_GREEN_KILLED_BY_HUMAN: InternalVar = InternalVar(9);
const INT_BLUE_KILLED_BY_ME: InternalVar = InternalVar(1176);
const INT_RED_KILLED_BY_ME: InternalVar = InternalVar(1177);
const INT_YELLOW_KILLED_BY_ME: InternalVar = InternalVar(1178);
const INT_GREEN_KILLED_BY_ME: InternalVar = InternalVar(1179);
const INT_MY_NUM_KILLED_BY_BLUE: InternalVar = InternalVar(1180);
const INT_MY_NUM_KILLED_BY_RED: InternalVar = InternalVar(1181);
const INT_MY_NUM_KILLED_BY_YELLOW: InternalVar = InternalVar(1182);
const INT_MY_NUM_KILLED_BY_GREEN: InternalVar = InternalVar(1183);

/// `INT_BLUE_PEOPLE`..`INT_GREEN_PEOPLE`: a specific colour's headcount, unlike `INT_MY_NUM_PEOPLE`
/// never relative to the reading script's own `owner`.
fn color_headcount(map: &GameMap, var: InternalVar) -> Option<i32> {
    let tribe = match var {
        INT_BLUE_PEOPLE => TribeId::Blue,
        INT_RED_PEOPLE => TribeId::Red,
        INT_YELLOW_PEOPLE => TribeId::Yellow,
        INT_GREEN_PEOPLE => TribeId::Green,
        _ => return None,
    };
    Some(map.headcount(tribe).total() as i32)
}

/// The `INT_*_KILLED_BY_*` family (field.rs's `INTERNAL_VAR_NAMES`): `GameMap::kills[killer][victim]`,
/// resolved against the reading script's own `owner` for whichever side a name leaves implicit ("me").
/// `_HUMAN` means "by/of blue" (tribes.rs: blue is always the human player) - `RED`/`YELLOW`/`GREEN`
/// `_KILLED_BY_HUMAN` name their victim outright rather than through `owner`, so unlike
/// `INT_MY_NUM_KILLED_BY_HUMAN` they read the same number from any script, not just that colour's own.
fn kill_count(map: &GameMap, owner: TribeId, var: InternalVar) -> Option<i32> {
    let (killer, victim) = match var {
        INT_MY_NUM_KILLED_BY_HUMAN => (TribeId::Blue, owner),
        INT_RED_KILLED_BY_HUMAN => (TribeId::Blue, TribeId::Red),
        INT_YELLOW_KILLED_BY_HUMAN => (TribeId::Blue, TribeId::Yellow),
        INT_GREEN_KILLED_BY_HUMAN => (TribeId::Blue, TribeId::Green),
        INT_BLUE_KILLED_BY_ME => (owner, TribeId::Blue),
        INT_RED_KILLED_BY_ME => (owner, TribeId::Red),
        INT_YELLOW_KILLED_BY_ME => (owner, TribeId::Yellow),
        INT_GREEN_KILLED_BY_ME => (owner, TribeId::Green),
        INT_MY_NUM_KILLED_BY_BLUE => (TribeId::Blue, owner),
        INT_MY_NUM_KILLED_BY_RED => (TribeId::Red, owner),
        INT_MY_NUM_KILLED_BY_YELLOW => (TribeId::Yellow, owner),
        INT_MY_NUM_KILLED_BY_GREEN => (TribeId::Green, owner),
        _ => return None,
    };
    Some(map.kills[killer.as_usize()][victim.as_usize()] as i32)
}

/// The tribe an `INT_<c>_BUILDING_*` / `INT_<c>_PERSON_*` block names: 0 this player, then blue, red, yellow,
/// green (ai-scripts.md "Internal variables").
fn counted_tribe(block: u16, owner: TribeId) -> Option<TribeId> {
    if block == 0 {
        Some(owner)
    } else {
        TribeId::from_u8(block as u8 - 1)
    }
}

/// `INT_<c>_BUILDING_<type>` (1066..1145, 16 types per tribe block): the tribe's buildings of that type, built
/// ones only unless a `PARTIAL_BUILDING_COUNT` came before (it lasts until one building count reads it, across
/// turns). The current object-editor slot and the second boat/airship huts count 0.
fn building_count(
    map: &GameMap,
    owner: TribeId,
    var: InternalVar,
    partial: &std::cell::Cell<bool>,
) -> Option<i32> {
    use crate::building::Stage;
    let i = var.0.checked_sub(1066).filter(|i| *i < 80)?;
    let tribe = counted_tribe(i / 16, owner)?;
    let kind = match i % 16 {
        0 => BuildingKind::Hut { size: 1 },
        1 => BuildingKind::Hut { size: 2 },
        2 => BuildingKind::Hut { size: 3 },
        3 => BuildingKind::DrumTower,
        4 => BuildingKind::Temple,
        5 => BuildingKind::SpyTraining,
        6 => BuildingKind::WarriorTraining,
        7 => BuildingKind::FirewarriorTraining,
        8 => BuildingKind::Reconversion,
        9 => BuildingKind::WallPiece,
        10 => BuildingKind::Gate,
        12 => BuildingKind::BoatHut,
        14 => BuildingKind::AirshipHut,
        _ => return Some(0),
    };
    let partial = partial.replace(false);
    Some(
        map.buildings
            .iter()
            .filter(|b| {
                b.owner == tribe && b.kind == kind && (partial || b.stage() == Stage::Built)
            })
            .count() as i32,
    )
}

/// `INT_<c>_PERSON_<type>` (1146..1175, 6 types per tribe block: brave, warrior, preacher, spy, firewarrior,
/// shaman): the tribe's living people of that kind.
fn person_count(map: &GameMap, owner: TribeId, var: InternalVar) -> Option<i32> {
    let i = var.0.checked_sub(1146).filter(|i| *i < 30)?;
    let tribe = counted_tribe(i / 6, owner)?;
    let kind = [
        UnitKind::Brave,
        UnitKind::Warrior,
        UnitKind::Preacher,
        UnitKind::Spy,
        UnitKind::Firewarrior,
        UnitKind::Shaman,
    ][(i % 6) as usize];
    Some(
        map.units
            .iter()
            .filter(|u| u.owner == tribe && u.kind == kind && u.is_alive() && !u.statuses.ghost)
            .count() as i32,
    )
}

/// What a tribe has to spend: `INT_WILD_PEOPLE`; `INT_<colour>_MANA` and `INT_MY_MANA`, the bank as the last turn's
/// distribution left it, 0 for a human (rev/ai.md "INT_MY_MANA and the spell costs in a script" [exe]);
/// `INT_M_SPELL_<x>_COST`, `INT_<c>_VEHICLE_*`, `INT_CP_FREE_ENTRIES` and `INT_NUM_SHAMEN_DEFENDERS`.
fn stock(map: &GameMap, owner: TribeId, var: InternalVar) -> Option<i32> {
    use crate::vehicle::VehicleKind;
    let mana = |tribe: TribeId| {
        map.tribe_state
            .get(tribe.as_usize())
            .map_or(0, |t| t.mana.bank.0.min(i32::MAX as u32) as i32)
    };
    Some(match var.0 {
        10 => map
            .units
            .iter()
            .filter(|u| u.kind == UnitKind::Wildman && u.is_alive())
            .count() as i32,
        11..=14 => mana(TribeId::from_u8((var.0 - 11) as u8)?),
        1048 => mana(owner),
        // The costs come in the order of the spells' own names, 1184 on (burn, not castable, first).
        1049..=1065 => spell_cost(map, owner, 1184 + var.0 - 1049),
        1242 => spell_cost(map, owner, 1243),
        1226..=1235 => {
            let i = var.0 - 1226;
            let tribe = counted_tribe(i / 2, owner)?;
            let kind = [VehicleKind::Boat, VehicleKind::Balloon][(i % 2) as usize];
            map.vehicles
                .iter()
                .filter(|(_, v)| v.owner == tribe && v.kind == kind)
                .count() as i32
        }
        1236 => map.ai_free_entries(owner),
        1238 => map
            .units
            .iter()
            .filter(|u| {
                u.owner == owner && matches!(u.action, crate::unit::Action::Guarding { .. })
            })
            .count() as i32,
        _ => return None,
    })
}

/// The mana the spell script code `code` costs `owner`, whether it has it or not; burn, which nothing casts, 1.2 of a
/// Blast (12 000 to 10 000, rev/spell-effects.md "Per spell" [exe]).
fn spell_cost(map: &GameMap, owner: TribeId, code: u16) -> i32 {
    if code == 1184 {
        return (spell_cost(map, owner, 1185) as i64 * 6 / 5) as i32;
    }
    spell_kind_from_model(Field::Const(code as i32))
        .and_then(|kind| map.tribe_state.get(owner.as_usize())?.spells.slot(kind))
        .map_or(0, |s| s.stats.cost.min(i32::MAX as u32) as i32)
}

/// `COUNT_BLUE_IN_HOUSES`: the human's followers resting in a built hut (`headcount::State::Housed`, the Stats
/// tab's row).
fn blue_in_houses(map: &GameMap) -> i32 {
    map.units_in(TribeId::Blue, crate::headcount::State::Housed, None)
        .count() as i32
}

/// `COUNT_BLUE_WITH_BUILD_COMMAND`: the human's people assigned to a building still to build or being taken
/// apart (`Unit::work`); a vehicle hut's crew works on a built one and is not counted [guess: what the original
/// counts is not traced].
fn blue_with_build_command(map: &GameMap) -> i32 {
    map.units
        .iter()
        .filter(|u| u.owner == TribeId::Blue && u.is_alive())
        .filter(|u| {
            u.work
                .and_then(|b| map.building(b))
                .is_some_and(|b| b.stage() != crate::building::Stage::Built)
        })
        .count() as i32
}

/// `COUNT_BLUE_SHAPES`: blue's building plans whose building does not exist yet (rev/levels.md "Campaign progress and
/// the tutorial flag" [exe]).
fn blue_shapes(map: &GameMap) -> i32 {
    use crate::building::Stage;
    map.buildings
        .iter()
        .filter(|b| b.owner == TribeId::Blue && b.stage() == Stage::Blueprint)
        .count() as i32
}

/// `GET_NUM_ONE_OFF_SPELLS`: the one-shot charges of `kind` the tribe holds (ai-scripts.md "Attacks and spells").
fn one_shots_held(map: &GameMap, tribe: TribeId, kind: SpellKind) -> i32 {
    match map
        .tribe_state
        .get(tribe as usize)
        .map(|t| &t.spells)
        .and_then(|b| b.slot(kind))
        .map(|s| s.availability)
    {
        Some(Availability::Provided { shots }) => shots as i32,
        _ => 0,
    }
}

/// What the scripts did this turn that the tick carries on: the ground they reshaped, the people they took off.
pub(crate) struct ScriptTurn {
    pub dirty: Vec<crate::terrain::DirtyRect>,
    pub vanished: Vec<crate::unit::UnitId>,
}

/// `KILL_TEAM_IN_AREA`: the people out in the open within `radius` cells of `at`, any tribe's followers and
/// shamans (not wildmen, not angels).
fn people_in_area(map: &GameMap, at: (u16, u16), radius: i32) -> Vec<crate::unit::UnitId> {
    let r = radius.max(0) as i64 * pop3_format::WORLD_UNITS_PER_CELL as i64;
    map.units
        .iter()
        .filter(|u| u.is_alive() && u.in_the_open() && u.owner.tribe().is_some())
        .filter(|u| u.kind == UnitKind::Shaman || UnitKind::FOLLOWERS.contains(&u.kind))
        .filter(|u| crate::map::torus_dist2(at, (u.x, u.z)) <= r * r)
        .map(|u| u.id)
        .collect()
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub(crate) struct TribeScript {
    pub owner: TribeId,
    script: Script,
    interp: Interpreter,
    /// `PARTIAL_BUILDING_COUNT` given and not read yet.
    #[serde(default)]
    partial: bool,
}

impl TribeScript {
    /// Sets the script's user variable `$var` (the tutorial's dev shortcut, `tutorial.rs`).
    pub(crate) fn set_var(&mut self, var: usize, value: i32) {
        if let Some(v) = self.interp.user_vars.get_mut(var) {
            *v = value;
        }
    }

    pub(crate) fn var(&self, var: usize) -> i32 {
        self.interp.user_vars.get(var).copied().unwrap_or(0)
    }

    #[cfg(test)]
    pub(crate) fn empty(owner: TribeId) -> Self {
        TribeScript {
            owner,
            script: Script {
                version: 12,
                block: ast::Block(Vec::new()),
            },
            interp: Interpreter::new(),
            partial: false,
        }
    }
}

/// A flyby playing or just finished (`GameMap::active_flyby`): `start`/`interrupted_at` are ticks, so
/// every peer agrees on exactly when it started and (if cancelled) when. The client reads this to pose
/// its own camera and show the "Flyby"/"Cancelled flyby" banner — `game-core` never touches a camera.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ActiveFlyby {
    pub flyby: ResolvedFlyby,
    pub start: Tick,
    pub interrupted_at: Option<Tick>,
}

/// Loads and parses each computer tribe's assigned script, next to `dat` (same directory as the
/// level, like `constant.dat`). A tribe with no script (`ai_scripts[owner] == 0`), a missing file, or
/// one that doesn't parse is silently skipped — not fatal to loading the level, same forgiving spirit
/// as `GameMap::load_original`'s own `Constants::load`.
pub(crate) fn load_tribe_scripts(dat: &Path, ai_scripts: [u8; TRIBES]) -> Vec<TribeScript> {
    ai_scripts
        .iter()
        .enumerate()
        .filter_map(|(owner, &n)| {
            if n == 0 {
                return None;
            }
            let path = dat.with_file_name(format!("cpscr{n:03}.dat"));
            let data = std::fs::read(path).ok()?;
            let raw = RawScript::parse(&data).ok()?;
            let script = ast::parse(&raw).ok()?;
            Some(TribeScript {
                owner: TribeId::from_u8(owner as u8)?,
                script,
                interp: Interpreter::new(),
                partial: false,
            })
        })
        .collect()
}

/// Each computer tribe's `cpatrNNN.dat`, numbered as its script (rev/economy.md "Where each tribe's starting spell
/// record comes from" [exe]); a missing or bad file is left out.
pub(crate) fn load_cpatrs(
    dat: &Path,
    ai_scripts: [u8; TRIBES],
) -> Vec<(TribeId, pop3_ai_script::cpatr::ComputerPlayerAttrs)> {
    ai_scripts
        .iter()
        .enumerate()
        .filter(|&(_, &n)| n != 0)
        .filter_map(|(owner, &n)| {
            let data = std::fs::read(dat.with_file_name(format!("cpatr{n:03}.dat"))).ok()?;
            let attrs = pop3_ai_script::cpatr::ComputerPlayerAttrs::parse(&data).ok()?;
            Some((TribeId::from_u8(owner as u8)?, attrs))
        })
        .collect()
}

/// Bridges one tribe's `Interpreter` to the map it's deciding for.
struct ScriptEnv<'a> {
    map: &'a mut GameMap,
    owner: TribeId,
    /// `PARTIAL_BUILDING_COUNT` given: the next building count read takes unfinished and damaged ones in
    /// (`TribeScript::partial` between turns).
    partial: std::cell::Cell<bool>,
    /// The ground its commands reshaped (`TRIGGER_THING`'s gifts).
    dirty: Vec<crate::terrain::DirtyRect>,
    /// People `KILL_TEAM_IN_AREA` took off the map, removed with the turn's other gone units.
    vanished: Vec<crate::unit::UnitId>,
}

impl ScriptEnv<'_> {
    /// The centre of the marker a command's first argument names, in world units.
    fn marker_centre(&self, args: &[Arg]) -> Option<(u16, u16)> {
        let Some(&Arg::Field(marker)) = args.first() else {
            return None;
        };
        self.marker_centre_of(field_i32(marker))
    }

    /// The centre of marker `marker`'s cell, in world units.
    fn marker_centre_of(&self, marker: i32) -> Option<(u16, u16)> {
        let half = pop3_format::WORLD_UNITS_PER_CELL as u16 / 2;
        self.map
            .marker_pos(marker)
            .map(|(x, z)| (x.wrapping_add(half), z.wrapping_add(half)))
    }
}

impl Env for ScriptEnv<'_> {
    fn int_var(&self, var: InternalVar) -> i32 {
        if var == INT_GAME_TURN {
            self.map.now.to_wire() as i32
        } else if var == INT_MY_NUM_PEOPLE {
            self.map.headcount(self.owner).total() as i32
        } else if let Some(n) = color_headcount(self.map, var) {
            n
        } else if let Some(n) = kill_count(self.map, self.owner, var) {
            n
        } else if let Some(n) = building_count(self.map, self.owner, var, &self.partial) {
            n
        } else if let Some(n) = person_count(self.map, self.owner, var) {
            n
        } else if let Some(n) = stock(self.map, self.owner, var) {
            n
        } else if var.is_attribute() {
            self.map.ai_attr(self.owner, var)
        } else {
            // Not modelled as live game state here (docs/todo/ai.md "Computer players (AI)"): the token's own
            // numeric id, not 0 — see the module doc for why that matters for `do_call` below.
            var.0 as i32
        }
    }

    fn write_attr(&mut self, var: InternalVar, value: i32) {
        // An attribute is a byte (rev/ai.md "INT_MY_MANA and the spell costs in a script" [exe]).
        self.map.ai_set_attr(self.owner, var, value & 0xFF);
    }

    fn random_100(&mut self) -> i32 {
        (self.map.rng.next_u32() % 100) as i32
    }

    fn do_call(&mut self, call: &Call) -> Option<i32> {
        let name = call.id.name();
        if name == "STATE_SPELL_DEFENCE" {
            if let [Arg::Field(x), Arg::Field(z), Arg::OnOff(on)] = call.args[..] {
                self.map
                    .ai_set_spell_defence(self.owner, field_pos(x, z), on);
            }
            return None;
        }
        if let Some(bit) = crate::ai::state::bit_for(name) {
            if let Some(Arg::OnOff(on)) = call.args.first() {
                self.map.ai_set_state(self.owner, bit, *on);
            }
            return None;
        }
        match name {
            "SET_REINCARNATION" => {
                if let Some(Arg::OnOff(on)) = call.args.first() {
                    let event = if *on {
                        crate::event::WorldEvent::RestoreSite { tribe: self.owner }
                    } else {
                        crate::event::WorldEvent::RemoveSite { tribe: self.owner }
                    };
                    self.map.apply_events(vec![event]);
                }
                None
            }
            "DISABLE_USER_INPUTS" | "ENABLE_USER_INPUTS" => {
                if !self.map.messages.script_off {
                    self.map.user_inputs_disabled = name == "DISABLE_USER_INPUTS";
                }
                None
            }
            "GIVE_UP_AND_SULK" => {
                if let Some(Arg::OnOff(on)) = call.args.first() {
                    self.map.ai_set_give_up_and_sulk(self.owner, *on);
                }
                None
            }
            "CALL_TO_ARMS" => {
                self.map.call_to_arms(self.owner);
                None
            }
            "SET_NO_BLUE_REINC" => {
                // The human player's equivalent of `SET_REINCARNATION OFF`: one-way, always targets
                // blue (owner 0) regardless of which computer tribe's script calls it (ai-scripts.md
                // "this AI gets a reincarnation site at the start. SET_NO_BLUE_REINC is the human
                // equivalent").
                self.map
                    .apply_events(vec![crate::event::WorldEvent::RemoveSite {
                        tribe: TribeId::Blue,
                    }]);
                None
            }
            "SET_DRUM_TOWER_POS" => {
                if let [Arg::Field(x), Arg::Field(z)] = call.args[..] {
                    self.map.ai_set_drum_tower_pos(self.owner, field_pos(x, z));
                }
                None
            }
            "BUILD_DRUM_TOWER" => {
                if let [Arg::Field(x), Arg::Field(z)] = call.args[..] {
                    self.map
                        .ai_build_at(self.owner, BuildingKind::DrumTower, field_pos(x, z));
                }
                None
            }
            "SET_BUILDING_DIRECTION" => {
                if let [Arg::Field(d)] = call.args[..] {
                    self.map.ai_set_building_direction(self.owner, field_i32(d));
                }
                None
            }
            "SET_DEFENCE_RADIUS" => {
                if let [Arg::Field(r)] = call.args[..] {
                    self.map.ai_set_defence_radius(self.owner, field_i32(r));
                }
                None
            }
            "DELAY_MAIN_DRUM_TOWER" => {
                self.map.ai_set_delay_main_drum_tower(self.owner, true);
                None
            }
            "BUILD_MAIN_DRUM_TOWER" => {
                self.map.ai_set_delay_main_drum_tower(self.owner, false);
                None
            }
            "TRAIN_PEOPLE_NOW" => {
                if let [Arg::Field(n), Arg::Field(model)] = call.args[..]
                    && let Some(kind) = unit_kind_from_model(model)
                {
                    self.map
                        .ai_train_now(self.owner, kind, field_i32(n).max(0) as usize);
                }
                None
            }
            "ATTACK" => {
                if let (
                    Some(Arg::Team(team)),
                    Some(Arg::Field(count)),
                    Some(Arg::TargetType(target_type)),
                    Some(Arg::Field(model)),
                    Some(Arg::Field(damage)),
                ) = (
                    call.args.first(),
                    call.args.get(1),
                    call.args.get(2),
                    call.args.get(3),
                    call.args.get(4),
                ) {
                    let goal = attack_goal(*target_type, *model);
                    let regroup = match call.args.get(10) {
                        Some(Arg::Field(m1)) => self.marker_centre_of(field_i32(*m1)),
                        _ => None,
                    };
                    let voyage = match (call.args.get(8), call.args.get(9)) {
                        (Some(Arg::AttackType(kind)), bring_back) => {
                            let back =
                                matches!(bring_back, Some(Arg::Field(f)) if field_i32(*f) != 0);
                            match kind {
                                AttackType::ByBoat => {
                                    Some((crate::vehicle::VehicleKind::Boat, back))
                                }
                                AttackType::ByBalloon => {
                                    Some((crate::vehicle::VehicleKind::Balloon, back))
                                }
                                AttackType::Normal => None,
                            }
                        }
                        _ => None,
                    };
                    let result = self.map.ai_attack_via(
                        self.owner,
                        team_owner(*team),
                        field_i32(*count),
                        goal,
                        field_i32(*damage),
                        regroup,
                        voyage,
                    );
                    return Some(result as i32);
                }
                None
            }
            "SET_SPELL_ENTRY" => {
                if let [
                    Arg::Field(entry),
                    Arg::Field(spell),
                    Arg::Field(_mana),
                    Arg::Field(frequency),
                    Arg::Field(min_people),
                    Arg::Field(base),
                ] = call.args[..]
                    && let Some(kind) = spell_kind_from_model(spell)
                {
                    self.map.ai_set_spell_entry(
                        self.owner,
                        field_i32(entry).max(0) as usize,
                        kind,
                        field_i32(frequency),
                        field_i32(min_people),
                        field_i32(base) != 0,
                    );
                }
                None
            }
            "GIVE_MANA_TO_PLAYER" => {
                if let (Some(Arg::Team(team)), Some(Arg::Field(n))) =
                    (call.args.first(), call.args.get(1))
                {
                    let player = team_owner(*team);
                    if let Some(pool) = self
                        .map
                        .tribe_state
                        .get_mut(player as usize)
                        .map(|t| &mut t.mana)
                    {
                        pool.add(Mana(field_i32(*n).max(0) as u32));
                    }
                }
                None
            }
            "GIVE_ONE_SHOT" => {
                if let (Some(Arg::Field(spell)), Some(Arg::Team(team))) =
                    (call.args.first(), call.args.get(1))
                    && let Some(kind) = spell_kind_from_model(*spell)
                {
                    let player = team_owner(*team);
                    if let Some(book) = self
                        .map
                        .tribe_state
                        .get_mut(player as usize)
                        .map(|t| &mut t.spells)
                    {
                        book.one_more_shot(kind);
                    }
                }
                None
            }
            "GIVE_PLAYER_SPELL" => {
                if let (Some(Arg::Team(team)), Some(Arg::Field(spell))) =
                    (call.args.first(), call.args.get(1))
                    && let Some(kind) = spell_kind_from_model(*spell)
                {
                    let player = team_owner(*team);
                    if let Some(book) = self
                        .map
                        .tribe_state
                        .get_mut(player as usize)
                        .map(|t| &mut t.spells)
                    {
                        book.set(kind, Availability::Known);
                    }
                }
                None
            }
            "REMOVE_PLAYER_THING" => {
                if let (Some(Arg::Team(team)), Some(Arg::Field(model))) =
                    (call.args.first(), call.args.get(1))
                {
                    let player = team_owner(*team);
                    if let Some(kind) = spell_kind_from_model(*model) {
                        if let Some(book) = self
                            .map
                            .tribe_state
                            .get_mut(player as usize)
                            .map(|t| &mut t.spells)
                        {
                            book.set(kind, Availability::Hidden);
                        }
                    } else if let Some(kind) = building_kind_from_model(*model)
                        && let Some(book) = self
                            .map
                            .tribe_state
                            .get_mut(player as usize)
                            .map(|t| &mut t.buildings)
                    {
                        book.set(kind, BuildAvailability::Hidden);
                    }
                }
                None
            }
            "TRIGGER_LEVEL_WON" => {
                // The level's campaign outcome, not an elimination: the human player wins
                // (ai-scripts.md "Level events"). Our own reading of "ends the level" as "declares it",
                // not traced against the exe.
                self.map
                    .declare_outcome(Some(TribeId::Blue), Reason::Scripted);
                None
            }
            "TRIGGER_LEVEL_LOST" => {
                // The mirror case: the human loses, so this script's own tribe is left "the winner"
                // (`Outcome::winner`'s own meaning) — our own reading, same caveat as above.
                self.map.declare_outcome(Some(self.owner), Reason::Scripted);
                None
            }
            "SET_TIMER_GOING" => {
                if let Some(Arg::Field(seconds)) = call.args.first() {
                    self.map.ai_set_timer(self.owner, field_i32(*seconds));
                }
                None
            }
            "REMOVE_TIMER" => {
                self.map.ai_remove_timer(self.owner);
                None
            }
            "HAS_TIMER_REACHED_ZERO" => Some(self.map.ai_timer_reached_zero(self.owner) as i32),
            "I_HAVE_ONE_SHOT" => match call.args.first() {
                Some(Arg::OneShotType(OneShotType::Spell)) => {
                    let has = if let Some(Arg::Field(spell)) = call.args.get(1)
                        && let Some(kind) = spell_kind_from_model(*spell)
                    {
                        one_shots_held(self.map, self.owner, kind) > 0
                    } else {
                        false
                    };
                    Some(has as i32)
                }
                Some(Arg::OneShotType(OneShotType::Building)) => {
                    let has = if let Some(Arg::Field(model)) = call.args.get(1)
                        && let Some(kind) = building_kind_from_model(*model)
                    {
                        self.map
                            .tribe_state
                            .get(self.owner.as_usize())
                            .is_some_and(|t| t.buildings.holds_once(kind))
                    } else {
                        false
                    };
                    Some(has as i32)
                }
                _ => Some(0),
            },
            "NAV_CHECK" => {
                let nav = if let (
                    Some(Arg::Team(team)),
                    Some(Arg::TargetType(target_type)),
                    Some(Arg::Field(model)),
                    Some(Arg::Field(remember)),
                ) = (
                    call.args.first(),
                    call.args.get(1),
                    call.args.get(2),
                    call.args.get(3),
                ) {
                    let goal = attack_goal(*target_type, *model);
                    self.map.ai_nav_check(
                        self.owner,
                        team_owner(*team),
                        goal,
                        field_i32(*remember) != 0,
                    )
                } else {
                    crate::ai_nav::Nav::Nothing
                };
                Some(nav as i32)
            }
            "IS_SHAMAN_AVAILABLE_FOR_ATTACK" => {
                let available = self
                    .map
                    .shaman_of(self.owner)
                    .is_some_and(crate::unit::Unit::is_alive)
                    && !self.map.shaman_locked(self.owner);
                Some(available as i32)
            }
            "COUNT_ANGELS" => {
                let team = call.args.first().and_then(|a| {
                    if let Arg::Team(t) = a {
                        Some(team_owner(*t))
                    } else {
                        None
                    }
                });
                let count = self
                    .map
                    .units
                    .iter()
                    .filter(|u| {
                        u.kind == UnitKind::AngelOfDeath
                            && u.is_alive()
                            && team.is_none_or(|t| u.owner == t)
                    })
                    .count();
                Some(count as i32)
            }
            "SET_MARKER_ENTRY" => {
                let v = fields(&call.args);
                if let [entry, m1, m2, b, w, f, p] = v[..]
                    && let Some(g) = self.map.ai_guards_mut(self.owner)
                {
                    g.set_entry(entry, GuardGroup::new(m1, m2, [b, w, f, p]));
                }
                None
            }
            "MARKER_ENTRIES" => {
                if let Ok(entries) = <[i32; 4]>::try_from(fields(&call.args))
                    && let Some(g) = self.map.ai_guards_mut(self.owner)
                {
                    g.activate(entries);
                }
                None
            }
            "ONLY_STAND_AT_MARKERS" => {
                if let Some(g) = self.map.ai_guards_mut(self.owner) {
                    g.only_stand();
                }
                None
            }
            "GUARD_AT_MARKER" | "GUARD_BETWEEN_MARKERS" => {
                let v = fields(&call.args);
                let group = match v[..] {
                    [m, b, w, f, p] => Some(GuardGroup::new(m, -1, [b, w, f, p])),
                    [m1, m2, b, w, f, p] => Some(GuardGroup::new(m1, m2, [b, w, f, p])),
                    _ => None,
                };
                let ghosts = call.args.contains(&Arg::GuardType(GuardType::WithGhosts));
                if let Some(group) = group.map(|g| GuardGroup { ghosts, ..g })
                    && let Some(g) = self.map.ai_guards_mut(self.owner)
                {
                    g.guard(group);
                }
                None
            }
            "CLEAR_GUARDING_FROM" => {
                if let Ok(entries) = <[i32; 4]>::try_from(fields(&call.args)) {
                    self.map.ai_clear_guarding(self.owner, entries);
                }
                None
            }
            "IS_PRISON_ON_LEVEL" => Some(self.map.prison_on_level() as i32),
            "IS_PLAYER_IN_WORLD_VIEW" => Some(self.map.world_view[TribeId::Blue as usize] as i32),
            "COUNT_BLUE_IN_HOUSES" => Some(blue_in_houses(self.map)),
            "COUNT_BLUE_WITH_BUILD_COMMAND" => Some(blue_with_build_command(self.map)),
            "COUNT_BLUE_SHAPES" => Some(blue_shapes(self.map)),
            "TARGET_FIREWARRIORS"
            | "DONT_TARGET_FIREWARRIORS"
            | "TARGET_BLUE_SHAMAN"
            | "DONT_TARGET_BLUE_SHAMAN"
            | "TARGET_BLUE_DRUM_TOWERS"
            | "DONT_TARGET_BLUE_DRUM_TOWERS" => {
                use crate::ai::target;
                let bit = match name.trim_start_matches("DONT_") {
                    "TARGET_FIREWARRIORS" => target::FIREWARRIORS,
                    "TARGET_BLUE_SHAMAN" => target::SHAMAN,
                    _ => target::DRUM_TOWERS,
                };
                self.map
                    .ai_set_target(self.owner, bit, !name.starts_with("DONT_"));
                None
            }
            "TARGET_PLAYER_DT_AND_S" => {
                if let Some(Arg::Team(team)) = call.args.first() {
                    self.map.ai_set_target_tribe(self.owner, team_owner(*team));
                }
                None
            }
            "DEFEND_SHAMEN" => {
                if let [Arg::Field(n)] = call.args[..] {
                    self.map.ai_defend_shaman(self.owner, field_i32(n));
                }
                None
            }
            "SEND_SHAMEN_DEFENDERS_HOME" => {
                self.map.ai_send_shaman_defenders_home(self.owner);
                None
            }
            "SET_BASE_MARKER" => {
                if let [Arg::Field(m)] = call.args[..] {
                    self.map.ai_set_base_marker(self.owner, Some(field_i32(m)));
                }
                None
            }
            "RESET_BASE_MARKER" => {
                self.map.ai_set_base_marker(self.owner, None);
                None
            }
            "SET_BASE_RADIUS" => {
                if let [Arg::Field(r)] = call.args[..] {
                    self.map.ai_set_base_radius(self.owner, field_i32(r));
                }
                None
            }
            "SPELL_ATTACK" => {
                if let [Arg::Field(spell), Arg::Field(marker), ..] = call.args[..]
                    && let Some(kind) = spell_kind_from_model(spell)
                    && let Some(at) = self.map.marker_pos(field_i32(marker))
                {
                    self.map.ai_spell_attack(self.owner, kind, at);
                }
                None
            }
            "CONVERT_AT_MARKER" => {
                if let Some(at) = self.marker_centre(&call.args) {
                    self.map.ai_convert_at(self.owner, at);
                }
                None
            }
            "PREACH_AT_MARKER" => {
                if let Some(at) = self.marker_centre(&call.args) {
                    self.map.ai_preach_at(self.owner, at);
                }
                None
            }
            "SEND_ALL_PEOPLE_TO_MARKER" => {
                if let Some(at) = self.marker_centre(&call.args) {
                    self.map.ai_send_all_to(self.owner, at);
                }
                None
            }
            "GET_SPELLS_CAST" => {
                let casts = if let (Some(Arg::Team(team)), Some(Arg::Field(spell))) =
                    (call.args.first(), call.args.get(1))
                    && let Some(kind) = spell_kind_from_model(*spell)
                {
                    self.map.casts(team_owner(*team), kind) as i32
                } else {
                    0
                };
                Some(casts)
            }
            "GET_NUM_ONE_OFF_SPELLS" => {
                let held = if let (Some(Arg::Team(team)), Some(Arg::Field(spell))) =
                    (call.args.first(), call.args.get(1))
                    && let Some(kind) = spell_kind_from_model(*spell)
                {
                    one_shots_held(self.map, team_owner(*team), kind)
                } else {
                    0
                };
                Some(held)
            }
            "GET_HEIGHT_AT_POS" => {
                let height = match call.args.first() {
                    // An unresolved marker (out-of-range index, or a headerless generated map/sandbox)
                    // reads as sea level - our own guess at a safe default (ai-scripts.md doesn't say).
                    Some(Arg::Field(marker)) => self
                        .map
                        .marker_cell(field_i32(*marker))
                        .map_or(0, |(x, z)| self.map.terrain.get(x as i32, z as i32) as i32),
                    _ => 0,
                };
                Some(height)
            }
            "COUNT_PEOPLE_IN_MARKER" => {
                if let (
                    Some(Arg::TeamWild(team_wild)),
                    Some(Arg::Field(marker)),
                    Some(Arg::Field(radius)),
                ) = (call.args.first(), call.args.get(1), call.args.get(2))
                {
                    let count = self.map.marker_pos(field_i32(*marker)).map_or(0, |at| {
                        let r = (field_i32(*radius).max(0) as i64)
                            * pop3_format::WORLD_UNITS_PER_CELL as i64;
                        self.map
                            .units
                            .iter()
                            .filter(|u| {
                                u.is_alive()
                                    && matches_team_wild(*team_wild, u)
                                    && crate::map::torus_dist2(at, (u.x, u.z)) <= r * r
                            })
                            .count()
                    });
                    Some(count as i32)
                } else {
                    Some(0)
                }
            }
            "IS_SHAMAN_IN_AREA" => {
                if let (Some(Arg::Team(team)), Some(Arg::Field(marker)), Some(Arg::Field(radius))) =
                    (call.args.first(), call.args.get(1), call.args.get(2))
                {
                    let team = team_owner(*team);
                    let found = self.map.marker_pos(field_i32(*marker)).is_some_and(|at| {
                        let r = (field_i32(*radius).max(0) as i64)
                            * pop3_format::WORLD_UNITS_PER_CELL as i64;
                        // Never a Ghost Army copy (docs/plans/ghost.md): never cached as "the tribe's shaman" either.
                        self.map.units.iter().any(|u| {
                            u.is_alive()
                                && u.owner == team
                                && u.kind == UnitKind::Shaman
                                && !u.statuses.ghost
                                && crate::map::torus_dist2(at, (u.x, u.z)) <= r * r
                        })
                    });
                    Some(found as i32)
                } else {
                    Some(0)
                }
            }
            "IS_BUILDING_NEAR" => {
                if let (
                    Some(Arg::Field(model)),
                    Some(Arg::Field(x)),
                    Some(Arg::Field(z)),
                    Some(Arg::Team(team)),
                    Some(Arg::Field(radius)),
                ) = (
                    call.args.first(),
                    call.args.get(1),
                    call.args.get(2),
                    call.args.get(3),
                    call.args.get(4),
                ) {
                    let kind = building_kind_from_model(*model);
                    let team = team_owner(*team);
                    let at = field_pos(*x, *z);
                    let r = (field_i32(*radius).max(0) as i64)
                        * pop3_format::WORLD_UNITS_PER_CELL as i64;
                    let near = self.map.buildings.iter().any(|b| {
                        b.owner == team
                            && kind.is_none_or(|k| b.kind == k)
                            && crate::map::torus_dist2(at, (b.x, b.z)) <= r * r
                    });
                    Some(near as i32)
                } else {
                    Some(0)
                }
            }
            "CREATE_MSG_NARRATIVE" | "CREATE_MSG_OBJECTIVE" | "CREATE_MSG_INFORMATION" => {
                use crate::message::MessageKind;
                let kind = match name {
                    "CREATE_MSG_NARRATIVE" => MessageKind::Narrative,
                    "CREATE_MSG_OBJECTIVE" => MessageKind::Objective,
                    _ => MessageKind::Information,
                };
                if let Some(Arg::Field(n)) = call.args.first()
                    && !self.map.messages.script_off
                {
                    let now = self.map.now;
                    self.map.messages.add(kind, Some(message_text(*n)), now);
                }
                None
            }
            "CREATE_MSG_INFORMATION_ZOOM" => {
                if let [
                    Arg::Field(n),
                    Arg::Field(x),
                    Arg::Field(z),
                    Arg::Field(angle),
                ] = call.args[..]
                    && !self.map.messages.script_off
                {
                    let now = self.map.now;
                    self.map
                        .messages
                        .add_zoom(message_text(n), message_zoom(x, z, angle), now);
                }
                None
            }
            "ZOOM_TO" => {
                if let [Arg::Field(x), Arg::Field(z), Arg::Field(angle)] = call.args[..] {
                    self.map.script_ui.zoom = Some(Stamped {
                        at: self.map.now,
                        value: message_zoom(x, z, angle),
                    });
                }
                None
            }
            "TURN_PANEL_ON" => {
                if let Some(Arg::Field(n)) = call.args.first()
                    && let Some(page) = PanelPage::from_script(field_i32(*n))
                {
                    self.map.script_ui.panel = Some(Stamped {
                        at: self.map.now,
                        value: page,
                    });
                }
                None
            }
            "FLASH_BUTTON" => {
                if let [Arg::Field(button), Arg::OnOff(on)] = call.args[..] {
                    self.map.script_ui.flash(field_i32(button), on);
                }
                None
            }
            "DESELECT_ALL_BLUE_PEOPLE" => {
                self.map.script_ui.deselect = Some(self.map.now);
                None
            }
            "MOVE_SHAMAN_TO_MARKER" => {
                if let Some(Arg::Field(marker)) = call.args.first()
                    && let Some((x, z)) = self.map.marker_pos(field_i32(*marker))
                    && let Some(shaman) = self.map.shaman_of(TribeId::Blue).map(|u| u.id)
                {
                    let half = pop3_format::WORLD_UNITS_PER_CELL as u16 / 2;
                    let order = crate::unit::Order::MoveTo {
                        x: x + half,
                        z: z + half,
                    };
                    self.map.apply(&crate::command::Command::OrderUnit {
                        player: TribeId::Blue,
                        unit: shaman,
                        order,
                    });
                }
                None
            }
            "PUT_PERSON_IN_DT" => {
                if let [Arg::Field(model), Arg::Field(x), Arg::Field(z)] = call.args[..]
                    && let Some(kind) = unit_kind_from_model(model)
                {
                    self.map
                        .put_person_in_tower(self.owner, kind, field_pos(x, z));
                }
                None
            }
            "SET_AUTO_BUILD" | "SET_AUTO_HOUSE" => {
                // Game-wide, whichever tribe's script runs it (rev/ai.md "Global idle and push switches").
                if let Some(Arg::OnOff(on)) = call.args.first() {
                    if name == "SET_AUTO_BUILD" {
                        self.map.auto_work = *on;
                    } else {
                        self.map.auto_housing = *on;
                    }
                }
                None
            }
            "EXTRA_WOOD_COLLECTION" => {
                // Per tribe: its sweep's wood parties to the home point (rev/ai.md "Wood, housing, converts and
                // spare defenders (tasks 1, 3, 5, 15)").
                if let Some(Arg::OnOff(on)) = call.args.first()
                    && let Some(i) = self.map.ai_index(self.owner)
                {
                    self.map.ai[i].wood.extra = *on;
                }
                None
            }
            "SET_WOOD_COLLECTION_RADII" => {
                if let [
                    Arg::Field(inner),
                    Arg::Field(outer),
                    Arg::Field(x),
                    Arg::Field(z),
                ] = call.args[..]
                    && let Some(i) = self.map.ai_index(self.owner)
                {
                    let at = (field_i32(x) != 0 || field_i32(z) != 0).then(|| script_point(x, z));
                    let ring = |f| field_i32(f).clamp(0, u8::MAX as i32) as u8;
                    self.map.ai[i].wood.radii = (ring(inner), ring(outer), at);
                }
                None
            }
            "TURN_PUSH" => {
                // OFF: no pushing in fights, for every tribe (rev/ai.md "Global idle and push switches").
                if let Some(Arg::OnOff(on)) = call.args.first() {
                    self.map.no_push = !*on;
                }
                None
            }
            "KILL_TEAM_IN_AREA" => {
                if let [Arg::Field(x), Arg::Field(z), Arg::Field(radius)] = call.args[..] {
                    for id in people_in_area(self.map, script_point(x, z), field_i32(radius)) {
                        let Some(u) = self.map.unit_mut(id) else {
                            continue;
                        };
                        if u.kind == UnitKind::Shaman {
                            // Straight to her wait for reincarnation, no fall [guess: the original's shaman case].
                            u.action = crate::unit::Action::Dead {
                                left: crate::time::Countdown::new(crate::unit::REINCARNATION),
                            };
                        } else {
                            self.vanished.push(id);
                        }
                    }
                }
                None
            }
            "SET_BUCKET_USAGE" => {
                if let Some(Arg::OnOff(on)) = call.args.first()
                    && let Some(b) = self.map.ai_buckets_mut(self.owner)
                {
                    b.set_usage(*on);
                }
                None
            }
            "SET_BUCKET_COUNT_FOR_SPELL" => {
                if let [Arg::Field(spell), Arg::Field(n)] = call.args[..]
                    && let Some(kind) = spell_kind_from_model(spell)
                    && let Some(b) = self.map.ai_buckets_mut(self.owner)
                {
                    b.set_count(kind, field_i32(n));
                }
                None
            }
            "VEHICLE_PATROL" => {
                let v = fields(&call.args);
                if let ([num, m1, m2, m3, m4], Some(Arg::VehicleType(kind))) =
                    (&v[..], call.args.last())
                {
                    let kind = match kind {
                        VehicleType::Boat => crate::vehicle::VehicleKind::Boat,
                        VehicleType::Balloon => crate::vehicle::VehicleKind::Balloon,
                    };
                    self.map
                        .ai_vehicle_patrol(self.owner, *num, [*m1, *m2, *m3, *m4], kind);
                }
                None
            }
            "PARTIAL_BUILDING_COUNT" => {
                self.partial.set(true);
                None
            }
            "TRIGGER_THING" => {
                if let Some(Arg::Field(marker)) = call.args.first()
                    && let Some(cell) = self.map.marker_cell(field_i32(*marker))
                {
                    let reshaped = self.map.fire_trigger_at(cell, self.owner);
                    self.dirty.extend(reshaped);
                }
                None
            }
            "DELETE_SMOKE_STUFF" => {
                if let [Arg::Field(x), Arg::Field(z), Arg::Field(radius)] = call.args[..] {
                    self.map
                        .delete_ground_smoke(script_point(x, z), field_i32(radius));
                }
                None
            }
            "PRAY_AT_HEAD" => {
                if let [Arg::Field(n), Arg::Field(marker)] = call.args[..] {
                    self.map.ai_pray_at_head(
                        self.owner,
                        field_i32(n).max(0) as usize,
                        field_i32(marker),
                    );
                }
                None
            }
            "REMOVE_HEAD_AT_POS" => {
                if let [Arg::Field(x), Arg::Field(z)] = call.args[..] {
                    self.map.remove_head(script_point(x, z));
                }
                None
            }
            "GET_HEAD_TRIGGER_COUNT" => {
                if let [Arg::Field(x), Arg::Field(z), ..] = call.args[..] {
                    Some(self.map.head_triggers_left(script_point(x, z)))
                } else {
                    Some(0)
                }
            }
            "AUTO_MESSAGES" => {
                if let Some(Arg::OnOff(on)) = call.args.first() {
                    self.map.messages.script_off = !*on;
                }
                None
            }
            "SET_MSG_ZOOM" => {
                if let [Arg::Field(x), Arg::Field(z), Arg::Field(angle)] = call.args[..]
                    && let Some(m) = self.map.messages.last_mut()
                {
                    m.zoom = Some(message_zoom(x, z, angle));
                }
                None
            }
            "SET_MSG_RETURN_ON_OK"
            | "SET_MSG_OPEN_DLG_ON_RMB_ZOOM"
            | "SET_MSG_ZOOM_ON_LMB_OPEN_DLG" => {
                if let Some(m) = self.map.messages.last_mut() {
                    match name {
                        "SET_MSG_RETURN_ON_OK" => m.return_on_ok = true,
                        "SET_MSG_OPEN_DLG_ON_RMB_ZOOM" => m.rmb_opens = true,
                        _ => m.lmb_zooms = true,
                    }
                }
                None
            }
            "SET_MSG_TIMEOUT" => {
                if let Some(Arg::Field(turns)) = call.args.first() {
                    self.map
                        .messages
                        .set_timeout(field_i32(*turns).max(0) as u32);
                }
                None
            }
            "SET_MSG_DELETE_ON_OK" => {
                if let Some(m) = self.map.messages.last_mut() {
                    m.delete_on_ok = true;
                }
                None
            }
            "SET_MSG_OK_SAVE_EXIT_DLG" => {
                if let Some(m) = self.map.messages.last_mut() {
                    m.ok_save_exit = true;
                }
                None
            }
            "SET_MSG_AUTO_OPEN_DLG" => {
                self.map.messages.set_auto_open();
                None
            }
            "CLEAR_ALL_MSG" => {
                self.map.messages.clear();
                None
            }
            "OPEN_DIALOG" => {
                if let Some(Arg::Field(n)) = call.args.first()
                    && !self.map.messages.script_off
                {
                    self.map.messages.open_plain(message_text(*n));
                }
                None
            }
            _ => None, // Every other DO command: not implemented yet, left as a no-op on purpose.
        }
    }

    fn on_flyby(&mut self, flyby: &ResolvedFlyby) {
        self.map
            .apply_events(vec![crate::event::WorldEvent::StartFlyby(flyby.clone())]);
    }
}

/// A `Field` argument of a `DO` call, already resolved to a plain number by the interpreter
/// (`pop3_ai_script::interp::Interpreter::resolve_call`) before `do_call` ever sees it.
/// A call's plain number arguments, in order (a guard type or team left out).
fn fields(args: &[Arg]) -> Vec<i32> {
    args.iter()
        .filter_map(|a| match a {
            Arg::Field(f) => Some(field_i32(*f)),
            _ => None,
        })
        .collect()
}

fn field_i32(field: pop3_ai_script::field::Field) -> i32 {
    match field {
        pop3_ai_script::field::Field::Const(n) => n,
        // Never reached in practice (the interpreter only ever hands `do_call` a `Field::Const`), but
        // reading a stray raw field as 0 is safer than panicking on it.
        _ => 0,
    }
}

/// A script's message number (rev/ui.md "Messages: icons and the message dialog").
fn message_text(n: pop3_ai_script::field::Field) -> crate::message::MessageText {
    crate::message::MessageText::Script(field_i32(n).clamp(0, u16::MAX as i32) as u16)
}

/// A script point `x z` as the original reads it for messages and heads: the centre of its cell, rounded down to
/// even, + 1, x 256 world units (rev/ui.md "Messages: icons and the message dialog").
fn script_point(x: pop3_ai_script::field::Field, z: pop3_ai_script::field::Field) -> (u16, u16) {
    let centre = |v: pop3_ai_script::field::Field| {
        (((field_i32(v) & !1) + 1) * 256).clamp(0, u16::MAX as i32) as u16
    };
    (centre(x), centre(z))
}

/// A message's zoom: `script_point`, the angle as given.
fn message_zoom(
    x: pop3_ai_script::field::Field,
    z: pop3_ai_script::field::Field,
    angle: pop3_ai_script::field::Field,
) -> crate::message::MessageZoom {
    crate::message::MessageZoom {
        at: script_point(x, z),
        angle: field_i32(angle).rem_euclid(2048) as u16,
    }
}

/// `x z` fields are half cells 0..255 (ai-scripts.md "Shared conventions"), like `script_point` and a flyby's
/// positions: the corner of cell `x / 2`, in world units.
fn field_pos(x: pop3_ai_script::field::Field, z: pop3_ai_script::field::Field) -> (u16, u16) {
    let corner = |v: pop3_ai_script::field::Field| {
        (field_i32(v).rem_euclid(256) / 2 * pop3_format::WORLD_UNITS_PER_CELL as i32) as u16
    };
    (corner(x), corner(z))
}

/// What an `ATTACK`'s or `NAV_CHECK`'s `target_type model` aims at.
fn attack_goal(target_type: TargetType, model: pop3_ai_script::field::Field) -> AttackGoal {
    match target_type {
        TargetType::Person => AttackGoal::Shaman,
        TargetType::Building => AttackGoal::Building(building_kind_from_model(model)),
        TargetType::Marker => AttackGoal::Marker(field_i32(model).max(0) as usize),
    }
}

/// `team` resolved to an owner number: a literal colour, or an already-resolved field (ai-scripts.md
/// "A team is a keyword or a number with blue 0, red 1, yellow 2, green 3").
fn team_owner(team: Team) -> TribeId {
    use pop3_ai_script::token::TeamColor;
    match team {
        Team::Color(TeamColor::Blue) => TribeId::Blue,
        Team::Color(TeamColor::Red) => TribeId::Red,
        Team::Color(TeamColor::Yellow) => TribeId::Yellow,
        Team::Color(TeamColor::Green) => TribeId::Green,
        Team::Field(f) => TribeId::from_u8(field_i32(f).clamp(0, 3) as u8).unwrap_or(TribeId::Blue),
    }
}

/// A `team_wild` argument: `COUNT_WILD` counts wildmen, matched by kind like `attack.rs`'s own wildman
/// handling (`may_attack`'s `target.kind == UnitKind::Wildman`) - not by owner, since a wildman's
/// `Owner` is `Wild` only incidentally (`Owner::from_u8`), not what names it a wildman.
fn matches_team_wild(team_wild: pop3_ai_script::token::TeamWild, unit: &crate::unit::Unit) -> bool {
    use pop3_ai_script::token::TeamWild;
    match team_wild {
        TeamWild::Wild => unit.kind == UnitKind::Wildman,
        TeamWild::Team(team) => unit.owner == team_owner(team),
    }
}

/// `INT_BRAVE`..`INT_SHAMAN` (1201..1206, field.rs's `INTERNAL_VAR_NAMES`): a `model` argument naming
/// which kind of follower, from its `int_var` fallback's own numeric id (see the module doc).
fn unit_kind_from_model(model: pop3_ai_script::field::Field) -> Option<UnitKind> {
    Some(match field_i32(model) {
        1201 => UnitKind::Brave,
        1202 => UnitKind::Warrior,
        1203 => UnitKind::Preacher, // INT_RELIGIOUS
        1204 => UnitKind::Spy,
        1205 => UnitKind::Firewarrior,
        1206 => UnitKind::Shaman,
        _ => return None,
    })
}

/// `INT_BLAST`..`INT_BLOODLUST` (field.rs's `INTERNAL_VAR_NAMES`): a `spell`/`model` argument naming
/// which spell, from its `int_var` fallback's own numeric id (see the module doc). `INT_BURN` (1184,
/// firewarriors' own fire, not a book spell) and `INT_WRATH_OF_GOD` as anything but Armageddon's own
/// internal name are not reachable here.
fn spell_kind_from_model(model: pop3_ai_script::field::Field) -> Option<SpellKind> {
    Some(match field_i32(model) {
        1185 => SpellKind::Blast,
        1186 => SpellKind::Lightning,
        1187 => SpellKind::Whirlwind, // INT_TORNADO
        1188 => SpellKind::Swarm,
        1189 => SpellKind::Invisibility,
        1190 => SpellKind::Hypnotism,
        1191 => SpellKind::Firestorm,
        1192 => SpellKind::GhostArmy,
        1193 => SpellKind::Erosion,
        1194 => SpellKind::Swamp,
        1195 => SpellKind::LandBridge,
        1196 => SpellKind::AngelOfDeath,
        1197 => SpellKind::Earthquake,
        1198 => SpellKind::Flatten,
        1199 => SpellKind::Volcano,
        1200 => SpellKind::Armageddon,    // INT_WRATH_OF_GOD
        1243 => SpellKind::MagicalShield, // INT_SHIELD
        1244 => SpellKind::Convert,
        1245 => SpellKind::Teleport,
        1246 => SpellKind::Bloodlust,
        _ => return None,
    })
}

/// `INT_SMALL_HUT`..`INT_AIRSHIP_HUT_2` (1207..1221): a `model` argument naming which building kind, or
/// `None` for `INT_NO_SPECIFIC_BUILDING` (1223) and anything else not recognized — `ai_attack_target`
/// then falls back to "the nearest of any kind", matching "model is a building, or
/// `INT_NO_SPECIFIC_BUILDING` for the nearest one".
fn building_kind_from_model(model: pop3_ai_script::field::Field) -> Option<BuildingKind> {
    Some(match field_i32(model) {
        1207 => BuildingKind::Hut { size: 1 },
        1208 => BuildingKind::Hut { size: 2 },
        1209 => BuildingKind::Hut { size: 3 },
        1210 => BuildingKind::DrumTower,
        1211 => BuildingKind::Temple,
        1212 => BuildingKind::SpyTraining,
        1213 => BuildingKind::WarriorTraining,
        1214 => BuildingKind::FirewarriorTraining,
        1215 => BuildingKind::Reconversion,
        1216 => BuildingKind::WallPiece,
        1217 => BuildingKind::Gate,
        1218 | 1219 => BuildingKind::BoatHut,
        1220 | 1221 => BuildingKind::AirshipHut,
        _ => return None,
    })
}

/// How far from `PUT_PERSON_IN_DT`'s point its drum tower may stand, in cells [guess].
const TOWER_SEARCH_CELLS: i64 = 2;

impl GameMap {
    /// `owner` steered by `raw` from now on, its economy still a human's: how our levels are played through without a
    /// player (`level-maker`'s `playtest`).
    pub fn steer(&mut self, owner: TribeId, raw: &RawScript) -> Result<(), ast::AstError> {
        self.tribe_scripts.push(TribeScript {
            owner,
            script: ast::parse(raw)?,
            interp: Interpreter::new(),
            partial: false,
        });
        self.ai.push(crate::ai::NativeAi::new(owner));
        Ok(())
    }

    /// `PUT_PERSON_IN_DT`: `owner`'s built drum tower by `at` manned by a `kind` (`ai_man_tower`): nothing while it
    /// holds one or the shaman, else its other occupants put out and the nearest `kind` sent in.
    pub(crate) fn put_person_in_tower(&mut self, owner: TribeId, kind: UnitKind, at: (u16, u16)) {
        use crate::building::Stage;
        let reach = TOWER_SEARCH_CELLS * pop3_format::WORLD_UNITS_PER_CELL as i64;
        let Some(tower) = self
            .buildings
            .iter()
            .filter(|b| {
                b.owner == owner && b.kind == BuildingKind::DrumTower && b.stage() == Stage::Built
            })
            .filter(|b| crate::map::torus_dist2(at, (b.x, b.z)) <= reach * reach)
            .min_by_key(|b| crate::map::torus_dist2(at, (b.x, b.z)))
            .map(|b| b.id)
        else {
            return;
        };
        self.ai_man_tower(owner, tower, &[kind]);
    }

    /// Runs every computer tribe's own script for the current turn (`self.now`). Called once at
    /// `load_original` time while `self.now` is still `Tick::ZERO` ("turn 0", a script's setup block),
    /// then once per later `tick()` (the `ELSE { EVERY ... }` branch) — the same function either way,
    /// since the interpreter itself has no special case for turn 0.
    pub(crate) fn tend_ai_scripts(&mut self) -> ScriptTurn {
        let mut tribe_scripts = std::mem::take(&mut self.tribe_scripts);
        let turn = self.now.to_wire();
        let (mut dirty, mut vanished) = (Vec::new(), Vec::new());
        for ts in tribe_scripts.iter_mut() {
            if let Some(i) = self.ai_index(ts.owner) {
                self.ai[i].attack_var = ts.interp.attack_var;
            }
            let mut env = ScriptEnv {
                map: self,
                owner: ts.owner,
                partial: std::cell::Cell::new(ts.partial),
                dirty: Vec::new(),
                vanished: Vec::new(),
            };
            ts.interp
                .run_turn(turn, ts.owner.as_u8() as u32, &ts.script, &mut env);
            ts.partial = env.partial.get();
            dirty.append(&mut env.dirty);
            vanished.append(&mut env.vanished);
        }
        self.tribe_scripts = tribe_scripts;
        ScriptTurn { dirty, vanished }
    }

    /// Marks the current flyby cancelled (`Command::CancelFlyby`, Space): a no-op unless one is
    /// active, interruptible, and not already cancelled.
    pub(crate) fn cancel_flyby(&mut self) {
        if let Some(active) = &mut self.active_flyby
            && active.flyby.allow_interrupt
            && active.interrupted_at.is_none()
        {
            active.interrupted_at = Some(self.now);
        }
    }

    /// Clears a flyby once it's over: finished on its own (the camera is already sitting at its last
    /// keyframe) or cancelled and past its grace period (`FLYBY_CANCEL_GRACE_TICKS`, the camera by
    /// then eased to that same last keyframe) — the client takes `active_flyby` disappearing as
    /// "give control back", nothing left to restore either way.
    pub(crate) fn tend_flyby(&mut self) {
        let Some(active) = &self.active_flyby else {
            return;
        };
        let done = match active.interrupted_at {
            Some(at) => self.now.since(at) >= FLYBY_CANCEL_GRACE_TICKS.get() as i32,
            None => {
                self.now.since(active.start) * 10
                    >= active.flyby.total_tenths() * crate::time::TICKS_PER_SECOND as i32
            }
        };
        if done {
            self.active_flyby = None;
        }
    }
}

/// How long "Cancelled flyby" shows before the camera restores and the player regains control
/// (`GameMap::tend_flyby`): measured live in the original at ~3 seconds (rev/camera.md
/// "Flyby cancel"), one interrupt point, not yet cross-checked against a second.
pub const FLYBY_CANCEL_GRACE_TICKS: crate::time::Ticks = crate::time::Ticks::secs(3);

#[cfg(test)]
mod tests {
    use super::*;
    use crate::site::ReincarnationSite;
    use crate::terrain::Heightmap;
    use crate::tribes::Owner;
    use pop3_ai_script::ast::{Block, Cond, Stmt};
    use pop3_ai_script::field::Field;
    use pop3_ai_script::token::CommandId;

    fn set_reincarnation(on: bool) -> Script {
        // IF (INT_GAME_TURN == 0) { DO SET_REINCARNATION <on_off> } — the shape every real script
        // uses for its one-off setup (ai-scripts.md "How a script runs").
        Script {
            version: 12,
            block: Block(vec![Stmt::If {
                cond: Cond::Cmp {
                    op: pop3_ai_script::token::CmpOp::Eq,
                    a: Field::Internal(INT_GAME_TURN),
                    b: Field::Const(0),
                },
                then_: Block(vec![Stmt::Do(Call {
                    id: CommandId::from_name("SET_REINCARNATION").unwrap(),
                    args: vec![Arg::OnOff(on)],
                })]),
                else_: None,
            }]),
        }
    }

    /// A site at (10, 10), with the terrain's own height there set to match (like `sites_from_level`
    /// builds a real one): `height` isn't just a stored number, the ground really is that high.
    fn map_with_a_site(height: u16) -> GameMap {
        let mut terrain = Heightmap::new(32);
        terrain.set(10, 10, height);
        GameMap::bare(
            "t",
            terrain,
            vec![ReincarnationSite::at_cell(TribeId::Blue, (10, 10), height)],
        )
    }

    fn run_once(map: &mut GameMap, on: bool) {
        map.tribe_scripts = vec![TribeScript {
            owner: TribeId::Blue,
            script: set_reincarnation(on),
            interp: Interpreter::new(),
            partial: false,
        }];
        map.tend_ai_scripts();
    }

    #[test]
    fn turn_zero_off_removes_the_site() {
        let mut map = map_with_a_site(100);
        run_once(&mut map, false);
        assert!(map.site_of(TribeId::Blue).is_none());
    }

    #[test]
    fn turn_zero_on_is_a_no_op_restore_with_nothing_removed() {
        let mut map = map_with_a_site(100);
        run_once(&mut map, true);
        assert!(
            map.site_of(TribeId::Blue).is_some(),
            "ON with nothing disabled changes nothing"
        );
    }

    #[test]
    fn off_then_on_restores_at_the_same_position_using_the_live_terrain_height() {
        let mut map = map_with_a_site(100);
        run_once(&mut map, false);
        assert!(map.site_of(TribeId::Blue).is_none());
        // The ground changed while the site was off (a spell, erosion...) - restoring should read it
        // fresh, not reuse the stale height from before it was disabled.
        map.terrain.set(10, 10, 150);
        run_once(&mut map, true);
        let restored = map.site_of(TribeId::Blue).unwrap();
        assert_eq!(restored.cell(), (10, 10), "same position");
        assert_eq!(
            restored.height, 150,
            "re-reads the live terrain, not the pre-disable height"
        );
    }

    #[test]
    fn off_then_on_over_water_keeps_its_last_dry_height() {
        let mut map = map_with_a_site(100);
        run_once(&mut map, false);
        // The ground flooded while the site was off: restoring must not reincarnate the shaman into
        // the sea, so it keeps the height it last had instead of adopting the live (water) one.
        map.terrain.set(10, 10, crate::terrain::SEA_LEVEL);
        run_once(&mut map, true);
        assert_eq!(map.site_of(TribeId::Blue).unwrap().height, 100);
    }

    #[test]
    fn disable_then_enable_user_inputs_round_trips_the_flag() {
        let mut map = map_with_a_site(100);
        map.tribe_scripts = vec![TribeScript {
            owner: TribeId::Red,
            script: turn_zero_do(Call {
                id: CommandId::from_name("DISABLE_USER_INPUTS").unwrap(),
                args: vec![],
            }),
            interp: Interpreter::new(),
            partial: false,
        }];
        assert!(!map.user_inputs_disabled);
        map.tend_ai_scripts();
        assert!(map.user_inputs_disabled);
        map.tribe_scripts = vec![TribeScript {
            owner: TribeId::Red,
            script: turn_zero_do(Call {
                id: CommandId::from_name("ENABLE_USER_INPUTS").unwrap(),
                args: vec![],
            }),
            interp: Interpreter::new(),
            partial: false,
        }];
        map.tend_ai_scripts();
        assert!(!map.user_inputs_disabled);
    }

    #[test]
    fn set_no_blue_reinc_removes_blues_site_regardless_of_the_scripts_own_owner() {
        // A green tribe's script (owner 2) calling SET_NO_BLUE_REINC disables blue's (tribe 0) site,
        // not its own - unlike SET_REINCARNATION, which always targets self.owner.
        let script = Script {
            version: 12,
            block: Block(vec![Stmt::If {
                cond: Cond::Cmp {
                    op: pop3_ai_script::token::CmpOp::Eq,
                    a: Field::Internal(INT_GAME_TURN),
                    b: Field::Const(0),
                },
                then_: Block(vec![Stmt::Do(Call {
                    id: CommandId::from_name("SET_NO_BLUE_REINC").unwrap(),
                    args: vec![],
                })]),
                else_: None,
            }]),
        };
        let mut map = map_with_a_site(100);
        map.tribe_scripts = vec![TribeScript {
            owner: TribeId::Yellow,
            script,
            interp: Interpreter::new(),
            partial: false,
        }];
        map.tend_ai_scripts();
        assert!(map.site_of(TribeId::Blue).is_none());
    }

    #[test]
    fn an_unimplemented_command_reaches_do_call_and_changes_nothing() {
        let mut map = map_with_a_site(100);
        let script = Script {
            version: 12,
            block: Block(vec![Stmt::Do(Call {
                id: CommandId::from_name("DELAY_MAIN_DRUM_TOWER").unwrap(),
                args: vec![],
            })]),
        };
        map.tribe_scripts = vec![TribeScript {
            owner: TribeId::Blue,
            script,
            interp: Interpreter::new(),
            partial: false,
        }];
        map.tend_ai_scripts();
        assert!(
            map.site_of(TribeId::Blue).is_some(),
            "an unimplemented DO command leaves the site untouched"
        );
    }

    #[test]
    fn a_flyby_statement_sets_active_flyby_resolved() {
        use pop3_ai_script::flyby::{Flyby, PosKeyframe};
        let flyby = Flyby {
            allow_interrupt: true,
            positions: vec![PosKeyframe {
                x: Field::Const(8),
                z: Field::Const(28),
                start: Field::Const(4),
                duration: Field::Const(80),
            }],
            ..Flyby::default()
        };
        let script = Script {
            version: 12,
            block: Block(vec![Stmt::If {
                cond: Cond::Cmp {
                    op: pop3_ai_script::token::CmpOp::Eq,
                    a: Field::Internal(INT_GAME_TURN),
                    b: Field::Const(0),
                },
                then_: Block(vec![Stmt::Flyby(flyby)]),
                else_: None,
            }]),
        };
        let mut map = map_with_a_site(100);
        map.tribe_scripts = vec![TribeScript {
            owner: TribeId::Red,
            script,
            interp: Interpreter::new(),
            partial: false,
        }];
        map.tend_ai_scripts();
        let active = map.active_flyby.as_ref().unwrap();
        assert!(active.flyby.allow_interrupt);
        assert_eq!(
            active.flyby.positions,
            vec![pop3_ai_script::interp::ResolvedPos {
                x: 8,
                z: 28,
                start: 4,
                duration: 80
            }]
        );
        assert_eq!((active.start, active.interrupted_at), (map.now, None));
    }

    /// The shape of level 1's opening (ai-scripts.md "Worked example: level 1's opening flyby"), in made-up numbers: an
    /// `EVERY` block gated on the game turn that shuts itself off. The turn is the script's own, set nowhere else.
    #[test]
    fn a_flyby_starts_on_its_script_s_own_turn_and_only_once() {
        use pop3_ai_script::ast::AssignOp;
        use pop3_ai_script::flyby::{Flyby, PosKeyframe};
        use pop3_ai_script::token::CmpOp;
        let started = |period: i32, offset: i32, after: i32| {
            let latch = Field::UserVar(pop3_ai_script::field::UserVar(4));
            let compare = |op, a, b| Cond::Cmp { op, a, b };
            let flyby = Flyby {
                positions: vec![PosKeyframe {
                    x: Field::Const(8),
                    z: Field::Const(28),
                    start: Field::Const(0),
                    duration: Field::Const(10),
                }],
                ..Flyby::default()
            };
            let once = Stmt::If {
                cond: compare(CmpOp::Eq, latch, Field::Const(0)),
                then_: Block(vec![
                    Stmt::Assign {
                        op: AssignOp::Set,
                        dest: latch,
                        src: Field::Const(1),
                    },
                    Stmt::Flyby(flyby),
                ]),
                else_: None,
            };
            let gate = Stmt::If {
                cond: compare(
                    CmpOp::Gt,
                    Field::Internal(INT_GAME_TURN),
                    Field::Const(after),
                ),
                then_: Block(vec![once]),
                else_: None,
            };
            let mut map = map_with_a_site(100);
            map.tribe_scripts = vec![TribeScript {
                owner: TribeId::Red,
                script: Script {
                    version: 12,
                    block: Block(vec![Stmt::Every {
                        period,
                        offset: Some(offset),
                        block: Block(vec![gate]),
                    }]),
                },
                interp: Interpreter::new(),
                partial: false,
            }];
            let mut starts: Vec<u32> = Vec::new();
            for _ in 0..300 {
                map.tick();
                starts.extend(map.active_flyby.as_ref().map(|f| f.start.to_wire()));
            }
            starts.dedup();
            starts
        };
        // Red, tribe 1: turns with turn + 1 + offset a multiple of the period.
        assert_eq!(started(8, 7, 64), [72]);
        assert_eq!(started(16, 3, 40), [44]);
    }

    /// A computer tribe whose script file is not there (as three of the original's level slots) plays without one.
    #[test]
    fn a_level_whose_script_file_is_missing_plays_without_it() {
        let ours = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/levels/the-shelf");
        let level = "levl3012.dat";
        let whole = GameMap::load_custom(&ours.join(level)).unwrap();
        assert!(!whole.tribe_scripts.is_empty(), "it has one of its own");
        let dir = std::env::temp_dir().join(format!("pop3-no-script-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for ext in ["dat", "hdr", "ver"] {
            let file = Path::new(level).with_extension(ext);
            std::fs::copy(ours.join(&file), dir.join(&file)).unwrap();
        }
        let mut map = GameMap::load_custom(&dir.join(level)).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
        assert!(map.tribe_scripts.is_empty());
        for _ in 0..1000 {
            map.tick();
        }
        let red = |u: &&crate::unit::Unit| u.owner == TribeId::Red && u.is_alive();
        assert!(map.units.iter().any(|u| red(&u)), "its people are there");
    }

    #[test]
    fn tend_flyby_clears_once_finished_not_before() {
        use pop3_ai_script::interp::{ResolvedFlyby, ResolvedPos};
        let flyby = ResolvedFlyby {
            positions: vec![ResolvedPos {
                x: 0,
                z: 0,
                start: 0,
                duration: 10,
            }],
            ..ResolvedFlyby::default()
        };
        let mut map = map_with_a_site(100);
        map.active_flyby = Some(ActiveFlyby {
            flyby,
            start: Tick::from_wire(5),
            interrupted_at: None,
        });
        map.now = Tick::from_wire(16); // 11 turns elapsed, 10 tenths of a second are 12 turns
        map.tend_flyby();
        assert!(map.active_flyby.is_some(), "not finished yet");
        map.now = Tick::from_wire(17);
        map.tend_flyby();
        assert!(map.active_flyby.is_none());
    }

    #[test]
    fn tend_flyby_clears_after_the_cancel_grace_period_not_before() {
        use pop3_ai_script::interp::ResolvedFlyby;
        let flyby = ResolvedFlyby {
            allow_interrupt: true,
            ..ResolvedFlyby::default()
        };
        let mut map = map_with_a_site(100);
        map.active_flyby = Some(ActiveFlyby {
            flyby,
            start: Tick::from_wire(0),
            interrupted_at: Some(Tick::from_wire(5)),
        });
        map.now = Tick::from_wire(5 + FLYBY_CANCEL_GRACE_TICKS.get() - 1);
        map.tend_flyby();
        assert!(map.active_flyby.is_some(), "grace period not over yet");
        map.now = Tick::from_wire(5 + FLYBY_CANCEL_GRACE_TICKS.get());
        map.tend_flyby();
        assert!(map.active_flyby.is_none());
    }

    #[test]
    fn cancel_flyby_is_a_no_op_without_allow_interrupt_or_nothing_active() {
        use pop3_ai_script::interp::ResolvedFlyby;
        let mut map = map_with_a_site(100);
        map.cancel_flyby(); // nothing active
        assert!(map.active_flyby.is_none());
        map.active_flyby = Some(ActiveFlyby {
            flyby: ResolvedFlyby {
                allow_interrupt: false,
                ..ResolvedFlyby::default()
            },
            start: Tick::ZERO,
            interrupted_at: None,
        });
        map.cancel_flyby();
        assert_eq!(
            map.active_flyby.as_ref().unwrap().interrupted_at,
            None,
            "not interruptible"
        );
    }

    /// `IF (INT_GAME_TURN == 0) { DO <call> }`, the same one-off setup shape `set_reincarnation` uses,
    /// for a script that only needs to run one command once.
    fn turn_zero_do(call: Call) -> Script {
        Script {
            version: 12,
            block: Block(vec![Stmt::If {
                cond: Cond::Cmp {
                    op: pop3_ai_script::token::CmpOp::Eq,
                    a: Field::Internal(INT_GAME_TURN),
                    b: Field::Const(0),
                },
                then_: Block(vec![Stmt::Do(call)]),
                else_: None,
            }]),
        }
    }

    /// A tribe `owner` with a native AI state alongside its script, like `GameMap::load_original` sets
    /// up for every tribe `LevelHeader::ai_scripts` assigns one to.
    fn map_with_ai_and_script(owner: TribeId, script: Script) -> GameMap {
        let mut map = map_with_a_site(100);
        map.ai.push(crate::ai::NativeAi::new(owner));
        map.tribe_scripts = vec![TribeScript {
            owner,
            script,
            interp: Interpreter::new(),
            partial: false,
        }];
        map
    }

    #[test]
    fn a_state_toggle_command_flips_the_matching_native_ai_bit() {
        let on = turn_zero_do(Call {
            id: CommandId::from_name("STATE_AUTO_ATTACK").unwrap(),
            args: vec![Arg::OnOff(true)],
        });
        let mut map = map_with_ai_and_script(TribeId::Blue, on);
        assert!(!map.ai_state(TribeId::Blue, crate::ai::state::AUTO_ATTACK));
        map.tend_ai_scripts();
        assert!(map.ai_state(TribeId::Blue, crate::ai::state::AUTO_ATTACK));
    }

    #[test]
    fn tend_ai_scripts_feeds_each_tribes_own_number_into_everys_phase() {
        // Two tribes running the exact same `EVERY 4 1` script body: ai-scripts.md "How a script runs"
        // - "two tribes sharing the same script body genuinely fire their EVERY blocks on different
        // turns" - confirmed here through `GameMap::tend_ai_scripts`'s own wiring (`ts.owner.as_u8()`),
        // not just the interpreter's own unit test (`pop3_ai_script::interp`'s
        // `every_adds_a_per_tribe_phase_so_two_tribes_sharing_a_script_fire_on_different_turns`).
        let every_auto_attack_on = Script {
            version: 12,
            block: Block(vec![Stmt::Every {
                period: 4,
                offset: Some(1),
                block: Block(vec![Stmt::Do(Call {
                    id: CommandId::from_name("STATE_AUTO_ATTACK").unwrap(),
                    args: vec![Arg::OnOff(true)],
                })]),
            }]),
        };
        let mut map = map_with_a_site(100);
        map.ai.push(crate::ai::NativeAi::new(TribeId::Blue));
        map.ai.push(crate::ai::NativeAi::new(TribeId::Red));
        map.tribe_scripts = vec![
            TribeScript {
                owner: TribeId::Blue,
                script: every_auto_attack_on.clone(),
                interp: Interpreter::new(),
                partial: false,
            },
            TribeScript {
                owner: TribeId::Red,
                script: every_auto_attack_on,
                interp: Interpreter::new(),
                partial: false,
            },
        ];
        map.now = Tick::from_wire(2);
        map.tend_ai_scripts();
        assert!(
            map.ai_state(TribeId::Red, crate::ai::state::AUTO_ATTACK),
            "red (tribe 1): (2+1+1)%4==0, fires at turn 2"
        );
        assert!(
            !map.ai_state(TribeId::Blue, crate::ai::state::AUTO_ATTACK),
            "blue (tribe 0): (2+0+1)%4!=0, not yet"
        );
        map.now = Tick::from_wire(3);
        map.tend_ai_scripts();
        assert!(
            map.ai_state(TribeId::Blue, crate::ai::state::AUTO_ATTACK),
            "blue (tribe 0): (3+0+1)%4==0, fires at turn 3"
        );
    }

    #[test]
    fn set_and_increment_round_trip_through_native_ai_attributes() {
        let script = Script {
            version: 12,
            block: Block(vec![
                Stmt::Assign {
                    op: pop3_ai_script::ast::AssignOp::Set,
                    dest: Field::Internal(InternalVar(1025)),
                    src: Field::Const(3),
                },
                Stmt::Assign {
                    op: pop3_ai_script::ast::AssignOp::Increment,
                    dest: Field::Internal(InternalVar(1025)),
                    src: Field::Const(4),
                },
            ]),
        };
        let mut map = map_with_ai_and_script(TribeId::Blue, script);
        map.tend_ai_scripts();
        assert_eq!(
            map.ai_attr(TribeId::Blue, InternalVar(1025)),
            7,
            "INT_ATTR_MAX_ATTACKS set then incremented"
        );
    }

    /// A fully flat, dry 32x32 map (unlike `map_with_a_site`, which only levels the one site cell):
    /// building placement needs its whole footprint and surroundings on dry, even ground.
    fn flat_map(owner: TribeId) -> GameMap {
        let mut terrain = Heightmap::new(32);
        for z in 0..32 {
            for x in 0..32 {
                terrain.set(x, z, 100);
            }
        }
        GameMap::bare(
            "t",
            terrain,
            vec![ReincarnationSite::at_cell(owner, (10, 10), 100)],
        )
    }

    #[test]
    fn set_drum_tower_pos_places_a_plan_there_and_build_drum_tower_assigns_workers() {
        let mut map = flat_map(TribeId::Blue);
        map.ai.push(crate::ai::NativeAi::new(TribeId::Blue));
        map.spawn(TribeId::Blue, UnitKind::Brave, (20 * 512, 20 * 512));
        let script = turn_zero_do(Call {
            id: CommandId::from_name("BUILD_DRUM_TOWER").unwrap(),
            args: vec![Arg::Field(Field::Const(40)), Arg::Field(Field::Const(40))],
        });
        map.tribe_scripts = vec![TribeScript {
            owner: TribeId::Blue,
            script,
            interp: Interpreter::new(),
            partial: false,
        }];
        map.tend_ai_scripts();
        let tower = map
            .buildings
            .iter()
            .find(|b| b.owner == Owner::Tribe(TribeId::Blue) && b.kind == BuildingKind::DrumTower)
            .expect("a drum tower plan");
        assert_eq!((tower.x, tower.z), (20 * 512, 20 * 512));
        assert!(
            map.workers(tower.id).count() > 0,
            "the idle brave was put to work"
        );
    }

    #[test]
    fn train_people_now_sends_idle_braves_into_a_built_training_building() {
        let mut map = flat_map(TribeId::Blue);
        map.ai.push(crate::ai::NativeAi::new(TribeId::Blue));
        let tower = map
            .place_building(
                TribeId::Blue,
                BuildingKind::WarriorTraining,
                (20 * 512, 20 * 512),
                0,
            )
            .unwrap();
        let b = map.building_index(tower).unwrap();
        map.buildings[b].flat = true;
        map.buildings[b].used = map.buildings[b].cost;
        map.spawn(TribeId::Blue, UnitKind::Brave, (20 * 512 - 512, 20 * 512));
        let script = turn_zero_do(Call {
            id: CommandId::from_name("TRAIN_PEOPLE_NOW").unwrap(),
            args: vec![
                Arg::Field(Field::Const(1)),
                Arg::Field(Field::Internal(InternalVar(1202))),
            ], // 1 INT_WARRIOR
        });
        map.tribe_scripts = vec![TribeScript {
            owner: TribeId::Blue,
            script,
            interp: Interpreter::new(),
            partial: false,
        }];
        map.tend_ai_scripts();
        for _ in 0..400 {
            map.tick();
        }
        assert!(
            map.units
                .iter()
                .any(|u| u.owner == Owner::Tribe(TribeId::Blue)
                    && u.inside.is_some_and(|i| i.building == tower)),
            "the brave was sent to train"
        );
    }

    #[test]
    fn attack_sends_fighters_at_the_named_teams_shaman_once_auto_attack_and_max_attacks_allow_it() {
        let mut terrain = Heightmap::new(32);
        terrain.set(10, 10, 100);
        terrain.set(20, 10, 100);
        let mut map = GameMap::bare(
            "t",
            terrain,
            vec![
                ReincarnationSite::at_cell(TribeId::Blue, (10, 10), 100),
                ReincarnationSite::at_cell(TribeId::Red, (20, 10), 100),
            ],
        );
        map.tribes = crate::tribes::Tribes::from_sites(&map.sites);
        map.ai.push(crate::ai::NativeAi::new(TribeId::Blue));
        map.ai_set_attr(TribeId::Blue, crate::ai_muster::DONT_GROUP_AT_DT, 1);
        let enemy_shaman = map
            .spawn(TribeId::Red, UnitKind::Shaman, (20 * 512, 10 * 512))
            .id;
        map.spawn(TribeId::Blue, UnitKind::Warrior, (10 * 512, 10 * 512));
        let script = turn_zero_do(Call {
            id: CommandId::from_name("ATTACK").unwrap(),
            args: vec![
                Arg::Team(Team::Color(pop3_ai_script::token::TeamColor::Red)),
                Arg::Field(Field::Const(5)),
                Arg::TargetType(TargetType::Person),
                Arg::Field(Field::Internal(InternalVar(1225))),
                Arg::Field(Field::Const(999)),
            ],
        });
        map.tribe_scripts = vec![TribeScript {
            owner: TribeId::Blue,
            script,
            interp: Interpreter::new(),
            partial: false,
        }];
        // STATE_AUTO_ATTACK off and INT_ATTR_MAX_ATTACKS 0 by default: the attack does nothing yet.
        map.tend_ai_scripts();
        assert!(
            map.units
                .iter()
                .all(|u| !matches!(u.action, crate::unit::Action::Attacking { .. }))
        );
        map.ai_set_state(TribeId::Blue, crate::ai::state::AUTO_ATTACK, true);
        map.ai_set_attr(TribeId::Blue, InternalVar(1025), 999);
        map.tend_ai_scripts();
        let attacker = map
            .units
            .iter()
            .find(|u| u.owner == Owner::Tribe(TribeId::Blue))
            .unwrap();
        assert!(
            matches!(attacker.action, crate::unit::Action::Attacking { target: crate::unit::Target::Unit(id), .. } if id == enemy_shaman)
        );
    }

    #[test]
    fn set_spell_entry_reaches_the_native_ai() {
        let script = turn_zero_do(Call {
            id: CommandId::from_name("SET_SPELL_ENTRY").unwrap(),
            args: vec![
                Arg::Field(Field::Const(0)),
                Arg::Field(Field::Internal(InternalVar(1185))),
                Arg::Field(Field::Const(0)),
                Arg::Field(Field::Const(8)),
                Arg::Field(Field::Const(2)),
                Arg::Field(Field::Const(1)),
            ],
        });
        let mut map = map_with_ai_and_script(TribeId::Blue, script);
        map.spawn(TribeId::Blue, UnitKind::Shaman, (10 * 512, 10 * 512));
        map.sites
            .push(ReincarnationSite::at_cell(TribeId::Red, (12, 10), 100));
        map.tribes = crate::tribes::Tribes::from_sites(&map.sites);
        for _ in 0..2 {
            map.spawn(TribeId::Red, UnitKind::Brave, (12 * 512, 10 * 512));
        }
        map.tend_ai_scripts();
        let before = map.tribe_state[TribeId::Blue as usize]
            .spells
            .slot(SpellKind::Blast)
            .unwrap()
            .charges;
        for _ in 0..20 {
            map.tick();
        }
        assert!(
            map.tribe_state[TribeId::Blue as usize]
                .spells
                .slot(SpellKind::Blast)
                .unwrap()
                .charges
                < before,
            "the script's slot reached the shaman's own auto-cast"
        );
    }

    #[test]
    fn give_mana_to_player_adds_to_the_named_players_mana_pool() {
        let script = turn_zero_do(Call {
            id: CommandId::from_name("GIVE_MANA_TO_PLAYER").unwrap(),
            args: vec![
                Arg::Team(Team::Color(pop3_ai_script::token::TeamColor::Blue)),
                Arg::Field(Field::Const(5000)),
            ],
        });
        let mut map = map_with_ai_and_script(TribeId::Blue, script);
        map.tend_ai_scripts();
        assert_eq!(
            map.tribe_state[TribeId::Blue as usize].mana.incoming,
            crate::mana::Mana(5000)
        );
    }

    #[test]
    fn give_one_shot_grants_a_free_cast_of_a_spell_not_already_known() {
        let script = turn_zero_do(Call {
            id: CommandId::from_name("GIVE_ONE_SHOT").unwrap(),
            args: vec![
                Arg::Field(Field::Internal(InternalVar(1186))),
                Arg::Team(Team::Color(pop3_ai_script::token::TeamColor::Blue)),
            ],
        }); // INT_LIGHTNING
        let mut map = map_with_ai_and_script(TribeId::Blue, script);
        map.tend_ai_scripts();
        assert_eq!(
            map.tribe_state[TribeId::Blue as usize]
                .spells
                .slot(SpellKind::Lightning)
                .unwrap()
                .availability,
            Availability::Provided { shots: 1 }
        );
    }

    #[test]
    fn give_player_spell_makes_it_known() {
        let script = turn_zero_do(Call {
            id: CommandId::from_name("GIVE_PLAYER_SPELL").unwrap(),
            args: vec![
                Arg::Team(Team::Color(pop3_ai_script::token::TeamColor::Blue)),
                Arg::Field(Field::Internal(InternalVar(1186))),
            ],
        }); // INT_LIGHTNING
        let mut map = map_with_ai_and_script(TribeId::Blue, script);
        map.tend_ai_scripts();
        assert_eq!(
            map.tribe_state[TribeId::Blue as usize]
                .spells
                .slot(SpellKind::Lightning)
                .unwrap()
                .availability,
            Availability::Known
        );
    }

    #[test]
    fn remove_player_thing_hides_a_known_spell() {
        let script = turn_zero_do(Call {
            id: CommandId::from_name("REMOVE_PLAYER_THING").unwrap(),
            args: vec![
                Arg::Team(Team::Color(pop3_ai_script::token::TeamColor::Blue)),
                Arg::Field(Field::Internal(InternalVar(1185))),
            ],
        }); // INT_BLAST, Known by demo()
        let mut map = map_with_ai_and_script(TribeId::Blue, script);
        assert_eq!(
            map.tribe_state[TribeId::Blue as usize]
                .spells
                .slot(SpellKind::Blast)
                .unwrap()
                .availability,
            Availability::Known
        );
        map.tend_ai_scripts();
        assert_eq!(
            map.tribe_state[TribeId::Blue as usize]
                .spells
                .slot(SpellKind::Blast)
                .unwrap()
                .availability,
            Availability::Hidden
        );
    }

    #[test]
    fn trigger_level_won_declares_blue_the_winner() {
        let script = turn_zero_do(Call {
            id: CommandId::from_name("TRIGGER_LEVEL_WON").unwrap(),
            args: vec![],
        });
        let mut map = map_with_ai_and_script(TribeId::Blue, script);
        map.tend_ai_scripts();
        assert_eq!(map.outcome.map(|o| o.winner), Some(Some(TribeId::Blue)));
    }

    #[test]
    fn trigger_level_lost_declares_the_scripts_own_tribe_the_winner() {
        let script = turn_zero_do(Call {
            id: CommandId::from_name("TRIGGER_LEVEL_LOST").unwrap(),
            args: vec![],
        });
        let mut map = map_with_ai_and_script(TribeId::Red, script);
        map.tend_ai_scripts();
        assert_eq!(map.outcome.map(|o| o.winner), Some(Some(TribeId::Red)));
    }

    fn script_of(calls: Vec<Call>) -> Script {
        Script {
            version: 12,
            block: Block(calls.into_iter().map(Stmt::Do).collect()),
        }
    }

    fn call(name: &str, args: Vec<Arg>) -> Call {
        Call {
            id: CommandId::from_name(name).unwrap(),
            args,
        }
    }

    #[test]
    fn a_scripted_information_message_auto_opens_deletes_on_ok_and_holds_the_turn() {
        use crate::message::{Buttons, Dialog, MessageKind, MessageText};
        let script = script_of(vec![
            call("CREATE_MSG_INFORMATION", vec![Arg::Field(Field::Const(78))]),
            call("SET_MSG_AUTO_OPEN_DLG", vec![]),
            call("SET_MSG_DELETE_ON_OK", vec![]),
        ]);
        let mut map = map_with_ai_and_script(TribeId::Red, script);
        map.tend_ai_scripts();
        let m = &map.messages.list()[0];
        assert_eq!(
            (m.kind, m.text, m.buttons()),
            (
                MessageKind::Information,
                Some(MessageText::Script(78)),
                Buttons::Ok
            )
        );
        assert_eq!(map.messages.dialog(), Some(Dialog::Message(m.id)));
        assert!(map.messages.holds_turn());
        map.apply(&crate::command::Command::CloseMessage {
            player: TribeId::Blue,
            delete: false,
        });
        assert!(map.messages.list().is_empty() && !map.messages.holds_turn());
    }

    #[test]
    fn zoom_timeout_and_clear_act_on_the_last_message() {
        use crate::message::MessageZoom;
        let script = script_of(vec![
            call(
                "CREATE_MSG_INFORMATION_ZOOM",
                vec![
                    Arg::Field(Field::Const(38)),
                    Arg::Field(Field::Const(10)),
                    Arg::Field(Field::Const(20)),
                    Arg::Field(Field::Const(2100)),
                ],
            ),
            call("SET_MSG_TIMEOUT", vec![Arg::Field(Field::Const(3))]),
        ]);
        let mut map = map_with_ai_and_script(TribeId::Red, script);
        map.tend_ai_scripts();
        assert_eq!(
            map.messages.list()[0].zoom,
            Some(MessageZoom {
                at: (11 * 256, 21 * 256),
                angle: 52
            })
        );
        assert_eq!(
            map.messages.list()[0].expiry.map(|c| c.total().get()),
            Some(3),
            "SET_MSG_TIMEOUT after the zoom's 3000"
        );
        let clear = script_of(vec![call("CLEAR_ALL_MSG", vec![])]);
        let mut env_map = map_with_ai_and_script(TribeId::Red, clear);
        env_map.messages = map.messages.clone();
        env_map.tend_ai_scripts();
        assert!(env_map.messages.list().is_empty());
    }

    #[test]
    fn a_script_reads_its_mana_its_spells_costs_and_its_vehicles() {
        use crate::vehicle::VehicleKind;
        use pop3_ai_script::interp::Env;
        let mut map = map_with_ai_and_script(TribeId::Red, script_of(vec![]));
        map.tribes = crate::tribes::Tribes::from_owners([TribeId::Blue, TribeId::Red])
            .with_ai_scripts([0, 1, 0, 0]);
        map.tribe_state[TribeId::Red as usize].mana.bank = Mana(123_456);
        map.add_vehicle(crate::vehicle::Vehicle::new(
            VehicleKind::Boat,
            TribeId::Red,
            (2048, 2048),
            crate::angle::Angle::ZERO,
        ));
        map.add_vehicle(crate::vehicle::Vehicle::new(
            VehicleKind::Boat,
            TribeId::Red,
            (4096, 2048),
            crate::angle::Angle::ZERO,
        ));
        map.add_vehicle(crate::vehicle::Vehicle::new(
            VehicleKind::Balloon,
            TribeId::Yellow,
            (8192, 2048),
            crate::angle::Angle::ZERO,
        ));
        let cost = |map: &GameMap, kind| {
            let book = &map.tribe_state[TribeId::Red as usize].spells;
            book.slot(kind).unwrap().stats.cost as i32
        };
        let (blast, volcano, armageddon, shield) = (
            cost(&map, SpellKind::Blast),
            cost(&map, SpellKind::Volcano),
            cost(&map, SpellKind::Armageddon),
            cost(&map, SpellKind::MagicalShield),
        );
        assert!(blast > 0 && volcano > blast);
        // A human never banks: what it holds elsewhere does not show.
        map.tribe_state[TribeId::Blue as usize]
            .mana
            .add(Mana(5_000));
        let env = ScriptEnv {
            map: &mut map,
            owner: TribeId::Red,
            partial: std::cell::Cell::new(false),
            dirty: Vec::new(),
            vanished: Vec::new(),
        };
        for (var, want) in [
            ("INT_MY_MANA", 123_456),
            ("INT_RED_MANA", 123_456),
            ("INT_BLUE_MANA", 0),
            ("INT_M_SPELL_BURN_COST", blast * 6 / 5),
            ("INT_M_SPELL_BLAST_COST", blast),
            ("INT_M_SPELL_VOLCANO_COST", volcano),
            ("INT_M_SPELL_SHIELD_COST", shield),
            ("INT_M_SPELL_WRATH_OF_GOD_COST", armageddon),
            ("INT_M_VEHICLE_BOAT", 2),
            ("INT_M_VEHICLE_AIRSHIP", 0),
            ("INT_Y_VEHICLE_AIRSHIP", 1),
            ("INT_CP_FREE_ENTRIES", 10),
            ("INT_NUM_SHAMEN_DEFENDERS", 0),
        ] {
            let index = (0..1300).map(InternalVar).find(|v| v.name() == Some(var));
            assert_eq!(env.int_var(index.unwrap()), want, "{var}");
        }
    }

    #[test]
    fn mana_shows_in_a_script_once_the_turn_has_banked_it_and_cannot_be_set() {
        use pop3_ai_script::interp::Env;
        fn env(map: &mut GameMap) -> ScriptEnv<'_> {
            ScriptEnv {
                map,
                owner: TribeId::Red,
                partial: std::cell::Cell::new(false),
                dirty: Vec::new(),
                vanished: Vec::new(),
            }
        }
        const MY_MANA: InternalVar = InternalVar(1048);
        const BLAST_COST: InternalVar = InternalVar(1050);
        let mut map = map_with_ai_and_script(TribeId::Red, script_of(vec![]));
        map.tribes = crate::tribes::Tribes::from_owners([TribeId::Blue, TribeId::Red])
            .with_ai_scripts([0, 1, 0, 0]);
        let pays = |map: &mut GameMap| {
            let env = env(map);
            env.int_var(MY_MANA) > env.int_var(BLAST_COST)
        };
        let red = TribeId::Red as usize;
        map.tribe_state[red].mana = crate::mana::ManaPool::default();
        map.tribe_state[red].mana.add(Mana(30_000));
        assert_eq!(env(&mut map).int_var(MY_MANA), 0, "not banked yet");
        map.tick();
        assert!(pays(&mut map));
        env(&mut map).write_attr(MY_MANA, 7);
        assert!(pays(&mut map), "read only");
        let left = map.tribe_state[red].mana.bank;
        map.tribe_state[red].mana.spend(left);
        assert!(pays(&mut map), "a debt shows the turn after");
        map.tick();
        assert!(!pays(&mut map));
    }

    #[test]
    fn building_and_person_counts_read_the_map_and_partial_lasts_one_read() {
        use crate::building::Building;
        use pop3_ai_script::interp::Env;
        let mut map = map_with_ai_and_script(TribeId::Red, script_of(vec![]));
        map.buildings.push(Building::new(
            BuildingKind::Hut { size: 1 },
            TribeId::Blue,
            1024,
            1024,
            0,
        ));
        map.buildings.push(Building::site(
            BuildingKind::Hut { size: 1 },
            TribeId::Blue,
            4096,
            4096,
            0,
        ));
        map.buildings.push(Building::new(
            BuildingKind::WarriorTraining,
            TribeId::Red,
            8192,
            8192,
            0,
        ));
        let count = |map: &GameMap, kind| {
            map.units
                .iter()
                .filter(|u| u.owner == TribeId::Red && u.kind == kind && u.is_alive())
                .count() as i32
        };
        map.spawn(TribeId::Red, UnitKind::Warrior, (2048, 2048));
        let (warriors, shamans) = (
            count(&map, UnitKind::Warrior),
            count(&map, UnitKind::Shaman),
        );
        let mut env = ScriptEnv {
            map: &mut map,
            owner: TribeId::Red,
            partial: std::cell::Cell::new(false),
            dirty: Vec::new(),
            vanished: Vec::new(),
        };
        assert_eq!(
            env.int_var(InternalVar(1082)),
            1,
            "INT_B_BUILDING_SMALL_HUT: built only"
        );
        env.do_call(&call("PARTIAL_BUILDING_COUNT", vec![]));
        env.int_var(InternalVar(1147));
        assert_eq!(
            env.int_var(InternalVar(1082)),
            2,
            "with the site, a person count between"
        );
        assert_eq!(env.int_var(InternalVar(1082)), 1, "for one read");
        assert_eq!(
            env.int_var(InternalVar(1072)),
            1,
            "INT_M_BUILDING_WARRIOR_TRAIN: the script's own tribe"
        );
        assert_eq!(
            env.int_var(InternalVar(1088)),
            0,
            "INT_B_BUILDING_WARRIOR_TRAIN"
        );
        assert_eq!(
            env.int_var(InternalVar(1147)),
            warriors,
            "INT_M_PERSON_WARRIOR"
        );
        assert_eq!(
            env.int_var(InternalVar(1151)),
            shamans,
            "INT_M_PERSON_SHAMAN"
        );
        assert_eq!(env.int_var(InternalVar(1170)), 0, "INT_G_PERSON_WARRIOR");
    }

    #[test]
    fn partial_building_count_carries_into_the_next_turn_until_read() {
        let mut map = flat_map(TribeId::Red);
        map.tribe_scripts = vec![TribeScript {
            owner: TribeId::Red,
            script: script_of(vec![call("PARTIAL_BUILDING_COUNT", vec![])]),
            interp: Interpreter::new(),
            partial: false,
        }];
        map.tend_ai_scripts();
        assert!(map.tribe_scripts[0].partial, "kept for the next turn");
    }

    #[test]
    fn auto_messages_off_silences_the_message_and_input_lock_commands() {
        let script = script_of(vec![
            call("AUTO_MESSAGES", vec![Arg::OnOff(false)]),
            call("CREATE_MSG_NARRATIVE", vec![Arg::Field(Field::Const(17))]),
            call("OPEN_DIALOG", vec![Arg::Field(Field::Const(17))]),
            call("DISABLE_USER_INPUTS", vec![]),
        ]);
        let mut map = map_with_ai_and_script(TribeId::Red, script);
        map.tend_ai_scripts();
        assert!(map.messages.list().is_empty() && !map.messages.holds_turn());
        assert!(!map.user_inputs_disabled);
    }

    #[test]
    fn set_timer_going_and_has_timer_reached_zero_round_trip() {
        let script = turn_zero_do(Call {
            id: CommandId::from_name("SET_TIMER_GOING").unwrap(),
            args: vec![Arg::Field(Field::Const(1))],
        });
        let mut map = map_with_ai_and_script(TribeId::Blue, script);
        map.tend_ai_scripts();
        assert!(!map.ai_timer_reached_zero(TribeId::Blue), "not yet");
        for _ in 0..13 {
            map.tick();
        }
        assert!(map.ai_timer_reached_zero(TribeId::Blue));
    }

    #[test]
    fn i_have_one_shot_reports_a_provided_spell_through_its_var_field() {
        let query = Call {
            id: CommandId::from_name("I_HAVE_ONE_SHOT").unwrap(),
            args: vec![
                Arg::OneShotType(OneShotType::Spell),
                Arg::Field(Field::Internal(InternalVar(1199))),
                Arg::VarField(pop3_ai_script::field::UserVar(0)),
            ],
        }; // INT_VOLCANO, Provided{shots:1} in demo()
        let script = Script {
            version: 12,
            block: Block(vec![
                Stmt::Do(query),
                Stmt::Assign {
                    op: pop3_ai_script::ast::AssignOp::Set,
                    dest: Field::Internal(InternalVar(1025)),
                    src: Field::UserVar(pop3_ai_script::field::UserVar(0)),
                },
            ]),
        };
        let mut map = map_with_ai_and_script(TribeId::Blue, script);
        map.tend_ai_scripts();
        assert_eq!(map.ai_attr(TribeId::Blue, InternalVar(1025)), 1);
    }

    #[test]
    fn i_have_one_shot_building_type_is_1_only_while_a_building_one_shot_is_held() {
        let query = || Call {
            id: CommandId::from_name("I_HAVE_ONE_SHOT").unwrap(),
            args: vec![
                Arg::OneShotType(OneShotType::Building),
                Arg::Field(Field::Const(1211)),
                Arg::VarField(pop3_ai_script::field::UserVar(0)),
            ],
        }; // INT_TEMPLE
        let mut map = flat_map(TribeId::Red);
        map.ai.push(crate::ai::NativeAi::new(TribeId::Red));
        assert_eq!(run_query(&mut map, TribeId::Red, query()), 0);
        map.give(
            TribeId::Red,
            crate::building::Reward::OneShotBuilding(BuildingKind::Temple),
        );
        assert_eq!(run_query(&mut map, TribeId::Red, query()), 1);
        map.place_building(TribeId::Red, BuildingKind::Temple, (20 * 512, 20 * 512), 0)
            .unwrap();
        assert_eq!(
            run_query(&mut map, TribeId::Red, query()),
            0,
            "used up once placed"
        );
    }

    #[test]
    fn nav_check_answers_1_for_a_reachable_shaman_and_minus_1_without_one() {
        let query = |team| Call {
            id: CommandId::from_name("NAV_CHECK").unwrap(),
            args: vec![
                Arg::Team(Team::Color(team)),
                Arg::TargetType(TargetType::Person),
                Arg::Field(Field::Const(0)),
                Arg::Field(Field::Const(0)),
                Arg::VarField(pop3_ai_script::field::UserVar(0)),
            ],
        };
        use pop3_ai_script::token::TeamColor;
        let mut map = flat_map(TribeId::Red);
        map.ai.push(crate::ai::NativeAi::new(TribeId::Red));
        map.spawn(TribeId::Red, UnitKind::Brave, (10 * 512, 11 * 512));
        map.spawn(TribeId::Blue, UnitKind::Shaman, (20 * 512, 20 * 512));
        assert_eq!(run_query(&mut map, TribeId::Red, query(TeamColor::Blue)), 1);
        assert_eq!(
            run_query(&mut map, TribeId::Red, query(TeamColor::Green)),
            -1
        );
    }

    #[test]
    fn is_shaman_available_for_attack_true_when_alive_and_not_locked() {
        let query = Call {
            id: CommandId::from_name("IS_SHAMAN_AVAILABLE_FOR_ATTACK").unwrap(),
            args: vec![Arg::VarField(pop3_ai_script::field::UserVar(0))],
        };
        let script = Script {
            version: 12,
            block: Block(vec![
                Stmt::Do(query),
                Stmt::Assign {
                    op: pop3_ai_script::ast::AssignOp::Set,
                    dest: Field::Internal(InternalVar(1025)),
                    src: Field::UserVar(pop3_ai_script::field::UserVar(0)),
                },
            ]),
        };
        let mut map = map_with_ai_and_script(TribeId::Blue, script);
        map.spawn(TribeId::Blue, UnitKind::Shaman, (10 * 512, 10 * 512));
        map.tend_ai_scripts();
        assert_eq!(map.ai_attr(TribeId::Blue, InternalVar(1025)), 1);
    }

    #[test]
    fn count_angels_counts_only_the_named_tribes_own_living_angels() {
        let query = Call {
            id: CommandId::from_name("COUNT_ANGELS").unwrap(),
            args: vec![
                Arg::Team(Team::Color(pop3_ai_script::token::TeamColor::Red)),
                Arg::VarField(pop3_ai_script::field::UserVar(0)),
            ],
        };
        let script = Script {
            version: 12,
            block: Block(vec![
                Stmt::Do(query),
                Stmt::Assign {
                    op: pop3_ai_script::ast::AssignOp::Set,
                    dest: Field::Internal(InternalVar(1025)),
                    src: Field::UserVar(pop3_ai_script::field::UserVar(0)),
                },
            ]),
        };
        let mut map = map_with_ai_and_script(TribeId::Blue, script);
        map.spawn(TribeId::Red, UnitKind::AngelOfDeath, (10 * 512, 10 * 512));
        map.spawn(TribeId::Blue, UnitKind::AngelOfDeath, (10 * 512, 10 * 512));
        map.tend_ai_scripts();
        assert_eq!(map.ai_attr(TribeId::Blue, InternalVar(1025)), 1);
    }

    #[test]
    fn is_building_near_finds_a_building_of_the_named_kind_within_radius() {
        let mut map = flat_map(TribeId::Blue);
        map.ai.push(crate::ai::NativeAi::new(TribeId::Blue));
        // Away from the site at (10, 10): `SPAWN_FLAT_RADIUS` (3 cells) around it refuses any placement.
        let placed = map.place_building(
            TribeId::Blue,
            BuildingKind::DrumTower,
            (21 * 512, 20 * 512),
            0,
        );
        assert!(
            placed.is_some(),
            "test setup: the drum tower must actually get placed"
        );
        let query = Call {
            id: CommandId::from_name("IS_BUILDING_NEAR").unwrap(),
            args: vec![
                Arg::Field(Field::Internal(InternalVar(1210))),
                Arg::Field(Field::Const(40)),
                Arg::Field(Field::Const(40)),
                Arg::Team(Team::Color(pop3_ai_script::token::TeamColor::Blue)),
                Arg::Field(Field::Const(2)),
                Arg::VarField(pop3_ai_script::field::UserVar(0)),
            ],
        }; // INT_DRUM_TOWER near half cells (40, 40) = cell (20, 20), radius 2 cells
        let script = Script {
            version: 12,
            block: Block(vec![
                Stmt::Do(query),
                Stmt::Assign {
                    op: pop3_ai_script::ast::AssignOp::Set,
                    dest: Field::Internal(InternalVar(1025)),
                    src: Field::UserVar(pop3_ai_script::field::UserVar(0)),
                },
            ]),
        };
        map.tribe_scripts = vec![TribeScript {
            owner: TribeId::Blue,
            script,
            interp: Interpreter::new(),
            partial: false,
        }];
        map.tend_ai_scripts();
        assert_eq!(map.ai_attr(TribeId::Blue, InternalVar(1025)), 1);
    }

    /// `flat_map` with a synthetic marker table, the same shape `GameMap::load_original` builds from a
    /// real header (`map::tests::marker_cell_resolves_...`) - never real level bytes (`AGENTS.md`).
    fn map_with_markers(owner: TribeId, entries: &[(usize, (u8, u8))]) -> GameMap {
        let mut map = flat_map(owner);
        map.ai.push(crate::ai::NativeAi::new(owner));
        let mut markers = [(0u8, 0u8); pop3_format::header::MARKERS];
        for &(i, cell) in entries {
            markers[i] = cell;
        }
        map.markers = Some(markers);
        map
    }

    /// Red with a shaman at its site (10, 10), an Erosion one-shot and marker 5 at (24, 10).
    fn spell_attack_map() -> GameMap {
        let mut map = map_with_markers(TribeId::Red, &[(5, (24, 10))]);
        if map.shaman_of(TribeId::Red).is_none() {
            map.spawn(
                TribeId::Red,
                UnitKind::Shaman,
                (10 * 512 + 256, 10 * 512 + 256),
            );
        }
        map.tribe_state[TribeId::Red as usize]
            .spells
            .set(SpellKind::Erosion, Availability::Provided { shots: 1 });
        map
    }

    fn spell_attack(map: &mut GameMap, marker: i32) {
        map.tribe_scripts = vec![TribeScript {
            owner: TribeId::Red,
            script: script_of(vec![call(
                "SPELL_ATTACK",
                vec![
                    Arg::Field(Field::Internal(InternalVar(1193))),
                    Arg::Field(Field::Const(marker)),
                    Arg::Field(Field::Const(0)),
                ],
            )]),
            interp: Interpreter::new(),
            partial: false,
        }];
        map.tend_ai_scripts();
        map.tribe_scripts.clear();
    }

    fn shaman_cell(map: &GameMap) -> (u16, u16) {
        let s = map.shaman_of(TribeId::Red).unwrap();
        (s.x / 512, s.z / 512)
    }

    fn run_marker_call(map: &mut GameMap, name: &str, marker: i32) {
        map.tribe_scripts = vec![TribeScript {
            owner: TribeId::Red,
            script: script_of(vec![call(name, vec![Arg::Field(Field::Const(marker))])]),
            interp: Interpreter::new(),
            partial: false,
        }];
        map.tend_ai_scripts();
        map.tribe_scripts.clear();
    }

    fn within(map: &GameMap, unit: crate::unit::UnitId, cell: (u16, u16), cells: u16) -> bool {
        let u = map.unit(unit).unwrap();
        (u.x / 512).abs_diff(cell.0) <= cells && (u.z / 512).abs_diff(cell.1) <= cells
    }

    #[test]
    fn state_spell_defence_reads_its_point_before_the_switch() {
        let mut map = spell_attack_map();
        map.tribe_scripts = vec![TribeScript {
            owner: TribeId::Red,
            script: script_of(vec![call(
                "STATE_SPELL_DEFENCE",
                vec![
                    Arg::Field(Field::Const(40)),
                    Arg::Field(Field::Const(24)),
                    Arg::OnOff(true),
                ],
            )]),
            interp: Interpreter::new(),
            partial: false,
        }];
        map.tend_ai_scripts();
        map.tribe_scripts.clear();
        assert!(map.ai_state(TribeId::Red, crate::ai::state::SPELL_DEFENCE));
        map.run(crate::time::Ticks::new(300));
        assert_eq!(
            shaman_cell(&map),
            (20, 12),
            "half cells: (40, 24) is cell (20, 12)"
        );
    }

    #[test]
    fn convert_at_marker_sends_the_shaman_to_cast_convert_there() {
        let converted = |state: bool| {
            let mut map = spell_attack_map();
            map.tribe_state[TribeId::Red as usize]
                .spells
                .set(SpellKind::Convert, Availability::Provided { shots: 1 });
            for (x, z) in [(24, 10), (25, 10), (24, 11)] {
                map.spawn(
                    crate::tribes::Owner::Wild,
                    UnitKind::Wildman,
                    (x * 512, z * 512),
                );
            }
            map.ai_set_state(TribeId::Red, crate::ai::state::SHAMAN_GET_WILDS, state);
            run_marker_call(&mut map, "CONVERT_AT_MARKER", 5);
            (0..3000).any(|_| {
                map.tick();
                map.casts(TribeId::Red, SpellKind::Convert) == 1
            })
        };
        assert!(!converted(false), "only through the get-wildmen task");
        assert!(converted(true));
    }

    #[test]
    fn send_all_people_to_marker_takes_everyone_in_the_open_shaman_included() {
        let mut map = spell_attack_map();
        let braves: Vec<_> = (0..3)
            .map(|k| {
                map.spawn(TribeId::Red, UnitKind::Brave, ((8 + k) * 512, 12 * 512))
                    .id
            })
            .collect();
        let shaman = map.shaman_of(TribeId::Red).unwrap().id;
        run_marker_call(&mut map, "SEND_ALL_PEOPLE_TO_MARKER", 5);
        map.run(crate::time::Ticks::new(600));
        for id in braves.into_iter().chain([shaman]) {
            assert!(within(&map, id, (24, 10), 3), "{id:?} at the marker");
        }
    }

    #[test]
    fn preach_at_marker_sends_one_preacher_only_with_state_preach_on() {
        let mut map = spell_attack_map();
        let preachers: Vec<_> = [(8, 12), (12, 12)]
            .into_iter()
            .map(|(x, z)| {
                map.spawn(TribeId::Red, UnitKind::Preacher, (x * 512, z * 512))
                    .id
            })
            .collect();
        run_marker_call(&mut map, "PREACH_AT_MARKER", 5);
        map.run(crate::time::Ticks::new(400));
        assert!(
            !preachers.iter().any(|&p| within(&map, p, (24, 10), 3)),
            "STATE_PREACH off"
        );
        map.ai_set_state(TribeId::Red, crate::ai::state::PREACH, true);
        run_marker_call(&mut map, "PREACH_AT_MARKER", 5);
        map.run(crate::time::Ticks::new(400));
        assert!(
            within(&map, preachers[1], (24, 10), 3),
            "none within 9 cells: the nearest went"
        );
        assert!(!within(&map, preachers[0], (24, 10), 3), "only one");
    }

    #[test]
    fn spell_attack_walks_the_shaman_to_the_marker_casts_there_then_sends_her_home() {
        let mut map = spell_attack_map();
        spell_attack(&mut map, 5);
        let mut cast_from = None;
        for _ in 0..3000 {
            map.tick();
            if cast_from.is_none() && map.casts(TribeId::Red, SpellKind::Erosion) == 1 {
                cast_from = Some(shaman_cell(&map));
            }
        }
        let (x, _) = cast_from.expect("cast");
        assert!(x > 14, "walked towards the marker first, cast from {x}");
        assert_eq!(map.casts(TribeId::Red, SpellKind::Erosion), 1, "once");
        let (x, z) = shaman_cell(&map);
        assert!(
            (x as i32 - 10).abs() <= 2 && (z as i32 - 10).abs() <= 2,
            "back home, at ({x}, {z})"
        );
    }

    #[test]
    fn a_shaman_on_a_spell_attack_drawn_into_a_fight_fights_it_out() {
        let mut map = spell_attack_map();
        spell_attack(&mut map, 5);
        map.tick();
        let (shaman, at) = map
            .shaman_of(TribeId::Red)
            .map(|s| (s.id, (s.x.wrapping_add(200), s.z)))
            .unwrap();
        let warrior = map.spawn(TribeId::Blue, UnitKind::Warrior, at).id;
        map.apply(&crate::command::Command::OrderUnit {
            player: TribeId::Blue,
            unit: warrior,
            order: crate::unit::Order::Attack {
                target: crate::unit::Target::Unit(shaman),
            },
        });
        let fought = (0..60).any(|_| {
            map.tick();
            matches!(
                map.unit(shaman).map(|s| s.action),
                Some(crate::unit::Action::Melee { .. })
            )
        });
        assert!(fought, "not out of the challenge each turn, to walk on");
    }

    #[test]
    fn spell_attack_is_dropped_while_one_is_under_way_or_without_a_charge() {
        let mut map = spell_attack_map();
        map.markers.as_mut().unwrap()[6] = (10, 24);
        spell_attack(&mut map, 5);
        spell_attack(&mut map, 6);
        for _ in 0..3000 {
            map.tick();
        }
        assert_eq!(map.casts(TribeId::Red, SpellKind::Erosion), 1);
        spell_attack(&mut map, 6);
        for _ in 0..600 {
            map.tick();
        }
        assert_eq!(
            map.casts(TribeId::Red, SpellKind::Erosion),
            1,
            "its one-shot spent"
        );
    }

    fn run_calls(map: &mut GameMap, calls: Vec<(&str, Vec<i32>)>) {
        map.tribe_scripts = vec![TribeScript {
            owner: TribeId::Red,
            script: script_of(
                calls
                    .into_iter()
                    .map(|(name, args)| {
                        call(
                            name,
                            args.into_iter()
                                .map(|n| Arg::Field(Field::Const(n)))
                                .collect(),
                        )
                    })
                    .collect(),
            ),
            interp: Interpreter::new(),
            partial: false,
        }];
        map.tend_ai_scripts();
        map.tribe_scripts.clear();
    }

    /// Red, marker 5 at (24, 10), 6 at (10, 24) and 7 at (24, 24), 3 braves and 2 warriors of Red at (12, 12).
    fn guard_map() -> (GameMap, Vec<crate::unit::UnitId>) {
        let mut map =
            map_with_markers(TribeId::Red, &[(5, (24, 10)), (6, (10, 24)), (7, (24, 24))]);
        map.units.retain(|u| u.owner != TribeId::Red);
        let ids = [
            UnitKind::Brave,
            UnitKind::Brave,
            UnitKind::Brave,
            UnitKind::Warrior,
            UnitKind::Warrior,
        ]
        .map(|k| map.spawn(TribeId::Red, k, (12 * 512, 12 * 512)).id);
        (map, ids.to_vec())
    }

    fn near(map: &GameMap, id: crate::unit::UnitId, cell: (u16, u16)) -> bool {
        let u = map.unit(id).unwrap();
        (u.x / 512).abs_diff(cell.0) <= 1 && (u.z / 512).abs_diff(cell.1) <= 1
    }

    #[test]
    fn marker_entries_send_the_slots_groups_to_guard_their_first_marker_and_clear_releases_them() {
        let (mut map, ids) = guard_map();
        run_calls(
            &mut map,
            vec![
                ("SET_MARKER_ENTRY", vec![0, 5, 6, 2, 1, 0, 0]),
                ("SET_MARKER_ENTRY", vec![1, 7, -1, 1, 0, 0, 0]),
            ],
        );
        map.run(crate::time::Ticks::new(10));
        assert!(
            ids.iter()
                .all(|&id| map.unit(id).unwrap().queued_patrol().is_empty()),
            "defined only"
        );
        run_calls(&mut map, vec![("MARKER_ENTRIES", vec![0, 1, -1, -1])]);
        map.run(crate::time::Ticks::new(400));
        let at5 = ids.iter().filter(|&&id| near(&map, id, (24, 10))).count();
        let at7 = ids.iter().filter(|&&id| near(&map, id, (24, 24))).count();
        assert_eq!(
            (at5, at7),
            (3, 1),
            "2 braves and a warrior hold the first marker, a brave the other"
        );
        assert!(
            !near(&map, ids[4], (24, 10)) && !near(&map, ids[4], (24, 24)),
            "the second warrior stays"
        );
        run_calls(&mut map, vec![("CLEAR_GUARDING_FROM", vec![0, -1, -1, -1])]);
        let guarding = ids
            .iter()
            .filter(|&&id| !map.unit(id).unwrap().queued_patrol().is_empty())
            .count();
        assert_eq!(guarding, 1, "slot 0's released, slot 1's still guarding");
    }

    #[test]
    fn activating_a_guard_entry_again_only_replaces_its_losses() {
        let (mut map, ids) = guard_map();
        let guarding = |map: &GameMap| {
            ids.iter()
                .filter(|&&id| map.unit(id).is_some_and(|u| !u.queued_patrol().is_empty()))
                .count()
        };
        let again = |map: &mut GameMap| {
            run_calls(map, vec![("MARKER_ENTRIES", vec![0, 0, -1, -1])]);
            map.run(crate::time::Ticks::new(20));
        };
        run_calls(
            &mut map,
            vec![("SET_MARKER_ENTRY", vec![0, 5, 6, 2, 1, 0, 0])],
        );
        again(&mut map);
        assert_eq!(guarding(&map), 3, "named twice, sent once");
        again(&mut map);
        assert_eq!(guarding(&map), 3, "whole: nothing to do");
        let lost = *ids
            .iter()
            .find(|&&id| {
                let u = map.unit(id).unwrap();
                u.kind == UnitKind::Warrior && !u.queued_patrol().is_empty()
            })
            .unwrap();
        map.units.retain(|u| u.id != lost);
        again(&mut map);
        assert_eq!(guarding(&map), 3, "one more for the one lost");
        for u in &mut map.units {
            u.set_post(Some((0, 0)));
        }
        run_calls(
            &mut map,
            vec![
                ("SET_MARKER_ENTRY", vec![1, 7, -1, 1, 0, 0, 0]),
                ("MARKER_ENTRIES", vec![1, -1, -1, -1]),
            ],
        );
        map.run(crate::time::Ticks::new(1));
        for u in &mut map.units {
            u.set_post(None);
        }
        map.run(crate::time::Ticks::new(20));
        assert_eq!(guarding(&map), 3, "nobody free: skipped, not kept waiting");
    }

    #[test]
    fn guard_with_ghosts_takes_ghosts_of_any_kind_and_no_one_else() {
        let (mut map, ids) = guard_map();
        for &id in &ids[2..4] {
            map.unit_mut(id).unwrap().statuses.ghost = true;
        }
        let i = map.ai_index(TribeId::Red).unwrap();
        map.ai[i].guards.guard(GuardGroup {
            ghosts: true,
            ..GuardGroup::new(5, -1, [3, 0, 0, 0])
        });
        map.run(crate::time::Ticks::new(1));
        let guarding: Vec<_> = ids
            .iter()
            .copied()
            .filter(|&id| !map.unit(id).unwrap().queued_patrol().is_empty())
            .collect();
        assert_eq!(
            guarding,
            ids[2..4],
            "a brave's and a warrior's, only two of them"
        );
    }

    #[test]
    fn only_stand_at_markers_moves_the_next_activation_there_without_guarding() {
        let (mut map, ids) = guard_map();
        run_calls(
            &mut map,
            vec![
                ("SET_MARKER_ENTRY", vec![0, 5, -1, 1, 0, 0, 0]),
                ("ONLY_STAND_AT_MARKERS", vec![]),
                ("MARKER_ENTRIES", vec![0, -1, -1, -1]),
                ("MARKER_ENTRIES", vec![0, -1, -1, -1]),
            ],
        );
        map.run(crate::time::Ticks::new(400));
        let standing = ids
            .iter()
            .filter(|&&id| {
                near(&map, id, (24, 10)) && map.unit(id).unwrap().queued_patrol().is_empty()
            })
            .count();
        let guarding = ids
            .iter()
            .filter(|&&id| !map.unit(id).unwrap().queued_patrol().is_empty())
            .count();
        assert_eq!(
            (standing, guarding),
            (1, 1),
            "the flag read by the first activation only"
        );
    }

    #[test]
    fn a_standing_guard_is_never_housed_nor_put_to_work_until_cleared() {
        let (mut map, ids) = guard_map();
        for &id in &ids[1..] {
            map.units.retain(|u| u.id != id);
        }
        run_calls(
            &mut map,
            vec![
                ("SET_MARKER_ENTRY", vec![0, 5, -1, 1, 0, 0, 0]),
                ("ONLY_STAND_AT_MARKERS", vec![]),
                ("MARKER_ENTRIES", vec![0, -1, -1, -1]),
            ],
        );
        map.run(crate::time::Ticks::new(200));
        assert!(near(&map, ids[0], (24, 10)));
        let at = |x: u16| (x * 512, 12 * 512);
        for (kind, x, used) in [
            (BuildingKind::Hut { size: 1 }, 20, None),
            (BuildingKind::Hut { size: 1 }, 16, Some(0)),
        ] {
            let b = crate::building::Building::new(kind, TribeId::Red, at(x).0, at(x).1, 0);
            let used = used.unwrap_or(b.used);
            map.add_building(crate::building::Building { used, ..b });
        }
        map.ai_set_state(TribeId::Red, crate::ai::state::HOUSE_A_PERSON, true);
        map.ai_set_state(TribeId::Red, crate::ai::state::CONSTRUCT_BUILDING, true);
        map.run(crate::time::Ticks::new(2000));
        let u = map.unit(ids[0]).unwrap();
        assert!(near(&map, ids[0], (24, 10)) && u.inside.is_none() && u.work.is_none());
        assert_eq!(u.idle_ticks(), 0);
        run_calls(&mut map, vec![("CLEAR_GUARDING_FROM", vec![0, -1, -1, -1])]);
        assert_eq!(map.unit(ids[0]).unwrap().post(), None);
        map.run(crate::time::Ticks::new(1000));
        let u = map.unit(ids[0]).unwrap();
        assert!(u.inside.is_some() || u.work.is_some(), "free again");
    }

    #[test]
    fn a_marker_group_keeps_to_its_ring_goes_back_to_it_and_moves_on_once_it_is_lost() {
        use crate::unit::Action;
        let (mut map, ids) = guard_map();
        run_calls(
            &mut map,
            vec![("GUARD_BETWEEN_MARKERS", vec![5, 7, 3, 2, 0, 0])],
        );
        map.run(crate::time::Ticks::new(400));
        let spots = |map: &GameMap, cell| {
            let mut spots: Vec<_> = ids
                .iter()
                .filter_map(|&id| match map.unit(id).unwrap().action {
                    Action::AroundFire { fire, spot, .. }
                        if fire == crate::campfire::post_centre(cell) =>
                    {
                        spot
                    }
                    _ => None,
                })
                .collect();
            spots.sort();
            spots.dedup();
            spots.len()
        };
        for _ in 0..100 {
            map.run(crate::time::Ticks::new(1));
            assert_eq!(spots(&map, (24, 10)), 5, "a point each, nobody walking off");
        }
        assert_eq!(map.guard_rings.len(), 1 + 1, "the second marker's waits");

        let i = map.unit_index(ids[0]).unwrap();
        (map.units[i].x, map.units[i].z) = (18 * 512, 10 * 512);
        map.units[i].action = Action::Idle;
        map.run(crate::time::Ticks::new(150));
        assert_eq!(spots(&map, (24, 10)), 5, "back after a fight");

        let hut = crate::building::Building::new(
            BuildingKind::DrumTower,
            TribeId::Red,
            24 * 512,
            10 * 512,
            0,
        );
        map.add_building(hut);
        map.run(crate::time::Ticks::new(500));
        assert_eq!(spots(&map, (24, 24)), 5, "on to the second marker");
        assert_eq!(map.guard_rings.len(), 1);
        run_calls(
            &mut map,
            vec![("SET_MARKER_ENTRY", vec![0, 7, -1, 0, 0, 0, 0])],
        );
        run_calls(&mut map, vec![("CLEAR_GUARDING_FROM", vec![0, -1, -1, -1])]);
        map.run(crate::time::Ticks::new(2));
        assert!(map.guard_rings.is_empty(), "nobody left on it");
    }

    #[test]
    fn guard_between_markers_holds_the_first_and_does_not_wait_for_people() {
        let (mut map, ids) = guard_map();
        let guard = ("GUARD_BETWEEN_MARKERS", vec![6, 5, 0, 0, 0, 2]);
        run_calls(&mut map, vec![guard.clone()]);
        map.run(crate::time::Ticks::new(50));
        let p = map
            .spawn(TribeId::Red, UnitKind::Preacher, (12 * 512, 12 * 512))
            .id;
        map.run(crate::time::Ticks::new(50));
        assert!(
            ids.iter()
                .chain([&p])
                .all(|&id| map.unit(id).unwrap().queued_patrol().is_empty()),
            "no preacher when it was asked: dropped"
        );
        run_calls(&mut map, vec![guard]);
        map.run(crate::time::Ticks::new(400));
        assert!(near(&map, p, (10, 24)), "at the first marker, alone");
    }

    #[test]
    fn trigger_thing_fires_the_trigger_on_its_markers_cell() {
        use crate::building::Reward;
        use crate::totem::{Totem, TotemKind};
        use crate::tribes::Owner;
        use crate::trigger::LevelTrigger;
        let mut map = map_with_markers(TribeId::Red, &[(70, (13, 32))]);
        let at = (20 * 512 + 256, 20 * 512 + 256);
        map.totems.push(Totem {
            dormant: true,
            ..Totem::new(TotemKind::StoneHead, at)
        });
        map.triggers.push(LevelTrigger::scripted(
            (13, 32),
            Owner::Tribe(TribeId::Blue),
            vec![Reward::WakeTotem { at }],
            1,
        ));
        map.tribe_scripts = vec![TribeScript {
            owner: TribeId::Red,
            script: script_of(vec![call(
                "TRIGGER_THING",
                vec![Arg::Field(Field::Const(70))],
            )]),
            interp: Interpreter::new(),
            partial: false,
        }];
        map.tend_ai_scripts();
        assert!(!map.totems[0].dormant);
        assert_eq!(map.triggers[0].fired, 1);
    }

    #[test]
    fn delete_smoke_stuff_clears_the_smoke_round_a_point_of_two_units_a_cell() {
        use crate::ground_smoke::SmokeKind;
        let mut map = map_with_markers(TribeId::Red, &[]);
        let cell = |x: u16, z: u16| (x * 512 + 256, z * 512 + 256);
        map.add_ground_smoke(SmokeKind::Mist, cell(13, 32));
        map.add_ground_smoke(SmokeKind::Mist, cell(16, 32));
        map.tribe_scripts = vec![TribeScript {
            owner: TribeId::Red,
            script: script_of(vec![call(
                "DELETE_SMOKE_STUFF",
                [26, 64, 1].map(|n| Arg::Field(Field::Const(n))).to_vec(),
            )]),
            interp: Interpreter::new(),
            partial: false,
        }];
        map.tend_ai_scripts();
        let kept: Vec<_> = map.ground_smokes.iter().map(|(_, s)| s.at).collect();
        assert_eq!(kept, [cell(16, 32)]);
    }

    /// `DO <query>`, its result in the script's user variable 0.
    fn run_query(map: &mut GameMap, owner: TribeId, query: Call) -> i32 {
        map.tribe_scripts = vec![TribeScript {
            owner,
            script: script_of(vec![query]),
            interp: Interpreter::new(),
            partial: false,
        }];
        map.tend_ai_scripts();
        map.tribe_scripts[0].var(0)
    }

    #[test]
    fn get_height_at_pos_reads_the_terrain_at_the_markers_cell() {
        let mut map = map_with_markers(TribeId::Blue, &[(3, (7, 9))]);
        map.terrain.set(7, 9, 42);
        let query = Call {
            id: CommandId::from_name("GET_HEIGHT_AT_POS").unwrap(),
            args: vec![
                Arg::Field(Field::Const(3)),
                Arg::VarField(pop3_ai_script::field::UserVar(0)),
            ],
        };
        assert_eq!(run_query(&mut map, TribeId::Blue, query), 42);
    }

    #[test]
    fn get_height_at_pos_is_zero_without_a_marker_table_or_out_of_range() {
        let mut map = flat_map(TribeId::Blue); // no header at all: map.markers is None
        map.ai.push(crate::ai::NativeAi::new(TribeId::Blue));
        let query = Call {
            id: CommandId::from_name("GET_HEIGHT_AT_POS").unwrap(),
            args: vec![
                Arg::Field(Field::Const(3)),
                Arg::VarField(pop3_ai_script::field::UserVar(0)),
            ],
        };
        assert_eq!(
            run_query(&mut map, TribeId::Blue, query),
            0,
            "headerless map: the safe default"
        );

        let mut map = map_with_markers(TribeId::Blue, &[]);
        let query = Call {
            id: CommandId::from_name("GET_HEIGHT_AT_POS").unwrap(),
            args: vec![
                Arg::Field(Field::Const(9999)),
                Arg::VarField(pop3_ai_script::field::UserVar(0)),
            ],
        };
        assert_eq!(
            run_query(&mut map, TribeId::Blue, query),
            0,
            "out-of-range index: the safe default"
        );
    }

    #[test]
    fn count_people_in_marker_counts_the_named_teams_units_within_radius() {
        let mut map = map_with_markers(TribeId::Blue, &[(3, (20, 20))]);
        map.sites
            .push(ReincarnationSite::at_cell(TribeId::Red, (25, 20), 100));
        map.tribes = crate::tribes::Tribes::from_sites(&map.sites);
        map.spawn(TribeId::Red, UnitKind::Warrior, (21 * 512, 20 * 512)); // within 2 cells of the marker
        map.spawn(TribeId::Red, UnitKind::Warrior, (28 * 512, 20 * 512)); // outside the radius
        let query = Call {
            id: CommandId::from_name("COUNT_PEOPLE_IN_MARKER").unwrap(),
            args: vec![
                Arg::TeamWild(pop3_ai_script::token::TeamWild::Team(Team::Color(
                    pop3_ai_script::token::TeamColor::Red,
                ))),
                Arg::Field(Field::Const(3)),
                Arg::Field(Field::Const(2)),
                Arg::VarField(pop3_ai_script::field::UserVar(0)),
            ],
        };
        assert_eq!(run_query(&mut map, TribeId::Blue, query), 1);
    }

    fn blue_query(name: &str) -> Call {
        Call {
            id: CommandId::from_name(name).unwrap(),
            args: vec![Arg::VarField(pop3_ai_script::field::UserVar(0))],
        }
    }

    #[test]
    fn is_player_in_world_view_follows_the_humans_set_world_view_command() {
        use crate::command::Command;
        let mut map = flat_map(TribeId::Red);
        map.ai.push(crate::ai::NativeAi::new(TribeId::Red));
        assert_eq!(
            run_query(
                &mut map,
                TribeId::Red,
                blue_query("IS_PLAYER_IN_WORLD_VIEW")
            ),
            0
        );
        map.apply(&Command::SetWorldView {
            player: TribeId::Red,
            on: true,
        });
        assert_eq!(
            run_query(
                &mut map,
                TribeId::Red,
                blue_query("IS_PLAYER_IN_WORLD_VIEW")
            ),
            0,
            "another tribe's view"
        );
        map.apply(&Command::SetWorldView {
            player: TribeId::Blue,
            on: true,
        });
        assert_eq!(
            run_query(
                &mut map,
                TribeId::Red,
                blue_query("IS_PLAYER_IN_WORLD_VIEW")
            ),
            1
        );
        map.apply(&Command::SetWorldView {
            player: TribeId::Blue,
            on: false,
        });
        assert_eq!(
            run_query(
                &mut map,
                TribeId::Red,
                blue_query("IS_PLAYER_IN_WORLD_VIEW")
            ),
            0
        );
    }

    #[test]
    fn count_blue_in_houses_counts_only_blues_people_in_a_built_hut() {
        use crate::building::Building;
        let mut map = flat_map(TribeId::Red);
        map.ai.push(crate::ai::NativeAi::new(TribeId::Red));
        let hut = map.add_building(Building::new(
            BuildingKind::Hut { size: 1 },
            TribeId::Blue,
            20 * 512,
            20 * 512,
            0,
        ));
        let plan = map.add_building(Building {
            used: 0,
            ..Building::new(
                BuildingKind::Hut { size: 1 },
                TribeId::Blue,
                25 * 512,
                20 * 512,
                0,
            )
        });
        let red_hut = map.add_building(Building::new(
            BuildingKind::Hut { size: 1 },
            TribeId::Red,
            20 * 512,
            25 * 512,
            0,
        ));
        for (owner, building) in [
            (TribeId::Blue, hut),
            (TribeId::Blue, hut),
            (TribeId::Blue, plan),
            (TribeId::Red, red_hut),
        ] {
            map.spawn(owner, UnitKind::Brave, (20 * 512, 20 * 512))
                .inside = Some(crate::unit::Inside {
                building,
                door: (0, 0),
            });
        }
        map.spawn(TribeId::Blue, UnitKind::Brave, (20 * 512, 20 * 512));
        assert_eq!(
            run_query(&mut map, TribeId::Red, blue_query("COUNT_BLUE_IN_HOUSES")),
            2
        );
    }

    #[test]
    fn count_blue_with_build_command_counts_blues_builders_of_an_unbuilt_building() {
        use crate::building::Building;
        let mut map = flat_map(TribeId::Red);
        map.ai.push(crate::ai::NativeAi::new(TribeId::Red));
        let plan = map.add_building(Building {
            used: 0,
            ..Building::new(
                BuildingKind::Hut { size: 1 },
                TribeId::Blue,
                20 * 512,
                20 * 512,
                0,
            )
        });
        let built = map.add_building(Building::new(
            BuildingKind::BoatHut,
            TribeId::Blue,
            25 * 512,
            20 * 512,
            0,
        ));
        assert_eq!(
            run_query(
                &mut map,
                TribeId::Red,
                blue_query("COUNT_BLUE_WITH_BUILD_COMMAND")
            ),
            0
        );
        for (owner, building) in [
            (TribeId::Blue, Some(plan)),
            (TribeId::Blue, Some(built)),
            (TribeId::Blue, None),
            (TribeId::Red, Some(plan)),
        ] {
            map.spawn(owner, UnitKind::Brave, (20 * 512, 20 * 512)).work = building;
        }
        assert_eq!(
            run_query(
                &mut map,
                TribeId::Red,
                blue_query("COUNT_BLUE_WITH_BUILD_COMMAND")
            ),
            1
        );
    }

    #[test]
    fn count_people_in_marker_count_wild_counts_wildmen_by_kind_not_owner() {
        let mut map = map_with_markers(TribeId::Blue, &[(3, (20, 20))]);
        map.spawn(Owner::Wild, UnitKind::Wildman, (20 * 512, 20 * 512));
        map.spawn(TribeId::Blue, UnitKind::Brave, (20 * 512, 20 * 512)); // not a wildman: not counted
        let query = Call {
            id: CommandId::from_name("COUNT_PEOPLE_IN_MARKER").unwrap(),
            args: vec![
                Arg::TeamWild(pop3_ai_script::token::TeamWild::Wild),
                Arg::Field(Field::Const(3)),
                Arg::Field(Field::Const(1)),
                Arg::VarField(pop3_ai_script::field::UserVar(0)),
            ],
        };
        assert_eq!(run_query(&mut map, TribeId::Blue, query), 1);
    }

    #[test]
    fn is_shaman_in_area_true_only_for_the_named_teams_shaman_in_range() {
        let mut map = map_with_markers(TribeId::Blue, &[(3, (20, 20))]);
        map.sites
            .push(ReincarnationSite::at_cell(TribeId::Red, (25, 20), 100));
        map.tribes = crate::tribes::Tribes::from_sites(&map.sites);
        map.spawn(TribeId::Red, UnitKind::Warrior, (20 * 512, 20 * 512)); // in range, but not the shaman
        let query = Call {
            id: CommandId::from_name("IS_SHAMAN_IN_AREA").unwrap(),
            args: vec![
                Arg::Team(Team::Color(pop3_ai_script::token::TeamColor::Red)),
                Arg::Field(Field::Const(3)),
                Arg::Field(Field::Const(2)),
                Arg::VarField(pop3_ai_script::field::UserVar(0)),
            ],
        };
        assert_eq!(
            run_query(&mut map, TribeId::Blue, query.clone()),
            0,
            "no shaman in range yet"
        );
        map.spawn(TribeId::Red, UnitKind::Shaman, (21 * 512, 20 * 512));
        assert_eq!(run_query(&mut map, TribeId::Blue, query), 1);
    }

    #[test]
    fn attack_marker_sends_fighters_at_the_named_teams_unit_nearest_the_marker() {
        let mut map = map_with_markers(TribeId::Blue, &[(3, (25, 20))]);
        map.ai_set_attr(TribeId::Blue, crate::ai_muster::DONT_GROUP_AT_DT, 1);
        map.sites
            .push(ReincarnationSite::at_cell(TribeId::Red, (10, 10), 100));
        map.tribes = crate::tribes::Tribes::from_sites(&map.sites);
        let far = map
            .spawn(TribeId::Red, UnitKind::Warrior, (10 * 512, 10 * 512))
            .id;
        let near = map
            .spawn(TribeId::Red, UnitKind::Warrior, (26 * 512, 20 * 512))
            .id;
        map.spawn(TribeId::Blue, UnitKind::Warrior, (20 * 512, 20 * 512));
        map.ai_set_state(TribeId::Blue, crate::ai::state::AUTO_ATTACK, true);
        map.ai_set_attr(TribeId::Blue, InternalVar(1025), 999); // INT_ATTR_MAX_ATTACKS
        let script = turn_zero_do(Call {
            id: CommandId::from_name("ATTACK").unwrap(),
            args: vec![
                Arg::Team(Team::Color(pop3_ai_script::token::TeamColor::Red)),
                Arg::Field(Field::Const(5)),
                Arg::TargetType(TargetType::Marker),
                Arg::Field(Field::Const(3)),
                Arg::Field(Field::Const(999)),
            ],
        });
        map.tribe_scripts = vec![TribeScript {
            owner: TribeId::Blue,
            script,
            interp: Interpreter::new(),
            partial: false,
        }];
        map.tend_ai_scripts();
        let attacker = map
            .units
            .iter()
            .find(|u| u.owner == Owner::Tribe(TribeId::Blue))
            .unwrap();
        assert!(
            matches!(attacker.action, crate::unit::Action::Attacking { target: crate::unit::Target::Unit(id), .. } if id == near),
            "goes for the enemy nearest the marker, not {far:?}"
        );
    }

    /// Reconstructs the *shape* of level 1's own red raid gate (ai-scripts.md "Worked example: level
    /// 1's opening flyby"): a height sum over a marker cluster gates a `COUNT_PEOPLE_IN_MARKER`-checked
    /// `ATTACK ... MARKER` raid - built from synthetic field values and a hand-written script fragment,
    /// never the real `cpscr010.dat`/`levl2001.dat` bytes (`AGENTS.md`'s clean-room rule).
    #[test]
    fn a_level_1_shaped_script_withholds_its_raid_until_its_marker_cluster_is_land_bridged() {
        let mut terrain = Heightmap::new(32);
        for z in 0..32 {
            for x in 0..32 {
                terrain.set(x, z, 100);
            }
        }
        terrain.set(5, 5, 0); // the strip's two marker cells start underwater...
        terrain.set(6, 5, 0);
        let mut map = GameMap::bare(
            "t",
            terrain,
            vec![
                ReincarnationSite::at_cell(TribeId::Blue, (10, 10), 100),
                ReincarnationSite::at_cell(TribeId::Red, (20, 10), 100),
            ],
        );
        map.tribes = crate::tribes::Tribes::from_sites(&map.sites);
        map.ai.push(crate::ai::NativeAi::new(TribeId::Red));
        map.ai_set_attr(TribeId::Red, crate::ai_muster::DONT_GROUP_AT_DT, 1);
        let mut markers = [(0u8, 0u8); pop3_format::header::MARKERS];
        markers[3] = (25, 20); // the raid's own target marker
        markers[25] = (5, 5); // the submerged strip's two marker clusters
        markers[35] = (6, 5);
        map.markers = Some(markers);
        let blue = map
            .spawn(TribeId::Blue, UnitKind::Warrior, (26 * 512, 20 * 512))
            .id;
        map.spawn(TribeId::Red, UnitKind::Warrior, (20 * 512, 20 * 512));

        let user_var = |i: u8| Field::UserVar(pop3_ai_script::field::UserVar(i));
        let gt = |a: Field, b: Field| Cond::Cmp {
            op: pop3_ai_script::token::CmpOp::Gt,
            a,
            b,
        };
        let set = |dest: Field, src: Field| Stmt::Assign {
            op: pop3_ai_script::ast::AssignOp::Set,
            dest,
            src,
        };
        let increment = |dest: Field, src: Field| Stmt::Assign {
            op: pop3_ai_script::ast::AssignOp::Increment,
            dest,
            src,
        };
        let height_at = |marker: i32| {
            Stmt::Do(Call {
                id: CommandId::from_name("GET_HEIGHT_AT_POS").unwrap(),
                args: vec![
                    Arg::Field(Field::Const(marker)),
                    Arg::VarField(pop3_ai_script::field::UserVar(1)),
                ],
            })
        };
        let script = Script {
            version: 12,
            block: Block(vec![Stmt::If {
                cond: Cond::Cmp {
                    op: pop3_ai_script::token::CmpOp::Eq,
                    a: Field::Internal(INT_GAME_TURN),
                    b: Field::Const(0),
                },
                then_: Block(vec![
                    Stmt::Do(Call {
                        id: CommandId::from_name("STATE_AUTO_ATTACK").unwrap(),
                        args: vec![Arg::OnOff(true)],
                    }),
                    set(Field::Internal(InternalVar(1025)), Field::Const(999)), // INT_ATTR_MAX_ATTACKS
                ]),
                else_: Some(Block(vec![Stmt::Every {
                    period: 1,
                    offset: None,
                    block: Block(vec![
                        set(user_var(0), Field::Const(0)), // $0: this pass's height sum
                        height_at(25),
                        increment(user_var(0), user_var(1)),
                        height_at(35),
                        increment(user_var(0), user_var(1)),
                        Stmt::If {
                            cond: gt(user_var(0), Field::Const(0)),
                            then_: Block(vec![
                                Stmt::Do(Call {
                                    id: CommandId::from_name("COUNT_PEOPLE_IN_MARKER").unwrap(),
                                    args: vec![
                                        Arg::TeamWild(pop3_ai_script::token::TeamWild::Team(
                                            Team::Color(pop3_ai_script::token::TeamColor::Blue),
                                        )),
                                        Arg::Field(Field::Const(3)),
                                        Arg::Field(Field::Const(7)),
                                        Arg::VarField(pop3_ai_script::field::UserVar(2)),
                                    ],
                                }),
                                Stmt::If {
                                    cond: gt(user_var(2), Field::Const(0)),
                                    then_: Block(vec![Stmt::Do(Call {
                                        id: CommandId::from_name("ATTACK").unwrap(),
                                        args: vec![
                                            Arg::Team(Team::Color(
                                                pop3_ai_script::token::TeamColor::Blue,
                                            )),
                                            Arg::Field(Field::Const(3)),
                                            Arg::TargetType(TargetType::Marker),
                                            Arg::Field(Field::Const(3)),
                                            Arg::Field(Field::Const(999)),
                                        ],
                                    })]),
                                    else_: None,
                                },
                            ]),
                            else_: None,
                        },
                    ]),
                }])),
            }]),
        };
        map.tribe_scripts = vec![TribeScript {
            owner: TribeId::Red,
            script,
            interp: Interpreter::new(),
            partial: false,
        }];
        map.tend_ai_scripts(); // turn 0's setup block

        let red_attacking = |map: &GameMap| {
            map.units.iter().any(|u| {
                u.owner == Owner::Tribe(TribeId::Red)
                    && matches!(u.action, crate::unit::Action::Attacking { .. })
            })
        };
        for _ in 0..5 {
            map.now = map.now.next();
            map.tend_ai_scripts();
        }
        assert!(
            !red_attacking(&map),
            "still submerged: red stays passive, like level 1's own gate"
        );

        map.terrain.set(5, 5, 100); // the human bridges across
        map.terrain.set(6, 5, 100);
        for _ in 0..5 {
            map.now = map.now.next();
            map.tend_ai_scripts();
        }
        let attacker = map
            .units
            .iter()
            .find(|u| u.owner == Owner::Tribe(TribeId::Red))
            .unwrap();
        assert!(
            matches!(attacker.action, crate::unit::Action::Attacking { target: crate::unit::Target::Unit(id), .. } if id == blue),
            "land-bridged: the raid fires at the marker's own target"
        );
    }

    /// `IF (<cond>) { DO <call> }`, unconditioned on `INT_GAME_TURN` (unlike `turn_zero_do`) since these
    /// tests call `GameMap::tend_ai_scripts` directly, not through `map.tick()`.
    fn do_if(cond: Cond, call: Call) -> Script {
        Script {
            version: 12,
            block: Block(vec![Stmt::If {
                cond,
                then_: Block(vec![Stmt::Do(call)]),
                else_: None,
            }]),
        }
    }

    fn gt_zero(var: u16) -> Cond {
        Cond::Cmp {
            op: pop3_ai_script::token::CmpOp::Gt,
            a: Field::Internal(InternalVar(var)),
            b: Field::Const(0),
        }
    }

    #[test]
    fn int_red_killed_by_me_reflects_the_kill_matrix() {
        let script = do_if(
            gt_zero(1177),
            Call {
                id: CommandId::from_name("STATE_AUTO_ATTACK").unwrap(),
                args: vec![Arg::OnOff(true)],
            },
        ); // INT_RED_KILLED_BY_ME
        let mut map = map_with_ai_and_script(TribeId::Blue, script);
        let victim = map
            .spawn(TribeId::Red, UnitKind::Brave, (10 * 512, 10 * 512))
            .id;
        map.tend_ai_scripts();
        assert!(
            !map.ai_state(TribeId::Blue, crate::ai::state::AUTO_ATTACK),
            "no kill yet"
        );
        map.apply_events(vec![crate::event::WorldEvent::Damage {
            unit: victim,
            amount: u16::MAX,
            kind: crate::effect::DamageKind::Lightning,
            from: Some(Owner::Tribe(TribeId::Blue)),
            by: None,
        }]);
        map.tend_ai_scripts();
        assert!(
            map.ai_state(TribeId::Blue, crate::ai::state::AUTO_ATTACK),
            "the kill now shows up"
        );
    }

    #[test]
    fn int_my_num_killed_by_human_and_by_blue_agree_for_a_non_blue_script() {
        let script = Script {
            version: 12,
            block: Block(vec![
                Stmt::If {
                    cond: gt_zero(6),
                    then_: Block(vec![Stmt::Do(Call {
                        id: CommandId::from_name("STATE_AUTO_ATTACK").unwrap(),
                        args: vec![Arg::OnOff(true)],
                    })]),
                    else_: None,
                }, // INT_MY_NUM_KILLED_BY_HUMAN
                Stmt::If {
                    cond: gt_zero(1180),
                    then_: Block(vec![Stmt::Do(Call {
                        id: CommandId::from_name("STATE_DEFEND").unwrap(),
                        args: vec![Arg::OnOff(true)],
                    })]),
                    else_: None,
                }, // INT_MY_NUM_KILLED_BY_BLUE
            ]),
        };
        let mut map = map_with_ai_and_script(TribeId::Red, script);
        let victim = map
            .spawn(TribeId::Red, UnitKind::Brave, (10 * 512, 10 * 512))
            .id;
        map.tend_ai_scripts();
        assert!(!map.ai_state(TribeId::Red, crate::ai::state::AUTO_ATTACK));
        assert!(!map.ai_state(TribeId::Red, crate::ai::state::DEFEND));
        map.apply_events(vec![crate::event::WorldEvent::Damage {
            unit: victim,
            amount: u16::MAX,
            kind: crate::effect::DamageKind::Lightning,
            from: Some(Owner::Tribe(TribeId::Blue)),
            by: None,
        }]);
        map.tend_ai_scripts();
        assert!(
            map.ai_state(TribeId::Red, crate::ai::state::AUTO_ATTACK),
            "INT_MY_NUM_KILLED_BY_HUMAN sees blue's kill"
        );
        assert!(
            map.ai_state(TribeId::Red, crate::ai::state::DEFEND),
            "INT_MY_NUM_KILLED_BY_BLUE sees the same kill"
        );
    }

    #[test]
    fn an_unrelated_tribes_kill_does_not_flip_int_my_num_killed_by_blue() {
        let script = do_if(
            gt_zero(1180),
            Call {
                id: CommandId::from_name("STATE_AUTO_ATTACK").unwrap(),
                args: vec![Arg::OnOff(true)],
            },
        ); // INT_MY_NUM_KILLED_BY_BLUE
        let mut map = map_with_ai_and_script(TribeId::Red, script);
        let victim = map
            .spawn(TribeId::Yellow, UnitKind::Brave, (10 * 512, 10 * 512))
            .id;
        map.apply_events(vec![crate::event::WorldEvent::Damage {
            unit: victim,
            amount: u16::MAX,
            kind: crate::effect::DamageKind::Lightning,
            from: Some(Owner::Tribe(TribeId::Blue)),
            by: None,
        }]);
        map.tend_ai_scripts();
        assert!(
            !map.ai_state(TribeId::Red, crate::ai::state::AUTO_ATTACK),
            "blue killed yellow's unit, not red's"
        );
    }

    #[test]
    fn color_headcounts_read_a_specific_tribe_not_the_scripts_own_owner() {
        let script = do_if(
            gt_zero(3),
            Call {
                id: CommandId::from_name("STATE_AUTO_ATTACK").unwrap(),
                args: vec![Arg::OnOff(true)],
            },
        ); // INT_RED_PEOPLE
        let mut map = map_with_ai_and_script(TribeId::Blue, script);
        map.tend_ai_scripts();
        assert!(
            !map.ai_state(TribeId::Blue, crate::ai::state::AUTO_ATTACK),
            "no red people yet"
        );
        map.spawn(TribeId::Red, UnitKind::Brave, (10 * 512, 10 * 512));
        map.tend_ai_scripts();
        assert!(
            map.ai_state(TribeId::Blue, crate::ai::state::AUTO_ATTACK),
            "blue's own script can read red's headcount"
        );
    }

    #[test]
    fn count_blue_shapes_counts_blues_plans_not_built_yet() {
        use crate::building::Building;
        let mut map = flat_map(TribeId::Red);
        map.ai.push(crate::ai::NativeAi::new(TribeId::Red));
        assert_eq!(
            run_query(&mut map, TribeId::Red, blue_query("COUNT_BLUE_SHAPES")),
            0
        );
        let hut = BuildingKind::Hut { size: 1 };
        map.add_building(Building {
            flat: false,
            used: 0,
            ..Building::new(hut, TribeId::Blue, 20 * 512, 20 * 512, 0)
        });
        map.add_building(Building {
            used: 0,
            ..Building::new(hut, TribeId::Blue, 25 * 512, 20 * 512, 0)
        });
        map.add_building(Building::new(hut, TribeId::Blue, 30 * 512, 20 * 512, 0));
        map.add_building(Building {
            used: 0,
            ..Building::new(hut, TribeId::Red, 20 * 512, 25 * 512, 0)
        });
        assert_eq!(
            run_query(&mut map, TribeId::Red, blue_query("COUNT_BLUE_SHAPES")),
            1,
            "the plan, not what is under construction"
        );
    }

    #[test]
    fn get_num_one_off_spells_reads_the_teams_one_shot_charges() {
        let mut map = flat_map(TribeId::Red);
        map.ai.push(crate::ai::NativeAi::new(TribeId::Red));
        let query = || Call {
            id: CommandId::from_name("GET_NUM_ONE_OFF_SPELLS").unwrap(),
            args: vec![
                Arg::Team(Team::Color(pop3_ai_script::token::TeamColor::Blue)),
                Arg::Field(Field::Internal(InternalVar(1185))),
                Arg::VarField(pop3_ai_script::field::UserVar(0)),
            ],
        };
        assert_eq!(run_query(&mut map, TribeId::Red, query()), 0);
        map.tribe_state[TribeId::Blue as usize]
            .spells
            .set(SpellKind::Blast, Availability::Provided { shots: 2 });
        assert_eq!(run_query(&mut map, TribeId::Red, query()), 2);
    }

    #[test]
    fn is_prison_on_level_reads_whether_a_prison_stands() {
        let mut map = flat_map(TribeId::Red);
        map.ai.push(crate::ai::NativeAi::new(TribeId::Red));
        let query = || Call {
            id: CommandId::from_name("IS_PRISON_ON_LEVEL").unwrap(),
            args: vec![Arg::VarField(pop3_ai_script::field::UserVar(0))],
        };
        assert_eq!(run_query(&mut map, TribeId::Red, query()), 0);
        map.add_building(crate::building::Building::new(
            BuildingKind::Prison,
            TribeId::Red,
            20 * 512,
            20 * 512,
            0,
        ));
        assert_eq!(run_query(&mut map, TribeId::Red, query()), 1);
    }

    #[test]
    fn get_spells_cast_reads_the_teams_casts_of_that_spell() {
        let mut map = flat_map(TribeId::Red);
        map.ai.push(crate::ai::NativeAi::new(TribeId::Red));
        let query = || Call {
            id: CommandId::from_name("GET_SPELLS_CAST").unwrap(),
            args: vec![
                Arg::Team(Team::Color(pop3_ai_script::token::TeamColor::Blue)),
                Arg::Field(Field::Internal(InternalVar(1185))),
                Arg::VarField(pop3_ai_script::field::UserVar(0)),
            ],
        }; // INT_BLAST
        assert_eq!(run_query(&mut map, TribeId::Red, query()), 0);
        for _ in 0..3 {
            map.tribe_state[TribeId::Blue as usize]
                .casts
                .add(SpellKind::Blast);
        }
        map.tribe_state[TribeId::Blue as usize]
            .casts
            .add(SpellKind::Lightning);
        assert_eq!(run_query(&mut map, TribeId::Red, query()), 3);
    }

    #[test]
    fn kill_team_in_area_takes_everyones_people_off_the_map_and_sends_a_shaman_to_reincarnate() {
        let call = Call {
            id: CommandId::from_name("KILL_TEAM_IN_AREA").unwrap(),
            args: vec![
                Arg::Field(Field::Const(40)),
                Arg::Field(Field::Const(40)),
                Arg::Field(Field::Const(2)),
            ],
        }; // half cells (40, 40): cell (20, 20)
        let mut map = map_with_ai_and_script(
            TribeId::Red,
            Script {
                version: 12,
                block: Block(vec![Stmt::Do(call)]),
            },
        );
        let blue = map
            .spawn(
                TribeId::Blue,
                UnitKind::Warrior,
                (20 * 512 + 256, 20 * 512 + 256),
            )
            .id;
        let red = map
            .spawn(TribeId::Red, UnitKind::Brave, (21 * 512, 20 * 512))
            .id;
        let far = map
            .spawn(TribeId::Blue, UnitKind::Brave, (30 * 512, 20 * 512))
            .id;
        let wild = map
            .spawn(
                crate::tribes::Owner::Wild,
                UnitKind::Wildman,
                (20 * 512, 20 * 512),
            )
            .id;
        let shaman = map
            .spawn(TribeId::Blue, UnitKind::Shaman, (20 * 512, 21 * 512))
            .id;
        map.tick();
        assert!(
            map.unit(blue).is_none() && map.unit(red).is_none(),
            "both tribes' people in the area are gone"
        );
        assert!(
            map.unit(far).is_some() && map.unit(wild).is_some(),
            "out of the area or a wildman: stays"
        );
        assert!(
            matches!(
                map.unit(shaman).unwrap().action,
                crate::unit::Action::Dead { .. }
            ),
            "the shaman waits to reincarnate"
        );
    }

    #[test]
    fn set_auto_build_and_set_auto_house_switch_every_tribes_idle_habits() {
        let call = |name: &str, on: bool| {
            Stmt::Do(Call {
                id: CommandId::from_name(name).unwrap(),
                args: vec![Arg::OnOff(on)],
            })
        };
        let mut map = map_with_ai_and_script(
            TribeId::Red,
            Script {
                version: 12,
                block: Block(vec![
                    call("SET_AUTO_BUILD", false),
                    call("SET_AUTO_HOUSE", false),
                ]),
            },
        );
        map.tend_ai_scripts();
        assert_eq!(
            (map.auto_work, map.auto_housing),
            (false, false),
            "red's script switches them for all"
        );
        map.tribe_scripts[0].script = Script {
            version: 12,
            block: Block(vec![call("SET_AUTO_BUILD", true)]),
        };
        map.tend_ai_scripts();
        assert_eq!((map.auto_work, map.auto_housing), (true, false));
    }

    #[test]
    fn turn_push_off_stops_pushing_in_fights_on_turns_it_back_on() {
        let call = |on: bool| {
            Stmt::Do(Call {
                id: CommandId::from_name("TURN_PUSH").unwrap(),
                args: vec![Arg::OnOff(on)],
            })
        };
        let mut map = map_with_ai_and_script(
            TribeId::Red,
            Script {
                version: 12,
                block: Block(vec![call(false)]),
            },
        );
        map.tend_ai_scripts();
        assert!(map.no_push);
        map.tribe_scripts[0].script = Script {
            version: 12,
            block: Block(vec![call(true)]),
        };
        map.tend_ai_scripts();
        assert!(!map.no_push);
    }

    #[test]
    fn move_shaman_to_marker_walks_blues_shaman_there() {
        let call = Call {
            id: CommandId::from_name("MOVE_SHAMAN_TO_MARKER").unwrap(),
            args: vec![Arg::Field(Field::Const(3))],
        };
        let mut map = map_with_markers(TribeId::Red, &[(3, (30, 20))]);
        let shaman = map
            .spawn(TribeId::Blue, UnitKind::Shaman, (20 * 512, 20 * 512))
            .id;
        map.tribe_scripts = vec![TribeScript {
            owner: TribeId::Red,
            script: Script {
                version: 12,
                block: Block(vec![Stmt::Do(call)]),
            },
            interp: Interpreter::new(),
            partial: false,
        }];
        map.tend_ai_scripts();
        for _ in 0..400 {
            map.tick();
        }
        let u = map.unit(shaman).unwrap();
        assert_eq!(u.cell(), (30, 20), "walked to the marker's cell");
    }

    #[test]
    fn put_person_in_dt_sends_one_follower_of_that_kind_into_the_tower_at_the_point() {
        use crate::building::Building;
        let mut map = flat_map(TribeId::Red);
        map.ai.push(crate::ai::NativeAi::new(TribeId::Red));
        let tower = map.add_building(Building::new(
            BuildingKind::DrumTower,
            TribeId::Red,
            20 * 512,
            20 * 512,
            0,
        ));
        let preacher = map
            .spawn(TribeId::Red, UnitKind::Preacher, (24 * 512, 20 * 512))
            .id;
        let other = map
            .spawn(TribeId::Red, UnitKind::Preacher, (28 * 512, 20 * 512))
            .id;
        map.spawn(TribeId::Red, UnitKind::Brave, (21 * 512, 20 * 512));
        map.put_person_in_tower(TribeId::Red, UnitKind::Preacher, (20 * 512, 20 * 512));
        assert_eq!(
            map.unit(preacher).unwrap().heading_into(),
            Some(tower),
            "the nearest preacher goes"
        );
        assert_eq!(
            map.unit(other).unwrap().heading_into(),
            None,
            "one per call"
        );
        map.put_person_in_tower(TribeId::Red, UnitKind::Preacher, (30 * 512, 30 * 512));
        assert_eq!(
            map.unit(other).unwrap().heading_into(),
            None,
            "no tower near that point"
        );
    }

    #[test]
    fn the_tutorial_ui_commands_leave_their_requests_for_the_client() {
        let call = |name: &str, args: Vec<Arg>| {
            Stmt::Do(Call {
                id: CommandId::from_name(name).unwrap(),
                args,
            })
        };
        let script = Script {
            version: 12,
            block: Block(vec![
                call(
                    "ZOOM_TO",
                    vec![
                        Arg::Field(Field::Const(40)),
                        Arg::Field(Field::Const(41)),
                        Arg::Field(Field::Const(500)),
                    ],
                ),
                call("TURN_PANEL_ON", vec![Arg::Field(Field::Const(2))]),
                call(
                    "FLASH_BUTTON",
                    vec![Arg::Field(Field::Const(16)), Arg::OnOff(true)],
                ),
                call("DESELECT_ALL_BLUE_PEOPLE", vec![]),
            ]),
        };
        let mut map = map_with_ai_and_script(TribeId::Red, script);
        map.tend_ai_scripts();
        let ui = &map.script_ui;
        assert_eq!(
            ui.zoom,
            Some(Stamped {
                at: map.now,
                value: crate::message::MessageZoom {
                    at: (41 * 256, 41 * 256),
                    angle: 500
                }
            }),
            "a script point, like a message's zoom"
        );
        assert_eq!(ui.panel.map(|p| p.value), Some(PanelPage::Buildings));
        assert_eq!(
            ui.flash_targets(),
            vec![crate::script_ui::FlashTarget::Shaman]
        );
        assert_eq!(ui.deselect, Some(map.now));
    }
}
