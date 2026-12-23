//! Cast-range measurement on the tutorial's Blast lesson (docs/todo/tooling.md), to diff against the original's
//! run (rev/spells.md "Range"): `cargo run -p game-core --example cast_log -- <levl2079.dat> [out.log]`.
//! The marker-10 and marker-11 braves are killed so the script brings the shaman to marker 123, then the
//! marker-12 brave is clicked with Blast; one line per tick in which anything changed, until that brave is dead.

use game_core::effect::DamageKind;
use game_core::map::GameMap;
use game_core::spell::Spell;
use game_core::spell_book::SpellKind;
use game_core::tribes::{Owner, TribeId};
use game_core::unit::{Action, Unit, UnitId};
use std::fmt::Write as _;

const CELL: f64 = 512.0;
const TICKS_PER_SECOND: f64 = game_core::time::TICKS_PER_SECOND as f64;
const KILLED_MARKERS: [usize; 2] = [10, 11];
const TARGET_MARKER: usize = 12;
const STAND_MARKER: usize = 123;
const MAX_WAIT: u32 = 6000;
const MAX_AFTER_CLICK: u32 = 2000;
const SURVIVED_AFTER: u32 = 48;

fn cells(v: u16) -> String {
    format!("{:.2}", v as f64 / CELL)
}

fn dist(a: (u16, u16), b: (u16, u16)) -> u32 {
    (game_core::map::torus_dist2(a, b) as f64).sqrt() as u32
}

/// The brave's part of a line: `| #id st state life n (x,z) h n d n = cells c IN|OUT margin`.
fn brave_part(
    id: u32,
    state: &str,
    life: u16,
    at: (u16, u16),
    height: i32,
    d: u32,
    range: Option<u32>,
) -> String {
    let mut s = format!(
        "| #{id} st {state} life {life} ({},{}) h {height} d {d} = {:.2}c",
        cells(at.0),
        cells(at.1),
        d as f64 / CELL
    );
    if let Some(r) = range {
        let margin = (r as f64 - d as f64) / CELL;
        let _ = write!(s, " {} {margin:+.2}", if d <= r { "IN" } else { "OUT" });
    }
    s
}

/// The shaman's part of a line: `t<tick> (<s>) shaman st state/sub (x,z) cell (cx,cz) h n range n`.
fn shaman_part(
    tick: u32,
    state: &str,
    sub: &str,
    at: (u16, u16),
    height: u16,
    range: Option<u32>,
) -> String {
    let range = range.map_or("-".to_string(), |r| {
        format!("{r} ({:.2}c)", r as f64 / CELL)
    });
    format!(
        "t{tick} ({:.2}s) shaman st {state}/{sub} ({},{}) cell ({},{}) h {height} range {range}",
        tick as f64 / TICKS_PER_SECOND,
        at.0,
        at.1,
        cells(at.0),
        cells(at.1)
    )
}

fn sub_state(u: &Unit) -> &'static str {
    match (u.walking_to_cast(), &u.action) {
        (Some(_), _) => "to-cast",
        (None, Action::Casting { .. }) => "jump",
        _ => "-",
    }
}

fn height_of(map: &GameMap, u: &Unit) -> i32 {
    u.motion.height.unwrap_or_else(|| map.altitude(u) as i32)
}

fn marker_pos(map: &GameMap, i: usize) -> (u16, u16) {
    let (x, z) = map.markers.expect("a level with markers")[i];
    (x as u16 * 512, z as u16 * 512)
}

fn red_brave_at(map: &GameMap, cell: (u16, u16)) -> UnitId {
    let c = |v: u16| v / 512;
    map.units
        .iter()
        .find(|u| u.owner == TribeId::Red && (c(u.x), c(u.z)) == (c(cell.0), c(cell.1)))
        .map(|u| u.id)
        .expect("a red brave on the marker")
}

/// The line for this tick, without the tick's own events: same text as the last tick means nothing changed.
fn state_line(map: &GameMap, braves: &[UnitId], aim: Option<(u16, u16)>) -> String {
    let s = map.shaman_of(TribeId::Blue).expect("the shaman");
    let range = map.cast_range(TribeId::Blue, SpellKind::Blast);
    let mut line = shaman_part(
        map.now.to_wire(),
        s.action.name(),
        sub_state(s),
        (s.x, s.z),
        map.altitude(s),
        range,
    );
    for &id in braves {
        let Some(b) = map.unit(id) else {
            let _ = write!(line, " | #{} gone", id.raw());
            continue;
        };
        let to = aim
            .filter(|_| id == braves[braves.len() - 1])
            .unwrap_or((b.x, b.z));
        line.push(' ');
        line.push_str(&brave_part(
            id.raw(),
            b.action.name(),
            b.health.current(),
            (b.x, b.z),
            height_of(map, b),
            dist((s.x, s.z), to),
            range,
        ));
    }
    let _ = write!(line, " | shots {}", map.spell_shots.len());
    line
}

/// The line without its tick and lives, to tell whether anything changed (a life healing back is not a change).
fn change_key(line: &str) -> String {
    let rest = line.split_once(" shaman ").map_or(line, |(_, rest)| rest);
    let mut words = rest.split(' ');
    let mut key = Vec::new();
    while let Some(w) = words.next() {
        if w == "life" {
            words.next();
        } else {
            key.push(w);
        }
    }
    key.join(" ")
}

