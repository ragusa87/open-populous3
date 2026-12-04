//! Readers for original Populous: The Beginning (1998) data files.
//!
//! Pure parsing, no engine dependency: reusable by the game, the editor or CLI tools.
//! See `docs/specs/level-format.md` for the byte layout.

pub mod anim;
pub mod blend;
pub mod campaign;
pub mod catalog;
pub mod constants;
pub mod ghost;
pub mod header;
pub mod install;
pub mod language;
pub mod level;
pub mod morph;
pub mod objects;
pub mod sound;
pub mod sprites;
pub mod theme;

pub use level::{Level, LevelError, LevelHeader, LevelVersion, Thing, ThingData, MAP_CELLS, MAP_SIZE, WORLD_UNITS_PER_CELL};
pub use anim::{AnimBank, Picture};
pub use constants::Constants;
pub use morph::{Morph, MorphFrame, Morphs};
pub use objects::{find_file, Atlas, Face, Object, ObjectBank};
pub use sprites::{Sprite, SpriteBank};
pub use language::Language;
pub use theme::{theme_char, Theme};
