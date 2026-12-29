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
- [ ] Smoking ground (rev/worship.md "Smoking ground, and what a script can do about it"): show the effects 0x4F, 0x4B and
  0x55 a trigger reveals, until they are deleted, and add `DELETE_SMOKE_STUFF` to `ai_script.rs`. The heights, the Volcano (not an
  Earthquake, as was remembered) and the trigger need nothing new. Our campaign's level 5 needs it (docs/campaign/README.md). Check: the section's own.
