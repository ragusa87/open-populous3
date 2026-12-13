# Turns and the order of work

Part of the original engine analysis ([index](README.md)).

## Turns and timing [exe]
```text
step_ms = 1000 / turns_per_sec                    # 1000 / 12 = 83 (integer)
loop:
    if GetTickCount() > next_turn_time:
        repeat 1 + extra_turns times: run one game turn (turn += 1)
        next_turn_time += step_ms                 # at most 4 catch-up steps per frame
    render
```
- `turns_per_sec` is 12 in a normal game. It is copied from a saved option, and one code path forces 14 for a
  while (not traced).
- `extra_turns` is 0 in a normal game. It is clamped to 0..4, or 0..32 with a flag set: probably a fast-forward or
  cheat (unverified).
- Measured under Wine by reading the turn counter from `/proc/<pid>/mem` once a second: +12 per second in a level,
  `turns_per_sec` 12, `extra_turns` 0. Before the level ran normally (loading, intro), the counter moved 1-3 per
  second.
- A turn is therefore 1/12 s. 16 turns (one mana income) is 1.33 s, and 1000 turns is 83 s.

## Order of work inside a turn [exe]
One main-loop step (`main_loop_outer`) handles the tribe commands, then runs the turn itself (`main_loop_inner`)
once (or `1 + extra_turns` times, "Turns and timing"). Everything runs in this order:
```text
step:
  1. pop each tribe's queued command into its active slot (the local player's from its ring buffer,
     a computer tribe's from its scripted record); no turn due -> stop
  2. run every tribe's active command (process_tribes_cmd, all game modes)
  3. stage the local player's newest UI command and push it onto the ring buffer, clear the staging
     -> a click made now is run at step 2 of a later step, never in the turn it was made
  4. repeat 1 + extra_turns times:
       computer tribes' native AI (one tick each, skipped under a level flag)
       a small global countdown (unidentified)
       the turn below

turn:
  0. paused: nothing at all, the turn counter does not move
  1. turn += 1; per-tribe byte countdown; per-turn statistics reset; "a fight involving you" alert re-armed
  2. tribe elimination check; every 16 turns (after turn 16) the level header's conditional grants
  3. command groups whose target unit is gone are marked lost
  4. wood-search pacing (tree re-scans)                     5. a small countdown list (unidentified)
  6. formations (each formation controller holds its members at their slots)
  7. pre-fights (challenges), each one's turn
  8. fights (melee rings), each one's turn, then the battle-loop sound level
  9. THE UNIT PASS: every unit whose state is not 0, in list order, newest first:
       class_counter += 1, then its class handler - person, building, creature, vehicle, scenery,
       general, effect, shot, shape, controller, spell; kinds are interleaved, not grouped;
       a unit created during the pass first runs next turn
 10. the guard list (buildings, some effects and shots, guard controllers): a second, class-specific turn
 11. melee-ring command groups re-linked to their controller
 12. per tribe with a shaman: her escort group (command-group kind 30) upkeep
 13. local-only units (cursor markers, sparkles made by the HUD/renderer): class_counter += 1, handler
 14. tribe recount (every per-tribe list and headcount rebuilt) and mana INCOME (every 4 turns)
 15. sun-angle tick (off in normal play)
 16. deferred deletion: a deleted unit waits its own countdown, then goes back to the free pool
 17. an unidentified list upkeep                           18. tower coverage map, only when flagged
 19. triggers forget their dead things; a trigger with none left is deleted
 20. the tracked person is forgotten once dead
 21. per flagged tribe, every 16 turns: scripted orders re-issued
 22. TERRAIN: every cell queued by this turn's height changes recomputed (blend, downhill, sea/shore shape,
     light, "Sea, shore and land")
 23. autosave every 64 turns (option)                     24. combat alerts expire
 25. failed-route cache countdown                         26. scorch marks fade (every 16 turns)
 27. MANA DISTRIBUTION per tribe: reservoir, training buildings, spell charging, the rest banked ("Mana rules")
 28. reincarnation-site intro poll
 29. person activity tag for ONE tribe per turn (turn mod number of tribes)
```
- Everything a person, building, effect or shot does (walking, fighting blows, healing, stranding, breeding,
  training, foundation checks, spell effects, terrain edits) happens inside step 9, in the order the units were
  created (a new unit is put at the head of the list). Nothing orders "people before effects" or the reverse.
- Income (14) and spell charging (27) both come after every unit has run; income first, as "Mana rules" says.
- Terrain edits made in step 9 change heights at once, but blend, shore shape and light are only rebuilt at
  step 22: a unit later in the same pass reads the new heights with the old shore shape.
- Periodic work keys on the global turn (`turn & 15` and so on), except per-unit rhythms, which key on the
  unit's own `class_counter` (incremented just before its handler, so phases differ between units).
- Paused means no turn at all, not a turn with nothing in it: the counter stops.
