# Tooltips backlog

Open work on tooltips. Facts and traced behaviour: [tooltips.md](../specs/tooltips.md). Priority tier: 4 (see
[TODO.md](../../TODO.md)). Tick/remove an item in the commit that does it; add what you leave undone.

- [ ] A query for people: the right-click query (tooltips.md "Showing") opens on buildings, trees, totems, vehicles
  and swamps only; a person under the cursor gets none (a unit's tooltip is its health bar today, tooltips.md "Per
  target").
- [ ] Check end to end in a game that a training hut's people row shows the trainee with its current icon and a
  totem's row its counted prayers (`occupancy.rs` fills both; covered by unit tests only).
- [ ] User report, not reproduced: no building or totem tooltips on level 1 (every pilot run showed them; maybe the
  opening flyby moving the camera under a still pointer). If it happens again, get `just cursor-debug`'s output.
