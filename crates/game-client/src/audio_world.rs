//! What happens on the map turned into sounds, by the original's sound ids (sound.md "Sound id table"): people
//! dying, drowning, thrown and landing, casting, burning, converted, turning invisible; work; spells and their
//! effects; vehicles; buildings burning and finished; the battle crowd and the shield hum. The simulation knows
//! nothing of sound: each system compares what it sees with what it saw last frame (nothing sounds for what is
//! there when a map loads). Pure choices, thin systems.

use crate::audio::{
    ListenerState, LoopKey, LoopKind, PlayLoop, PlaySound, Sound, SoundCue, SoundOwner, StopLoop,
};
use crate::audio_space::{Listener, place};
use crate::world::CurrentMap;
use bevy::prelude::*;
use game_core::building::{BuildingId, Stage};
use game_core::challenge::Role;
use game_core::combat::Blow;
use game_core::effect::{Effect, EffectKind};
use game_core::id::Id;
use game_core::map::GameMap;
use game_core::melee::Stance;
use game_core::spell_book::SpellKind;
use game_core::time::Tick;
use game_core::tribes::Owner;
use game_core::unit::{Action, Unit, UnitId, UnitKind, WorshipAt};
use game_core::vehicle::{State as VehicleState, Vehicle, VehicleId, VehicleKind};
use std::collections::{BTreeMap, BTreeSet};

/// A map position in world units, as the audio wants it: cells.
pub fn cells(x: u16, z: u16) -> Vec2 {
    Vec2::new(x as f32, z as f32) / pop3_format::WORLD_UNITS_PER_CELL as f32
}

/// A stable draw from a few numbers, for the original's random picks (which of two ids, a 1-in-n roll).
pub fn roll(a: u64, b: u64) -> u64 {
    let mut z = a.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ b.wrapping_add(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// What of a person's doings makes a sound when it starts or ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Other,
    Tumbling,
    Whirled,
    Drowning,
    Dying,
    Casting(Option<SpellKind>),
}

pub fn phase(unit: &Unit) -> Phase {
    match unit.action {
        Action::Tumbling => Phase::Tumbling,
        Action::Whirled { .. } => Phase::Whirled,
        Action::Drowning { .. } => Phase::Drowning,
        Action::Dying { .. } | Action::Dead { .. } | Action::Spirit { .. } => Phase::Dying,
        Action::Casting { .. } => Phase::Casting(unit.casting()),
        _ => Phase::Other,
    }
}

/// A person as last seen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Seen {
    pub phase: Phase,
    pub kind: UnitKind,
    /// Its vertical speed, while thrown.
    pub fall: i16,
    pub invisible: bool,
    /// A preacher's last voiced gesture (`sermon::Pulpit::gesture`).
    pub voiced: Option<Tick>,
    /// When a preacher converted it.
    pub converted: Option<Tick>,
    /// The melee blow it is dealing, and on whom.
    pub strike: Option<(Blow, UnitId)>,
    /// Shoving in a challenge.
    pub shoving: bool,
}

pub fn seen(unit: &Unit) -> Seen {
    let voiced = match unit.action {
        Action::Preaching(pulpit) => pulpit.gesture.filter(|g| g.2).map(|g| g.1),
        _ => None,
    };
    let strike = match unit.action {
        Action::Melee {
            stance: Stance::Striking { blow, on, .. },
            ..
        } => Some((blow, on)),
        _ => None,
    };
    let shoving = matches!(
        unit.action,
        Action::Challenge {
            role: Role::Shoving { .. },
            ..
        }
    );
    Seen {
        phase: phase(unit),
        kind: unit.kind,
        fall: unit.motion.velocity.y,
        invisible: unit.statuses.invisible.is_on(),
        voiced,
        converted: unit.converted,
        strike,
        shoving,
    }
}

/// Rising faster than this, a thrown person screams (sound `0xC4`).
pub const SCREAM_RISE: i16 = 90;
/// Landing this fast or faster (falling), a thrown person grunts (`0x09`, `0x1B`: the same threshold as the dust,
/// "Person physics" [exe]).
pub const GRUNT_FALL: i16 = -100;

/// The sounds of a person going from `before` to `now` (sound.md "Sound id table"): a death cry (the shaman's own,
/// a ghost's poof; the angel none here, its roar is not modelled); the drowning cry; a scream on being thrown (a
/// shaman at any speed, the others rising faster than 90) or sucked into a whirlwind; a grunt landing at -100 or
/// faster and living (not a wildman); the casting shaman's shout, as the spell leaves her (`Unit::casting` tells it
/// until then); a wildman or a preacher's listener converted; a preacher's sermon voice; turning invisible and back.
pub fn person_cues(before: Option<Seen>, now: Seen, unit: &Unit, own: bool) -> Vec<SoundCue> {
    let Some(before) = before else {
        return Vec::new();
    };
    let mut cues = Vec::new();
    let shaman = now.kind == UnitKind::Shaman;
    let scream = if own {
        SoundCue::ShamanScream
    } else {
        SoundCue::EnemyShamanScream
    };
    if before.phase != now.phase {
        match now.phase {
            Phase::Dying => cues.extend(match now.kind {
                _ if unit.statuses.ghost => Some(SoundCue::GhostDie),
                UnitKind::Shaman if own => Some(SoundCue::ShamanDie),
                UnitKind::Shaman => Some(SoundCue::EnemyShamanDie),
                UnitKind::AngelOfDeath => None,
                _ => Some(SoundCue::Death),
            }),
            Phase::Drowning => cues.push(SoundCue::Drown),
            Phase::Tumbling if before.phase != Phase::Whirled => {
                if shaman {
                    cues.push(scream);
                } else if now.fall > SCREAM_RISE {
                    cues.push(SoundCue::IntoAir);
                }
            }
            Phase::Whirled => cues.push(if shaman { scream } else { SoundCue::IntoWind }),
            Phase::Casting(None) if shaman => {
                if let Phase::Casting(Some(spell)) = before.phase {
                    cues.push(if own {
                        SoundCue::CastShout(spell)
                    } else {
                        SoundCue::EnemyCastShout(spell)
                    });
                }
            }
            _ => {}
        }
        if before.phase == Phase::Tumbling
            && matches!(now.phase, Phase::Other | Phase::Casting(_))
            && before.fall <= GRUNT_FALL
        {
            match now.kind {
                UnitKind::Shaman => cues.push(SoundCue::ShamanLand),
                UnitKind::Wildman | UnitKind::AngelOfDeath => {}
                _ => cues.push(SoundCue::Land),
            }
        }
    }
    // A wildman converted, or a preacher's listener (sound.md "Sound id table": 0x05 on the candidate).
    if (before.kind == UnitKind::Wildman && now.kind != UnitKind::Wildman)
        || (now.converted.is_some() && now.converted != before.converted)
    {
        cues.push(SoundCue::Converted);
    }
    // A preacher's voice with a gesture, when it has listeners: 0x33 the player's, 0xBD another tribe's.
    if now.voiced.is_some() && now.voiced != before.voiced {
        cues.push(if own {
            SoundCue::Sermon
        } else {
            SoundCue::EnemySermon
        });
    }
    if now.invisible != before.invisible {
        cues.push(if now.invisible {
            SoundCue::Invisible
        } else {
            SoundCue::InvisibleOff
        });
    }
    cues
}

