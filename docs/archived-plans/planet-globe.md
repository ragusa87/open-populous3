# Planet view globe

> **Archived 2026-12-11.** This was the `docs/plans/` working file for replacing our aerial zoom-out with the
> original's globe. All eight steps landed (commits 3e1cedc mesh, a444a2c footprints and marks, 82044ae light,
> da9c0f0 transition, a338526 minimap and stars, then this docs pass). Read it as history, not current state: the
> facts are in docs/specs/ui-and-editor.md "Planet view" and shortcuts.md; what is left (globe keys' speed, the
> specular's form, enemy towers' discs and the other leftovers over the marks) is in docs/todo/ui.md.
> Corrections: `CameraRig::aerial` and `GLOBE_VIEW` named below are gone (`CameraRig::globe`, `camera::globe_view`);
> the globe did not get its own orthographic camera (see step 3); the flat end's 21 / 18 px a cell are on the
> original's 480 lines and scale with the window (step 6).

Replace our aerial zoom-out (`CameraRig::aerial`: the ground camera pulled back to pitch 1.35, distance 115) with
the original's globe: pop3-rev-analysis.md "Minimap and planet view" "Planet view" has the numbers (projection,
light, input, transition, what it shows); ui-and-editor.md "Planet view" says what we draw today. The marks
(`planet_view/marks.rs`, `draw.rs`), footprints, tower rings and stars stay; what changes is where they land and
what they are drawn over.

## What the player gets
- Enter (or a right click on the minimap) opens the globe: north-up always, no zoom, radius 0.4 x screen height,
  centred in the screen right of the panel, an 80-cell hemisphere around the camera focus, smooth (no relief),
  lit from the upper right with a bright rim, over the starfield.
- A left drag turns it (25/R cells per pixel); on release the last frame's move (at most 4 cells a frame) keeps it
  turning with no friction; a plain click stops it. The stars scroll with the turn (1/8..1/2, `stars::speed`).
- Arrow keys turn it too [ours: the spec does not say what keys do on the globe; a `[spec]` question in
  docs/todo/ui.md]. Same speed as the ground camera's pan, north-up (Up = +z), no yaw.
- A right click on the sphere turns it the shortest way to that cell over N frames, then zooms in there.
- Enter or a right click on the minimap zooms back in at the cell under the globe's centre, with the camera's
  saved pitch, distance and yaw (the view the player had before opening it, at the new place).
- The transition both ways, about 0.75 s (N = 3/4 of the frame rate, even, 8..32): in, the camera blends to its
  highest preset and the yaw eases to 0 over N frames, then the flat-to-sphere morph over 6 frames; out, the
  morph back (6 frames, N/2 after a jump), then pitch/distance/yaw blend back over N frames. Music paused and
  sounds stopped during it; the game keeps running. Shift or Ctrl + Enter switches at once.
- The minimap stays on screen but ignores clicks while the globe is open.

