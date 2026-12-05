# Winning and losing backlog

Open work on the match result and alliances. Facts and traced behaviour: [outcome.md](../specs/outcome.md). Priority
tier: 3 (see [TODO.md](../../TODO.md)). Tick/remove an item in the commit that does it; add what you leave undone.

- [ ] The client assumes the local player is always blue (`units::PLAYER`, `units/mod.rs` line 43): win/lose
  presentation (`game_end::verdict`'s `local`), spell casting, camera and HUD. Multiplayer needs it per session.
- [ ] The rest of the alliance-aware rules (outcome.md "Tribes and alliances"; only elimination grouping,
  `attack::attack_goal` and `spotting::first_seen` respect allies): Blast sparing allies except on the last turn,
  spotting during some orders, preacher conversion targeting.
