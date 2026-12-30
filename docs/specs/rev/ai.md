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
computer tribe gets an identical 12-entry priority list, tried in order at each slow sweep until one of
them actually does something: build essential buildings first, then (in between, in a rotating order, "The goal
sweep's order" below) things like training, defence and resource-gathering, and only as the very LAST resort,
gathering freshly converted people at home, which is not combat related at all (see below). Whichever category fires enqueues one "task" into a 10-slot round-robin queue; a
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
declined to act) has nothing to do with combat or crisis response at all: it takes every follower freshly
won by a conversion (a flag set only when a conversion succeeds) and sends them to the AI
home point (corrected 2026-12-23: an earlier reading here had it "reset them to idle"; "Wood, housing, converts and spare defenders (tasks 1, 3, 5, 15)" below). **This directly answers, and rules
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

- **Construct a building** (task 0): searches outward from the AI home point along a deterministic square
  spiral for a valid spot (the boat huts, types 13-14, also need open water at their launch cell), sends the 2
  nearest braves, then tops them up until it's built ("Worker selection and building sites" below). Confirmed as a
  genuinely generic "build building model N" task, reused for every building type rather than one task per
  building.
- **Fetch wood** (task 1): up to two braves (or a builder borrowed from a site with more than 2) cut wood at
  the nearest tree on a spiral and drop it as piles at a place: by a build site whose stage has not moved for
  about 200 turns, or, only when a script turns `EXTRA_WOOD_COLLECTION` on, at the AI home point ("Wood, housing, converts and spare defenders (tasks 1, 3, 5, 15)" below).
- **Bring new people back** (task 5): the AI's dead-last priority (see above) - every freshly converted follower
  walks to the AI home point. Confirmed NOT any kind of crisis/desperation response.
- **Reactive counter-attack** (task 8) and **a dispatcher that triggers it, or occasionally one of two patrol/
  defence tasks instead, based on activity near the tribe's own base** (task 9): the one place the AI reacts to
  something happening nearby without a script telling it to, though notably this still never reaches the generic
  attack task (20) - it is its own, separate, smaller-scale reactive response.
- **Preach** (task 11; corrected 2026-12-15, an earlier reading here called it "wander near the tribe's base")
  and **post a spare defender there, gated by a defender quota** (task 15): close siblings sharing the same "pick
  a safe nearby point" search; task 15 posts a warrior or firewarrior on a guard ring while fewer than half of
  them stand on one ("Wood, housing, converts and spare defenders (tasks 1, 3, 5, 15)" below). Task 11 is
  `PREACH_AT_MARKER`'s task and task 9's preacher-defence spawn, gated by `STATE_PREACH` ("Rally, preach and
  convert at a marker (tasks 25, 11, 2)" below).
- **The attack task** (task 20): the only task type EVER enqueued from `DO ATTACK` and the only task type NEVER
  enqueued autonomously - see above.
- **Pray at a head** (task 26): `PRAY_AT_HEAD`'s errand, "PRAY_AT_HEAD (task 26)" below (corrected 2026-12-29: it was
  read as training people). Task 28 has the same shares per type and is `DEFEND_SHAMEN`'s.
- **Execute a scripted patrol group** (task 24): the native runtime behind a script's own patrol-marker command -
  confirms that command really does drive ordinary units through this same task-queue mechanism, not a separate
  patrol subsystem. This is PopScript's `SET_MARKER_ENTRY`/`MARKER_ENTRIES`/`GUARD_AT_MARKER`/
  `GUARD_BETWEEN_MARKERS` group, traced end to end below ("PopScript's marker/guard commands, confirmed as
  task 24").
- A further dozen tasks (2, 3, 4, 6, 7, 13, 14, 16, 17, 18, 19, 25, 27) cover shaman positioning, a
  housing one person (task 3: "Wood, housing, converts and spare defenders (tasks 1, 3, 5, 15)" below), defending the shaman with an escort of ghosts,
  assembling a themed escort group around a specialist unit, garrison staffing (including actively evicting the
  wrong occupant type), an enemy-spotted alert with no combat order attached, the shaman's own automatic
  spell-casting, filling a drum tower's garrison, recovering a lost unit or vehicle, vehicle readiness and
  boarding (task 19), PopScript's `VEHICLE_PATROL` (task 27: firewarriors, then moves through its markers), and
  `SEND_ALL_PEOPLE_TO_MARKER`'s own rally (task 25: the whole tribe to the first walkable cell of a spiral round
  the marker, not a random point near home; corrected 2026-12-15, "Rally, preach and convert at a marker (tasks
  25, 11, 2)" below) - each confirmed as a distinct, real behaviour. Tasks 7, 19, 20 and 27: "ATTACK,
  PUT_PERSON_IN_DT and the vehicle tasks" below.

**Tasks 26 and 28 are not training** (they were read as `TRAIN_PEOPLE_NOW`'s, from their quotas per type). Task 28 is
`DEFEND_SHAMEN`'s errand (settled 2026-12-13, "Shaman targeting, guards and the base marker" below). Task 26 is
`PRAY_AT_HEAD`'s (settled 2026-12-29 by listing every call that queues a task: a single one queues 26, that command's).
The quotas of both are the `AWAY_*` shares, copied in when the command runs.

**Open for a future session**: finishing the handful of tasks whose handler interleaves multiple distinct jobs. The worker
search and the site search are traced in "Worker selection and building sites" below.

