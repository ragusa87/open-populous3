# Level scripting (triggers) backlog

Open work on the level's trigger things. Facts and traced behaviour: [level-format.md](../specs/level-format.md)
"General (6), model 6, trigger" and "Triggers in the game", [ai-scripts.md](../specs/ai-scripts.md) "Level events".
Priority tier: 2 (see [TODO.md](../../TODO.md)). Tick/remove an item in the commit that does it; add what you leave
undone.

Done (level-format.md "Triggers in the game"): prayer triggers 0/3/5 on totems (re-arm lengthening, negative
`NumOccurences`, type 3's delay, walk-ins by `PrayTime`), library triggers on vaults, trigger
targets (discoveries, effects, hidden things revealed), script-fired `TRIGGER_THING` (`trigger::LevelTrigger`),
walk-in, timed and tribe-gone triggers firing on their own (`trigger::Watch`).

- [ ] Forge World (rev/ai.md "Forge World"), once multiplayer has a lobby: while its 30 s start phase runs, skip
  every trigger and the idle helper (no plan join, no house search). Single player is unaffected.
- [ ] `totem::FIRE_DELAY` (50) is confirmed (rev/worship.md "Level triggers...", type 3: 50 turns from the ready
  turn to the gifts, not 101): drop its `[guess]` tag.
- [ ] Effect 91 leftovers (spells.md "Angel of Death", `statue_angel.rs`): the totem's break-up as flying debris
  (ours sinks it) and its sounds (0xC5 every 4 turns, 0xB2 at the rise).
- [ ] [spec] Effect 91 (rev/angel-of-death.md "The statue angel and its squadron (effect 91)", "Not traced"): how
  many turns the shatter takes (ours: `SHATTER_TURNS` 12, a guess) and whether the angel moves sideways during its
  climb-out, cruise and launch (ours: in place).
