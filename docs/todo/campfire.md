# Camp fire backlog

Open work on camp fires. Facts and traced behaviour: [buildings.md "Camp fire"](../specs/buildings.md#camp-fire-done-game_corecampfire).
Priority tier: 4 (see [TODO.md](../../TODO.md)). Tick/remove an item in the commit that does it; add what you leave
undone.

- [ ] A hover cursor when units are selected over one of the player's camp fires (no cursor shapes in the client
  yet: [ui.md](ui.md)).
- [ ] Guard post ring (rev/orders.md "Guard posts (the camp fire)"): a ring controller per post, radius 608 (224 on
  a side whose 3 cells round the post are unusable), the guards on m = min(n, 100) evenly spaced points (2048 / m
  apart), each taking the nearest free point when the count changes, arriving within 12; the ring turning 45/2048
  a turn for 6 of every 12 turns, shrinking to 152 and back (1 roll in 8 with 4-5 guards, 1 in 16 with 6+), a
  dance wave round it (1 in 16, 6+ guards). Ours: `campfire::RING` 400 with 16 fixed points. Live check of the
  radius first (coordinator).
- [ ] Guard post scatter (same section): only the placing tribe's unselected idle people on the post's cell (not
  those carrying out an order) run off it, straight on a random heading at their walk speed for 12 turns or until
  their first blocked step, then back to idle where they stand (ours: `campfire::SCATTER` 768 away from the
  centre).