### Worker selection and building sites [exe]
Traced 2026-12-23 (static; settles pop3-rev for-open-populous §6k and corrects it on the metric, the 18 and the
tiers). Every native task that recruits people goes through one of two searches over the tribe's person list
(`tribe+0x881`), with the same eligibility filter ("Rally, preach and convert at a marker (tasks 25, 11, 2)", the
`PREACH_AT_MARKER` "Who" bullet): `0x4F7DC0` (one person) and `0x4F8490` (up to `count`, 0-100, ids written to a
buffer). Both rank by an availability **tier** first, then distance.
```text
tier (person +0x76 bits 12-14), refreshed for one tribe per turn (0x4F42C0 from 0x4ECA18, tribe = turn mod the
number of tribes):
  6 by default
  0 at rest (state flag 0x8 in 0x5A6F79 and +0xAF == 0) or flagged available (+0x14 bit 0)
  1 in state 10 or 33 whose current order is kind 6 (its group record not flagged done)
  housed (+0xE bit 0x80), by the building on its cell (type flags = building table +0x48):
     flag 0x1 (temple, spy, warrior, firewarrior huts, reconversion: types 5-9)       -> 5
     flag 0x20 (huts 1-3, drum tower 4): the large hut (3)                             -> 2
                                         others: occupants (+0xA6) == capacity (+0x20) -> 4, else 3
     other buildings (vehicle huts...)                                                  -> unchanged
search flags: 0x20 skips tiers 2-5 (nobody pulled out of a building), 0x8 skips tier 5
distance(person, anchor): both in half-cell units, the person's x and z bytes (+0x3D/+0x3F high byte) & ~1,
  d = |dx| + |dz| with each axis wrapped to 0..128 (Manhattan on the torus, not Euclid)
one person (0x4F7DC0, count 1):
  for tier = 0..6 (minus the skipped ones), each eligible person in list order:
    |dx| <= 18 and |dz| <= 18 (9 cells each way) -> take it at once, stop
    d < best (strict) -> best = this one
  result = best; clear its +0x14 bit 0
  (count 0: the first eligible in tier then list order, no distance; no caller found using it)
up to count (0x4F8490, mode 1): buffer of count (score, id) pairs, scores 0xFFFF
  for tier = 0..6, each eligible person in list order: insert before the first entry whose score > d
    (shifting the rest down, the last falls off); not inserted when none is worse
  claim the first min(count, inserted); clear each one's +0x14 bit 0
  (mode 0: appended in tier then list order, no distance)
```
- So the pick is the nearest eligible person; ties go to the lower tier, then the earlier in the list (allocation
  order). The one-person search adds a shortcut: the first eligible person in the best tier within 9 cells on both
  axes wins even when another is nearer. Idle people in the open (tier 0) beat everyone else only through that
  shortcut and on ties; a housed brave nearer the anchor is preferred to a farther idle one.
- Callers seen: `CONSTRUCT_BUILDING` (below), `ATTACK`'s gathering, `DEFEND_SHAMEN` (task 28), `PREACH_AT_MARKER`
  and task 2, task 7 (`PUT_PERSON_IN_DT`), task 24 (guards), task 27 (`VEHICLE_PATROL`); all pass the nearest mode.
- Correction: pop3-rev's for-open-populous §6k (and its `functions.tsv` rows) read the shortcut as 18 cells and
  the metric as a plain distance; the 18 is in half cells and the distance is the sum of the two axes.

**The building site (task 0, `0x4C6DA0`; search `0x4F7AA0`).** The native "construct essential buildings" goal
(`0x4E5580`) queues task 0 with the model and the **AI home point** (`0x4F6020`, "Shaman targeting, guards and the
base marker") as the centre; the first drum tower (model 4) may take `tribe+0x5A4` instead when `0x4F5270`
allows (not traced), and its finished site becomes the home point (state 3 caches it in `tribe+0x36A`, once).
```text
setup (task state 0):
  spiral turn s = random 0..3 if RANDOM_BUILD_SIDE (attribute 1030, 0x9607EA + tribe*48 + 0x1E) != 0,
    else 1
  boat huts (13, 14): budget 3500 tries, 10 per call, facing: each of 0..3 in turn, water check on
  others:             budget 2000 tries, 40 per call, facing = random 0..3 (one draw for the whole search)
  index = 0
each call (every time the tribe's tasks run, until found or failed):
  fail if index >= budget, or the tribe's list has no person usable as the route agent (the first with
    +0x9F == 0, or with +0x10 bit 0x2000000)
  up to "per call" tries, and at most 5 route tests:
    cell = spiral(centre, index, s); index += 1
      spiral (0x49C890): ring r = the smallest r >= 1 with 4r(r+1) > index; start at (-r, +r) and walk
      index - 4r(r-1) steps along the ring: +x for 2r steps, then -z, -x, +z for 2r each; rotate by s
      (1: (dz, -dx), 2: (-dx, -dz), 3: (-dz, dx)); the offset is in cells
    direction gate (0x4F3DC0): d = wrapped (cell - centre); SET_BUILDING_DIRECTION's value (tribe+0x5B2):
      0 any; 1 dz >= 0; 2 dz <= 0; 3 dx >= 0; 4 dx <= 0; 5 dz >= dx; 6 -dz <= dx; 7 -dz >= dx; 8 dz <= dx;
      other values reject every cell
    footprint at the facing (0x4B9A20, the player's plan test incl. the spacing, rev/buildings.md
      "Building placement: spacing, facing, footprints, styles, add-ons")
    boat huts only: the shape's launch cell (shape cell flag 0x10) must reach at least 100 connected water
      cells (0x4F6B50 -> 0x4F6FD0, a bounded flood fill; fill order not read)
    route test: the agent plans a route (0x4EA920 -> the route planner 0x4EA970) from the home point to the
      cell's centre ((c & ~1) + 1 per axis); a failed plan costs one of the 5 and the cell is skipped
    all pass -> stamp the plan (0x4B9190, mode 2), task centre = the cell, found
```
- So the site is the first acceptable cell on a fixed outward spiral round home: the nearest rings first, at most
  2000 cells (rings up to 22 cells out) or 3500 for a boat hut (up to 29). Only the spiral's rotation and the
  facing are random, and the spiral's rotation only when `INT_ATTR_RANDOM_BUILD_SIDE` is set. The search runs
  over several task ticks (40 cells, 5 route tests each).
- `SET_BUILDING_DIRECTION d` keeps the AI's sites on one side of home (a half-plane or a diagonal half); it does
  not set the facing. Which way +z points on screen was not checked; whether the value is reset at level start
  was not read (unverified).
- Airship huts (15, 16) get no water check and the default budget.
- Builders (task state 5): the 2 nearest braves (type 2 only) to the site (`0x4F8490`, mode 1, flags 0, so housed
  braves count; the wanted count is `0x4F5D20`, a constant 2), each held in person state 14 then ordered there.
  While building (state 8), the site's worker count (`+0x9A`) is compared with 2; after 16 checks below 2 (a
  counter that is not reset, unverified) it goes back to state 4 to recruit 2 more. The task ends when the site's
  object is gone or is a building no longer in state 1.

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
  `guard_control_units` above). The last token goes into the task (corrected 2026-12-29, it was read as dropped):
  `GUARD_NORMAL` 0, `GUARD_WITH_GHOSTS` 1, `MARKER_ENTRIES` always 0. It picks who is recruited (below).
