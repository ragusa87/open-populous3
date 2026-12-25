# Winning and losing backlog

Open work on the match result and alliances. Facts and traced behaviour: [outcome.md](../specs/outcome.md). Priority
tier: 3 (see [TODO.md](../../TODO.md)). Tick/remove an item in the commit that does it; add what you leave undone.

- [ ] The client assumes the local player is always blue (`units::PLAYER`, `units/mod.rs` line 43): win/lose
  presentation (`game_end::verdict`'s `local`), spell casting, camera and HUD. Multiplayer needs it per session.
- [ ] Shared victory (rev/multiplayer.md "During the match"): the survivors win together only when every pair is allied both
  ways; ours (`Tribes::teams`) also accepts an alliance through a third tribe or declared by one side.
- [ ] The in-game alliance toggle (rev/ui.md "Alliances": Shift or Alt + click on a tribe's colour button, multiplayer
  only, texts 292 / 293). People
  spot enemies while carrying out most orders (rev/combat.md "Auto-attack", radius per order kind): check
  `GameMap::looking` against that table.
