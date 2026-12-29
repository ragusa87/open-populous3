//! What a level is told with: named places, pyramids of knowledge, totems and events, each a few things of the level's
//! file working together (docs/specs/level-format.md "Things").

use crate::{Cell, Made, person_model};
use game_core::building::BuildingKind;
use game_core::spell_book::SpellKind;
use game_core::unit::UnitKind;
use pop3_format::Thing;
use pop3_format::level::{
    Availability, Discovery, KIND_BUILDING, KIND_EFFECT, KIND_PERSON, KIND_SCENERY, KIND_SPELL,
    Trigger,
};
use pop3_format::write::{NEUTRAL, pack_cell};

const SCENERY_TOTEM: u8 = 9;
const DISCOVERY_MANA: (u8, u8) = (6, 3);
const TRIGGER_FOLLOWERS: u8 = 0;
const TRIGGER_GONE: u8 = 2;
const TRIGGER_SHAMAN: u8 = 3;
const TRIGGER_LIBRARY: u8 = 4;

/// A thing's place in the file, as triggers name it.
pub type Slot = u16;

/// An effect the level sets off, by its model.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    GhostArmy = 12,
    Volcano = 15,
    Lightning = 17,
    AngelOfDeath = 19,
    Swarm = 21,
    Erosion = 23,
    LandBridge = 24,
    Earthquake = 26,
    /// A column of smoke, until a script deletes it.
    Smoke = 0x4F,
}

/// How a totem is prayed at.
#[derive(Clone, Copy, Debug)]
pub struct Prayer {
    /// Followers for the full speed; 0: the shaman, alone.
    pub people: u16,
    /// Its length: 100 is 33 seconds at full speed.
    pub time: i16,
    /// How often it gives; 0 for ever.
    pub gifts: i8,
}

impl Made {
    /// `cell` as `name` in the scripts (`crate::scripts`).
    pub fn place(&mut self, name: &str, cell: Cell) {
        assert!(!self.places.iter().any(|p| p.0 == name), "two `{name}`");
        self.header.markers[self.places.len()] = pack_cell(cell);
        self.places.push((name.to_string(), cell));
    }

    pub fn wild(&mut self, cells: &[Cell]) {
        for &cell in cells {
            let wildman = person_model(UnitKind::Wildman);
            self.level
                .push(Thing::at_cell(KIND_PERSON, wildman, NEUTRAL, cell));
        }
    }

    /// `n` people of `owner` standing about `centre`, clear of the buildings and the people already there.
    pub fn crowd(&mut self, owner: u8, kind: UnitKind, centre: Cell, n: usize) {
        let cells = self.free_cells(centre, n);
        self.people(owner, kind, &cells);
    }

    /// `n` wild people about `centre`.
    pub fn wild_crowd(&mut self, centre: Cell, n: usize) {
        let cells = self.free_cells(centre, n);
        self.wild(&cells);
    }

    /// The `n` cells nearest `centre`, one in two, clear of what is already placed.
    fn free_cells(&self, (x, z): Cell, n: usize) -> Vec<Cell> {
        let mut around: Vec<(i32, i32)> = (-8..=8)
            .flat_map(|dz| (-8..=8).map(move |dx| (dx, dz)))
            .filter(|(dx, dz)| (dx + dz) % 2 == 0)
            .collect();
        around.sort_by_key(|(dx, dz)| (dx * dx + dz * dz, *dz, *dx));
        let taken = |cell: (i32, i32)| {
            self.level.things.iter().any(|t| {
                let clear = match t.kind {
                    KIND_BUILDING => 3,
                    KIND_PERSON | KIND_SCENERY => 1,
                    _ => 0,
                };
                let (tx, tz) = ((t.x / 512) as i32, (t.z / 512) as i32);
                (tx - cell.0).abs().max((tz - cell.1).abs()) < clear
            })
        };
        let cells = around
            .into_iter()
            .map(|(dx, dz)| (x as i32 + dx, z as i32 + dz));
        let cells = cells.filter(|&c| !taken(c)).take(n);
        cells.map(|(x, z)| (x as u8, z as u8)).collect()
    }

    pub fn people(&mut self, owner: u8, kind: UnitKind, cells: &[Cell]) {
        for &cell in cells {
            self.person(owner, kind, cell);
        }
    }