- **What one entry does** [exe] (read 2026-12-29, static):
```text
present = the tribe's people already on guard at m1, or at m2 when there is one (same 2x2-cell block; the test
          CLEAR_GUARDING_FROM uses)
wanted  = braves + warriors + firewarriors + preachers
present >= wanted: nothing to do, next entry
otherwise present is taken off the counts, whatever the kind of those there: braves first, then warriors,
          firewarriors, preachers
recruit, GUARD_NORMAL     : each kind up to what is left of its count, the nearest free ones to m1
         GUARD_WITH_GHOSTS: the tribe's ghosts in a state that can be interrupted, of any kind and in list order,
                            up to the sum of what is left
nobody found: next entry, the errand does not wait; fewer than wanted: those found are sent
```
  - So nothing replaces a loss by itself, but **activating an entry again tops its group up** to its counts, and does
    nothing while the group is whole. A script that repeats `MARKER_ENTRIES` keeps its guards at strength.
  - Only people holding a guard ring count as present (`0x4DF1C0`: carrying out an order of kind 11 or 25). Those of an
    `ONLY_STAND_AT_MARKERS` entry were given a plain move or a building to enter, so they are not seen: activating
    such an entry again sends a full group again.
  - Ghosts can hold a guard ring (order kind 11 allows them).
  - **Resolved 2026-12-08** ("Formations, guard posts and sidestepping"): the orders go out through the AI
    template queue as guard rings. Older note: the actual walk/circle order for a gathered group was not found
    inside the task handler itself (no call shaped like the player's own "patrol points" order-setter, units.md
    "Patrol orders", turned up there) - how the group is actually made to walk a circuit between its markers is
    still unknown. The lead left there, `0x4f2440`, is the claim of a standing guard: "A standing guard stays
    claimed" below.
- `VEHICLE_PATROL` is its own native task (task 27, distinct from the person-guard task above): firewarriors,
  then a move to each of its markers in order ("ATTACK, PUT_PERSON_IN_DT and the vehicle tasks" below).

This resolves the `guard_control_units` entry's own open question above about whether `GUARD_AT_MARKER`/
`SET_MARKER_ENTRY` call `0x4BA9B0` (the confirmed "patrol points" movement, units.md "Patrol orders") or an
equivalent: they call into task 24's own handler, a parallel mechanism, not `0x4BA9B0` and not `guard_control_units`
itself. See `ai-scripts.md`'s "Markers, guards and the base" for the PopScript-level command reference this
confirms.

### PRAY_AT_HEAD (task 26) [exe]
Read 2026-12-29 (static): `PRAY_AT_HEAD n marker` (case `0x48D1BF`, helper `0x4E66E0`, task 26 `0x4CF4C0`).
```text
enqueue: a free task slot -> task 26 {n, marker} and a copy of AWAY_BRAVE, _WARRIOR, _RELIGIOUS, _SPY, _FIREWARRIOR
         and AWAY_SHAMAN. No check for the same errand already queued.
task 26:
  head = the first prayer head (scenery 9) on the 3 x 3 blocks of 2 x 2 cells round the marker (0x4F34A0)
  no head, or its trigger has flag +0x6D bit 0x1 clear: end
  praying = the tribe's people already praying there (trigger +0x86, 0x4F3560); praying >= n: end
  quota per kind = n x share / 100, and the shaman when AWAY_SHAMAN is not 0
  n -= praying; praying is taken off the quotas: shaman, braves, spies, preachers, firewarriors, warriors
  hold the free people of each kind nearest the marker up to its quota, the shaman if she is free,
     then any kind for what is still missing
  nobody: start again; otherwise wait, then all held get one order of kind 27 on the head and are released
  still short: start again with n = what is missing; otherwise end
```
- **n is the number that should be praying, not a number to add**: repeated while n pray, the command does nothing.
- An odd effect of the restart: what is missing is then compared with everyone praying there, so a group that came
  in short ends as soon as that many have arrived.
- Ghosts are refused by order kind 27.

### A standing guard stays claimed [exe, measured]
Traced 2026-12-25 (task 24's gather step, `0x4CF06A`) and read live on level 1, turns 0-738 (pop3-rev
`docs/cheat.md` "Level 1: the guard by the pyramid").
```text
each person task 24 recruits:
  the entry only stands (ONLY_STAND_AT_MARKERS, task record +0x2A != 0) -> claim +0xAF = 0x63 (0x4F2440)
  otherwise (circling or guarding between two markers)                   -> no claim of this kind
the claim is not a task slot number: task 24 ends and the claim stays
while +0xAF != 0:
  "at rest" (0x4F25B0) is false -> never picked by task 3 (house a person), not counted among the people at
     rest (0x4F67B0), and skipped by the worker picker (0x4F7DC0) unless its caller asks for busy people too
  the idle counter +0x87 does not advance (0x4D73F2) -> the idle helper (256 idle turns: join a plan, enter a
     hut, rev/buildings.md "Building construction and wear") never fires
```
- So a standing guard keeps its post for good. That matters because **neither housing path tests for a route**:
  task 3 takes the first person at rest and a hut anywhere, the idle helper the first hut within 16 cells in a
  straight line (wrapping), water or not. The claim alone keeps a guard on an island from being sent over the sea.
- Measured on level 1: red's lone brave by the pyramid is such a guard. Claimed at turn 2, idle counter 0 all
  along, still at its post at turn 738, with the housing switch on and a red hut with free places 15 cells away.
  In an earlier recording it stood there until the player's shaman killed it (turn 7730), never stranded.
