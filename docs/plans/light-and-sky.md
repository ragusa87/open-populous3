# Light as the original, and a sky of our own

**Status (2026-12-27):** Part A done but for the user's look with an install (step 6). Part B: steps 1 to 3 done, with
the drift on real time and the hovered model flat grey, both as the original (the user's choices). Step 4 rendered
(`TURN=30 just video`). Profiled before and after: no cost seen on the CPU
(performance.md "The new light and sky"). Left: the user's look at both parts, with an install too; then delete this plan.

## Context
- 3D objects are lit by a Bevy sun plus a weak ambient (`camera.rs`, a `DirectionalLight` and `GlobalAmbientLight`): the
  sides turned away from the sun are almost black. The original never does that.
- Buildings and trees leave no shade on the ground (`CellShading`'s shadow part is always 0).
- With `--no-original` the sky is one plain colour.

Decided with the user:
- Light and shade follow the original's rules, in both modes: they are rules and numbers, not art.
- The sky is built and moves as the original's, in both modes, from what is traced. Its pictures without an install are ours. The original's sky images are never shipped nor imitated.

The two parts are independent; either can go first.

## Part A: light and shade, both modes
The rules: objects.md "Shading", rev/camera.md "Object face shading", rev/terrain.md "Terrain shading, footprints, sky
and water scroll".

- [x] 1. The rule as pure functions with tests: a face's normal to its shade (the level's `shade_start` and
  `shade_range`, already parsed by `pop3_format::level`; 28 and 15 for a generated map), the darkening with depth, the
  shade to a colour (no glint: the original computes one but never draws it). The tests are the rows of the two tables in rev/camera.md.
- [x] 2. A material for lit 3D objects applying it in a shader, in place of `StandardMaterial`: original and generated
  buildings, building sites, trees and scenery, totems, stone heads and vault, vehicles. First list every material
  that is not `unlit`. Models loaded from `.glb` files bring their own `StandardMaterial`, to be swapped once loaded
  (`generated_buildings.rs`, `nature.rs`). Flat per face for the original's models; for ours, whose normals may be
  smooth, compare both on a render. The normal is the one we compute from the face's points, not the file's code:
  within 11 degrees of it.
- [x] 3. Remove the Bevy sun and ambient once nothing uses them. Check the discovery scene (`discovery_building.rs`,
  its own camera), the planet view, and the blueprint and site previews, which may count on them.
- [x] 4. (grey for models; people and wood, sprites, keep our outline) The hovered enemy or neutral thing, and any vehicle, drawn flat grey. Today's outline (`hover.rs`) stays
  unless the user prefers otherwise.
- [x] 5. Shade on the ground under buildings and scenery: fill `CellShading`'s 0-15 value from the objects on each
  cell (the terms are in the spec), recomputed when one is placed, built up or removed. Higher is darker: `cell_light` adds it to the
  `bigfade` column, where 255 is the dark end. It stays derived state: no change to `GameMap::checksum`.
- [ ] 6. Before and after renders with `--no-original`, near and far, at four `YAW`s; then the user looks at the same
  with an install. Compare `just profile` before and after.

## Part B: the sky, built and moving as the original, both modes
The rules: rev/terrain.md "Terrain shading, footprints, sky and water scroll", "Sky (D3D)": a backdrop and two cloud
layers, turning at half the camera's rate, sliding as the camera moves and drifting slowly. Today `sky.rs` draws one still
layer, with an install only. It already hides the sky in the planet view and dims it with the fog of war: keep both.

- [x] 1. The movement as pure functions with tests: the sky's angle from the camera's turns, the slide (one repeat over the
  whole map), the drift. (Built on `SimNow`, still in pause: step 2b changes that.)
- [x] 2. (over the whole view, not on a dome) The layers on the dome, moved by step 1, with the traced dimming from top to bottom. With an install, the theme's
  own three pictures (`DSky0-X...`, a reader in `pop3-format`), today's `sky0-X.dat` when they are missing.
- [x] 2b. The drift on real time (`Res<Time>`), as the original [decided 2026-12-27]: it goes on in pause and keeps its
  pace at any game speed. `sky.rs` `move_clouds` reads `SimNow` today, and its test
  `they_drift_with_the_game_s_clock_only` says the opposite. The rest is unchanged: the turn and slide follow the camera,
  a long frame moves nothing. Name the exception where the rule is written (AGENTS.md "World visuals follow simulation
  time", architecture.md "Client: world visuals") and take "the drift stops" out of terrain-textures.md "Sky".
- [x] 3. (flat-shaded clouds made by code, picked by the user) Without an install, our own pictures in the same layers: a blue gradient made in code as the backdrop, and one or
  two cloud pictures with a transparent background, `assets/sky/<name>.png`. From, in order of preference:
  - a free one from the internet, retouched: under a licence AGENTS.md "Licence and original data" accepts, read on the
    picture's own page and not assumed, its source, author and our changes in `assets/CREDITS.md`;
  - one we generate: an image AI, or cloud noise made by code, credited the same way;
  - never one taken or adapted from the original's sky files, a mod of them, or a screenshot.

  What it must be: clouds seen from below, flat on, tiling on all four sides, 1024 x 1024 or so. Most sky pictures
  offered are panoramas (a whole horizon, 2:1), which do not tile this way: look for a cloud texture. No sun in it, as it
  would repeat. Show the user two or three candidates on renders before choosing. A test checks that the edges match.
  `--open-graphics` uses them too, once it exists (open-graphics.md).
- [x] 4. Renders at the default view and low to the horizon, and a `just video` turning the camera, shown to the user.

Later, a suggestion: a few skies (clear, sunset, stormy, night) picked by the level's theme, as each original theme has
its own. The same table from theme to family would serve our terrain (open-graphics.md step 4), and let a custom level
choose its mood by its theme number.

## Docs, with the last step of each part
objects.md "Shading" ("Ours, still" goes), terrain-textures.md, assets.md's Sky row, and the items done removed from
docs/todo/level-data.md "Objects" and docs/todo/terrain.md "Land colour". Then delete this plan and its row.

## Left out
They stay in the backlog: footprints, the fog's soft edge, lights cast by fires and spells. Not wanted: cast shadows, day and night, weather.

## Questions
All answered 2026-12-27:
- The objects' sun is on the terrain's side, +x and +z.
- The darkening with distance is measured and matches the computed table (default zoom).
- The sky's missing numbers are in rev/terrain.md "Sky (D3D)": both layers move alike, ordinary transparency, the
  backdrop is neither moved nor dimmed.
- The clouds go on drifting in pause, as the original's (the user's choice): Part B step 2b.
