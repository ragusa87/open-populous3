# Terrain colour, water and shore

Part of the original engine analysis ([index](README.md)).

## Terrain land colour: the bigfade row and brightness [exe]
The missing half of `set_texture_landscape_main` (0x4BE330): "Building ashes" "Drawn" already covers the
blend-driven cliff/lava/ash row (`cliff[(blend/4)*128 + colour]`); this is the ordinary land colour that
feeds `colour` into that lookup - the `bigf0-X.dat` row/column pick, terrain-textures.md "bigfade"/"disp"'s
open questions.

**How the original actually draws this, confirmed from the exe (2026-10-20): there is no baked ground texture
at all.** `set_texture_landscape_main` computes each quad's 4 corner values (height/blend/light below), then
dispatches to one of three pixel-fill routines by colour depth - `landscape_texture_32` (0x4BF860, 32-bit
surfaces), `landscape_texture_16` (0x4C0380), `landscape_texture_16_fade` (0x4C0EC0) - that rasterize the quad
at its OWN current on-screen pixel span. `landscape_texture_32` re-reads the same 4 corner cells itself and
sizes its scratch buffer to the quad's live screen extent, not a fixed tile; none of the three makes a single
Direct3D (or any other vtable/COM) call - the whole landscape colour pipeline is CPU software rasterization,
even in this Direct3D-build exe, evaluating the `bigfade`/`disp`/`cliff` formula below **fresh, per rendered
output pixel, every frame**, at whatever resolution the quad is actually drawn at (near or far, zoomed in or
out). There is no intermediate fixed-resolution "landscape texture" surface anywhere in this path to mip-map,
filter, or otherwise manage at draw time - the concept doesn't apply, because the original never samples a
pre-rendered bitmap for land colour; it recomputes the formula per pixel instead. The `disp0-X.dat` noise term
(below) is still a raw, unfiltered point-sample of a small 256x256 tiling table at each pixel's own tile
coordinate - so the original's own grain is always evaluated at native output resolution (reading as fine,
consistent dithering, part of the intended "weathered ground" look) rather than upsampled/downsampled from a
lower-resolution source. Impact on our implementation: see terrain-textures.md "Our bake" and TODO.md "Terrain" -
baking into one coarse, fixed-resolution colour texture up front (ours: 8 px/cell) and then having the GPU
magnify/minify it is a reasonable performance shortcut, but it is the reason that texture needs its own mip/
filtering care at all; the original's own architecture never has that problem in the first place.

Besides height and the already-documented blend byte, two more per-map-cell fields drive it (table 0x8A03E4, 16
bytes/cell, same record as height/blend/downhill):
```text
+0xA blend   (already documented)
+0xD light   - a precomputed BRIGHTNESS byte, 0..255, NOT read live from a sun vector at draw time
+0xE downhill direction, high nibble (already documented); low nibble - also already-precomputed, feeds light
```
`+0xD` is written by a small function family (`compute_cell_light` 0x4BE230, sibling 0x4BE0B0 for the opposite
neighbour pair, a bulk whole-map variant ending at 0x4BDE94 for level load) - called from the SAME per-dirty-cell
pass that recomputes blend and downhill-direction after every height edit (`level_land_processing_2` 0x44DF40,
from 0x44E7C9/0x44E7D1), so lighting tracks terrain edits live, not baked once at load:
```text
dx = height(cell) - height(cell at x+2, same z)        # height drop to the +x neighbour 2 units over
dz = height(cell at same x, z+2) - height(cell)         # height rise to the +z neighbour 2 units over
light = clamp( (sunBase + dz*sunZ - dx*sunX) / 350 + (low_nibble(+0xE) + 8) * 16,  0, 255 )
```
**A higher value is darker** (the `bigfade` column, 0 bright to 255 dark, in all 36 shipped themes): so slopes facing +x
and +z are the bright ones, the same sun side as the 3D models' (rev/camera.md "Object face shading"), and a larger low
nibble (the object shadow) darkens the ground.

