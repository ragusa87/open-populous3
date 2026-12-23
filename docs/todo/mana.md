# Mana backlog

Open work on mana (income, distribution, the HUD mana bar). Facts and traced behaviour:
[spells.md](../specs/spells.md) "Mana", [constants.md](../specs/constants.md). Priority tier: 1 (see
[TODO.md](../../TODO.md)). Tick/remove an item in the commit that does it; add what you leave undone. Spells
themselves: [spells.md](spells.md).

## Distribution
- [ ] [spec] Which spells a computer can pay from its bank (rev/economy.md "Mana distribution and cast cost",
  `cast_mode`): the check needs a per-spell flag (record +0x1A bit 0); list the spells that have it. Ours lets every
  learned spell (`GameMap::has_cast`), a guess.

## Start
- [ ] [spec] The computer tribes' starting charges (rev/economy.md "Start"): they keep the level's own per-tribe spell
  charge bytes; which file and offset hold that record? Nothing in level-format.md matches it. Ours starts them full
  (`SpellBook::from_level`, the same book for every tribe).
- [ ] [spec] Starting charges in multiplayer (rev/economy.md "Start"): whether only tribe 0 is emptied when the
  player plays another tribe (each human's tribe?). The single-player case is measured: 3 Blast charges at turn 1.

## HUD mana bar
- [ ] Our own panel's strip (`hud/mana.rs`, `--no-original`) does not flash when mana is wasted
  (`ManaPool::wasted`), as the original panel's does (`panel_fills::mana_flashes`).
