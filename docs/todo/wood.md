# Wood backlog

Open work on trees and wood. Facts and traced behaviour: [trees.md](../specs/trees.md). Priority tier: 1 (see
[TODO.md](../../TODO.md)). Tick/remove an item in the commit that does it; add what you leave undone.

- [ ] `cut()` takes a whole piece at once; the original's chopping uses the same wood-removal call as burning:
  check whether a chopped tree should shrink continuously like a burning one ([trees.md "Simulation"](../specs/trees.md#simulation-done-game_coretree)).
- [ ] Gather order on a tree (pop3-rev-analysis.md "Order validation: invisible enemies, wildmen, empty trees"):
  the order keeps the clicked cell, not the tree. An emptied tree is gone or a dormant stump that arms no gather
  order (move cursor). On arrival the brave searches rings 0..8 around the cell (trees only for a tree click, then
  any wood), re-searches around the same cell if its target disappears, and finishes when nothing is left.
- [ ] Trees are not walking obstacles in the original (pop3-rev-analysis.md "Guard posts (the camp fire)"): no walk
  code reads their cell flag; they only block building and guard-post placement. Check ours does not path around
  them. A tree's yaw is the level record's i16 at +0xA (the `Thing::facing` byte-8 read is wrong for scenery).
- [ ] Wood pieces on the ground: hovering shows no "Wood" text yet; maybe the original's shadow under them
  (`hfx0-0.dat` 22, unconfirmed) ([trees.md "Wood on the ground"](../specs/trees.md#wood-on-the-ground-game_corewood-client-woodrs)).
- [ ] Read each tree's angle (scenery `i16@10`; `Thing::facing` reads byte 8, always 0 for scenery) ([trees.md
  "Simulation"](../specs/trees.md#simulation-done-game_coretree)).
