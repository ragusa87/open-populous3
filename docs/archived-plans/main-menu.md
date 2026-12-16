# Main menu

**Archived (2026-12-16): done, read as history, not current state.** Slice 1 (campaign list and progress: b2448d8,
a56e8cc), slice 2 (our Bevy look) and the original renderer (`pop3_format::fenew` ac313bf, `menu/original_draw.rs`
and `menu/original_view.rs` in the December batch) are in; the final behaviour is ui-and-editor.md "Main menu" ("The
original look"), what is left (star map, credits, sliders, the original pointer) is in docs/todo/menu.md. Correction
to "Later slices" below: `fenew` reads its tables with its own small parser (`Backdrop::parse`), not the theme and
ghost parsers.

**Status (2026-12-11):** slice 1 done, commits b2448d8 (level info in SAVGAM00.HDR, level page, tutorial =
levl2079) and a56e8cc (navigation refactor: `menu/{pages,nav,input,bevy_view}.rs`). Slice 2, our own Bevy look,
done (`menu/bevy_view.rs`, ui-and-editor.md "Main menu"). Next: the original-look renderer from `data/fenew`
(needs an install to check), see "Later slices" below; the `data/fenew` and font formats and the widget positions
are now specified (rev/menus.md "Files and widget placement", 2026-12-15).

## Slice 1 (done): campaign/tutorial level list, campaign progress, level selection

## Context
Goal: a main menu built from the spec (rev/menus.md "Front-end menus"). It has **one navigation model**
and **two renderers**:
- **Original look**, from `data/fenew`: a 640x480 frame, upscaled.
- **Bevy look**, for `--no-original`: our own free design. It only has to follow the same navigation.

The menu structure stays close to the original's: New Game, Tutorial, Load Game, Sandbox, Options (Sound + Game
tabs), Quit. There is no multiplayer and no item that does nothing.

This first slice is the level side that New Game and Tutorial need:
1. Split the level list into tutorial and campaign levels.
2. Campaign progress:
   - winning a level unlocks the next one;
   - it is read from and written to the original's campaign file and our own config;
   - our saves carry it;
   - the level selection disables what is locked.
3. PgUp/PgDn level switching only in dev mode.

