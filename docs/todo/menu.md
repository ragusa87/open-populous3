# Menu and sandboxes backlog

Open work on the front-end menus, campaign flow, tutorial, saved games and sandboxes. Facts and traced behaviour:
[ui-and-editor.md](../specs/ui-and-editor.md) "Main menu" and "Tutorial", [savegame.md](../specs/savegame.md).
Priority tier: 4 (see [TODO.md](../../TODO.md)). Tick/remove an item in the commit that does it; add what you leave
undone.

## Menus
- [ ] Movies (ui-and-editor.md "Movies"): `pop3mask` after a lost level (not on Quit Level), `outro` after level 24,
  each before the level page (the 320x240 trailer would fill the 640x480 screen, its lines doubled); a decoder of our own in `pop3-format` (TGQ video, EA ADPCM sound) instead of `ffmpeg`.
- [ ] Remove "Random island" from the level page without an install (`menu/pages.rs`) once there are enough levels of our own.
- [ ] Menu behaviour leftovers (rev/menus.md "Front-end menus", logic part): Tab cycling list boxes, sliders
  (ours steps volumes by 10 %), the attract-mode demo after 3 idle minutes once replays exist.
- [ ] Original look leftovers (ui-and-editor.md "Main menu", "The original look"): the knob's +1, +1 while dragged,
  the in-game slider set (`igmslidr`) and the game's own font over a paused game, the logo's place on the
  list and confirm pages, the save name and shortcuts pages in it, and a check of every page against an install.
- [ ] Yes/No pages remember the last answer by design (`menu/nav.rs`): ask the user whether they should always open on
  Yes.
- [ ] Our main menu, left out of the prototype (ui-and-editor.md "Main menu"): the Continue Playing card (the last save:
  name, date, picture), which needs its own entry in `menu/nav.rs`; the corner Quit button.
- [ ] Star map (the between-level level picker, not the planet view): the original's New Game (the solar system, one planet per level, the level strip along the bottom)
  in the original look; ours is a plain level page.
- [ ] [spec] Star map, the scene (the rules are known: rev/levels.md "Campaign progress", rev/menus.md): which files it is
  made from; where the sun, planets and level strip are; how they move, turn and are lit; the camera; hover and click.
- [ ] [spec] Star map, the rest: what is told of the chosen planet (text numbers), its sounds and music, what plays
  between choosing a level and its start, and on coming back from one.
- [ ] Credits page, wrong licence: `pages::CREDITS` (`menu/pages.rs`) gives the spell icons as CC0, but the panel's spell and
  building icons are LGPL-2.1 (`assets/CREDITS.md`, `icons/`). Check its other lines against that file too.
- [ ] Credits page leftovers (ui-and-editor.md "Main menu"): it lists `pages::CREDITS` as plain lines; a scrolling
  roll as the end of the campaign (after level 25) is not done.
- [ ] Campaign progress leftovers (rev/levels.md "Campaign progress and the tutorial flag"; the branches are in,
  savegame.md "Campaign progress"): record flag 0x8 = fought (`GameMap::fought`) and 0x200/0x400/0x800 =
  bonus objectives met (`GameMap::bonus_flags`) written into the level's record in `SAVGAM00.HDR`; F8/Shift+F8 load slots 9/10, F9 saves slot 9;
  the credits after level 25.

- [ ] Human check with an install: meet a bonus objective, win, start the next level from the star map and look
  for the reward on the panel (static reading only so far).


## Tutorial
ui-and-editor.md "Tutorial", rev/levels.md "The tutorial level".
- [ ] Tutorial rules left (ui-and-editor.md "Tutorial"): the tab buttons not forced enabled, the two unidentified
  side-panel flags; no wildman respawn and a computer convert not walking home are no-ops until ours has either.
- [ ] Recheck in a game with an install that the hut steps advance now (`COUNT_BLUE_SHAPES` implemented: a plan
  placed -> message 34, then 40 / 36 / 37), and that the first stone head, woken by the totem next to it, is prayable
  by the shaman and teleports her (`GameMap::teleport_shaman`, worship.md "Gifts").
- [ ] `COUNT_BLUE_SHAPES` (rev/levels.md "Campaign progress and the tutorial flag"): tribe 0's building
  plans whose building object does not exist yet, any type and stage; matches ours once a plan's building is
  created.

## Saved games
- [ ] Multiplayer saves (savegame.md "Not yet").
- [ ] Before v1: saves that keep loading across releases (a self-describing format, migration steps, a kept save per
  release loaded by a test): [docs/plans/savegame-compat.md](../plans/savegame-compat.md).

## Sandboxes
- [ ] Sandbox Worship: the generated (`--no-original`) totem stand-ins (`totems.rs`) are stacked blocks for the stone
  totem and a nodding block for the stone head, the same plain pillar for every other look (winged death, prayer,
  poles); give each look its own.
- [ ] More sandboxes as features come (combat...).