- Not traced: what drops the claim of a guard still standing (`CLEAR_GUARDING_FROM`, a script's own training or
  attack picks).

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
  2 no free task slot, 3 no target; the task overwrites it later (4, 5, 6, 51, 52: "ATTACK, PUT_PERSON_IN_DT
  and the vehicle tasks" below).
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

### INT_MY_MANA and the spell costs in a script [exe, measured]
Traced 2026-12-30. The field resolver (`get_tribe_data`, 0x48F350) reads the bank (tribe +0x94D) as it is, and a
spell's cost straight from its table record.
```text
INT_MY_MANA (1048)        = bank of the tribe running the script       # signed 32-bit, 0..MAX_MANA, unscaled
INT_<colour>_MANA (11-14) = bank of tribe 0 / 1 / 2 / 3                # same field, by colour
INT_M_SPELL_x_COST (1049..1064) = SPELL_x cost of spell id - 1048      # 1 Burn .. 16 Volcano, unscaled
INT_M_SPELL_WRATH_OF_GOD_COST (1065) = the cost of Armageddon (spell 18)
```
- **It is only the bank.** Not counted: the turn's undistributed `incoming`, the delayed `reservoir`, mana stored in
  training buildings, mana poured into spells, and charges. It is not a percentage of `MAX_MANA`, and
  `COMPUTER_MANA_ADJUST` is already in it (applied to the income, not to the reading).
- **Read-only, no side effect.** `SET`, `INCREMENT`, `DECREMENT`, `MULTIPLY` and `DIVIDE` write an internal variable
  only for ids 1000..1047; with 1048 as destination the statement does nothing. As a source it is copied whole to a
  user variable; to an attribute only its low byte is kept.
- Comparisons are signed 32-bit. `INT_MY_MANA >= INT_M_SPELL_x_COST` is thus the engine's own "can pay" test
  (`cost <= bank`), without its charge, learned and bucket checks.
- **Human tribes read 0**: they never bank, so `INT_BLUE_MANA` is 0 when blue is the player. The scripts themselves
  only run for computer tribes (controller type 1).

When it changes, in turn order:
```text
script of the tribe (reads the bank) -> its native AI -> the turn: units, income -> distribution (writes the bank)

distribution, controller type 1:
    training buildings take their share of a positive incoming, or give back part of a debt
    bank = clamp(bank + incoming, 0, MAX_MANA);  incoming = 0
```
- A script always sees the bank **as the previous turn closed it**. `GIVE_MANA_TO_PLAYER`, income, a cast's cost and
  the shaman-death loss all go through `incoming`, so none shows before the script's next turn. Two reads in one
  pass of a script give the same number.
- **Turn 0 reads 0**: `START_MANA` waits in `incoming` and is banked by the first distribution. Setup code that
  tests the mana sees 0; from the next turn it sees about 30 000.
- With no debt it grows once per income turn (every 4 turns), or by up to 100 a turn for each training building
  handing its store back.
- A cast paid by a charge leaves it alone. A cast paid from the bank lowers it by the cost, less what the buildings
  now training give back first (up to half of the cost in all, each capped at its store).
- Full at once (`MAX_MANA`, no distribution needed): effect 92 "fill spell one-shots" and the "all spells" cheat.

| Seen | Player's bank | Red's bank |
|---|---|---|
| level 1, turn 0 (pop3-rev `mesurements/ai_level1.log`) | 0 | 0 |
| level 1, turn 64 | 0 | 30 391 |
| level 1, turn 128 | 0 | 30 787 |
| a saved game, turn 7176 | 0 | 135 436 |

The bank values are measured; the script's reading of them is from the disassembly, not watched live.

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
- Who: one preacher, the nearest eligible one ("Worker selection and building sites": tiers, then the sum of the
  wrapped axis distances, stopping early on one within 9 cells on both axes). Flags 0x47 reject a preacher
  garrisoned in a drum or guard tower (`0x4F3200`), a ghost, one linked (`+0x9F`) to a busy unit (`0x4F7720`), and
  one inside a building whose type has flag 0x40 that is at its occupant threshold (`0x4F61F0`, so a staffed
  building is not emptied; reading unverified). They accept one that is: at rest (`0x4F25B0`: states 1, 13, 17, 18,
  19, 21, 30 with `+0xAF == 0`; state 21 is housed, so a preacher resting in an ordinary hut can be picked); on a
  melee-ring order (kind 11 or 25); already preaching within `tribe+0x36C` of the AI home point; flagged available
  (`+0x14` bit 0); or on a kind-6 order or with `+0x76 & 0x804`. The pick clears its `+0x14` bit 0 (claimed).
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
  every tick: the shaman must exist and not be claimed by a task (0x4F2430: +0xAF == 0), else abandon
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

### ATTACK, PUT_PERSON_IN_DT and the vehicle tasks [exe]
Ported 2026-12-23 from pop3-rev for-open-populous §6i-§6r (traces of 2026-11-04). Re-checked this time in the
disassembly: the result codes and where each is written, `VEHICLE_PATROL`'s enqueue and task 27's recruits and
moves, the `PUT_PERSON_IN_DT` chain. The rest is the earlier reading, marked (unverified) where it was not read
to the end. Two of those findings are superseded and not ported: §6m ("guard groups never walk": the orders go out
through the template queue, rev/orders.md "Formations, guard posts and sidestepping") and §6o's task-2 reading
(re-traced in "Rally, preach and convert at a marker (tasks 25, 11, 2)").

**`GIVE_UP_AND_SULK`** (§6i, `0x41CA10`): one sweep over the tribe, no order, move or retreat: every non-shaman
follower off any vehicle; the tribe's Angels of Death left with a random 32-95 life; the revert countdown of
everyone it holds hypnotised re-rolled; its ghosts deleted; its disguised spies revealed; its second-phase
conversion coordinators torn down; plus the force-success switch. The full list and ours: ai-scripts.md "States".

**`SET_ATTACK_VARIABLE v`** (`0x48CF50`): stores v's id in `tribe+0x5A8`, never reset, so every later `ATTACK` of
that script reports into it until the next call. `ATTACK` (`0x4E5FD0`) copies the id into the task (`+0x18`) and
writes through `0x48C650` (`$v` store, `0x9607B2 + tribe*3138*4 + id*4`):
```text
at the call: 0 queued, 1 at the attack cap (0x4627F0), 2 no free task slot, 3 no target
later, from the task (task 20 0x4CB400, its vehicle part 0x4CCEB0), overwriting the 0:
  6   not enough ready vehicles of the model (both checks of the vehicle part); the attack is dropped
  4   vehicle part: nobody recruited (force size 0); dropped
  51  the attack sweep (0x4CE2C0) found nobody able to attack; dropped (land 0x4CC180, vehicle 0x4CDE0B)
  52  a retreat home: the force's kill score reached `damage` (+0x3A, rev/vehicles.md "The attack's damage
      budget (task record +0x3A)"), 32 re-targets, RETREAT_VALUE, or the base under attack with
      BASE_UNDER_ATTACK_RETREAT (rev/vehicles.md "ATTACK_BY_BOAT / ATTACK_BY_BALLOON ...")
  5   at the end, only when the variable still reads 0 (0x48C680 reads it back)
```
  So the variable does change after the call: a script reading it on the same turn sees 0-3, later 4-52. `ATTACK`'s
  13th operand `m3` is skipped by the parser and never read.

**`ATTACK`'s task (task 20, `0x4CB400`)** (§6l, sub-states 9-16 and 18-23 not read):
```text
2:  wait
3:  gather, one category per tick (+0x25 = 0..6): types brave, warrior, preacher, spy, firewarrior, then the
    shaman: quota = share% x num / 100 (share bytes +0x48..+0x4C, copied in at the call, the AWAY_* shares,
    unverified); the quota's nearest people of that type (0x4F8490, mode 1, flags 7) -> person state 14;
    the shaman, if her flag is set, directly
    after the last category: num - recruited > 0 -> one more search, any type, for the rest
    force non-empty -> 4 (not a full quota: one pass, then go); empty -> abandon
4:  wait; 5: the "select, then order" templates (rev/ai.md "Rally, preach and convert at a marker"), the force
    released into them
6-8: regroup: the force set moving as a group (0x4D14F0); poll every tick for arrival and readiness (short waits
    15/9/8); stragglers still in state 14 are re-held and re-ordered, back to 6
17: the attack sweep (0x4CE2C0): each person a kind-19 attack order on the target (or kind 28), the shaman
    instead casts the call's spell operands through the AI spell entry (0x4F4DE0, as task 14)
```
- No branch of states 0-5 reads `INT_ATTR_DONT_GROUP_AT_DT`: the gather always runs (the states after 8 not read).
- With `ATTACK_BY_BOAT`/`ATTACK_BY_BALLOON` the task runs its vehicle part (`0x4CCEB0`): vehicles needed =
  ceil(force / the model's seats, table `0x5A7940`), one fewer when the record's `bring_back` (`0x4F3AF0`, +0x27) is set (corrected: not the shaman;
  rev/vehicles.md "ATTACK_BY_BOAT / ATTACK_BY_BALLOON (task 20's vehicle part, 0x4CCEB0)"); fewer of the tribe's ready vehicles of the model (`tribe+0xBA5 + model*2`, recounted
  live by `0x4ECAC0`) -> code 6, dropped: the attack does not wait for vehicles nor ask for more. A boat also
  needs water 2 cells out from its hut's door side, else dropped. Then per vehicle: a loaded one has its invalid
  riders put off; an empty one gets the nearest brave (one-person search) ordered to it (order kind 22, used both
  as an attack and, on a vehicle, as boarding, unverified); then the same group move (`0x4D14F0`) to the
  target, an arrival wait (not read) and the same attack sweep as on land; at the end every marked vehicle is
  released.
- The native AI never queues task 20 itself (see "Native AI" above): every attack is a script's.

**`PUT_PERSON_IN_DT model x z`** (case `0x48D22B` -> `0x4925E0` -> `0x4E67B0`), silent on every failure (no code):
```text
no free task slot -> nothing
tower = 0x4F33D0(x z): the first of this tribe's drum towers (class 2, type 4) in state 1 found on a small
        search round the point (3 rings, starting 2 cells off); none -> nothing
its garrison (+0x86, up to the tower type's capacity, 1) already holds a person of type model or a shaman
        -> nothing
else queue task 7 {tower, model}:
  evict every occupant whose type is neither model nor a shaman (0x407490)
  the nearest eligible person of type model to the tower (0x4F7DC0, flags 0x4A) -> state 14, then ordered in;
  none -> abandon
  wait; then, if the tower is still ours and finished: notice (category 8), release, evict once more
```
- So it never builds a tower and never needs an exact building: whichever own tower is near the point. It does
  not require room: the wrong occupant is put out. Task 7 with no model defaults to types 6 and 4 (firewarrior,
  preacher) as the allowed ones.

**`VEHICLE_PATROL num m1 m2 m3 m4 type`** (case `0x48D25B` -> `0x4923B0` -> `0x4E6880`, task 27 `0x4CF970`): the
enqueue stores num (`slot+0x6C`), the vehicle type (`+0x53`) and the four markers (`+0x59..+0x5C`), no other
check than a free slot.
```text
0: vehicles needed = ceil(num / seats of the type); fewer ready vehicles of the type -> done
2: two sweeps over the tribe's vehicles of the type (ready, not busy): select those whose riders all check out
   (a firewarrior in an eligible state counts); a vehicle parked safely puts its riders off one by one at an exit
   point near it (disembark_vehicle, as GIVE_UP_AND_SULK)
recruit: firewarriors only (type 6, the many-person search, mode 1, flags 0x47), as many as still wanted
   -> state 14
...: wait for readiness, re-check the pilots (unverified detail)
end: one move template (kind 3) per marker m1, m2, m3, m4 that is not -1, in that order (slots 0-3), handed to
   everyone held, released; then cleanup (the marked vehicles de-selected)
```
- So the patrol is a single pass of up to 4 move orders, slot 0 first; nothing re-queues it (but short of
  vehicles it goes to sub-state 18, which the task never handles: it never ends and keeps its task slot,
  rev/vehicles.md "VEHICLE_PATROL (task 27, 0x4CF970)"), and a vehicle not
  parked well but loaded is selected and left where it is. How the firewarriors get aboard (the vehicle's own
  crew rules, rev/vehicles.md) is the earlier reading (unverified).

**Corrected 2026-12-23** (rev/vehicles.md "FETCH_FAR_VEHICLE (task 19, 0x4CAAC0)"): task 19 drives a crewed
vehicle idling away from home back to it and empties surplus ones past `PREF_*_DRIVERS`; it does not fill seats
with people held for boarding. The earlier §6p reading, kept for its details:
**Task 19 (`FETCH_FAR_VEHICLE`, its `STATE_*` switch), vehicle readiness and boarding** (§6p, `0x4CAAC0`, 13
states, unverified beyond the shape): keeps a
difficulty-scaled number of the tribe's ready, crewed boats and balloons (counted apart, `0x4F77E0` with types 1-2
or 3-4); when a kind is short and a vehicle has room: a balloon is staged on a nearby cell free of other vehicles
and claimed; a boat gets its hut's water exit from the hut's facing; then its seats (the per-type capacity table)
are filled with people held in state 14 (boarding). It never orders an attack. The boat huts (types 13-14,
when the tribe may build them; balloon huts too by the earlier reading, unverified) are kept up by the "construct
essential buildings" goal like the drum tower, whether or not an attack is ever planned.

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
- Red's land-connection check (ai-scripts.md's worked example) is confirmed: after the first Land Bridge (blue's
  island to the vault island) the first strip's height sum went positive at the script's next check and kept
  rising as the land rose; after the second (vault island to red's island) the second sum did too. Nothing else in
  red changed.
- Red's scripted raid also needs more red warriors than red ever has (above) and blue people near the vault island,
  so it never fired. The script's other attack, the "last stand", needs a height-sum value the real sums never
  take, so it never fires either.
- What the player sees as "the bridge makes the AI attack" is **base defence**: in run 1, 3 blue warriors walking
  onto red's island were met about 220 turns after the order, when they came within red's defence radius (set by the
  script's `SET_DEFENCE_RADIUS`), by red's free warrior and then 6 braves, all given an order within ~30 turns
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


### Rally details, the wildmen task's start check, the drum tower garrison, the flyby tooltip [exe]
Traced 2026-12-23 (static). Follow-ups to "Rally, preach and convert at a marker (tasks 25, 11, 2)"; the vehicle
tasks and the rule "`STATE_*` bit N gates native task N" are in rev/vehicles.md "Computer players' vehicles".

**`SEND_ALL_PEOPLE_TO_MARKER`, the spiral** (`0x49C890(cell, i, 0)`): try i lies on square ring r, the smallest
with 4r(r+1) > i; it starts at offset (-r, +r) cells and walks the ring: +x for 2r steps, then -z for 2r, -x for
2r, +z for 2r. So i = 0..7 is ring 1 from (-1, +1): (0, +1), (+1, +1), (+1, 0), (+1, -1), (0, -1), (-1, -1),
(-1, 0); i = 8..22 is ring 2 from (-2, +2), the last tried being (-2, 0). The marker's own cell is never tried.
x is the low byte of the packed position, z the high one; the step is 2 marker units, one cell.

**`SEND_ALL_PEOPLE_TO_MARKER`, housed and boarded people**: step 3 writes state 14 through the plain state
transition (no exit handler runs, `0x4ED6F0` is empty), so a housed person stays in its building, flagged in
(`+0xE` bit 0x80), and a passenger stays aboard. The release (`0x418CE0`) puts it in its type's default state; its
kind-3 move then starts through the order start (`0x432260`):
- housed (a hut, a tower, any building): `0x43D510` takes it out at once (`0x409ED0`, out of the building and
  its occupant slot); kind 3 is not one of the kinds that keep it in. It then walks to the point.
- aboard: the passenger rule of rev/vehicles.md "Vehicle passengers given an order" (corrected 2026-12-23): it
  stays aboard, the first rider with the order takes the driver's seat and the vehicle goes towards the point;
  the end-of-orders put-off needs group flag 0x40, which the AI's templates (flags 0, `0x435730`) never carry.

**Get-wildmen task (task 2), the start check of step 2**: `0x4F6AF0(tribe, 1)` + `(tribe, 3)` = the tribe's boats
(vehicle types 1 + 2, `tribe+0xBA7`, `+0xBA9`) plus balloons (3 + 4, `+0xBAB`, `+0xBAD`): `tribe+0xBA5 + type*2`
is recounted every turn by `0x4ECAC0` from every vehicle in the unit list whose owner `+0xA1` is the tribe (its
state not tested). Any vehicle at all -> step 4, no reach test. None -> `0x4F3A70(shaman, target)`: the route
planner (`0x4EA920`, the one `NAV_CHECK` uses) from her position to the target cell's centre; a route -> step 4,
none -> abandon. So a tribe with no vehicle never sends its shaman to wildmen across water; one with a vehicle
sends her even when she cannot get there (she walks as far as she can; she is not put in a vehicle).

**`STATE_POPULATE_DRUM_TOWER` (task 7)**, goal evaluator `0x4E5BF0` (slow sweep, position 9):
```text
gate: STATE_POPULATE_DRUM_TOWER on (tribe+0x59A bit 7), no task 7 running
tower = 0x4F5F70: the first of the tribe's buildings (list order) of type 4, not being built (state != 1), that
        is empty (occupants < capacity, 1), or, while the tribe has a firewarrior (+0xA33 > 0), whose occupant
        is not a firewarrior
queue task 7 {tower, model 0}: the allowed types default to firewarrior (6) and preacher (4)
task 7 (as for PUT_PERSON_IN_DT, rev/ai.md "ATTACK, PUT_PERSON_IN_DT and the vehicle tasks"):
  0: the tower's slot holds an allowed type or a shaman -> done at once; else that occupant is put out
     (0x407490); take the lock
  3: the nearest firewarrior or preacher to the tower (0x4F7DC0, mode nearest, flags 0x4A) -> held; none -> done
  5: tower still ours and finished: kind 8 (go into the building) at the tower, release; put out a wrong
     occupant once more
```
- One tower per sweep and one task at a time; the nearest of either type, not firewarriors first.
- It puts out a brave, warrior or spy that sits in a tower. A tower held by a preacher or the shaman is returned
  by the search while the tribe has firewarriors, and task 7 then ends at once: as that tower comes first in the
  list, the towers after it are not filled while it stays so (a consequence of the reading, unverified in play).

**`FLYBY_SET_EVENT_TOOLTIP x z idx start duration`**: at `start` the event calls `0x44D7F0(idx', packed x z)`
(idx 0 -> 1, 1 -> 2, other values unchanged). Neither looks around: both read the one map cell of the point
(x and z rounded down to even, the cell `(x/2, z/2)`):
```text
always first: the current notice record is cleared (an empty cell shows nothing and hides the previous one)
idx 0: the cell's thing list (cell +0x6, linked by +0x20) searched for scenery type 9 (a stone head)
idx 1: the cell's building (cell flag 0x200, its id at cell +0x8), any building, any tribe
found: the record follows that unit (mode 6); text = the unit's name (0x4F0F90: the per-type tooltip text of
       its class); for a building not the viewer's, a form with the owner's tribe name
       (unverified)
```
The notice then tracks the unit on screen ("render_land_ui_1" `0x44A34D`) until the event's duration ends (the end callback
not read).

### The goal sweep's order [exe]
Traced 2026-12-23 (static, `0x4625E0`). Each slow sweep (one tribe, about every 64 turns) first runs the base
watch (`0x4E5B60`, task 9), then tries the 12 goal categories of the tribe's own copy (`tribe+0x36E`, 20-byte
records: kind, evaluator, call count, a weight not read here, group size) of the template `0x59D878`, stopping at
the first evaluator that queues a task. Nothing runs when all 10 task slots are taken.
```text
initial order (kind -> evaluator -> task):
  0 fixed first   construct (0x4E5580)              task 0
  1..10 rotating  get wildmen (0x4E5900)            task 2
                  train (0x4E59A0)                  task 6
                  build vehicle (0x4E5CA0)          task 16
                  house a person (0x4E5950)         task 3
                  fetch lost people (0x4E5EE0)      task 17
                  fetch lost vehicle (0x4E5F30)     task 18
                  fetch far vehicle (0x4E5F80)      task 19
                  sabotage (0x4E5C40)               task 13
                  populate drum tower (0x4E5BF0)    task 7
                  fetch wood (0x4E5810)             task 1
  11 fixed last   bring new people back (0x4E58B0)  task 5
each evaluator called: its call count += 1 (whether it queued or not)
after the sweep, one bubble pass over the rotating group: a record swaps with the one before it when its call
  count is strictly lower
```
- So the rotating ten drift towards "least often asked first": the ones tried every sweep sink, and one that is
  rarely reached (because an earlier one keeps acting) climbs. Construction is always asked first and task 5 only
  when the eleven others all declined.
