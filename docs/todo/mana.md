# Mana backlog

Open work on mana (income, distribution, the HUD mana bar). Facts and traced behaviour:
[spells.md](../specs/spells.md) "Mana", [constants.md](../specs/constants.md). Priority tier: 1 (see
[TODO.md](../../TODO.md)). Tick/remove an item in the commit that does it; add what you leave undone. Spells
themselves: [spells.md](spells.md).

## Start
- [ ] A computer tribe's buildings and vehicles masks from its `cpatr` file (bytes 84-87, 132-133; rev/economy.md
  "Where each tribe's starting spell record comes from"), not the header's; and its first charges from
  `START_MANA` poured like the player's, the leftover banked (ours banks it all, `ManaPool::distribute`).
