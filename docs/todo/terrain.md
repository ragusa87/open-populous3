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
- [ ] The table after `cliff0-X.dat` is `fade0-X.dat` and the 4th attribute the fog explored factor (same section):
  with fog on, unexplored land fades to black with a one-cell soft edge. Our fog shading should match.
- [ ] [spec] Footprints: on which frames of each kind's walk a step falls, and whether the foot point is aside of the person
  (ours: every 110 units, 22 aside, terrain-textures.md "Footprints").
- [ ] Remove the stand-ins the shared `cliff` path replaced, once checked visually against more original levels and
  effects (`just shot`/`just video` with an install): the ash darken step (`terrain_texture` ash coverage, the
  `channels` B channel) and `game-client/src/lava.rs`'s `LavaView` overlay mesh.
- [ ] `game_core::lava::downhill`: read `GameMap::shading.downhill_dir` (the original's frozen precomputed direction)
  instead of its live 8-neighbour recompute; check `lava.rs`'s spread-shape tests first.
- [ ] Consume `fade0-X.dat` (loaded, read by nothing): object/sprite shading and fog of war
  (terrain-textures.md "fade"; see [level-data.md](level-data.md)'s object shading).
- [ ] `procedural_theme::synthetic_cliff`'s own shape (the `blend` axis) never got its pass; only the row/band half was
  recalibrated (terrain-textures.md, "Fallback" paragraph at the end).

## Sea
- [ ] Re-check the sea ripple and its two colours against the original files with an install (only checked against the
  procedural theme, peterderivaz/populous's description and a clean-room screenshot description).
- [ ] `watdisp` scroll (rev/terrain.md "Water rendering"): `base = 4096 z + 16 x`, `k = (turn & 255) * 257`,
  samples at `(base - k + 0x4C) & 0xFFFF` and `(base + k) & 0xFFFF`: cells are 16 texels apart (not 8) and the
  first layer has a fixed +76 offset. Match ours.
