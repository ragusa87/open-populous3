# Camp fire backlog

Open work on camp fires. Facts and traced behaviour: [buildings.md "Camp fire"](../specs/buildings.md#camp-fire-done-game_corecampfire).
Priority tier: 4 (see [TODO.md](../../TODO.md)). Tick/remove an item in the commit that does it; add what you leave
undone.

- [ ] Hover/selection of a camp fire (a tooltip with who is around it), a hover cursor when units are selected over
  one.
- [ ] The camp fire is the original's Guard Post (pop3-rev-analysis.md "Guard posts (the camp fire)"): a marker the
  selected followers guard in a ring (kind 11), created only for the local player (enemies never see it); own
  unselected people on its cell are scattered (a 12-turn run); smoke and a looping sound 0xC0. Left alone it
  burns out after 3000 turns (about 250 s; ours `ABANDON_TICKS` 60 s guessed), but guards reset its age every 256
  turns so a guarded post never goes out. At most 64 posts (the oldest goes), smoke thinned above 12/21/32.
  Placement: no building/plan, all land, 4 walkable quarter-cells (the 384 slope rule), no scenery but a stump.
  Object 12 is the ground fire, never the post. Ring radius is emergent (not measured).
- [ ] Guard-post groups (same section and "Vault order, guard-post groups and the multiplayer flag"): units hold
  the first queued post until its cell becomes unusable (a building or plan on it, steep or wet ground), then move
  to the next (up to 8 queued with Ctrl).
- [ ] Torches on objects 190-193 (same section): they are the vault of knowledge mesh's own flame faces, always
  drawn; nothing lights them. Draw them on the vault, not on guard posts.
