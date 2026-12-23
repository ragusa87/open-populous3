# Terrain backlog

Open work on terrain geometry and the ground/sea shader. Facts and traced behaviour:
[terrain.md](../specs/terrain.md), [terrain-textures.md](../specs/terrain-textures.md) ("Our bake" holds what was
fixed and the dead ends not to retry). Priority tier: 3 (see [TODO.md](../../TODO.md)). Tick/remove an item in the
commit that does it; add what you leave undone.

## Geometry
- [ ] Curvature in a vertex shader sampling an R16 height texture over a static grid (terrain.md "Planet illusion";
  `terrain_mesh.rs` still bends every vertex on the CPU per rebuild). Also unblocks tying the bend to zoom
  ([ai.md](ai.md) "Flybys and camera").

## Land colour
- [ ] Per-cell object shadow: `game_core::shading::CellShading`'s `ambient_nibble` is hardcoded 0, but in the original
  it is a dynamic 0-15 shadow (rev/terrain.md "Terrain shading, footprints, sky and water scroll"): building
  type term 6 (guard post 0; 6 x stage / 3 under construction except medium/large huts) plus a scenery term (trees
  6, plants 4, wood pile 2, ...), capped 15, only on the object's own footprint cells, recomputed on placement and
  removal. Wire a real per-cell source in.
- [ ] The table after `cliff0-X.dat` is `fade0-X.dat` and the 4th attribute the fog explored factor (same section):
  with fog on, unexplored land fades to black with a one-cell soft edge. Our fog shading should match.
- [ ] Footprints (same section): each footstep leaves 4 marks that lighten the ground (`fade[32 + n]`, n <= 12 per
  32x32 tile), up to 65 536 marks; ours has none.
- [ ] Flat land's blend (rev/terrain.md "Terrain land colour: the bigfade row and brightness", "Sea, shore and
  land"): the original stores blend 0 only when the highest of a point and its 8 neighbours is 0 (sea), else
  `clamp((max - min) / 8, 1, 127)`, so flat land above sea level is 1 and its bigfade row height + 150; ours gives
  every flat cell 0 (`shading::general_slope_blend`), so flat plazas take height + 75 and show sea-coloured patches
  (terrain-textures.md "Flat low platforms", level 10's reincarnation plaza). Check what else reads `blend == 0`.
- [ ] Remove the stand-ins the shared `cliff` path replaced, once checked visually against more original levels and
  effects (`just shot`/`just video` with an install): the ash darken step (`terrain_texture` ash coverage, the
  `channels` B channel) and `game-client/src/lava.rs`'s `LavaView` overlay mesh.
- [ ] `game_core::lava::downhill`: read `GameMap::shading.downhill_dir` (the original's frozen precomputed direction)
  instead of its live 8-neighbour recompute; check `lava.rs`'s spread-shape tests first.
- [ ] Consume `fade0-X.dat` (loaded, read by nothing): object/sprite shading and fog of war
  (terrain-textures.md "fade"; see [level-data.md](level-data.md)'s object shading).
- [ ] `procedural_theme::synthetic_cliff`'s own shape (the `blend` axis) never got its pass; only the row/band half was
  recalibrated (terrain-textures.md, "Fallback" paragraph at the end).

- [ ] Sky (same section): D3D sky = backdrop `DSky0-Xb` plus two cloud layers `X1`/`X2` through `skylens.dat` (a
  flat cloud plane in perspective), turning at half the camera's yaw rate, scrolled by camera pan (one repeat per
  map) plus a slow drift, drawn down to a per-preset screen row with an RGB/alpha gradient. Measured: mode 2 and
  "Sky On" in the default game.

## Sea
- [ ] Re-check the sea ripple and its two colours against the original files with an install (only checked against the
  procedural theme, peterderivaz/populous's description and a clean-room screenshot description).
- [ ] `watdisp` scroll (rev/terrain.md "Water rendering"): `base = 4096 z + 16 x`, `k = (turn & 255) * 257`,
  samples at `(base - k + 0x4C) & 0xFFFF` and `(base + k) & 0xFFFF`: cells are 16 texels apart (not 8) and the
  first layer has a fixed +76 offset. Match ours.