fn main() {
    let mut args = std::env::args().skip(1);
    let level = args
        .next()
        .expect("usage: cast_log <levl2079.dat> [out.log]");
    let out = args.next();
    let mut map = GameMap::load_original(std::path::Path::new(&level)).expect("the level");
    map.skip_tutorial_to_blast()
        .expect("the tutorial's Blast lesson");
    let mut log = String::new();
    let note = |log: &mut String, s: String| {
        println!("{s}");
        log.push_str(&s);
        log.push('\n');
    };
    let target = red_brave_at(&map, marker_pos(&map, TARGET_MARKER));
    for m in KILLED_MARKERS {
        let id = red_brave_at(&map, marker_pos(&map, m));
        map.damage(
            id,
            u16::MAX,
            DamageKind::Lightning,
            Some(Owner::Tribe(TribeId::Blue)),
        );
        note(
            &mut log,
            format!("t{} killed #{} (marker {m})", map.now.to_wire(), id.raw()),
        );
    }
    let stand = marker_pos(&map, STAND_MARKER);
    let mut arrived = None;
    for _ in 0..MAX_WAIT {
        map.tick();
        let s = map.shaman_of(TribeId::Blue).unwrap();
        let near = (s.x / 512, s.z / 512) == (stand.0 / 512, stand.1 / 512);
        if near && s.action == Action::Idle {
            arrived.get_or_insert(map.now.to_wire());
            if map.now.to_wire() >= arrived.unwrap() + 24 {
                break;
            }
        } else {
            arrived = None;
        }
    }
    let Some(arrived) = arrived else {
        let s = map.shaman_of(TribeId::Blue).unwrap();
        note(
            &mut log,
            format!(
                "the shaman never stood at marker {STAND_MARKER}: she is at ({},{}) {}",
                cells(s.x),
                cells(s.z),
                s.action.name()
            ),
        );
        finish(out, &log);
        return;
    };
    note(
        &mut log,
        format!("t{arrived} shaman idle at marker {STAND_MARKER} {stand:?}"),
    );
    let b = map.unit(target).unwrap();
    let aim = (b.x, b.z);
    note(
        &mut log,
        format!(
            "t{} click: Blast on #{} at ({},{}) = {aim:?}",
            map.now.to_wire() + 1,
            target.raw(),
            cells(aim.0),
            cells(aim.1)
        ),
    );
    let braves = vec![target];
    note(&mut log, state_line(&map, &braves, Some(aim)));
    map.apply(&game_core::command::Command::Cast {
        player: TribeId::Blue,
        spell: Spell::Blast { at: aim },
        on: None,
    });
    let mut last = state_line(&map, &braves, Some(aim));
    let (mut casting, mut shots, mut hit) = (false, 0, false);
    let brave = |map: &GameMap| {
        map.unit(target)
            .map(|u| (u.action.name(), u.health.current()))
    };
    let (mut state, mut life) = brave(&map).unwrap();
    let mut idle_after_hit = 0;
    for _ in 0..MAX_AFTER_CLICK {
        map.tick();
        let line = state_line(&map, &braves, Some(aim));
        let s = map.shaman_of(TribeId::Blue).unwrap();
        let now_casting = matches!(s.action, Action::Casting { .. });
        if now_casting && !casting {
            note(&mut log, format!("t{} cast", map.now.to_wire()));
        }
        casting = now_casting;
        if map.spell_shots.len() < shots {
            hit = true;
            note(&mut log, format!("t{} shot hit", map.now.to_wire()));
        }
        shots = map.spell_shots.len();
        let Some((now_state, now_life)) = brave(&map) else {
            note(
                &mut log,
                format!("t{} #{} gone", map.now.to_wire(), target.raw()),
            );
            break;
        };
        if now_state != state {
            note(
                &mut log,
                format!(
                    "t{} #{} {state} -> {now_state}",
                    map.now.to_wire(),
                    target.raw()
                ),
            );
        }
        if change_key(&line) != change_key(&last) || now_life < life {
            note(&mut log, line.clone());
        }
        (state, life, last) = (now_state, now_life, line);
        if map.unit(target).is_some_and(|u| !u.is_alive()) {
            note(
                &mut log,
                format!("t{} #{} dead", map.now.to_wire(), target.raw()),
            );
            break;
        }
        idle_after_hit = if hit && state == "Idle" {
            idle_after_hit + 1
        } else {
            0
        };
        if idle_after_hit == SURVIVED_AFTER {
            note(
                &mut log,
                format!(
                    "t{} #{} survived: idle {SURVIVED_AFTER} ticks after the hit, life {life}",
                    map.now.to_wire(),
                    target.raw()
                ),
            );
            break;
        }
    }
    finish(out, &log);
}

fn finish(out: Option<String>, log: &str) {
    if let Some(path) = out {
        std::fs::write(&path, log).expect("writing the log");
        eprintln!("written to {path}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_brave_out_of_range_has_a_negative_margin() {
        let s = brave_part(34, "Idle", 100, (11520, 7936), 10, 4012, Some(3804));
        assert_eq!(
            s,
            "| #34 st Idle life 100 (22.50,15.50) h 10 d 4012 = 7.84c OUT -0.41"
        );
    }

    #[test]
    fn the_shaman_line_gives_seconds_and_cells() {
        let s = shaman_part(24, "Walking", "to-cast", (14013, 4792), 566, Some(3804));
        assert_eq!(
            s,
            "t24 (2.00s) shaman st Walking/to-cast (14013,4792) cell (27.37,9.36) h 566 range 3804 (7.43c)"
        );
    }

    #[test]
    fn lines_differing_only_by_tick_or_life_are_unchanged() {
        assert_eq!(
            change_key("t1 (0.08s) shaman st Idle | #3 life 10 h 2"),
            change_key("t2 (0.17s) shaman st Idle | #3 life 14 h 2")
        );
        assert_ne!(
            change_key("t1 (0.08s) shaman st Idle | #3 h 2"),
            change_key("t2 (0.17s) shaman st Idle | #3 h 3")
        );
    }
}