**What we know:**
- Campaign = `levl2001..2025` (+ 28-30 if present): the spec's "campaign levels 1-25 and 28-30".
- Tutorial = `levl2079` alone (level 79, script `cpscr057`, red's), traced (rev/levels.md "The tutorial level").
  `levl2080..2134` look like multiplayer maps.
- New spec fact (pasted from a spec session, to record in the docs at step 0): the original keeps campaign progress
  in `save/SAVGAM00.HDR` (slot 0 = the running campaign; every `SAVGAMnn.HDR` has this layout):
  - 5016 bytes: an 88-byte header, then 30 level records of 164 bytes.
  - Level i (0-based) has a u16 of flags at `0x60 + i*0xA4`. Bit `0x1` = won; bit `0x4` = reached (a new game sets
    it on level 1; saving in a level also sets `0x2` and `0x4`). The other bits are unknown.
  - Byte 5014 = the 0-based level the campaign is on.
  - The star map shows a planet as available when bit `0x1` or `0x4` is set. The cursor then seems to land after
    the last level won (less certain).

**Tutorial, answered** (spec session, rev/levels.md "The tutorial level"):
- One tutorial, `levl2079`: the original's Tutorial item and the first-run prompt's Yes both start level 79, and
  no other level is ever started as a tutorial. No series, no chain to a next tutorial.
- It reads no campaign record and does not change campaign progress.
- Playing it sets a stored option ("tutorial already offered") so New Game stops offering it.
- Its pause menu is the short one (Continue, Options, Quit Game); Restart Level replays it.
- `levlspc2.dat`'s "special" level (54, internal slot 99) is not the tutorial.
- Not traced: the screen shown after the tutorial is won; the tutorial-mode rule changes (about 30 checks).
The Tutorial item stays hidden only when `levl2079` is missing.

## Commits (two, at the end; stage only our own edits)
- **Commit 1, "Read/write level info in SAVGAM00.HDR"**: steps 0-8 below (docs, `pop3_format::campaign`, level
  kinds, progress and stores, win unlocks, saves carry it, level page, PgUp/PgDn test, docs).
- **Commit 2, "Refactor navigation"**: step 9 below.

## Steps

0. **Docs and backlog**:
   - rev/README.md: already written by the spec session ("Campaign progress and the settings file", "The
     tutorial level", with TODO.md items "Campaign progress" and "Tutorial"); nothing to add there.
   - savegame.md and level-format.md (or a new short section): the same layout without addresses, citing that
     section.
   - ../todo/menu.md "Menu and sandboxes", spec questions:
     - (a) answered (one tutorial, `levl2079`, no chain); left: the screen after its win, the tutorial-mode rules;
     - (b) the unknown flag bits (0x8, 0x200, 0x400, 0xE00) and the 88-byte header;
     - (c) the star map's cursor rule.
   - TODO.md: a new entry for the star map (galaxy of planets + bottom planet-line banner) in the original look,
     out of scope here.
   - AGENTS.md: a narrow exception to "Read-only, never modify". Only the per-level flag words and byte 5014 of an
     **existing** `save/SAVGAM00.HDR` may be rewritten in place. Every other byte is kept, the file is never
     created, and nothing else in the install is touched.

1. **`pop3_format::campaign`** (new, pure, with tests on synthetic 5016-byte buffers):
   - `CampaignFile { flags: [LevelFlags; 30], current: u8 }`, with `LevelFlags(u16)`, `won()` and `reached()`.
   - `parse(&[u8])` checks the size; `patch(&mut [u8], &CampaignFile)` writes only the 30 flag words and byte 5014.
   - Tests: round-trip, untouched bytes stay identical, bad size rejected.

2. **Level kinds** (`crates/game-client/src/levels.rs`, new, pure, with tests):
   - `enum LevelKind { Tutorial(u8), Campaign(u8), Other }` from the file number:
     - `levl2001..=2025` and `2028..=2030` are `Campaign(n)`;
     - `levl2079` is `Tutorial(1)`, the only one (rev/levels.md "The tutorial level");
     - everything else is `Other`.
   - `LevelList::campaign()` / `tutorials()`.
   - `Other` levels stay reachable only through the command-line argument and dev-mode PgUp/PgDn.
   - Tests: classification, any-case names, gaps skipped.

3. **Progress model** (`levels.rs`, pure, with tests):
   - `Progress { won: u32, reached: u32 }`: bitsets over campaign level slots 1..=30.
   - `available(n) = won|reached` (the star map's own rule); `new()` = level 1 reached.
   - `win(n)`: marks n won and n+1 reached.
   - `merge` = bitwise OR.
   - Conversions to and from `CampaignFile`. Only bits 0x1/0x4 are set; the other bits found in the file are kept.
   - `ProgressStore` trait with `load/save`, two impls:
     - `OursStore`: `user_settings.rs`, a new `campaign` field in settings.json;
     - `OriginalStore`: `<install>/save/SAVGAM00.HDR` through `campaign::patch`. Skipped with `--no-original`, when
       the file is missing, or on any IO error (logged).
   - On startup: load both and merge. On change: save to both.

4. **Win unlocks** (`game_end.rs`):
   - A `Victory` on `Campaign(n)` calls `win(n)` and saves.
   - The end dialog's exit returns to the New Game level page, the next level focused.
   - A `Tutorial` victory changes no progress and returns to the main menu (the original's next screen is not
     traced; main menu is our choice).
   - Pure helper `after_victory(kind, list) -> NextStep`, with tests.

5. **Saves carry it** (`savegame.rs` `Header` gets `progress`):
   - Loading merges it into the live progress and saves to the stores.
   - Bump `SAVE_VERSION` if the header decode path requires it (check `decode_first`).
   - Update savegame.md.

6. **New Game → level page** (`menu.rs`):
   - New `Page::Levels`: one entry per campaign level (the `.hdr` name field, a file value, shown as is).
   - Levels that aren't `available` are shown dimmed and inert (`Action::Locked`).
   - Focus starts on the first available level after the last one won.
   - Picking a level sets `LevelList.index` and starts `Start::NewGame`.
   - Without original files: New Game starts the generated map directly, as today.
   - Tutorial item only when `tutorials()` is non-empty (`levl2079` present); it starts `levl2079`.
   - `MENU=levels` for shots.
   - Tests: locked levels inert, picking sets the index, initial focus, Tutorial hidden when empty.

7. **PgUp/PgDn dev-only**:
   - Already the case: `keymap.rs:246`, no binding outside dev mode.
   - Add a test pinning it.
   - Fix ui-and-editor.md's "PgUp/PgDn list" wording.

8. **Docs**:
   - ui-and-editor.md "Main menu": the level page, locks, progress stores.
   - TODO.md: tick what's done.

9. **Navigation refactor** (commit 2): split `menu.rs` into a pure navigation module that no renderer touches.
   - `menu/nav.rs`, pure, no Bevy except `Resource`:
     - widget kinds: Button(Action), GoTo(Page), Cycle, Toggle, Slider (volume), List (saves, levels),
       Label/Locked (inert);
     - `MenuNav`: a page stack, a per-page remembered focus (kept between visits), `hover: Option<usize>` apart
       from `focus`, and `mode: Keyboard|Mouse`.
     - Inputs as a pure `NavInput` enum: Up/Down (wrapping, focusable widgets only), Left/Right/RightClick (step
       back/forward), Activate, Back, Hover(i), Click(i).
     - `apply(NavInput) -> Option<Outcome>`.
     - `highlighted()` = hover in mouse mode, focus in keyboard mode.
   - `menu/pages.rs`: the page tree, close to the original's:
     - Main: New Game (→ level page), Tutorial (only when tutorials exist), Load Game, Sandbox, Options, Quit
       (→ "Quit?" Yes/No).
     - Options: Sound tab (Master/Music/Fx, Mute all) and Game tab (Dev mode, Game speed, Shortcuts).
     - Pause: Resume, Load, Save, Options, Restart (sandbox), Main menu (confirm).
     - No multiplayer and no empty items.
   - `menu/input.rs`: thin Bevy systems mapping keys and mouse to `NavInput`. Any mouse movement enters mouse
     mode; a navigation key leaves it.
   - `menu/bevy_view.rs`: today's Bevy UI drawing, moved, reading only `MenuNav` + `Shown`. It is the base for the
     later free-design Bevy look.
   - `apply(outcome)` and the game-start code stay in `menu.rs`.
   - Existing tests are moved and adapted. New tests: focus vs hover kept apart, remembered focus, wrap skipping
     inert entries, right-click steps a cycle back, Tutorial hidden, Quit confirmation.
   - ui-and-editor.md "Main menu" rewritten to the new tree; ../todo/menu.md "Menu behaviour as the original" ticked or
     trimmed to what's left (attract mode, first-run prompt).

## Later slices (orientation only)
- Original renderer:
  - `pop3_format::fenew`, a thin module over existing parsers (rev/menus.md "Files and widget placement"):
    `SpriteBank::parse` for every `.spr`, the theme palette layout (1024 bytes RGBx) for `fepalN`, a 64 × 256 fade
    table (as `Theme::with_fade`), `GhostTable::parse` for `feghostN` (ignore `MIX`: symmetric 50 %), the raw
    307 200-byte image; file lookup case-insensitive in `data/fenew`;
  - a pure CPU composer of the 640x480 indexed frame, uploaded as one Image, upscaled with a letterbox.
- Bevy renderer (done, slice 2): our own design, free of the original's look.
- Options (Sound, Game), main menu reshaped (New Game, Tutorial, Load, Sandbox, Options, Quit).

## Critical files
- New: `crates/pop3-format/src/campaign.rs`, `crates/game-client/src/levels.rs`.
- `crates/game-client/src/world.rs`: `LevelList`, `switch_level`.
- `crates/game-client/src/menu.rs`, `game_end.rs`, `savegame.rs`, `user_settings.rs`, `keymap.rs`.
- `AGENTS.md`, `docs/specs/rev/README.md`, `savegame.md`, `ui-and-editor.md`, `TODO.md`.

## Verification
- `just test`.
- On a **copy** of the install (`POP3_INSTALL=<scratch copy>`), so the real `SAVGAM00.HDR` is untouched while
  testing: win a level with the dev elimination helper (`game_end.rs:196`).
  - Check that `cmp -l` shows only flag words and byte 5014 changed.
  - Check that settings.json holds the same progress.
  - Check that the level page shows the next level available and focused.
- `MENU=levels just shot target/levels.png` with and without `--no-original`; `POP3_DEV=0`: PgUp does nothing.