## Approach
The globe is its own picture, not the ground camera seen from far: the original draws it with its own mesh in
screen space (a 4-cell grid, smooth, the terrain's colours), so ours does the same.
- **Globe mesh:** a grid over the 80 x 80 cells around the globe centre (4-cell steps, finer near the rim and the
  centre as the original's), its vertex uvs the absolute map cells / map size like the terrain's, drawn with the
  ground material so the ground colours, fog fade and the no-original theme come for free. Vertex positions are
  computed on the CPU each frame in screen pixels (a few hundred vertices: cheap): `projection::to_screen` for
  the sphere, `flat` (21 px per cell in, 18 out) for the morph's other end, blended by `t`. No vertex-shader
  curvature needed for this (docs/todo/terrain.md's item stays about the ground view).
- **Its camera:** the game camera itself, the mesh a child of it in front of the stars on `GLOBE_LAYER` (step 3);
  the game camera sees only that layer and the stars while the globe is shown.
- **Light:** the original's per-vertex shade (`L`, `shade` in the spec, 32 neutral) as a vertex colour the ground
  material multiplies in, fading to neutral on the way out. Needs a small `ground.wesl` hook (`@if(GLOBE)` or a
  uniform), the only shader change.
- **Marks:** `draw.rs` projects with the globe's `to_screen` instead of `Camera::world_to_viewport` when the
  globe is open, hides what is past 40 cells, and scales each mark: full size within R/sqrt(2), shrinking to half
  at the rim. Footprints and tower rings become 2D too: drawn into the globe mesh's space (same projection) rather
  than on the 3D ground (`footprints.rs`' `ground_point`).
- **State:** `CameraRig` gets a `Globe { centre: Vec2, spin: Vec2, phase: Phase }` (or a separate resource) in
  place of `aerial: bool`; `Phase` = `Rising(frames) | Morphing(t) | Open | Unmorphing(t) | Settling(frames)`.
  The globe centre is written into `rig.focus` every frame, as the original does, so scripts, sound and the
  minimap keep reading the focus. Everything that reads `rig.aerial` today (`grep -rn aerial crates/game-client`:
  selection, tutorial skip, `IS_PLAYER_IN_WORLD_VIEW`, sky clear, camera debug, dev toggle) reads "globe open".
  The transition is UI (camera) time, `Res<Time>`, not sim time.

## Steps
1. [x] `planet_view/projection.rs`, pure, tested: `to_screen(d, r) -> Option<Vec2>` (inverse stereographic,
   `centre + d * 80R / (|d|^2 + 1600)`, y flipped, `None` past 40 cells), `to_map(p, r) -> Option<Vec2>`
   (the inverse; `None` off the sphere), `wrapped(cell, centre)` (signed torus offset), `mark_scale(p, r)`,
   `shade(n)` (the light formula), `morph(sphere, flat, t)`. Round trip and rim tests.
2. [x] Globe state and input, pure where possible (`planet_view/globe.rs`): the phases and their frame counts,
   drag (25/R cells per pixel, last-frame momentum capped at 4 cells, click stops), arrows, right click turning
   the short way over N frames then zooming in; Enter / Shift+Enter / Ctrl+Enter. Replaces `toggle_aerial`'s
   pitch-1.35 zoom-out; the ground view is restored from what `saved` holds now plus the yaw.
   Done: `Globe` (phases `Rising`/`Morphing`/`Open`/`Unmorphing`/`Settling` in seconds: N = 0.75 s, the morph's 6
   frames 0.2 s and the 4 cells a frame spin cap 120 cells/s both at 30 fps [guess]), `CameraRig::{globe,
   in_globe, open_globe, close_globe, toggle_globe, advance_globe}`, `camera::globe_input`, the `AerialNow`
   shortcut (Shift/Ctrl + Enter). The drag reads the pointer against `projection::Disc` although the stand-in
   does not draw it; the right click still picks the ground with the 3D ray (step 3: `Disc::to_map`). Left clicks
   do not select while the globe is up (`selection.rs`).
3. [x] The globe mesh and its camera, ground material, no light yet; `just shot` with `AERIAL=1` shows the globe.
   Done: `globe_mesh.rs`. [ours] rings round the centre (each at most 2 cells and 1/24 of the radius deeper, 128
   points round) instead of the original's split 4-cell grid: a round rim, small cells where the projection
   squeezes them. No second camera: the mesh is a child of the game camera 400 in front of it (the stars are at
   800), on `GLOBE_LAYER`, its window pixels put into camera space each frame (`in_camera`), as the starfield
   does; the game camera sees only `GLOBE_LAYER` and the stars while the globe is shown (the 3D ground, sky and
   footprints are off). Its material is a copy of the terrain's (`globe_material`: no sea ripple, no dev grid,
   no hover highlight), refreshed when the terrain's changes. Also done here: the marks are placed through the
   disc (`screen_of`, following the morph, hidden past 40 cells; not sized yet), and a right click picks its cell
   with `Disc::to_map` (`cell_under`). `AERIAL` keeps its meaning; no `GLOBE_T` (step 6 if the morph needs it).
   Lavapipe `just shot` with `--no-original`: about 3.5 min including the build, no slower than before.
4. [x] The globe's light (vertex colour + the `ground.wesl` hook) and the rim. Done: `globe_mesh::vertex_light`
   (r multiply, g add, from `projection::tint`), applied in `ground.wesl` under `@if(VERTEX_COLORS)` (only the
   globe mesh has colours) on the palette's scale; scale 64 as the spec's correction; the specular's form is a
   guess (`[spec]` in docs/todo/ui.md).
5. [x] Marks sized by `mark_scale` (placed already, step 3); footprints and tower rings drawn through the
   projection on `GLOBE_LAYER`. Done: `footprints::triangles` places each cell corner and ring point through the
   same projection and morph as the globe, 1 in front of it, leaving out a cell or ring segment with a point past
   the rim; marks shrink by `mark_scale` on the sphere, full size on the morph's flat end (`draw::rim_scale`).
   `PLANET_LAYER` and `both_views` are gone: no camera saw them once the 3D ground was off in the planet view.
6. [x] The transition: (camera rise and yaw ease done in step 2) the morph both ways, N/2 after a jump, music pause and sound stop
   (audio.rs), the instant switch. Done: the morph's timing was already in `Globe` (step 2); the flat end now
   scales with the window (21 / 18 px a cell on 480 lines); the rise ends looking straight down at the distance
   where the ground shows the flat end's scale (`camera::globe_view`, replacing `GLOBE_VIEW`), so the 3D view and
   the morph meet at the same size; `audio::hush` pauses the music and fades the effects out while
   `Globe::in_transition`. Left as is: the flat end centred on the disc (right of the panel) while the ground view
   centres the focus in the window, a sideways move of half the panel during the morph (the original's layout).
7. [x] The minimap ignores clicks while open; stars scroll with the spin instead of the yaw and pan. Done:
   `minimap::click` (left clicks ignored while the globe is up or on its way; a right click in the circle opens
   or closes it); `stars::turn` from the focus alone (the yaw is 0 on the globe), its y flipped so the stars drift
   with the surface.
8. [x] Docs: ui-and-editor.md "Planet view" (the globe instead of the zoom-out stand-in), shortcuts.md (Enter,
   Shift+Enter, the arrows on the globe), terrain.md's "aerial zoom-out = a globe" line, assets.md row if the
   look changes; remove the globe item from docs/todo/ui.md, update TODO.md and roadmap.md; delete this plan.

## Open questions
- Arrow keys on the globe: the original pans it north-up (no rotation), see docs/todo/ui.md.
- With `--no-original` the theme is ours; nothing extra needed beyond the ground material.
