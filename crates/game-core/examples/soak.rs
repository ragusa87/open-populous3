//! Plays games no one watches, to find what breaks: every sandbox, generated maps and the levels given, with random
//! commands of every tribe (all spells free), each run twice over: a replay must give the same checksums, and a game
//! saved and loaded back half way must go on the same.
//! `cargo run -p game-core --example soak -- [seeds] [ticks] [level.dat...]` (4 seeds, 4000 ticks).

use game_core::build_book::BUILDABLE;
use game_core::command::Command;
use game_core::map::{GameMap, Lcg};
use game_core::spell::Spell;
use game_core::spell_book::{SpellBook, SpellKind};
use game_core::tribes::TribeId;
use game_core::unit::{Order, Target, UnitKind, WorshipAt};

/// A command every so many ticks.
const COMMAND_EVERY: u32 = 5;
const DEFAULT_SEEDS: u32 = 4;
const DEFAULT_TICKS: u32 = 4000;

type Make = Box<dyn Fn() -> GameMap + Send + Sync>;

fn main() {
    let mut args = std::env::args().skip(1);
    let mut number = |default| {
        args.next()
            .map_or(default, |a| a.parse().expect("a number"))
    };
    let (seeds, ticks) = (number(DEFAULT_SEEDS), number(DEFAULT_TICKS));
    let mut games: Vec<(String, Make)> = vec![
        ("walk".into(), Box::new(GameMap::sandbox_walk)),
        ("units".into(), Box::new(GameMap::sandbox_units)),
        ("buildings".into(), Box::new(GameMap::sandbox_buildings)),
        ("worship".into(), Box::new(GameMap::sandbox_worship)),
        ("vehicles".into(), Box::new(GameMap::sandbox_vehicles)),
        ("spells".into(), Box::new(GameMap::sandbox_spells)),
        ("bridge".into(), Box::new(GameMap::sandbox_bridge)),
        ("whirlwind".into(), Box::new(GameMap::sandbox_whirlwind)),
        ("generated".into(), Box::new(|| GameMap::generate(1))),
        ("generated 2".into(), Box::new(|| GameMap::generate(2))),
    ];
    for path in args.map(std::path::PathBuf::from) {
        let name = path.display().to_string();
        let load = move || GameMap::load_custom(&path).expect("the level loads");
        games.push((name, Box::new(load)));
    }
    let runs: Vec<(usize, u32)> = (0..games.len())
        .flat_map(|g| (1..=seeds).map(move |s| (g, s)))
        .collect();
    let next = std::sync::atomic::AtomicUsize::new(0);
    let failed = std::sync::atomic::AtomicUsize::new(0);
    std::thread::scope(|scope| {
        for _ in 0..std::thread::available_parallelism().map_or(1, |n| n.get()) {
            scope.spawn(|| {
                while let Some(&(g, seed)) =
                    runs.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed))
                {
                    let (name, make) = &games[g];
                    let run = std::panic::AssertUnwindSafe(|| check(make, seed, ticks));
                    let verdict = std::panic::catch_unwind(run).unwrap_or(Err("panicked".into()));
                    if let Err(why) = verdict {
                        println!("{name}, seed {seed}: {why}");
                        failed.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    }
                }
            });
        }
    });
    let failed = failed.into_inner();
    println!("{} games, {failed} failed", runs.len());
    std::process::exit((failed > 0) as i32);
}

/// Plays a game, then again, saved and loaded back half way.
fn check(make: &Make, seed: u32, ticks: u32) -> Result<(), String> {
    let sums = |reload: Option<u32>| {
        let mut map = make().seeded(seed);
        for state in map.tribe_state.iter_mut() {
            state.spells = SpellBook::unlimited();
        }
        let mut rng = Lcg(seed.wrapping_mul(7919));
        let mut sums = Vec::new();
        for t in 0..ticks {
            if reload == Some(t) {
                let no_access = std::mem::take(&mut map.no_access);
                map = game_core::save::decode(&game_core::save::encode(&map)).expect("it loads");
                map.no_access = no_access;
                map.after_load();
            }
            if t % COMMAND_EVERY == 0
                && let Some(c) = random_command(&map, &mut rng)
            {
                map.apply(&c);
            }
            map.tick();
            sums.push(map.checksum());
        }
        sums
    };
    let first = sums(None);
    let again = sums(Some(ticks / 2));
    match first.iter().zip(&again).position(|(a, b)| a != b) {
        None => Ok(()),
        Some(t) if (t as u32) < ticks / 2 => Err(format!("its replay differs from tick {t}")),
        Some(t) => Err(format!("loaded back, it differs from tick {t}")),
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
