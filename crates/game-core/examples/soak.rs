//! Plays games no one watches, to find what breaks: every sandbox, generated maps and the levels given, with random
//! commands of every tribe (all spells free), each run twice over: a replay must give the same checksums, and a game
//! saved and loaded back half way must go on the same.
//! `cargo run -p game-core --example soak -- [seeds] [ticks] [level.dat...]` (4 seeds, 4000 ticks).

use game_core::map::GameMap;
use game_core::random_play::{MAPS, RandomPlay};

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
    let mut games: Vec<(String, Make)> = MAPS
        .iter()
        .map(|&(name, make)| (name.to_string(), Box::new(make) as Make))
        .collect();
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
        let mut play = RandomPlay::new(make(), seed);
        let mut sums = Vec::new();
        for t in 0..ticks {
            if reload == Some(t) {
                let no_access = std::mem::take(&mut play.map.no_access);
                let saved = game_core::save::encode(&(), &play.map);
                let ((), map) = game_core::save::decode(&saved).expect("it loads");
                play.map = map;
                play.map.no_access = no_access;
                play.map.after_load();
            }
            play.step();
            sums.push(play.map.checksum());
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
