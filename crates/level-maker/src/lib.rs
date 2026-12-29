//! Our own levels, made from code: one function each, as the sandboxes, but filling the original's level files
//! (docs/specs/level-format.md "Making a level"). `just make-levels` writes them into `assets/levels/<name>/`; the game
//! only ever loads the files, and a test keeps them the same as the code. A level's texts are written by hand
//! beside them.

pub mod campaign;
pub mod checks;
pub mod curve;
pub mod land;
pub mod picture;
pub mod playtest;
mod scripts;
pub mod things;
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
use pop3_ai_script::source::{SourceError, compile};
use pop3_ai_script::{ComputerPlayerAttrs, RawScript};
use pop3_format::level::{KIND_BUILDING, KIND_PERSON, KIND_SCENERY, MAP_SIZE};
use pop3_format::write::NEUTRAL;
use pop3_format::{Level, LevelHeader, LevelVersion, Thing};

/// A cell of the map, x then z.
pub type Cell = (u8, u8);

pub const BLUE: u8 = 0;
pub const RED: u8 = 1;
pub const YELLOW: u8 = 2;
pub const GREEN: u8 = 3;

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
    /// Its named places, in their markers' order (`Made::place`).
    pub places: Vec<(String, Cell)>,
}

/// A tribe's `cpscrNNN.dat` and `cpatrNNN.dat`.
#[derive(Clone, Debug)]
pub struct Script {
    pub number: u8,
    pub script: RawScript,
    pub attrs: ComputerPlayerAttrs,
}

/// What a level starts from.
pub struct Start<'a> {
    pub number: u16,
    pub name: &'a str,
    /// The tribes up to the last one there: a tribe before it without a shaman is not in the game.
    pub tribes: u8,
    pub landscape: Landscape,
    /// The camera's place.
    pub home: Cell,
    /// What the player knows from the start.
    pub spells: &'a [SpellKind],
    pub buildings: &'a [BuildingKind],
}

impl Made {
    pub fn new(start: Start, land: land::Land) -> Self {
        let mut header = LevelHeader::starting_with(
            start.name,
            start.tribes,
            &spells(start.spells),
            &buildings(start.buildings),
            &vehicles(start.buildings),
        );
        header.theme = theme(start.landscape);
        header.start = pop3_format::write::pack_cell(start.home);
        Made {
            number: start.number,
            level: land.into_level(),
            header,
            version: LevelVersion::by("Open Populous", "Dec 29 2026"),
            scripts: Vec::new(),
            places: Vec::new(),
        }
    }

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
        let script = self
            .compiled(source)
            .unwrap_or_else(|e| panic!("tribe {owner}'s script: {e}"));
        let name = format!("Script {number:03}");
        let mut attrs =
            ComputerPlayerAttrs::named(&name, mask(spells(known)), mask(buildings(built)));
        attrs.vehicles = mask(vehicles(built)) as u16;
        self.header.ai_scripts[owner as usize] = number;
        self.scripts.push(Script {
            number,
            script,
            attrs,
        });
    }

    /// `source` compiled, its places and shared parts written out (`scripts`).
    pub fn compiled(&self, source: &str) -> Result<RawScript, SourceError> {
        compile(&scripts::written_out(source, &self.places))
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

/// The vehicle models that come with these buildings.
fn vehicles(built: &[BuildingKind]) -> Vec<u8> {
    built
        .iter()
        .filter_map(|k| match k {
            BuildingKind::BoatHut => Some(1),
            BuildingKind::AirshipHut => Some(3),
            _ => None,
        })
        .collect()
}

/// A theme number drawn as `landscape` with our art; the install's own theme of that number with the original's.
fn theme(landscape: Landscape) -> u8 {
    let level_1_style = 12;
    (level_1_style..36)
        .chain(0..level_1_style)
        .find(|&t| Landscape::of_theme(t) == landscape)
        .expect("every landscape has a theme")
}

/// A level: its folder's name, its maker and how it is played through (`playtest`).
#[derive(Clone, Copy)]
pub struct Entry {
    pub name: &'static str,
    pub make: fn() -> Made,
    pub player: Option<playtest::Player>,
}

const fn entry(name: &'static str, make: fn() -> Made, player: Option<playtest::Player>) -> Entry {
    Entry { name, make, player }
}

pub const LEVELS: [Entry; 13] = [
    entry("two-shores", two_shores::make, None),
    entry(
        "first-fires",
        campaign::first_fires::make,
        Some(campaign::first_fires::PLAYER),
    ),
    entry(
        "the-shelf",
        campaign::the_shelf::make,
        Some(campaign::the_shelf::PLAYER),
    ),
    entry(
        "four-shores",
        campaign::four_shores::make,
        Some(campaign::four_shores::PLAYER),
    ),
    entry(
        "the-listeners",
        campaign::the_listeners::make,
        Some(campaign::the_listeners::PLAYER),
    ),
    entry(
        "burning-ground",
        campaign::burning_ground::make,
        Some(campaign::burning_ground::PLAYER),
    ),
    entry(
        "borrowed-faces",
        campaign::borrowed_faces::make,
        Some(campaign::borrowed_faces::PLAYER),
    ),
    entry(
        "the-pass-and-the-sea",
        campaign::the_pass_and_the_sea::make,
        Some(campaign::the_pass_and_the_sea::PLAYER),
    ),
    entry(
        "high-islands",
        campaign::high_islands::make,
        Some(campaign::high_islands::PLAYER),
    ),
    entry(
        "three-paths",
        campaign::three_paths::make,
        Some(campaign::three_paths::PLAYER),
    ),
    entry(
        "between-two-fires",
        campaign::between_two_fires::make,
        Some(campaign::between_two_fires::PLAYER),
    ),
    entry(
        "empty-hands",
        campaign::empty_hands::make,
        Some(campaign::empty_hands::PLAYER),
    ),
    entry(
        "the-middle-of-the-world",
        campaign::the_middle_of_the_world::make,
        Some(campaign::the_middle_of_the_world::PLAYER),
    ),
];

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
        for Entry { name, make, .. } in LEVELS {
            for (file, bytes) in make().files() {
                let committed = std::fs::read(folder(name).join(&file)).unwrap_or_default();
                assert!(committed == bytes, "{name}/{file}: run `just make-levels`");
            }
        }
    }

    /// What people see and touch; a trigger's effect may well be at sea.
    #[test]
    fn everything_stands_on_land_and_buildings_on_flat_ground() {
        for Entry { name, make, .. } in LEVELS {
            let level = make().level;
            let solid = [KIND_PERSON, KIND_BUILDING, KIND_SCENERY];
            for t in level.things.iter().filter(|t| solid.contains(&t.kind)) {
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
        for Entry { name, make, .. } in LEVELS {
            let made = make();
            let file = folder(name).join(&made.files()[0].0);
            let mut map = GameMap::load_custom(&file).unwrap().seeded(7);
            // A tribe with nobody on the map is not in the game, though its script may tell the story.
            let there = |tribe| map.units.iter().any(|u| u.owner == tribe && u.is_person());
            for tribe in (0..made.header.tribes).filter_map(TribeId::from_u8) {
                assert_eq!(
                    map.shaman_of(tribe).is_some(),
                    there(tribe),
                    "{name}: {tribe}"
                );
            }
            assert!(
                map.shaman_of(TribeId::Blue).is_some(),
                "{name}: the player's"
            );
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
        assert!(
            map.tribes.is_computer(TribeId::Red),
            "its mana goes to a bank"
        );
        assert_eq!(map.tribes.only_human(), Some(TribeId::Blue));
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
