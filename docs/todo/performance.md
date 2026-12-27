# Performance backlog

Open work on performance (60 fps). Facts, measurements and what was tried: [performance.md](../specs/performance.md).
Priority tier: 5 (see [TODO.md](../../TODO.md)). Tick/remove an item in the commit that does it; add what you leave
undone.

- [ ] Unit sprites, per-instance UVs: frames already share atlases and materials per kind and tribe; left: one shared
  quad with a per-instance UV attribute (a custom instanced `Material`) instead of `animate_views`/`sync_unit_views`
  swapping `Mesh3d`/`MeshMaterial3d` handles every frame. Judged risky for a gain not yet measurable
  (performance.md "Unit sprites: shared atlases"); needs a steadier capture than `just profile`'s video path first.
- [ ] Find the image prepared again every frame (`prepare_assets<GpuImage>` about 3 ms, its extract 1.6 ms): the UI
  text atlas of readouts changing every frame? the cursor? the offscreen target?
- [ ] Terrain mesh: the 129 x 129 mesh is rebuilt on every camera move (`world::rebuild_terrain`); rewrite only on a
  real change, or move the planet curve to the vertex shader over a static grid (the mesh allocator's remaining
  ~3 ms share).
- [ ] Unit views carry 7 marker slots and a health bar each, hidden most of the time: spawn markers when shown.
- [ ] Startup leftovers: the threads preparing unit sprites slow each other (one tribe ~0.3 s alone, ~2 s together);
  options: recolour tribes in the shader everywhere, a palette swap, or cache the result. Other loaders (markers,
  dust, wood, tooltip icons, cursor) and the map's own start work (terrain bake, tree meshes) could become boot jobs.
- [ ] Measure the windowed release build (`cargo run --release`): every number so far is the dev build under
  tracing. Re-measure the change-only transform writes too (never measured).
- [ ] A long half-cell search (`path::searched_halves`) takes up to about 17 ms, once or a few times a game (levels 8, 18).
- [ ] Level 24 has one turn of about 76 ms in its first 4000, not spent in route searches: find what it is.
