//! Saving what the editor made of a level (`game_core::level_edit`) into a folder of its own in the player's data
//! folder, never over the file it was played from. One of our levels goes to `<data dir>/open-populous/levels/
//! <folder>-edited/`, listed after ours from the next start on; the original's to `original-levels/` beside it, never
//! listed (what is in there comes from the original's files, `--no-original` must not read it).
//! docs/specs/ui-and-editor.md "World editor".

use crate::world::LevelList;
use game_core::level_edit::edited;
use game_core::map::GameMap;
use pop3_format::Level;
use std::path::{Path, PathBuf};

const EDITED: &str = "-edited";

fn data_dir(folder: &str) -> Option<PathBuf> {
    std::env::var_os("POP3_EDITED_DIR")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| dirs::data_dir().map(|d| d.join(crate::savegame::APP_DIR)))
        .map(|d| d.join(folder))
}

/// Where our levels go once edited.
pub fn levels_dir() -> Option<PathBuf> {
    data_dir("levels")
}

/// Saves the level being played as `map` has it now, and says what it did.
pub fn save(levels: &LevelList, start: Option<crate::menu::Start>, map: &GameMap) -> String {
    let file = levels
        .files
        .get(levels.index)
        .filter(|_| crate::levels::plays_a_level(start));
    let Some(file) = file else {
        return "not saved: only a level from a file can be".into();
    };
    let ours = levels.custom_at(levels.index).map(|c| c.folder.as_str());
    let dir = data_dir(if ours.is_some() {
        "levels"
    } else {
        "original-levels"
    });
    let Some(dir) = dir else {
        return "not saved: no data folder".into();
    };
    match save_in(&dir, file, ours, map) {
        Ok(to) => format!("saved to {}", to.display()),
        Err(e) => format!("not saved: {e}"),
    }
}

/// `file` with `map`'s ground and trees, into its own folder of `dir`: one of ours (its folder's name) with its texts
/// and scripts, the original's with its header and version file only.
fn save_in(dir: &Path, file: &Path, ours: Option<&str>, map: &GameMap) -> Result<PathBuf, String> {
    let io = |e: std::io::Error| e.to_string();
    let level = Level::load(file).map_err(|e| e.to_string())?;
    let level = edited(&level, &map.terrain, &map.trees)
        .map_err(|n| format!("{n} things, more than a level holds"))?;
    let name = file.file_name().ok_or("no file name")?;
    let to = match ours {
        // Edited again: in place, its other files are there already.
        Some(folder) if folder.ends_with(EDITED) => dir.join(folder),
        Some(folder) => {
            let to = dir.join(format!("{folder}{EDITED}"));
            copy_dir(file.parent().ok_or("no folder")?, &to).map_err(io)?;
            to
        }
        None => {
            std::fs::create_dir_all(dir).map_err(io)?;
            for extension in ["hdr", "ver"] {
                let beside = file.with_extension(extension);
                if let (true, Some(name)) = (beside.is_file(), beside.file_name()) {
                    std::fs::copy(&beside, dir.join(name)).map_err(io)?;
                }
            }
            dir.to_path_buf()
        }
    };
    std::fs::write(to.join(name), level.to_bytes()).map_err(io)?;
    Ok(to)
}

/// A level of ours with its texts and scripts.
fn copy_dir(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_dir(&entry.path(), &target)?;
        } else {
            std::fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ours() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/levels/two-shores/levl3001.dat")
    }

    #[test]
    fn an_edited_level_is_saved_apart_with_its_other_files_then_in_place() {
        let dir = std::env::temp_dir().join(format!("pop3-edited-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let before = std::fs::read(ours()).unwrap();
        let mut map = GameMap::load_custom(&ours()).unwrap();
        map.terrain.set(1, 1, 777);
        let to = save_in(&dir, &ours(), Some("two-shores"), &map).unwrap();
        assert_eq!(to, dir.join("two-shores-edited"));
        assert!(to.join("lang").is_dir() && to.join("levl3001.hdr").is_file());
        let saved = to.join("levl3001.dat");
        assert_eq!(Level::load(&saved).unwrap().heights[128 + 1], 777);
        assert!(
            std::fs::read(ours()).unwrap() == before,
            "ours is left alone"
        );

        map.terrain.set(1, 1, 778);
        let again = save_in(&dir, &saved, Some("two-shores-edited"), &map);
        assert_eq!(again.unwrap(), to);
        assert_eq!(Level::load(&saved).unwrap().heights[128 + 1], 778);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_level_of_the_originals_is_saved_with_its_header_alone() {
        let dir = std::env::temp_dir().join(format!("pop3-edited-o-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let map = GameMap::load_custom(&ours()).unwrap();
        assert_eq!(save_in(&dir, &ours(), None, &map).unwrap(), dir);
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 3);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn only_a_level_from_a_file_is_saved() {
        let said = save(
            &LevelList::generated_only(),
            Some(crate::menu::Start::NewGame),
            &GameMap::sandbox_walk(),
        );
        assert!(said.starts_with("not saved"));
    }
}
