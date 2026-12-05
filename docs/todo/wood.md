# Wood backlog

Open work on trees and wood. Facts and traced behaviour: [trees.md](../specs/trees.md). Priority tier: 1 (see
[TODO.md](../../TODO.md)). Tick/remove an item in the commit that does it; add what you leave undone.

- [ ] `cut()` takes a whole piece at once; the original's chopping uses the same wood-removal call as burning:
  check whether a chopped tree should shrink continuously like a burning one ([trees.md "Simulation"](../specs/trees.md#simulation-done-game_coretree)).
- [ ] [spec] A brave ordered onto a tree with no wood to spare: is the order refused or redirected to another tree
  when given? (Once chopping, the original never reroutes.) ([trees.md "Simulation"](../specs/trees.md#simulation-done-game_coretree))
- [ ] Trees as obstacles for walking (around full trees?), to check against the original.
- [ ] Wood pieces on the ground: hovering shows no "Wood" text yet; maybe the original's shadow under them
  (`hfx0-0.dat` 22, unconfirmed) ([trees.md "Wood on the ground"](../specs/trees.md#wood-on-the-ground-game_corewood-client-woodrs)).
- [ ] Read each tree's angle (scenery `i16@10`; `Thing::facing` reads byte 8, always 0 for scenery) ([trees.md
  "Simulation"](../specs/trees.md#simulation-done-game_coretree)).