- The call counts start at 0, copied with the template when the tribe's AI is set up (`0x461D86`), and are not
  reset after.

### What the computer builds next, and when it wants a hut [exe]
Traced 2026-12-25 (static, `0x4E5580`, the first goal of every sweep). The first line that applies queues one
task 0 and ends the sweep; each queueing still goes through `0x4627F0` (`STATE_CONSTRUCT_BUILDING` on, at least 2
people at rest, not counting the shaman). Attributes: `0x9607EA + tribe x 48`, byte = id - 1000.
```text
count(model) = own buildings of the model + plans without a building yet + task 0s still looking for a site
               (0x4F6480)
decline when task 0s running >= MAX_BUILDINGS_ON_GO
1 drum tower, unless DELAY_MAIN_DRUM_TOWER (tribe+0x596 bit 0x400):
    no finished tower (tribe+0xB85 == 0) and count(tower) == 0, or
    no AI home point (tribe+0x5B4 == 0) and no task 0 for a tower running
2 training buildings, in the order warrior, spy, temple, firewarrior (list 0x5D54E8):
    the tribe may build it, and count < its PREF_<kind>_TRAINS
3 boat hut:     the tribe may build a boat hut, and count < PREF_BOAT_HUTS
4 balloon hut:  the tribe may build a balloon hut, and count < PREF_BALLOON_HUTS
5 small hut (0x4F6520, 0x4F5ED0): HOUSE_PERCENTAGE != 0, and
    the places (building table +0x20) of the tribe's housing (type flag 0x20: huts 3 / 4 / 5, drum tower 1),
    finished buildings plus plans, are fewer than HOUSE_PERCENTAGE, and the tribe may build a small hut
```
- **`HOUSE_PERCENTAGE` is a number of housing places, not a percentage nor a number of huts**, and the population
  is never looked at: a computer whose huts are full does not build another one for that reason.