/// Someone new on the map: a brave of the player's (`0x28`, a hut's birth: its only way to come up unseen before, bar
/// Ghost Army's copies), an Angel of Death of anyone's (`0xD8`).
pub fn arrival_cue(before: Option<Seen>, now: Seen, unit: &Unit) -> Option<SoundCue> {
    if before.is_some() || unit.statuses.ghost || !unit.is_alive() {
        return None;
    }
    match now.kind {
        UnitKind::Brave if own(unit.owner) => Some(SoundCue::Birth),
        UnitKind::AngelOfDeath => Some(SoundCue::AngelVoice),
        _ => None,
    }
}

/// What `player` hears of a shaman dying or coming back, flat: its own back (`0x6B`) or dead (`0xD1`), another
/// tribe's killed by it (`0xD0`).
pub fn soul_cue(
    before: Option<Seen>,
    now: Seen,
    unit: &Unit,
    player: game_core::tribes::TribeId,
) -> Option<SoundCue> {
    if now.kind != UnitKind::Shaman || unit.statuses.ghost {
        return None;
    }
    let own = unit.owner == Owner::Tribe(player);
    let was_dying = before?.phase == Phase::Dying;
    match (was_dying, now.phase == Phase::Dying) {
        (true, false) if own => Some(SoundCue::ShamanBack),
        (false, true) if own => Some(SoundCue::BadSwirl),
        (false, true) if unit.last_attacker() == Some(Owner::Tribe(player)) => {
            Some(SoundCue::SoulSwirl)
        }
        _ => None,
    }
}

/// The sounds of a fighter's move ending (rev/combat.md "Fight", "Pre-fight"; sound.md "Sound id table"):
/// a challenge's shove or a melee's knocking or clean blow punches (`0x0D`); a trading blow punches too (`0x0E`), a
/// warrior's clashes swords on a warrior (`0x27`), else flashes its sword (`0x2B`) with a grunt on the one struck
/// (`0x32`). Each with whether it sounds on the one struck rather than the fighter.
pub fn move_end_cues(
    before: &Seen,
    now: &Seen,
    on_kind: Option<UnitKind>,
) -> Vec<(SoundCue, bool)> {
    if before.shoving && !now.shoving {
        return vec![(SoundCue::Punch, false)];
    }
    let Some((blow, on)) = before.strike else {
        return Vec::new();
    };
    if now.strike == Some((blow, on)) {
        return Vec::new();
    }
    match blow {
        Blow::Knock | Blow::Clean => vec![(SoundCue::Punch, false)],
        Blow::Trade if before.kind != UnitKind::Warrior => vec![(SoundCue::PunchTrade, false)],
        Blow::Trade if on_kind == Some(UnitKind::Warrior) => vec![(SoundCue::SwordClash, false)],
        Blow::Trade => vec![(SoundCue::SwordFlash, false), (SoundCue::HitGrunt, true)],
    }
}

/// Turns between two work sounds of one worker. Ours: the original plays one per animation cycle on its sync
/// frame (sound.md "Sound id table"), the client does not see the frame.
pub const WORK_EVERY: u32 = 8;

/// A wildman mutters 1 time in this many turns idle.
pub const MUTTER_ODDS: u64 = 256;

/// The sound a person makes this turn while it works or burns, its own (one at a time per owner: a per-turn sound
/// carries on rather than stacking): an angel's roar and a prayer too. `draw` picks between the two eat/drink ids and rolls the mutter.
pub fn turn_cue(unit: &Unit, now: Tick, draw: u64) -> Option<SoundCue> {
    if unit.angel.is_some_and(|a| a.roar > 0) {
        return Some(SoundCue::AngelRoar);
    }
    let beat = (now.to_wire().wrapping_add(unit.id.raw())).is_multiple_of(WORK_EVERY);
    match unit.action {
        Action::OnFire { .. } | Action::Panicking { .. } => Some(SoundCue::OnFire),
        Action::Grazing { drink, .. } => Some(match (drink, draw.is_multiple_of(2)) {
            (false, true) => SoundCue::Eat,
            (false, false) => SoundCue::WildEat,
            (true, true) => SoundCue::Drink,
            (true, false) => SoundCue::WildDrink,
        }),
        Action::Worshipping {
            at: WorshipAt::Totem { .. },
        } if unit.kind != UnitKind::Shaman => Some(SoundCue::PrayerChant),
        Action::Idle if unit.kind == UnitKind::Wildman => {
            draw.is_multiple_of(MUTTER_ODDS).then_some(SoundCue::Mutter)
        }
        Action::Chopping { .. } | Action::Hacking { .. } if beat => Some(SoundCue::Chop),
        Action::PickingUpWood { .. } if beat => Some(SoundCue::ChopPickUp),
        Action::Building { left }
            if crate::units::art::hammer_turn(left.done().get(), unit.id.raw()) == 1 =>
        {
            Some(SoundCue::Hammer)
        }
        Action::Hammering if beat => Some(SoundCue::Hammer),
        Action::Flattening { .. } if beat => Some(SoundCue::Stomp),
        _ => None,
    }
}

/// The one-shots an effect makes when it appears.
pub fn effect_cues(kind: &EffectKind) -> Vec<SoundCue> {
    use SoundCue::*;
    match kind {
        EffectKind::Splash => vec![Splash],
        EffectKind::Explosion => vec![BlastImpact],
        EffectKind::PanickingBlast(b) if b.wet => vec![FireballFalls, FireballSplash, Splash],
        EffectKind::PanickingBlast(_) => vec![FireballFalls, BlastImpact],
        EffectKind::SimpleBlast(_) => vec![Whoosh],
        EffectKind::Lightning(_) => vec![Thunder],
        EffectKind::GhostArmy(_) => vec![GhostArmyCast],
        EffectKind::LandBridge(_) => vec![BridgeCast, BridgeCast2],
        EffectKind::AngelOfDeath(_) => vec![AngelCast, AngelFall],
        EffectKind::AngelOfDeathShockwave(_) => vec![AngelLand],
        EffectKind::Flatten(_) => vec![FlattenCast],
        EffectKind::Convert(_) => vec![ConvertCast],
        EffectKind::Hypnotism(_) => vec![HypnotismCast],
        EffectKind::Firebrand { .. } => vec![Throw],
        EffectKind::GroundFire => vec![FireCatches],
        _ => Vec::new(),
    }
}

/// Turns left under which the whirlwind's wind stops.
pub const WIND_TAIL: u32 = 12;

