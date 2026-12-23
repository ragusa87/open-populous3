# Mana backlog

Open work on mana (income, distribution, the HUD mana bar). Facts and traced behaviour:
[spells.md](../specs/spells.md) "Mana", [constants.md](../specs/constants.md). Priority tier: 1 (see
[TODO.md](../../TODO.md)). Tick/remove an item in the commit that does it; add what you leave undone. Spells
themselves: [spells.md](spells.md).

## Start
- [ ] Starting charges and spells per tribe (rev/economy.md "Start", "Where each tribe's starting spell record
  comes from"): every tribe starts at 0 charges (the player, each computer from its `cpatr` file's charge bytes, 0
  in all shipped files; every tribe in multiplayer) and charges from `START_MANA` poured as income; a computer's
  learned spells are its `cpatr` file's mask (bytes 80-83, `pop3_ai_script::cpatr`), not the level header's.
  Ours starts the computer tribes full with the level's book (`SpellBook::from_level`, the same for all).
