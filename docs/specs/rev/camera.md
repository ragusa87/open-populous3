# Camera and landscape projection

Part of the original engine analysis ([index](README.md)).

## Landscape projection [exe, measured]
(Exact exe addresses for every function/field named below: pop3-rev `docs/functions.tsv` and `docs/camera.md` -
kept out of this file by the clean-room boundary (AGENTS.md); this is the behavioural spec, pop3-rev is the
reverse-engineering reference.)

The landscape is drawn as a grid of vertices around the camera (±55 cells), built in 220 strips. Render units are
world units / 2, so **256 per cell**; a vertex stores its camera-relative x, z and the cell height unscaled
(0..1024).

Each vertex is then projected:
```text
(x', y', z') = M · (x, height, z) >> 14             # camera rotation, 14-bit fixed point
y'  -= ((2x')² + (2z')²) · K >> 32                    # the planet bend
z'  += D                                             # camera distance
screen = (x', y') · (1 << (S + 16)) / z'             # S = perspective shift, then a per-axis screen scale
```

| Value | Default / measured | Meaning |
|---|---|---|
| K | 46 000, constant at the idle zoom level | bend: drop = `4 d² K / 2³²` render units = **0.01097 × d² cells** (d in cells) |
| D | 6500 | camera distance: 6500 render units (25.4 cells) behind the focus |
| S | 11 | perspective shift |
| Q | 40 786, idle default | **a later session**: the per-axis screen-scale/focal-length factor this section used to leave as "not checked" - see below |
| M | pure rotation (column norms 16 384) | yaw follows the player; pitch sits at ~20.4° (cos 15 357/16 384, sin 5709/16 384) only at the **idle zoom level** - confirmed live (pop3-rev `docs/camera.md` "Manual zoom is a pitch+bend orbit") to vary continuously with manual zoom input too, from ~-10.5° (zoomed furthest in) down to ~-88.6° (the whole-planet globe view), not just during AI-script flybys - see "Camera flyby state" below |

