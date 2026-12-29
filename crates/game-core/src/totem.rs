//! Totems: the places units pray at for a reward (docs/specs/worship.md). A level's totem is
//! scenery 9; who may pray at it, how many count and how long it takes come from the trigger on its
//! cell, and so does its look (`look_of`): a stone totem, a winged-death totem, a stone head or a totem pole.
//! The Worship sandbox shows every one.

use crate::building::{BuildingKind, Reward};
use crate::id::Id;
use crate::spell_book::SpellKind;
use crate::time::{Countdown, Every, Ticks};
use crate::unit::UnitId;
use pop3_format::level::{Availability, KIND_BUILDING, KIND_SCENERY, KIND_SPELL, Thing, Trigger};
use pop3_format::{Level, ThingData, WORLD_UNITS_PER_CELL};

/// Effect 88, "teleport": its trigger's tribe's shaman teleports to it.
const EFFECT_TELEPORT: u8 = 88;
/// Effect 5 "burn cell", 39 "explosion 2" and 92 "fill spell one-shots" (rev/worship.md "Worship: totem re-arm, head
/// damage, gift effects, cinematic, prison").
const EFFECT_BURN_CELL: u8 = 5;
/// Effect 90 "atlantis invoke" (rev/combat.md "Burning, flooding, attacks and moving ground").
const EFFECT_RAISE_ISLAND: u8 = 90;
const EFFECT_EXPLOSION_2: u8 = 39;
const EFFECT_FILL_SPELLS: u8 = 92;
/// Effect 91 "statue to AoD" (rev/angel-of-death.md "The statue angel and its squadron (effect 91)").
const EFFECT_STATUE_ANGEL: u8 = 91;

/// The things some trigger targets (their 0-based slots): created when it fires, not at level load
/// (rev/fog-of-war.md "Fog of war": "Totems and other level hooks").
pub fn targeted(level: &Level) -> std::collections::BTreeSet<u16> {
    level
        .things
        .iter()
        .filter_map(|t| match t.data() {
            ThingData::Trigger(trigger) => Some(trigger.targets),
            _ => None,
        })
        .flatten()
        .filter_map(|slot| slot.checked_sub(1))
        .collect()
}

/// Scenery model of the levels' totems.
pub const SCENERY_TOTEM: u8 = 9;
/// Trigger types: any of the tribe's units pray; only the shaman; only the shaman, and an Angel of
/// Death appears when it fires.
const TRIGGER_UNITS: u8 = 0;
const TRIGGER_SHAMAN: u8 = 3;
const TRIGGER_SHAMAN_ANGEL: u8 = 5;

/// A level totem's look from the prayer trigger on its cell (rev/camera.md "Scenery looks: plants and prayer
/// heads" [exe]): the shaman's own trigger a stone totem, the one bringing an Angel of Death the winged-death
/// totem, one giving a "once" discovery a stone head, any other a totem pole (the original's "permanent discovery"
/// look is empty and no level uses it).
pub fn look_of(trigger_type: u8, once_gift: bool) -> TotemKind {
    match trigger_type {
        TRIGGER_SHAMAN => TotemKind::Totem,
        TRIGGER_SHAMAN_ANGEL => TotemKind::WingedDeath,
        _ if once_gift => TotemKind::StoneHead,
        _ => TotemKind::Pole(0),
    }
}
/// Gauge length of a totem without a trigger (sandboxes), in ticks of full-speed praying.
pub const DEFAULT_PRAY_TIME: u16 = 100;
/// Discovery kind of mana (`DiscoveryType` 6).
const DISCOVERY_MANA: u8 = 6;
/// Tribes with a gauge of their own on each totem.
pub const TRIBES: usize = 4;
/// After its first gift the stone totem turns its rocks for `TURN_TICKS` [ours]. Once it gave its last, it sinks
/// at once, under its turn (`Totem::ticks_sunk`, worship.md "Totems").
pub const TURN_TICKS: Ticks = Ticks::millis(2000);
/// `InactiveTime` 0 stands for `TRIGGER_REACTIVE` (rev/worship.md "Level triggers: walk-in, timed, tribe gone,
/// firing and re-arming").
pub const TRIGGER_REACTIVE: u16 = 768;
/// A shaman's trigger (type 3) fires this long after its gauge fills: a 51-turn countdown, dropped the ready turn
/// itself, while the head plays its "fired" animation (same section).
pub const FIRE_DELAY: Ticks = Ticks::new(50);