`sunX`, `sunZ`, `sunBase` are three signed 16-bit globals (0x937AA8, 0x937AAA, 0x937AAC), not computed per draw
call - confirming the earlier guess that this, not the bigfade row, is where sunlight feeds in. But **they are
NOT derived from the level's own `ShadeStart`/`ShadeRange`/`Inclination` sunlight block** as a prior pass of this
section assumed: `sunlight_init_default` (0x401040) sets all three to the literal immediate **0x93 (147)**, a
flat hardcoded constant, independent of the level data - `ShadeStart`/`ShadeRange`/`Inclination`
(0x937AAE/0x937AAF/0x937AB0, exe defaults 0x1C=28/0xF=15/0x20=32, level-format.md's own measured values) are
still read from the level and stored, but nothing in the live-measured path uses them to shape `sunX`/`sunZ`/
`sunBase`. **Live-measured this session**, two running levels with different on-disk `Inclination` (0x40 and
0x20, both `ShadeStart`=28/`ShadeRange`=15): `sunX=sunZ=sunBase=147` in both, confirming the constant is
level-independent in practice. `0x401790` (`sunlight_init_2`) does not set the vector either - it only *reads*
the already-set `sunX`/`sunZ`/`sunBase` to build the two 1024-entry shade tables of the 3D models (0x89BC8E,
0x89C08E: "Object face shading"). Two other paths exist that could move the vector away from 147, both gated
behind the same flag bit (`0x895DA5 & 0x8`), live-confirmed OFF this session (`Inclination` on both measured
levels sat unchanged at its on-disk value after 77+ turns, 9+ of the 8-turn checks below):
- `0x401350`, a per-turn tick: when the turn counter's low 3 bits are all set (every 8th turn), increments
  `Inclination` by 1 and recomputes `sunX`/`sunBase` from the REAL sin/cos tables (0x5DE5E8/0x5DDDE8, indexed by
  the new `Inclination`) - the exe's actual day/night-style sun-angle animation, not the level's static block.
- `0x401920`: unconditionally forces `Inclination` to 0x40 (64, overwriting the level's own value) and
  `sunX`/`sunBase` from two FIXED scalar memory cells (0x5DE9E8/0x5DE1E8) - not an array indexed by
  `Inclination` despite the name suggesting a per-angle branch (no write to either address exists anywhere in
  the exe's code, so they are build-time data, not computed from the level).
Net effect, confirmed live: for ordinary single-level play, terrain brightness contrast from slope is driven by
a **fixed** sun vector (147/147/147), not one that varies with a level's declared sunlight. The `+0xE` low
nibble (previously unidentified, see "Open questions") is this same precomputed ambient term, untouched by the
downhill-direction write to the high nibble.

The row itself is purely height + blend, same inputs as the already-documented cliff path, no sunlight:
```text
altitude_index = height(cell)                                 # the SAME cell the corner sits on, no averaging
altitude_index += 0x4B                                         # +75, unconditional
if blend != 0: altitude_index += 0x4B                          # +75 again (blend is 0 only on a SEA point: it and
                                                                #   its 8 neighbours all at height 0, "Sea, shore and
                                                                #   land"; flat land has blend 1, corrected 2026-11-27)
altitude_index = clamp(altitude_index, 0, 0x3FE)                # 1022 of bigfade's 1152 rows
```
No floor guards the low end (re-read 2026-12-23, `set_texture_landscape_main` 0x4BE8EA..0x4BE90B and
`landscape_texture_32` 0x4BFCB4..0x4BFD10): the clamp above is the only one before the pixel loop, it only caps
the top, and the jittered row below is added straight into the `bigf0-X.dat` index (only `brightness` is clamped,
to 0..255). What keeps flat land off the water rows is the second +75: the blend writer (`level_land_processing_2`
0x44E23F..0x44E26E) leaves blend 0 only when the highest of the point and its 8 neighbours is 0, and otherwise
stores `clamp((max - min) >> 3, 1, 127)`, so a perfectly flat point above sea level has blend 1 and takes row
height + 150. Example: a flat plaza at height 88 takes row 238, `DISP_SENSITIVITY` 650, jitter at most
floor(650 x -128 / 1024) = -82 rows, lowest row 156; a flat point at height 1 (row 151, sensitivity 389, up to 49
rows down) can reach water rows, the low-land speckle of "Sea, shore and land".
Each of a quad's 4 corners gets its own `altitude_index` and `light` this way (no cross-cell averaging at this
step, same as blend); both are then interpolated across the quad with the same Gouraud setup as the cliff path
(value << 16 at the corners, per-step delta << 12). Per rendered pixel:
```text
sensitivity = DISP_SENSITIVITY[round_down(interpolated altitude_index)]   # table 0x5D45B8, 1152 signed i16 entries,
                                                                           #   built once at level load:
                                                                           #   clamp(3 * index - 64, 320, 1024)
                                                                           #   (flat 320 below index 129, a +3/index
                                                                           #   ramp to 1022 at index 362, flat 1024
                                                                           #   above - i.e. disp noise barely moves
                                                                           #   the row on low/flat ground and moves
                                                                           #   it up to ~3.2x as much on high ground)
row_jitter_rows = (sensitivity * disp_sample) >> 10              # disp_sample: SIGNED byte from disp0-X.dat (movsx,
                                                                 #   never treated as unsigned or re-centred by a
                                                                 #   theme constant - a theme's own narrow byte
                                                                 #   range, e.g. file 1's 45..127 vs file 5's
                                                                 #   130..193, already IS the per-theme bias once
                                                                 #   read as signed, no separate constant needed).
                                                                 #   A signed ROW-COUNT jitter, not a small raw
                                                                 #   value - see the correction note below.
altitude_int = (interpolated altitude_index fixed-point value) >> 16   # plain floor - the SAME integer
                                                                        #   DISP_SENSITIVITY was indexed by above;
                                                                        #   no fraction retained past this point
row = altitude_int + row_jitter_rows                              # the TRUE effective row: an integer altitude
                                                                   #   index, shifted by a potentially large
                                                                   #   disp-driven jitter on steep/high terrain
brightness  = clamp( ((disp_sample_at_next_tile_row - disp_sample) >> 2) + (interpolated_light_fixed_point >> 16),
                     0, 255 )                                   # `light` (the +0xD field above) interpolated the
                                                                 #   same way, nudged by disp's OWN row-to-row
                                                                 #   difference - a second, smaller use of disp
index = row*256 + brightness                                     # one flat offset: a large `brightness` can
                                                                   #   legitimately roll over into the next row,
                                                                   #   this is not guarded against
colour = bigf0-X.dat[index]                                      # 0..111 land colour, same byte then fed into
                                                                   # cliff[(blend/4)*128 + colour] (Building ashes)
```
**Correction 2026-10-21 (spec-session follow-up, instruction-level re-read of `row_jitter`/`brightness`'s own
shifts, pop3-rev docs/functions.tsv 0x4C0EC0/0x4BF860/0x4C0380 - the same depth of care that found the masking
below): `row_jitter` carries the SAME undocumented masking-before-shift trick `row_fraction`/`altitude_int` does,
previously missed.** The exe builds it as `imul ecx,ebp` (= `sensitivity*disp_sample`, call it `P`), then
`and ecx,0xFFFFFC03; sar ecx,0x2` - verified algebraically and numerically (signed 32-bit, both positive and
negative `P`) that this ALWAYS equals `(P>>10)<<8`, not `P>>10` as a prose-only reading of the shift amount
suggested: the AND clears bits 2:9 of `P` (the same "clear a bit-window, then shift" idiom `altitude_int`'s own
masking uses, just a narrower window ahead of a smaller shift) before the `sar 2`, so the result always lands
pre-multiplied by 256 - in **row** units, exactly like `altitude_int`, not in small raw-value units comparable to
`brightness`. The pseudocode above is written with that already divided back out (`row_jitter_rows`, the quotient
before the implicit x256) folded into `row` alongside `altitude_int`, then multiplied by 256 once, explicitly, to
avoid the ambiguity the original "`row_jitter + row_fraction*256 + brightness`" phrasing had (both `row_jitter`
and the old `row_fraction` are, as the exe actually computes them, ALREADY multiples of 256 - summing one of them
again `*256` would have doubled that scaling). Net effect: disp noise genuinely jitters the ROW by up to roughly
`sensitivity*disp_sample/1024` - on high terrain where `DISP_SENSITIVITY` reaches its 1024 ceiling and a theme's
`disp` byte is near its extreme, this can be dozens of rows, not a small sub-row perturbation. `brightness`'s own
two shifts (the disp-row-difference `>>2`, `light_fixed>>16`) have NO preceding AND anywhere in any of the three
functions - confirmed plain, undoctored shifts in all three; `brightness`'s formula was already accurate.
**Confirmed 2026-10-21 (instruction-level re-read, pop3-rev docs/functions.tsv 0x4C0EC0/0x4BF860/0x4C0380): this
`bigf0-X.dat` read happens EXACTLY ONCE per pixel, at this one flat `index` - there is no second read at an
adjacent row and no weighted blend of two rows anywhere in any of the three pixel-fill functions.** The row a
pixel lands on is a hard floor of the interpolated altitude (the same truncated integer used for the
`DISP_SENSITIVITY` lookup above), not a value blended with its neighbour - open-populous's own row/row+1 RGB
blend (`terrain-textures.md` "Our bake") has no basis in the traced exe, and the "fraction" in `row_fraction`
above is explicitly discarded by the exe's own masking before it ever reaches this index, which is also why
feeding that same fraction into the column axis directly (the earlier reverted attempt, terrain-textures.md "Our
bake") produced a wrong, dense zigzag: it kept live, per-pixel-changing sub-row entropy that the real game
throws away at this exact step. See terrain-textures.md "Our bake" and TODO.md "Terrain" for the reimplementation
fix this resolves.
- No per-theme or per-level constant exists anywhere in this path beyond the loaded `bigf0-X.dat`/`disp0-X.dat`
  files and the sunlight-derived `sunX`/`sunZ`/`sunBase`: `POP3_ROW_SCALE`'s single global multiplier has no
  counterpart - the original's disp sensitivity is a fixed, altitude-dependent CURVE (320..1024, the table
  above), not a flat per-theme or per-level scale, and it is multiplicative on disp, not on height.
- `light`'s divide-by-350 and the `(low_nibble + 8) * 16` ambient term are now live-verified on a flat cell (`dx
  = dz = 0`): measured `light = 128` exactly, matching `clamp(147/350 + 128, 0, 255)` with the `147/350` term
  flooring to 0 - consistent with the formula and the flat 147/147/147 sun vector above. A live spot-check on
  sloped cells did not reproduce the formula from a naive `base + (z*128+x)*16` cell-address read; `compute_cell_
  light` (0x4BE230) builds its map-cell address with `x`/`z` masked by `0xFE`/`0xFE00` before scaling
  (pop3-rev/docs/functions.tsv), which a plain row-major calc does not reproduce bit-for-bit.
  **First pass 2026-10-20 claimed this was inert and the neighbour distance matched - that was WRONG, caught
  and corrected the same session.** The error: treating `compute_cell_light`'s own raw `x`/`z` argument as if
  it were the same unit as open-populous's real 0..127 file-cell coordinate, when it provably is not.
  **Corrected, cross-checked against `load_level2`'s height-table populate loop** (0x484C9A-0x484CB8,
  pop3-rev/docs/functions.tsv): that loop runs exactly 0x4000 (16384 = 128*128) iterations, advances the
  `0x8A03E4` table pointer by a flat `+0x10` (16 bytes) on **every** iteration, and reads the level file's
  height values sequentially in the file's own `(z*128+x)` order - i.e. the table's real, ground-truth layout
  is `base + 16*(z_real*128 + x_real)`, one record per real file cell, `x_real`/`z_real` each 0..127, no
  doubling, no skipping. For `compute_cell_light`'s own address formula (`base + (x&0xFE)*8 + (z&0xFE)*1024`)
  to land on that same record, its raw inputs must satisfy `x_raw = 2*x_real`, `z_raw = 2*z_real` - its x/z
  are provably DOUBLE the real file-cell coordinate, not equal to it. So its internal `+2` neighbour step
  (`x_raw -> x_raw+2`) lands on real cell `x_real+1` - the immediately adjacent real cell, a ONE-cell step.
  open-populous's `height(x, z)` takes real 0..127 file-cell coordinates directly (confirmed separately,
  byte-for-byte, against `levl2001.dat`'s own `(z*128+x)*2`-byte layout), so `height(x, z) - height(x+2, z)`
  measures across TWO real cells where the original measures across ONE - the overshoot the original
  hypothesis suspected, now proven from the load-loop's address formula rather than a block-granularity guess.
  Re-read `0x4BE0B0` the same session regardless: identical single formula, identical `+2` raw-unit step inside
  a nested x/z loop over a rectangular range (a bulk sweep, not a second diagonal pass whose result needs
  combining with `0x4BE230`'s) - that part of the first pass still holds. Net: `cell_light`'s neighbour should
  read `height(x+1, z)` / `height(x, z+1)` in open-populous's own (undoubled) coordinate convention, not `+2` -
  see TODO.md "Terrain".
- Impact on our specs: see terrain-textures.md "bigfade"/"disp"/"Our bake" and TODO.md "Terrain" - in particular,
  `game_core::shading::SunParams::default` now ships the flat 147/147/147 confirmed above, not the
  `ShadeRange`/`ShadeStart`-scaled guess it used to.
- Re-read 2026-10-20: `set_texture_landscape_main`'s own preamble, before the corner/quad math above, walks the
  mesh's vertex-grid points and for each one reads its cell's coastal shape (`+0xC` low nibble, table 0x5AA328,
  the same field "Parking and the shore" documents) and skips the whole land-colour computation only when the
  shape's class byte has bit 0x2 set ("open sea", shape 1). Confirms land cells AND shore cells (shapes 0, 2-15
  alike) both go through the ordinary blend/bigfade/cliff pipeline above - a coastline's own steep land-to-seabed
  height delta (the heightmap is per-vertex and continues under the water, level-format.md) legitimately pushes
  `blend` high almost everywhere along a shore, which is why the original shows a visibly rockier/"cracked"
  cliff-table colour right at the coastline: it falls out of the existing blend/cliff formula at a steep edge,
  not a separate shore-specific decal or texture. Only pure open sea is excluded from this pipeline and drawn
  separately - its own water surface, traced this session below.

## Water rendering (watdisp.dat) [exe]
A separate, global asset from the per-theme terrain tables above: `data\watdisp.dat`, 65536 bytes (256x256,
same size class as `disp0-X.dat`'s own noise table), but with **no theme suffix** - one single file shared by
every level, confirmed by its only 4 call sites all being level lifecycle functions (`load_level`,
`load_level_conditional`, and two others) rather than the per-theme asset loaders `al0`/`bigf0`/`cliff0`/`disp0`
use. Loaded (and the water buffers rebuilt) on every level load, not once at engine start.
```text
load: malloc 0x10000 bytes, read the whole file into it, keep the pointer at a fixed global (0x5D45BC) -
  a small state machine (one Ghidra-named function with 3 entry points, plus a 4th separate "load_watdisp_2")
  also allocates two much larger derived caches on the same trigger (0x80000 and 0x28000 bytes, exactly
  65536 x 8-byte and 16384 x 10-byte entries) and fills them with an invalid sentinel - traced 2026-12-08:
  they are the FOOTPRINT marks (a 65536-mark ring and a per-cell list), nothing to do with water; see "Terrain
  shading, footprints, sky and water scroll"
draw (main_landscape_mesh_generation, 0x46CB90's per-vertex body): a vertex whose cell is pure open sea (the
  same coastal-shape test "Parking and the shore"/"is_land_at" uses - land and shore vertices take the real
  heightmap value instead, no watdisp involved) reads watdisp.dat TWICE:
    base = 4096 * z + 16 * x;  k = (turn & 0xFF) * 257                     # corrected 2026-12-08: x16, +0x4C
    index1 = (base - k + 0x4C) & 0xFFFF;  index2 = (base + k) & 0xFFFF
    sample1 = watdisp[index1]; sample2 = watdisp[index2]                  # scrolling in opposite diagonals
    height_offset = (sample1 + sample2) / 8                                # the ripple
    light        = clamp((sample1 + sample2) / 16 + 16, 1, 32)             # the shimmer
```
No fluid simulation: the "wave" look is two reads of one static 256x256 noise texture, scrolling diagonally in
opposite directions as the turn counter advances (wrapping every 256 turns, ~21 s), summed into a small height
perturbation and a brightness value - cheap, fully data-driven, and the reason the pattern both ripples and
visibly "flows" without the engine ever simulating water. `turn % 256 x 257` shifts the sampled texel by (1, 1)
per turn in the packed coordinate space, i.e. the two layers drift along the texture's own diagonal at a
constant rate, one each way - not random per-frame jitter.

**What consumes `height_offset`/`light` downstream, confirmed by [peterderivaz/populous](
https://github.com/peterderivaz/populous)** (a third-party reverse-engineering writeup, not traced independently
this session - README "References"): the sea is drawn through the same static per-cell lighting algorithm the
land uses, EXCEPT both its vertex altitudes and its lighting are different - the vertices' altitude is adjusted
by `height_offset` (not the real heightmap value, confirming "pure open sea... takes... no watdisp involved" above
is about LAND/shore vertices only, not that sea skips watdisp - it reads watdisp INSTEAD of the heightmap), and
the lighting there is computed from those adjusted altitudes rather than the land's own (distance/slope-derived)
scheme - i.e. `light` is a genuine per-vertex dynamic lighting term reacting to the live ripple height, not a
static value. The writeup also explains WHY two counter-scrolling samples, not one: a single scrolling sample
would show "a fixed wave pattern moving in a fixed direction" (a visible prevailing wind); summing two samples
scrolling in opposite directions cancels that net directional drift while still producing "lots of local swirls
and seemingly non-uniform motion" - the sea should read as animated and swirling, never as a frozen static
surface, but never as a simple flow in one direction either.

### Terrain shading, footprints, sky and water scroll [exe, measured]
Traced 2026-12-08; sky mode and the in-view window measured on level 15.

**Object shadow on a cell** (the 0-15 nibble; higher is darker, each step 16 `bigfade` columns):
```text
shade(cell) = min(15, building_term + sum of scenery_term over class-5 objects on the cell)
building_term = type +0x35 (6 for types 1-19, 0 for the guard post), or 6 * stage / 3 while under construction
                (not for the medium/large hut, whose type flag keeps the full 6)
scenery_term  = scenery type +0x13: trees 6, plants 4, head 6, fire 4, wood pile 2, pillar 4, rock 4,
                portal 6, island/bridge 6, types 17-19 6
```
Written only on the footprint cells of the object being placed or removed (buildings: their shape for their facing;
scenery: trees, head, portal and types 18/19 only), then the area is relit. No distance falloff: a tree darkens
only its own cell's vertex, blended into the neighbours by Gouraud shading.

**The table after `cliff0-X.dat` is `data/fade0-X.dat`** (64 rows x 256 palette indices; row 32 identity, below
darker, above brighter). Its 4th per-corner attribute is the fog explored factor (32 if the cell is explored,
else 0): with fog on, each pixel is `fade[interpolated explored][colour]`, so unexplored land fades to black with a
soft one-cell edge.

**Footprints.** There are no steps (corrected 2026-12-29): whoever shows a walk animation leaves marks on EVERY drawn frame,
whatever the animation's frame, right at its own position, with no left or right foot. Only VSTART 0 (wildman), 5 (every follower), 9
(brave carrying wood) and 27 (the unused old shaman) do it: the shaman (VSTART 77-80) and people running from bees (52) leave
none. As positions change once a turn, the trail is one blot of 2 x 2 texels per turn, a turn's walk apart.
Each time (unless option bits turn it off) it stores 4 marks (the position, then 16 units on by -x, -z, +x in turn: a square) in a ring of 65 536 marks, at most 1500 per cell. Each mark adds 3 (cap 12) to a
32x32 texel tile of the cell; the ground there is drawn with `fade[32 + n]`, so footprints lighten the ground.

**Sky (D3D)** (completed and corrected 2026-12-27; scroll, mode and `sky_rows` measured). Three textures per theme, 8-bit
PNG in `data/d3d/`: `DSky0-Xb` the backdrop (RGB, 128x128, three themes 512x512), `DSky0-X1` and `DSky0-X2` the cloud
layers (512x512 RGBA; one X1 has no alpha). Mode 2 draws all three (the default game); mode 0 the backdrop only, when
a layer is missing; mode 1, without a backdrop file, one opaque texture built from palette entries 112-127.
```text
backdrop: the texture stretched once over the screen's width, rows 0..sky_rows. Fixed on screen, not dimmed
          (the RGB fade 255 -> 191 belongs to mode 1's texture only)
layers:   X1, then X2 over it; the same scroll, turn and drift for both, they differ only by s
          colour = source alpha blending, alpha = texture alpha * (255 - 160 * y / 180) / 255

per frame, dt in ms, angles 2048 a turn, positions in map units (65 536 = the whole map = one texture repeat):
    b  = sky_angle - camera_yaw                       # sky_angle before this frame's turn
    dx = 2.125 * dt - camera_x_change                 # the drift: a repeat in 31 s along x, 58 s along z
    dz = 1.125 * dt - camera_z_change                 # camera changes wrapped to +-32 768
    scroll_u += dx * cos b + dz * sin b
    scroll_v += dz * cos b - dx * sin b
    sky_angle += camera_yaw_change / 2                # wrapped to +-half a turn, rounded down

texture coordinates at mesh point (x 0..640 across the screen, y 0..180 from the top to sky_rows):
    row = y * s / 8                                   # s = 1 for X1, 0.75 for X2
    d   = 0.27745 / (35.10 - row)                     # a flat cloud plane seen in perspective
    u0  = (40 - x / 8) * d,   v0 = 0.042 - 71.43 * d  # in repeats
    u   = u0 * cos sky_angle + v0 * sin sky_angle + scroll_u / 65536
    v   = v0 * cos sky_angle - u0 * sin sky_angle + scroll_v / 65536
```
- The formula replaces `skylens.dat` (26 x 81 points of it, equal within 0.0004 of a repeat). The original computes it
  at 31 mesh points only (42 triangles, down to y 192 at the two sides) and interpolates between them.
- `sky_rows` is a screen row, not a horizon. It comes from the camera preset (`VCONFIG0.DAT`, one row per resolution) and
  eases with it: at 640x480, 195 by default, 222 for preset 1, 0 zoomed out (no sky), 343 zoomed in, 222 planet view.
- `dt` is the real time between two frames, not game time: the drift goes on while the game is paused (measured) and
  keeps its pace at any game speed (from the code).
- With "Sky On" off, only the backdrop. The fog level's sky dim rewrites palette entries 112-127 only, and the D3D sky
  textures are rebuilt only at level load, so the PNG skies never dim (inferred).

**Fog "in view"** (the sky dim count) is the number of explored cells under the landscape mesh drawn this frame:
measured on level 15, the mesh window is the camera's view quadrilateral (rotated by yaw), not a disc.

## Sea, shore and land [exe]
There is no height threshold such as "height <= N is sea". One per-vertex bit, recomputed with the terrain
(step 22 of "Order of work inside a turn"), drives both the drawing and the simulation:
```text
per height point p (after any height change around it, and at level load):
    m = max(0, height of p and of its 8 neighbours)
    sea(p) = (m == 0)                    # stored as blend 0; otherwise blend = clamp((max - min) / 8, 1, 127)
per cell (its 4 corner points):
    shape = table[sea bits of the 4 corners]    # 16 shapes: 0 land, 1 open sea, 2-15 shore
per height point p at height exactly 0 whose 4 surrounding cells are all shape 0 (land):
    height(p) = 1                        # a land-locked sea-level point is raised (off under one level flag)
```
- A point is sea only if it AND all 8 neighbours are at height 0 (or below). Every point at height 1 or more is
  land, and so is every height-0 point next to one: the coastline sits one point further out to sea than a plain
  `height == 0` test puts it. A flat land point gets blend 1, never 0.
- Drawing: a sea point is drawn as water, at the ripple height of "Water rendering" (0..62, about 32 on average),
  not at 0; every other point is drawn at its own height. The land colour row is `height + 75`, plus 75 more for a
  land point, so a sea corner of a shore quad takes row 75 and land starts at row 150. In 25 of the 36
  `bigf0-X.dat` themes the rows below about 130-150 are water colours, so low land picks up water-coloured
  speckle through the disp jitter (up to about ±40 rows at that altitude): in level 19's theme (13, `d`) 21 % of a
  height-1 point's pixels, 12 % at height 8, none from about 40.
- Simulation: `is_land_at` and the drowning check read the cell's shape; a shore cell is land only inside an 8 × 8
  mask of 64-unit pixels, and every mask is a band 2 pixels (128 units) wide along the land corners: a cell with
  three land corners is still mostly water. Open sea (shape 1) is all water, shape 0 all land.
- The flooding check of buildings is the one exception: it counts footprint points at height <= 0 directly.
- Level 19: the inlet next to the red boat hut (cell 68, 84) is a block of height-1 points in the level file. In
  the original the boat hut pulls the cells its footprint marks as its water part towards 0, 2 per turn, every
  turn, whatever their current height ("Terrain changes: what reacts"); once the inlet points there are 0 and so
  are their neighbours, they are sea and drawn as water. That is the likely reason the original shows water there
  (unverified: read those heights live a few turns into level 19).
