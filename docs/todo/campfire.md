# Camp fire backlog

Open work on camp fires. Facts and traced behaviour: [buildings.md "Camp fire"](../specs/buildings.md#camp-fire-done-game_corecampfire).
Priority tier: 4 (see [TODO.md](../../TODO.md)). Tick/remove an item in the commit that does it; add what you leave
undone.

- [ ] Hover/selection of a camp fire (a tooltip with who is around it), a hover cursor when units are selected over
  one.
- [ ] The camp fire is the original's Guard Post (rev/orders.md "Guard posts (the camp fire)"): created only for
  the local player (enemies never see it); smoke and a looping sound 0xC0, smoke thinned above 12/21/32 posts. Its
  age, guard reset, cap, placement rule, scatter and standing guards are in (buildings.md "Camp fire"). Object 12
  is the ground fire, never the post.
- [ ] [spec] The guard post's circle radius (rev/orders.md "Guard posts (the camp fire)": emergent, guards all aim
  at its centre): how far out do guards end up standing, for 1, 4 and 12 guards? Ours keeps `campfire::RING` (400,
  a guess) with 16 fixed points.
- [ ] [spec] How far the people on a newly lit guard post's cell run off it (rev/orders.md "Guard posts (the
  camp fire)": a 12-turn state, its target or speed not traced): ours walks them `campfire::SCATTER` (768, a guess)
  away from its centre. Which units (own tribe only? those already guarding?) and where to (a fixed distance, a
  random point, the nearest free cell)?
- [ ] Guard-post groups (same section and "Vault order, guard-post groups and the multiplayer flag"): units hold
  the first queued post until its cell becomes unusable (a building or plan on it, steep or wet ground), then move
  to the next (up to 8 queued with Ctrl).
- [ ] Torches on objects 190-193 (same section): they are the vault of knowledge mesh's own flame faces, always
  drawn; nothing lights them. Draw them on the vault, not on guard posts.