/// A full gauge waiting out `FIRE_DELAY` before its gifts go to `tribe`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Firing {
    pub tribe: crate::tribes::TribeId,
    pub left: Countdown,
}

/// The original objects that look like something to pray at (objects.md).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum TotemKind {
    /// Totem with rotating rocks.
    Totem,
    /// Totem of the winged death, a bird perched on it.
    WingedDeath,
    /// Stone prayer totem.
    Prayer,
    StoneHead,
    /// Totem pole, three variants.
    Pole(u8),
}

impl TotemKind {
    pub const ALL: [TotemKind; 7] = [
        TotemKind::Totem,
        TotemKind::WingedDeath,
        TotemKind::Prayer,
        TotemKind::StoneHead,
        TotemKind::Pole(0),
        TotemKind::Pole(1),
        TotemKind::Pole(2),
    ];

    pub fn name(self) -> &'static str {
        match self {
            TotemKind::Totem => "Totem",
            TotemKind::WingedDeath => "Winged death totem",
            TotemKind::Prayer => "Prayer totem",
            TotemKind::StoneHead => "Stone head",
            TotemKind::Pole(_) => "Totem pole",
        }
    }
}

/// A totem's stable id (`GameMap::new_id_of`).
pub type TotemId = Id<Totem>;

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Totem {
    /// Given by `GameMap::add_totem`, never twice on a map (0 until then).
    pub id: TotemId,
    pub kind: TotemKind,
    /// Centre, world units (512 per cell).
    pub x: u16,
    pub z: u16,
    /// Units counted while praying (`TriggerCount`): the gauge is at full speed with that many.
    pub prayers: u16,
    /// Only the shaman may pray at it.
    pub shaman_only: bool,
    /// An Angel of Death appears when it fires.
    pub summons_angel: bool,
    /// Gauge length (the trigger's `PrayTime`).
    pub pray_time: u16,
    /// What it gives each time a tribe fills its gauge (the trigger's targets).
    pub gifts: Vec<Reward>,
    /// How many times it can give (the trigger's `NumOccurences`; 0: no limit, a guess), and how many
    /// times it gave.
    pub occurrences: u8,
    pub given: u8,
    /// Each tribe's gauge, `gauge::unit(prayers)` steps per `PrayTime` unit.
    pub gauges: [u32; TRIBES],
    /// The units praying at it, in the order they started: each tribe's first `prayers` count.
    pub queue: Vec<UnitId>,
    /// Ticks since it last gave (counting once it gave at all).
    pub since_given: u16,
    /// Told the player that another tribe prays here (alerts.rs).
    #[serde(default)]
    pub alerted: bool,
    /// Not risen yet: a trigger creates it (`Reward::WakeTotem`); nothing to see, hover or pray at till then.
    pub dormant: bool,
    /// Created by a trigger and still coming up out of the ground (`Rise`).
    pub rising: Option<Rise>,
    /// Sunk by a script (`REMOVE_HEAD_AT_POS`): done, whatever it gave.
    #[serde(default)]
    pub removed: bool,
    /// `PrayTime` 0: a walk-in, fired by anyone (only shamans if `shaman_only`) standing in the
    /// `(2 radius + 1)²` cells around it on a gauge update, praying or not (rev/worship.md "Level triggers").
    #[serde(default)]
    pub walk_in: bool,
    /// The trigger's `CellRadius`.
    #[serde(default)]
    pub radius: u8,
    /// `InactiveTime` (0 read as `TRIGGER_REACTIVE`): after its first gift, `pray_time` grows by a quarter of it.
    #[serde(default)]
    pub inactive_time: u16,
    /// `NumOccurences` below 0: it gives once, then stays disabled for good, twisted, and never sinks.
    #[serde(default)]
    pub disabled_after: bool,
    /// A shaman's trigger (type 3): its gifts wait `FIRE_DELAY` once its gauge is full.
    #[serde(default)]
    pub delayed: bool,
    /// The full gauge waiting out `FIRE_DELAY`.
    #[serde(default)]
    pub firing: Option<Firing>,
}

/// A totem a trigger created, coming up out of the ground (rev/worship.md "A totem a trigger creates rises
/// out of the ground" [exe]): buried `depth` world units under the ground, first waiting `wait`, then
/// `RISE_PER_TICK` a tick.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Rise {
    pub wait: Countdown,
    pub depth: u16,
    /// Its depth when it started rising: `ticks_risen` counts from it.
    pub from: u16,
}