/// The loop an effect keeps going while it lives: a variety loop (a fresh variant each time) or the same sample.
/// The whirlwind's wind stops once fewer than `WIND_TAIL` turns remain; the lava flow's once it
/// stops growing (a fissure, which never grows, has none).
pub fn effect_loop(kind: &EffectKind, left: u32) -> Option<(SoundCue, LoopKind)> {
    match kind {
        EffectKind::Whirlwind(_) if left >= WIND_TAIL => Some((SoundCue::Wind, LoopKind::Variety)),
        EffectKind::Swarm(_) => Some((SoundCue::Swarm, LoopKind::Variety)),
        EffectKind::Swamp(_) => Some((SoundCue::Swamp, LoopKind::Variety)),
        EffectKind::GroundFire => Some((SoundCue::GroundFire, LoopKind::Variety)),
        EffectKind::Erode(_) => Some((SoundCue::ErodeRumble, LoopKind::Repeat)),
        EffectKind::Earthquake(_) => Some((SoundCue::QuakeRumble, LoopKind::Repeat)),
        EffectKind::Volcano(_) | EffectKind::IslandRise(_) => {
            Some((SoundCue::VolcanoRumble, LoopKind::Repeat))
        }
        EffectKind::Lava(l) if l.is_spreading() => Some((SoundCue::Lava, LoopKind::Repeat)),
        _ => None,
    }
}

/// A sound an effect makes at one point of its life, as its turns left go from `before` to `now`: the earthquake's
/// crack halfway (turn 60 of 120), the volcano's cone starting to rise (turn 80 of 160).
pub fn effect_moment(kind: &EffectKind, total: u32, before: u32, now: u32) -> Option<SoundCue> {
    let (cue, at) = match kind {
        EffectKind::Earthquake(_) => (SoundCue::QuakeCrack, total / 2),
        EffectKind::Volcano(_) => (SoundCue::VolcanoRise, total / 2),
        // As its first land breaks the surface [guess: when it plays is not traced].
        EffectKind::IslandRise(_) => (SoundCue::VolcanoRise, total / 8),
        _ => return None,
    };
    (before > at && now <= at).then_some(cue)
}

/// A vehicle's moving loop, from setting off to parking (`0x4F` boat, `0x4E` balloon).
pub fn vehicle_loop(kind: VehicleKind, state: &VehicleState) -> Option<SoundCue> {
    matches!(state, VehicleState::Moving { .. }).then_some(match kind {
        VehicleKind::Boat => SoundCue::BoatRide,
        VehicleKind::Balloon => SoundCue::BalloonRide,
    })
}

fn wrecked(state: &VehicleState) -> bool {
    matches!(
        state,
        VehicleState::Sinking { .. } | VehicleState::Rising { .. }
    )
}

/// A vehicle destroyed: going down or up, or gone without either (blown up).
pub fn vehicle_end(
    kind: VehicleKind,
    before: &VehicleState,
    now: Option<&VehicleState>,
) -> Option<SoundCue> {
    let ends = match now {
        Some(now) => wrecked(now) && !wrecked(before),
        None => !wrecked(before),
    };
    ends.then_some(match kind {
        VehicleKind::Boat => SoundCue::BoatExplode,
        VehicleKind::Balloon => SoundCue::BalloonPop,
    })
}

/// A building crackles while its burn countdown is above this (`0x53`: its fire's first turns).
pub const CRACKLE_ABOVE: u32 = 79;

/// Fights before the ones the battle crowd hears (`0x6C`: silent below 7).
pub const QUIET_FIGHTS: usize = 6;

/// The battle crowd's volume, 0..1: the summed closeness (0..1 each) of every fight after the 6th, capped.
pub fn crowd_volume(closeness: &[f32]) -> f32 {
    closeness.iter().skip(QUIET_FIGHTS).sum::<f32>().min(1.0)
}

/// Loop keys, one namespace per kind of owner.
fn key(kind: u64, raw: u32) -> LoopKey {
    LoopKey(kind << 32 | raw as u64)
}
const KEY_EFFECT: u64 = 2;
const KEY_VEHICLE: u64 = 3;
const KEY_BUILDING: u64 = 4;
const KEY_CROWD: LoopKey = LoopKey(5 << 32);
const KEY_SHIELD: LoopKey = LoopKey(6 << 32);
const KEY_LOW_HEALTH: u64 = 7;
const KEY_CAMPFIRE: u64 = 8;
/// At most this many low-health loops at once, the nearest (`[ours]`: the original's channel limit does it).
const LOW_HEALTH_LOOPS: usize = 3;

/// The loops one kind of owner keeps going: sends each frame's wanted set, stops what dropped out of it.
#[derive(Default)]
pub struct Kept(BTreeSet<LoopKey>);

impl Kept {
    pub fn update(
        &mut self,
        wanted: Vec<PlayLoop>,
        plays: &mut MessageWriter<PlayLoop>,
        stops: &mut MessageWriter<StopLoop>,
    ) {
        let now: BTreeSet<LoopKey> = wanted.iter().map(|l| l.key).collect();
        stops.write_batch(self.0.difference(&now).map(|&k| StopLoop(k)));
        plays.write_batch(wanted);
        self.0 = now;
    }
}

pub fn looping(
    key: LoopKey,
    cue: SoundCue,
    kind: LoopKind,
    at: Option<Vec2>,
    volume: f32,
) -> PlayLoop {
    PlayLoop {
        key,
        sound: Sound::from(cue),
        kind,
        at,
        volume,
    }
}

/// The turn last seen: a turn going back is a new map, what was seen before is forgotten.
#[derive(Default)]
struct Turn(Option<Tick>);

impl Turn {
    /// (a new turn since the last frame, a new map).
    fn advance(&mut self, map: &GameMap) -> (bool, bool) {
        let renewed = self.0.is_some_and(|t| map.now.since(t) < 0);
        let ticked = self.0 != Some(map.now);
        self.0 = Some(map.now);
        (ticked, renewed)
    }
}

fn own(owner: Owner) -> bool {
    owner == Owner::Tribe(crate::units::PLAYER)
}

#[derive(Default)]
struct UnitWatch {
    turn: Turn,
    seen: BTreeMap<UnitId, Seen>,
    /// How often a god cast each spell (`GameMap::casts`).
    cast: Option<Vec<u8>>,
}

/// The shouts of a player with no shaman of its own, a god (`GameMap::shaman_omni`), heard flat (sound.md "Sound id
/// table"): the spells cast more often than in `before`, which it brings up to date.
fn god_shouts(before: &mut Option<Vec<u8>>, map: &GameMap) -> Vec<SoundCue> {
    let player = crate::units::PLAYER;
    if !map.shaman_omni {
        *before = None;
        return Vec::new();
    }
    let now: Vec<u8> = SpellKind::ALL.map(|k| map.casts(player, k)).into();
    let Some(before) = before.replace(now.clone()) else {
        return Vec::new();
    };
    std::iter::zip(SpellKind::ALL, std::iter::zip(before, now))
        .filter(|(_, (before, now))| now > before)
        .map(|(k, _)| SoundCue::CastShout(k))
        .collect()
}

