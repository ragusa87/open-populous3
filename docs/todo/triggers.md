# Level scripting (triggers) backlog

Open work on the level's trigger things. Facts and traced behaviour: [level-format.md](../specs/level-format.md)
"General (6), model 6, trigger" and "Triggers in the game", [ai-scripts.md](../specs/ai-scripts.md) "Level events".
Priority tier: 2 (see [TODO.md](../../TODO.md)). Tick/remove an item in the commit that does it; add what you leave
undone.

Done (level-format.md "Triggers in the game"): prayer triggers 0/3/5 on totems, library triggers on vaults, trigger
targets (discoveries, effects, hidden things revealed), script-fired `TRIGGER_THING` (`trigger::LevelTrigger`).

- [ ] Trigger semantics (pop3-rev-analysis.md "Level triggers: walk-in, timed, tribe gone, firing and re-arming"):
  types 0/3/5 with `PrayTime` 0 fire when any tribe's person stands in the (2R+1)² square (checked every 4
  turns), otherwise they need praying people; type 1 counts turns to `TriggerCount`; type 2 fires ~96 turns after
  tribe `TriggerCount` is eliminated (or at once if not in play). `RandomValue` gives a 1/N chance; `NumOccurences`
  0 = unlimited; after the first firing `PrayTime += InactiveTime / 4` (0 means 768); `StartInactive` disables the
  trigger for good. Only 2 of the 29 no-object triggers are real walk-ins.
- [ ] Type 0 on a totem vs an empty cell (same section): one rule, decided by `PrayTime`, not by the object: 0
  means presence, more means prayer. Rename level-format.md's "proximity".
- [ ] Walk-in triggers firing on their own (types 0, 1, 2 on no object): deterministic, through `GameMap` state, using
  `cell_radius`, `start_inactive` and `inactive_time` (all read by `pop3-format`, unused). Needs the item above.
- [ ] Level 5's countdown (level-format.md "Level 5's winged death totem"): decode red's cpscr058 (`SET_TIMER_GOING`,
  `HAS_TIMER_REACHED_ZERO`; `pop3-ai-script`'s `ai_script_info`) to learn when the ~15 min timer starts, what
  reaching 0 does and how the totem stops it; then implement the totem's reward (effects 91 and 88) and draw the
  timer on screen (`NativeAi::timer_end` exists, no client draws it; ai-scripts.md "Level events": top right,
  starting one second short).
