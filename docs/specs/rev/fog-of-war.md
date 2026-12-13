# Fog of war

Part of the original engine analysis ([index](README.md)).

## Fog of war [exe]
Level flag 0x01 (levels 9 and 18 in the campaign; also the cheat menu's "Fog of war" item). It is a shroud of
*explored* land, not a line-of-sight fog: nothing is hidden again once seen, and nothing about what units can
see, target or attack depends on it.

**State.** One bit per map cell (map-cell flags `+0x0` bit `0x8`, "explored"), global, written only on behalf of
the local player (`0x89C6F0`): the AI tribes have none and need none. `load_level` zeroes the whole cell table, so
a fog level starts fully unexplored. The level's flag sets `level_flags` (0x895DA8) bit `0x2`; its apply callback
0x443910 then sets bit `0x4`, the "fog active" bit every reader below tests (also `0x96EAD2` bit 0x1). Bit `0x4`
stays clear when `0x89C665` bit `0x200` is set: the level loaders (`load_level2` 0x484A37, `next_level`
0x48597E, `savegame` 0x426F0B) set it while the level being played is one special level (number held at
`0x89A315`, played under the internal number 99, the one with its own `cpscr099.dat`/`cpatr099.dat`; it is
level 54 from `levlspc2.dat`, not the tutorial, see "The tutorial level"); the same bit also skips the per-turn
tribe-loss check (`main_loop_inner` 0x4EC78B).

Fogged units cannot be clicked: hover is found only for drawn sprites (`draw_polygons` tests each drawn
sprite's screen box against the cursor) and things on unexplored cells are never drawn, so no click-select,
right-click query or unit-targeted spell reaches them; a click lands on the ground point, so area spells still hit
them (inferred). Drag-box and group-key selection only ever take the issuing tribe's own people and occupied
vehicles, with no fog or visibility test, so fogged or invisible enemies cannot be selected that way ("Cheat
flags"). Level 54 is a pseudo-level, not a map (see "Level
header tribes, level 54 and level names").

All readers were enumerated (every test of `level_flags` bit 0x4 and of the cell's bit 0x8): rendering, the
minimap, tooltips, the reveal callers, building placement and the player's tree scans. None is in spotting,
targeting, combat, spell casting or the AI.

**Revealing.** `reveal(mode, cell)` (0x450610) marks cells explored; a cell newly marked also registers any tree
or wood pile on it with the player's tribe (below). Its shapes are rings from `data/MWSEARCH.DAT` (loaded at start,
0x49A5F0, iterated by 0x49A2F0/0x49A3F0): ring r = every cell offset whose distance from the centre is in
`[r, r+1)` (ring 0 = 1 cell, 1 = 8, 2 = 16, 3 = 20, 4 = 24, 5 = 40, ...). "Disc r" = rings 0..r, the cells
closer than r + 1 to the centre. Offsets wrap around the map like everything else.
```text
mode 1  explore the whole map  - only on losing in a multiplayer game (game_flags_1 bit 0x8, "Reservoir"); mode 0 unused
mode 2  disc 5 around a cell: 109 cells, 11 cells across (radius about 5.9 cells)
mode 5  disc 14: 697 cells, 29 across, without the per-cell texture refresh (the caller redraws)
mode 3  one cell (mode 4: the same without texture refresh)
```
Callers (fog active only):
```text
player person, each time it enters a new cell (person physics 0x4E6D00):
  look at its own cell and the 4 next cells straight ahead along its heading (+0x5D), 1 cell apart;
  if any of those 5 is unexplored: reveal disc 5 around its own cell
player boat or balloon: same rule (0x4E7FB0, 0x4E89A0)
player Angel of Death: every turn its own cell is unexplored, disc 5 (0x4DDB30)
a person newly converted / hypnotised into the player's tribe: the same look-ahead rule, at once (0x4D7FD0, 0x50EB00)
level start, the player's reincarnation site: disc 14 (RC intro 0x41C140), and disc 7 when the site's ground is
  set up with its "reveal" argument (0x44FF80 from the intro, and from 0x41986F)
Armageddon: every cell within 0x1600 (11 cells) of the arena centre (0x477D50)
effect 81 "reveal fog area" (class 7 type 0x51, init 0x50A4B1 -> effect state 66, 0x50AE80): disc 5 around each
  cell of the 3x3 block centred on it (about a 7-cell radius), then deletes itself the same turn; with fog off it
  only deletes itself
scenery 14 (portal), when created: the same 3x3 block of discs (0x4A67D0, scenery-type flag +0x16 bit 0x2)
```
Every unit has the same sight: no per-type radius (a watchtower's `DT_RADIUS` is the sentry alarm's, "Watchtower
sentry scan and alarm", unrelated to fog). Standing still or sitting in a building reveals nothing more. Since the
trigger only looks under the unit and straight ahead, a unit walking parallel to the edge of explored land
(unexplored cells only to its side) reveals nothing until its path points into them.

**Totems and other level hooks.** No building or scenery type reveals by itself except the portal. The hooks are
level data, effect-81 things. Those no trigger points at are created at level load, so their areas start
explored (level 9 has 20, level 18 has 16). Those a trigger points at are created when it fires, so praying at a
stone head (scenery 9, the totem) can uncover distant areas [files]: level 9 trigger 216, on the head at cell
(60, 68), followers praying 180 turns, reveals 4 areas; level 9 trigger 224, walk-in by 6 people at (123, 75),
reveals one; level 18 trigger 490 (type 2) reveals one. Other levels hold effect-81 things too, inert there.

**Drawing** (the viewer's screen only; the simulation is identical):
```text
terrain: each cell corner gets brightness factor 32 if its cell is explored, 0 if not, interpolated across the
  cell (landscape_texture_32/16 0x4BF860/0x4C0380) -> unexplored land is black, with a one-cell soft edge
objects: draw_units' per-cell object walk (0x46D0F0) skips unexplored cells: people, buildings, trees, effects
  and shots standing or flying over them are not drawn, whoever owns them
minimap / globe: unexplored cells in a flat dark colour, no unit dots on them (0x4207B2, 0x41D8BA, 0x4203D3)
animated sea polygons are not drawn while fog is active (draw_polygons 0x467899)
sky dims with the dark: each frame draw_units counts the explored cells it walks (0x87CA50, reset 0x46E12E);
  0x4A2EE5 then sets k = 16 if that count is over 50, else count * 16 / 50 (integer), and when k changes
  rescales the 16 sky colours (palette 112-127, saved at level start by 0x4A2920) to colour * k / 16 ->
  looking at mostly unexplored land darkens the sky, down to black with no explored cell in view
mouse-over an unexplored cell: lang00 0x349 (841) (0x4F1160)
an enemy unit's icon/health bar: hidden on unexplored cells (can_show_unit_icon 0x4F1280)
```
So an enemy firewarrior in the dark shooting at the player's people in the light is not drawn, and its fireball
appears as soon as it flies over an explored cell: the shroud hides objects by the cell under them, not by
owner. Nothing in spotting, targeting or combat reads the fog bit (no reader in the combat code): both sides
spot, auto-attack and shoot across it as without fog (not checked live for the player's own units attacking into
the dark).

**Gameplay effects** (the only ones found):
```text
building placement: an unexplored footprint cell is invalid for a human tribe (tribe +0xC1F != 1): reason bit
  0x40000000 in tribe +0x93D -> lang00 0x24E (590) (0x44EE50, message lookup 0x49A070)
trees: wood is found through "wood-search zones" (up to 120 records of 24 bytes at 0x93A7A0, created by
  0x4935C0 around a building or worker that needs wood - hut growth 0x4050C0, the fetch-wood work 0x496750 -
  each holding a linked list of the trees within its radius). For a zone of the player's tribe, the scans that
  fill it (0x493F10, 0x493FA0, 0x494360, 0x494490, 0x494D10, 0x495390) skip unexplored cells, and a tree or wood
  pile (scenery 1-6 and 11, scenery-type flag +0x14 bit 0x4) is added to those zones when its cell becomes
  explored (0x494F50): the player's braves do not go for wood they have not discovered; the AI's do
```
A multiplayer game (game_flags_1 bit 0x8, not a cheat flag: "Reservoir") bypasses the tree filter.
