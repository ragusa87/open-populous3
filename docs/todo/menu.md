# Menu and sandboxes backlog

Open work on the front-end menus, campaign flow, tutorial, saved games and sandboxes. Facts and traced behaviour:
[ui-and-editor.md](../specs/ui-and-editor.md) "Main menu" and "Tutorial", [savegame.md](../specs/savegame.md).
Priority tier: 4 (see [TODO.md](../../TODO.md)). Tick/remove an item in the commit that does it; add what you leave
undone.

## Menus
- [ ] Menu behaviour leftovers (pop3-rev-analysis.md "Front-end menus", logic part): Tab cycling list boxes, sliders
  (ours steps volumes by 10 %), the attract-mode demo after 3 idle minutes once replays exist.
- [ ] Original menu look with the original files (pop3-rev-analysis.md "Front-end menus", look part; ours keeps its
  own without them): the `data/fenew` background and palette tables, the state fonts (idle olive, highlighted near
  white, labels gold, titles), text and logo shadows cast from the cursor as a light (offset 1/32 of the distance
  per glyph), the spark-glow cursor, see-through boxes and sliders; no sound in the menus (ours plays 0x6A on a
  click, sound.md).
- [ ] Star map: the original's New Game (the solar system, one planet per level, the level strip along the bottom)
  in the original look; ours is a plain level page.
- [ ] Credits screen: none exists (the main menu leaves it out, ui-and-editor.md "Main menu"); at least our own
  credits and the CC0 asset attributions.
- [ ] [spec] Campaign progress leftovers (savegame.md "Campaign progress"): what marks level N+1 reached in the
  original (ours: the win), the 88-byte header, the other record bytes and flag bits; then the original's own named
  saves (`SAVGAMnn`, n > 0), if ever read.

## Tutorial
ui-and-editor.md "Tutorial", pop3-rev-analysis.md "The tutorial level".
- [ ] The first-run "play the Tutorial?" prompt and the stored option that stops it.
- [ ] [spec] The tutorial mode's own rule changes (not traced), and the original's screen after a tutorial win (ours:
  back to the main menu, no progress change).
- [ ] The tutorial opens in the planet view, switched to instantly (no zoom-out animation), yaw 0, centred on the
  start focus; Restart Level too. Waits on the planet view ([ui.md](ui.md) "Minimap and planet view"); our aerial
  view is the stand-in, so `IS_PLAYER_IN_WORLD_VIEW` reads "not" at the start, while the second step waits for the
  player to leave it.
- [ ] Recheck in a game with an install that the hut steps advance now (`COUNT_BLUE_SHAPES` implemented: a plan
  placed -> message 34, then 40 / 36 / 37), and that the first stone head, woken by the totem next to it, is prayable
  by the shaman and teleports her (`GameMap::teleport_shaman`, worship.md "Gifts").
- [ ] [spec] What the original counts as a "shape" for `COUNT_BLUE_SHAPES` (ours: blue's plans not built yet, a
  blueprint or under construction [guess], ai-scripts.md).

## Saved games
- [ ] What is left (savegame.md "Not yet"): autosave every 64 turns (an option, as the original), scrolling past 12
  saves, deleting a save, asking before writing over one, multiplayer saves.

## Sandboxes
- [ ] Sandbox Worship: the generated (`--no-original`) totem stand-ins (`totems.rs`) are stacked blocks for the stone
  totem and a nodding block for the stone head, the same plain pillar for every other look (winged death, prayer,
  poles); give each look its own.
- [ ] More sandboxes as features come (combat...).
