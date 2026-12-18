# Native AI

Part of the original engine analysis ([index](README.md)).

## Native AI: how a computer-controlled tribe actually decides what to do [exe]
This is the ENGINE's own autonomous behaviour for a computer-controlled tribe - separate from PopScript, the
level-author scripting language `ai-scripts.md` documents. The two interact (a script can set flags the engine
reads, or fire a command the engine also reaches on its own), but they are different systems, and this section
uses its own numbering throughout: a "task id" below is the native per-tribe task-queue's own type number
(0-28ish), which is NOT the same numbering as PopScript's `STATE_*`/`CP_AT_TYPE_*` internal flag numbers
(`ai-scripts.md`, also roughly 0-28) - the two ranges overlap by coincidence, not because they're the same
thing. Always say "task N" or "state flag N" explicitly, never a bare number, the same rule this file already
applies to the state catalogues elsewhere.

**The architecture, confirmed directly from the exe**: a script never bypasses the engine's own continuous
economy/AI loop, and the engine's own loop never duplicates a script's intent - they share one queue. Every
computer tribe gets a fixed, identical 12-entry priority list, tried in the same order every tick until one of
them actually does something: build essential buildings first, then (in between) things like training, defence
and resource-gathering, and only as the very LAST resort, a once-per-batch housekeeping sweep that is not combat
related at all (see below). Whichever category fires enqueues one "task" into a 10-slot round-robin queue; a
separate dispatcher drains that queue, running whichever task is active through its own small state machine over
however many ticks it needs. A PopScript `DO ATTACK` reaches into this exact same queue through the exact same
"enqueue a task" mechanism an autonomous decision would use - it is a second CALLER of one shared function, not a
parallel combat system. This matters for implementation: **the AI should be one task-queue engine that both the
autonomous priority list and the scripting layer feed, not two separate "AI" and "scripting" subsystems that
each need their own copy of "how to build a building" or "how to attack."**

**Timing**: the whole per-tribe priority sweep runs on a slow cadence (about once every 64 turns per tribe, a
little over 5 seconds), not every tick - which is why a computer tribe's reactions read as deliberate and
somewhat laggy rather than instantaneous. `EVERY`'s own timing (a script's periodic block) is a different,
unrelated clock, confirmed directly from the exe: a block fires on turns where `(turn + tribe_num + offset) &
(period - 1) == 0` - a bitwise AND against the stored `period - 1` mask, not a true modulo, though it gives the
same result for the power-of-two periods PopScript actually uses - with a genuine per-tribe-struct phase byte
added in (not simply the tribe's player-slot index, though it tracks it). This settles what used to be an open
question here: the original really does add a per-tribe phase, exactly like the community Lua converter's own
`(turn + tribe + m) % n == 0` guess, not a converter-only correction. See `ai-scripts.md`'s "How a script runs"
for the PopScript-level description this confirms.

**What actually decided the result, not just the mechanism**: of the 12 top-level priority categories, position 0
(tried first, every single time) is "construct essential buildings" - confirming building construction really is
the AI's standing top priority, not one option among equals. Position 11 (tried dead last, only if all 10 others
declined to act) is a housekeeping sweep that has nothing to do with combat or crisis response at all: it finds
any follower freshly created by a preacher conversion (a specific, confirmed flag set only by that mechanism) and
resets them to an ordinary idle state, clearing any stale leftover orders. **This directly answers, and rules
out, the commonly-reported "a tribe about to lose sends everyone to attack" folk theory as an ENGINE behaviour**:
every one of the 12 priority categories and the ~20 lower-level decision functions beneath them was checked this
session for anywhere that enqueues an attack task, and the only caller found anywhere in the whole native AI is
PopScript's own `DO ATTACK` handler. The native AI genuinely never decides to attack on its own, in any
circumstance, from a trained headcount or a losing position - the "attack when desperate" effect, if a level
really does it, is level-script content (`IF (population < N) { DO ATTACK ... } ` as part of the same `EVERY`
loop that already handles everything else), not a hidden engine rule. **For implementation: don't build a
"desperation attack" trigger into the core simulation - if it's wanted, it belongs in whatever drives AI tribes'
scripted behaviour, the same place every other conditional AI action already lives.**

**A single generic person-state is reused as "this follower now has a job," everywhere.** Across every task this
session actually opened (construction, resource gathering, defence posting, training, converted-follower
clean-up, wandering, and more), the engine always pulls a worker out of its default idle behaviour the exact same
way: one shared "committed, not idle" person state, confirmed in well over a dozen unrelated contexts. **This is
a strong signal for our own implementation: model "a follower has been assigned to something" as one generic
state transition the AI subsystem drives, not a different one per job type.** The same pattern repeats for the
mechanics underneath each task: one shared "find N eligible nearby idle workers" search is reused by
construction, resource-gathering and training alike (not three separate searches with three separate rules), and
a shared 3-4-step "I'm done with this target, move on" sequence (clear old markers, notify, refocus) closes out
at least eight different task types the same way. **Treat these as the engine's own reusable AI primitives and
implement them once, shared, rather than duplicating "assign a worker"/"wrap up a task" logic per feature.**

**The 24 confirmed native task types**, at the level of detail actually useful for implementation (full
state-by-state detail, for whoever wants to cross-check the exact exe behaviour, is not duplicated here):

- **Construct a building** (task 0): picks sensible siting parameters for whichever building model is needed,
  searches nearby land for a valid, unobstructed spot (a bounded number of randomized nearby guesses, not a
  flood-fill or real pathfinding search - two specific building models get an extra "must be next to water"
  check, matching them as the boat/airship-building huts), assigns available nearby workers to it, then
  continuously tops up staffing until it's built. Confirmed as a genuinely generic "build building model N" task,
  reused for every building type rather than one task per building.
