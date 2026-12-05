# Mana backlog

Open work on mana (income, distribution, the HUD mana bar). Facts and traced behaviour:
[spells.md](../specs/spells.md) "Mana", [constants.md](../specs/constants.md). Priority tier: 1 (see
[TODO.md](../../TODO.md)). Tick/remove an item in the commit that does it; add what you leave undone. Spells
themselves: [spells.md](spells.md).

## Distribution
- [ ] [spec] A cast's mana cost: the original also takes the cost from `incoming` when casting (`incoming -= cost`),
  ours prepays charges. Does a cast take both, or is `incoming -= cost` the whole cost? (pop3-rev-analysis.md
  "Mana rules")
- [ ] [spec] Odd mana in the spell share (pop3-rev-analysis.md "Distribution"): the original splits evenly between
  the learned, unblocked, not-full spells; where does the remainder go? Ours: the first ones in book order.
- [ ] Training stores taking mana back on a negative `incoming` (a cast): blocked on the cast-cost question above
  (`Mana` has no subtraction-from-`incoming` path yet).
- [ ] Training stores counted in the shaman death loss (`GameMap::shaman_died` reads only `pool.bank`): the file's
  "needed + stored building mana" alternative applies only to a controller-type-2 ("human") tribe; blocked on
  modelling controller types (same gap as `training::train_cost` and `COMPUTER_MANA_ADJUST`).

## HUD mana bar
- [ ] [spec] `advisor_eta` is `[ours]` (spells.md "Mana"): decode the global byte the exe scales its pacing estimate
  by (pop3-rev-analysis.md "The mana bar (HUD)"), then follow the exe's own "share the picker returns" instead of
  spreading `advisor_seconds` over `cost`.
- [ ] [spec] The bar's flat-colour flash (two more undecoded flags, not confirmed to be the same signal) and the
  one-shot "mana had nowhere to go this turn" advisor message (its text number too).
- [ ] With `--no-original`, the placeholder costs (`SpellStats::default_for`) are so small that a cheap spell's
  `cost / periods` rounds to 1-2 and the bar reads full long before the spell charges: give the generated-mode
  bar a sensible target (cosmetic; a real `constant.dat` fixes it).
