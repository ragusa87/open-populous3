# Saved games

A game in progress is saved whole and loaded back exactly: the simulation is deterministic, so a loaded game plays
on tick for tick as the one never saved (`game_core::save` tests). This is a snapshot, not a replay: loading never
re-simulates and never reads the level's files.

## In the game
- F9 quick save, F8 quick load (both keymaps; docs/specs/shortcuts.md): one slot, `quick.opsave`. While playing, F8
  first pauses on "Do you want to load the quick save?" (Yes/No, Y/N keys; No or Esc resumes; ours, `MENU=quickload`);
  with no quick save, or once the match ended, it does not ask; a quick save this version cannot load (another
  version, damaged) is ignored, F8 does nothing. A line under the speed label says "Game saved", "Game loaded", "No saved game", or why a save could not be read.
- Pause menu: "Save game" (New save... asks a name in a text field, Bevy's `TextInput`; or pick a listed save to
  write over it) and "Load game" (loads at once and resumes). Main menu: "Load game" starts a loading pass on the
  picked save (`menu::Start::Saved`, the save read on a worker thread, the loading screen up until the world is
  drawn, as for a new game). The pages list 12 saves at a time, newest first
  ("Older saves...", "Newer saves..."); writing over one, picked or by typing its name, asks first (Yes/No), and so does
  "Delete a save..." at the end of the load page [ours]. How a save or load went shows under the title.
- Saving and loading work while playing or after the match ends (a load from there resumes play).
- Options > Game > Autosave (off by default, kept in the settings): the game in progress saved to `autosave.opsave` every
  64 turns while playing (rev/turn.md "Order of work inside a turn" item 23), copied at once, encoded and written on a
  worker thread, without a word; never in the tutorial.

## Our saves are not the original game's
The original game has its own saved games, in its own format, in its install. Ours cannot read them and the original
cannot read ours, so they are kept apart on every count:
- their own folder: `<data dir>/open-populous/saves/` (`dirs::data_dir()`, `~/.local/share` on Linux),
  `POP3_SAVE_DIR=dir` instead; never the install, which is read-only to us anyway;
- their own extension, `.opsave` (the file name is the typed name: letters, digits, space, `-`, `_`, at most 32);
- their own magic (`OPSV`) and version, checked before anything else is read. The pages list only `*.opsave` files,
  each from its header alone (`game_core::save::decode_header`); one this version cannot load is shown greyed with why
  ("old version", "newer version", "damaged", "not a save") and cannot be picked.
- Written beside then renamed over (`user_settings::write_atomic`): a crash never leaves half a save.

## Launch options
- `POP3_LOAD=file`: start on that save, through the main menu's loading pass (any capture too, e.g. `just shot`).
- `SAVE_AT=n`: quick-save `n` frames into the game (headless checks of the two together).
- `MENU=save|load|name`: paused on the Save game page, the Load game page, or the name field, for shots.

## The file
`MAGIC` (`OPSV`), `SAVE_FORMAT` (the layout, 100) and `SCHEMA` (the saved types' level, "Versions" below), both u32 little
endian; then the client's `SaveFile` (`game-client/src/savegame.rs`): its header in CBOR, then the rest (`game`, `client`)
in CBOR compressed with zlib, whose check sum tells a damaged file:
- `header`: level name (`levels::game_name`: an original level's in the player's language file when it has one, else the
  map's), level file (to find it again in the level list, for the level label and PgUp/PgDn: an original level by its
  path, one of ours by its folder's name, as the game may have moved; none for a sandbox), tick,
  save time (Unix seconds), `GameMap::checksum`, the campaign's progress ("Campaign progress" below).
- `game`: `game_core::save::Snapshot`, the `GameMap` and the player's `Schedule` (commands issued for ticks not run
  yet).
- `client`: the camera (focus, yaw, pitch, distance, field of view, aerial), game speed, selection, panel tab.

Everything in `GameMap` is saved as it is, private caches included (a unit's route and the terrain/wall revisions it
was planned on: dropping them would make a loaded game replan where the saved one did not), and the AI scripts'
parsed code (so a save needs no original file to load). Left out and rebuilt on load (`Snapshot::loaded`): the cell
shading, derived from the terrain. Nothing of the simulation is read again from the level's file, which may have changed
or gone since, but for the no-access squares of a save made before they were in it (`GameMap::no_access` None,
`savegame::complete`).

A save holds data parsed from the player's original files (the AI scripts): it is the player's own local data,
never committed (tests save generated and sandbox maps only).

## Campaign progress
Which campaign levels are won and reached (`levels::Progress`, one bit per level slot, level N in slot N-1; a level
can be played once either is set). New: level 1 reached. Winning level N marks it won and reaches the levels it
leads to by the campaign's branches (`Progress::win`, rev/levels.md "Campaign progress and the tutorial flag"):
1-15 the first level not won up to 16, and reaching 16 reaches all of 16-19; 16-19 each of them up to the first not
won, then 20/21; 20 only with 16 and 17 won, 21 only with 18 and 19 (else 16-19 again); 22-24 the first not won up
to 25; 25 nothing (the credits); always 16 + 17 won reach 20 and 18 + 19 reach 21. Levels past 25 reach the next
one [ours]. Losing a campaign level reaches the first level not won (`Progress::lose`). The original marks it on
leaving the level and writes it when the next starts; ours at once. Kept in two places, merged (bitwise or) at launch, written to both on every change:
- ours: `campaign` in `settings.json` (user_settings.rs);
- the original's running campaign `save/SAVGAM00.HDR` (`pop3_format::campaign`): 5016 bytes, an 88-byte header,
  then 30 records of 164 bytes; level slot i's flags are the u16 at `88 + 164 i + 8` (`0x1` won, `0x2` saved in
  the level, `0x4` reached, `0x8` the player's people fought there, `0x200` `0x400` `0x800` its bonus objectives met, other bits
  unknown), byte 5014 the current slot. Written in place, only those 30
  words (our bits or-ed in, the others kept) and the current slot (the first level reached and not won); never
  created when missing, never by a headless run, never with `--no-original`.