- **Gather a resource, almost certainly wood** (task 1): finds up to two workers - fresh idle ones first, or
  borrowed from a nearby building that has some to spare - and sends them to fetch it; this is what the
  construction task's own "topping up" step spawns once its material need crosses a threshold, i.e. gathering is
  triggered reactively by what's being built, not run on its own independent schedule.
- **Housekeeping after a preacher conversion** (task 5): the AI's dead-last priority (see above) - resets freshly
  converted followers to idle and clears their stale orders. Confirmed NOT any kind of crisis/desperation
  response.
- **Reactive counter-attack** (task 8) and **a dispatcher that triggers it, or occasionally one of two patrol/
  defence tasks instead, based on activity near the tribe's own base** (task 9): the one place the AI reacts to
  something happening nearby without a script telling it to, though notably this still never reaches the generic
  attack task (20) - it is its own, separate, smaller-scale reactive response.
- **Preach** (task 11; corrected 2026-12-15, an earlier reading here called it "wander near the tribe's base")
  and **post a spare defender there, gated by a defender quota** (task 15): close siblings sharing the same "pick
  a safe nearby point" search; task 15 only acts if the tribe judges itself short of posted defenders. Task 11 is
  `PREACH_AT_MARKER`'s task and task 9's preacher-defence spawn, gated by `STATE_PREACH` ("Rally, preach and
  convert at a marker (tasks 25, 11, 2)" below).
- **The attack task** (task 20): the only task type EVER enqueued from `DO ATTACK` and the only task type NEVER
  enqueued autonomously - see above.
- **Train people** (task 26) and a closely related training-quota sibling (task 28): computes how many of each
  follower type the tribe wants (as literal percentages of its training capacity), trims the request fairly if
  capacity is short, and assigns workers to the matching training buildings - directly implements the "preferred
  people" attributes PopScript already exposes.
- **Execute a scripted patrol group** (task 24): the native runtime behind a script's own patrol-marker command -
  confirms that command really does drive ordinary units through this same task-queue mechanism, not a separate
  patrol subsystem. This is PopScript's `SET_MARKER_ENTRY`/`MARKER_ENTRIES`/`GUARD_AT_MARKER`/
  `GUARD_BETWEEN_MARKERS` group, traced end to end below ("PopScript's marker/guard commands, confirmed as
  task 24").
- A further dozen tasks (2, 3, 4, 6, 7, 13, 14, 16, 17, 18, 19, 25, 27) cover shaman positioning, a
  synchronisation-only helper (not a behaviour of its own), defending the shaman with an escort of ghosts,
  assembling a themed escort group around a specialist unit, garrison staffing (including actively evicting the
  wrong occupant type), an enemy-spotted alert with no combat order attached, the shaman's own automatic
  spell-casting, filling a drum tower's garrison, recovering a lost unit or vehicle, vehicle positioning/patrol
  (task 27, PopScript's `VEHICLE_PATROL`), and `SEND_ALL_PEOPLE_TO_MARKER`'s own rally (task 25: the whole tribe
  to the first walkable cell of a spiral round the marker, not a random point near home; corrected 2026-12-15,
  "Rally, preach and convert at a marker (tasks 25, 11, 2)" below) - each confirmed as a distinct, real
  behaviour, though a couple of the larger ones (vehicle dispatch, garrison coordination) interleave more than one job in a single handler and weren't fully
  picked apart this session.

**Two PopScript-side contradictions, not resolved this session** (`ai-scripts.md`'s own opcode-to-task notes
under "States"): the script interpreter's call sites appear to enqueue task 26 from both the identity above
(`TRAIN_PEOPLE_NOW`) and separately from `PRAY_AT_HEAD`; and task 28 from both the training-quota sibling above
and separately from `DEFEND_SHAMEN`. Both need a future session's tracing to settle which call site is
misidentified, rather than guessed either way here. **Task 28 settled 2026-12-13**: it is `DEFEND_SHAMEN`'s errand (the
command's handler queues type 28 itself, and the "quotas" are the `AWAY_*` shares it copies in; see "Shaman
targeting, guards and the base marker" below).

**Open for a future session**: the exact selection criteria the shared "find N eligible workers" search uses
(who gets picked when several idle followers qualify); the exact site-search algorithm's own placement rule
beyond "a bounded number of random nearby tries"; finishing the handful of tasks whose handler interleaves
multiple distinct jobs; and the task-26 contradiction above (task 28 is settled). None of these block a first implementation
of the architecture above - they refine behaviour at the margins, not the overall shape.

### PopScript's marker/guard commands, confirmed as task 24 [exe]
Chasing `ai-scripts.md`'s "Markers, guards and the base" commands inside the task-queue architecture above
(`functions.tsv` rows `0x4cedd0`/`0x48ff60`/`0x490440`/`0x4e6550`/`0x4e6470`/`0x4929c0`/`0x48cff3`/`0x48d00d`/
`0x492090`/`0x4f3720`/`0x48d475`):

- `SET_MARKER_ENTRY` is pure definition, not activation: it only writes into a flat per-tribe table of 4 slots
  (one per `entry`, 0-3), 8 bytes each - `m1`, `m2` (marker indices, `-1`/unused as a byte sentinel) and the 4
  troop-type counts, each silently clamped to 0-100 by the engine (not previously documented). No task starts
  until `MARKER_ENTRIES` activates it.
- `MARKER_ENTRIES e1 e2 e3 e4` is the activation step and spawns exactly **one** task-24 instance, not one per
  activated entry: that instance carries all of `e1..e4`'s records side by side but works through them one at a
  time, in sequence (gather and dispatch the first activated entry's group, then move to the next) -
  `MARKER_ENTRIES 0 1 2 3` puts up one guard group after another, never four simultaneously. Each entry's group
  guards between its own `m1`/`m2`, or circles `m1` alone when `m2` is `-1`.
  - `ONLY_STAND_AT_MARKERS` sets a one-shot flag the very next `MARKER_ENTRIES` call reads once and clears, not a
    persistent toggle: a script must set it again immediately before every activation it wants stand-still rather
    than circling. It has no effect on `GUARD_AT_MARKER`/`GUARD_BETWEEN_MARKERS` below (that path never reads it).
  - `CLEAR_GUARDING_FROM e1 e2 e3 e4` deactivates by position, not by task handle: for each named, non-`-1`
    `SET_MARKER_ENTRY` slot it looks up that slot's own stored marker position(s) and gives a fresh, ordinary move
    order (to their own current spot) to whichever units are currently guarding/patrolling there - which, by the
    engine's general "a new order always replaces the old one" rule, silently drops their guard commitment as a
    side effect rather than calling a dedicated cancel routine. Working by position, it has no reliable way to
    reach an ad-hoc `GUARD_AT_MARKER`/`GUARD_BETWEEN_MARKERS` group below (nothing was ever written to the slot
    table for those) except by marker-position coincidence.
- `GUARD_AT_MARKER`/`GUARD_BETWEEN_MARKERS` are confirmed to be the exact same native mechanism as
  `SET_MARKER_ENTRY`/`MARKER_ENTRIES` above (same task type, same per-tick handler, same record shape), just
  invoked directly with no persistent entry slot - `GUARD_AT_MARKER` is literally `GUARD_BETWEEN_MARKERS` with the
  second marker left absent, not a separate one-off system as this doc previously left open (see
  `guard_control_units` above). The `GUARD_NORMAL`/`GUARD_WITH_GHOSTS` token is parsed but never forwarded into
  the native call that starts the task on this path - no behavioural difference between the two was found this
  session, not independently live-tested.
  - No death/replacement mechanism was found: once a group is dispatched, nothing in the task handler re-gathers
    or tops it up - inferred from the total absence of any code path back into the gathering step for an
    already-dispatched group, not live-confirmed, so implement as the default (no auto-replace) without treating
    it as fully settled.
  - **Resolved 2026-12-08** ("Formations, guard posts and sidestepping"): the orders go out through the AI
    template queue as guard rings. Older note: the actual walk/circle order for a gathered group was not found
    inside the task handler itself (no call shaped like the player's own "patrol points" order-setter, units.md
    "Patrol orders", turned up there) - how the group is actually made to walk a circuit between its markers is
    still unknown. One call, `0x4f2440` in `functions.tsv`, is flagged there as the one unexplained lead.
- `VEHICLE_PATROL` is confirmed this session as its own native task (task 27, distinct from the person-guard task
  above). How its 4 markers are used is still unknown; the examples alternate two of them.

This resolves the `guard_control_units` entry's own open question above about whether `GUARD_AT_MARKER`/
`SET_MARKER_ENTRY` call `0x4BA9B0` (the confirmed "patrol points" movement, units.md "Patrol orders") or an
equivalent: they call into task 24's own handler, a parallel mechanism, not `0x4BA9B0` and not `guard_control_units`
itself. See `ai-scripts.md`'s "Markers, guards and the base" for the PopScript-level command reference this
confirms.

### AI script opcodes: buckets, NAV_CHECK, one-shots, head triggers, flyby end [exe]
Traced 2026-12-08 (opcode table, case = id - 0x404).
- **Attributes from `cpatrNNN.dat` never reach the game**: right after reading each opponent's file, the loader
  zeroes its 48 attribute bytes (verified in the disassembly); only the spell/building masks further on are used.
  So every attribute a script does not set is 0, `PREF_*_PEOPLE` included, except `SPELL_DELAY` 12 and
  `BOAT_HOUSE_BROKEN` (set to 1 at run time). Other defaults: every STATE off, bucket usage off, bucket count 1.
- `SET_BUCKET_USAGE ON|OFF` and `SET_BUCKET_COUNT_FOR_SPELL spell n`: a per-tribe, per-spell "recent casts" bucket.
```text
on a cast (usage on): if fill < SP_1_OFF_MAX (computer): fill += 1; if no timer: timer = n * 64
each turn (usage on): timer -= 1; at 0: fill -= 1 if > 0; if still > 0: timer = n * 64
gate (usage on): the AI may cast the spell only while fill < SP_1_OFF_MAX
```
  Every AI cast path checks the gate (shaman auto-cast, Blast, the spell lists, ATTACK's spells, which also skip
  invisibility and shield).
- `SET_ATTACK_VARIABLE v`: ATTACK writes its result to user variable v (default 0): 0 queued, 1 at the attack cap,
  2 no free task slot, 3 no target.
- `NAV_CHECK team target_type model remember $v`: resolves the target (a building of that model, else a random
  building; the shaman for PERSON; a marker), `$v` = -1 when none or no own unit near the source, 1 if a route
  step towards it succeeds, else 0. With `remember` and `$v == 1`, the next ATTACK uses that target instead of
  choosing (one use).
- `I_HAVE_ONE_SHOT BUILDING_TYPE b $v`: 1 only while a building one-shot (from a "once" discovery, consumed when
  placed) is held.
- `GET_HEAD_TRIGGER_COUNT x z $v`: the trigger's `NumOccurences` left (0 also for an unlimited trigger, negative
  for a disabled one), 0 when no trigger.
- `PARTIAL_BUILDING_COUNT`: the next building-count read (only those) includes partly built buildings, then the
  flag clears; it carries across turns until read.
- `FLYBY_SET_END_TARGET x z angle zoom`: the 4th field is the zoom. Only read when the player skips a flyby
  (allowed by `FLYBY_ALLOW_INTERRUPT`, default on): the position, angle and zoom glide to it over fps x 3 (fps <=
  10) or fps x 2. With no end target the glide goes to zeros (untested).

### SPELL_ATTACK and GET_SPELLS_CAST: scripted casts at a marker (level 10's erosion) [exe]
Traced 2026-12-13. `SPELL_ATTACK spell marker direction` (case `0x48CD1F` -> `0x492B40` -> `0x4F6A10`) does not
cast: it queues native AI task 14 for the script's own tribe, which walks the shaman and casts (`0x4C9580`).
```text
SPELL_ATTACK spell marker direction (the script's tribe):
  skip unless cast_mode(spell) == 3 (a charge, a one-shot or free spells) or spell cost <= the tribe's mana
  skip if the tribe already has a task 14 (one scripted spell attack at a time; the call is simply dropped)
  skip if all 10 task slots are busy
  queue task 14 {spell, marker, direction}; direction is stored but never read again (no effect)
task 14, each time the tribe's tasks run:
  no shaman, or the task cancelled                  -> free the slot
  cast_mode(spell) != 3 and cost > mana             -> give up (done)
  phase 0: marker within cast range of where she stands and the recent-casts bucket allows it
           -> cast at the marker now, done
           else: not castable at all -> done; otherwise retry count + 1, go on
  phases 2-5: short waits (3, then 5), she is put in person state 14 (previous state saved), the tribe's
           camera/selection notice is queued at the marker, then phase 6
  phase 6: when she is free to take orders (her state's flag 0x8, unverified meaning) and not on the
           marker's cell: a move order to the marker cell, try again next time
           else: in cast range and bucket allows -> cast at the marker, a move order back to the tribe's
           home point (0x4F6020, unverified), retry count 0, done; not yet -> stay in phase 6
  done: slot freed
range: squared cell distance <= range(shaman, spell)^2 + 2
```
- `GET_SPELLS_CAST team spell $v` (`0x492790`): `$v` = a per-tribe, per-spell byte, `tribe+0xC26+spell`
  (`team` given as a field, or the four colour tokens directly). It is cleared with the tribe at level start
  (`clear_tribe`) and raised by 1 whenever a spell object of that type (0..0x15) is created for the tribe
  (`init_unit_type_11`, `0x4C18A6`): every cast counts, the player's own and the AI's, scripted or not. A byte:
  it would wrap after 255 casts.
- **Level 10.** The computer's script uses these two commands to erode the player's start island with a chain
  of Erosions, one after another, each ordered once the previous cast has been counted; it hands the computer a
  one-shot before each, so the casts never depend on its mana. This is the start of the level's "sinking" story
  (with the atlantis effects, rev/combat.md "Burning, flooding, attacks and moving ground"). Check: with both
  commands working, the start island wears away over the first minutes.

### Shaman targeting, guards and the base marker [exe]
Traced 2026-12-13 (cases from `interpret_script`'s table: 1066/1067 `0x48CD57`/`0x48CD98`, 1102/1103
`0x48D273`/`0x48D2B4`, 1123-1128 `0x48D4AE`..`0x48D54E`, 1162 `0x48DBF6`). Attribute bytes are per tribe at
`0x9607EA + tribe*48 + (id - 1000)`, so `SHAMEN_BLAST` (1032) is `+0x20` and `DEFENSE_RAD_INCR` (1014) `+0x0E`.
- `[DONT_]TARGET_FIREWARRIORS`, `[DONT_]TARGET_BLUE_SHAMAN`, `[DONT_]TARGET_BLUE_DRUM_TOWERS` set or clear one bit
  each of the tribe's AI flags (`tribe+0x596`: 0x2000, 0x4000, 0x8000). `TARGET_PLAYER_DT_AND_S team` sets the
  tribe the last two aim at (`tribe+0x5BA`, 0 = blue until set; hence "BLUE" in the names). All three are read
  only by the AI shaman's per-turn casting routine (`0x4D0860`), before her `SET_SPELL_ENTRY` slots; each fires
  at most one cast and ends the turn's casting:
```text
n = the tribe's SHAMEN_BLAST attribute (0 switches all of this off); she must be free to cast (0x4C2D80)
in a fight (person state 25 or 29): every 4n turns (turn & (4n-1) == 0): Blast on her own cell
  (not gated by any TARGET flag)
TARGET_FIREWARRIORS, and since the last try a firewarrior shot has hit her (the shot-hit code sets
  tribe+0x596 bit 0x1000 when a computer tribe's shaman is hit), and mana > Blast cost + 50 000:
  clear the hit bit; pick a Blast target around her (the shared AI target picker, enemy people only,
  not wildmen, not the Angel); in range and the recent-casts bucket allows -> Blast it
TARGET_BLUE_SHAMAN, every 4n turns ((turn + tribe) & (4n-1) == 0):
  the target tribe's shaman, if alive, not allied, not in a building or dying, not invisible;
  Lightning charged or mana >= its cost; in range; bucket allows -> Lightning at her cell
TARGET_BLUE_DRUM_TOWERS, every 4n turns, half a period later ((turn + tribe + 2n) & (4n-1) == 0):
  the target tribe's first finished, occupied drum tower whose first garrison slot is a firewarrior or a
  preacher, in Lightning range (charged or affordable, bucket allows) -> Lightning at it
range: squared cell distance <= range(shaman, spell)^2 + 2 ("SPELL_ATTACK and GET_SPELLS_CAST")
```
  The default of n is 0 (attributes start zeroed), so a script that never sets `SHAMEN_BLAST` gets none of these
  casts, which matches "no effect in testing". Levels set 32 to 128: a cast every 128 to 512 turns (11 to 43 s).
  `SHAMEN_BLAST` has one more reader, the counter-attack task (task 8, `0x4C5F70`): when it is non-zero and mana >
  Blast cost + 50 000, a free shaman with the intruder in Blast range blasts it. No reader treats it as damage.
- `DEFEND_SHAMEN n` (`0x4E68E0`) queues AI task 28 if the tribe has none, a free slot and a shaman, with n and a
  copy of its `AWAY_BRAVE`, `AWAY_WARRIOR`, `AWAY_RELIGIOUS`, `AWAY_SPY`, `AWAY_FIREWARRIOR` attributes. Task 28
  (`0x4D04C0`): quota per type = share x n / 100; checks the tribe has enough free people for n (`0x4F3350`,
  unverified exactly what it counts); claims followers of each type up to its quota, then any type to fill the
  rest (the shared worker search, `0x4F8490`), puts them in person state 14 (held), waits, then gives them all one
  guard order on the shaman (order kind 30, the player's G key) and ends. A second `DEFEND_SHAMEN` while one is
  queued is dropped.
- `SEND_SHAMEN_DEFENDERS_HOME` (`0x4F3280`): every person of the tribe in person state 10 (carrying out an order)
  or 33 whose current order is a guard order (kind 30) gets a move order to the tribe's home point. The home point
  (`0x4F6020`) is the cell of the tribe's first AI building site once it has built one (`tribe+0x36A`), else its
  start point (`tribe+0x5A2`, likely the reincarnation site, unverified). The scripted spell's walk back
  ("SPELL_ATTACK and GET_SPELLS_CAST") goes to the same point.
- `SET_BASE_MARKER m` stores the marker (`tribe+0x5B7`) and sets flag 0x10; `SET_BASE_RADIUS r` stores r
  (`tribe+0x5B8`). Their only reader is the base-watch goal (`0x4E5B60`, queuing task 9: scan for intruders, then
  the counter-attack or a guard post, rev/ai.md "Native AI"): centre = the marker's cell and radius = r when the
  flag is set; otherwise centre = the home point and radius 7 before the first AI building, then the settlement
  radius (`tribe+0x36C`: half the farthest building's distance from the first site, plus `DEFENSE_RAD_INCR`,
  at least 1). The base marker does not move the home point. `RESET_BASE_MARKER` (unused in the shipped scripts)
  was not traced.

### Rally, preach and convert at a marker (tasks 25, 11, 2) [exe]
Traced 2026-12-15 (static). `SEND_ALL_PEOPLE_TO_MARKER`, `PREACH_AT_MARKER` and `CONVERT_AT_MARKER` (cases
`0x48D03F`, `0x48CE9E`, `0x48CE5D` of `interpret_script`) each read one marker index `m` and call one helper;
none gives an order itself, each hands the job to the task queue ("Native AI"). The marker's cell comes from the
table `0x89B7A5`.

**Commit, then order** (the AI's own "select, then right-click", the same idiom as `DEFEND_SHAMEN` in "Shaman
targeting, guards and the base marker"): the task puts the people it wants in person state 14 (held, selected),
queues up to 8 order templates (`0x435730`), hands them to every held person (`0x4359B0`: wipes that person's
groups, template i in slot i, slot 0 runs first; a template is skipped for a type not in that order kind's type
mask, record `0x5A7DC0 + kind*22 + 4`; a ghost needs mask byte +13 bit 0x4 instead), then releases everyone still
held to their type's default state (`0x418CE0(tribe, 14)`) so the orders run. A per-tribe order lock (`tribe+0x596`
bit 0x2, owner slot `tribe+0x5B3`; `0x4F5C80`/`0x4F63A0`) lets one task at a time run this; the attack task (20)
always gets it.

`SEND_ALL_PEOPLE_TO_MARKER m` (helper `0x4E6440`, task 25 `0x4CF2E0`):
```text
enqueue: a free task slot -> task 25 {m}. No STATE_* gate, no "already running" check: two calls in a row
         queue two rallies.
task 25:
  0: take the order lock
  3: EVERY person in the tribe's list (tribe+0x881) except those with +0xC bit 0x100000 (drowning, or
     carbonised by lightning: dying) -> state 14
  4: next tick
  5: point = the first of 23 tries (i = 0..22) along the outward square spiral round the marker cell (0x49C890),
     snapped to the 2x2-cell grid ((c & ~1) + 1) * 256 per axis, whose ground kind (0x518200) is 0 (walkable
     land: no building, not coast or sea)
     found:     one template, kind 3 (move) to the point; hand it out; release
     not found: no order; release (everyone stays where it is, its groups untouched)
  6: done
```
- Who: the whole tribe, with no busy, housed or aboard filter. The shaman too (kind 3's mask 0xFC: brave,
  warrior, preacher, spy, firewarrior, shaman), and people fighting or working are pulled out of what they do.
  Wildmen are not in the list. Ghosts are held, then only released (kind 3's byte 13 is 0x40, bit 0x4 clear).
- Housed or boarded people are not excluded: a housed person (state 21, `+0xE` bit 0x80) is held and given the
  move like anyone. Whether the move takes it cleanly out of its hut or boat is not traced (unverified; live:
  watch a hut occupant's `+0x2C`/`+0xE` on a level that uses the command).
- They stay: one point for all, the task ends once the orders are out, nothing brings them back. At the point
  they fall into ordinary idle behaviour, free for the next task that recruits them (inferred).

`PREACH_AT_MARKER m` (helper `0x4F4520`, task 11 `0x4C8C50`):
```text
enqueue:
  bail if an own person on the marker cell is already preaching, or an own preacher's active group target is
       exactly that cell (0x4F5680: no second sermon at the same marker)
  preacher = the nearest eligible preacher to the marker (0x4F7DC0, type 4 only, nearest mode, flags 0x47)
       -> bail if none
  bail if no free task slot, or the task-11 gate (0x4627F0) fails: STATE_PREACH (tribe+0x59A bit 11) on, no
       task 11 running in this tribe, the tribe's preacher count (tribe+0xA2F) > 0, more than 4 of the 10 task
       slots free
  task 11 {preacher, marker cell}, starting at sub-state 4
task 11:
  every tick: abandon if the preacher is gone or dead, or the task was cancelled
  4: take the order lock; cooldown tribe+0x5B1 = 20; hold the preacher (state 14) unless its +0xE bit 0x10
  5: next tick
  6: templates: kind 19 (attack a place) at the cell, extra bytes (2, 2) [meaning not traced];
                kind 17 (sermon at a place) at the cell centre
     hand out, release -> slot 0 = kind 19, slot 1 = kind 17
  7: done
```
- Who: one preacher, the nearest eligible one (smallest wrap-around distance, stopping early on one within 18
  cells on both axes). Flags 0x47 reject a preacher garrisoned in a drum or guard tower (`0x4F3200`), a ghost, one
  linked (`+0x9F`) to a busy unit (`0x4F7720`), and one inside a building whose type has flag 0x40 that is at its
  occupant threshold (`0x4F61F0`, so a staffed building is not emptied; reading unverified). They accept one that
  is: at rest (`0x4F25B0`: states 1, 13, 17, 18, 19, 21, 30 with `+0xAF == 0`; state 21 is housed, so a preacher
  resting in an ordinary hut can be picked); on a melee-ring order (kind 11 or 25); already preaching within
  `tribe+0x36C` of the AI home point; flagged available (`+0x14` bit 0); or on a kind-6 order or with `+0x76 &
  0x804`. The pick clears its `+0x14` bit 0 (claimed).
- What it does: walks to the marker on an attack-at-a-place order ("Starting a melee", rev/combat.md), then starts
  a sermon there (kind 17, the sermon machine of rev/preach.md "Preacher conversion").
- It stays: after 840 turns the sermon frees its listeners only if another order is queued; with none it goes
  back and preaches again, until something re-tasks it.
- What `STATE_PREACH` gates: task 11 as a whole, checked by `PREACH_AT_MARKER` and by task 9's own spawn
  (`0x4C5CF0`). When `INT_ATTR_USE_PREACHER_FOR_DEFENCE` (attribute 31) is non-zero and `tribe+0x596` bit 0x8 is
  clear (task 9's "intruders found" mark: cleared when a base-watch pass starts, 0x4C5D44, set when its scan counts
  intruders and the counter-attack is launched, 0x4C5DB0, alongside bit 0x4 when `MAX_DEFENSIVE_ACTIONS` is non-zero;
  so a pass that found intruders never sends a preacher), task 9 picks task 11 on a 1-in-2 roll, else task 15 (a spare defender). That task 11 starts at
  sub-state 2: a random point round the AI home point (`0x4F6020`), radius `(tribe+0x36C - DEFENSE_RAD_INCR) * 4`
  (0x4C8D3F: `0x9607F8[tribe]` is attribute 1014 `DEFENSE_RAD_INCR`; the settlement radius `+0x36C` only grows,
  set to half the farthest building's distance + `DEFENSE_RAD_INCR` when that is larger, 0x461758), so twice the
  farthest building's distance seen so far, and 24 before any building, up to 23 tries with task 25's ground check plus `0x4F3EF0`; the nearest eligible preacher
  to it (flags 0x44); the same two orders. So with `STATE_PREACH` off a tribe never preaches on its own or by
  script; with it on and the attribute set, idle preachers also go and preach at random spots near home. A
  preacher's ordinary auto-look (rev/combat.md "Auto-attack") does not depend on it.

`CONVERT_AT_MARKER m` (helper `0x4F44B0`, consumed by task 2 `0x4C7370`, `MED_MAN_GET_WILD_PEEPS`):
```text
helper: tribe+0x5A6 = marker cell; tribe+0x596 |= 0x40. Nothing else: no task, no order, no unit picked.
task 2: queued by its goal (0x4E5900) only while STATE_MED_MAN_GET_WILD_PEEPS (bit 2) is on, at least one
        wildman is on the map (0x89BC76 != 0) and no task 2 runs
  every tick: the shaman must exist and pass 0x4F2430 (not read), else abandon
  0: target = home point; if tribe+0x596 bit 0x40: target = tribe+0x5A6, CLEAR the bit (one shot), as is;
     else target = a search (0x4F87F0; failure -> abandon): the map in 8 x 8 blocks of 16 x 16 cells, each
       holding the count of wildmen (`wild_units`, recounted every turn, 0x4ED406); of the blocks with any
       wildmen whose centre lies within INT_ATTR_EXPANSION (attribute 1000, in half cells) of the home point,
       the one with the most wildmen, the nearest on a tie; target = the average position of its wildmen
  2: snap the target to a usable cell (spiral, 0x4F5D30; failure -> abandon); go on if the tribe has a boat or
     a balloon (0x4F6AF0, vehicle counts, reading unverified) or the shaman can step toward it; else abandon
  4: take the order lock
  5: the shaman must be at rest (states 1, 13, 17, 18, 19, 21, 30, +0xAF == 0), else abandon; hold her
     (state 14) unless +0xE bit 0x10; cooldown tribe+0x5B1 = 20
  6: next tick
  7: kind 3 (move) to the target; hand out, release; counter = 0
  8 (every tick until done):
     n = wildmen in the radius-3 square round the target
     counter += the number of busy task slots; counter > 600 -> stand down, done
     hill-climb: try target +-6 on x, then +-6 on z (marker units, half cells: 3 cells a step, 0x4C7725);
       keep whichever has the most wildmen
       (n = that count); the target moves there
     she is NOT at rest and n <= 3:
         more than 4 wildmen in the radius-3 square round HER cell and the cast gates pass:
             cast Convert at the target, a move to her own position (stop), done
         else wait
     else (at rest, or n > 3):
         n == 0: stand down, done
         the gates pass and dist^2(target, her cell) <= (Convert's range in cells)^2 (cast range / 512):
             cast Convert at the target, a move to her own position, done
         else wait
  cast gates: free to cast (0x4C2D80), mana >= Convert's cost (spell 17), the recent-casts bucket (0x4F2100);
              the cast goes through the AI's spell entry 0x4F4DE0, the one SPELL_ATTACK and ATTACK use
  stand down: unless something linked to her references her back, wipe her orders, back to her default state,
              her stand position (+0x68/+0x6A) = her own 2x2 cell (or that building's door point)
```
- Spell, not a walk: she casts the Convert spell (id 17), paying its mana and passing the bucket like any AI cast
  (rev/spell-effects.md "Convert wild"). The walk is only the approach, then the target drifts toward the densest
  wildmen in 6-unit steps and she casts once it is in range.
- Who: only the shaman, and only when at rest at step 5; busy then, the task is dropped and the marker request
  with it (the bit was already cleared at step 0).
- Gates: `CONVERT_AT_MARKER` alone does nothing. It takes effect when the next task 2 starts, which needs
  `STATE_MED_MAN_GET_WILD_PEEPS` on and a wildman on the map. A later call before that overwrites the cell;
  with the state off the request just sits there.
- She stays: after the cast she is given a move to where she stands; after a stand-down her stand point is set
  where she is. Nothing walks her home.
- The `> 3` test picks which cast branch applies (at range once at rest, or early while walking if more than 4
  wildmen surround her); it does not make her skip dense clusters (corrects an earlier pop3-rev reading).

Timing: a task moves at most one sub-state per AI task tick, and the lock can hold one at step 0/4 for several
ticks. How often a tribe's tasks run was not re-read (unverified), so the waits are not in turns.

### Level 1, live: when red trains, and what the bridge really triggers [measured]
Two live runs of the campaign's level 1 (red runs `cpscr010`, ai-scripts.md "Worked example"). Run 1 played the
level the normal way (totem prayers, Land Bridge to the vault island, red brave killed, shaman in the vault,
warrior hut built, 4 warriors trained, head prayers for Lightning, second Land Bridge onto red's island around
turn 22 100, 3 warriors sent into red's village). Run 2 killed red's warriors twice (turn 145 and turn 2485, red
with 3 then 8 braves) to watch the replacement. Every person, red's script variables and red's attribute values
were read every turn (raw logs and method: pop3-rev `docs/cheat.md` "Level 1 AI training, live").

**Red never trains on its own initiative.**
- Start: red has 2 braves, 2 warriors, a shaman, one large hut and a warrior training hut. Run 1, 26 000 turns
  (36 min): red stayed at exactly 2 warriors the whole time. It only grew braves from its hut (one every ~200-250
  turns, up to 10) and banked its mana (426 000 by turn 26 112, never spent on training).
- Red's live attribute values: `PREF_WARRIOR_PEOPLE`, `PREF_FIREWARRIOR_PEOPLE`, `PREF_RELIGIOUS_PEOPLE`,
  `PREF_SPY_PEOPLE` and all four `PREF_*_TRAINS` are **0**. The script never sets the `PREF_*_PEOPLE` ones and
  nothing else does: an attribute the script doesn't set is 0, not a built-in default, so the native "train
  people" task never has a shortfall to fill. The `cpatr010.dat` file's bytes (20 at index 7) are not what the
  game uses.
- Other values read live: `MAX_TRAIN_AT_ONCE` 1, `MAX_BUILDINGS_ON_GO` 1, `HOUSE_PERCENTAGE` 3,
  `ATTACK_PERCENTAGE` 45, `MAX_ATTACKS` 1, `AWAY_WARRIOR` 34, `RETREAT_VALUE` 50, `SHAMEN_BLAST` 128,
  `SPY_DISCOVER_CHANCE` 30, `ENEMY_SPY_MAX_STAND` 255, `EXPANSION` 12, and `SPELL_DELAY` 12 (not set by the
  script). `AWAY_BRAVE` read 67 once blue had 4 warriors: the script's every-128-turns rule (34 / 67 / 100 for
  1-3 / 4-12 / 13+ blue warriors) runs as written.

**The only training is the script's replacement rule** ("every 128 turns: if I have no warrior,
`TRAIN_PEOPLE_NOW 1 WARRIOR`").
- It runs on turns that are multiples of 128, so a warrior killed just after one waits up to 128 turns.
- Each call sends ONE idle brave (out of its hut if needed) to the warrior hut. The call repeats every 128 turns
  for as long as the warrior count is still 0, and that count only rises when a warrior comes out, not when a
  brave is sent. So the number of warriors made = the number of 128-turn ticks spent at 0 warriors that found an
  idle brave.
- `MAX_TRAIN_AT_ONCE` 1: the second brave waits outside until the first has come out, then goes in. (The
  building does that for any tribe: a human's trainees too go in one at a time, rev/buildings.md "Training
  buildings", measured 2026-12-15.)
- Measured:

| Kill at | Red braves | Tick → brave sent | Brave at the door | Warrior out | Inside |
|---|---|---|---|---|---|
| 145 | 3 | 256 | 335 | 585 | 250 turns |
| | | 384 | 619 (queued) | 905 | 286 turns |
| | | 512: no idle brave, nothing sent | | | |
| | | 640: 1 warrior, rule stops | | | |
| 2485 | 8 | 2560 | 2635 | 2765 | 130 turns |
| | | 2688 | 2799 | 2929 | 130 turns |
| | | 2816: 1 warrior, rule stops | | | |

  Both times red ended with exactly 2 warriors again, the count it starts with. A third is only possible when the
  first trainee takes more than ~256 turns from its tick to coming out and a third idle brave exists at that tick
  (run 2's first round came close: the 512 tick found no idle brave).
- Why one red warrior took 250-286 turns and later ones 130 is not resolved (red's bank was far above the cost
  both times; the training building's own mana store and fill rate, "Training buildings" above, is the likely
  cause).
- For comparison, blue (human) in run 1: 4 braves sent into a new warrior hut together came out as warriors one at
  a time, exactly 100 turns apart (turns 16 169, 16 269, 16 369, 16 469). One live answer to "Training
  buildings"' open "one at a time vs five together" question: one at a time, at least for a fresh hut.
- Again on 2026-12-04 (blue, 8 braves sent into a fresh warrior hut one by one, `mesurements/train_level1.log`):
  warriors out at turns 11 077, then 12 829, 12 929, 13 029, 13 129, 13 229, 13 329, 13 425 - 100 turns apart
  after the second; the 1 752 turns between the first two is no gap to explain: the log shows the second brave was
  only ordered at turn 12 739 (corrected 2026-12-15; the 100 turns are rev/buildings.md "The queue at the door"'s
  12-turn gate, ~20 turns walking in and 66-68 filling the store). Each time the brave's record went and a
  warrior record appeared on the same turn, often under another thing id. Housed braves could not be sent:
  clicking the house, or the occupant icons over it, gives no order.

**The bridge alone triggers nothing offensive.**
- Red's land-connection check (`$50` in ai-scripts.md's worked example) is confirmed: after the first Land Bridge
  (blue's island to the vault island, run 1 turn ~7 100) the first strip's height sum went positive at the next
  32-turn check and kept rising as the land rose; after the second (vault island to red's island) `$50` went 0 →
  132 → 616 on the next two checks. Nothing else in red changed.
- Red's scripted raid needs `$50 > 0` AND more than 2 red warriors AND at least 1 blue warrior AND a blue person
  within 7 cells of marker 3 (the vault island). Red never has more than 2 warriors (above), so the raid never
  fired. The script's other attack, the "last stand", needs `$50 == 1` exactly; the height sum over five cells of
  land reads in the hundreds, so it never fires either.
- What the player sees as "the bridge makes the AI attack" is **base defence**: in run 1, 3 blue warriors walking
  onto red's island were met about 220 turns after the order, when they came within red's defence radius (the
  script's `SET_DEFENCE_RADIUS 7`), by red's free warrior and then 6 braves, all given an order within ~30 turns
  and fighting at once. Result: 6 red braves and 1 red warrior died, then the 3 blue warriors. The red shaman
  did not take part; red's housed warrior came out only after the fight.
- Red's shaman died with all of red, and the level was won (Lightning on a group, turn 26 140; 7 deaths including
  braves 10 cells away). **Corrected 2026-12-15** (re-read of the log, pop3-rev `mesurements/ai_level1.log`, and
  the death handler traced): this was read as "with reincarnation off, every person dies with the shaman"; it was
  not. All 7 red people (5 braves, 1 warrior, the shaman, standing together) went into person state 44
  (lightning-carbonized, set only by the lightning bolt) on the same turn, 26 122, and into state 3 together on
  26 139; the "braves 10 cells away" had been thrown there by the strike. Red had no one else, so it went out at
  the next tribe-out check and the level was won. Reincarnation off only stops the shaman coming back
  (rev/people.md "Shaman reincarnation timing").

## Global idle and push switches [exe]
Three ON/OFF script commands write one bit each of the game-wide flag word `0x89D17C` (interpreter
`0x48CC60`, command switch on token − 1028; token ON 1022 clears the bit, OFF 1023 sets it). The flag word is
global: no tribe index is involved, so the script of any tribe switches the behaviour for all of them.
```text
SET_AUTO_BUILD (1140, case 0x48D758): bit 0x04
    set: the idle helper (0x4D9BD0) skips the plan join for every person (rev/buildings.md
         "Measured on level 1: a warrior hut built by 6 braves"); the hut-return check and a computer
         tribe's house search still run
SET_AUTO_HOUSE (1159, case 0x48DB38): bit 0x08
    set: every hut's door pull (0x4055F0) is off, whatever its tribe; a computer tribe's house search
         (same idle helper) does not read this bit
TURN_PUSH (1204, case 0x48E3AE): bit 0x40
    set: the no-kick flag of rev/combat.md "Pre-fight"
```
Other bits of the same word, read by the idle helper: 0x20 turns the whole helper off; 0x10 restricts a
computer tribe's house search to braves and shamans (clear: any follower type). Their setters are not traced.
Live on level 1 (2026-12-18): the word read 0x40, so that level runs with pushing off and both idle habits on.

### Forge World [exe]
The "landscape shaping" mode that triggers, the idle helper and several spell and panel paths skip (flag word
`0x89D17C` bit 0x20, the `LSME_*` constants) is the multiplayer lobby's **Forge World** toggle (lobby page 8):
```text
lobby toggle Forge World -> options byte bit 0x80 (the level header's byte 55 slot, 0 in every shipped header)
level load (0x42B501): multiplayer game AND that bit -> start the phase (0x41C140):
    set bit 0x20; end turn = now + 12 * LSME_DURATION_SECS (30 s = 360 turns)
    per active tribe: pillars and old shaman removed, its site's ground flattened, the 8 pillars placed at once
    per tribe: a 30-entry table filled (helpers 0x4C2B40-0x4C2B60, not traced)
every turn (0x41C6D0): bit 0x20 set and the end turn reached -> end the phase (0x41C520):
    per tribe: a shaman created at its site, the same table applied to her; bit 0x20 cleared; control handed back
tribe command 0x83 starts the phase when it is off and ends it early when it is on (its sender is not found: no
code queues it with a literal opcode)
```
Every level load clears bit 0x20 with the other script switches, so single player never sees the phase. The
`LSME_*` constants (per-spell `LSME_1_OFF_MAX_*` 5 for Erosion, Land Bridge, Flatten, Hill, Valley, Rise, Dip,
Trees, Wilds; `LSME_WRANGE_*` 7168; `LSME_TREES_PER_SHOT` 3, `LSME_WILDS_PER_SHOT` 5) suggest the phase gives each
shaman landscape spells to shape her area [guess: their readers are not traced, nor what the 30-entry table holds].

