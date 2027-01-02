# Performance (60 fps)

Lasting findings about where the client's frame time goes, what was changed and why, and what was tried and left.
Open work: [../todo/performance.md](../todo/performance.md).

## Baseline measurement
Measured with `just profile` (units sandbox, dev build, headless, tracing on): about 73 ms a frame. The simulation
(`run_ticks`) takes 0.014 ms a frame and all our systems together about 1 ms: the time goes to Bevy's own CPU work
around rendering (render app about 43 ms, extract and asset preparation about 10 ms, transform propagation in
PostUpdate about 5 ms), driven by how we hand it the world. Other costs seen in that trace:
`prepare_assets<GpuImage>` about 3 ms (its extract 1.6 ms: some image prepared again every frame, see "Assets
changed for nothing"),
the mesh allocator about 3 ms (meshes rewritten every frame).

Caveat on `just profile`: a `POP3_START=sandbox-units` capture's top entries are dominated by the headless
video-capture path itself (`video::to_video`, `boot::poll_job<UnitSpritesJob>`), not a steady-state per-frame
breakdown. Our own systems there are cheap (`animate_views` 0.115 ms/call, `respawn_views` 0.235 ms/call,
`markers::animate_markers` 0.099 ms/call); isolating Bevy's render-app bind-group/texture-switch overhead needs a
steadier capture method than the video path. All numbers here are the dev build under tracing; the release build
was never measured.

## Unit sprites: shared atlases
Originally one image, material and quad mesh per animation frame (`units::upload_frame`): each unit its own draw call
and bind group, nothing batched.
- `units::atlas::build_atlas` packs a list of `art::Frame`s into one RGBA image plus a per-frame pixel rect
  (`AtlasRect::uv`), shelf-packed, pure pixel math (no Bevy types), unit-tested.
- `UnitSprites` (`pack_tribe_atlases`/`upload_tribe_atlases`): up to two shared atlases/materials per kind and tribe,
  opaque (`Mask`) and blended (`Blend`), since a `StandardMaterial` cannot mix both `alpha_mode`s. Each frame keeps its
  own small UV-mapped quad into the shared atlas (`FrameAsset`'s shape unchanged, so no caller changed); many
  `FrameAsset`s share one `.image`/`.material` handle: fewer bind groups and texture switches.
- Packing runs off the main thread (`UnitSpritesJob::run`): packing in `install()` measured the "Unit sprites
  installed" boot step at ~880 ms instead of ~23 ms.
- Markers, dust and the volcano rock sprite: `units::upload_frames`, the same opaque/blended split, flat (no
  (pose, direction) nesting, so no background-thread split needed) replaces their per-frame `upload_frame` maps
  (`units/markers.rs` `load_art`, `units/dust.rs` `load_assets`, `volcano_rocks.rs` `load_assets`). `wood.rs` stays on
  plain `upload_frame`: its one sprite has nothing to batch against.
- Measured: profiling the commit before atlas sharing against the one after under the same
  `POP3_START=sandbox-units`/`SELECT=own`/`--no-original` capture, `boot::poll_job<UnitSpritesJob>` (the top entry
  both times) went from 532.0 ms total / 76.0 ms per call to 123.1 ms / 17.6 ms, a 4.3x cut, matching the boot log
  line ("Unit sprites installed in 532 ms" -> "123 ms"). The atlas/material sharing was the real win; per-frame
  steady-state systems were never the bottleneck.
- Not done, judged: true per-instance-UV instancing on one shared mesh (`animate_views`/`respawn_views` still swap
  `Mesh3d`/`MeshMaterial3d` handles every frame). A custom `Material` with per-instance vertex data is a real
  regression risk for a benefit not yet measurable with the capture above; its remaining value is smaller than
  what landed.

## Unit sprites: index atlases
The atlases were ~1.6 GB of uncompressed RGBA with the original art (CPU Scale2x twice, once per tribe). Now ~30 MB
(`palette::tests::originals_index_atlas_bytes_per_kind`): a native-resolution `R16Uint` index atlas per kind shared
by every tribe (`units::palette`; the original shaman has an animation per tribe, so an atlas per tribe), tribes
recoloured in `unit_sprite.wesl` from their colour table, Scale2x done in the shader (`POP3_SPRITE_UPSCALE` = 1, 2 or
4 at build time, 4 by default). Installing a kind takes ~1 ms per frame.

## Startup
The unit sprites (~45k frames with the original art, Scale2x twice each) are a boot job behind the loading screen
(`units::UnitSpritesJob`), each kind and tribe prepared on its own thread (~2 s, was ~10 s serial in the dev build).
The threads slow each other (one tribe ~0.3 s alone, up to ~2 s together). Other loaders (markers, dust, wood,
tooltip icons, cursor) take under 10 ms each.

Our own units (2026 pictures, 27 MB of PNG, 2048 pixels wide and up to 8004 high) took about 19 s of the dev build's
start, all in this job: the kinds were read one after the other, and every pixel's hue worked out again for each tribe. Now
about 6 s (headless, `first-fires`): each kind is read on the thread that prepares it (`prepare_kinds`), and a colour is worked
out once a tribe (`sheets::Recolour`). Decoding is 0.07-0.24 s a kind; the rest is copying the frames once per tribe (2-4 s
with the eight threads together) and indexing them again (about 1 s). The release build was not measured.

## Loading screen stalls (fixed)
Two unyielded main-thread stalls froze the loading screen near its end:
- Building the map: `menu::begin_game`/`boot::GameStep` built a `Start::NewGame` (or sandbox) map synchronously
  (`LevelList::load_current`: parse, build `GameMap`, recompute shading), no frame drawn until it returned.
  `GameMap::load_original`/`generate` and the `sandbox_*` constructors are plain `Send` computation (game-core has no
  Bevy), so the whole build runs as one worker-thread task (`menu::spawn_game_build`, `AsyncComputeTaskPool`),
  polled each frame (`menu::poll_new_game_build`) like `boot::poll_job` polls a `BootJob`. `boot::GameStep` has a
  `Building` step between `Show` and `Built`; the pure `boot::next` keeps returning `Wait` for it (it cannot poll a
  `Task`) and the poll system flips it to `Built`. Every `Start` variant goes this way, the sandboxes included.
- Installing a boot job: `boot::poll_job` ran `J::install` in one call per `BootJob`; with the original art's frame
  counts it could starve the window's event loop (no mouse movement) and, on some drivers, go long enough without a
  swapchain present to trip the GPU driver's timeout and crash. `BootJob::install_step`
  (`InstallProgress::More(output)`/`Done`) is now called once per frame (`JobSlot::Installing(Output)` holds the
  output between calls); `UnitSpritesJob` installs one kind per call, bounding a frame's GPU upload to one kind's
  atlases. `BootStatus::fraction()` gives the install phase its own share (0.9 to 1.0 by chunks done) instead of a
  cap stuck at 0.99. Test: `boot::tests::a_chunked_install_lands_one_piece_per_frame_and_the_bar_climbs_through_it`.
  Both fixes were checked end to end only with generated art (`HEADLESS=1 SHOT_BOOT=1 --no-original` reaches
  `Playing`); their effect on the original's frame counts was not measured (no install at hand).

## Change-only writes (done)
- Health bars: `HealthFill` keeps the fraction it last wrote and calls `mats.get_mut` only when it changed
  (`health_color` is a pure function of it), so the fill materials are no longer prepared again every frame.
- Range ring and blueprint marks skip `put`/`put_mark` when the mesh would equal the last one written (`RingMesh`/
  `MarkMesh` are `PartialEq`, a cache on `Ring`/`BlueprintMark`). The ring's curtain is a continuous time-based
  animation while shown, so it has no unchanged state to skip.
- Transforms: `grounded::place_grounded`'s translation and `tilt_grounded`'s rotation compare before assigning,
  `Visibility` uses `set_if_neq`; `units::pull_to_eye`'s per-child translation/scale the same. Exact equality is the
  right check (`Copy + PartialEq`): the inputs change only when something real does. Not re-measured.

- Ground changes: when the simulation levels ground (land bridge, flatten, braves flattening a site, every few
  ticks) `run_ticks` marks `CurrentMap` changed. Nothing is rebuilt for that alone: every view standing on the
  ground is `Grounded` and set on the new ground every frame. Unit views and shadows come and go with their unit's
  id, a building's view is rebuilt when its own look changes (`buildings::redraw`), and trees, reincarnation
  stones and totems all at once when their list's layout changes (`views::layout_changed` on `nature::tree_layout`,
  `sites::site_layout`, `totems::totem_layout`, with the theme and the game): a new map, a tree or totem added,
  a site turned off.

### Assets changed for nothing
Logging the asset events of each frame (level two-shores, headless, 2026-12-28) showed what was sent again: one image, the
minimap (200 x 192), redrawn once a turn, and on every frame the ground's material, twice (the terrain's, then the
globe's copy), which binds its 9 textures anew. `minimap::draw` now keeps the image when the picture is the same, and
`ground_material::set_uniforms` changes the material only for another turn, height scale or highlighted cell. While the
ground glides after a spell, its two per-cell textures and the terrain mesh still go each frame, as they must. Whether the
minimap was all of the 3 ms measured above (units sandbox, a slow frame per turn) was not measured again.

## Route searches (done)
A search that finds no route floods all the ground its walker can reach, twice (gentle ground first, `path.rs`), and
was asking for each cell's walls, slope and heights dozens of times. `path::Cells` asks once per search; the routes
are the same (identical checksums after 4000 turns). Release build, turns 1-4000, mean and worst turn after the
first (level start):

| Level | Before | After |
|---|---|---|
| 14 | 1.87 ms, 30 ms | 0.63 ms, 6.4 ms |
| 18 | 0.86 ms, 21 ms | 0.65 ms, 5.7 ms |
| 22 | 0.15 ms, 1.7 ms | 0.15 ms, 1.9 ms |

Since then a map of what joins what (`path::Regions`) answers a search without a way at once, and a way over partly
steep cells is searched on half cells (units.md "Pathfinding"). Mean and worst, same turns, before and after that:
level 8 0.14 / 2.8 -> 0.14 / 17 ms, level 14 0.58 / 6.0 -> 0.50 / 11 ms, level 18 0.61 / 6.2 -> 0.70 / 18 ms.

The search on gentle ground is left out when the regions say it would fail: level 8's 17 ms turn is gone.

A computer shaman whose post is out of reach (`ai_station.rs`) flooded the map for each of its 9 cells every 256 turns:
74 ms a time on level 24. It and `NAV_CHECK` ask `path::Regions` now; no turn there is over 12 ms.
A half-cell search takes where one can stand from `path::Regions`, straightening a route looks at each cell once
(`straighten_legs`), and `Heightmap::height_at` wraps once for its four corners: 1500 random walks on each of six of our
levels, release build, mean 0.98 ms a route found before, 0.51 ms after, worst 9.6 and 3.8, the routes the same to the point.

## The new light and sky (2026-12-28)
`just profile` of the same generated map (`GAME_SEED=7 LANDSCAPE=meadow`), before and after the light and sky work, one run
each on a software GPU, so only the CPU side counts and small differences are noise: the main app 27.0 -> 26.1 ms a frame, the
render schedule's CPU part no slower. What the sky adds: its material's specialization check 0.28 ms and `sky::respawn_sky`
0.07 ms a frame. The GPU cost is not measured (needs a real one).

## Terrain mesh (done)
The 129 x 129 mesh was built again and sent on every camera move; now the shader bends a grid that never changes (terrain.md
"Planet illusion"). `PAN=8 just profile` of a generated map (`GAME_SEED=7 LANDSCAPE=meadow GAME_SPEED=0`), median of the last 50
frames, camera moving: `rebuild_terrain` 0.86 ms, the mesh's extraction, allocation and upload 0.50 ms; after, none of
them (each under 0.01 ms). Those 1.4 ms were spent in the dev build; the shader's five texture reads a point are not measured on a real GPU.

## Known costly patterns (open)