/// How much it comes up a tick (a turn), world units [exe].
pub const RISE_PER_TICK: u16 = 3;
/// The rock-rise sound's rhythm while it rises [exe].
pub const RISE_SOUND: Every = Every::new(32);
/// How long the winged death totem waits, buried, before rising [exe].
pub const WINGED_DEATH_WAIT: Ticks = Ticks::new(128);
/// Triggers firing before this tick of the level stand their heads at once [exe: "the level's first 2 turns"].
pub const RISE_FROM_TICK: u32 = 2;

impl Rise {
    /// How deep a totem of `kind` starts [exe]: the stone totem 700, the stone head 600, any other look 550; the
    /// winged death totem waits first.
    pub fn of(kind: TotemKind) -> Rise {
        let depth = match kind {
            TotemKind::Totem => 700,
            TotemKind::StoneHead => 600,
            _ => 550,
        };
        let wait = if kind == TotemKind::WingedDeath {
            WINGED_DEATH_WAIT
        } else {
            Ticks::new(0)
        };
        Rise {
            wait: Countdown::new(wait),
            depth,
            from: depth,
        }
    }

    /// One tick: waits, else comes up. True once up.
    pub fn tick(&mut self) -> bool {
        if self.wait.left().get() > 0 {
            self.wait.tick();
            return false;
        }
        self.depth = self.depth.saturating_sub(RISE_PER_TICK);
        self.depth == 0
    }

    /// Ticks it spent coming up so far (the wait not counted).
    pub fn ticks_risen(&self) -> u32 {
        ((self.from - self.depth) / RISE_PER_TICK) as u32
    }

    /// Whether it is coming up (past its wait).
    pub fn moving(&self) -> bool {
        self.wait.left().get() == 0
    }
}

impl Totem {
    /// A totem any one unit fills in `DEFAULT_PRAY_TIME`.
    pub fn new(kind: TotemKind, (x, z): (u16, u16)) -> Self {
        Totem {
            id: Id::from_raw(0),
            kind,
            x,
            z,
            prayers: 1,
            shaman_only: false,
            summons_angel: false,
            pray_time: DEFAULT_PRAY_TIME,
            gifts: Vec::new(),
            occurrences: 0,
            given: 0,
            gauges: [0; TRIBES],
            queue: Vec::new(),
            since_given: 0,
            alerted: false,
            dormant: false,
            rising: None,
            removed: false,
            walk_in: false,
            radius: 0,
            inactive_time: TRIGGER_REACTIVE,
            disabled_after: false,
            delayed: false,
            firing: None,
        }
    }

    /// The totem of `thing` with what `trigger` asks for and gives (its targets in `level`); the
    /// defaults of `new` without one.
    pub fn from_trigger(level: &Level, thing: &Thing, trigger: Option<&Trigger>) -> Self {
        let totem = Totem::new(TotemKind::StoneHead, (thing.x, thing.z));
        let Some(t) = trigger else { return totem };
        let once = t.targets.iter().filter_map(|&slot| level.slot(slot)).any(|target| matches!(target.data(), ThingData::Discovery(d) if d.availability == Availability::Once));
        Totem {
            kind: look_of(t.trigger_type, once),
            prayers: t.count.max(1),
            shaman_only: matches!(t.trigger_type, TRIGGER_SHAMAN | TRIGGER_SHAMAN_ANGEL),
            summons_angel: t.trigger_type == TRIGGER_SHAMAN_ANGEL,
            pray_time: t.pray_time.max(1) as u16,
            gifts: t
                .targets
                .iter()
                .filter_map(|&slot| level.slot(slot))
                .map(|target| gift(target, t.create_player_owned != 0))
                .collect(),
            occurrences: if t.occurrences < 0 {
                1
            } else {
                t.occurrences as u8
            },
            walk_in: t.pray_time == 0,
            radius: t.cell_radius,
            inactive_time: match t.inactive_time {
                0 => TRIGGER_REACTIVE,
                n => n.unsigned_abs(),
            },
            disabled_after: t.occurrences < 0,
            delayed: t.trigger_type == TRIGGER_SHAMAN,
            ..totem
        }
    }

    /// A delayed totem (`delayed`) holds the first of the tribes whose gauge just filled for `FIRE_DELAY`
    /// (`firing`) and gives nothing yet; any other gives at once.
    pub fn wait_to_fire(&mut self, full: &mut Vec<crate::tribes::TribeId>) {
        if !self.delayed {
            return;
        }
        if let Some(&tribe) = full.first() {
            self.firing = Some(Firing {
                tribe,
                left: Countdown::new(FIRE_DELAY),
            });
        }
        full.clear();
    }