- Level 1: `HOUSE_PERCENTAGE` reads 3 live and red's large hut alone has 5 places, so red builds no hut while
  that hut stands. Losing it is the only thing that makes it want one. A recording agrees: at turn
  17 600 it still has only its two starting buildings.
- `tribe+0xB85` is the tribe's number of finished drum towers: entry 4 of the words `tribe+0xB7D + 2 x model`, own
  buildings in state 2, recounted every turn (`0x4ECAC0`). `count(tower) == 0` already covers it (a finished
  tower is in the building list), so the test only saves time and the rule is: **no drum tower built, under
  construction or planned**. Its only other direct reader is the walk home of a new convert (`0x4D9F00`): to
  the nearest own drum tower's door when there is a finished one, else to the reincarnation site.

### Wood, housing, converts and spare defenders (tasks 1, 3, 5, 15) [exe]
Traced 2026-12-23 (static). The four tasks a `STATE_*` bit switches that no earlier section covered. Each is
gated first by its bit ("The STATE_* bits are the native tasks' own switches", rev/vehicles.md), then by the
per-task check of `0x4627F0`. The idiom (hold in state 14, order lock, templates, hand out, release) is the one of
"Rally, preach and convert at a marker (tasks 25, 11, 2)"; "done" frees the slot (and the lock and the held
people when the task still had them, `0x4F6840`).

