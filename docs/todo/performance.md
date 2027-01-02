# Performance backlog

Open work on performance (60 fps). Facts, measurements and what was tried: [performance.md](../specs/performance.md).
Priority tier: 5 (see [TODO.md](../../TODO.md)). Tick/remove an item in the commit that does it; add what you leave
undone.

- [ ] Unit sprites, per-instance UVs: frames already share atlases and materials per kind and tribe; left: one shared
  quad with a per-instance UV attribute (a custom instanced `Material`) instead of `animate_views`/`sync_unit_views`
  swapping `Mesh3d`/`MeshMaterial3d` handles every frame. Judged risky for a gain not yet measurable
  (performance.md "Unit sprites: shared atlases"); needs a steadier capture than `just profile`'s video path first.
- [ ] Startup leftovers: the threads preparing unit sprites slow each other (one tribe ~0.3 s alone, ~2 s together);
  options: recolour tribes in the shader everywhere, a palette swap, or cache the result. Other loaders (markers,
  dust, wood, tooltip icons, cursor) and the map's own start work (terrain bake, tree meshes) could become boot jobs.
- [ ] Our units' start, still about 6 s in the dev build: the PNGs already hold colour indices, so take those as they are and
  recolour only the 256-colour table per tribe, instead of four RGBA copies indexed again (performance.md "Startup").
- [ ] Measure the windowed release build (`cargo run --release`): every number so far is the dev build under
  tracing. Re-measure the change-only transform writes too (never measured).
- [ ] Human check with an install: level 18's turn 1472 (four long half-cell searches, 18 ms before searches took half the time,
  performance.md "Route searches"): still felt?