- The bend is measured in view space (the camera's horizontal and depth axes after rotation), not around the
  focus point on the ground; with a 20° pitch the two are close.
- Examples: 1.1 cells of drop at 10 cells, 4.4 at 20, 33 at the 55-cell edge of the grid.
- Heights share the horizontal scale (the matrix is a pure rotation), so the highest ground (1024) is **4 cells**
  above the sea.
- **The camera pivots on sea level, not on the ground under the focus.** A vertex's height goes into the rotation
  raw: only x and z are made camera-relative, and nothing subtracts the focus cell's height, before or after the
  rotation. So the eye stays at a fixed `D · sin(pitch)` above the sea (idle: 6500 · 5709/16384 = 2265 render
  units, 8.8 cells), however high the ground is under the focus. Panning over a hill never moves the camera up or
  down: the hill rises towards the eye and shows above the screen centre (the centre is the sea-level point under
  the focus). The eye still clears the highest ground (4 cells) at every zoom level: 4.6 cells when fully zoomed in.
- **The per-axis screen scale, SOLVED a later session** (full derivation: pop3-rev `docs/functions.tsv`'s
  `0x46de00`/`coord_pnts_global_convert` row, `docs/camera.md` "The per-axis screen scale SOLVED"): past the
  `screen = (x',y')*2^(S+16)/z'` step above, each axis multiplies by a shared factor `Q` (read live off the
  active tribe's own record) with a per-axis integer/float split (`shiftA`/`shiftB`, chosen from video-mode
  flags) that **algebraically cancels out of the final result** - confirmed both symbolically and by hand-computing
  a worked example. So the screen really does scale both axes alike, exactly as this section used to assume
  without checking: `focal_px = Q · 2^(S-16)` (one real number, pixels, same for X and Y), then
  `screen_x = origin_x + focal_px·x'/z'`, `screen_y = origin_y - focal_px·y'/z'` (Y subtracted, screen-down vs
  math-up). At idle (`Q=40786`, `S=11`): `focal_px ≈ 1274.6`. `origin_x`/`origin_y` = screen center, computed as
  `render_block[+0x2a or +0x2c] + screen_width_or_height/2` - live-confirmed exact for Y, off by a constant
  ~50px for X (doesn't affect `focal_px` either way). **Resolved statically** (pop3-rev
  `docs/for-open-populous.md` §17, `docs/camera.md` "Screen origin ... asymmetry SOLVED"): the halved terms are
  the 3D viewport's size, not the screen's (`0x417270`):
  ```text
  panel_px  = 0 when the side panel is hidden (0x89C661 bit 0x4), else the panel's width (0x44BB80: a per-
              resolution fraction of the screen width, Q16, or 128 when no row matches; cached at 0x59CD7C)
  margin    = byte 0x89C6C3 (0..32), set by other view commands
  view_w    = SCREEN_WIDTH  - panel_px - margin*16      (render_block +0x26)
  view_h    = SCREEN_HEIGHT            - margin*16      (render_block +0x28)
  clip left = panel_px + margin*8, clip top = margin*8  (+0x22, +0x24)
  origin_x  = render_block +0x2A + view_w / 2;  origin_y = render_block +0x2C + view_h / 2   (0x46DE00)
  ```
  So the view is centred in the part of the screen right of the panel, and vertically on the full height: the
  X shift is half the panel's width: the panel is 100/640 of the screen wide (rev/ui.md "Side panel"), 100 px at
  640x480, so 50 px, the measured offset (live `origin_x` 270 = 100 + 340/2; one read of 0x59CD7C would confirm
  the table's value). Not a projection quirk: a renderer that draws the 3D view beside a side panel centres it
  the same way.
- **`Q` is itself one of the flyby `ZOOM` channel's blended fields** - see "The AI-script zoom channel" below;
  "zoom" changes effective FOV, not just pitch+bend.
- K can change: a camera-preset blend mechanism (two variants - a multi-frame ease and a single-step blend, see
  the AI-script `ZOOM` channel below) reshapes K and a few other render parameters towards a target preset.
  During normal play it stayed at 46 000 on three levels (including levels 3 and 24) while rotating, and while
  idle: it is not a per-level setting. **Correction, a later session**: it does change while actually zooming
  (an earlier pass through this measurement apparently never exercised live zoom input) - live-confirmed (pop3-rev
  `docs/camera.md`) that `K` and pitch move together, continuously and reversibly, across the entire manual zoom
  range (idle 46 000/-20.4° down to 0/-88.6° at the whole-planet globe view, and up to 58 800/-10.5° zoomed in
  past idle), while **`D` (camera distance) and `S` never move at all** - manual zoom is a pitch+bend orbit
  around a constant-radius arc, not a distance dolly, the same architecture already traced for the AI-script
  flyby's own `ZOOM` channel below.
- Defaults are set once by a render-block-defaults function and a draw-state-defaults function, then copied into
  the live draw state every frame by a dedicated copy function.
- M decoded in full (column order `M00 M01 M02 / M10 M11 M12 / M20 M21 M22`):
  `M00=cosY, M02=sinY, M10=sinP·sinY, M11=cosP, M12=-sinP·cosY, M20=-cosP·sinY, M21=sinP, M22=cosP·cosY` - so
  `yaw = atan2(M02, M00)` and `pitch = asin(M21/16384)` read straight off the matrix, live, every frame.

### Model size: the per-object scale [exe]
Every 3D model (buildings, huts, vehicles, the pyramid, trees, scenery) is drawn at its own scale, the u32 at
offset 12 of its `objs` record (objects.md "Records"):
```text
scale = the object's own scale, or the thing's per-instance override when it has one
v = point * scale / 256                          # all three axes, in render units
v = rotate(v)                                    # heading, plus pitch/bank for things that have them
map x, z = thing x, z + 2 * v.x, 2 * v.z         # render units are map units / 2
height   = ground (or thing height) + v.y        # terrain height units, unscaled
```
Render units are 256 a cell on every axis (horizontal = map / 2, vertical = terrain height units), so a model
point is `scale / 65536` cells, the same on all three axes.
- Bank-2 scales: 160 for nearly every building, hut, vehicle and the prison; 150 for the pyramid of knowledge and
  its door models; trees and small scenery have their own (12 to 300).
- At 160 a model is 1.25 × (point / 512 cells); at 150, 1.17 ×. The file's own bounding box (offset 32) is the
  points already multiplied by `scale / 128`, the "about 1.25×" objects.md noted.
- The pyramid of knowledge (points 1746 high, ±536 wide): 1023 high (4.0 cells), 2.45 cells across in x and 2.54 in z.
- A building on a cell whose flag 0x2 is set takes the ground height under each vertex, otherwise the thing's height.

### Object face shading: a fixed sun, one shade per face [exe]
Every face of a 3D model (buildings, huts, vehicles, scenery models) gets ONE brightness, flat over the face,
from its normal against a sun fixed in the world. Nothing follows the camera; no face is ever dark.

**The face's normal is stored in the file, as a 10-bit code, once per quarter turn.** `facs` bytes 48..55 (offset
0x30) are four u16 codes, one per heading quarter (bytes 56..57, a fifth u16, are read by no model renderer).
A code packs two angles of 64 steps of the 2048-step circle (11.25°):
```text
code  = pitch_step * 32 + yaw_step              # 0..1023; pitch_step, yaw_step 0..31
yaw   = yaw_step * 64,  pitch = pitch_step * 64 # 2048 = a full turn
dir   = (cos pitch * sin yaw,  sin pitch,  cos pitch * cos yaw)   # (A, B, C), B = up
```
Checked on every bank-0 face against the normal of its own points ((p1 - p0) x (p2 - p0), objects.md "Records"):
code 0 gives `A = n.z, B = n.y, C = n.x` (94 % of faces within the 11° quantisation; the rest are the winged
death's morphed frames and faces flagged dynamic, below), and codes 1-3 are the same normal turned by 1, 2, 3
quarter turns. The exe never computes them at load: they come straight from the file.

Per frame, before drawing, each face picks its code (written over the face's word 0, which is therefore not a
colour - see "Impact"):
```text
if face word 4 bit 0:            code = encode(normal of the face's points, already rotated into the world)
else:                            code = face.codes[heading / 512]          # heading 0..2047, the thing's angle
```
Bit 0 of word 4 is set on the trees (bank-0 objects 14 and 17 seen), whose points move.

**Shade table** (`sunlight_init_2`, rebuilt at level load and whenever the sun or the sunlight block change):
```text
for code in 0..1023:
    (A, B, C) = dir(code)                       # unit vector, x 256
    dot = sunZ*A + sunBase*B + sunX*C            # sunX = sunZ = sunBase = 147 in play ("Terrain land colour")
    shade[code] = ShadeStart + (ShadeRange * max(dot, 0)) / 65536
```
With the fixed 147s the sun is the direction (A, B, C) = (1, 1, 1) / √3: in a model's own axes at heading 0,
up and towards +x and +z. That is the terrain's sun side too: at heading 0 a model's x and z are the map's x and z,
and the ground's bright slopes are those facing +x and +z (rev/terrain.md "Terrain land colour"). The model turns with its building, the sun does not: the light is fixed in the world.
With the level's ShadeStart 28 and ShadeRange 15 (both levels measured; the level load reads its 3-byte sunlight
block, then rebuilds the table):

| Face normal | dot / 65536 | shade |
|---|---|---|
| facing the sun exactly | 0.99 | 42 |
| straight up, or a wall facing +x or +z | 0.57 | 36 |
| a wall facing between +x and +z | 0.81 | 40 |
| turned away from the sun (any, down included) | 0 (clamped) | 28 |

A second 1024 table (`ShadeStart + ShadeRange * max(0, -B * 200 * 256) / 65536`: lit only from BELOW, up to
+11) is used instead by one model path, draw class 0x1C (`render_object_with_faces`), which only the island and
the bridge scenery (5/15, 5/16, scenery table draw class 0x1C) use: for their faces whose byte 59 bit 0 is set or
whose object has flag 0x2 (the stage bits of byte 59 only mean something to the construction renderer).

**Depth darkening**, then **shade to colour** (all three vertices of a face get the face's shade; Direct3D vertex
colours). `depth` is the face's first point in camera space, measured from the focus point (0 at the focus,
negative towards the camera, which sits at -6500, `D` of "Landscape projection"; 256 units a cell):
```text
if depth > -3328:  shade = max(1, shade - (depth + 3328) / 256)  # from 12.4 cells in front of the camera on
if shade < 32:     diffuse = grey(shade * 8),  specular = 0       # 28 -> 224 (88 %), 15 -> 120 (47 %)
else:              diffuse = white (255),       specular = 0       # an orange one is computed, never drawn: below
```
The darkening is 13 shades at the focus point and one more per cell beyond it, so the same building is drawn:

| Face | near the bottom of the screen (no darkening) | at the focus point (-13) | 8 cells beyond (-21) |
|---|---|---|---|
| turned from the sun (28) | 224, 88 % | 120, 47 % | 56, 22 % |
| roof or +x/+z wall (36) | 255, 100 % | 184, 72 % | 120, 47 % |
| facing the sun (42) | 255, 100 % | 232, 91 % | 168, 66 % |

