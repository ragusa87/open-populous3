//! Random games: every tribe given random commands, all spells free. No one plays so; it reaches states a scripted
//! test does not (the soak run, `examples/soak.rs`; the saves kept from each release, docs/specs/savegame.md).

use crate::build_book::BUILDABLE;
use crate::command::Command;
use crate::map::{GameMap, Lcg};
use crate::spell::Spell;
use crate::spell_book::{SpellBook, SpellKind};
use crate::tribes::TribeId;
use crate::unit::{Order, Target, UnitKind, WorshipAt};

/// A command every so many ticks.
const COMMAND_EVERY: u32 = 5;

/// Maps of our own to play on, by name.
pub const MAPS: [(&str, fn() -> GameMap); 10] = [
    ("walk", GameMap::sandbox_walk),
    ("units", GameMap::sandbox_units),
    ("buildings", GameMap::sandbox_buildings),
    ("worship", GameMap::sandbox_worship),
    ("vehicles", GameMap::sandbox_vehicles),
    ("spells", GameMap::sandbox_spells),
    ("bridge", GameMap::sandbox_bridge),
    ("whirlwind", GameMap::sandbox_whirlwind),
    ("generated", || GameMap::generate(1)),
    ("generated-2", || GameMap::generate(2)),
];

/// A random game, turn by turn: the same `map` and `seed` play the same.
pub struct RandomPlay {
    pub map: GameMap,
    rng: Lcg,
    turn: u32,
}

impl RandomPlay {
    pub fn new(map: GameMap, seed: u32) -> Self {
        let mut map = map.seeded(seed);
        for state in map.tribe_state.iter_mut() {
            state.spells = SpellBook::unlimited();
        }
        RandomPlay {
            map,
            rng: Lcg(seed.wrapping_mul(7919)),
            turn: 0,
        }
    }

    pub fn step(&mut self) {
        if self.turn.is_multiple_of(COMMAND_EVERY)
            && let Some(c) = random_command(&self.map, &mut self.rng)
        {
            self.map.apply(&c);
        }
        self.map.tick();
        self.turn += 1;
    }
}

/// Something a player could ask for: aimed near one of the map's people more often than anywhere.
fn random_command(map: &GameMap, rng: &mut Lcg) -> Option<Command> {
    let mut pick = |n: usize| (rng.next_u32() as usize) % n.max(1);
    let near = map.units.get(pick(map.units.len()))?;
    let shift = |v: u16, by: usize| v.wrapping_add((by as u16).wrapping_sub(2048));
    let at = if pick(8) == 0 {
        (pick(65536) as u16, pick(65536) as u16)
    } else {
        (shift(near.x, pick(4096)), shift(near.z, pick(4096)))
    };
    let mine = map.units.get(pick(map.units.len()))?;
    let player = mine.owner.tribe()?;
    let building = map.buildings.get(pick(map.buildings.len()));
    let unit = mine.id;
    let order = |order| {
        Some(Command::OrderUnit {
            player,
            unit,
            order,
        })
    };
    match pick(24) {
        0..=5 => {
            let kind = SpellKind::ALL[pick(SpellKind::ALL.len())];
            // It would end every game at once.
            if kind == SpellKind::Armageddon && pick(10) != 0 {
                return None;
            }
            let shaman = map
                .units
                .iter()
                .find(|u| u.kind == UnitKind::Shaman && u.owner.tribe() == Some(player))?;
            let spell = Spell::aimed(kind, at, (shaman.x, shaman.z))?;
            Some(Command::Cast {
                player,
                spell,
                on: None,
            })
        }
        6..=8 => order(Order::MoveTo { x: at.0, z: at.1 }),
        9 => order(Order::Attack {
            target: Target::Unit(near.id),
        }),
        10 => order(Order::Attack {
            target: Target::Building(building?.id),
        }),
        11 => order(Order::Enter {
            site: (building?.x, building?.z),
        }),
        12 => order(Order::Build {
            site: (building?.x, building?.z),
        }),
        13 => {
            let tree = map.trees.get(pick(map.trees.len()))?;
            order(Order::CutTree {
                tree: (tree.x, tree.z),
            })
        }
        14 => {
            let vehicle = map.vehicles.iter().nth(pick(map.vehicles.len()))?.0;
            order(Order::Board { vehicle })
        }
        15 => {
            let (vehicle, _) = map.vehicles.iter().nth(pick(map.vehicles.len()))?;
            Some(Command::MoveVehicle {
                player,
                vehicle,
                to: at,
            })
        }
        16 => {
            let (vehicle, _) = map.vehicles.iter().nth(pick(map.vehicles.len()))?;
            Some(Command::Unload { player, vehicle })
        }
        17 | 18 => Some(Command::PlaceBuilding {
            player,
            kind: BUILDABLE[pick(BUILDABLE.len())],
            at: (at.0 & !511, at.1 & !511),
            facing: pick(4) as u8,
        }),
        19 => Some(Command::PlaceCampfire {
            player,
            at,
            units: vec![unit],
            chain: pick(2) == 0,
        }),
        20 => {
            let totem = map.totems.get(pick(map.totems.len()))?;
            order(Order::Worship {
                at: WorshipAt::Totem { id: totem.id },
            })
        }
        21 => order(Order::Disguise {
            tribe: TribeId::ALL[pick(TribeId::ALL.len())],
        }),
        22 => Some(Command::Dismantle {
            player,
            building: building?.id,
            on: pick(3) != 0,
        }),
        _ => Some(Command::SetPatrol {
            player,
            units: vec![unit],
            at,
        }),
    }
}
