# Original 3D objects (Populous: The Beginning)

Reverse-engineered from the files; `pop3_format::objects`, example `objects_info <objects dir> [bank]`.
Read-only, never shipped (see assets.md).

## Banks: `objects/objs0-N.dat`, `pnts0-N.dat`, `facs0-N.dat`
The level header byte 97 (`ObjectsBankNum`, see level-format.md) picks the bank:
- 0 in 34 shipped levels;
- 6 in levels 3, 5, 16, 22 and 2120;
- 7 in 2110;
- 2 in 2127.

The exe loads bank 2 when this byte is 0 (rev/angel-of-death.md "Angel of Death flight pose, wing beat and dive"):
bank 0 is never loaded in a game, so ids the exe hard-codes are bank-2 ids (bank 0 index − 38 for 100-182).

The ALACN world editor offers banks 0 and 2-7, and ties the bank to a tree style. Its previews:
- 0, 2, 7: cone pine and weeping trees;
- 3: twisted "bonsai";
- 4: mushroom-shaped;
- 5: thin and tall;
- 6: round, tall cone, palm.

The client loads only bank 0 for now (`original_models.rs`). File names mix case (`OBJS0-0.DAT`, `objs0-1.dat`):
match case-insensitively.

### Bank layouts (compared by identical points and faces, verified)
| Bank | Objects | Layout |
|---|---|---|
| 0 | 194 | the one catalogued below |
| 1 | 51 | fragments of bank 0 (winged death, trees, stones) |
| 2-7 | 158 each | **one common layout, different from bank 0**; the banks differ only in their trees (objects 13-18), and bank 7 has 0-5 empty |
| 8 | 170 | older set, mostly unmatched (its 13 is bank 0's 16) |

Banks 2-7 index -> bank 0 index:

| Banks 2-7 | Bank 0 |
|---|---|
| 0-5 | 7-12 (winged death) |
| 7-11 | 0-4 (camp fire, totems) |
| 13-18 | trees, see below |
| 19-21 | 19-21 |
| 30-32 | 30-32 |
| 39-44 | 75-80 |
| 45-47 | 82-84 (stone head) |
| 51, 52 | 90, 89 |
| 53-56 | 91-94 |
| 62-144 | **100-182 (+38)**: winged death back/wings, buildings 117-144, villager huts 145-180, boat 181, airship 182 |
| 149-155 | 187-193 (totem poles, pyramid of knowledge and doors) |
| 156 | 94 (prison) |
| 157 | 19 |

Empty in banks 2-7: 6, 12, 22-29, 33-38, 48-50, 57-61, 145-148.

**Trees of scenery models 1-6**:
- **Banks 2-7**: objects 13-18, where **16-18 are copies of 13-15** (tree 4 = 1, 5 = 2, 6 = 3).
- **Bank 0's 60-71 are the trees of banks 3-6**, three per bank:

  | Bank | Its 13-15 (and 16-18) = bank 0 objects |
  |---|---|
  | 2, 7 | 13, 14, 15 |
  | 3 | 60, 61, 62 |
  | 4 | 63, 64, 65 |
  | 5 | 66, 67, 68 |
  | 6 | 69, 70, 71 |

- **Bank 0** itself: 13-15 like banks 2 and 7, 17-18 copies of 14-15, but 16 is a different pine.

So the tree look follows the object bank, not the landscape theme. Which file the game loads for a bank-N level,
and how it indexes it, is not verified (it needs the game). A hint from the exe: vehicles set their object index
to 143 (boat) and 144 (balloon), the banks 2-7 numbering of bank 0's 181 / 182 (rev/vehicles.md "Vehicles"),
so the loaded object table uses the banks 2-7 layout.

**Decision: we stay on bank 0.** Every catalogued object (buildings, the reincarnation stone, vehicles, totems,
totem poles, the knowledge pyramid, the prison, the winged death) is looked up by a fixed name/kind
(`pop3_format::catalog`'s named constants), never by a raw bank-numbered index read off a level `Thing` - so
which bank a level's header declares makes no difference to anything except trees, which already pick their 3
models from bank 0 via `tree_object_in_bank` (`crates/pop3-format/src/catalog.rs`, threaded from the header's
own object-bank byte, `crates/game-client/src/nature.rs`). This is a practical default given the current
architecture (every other consumer would need no change even if loading per-bank files became possible), not a
settled trace - the "not verified against the game" caveat above still stands.

### Records
`objs` record, 54 bytes, little endian:

| Off | Type | Content |
|---|---|---|
| 0 | u16 | flags (0x80: morph base, set at load from the morph file, below) |
| 2 | u16 | face count |
| 4 | u16 | point count |
| 6 | i8 | draw-order bias of all its faces (with face byte 58) |
| 7 | u8 | animation record index (morph record of a morph base, set at load) |
| 8 | | unknown |
| 12 | u32 | drawing scale: a point is `scale / 65536` cells on each axis (160 for most buildings, 150 for the pyramid, rev/camera.md "Model size") |
| 16, 20 | i32 | faces `[start, end)`, **1-based** into `facs` |
| 24, 28 | i32 | points `[start, end)`, **1-based** into `pnts` |
| 32 | 6 x i16 | bounding box min xyz / max xyz, the points × `scale / 128` (world units) |
| 44 | 4 x u8 | a building's `objects/shapes.dat` record for each facing (quarter turns 0-3; rev/buildings.md "Shape records: anchor, origin, points (objects/shapes.dat)") |
| 48..54 | | unknown |

`objects/shapes.dat` (`pop3_format::shapes`): 64 records of 48 bytes, one per building shape and facing, in world
axes (no rotation), then the footprint masks; 4604 bytes shipped (rev/buildings.md "Shape records: anchor, origin,
points (objects/shapes.dat)" [exe, files]): +0 width, +1 height (cells), +2/+3 origin (half cells from the grid's
corner, its lowest x and z, to the anchor), +4/+5 the walk-in point and +6/+7 the door point (64-unit steps from that
corner), +8 six unknown triples, +0x1A six fire points of 3 bytes (x, flame multiplier, z; 32-unit steps from the
corner; all three 0: none), +0x2C the u32 offset of its mask into the bytes after the records (one byte a cell: 0x1
footprint, 0x4 ring; not read by us).

`pnts`: 6 bytes, `i16` x, y, z. **y is up**, 0 = ground; units are `65536 / scale` per cell (the record's scale
at offset 12: 410 per cell at 160, 437 at 150), not 512.

Morph animation (`pop3_format::morph`): `objects/morph0-N.dat`, same bank number, 25 records of 368 bytes, little endian (unused
records: base −1, count 0):

| Off | Type | Content |
|---|---|---|
| 0 | i32 | base object (textured; its faces are drawn, its points replaced) |
| 4 | i32 | key frame count n (at most 20) |
| 8 | 20 × i32 | key frame objects (untextured, same points in the same order as the base) |
| 88 | 20 × i32 | step count from key i to key i + 1 (the last loops to key 0) |
| 168 | 20 × 10 bytes | segments (from, to, steps + 1, first frame, last frame: u16 each); stale in banks 2-7, the exe rebuilds them at load from the two lists |

Shipped records: the winged death (bank 0: base 100 keys 101-106, base 107 keys 108-113, 6 keys of 1 step;
base 7 keys 8-11, steps 1, 1, 1, 6), the totem rocks (base 1 keys 2-4), and pairs of 8-step back-and-forth
frames (82-84, 94-96, 97-99, 184-186, 187-189); the pyramid of knowledge (base 190, keys 191-193) has its count
but empty segments in bank 0. Lists use each bank's own ids. How a morph plays: rev/angel-of-death.md "Angel of
Death flight pose, wing beat and dive".

`objects/aniob0-N.dat` (250 bytes, the same in every bank): read by the exe as 25 records of 8 object ids and a
frame count byte; as shipped it holds two zero-terminated lists (107 107 102 103 104 105 106 100 and 107 107
108 109 110 111 112 100) that do not line up with those records, so every count reads 0. Not used by the angel.

`facs` record, 60 bytes:

| Off | Type | Content |
|---|---|---|
| 0 | u16 | not a colour: the face's normal code, written by the exe every frame from 48..55 (in the file, one of those four codes) |
| 2 | u16 | atlas tile, `0xffff` = untextured |
| 6 | u8 | point count (3 or 4; others skipped) |
| 7 | u8 | flags: `0x20` = blended (`FACE_ALPHA`, see below); 0, 3, 6, 7 elsewhere, meaning unknown |
| 8 | 4 x (i32 u, i32 v) | texel inside the tile, 16.16 fixed point, 0..32 |
| 40 | 4 x u16 | point indices, 0-based within the object |
| 48 | 4 x u16 | the face's normal, a 10-bit code (`pitch_step * 32 + yaw_step`, 64ths of a turn), one per heading quarter: the light (rev/camera.md "Object face shading") |
| 56 | u16 | unknown, not read by the shading |
| 58 | i8 | draw-order bias, added to the object's byte 6 and subtracted from the face's depth bucket (rev/camera.md "Object face shading") |
| 59 | u8 | construction stages: bit `s` (0-3) = drawn at stage `s`, bit `4 + s` = drawn as plain wood (tile 250) at that stage; 0 = only once built (rev/buildings.md "Drawing a building by stage") |

Faces are one-sided: a face is seen only from its front, where its points turn counter-clockwise (x, y up, z
right-handed: the normal is `(p1 - p0) x (p2 - p0)`); from behind it is not drawn. A surface seen from both
sides is two faces back to back with opposite windings (fences, flame boards). Seen from behind, inner faces
show through openings: the boat huts' (121-124) inner roof and walls sample the black quarter of tile 160
(index 184) and face inwards, so from the jetty side, drawn from both sides, they looked like a black wedge
under the roof. Flags `3` (no `0x4`) only appear on the boat huts' inner faces, the vault of knowledge (190-193)
and the winged death (100, 107, 181): they are not what hides those faces.

The client now follows this one-sided rule everywhere original objects are drawn: buildings (`buildings.rs`) and
totems (`totems.rs`) first, trees (`nature.rs`), camp fire logs (`campfire.rs`) and the reincarnation site stones
(`sites.rs`) culling their back faces too since (`cull_mode: Some(Face::Back)`, the three materials that
previously overrode it to always-both-sides with no stated reason). **Not independently verified by screenshot
in this session**: the fix follows the already-proven-correct buildings/totems pattern exactly, but confirming no
object's own `facs` data is missing a genuine back-to-back pair (which would show up as a new hole from some
angle) needs rendering with the real original files, not available in every environment - a `just shot`/`just
video` pass at varied `YAW`/`PITCH`/`AERIAL` over a tree cluster, a camp fire and a reincarnation site, with an
install present, is the remaining check.

### Shading
The original (rev/camera.md "Object face shading"): one flat shade per face, from the face's own normal
(`facs` bytes 48..55, a 10-bit pitch/yaw code per heading quarter) against a sun fixed in the world, not the view:
`shade = ShadeStart + ShadeRange * max(0, n . (1,1,1)/√3)`, with the level's `ShadeStart`/`ShadeRange`
(level-format.md "Sunlight": 28/15, so 28 turned away, 36 a roof, 42 facing the sun). Below 32 the face is its
texture × `shade * 8 / 255` (88 % at 28, never darker); from 32 full texture colour (the exe also computes an orange specular, but never
draws it). The sun is on the terrain's side, +x and +z. Then distance: from 12.4 cells in front of the camera the shade drops one
step per cell (13 at the focus point: 47 % / 72 % / 91 %). No ambient, no PBR falloff, no shadows. The hovered
enemy/neutral thing or vehicle is drawn flat grey 200 (or white), unlit. Face word 0 is not a colour (see above);
`Face::colour` only matters for untextured faces, which are animation frames never drawn.

Ours, in both modes (`object_light.rs`, `object_light.wesl`): the same rule per fragment, in place of Bevy's lamps,
on every material that is not `unlit` (the level's two numbers: `GameMap::face_light`). The face's normal comes from its
drawn points, so our smooth-shaded models look faceted too. Two choices of ours: shades between whole ones are kept
instead of rounded down, so no band shows across a face; and the darkening is placed from the focus, not from the camera,
the two being the same at the original's fixed distance. The hovered model is covered 35 % by the original's flat grey 200 (`object_light::FLAT`,
`hover::draw_flat`), its own lit colours showing through [ours, the user's choice: the opaque grey looked too white]; what
picks white instead in the original is not known.

### Blended faces (flames)
The 144 faces with flag `0x20` all use tile 92, and only they do: the flame boards of the camp fires (0, 12),
the prayer huts (133-136), the firewarrior training huts (137-140) and the vault of knowledge (190-193, the
morph base and its key frames; earlier read as guard posts: the guard post is the camp fire, object 0, see
rev/orders.md "Guard posts (the camp fire)"). The flames are
not separate objects nor sprites: they are ordinary quads of the object, drawn as boards, flagged blended and
textured with tile 92 of the theme's `bl320` atlas (the tile is the same in every tribe's version).
Tile 92 holds alpha pixels like the blended `hfx0-0.dat` sprites (sprites.md): `tint << 4 | strength` through the
theme's `al0-X.dat`. The flame uses tints 0 (red), 1 (orange), 2 (white-hot) and 5 (yellow); the board around it
is index 0 (nothing) and 1-3 (tint 0, strength 1-3: barely visible). Drawn with the palette it looks like a brown
board. The game animates the camp fire's flame (how is not known: the tile has no neighbouring frames).

Every board is two faces back to back (one per side, opposite windings), so a flame is seen from both sides.
How each object lays them out (bank 0, measured):
- Camp fire (0, 12): 8 faces, a cross of 4 half boards from the centre (80 x 160 units each, along +x, -x, +z,
  -z), each showing half the tile (u 0-15 or 16-31): together two crossed boards showing the whole flame.
- Firewarrior training hut (137-140): 8 faces, 2 torches on its -z side (x = ±213, z = -670), each two
  crossed diagonal boards showing the whole tile (u, v 0-31), about 230 units wide, from y 432 to 691.
- Prayer hut (133-136): 16 faces, 4 torches at its corners (x = ±475, z = ±280), the same crossed whole-tile
  boards, y 373 to 567 (370 to 534 in the yellow and green versions).
- Vault of knowledge (190-193): not measured; always drawn with the vault (nothing lights or unlights them).

Drawn (client `flame.rs`): `original_models::solid_part` leaves the blended faces out of the object, `flame_mesh`
draws them alone, each face sampling tile 92 as its own picture (its UVs within the tile), turned into RGBA through
the alpha table with the board left out, and animated (buildings.md "Camp fire", "On screen").

## Atlas: `data/bl320-X.dat` (theme char X, upper case on disk)
256 x 1024 palette indices (theme `pal0-X.dat`): 8 x 32 tiles of 32x32, tile `i` at
`(i % 8 * 32, i / 8 * 32)` (same as PopResourceEditor). Tribe-coloured variants (blue, red, yellow, green)
sit side by side.
- 35 of the 36 files are byte-identical, only `BL320-G` differs: the theme look comes from the palette.
- 83 248 texels use indices < 128, i.e. theme land colours (0..111, none in the sky range): draw the atlas
  with the level's theme palette, never a fixed one.
- `BL160-0..2.DAT` (45 056 B) also exist, not analysed (low-res atlas?).

## Identified objects (bank 0)
Identified by hand from the mapping page; encoded in `pop3_format::catalog`.

| Objects | What |
|---|---|
| 0 | camp fire: a cross of 4 dark logs (tile 137) and two crossed flame boards (blended, tile 92), 0.3 cell wide and high; 12 is the same with logs of tile 136, a third of it index 0 (see-through), use unknown |
| 1 | totem; 2, 4 untextured copies; 3 animation frame (rotating rocks): see "Totem rocks" |
| 7, 100, 107 | "mort ailée" (winged death, the Angel of Death): front; 100 the wing-beating pose, 107 the gliding pose (wings swept back); 8-11, 101-106, 108-116 untextured morph key frames (101-106 of 100, 108-113 of 107, 114-116 the transition between them) |
| 19, 21 | totem of the winged death, and the bird perched on it |
| 20 | stone prayer totem |
| 30 | reincarnation site stone (tribe-coloured) |
| 31, 32 | book, shield |
| 13-18 | trees of scenery models 1-6 (`catalog::tree_object`): 13 cone pine, 14 weeping tree, 15 big weeping tree, 16 pine, 17-18 copies of 14-15 (level 19 confirmed 1 = cone pine, 2 = weeping tree) |
| 60-71 | trees, 0.9-1.8 cells tall: twisted bonsai-like (60-65), thin, round, tall cone, palm (71, fronds a cut-out texture); the trees of object banks 3-6 (see above); drawn for generated maps' tree types 6-17 |
| 82 | stone head; 83, 84 untextured |
| 94 | prison (shaman locked until freed, some levels) |
| 117-120 | drum tower, blue / red / yellow / green |
| 121-124 | boat hut, per tribe |
| 125-128 | airship hut, per tribe |
| 129-132 | spy hut, per tribe |
| 133-136 | prayer hut, per tribe |
| 137-140 | firewarrior training hut, per tribe |
| 141-144 | warrior training hut, per tribe |
| 145-180 | villager huts: 3 styles x 4 tribes x 3 sizes, `145 + style*12 + tribe*3 + size-1` |
| 181, 182 | boat (blue), airship (balloon) |
| 187, 188, 189 | totem poles |
| 191 | pyramid of knowledge (unlocks a spell or building); 192, 193 door animation frames |

Totem rocks (objects 1 and 3, measured): a stack of square rock slabs around the vertical axis through the
origin, each a ring of 4 points: rings at heights 0, 160, 321, 509 and 670, an apex at 858; points 21-36 are
each slab's bottom ring (just inside the ring of the slab under it). Object 3 holds the same points with every
slab above the base turned about 20° about that axis (and a different face list, 52 faces against 29). In object 1
each slab's bottom ring stands about 20° off the ring under it (radius 196 against 212 at height 160): the layers
are out of line on purpose. Object 3 turns them back into line: its rings at 160 have the same radius (212 and
214) and angle. So object 1 is the totem before, object 3 after its rocks line up (worship.md).

Pyramid of knowledge frames (191-193, measured): the same 107 faces and 116 points in the same order, so one
frame turns into another by moving points (heights also differ by 1-3 units everywhere: export noise). Two
parts move:
- The door (points 76-83, front face tile 182, on the -z side): down, closing the doorway, in 192 and 193
  (y -9 to 473); in 191 slid up along the sloped face by (0, +479, +88), the doorway open.
- The top (points 68-71, 100-115, four petals round the apex, tiles 190 and 221): spread (about ±150 units) in
  191 and 192, folded into a point in 193.
So 192 = door closed, 191 = door open, 193 = door closed and top folded (guessed: the spent pyramid). The game
draws 191 today (door open).

Unidentified: 75-81 (stone pillars, standing stones, arch), 89-93,
190 (looks like the pyramid of knowledge).

### Unplaced buildings and leftover objects
The level editor cannot place reconversion (9), wall piece (10), gate (11), curr OE slot (12) nor guard post (17),
and no level has one: nothing ties them to an object, they use the generated building kit (buildings.md); only
slot 12 keeps the stand-in box. Bank 0 and the old bank 8 were
looked through (thumbnails from `tools/model_mapping.py`'s renderer, which shows them from below), and checked by
someone who knows the game; none of them is needed:
- Bank 0 91 (92, 93 untextured copies, = bank 8's 70-72), a pit with a ring and a wooden frame with a lever: used
  by the game when it draws a building under construction. Not used: our wooden structure (buildings.md) is
  kept instead.
- Bank 0 89: the spy hut, untextured. Bank 0 90: a wind propeller (windmill sail).
- Bank 8 133: a water tower on four stilts; no known use. Bank 8 25: probably a piece of wood.
- Bank 8 84: a stone arch with a portal in it (like an arc de triomphe).
- Bank 8 101: a jail (old prison). Bank 8 139: a training hut (probably warriors); 140 and 141 training huts too,
  yellow and blue.
- Bank 8 100 (and the sets 106, 112, 118, 124 after it): parts of a pyramid of knowledge, probably for its
  animation.
- Bank 8 also holds older versions of known objects: huts in fenced yards in three sizes (130-132, 144-146, 162),
  drum tower (30 = bank 0's 117), balloon (38), boat and airship huts (42, 43), pyramids of knowledge (73-75),
  stone heads (1-5, 21-24), trees, and a winged creature (151-157, 169).

Atlas texels of palette index 0 are see-through in the game (e.g. the palm's fronds): `atlas_rgba` gives them
alpha 0 and materials that need it cut them out (`AlphaMode::Mask`, trees); flat palette colours stay opaque.
38 579 texels are 0, none are 255; PopResourceEditor also takes the last texel's index (0) as the key.

### Tribe colours
Objects are stored in blue. Tribe-coloured atlas tiles have their red, yellow and green versions right after
them (`tile + tribe`). Blue tiles found by diffing the tribe series face by face:
16, 24, 32, 40, 44, 104, 112, 154, 186, 226, plus 194 (site stone glyph). A few faces differ otherwise
(e.g. 214 -> 25..27), ignored for now.

## Mapping tool
`just model-mapping` writes `target/model-mapping.html`: every bank 0 model as a textured thumbnail with a
select of game items (prefilled with guesses, each item usable once). The JSON it outputs is the input for the
(kind, model) -> object table. The page embeds original art: never commit or publish it.
