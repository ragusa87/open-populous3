# Level scripting (triggers) backlog

Open work on the level's trigger things. Facts and traced behaviour: [level-format.md](../specs/level-format.md)
"General (6), model 6, trigger" and "Triggers in the game", [ai-scripts.md](../specs/ai-scripts.md) "Level events".
Priority tier: 2 (see [TODO.md](../../TODO.md)). Tick/remove an item in the commit that does it; add what you leave
undone.

Done (level-format.md "Triggers in the game"): prayer triggers 0/3/5 on totems, library triggers on vaults, trigger
targets (discoveries, effects, hidden things revealed), script-fired `TRIGGER_THING` (`trigger::LevelTrigger`).

- [ ] [spec] Trigger semantics left: what types 0 (proximity), 1 (timed) and 2 (player death) wait for when they
  stand on nothing (the 30 walk-in triggers), and how `TriggerCount`, `InactiveTime` and `StartInactive` play
  (today unread beyond prayer counts and `NumOccurences`).
- [ ] [spec] Type 0 is two things in our code: level-format.md names it "proximity", while `totem.rs` treats a type 0
  trigger on a totem as "any of the tribe's units pray" (98 such triggers). Confirm that the same type means "units
  pray" on a stone head and "a unit walks in" on an empty cell, or what else separates them.
- [ ] Walk-in triggers firing on their own (types 0, 1, 2 on no object): deterministic, through `GameMap` state, using
  `cell_radius`, `start_inactive` and `inactive_time` (all read by `pop3-format`, unused). Needs the item above.
- [ ] Level 5's countdown (level-format.md "Level 5's winged death totem"): decode red's cpscr058 (`SET_TIMER_GOING`,
  `HAS_TIMER_REACHED_ZERO`; `pop3-ai-script`'s `ai_script_info`) to learn when the ~15 min timer starts, what
  reaching 0 does and how the totem stops it; then implement the totem's reward (effects 91 and 88) and draw the
  timer on screen (`NativeAi::timer_end` exists, no client draws it; ai-scripts.md "Level events": top right,
  starting one second short).
