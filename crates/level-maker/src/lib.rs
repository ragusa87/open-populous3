//! Our own levels, made from code: one function each, as the sandboxes, but filling the original's level files
//! (docs/specs/level-format.md "Making a level"). `just make-levels` writes them into `assets/levels/<name>/`; the game
//! only ever loads the files, and a test keeps them the same as the code. A level's texts are written by hand
//! beside them.

pub mod checks;
pub mod curve;
pub mod land;
pub mod picture;
mod trees;
mod two_shores;
pub mod wear;

use game_core::building::BuildingKind;
use game_core::landscape::Landscape;
use game_core::plant::PlantKind;
use game_core::spell_book::SpellKind;
use game_core::terrain::Heightmap;
use game_core::tree::cell_at;
use game_core::unit::UnitKind;
use pop3_ai_script::source::compile;
use pop3_ai_script::{ComputerPlayerAttrs, RawScript};
use pop3_format::level::{KIND_BUILDING, KIND_PERSON, KIND_SCENERY, MAP_SIZE};
use pop3_format::write::NEUTRAL;
use pop3_format::{Level, LevelHeader, LevelVersion, Thing};

/// A cell of the map, x then z.
pub type Cell = (u8, u8);

pub const BLUE: u8 = 0;
pub const RED: u8 = 1;

/// A level's files but its texts.
#[derive(Clone, Debug)]
pub struct Made {
    /// `NNNN` in its files' names, from 3000 on: any number does, those of the original's levels only mislead.
    pub number: u16,
    pub level: Level,
    pub header: LevelHeader,
    pub version: LevelVersion,
    /// Its computer tribes' (`Made::script`).
    pub scripts: Vec<Script>,
}

/// A tribe's `cpscrNNN.dat` and `cpatrNNN.dat`.
#[derive(Clone, Debug)]
pub struct Script {
    pub number: u8,
    pub script: RawScript,
    pub attrs: ComputerPlayerAttrs,
}

impl Made {
    /// Its files' names and contents.
    pub fn files(&self) -> Vec<(String, Vec<u8>)> {
        let name = |ext: &str| format!("levl{:04}.{ext}", self.number);
        let mut files = vec![
            (name("dat"), self.level.to_bytes()),
            (name("hdr"), self.header.to_bytes()),
            (name("ver"), self.version.to_bytes()),
        ];
        for s in &self.scripts {
            files.push((format!("cpscr{:03}.dat", s.number), s.script.to_bytes()));
            files.push((format!("cpatr{:03}.dat", s.number), s.attrs.to_bytes()));
        }
        files
    }

    /// `owner` run by the script `source` (docs/specs/ai-scripts.md "Source language"; keep it in a file beside the
    /// level's code, `include_str!`), knowing these spells and buildings from the start. The scripts are numbered from 10
    /// by tribe: 0 is none.
    pub fn script(&mut self, owner: u8, source: &str, known: &[SpellKind], built: &[BuildingKind]) {
        let mask = |models: Vec<u8>| models.iter().fold(0u32, |m, &b| m | 1 << b);
        let number = 10 + owner;
        let script = compile(source).unwrap_or_else(|e| panic!("tribe {owner}'s script: {e}"));
        let name = format!("Script {number:03}");
        let attrs = ComputerPlayerAttrs::named(&name, mask(spells(known)), mask(buildings(built)));
        self.header.ai_scripts[owner as usize] = number;
        self.scripts.push(Script {
            number,
            script,
            attrs,
        });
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

    /// `patches` of plants scattered from `seed` over the land, as on a generated map (docs/specs/trees.md "Plants"),
    /// clear of everything already placed: call it last.
    pub fn plants(&mut self, seed: u32, patches: usize) {
        let terrain = Heightmap::from_heights(MAP_SIZE, self.level.heights.clone());
        let cell = |t: &Thing| cell_at((t.x, t.z));
        let (scenery, others): (Vec<&Thing>, Vec<&Thing>) =
            (self.level.things.iter()).partition(|t| t.kind == KIND_SCENERY);
        let taken: Vec<_> = scenery.into_iter().map(cell).collect();
        let clear: Vec<_> = others.into_iter().map(cell).collect();
        for p in game_core::plant::scatter(&terrain, seed, patches, &clear, &taken) {
            let (x, z) = cell_at((p.x, p.z));
            let plant = Thing::at_cell(
                KIND_SCENERY,
                plant_model(p.kind),
                NEUTRAL,
                (x as u8, z as u8),
            );
            self.level.push(plant);
        }
    }
}

fn plant_model(kind: PlantKind) -> u8 {
    (0..=u8::MAX)
        .find(|&m| PlantKind::from_model(m) == Some(kind))
        .expect("every plant has a model")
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
    fn a_tribe_s_script_runs_in_the_game() {
        let mut made = two_shores::make();
        made.script(
            RED,
            "{ IF (INT_GAME_TURN == 0) { DO STATE_DEFEND ON } ELSE {
                 EVERY 16 { IF ($told == 0) { DO CREATE_MSG_OBJECTIVE 1 SET $told 1 } ENDIF }
               } ENDIF } SCRIPT_END",
            &[SpellKind::Blast],
            &[BuildingKind::Hut { size: 1 }],
        );
        assert_eq!(made.header.ai_scripts, [0, 11, 0, 0]);
        let dir = std::env::temp_dir().join(format!("pop3-script-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let files = made.files();
        assert_eq!(
            (&*files[3].0, &*files[4].0),
            ("cpscr011.dat", "cpatr011.dat")
        );
        for (name, bytes) in &files {
            std::fs::write(dir.join(name), bytes).unwrap();
        }
        let map = GameMap::load_custom(&dir.join(&files[0].0));
        std::fs::remove_dir_all(&dir).unwrap();
        let mut map = map.unwrap().seeded(7);
        for _ in 0..40 {
            map.tick();
        }
        assert_eq!(map.messages.list().len(), 1, "told once");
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