    /// Its gift given: a first one that leaves it in use lengthens the prayer needed by `inactive_time / 4`
    /// gauge updates (rev/worship.md "Level triggers").
    pub fn gave(&mut self) {
        if self.given == 0 && !self.disabled_after && !self.walk_in {
            self.pray_time = self.pray_time.saturating_add(self.inactive_time / 4);
        }
        self.given = self.given.saturating_add(1);
        self.since_given = 0;
        self.firing = None;
    }

    /// Its gauge's steps when full.
    pub fn full(&self) -> u32 {
        crate::gauge::full(self.pray_time, self.prayers)
    }

    /// It gave as many times as it can.
    pub fn is_exhausted(&self) -> bool {
        self.removed || self.occurrences > 0 && self.given >= self.occurrences
    }

    /// Exhausted and going under: not one left disabled for good by a negative `NumOccurences` (unless a script
    /// removed it).
    pub fn sinks(&self) -> bool {
        self.is_exhausted() && (self.removed || !self.disabled_after)
    }

    /// Up: not dormant, not still rising (it nods only once up [guess: it carries a flag it drops once up,
    /// rev/worship.md "A totem a trigger creates rises out of the ground"]; prayers start while it rises).
    pub fn is_up(&self) -> bool {
        !self.dormant && self.rising.is_none()
    }

    /// Going under, the way a woken one comes up in reverse (rev/worship.md "A totem a trigger creates rises out of
    /// the ground", "Going underground" [exe]): from the turn of its last gift (or its removal), the winged death
    /// totem after `WINGED_DEATH_WAIT`, `RISE_PER_TICK` a tick down to its look's depth (`Rise::of`: 700 / 600 /
    /// 550), then gone. The ticks it has been going down so far, past the wait; None when not sinking or still
    /// waiting.
    pub fn ticks_sunk(&self) -> Option<u32> {
        if !self.sinks() {
            return None;
        }
        (self.since_given as u32).checked_sub(Rise::of(self.kind).wait.total().get())
    }

    /// The ticks its sink takes, past the wait: its look's depth at `RISE_PER_TICK` a tick (234 / 200 / 184).
    pub fn sink_ticks(&self) -> u32 {
        (Rise::of(self.kind).from as u32).div_ceil(RISE_PER_TICK as u32)
    }

    /// How deep it has sunk, world units under the ground (0 till it starts).
    pub fn sunk_depth(&self) -> u16 {
        self.ticks_sunk().map_or(0, |m| {
            (m * RISE_PER_TICK as u32).min(Rise::of(self.kind).from as u32) as u16
        })
    }

    /// Coming up out of the ground (past its wait) or going under: what makes it shake the buildings round it.
    pub fn moving(&self) -> bool {
        let sinking = self.ticks_sunk().is_some_and(|m| m < self.sink_ticks());
        self.rising.is_some_and(|r| r.moving()) || sinking
    }

    /// Not risen yet, or exhausted and sunk under the ground: nothing to see, hover or pray at.
    pub fn is_gone(&self) -> bool {
        self.dormant || self.ticks_sunk().is_some_and(|m| m >= self.sink_ticks())
    }
}

