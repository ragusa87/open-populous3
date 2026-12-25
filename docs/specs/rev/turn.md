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
- `turns_per_sec` is 12 in a normal game. It is copied from a saved option, and playing a recorded demo ("Rolling
  Demo", 0x4B36E0) forces 14 until it ends, then the option's value is put back.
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
  2. tribe elimination check (itself every 16 turns, "Tribe-out check: every 16 turns" below); every 16 turns
     (after turn 16) the level header's conditional grants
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
 25. failed-route cache countdown (8 slots, (from cell, to cell), 16 turns; rev/people.md "Route planning and
     following")                                          26. scorch marks fade (every 16 turns)
 27. MANA DISTRIBUTION per tribe: reservoir, training buildings, spell charging, the rest banked ("Mana rules")
 28. reincarnation-site intro poll
 29. person activity tag for ONE tribe per turn (turn mod number of tribes)
```
- Everything a person, building, effect or shot does (walking, fighting blows, healing, stranding, breeding,
  training, foundation checks, spell effects, terrain edits) happens inside step 9, in the order the units were
  created (a new unit is put at the head of the list). Nothing orders "people before effects" or the reverse.
- A person's turn in step 9 starts by serving its replan request, if any (0x4D42A0: a new route from where it
  stands), and ends its physics with the route follower (0x4EADC0); rev/people.md "Route planning and following".
- Income (14) and spell charging (27) both come after every unit has run; income first, as "Mana rules" says.
- Terrain edits made in step 9 change heights at once, but blend, shore shape and light are only rebuilt at
  step 22: a unit later in the same pass reads the new heights with the old shore shape.
- Periodic work keys on the global turn (`turn & 15` and so on), except per-unit rhythms, which key on the
  unit's own `class_counter` (incremented just before its handler, so phases differ between units).
- Paused means no turn at all, not a turn with nothing in it: the counter stops.

## Tribe-out check: every 16 turns [exe]
Traced 2026-12-15, static (step 2 above, 0x418E30), with one measured case (rev/people.md "Shaman reincarnation
timing", run E).
```text
runs when turn & 15 == 0 and turn > 16
persons = tribe+0x91D, rebuilt every turn by 0x4ECAC0 from the global unit list: every class-1 unit of the tribe
    except wildmen (type 1), Angels of Death (type 8) and ghosts (+0x11 bit 0x8, counted in +0x9ED); people inside
    buildings and in vehicles count, spirits (class 10) and buildings do not
each active tribe already out (+0x949 != 0, < 96): +0x949 += 16                 # defeat timer, max 97
single player:
    local tribe already out: stop
    local tribe: persons == 0 -> lost
                 +0x93D bit 0x20000 (TRIGGER_LEVEL_LOST, 0x49A1F0) -> every own person takes damage = its life
                     (shield ignored, +0x14 bits 0x8000 / 0x80000 cleared), then lost
    opponents 1 .. num_tribes - 1: persons == 0 and not yet out -> out (+0x949 = 1), cleanup 0x41B8B0
    all opponents out, or local +0x93D bit 0x40000 (TRIGGER_LEVEL_WON, 0x49A1C0) -> won
multiplayer (0x89C661 bit 0x8): any active tribe with persons == 0 -> out (+0x949 = 1, 0x41B8B0; the local
    tribe: lost, whole map revealed); then the alliance check over the survivors (0x9608B6 masks) -> won
```
- Cleanup `0x41B8B0` (a tribe going out): sinks its site's pillars (unless already sunk), puts its buildings on the
  fast decay clock, sets its Angels of Death to life 2, and deletes its shaman spirit (class 10 type 12 with
  `+0x75 == 7`). The two clocks (traced 2026-12-18):
```text
pillars: an effect (class 7 type 0x4D, state 63, 0x515110) with slot = 7; on each of its turns with
    class_counter & 7 == 0: the pillar in that slot (tribe +0xA0D) starts sinking (32 turns of -8), slot -= 1;
    after slot 0 the effect deletes itself
    -> one pillar every 8 turns, slot 7 first; the site is under ground about 88 turns (7.3 s) after the first
buildings (each of the tribe's): +0x9C |= 0x40, accumulator +0x9E = type threshold - 16 * (id & 15)
    every turn while the bit is set: +0x9E += 24 + rand(0..127); the usual wear step then takes 100 wood each
    time it reaches the threshold ("Attacking a building" in combat.md)
    -> first 100 wood within about 3 turns, then 100 wood every ~23 turns (threshold 2000, mean gain 87.5 less
       the 1/4 a turn of healing); a wall (16 000) about 183 turns per 100 wood; the vault (0) never
``` So a tribe whose last unit is a dead shaman waiting to come back goes out at the next check and
  she never returns (measured on level 1: spirit deleted at the next turn divisible by 16, buildings gone).
- **A shaman's death never kills her tribe**, reincarnation off or not: the death handler (0x4D5CF0) only skips the
  spirit (rev/people.md "Shaman reincarnation timing"). The readers of the "reincarnation off" bit (`+0x93D` bit
  0x10000 = byte `+0x93F` bit 0x1, set by `SET_REINCARNATION OFF`, token 1023, cleared by `ON`, 1022) are only:
  the death handler (no spirit), advisor message 0x251 (tribe 0), the cleanup above (skips a
  pillar sink already done), `GIVE_UP_AND_SULK`'s regroup target (no site, no order), the shaman's rebuild-the-site
  task (kind 18 refuses), and Armageddon's start
  (0x4781D0, from its effect 0x4772E0: every live tribe's pillars sink, its ghosts are deleted).
- Only two routines kill a whole tribe at once, neither tied to a shaman's death: the level-lost trigger above
  (local tribe), and 0x4996B0 (Ghidra "clear_tribe_commands", really "remove a tribe", from `process_tribe_cmd`
  and 0x4454D8 / 0x445544, a multiplayer player leaving, seen live: rev/multiplayer.md "Leaving"): another tribe's people each take
  damage = their life and the tribe is marked inactive (`+0xC20 = 0`); for the local tribe it only sets 0x89C661
  bit 0x800000. Both walk the tribe's person list (`+0x881`), housed people included; the housed state (21) lacks
  flag 0x1 in the per-state table 0x5A6F79, so the life step still runs and they die inside (static, not checked
  live).
- Multiplayer lives: `tribe+0xC5B` = the lives option (0x89BC60, front-end choices 0 / 1 / 4 / 10, written per
  tribe by `level_process_hdr_1` 0x486240 when option bit 0x89BC61 & 0x20 is set, else 0); see rev/people.md
  "Shaman reincarnation timing" for how a death spends them.
- A live check worth doing: on a level where an opponent runs `SET_REINCARNATION OFF`, kill only its shaman;
  expected: its other people live on, and it goes out only after the last of them dies, at a multiple of 16.
