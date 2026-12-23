# Menu and sandboxes backlog

Open work on the front-end menus, campaign flow, tutorial, saved games and sandboxes. Facts and traced behaviour:
[ui-and-editor.md](../specs/ui-and-editor.md) "Main menu" and "Tutorial", [savegame.md](../specs/savegame.md).
Priority tier: 4 (see [TODO.md](../../TODO.md)). Tick/remove an item in the commit that does it; add what you leave
undone.

## Menus
- [ ] Movies (ui-and-editor.md "Movies"): `pop3mask` after a lost level (not on Quit Level), `outro` after level 24,
  each before the level page (the 320x240 trailer would fill the 640x480 screen, its lines doubled); a decoder of our own in `pop3-format` (TGQ video, EA ADPCM sound) instead of `ffmpeg`.
- [ ] Menu behaviour leftovers (rev/menus.md "Front-end menus", logic part): Tab cycling list boxes, sliders
  (ours steps volumes by 10 %), the attract-mode demo after 3 idle minutes once replays exist.
- [ ] Original look leftovers (ui-and-editor.md "Main menu", "The original look"): the knob's +1, +1 while dragged,
  the in-game slider set (`igmslidr`) and the game's own font over a paused game, the logo's place on the
  list and confirm pages, the save name and shortcuts pages in it, and a check of every page against an install.
- [ ] Star map (the between-level level picker, not the planet view): the original's New Game (the solar system, one planet per level, the level strip along the bottom)
  in the original look; ours is a plain level page.
- [ ] Credits page leftovers (ui-and-editor.md "Main menu"): it lists `pages::CREDITS` as plain lines; a scrolling
  roll as the end of the campaign (after level 25) is not done.
- [ ] Campaign progress leftovers (rev/levels.md "Campaign progress and the tutorial flag"; the branches are in,
  savegame.md "Campaign progress"): record flag 0x8 = fought, 0x200/0x400/0x800 = bonus objectives (from
  `levlspc2.dat`, tested every 16 turns, each granting its reward); F8/Shift+F8 load slots 9/10, F9 saves slot 9;
  the credits after level 25.

- [ ] Campaign bonus objectives (rev/levels.md "Campaign bonus objectives"): read the slot's three objectives from
  `levlspc2.dat` and their rows from `objectiv.dat`; every 16 turns (single player only) test the 8 kinds there (a
  tribe or every opponent without people, kills, a village with a drum tower near a place, a population, winning
  without fighting, buildings of a type); a met one sets record flag 0x200/0x400/0x800 and adds its spell or
  building to the campaign's ability block. No message or sound on success.
  The reward (rev/levels.md "Campaign bonus objectives"): kind 1 a spell, 2 a building, 3 a vehicle (the
  vehicles mask), added to the player's live masks at once, so usable for the rest of that level; kind 5 also
  needs no wildman left on the map.
- [ ] Campaign ability carry-over (same section): a level started from the star map gives the player the
  campaign's own spells, buildings and vehicles masks (a new campaign's from `levlspc2.dat`'s head, then each won
  level's masks at its end, discoveries and bonus rewards included), not the level header's; only a direct level
  load uses the header's. A lost level carries nothing. Ours always takes the header's (`spell_book.rs`).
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