A save's header holds the progress when saved; loading merges it in. The original copies a loaded save's header
over slot 0 instead, so its progress follows the save [ours].

## Bonus objectives
A campaign level's bonus objectives (`game_core::bonus`, rev/levels.md "Campaign bonus objectives" [exe]): its slot
in `levels/levlspc2.dat` (the record whose level number is the level's, `levl2NNN.dat` = NNN) names up to three
`levels/objectiv.dat` rows, each with a reward (a spell, building or vehicle, by its mask bit); both files read from
the install at level load (`pop3_format::objectives`), none in the tutorial or without them. Every 16 turns after
turn 16, single player only, each one not met yet is tested: 1 tribe a - 1 has no people, 2 no opponent has any,
3 the player's kills of opponents' people reach a, 4 the player's built buildings within c cells of cell a (half
cells: x byte 0, z byte 1) include a drum tower and hold b people [guess: a straight-line distance], 5 no opponent
people and no wildman, 6 the player has a people, 7 no opponent people and the player never ordered an attack this
level (`GameMap::fought`: any of the player's
people attacking, challenged or in a melee, by an order or not, or an attack order given), 8 b built buildings of model a. A met one sets its
flag (`bonus_flags`: 0x200, 0x400, 0x800) and grants its reward at once: the spell known or the building available
for the rest of the level, no charge added [ours: a vehicle reward is only recorded, there is no vehicle mask in
play]. Nothing on screen marks it. The flags go into the campaign record at the end of the level, won or lost
(`Progress::mark`; the original sets them there as they happen).

## Campaign abilities
The campaign carries the player's learned spells, buildings and vehicles masks from level to level
(`game_core::campaign::Abilities`, rev/levels.md "Campaign bonus objectives" [exe]): a new campaign's come from
`levlspc2.dat`'s head; winning a level stores the player's live masks then (`GameMap::campaign_abilities`: the spells
known, the buildings available, its discoveries and bonus rewards included; the vehicles kept plus any vehicle
reward); a lost level stores nothing. A campaign level started from the level list gives the player the campaign's
masks instead of its header's (`levels::start_abilities`, `GameMap::start_with`: none charged, a spell the level
offers only as a discovery stays "?"); a level loaded directly (a level path at launch, PgUp/PgDn) keeps its
header's. Kept in `settings.json` with the progress (`Progress::abilities`) [ours: the original keeps them in its
campaign header, `SAVGAM00.HDR`, not written by us]. Not checked against the original in play.

## Versions
A save must keep loading in every later version of the game (from the format below on; the user's decision, 2026-12-29).
It plays on under the new version's rules: exact replay holds within one version only.
- **By name**: every field and enum variant is saved under its name, so these need no migration: a new field **with
  `#[serde(default)]`** (or `default = "fn"` for the old behaviour), a removed field (skipped), fields or variants
  moved, a new variant, a wider integer. A new field without a default breaks every older save.
- **By a migration step**: a field renamed, or whose type, unit or meaning changed; a variant renamed or removed; a
  value added to a tuple, or the length of a fixed-size array (both saved by position). Bump `SCHEMA` and add a step to
  `MIGRATIONS` (`game_core::save::migrate`, helpers to find, rename and walk): it edits the saved tree (CBOR values)
  before today's types read it, header and body each on their own. Steps run in order from the save's schema, and are
  never removed. A rename alone can also be `#[serde(alias = "old")]`, no step. What needs game logic goes in
  `GameMap::after_load`.
  So far: 1 to 2, people no longer wait on the ground after a tumble (`Action::Settling` gone, read as `Tumbling`).
- **Refused**: a save of a later schema or layout ("newer version"), one from 0.2 or before ("old version": fields by
  position, without names, version 1 to 23 where `SAVE_FORMAT` is now, hence its 100).

### Kept saves
`crates/game-client/tests/saves/<release>/*.opsave`: games saved by each release, random ones (`game_core::random_play`,
700 turns) on our sandboxes, two generated maps and Two shores, never anything of the original's. The test
`every_kept_save_loads_and_plays_on` loads each and plays 300 turns, so a change that breaks the players' saves fails
it. It sees only what those games hold: a variant none of them has is on the author. A kept save is never written again to
make the test pass. Each release adds its own: `just keep-saves <release>`. The first, `0.3.0-dev`, are from the day the
format was made.

## Not yet
Open work: [../todo/menu.md](../todo/menu.md) "Saved games".
Multiplayer (F9
resynchronises there in the original). Views rebuilt on a load restart their own animations (a site's rising
stones), the game state itself being exact.