So up close a face away from the sun is 88 % of its texture colour against 100 %; at the usual viewing distance (the
focus) it is about half against nine tenths, and everything darkens towards the horizon. Never black, except far away.
The pixel is texture x diffuse. No ambient term, no shadows.

**No glint** (corrected 2026-12-27): from shade 32 the exe computes an orange specular, but draws model faces with
Direct3D's specular switched off. Seen live: faces carrying the colour, in a drawing mode without specular.

**The darkening is measured** (2026-12-27, live memory, default zoom): undoing it on the shades queued for drawing gives
27..39 at every depth from 10 cells before the focus to 8 beyond, within the table's 28..42 (+-1, the probe's
precision). Zoomed out was not measured; the rule only uses the depth, and the camera's distance never changes.

**The hovered object** (`object_to_polygons`; 0x87CACE, the 3D model under the mouse, while object highlighting is
on) is drawn flat: every face the explicit colour grey 200 (78 %) or white, picked by a global display byte
(0x897987, which also picks between two UI text colours elsewhere). Explicit colours skip the sun, and the depth
darkening. Which ones (corrected 2026-12-29, the test on the owner had been read the wrong way round):
```text
people selected, or a spell being aimed (pointer modes 0x89C6E7 = 12, 13): any model
otherwise: the player's OWN things, neutral ones, any vehicle, an angel of death's companion (6/8),
           and another tribe's building only while it is alerted (+0x9C bit 0x10, rev/ui.md "Watchtower sentry
           scan and alarm"); another tribe's building is otherwise not highlighted
never    : the player's own angel's companion
```
So by default the highlight says "yours, or free to use"; an enemy's building lights up once there is something to do
to it. **The two pointer modes**: 12 is set whenever the pointer goes back to normal with at least one of the
player's people selected; 13 while a spell is aimed, whichever it is.

**The hovered person (and any hovered sprite)** is not drawn flat or outlined: four corner brackets are drawn over it,
round its sprite's box on screen [exe].
```text
marked : the player's own people, and spies of ANY tribe, unless inside something or up a drum tower
         a neutral wood pile (scenery 0x0B)
         another tribe's people and things only with people selected or a spell aimed (modes 12, 13)
never  : wildmen, and every other neutral sprite
corners: two lines of 6 px along the box's sides at each corner, drawn 2 times, the second box 1 px further out
         colour: tint 2 of the level's alpha table (rev/spell-art.md "Alpha tables and colour classes")
         opacity = s x 16 / 256, s = 15 down to 9 and back over 12 drawn frames (15 - |triangle 0..6|)
just clicked as a target: 4 boxes instead of 2 at s = 15, on every other drawn frame, for its short flash
```
A hovered enemy spy is therefore marked even with nothing selected, when a disguised one should pass for a friend: the
marker does not look at the disguise, nor at whose spy it is.

**Untextured faces are not meant to be drawn**: every face with tile 0xFFFF (3047 in bank 0) belongs to an animation
frame object - the morph key frames (2-4, 8-11, 83-84, 101-106, 108-113), the angel's transition frames 114-116
and 92-93 (untextured copies of 91, objects.md) - whose points a textured base borrows (for 92-93 and 114-116,
inferred: they are in no morph record). Were one drawn, it would sample atlas tile 255 at UV 0 (the face's tile
low byte + 1 = 0 picks the entry just before the tile table), not a palette colour.
Byte 58 of a face, plus byte 6 of its object, is a draw-order bias: subtracted from the face's depth bucket
(depth / 16) when it is queued.

### Draw order: faces and sprites, and a person up a tower [exe, files]
The 3D view is one painter's pass. Every model face and every person is queued into one of 3585 depth buckets
(depth / 16, depth measured along the view in render units, 256 a cell, offset so the nearest bucket is 0), and
the buckets are drawn from the farthest to the nearest. Each face and each sprite is drawn whole, at one depth.
The Direct3D z-buffer is on (test less-or-equal, write on for opaque polygons), but it only replays that order:
each polygon's z comes from a counter that starts at 0.999 and drops by 2^-14 for each polygon in queue order,
never from its geometry. That lets the device draw the polygons grouped by texture without changing the result.
```text
face bucket   = (mean depth of its 3 points) / 16 - (object byte 6 + face byte 58)    # signed bias, in buckets
person bucket = (depth of its feet point - 300) / 16                                     # unless a per-unit draw
                                                                                          # flag gives its own bias
feet point    = its position, raised by its standing height (+0x1C: a tower slot's height, 0 in the open)
the person is one screen-aligned sprite, drawn whole after every face of a farther bucket and before every face
of a nearer one
```
So a person counts as 300 render units (about 1.2 cells) nearer than its feet. The bias on a model's faces works the
same way, so a face at the same depth as the feet covers the person only if its own bias is larger.

**A person up a drum tower is drawn inside it** [exe, files]. The garrison stands on slot 1 of the tower's shape:
half a cell along x and z from the building's anchor point (the middle of its cell, if that point is the cell's
corner; not checked), 64 world units off that along one axis for three of the four rotations, at the slot's height
(30 × 16). The drum's faces (bank 0 objects 117-120) carry object bias 10 and mostly face bias 0. A few have 3,
and 12 have -30 or -61, which push them 320 or 816 render units back (which faces those are was not checked). So, against a face of bias 10:
```text
the face is drawn over the person  <=>  face mean depth < feet depth - 300 + 160 = feet depth - 140
```
140 render units is 0.55 cell, and the drum's parapet runs about 0.88 cell from the middle (points at 943-1002
model units high, radius 350-370, scale 160/65536 cells per unit). The parapet faces on the camera's side are drawn
over the person, which hides its lower body. The faces at the sides and back are drawn under it. Only the head
and shoulders show above the rim, and the person never appears in front of the drum's near wall. A renderer with
per-pixel depth gets the same look by leaving the sprite at the tower's middle, pulled towards the camera by less
than the rim's radius (about 0.55 cell, the original's net bias), so the near half of the rim stays in front of
it.