fn unit_sounds(
    map: Res<CurrentMap>,
    mut watch: Local<UnitWatch>,
    mut sounds: MessageWriter<PlaySound>,
) {
    let map = &map.0;
    let watch = &mut *watch;
    let (ticked, renewed) = watch.turn.advance(map);
    if renewed {
        watch.seen.clear();
        watch.cast = None;
    }
    sounds.write_batch(
        god_shouts(&mut watch.cast, map)
            .into_iter()
            .map(PlaySound::flat),
    );
    let mut seen_now = BTreeMap::new();
    let mut invisible_said = false;
    let known = !watch.seen.is_empty();
    for unit in &map.units {
        let at = cells(unit.x, unit.z);
        let now = seen(unit);
        let before = watch.seen.get(&unit.id);
        if known {
            sounds.write_batch(
                arrival_cue(before.copied(), now, unit).map(|cue| PlaySound::at(cue, at)),
            );
            sounds.write_batch(
                soul_cue(before.copied(), now, unit, crate::units::PLAYER).map(PlaySound::flat),
            );
        }
        if let Some(before) = watch.seen.get(&unit.id) {
            let struck = before.strike.and_then(|(_, on)| map.unit(on));
            for (cue, on_struck) in move_end_cues(before, &now, struck.map(|u| u.kind)) {
                let at = match (on_struck, struck) {
                    (true, Some(t)) => cells(t.x, t.z),
                    _ => at,
                };
                sounds.write(PlaySound::at(cue, at));
            }
        }
        for cue in person_cues(
            watch.seen.get(&unit.id).copied(),
            now,
            unit,
            own(unit.owner),
        ) {
            // The invisibility sweep sounds once, not once per person it hides.
            if cue == SoundCue::Invisible && std::mem::replace(&mut invisible_said, true) {
                continue;
            }
            sounds.write(PlaySound::at(cue, at));
        }
        seen_now.insert(unit.id, now);
        if ticked
            && unit.inside.is_none()
            && let Some(cue) = turn_cue(
                unit,
                map.now,
                roll(unit.id.raw() as u64, map.now.to_wire() as u64),
            )
        {
            sounds.write(PlaySound::at(cue, at).owned_by(SoundOwner(unit.id.raw() as u64)));
        }
    }
    watch.seen = seen_now;
}

#[derive(Default)]
struct EffectWatch {
    turn: Turn,
    /// Each effect's turns left.
    left: BTreeMap<Id<Effect>, u32>,
    loops: Kept,
}

fn effect_sounds(
    map: Res<CurrentMap>,
    mut watch: Local<EffectWatch>,
    mut sounds: MessageWriter<PlaySound>,
    mut plays: MessageWriter<PlayLoop>,
    mut stops: MessageWriter<StopLoop>,
) {
    let map = &map.0;
    let watch = &mut *watch;
    let first = watch.turn.0.is_none();
    if watch.turn.advance(map).1 {
        watch.left.clear();
    }
    let mut loops = Vec::new();
    let mut left_now = BTreeMap::new();
    for (id, effect) in map.effects.iter() {
        let at = cells(effect.x, effect.z);
        let left = effect.left.left().get();
        match watch.left.get(&id) {
            None if !first => {
                sounds.write_batch(
                    effect_cues(&effect.kind)
                        .into_iter()
                        .map(|cue| PlaySound::at(cue, at)),
                );
            }
            Some(&before) => {
                sounds.write_batch(
                    effect_moment(&effect.kind, effect.left.total().get(), before, left)
                        .map(|cue| PlaySound::at(cue, at)),
                );
            }
            None => {}
        }
        if let Some((cue, kind)) = effect_loop(&effect.kind, left) {
            loops.push(looping(key(KEY_EFFECT, id.raw()), cue, kind, Some(at), 1.0));
        }
        left_now.insert(id, left);
    }
    watch.left = left_now;
    watch.loops.update(loops, &mut plays, &mut stops);
}

#[derive(Default)]
struct ShotWatch {
    turn: Turn,
    shots: BTreeSet<(u8, u32)>,
}

/// A shot launched whooshes (`0xA1`): Blast's fireball, a firewarrior's bolt; a volcano's fireball bursts out
/// (`0xBC`).
/// What a statue angel's effect sounds like the turn it is at `stage`, `turns` in: rock going under every 4 turns all
/// along, a blast as the angel starts to rise (rev/angel-of-death.md "The statue angel and its squadron (effect 91)").
fn statue_cues(stage: game_core::statue_angel::Stage, turns: u32) -> Vec<SoundCue> {
    use game_core::statue_angel::{RISE_TURNS, Stage};
    let mut cues = Vec::new();
    if turns.is_multiple_of(4) {
        cues.push(SoundCue::RockSink);
    }
    if stage == (Stage::Rise { left: RISE_TURNS }) {
        cues.push(SoundCue::BlastImpact);
    }
    cues
}

fn statue_sounds(
    map: Res<CurrentMap>,
    mut turn: Local<Turn>,
    mut sounds: MessageWriter<PlaySound>,
) {
    if turn.advance(&map.0).0 {
        for s in &map.0.statue_angels {
            sounds.write_batch(
                statue_cues(s.stage, s.turns)
                    .into_iter()
                    .map(|cue| PlaySound::at(cue, cells(s.at.0, s.at.1))),
            );
        }
    }
}

fn shot_sounds(
    map: Res<CurrentMap>,
    mut watch: Local<ShotWatch>,
    mut sounds: MessageWriter<PlaySound>,
) {
    let map = &map.0;
    let first = watch.turn.0.is_none();
    if watch.turn.advance(map).1 {
        watch.shots.clear();
    }
    const VOLCANO: u8 = 2;
    let shots: Vec<((u8, u32), Vec2)> = map
        .spell_shots
        .iter()
        .filter(|(_, s)| matches!(s.spell, game_core::spell::Spell::Blast { .. }))
        .map(|(id, f)| ((0, id.raw()), cells(f.at.0, f.at.1)))
        .chain(
            map.bolts
                .iter()
                .map(|(id, b)| ((1, id.raw()), cells(b.at.0, b.at.1))),
        )
        .chain(
            map.volcano_fireballs
                .iter()
                .map(|(id, b)| ((VOLCANO, id.raw()), cells(b.at.0, b.at.1))),
        )
        .collect();
    let cue = |kind: u8| match kind {
        VOLCANO => SoundCue::VolcanoThrow,
        _ => SoundCue::Whoosh,
    };
    if !first {
        sounds.write_batch(
            shots
                .iter()
                .filter(|(k, _)| !watch.shots.contains(k))
                .map(|(k, at)| PlaySound::at(cue(k.0), *at)),
        );
    }
    watch.shots = shots.into_iter().map(|(k, _)| k).collect();
}

#[derive(Default)]
struct VehicleWatch {
    turn: Turn,
    seen: BTreeMap<VehicleId, (VehicleKind, VehicleState, Vec2)>,
    loops: Kept,
}

