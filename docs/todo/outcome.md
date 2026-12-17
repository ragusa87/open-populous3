# Winning and losing backlog

Open work on the match result and alliances. Facts and traced behaviour: [outcome.md](../specs/outcome.md). Priority
tier: 3 (see [TODO.md](../../TODO.md)). Tick/remove an item in the commit that does it; add what you leave undone.

- [ ] The client assumes the local player is always blue (`units::PLAYER`, `units/mod.rs` line 43): win/lose
  presentation (`game_end::verdict`'s `local`), spell casting, camera and HUD. Multiplayer needs it per session.
- [ ] [spec] Alliances in "spotting during some orders" (outcome.md "Tribes and alliances"): which orders spot,
  and whether they skip allies; and the direction of the original's ally test (the asking tribe's mask, the other's,
  or either; ours: either, `Tribes::same_team`).
