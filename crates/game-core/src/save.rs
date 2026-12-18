//! A game saved and loaded whole (docs/specs/savegame.md): the map and its pending commands as a `Snapshot`, wrapped
//! by the client with its own state, then written as `MAGIC`, `SAVE_VERSION` and the postcard encoding. A save from
//! another version is refused, not migrated.

use crate::map::GameMap;
use crate::schedule::Schedule;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

pub const MAGIC: [u8; 4] = *b"OPSV";
/// Bumped by any change to a saved type, here or in the client's save.
pub const SAVE_VERSION: u32 = 21;

/// The simulation's whole state between two ticks.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Snapshot {
    pub map: GameMap,
    pub schedule: Schedule,
}

impl Snapshot {
    /// After decoding: what the save leaves out, rebuilt.
    pub fn loaded(mut self) -> Self {
        self.map.after_load();
        self
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum SaveError {
    NotASave,
    Version { found: u32 },
    Corrupt(String),
}

impl std::fmt::Display for SaveError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SaveError::NotASave => write!(f, "not a saved game"),
            SaveError::Version { found } => write!(
                f,
                "saved by another version (format {found}, this one reads {SAVE_VERSION})"
            ),
            SaveError::Corrupt(why) => write!(f, "damaged save: {why}"),
        }
    }
}

pub fn encode<T: Serialize>(save: &T) -> Vec<u8> {
    let mut out = MAGIC.to_vec();
    out.extend(SAVE_VERSION.to_le_bytes());
    postcard::to_extend(save, out).expect("in-memory encoding cannot fail")
}

pub fn decode<T: DeserializeOwned>(bytes: &[u8]) -> Result<T, SaveError> {
    let (save, rest) = decode_start(bytes)?;
    if !rest.is_empty() {
        return Err(SaveError::Corrupt(format!(
            "{} bytes after the end",
            rest.len()
        )));
    }
    Ok(save)
}

/// The save's first field alone (postcard writes a struct's fields in order, nothing before them): a listing reads
/// each save's header without decoding its map.
pub fn decode_first<T: DeserializeOwned>(bytes: &[u8]) -> Result<T, SaveError> {
    decode_start(bytes).map(|(first, _)| first)
}

fn decode_start<T: DeserializeOwned>(bytes: &[u8]) -> Result<(T, &[u8]), SaveError> {
    let body = bytes.strip_prefix(&MAGIC[..]).ok_or(SaveError::NotASave)?;
    let (version, body) = body.split_first_chunk::<4>().ok_or(SaveError::NotASave)?;
    let found = u32::from_le_bytes(*version);
    if found != SAVE_VERSION {
        return Err(SaveError::Version { found });
    }
    postcard::take_from_bytes(body).map_err(|e| SaveError::Corrupt(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::command::Command;
    use crate::time::Tick;
    use crate::tribes::TribeId;
    use crate::unit::Order;

    fn snapshot(map: &GameMap) -> Snapshot {
        Snapshot {
            map: map.clone(),
            schedule: Schedule::single(TribeId::Blue, map.now),
        }
    }

    fn played(mut map: GameMap, ticks: u32) -> GameMap {
        let brave = map
            .units
            .iter()
            .find(|u| u.owner == TribeId::Blue)
            .map(|u| u.id);
        for t in 0..ticks {
            let orders: Vec<Command> = match (t, brave) {
                (5, Some(unit)) => vec![Command::OrderUnit {
                    player: TribeId::Blue,
                    unit,
                    order: Order::MoveTo {
                        x: 0x4000,
                        z: 0x4000,
                    },
                }],
                _ => Vec::new(),
            };
            map.step(&orders);
        }
        map
    }

    fn continues_the_same(map: GameMap) {
        let before = played(map, 120);
        let restored = decode::<Snapshot>(&encode(&snapshot(&before)))
            .unwrap()
            .loaded();
        assert_eq!(restored.map.now, before.now);
        let (straight, reloaded) = (played(before, 300), played(restored.map, 300));
        assert_eq!(reloaded.checksum(), straight.checksum());
        assert_eq!(
            encode(&snapshot(&reloaded)),
            encode(&snapshot(&straight)),
            "a loaded game plays on exactly as one never saved"
        );
    }

    #[test]
    fn a_generated_game_plays_on_the_same_after_a_load() {
        continues_the_same(GameMap::generate(7).seeded(11));
    }

    #[test]
    fn a_sandbox_game_plays_on_the_same_after_a_load() {
        continues_the_same(GameMap::sandbox_units().seeded(3));
    }

    #[test]
    fn the_shading_left_out_is_rebuilt_as_it_was() {
        let map = played(GameMap::generate(5), 30);
        let restored = decode::<Snapshot>(&encode(&snapshot(&map)))
            .unwrap()
            .loaded();
        assert_eq!(
            format!("{:?}", restored.map.shading),
            format!("{:?}", map.shading)
        );
    }

    #[test]
    fn the_pending_commands_are_kept() {
        let map = GameMap::generate(1);
        let mut save = snapshot(&map);
        let unit = map.units[0].id;
        save.schedule.issue(Command::OrderUnit {
            player: TribeId::Blue,
            unit,
            order: Order::MoveTo { x: 1, z: 2 },
        });
        let back: Snapshot = decode(&encode(&save)).unwrap();
        assert_eq!(
            format!("{:?}", back.schedule),
            format!("{:?}", save.schedule)
        );
        assert_eq!(back.map.now, Tick::ZERO);
    }

    #[test]
    fn the_first_field_reads_alone() {
        #[derive(Serialize, Deserialize, PartialEq, Debug)]
        struct Head(String, u32);
        let bytes = encode(&(Head("level".into(), 7), snapshot(&GameMap::generate(1))));
        assert_eq!(
            decode_first::<Head>(&bytes).unwrap(),
            Head("level".into(), 7)
        );
    }

    #[test]
    fn what_is_not_a_save_is_refused() {
        assert_eq!(
            decode::<Snapshot>(b"hello").unwrap_err(),
            SaveError::NotASave
        );
        assert_eq!(decode::<Snapshot>(b"OPS").unwrap_err(), SaveError::NotASave);
        let mut other = encode(&snapshot(&GameMap::generate(1)));
        other[4..8].copy_from_slice(&(SAVE_VERSION + 1).to_le_bytes());
        assert_eq!(
            decode::<Snapshot>(&other).unwrap_err(),
            SaveError::Version {
                found: SAVE_VERSION + 1
            }
        );
    }

    #[test]
    fn a_cut_save_is_an_error_not_a_panic() {
        let bytes = encode(&snapshot(&GameMap::generate(1)));
        for len in [8, 9, bytes.len() / 2, bytes.len() - 1] {
            assert!(
                matches!(
                    decode::<Snapshot>(&bytes[..len]),
                    Err(SaveError::Corrupt(_))
                ),
                "cut at {len}"
            );
        }
        let mut longer = bytes.clone();
        longer.push(0);
        assert!(matches!(
            decode::<Snapshot>(&longer),
            Err(SaveError::Corrupt(_))
        ));
    }
}