### Scenery looks: plants and prayer heads [exe]
A scenery thing takes its look from the scenery table (24 bytes a type): a draw class (word +0) and a model or
sprite (word +0xA), set at creation (0x4A66C0). Model numbers are bank-2 numbers (objects.md "Banks 2-7 index ->
bank 0 index"); draw class 0 is a camera-facing `hfx0-0.dat` sprite, 2 a static model, 4 a morphing model.

| Scenery | Class | Look |
|---|---|---|
| 1-6 trees | 2 | models 13-18 (the bank's trees), scaled by their wood ("Tree size on screen") |
| 7 plant 1 | 0 | hfx 2, one 20 x 15 frame: a tuft of dry brown reeds |
| 8 plant 2 | 0 | hfx 3, one 25 x 22 frame: a clump of reeds with orange flower heads (bulrushes) |
| 9 "head" (prayer place) | 2 or 4 | chosen by the trigger on its cell, below; model 45 (the stone head) until then |
| 10 ground fire | 2 | model 5 = bank 0's 12, camp-fire flames ("Ground fire, ignited trees, and a burning building's flame") |
| 13 rock | 0 | hfx 346-349 ("Volcano rocks") |

Plants are drawn like the volcano rock: one sprite, bottom-centred on the thing, no rotation, opaque, no
animation and no position variant (scenery flag 0x20 is clear for 7 and 8). Palette: as for every hfx sprite in a
level, open.

**Prayer heads (scenery 9)**: the level's scenery 9 is not one model. Its look comes from the trigger on its cell
(0x4FBD20, run once at level load by 0x4851E0 and again whenever the trigger changes state):
```text
at load, per trigger: flag 0x20 if one of its targets is a discovery with AvailabilityType 3 (once),
                      flag 0x10 if one is a discovery with AvailabilityType 1 (permanent)
TriggerType 3 (shaman only):   model 8 = bank 0's 1, the stone totem, morph 8 (keys 9, 10, 11 = bank 0's 2-4;
                               24, 24 and 1 steps). Held on frame 1; when the trigger fires it plays to frame 49
                               and holds there (the rocks turn into line, objects.md "Totem rocks")
TriggerType 5 (shaman only, fires an AoD): model 157 = bank 0's 19, the winged-death totem, static
else flag 0x20 (a "once" gift): model 45 = bank 0's 82, the stone head, morph 1 (keys 46, 47 = bank 0's 83, 84,
                               8 + 8 steps, back and forth: the head tips one way then the other, a nod).
                               Morphs while the trigger is active, held on frame 1 once inactive; while it
                               morphs, sound 0xC1 on the key frame of each loop
else flag 0x10:                model 146 (147 while not prayed at): both empty in bank 2, nothing drawn; no level
                               uses it
else (no discovery target):    model 149 = bank 0's 187, a totem pole, morph 7 (keys 150, 151 = bank 0's 188,
                               189, 8 + 8 steps: one part swings, 12 points move). Morphs only while the trigger is
                               active and someone prays (trigger flag 0x8, set while the gauge rises), held on
                               frame 7 while active and idle, frame 1 when inactive
```
- Morph speed: one step per drawn frame (draw class 4), so a nod or a pole swing is 16 drawn frames.
- In the shipped levels (41 `levl` files of this install, all 98 scenery 9 with a prayer trigger on their cell):
  65 stone heads (32 levels), 21 stone totems (levels 15, 22, 79, 83, 100, 111, 131), 11 totem poles (levels 2,
  3, 5, 6, 9, 10, 21, 79), 1 winged-death totem (level 5). Pyramids are not among them: they are vaults (building
  18, 23 in the levels). The stone head scale is 150 (1.17 x), the others 160.

## Camera flyby state (tribe_struct) [exe, partial]
Where the matrix actually comes from, and how it behaves during an AI-script flyby (ai-scripts.md "Worked
example: level 1's opening flyby") rather than normal play. Confirmed:
- The matrix is copied each frame from the active player's own tribe record's first bytes - not a separate
  camera struct (pop3-rev `docs/cheat.md` "Relevant addresses" for the tribe-record layout). Fits a hot-seat
  design (each tribe keeps its own last camera orientation); means any further camera-path fields live inside
  the tribe record too, not elsewhere.
- Pitch is not a fixed per-game constant - it's only fixed while the player drives the camera (the 20.4° figure
  above). Measured live through level 1's opening flyby: pitch swings from that idle 20.4° down to about 55°
  (measured turn ~130-140 after the flyby starts) and back, then holds flat for a long stretch (about 7s) while
  yaw keeps changing continuously underneath it - yaw and pitch are driven independently during a flyby, not
  locked together.
- **`FLYBY_START`'s own turn is known exactly: turn 72 on level 1** - read from the compiled script (to stdout,
  `cargo run -p pop3-ai-script --example ai_script_info -- <path>`), rather than curve-fitting camera motion. A
  once-only `EVERY` block gated on the game turn starts it: an `EVERY` block with period P runs only on turns where
  `turn % P == 0`, so the flyby starts on the first such turn past the gate. The same tick shows the intro message
  and unlocks user input.

Candidate fields found by diffing the tribe record's still-undocumented range live during a flyby (exact offsets:
pop3-rev `docs/camera.md`):

| Field | Shape observed | Role | Confidence |
|---|---|---|---|
| Camera focus (x low half, z high half) | packed value, two halves move independently | directly written by the `POS` channel's tick callback; world units = `(cell+1)*256` - see "The AI-script POS and ANGLE channels" below | confirmed |
| Raw-pitch candidate | wraps like a cyclic angle; flat exactly when pitch is flat even while yaw keeps moving | shape strongly correlates with pitch; raw-to-degrees transform not solved (tried simple ratios, inconsistent) | unconfirmed |
| Unidentified render parameter | smoothly monotonic, quantised steps in this capture | correlates with the script's `ZOOM` timing but NOT written by the zoom channel (traced fully below) or any of the other four flyby channels - mechanism still unfound, pop3-rev `docs/camera.md` "Open questions" | unconfirmed |
| Interpolation-progress candidate | ramps between 0 and its max, direction flips at each transition | per-segment interpolation progress (0.0-1.0) | plausible shape, not cross-checked against a known progress value |
| Zoom-channel accumulator | live signed Q14 fixed-point accumulator (16384 = 1.0, same scale as the rotation matrix), clamped to ±16384, stepped every turn while a zoom keyframe is active | see "The AI-script zoom channel, traced end to end" below | confirmed |