/// What a trigger target gives: a discovered spell (one cast for a "once" discovery), building or
/// mana; anything else is not handled yet.
pub fn gift(target: &Thing, player_owned: bool) -> Reward {
    use crate::spell::Spell;
    use pop3_format::level::{KIND_EFFECT, KIND_PERSON, KIND_VEHICLE};
    let at = (target.x, target.z);
    let point = |(x, z): (u16, u16)| {
        (
            ((x as u32 + WORLD_UNITS_PER_CELL / 2) / WORLD_UNITS_PER_CELL) as i32,
            ((z as u32 + WORLD_UNITS_PER_CELL / 2) / WORLD_UNITS_PER_CELL) as i32,
        )
    };
    let cell = |(x, z): (u16, u16)| {
        (
            (x as u32 / WORLD_UNITS_PER_CELL) as i32,
            (z as u32 / WORLD_UNITS_PER_CELL) as i32,
        )
    };
    let owner = (!player_owned).then(|| crate::tribes::Owner::from_u8(target.owner));
    let aimed = match target.data() {
        ThingData::EffectTarget { x, z } => (x, z),
        _ => at,
    };
    if target.kind == KIND_EFFECT {
        let cast = match target.model {
            12 => Some(Spell::GhostArmy { at }),
            13 => Some(Spell::Invisibility { at }),
            15 => Some(Spell::Volcano { at }),
            16 => Some(Spell::Hypnotism { at }),
            pop3_format::level::EFFECT_LIGHTNING_BOLT => Some(Spell::Lightning { at: aimed }),
            18 => Some(Spell::Swamp { at }),
            19 => Some(Spell::AngelOfDeath { at }),
            20 => Some(Spell::Whirlwind { at }),
            21 => Some(Spell::Swarm { at }),
            22 => Some(Spell::Firestorm { at }),
            23 => Some(Spell::Erode { at: point(at) }),
            pop3_format::level::EFFECT_LAND_BRIDGE => Some(Spell::LandBridge {
                from: cell(at),
                to: cell(aimed),
            }),
            26 => Some(Spell::Earthquake { at }),
            30 => Some(Spell::Lightning { at }),
            31 => Some(Spell::Flatten { at }),
            73 => Some(Spell::Convert { at }),
            86 => Some(Spell::Armageddon { at }),
            _ => None,
        };
        if let Some(spell) = cast {
            return Reward::Cast(spell);
        }
        if let Some(kind) = crate::ground_smoke::SmokeKind::from_model(target.model) {
            return Reward::Smoke { kind, at };
        }
        match target.model {
            EFFECT_TELEPORT => return Reward::Teleport { to: at },
            EFFECT_BURN_CELL => return Reward::BurnCell { cell: cell(at) },
            EFFECT_EXPLOSION_2 => return Reward::Explosion { at },
            EFFECT_RAISE_ISLAND => return Reward::RaiseIsland,
            EFFECT_FILL_SPELLS => return Reward::FillSpells,
            _ => {}
        }
    }
    match (target.kind, target.model) {
        (KIND_PERSON, model) => {
            if let Some(kind) = crate::unit::UnitKind::from_person_model(model) {
                return Reward::Person { kind, owner, at };
            }
        }
        (KIND_BUILDING, model) => {
            return Reward::PlaceBuilding {
                kind: BuildingKind::from_model(model),
                owner,
                at,
                facing: target.facing(),
            };
        }
        (KIND_VEHICLE, 1 | 2) => {
            return Reward::Vehicle {
                kind: crate::vehicle::VehicleKind::Boat,
                owner,
                at,
            };
        }
        (KIND_VEHICLE, 3 | 4) => {
            return Reward::Vehicle {
                kind: crate::vehicle::VehicleKind::Balloon,
                owner,
                at,
            };
        }
        (KIND_SCENERY, SCENERY_TOTEM) => return Reward::WakeTotem { at },
        _ => {}
    }
    if matches!(target.data(), ThingData::Trigger(_)) {
        return Reward::WakeTotem { at };
    }
    match target.data() {
        ThingData::Discovery(d) if d.kind == KIND_SPELL => match SpellKind::from_model(d.model) {
            Some(kind) if d.availability == Availability::Once => Reward::OneShot(kind),
            Some(kind) => Reward::Spell(kind),
            None => Reward::Unhandled {
                kind: d.kind,
                model: d.model,
            },
        },
        ThingData::Discovery(d) if d.kind == KIND_BUILDING => {
            let kind = BuildingKind::from_model(d.model);
            if d.availability == Availability::Once {
                Reward::OneShotBuilding(kind)
            } else {
                Reward::Building(kind)
            }
        }
        ThingData::Discovery(d) if d.kind == DISCOVERY_MANA => Reward::Mana(d.mana.max(0) as u32),
        _ if target.kind == pop3_format::level::KIND_EFFECT
            && target.model == EFFECT_STATUE_ANGEL =>
        {
            Reward::StatueAngel {
                at: (target.x, target.z),
            }
        }
        _ if target.kind == pop3_format::level::KIND_EFFECT
            && target.model == pop3_format::level::EFFECT_REVEAL_FOG =>
        {
            Reward::RevealFog {
                cell: (
                    (target.x as u32 / WORLD_UNITS_PER_CELL) as i32,
                    (target.z as u32 / WORLD_UNITS_PER_CELL) as i32,
                ),
            }
        }
        _ => Reward::Unhandled {
            kind: target.kind,
            model: target.model,
        },
    }
}

