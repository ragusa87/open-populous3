# Camp fire backlog

Open work on camp fires. Facts and traced behaviour: [buildings.md "Camp fire"](../specs/buildings.md#camp-fire-done-game_corecampfire).
Priority tier: 4 (see [TODO.md](../../TODO.md)). Tick/remove an item in the commit that does it; add what you leave
undone.

- [ ] Hover/selection of a camp fire (a tooltip with who is around it), a hover cursor when units are selected over
  one.
- [ ] [spec] What a camp fire is for (people gathering? mana?), its burn time when left alone (`ABANDON_TICKS`, 60 s
  guessed), the ring size, the flatness rule, and when object 12 (other logs) is used.
- [ ] [spec] What lights the guard posts' torches (objects 190-193, blended tile 92); then draw them with `flame.rs`
  once guard posts have an original object. The burn-damage flame mechanism is ruled out.
