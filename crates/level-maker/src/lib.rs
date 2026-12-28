//! Our own levels, made from code: one function each, as the sandboxes, but filling the original's level files
//! (docs/specs/level-format.md "Making a level"). `just make-levels` writes them into `assets/levels/<name>/`; the game
//! only ever loads the files, and a test keeps them the same as the code. A level's texts are written by hand
//! beside them.

pub mod land;
mod two_shores;

use game_core::building::BuildingKind;
use game_core::landscape::Landscape;
use game_core::spell_book::SpellKind;
use game_core::unit::UnitKind;
use pop3_format::level::{KIND_BUILDING, KIND_PERSON, KIND_SCENERY};
use pop3_format::write::NEUTRAL;
use pop3_format::{Level, LevelHeader, LevelVersion, Thing};

/// A cell of the map, x then z.
pub type Cell = (u8, u8);

pub const BLUE: u8 = 0;
pub const RED: u8 = 1;

/// A level's files but its texts and scripts.
#[derive(Clone, Debug)]
pub struct Made {
    /// `NNNN` in its files' names, from 3000 on: any number does, those of the original's levels only mislead.
    pub number: u16,
    pub level: Level,
    pub header: LevelHeader,
    pub version: LevelVersion,
}

impl Made {
    /// Its files' names and contents.
    pub fn files(&self) -> [(String, Vec<u8>); 3] {
        let name = |ext: &str| format!("levl{:04}.{ext}", self.number);
        [
            (name("dat"), self.level.to_bytes()),
            (name("hdr"), self.header.to_bytes()),
            (name("ver"), self.version.to_bytes()),
        ]
    }

    pub fn person(&mut self, owner: u8, kind: UnitKind, cell: Cell) {
        let person = Thing::at_cell(KIND_PERSON, person_model(kind), owner, cell);
        self.level.push(person);
    }

    /// A finished building whose door is on the -z, -x, +z, +x side for `facing` 0 to 3.
    pub fn building(&mut self, owner: u8, kind: BuildingKind, cell: Cell, facing: u16) {
        let building = Thing::at_cell(KIND_BUILDING, kind.model(), owner, cell);
        self.level.push(building.turned(facing * 512));
    }

    /// Trees of the models 1 to 6 on `cells`, each model and angle following from its cell.
    pub fn grove(&mut self, cells: &[Cell]) {
        for &(x, z) in cells {
            let pick = x as u16 * 7 + z as u16 * 13;
            let tree = Thing::at_cell(KIND_SCENERY, 1 + (pick % 6) as u8, NEUTRAL, (x, z));
            self.level.push(tree.turned(pick % 4 * 512));
        }
    }
}

fn person_model(kind: UnitKind) -> u8 {
    match kind {
        UnitKind::Shaman => pop3_format::level::PERSON_SHAMAN,
        _ => (1..=8)
            .find(|&m| UnitKind::from_person_model(m) == Some(kind))
            .expect("every kind has a model"),
    }
}

fn spells(kinds: &[SpellKind]) -> Vec<u8> {
    kinds.iter().map(|k| k.model()).collect()
}

fn buildings(kinds: &[BuildingKind]) -> Vec<u8> {
    kinds.iter().map(|k| k.model()).collect()
}

/// A theme number drawn as `landscape` with our art; the install's own theme of that number with the original's.
fn theme(landscape: Landscape) -> u8 {
    let level_1_style = 12;
    (level_1_style..36)
        .chain(0..level_1_style)
        .find(|&t| Landscape::of_theme(t) == landscape)
        .expect("every landscape has a theme")
}

/// A level by the name of its folder.
pub type Maker = fn() -> Made;

pub const LEVELS: [(&str, Maker); 1] = [("two-shores", two_shores::make)];

#[cfg(test)]
mod tests {
    use super::*;
    use game_core::map::GameMap;
    use game_core::tribes::TribeId;
    use std::path::{Path, PathBuf};

    fn folder(name: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/levels")
            .join(name)
    }

    #[test]
    fn the_committed_files_are_what_the_code_makes() {
        for (name, make) in LEVELS {
            for (file, bytes) in make().files() {
                let committed = std::fs::read(folder(name).join(&file)).unwrap_or_default();
                assert!(committed == bytes, "{name}/{file}: run `just make-levels`");
            }
        }
    }

    #[test]
    fn everything_stands_on_land_and_buildings_on_flat_ground() {
        for (name, make) in LEVELS {
            let level = make().level;
            for t in &level.things {
                let (x, z) = (t.x as usize / 512, t.z as usize / 512);
                let height = level.height(x, z);
                assert!(height > 0, "{name}: {t:?} in the sea");
                if t.kind == KIND_BUILDING {
                    let around = (0..9).map(|k| level.height(x + k % 3 + 127, z + k / 3 + 127));
                    let (low, high) = around.fold((u16::MAX, 0), |(l, h), v| (l.min(v), h.max(v)));
                    assert!(
                        low > 0 && high - low <= 40,
                        "{name}: {low}..{high} under {t:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn each_level_loads_and_plays_with_every_tribe_and_no_early_end() {
        for (name, make) in LEVELS {
            let made = make();
            let file = folder(name).join(&made.files()[0].0);
            let mut map = GameMap::load_custom(&file).unwrap().seeded(7);
            for tribe in 0..made.header.tribes {
                let tribe = TribeId::from_u8(tribe).unwrap();
                assert!(map.shaman_of(tribe).is_some(), "{name}: {tribe}'s shaman");
            }
            let people = map.units.len();
            for _ in 0..1500 {
                map.tick();
            }
            assert!(map.outcome.is_none(), "{name}: over by itself");
            assert!(map.units.len() >= people * 3 / 4, "{name}: people lost");
        }
    }

    #[test]
    fn a_landscape_s_theme_is_drawn_as_it() {
        for l in Landscape::ALL {
            assert_eq!(Landscape::of_theme(theme(l)), l);
        }
        assert_eq!(theme(Landscape::Meadow), 12);
    }

    #[test]
    fn people_have_their_models() {
        assert_eq!(person_model(UnitKind::Wildman), 1);
        assert_eq!(person_model(UnitKind::Shaman), 7);
    }
}