fn vehicle_sounds(
    map: Res<CurrentMap>,
    mut watch: Local<VehicleWatch>,
    mut sounds: MessageWriter<PlaySound>,
    mut plays: MessageWriter<PlayLoop>,
    mut stops: MessageWriter<StopLoop>,
) {
    let map = &map.0;
    let watch = &mut *watch;
    if watch.turn.advance(map).1 {
        watch.seen.clear();
    }
    let now: BTreeMap<VehicleId, (VehicleKind, VehicleState, Vec2)> = map
        .vehicles
        .iter()
        .map(|(id, v): (VehicleId, &Vehicle)| (id, (v.kind, v.state, cells(v.x, v.z))))
        .collect();
    for (id, (kind, before, at)) in &watch.seen {
        let state = now.get(id).map(|(_, s, _)| s);
        if let Some(cue) = vehicle_end(*kind, before, state) {
            sounds.write(PlaySound::at(cue, now.get(id).map_or(*at, |v| v.2)));
        }
    }
    let loops = now
        .iter()
        .filter_map(|(id, (kind, state, at))| {
            vehicle_loop(*kind, state).map(|cue| {
                looping(
                    key(KEY_VEHICLE, id.raw()),
                    cue,
                    LoopKind::Variety,
                    Some(*at),
                    1.0,
                )
            })
        })
        .collect();
    watch.seen = now;
    watch.loops.update(loops, &mut plays, &mut stops);
}

#[derive(Default)]
struct BuildingWatch {
    turn: Turn,
    stages: BTreeMap<BuildingId, Stage>,
    /// Each building's wood used.
    used: BTreeMap<BuildingId, u32>,
    branches: BTreeSet<u32>,
    loops: Kept,
}

/// How near a building its whirlwind's or earthquake's centre is when it is what took the wood, cells `[ours]`: the
/// simulation does not say.
const STORM_REACH: f32 = 12.0;

/// The sound of a standing building at `at` losing wood, not to its own fire: cracking under a whirlwind or an
/// earthquake (`0x12`), else creaking with wear (`0x34`).
pub fn wood_lost_cue(map: &GameMap, at: Vec2) -> SoundCue {
    let size = map.terrain.size() as f32;
    let near = |p: Vec2| {
        let d = (p - at).abs();
        d.min(Vec2::splat(size) - d).max_element() <= STORM_REACH
    };
    let storm = map.effects.iter().any(|(_, e)| match &e.kind {
        EffectKind::Whirlwind(w) => w.active() && near(cells(w.pos().0, w.pos().1)),
        EffectKind::Earthquake(_) => near(cells(e.x, e.z)),
        _ => false,
    });
    if storm {
        SoundCue::WoodCrack
    } else {
        SoundCue::BuildingCreak
    }
}

/// Whether a building shaking under an attack creaks on turn `now`: every 4 turns, 1 chance in 4 (rev/combat.md "What
/// the owner is told" [exe]).
fn creaks(shaking: u16, now: u32, id: u32) -> bool {
    shaking > 0 && now.is_multiple_of(4) && roll(id as u64, now as u64).is_multiple_of(4)
}

/// A building's fire crackling for its first turns, the bell when one is finished, wood cracking or creaking off one,
/// and half the branches a whirlwind tears off snapping (`0xD4`).
fn building_sounds(
    map: Res<CurrentMap>,
    mut watch: Local<BuildingWatch>,
    mut sounds: MessageWriter<PlaySound>,
    mut plays: MessageWriter<PlayLoop>,
    mut stops: MessageWriter<StopLoop>,
) {
    let map = &map.0;
    let watch = &mut *watch;
    let (turned, renewed) = watch.turn.advance(map);
    if renewed {
        watch.stages.clear();
        watch.used.clear();
        watch.branches.clear();
    }
    let branches: BTreeSet<u32> = map
        .debris
        .iter()
        .filter(|(_, d)| d.kind == game_core::whirlwind::DebrisKind::Branch)
        .inspect(|(id, d)| {
            let snaps = roll(id.raw() as u64, 0xD4).is_multiple_of(2);
            if snaps && !watch.branches.contains(&id.raw()) {
                sounds.write(PlaySound::at(SoundCue::BranchSnap, cells(d.x, d.z)));
            }
        })
        .map(|(id, _)| id.raw())
        .collect();
    watch.branches = branches;
    let mut used = BTreeMap::new();
    let mut loops = Vec::new();
    let mut stages = BTreeMap::new();
    for b in &map.buildings {
        let at = cells(b.x, b.z);
        let stage = b.stage();
        if stage == Stage::Built
            && matches!(
                watch.stages.get(&b.id),
                Some(Stage::UnderConstruction { .. })
            )
        {
            sounds.write(PlaySound::at(SoundCue::BuildingDone, at));
        }
        if b.burning.is_some_and(|c| c.left().get() > CRACKLE_ABOVE) {
            loops.push(looping(
                key(KEY_BUILDING, b.id.raw()),
                SoundCue::BuildingFire,
                LoopKind::Variety,
                Some(at),
                1.0,
            ));
        }
        let lost = watch
            .used
            .get(&b.id)
            .is_some_and(|&was| (b.used as u32) < was);
        if lost && b.burning.is_none() {
            sounds.write(PlaySound::at(wood_lost_cue(map, at), at));
        }
        if turned && creaks(b.shaking, map.now.to_wire(), b.id.raw()) {
            sounds.write(PlaySound::at(SoundCue::BuildingCreak, at));
        }
        used.insert(b.id, b.used as u32);
        stages.insert(b.id, stage);
    }
    (watch.stages, watch.used) = (stages, used);
    watch.loops.update(loops, &mut plays, &mut stops);
}

/// The loops of `player`'s camp fires, one each while it burns (sound.md "Sound id table", 0xC0: the guard post's
/// marker loop, which the original creates for the local player only).
pub fn campfire_loops(map: &GameMap, player: game_core::tribes::TribeId) -> Vec<PlayLoop> {
    map.campfires
        .iter()
        .filter(|f| f.owner == game_core::tribes::Owner::Tribe(player))
        .map(|f| {
            looping(
                key(KEY_CAMPFIRE, f.id),
                SoundCue::GuardPost,
                LoopKind::Variety,
                Some(cells(f.x, f.z)),
                1.0,
            )
        })
        .collect()
}

/// The player's camp fires crackling.
fn campfire_sounds(
    map: Res<CurrentMap>,
    mut kept: Local<Kept>,
    mut plays: MessageWriter<PlayLoop>,
    mut stops: MessageWriter<StopLoop>,
) {
    kept.update(
        campfire_loops(&map.0, crate::units::PLAYER),
        &mut plays,
        &mut stops,
    );
}

/// The battle crowd, flat, over the fights in reach.
fn crowd_sound(
    map: Res<CurrentMap>,
    listener: Res<ListenerState>,
    mut kept: Local<Kept>,
    mut plays: MessageWriter<PlayLoop>,
    mut stops: MessageWriter<StopLoop>,
) {
    let closeness: Vec<f32> = map
        .0
        .coordinators
        .melees
        .iter()
        .map(|(_, m)| place(&listener.0, cells(m.at.0, m.at.1)).map_or(0.0, |p| p.gain))
        .collect();
    let volume = crowd_volume(&closeness);
    let loops = if volume > 0.0 {
        vec![looping(
            KEY_CROWD,
            SoundCue::BattleCrowd,
            LoopKind::Repeat,
            None,
            volume,
        )]
    } else {
        Vec::new()
    };
    kept.update(loops, &mut plays, &mut stops);
}

