# Level scripting (triggers) backlog

Open work on the level's trigger things. Facts and traced behaviour: [level-format.md](../specs/level-format.md)
"General (6), model 6, trigger" and "Triggers in the game", [ai-scripts.md](../specs/ai-scripts.md) "Level events".
Priority tier: 2 (see [TODO.md](../../TODO.md)). Tick/remove an item in the commit that does it; add what you leave
undone.

Done (level-format.md "Triggers in the game"): prayer triggers 0/3/5 on totems, library triggers on vaults, trigger
targets (discoveries, effects, hidden things revealed), script-fired `TRIGGER_THING` (`trigger::LevelTrigger`),
walk-in, timed and tribe-gone triggers firing on their own (`trigger::Watch`).

- [ ] Prayer triggers as traced (rev/worship.md "Level triggers: walk-in, timed, tribe gone, firing and
  re-arming"), still ours on totems and vaults: after the first firing `PrayTime += InactiveTime / 4` (0 means 768);
  `NumOccurences` below 0 disables for good; type 3's 51 + 50-turn countdown before it fires; every trigger skipped
  while the landscape-shaping flag is set.
- [ ] Type 0 on a totem vs an empty cell (same section): one rule, decided by `PrayTime`, not by the object: 0
  means presence, more means prayer: a type 0 with `PrayTime` 0 on a totem is still prayer in ours.
- [ ] Effect 91 leftovers (spells.md "Angel of Death", `statue_angel.rs`): the totem's break-up as flying debris
  (ours sinks it) and its sounds (0xC5 every 4 turns, 0xB2 at the rise).
- [ ] [spec] Effect 91 (rev/angel-of-death.md "The statue angel and its squadron (effect 91)", "Not traced"): how
  many turns the shatter takes (ours: `SHATTER_TURNS` 12, a guess) and whether the angel moves sideways during its
  climb-out, cruise and launch (ours: in place).
