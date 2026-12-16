# Menu and sandboxes backlog

Open work on the front-end menus, campaign flow, tutorial, saved games and sandboxes. Facts and traced behaviour:
[ui-and-editor.md](../specs/ui-and-editor.md) "Main menu" and "Tutorial", [savegame.md](../specs/savegame.md).
Priority tier: 4 (see [TODO.md](../../TODO.md)). Tick/remove an item in the commit that does it; add what you leave
undone.

## Menus
- [ ] Movies (ui-and-editor.md "Movies"): `pop3mask` after a lost level (not on Quit Level), `outro` after level 24,
  each before the level page; a decoder of our own in `pop3-format` (TGQ video, EA ADPCM sound) instead of `ffmpeg`.
- [ ] Movie shape from the original (rev/menus.md "Intro movie", picture placement): the 320x352 movies are shown
  20:11 (each frame pixel twice as wide as tall: 640x352 letterboxed in 640x480), not ours 4:3
  (`movie::DISPLAY_ASPECT`); the 320x240 trailer at 4:3.
- [ ] Menu behaviour leftovers (rev/menus.md "Front-end menus", logic part): Tab cycling list boxes, sliders
  (ours steps volumes by 10 %), the attract-mode demo after 3 idle minutes once replays exist.
- [ ] Original menu look with the original files (rev/menus.md "Front-end menus", look part; ours keeps its
  own without them): the `data/fenew` background and palette tables, the state fonts (idle olive, highlighted near
  white, labels gold, titles), text and logo shadows cast from the cursor as a light (offset 1/32 of the distance
  per glyph), the spark-glow cursor, see-through boxes and sliders; no sound in the menus (ours plays 0x6A on a
  click, sound.md).
- [ ] `pop3_format::fenew` (rev/menus.md "Files and widget placement"): load set 0 / 1 (image, palette, fade, ghost),
  the 11 menu fonts for the language's code page, logo and shadow by language, `fepointe`, `fecursor`, `feboxes`,
  `feslider`; a thin module over `SpriteBank::parse` and the theme table parsers, lookups ignoring case.
- [ ] Original-look renderer: place items with the original's fractions, anchors and justification (same section:
  main-menu rows centred with their top at 139 + 30k, the options restack, tabs at 170 / 320 / 470, Back at 454);
  the active options tab in the label (lo) font.
- [ ] Drop CJK in the original look (the bitmap `.fon` / `.bit` fonts are not specified): fall back to our own look
  for languages 9-11.
- [ ] Star map (the between-level level picker, not the planet view): the original's New Game (the solar system, one planet per level, the level strip along the bottom)
  in the original look; ours is a plain level page.
- [ ] Credits screen: none exists (the main menu leaves it out, ui-and-editor.md "Main menu"); at least our own
  credits and the CC0 asset attributions.
- [ ] Campaign progress (rev/levels.md "Campaign progress and the tutorial flag"): REACHED is set when the
  player leaves a won level, with branch rules for 16-21 (winning 15 reaches 16-19; 20 needs 16 and 17, 21 needs 18
  and 19); losing reaches the first level not won. Record flag 0x8 = fought, 0x200/0x400/0x800 = bonus
  objectives. F8/Shift+F8 load slots 9/10, F9 saves slot 9. Ours marks the next level on the win.

## Tutorial
ui-and-editor.md "Tutorial", rev/levels.md "The tutorial level".
- [ ] The first-run "play the Tutorial?" prompt and the stored option that stops it.
- [ ] Tutorial rule changes (same section, 23 readers; no movement-speed or sunlight change): guard post not
  buildable, game speed/quick save/status screen keys blocked, preachers scan every turn, red's mana held at
  1 000 000, conversions always succeed, no wildman respawn, the small lethal blast and the rest of the table.
  After the win, Space goes straight to the main menu with no progress change (ours already). The four window
  items the tutorial hides every frame are a no-op leftover (rev/ui.md "Planet view, dialog and panel
  details"): nothing to implement.
- [ ] Recheck in a game with an install that the hut steps advance now (`COUNT_BLUE_SHAPES` implemented: a plan
  placed -> message 34, then 40 / 36 / 37), and that the first stone head, woken by the totem next to it, is prayable
  by the shaman and teleports her (`GameMap::teleport_shaman`, worship.md "Gifts").
- [ ] `COUNT_BLUE_SHAPES` (rev/levels.md "Campaign progress and the tutorial flag"): tribe 0's building
  plans whose building object does not exist yet, any type and stage; matches ours once a plan's building is
  created.

## Saved games
- [ ] What is left (savegame.md "Not yet"): autosave every 64 turns (an option, as the original), scrolling past 12
  saves, deleting a save, asking before writing over one, multiplayer saves.

## Sandboxes
- [ ] Sandbox Worship: the generated (`--no-original`) totem stand-ins (`totems.rs`) are stacked blocks for the stone
  totem and a nodding block for the stone head, the same plain pillar for every other look (winged death, prayer,
  poles); give each look its own.
- [ ] More sandboxes as features come (combat...).