/// A shielded person alive within reach of the listener (ours for the original's "drawn near the camera").
pub fn shield_in_reach<'a>(units: impl IntoIterator<Item = &'a Unit>, listener: &Listener) -> bool {
    units.into_iter().any(|u| {
        u.is_alive() && u.statuses.shield.is_on() && place(listener, cells(u.x, u.z)).is_ok()
    })
}

/// The shield's hum, flat, while a shielded person is near.
fn shield_sound(
    map: Res<CurrentMap>,
    listener: Res<ListenerState>,
    mut kept: Local<Kept>,
    mut plays: MessageWriter<PlayLoop>,
    mut stops: MessageWriter<StopLoop>,
) {
    let loops = shield_in_reach(&map.0.units, &listener.0)
        .then(|| looping(KEY_SHIELD, SoundCue::ShieldHum, LoopKind::Repeat, None, 1.0))
        .into_iter()
        .collect();
    kept.update(loops, &mut plays, &mut stops);
}

/// The living people low on life within reach of the listener, nearest first, at most `LOW_HEALTH_LOOPS`: each
/// loops sound 0xCF over it (rev/spell-art.md "Status markers over people", rev/ui.md "Alerts, group numbers and tower
/// coverage"; ours checks every frame, not every 8 turns).
pub fn low_health_in_reach<'a>(
    units: impl IntoIterator<Item = &'a Unit>,
    listener: &Listener,
) -> Vec<(UnitId, Vec2)> {
    let mut near: Vec<(f32, UnitId, Vec2)> = units
        .into_iter()
        .filter(|u| {
            u.is_alive()
                && u.health.is_low()
                && u.kind != UnitKind::AngelOfDeath
                && !crate::units::invisible_to_player(u)
        })
        .filter_map(|u| {
            let at = cells(u.x, u.z);
            place(listener, at).ok().map(|p| (p.distance, u.id, at))
        })
        .collect();
    near.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    near.into_iter()
        .take(LOW_HEALTH_LOOPS)
        .map(|(_, id, at)| (id, at))
        .collect()
}

/// The low-health loop over each of the nearest people low on life.
fn low_health_sound(
    map: Res<CurrentMap>,
    listener: Res<ListenerState>,
    mut kept: Local<Kept>,
    mut plays: MessageWriter<PlayLoop>,
    mut stops: MessageWriter<StopLoop>,
) {
    let loops = low_health_in_reach(&map.0.units, &listener.0)
        .into_iter()
        .map(|(id, at)| {
            looping(
                key(KEY_LOW_HEALTH, id.raw()),
                SoundCue::LowHealth,
                LoopKind::Repeat,
                Some(at),
                1.0,
            )
        })
        .collect();
    kept.update(loops, &mut plays, &mut stops);
}

pub struct AudioWorldPlugin;

