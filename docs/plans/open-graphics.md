# Original levels drawn with our own graphics (`--open-graphics`)

**Status (2026-12-27):** ready, nothing done. Next: step 1. Start once the user's uncommitted work has landed: step 1
touches about 35 client files, a line or two each.

## Context
Our art is only ever seen on generated maps: `--no-original` reads nothing from the install, so no original level
either. Judging our graphics needs them on real levels.

Decided with the user:
- A development option for testing, a launch flag, not a player setting. Nothing in the menus.
- It changes graphics, terrain and panel only. The level, its scripts and messages, the balance (`constant.dat`),
  the campaign progress, the sounds, music and movies stay the original's.
- `--no-original` does not change: it still reads no original file, and stays the test of what can be shipped.
- Switching during a game is a possible second plan, decided after trying this one ("Later").

## Where the choice is made today
One flag, `world::LevelList::original`, set once at launch, means two things: "the original files may be read" and
"draw with them". This plan separates the two.

| Mode | read files | original art |
|---|---|---|
| default, install found | yes | yes |
| `--open-graphics`, install found | yes | **no** |
| `--no-original`, or no install | no | no |

**Reading data, unchanged by the flag:** `levels.rs` (campaign progress), `messages/book.rs` and `encyclopaedia/mod.rs`
(texts), `camera.rs` and `tutorial_skip.rs` (the tutorial level), the level list itself; `main.rs`'s sound and movie
directories come from `Options::use_original` and are not concerned.

**Art, following the flag:**
- terrain and sky: `world.rs` (theme; `OriginalObjects`, the 3D bank, loaded in `WorldPlugin`), `sky.rs`;
- 3D objects: `buildings.rs` (its `original_material` also serves the vehicles), `nature.rs`, `sites.rs`,
  `totems.rs`, `campfire.rs`, `angel_of_death.rs`; `vault.rs` and `discovery_building.rs` through the bank;
- sprites and effects: `units/mod.rs` (`original` of its art source), `units/dust.rs`, `units/markers.rs`,
  `flame.rs`, `burning_trees.rs`, `ground_dust.rs`, `sparkles.rs`, `discovery_sparkles.rs`, `convert_flash.rs`,
  `lightning.rs`, `whirlwind.rs`, `splash.rs`, `volcano_rocks.rs`, `wood.rs`, `plants.rs`, `vault_icon.rs`;
- interface: `tooltip.rs` (`IconImages`: `PanelLook` follows it, `hud/panel.rs`), `hud/spells.rs`, `hud/build.rs`,
  `hud/panel_tooltip.rs`, `messages/view.rs`, `virtual_cursor.rs`, `menu/original_view.rs`.

## Steps
- [ ] 1. Split the flag, no change in behaviour: replace `LevelList::original` by `original_files` and `original_art`
  (art implies files). Renaming it, rather than adding a second one, makes the compiler list every use, so each
  is sorted by the lists above. `LevelList::discover` sets both. Existing tests pass unchanged but for the names.
- [ ] 2. The flag: `Options::open_graphics` (`main.rs`), passed to `WorldPlugin`, which clears `original_art`. With
  `--no-original` or without an install it does nothing; log a line saying which files and art are used. Tests:
  the three rows of the table, `--no-original` winning over it.
- [ ] 3. Check on an install, on the user's machine (none in a cloud session): `just shot out.png levl2001.dat
  --open-graphics`, then a level with vehicles, one with totems and stone heads, one with a vault, and the
  tutorial. Look for: anything missing or drawn twice, a panic where code expects both art and files, original
  messages in our tiles, the camera and pointer clear of our bottom bar.
- [ ] 4. Terrain by theme. Ours is seeded by the level's place in the list (`procedural_theme::generate`), so every level
  gets nearly the same green land, whatever its landscape (0-35, `GameMap::theme`). Decide on renders whether that is
  enough; if not, a backlog item: a few families of ours (grass, sand, snow, dark rock...) and a table from the
  original's number to one of them, written by us, no colour taken from the original palettes.
- [ ] 5. File what step 3 shows missing in `docs/todo/art.md`, most visible first. Known before starting: our maps have
  no plants, and vehicles, totems and stone heads are placeholders.
- [ ] 6. Docs: `--open-graphics` in AGENTS.md "Commands" and `main.rs`'s usage line; the two flags in architecture.md;
  assets.md's introduction, as its `--no-original` column also describes this mode for everything but texts and
  sound. Then delete this plan.

## Rules that still apply
- A run with this flag reads the original files: `just pilot`'s `shot` keeps refusing it (`ControlPlugin::original`
  stays `use_original`), and its renders are never committed, since the level is the original's.
- No simulation change: the same level and seed give the same `GameMap::checksum` with and without the flag.

## Later: switching during a game (not decided)
A dev key toggling `original_art`, a short freeze allowed. The flag's readers fall into three groups, from what is seen
in the code:
- made for a theme and kept with what they were made for (`flame.rs` already compares the art too): compare the art
  as well and rebuild;
- loaded once at launch (sprites, icons, cursors): need a reload path;
- the panel: chosen once in `PreStartup` and laid out differently, to be despawned and spawned again.
Step 1 is needed for it in any case.