/// The triggers standing on `thing`'s cell, in slot order.
pub fn triggers_on_cell(level: &Level, thing: &Thing) -> Vec<Trigger> {
    let cell = |t: &Thing| {
        (
            t.x as u32 / WORLD_UNITS_PER_CELL,
            t.z as u32 / WORLD_UNITS_PER_CELL,
        )
    };
    level
        .things
        .iter()
        .filter(|t| cell(t) == cell(thing))
        .filter_map(|t| match t.data() {
            ThingData::Trigger(trigger) => Some(trigger),
            _ => None,
        })
        .collect()
}

/// A level's totems (scenery 9), each with the prayer trigger on its cell; several totems on one
/// cell take its triggers in slot order (level 23).
pub fn totems_from_level(level: &Level) -> Vec<Totem> {
    let targeted = targeted(level);
    let is_totem = |t: &&Thing| t.kind == KIND_SCENERY && t.model == SCENERY_TOTEM;
    let totems: Vec<&Thing> = level.things.iter().filter(is_totem).collect();
    totems
        .iter()
        .enumerate()
        .map(|(i, t)| {
            let before = totems[..i]
                .iter()
                .filter(|o| (o.x / 512, o.z / 512) == (t.x / 512, t.z / 512))
                .count();
            let prayer = triggers_on_cell(level, t)
                .into_iter()
                .filter(|tr| {
                    matches!(
                        tr.trigger_type,
                        TRIGGER_UNITS | TRIGGER_SHAMAN | TRIGGER_SHAMAN_ANGEL
                    )
                })
                .nth(before);
            let cell = |o: &Thing| (o.x / 512, o.z / 512);
            let its_trigger_waits = level.things.iter().any(|o| {
                cell(o) == cell(t)
                    && matches!(o.data(), ThingData::Trigger(_))
                    && targeted.contains(&o.slot)
            });
            Totem {
                dormant: targeted.contains(&t.slot) || its_trigger_waits,
                ..Totem::from_trigger(level, t, prayer.as_ref())
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use pop3_format::level::{DAT_SIZE, KIND_GENERAL};

    fn level_with(things: &[[u8; 55]]) -> Level {
        let mut d = vec![0u8; DAT_SIZE];
        for (i, t) in things.iter().enumerate() {
            d[81_987 + i * 55..][..55].copy_from_slice(t);
        }
        Level::parse(&d).unwrap()
    }

    fn thing(model: u8, kind: u8, (cx, cz): (u16, u16), extra: &[u8]) -> [u8; 55] {
        let mut t = [0u8; 55];
        let (x, z) = (
            (cx * 512 + 256).to_le_bytes(),
            (cz * 512 + 256).to_le_bytes(),
        );
        t[..7].copy_from_slice(&[model, kind, 0, x[0], x[1], z[0], z[1]]);
        t[7..7 + extra.len()].copy_from_slice(extra);
        t
    }

    fn trigger(cell: (u16, u16), trigger_type: u8, count: u8, pray_time: u16) -> [u8; 55] {
        let mut t = thing(6, KIND_GENERAL, cell, &[trigger_type, 1, 0, 1, count]);
        t[33..35].copy_from_slice(&pray_time.to_le_bytes());
        t
    }

    fn totem(cell: (u16, u16)) -> [u8; 55] {
        thing(SCENERY_TOTEM, KIND_SCENERY, cell, &[])
    }

    #[test]
    fn effects_people_vehicles_and_heads_given_map_to_their_rewards() {
        use crate::spell::Spell;
        use pop3_format::level::{KIND_EFFECT, KIND_PERSON, KIND_VEHICLE};
        let at = (30 * 512 + 256, 40 * 512 + 256);
        let level = level_with(&[
            thing(23, KIND_EFFECT, (30, 40), &[]),
            thing(15, KIND_EFFECT, (30, 40), &[]),
            thing(88, KIND_EFFECT, (30, 40), &[]),
            thing(3, KIND_PERSON, (30, 40), &[]),
            thing(1, KIND_VEHICLE, (30, 40), &[]),
            totem((30, 40)),
            thing(5, KIND_EFFECT, (30, 40), &[]),
            thing(90, KIND_EFFECT, (30, 40), &[]),
        ]);
        let g: Vec<Reward> = level.things.iter().map(|t| gift(t, false)).collect();
        assert_eq!(
            g[0],
            Reward::Cast(Spell::Erode { at: (31, 41) }),
            "erosion on the nearest height point"
        );
        assert_eq!(g[1], Reward::Cast(Spell::Volcano { at }));
        assert_eq!(g[2], Reward::Teleport { to: at });
        assert_eq!(
            g[3],
            Reward::Person {
                kind: crate::unit::UnitKind::Warrior,
                owner: Some(crate::tribes::Owner::from_u8(0)),
                at
            }
        );
        assert_eq!(
            g[4],
            Reward::Vehicle {
                kind: crate::vehicle::VehicleKind::Boat,
                owner: Some(crate::tribes::Owner::from_u8(0)),
                at
            }
        );
        assert_eq!(g[5], Reward::WakeTotem { at });
        assert_eq!(
            g[6],
            Reward::BurnCell { cell: (30, 40) },
            "meaning not in the docs"
        );
        assert_eq!(g[7], Reward::RaiseIsland);
        assert_eq!(
            gift(&level.things[3], true),
            Reward::Person {
                kind: crate::unit::UnitKind::Warrior,
                owner: None,
                at
            },
            "CreatePlayerOwned"
        );
    }

    #[test]
    fn a_rising_totem_starts_deeper_by_look_and_comes_up_three_a_tick() {
        assert_eq!(
            [TotemKind::Totem, TotemKind::StoneHead, TotemKind::Pole(1)].map(|k| Rise::of(k).depth),
            [700, 600, 550]
        );
        let mut head = Rise::of(TotemKind::StoneHead);
        let ticks = (1..).find(|_| head.tick()).unwrap();
        assert_eq!((ticks, head.ticks_risen()), (200, 200), "16.7 s");
        let mut winged = Rise::of(TotemKind::WingedDeath);
        for _ in 0..WINGED_DEATH_WAIT.get() {
            assert!(!winged.moving() && !winged.tick());
        }
        assert_eq!(winged.depth, 550, "waits buried first");
        assert!(winged.moving());
        winged.tick();
        assert_eq!(winged.depth, 547);
    }

    #[test]
    fn an_exhausted_totem_sinks_from_its_last_gift_3_a_turn_to_its_look_s_depth() {
        let mut t = Totem::new(TotemKind::Totem, (0, 0));
        (t.occurrences, t.given, t.since_given) = (1, 1, 0);
        assert_eq!(t.sink_ticks(), 234);
        assert_eq!((t.ticks_sunk(), t.sunk_depth()), (Some(0), 0));
        assert!(t.moving() && !t.is_gone(), "at once, during its turn");
        t.since_given = 100;
        assert_eq!(t.sunk_depth(), 300);
        t.since_given = 233;
        assert!(t.moving() && t.sunk_depth() == 699 && !t.is_gone());
        t.since_given = 234;
        assert!(!t.moving() && t.is_gone() && t.sunk_depth() == 700);
        let head = Totem {
            kind: TotemKind::StoneHead,
            ..t.clone()
        };
        let pole = Totem {
            kind: TotemKind::Pole(1),
            ..t.clone()
        };
        assert_eq!((head.sink_ticks(), pole.sink_ticks()), (200, 184));
        let mut winged = Totem {
            kind: TotemKind::WingedDeath,
            since_given: 127,
            ..t.clone()
        };
        assert_eq!(
            (winged.ticks_sunk(), winged.moving()),
            (None, false),
            "waits first"
        );
        winged.since_given = 128 + 10;
        assert_eq!(winged.sunk_depth(), 30);
        let fresh = Totem::new(TotemKind::Totem, (0, 0));
        assert_eq!((fresh.ticks_sunk(), fresh.sunk_depth()), (None, 0));
    }

    #[test]
    fn its_look_comes_from_the_trigger_on_its_cell() {
        let once = thing(2, KIND_GENERAL, (0, 0), &[DISCOVERY_MANA, 3, 3, 1]);
        let mut gives_once = trigger((5, 5), 0, 1, 10);
        gives_once[13..15].copy_from_slice(&3u16.to_le_bytes());
        let level = level_with(&[
            totem((5, 5)),
            gives_once,
            once,
            totem((9, 9)),
            trigger((9, 9), 0, 1, 10),
            totem((12, 12)),
            trigger((12, 12), 3, 1, 10),
            totem((15, 15)),
            trigger((15, 15), 5, 1, 10),
            totem((20, 20)),
        ]);
        let kinds: Vec<TotemKind> = totems_from_level(&level).iter().map(|t| t.kind).collect();
        assert_eq!(
            kinds,
            [
                TotemKind::StoneHead,
                TotemKind::Pole(0),
                TotemKind::Totem,
                TotemKind::WingedDeath,
                TotemKind::StoneHead
            ]
        );
    }

    #[test]
    fn a_head_a_trigger_creates_starts_dormant() {
        let mut fire = trigger((5, 5), 0, 1, 10);
        fire[13..15].copy_from_slice(&3u16.to_le_bytes());
        let level = level_with(&[
            totem((5, 5)),
            fire,
            totem((20, 20)),
            trigger((20, 20), 0, 1, 10),
        ]);
        let t = totems_from_level(&level);
        assert!(!t[0].dormant);
        assert!(t[1].dormant, "slot 3 (1-based) is the second head");
        assert_eq!(
            t[0].gifts,
            vec![Reward::WakeTotem {
                at: (20 * 512 + 256, 20 * 512 + 256)
            }]
        );
    }

    #[test]
    fn a_land_bridge_effect_gives_a_bridge_from_its_cell_to_its_target() {
        let (x, z) = (
            (101 * 512 + 256u16).to_le_bytes(),
            (48 * 512 + 256u16).to_le_bytes(),
        );
        let level = level_with(&[thing(
            pop3_format::level::EFFECT_LAND_BRIDGE,
            pop3_format::level::KIND_EFFECT,
            (93, 48),
            &[x[0], x[1], 0, 0, z[0], z[1], 0, 0],
        )]);
        assert_eq!(
            gift(&level.things[0], false),
            Reward::Cast(crate::spell::Spell::LandBridge {
                from: (93, 48),
                to: (101, 48)
            })
        );
    }

    #[test]
    fn a_totem_takes_who_how_many_and_how_long_from_its_trigger() {
        let level = level_with(&[
            totem((9, 123)),
            trigger((9, 123), 0, 6, 420),
            totem((51, 9)),
            trigger((51, 9), 3, 1, 32),
            totem((83, 65)),
            trigger((83, 65), 5, 1, 10),
        ]);
        let t = totems_from_level(&level);
        assert_eq!(
            (t[0].prayers, t[0].shaman_only, t[0].pray_time),
            (6, false, 420),
            "any 6 units"
        );
        assert_eq!(
            (t[1].prayers, t[1].shaman_only, t[1].summons_angel),
            (1, true, false),
            "the shaman only"
        );
        assert_eq!(
            (t[2].shaman_only, t[2].summons_angel),
            (true, true),
            "the shaman, then an Angel of Death"
        );
        assert_eq!((t[0].x, t[0].z), (9 * 512 + 256, 123 * 512 + 256));
    }

    #[test]
    fn totems_on_one_cell_take_its_triggers_in_order_and_a_lone_one_the_defaults() {
        let level = level_with(&[
            totem((30, 84)),
            trigger((30, 84), 0, 6, 1000),
            totem((30, 84)),
            trigger((30, 84), 0, 1, 100),
            totem((5, 5)),
            trigger((5, 6), 0, 4, 50),
        ]);
        let t = totems_from_level(&level);
        assert_eq!((t[0].prayers, t[0].pray_time), (6, 1000));
        assert_eq!((t[1].prayers, t[1].pray_time), (1, 100));
        assert_eq!(
            (t[2].prayers, t[2].pray_time),
            (1, DEFAULT_PRAY_TIME),
            "its trigger is on the next cell"
        );
    }

    #[test]
    fn its_gifts_and_occurrences_come_from_the_trigger_targets() {
        let mut trig = trigger((9, 9), 0, 4, 50);
        trig[13..19].copy_from_slice(&[3, 0, 4, 0, 5, 0]);
        trig[10] = 2;
        let once = thing(
            2,
            KIND_GENERAL,
            (0, 0),
            &[KIND_SPELL, SpellKind::Swarm.model(), 3, 1],
        );
        let mut mana = thing(2, KIND_GENERAL, (0, 0), &[DISCOVERY_MANA, 3, 3, 1]);
        mana[11..15].copy_from_slice(&50_000i32.to_le_bytes());
        let effect = thing(91, 7, (0, 0), &[]);
        let level = level_with(&[totem((9, 9)), trig, once, mana, effect]);
        let t = &totems_from_level(&level)[0];
        assert_eq!(
            t.gifts,
            vec![
                Reward::OneShot(SpellKind::Swarm),
                Reward::Mana(50_000),
                Reward::StatueAngel { at: (256, 256) }
            ]
        );
        assert_eq!(t.occurrences, 2);
    }

    #[test]
    fn a_library_trigger_is_not_a_prayer_trigger() {
        let level = level_with(&[totem((1, 1)), trigger((1, 1), 4, 5, 77)]);
        assert_eq!(totems_from_level(&level)[0].pray_time, DEFAULT_PRAY_TIME);
    }
}
