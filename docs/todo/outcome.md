# Winning and losing backlog

Open work on the match result and alliances. Facts and traced behaviour: [outcome.md](../specs/outcome.md). Priority
tier: 3 (see [TODO.md](../../TODO.md)). Tick/remove an item in the commit that does it; add what you leave undone.

- [ ] The client assumes the local player is always blue (`units::PLAYER`, `units/mod.rs` line 43): win/lose
  presentation (`game_end::verdict`'s `local`), spell casting, camera and HUD. Multiplayer needs it per session.
- [ ] Alliances (outcome.md "Tribes and alliances"): the original tests the acting tribe's own mask only; ours
  `Tribes::same_team` reads either. Matters once an alliance can be one-sided (the in-game alliance toggle). People
  spot enemies while carrying out most orders (rev/combat.md "Auto-attack", radius per order kind): check
  `GameMap::looking` against that table.
