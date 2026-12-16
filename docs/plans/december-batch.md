# December batch: tribe-out, AI marker tasks, huts and repairs, formations, original menu look

**Status (2026-12-16):** planned, nothing done. Next: step 1.

Five topics whose specs landed in the 2026-12-15 analysis (commit 5aa7d9c). One commit per step, each with its
tests, its spec text moved over and its backlog line removed. The original menu look (step 5) has its own plan,
[main-menu.md](main-menu.md) "Later slices": this file only orders it after the rest.

## 1. Tribe-out (docs/todo/ai.md, outcome.md "Automatic elimination", rev/turn.md "Tribe-out check: every 16 turns")
- [ ] 1a. Remove `GameMap::die_with_shaman` and its call in `GameMap::tick`: a tribe with reincarnation off keeps
  its people; its shaman just never comes back. Rewrite outcome.md's "Ours:" paragraph; tests: reincarnation off,
  shaman dies, braves live on, level goes on.
- [ ] 1b. `check_elimination` every 16 turns (turn % 16 == 0, turn > 16), a tribe out with no living person: people
  inside buildings and vehicles count; wildmen, angels, ghosts and spirits do not (`tribe_wiped_out`). Going out
  removes its pending shaman spirit. Check which tests rely on the instant check (outcome.rs, levels, game_end).
  The site's pillars sinking and the buildings' fast decay: backlog item if not cheap.
- Open: does `game_end.rs`/the client assume the instant check anywhere (the Victory dialog timing)?

## 2. AI marker tasks (docs/todo/ai.md "Native engine", rev/ai.md "Rally, preach and convert at a marker")
- [ ] 2a. `SEND_ALL_PEOPLE_TO_MARKER` (`GameMap::ai_send_all_to`): every living person but the dying (shaman,
  busy, housed, boarded included; no wildmen); one point: the first walkable land cell along a 23-try outward
  square spiral round the marker, 2x2-snapped; none found: nobody moves; ghosts get nothing; no state gate, two
  calls queue two rallies. Housed/boarded people: out by the door, then the move [guess, as the backlog says].
- [ ] 2b. `PREACH_AT_MARKER` (`GameMap::ai_preach_at`) as task 11: skip when an own person already preaches on that
  cell or a preacher is ordered there; gates (`STATE_PREACH`, no other preach task of the tribe, a preacher, more
  than 4 of 10 task slots free: map onto however ours counts AI tasks, note the mapping); the nearest eligible
  preacher (at rest incl. housed, tower garrisons/ghosts/staffed occupants out); an attack walk to the cell, then a
  sermon there repeating until re-tasked; no return.
- [ ] 2c. `CONVERT_AT_MARKER` as a one-shot target for a new get-wildmen task (`STATE_SHAMAN_GET_WILDS`): drop the
  `SPELL_ATTACK` errand; the task runs only while a wildman exists, the shaman at rest at its start; walk to the
  target, drift it toward the densest wildmen (radius-3 squares, +-6 steps), cast Convert in range when mana and
  the recent-casts bucket allow (or early with > 4 wildmen round her), stop where she is; give up past the 600
  counter. Without a marker target: round home [guess]. The shaman stationing search pauses while it runs
  (ai-scripts.md "States" `SPELL_DEFENCE` leftover).
- [ ] 2d. Task 9's preacher patrol: `STATE_PREACH` on and `INT_ATTR_USE_PREACHER_FOR_DEFENCE` != 0: the base watch
  picks, on a 1-in-2 roll (else a spare defender), the nearest eligible preacher to preach at a random walkable
  point round home (radius per rev/ai.md; 24 when 0).
- Then update ai-scripts.md "What this means here", the "six `STATE_*` bits never read" item (PREACH and
  SHAMAN_GET_WILDS now read).

## 3. Huts and repairs (docs/todo/buildings.md, huts-and-training.md rule 6, buildings.md "Damage and repair",
rev/buildings.md "Who builds the next size", "Repairs: who rebuilds a damaged building")
- [ ] 3a. Construction roster caps per kind (the type table: hand-sent up to the larger cap, idle joiners up to the
  smaller; past the cap a hand-sent brave only walks to the site). Read the caps from the spec's table; no
  `constant.dat` entry, so plain constants citing the rev section.
- [ ] 3b. Hut growth: the occupant braves (slot order, stopping at the first non-brave) leave and become the new
  size's workers, up to the roster cap; no breeding or growth while under construction; drop `release_builders`'
  send-the-residents-back rule for growth.
- [ ] 3c. Hut pre-gathering: from 3/4 of the growth target, every 128 turns one occupant brave fetches a load of wood
  and comes back in; "no wood nearby" flag when no tree; where the wood goes [guess]: to the new site.
- [ ] 3d. Repairs: a damaged building is under construction again and stops its work (breeding, growth, door pull,
  training) until repaired; occupants stay in; nobody dispatched; idle braves join by the idle rule (256 idle turns,
  16 cells, 48 for a computer tribe); a click on an own damaged building with braves selected sends them to
  repair. Check against the existing AI construct task's repair-first rule (c497458).
- The training queue items (late arrivals, swaps) stay in the backlog: not in this batch.

## 4. Formations (docs/todo/tick.md, units.md "Formations", rev/orders.md "Formations, guard posts and sidestepping")
- [ ] 4a. Slots by index: a joiner takes the lowest free slot, only if that slot is no farther from the target than
  the joiner is from its own; at creation slots in ring-scan order after the leader in slot 0; slot 11 unused.
- [ ] 4b. Leader = slot 0: drop the stored leader id and the closest-to-target re-pick; after a drop close each
  column up front to back, fill an empty slot 0 from slot 1, else 2; keep the first leader's point, heading and
  speed; the point waits for the new leader (within 72). Check `MARCH=` shots before/after.

## 5. Original menu look ([main-menu.md](main-menu.md) "Later slices", docs/todo/menu.md)
- [ ] 5a. `pop3_format::fenew`: background sets 0/1 (image, palette, fade, ghost), the 11 fonts by code page, logo
  and shadow by language, `fepointe`, `fecursor`, `feboxes`, `feslider` (rev/menus.md "Files and widget placement").
  Tests against an install skip without one, like the other parsers.
- [ ] 5b. Renderer: one 640x480 RGBA frame composed on the CPU (pure, testable) from the navigation state, uploaded
  as one image, upscaled with black around (as the movie). Background, logo + shadow, text in state fonts with
  cursor-lit shadows, boxes and sliders through the ghost table, spark cursor glow.
- [ ] 5c. Placement from the spec (rows centred, top at 139 + 30k, options restack, tabs at 170/320/470, Back at
  454), mouse hit-testing in 640x480 space feeding the same `NavInput`s.
- [ ] 5d. Which look: original with an install, ours with `--no-original`, for languages 9-11 and when `fenew` fails
  to load. No setting to pick ours with an install unless asked (question put to the user 2026-12-16, unanswered).
  No click sound in the original look.
- Our pages the original lacks (Sandbox, Shortcuts, our options rows) are drawn in the same fonts and placement
  rules [ours].

## Order and risks
1 → 2 → 3 → 4 → 5, smallest first. Step 1 can change level-end timing (up to 16 turns later); step 3 touches the
construction code shared with the AI's construct task; step 4 changes marching, check with `MARCH=` shots.
Lockstep: all of 1-4 are simulation changes, deterministic, through existing commands; bump `SAVE_VERSION` only
if a saved type changes (no BC needed before v1).