A joint least-squares fit (grid search on `FLYBY_START`'s turn, affine regression per channel) of the unidentified
render parameter against the `ZOOM` channel and the camera-focus field's two halves against the `POS` channel's
x/z gives R² of 0.1-0.6 depending on the channel and candidate start turn - clearly the right general shape, not
a solved formula; linear interpolation fit marginally better than smoothstep easing at every candidate turn
tried, but not decisively. ai-scripts.md "Flybys" notes `FLYBY_SET_EVENT_ANGLE` goes "the shortest way" - one
measurement during this investigation saw yaw take what looked like the long way round, but since yaw is a
confound of this `ANGLE` channel and the `POS` channel's own continuous re-aiming (not yet separated), that is
not a solid refutation of "shortest way" either.

### The AI-script zoom channel, traced end to end [exe]
Traced the level-script bytecode VM's handling of `FLYBY_SET_EVENT_ZOOM` all the way from the opcode to its
on-screen effect (pop3-rev `docs/camera.md` "The real AI-script zoom chain", pop3-rev `docs/functions.tsv` for
every function involved):

```text
script value (-100..100) --rescale--> Q8.8, sign-flipped: q8 = -(value * 256) / 100
at the keyframe's `start` turn: q14 = q8 << 6                     # Q8.8 -> Q14 (16384 = 1.0)
                                 target_delta = q14 - zoom_accumulator
every turn while active:        zoom_accumulator += per-tick-increment(target_delta, duration)
                                 clamp zoom_accumulator to [-16384, +16384]
                                 preset_blend_by_fraction(zoom_accumulator, 16384)
```

`preset_blend_by_fraction` picks the tribe's CURRENT named camera preset and the adjacent one in the zoom-out
(positive value) or zoom-in (negative value) direction, then linearly interpolates `result = A + (B - A) *
|value| / 16384` into a handful of fields of the live render block used for landscape projection ("Landscape
projection" above) - confirmed fields: K/bend, **`Q` (the per-axis screen-scale/focal-length factor, named
a later session - "Landscape projection" above)**, **the Y screen-origin offset (also named a later session)**,
plus 2 more still not named. **It does NOT touch D, the actual camera-distance field that formula uses**, and it
does NOT write the still-unidentified render parameter from the candidates table above either (a different
structure, despite sharing a similarly small offset by coincidence).

**New, a later session: "zoom" changes effective FOV too, confirmed live** (headless capture of level 1's own
opening flyby, pop3-rev `docs/camera.md` "Zoom changes effective FOV too"). `Q` swings from ~40786 (idle) to
~39251 (the already-documented -55.4° dive plateau) to ~71207 (the already-documented -12.7° "zoomed in"
plateau, "Camera flyby state" below) - at the idle `S=11`, that's `focal_px` swinging from ~1275 (idle) to
~1227 (dive, barely wider FOV) to ~2225 (zoomed in, noticeably NARROWER FOV, ~12-16° vs idle's ~21-28° at
640x480). The screen's Y-origin term swings in lockstep (16 -> 103 at the same turns). **So the original's
"zoom" is a coordinated four-way blend - pitch (the matrix), K/bend, focal-length (`Q`), and a vertical
recenter - not just a pitch+bend orbit at a fixed FOV.** This is the real mechanism behind a "zoomed in" shot
looking like an actual telephoto shot, more than camera distance ever could (distance is proven constant, see
"Distance vs. FOV" / `0x41c700`'s own row above and below).

**Impact on our specs**: this means the original's "zoom" during a flyby is not a continuous change to camera
distance at all - it blends between two preset views' render parameters (bend and a few others). `flyby.rs`'s
`zoom_to_distance` (mapping the script's -100..100 directly onto `CameraRig.distance`) may be the wrong shape
entirely, not just missing a scale/offset constant - worth reconsidering once the preset table's own fields are
understood, rather than just tuning `zoom_to_distance`'s existing curve. Separately, whatever actually produces
the unidentified render parameter's own measured motion during a flyby (the thing that actually reads as "the
camera gets closer/farther" - pop3-rev `docs/camera.md` "Zoom channel...") is still unexplained - see below, it
is now ruled out from all three of the flyby's primary channels, not just `ZOOM`.

**Correction (zoom value 0 means "idle", not "midpoint of `PITCH_RANGE`")**: a user comparison of level 1's own
closing screenshot (last keyframe `FLYBY_SET_EVENT_ZOOM 0 202 63`) against our flyby found the original's end
pitch reads as shallow, close to idle (~20.4°), not `flyby.rs::zoom_to_pitch(0)`'s ~49.5° (the arithmetic
midpoint of `PITCH_RANGE` 10.5°..88.6°). This connects two findings already on record here: the idle-default
raw accumulator value is exactly what script zoom 0 settles back to ("0 really is neutral, not an arbitrary
midpoint", pop3-rev `docs/camera.md` "Zoom channel (`+0x2c`) trajectory..."), and that same accumulator/preset
system drives pitch directly ("Manual zoom is a pitch+bend orbit", above). So script zoom 0 should map to the
**idle pitch** (~20.4°, `camera::GROUND_PITCH_DEG`), not `PITCH_RANGE`'s arithmetic midpoint - and since idle
sits much closer to the "in" end (10.5°) than the "out" end (88.6°), the real -100..100 -> pitch curve is
asymmetric around 0, not the straight line `zoom_to_pitch` currently implements (consistent with the
already-documented "out"/"in" slope asymmetry in the raw accumulator, Δraw/Δzoom ≈ +2.0 "out" vs +0.55 "in").
**Solved, a later session, with real calibration data**: re-running the same flat-hold-detection pipeline built
for the `ANGLE` check (above) against `cam5.txt`/`cam7.txt`'s matrix pitch instead of yaw, matched to level 1's
4 `FLYBY_SET_EVENT_ZOOM` keyframes in script order, gives 4 real (zoom, pitch) pairs, tight across both
independent captures (<=0.3° apart):

| zoom (script) | observed pitch | current `zoom_to_pitch` | error |
|---|---|---|---|
| -100 ("fully out") | -55.37° | 88.60° | 33.2° |
| 10 | -19.51° | 45.64° | 26.1° |
| 80 | -12.70° | 18.31° | 5.6° |
| 0 (final) | -20.56° | 49.55° | 29.0° |

Every point is wrong, not just the zero-point - confirms this is a wrong SHAPE, not a wrong offset.
`PITCH_RANGE` (10.5°-88.6°) is real (confirmed live, "Manual zoom is a pitch+bend orbit" above) but it's the
range reached by physically holding the manual zoom key all the way to the whole-planet globe view - a
completely different input than the AI script's bounded `-100..100` argument. Level 1's own script never drives
the camera anywhere near that: its practical range is roughly -55.4° (script -100) to -12.7° (script 80,
the steepest "in" value this script happens to use), through an idle default of -20.4° at script 0 - `zoom_to_pitch`
was fit against the wrong input's range entirely, not just missing its zero-point. The already-documented
out/in slope asymmetry in the raw zoom accumulator (ratio ~3.6) reproduces almost exactly in pitch-degree units
too (0.35°/zoom-unit "out" vs 0.097°/zoom-unit "in", ratio ~3.6) - an independent cross-check of the same
asymmetric curve shape, now in the units that actually matter for `flyby.rs`.

**Practical fix**: replace `zoom_to_pitch`'s target values, not just retune its zero-point - a piecewise curve
through `(-100,-55.4) (0,-20.4) (10,-19.5) (80,-12.7)` would already fit this level's own script far better than
one linear span across `PITCH_RANGE`; more levels' own flyby scripts, run through the same pipeline, would pin
the shape further (level 1 never exercises zoom past 80, so the curve from 80 to 100 is still unconstrained).
Regression-test fixtures ready to use (assert `zoom_to_pitch(z).abs()` within ~6° of these):
`(-100, 55.37), (10, 19.51), (80, 12.70), (0, 20.56)`. The negation/shape here is exactly the kind of "looks
like an arbitrary guess" code a later cleanup could simplify away without a test pinning it down - same risk as
`render_yaw`'s mirror, below. Full derivation: pop3-rev `docs/camera.md` "`flyby.rs::zoom_to_pitch` calibrated
against the same traces".

**Camera distance (`D`) and FOV - raised by a screenshot comparison, now SOLVED**: the user felt the camera's
distance "should be ~10 cells," with the caveat that distance and FOV are confounded in a single screenshot
(`1/(distance*tan(fov/2))`). `D` is one of the best-measured constants in this file (6500 render units/25.4
cells, confirmed constant three independent ways now - a live manual-zoom round trip across the ENTIRE range,
a static trace showing the flyby's zoom chain never touches it, and the `CREATE_MSG_INFORMATION_ZOOM`/`ZOOM_TO`/
`TRACK_TO_MARKER` alternate-mechanism lead checked and RULED OUT against level 1's real script, `cpscr010.dat`,
below) while `camera::DEFAULT_FOV` (35°) was, by its own code comment, never traced from the exe at all
("matched by eye"). **The mismatch is confirmed to be FOV, not distance - and FOV itself isn't a single
constant, it moves with zoom.** This exe's landscape renderer isn't a standard D3D perspective-matrix pipeline
(see "Landscape projection" above, now fully solved past the `S`/per-axis-scale step) - at idle,
`focal_px = Q·2^(S-16) ≈ 1274.6` gives `FOV_y≈21.3°`/`FOV_x≈28.2°` at a 640x480 window (narrower than
`DEFAULT_FOV`'s 35° guess, not wider); at level 1's own "zoomed in" extreme (`Q≈71207`), `focal_px≈2225` gives
`FOV_y≈12.3°`/`FOV_x≈16.3°` - markedly narrower still, an actual telephoto effect. **Practical fix**: `flyby.rs`
needs a `zoom_to_fov` alongside `zoom_to_pitch`, both driven by the same script zoom value - see TODO.md "Camera
flyby state" for calibration points and the exact formula. Full write-up: pop3-rev `docs/camera.md` "The
per-axis screen scale SOLVED" and "Zoom changes effective FOV too".

### The AI-script POS and ANGLE channels, also traced end to end [exe]
Same per-kind dispatch as the `ZOOM` channel above (pop3-rev `docs/camera.md` "POS and ANGLE channels", every
function in pop3-rev `docs/functions.tsv`):

- **`POS`**: the script's raw x/z values (0-255, packed into a single byte each by the queueing code) convert
  with `world = (cell + 1) * 256` (confirms 256 render units/cell, "Landscape projection"). The per-turn
  callback eases two independent accumulators (x, z) and writes the result straight into the camera-focus
  field - confirms that's exactly what `POS` drives, and solves the former "decode the `POS` channel's own
  coordinate units" open item below. The delta-to-target computation explicitly handles wraparound on the
  16-bit domain (shortest path across the map edge) - the world map wraps, at least as far as camera-focus
  tracking goes.
  **Correction (raw byte is HALF-cell, not a literal cell index)**: an earlier pass through this file called
  the raw byte a "cell index" directly - that can't be literal, since this level's own script uses values up
  to 252/254 (ai-scripts.md's worked example) on a hard-confirmed 128-cell map (`pop3_format::MAP_SIZE`, fixed
  by the real `.dat` file's own binary layout). The raw byte is at **half-cell resolution**: `actual cell =
  raw / 2`, wrapping at raw=256/cell=128 - `(cell+1)*256` and "256 render units/cell" both already presume
  this halving. Found by comparing a level-1 screenshot against our own flyby, then confirmed from data
  already on hand: every one of the 11 x/z values in level 1's own script (`POS`, `TOOLTIP`, `END_TARGET`) is
  even - expected if the designer placed waypoints on whole cells and the compiler doubled them; and
  `FLYBY_SET_END_TARGET 20 216` halved is cell `(10, 108)`, 1.5 cells from this level's own independently-known
  site position `(8.5, 107.5)` (`crates/game-client/src/sites.rs`'s `site_cell_pos`, read from the level
  file's Thing record) - matching the screenshot's camera parked on the stone circle/shaman, where the raw
  byte taken 1:1 lands at `(20, 88)`, 20+ cells off over the sea. **`flyby.rs` currently uses the raw byte
  unscaled as a `CameraRig.focus` cell coordinate - it needs `* 0.5` applied first (TODO.md "Camera flyby
  state").** Full cross-checks: pop3-rev `docs/camera.md` "Correction: POS/TOOLTIP/end-target raw x/z are
  HALF-cell units".
- **`ANGLE`**: reads the current yaw straight from the camera-yaw field (the same field the manual mouse-drag
  rotate function uses, "Manual camera pan/rotate" above) and the event's target angle, computes both
  possible signed deltas around the 2048-unit circle, and picks one by a per-event direction-preference flag
  - this is the documented "goes the shortest way" rule, now seen directly in code (with an explicit
  override, so not unconditional as the rule implied).
- **The unidentified render parameter is ruled out of all FIVE flyby channels AND the tooltip/notification
  pipeline now** - `INT_POINT` (a "turn to face this point" yaw channel, confirmed, but unused by level 1's
  own script) and `TOOLTIP` (resolves to a generic advisor-notification system, not flyby-specific - its
  `idx=0` case walks to a "head"/monument scenery object, almost certainly the reported "a building/pyramid
  is presented" behaviour) were traced on BOTH the creation side and the per-frame rendering side; neither
  touches it, the render-block distance field, or the camera-transition counter anywhere (pop3-rev
  `docs/camera.md` "INT_POINT and TOOLTIP channels"). The earlier "zoom while a popup is open" hypothesis is
  therefore ruled out too. Level 1's own `TOOLTIP` keyframe timing still correlates with this parameter's
  motion far better than `ZOOM`'s does, but that correlation's cause is now genuinely unknown - not a code
  path found so far.

**D3D axis caveat**: D3D's coordinate convention is left-handed, differing from this engine's own on at least the
Z axis - any of the above values, once their scale/offset is pinned down, need an explicit axis/handedness
conversion before they inform `flyby.rs` or any other spec. One concrete instance already found: the matrix's
pitch sign is flipped relative to how this section used to state the pitch constants (now corrected above).

**Resolved for yaw specifically, a later session**: using the model `yaw_true = s*raw*360/2048 + c` (a user's
own suggestion - one data point can't separate scale `s` from offset `c`, at least two independent raw/true-yaw
pairs are needed), re-analysis of two already-captured full-flyby traces (pop3-rev `docs/camera.md`'s `cam5.txt`/
`cam7.txt`) found four of the script's six `ANGLE` keyframes settle to a genuine flat hold, in script order, each
within ~0.5-4° of `s=-1, c=0` (a pure sign flip) in BOTH captures - `s=+1` (no flip) is off by 100-150° on every
non-trivial point, which is exactly what the earlier "~180° apart, a single data point, not proof" note above
was seeing from the wrong sign. **`s=-1` is not a new convention to add**: `crates/game-client/src/flyby.rs`'s
`render_yaw` already calls `nature::angle_yaw(raw).render()`, and `GameYaw::render()` (`game_frame.rs`) already
negates as the documented general left-handed/right-handed mirror (used for trees, the level-start camera, etc.,
not written for the flyby) - this session's live-data fit independently reproduces that same existing
convention for the flyby `ANGLE` channel specifically. **No code change needed for yaw's sign/scale.** Full
derivation: pop3-rev `docs/camera.md` "D3D axis caveat for YAW - RESOLVED for the ANGLE channel".

Not yet done, see TODO.md "Camera flyby state": solve the raw-pitch candidate's transform to degrees, and find
what actually drives the unidentified render parameter.

### Flyby zoom presets (VCONFIG0.DAT) [exe]
Traced 2026-12-08; checked against the earlier live captures.
```text
VCONFIG0.DAT: 50 records of 94 bytes = 10 resolution rows x 5 sub-records (0 normal, 2 zoomed out, 3 zoomed in,
    4 globe); fields used: K (+0), Q (+8, the focal scale), pitch (+0x20, 2048ths), +0x2C, +0x2E
a script zoom z (-100..100): f = |z| / 100; field = sub0 + (sub2 or sub3 - sub0) * f  (out for z < 0, in for
    z > 0); z = 0 copies sub 0
pitch angle in degrees = (2048 - pitch) * 360 / 2048
```
Row 0 (640 × 480):

| Sub | K | Q | Pitch | Degrees | +0x2C | +0x2E |
|---|---|---|---|---|---|---|
| 0 normal | 46000 | 40786 | 1932 | 20.39 | 16 | 195 |
| 2 out | 0 | 39250 | 1732 | 55.55 | 16 | 0 |
| 3 in | 58800 | 79186 | 1988 | 10.55 | 126 | 343 |
| 4 globe | 0 | 17746 | 1536 | 90 | −16 | 222 |

Checks: z = 80 predicts K 56200, Q 71386, pitch 12.66° (live 56140, 71207, 12.70°); z = −100 predicts K 0 and
55.55° (live 9, 55.37°). The smoothly changing camera field is this pitch, written only by the zoom blend and the
preset ease. Nothing advances the preset: the zoom blend sets it. Manual zoom keys pick slots 0-3 (the planet view
slot 4) and ease every field, Q included, so a manual zoom changes the field of view whenever the slot's Q
differs. Other resolutions have their own rows.

Which record (pop3-rev `docs/for-open-populous.md` §16, ported 2026-12-23): the row is `vconfig_index`
(0x89C6EE), re-picked every frame and after a resolution change by `get_vconfig_index(width, height)` as the row
whose stored width / height is closest to the window's; the column is `vconfig_index_start` (0x89C6EC), set only
by a direct jump (ui_cmd 0x26-0x29 = slots 0-3 through 0x479F00 category 0xC, each with the multi-frame ease;
none of the four has a key in the default keymap) - there is no "next / previous preset" command (a wrap-around
stepper exists but is never called). The script zoom above reads columns 0, 2 and 3 of the current row and never
the player's column, so the two do not interact. The script range is therefore fully known: z = 100 is sub 3
exactly (10.55°, Q 79186 at 640 × 480), no extrapolation past z = 80 is needed.

### Flyby timing [exe, measured]
A flyby's keyframe `start` and `duration` values are **tenths of a second**, not turns, and the flyby runs on
drawn frames, not on the simulation:

```text
FLYBY_START (0x448EE0):   calibration = 6 drawn frames
each drawn frame (0x449320, from draw_main; skipped while paused):
  while calibrating:      f = (f + frames drawn in the last second) / 2
  when it ends:           fps = clamp(f, 8, 24); clock = 0
                          every keyframe: start = start * fps / 10, duration = duration * fps / 10
  then:                   clock += 1 per drawn frame; a keyframe starts when clock >= its start
```

- At 8..24 fps a script unit is 0.1 s whatever the frame rate (1.2 turns). Above 24 fps the scale stays ×2.4
  while frames come faster, so the original's flybys play faster than written on a fast machine (×2.5 at 60 fps).
- The script's own gating (`EVERY`, `INT_GAME_TURN > 70`) stays in turns; only the keyframe times are in tenths.
- Measured (level 7, headless): table read live after calibration: 1→2, 15→34, 40→92, 45→103, 70→161,
  180→414 (×2.3, 23 fps); the drawn rate then was about 21 fps, so keyframes landed at 1.29 turns per unit.

### Flyby cancel [exe, measured]
What the camera does when the player interrupts a flyby (pressing the interrupt key, confirmed live as Space
in level 1). Two live captures this session, in a headless automated session of level 1's opening flyby:
one interrupted partway through (while the zoom channel was mid-dive, well before the flyby's own natural
end), one left completely uninterrupted to its own scripted finish. Both captures converge on the exact same
final camera orientation (matching yaw within half a degree, same idle pitch/zoom constants, same camera
distance).

```text
on interrupt:
    remaining channels do NOT reset or hold in place
    camera (pitch/zoom and yaw together) eases smoothly toward the flyby's own final keyframe
    the ease takes about 3 seconds (measured once, not yet cross-checked against a second interrupt point)
    once it arrives, the camera is in the identical pose an uninterrupted flyby settles into on its own
```

So interrupting is "skip to the end of the scripted camera path", not "abort and return to the pre-flyby
view" and not "freeze in place" - the flyby always ends up at the same place, interrupted or not, only the
time it takes differs. Camera distance does not move during this either (consistent with "Camera flyby
state" and "Landscape projection" above - zoom is always a pitch+bend orbit at constant distance, cancel
included).

**Impact on our specs**: this confirms `flyby.rs`'s existing cancel design (ease from `cancel_from` toward
`final_pose` over a grace period, TODO.md "Flybys") is the right shape - no rework needed there. The one
concrete number to fix is the grace period itself: `FLYBY_CANCEL_GRACE_TICKS` is currently 1 second; the
measured original value is closer to 3 seconds. Not yet checked: whether the real camera-focus position
(not just pitch/zoom/yaw) follows the same "skip to the end" rule, or whether the ease duration is constant
regardless of how far into the flyby the player interrupts (only one interrupt point was measured).

## Manual camera pan/rotate (mouse drag) [exe]
(Exact exe addresses: pop3-rev `docs/functions.tsv`.) How the player's own mouse-drag camera control works,
separate from the AI-script flyby above (confirmed: it does **not** share any code with the flyby - see "Not
the flyby" below).

A shared primitive, `move_pos_angle_length(pos, angle, length)`: if `length` is 0, no-op; else `pos.x +=
sin(angle)*length`, `pos.z += cos(angle)*length` (`angle` masked to an 11-bit, 2048-unit circle; both trig
values come from one shared Q16 sine table, `cos(angle) = sin_table[angle + 512]` - the standard
quarter-circle-offset trick, not two separate tables as the Ghidra export's naming implies). Used ~100+ times
exe-wide for anything stepping along a heading (units, spells, buildings); not camera-specific by itself.

Three sibling functions wrap it for the camera, called from the mouse-drag handler, all working on the active
player's own tribe record:

```text
yaw = camera-yaw field                               # confirmed: the raw camera yaw, 2048-unit circle
scaled_delta = mouse_delta_px * 12                   # per-frame cursor delta, X or Y axis
if pan_scale_enabled: scaled_delta = scaled_delta * pan_scale_q8 / 256   # see "Pan speed scale" below

cam_pan_strafe(delta_x):  move_pos_angle_length(focus, yaw - quarter_circle, scaled_delta)
cam_pan_dolly(delta_y):   move_pos_angle_length(focus, yaw,                 scaled_delta)
rotate_main_cam(delta):   yaw = (yaw + scaled_delta) & 0x7FF
```

- `cam_pan_strafe`/`cam_pan_dolly` are the per-axis calls during an ongoing drag; both write into the same
  `focus` field (`+=`), so a diagonal drag composes a normal forward+strafe move relative to the camera's
  current facing - **the angle argument always defaults to reusing the current yaw** (dolly: yaw itself;
  strafe: yaw minus a quarter circle/90°), never an independent or absolute angle.
- `rotate_main_cam` is a different operation entirely (an earlier pass through this file wrongly stated it also
  calls `move_pos_angle_length`): it adds straight onto the yaw cell and wraps it, i.e. it's the rotation
  update, fired on the drag-START transition rather than per-axis.
- **Pan speed scale**: the Q8 pan-speed multiplier has no meaningful "default" value of its own - passing it 0
  or 0x100 (Q8 1.0) is defined as "disable scaling" (a dedicated setter function), so the un-scaled case is the
  normal one. One call site (a larger scene/mode-transition routine, not fully traced) forces it to a
  deliberately slowed ~0.1875x while also snapshotting the live focus/yaw into a scratch struct - looks like
  entering some other special camera mode, not identified.
- **Not the flyby**: these three functions' only callers are the mouse-drag handler. The scripted flyby's
  `POS`/`ZOOM`/`ANGLE` channels write the camera-focus, zoom-accumulator and camera-yaw fields directly from
  time-indexed keyframes (see "Camera flyby state" above) through a still-unfound separate function - this
  trace does not touch that gap.
- A likely momentum/coast system was also surfaced but not traced: all three functions mirror their scaled
  delta into one of three adjacent global words, decayed every frame by another function with fixed-constant
  damping - plausibly why the camera keeps drifting briefly after the mouse button is released.

**Impact on our specs**: `game-client/src/camera.rs`'s `CameraRig::move_by(forward, right)` already reuses
`forward()`/`right()` (both derived from `yaw`) for exactly this decomposition, and `flyby.rs` already bypasses
it and writes `focus`/`yaw`/`distance` directly from keyframes - both match the original's actual split. No
code change indicated by this trace; it confirms the existing design rather than finding a gap.

## Possible debug/free-camera stepper commands [exe, unconfirmed]
A cluster of player commands manipulates a separate set of four global values, distinct from the tribe-record
camera fields the flyby and mouse-drag camera above use - checked against pop3-rev `docs/camera.md`, no overlap
found there as of this session:
- A min/max BYTE pair with an enforced minimum gap of 3 between them (one floors at 2, the other ceilings at
  50) - shape fits a near/far clip-plane pair or a zoom-distance min/max, not confirmed.
- Two independent signed DWORD axes, each stepped ±200 per command and clamped to roughly ±28160 - shape fits a
  camera pan/offset pair on two axes.
- Two unclamped byte counters, incremented/decremented with no limit at all.
All eight commands are plain inc/dec pairs reachable only through the player-command dispatcher (no script
caller found) - most likely an original-developer free/debug camera scheme rather than anything exposed to
players in the shipped game, but not confirmed either way. Not pursued further: no corresponding feature in our
own `camera.rs`/`flyby.rs`, and no evidence this was ever player-facing.
**Settled 2026-12-23 (default keymap 0x5D5DE8):** the min/max pair (ui_cmd 0x32-0x35) has no key at all; the
others (0x36-0x3D) sit on F6 / F7 with Ctrl, Shift or Ctrl + Shift, bindings flagged cheat-mode only (rev/ui.md
"Pause, game speed and cheat-mode keys"), and their globals are read only by the landscape drawer around
0x46E9C0: a developer's render-tuning aid. Nothing to implement.
