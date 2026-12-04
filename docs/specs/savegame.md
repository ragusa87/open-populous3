# Saved games

A game in progress is saved whole and loaded back exactly: the simulation is deterministic, so a loaded game plays
on tick for tick as the one never saved (`game_core::save` tests). This is a snapshot, not a replay: loading never
re-simulates and never reads the level's files.

## In the game
- F9 quick save, F8 quick load (both keymaps; docs/specs/shortcuts.md): one slot, `quick.opsave`. A line under the
  speed label says "Game saved", "Game loaded", "No saved game", or why a save could not be read.
- Pause menu: "Save game" (New save... asks a name in a text field, Bevy's `TextInput`; or pick a listed save to
  write over it) and "Load game" (loads at once and resumes). Main menu: "Load game" starts a loading pass on the
  picked save (`menu::Start::Saved`, the save read on a worker thread, the loading screen up until the world is
  drawn, as for a new game). The pages list the 12 newest saves; how a save or load went shows under the title.
- Saving and loading work while playing or after the match ends (a load from there resumes play).

## Our saves are not the original game's
The original game has its own saved games, in its own format, in its install. Ours cannot read them and the original
cannot read ours, so they are kept apart on every count:
- their own folder: `<data dir>/open-populous/saves/` (`dirs::data_dir()`, `~/.local/share` on Linux),
  `POP3_SAVE_DIR=dir` instead; never the install, which is read-only to us anyway;
- their own extension, `.opsave` (the file name is the typed name: letters, digits, space, `-`, `_`, at most 32);
- their own magic (`OPSV`) and version, checked before anything else is read. The pages list only `*.opsave` files,
  each from its header alone (`game_core::save::decode_first`); one this version cannot load is shown greyed with why
  ("other version", "damaged", "not a save") and cannot be picked.
- Written beside then renamed over (`user_settings::write_atomic`): a crash never leaves half a save.

## Launch options
- `POP3_LOAD=file`: start on that save, through the main menu's loading pass (any capture too, e.g. `just shot`).
- `SAVE_AT=n`: quick-save `n` frames into the game (headless checks of the two together).
- `MENU=save|load|name`: paused on the Save game page, the Load game page, or the name field, for shots.

## The file
`MAGIC` (`OPSV`), `SAVE_VERSION` (u32, little endian), then the postcard encoding of the client's `SaveFile`
(`game-client/src/savegame.rs`):
- `header`: level name, level file (to find it again in the level list, for the level label and PgUp/PgDn), tick,
  save time (Unix seconds), `GameMap::checksum`.
- `game`: `game_core::save::Snapshot`, the `GameMap` and the player's `Schedule` (commands issued for ticks not run
  yet).
- `client`: the camera (focus, yaw, pitch, distance, field of view, aerial), game speed, selection, panel tab.

Everything in `GameMap` is saved as it is, private caches included (a unit's route and the terrain/wall revisions it
was planned on: dropping them would make a loaded game replan where the saved one did not), and the AI scripts'
parsed code (so a save needs no original file to load). Left out and rebuilt on load (`Snapshot::loaded`): the cell
shading, derived from the terrain.

A save holds data parsed from the player's original files (the AI scripts): it is the player's own local data,
never committed (tests save generated and sandbox maps only).

## Versions
`SAVE_VERSION` is bumped by any commit that changes a saved type (in game-core or the client's `SaveFile`). A save
of another version is refused ("saved by another version"), not migrated.

## Not yet
Autosave (the original's option saves every 64 turns, pop3-rev-analysis.md "Order of work inside a turn" item 23),
more than 12 saves listed (scrolling), deleting a save, asking before writing over one, multiplayer (F9
resynchronises there in the original). Views rebuilt on a load restart their own animations (a site's rising
stones), the game state itself being exact.
