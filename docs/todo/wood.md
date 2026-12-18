# Wood backlog

Open work on trees and wood. Facts and traced behaviour: [trees.md](../specs/trees.md). Priority tier: 1 (see
[TODO.md](../../TODO.md)). Tick/remove an item in the commit that does it; add what you leave undone.

- [ ] `cut()` takes a whole piece at once; the original's chopping uses the same wood-removal call as burning:
  check whether a chopped tree should shrink continuously like a burning one ([trees.md "Simulation"](../specs/trees.md#simulation-done-game_coretree)).
- [ ] Wood pieces on the ground: hovering shows no "Wood" text yet; maybe the original's shadow under them
  (`hfx0-0.dat` 22, unconfirmed) ([trees.md "Wood on the ground"](../specs/trees.md#wood-on-the-ground-game_corewood-client-woodrs)).
