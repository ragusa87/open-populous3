//! A game saved and loaded whole (docs/specs/savegame.md): the map and its pending commands as a `Snapshot`, wrapped
//! by the client with its own state. The file: `MAGIC`, `SAVE_FORMAT`, the `SCHEMA` it was saved at, a header (CBOR),
//! then the body (CBOR, compressed). CBOR keeps every field and variant under its name, so a save outlives most
//! changes to the saved types; `migrate` has the steps for the others.

pub mod migrate;

use crate::map::GameMap;
use crate::schedule::Schedule;
use ciborium::Value;
use migrate::{MIGRATIONS, Part, SCHEMA};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use std::io::Read;

pub const MAGIC: [u8; 4] = *b"OPSV";
/// The file's layout, where the first saves (positional, up to 0.2) had their version, 1 to 23.
pub const SAVE_FORMAT: u32 = 100;
/// The largest body read, uncompressed: far over any game's (a few MB), so that a damaged file cannot fill the memory.
const BODY_MAX: u64 = 256 << 20;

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
    /// Saved before the fields had names (0.2 and earlier).
    TooOld,
    /// Saved by a later version of the game.
    Newer,
    Corrupt(String),
}

impl std::fmt::Display for SaveError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SaveError::NotASave => write!(f, "not a saved game"),
            SaveError::TooOld => write!(f, "saved by a version too old to be read"),
            SaveError::Newer => write!(f, "saved by a newer version of the game"),
            SaveError::Corrupt(why) => write!(f, "damaged save: {why}"),
        }
    }
}

fn corrupt(e: impl std::fmt::Display) -> SaveError {
    SaveError::Corrupt(e.to_string())
}

/// `header` stays apart, uncompressed: a listing reads it alone (`decode_header`).
pub fn encode<H: Serialize, B: Serialize>(header: &H, body: &B) -> Vec<u8> {
    const NO_FAIL: &str = "in-memory encoding cannot fail";
    let mut out = MAGIC.to_vec();
    out.extend(SAVE_FORMAT.to_le_bytes());
    out.extend(SCHEMA.to_le_bytes());
    ciborium::into_writer(header, &mut out).expect(NO_FAIL);
    // Through a buffer: the encoder writes a few bytes at a time.
    let mut plain = Vec::new();
    ciborium::into_writer(body, &mut plain).expect(NO_FAIL);
    let mut packed = flate2::write::ZlibEncoder::new(out, flate2::Compression::fast());
    std::io::Write::write_all(&mut packed, &plain).expect(NO_FAIL);
    packed.finish().expect(NO_FAIL)
}

/// The header alone, without unpacking the body.
pub fn decode_header<H: DeserializeOwned>(bytes: &[u8]) -> Result<H, SaveError> {
    let (schema, mut rest) = start(bytes)?;
    part(&mut rest, Part::Header, schema)
}

pub fn decode<H: DeserializeOwned, B: DeserializeOwned>(bytes: &[u8]) -> Result<(H, B), SaveError> {
    let (schema, mut rest) = start(bytes)?;
    let header = part(&mut rest, Part::Header, schema)?;
    let plain = unpack(rest)?;
    let mut plain = plain.as_slice();
    let body = part(&mut plain, Part::Body, schema)?;
    match plain.len() {
        0 => Ok((header, body)),
        n => Err(corrupt(format!("{n} bytes after the end"))),
    }
}

/// The schema a save was written at, and what follows it.
fn start(bytes: &[u8]) -> Result<(u32, &[u8]), SaveError> {
    let number = |b: &'_ [u8]| -> Option<u32> { Some(u32::from_le_bytes(*b.first_chunk::<4>()?)) };
    let rest = bytes.strip_prefix(&MAGIC[..]).ok_or(SaveError::NotASave)?;
    match number(rest).ok_or(SaveError::NotASave)? {
        SAVE_FORMAT => {}
        format if format < SAVE_FORMAT => return Err(SaveError::TooOld),
        _ => return Err(SaveError::Newer),
    }
    let schema = number(&rest[4..]).ok_or_else(|| corrupt("cut short"))?;
    match schema {
        0 => Err(corrupt("no schema")),
        s if s > SCHEMA => Err(SaveError::Newer),
        s => Ok((s, &rest[8..])),
    }
}

/// The next CBOR item, brought to today's schema when older. `bytes` is left after it.
fn part<T: DeserializeOwned>(bytes: &mut &[u8], which: Part, schema: u32) -> Result<T, SaveError> {
    if schema == SCHEMA {
        return ciborium::from_reader(bytes).map_err(corrupt);
    }
    let mut tree: Value = ciborium::from_reader(bytes).map_err(corrupt)?;
    migrate::migrate(&mut tree, which, schema, MIGRATIONS);
    tree.deserialized().map_err(corrupt)
}

