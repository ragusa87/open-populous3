# Custom levels: ours, in the repository, with their own texts

**Status (2026-12-28):** steps 1-6 and 8's docs done; Two shores is made (step 7) and waits for the user to play it from
start to end with `--no-original`, then with an install. Then delete this plan and its row.

## Context
With `--no-original` there is no level to play, only a generated map: `WorldPlugin` ignores even a level file given on
the command line. Our own levels need a place, a way to be started, and texts: the original's format has room for a
short name only, and a script's message is a number in the original's text table.

Decided with the user:
- The original's file formats, so the existing level editors work. No format of ours but the text file.
- Our levels are committed, in a folder each, and shipped. Reading a player's own folder is left for later.
- The menu's level page lists original and custom levels together, with a filter.
- With no install, the generated map stays for now as the page's last entry, "Random island". It goes once there are
  enough custom levels to play.
- Our built-in balance: `constant.dat` belongs to the original, a level folder has none. Nothing to code for it:
  `GameMap::load_original` looks beside the level file and keeps our values when there is none. The same goes for
  the shapes table and the bonus objectives, so a level plays the same with and without an install.

Left out: saving from our editor, new script commands, a level's own graphics or sounds, levels grouped in a campaign,
downloads.

## The folder
```
assets/levels/<name>/
  levlNNNN.dat, .hdr, .ver     the level (docs/specs/level-format.md)
  cpscrNNN.dat, cpatrNNN.dat   its scripts, if any, found beside the level as today
  lang/en.ftl, fr.ftl...       its texts
```
Text keys (Fluent, docs/specs/language.md "Our texts and the fallback"): `name`, `briefing`, `message-<n>` for message `n` of
the script. Order: the player's language, then English, then for the name the header's, for a message today's
"Message n". English only at first, as the game has no language setting yet (docs/todo/level-data.md "Texts").

## In the code
- `LevelList::files` is one list, and a level is known by its index in it: the custom ones go after the original's, so
  nothing that uses the index changes. `files.first()` is read as "the install's levels folder" in `levels.rs`
  (`merge_original`, `campaign_spec`): with no install it would be ours, so ask for an original level there.
- `levels::kind` goes by the file's number: add `LevelKind::Custom`, decided by the folder and never by the number, so a
  custom `levl2001.dat` is never taken for the campaign's first level nor for the tutorial.
- A save keeps the level's full path (`savegame::level_index` compares it): for a custom level, compare its folder's
  name, as the game may be installed elsewhere since.
- `MessageBook::get_message` asks the level's texts first, for a custom level only.

## Steps
- [x] 1. Find and load them: list `assets/levels/*/levl*.dat` (from `dev::assets_dir`, sorted by folder name) in both
  modes; `LevelKind::Custom`; accept such a level on the command line with `--no-original`, still refusing any
  other path. Tests with made-up level bytes in a temporary folder, as `map.rs` has.
- [x] 2. The texts: a `LevelTexts` read from the folder (`fluent-bundle`, a new dependency, MIT or Apache-2.0), then its use by
  the name and the messages. Pure lookup, tested without Bevy.
- [x] 3. The level page (`menu/pages.rs`, `nav.rs`, and both looks: `bevy_view.rs`, `original_draw.rs`): the filter All /
  Original / Custom at the top, kept in the settings, hidden with no install; campaign first in its order, then custom
  by name with a "Custom" tag; custom ones never locked; the focused level's briefing shown. With no install, New
  game opens this page too, "Random island" last, instead of starting a generated map.
- [x] 4. Winning: a custom level never touches `Progress` nor `SAVGAM00.HDR`. A "won" mark by folder name in our settings;
  after a win, back to the page. Saves as above.
- [x] 5. A check, as a unit test over `assets/levels/`: each folder has one level that loads, with its `.hdr`, a `name` and a
  `briefing` in English, a `message-<n>` for every message its scripts can show, and a line in `assets/CREDITS.md`.
  Other languages may lack keys, but have none that English lacks.
- [x] 6. Writing a level: the `.dat`, `.hdr` and `.ver` writers in `pop3-format` (level-format.md "Writing levels"), tested by
  reading back what was written; a command that makes our levels from code, one function per level as the sandboxes,
  and a test that the committed files are what the code makes (campaign.md "How a level is made").
- [ ] 7. A first level made that way, small, without a script, so without messages: writing scripts belongs to campaign.md,
  and the messages are covered by step 2's tests until then. The user plays it from start to end with `--no-original`,
  then with an install to compare.
- [ ] 8. Docs: "Making a level" in level-format.md (the folder, the keys, the rules below), ui-and-editor.md "Main menu",
  language.md, savegame.md, the Levels row of assets.md, AGENTS.md "Layout"; a line in docs/todo/menu.md to remove
  "Random island" from the menu later. Then delete this plan and its row.

## Rules for a committed level
- Made from an empty map, never from an original level, even much changed.
- Its texts are ours. Its author and licence are in `assets/CREDITS.md`.
- Played through once with `--no-original` before it is committed.
