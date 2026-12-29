//! `cargo run --release -p level-maker --example playtest -- [--idle] [--seeds N] [--minutes N] [--quiet] [level...]`: our
//! levels played through (`level_maker::playtest`), one line every four minutes: each tribe's people, fighters and
//! buildings, the strangers near the player's home, the errands done; then how it ended. All of them without a name.

use game_core::tribes::TribeId;
use level_maker::playtest::{Game, MINUTE};
use std::fmt::Write;

fn main() {
    let (mut idle, mut quiet, mut seeds, mut minutes) = (false, false, 1u32, 45u32);
    let mut names = Vec::new();
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        let mut number = || args.next().and_then(|n| n.parse().ok()).expect("a number");
        match arg.as_str() {
            "--idle" => idle = true,
            "--quiet" => quiet = true,
            "--seeds" => seeds = number(),
            "--minutes" => minutes = number(),
            _ => names.push(arg),
        }
    }
    let games: Vec<(usize, u32)> = level_maker::LEVELS
        .iter()
        .enumerate()
        .filter(|(_, l)| names.is_empty() || names.iter().any(|n| n == l.name))
        .flat_map(|(i, _)| (1..=seeds).map(move |s| (i, s)))
        .collect();
    let next = std::sync::atomic::AtomicUsize::new(0);
    let threads = std::thread::available_parallelism().map_or(2, |n| n.get());
    std::thread::scope(|scope| {
        for _ in 0..threads.min(games.len()) {
            scope.spawn(|| {
                while let Some(&(level, seed)) =
                    games.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed))
                {
                    println!("{}", played(level, seed, minutes, idle, quiet));
                }
            });
        }
    });
}

fn played(level: usize, seed: u32, minutes: u32, idle: bool, quiet: bool) -> String {
    let level = &level_maker::LEVELS[level];
    let made = (level.make)();
    let home = made.header.start_cell();
    let mut game = Game::new(&made, seed, level.player.filter(|_| !idle));
    let tribes: Vec<TribeId> = game.map.tribes.all().collect();
    let mut out = format!("== {} (seed {seed})\n", level.name);
    let mut most = 0;
    let end = loop {
        let end = (0..4).find_map(|_| {
            let end = game.play(MINUTE);
            most = most.max(game.strangers(home, 12));
            end
        });
        if !quiet {
            let _ = write!(out, "{:3}'", game.minutes());
            for &t in &tribes {
                let s = game.tribe(t);
                let _ = write!(
                    out,
                    "  {t}: {:3} ({:2}) {:2}b",
                    s.people, s.fighters, s.buildings
                );
            }
            let _ = writeln!(out, "  near {most:2}  errands {}", game.errands_done());
            most = 0;
        }
        if end.is_some() || game.minutes() >= minutes {
            break end;
        }
    };
    let _ = match end {
        Some(o) => writeln!(
            out,
            "{:3}' {:?} wins ({:?})",
            game.minutes(),
            o.winner,
            o.reason
        ),
        None => writeln!(out, "{:3}' not over", game.minutes()),
    };
    out
}