fn unpack(packed: &[u8]) -> Result<Vec<u8>, SaveError> {
    let mut reader = flate2::bufread::ZlibDecoder::new(packed).take(BODY_MAX);
    let mut plain = Vec::new();
    reader.read_to_end(&mut plain).map_err(corrupt)?;
    if plain.len() as u64 == BODY_MAX {
        return Err(corrupt("too large"));
    }
    match reader.into_inner().into_inner().len() {
        0 => Ok(plain),
        n => Err(corrupt(format!("{n} bytes after the end"))),
    }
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

    fn reload(save: &Snapshot) -> Snapshot {
        decode::<(), Snapshot>(&encode(&(), save))
            .unwrap()
            .1
            .loaded()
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
        let restored = reload(&snapshot(&before));
        assert_eq!(restored.map.now, before.now);
        let (straight, reloaded) = (played(before, 300), played(restored.map, 300));
        assert_eq!(reloaded.checksum(), straight.checksum());
        assert_eq!(
            encode(&(), &snapshot(&reloaded)),
            encode(&(), &snapshot(&straight)),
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
        let restored = reload(&snapshot(&map));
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
        let ((), back): ((), Snapshot) = decode(&encode(&(), &save)).unwrap();
        assert_eq!(
            format!("{:?}", back.schedule),
            format!("{:?}", save.schedule)
        );
        assert_eq!(back.map.now, Tick::ZERO);
    }

    #[test]
    fn a_save_reads_the_same_through_the_tree_the_migrations_edit() {
        for map in [GameMap::generate(7), GameMap::sandbox_units()] {
            let save = snapshot(&played(map, 60));
            let back: Snapshot = Value::serialized(&save).unwrap().deserialized().unwrap();
            assert_eq!(encode(&(), &back), encode(&(), &save));
        }
    }

    #[test]
    fn the_header_reads_alone() {
        #[derive(Serialize, Deserialize, PartialEq, Debug)]
        struct Head(String, u32);
        let head = Head("level".into(), 7);
        let bytes = encode(&head, &snapshot(&GameMap::generate(1)));
        assert_eq!(decode_header::<Head>(&bytes).unwrap(), head);
        assert_eq!(decode::<Head, Snapshot>(&bytes).unwrap().0, head);
    }

    #[test]
    fn fields_added_moved_or_removed_need_no_migration() {
        #[derive(Serialize)]
        enum OldKind {
            Brave,
            Spy { seen: bool },
        }
        #[derive(Serialize)]
        struct Old {
            a: u8,
            gone: Vec<u8>,
            kinds: Vec<OldKind>,
        }
        #[derive(Deserialize, PartialEq, Debug)]
        enum NewKind {
            Added,
            Spy {
                #[serde(default)]
                since: u32,
                seen: bool,
            },
            Brave,
        }
        #[derive(Deserialize, PartialEq, Debug)]
        struct New {
            #[serde(default)]
            added: Option<String>,
            kinds: Vec<NewKind>,
            a: u32,
        }
        let old = Old {
            a: 9,
            gone: vec![1, 2],
            kinds: vec![OldKind::Brave, OldKind::Spy { seen: true }],
        };
        let new = decode::<(), New>(&encode(&(), &old)).unwrap().1;
        let spy = NewKind::Spy {
            since: 0,
            seen: true,
        };
        assert_eq!(
            new,
            New {
                added: None,
                kinds: vec![NewKind::Brave, spy],
                a: 9
            }
        );
    }

    fn error(bytes: &[u8]) -> SaveError {
        decode::<(), Snapshot>(bytes).unwrap_err()
    }

    #[test]
    fn what_is_not_a_save_is_refused() {
        assert_eq!(error(b"hello"), SaveError::NotASave);
        assert_eq!(error(b"OPS"), SaveError::NotASave);
        assert_eq!(error(b"OPSV"), SaveError::NotASave);
    }

    #[test]
    fn a_save_from_another_time_says_which() {
        let bytes = encode(&(), &snapshot(&GameMap::generate(1)));
        let with = |at: usize, n: u32| {
            let mut b = bytes.clone();
            b[at..at + 4].copy_from_slice(&n.to_le_bytes());
            error(&b)
        };
        assert_eq!(with(4, 23), SaveError::TooOld, "the last positional one");
        assert_eq!(with(4, SAVE_FORMAT + 1), SaveError::Newer);
        assert_eq!(with(8, SCHEMA + 1), SaveError::Newer);
        assert!(matches!(with(8, 0), SaveError::Corrupt(_)));
    }

    #[test]
    fn a_damaged_save_is_an_error_not_a_panic() {
        let bytes = encode(&(), &snapshot(&GameMap::generate(1)));
        for len in [8, 12, 13, bytes.len() / 2, bytes.len() - 1] {
            assert!(
                matches!(error(&bytes[..len]), SaveError::Corrupt(_)),
                "cut at {len}"
            );
        }
        let mut longer = bytes.clone();
        longer.push(0);
        assert!(matches!(error(&longer), SaveError::Corrupt(_)));
        let mut flipped = bytes.clone();
        flipped[bytes.len() / 2] ^= 0x10;
        assert!(matches!(error(&flipped), SaveError::Corrupt(_)));
    }
}
