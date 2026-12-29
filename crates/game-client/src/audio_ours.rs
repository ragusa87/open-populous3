//! Our own sounds (sound.md "Adding a sound"): the files of `assets/sounds/`, found by name from the table of roles
//! next to them. Played when there is no install to read the original's from. A role without a file stays silent.

use crate::audio::{Family, MusicTrack, SoundClip, SoundLibrary};
use crate::audio_ids;
use crate::audio_load::{cue_info, cues};
use bevy::audio::AudioSource;
use bevy::log::{info, warn};
use bevy::prelude::default;
use std::collections::{BTreeMap, HashMap};
use std::path::Path;
use std::sync::Arc;

/// `assets/sounds/roles.tsv`: every sound our code asks for, by our name.
pub const ROLES: &str = include_str!("../../../assets/sounds/roles.tsv");
const MUSIC: [(&str, MusicTrack); 2] = [
    ("music-menu", MusicTrack::Menu),
    ("music-game", MusicTrack::Game),
];
/// Variant `n` of each is a loop of drum bank `n`; a bank has the first two at least.
const DRUMS: [&str; 3] = ["drums-attack", "drums-melee", "drums-melee-extra"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Role<'a> {
    pub name: &'a str,
    /// The sound id; None for the music tracks and the drums.
    pub id: Option<u8>,
    /// Another role whose files serve when it has none of its own.
    pub reuse: Option<&'a str>,
}

/// The table's rows: role, id, what, kind, reuse, needed.
pub fn roles(table: &str) -> Vec<Role<'_>> {
    table
        .lines()
        .skip(1)
        .filter_map(|line| {
            let f: Vec<&str> = line.split('\t').collect();
            Some(Role {
                name: f.first().filter(|n| !n.is_empty())?,
                id: u8::from_str_radix(f.get(1)?.trim_start_matches("0x"), 16).ok(),
                reuse: f.get(4).copied().filter(|r| !r.is_empty()),
            })
        })
        .collect()
}

/// `chop-2.ogg` is variant 2 of `chop`.
pub fn role_file(name: &str) -> Option<(&str, u8)> {
    let (role, n) = name.strip_suffix(".ogg")?.rsplit_once('-')?;
    Some((role, n.parse().ok().filter(|&n| n > 0)?))
}

/// Each role's own files in `dir`, by variant. A folder that cannot be read has none.
fn files(dir: &Path) -> BTreeMap<String, Vec<SoundClip>> {
    let mut found: BTreeMap<String, Vec<SoundClip>> = BTreeMap::new();
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let Some((role, variant)) = role_file(&name) else {
            continue;
        };
        match std::fs::read(entry.path()) {
            Ok(bytes) => found.entry(role.into()).or_default().push(SoundClip {
                variant,
                source: AudioSource {
                    bytes: Arc::from(bytes),
                },
                reference: format!("sounds/{name}"),
            }),
            Err(e) => warn!("sound {name} not loaded: {e}"),
        }
    }
    found
        .values_mut()
        .for_each(|clips| clips.sort_by_key(|c| c.variant));
    found
}

/// The drum banks, by entry as the original's (`SoundLibrary::drums`). No calm loop: calm plays none (ours), the
/// attack's stands in its place.
fn drum_banks(files: &BTreeMap<String, Vec<SoundClip>>) -> Vec<Vec<SoundClip>> {
    let clips = |role: &str| files.get(role).map_or(&[][..], |c| c.as_slice());
    let of_bank = |role, n| clips(role).iter().find(|c| c.variant == n).cloned();
    clips(DRUMS[0])
        .iter()
        .filter_map(|attack| {
            let melee = of_bank(DRUMS[1], attack.variant)?;
            let mut bank = vec![attack.clone(), attack.clone(), melee];
            bank.extend(of_bank(DRUMS[2], attack.variant));
            Some(bank)
        })
        .collect()
}

