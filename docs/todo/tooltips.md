# Tooltips backlog

Open work on tooltips. Facts and traced behaviour: [tooltips.md](../specs/tooltips.md). Priority tier: 4 (see
[TODO.md](../../TODO.md)). Tick/remove an item in the commit that does it; add what you leave undone.

- [ ] The right-click query's icons (rev/ui.md "Right-click query"): sprites 33, 37 and 38 (kinds 10 and 29, gathering in a
  group) have no order of ours to stand for; a preacher preaching shows no order, its kind in the original not read.
- [ ] Check end to end in a game that a training hut's people row shows the trainee with its current icon and a
  totem's row its counted prayers (`occupancy.rs` fills both; covered by unit tests only).
- [ ] User report, not reproduced: no building or totem tooltips on level 1 (every pilot run showed them; maybe the
  opening flyby moving the camera under a still pointer). If it happens again, get `just cursor-debug`'s output.