**`STATE_FETCH_WOOD` (task 1, `0x4C7A60`)**: braves cut a load of wood and drop it at a place. Two callers.
```text
gate: STATE_FETCH_WOOD on, fewer than 2 task 1 running (no free-slot margin)
caller A, the sweep (0x4E5810): EXTRA_WOOD_COLLECTION on (tribe+0x596 bit 0x20000)
   centre = the SET_WOOD_COLLECTION_RADII point (tribe+0x5AE), or the AI home point (0x4F6020) when 0
   inner d = tribe+0x5BB, outer c = tribe+0x5BC
   queue task 1 {centre, first index 4d(d-1), last index 4c(c+1) - 1, deliver home}
caller B, a stalled build (task 0 while building, 0x4F6320): each run of task 0, the site's object
   a building in state 1 whose stage (+0x78) changed since the last run -> remember the stage, counter = 0
   else -> counter += the number of busy task slots; counter > 200 -> counter = 0, and if a slot is free:
   queue task 1 {the site cell, first index 48, last index 0x3FFF, deliver to the site}
task 1:
  0: copy the three parameters; 40 cells per run
  2: walk the spiral (0x49C890) round the centre from the current index, 40 indices per run:
       index > last -> done (nothing found)
       the cell has land (terrain table 0x5AA328 bit 0x1); in its thing list, the first of:
         an own person carrying wood (+0x78 != 0) and at rest (0x4F25B0) -> carrier = it, -> lock, then 5
         a wood source (scenery type flag 0x4: trees 1-6, wood pile 11, type 20) standing on walkable ground (0x518200 == 0)
           -> tree = this cell, workers = 0, -> lock, then 7
  5: the carrier alive -> held, cooldown 20 -> 9; else done
  7: up to 2 attempts per run, stopping at 2 workers:
       one brave (0x4F7DC0: braves only, the nearest to the centre, flags 0x20: none from inside a building)
         with a route to the tree cell's centre (0x4F3A20 -> the route planner) -> held, workers += 1
       no brave found: the object on the centre cell (a building's plan, +0x82, when it is a building) with
         more than 2 workers (+0x9A > 2): the first of its 20 worker slots (+0x6A) not already held that has a
         route -> held, workers += 1; nobody -> stop trying: workers > 0 -> 8, else done
     2 workers -> 8; after the attempts with 0 workers -> done; else try again next run
  8: templates: kind 7 (gather wood) at the tree, then kind 3 (move) and kind 9 (drop at the place) at the
     destination; hand out, release, done
  9: templates: kind 3 and kind 9 at the destination; hand out, release, done
destination: deliver home -> the AI home point; deliver to the site -> the site cell; then, from the object on
  that cell: a building -> its door point (0x4044B0); another object (the plan) -> its work point (0x4B9FC0)
```
- Kind 9 drops the whole load as wood piles where it arrives (rev/orders.md "Order kinds and player commands";
  the piles of rev/buildings.md "Where the load goes"). So the wood is not handed to anything: it lies at the AI
  home point (usually the first drum tower's door) or by the stalled site, where builders' wood search takes it.
- The sweep caller is off unless a script says `EXTRA_WOOD_COLLECTION ON`. With `SET_WOOD_COLLECTION_RADII
  inner outer x z` never given, both radii are 0: indices 0..65535, the whole spiral nearest first.
- The stalled-build caller: task 0 runs about once per turn shared among the busy slots, so the counter grows by
  about 1 per turn (inferred): a site whose stage has not moved for about 200 turns (17 s) gets a wood party. It
  searches from ring 4 of the spiral outward, and it may borrow builders from the site itself when the site has
  more than 2.
- Only braves are recruited; at most two parties at once.

**`STATE_HOUSE_A_PERSON` (task 3, `0x4C81A0`)**: puts one homeless person into a hut, or moves a lone one.
```text
gate: STATE_HOUSE_A_PERSON on, no task 3 running, more than 4 slots free
evaluator (0x4E5950 -> 0x4F8CB0), over the tribe's person list in order:
  pass 1, the first: not a ghost (+0x10 bit 0x800), not linked to a busy unit (0x4F7720), at rest
          (0x4F25B0), not housed (+0xE bit 0x80), +0x76 bit 0x800 clear (set on going into a
          training building, 0x4347B8, and by the picks of tasks 6 and 16), not the shaman
  pass 2, none found: the first housed one whose building is a hut (type flag 0x20, not the drum tower) and is
          the large hut (3), or holds only that person (occupants +0xA6 == 1)
  with 0x89D17C bit 0x10 set, both passes take braves only
  queue task 3 {person}
task 3:
  0: person gone -> done; hut = 0x4F8B30 (below): none -> done; the person already inside that hut -> done;
     else -> lock, then 5
  5: the person still at rest, +0x76 bit 0x800 still clear -> held (unless +0xE bit 0x10), cooldown 20 -> 7; else done
  7: the hut still alive, ours and not being built (state != 1): template kind 8 (go into the building) at the
     hut; every held person gets +0x14 bit 0 (available); hand out, release, done; else release, done
hut search (0x4F8B30), over the tribe's building list, huts only (type flag 0x20, not the drum tower), finished
  (state 2), occupants < capacity (3 / 4 / 5); d = squared cell distance (0x49C720) to the person's cell:
  1. the last small or medium hut with d <= 100 and exactly one place left
  2. else the nearest small or medium hut with d <= 100 (ties: the later in the list)
  3. else the last hut of any size with a free place, at any distance
```
- So a homeless person goes to the nearest small or medium hut within 10 cells, preferring one it fills; only
  when there is none does it go to a large hut, or to a far one.
- Pass 2 moves a person who sits alone in a small or medium hut into a nearly full one close by, and takes
  people out of a large hut for a smaller hut within 10 cells; when the search lands on the hut it is already in,
  the task ends without an order.
- One person per task, one task at a time. This is not the brave's own idle hut search (rev/buildings.md, the
  idle helper `0x4D9BD0`), which runs for every tribe.