/// The library of our own sounds in `dir`, each with its id's settings.
pub fn load(dir: &Path, table: &str) -> SoundLibrary {
    let files = files(dir);
    let mut by_id: HashMap<u8, &Vec<SoundClip>> = HashMap::new();
    let mut library = SoundLibrary {
        drums: drum_banks(&files),
        ..default()
    };
    for role in roles(table) {
        let own = files.get(role.name);
        let Some(clips) = own.or_else(|| files.get(role.reuse?)) else {
            continue;
        };
        match role.id {
            Some(id) => {
                by_id.insert(id, clips);
            }
            None => {
                if let Some((_, track)) = MUSIC.iter().find(|m| m.0 == role.name) {
                    library.music.insert(*track, clips.clone());
                }
            }
        }
    }
    for cue in cues() {
        if let Some(record) = audio_ids::record(cue.id())
            && let Some(clips) = by_id.get(&record.id)
        {
            let family = Family {
                info: cue_info(cue, record),
                clips: clips.to_vec(),
            };
            library.sounds.insert(cue, family);
        }
    }
    info!(
        "sound: {} music tracks, {} drum banks, {} of {} cues of our own from {}",
        library.music.values().map(Vec::len).sum::<usize>(),
        library.drums.len(),
        library.sounds.len(),
        cues().len(),
        dir.display()
    );
    library
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::SoundCue;
    use bevy::audio::{Decodable, Source};
    use std::collections::BTreeSet;
    use std::path::PathBuf;

    const TONE: &[u8] = include_bytes!("../testdata/tone.ogg");
    const CREDITS: &str = include_str!("../../../assets/CREDITS.md");

    fn sounds_dir() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/sounds")
    }

    /// Samples decoded; the decoder panics on what it cannot read.
    fn samples(bytes: &[u8]) -> usize {
        let source = AudioSource {
            bytes: Arc::from(bytes),
        };
        source.decoder().count()
    }

    #[test]
    fn an_ogg_file_decodes() {
        let source = AudioSource {
            bytes: Arc::from(TONE),
        };
        assert_eq!(source.decoder().sample_rate().get(), 44_100);
        assert_eq!(source.decoder().channels().get(), 1);
        assert!((4000..5000).contains(&samples(TONE)), "a tenth of a second");
    }

    #[test]
    fn a_file_is_a_variant_of_its_role() {
        assert_eq!(role_file("land-bridge-2-1.ogg"), Some(("land-bridge-2", 1)));
        assert_eq!(role_file("chop-0.ogg"), None);
        assert_eq!(role_file("chop.ogg"), None);
        assert_eq!(role_file("roles.tsv"), None);
    }

    #[test]
    fn roles_play_their_files_or_those_they_reuse_and_are_silent_without() {
        let dir = std::env::temp_dir().join(format!("pop3-our-sounds-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for name in ["chop-2.ogg", "chop-1.ogg", "music-game-1.ogg", "other.txt"] {
            std::fs::write(dir.join(name), TONE).unwrap();
        }
        let library = load(&dir, ROLES);
        std::fs::remove_dir_all(&dir).unwrap();
        let chop = &library.sounds[&SoundCue::Chop];
        let named: Vec<_> = chop
            .clips
            .iter()
            .map(|c| (c.variant, c.reference.as_str()))
            .collect();
        assert_eq!(named, [(1, "sounds/chop-1.ogg"), (2, "sounds/chop-2.ogg")]);
        assert_eq!((chop.info.volume, chop.info.priority), (127, 0x80));
        assert!(library.sounds.contains_key(&SoundCue::ChopPickUp), "reused");
        assert!(!library.sounds.contains_key(&SoundCue::Punch), "no file");
        assert_eq!(library.music[&MusicTrack::Game].len(), 1);
        assert!(!library.music.contains_key(&MusicTrack::Menu));
        assert!(library.drums.is_empty());
    }

    #[test]
    fn a_drum_bank_takes_the_loops_of_its_number() {
        let clip = |role: &str, variant| SoundClip {
            variant,
            source: AudioSource {
                bytes: Arc::from(TONE),
            },
            reference: format!("{role}-{variant}"),
        };
        let files = [
            ("drums-attack", vec![1, 2, 3]),
            ("drums-melee", vec![1, 3]),
            ("drums-melee-extra", vec![3]),
        ]
        .into_iter()
        .map(|(role, n)| (role.to_string(), n.iter().map(|&n| clip(role, n)).collect()))
        .collect();
        let banks: Vec<Vec<String>> = drum_banks(&files)
            .iter()
            .map(|b| b.iter().map(|c| c.reference.clone()).collect())
            .collect();
        assert_eq!(
            banks,
            [
                vec!["drums-attack-1", "drums-attack-1", "drums-melee-1"],
                vec![
                    "drums-attack-3",
                    "drums-attack-3",
                    "drums-melee-3",
                    "drums-melee-extra-3"
                ],
            ],
            "none without its melee loop"
        );
    }

    /// Chained to the sample: a loop decoded a little short or long would limp.
    #[test]
    fn the_loops_of_our_drum_banks_have_one_format_and_whole_beats() {
        let banks = load(&sounds_dir(), ROLES).drums;
        assert!(!banks.is_empty());
        for bank in banks {
            let shape = |c: &SoundClip| {
                let d = crate::audio_source::Exact(c.source.clone()).decoder();
                (d.channels().get(), d.sample_rate().get(), d.count())
            };
            let first = shape(&bank[0]);
            assert_eq!((first.0, first.1), (2, 44_100));
            assert_eq!(first.2 % (2 * 32), 0, "32 sixteenths");
            for clip in &bank {
                assert_eq!(shape(clip), first, "{}", clip.reference);
            }
        }
    }

    #[test]
    fn the_table_has_a_row_for_each_sound_our_code_asks_for_and_no_other() {
        let rows = roles(ROLES);
        let ids: BTreeSet<u8> = rows.iter().filter_map(|r| r.id).collect();
        let asked: BTreeSet<u8> = cues()
            .iter()
            .filter_map(|c| audio_ids::record(c.id()))
            .map(|r| r.id)
            .collect();
        assert_eq!(ids, asked);
        assert_eq!(
            rows.len(),
            ids.len() + MUSIC.len() + DRUMS.len(),
            "one row an id"
        );
        let names: BTreeSet<&str> = rows.iter().map(|r| r.name).collect();
        assert_eq!(names.len(), rows.len(), "names are unique");
        assert!(MUSIC.iter().all(|m| names.contains(m.0)));
        assert!(DRUMS.iter().all(|d| names.contains(d)));
        for line in ROLES.lines().skip(1) {
            let f: Vec<&str> = line.split('\t').collect();
            assert_eq!(f.len(), 6, "{line}");
            assert!(!f[2].is_empty(), "{line}");
            assert!(matches!(f[3], "once" | "loop" | "variety"), "{line}");
            assert!(matches!(f[5], "yes" | "no"), "{line}");
        }
    }

    #[test]
    fn a_reused_role_exists_and_reuses_none_itself() {
        let rows = roles(ROLES);
        for (role, reuse) in rows.iter().filter_map(|r| Some((r.name, r.reuse?))) {
            let other = rows.iter().find(|r| r.name == reuse);
            assert!(other.is_some_and(|o| o.reuse.is_none()), "{role}");
        }
    }

    #[test]
    fn every_file_is_a_variant_of_a_role_decodes_and_is_credited() {
        let names: BTreeSet<&str> = roles(ROLES).iter().map(|r| r.name).collect();
        let mut variants: BTreeMap<String, Vec<u8>> = BTreeMap::new();
        for entry in std::fs::read_dir(sounds_dir()).unwrap().flatten() {
            let name = entry.file_name().into_string().unwrap();
            if name == "roles.tsv" {
                continue;
            }
            let (role, n) = role_file(&name).unwrap_or_else(|| panic!("{name}: not a role's file"));
            assert!(names.contains(role), "{name}: no such role in roles.tsv");
            assert!(
                samples(&std::fs::read(entry.path()).unwrap()) > 0,
                "{name}: empty"
            );
            assert!(
                CREDITS.contains(&format!("sounds/{name}`"))
                    || CREDITS.contains(&format!("sounds/{role}-*`")),
                "{name}: no line in assets/CREDITS.md"
            );
            variants.entry(role.into()).or_default().push(n);
        }
        for (role, mut n) in variants {
            n.sort();
            let numbered: Vec<u8> = (1..=n.len() as u8).collect();
            assert_eq!(n, numbered, "{role}: variants numbered from 1, no gap");
        }
    }
}
