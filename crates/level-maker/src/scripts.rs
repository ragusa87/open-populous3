//! What a level's script may say besides the game's own language (docs/specs/ai-scripts.md "Source language"): the
//! names of the level's places, and the parts every script shares.
//!
//! - `@NAME` is the marker of the place `NAME` (`Made::place`), `@NAME.xz` its point, as the commands taking `x z` want it.
//! - A line `#part BLUE 3` is the file `scripts/part.txt`, `%1` and `%2` in it standing for the words given.

use crate::Cell;

const PARTS: [(&str, &str); 15] = [
    ("village", include_str!("scripts/village.txt")),
    ("attack", include_str!("scripts/attack.txt")),
    ("rhythm", include_str!("scripts/rhythm.txt")),
    ("patient", include_str!("scripts/patient.txt")),
    ("launch", include_str!("scripts/launch.txt")),
    ("rivals", include_str!("scripts/rivals.txt")),
    ("fly", include_str!("scripts/fly.txt")),
    ("found", include_str!("scripts/found.txt")),
    ("spell", include_str!("scripts/spell.txt")),
    ("pit", include_str!("scripts/pit.txt")),
    ("filled", include_str!("scripts/filled.txt")),
    ("quake", include_str!("scripts/quake.txt")),
    ("player", include_str!("scripts/player.txt")),
    ("message", include_str!("scripts/message.txt")),
    ("note", include_str!("scripts/note.txt")),
];

/// `source` in the game's language. Panics on a place or a part that is not there.
pub(crate) fn written_out(source: &str, places: &[(String, Cell)]) -> String {
    named(&with_parts(source), places)
}

/// A part may have parts of its own.
fn with_parts(source: &str) -> String {
    let mut out = String::new();
    for line in source.lines() {
        match line.trim().strip_prefix('#') {
            Some(part) => out.push_str(&with_parts(&shared(part))),
            None => out.push_str(line),
        }
        out.push('\n');
    }
    out
}

fn shared(line: &str) -> String {
    let mut words = line.split_whitespace();
    let name = words.next().unwrap_or_default();
    let (_, text) = PARTS
        .iter()
        .find(|p| p.0 == name)
        .unwrap_or_else(|| panic!("no part `{name}`"));
    words.enumerate().fold(text.to_string(), |text, (i, word)| {
        text.replace(&format!("%{}", i + 1), word)
    })
}

fn named(source: &str, places: &[(String, Cell)]) -> String {
    let mut pieces = source.split('@');
    let mut out = pieces.next().unwrap_or_default().to_string();
    for piece in pieces {
        let end = piece
            .find(|c: char| !(c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_'))
            .unwrap_or(piece.len());
        let (name, rest) = piece.split_at(end);
        let marker = places
            .iter()
            .position(|p| p.0 == name)
            .unwrap_or_else(|| panic!("no place `{name}`"));
        match rest.strip_prefix(".xz") {
            Some(rest) => {
                let (x, z) = places[marker].1;
                out.push_str(&format!("{} {}{rest}", x as u16 * 2 + 1, z as u16 * 2 + 1));
            }
            None => out.push_str(&format!("{marker}{rest}")),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn places_and_shared_parts_are_written_out() {
        let places = [("HOME".to_string(), (10, 20)), ("PASS_2".into(), (3, 4))];
        let out = written_out(
            "DO TRIGGER_THING @PASS_2\nDO SET_DRUM_TOWER_POS @HOME.xz\n #note 7",
            &places,
        );
        assert!(out.starts_with("DO TRIGGER_THING 1\nDO SET_DRUM_TOWER_POS 21 41\n"));
        assert!(out.contains("DO CREATE_MSG_INFORMATION 7\n"), "{out}");
    }

    #[test]
    #[should_panic(expected = "no place `AWAY`")]
    fn a_place_that_is_not_there_is_refused() {
        written_out("DO TRIGGER_THING @AWAY", &[]);
    }

    #[test]
    fn the_shared_parts_compile() {
        let source = "{ IF ( INT_GAME_TURN == 0 ) {\n#village\n} ELSE {\n#attack BLUE\n#rivals RED GREEN\n#message 1\n} ENDIF } SCRIPT_END";
        pop3_ai_script::source::compile(&written_out(source, &[])).unwrap();
    }
}
