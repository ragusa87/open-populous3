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
  it is a dynamic 0-15 shadow cast by buildings, trees and scenery on or near a cell. [spec] trace the per-object-type
  weighting first (terrain-textures.md "Our bake", brightness column), then wire a real per-cell source in.
- [ ] [spec] A runtime table read after `cliff0-X.dat`, indexed by the cliff output plus a fourth, unidentified
  per-corner fixed-point attribute (in the 32-bit path too): role unknown, and whether our ground shader needs it.
- [ ] [spec] `levl2010.dat` (theme 25): the flat plaza round the reincarnation site at cell (18,126), raw height 88,
  blend 0, reads patches of sea colours (land branch picking water-authored `bigfade` rows; terrain-textures.md "Flat
  low platforms"). Confirm the original shows the same there before changing anything; there is no
  theme table of ours to retune on a real level.
- [ ] Remove the stand-ins the shared `cliff` path replaced, once checked visually against more original levels and
  effects (`just shot`/`just video` with an install): the ash darken step (`terrain_texture` ash coverage, the
  `channels` B channel) and `game-client/src/lava.rs`'s `LavaView` overlay mesh.
- [ ] `game_core::lava::downhill`: read `GameMap::shading.downhill_dir` (the original's frozen precomputed direction)
  instead of its live 8-neighbour recompute; check `lava.rs`'s spread-shape tests first.
- [ ] Consume `fade0-X.dat` (loaded, read by nothing): object/sprite shading and fog of war
  (terrain-textures.md "fade"; see [level-data.md](level-data.md)'s object shading).
- [ ] `procedural_theme::synthetic_cliff`'s own shape (the `blend` axis) never got its pass; only the row/band half was
  recalibrated (terrain-textures.md, "Fallback" paragraph at the end).

- [ ] [spec] How the original draws its sky (a backdrop scrolling with the camera?): untraced, unrelated to the sun
  code, which stays at the flat 147 (terrain-textures.md "Our bake", brightness column).

## Sea
- [ ] Re-check the sea ripple and its two colours against the original files with an install (only checked against the
  procedural theme, peterderivaz/populous's description and a clean-room screenshot description).
- [ ] [spec] The exact addressing of the `watdisp` scroll (`cell_coord x8 -+ (turn % 256) x 257`,
  pop3-rev-analysis.md "Water rendering"): ours is a plain diagonal pixel shift that matches "(1,1) per turn" but not
  necessarily the original's packed-word addressing.
