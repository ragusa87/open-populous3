# Level scripting (triggers) backlog

Open work on the level's trigger things. Facts and traced behaviour: [level-format.md](../specs/level-format.md)
"General (6), model 6, trigger" and "Triggers in the game", [ai-scripts.md](../specs/ai-scripts.md) "Level events".
Priority tier: 2 (see [TODO.md](../../TODO.md)). Tick/remove an item in the commit that does it; add what you leave
undone.

Done (level-format.md "Triggers in the game"): prayer triggers 0/3/5 on totems, library triggers on vaults, trigger
targets (discoveries, effects, hidden things revealed), script-fired `TRIGGER_THING` (`trigger::LevelTrigger`),
walk-in, timed and tribe-gone triggers firing on their own (`trigger::Watch`).

- [ ] Prayer triggers as traced (pop3-rev-analysis.md "Level triggers: walk-in, timed, tribe gone, firing and
  re-arming"), still ours on totems and vaults: after the first firing `PrayTime += InactiveTime / 4` (0 means 768);
  `NumOccurences` below 0 disables for good; type 3's 51 + 50-turn countdown before it fires; every trigger skipped
  while the landscape-shaping flag is set.
- [ ] Type 0 on a totem vs an empty cell (same section): one rule, decided by `PrayTime`, not by the object: 0
  means presence, more means prayer: a type 0 with `PrayTime` 0 on a totem is still prayer in ours.
- [ ] Level 5's countdown (level-format.md "Level 5's winged death totem"): decode red's cpscr058 (`SET_TIMER_GOING`,
  `HAS_TIMER_REACHED_ZERO`; `pop3-ai-script`'s `ai_script_info`) to learn when the ~15 min timer starts, what
  reaching 0 does and how the totem stops it; then implement the totem's reward (effects 91 and 88) and draw the
  timer on screen (`NativeAi::timer_end` exists, no client draws it; ai-scripts.md "Level events": top right,
  starting one second short).
