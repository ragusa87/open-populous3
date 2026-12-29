# Terrain

## Model
- `Heightmap` (game-core): `size x size` `u16`, 128 for original maps, 0 = water, max 1024.
- Wraps on both axes (torus): every access goes through `rem_euclid`. No edges anywhere.
- Integer only, so lockstep peers stay identical. `sample()` (float bilinear) is render-only.

## Planet illusion
The world is flat; vertices are bent down with distance from the camera focus:
`y = h * height_scale - k * (dx² + dz²)` (`ground.wesl` `ground_y`, k = 0.011, scale = 1/256, max height 1024 = 4 cells:
the original's, rev/camera.md "Landscape projection", where the bend is applied in camera space).
The mesh is a (2R+1)² grid (R = 64, clipped to a disc) centred on the focus; the focus is the render
origin, so wrapping is free. The planet view's globe is its own mesh, not this one seen from far away (ui-and-editor.md "Planet view"). The grid is drawn with the
game's z mirrored (architecture.md "Handedness", `game_frame`): map cell (x, z) at render (dx, -dz).

The mesh (`terrain_mesh::grid`) is flat and never changes. The vertex shader reads each point's height, and its four
neighbours' for the normal, from a map-sized texture (`terrain_mesh::heights`, exact reads, wrapped), and bends it. The
camera only moves the grid by less than a cell (its transform) and says which cell its middle is on (its mesh tag,
`terrain_mesh::placed`), so scrolling sends no mesh, texture or material: performance.md "Terrain mesh". A change of the ground
writes its cells in that texture, with the ground's other two. The globe's mesh has the same material but its own heights
(the shader's `VERTEX_COLORS` side).

The sim ticks at 12 Hz, rendering at ~60 fps: a changed cell glides from its height before the tick that touched it to its
live height over `SimClock::alpha()` (`world::TerrainGlide`, `terrain_mesh::touch_heights`), as `units::SimClock` does for unit
position and height; else a fast change (Volcano's rise) would jump once every ~5 frames. The next tick's glide takes in the
cells of the one before, which it cut short. A new map (`TerrainDirty`) snaps.

## Brushes
`apply_brush(center, radius, op)` with integer falloff 0..256, returns a `DirtyRect`.
`raise`, `flatten`, `land_bridge` (shortest path around the torus) are built on it.
After an edit, recompute only the dirty rect: normals, walkability, building validity (to do).
