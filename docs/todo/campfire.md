# Camp fire backlog

Open work on camp fires. Facts and traced behaviour: [buildings.md "Camp fire"](../specs/buildings.md#camp-fire-done-game_corecampfire).
Priority tier: 4 (see [TODO.md](../../TODO.md)). Tick/remove an item in the commit that does it; add what you leave
undone.

- [ ] A hover cursor when units are selected over one of the player's camp fires (no cursor shapes in the client
  yet: [ui.md](ui.md)).
- [ ] The guard ring's dance wave drawn (rev/orders.md "Guard posts (the camp fire)": each guard in slot order plays
  its kind's dance once, 2 turns apart): `campfire::Ring::step` returns the slot dancing, nothing keeps it for the
  client yet.
