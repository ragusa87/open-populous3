//! Readers for original Populous: The Beginning (1998) data files.
//!
//! Pure parsing, no engine dependency: reusable by the game, the editor or CLI tools.
//! See `docs/specs/level-format.md` for the byte layout.

pub mod anim;
pub mod blend;
pub mod campaign;
pub mod catalog;
pub mod constants;
pub mod fenew;
pub mod ghost;
pub mod header;
pub mod install;
pub mod language;
pub mod level;
pub mod morph;
pub mod objectives;
pub mod objects;
pub mod shapes;
pub mod sound;
pub mod sprites;
pub mod theme;
pub mod write;

pub use anim::{AnimBank, Picture};
pub use constants::Constants;
pub use language::Language;
pub use level::{
    Level, LevelError, LevelHeader, LevelVersion, MAP_CELLS, MAP_SIZE, Thing, ThingData,
    WORLD_UNITS_PER_CELL,
};
pub use morph::{Morph, MorphFrame, Morphs};
pub use objects::{Atlas, Face, Object, ObjectBank, find_file};
pub use sprites::{Sprite, SpriteBank};
pub use theme::{Theme, theme_char};