    fn discovery(
        &mut self,
        cell: Cell,
        kind: (u8, u8),
        availability: Availability,
        mana: i32,
    ) -> Slot {
        self.level.push(Thing::discovery(
            cell,
            Discovery {
                kind: kind.0,
                model: kind.1,
                availability,
                trigger_type: 1,
                mana,
            },
        ))
    }

    /// One cast of `spell`, for a totem to give.
    pub fn one_shot(&mut self, cell: Cell, spell: SpellKind) -> Slot {
        self.discovery(cell, (KIND_SPELL, spell.model()), Availability::Once, 0)
    }

    pub fn mana(&mut self, cell: Cell, amount: i32) -> Slot {
        self.discovery(cell, DISCOVERY_MANA, Availability::Once, amount)
    }

    /// `effect` at `cell`, once something sets it off; a bridge goes from there to `to`, lightning strikes `to`.
    pub fn effect(&mut self, effect: Effect, cell: Cell, to: Cell) -> Slot {
        let mut thing = Thing::at_cell(KIND_EFFECT, effect as u8, NEUTRAL, cell);
        let world = |c: u8| (c as u16 * 512 + 256) as i16 as i32;
        thing.raw[7..11].copy_from_slice(&world(to.0).to_le_bytes());
        thing.raw[11..15].copy_from_slice(&world(to.1).to_le_bytes());
        self.level.push(thing)
    }

    fn trigger(&mut self, cell: Cell, trigger: Trigger, targets: &[Slot]) -> Slot {
        let mut slots = [0; 10];
        slots[..targets.len()].copy_from_slice(targets);
        self.level.push(Thing::trigger(
            cell,
            Trigger {
                targets: slots,
                ..trigger
            },
        ))
    }

    /// A pyramid of knowledge, its door on the -z, -x, +z, +x side for `facing` 0 to 3, teaching a spell.
    pub fn pyramid(&mut self, cell: Cell, facing: u16, spell: SpellKind, time: i16) {
        self.teaches(cell, facing, (KIND_SPELL, spell.model()), time);
    }

    /// The same, teaching to build `kind`.
    pub fn pyramid_of(&mut self, cell: Cell, facing: u16, kind: BuildingKind, time: i16) {
        self.teaches(cell, facing, (KIND_BUILDING, kind.model()), time);
    }

    fn teaches(&mut self, cell: Cell, facing: u16, what: (u8, u8), time: i16) {
        let vault = Thing::at_cell(KIND_BUILDING, BuildingKind::Vault.model(), NEUTRAL, cell);
        self.level.push(vault.turned(facing * 512));
        let gift = self.discovery(cell, what, Availability::Permanent, 0);
        let library = Trigger {
            trigger_type: TRIGGER_LIBRARY,
            occurrences: 1,
            count: 1,
            pray_time: time,
            ..Trigger::default()
        };
        self.trigger(cell, library, &[gift]);
    }

    /// A totem giving `gifts` to whoever prays at it as `prayer` asks. Its slot, for something else to raise it.
    pub fn totem(&mut self, cell: Cell, prayer: Prayer, gifts: &[Slot]) -> Slot {
        let totem = Thing::at_cell(KIND_SCENERY, SCENERY_TOTEM, NEUTRAL, cell);
        let slot = self.level.push(totem);
        let trigger = Trigger {
            trigger_type: if prayer.people == 0 {
                TRIGGER_SHAMAN
            } else {
                TRIGGER_FOLLOWERS
            },
            cell_radius: 2,
            occurrences: prayer.gifts,
            count: prayer.people.max(1),
            pray_time: prayer.time,
            create_player_owned: 1,
            ..Trigger::default()
        };
        self.trigger(cell, trigger, gifts);
        slot
    }

    /// Something a script sets off with `TRIGGER_THING @NAME`, as often as it wants.
    pub fn event(&mut self, name: &str, cell: Cell, targets: &[Slot]) {
        self.place(name, cell);
        let trigger = Trigger {
            trigger_type: TRIGGER_FOLLOWERS,
            count: 1,
            pray_time: 1,
            create_player_owned: 1,
            ..Trigger::default()
        };
        self.trigger(cell, trigger, targets);
    }

    /// What happens once `tribe` has nobody left.
    pub fn when_gone(&mut self, tribe: u8, cell: Cell, targets: &[Slot]) {
        let trigger = Trigger {
            trigger_type: TRIGGER_GONE,
            occurrences: -1,
            count: tribe as u16,
            ..Trigger::default()
        };
        self.trigger(cell, trigger, targets);
    }
}
