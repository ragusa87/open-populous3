# Tooltips backlog

Open work on tooltips. Facts and traced behaviour: [tooltips.md](../specs/tooltips.md). Priority tier: 4 (see
[TODO.md](../../TODO.md)). Tick/remove an item in the commit that does it; add what you leave undone.

- [ ] A query for people: the right-click query (tooltips.md "Showing") opens on buildings, trees, totems, vehicles
  and swamps only; a person under the cursor gets none (a unit's tooltip is its health bar today, tooltips.md "Per
  target").
- [ ] Check end to end in a game that a training hut's people row shows the trainee with its current icon and a
  totem's row its counted prayers (`occupancy.rs` fills both; covered by unit tests only).
- [ ] Hover picks a building behind the horizon: in the tutorial, zoomed from the globe onto open sea, the vault of
  knowledge out of sight was hovered and its tooltip shown over the water (`hover.rs` `model_on_screen` tests the
  model's screen box, not whether the planet's curve hides it).
