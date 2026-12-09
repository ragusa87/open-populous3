# Mana backlog

Open work on mana (income, distribution, the HUD mana bar). Facts and traced behaviour:
[spells.md](../specs/spells.md) "Mana", [constants.md](../specs/constants.md). Priority tier: 1 (see
[TODO.md](../../TODO.md)). Tick/remove an item in the commit that does it; add what you leave undone. Spells
themselves: [spells.md](spells.md).

## Distribution
- [ ] Income cadence (pop3-rev-analysis.md "Income", measured): the original adds mana every 4 turns (its gate
  reads a fixed 3, never the file's `MANA_UPDATE_FREQ` 15), 4 times as often as ours; switch `GameMap::mana_income`
  to every 4 turns (in our 10 ticks/s, about every 3.3 ticks) and re-check the mana bar's `advisor_eta` periods.
- [ ] A cast's cost (pop3-rev-analysis.md "Mana distribution and cast cost"): a human cast takes one charge and no
  mana; only the AI's mana-paid cast puts `-cost` into `incoming`. A human tribe never banks: mana no spell or
  training building takes is lost each turn (`START_MANA` goes into `incoming`). Check ours against both.
- [ ] Odd mana in the spell share (same section): spells are served in spell id order (not book order); the
  remainder of `incoming / n` stays in `incoming` and is re-split only if a spell filled up in that pass, else
  lost. A spell that fills hands its leftover back and restarts the split.
- [ ] Training stores taking mana back on a negative `incoming` (same section): each training building gives back
  `(debt / 2) / n_training`, capped at its store, then the debt is taken from the spells' poured mana (never from
  charges); the rest of the debt is dropped. Only the AI cast and the shaman death loss make a debt.
- [ ] Training stores counted in the shaman death loss (`GameMap::shaman_died` reads only `pool.bank`): the file's
  "needed + stored building mana" alternative applies only to a controller-type-2 ("human") tribe; blocked on
  modelling controller types (same gap as `training::train_cost` and `COMPUTER_MANA_ADJUST`).

## HUD mana bar
- [ ] `advisor_eta` (pop3-rev-analysis.md "The mana bar (HUD)"): the byte is `turns_per_sec` (12);
  `eta = best.cost * n / (turns_per_sec * best.OPT_S / 4) + T`, `best` the costliest spell still charging, `n` the
  spells charging, `T` the training half-share per training building; not rewritten when nothing charges.
- [ ] The bar's flash and "wasting mana" message (same section and "Mana distribution and cast cost"): when income
  has nowhere to go because every not-full spell is blocked (no training building took any), the whole bar blinks
  in the tribe colour (frame counter / 6 phase) for that turn, and text 1187 shows once. Message 605 (charge rate
  too low) shows once when `eta * 38 / 256 >= last_income` after turn 1440.
- [ ] With `--no-original`, the placeholder costs (`SpellStats::default_for`) are so small that a cheap spell's
  `cost / periods` rounds to 1-2 and the bar reads full long before the spell charges: give the generated-mode
  bar a sensible target (cosmetic; a real `constant.dat` fixes it).