impl Plugin for AudioWorldPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            (
                unit_sounds,
                effect_sounds,
                statue_sounds,
                shot_sounds,
                vehicle_sounds,
                building_sounds,
                campfire_sounds,
                crowd_sound,
                shield_sound,
                low_health_sound,
            )
                .in_set(crate::menu::Gameplay),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_statue_grinds_every_4_turns_and_bangs_as_its_angel_rises() {
        use game_core::statue_angel::{RISE_TURNS, Stage};
        let breaking = Stage::Shatter { left: 9 };
        assert_eq!(statue_cues(breaking, 8), vec![SoundCue::RockSink]);
        assert!(statue_cues(breaking, 9).is_empty());
        let up = Stage::Rise { left: RISE_TURNS };
        assert_eq!(statue_cues(up, 101), vec![SoundCue::BlastImpact]);
        assert!(statue_cues(Stage::Rise { left: 3 }, 101).is_empty());
    }

    #[test]
    fn a_birth_sounds_for_the_players_braves_only_and_a_shamans_soul_by_whose_it_is() {
        let person = |owner, kind| Unit::new(Id::from_raw(1), owner, kind, (0, 0));
        let mine = person(crate::units::PLAYER, UnitKind::Brave);
        let theirs = person(game_core::tribes::TribeId::Red, UnitKind::Brave);
        assert_eq!(arrival_cue(None, seen(&mine), &mine), Some(SoundCue::Birth));
        assert_eq!(arrival_cue(None, seen(&theirs), &theirs), None);
        assert_eq!(arrival_cue(Some(seen(&mine)), seen(&mine), &mine), None);
        let her = person(crate::units::PLAYER, UnitKind::Shaman);
        let alive = seen(&her);
        let dead = Seen {
            phase: Phase::Dying,
            ..alive
        };
        let cue = |a, b, u: &Unit| soul_cue(Some(a), b, u, crate::units::PLAYER);
        assert_eq!(cue(alive, dead, &her), Some(SoundCue::BadSwirl));
        assert_eq!(cue(dead, alive, &her), Some(SoundCue::ShamanBack));
        let rival = person(game_core::tribes::TribeId::Red, UnitKind::Shaman);
        assert_eq!(cue(alive, dead, &rival), None, "not the player's kill");
    }

    #[test]
    fn wood_cracks_off_a_building_by_an_earthquake_and_creaks_off_with_wear() {
        let mut map = GameMap::sandbox_buildings();
        assert_eq!(
            wood_lost_cue(&map, Vec2::splat(50.0)),
            SoundCue::BuildingCreak
        );
        map.add_effect(game_core::earthquake::effect(
            game_core::tribes::TribeId::Red,
            (52 * 512, 50 * 512),
        ));
        assert_eq!(wood_lost_cue(&map, Vec2::splat(50.0)), SoundCue::WoodCrack);
        assert_eq!(
            wood_lost_cue(&map, Vec2::splat(90.0)),
            SoundCue::BuildingCreak
        );
    }

    #[test]
    fn an_attacked_building_creaks_about_every_16_turns() {
        let n = (0..1600).filter(|&t| creaks(6, t, 3)).count();
        assert!((70..=130).contains(&n), "{n}");
        assert!((0..1600).all(|t| !creaks(0, t, 3)), "not shaking");
    }

    #[test]
    fn only_the_player_s_camp_fires_loop_their_sound() {
        use game_core::campfire::Campfire;
        use game_core::tribes::TribeId;
        let mut map = GameMap::sandbox_units();
        map.campfires = vec![
            Campfire::new(3, TribeId::Blue, (10, 10)),
            Campfire::new(4, TribeId::Red, (20, 10)),
        ];
        let loops = campfire_loops(&map, TribeId::Blue);
        assert_eq!(loops.len(), 1);
        assert_eq!(loops[0].key, key(KEY_CAMPFIRE, 3));
        assert_eq!(loops[0].sound, Sound::from(SoundCue::GuardPost));
        assert_eq!(loops[0].kind, LoopKind::Variety);
    }

    #[test]
    fn the_nearest_three_people_low_on_life_loop_their_sound() {
        let mut map = GameMap::sandbox_units();
        map.units
            .iter_mut()
            .for_each(|u| u.health = game_core::health::Health::full(u.health.max()));
        let listener = Listener {
            focus: cells(map.units[0].x, map.units[0].z),
            ..Listener::default()
        };
        assert!(
            low_health_in_reach(&map.units, &listener).is_empty(),
            "everyone well"
        );
        for u in map.units.iter_mut().take(5) {
            u.health = game_core::health::Health::new(u.health.max() / 4, u.health.max());
        }
        let low = low_health_in_reach(&map.units, &listener);
        assert_eq!(low.len(), 3, "the nearest three only");
        let gap = |at: Vec2| place(&listener, at).unwrap().distance;
        assert!(
            low.windows(2).all(|w| gap(w[0].1) <= gap(w[1].1)),
            "nearest first"
        );
        let ids: Vec<UnitId> = low.iter().map(|l| l.0).collect();
        assert!(
            ids.iter()
                .all(|id| map.units.iter().take(5).any(|u| u.id == *id))
        );
    }
    use UnitKind::*;

    fn person(kind: UnitKind) -> Unit {
        Unit::new(
            Id::from_raw(1),
            Owner::Tribe(crate::units::PLAYER),
            kind,
            (0, 0),
        )
    }

    fn at(phase: Phase, kind: UnitKind) -> Seen {
        Seen {
            phase,
            kind,
            fall: 0,
            invisible: false,
            voiced: None,
            converted: None,
            strike: None,
            shoving: false,
        }
    }

    #[test]
    fn a_fighters_move_sounds_as_it_ends_by_blow_and_who_fights() {
        let on = Id::from_raw(9);
        let striking = |kind, blow| Seen {
            strike: Some((blow, on)),
            ..at(Phase::Other, kind)
        };
        let end = |kind, blow, on_kind| {
            move_end_cues(&striking(kind, blow), &at(Phase::Other, kind), on_kind)
        };
        assert!(
            move_end_cues(
                &striking(Brave, Blow::Knock),
                &striking(Brave, Blow::Knock),
                None
            )
            .is_empty(),
            "not before it ends"
        );
        assert_eq!(
            end(Brave, Blow::Knock, Some(Brave)),
            vec![(SoundCue::Punch, false)]
        );
        assert_eq!(
            end(Warrior, Blow::Clean, Some(Warrior)),
            vec![(SoundCue::Punch, false)]
        );
        assert_eq!(
            end(Brave, Blow::Trade, Some(Warrior)),
            vec![(SoundCue::PunchTrade, false)]
        );
        assert_eq!(
            end(Warrior, Blow::Trade, Some(Warrior)),
            vec![(SoundCue::SwordClash, false)]
        );
        assert_eq!(
            end(Warrior, Blow::Trade, Some(Brave)),
            vec![(SoundCue::SwordFlash, false), (SoundCue::HitGrunt, true)]
        );
        let shoving = Seen {
            shoving: true,
            ..at(Phase::Other, Brave)
        };
        assert_eq!(
            move_end_cues(&shoving, &at(Phase::Other, Brave), None),
            vec![(SoundCue::Punch, false)],
            "a shove's end"
        );
    }

    #[test]
    fn a_listener_converted_chimes_and_a_preachers_gesture_speaks_by_tribe() {
        let t = |n| Some(Tick::from_wire(n));
        let converted = Seen {
            converted: t(40),
            ..at(Phase::Other, Warrior)
        };
        assert_eq!(
            cues(at(Phase::Other, Warrior), converted, false),
            vec![SoundCue::Converted]
        );
        assert!(cues(converted, converted, false).is_empty(), "once");
        let voiced = Seen {
            voiced: t(48),
            ..at(Phase::Other, Preacher)
        };
        assert_eq!(
            cues(at(Phase::Other, Preacher), voiced, true),
            vec![SoundCue::Sermon]
        );
        assert_eq!(
            cues(at(Phase::Other, Preacher), voiced, false),
            vec![SoundCue::EnemySermon]
        );
        assert!(cues(voiced, voiced, true).is_empty(), "once a gesture");
    }

    fn cues(before: Seen, now: Seen, own: bool) -> Vec<SoundCue> {
        person_cues(Some(before), now, &person(now.kind), own)
    }

    #[test]
    fn nothing_sounds_the_first_time_a_person_is_seen() {
        assert!(person_cues(None, at(Phase::Dying, Brave), &person(Brave), true).is_empty());
    }

    #[test]
    fn a_death_cries_once_the_shaman_with_her_own_line() {
        assert_eq!(
            cues(at(Phase::Other, Brave), at(Phase::Dying, Brave), true),
            vec![SoundCue::Death]
        );
        assert_eq!(
            cues(at(Phase::Other, Shaman), at(Phase::Dying, Shaman), true),
            vec![SoundCue::ShamanDie]
        );
        assert_eq!(
            cues(at(Phase::Other, Shaman), at(Phase::Dying, Shaman), false),
            vec![SoundCue::EnemyShamanDie]
        );
        assert!(cues(at(Phase::Dying, Brave), at(Phase::Dying, Brave), true).is_empty());
        assert!(
            cues(
                at(Phase::Other, AngelOfDeath),
                at(Phase::Dying, AngelOfDeath),
                false
            )
            .is_empty()
        );
    }

    #[test]
    fn a_ghost_poofs_instead_of_crying() {
        let mut ghost = person(Warrior);
        ghost.statuses.ghost = true;
        assert_eq!(
            person_cues(
                Some(at(Phase::Other, Warrior)),
                at(Phase::Dying, Warrior),
                &ghost,
                true
            ),
            vec![SoundCue::GhostDie]
        );
    }

    #[test]
    fn only_a_fast_throw_screams_but_a_shaman_always_does() {
        let rising = |kind, fall| Seen {
            fall,
            ..at(Phase::Tumbling, kind)
        };
        assert_eq!(
            cues(at(Phase::Other, Warrior), rising(Warrior, 91), false),
            vec![SoundCue::IntoAir]
        );
        assert!(cues(at(Phase::Other, Warrior), rising(Warrior, 90), false).is_empty());
        assert_eq!(
            cues(at(Phase::Other, Shaman), rising(Shaman, 0), true),
            vec![SoundCue::ShamanScream]
        );
        assert_eq!(
            cues(at(Phase::Other, Shaman), rising(Shaman, 0), false),
            vec![SoundCue::EnemyShamanScream]
        );
        assert_eq!(
            cues(at(Phase::Other, Brave), at(Phase::Whirled, Brave), true),
            vec![SoundCue::IntoWind]
        );
        assert!(
            cues(at(Phase::Whirled, Brave), rising(Brave, 200), true).is_empty(),
            "thrown out of the whirlwind: already screamed"
        );
    }

    #[test]
    fn a_hard_landing_grunts_unless_it_kills_or_drowns() {
        let falling = |kind| Seen {
            fall: -100,
            ..at(Phase::Tumbling, kind)
        };
        assert_eq!(
            cues(falling(Warrior), at(Phase::Other, Warrior), false),
            vec![SoundCue::Land]
        );
        assert_eq!(
            cues(falling(Shaman), at(Phase::Other, Shaman), false),
            vec![SoundCue::ShamanLand]
        );
        assert!(cues(falling(Wildman), at(Phase::Other, Wildman), false).is_empty());
        assert!(
            cues(
                Seen {
                    fall: -99,
                    ..falling(Warrior)
                },
                at(Phase::Other, Warrior),
                false
            )
            .is_empty(),
            "soft"
        );
        assert_eq!(
            cues(falling(Warrior), at(Phase::Dying, Warrior), false),
            vec![SoundCue::Death]
        );
        assert_eq!(
            cues(falling(Warrior), at(Phase::Drowning, Warrior), false),
            vec![SoundCue::Drown]
        );
    }

    #[test]
    fn a_god_s_spells_are_shouted_flat_once_each_cast() {
        use game_core::command::Command;
        let mut map = GameMap::sandbox_spells();
        let mut watch = None;
        let blast = |map: &mut GameMap| {
            map.apply(&Command::Cast {
                player: crate::units::PLAYER,
                spell: game_core::spell::Spell::Blast { at: (0, 0) },
                on: None,
            });
        };
        assert!(god_shouts(&mut watch, &map).is_empty());
        assert_eq!(watch, None, "a shaman shouts her own");
        map.shaman_omni = true;
        map.units.retain(|u| u.kind != UnitKind::Shaman);
        assert!(god_shouts(&mut watch, &map).is_empty());
        blast(&mut map);
        let shout = vec![SoundCue::CastShout(SpellKind::Blast)];
        assert_eq!(god_shouts(&mut watch, &map), shout);
        assert!(god_shouts(&mut watch, &map).is_empty(), "once");
    }

    #[test]
    fn a_casting_shaman_shouts_her_spell_by_tribe() {
        let cast = Phase::Casting(Some(SpellKind::Blast));
        assert_eq!(
            cues(at(cast, Shaman), at(Phase::Casting(None), Shaman), true),
            vec![SoundCue::CastShout(SpellKind::Blast)]
        );
        assert_eq!(
            cues(at(cast, Shaman), at(Phase::Casting(None), Shaman), false),
            vec![SoundCue::EnemyCastShout(SpellKind::Blast)]
        );
        let silent = |a, b| cues(at(a, Shaman), at(b, Shaman), true).is_empty();
        assert!(silent(Phase::Other, cast), "not as she starts");
        assert!(silent(cast, Phase::Other), "nor when she breaks off");
        assert!(
            cues(
                at(Phase::Other, Shaman),
                at(Phase::Casting(None), Shaman),
                true
            )
            .is_empty()
        );
    }

    #[test]
    fn a_converted_wildman_chimes_and_invisibility_sounds_both_ways() {
        assert_eq!(
            cues(at(Phase::Other, Wildman), at(Phase::Other, Brave), false),
            vec![SoundCue::Converted]
        );
        let hidden = Seen {
            invisible: true,
            ..at(Phase::Other, Brave)
        };
        assert_eq!(
            cues(at(Phase::Other, Brave), hidden, true),
            vec![SoundCue::Invisible]
        );
        assert_eq!(
            cues(hidden, at(Phase::Other, Brave), true),
            vec![SoundCue::InvisibleOff]
        );
    }

    #[test]
    fn the_crowd_hears_only_fights_after_the_sixth() {
        assert_eq!(crowd_volume(&[1.0; 6]), 0.0);
        assert_eq!(crowd_volume(&[1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 0.25]), 0.25);
        assert_eq!(
            crowd_volume(&[0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.5, 0.75]),
            1.0,
            "capped"
        );
    }

    #[test]
    fn vehicles_sound_under_way_and_when_destroyed() {
        let moving = VehicleState::Moving { to: (0, 0) };
        assert_eq!(
            vehicle_loop(VehicleKind::Boat, &moving),
            Some(SoundCue::BoatRide)
        );
        assert_eq!(
            vehicle_loop(VehicleKind::Balloon, &moving),
            Some(SoundCue::BalloonRide)
        );
        assert_eq!(vehicle_loop(VehicleKind::Boat, &VehicleState::Parked), None);
        let sinking = VehicleState::Sinking {
            depth: 0,
            pitch: Default::default(),
        };
        assert_eq!(
            vehicle_end(VehicleKind::Boat, &moving, Some(&sinking)),
            Some(SoundCue::BoatExplode)
        );
        assert_eq!(
            vehicle_end(VehicleKind::Boat, &sinking, None),
            None,
            "gone under after sinking"
        );
        assert_eq!(
            vehicle_end(VehicleKind::Balloon, &moving, None),
            Some(SoundCue::BalloonPop)
        );
        assert_eq!(
            vehicle_end(VehicleKind::Balloon, &moving, Some(&moving)),
            None
        );
    }

    #[test]
    fn effects_sound_by_kind() {
        assert_eq!(effect_cues(&EffectKind::Splash), vec![SoundCue::Splash]);
        assert_eq!(
            effect_cues(&EffectKind::Explosion),
            vec![SoundCue::BlastImpact]
        );
        assert!(effect_cues(&EffectKind::Smoke).is_empty());
        assert_eq!(
            effect_loop(&EffectKind::GroundFire, 5),
            Some((SoundCue::GroundFire, LoopKind::Variety))
        );
        assert_eq!(effect_loop(&EffectKind::Splash, 5), None);
    }

    #[test]
    fn a_fireball_in_the_sea_splashes_twice() {
        let ball =
            game_core::panicking_blast::effect(game_core::tribes::TribeId::Blue, (0, 0), true);
        assert_eq!(
            effect_cues(&ball.kind),
            [
                SoundCue::FireballFalls,
                SoundCue::FireballSplash,
                SoundCue::Splash
            ]
        );
    }

    #[test]
    fn lava_rumbles_while_it_spreads_only() {
        let flow = game_core::lava::flowing(game_core::tribes::TribeId::Blue, (0, 0), 128);
        assert!(effect_loop(&flow.kind, 200).is_some());
        let fissure =
            game_core::lava::effect(game_core::tribes::TribeId::Blue, (0, 0), vec![(1, 1)]);
        assert_eq!(effect_loop(&fissure.kind, 30), None);
    }

    #[test]
    fn work_sounds_on_their_beat_eating_and_burning_every_turn() {
        let mut u = person(Brave);
        u.action = Action::Hammering;
        let beats = (0..WORK_EVERY * 2)
            .filter(|&t| turn_cue(&u, Tick::from_wire(t), 0).is_some())
            .count();
        assert_eq!(beats, 2);
        u.action = Action::Grazing {
            drink: false,
            at: (0, 0),
            left: game_core::time::Countdown::new(game_core::time::Ticks::new(99)),
        };
        assert!(
            (0..4).all(|t| turn_cue(&u, Tick::from_wire(t), 0).is_some()),
            "eating back to back"
        );
        u.action = Action::OnFire {
            away: (0, 0),
            left: game_core::time::Countdown::new(game_core::time::Ticks::new(5)),
        };
        assert!((0..4).all(|t| turn_cue(&u, Tick::from_wire(t), 0) == Some(SoundCue::OnFire)));
    }

    #[test]
    fn loop_keys_never_collide_across_kinds() {
        assert_ne!(key(KEY_EFFECT, 7), key(KEY_VEHICLE, 7));
        assert_ne!(key(KEY_BUILDING, 0), KEY_CROWD);
    }
}