**`STATE_BRING_NEW_PEOPLE_BACK` (task 5, `0x4C8070`)**: sends every freshly converted person to the home point.
```text
gate: STATE_BRING_NEW_PEOPLE_BACK on, no task 5 running, more than 4 slots free
evaluator (0x4E58B0 -> 0x4F5F40): some person of the tribe has +0x10 bit 0x40000 ("new")
  the bit is set on the brave made from a converted wildman (0x4D7FD0 at 0x4D804B, called by the Convert spell
  0x512350 and by process_flatten_land; not when the wildman's +0x7F bit 0x2 is set) and on a person won by a
  preacher's sermon (0x4D8755)
task 5:
  0, 2: take the lock (wait for it)
  3: every person with the bit: clear it; unless dying (+0xC bit 0x100000) -> held; cooldown 20
  5: template kind 3 (move) to the AI home point (0x4F6020); hand out, release, done
```
- Without this task (or for the player) the bit is cleared by the idle helper (`0x4D9BD0`): once the person has
  idled 256 turns (+0x87), it walks to its tribe's nearest drum tower door, or to the tribe position, when that is
  16 or more cells away (`0x4D9F00`). For a computer tribe the sweep usually comes first (it runs every 64 turns
  and task 5 is its last resort), so the new people walk to the home point instead, from wherever they were
  converted, the moment nothing else is wanted.

**`STATE_FIREWARRIOR_DEFEND` (task 15, `0x4C8FE0`)**: posts one warrior or firewarrior on a guard ring near home.
```text
gate: STATE_FIREWARRIOR_DEFEND on, no task 15 running, the tribe has a warrior or a firewarrior
      (headcounts tribe+0xA2D, +0xA33; tribe+0xA27 + 2 * person type), more than 4 slots free
spawned only by task 9 (the base watch, STATE_DEFEND_BASE), at the end of a pass that found no intruders, when
  INT_ATTR_USE_PREACHER_FOR_DEFENCE != 0 and a slot is free: a 1-in-2 roll picks task 11, else task 15
  (each only if its own gate passes); queued at sub-state 2
task 15:
  2: point: home point + a random offset per axis, random(r) - r/2 half cells, r = (tribe+0x36C -
     DEFENSE_RAD_INCR) * 4, or 12 when that is 0; then the first of 23 cells along the spiral round it
     (0x49C890), at the cell centre, on walkable ground (0x518200 == 0) and inside the tribe's settlement area
     (0x4F3EF0) -> lock, then 3; none -> try again next run (a new random point)
  3: spare = (warriors + firewarriors) / 2 - those of them on a guard ring (0x4F3FF0: state 10 or 33, current
     order kind 11 or 25, not done); spare <= 0 -> done
     the nearest warrior or firewarrior to the point (0x4F7DC0, flags 0x44) -> held (unless +0xE bit 0x10),
     cooldown 20 -> 5; none -> done
  6: template kind 11 (guard ring) at the point, extra bytes 0x606; hand out, release, done
  while past 4: the defender gone, or a cancel -> done
```
- So at most half the tribe's warriors and firewarriors (together) stand on these posts; the others stay free.
  A post holds until something re-orders the fighter (kind 11 never completes, rev/orders.md "Formations, guard
  posts and sidestepping"); a dead one is replaced at a later base-watch pass (inferred).
- It needs three switches: `STATE_DEFEND_BASE` (task 9 runs at all), `STATE_FIREWARRIOR_DEFEND` and
  `INT_ATTR_USE_PREACHER_FOR_DEFENCE` != 0, and it only runs on a quiet pass. The point is near home (12 half
  cells wide before any building) but always inside the settlement area. Task 11 uses the same point search with
  24 instead of 12.
- The extra bytes 0x606 read as the ring's scan radius, 6 cells (as on the guard-post ring of rev/orders.md
  "Guard posts (the camp fire)"); reading unverified.
