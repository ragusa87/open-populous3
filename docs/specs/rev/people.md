# People: walking, physics, idling, wildmen, health

Part of the original engine analysis ([index](README.md)).

## Walking speed [exe]
Each person type has a movement profile (table 0x5A7B90, 26 bytes each, picked by unit+0x30) whose speed at +4 is
a named constant. When a person starts a walk (0x4D4F40, 0x4D6660):
```text
speed = SPEED + rand % max(1, SPEED / 4)          # 100 to 125 % of the constant, kept at unit+0x5F
if bloodlusted: speed *= 2
```
The speed is in world units per turn (512 per cell): the move helper 0x4E6A70 adds `speed × sin/cos(angle)`
(table 0x5DDDE8, 2048 = full turn, 16.16) to the position. A walking person moves through its velocity vector
(+0x49, +0x4D), applied by the person physics step 0x4E6D00; the walk code checks that vector against `speed²`
(0x4E9207).

| Type | Constant | Exe | File | Per turn (file) | Cells per second |
|---|---|---|---|---|---|
| brave | `BRAVE_SPEED` | 64 | 70 | 70-87 | 1.64-2.05 |
| spy | `SPY_SPEED` | 64 | 66 | 66-82 | 1.55-1.93 |
| warrior | `WARRIOR_SPEED` | 48 | 59 | 59-73 | 1.38-1.72 |
| preacher | `RELIGIOUS_SPEED` | 48 | 58 | 58-72 | 1.36-1.70 |
| shaman | `MEDICINE_MAN_SPEED` | 56 | 58 | 58-72 | 1.36-1.70 |
| firewarrior | `SUPER_WARRIOR_SPEED` | 32 | 55 | 55-68 | 1.29-1.60 |

Other speeds seen in the spell code, same unit: panic and burning runs 110 (2.6 cells per second), the angel of
death's throw 400, whirlwind 120, insect swarm 80.

Not traced: whether slopes change the walking speed (no slope factor seen in a first pass over 0x4E6D00), and the
movement profiles of wildmen, the angel of death and creatures.

## Person physics [exe]
Every person, every turn, goes through one physics step (0x4E6D00), with the numbers of its movement profile
(table 0x5A7B90, see "Walking speed"). It has three modes:

```text
blown (+0xC bit 0x80000, set by a blast push):           # 0x4E7307
    if ground(pos) < height:  in the air: scream once on take-off, gravity, air drag, spin, move
    else:                     landing (dust, fall damage), then slide downhill with friction until still
otherwise:
    ground = ground(new position)
    if ground >= height:      height = ground              # rising ground lifts it: slopes, bridges, hills
    else:                     falling (0x4E71CD): gravity, air drag, move, until the ground is reached (0x4E72E9)
```

| Rule | Value (persons: braves and specialists) |
|---|---|
| Velocity caps | 192 on each horizontal axis, 512 vertical (profile +0x8 / +0xA and +0xC / +0xE), applied every step |
| Gravity | 32 per turn off the vertical speed (profile +0x12), while above the ground |
| Air drag | 2 per turn off each horizontal axis, towards 0 (falling and blown) |
| Blown, in the air | the unit spins: its heading turns by 147 (of 2048, about 26°) per turn; a scream when it takes off (one sound for the player's shaman, another for other shamans, a third for others rising faster than 90) |
| Blown, landing | vertical speed ≤ −100: dust (7/3) and a sound; ≤ −200: `FALL_OUT_OF_WW_DAMAGE` (700, ignoring the shield), not on terrain with flag 2 - live-confirmed exactly (-700 life, the turn after `height` reaches ground), 3 separate landings, pop3-rev/docs/cheat.md |
| Blown, on the ground | a slope push (3/8 of the cell's height drop, "Blown on the ground: slope push and friction") is added, then friction takes 28 per turn off each horizontal axis (profile +0x14), 72 on shore/sea shapes (+0x16), only on a walkable quarter; the unit faces where it slides |
| Ordinary fall | ground dropping under a person (earthquake, erosion, flatten lowering) makes it fall with gravity and drag; the fall damage above is only in the blown mode, so an ordinary fall seems harmless (static, not tried live: the grounded path's 0x4E9950 is the walk's side-step upkeep, not a landing) |

- People do not need the terrain's "ground moved" flag: this step follows the ground every turn ("Terrain
  changes: what reacts").
- Example: an earthquake's drop of up to 600 under a person: it falls for about 6 turns (0.5 s) and lands at
  about −190, below the fall-damage threshold even in the blown mode.
- **`ground(pos)` identified and traced this session, answering TODO.md's open "landing on a cliff or a building"
  question: `0x44E940`.** It is a pure TERRAIN-MESH height query - bilinear interpolation of a cell's 4 corner
  heights (read straight from the per-cell struct at `0x8A03E4`, picking the diagonal split from the cell's own
  flag bit, falling back to an edge-interpolation table `0x8A03E8` when the position straddles a cell boundary) -
  **with no class, building, or unit check anywhere in it.** So: a cliff is handled correctly for free (it's just
  steep terrain, the same interpolation everywhere), but **a building gets no special treatment at all** - a
  falling/thrown person's touchdown height is always the raw ground height of the cell, regardless of whether a
  building sits on it. There is no "stands up on the roof" behaviour to trace; if a blown person's flight carries
  it over a building's footprint, it lands at ground level there exactly as it would on open ground (visually
  passing through/landing inside the building's base, not on top of it) - this resolves that TODO item as "no
  special handling exists", not as "not yet found".
- The landing-effects block (dust/sound at vel.y ≤ −100, `FALL_OUT_OF_WW_DAMAGE` at ≤ −200) is gated by the
  landing cell's own terrain-shape-class byte (table `0x5AA328`, bit `0x2`) skipping it entirely on that one shape
  class (not identified further this session) - on top of the already-documented "none on water cells". The scream
  on touchdown (not to be confused with the take-off scream above) is per-type: a shaman plays sound group `0x1B`,
  a wildman stays silent, everyone else plays group `9` - only when life is still above 0 after any fall damage.
  The fall-damage amount itself is read from a named tunable, `0x5AA534` (`FALL_OUT_OF_WW_DAMAGE`, matching the
  live-measured 700 exactly), applied via `0x4DA080` with no attacker (−1).

### Knockback and landing [exe]
Traced 2026-12-08.
- **Pushes add up.** A firewarrior's bolt adds to the velocity: horizontal 64 along the thrower-to-
  victim angle (scaled by the slope rule, at least 3) and vertical +110, with no "already blown" exemption. Two
  bolts give twice the push; the caps (192 per horizontal axis, 512 vertical) still apply. A living warrior or
  preacher is not flung: its vertical speed is **set** to 36 (a hop), which can cancel a fall and its damage. A
  person inside something is not flung either.
- **Settling** (every blown turn): once grounded, on a walkable quarter-cell ("Walkable slope"), and
  slow enough (`vx² + vz² <= s² + s/4`, `s` = the profile's speed), the blown flag is cleared and:
```text
firewarrior with a target still in range: save state, person state 36 (resume throwing)
other person: save state; clear its walk; person state = the type's default (10 for brave..shaman, 8 for a
              wildman, 28 for an angel of death)
```
  State 10 re-runs the current command group, so **the order is kept** and only the state in progress is
  replaced (an idle person then goes on to state 19 as usual). The person's state handler keeps running during the
  flight, but it cannot walk.
- **Landing in water**: no instant death, and no landing sound or fall damage on water (shape class bit 0x2); the
  landing dust puff does appear, on every landing (corrected 2026-12-08).
  The person slides with the shore/sea friction (72 per axis) until it settles, then the drowning check (escaped
  while airborne) applies: person state 2, the same as walking in; state 3 if its life is already 0. Flat sea
  quarters are walkable for the settle test (measured on level 1: no cell carries flag 0x4, and every open-sea
  quarter's walkable bit is set, 65 528 of 65 536 quarters walkable), so a person thrown into the sea settles there
  and drowns in place.

### Walkable slope [exe]
Traced 2026-12-08. Steepness is tested per **quarter-cell** (256 × 256 units), from a bitmap (rebuilt
locally by every terrain change):
```text
walkable(quarter) = not (cell flags & 0x80004) and max(corners) - min(corners) <= WALK_ALT_DIFF2 (384)
corners: the corner heights of the cell triangle the quarter lies in (diagonal split from cell bit 0x1),
         all four for the two quarters the diagonal crosses
```
- Route search treats a non-walkable quarter as blocked, and a walk step into one is refused (the step check's
  verdict 3).
- A person standing on a non-walkable quarter (after a refused step, or every turn when its walk flags ask for
  it) is switched to the blown slide: it slides down the slope with no friction until it reaches a walkable
  quarter slowly enough, then settles as above. So walking down a face steeper than 384 per triangle means sliding.
- A second bitmap with `WALK_ALT_DIFF2_SHALLOW` (210) is built too (0x96CABA; the 384 one is 0x96AABA). The route
  search reads it first: a route over quarters with spread <= 210 is preferred, the 384 map is used only when that
  finds none ("Route planning and following" below; corrects "no reader was found").
- When it is rebuilt (traced 2026-12-08): never globally during play. At level load the whole map; then locally,
  the same turn the ground changes: every height-changing effect (the levelling step of Flatten, plan flattening
  and site levelling, Volcano, lava flows, Earthquake, Lightning's ground hit and the other land effects) calls
  the shared "ground moved" area notification, which rebuilds both bitmaps over the changed square (the cell plus
  the caller's radius); and when a cell's blocking flags change (a tree, building or other blocking object added
  or removed), that cell is rebuilt with a radius of 1.
- The two forbidding cell flags (traced and measured 2026-12-08): flag 0x4 is the level's **no-access** square, set
  at load from the level file's `NoAccessSquares` section (any non-zero byte) and cleared when a level is cleared;
  only levels 2 (40 cells) and 79, the tutorial (174 cells, the live flagged set matches the file exactly), have
  any. Flag 0x80000 is a **blocking object** on the cell, recomputed whenever the cell's objects change: a prayer
  head (scenery 9) standing on the map, not the inert templates a trigger clones later, or an active portal
  (scenery 14). Checked live on levels 2, 9, 18 and 79: the flagged cells are exactly the cells of the placed
  heads. Either flag makes all four quarters unwalkable; flag 0x4 also refuses walk steps outright and building or
  guard-post placement.
- The cell's diagonal (cell flag 0x1), recomputed with the cell's other terrain fields whenever its corners change
  (and at load), verified on every cell of levels 2, 9, 18 and 79 (the no-access set matched the file on all four):
  ```text
  A = h(x, z), B = h(x+1, z), C = h(x, z+1), D = h(x+1, z+1); avg = (A + B + C + D) >> 2
  m = the largest |corner - avg|
  flag 0x1 set   if |A - avg| == m or |D - avg| == m     # ties count; a flat cell is set
  flag 0x1 set   -> the cell is split along B-C; clear -> along A-D
  ```
  So the split always isolates the corner that sticks out most in a triangle of its own (when that corner is A or
  D the fold runs B-C, otherwise A-D).

### Route planning and following [exe]
Traced 2026-12-15, static. **The original does not run A\*.** A move order's route is planned once, when the
order starts, by a **greedy line walker with two-way wall following** (a "bug" planner) on the 256 x 256 grid of
half-cells (the walkable quarter-cell grid), first over gentle ground only (spread <= 210) and, if that fails,
over all walkable ground (spread <= 384). The trail is shortened (skips of up to 4 points where a straight
4-connected line is clear), turned into at most **23 waypoints** (cell centres) and stored in a **shared,
refcounted route record** (400 records); a unit holds only a record id and a waypoint index, and a unit sent from
(almost) the same cell to the same goal reuses an existing record instead of searching. Each turn, after the walk
step, the unit moves on to the next waypoint once within 224 units per axis of the current one. **A refused walk
step never replans**: the physics side-steps and keeps the same route and waypoint. The only replans are explicit
requests, served first thing in the person's next turn: reaching the last stored waypoint while the destination
is in another cell (a route cut at 23 waypoints is continued this way), a boat leg that has gone, a failed
boarding, or a refused step that comes more than 64 walk turns after the last detour ended or the last plan
(corrected 2026-12-23: 0x4E9720 then also asks for a replan, rev/orders.md "Formations, guard posts and
sidestepping"). A search that fails stores its (from cell, to cell) pair in an **8-slot failed-route cache** for **16
turns**; any search between the same two cells in that time fails at once. A failed plan leaves the unit heading
straight at its destination with the "no route" flag set, which the order code turns into person state 33
("Stranded").

**Who plans, and when.**
```text
set_walk_route(unit, dest)                                    # 0x4E9D80, the only route-planning walk start
    vehicle terrain fix 0x4EC3F0 (not route related)
    plan(unit, dest)                                          # 0x4E9E80
    steer target (+0x57) = current waypoint (+0x53); re-steer (+0xC 0x1000), heading mode off (+0xC 0x80)

plan(unit, dest):                                             # 0x4E9E80
    final destination (+0x4F) = dest; clear "no route" (+0x10 bit 0x10000000)
    plans = unit +0xC bit 0x2000000 (per order kind, rev/orders.md "Order kinds and player commands")
            and not (in a vehicle (+0x9F) with +0x13 bit 0x2)
            and global 0x895DA6 bit 0x40 clear (debug menu "No Jan Navigation"; also on during Armageddon)
            and one-shot skip 0x9557C0 clear (cleared when seen; no writer found)
    per-tribe budget: searches this turn (word 0x9557B6[tribe], zeroed every turn by 0x4EC738) against a cap per
        controller type (byte 0x89CE5D / 0x89CE5F); the cap is 0 = unlimited, set to 0 at every level load and
        never written elsewhere -> in practice no budget
    not planning or over budget -> release the old record; current waypoint (+0x53) = final destination
    from = unit position, to = dest, in cells
    from and to in the same building's footprint -> no route (walk straight)
    from in a building footprint (cell flag 0x200) -> from = that building's door point (0x4044B0)
    to in a building footprint and not usable by this unit (0x518070, below) -> to = its door point, "adjusted"
    in a vehicle -> from = the vehicle's position
    else a from / to cell on a shore shape (coast table 0x5AA328 bits 0x3C) -> moved one cell (512) along a
        direction from 0x4655F0 (+180 degrees), the land side (as a vehicle's exit point); the to side sets
        "adjusted"
    adjusted -> final destination = adjusted to; +0x10 |= 0x4000000
    id = find_shared_route(unit, from, to) or search_route(unit, from, to)        # 0x4EA550, 0x4EA970
    found -> clear the replan request (+0xC bit 0x80000000); release the old record; take id (refcount +1);
             waypoint index (+0x67) = 0; +0x53 = waypoint 0's centre; 0x4EA300 (passenger flag +0xC 0x8000000);
             then one follow step (0x4EADC0) at once
    none  -> release the old record; +0x53 = final destination (heads straight at it); "no route" stays set if
             the search set it
```
Planning is per order kind (rev/orders.md "Order kinds and player commands": kinds 11, 12, 19, 21 never plan).
The bit is also set directly by kind 30 (0x43DAA0), person state 38 (0x4DF670) and 0x4F1500, and cleared by the
angel (0x4DBA69), pre-fight (0x518C2F) and the attack-order start (0x51B271).

**The planner.**
```text
find_shared_route(unit, from, to):                                        # 0x4EA550
    the unit's current record is pinned (flag 0x4) -> keep it
    scan the in-use records (refcount > 0, not pinned, not the unit's own), from the last assigned id down:
        start == from and goal == to (cells)                               -> reuse
        goal == to, no boat leg / vehicle goal (flags & 3 == 0), the unit not in a vehicle,
        and |start - from| <= 1 cell on each axis (torus-wrapped)          -> reuse (walks from waypoint 0)
    none -> 0

search_route(unit, from, to):                                             # 0x4EA970
    failed-route cache hit (from cell, to cell) -> set "no route", return 0
    a free record (refcount 0) among 400, from after the hint 0x9557AC (circular); none -> return 0
        (no "no route" flag, no cache entry: the unit walks straight)
    vehicle routing (tribe +0x93D bit 0x20, unit not +0x10 bit 0x8, not +0x15 bit 0x20, not in a vehicle):
        trip with 0x450590(from, to) > 100 (squared half-cell distance: more than 5 cells)
        -> an own vehicle with a free seat within 0x800 of the start (0x466920): plan to it first
    else / that failed: ground search 0x420840 (boat legs allowed with tribe +0x93D bit 0x20)
    failed and vehicle routing: try a vehicle 0x800..0x2800 away the same way
    success -> record start/goal = the search's endpoints; flags 0x2 goal is a vehicle, 0x1 some waypoint on
               water; count = min(waypoints, 23); return the id
    failure -> cache (from, to) for 16 turns, set "no route", return 0

ground_search(unit, from, to, boats_ok) -> found / failed                 # 0x420840 (returns 0 found, 1 failed)
    start and goal marked land or water (coast table bit 0x1; a water start is "on a boat" only if a boat is
        there, 0x4665C0)
    same cell -> found, no waypoints
    land walker whose goal is water (coast bit 0x2) -> failed
    trail cap 200 points (0x9557BE, set at every level load)
    goal images: the torus is 256 half-cells wide; 2 or 4 copies of the goal shifted by 0 / +-256 per axis,
        the shorter way round first (0x420DD0)
    for each goal image, stop at the first success:
        for each terrain pass (boats may add a "boarding" pass):
            for bitmap in [shallow (spread <= WALK_ALT_DIFF2_SHALLOW 210), normal (<= WALK_ALT_DIFF2 384)]:
                core search
    found -> drop repeated points, shortcut pass (0x421B70), waypoints

core search:                                                              # 0x421130
    half-cell grid; 4-connected steps (0,+1) (+1,0) (0,-1) (-1,0) (table 0x59BD90)
    iteration budget 1500 (0x59BD8C): +1 per straight step, +2 per wall-follow round
    goal: the goal point (within 1 per axis on water); its 3 x 3 half-cell neighbourhood for a boat landing
    loop:
        next straight step toward the goal: a 4-connected Bresenham staircase (0x421F30)
        open -> append to the trail; trail full (200) -> fail; at the goal -> found
        blocked -> two wall followers at once, one turning left, one right ((d-1)&3, (d+1)&3), one step each per
            round (0x4222D0) until one leaves the wall, both are stuck, or the budget is spent; the winner's trail
            is de-duplicated, shortcut and appended (0x4229A0), and the straight walk resumes from its end
    budget spent -> fail
```
The only "cost" is the gentle-ground-first order: no per-step cost, no shortest-path guarantee.

**The wall follower, one step** (0x4222D0, traced 2026-12-24, static). `t` = +1 or -1, `d` = its heading (0 +z,
1 +x, 2 -z, 3 -x), `hit` = the cell where the straight walk was blocked:
```text
while the step along d is blocked: d = (d - t) & 3; 4 blocked in a row -> stuck
d0 = d; move one half-cell along d
the step along (d + t) & 3 (the wall side) is open -> d = that: it turns round the corner
turned at all this step -> a corner point goes on the trail;
    may_leave = not past the goal along d0
at the goal (within 1 per axis on water) -> leaves
leaves when all of these hold, else keeps following:
    may_leave
    the goal is not behind it along d, and not on the wall side
    it is inside the box between hit and goal, widened by 1 per axis (an axis where both are equal: no test)
    it is not back on hit
    the step along d0 is open; then, one step further along d, either that point is level with the goal on an
        axis, or the step along d0 is open there too
a step between land and water that the search allows (boarding, landing) also ends the following
trail + points >= the cap (200) -> stuck
the two followers on the same cell with opposite headings -> both stuck: the wall is closed round them
```

**A route-length query** (0x422DF0) runs after the shortcut pass only when asked for, and never changes the route:
it counts the route's steps and collects which live tribes' settlement areas (cell +0xF high bits) it crosses. Its
one user is the wood search (0x494A20 -> 0x494D10), which gets back the length and one of: reachable, unreachable,
reachable through another tribe's area.

**Is a building cell usable by this unit** (0x518070, for the destination): ordinary unit -> only when it is
inside that same building with +0xC bit 0x20000000 set; a unit with +0x10 bits 0x10007 -> the rule below, and
the cell must also be plain land, not flagged 0x4, not steeper than the current limit.

**Units that may walk on a building's cells** (0x517F10, +0x10 bits; the first set bit decides):
```text
0x1      building under construction (state 1): only when it is the one its +0x89 object belongs to (+0x92), or
         +0x89 is 0;  any other state: a building of its own tribe
0x2      the building in +0x89, and not under construction
0x4      the building in +0x89
0x10000  the building its order's target (+0x72) stands on
```

**What blocks a half-cell step** (0x422020; the last cell's verdict is cached per search):
```text
walkable bitmap bit clear (the current pass's)  -> blocked (steep, flag 0x4 no-access, flag 0x80000)
land walker:
    building footprint (cell flag 0x200) -> blocked; units with +0x10 bits 0x10007: 0x517F10 decides (above)
    water: shore shape, boats allowed and an own boat there (0x4663C0) -> "board here", else blocked
on water: land -> blocked unless boats allowed and the boat can land there (0x464F90) -> "land here";
          sea cells -> 0x465510 (not traced)
```
Only the footprint blocks, not the ring around it, so a one-cell lane between two buildings is walkable; there are
no diagonal steps, so two blocked cells touching at a corner seal the gap.

**Waypoints and shortcuts.** The trail (start, goal, then up to 200 points of x, z in half-cells and a mode byte,
0 land / 1 water) becomes the waypoint list (0x421960); two consecutive points 128 or more apart (a torus seam
jump) get their midpoint inserted; for order kinds with flag bit 0x4000 a route ending on a boat landing loses its
last one or two points and the unit gets +0x10 bit 0x4000000 (not traced further). The record keeps the first 23.
The shortcut pass (0x421B70) tries, from each point, to jump 4, then 3, then 2 points ahead when the straight
staircase between them (0x421CB0, same step rule and blocking test) is open and both points are in the same mode,
dropping the points between, until nothing changes: a local window, not a full line-of-sight straightening.

**The stored route.** Pool at 0x955C29, ids 1..400, record = 0x955C29 + 0x6D x id (id 0 = no route):
```text
+0x00 i16  refcount (units using it), 0 = free
+0x02 u8   flags: 0x1 a water waypoint, 0x2 goal is a vehicle, 0x4 pinned (0x4EA400, for the stranded escape
           0x4D9650: kept with its flags when the refcount drops to 0, kept by its owner's next plan); zeroed when
           the refcount reaches 0 unless pinned
+0x04      start (x, z, mode, -)        +0x08 goal (x, z, mode, -)
+0x0C      23 waypoints (x, z, mode, -), half-cell units, used as the cell centre ((v & 0xFE) + 1) << 8 (0x4EA4C0)
+0x6C u8   waypoint count (0..23)
pool counters: 0x9557B0 records in use, 0x9557AE last assigned id, 0x9557AC next-free hint
```
On the unit: `+0x63` i16 record id, `+0x67` i8 waypoint index, `+0x4F` final destination, `+0x53` current
waypoint (world position), `+0x57` steering target, `+0x65` side-step streak (zeroed by every plan). Releasing
(0x4EA460, also inline): id and index to 0, refcount - 1; done on heading changes (burning, state 23), building
entry and the other callers of 0x4EA460.

**Following, every turn** (0x4EADC0, at the end of every person physics turn after the walk step, 0x4E786E, and by
the vehicle movement pass, 0x4E8818; skipped without a record or with `+0xE` bit 0x8):
```text
target = centre of waypoint[index] (the record start if count == 0)
radius, per axis (|d| <= radius):
    on foot, current and next waypoint on land (or current is the last)  -> 224
    on foot, next or current on water, or a vehicle goal                  -> 576 and a boarding action
    in a vehicle: landing waypoint -> 576 + disembark; water waypoint -> 224 (576 before a landing)
not within radius: every 16 turns (class_counter & 15 == 0), on foot: a boat leg's boat gone (0x4EBAB0)
    -> replan request
within radius, plain land step:
    last waypoint: final destination in the same cell -> release the record; +0x53 = +0x57 = final destination
                   (steer to the exact point), re-steer
                   else -> replan request, route kept                    # route cut at 23, or partial
    else: index += 1; +0x53 = +0x57 = centre of waypoint[index]; re-steer, heading mode off
within radius, boarding / landing waypoint: board the boat there (0x4663C0 / 0x4664C0 + board_vehicle 0x4657D0)
    or disembark; failure -> replan request
passengers copy their vehicle's record id / index / target, or get a replan request (0x4EB3A3..)
```

**A refused step, replans and the failed-route cache.**
- **Refused walk step** (person physics 0x4E6D00, step check 0x5178D0 verdicts 1-4: building, flag 0x4, steep
  quarter, water): `walk_sidestep` (0x4E9720) tries side headings, 2 passes x 11 tries at +-170, +-340 ... +-1020
  of 2048 (rev/orders.md "Formations, guard posts and sidestepping"); the first legal one is taken for a timed
  detour, after which the unit re-steers to `+0x57`, the same waypoint. None legal: it stands (or starts the steep
  slide). **Route, record and waypoint index are untouched; no search runs** (except: a block more than 64 walk
  turns after the last detour or plan also sets the replan request below).
- **Replan request** (`+0xC` bit 0x80000000), served at the top of every person turn by 0x4D42A0 (the first call
  of the person handler, 0x4D32BB): clear it and, unless in heading mode (`+0xC` bit 0x80), `set_walk_route(unit,
  final destination)` from where the unit stands. Set by the follower (last waypoint not in the destination's
  cell, boat leg gone, boarding failed) and by vehicle code for passengers (0x463FCC, 0x466897, 0x4E8804). A ground
  change sets none (rev/spell-effects.md "Terrain changes: what reacts"). Readers of the bit were searched by
  pattern; only 0x4D42A0 serves it (an indirect test could be missed).
- **Failed plan**: "no route" (`+0x10` bit 0x10000000) stays set and the unit heads straight at its destination;
  `order_execute` reads it every turn (0x4325F4) and the (re)commit helper 0x432260 puts the unit in person state
  33 (0x4324A2), unless `+0xE` bit 0x10 ("Stranded" above).
- **Failed-route cache**: 8 slots of 10 bytes at 0x955BD9, cleared at level start (0x4EC6AC):
  ```text
  +0 i16 timer   +2 u8 from x   +3 u8 from z   +6 u8 to x   +7 u8 to z      (half-cell units, even = a cell)
  lookup, first thing in every search_route: a slot with timer != 0 and the same from and to cells
      -> fail at once: "no route" set, no search, no record
  insert, when the whole search_route failed (vehicle retries included): the slot with the smallest timer (an
      expired one first, ties to the lowest slot) gets timer 16 and the pair
  expiry: 0x4EC390 every turn (rev/turn.md "Order of work inside a turn", step 25): each non-zero timer - 1
      -> an entry lives 16 turns (1.33 s)
  key: the two cells only (after the door / shore adjustments), not the unit, tribe or mobility
  ```
  So when a whole group is sent to a point that cannot be reached, only the first member searches; the others from
  the same cell fail at once for 16 turns, and a stranded unit or a replanning one at the same spot does not re-run
  a failing search every turn. Successes are not cached here (the shared records do that).

Open leads (unverified): the trail append (0x4229A0); the boat-leg helpers (0x4663C0, 0x4664C0, 0x4665C0, 0x464F90,
0x465510, 0x466920; tribe +0x93D bit 0x20 reads as "routes may use vehicles"). The one-shot skip 0x9557C0 is only
read and cleared in this build, so it never fires. A live check worth doing: block a walker's route mid-way with a building and watch `+0x63`, `+0x67` and
`+0xC` (expected: same id and index, side-steps, no replan).

### Blown on the ground: slope push and friction [exe]
Traced 2026-12-08. Each turn a blown person starts on the ground, in this order:
```text
landing turn only: the landing pose and a dust puff (7/3), always, water included; sound and fall damage only
    when vy <= -100 and not on water (damage when vy <= -200)
slope push, at the position before the move:
    the terrain triangle under the person (the cell split along its own diagonal); sx, sz = its height drop
    across the cell (512 units) along x and z, downhill positive toward +axis
    push = (floor(3 * sx / 8), 0, floor(3 * sz / 8))          # arithmetic shift: -1 stays -1
    valley crease: if the slope 76 units to the +x side points -x and 76 to the -x side points +x, push.x = 0
    (same along z); added on every grounded blown turn, walkable quarter or not; no cap of its own
friction, only if the quarter under the person (before the move) is walkable:
    d = 28 on plain land, 72 on any shore or sea shape (profile +0x14 / +0x16; the same for every person profile)
    each horizontal axis: |v| < d -> 0, else v -= sign(v) * d             # snaps to 0, never flips the sign
caps: 192 per horizontal axis, 512 vertical (profile +0x8 / +0xA)
move by (vx, vy, vz); heading = the direction moved; building collision; settle check at the new position;
height = max(height, ground)
```
So on a walkable quarter a sliding person keeps accelerating only where 3/8 of the height drop beats the friction
(a drop of 78 or more per cell on land, 195 on shore or sea); elsewhere it stops. On an unwalkable (steep) quarter
there is no friction, so it slides on down. Measured: a brave landing on land at -170 slid -142, -140, -138... (28
of friction against about 26 of slope) until it settled.

## Idle behaviour [exe]
A person's per-turn state dispatch (`unit_processing_class_1_person`, table at 0x4D3D18, keyed by `+0x2C − 1`,
decoded in full: 44 entries, state N's handler at row N−1) was read end to end for the states below.

Auto-housing (traced 2026-12-04): a human tribe's idle brave never looks for a house. Each hut with room pulls in,
every 16 turns, one brave of its tribe standing idle (more than 16 turns) in the 3 × 3 cells just outside its door;
only computer tribes' idle people search for a house (16 cells, after 256 idle turns). Pseudocode under "Building
construction and wear", after the per-person idle helper.

### The idle hand-off: state 1, then state 10
State 1 is **not** the persistent idle state (correcting the earlier unconfirmed guess). Its handler (0x4D3386)
only counts down `+0x70`; on expiry (or global flag byte 0x89D17C bit 0x2 forcing it early, not traced) it reads
the person's type (`+0x2B`) into a 9-row table at 0x5A7064 (byte 0) for the next state:

| Type | wild | brave..shaman (types 2-7) | angel |
|---|---|---|---|
| Next state | **8** | **10** | 28 (not traced) |

Every ordinary tribe person lands in **state 10**, which is a one-line forward to `order_execute` (0x432590,
"Command groups"): if the person's command group resolves to nothing at all, `order_execute` does only minor
facing/cell housekeeping and returns "no change" - **the person does nothing observable, forever, until
something external assigns it a group**. No wandering and no autonomous order-taking (wood-gathering included)
was found in this path. State 10 completing a group's order returns to state 1, forming a short 1 ⇄ 10 cycle.

**Corrected a later session - this was only checking state 10's own per-turn body, not the fallback `order_advance`
(0x4366B0) itself runs once a unit's own order queue is empty**: that fallback calls two functions, both now
traced (previously just "neither traced" placeholders in "Command groups"):
```text
0x43D0E0, fn(unit) -> bool: reads the unit's own remembered TARGET CELL (`+0x83`, setter not found this session);
  if none, no-op. Else resolves whichever unit currently occupies that cell (via the map-cell's own unit-list head
  and the global id table 0x890390) and requires it be the SAME TRIBE as this unit (any class, not person-only);
  on a match, auto-issues either:
    kind 8 "enter building" (target the occupant's own `+0x24` id) IF that occupant is itself in person/building
      state 2 AND the cell's own flags byte+1 bit 0x2 is set (a "this is a structure cell" marker, the same bit
      family the preach-order handler's own door-point lookup reads)
    kind 6 "go near X" (target the occupant's own position) otherwise
  gated by a per-kind eligibility table (0x5A7DC4/0x5A7DCD, two more fields of the already-documented 22-byte
  kind-flags record at 0x5A7DC0); either way the remembered cell (`+0x83`) is cleared once this runs, hit or miss.
  **This reads exactly as "if you remember a spot with one of your own tribe's buildings/units on it and have
  nothing else to do, go rejoin it - enter it if it's a ready building, otherwise just walk over and stand near
  it"** - a strong match for the in-game behaviour of an idle follower walking itself into a nearby hut. Not a
  general "search for the nearest house" though: it only ever acts on this ONE remembered cell, never searches.

  **`+0x83`'s writer(s), traced a later session, chasing the user's own follow-up question**: it turns out to be a
  heavily overloaded word, reused for at least four unrelated purposes across the exe (per-state/per-function
  scratch is clearly a common idiom here) - only one of which is the "remembered cell" `0x43D0E0` reads:
  ```text
  group_assign (0x436D00), the ONLY confirmed writer of the "remembered cell" meaning: on a SECONDARY-slot
    assignment, unconditionally ZEROES `+0x83`; on a PRIMARY-slot assignment (`slot=-1`, confirmed exclusive to
    the 5 self-issued autonomous scanners - "Command groups"), UNLESS a flag (`unit+0x17` bit 0x2, setter not
    found) is set, STAMPS `+0x83` with the unit's own CURRENT CELL at that exact moment (packed from `+0x3D`/
    `+0x3F`, the same `>>8 & 0xFE` idiom used for cell coordinates everywhere else in this codebase). So the
    field is not "my assigned home" at all - it's **"where I was standing the moment my last autonomous order
    began"**, and `0x43D0E0` then reads as "once that autonomous task is done and you're otherwise idle, drift
    back toward wherever you started it from" - which, if a unit happened to be standing right by (or about to
    re-enter) its home hut when an auto-attack/auto-scan function grabbed it, looks exactly like "idle unit walks
    itself back into the nearest hut".
  unit_processing_class_1_person (~0x4D3719-0x4D3775), gated to AI-CONTROLLED TRIBES ONLY (reads the person's own
    tribe's controller-type byte, `tribe_struct+0xC1F == 1`, the same byte "Preacher conversion" already uses for
    its own AI-only gates) - runs every turn regardless of the person's own state: INCREMENTS `+0x83` as a plain
    counter, and once it exceeds `(unit+0x24 & 0xFF) + 0x400` (roughly 1024-1279 turns, 85-107 s) resets it to 0
    and calls a new function, `0x4D9B50` (exempts shamans, type 7, outright). **This is a second, independent,
    more direct autonomous work-assignment mechanism**: it walks a GLOBAL linked list of class-9 objects (not yet
    identified by name - plausibly worship/work-site markers, one of the few remaining uncatalogued object
    classes), filters to the unit's own tribe, and for the first one whose own building-type-indexed capacity
    field (a new field in the canonical building-type table, `+0x14`, halved twice before use) exceeds its current
    occupant count (`+0x9A`, the SAME occupancy field "Training buildings" already documents) - **self-issues the
    unit a kind-6 "go near X" order targeting that work site** (via `0x43B3C0`, the kind-6 "give an order" helper
    itself traced earlier this session). This is a MUCH more direct match for "an idle unit periodically looks for
    a workplace with room and walks itself there" than the remembered-cell theory above, but it is exclusively an
    AI-tribe mechanism - for a human-controlled tribe, this whole block never runs, so `+0x83` stays available for
    `group_assign`'s own "remembered cell" meaning instead. **So there are two distinct, non-overlapping causes for
    "idle unit autonomously heads to a building"**, selected by which tribe's controller type the unit belongs to:
    `0x43D0E0`/`group_assign` for human-controlled tribes (passive, only returns to a spot it was already at),
    `0x4D9B50` for AI-controlled ones (active, periodically searches for free capacity and relocates there) - worth
    confirming live which one the user is actually observing (their own tribe vs. an AI one).
  Angel of Death's own state-28 handler (`0x4DB980`, already documented) separately writes literal constants
    (0x1F4/500, 0x258/600) into `+0x83` as its own countdown scratch - unrelated to either mechanism above, just
    the same offset reused by a totally different state.
  The gather-wood state handler (`0x495D70`, "Chopping") takes `&unit+0x83` as a transient 2-byte scratch buffer
    for an internal helper call, never persisting a meaningful value there across turns - also unrelated.
  A handful of other sites (`0x4DAB60`, `0x4DDB30`, `0x4E5FD0`) read/write `+0x83` too and were not
    chased this session (`0x4E66E0`'s is a byte of an AI task slot, not of a person); `find_formation_for_unit`'s own read of a SIGNED BYTE at `+0x83` is a different struct
    entirely (a formation CONTROLLER, class 10, not a person) and is unrelated by construction.
  ```
  So: no, this is not "go fetch wood to grow a building" in the sense of a dedicated wood-gathering AI - the
  gather-wood state itself (`0x495D70`) still has no autonomous caller found anywhere. It's either "drift back to
  wherever you were last doing something" (human tribes) or "periodically relocate to any work site with spare
  capacity" (AI tribes) - neither one specifically about wood, though both would visibly look like "idle unit
  walks into a nearby hut".

  **A candidate explanation for the
  user-observed "idle units tend to form small circles together"**: this fallback's kind-6 branch is the ordinary
  move-family order used all over the exe, and "Formations" above documents several move-ish kinds joining a
  shared formation controller (`add_unit_to_formation`) via a per-kind "wants formation" table bit - if kind 6 is
  one of them, several idle units all autonomously walking toward the same reference point via this fallback would
  naturally cluster at fixed slot offsets around a shared controller, which would look exactly like a loose circle.
  **Not confirmed**: an attempted direct read of kind 6's own "wants formation" bit this session did not reproduce
  the already-documented SET/CLEAR pattern for the kinds that session DID verify (3/4/7/9/20/22 SET, 8/19/21
  CLEAR) even for those same kinds, so the read was against either the wrong address/field or a different
  table-access instruction than the one `0x432DF0` (the actual bit-copy site, itself only partially re-read this
  session) really uses - left as an open hypothesis, not a finding, until that's resolved properly.
0x43D2F0, fn(unit) -> bool: a SEPARATE fallback, reads a different remembered REFERENCE OBJECT (`+0xA1`); if it
  resolves to a live unit of CLASS 4 (**vehicle**, not building - "docs/unit_types" class list) of an
  eligible per-type-table-gated type, same or compatible tribe, with room (0x465750) and not already
  boarded/claimed (0x5178D0) and within reach (0x4503F0 <= 0x3000 units), auto-issues kind 0x16 (the "attack,
  doing half" kind, same handler, 0x435160, already catalogued for ordinary combat) targeting it. Despite sharing
  a handler with combat, the actual precondition chain here (class-4/vehicle, room, reachability) reads as
  "return to / board your remembered vehicle", not combat - worth a second look at 0x435160 itself to see whether
  it is generic "approach and interact with a referenced unit" rather than attack-specific, since this call site
  doesn't fit "attack" at all.
```

**The idle-dispatch cycle, confirmed (user-requested summary) [exe]**: when a unit's own group (primary or
secondary) finishes and `order_advance` finds every secondary slot empty, it does NOT just leave the unit idle -
it runs the save/dispatch/return cycle traced above:
```text
save:     whenever a PRIMARY (autonomous) order is newly assigned, group_assign stamps the unit's CURRENT cell
            into +0x83 (its "last known spot") - unless unit+0x17 bit 0x2 suppresses it
dispatch: the autonomous order runs (see the action list below)
return:   once nothing else is queued, order_advance's own fallbacks re-read +0x83 (or +0xA1 for a vehicle) and
            issue a fresh secondary-slot-0 order back to that remembered spot - entering it if it resolves to a
            same-tribe BUILDING in state 2, otherwise just walking over and standing beside whatever is there
clear:    the remembered field is zeroed the moment this fallback runs, whether or not anything was found
```
This is confirmed code, not a guess - but it's exclusively the HUMAN-tribe path (`0x43D0E0`/`0x43D2F0`); AI tribes
instead get the more deliberate, periodic `0x4D9B50` work-site search (also landing in secondary slot 0, also
clearing/reusing the same `+0x83` field) - see above.

**Known actions that can occupy PRIMARY and so trigger this save/return cycle (not exhaustive - todo: keep
extending as more are traced)**:
| Issuer | Kind issued | What it does |
|---|---|---|
| `preacher_auto_scan` (0x51E7B0), preacher only | 0x15 (21) attack, or 0x20 (32) building-visit | "Preacher conversion" |
| per-type auto-attack scanner inside `0x4F0460` | 0x15 (21) attack | ordinary auto-attack, not preacher-specific |
| firewarrior ranged auto-attack, near `0x51E9A0` | 0x15 (21) attack | ranged variant of the above |
| `0x40BD20`, trigger not pinned down this session | 0x13 (19) attack | self-issue condition not traced |
| `0x520480`, trigger not pinned down this session | not captured this session | gated on `unit+0xA7 == 0` ("no cached order kind yet") |
Followed, once idle, by the return-cycle fallbacks themselves (landing in SECONDARY, not primary, but still
autonomously dispatched): `0x43D0E0` → kind 8 (enter building) or kind 6 (go near X); `0x43D2F0` → kind 0x16
(return to/board a vehicle); `0x4D9B50` (AI tribes only) → kind 6 via `0x43B3C0` (go to a work site with room).
Only one other non-player, non-combat source of an autonomous command-group assignment was found: a training
building's own per-turn code (0x405B80, "Training buildings") gives a handful of its occupants a kind-3 "go to a
position" order from a per-building-type zone table - read so far as occupant/queue positioning (a training or
worship spot), not a wood-fetch assignment; its own "doing it" handler (kind 4, 0x433800) is read since (it follows a unit, rev/orders.md), but
this is inferred, not proven. No caller of the gather-wood state (0x495D70, "Chopping") was found outside the
player's own `Order::FetchWood`/`CutTree`-equivalent command path.

**Where an idle follower goes [exe]**: `order_execute`'s OTHER fallback - reached only when a unit has no group
at all, not even a stale one, the generic "settle and go idle" path - calls `0x4E32A0`, which returns the
person's **next state**, not a pose (correcting an earlier draft that read it as an idle pose id): state 41 (0x29,
"forced eviction") for one specific condition (the unit's tribe matches the player tribe byte `0x89C6F0`, under a
couple of other global flag bits, not chased), and otherwise the person-type table's `+5` field (`0x5A7065`, a
sibling of `+4` next-state and `+7` fidget odds in the same 50-byte record): **17 for every type from brave to
shaman**, 8 for a wildman. State 17 waits until the person is back on its remembered spot (`+0x4F`), then hands
off to state 19, the standing loop that holds the bored poses ("Bored poses", below). The pose is not a per-type
table entry here: it is picked by type inside state 19.

### Idle-fidget animations: confirmed for wildmen, not (yet) for followers
Wildmen (type 1) alone reach **state 8** (0x4D60D0) from state 1. Every turn it runs its own LCG (seed 0x89BC72,
the same `x*0x9E3D+0x24DF; ror 13` shape as the shared 0x89D178 generator) for a ~1-in-256 chance of an ambient
sound; every 4 turns it ticks two sub-timers (`+0x7B`/`+0x7C`); every 16 turns, once either hits 0, it looks for
a nearby tree or plant (0x4D48E0, only while `+0x7B` is 0) and on success enters **state 5** (0x4D6970). For a
wildman, state 5 is the walk to the tree and state 15 the eating; the 0x5A7067 byte is not an animation picker
but the tree-search cooldown state 5 re-arms on arrival - corrected, see "Wildmen" "Eating at a tree". On failure
to find one it instead tries a second search (0x4D4A00, only while `+0x7C` is 0) and may enter state 6 - now
fully traced, see "Wildmen".

Whether an ordinary follower (brave, warrior, ...) ever reaches state 5 on its own was **not confirmed**: no
write of state 5 was found inside `order_execute` or its kind-3/kind-6 handlers, only inside the preach-order
handler (0x43C7A0, setting the *target's* state, already flagged as probably unrelated to conversion) and about
seven other call sites across the exe that were not read this session. So the fidget-picking mechanism itself is
real and precisely rhythm-gated, but as traced it is wildman-only. Followers have a separate mechanism of their
own, below.

### Bored poses: a follower standing idle (person state 19, sub-state 10) [exe]
State 19's body (`0x4D73E0`, also the landing recovery of "Tumbling and ground recovery") is the generic "stand on
my spot" loop. Its sub-state 5 is plain standing (Idle, or holding wood when `+0x78` > 0). Rolls use the shared
generator `0x89D178`; checks run on the unit's own `class_counter` (`+0x2E`), so each unit has its own phase.

```text
sub-state 5 (standing), every turn:
    if class_counter & 31 == 0:              # every 32 turns, 2.7 s
        if rnd() & 31 > 18:  sub = 6         # 13/32: a shuffle, a turn on the spot held 4-31 turns as
                                             #   sub-state 7 (below), then back to 5
        if rnd() & 63 > 60:  sub = 10        # 3/64: the bored pose; wins over the shuffle
sub-state 10 (bored pose), first turn:
    brave        -> object 0xA1 (anim 89, scratching)
    warrior      -> object 0xA2 (anim 91, push-ups, headband)   only if (+0x82 & 0xF0) <= 0x10
    firewarrior  -> object 0xA3 (anim 90, push-ups, firewarrior gear)  same gate
    other types  -> nothing, back to sub-state 5 next turn
    timer = (frames of anim 89) x (turns per frame of the object's draw class) + 1
each turn: timer -= 1; when it reaches 0, or the animation reaches its last frame -> Idle, sub-state 5
```

| | Value | Seconds |
|---|---|---|
| Check rhythm | every 32 turns | 2.7 s |
| Chance per check | 3/64 (4.7 %) | |
| Wait before the first pose | geometric: mean ~683 turns, median ~470 | mean ~57 s, median ~39 s |
| Earliest possible | first check after settling | ~2.7 s |
| Pose length | one loop of the animation (brave/warrior 1 turn per frame, firewarrior 2) | ~1-2 s |

- No idle-time threshold: the chance does not grow with time spent idle, and a pose can repeat back to back.
- The timer always reads anim 89's frame count (a single global, `0x5A6ADC`), whatever the type; the animation's
  own last frame usually ends the pose first.
- The live trial in "Tumbling and ground recovery" saw sub-states 4→5→10→5→6→7 on a brave that had landed: the
  same loop, the 10 there being a scratch.
- **The spy never juggles** [exe]: the juggling (anim 92) has its own entry in the person object table, with the
  spy's outfit, but nothing in the exe ever selects it - no code sets that object, and no per-type action table
  holds it (re-checked 2026-11-27). A spy reaching sub-state 10 does nothing and is back to standing next turn.
  The `+0x82` gate on the warrior/firewarrior pose is not understood (`+0x80..0x82` is the remembered
  spot plus a facing nibble).

The shuffle (sub-states 6 and 7, 0x4D79D5) takes no step: it is a turn on the spot.
```text
sub-state 6 (the turn after the roll), then straight on to 7:
    hold = 4 + rnd() % 28                                 # 4-31 turns
    heading goal = current heading + 768 if hold is odd, - 768 if even      # 135 degrees (2048 a full turn)
    with the snap flag (+0xC bit 0x200000): the person physics sets the heading to the goal in one turn
sub-state 7: hold -= 1 each turn; at 0: back to standing (sub-state 5), steer goal = its own spot
```
- Speed stays 0: it was zeroed when the person reached its spot (sub-state 3 puts it exactly on the spot) and
  neither sub-state sets it, so the person physics only turns it. The new facing stays: the goal at the end is the
  spot it already stands on, so there is no turn back, and the facing drifts by ±135° from shuffle to shuffle.
- The pose does not change (standing, or holding wood): on screen, a person turning round, standing a while.
- The sign comes from the hold's parity, so both draws are the one lockstep roll.

### Worshipping the shaman (person state 19, sub-state 9) [exe]
Followers standing idle near their shaman kneel and pray to her. It is a sub-state of the standing loop
(`0x4D73E0`, "Bored poses"), so any order ends it like any idle moment. The shaman recruits; her own state does
not matter.
```text
recruit (0x4E0270(person, cap)), does nothing unless the person is a shaman (type 7) and her
        class_counter & 7 == 0 (every 8 turns, her own phase):
    the 3 x 3 cells around her cell, her own included (whole cells of the map grid, not a distance)
    every person of her tribe there, not herself, in state 19 at sub-state 5 (standing), 7 (holding a shuffle
        turn) or 8 (settling): sub-state 9, turned to face her; stop after `cap` recruits
    cap 1:   the per-person turn (0x4D333E) calls it for every person in every state, so a shaman walking,
             casting, fighting or praying still draws one more worshipper every 8 turns
    cap 200: her state 42 sub-state 5 (corrected 2026-12-08: state 42 is the imprisoned shaman; sub-state 5 is
             her 32 turns outside a removed prison, "Worship: totem re-arm..."): everyone eligible at once
worshipper, sub-state 9 (0x4D7BA6):
    first turn: prayer pose (person action 3: anim 8 for types 2-6), timer = 32, prayer cycle reset
    every turn: the prayer cycle (0x4D6B10): the arms go up and down once, then hold still 4-11 turns, again
    every 4 turns (own class_counter & 3 == 0): turn to face her
    timer out (32 turns): her tribe still has a shaman within 2360 units (4.6 cells) on both axes: timer = 32
                          else: back to standing (sub-state 5)
```
- Recruiting reach: the eight cells around hers and her own, so 0.5 to 2 cells away depending on where both stand
  in their cells; staying reach: 4.6 cells per axis, checked every 32 turns (2.7 s), the worshipper turning to
  follow her meanwhile.
- One worshipper per 8 turns (0.67 s) away from the reincarnation site: ten idle braves around her take about
  80 turns (6.7 s) to all kneel. Walking, working or carrying followers are not recruited.
- No type filter: every follower type (2-6) can be recruited, and so can a ghost (no ghost check). The wildman row
  of action 3 is empty, and wildmen are another tribe anyway.
- The hold between two arm cycles comes from a second generator (`0x89BC72`), not the lockstep one: cosmetic.
- Kneeling is idle time: `+0x87` counts on every sub-state of state 19 (`0x4D7404`), so a worshipper still takes a
  plan in reach at its 256-turn check and every 128 turns after (measured on level 1: the six kneeling at the start
  join the first hut's growth plan at turn 3073; rev/buildings.md "Live check on level 1").

## Wildmen [exe]
A wildman (person type 1) cannot be given an order: state 1's per-type next-state table ("Idle behaviour") routes
only types 2-7 to state 10 (`order_execute`) - type 1 alone goes to state 8, and no wildman-reachable state ever
touches the command-group machinery. Wildmen are also always tribe `0xFF` (tribeless).

### Two deliberate destinations: a tree/plant first, the shore otherwise
**Correcting an earlier draft of this section, which wrongly called the destination "random, not a deliberate
resource target"** - re-reading both search functions in full, and the scenery-type flags table they key off,
directly from the exe shows both searches are deliberately targeted, not random:

From state 8, it first calls **0x4D48E0** - a ring search, radius 12 (per-type table 0x5A7069; the wildman row is
the byte 0x5A709B = 12, the same byte the shore search below reads, so both searches share one radius - an
earlier draft said 18, which is not what the exe holds), over
nearby cells' unit lists, matching the first **scenery (class 5) object whose type has bit 0 set** in a per-type
flags table at **0x5A79C4** (24 bytes/record, read directly from the exe):

| Scenery type (`pop3-rev/docs/unit_types`) | Bit 0 |
|---|---|
| 1-3 mass/special tree | set |
| 4-6 mass/special fruit tree | set |
| 7-8 plant 1/2 | set |
| 9 head, 0xA fire, 0xB wood pile, 0xC pillar, 0xD rock, 0xE portal, 0xF island, 0x10 bridge, 0x12/0x13 scenery | clear |

Only the 6 tree variants and 2 plant types are flagged; nothing else is, and a class-1 person is never matched by
this loop. On success the wildman alone (the tree's own state is untouched) stores the tree's id in `+0x72` and
enters **state 5**, the walk to the tree, then **state 15**, the eating beside it - see "Eating at a tree" below.

Only if no tree/plant is found within 12 cells does state 8 fall back to **0x4D4A00** - a second, separate ring
search, fixed radius 12 cells (scalar byte 0x5A709B), that **rejects** any candidate cell whose coastal-shape
class (table 0x5AA328, 14 bytes/record - the SAME table `is_land_at`/0x44F980 uses for a cell's coast shape,
"Parking and the shore") lacks bits 0x3C (straight-coast/corner/bay/opposite-corners), rejects the
opposite-corners class alone, and requires a parallel sanity table (0x5AA32C, confirmed 1 for shapes 2-13, 0 for
0/1/14/15) to be nonzero, plus a walkability/occupancy flag. **Net effect, confirmed from the raw exe tables:
only straight-coast/corner/bay SHORE cells are ever returned - pure inland and pure open-sea cells are explicitly
rejected.** This is the "drinking" destination: the wildman writes it to `+0x4F` and enters **state 6**
(0x4D342A):
```text
state 6, every turn:
  0x4D66E0 ("notice something nearby", unrelated to the tree/shore search above): pick one random cell at a
    -2/0/+2-per-axis offset, scan its unit list
    scenery class 5 type 9 ("head", docs/unit_types - not a tree) or vehicle class 4 type 3 (identity
      unconfirmed) → accept at once
    a person of a DIFFERENT tribe → accept with 18.75% (24/128) chance; a same-tribe person is always skipped
    on accept: both units' state → 0x22 (34, untraced - the natural next trace), cross-linked via +0x72
      (same reciprocal shape as state 5's binding); state 6 itself does not change this turn
  otherwise, decrement +0x70; while time remains:
    the destination +0x4F is re-checked against the SAME coastal-shape-class test as the 0x4D4A00 search itself
      (0x405050 + table 0x5AA328 bits 0x3C) - not generic walkability: if the cell ever stops being shore-shaped,
      that is treated as "done", same as a timeout, not "keep walking toward now-invalid terrain"
    not yet arrived (0x432DA0, within 56 units both axes) → keep walking there (generic movement system)
    arrived → reroll +0x7C (0x4D4870) → state 16 (below)
    invalid terrain, or +0x70 runs out → give up, fall back to the per-type default next state (0x5A7064
      byte 0) → state 8 for wildmen
```
**State 16** (0x4D6E40, the "at the shore" idle): while its own `+0x70` runs, cycles a sub-state in [8..19] every
few turns through **0x4D4040** - read in full and confirmed to be a generic "set the unit's secondary attached
prop" routine (called from ~80 unrelated combat/order/construction sites exe-wide), **not** an animation-id
table as an earlier draft assumed - toggling between two near-identical descriptor records (table 0x5A6858
entries 3/4, object ids 32/24) by comparing `+0x33` to `ds:0x5A6864`; no terrain/scenery read happens in this
specific toggle. State 16 also rolls its own ~50% per-turn ambient-sound chance (the same 0x89BC72 LCG seed as
state 8); on timeout, the same per-type fallback closes the loop back to **state 8**.

### Eating at a tree: walk (state 5), then eat (state 15) [exe, measured]
A person state handler returns the next state (0 = stay). The tree stop is two states, not one:
```text
state 5 (walk to the tree), entry: +0x72 = the tree, +0x70 = 128
  every turn: 0x4D66E0 "notice something nearby" (as in state 6) may take over first
  tree gone → per-type default (wildman: state 8)
  +0x70 -= 1; reaches 0 → per-type default (gave up walking after 128 turns, 10.7 s)
  every 8th turn: walk toward the tree
  within 120 units of the tree on both axes →
    tree-search cooldown +0x7B = 32 + rand(32)   (from the per-type byte 0x5A7067 = 64, halved; state 8 ticks it
                                                  down every 4 turns, so 128-252 turns before the next tree search)
    → state 15
state 15 (eat beside the tree), entry: +0x70 = 50 + rand(50), animation counter reset, faces the tree (0x4A79F0)
  every turn: no sound attached to the wildman → play 0x03 (eat) or 0xBE (wildman eat), 50/50
  tree gone → look in the wildman's own cell for a person of another type with +0x78 set:
    found → state 34 ("noticing") with it; none → the timer ends now
  +0x70 -= 1; reaches 0 (or unit flags 0x2004) → per-type default (wildman: state 8)
```
So a meal lasts 50-99 turns (4.2-8.3 s), with the eat sound restarted each time the previous one ends: one sound
at a time, back to back, not every N turns.

**Measured live, level 17, 2500 turns** (`pop3-rev/scripts/watch_wildman_states.py`): 285 state 5 → 15
transitions, every one still pointing at its tree (scenery types 1-3); state 15 then went to 8 (275) or to 34
(15, noticed something). Time in state 15: median 73 turns, max 99; in state 5: median 56, max 128. No person
other than a wildman was seen in state 15.

The full cycle observed in play is **1 → 8 → (5 → 15, or 6 → 16) → 8 → ...**: an idle tick that checks for a
tree/plant first and only wanders to the shore when none is near. **Confirmed in play
[observed]: it is always fruit-eating at the tree/plant stop and always drinking at state 16 (the
shore stop), never the other way round or ambiguous** - the animation is not a separate choice at all, it falls
out of which search succeeded: state 15 only ever follows a walk to a tree/plant, so whatever it plays IS the eat
animation; state 16 only ever triggers at the shore, so whatever it plays IS the drink animation. What is still
not pinned to a specific line of code is the literal VSTART id each state resolves to for wildmen (already known
from sprite inspection: eat-fruit = 2, drink = 4) - `0x4D4040`'s own 3/4 toggle looks too generic/cosmetic to be
it (it is reused ~80 times elsewhere for unrelated props), so that specific animation-id lookup likely lives in
the main VSTART/VFRA system (the per-type `[action × 9 + type]` table at 0x5A6D50, "Fight") rather than this
`+0x33` "attached object" system - open, not confirmed either way.

### No hunger or thirst stat, but drowning at the shore is real and common
No field read by any wildman-reachable state (1, 5, 6, 8, 15, 16) is ever compared against a "starved"/"aged-out"
threshold, and none of them touch the health field `+0x6E` at all - **confirmed absent, not merely untraced**:
visiting a tree or the shore never consumes anything, it only picks where an idle animation plays.

**But a wildman parked at its shore spot (state 16) does genuinely, and fairly often, drown** [observed] - this
is not a special wildman mechanic, it falls out of two mismatched granularities. The shore SEARCH (`0x4D4A00`)
only checks the coarse, per-CELL coastal shape; the generic drowning check (`0x4EEFF0`, "Drowning") re-tests the
FINE, per-pixel shape at the unit's *exact* position every single turn, with no bias toward the dry side -
and a "shore-shaped" cell is by construction part land, part sea at that fine grain. A wildman idling there is
effectively re-rolling whether its exact spot counts as water every turn, with no timer and no special-casing by
type. Besides that, a wildman's health drops the same way anyone else's does: melee (`melee_hit`/0x4A39C0) or an
area-damage spell (0x514579/0x514732, health-gated, no type check) - both call the shared "dies" function
(0x4F3190, 4 call sites in the whole exe). Wildmen remain **harder to reach via ordinary combat**: the
auto-attack melee scan's target-eligibility check (inside 0x51EAB0) explicitly treats a candidate as not-an-enemy
whenever either side's tribe is `0xFF` - since a wildman always is, **no ordinary unit ever auto-initiates combat
against one**; only an explicit player attack order, an untargeted area spell, or drowning at the shore can hurt
it. Whether an explicit attack order itself also respects that tribe filter was not confirmed this session (live
check below).

**Whatever kills it, a wildman's death always looks different from everyone else's** - see "Death and the
spirit rise": it unconditionally gets the long, spinning, straight-up "climbing" spirit variant (reusing the
already-documented "flung in the air" tumble sprite), never the brief calm rising-ghost pose followers normally
get. Death anim 47 ("falling down a slope", TODO.md) is the shared combat-DYING animation group with warrior/
preacher (the fall itself, before the spirit rises) - the spirit-rise AFTER that is where the wildman-specific
difference actually is.

### Population: fixed per level, no respawn (corrected: see "Wildman respawn and hut-growth wood")
The only code found that creates a wildman is **`effect_place_wild_man`** (0x514330): scatters up to
`LSME_WILDS_PER_SHOT` (exe default 5) wildmen in a circle around a point, via `alloc_unit(class 1, type 1,
tribe 0xFF, pos)` - confirmed the only hardcoded class-1/type-1 allocation among all 188 `alloc_unit` call sites
in the exe (register-passed sites were not individually re-derived, so this is strong but not airtight). Its only
caller is a level/scenario placement-marker dispatch (`init_unit_type_7`, alongside `place_shaman` and
`clear_unit`, paired with the identical "scatter trees" constant family) - a one-shot map-population tool, not a
spell or a per-turn routine. **No periodic or per-turn creator was found anywhere**: a level's wildman population
can only shrink (Convert, Hypnotism's temporary flip, or death), never regrow on its own.

### Wildman respawn and hut-growth wood [exe, measured]
Traced 2026-12-08.

**Wildmen can respawn, from any non-shaman death, but only in a nearly empty world.** When the spirit of any dead
person other than a shaman (any tribe, wildmen included) ends (spirit sub-state 5, about 467 turns after death), a
wildman (tribe 0xFF) is created when
```text
wildmen now + sum over active tribes of their people  <  wildmen at level load + 6 per active tribe
(never in the tutorial)
```
at a random spot: a random start cell and direction, up to 4 directions × 128 steps of 2 cells, the first fully
walkable land cell with no building (else the spirit's own spot). Shipped levels sit far above the cap (level 16 at
turn 3712: 34 wildmen + 134 people against 104 + 24), so it does not fire in normal play. Measured on level 16 with
the load count poked to 500: new wildmen kept appearing over 860 turns while the AI fights killed people; at the
real cap the count only fell.

**Hut growth and repair wood.** A growing hut's own occupants bring the wood: in the last quarter of growth
(checked every 128 turns) one occupant is sent to chop at a tree near the hut and bring it back; when the next size
is created every occupant is given the new site's work order, and idle braves nearby may join. Repair dispatches
nobody: idle braves (idle 256+ turns) join a damaged building's plan within 16 cells (human tribe) or 48
(computer).

Also settled: level header flag 0x20 has no reader in the exe; nothing creates message kind 7 ("return zoom" is the
icon's own right-click flag on battle alerts, which jumps back to the view saved at creation). The two clicks of a
battle, preaching or firebolt alert [exe] (read 2026-12-29): the first right click goes to its place and arms the return; the second
goes back to the camera's cell and angle of when the alert was CREATED (not of the first click), and deletes the icon.

Open: state 0x22 (what "noticing" a matched head/vehicle/enemy actually produces); the identity of vehicle
type 3's accept list; which exact sub-state(8..19)/toggle in state 16 (or a different, not-yet-found
animation system) actually selects the eat-fruit(2)/drink(4) VSTART ids; whether an explicit attack order on a
wildman is accepted in the original (live check: `livemem.py` watch a wildman's `+0x6E` health and `+0x2C` state
while (a) parking an idle enemy nearby for a long time - health should never move - and (b) issuing an explicit
attack order at it); whether wildman creation can ever be re-triggered mid-level rather than only at load (live
check: watch the unit pool's wildman count, `+0x2A==1 && +0x2B==1` over the pool, across a long
session); live confirmation of the tree/shore targeting itself (watch a wildman's `+0x72` reference-unit field on
entering state 5 and read the pointed object's class/type live; watch `+0x4F`'s terrain coast-shape byte on
entering state 6).

## Health and healing [exe, measured]
`unit_processing_class_1_person` (0x4D3B2C) calls the life step 0x4D43A0 every turn for every person, unless its
state has flag 0x1 in the state table 0x5A6F79 (stride 5): states 2 (drowning, set by this step), 3 (dying), 22,
24, 27, 28, 37, 40, 42 and 44 (struck by lightning). The fight (25) and pre-fight (29) states do not have it: people
heal and die normally while fighting.
```text
in the air (+0xC bit 0x80000, blown or flung):  nothing: no healing, and no death until it lands
cheat flag 0x89D17C bit 0x80:                   life = max_life (+0x6C)
life <= 0:                                      state 3 (dying), previous state kept in +0x7D
heals (person table +0x30 bit 0x8) and turn & 7 == 0:
    life < max_life: life += heal (person table +0x1A, a byte; no clamp to the maximum)
    else:            last attacker (+0xB0) = none
low health (+0x14 bit 0x1000, the sparkles) = life <= max_life / 4
+0xC bit 0x8 (set on fire) and not already state 31: state 31 (burning)
```

| Type | Heals | Per 8 turns | Per second | Full from empty (file `LIFE_`) |
|---|---|---|---|---|
| wild | no | | | |
| brave | yes | 4 | 6 | 1000: 167 s |
| warrior | yes | 6 | 9 | 1800: 200 s |
| preacher | yes | 4 | 6 | 1100: 183 s |
| spy | yes | 4 | 6 | 600: 100 s |
| firewarrior | yes | 6 | 9 | 700: 78 s |
| shaman | yes | 32 | 48 | 2000: 42 s |
| angel of death | no | | | |

### Starting and maximum life [exe, measured]
Every new person goes through `init_person` (0x4D5920). `LIFE_<type>` (person table `+0x10`) is the
`constant.dat` value at run time: `read_levels_const` writes the file's `P3CONST_LIFE_*` lines over the exe defaults
before any person exists.
```text
L = LIFE_<type>
type heals (person table +0x30 bit 0x8: every type but the wildman and the angel):
    max_life (+0x6C) = L * 3/4 + rng() % (L / 4)       # integer divisions; one less on level id 12 (0x89C6DD)
    life (+0x6E)     = max_life
else:
    max_life = 0, life = L                               # the life step's caps and the 1/4 sparkles never apply
brave of tribe 0 in tutorial mode (0x89C668 bit 0x4): rolled again, a second rng() draw, on 2 * L:
    max_life = life = 2L * 3/4 + rng() % (2L / 4)        # no "one less" on level 12 here
```

| Type | `LIFE_` exe / file | Starting = maximum life at run time |
|---|---|---|
| wildman | 32 / no line | 32, fixed (no `LIFE_` constant names it: exe table only) |
| brave | 1400 / 1000 | 750-999; 1500-1999 for the player's (tribe 0) braves in the tutorial |
| warrior | 1800 / 1800 | 1350-1799 |
| preacher | 1400 / 1100 | 825-1099 |
| spy | 1400 / 600 | 450-599 |
| firewarrior | 1200 / 700 | 525-699 |
| shaman | 900 / 2000 | 1500-1999 |
| angel of death | 10000 / 10000 | 10000, fixed |

- Matches the fight capture ("Measured"): braves fitted maxima of 800 and 970, warriors 1450-1620, and wildmen
  read 32. The roll uses the one game generator, so it is part of the lockstep stream.
- `0x89C668` bit 0x4 is a special-level flag: set when level id 54 (a save of it) or 79 is loaded and at
  0x4B1E4E, cleared on every other load. Campaign play has it clear. It is the tutorial flag (`setup_tutorial`
  sets it); it also skips the stranded damage, changes Blast's push ("Blast push and flight") and makes every
  preacher conversion roll succeed at the full, unhalved first interval ("Preacher conversion").

- The heal amounts are not named constants (`constant.dat` cannot change them). The live capture of "Combat" shows
  the same +4 (brave, preacher) and +6 (warrior, firewarrior) on the turns that are multiples of 8, inside fights.
- Being thrown delays death: a person at life ≤ 0 keeps moving until it lands (the capture's runner at −144 for 11
  turns was flung by a firewarrior's bolt).

### Drowning [exe]
The life step's very first call, every turn, is a drowning predicate (`0x4EEFF0`), which defaults to "yes,
drowning" and only a handful of specific conditions escape it:
```text
not drowning if: flags +0xC bit 0x2; a per-instance exemption table (0x5A7BA8, bit 0x2 - checked, no person
    type is ever exempt via it); airborne (+0xC bit 0x80000); standing ABOVE the real ground/water height
    (calc_point_height 0x44E940 vs +0x41, e.g. a boat deck); is_land_at (0x44F980) true - solid support; inside
    something (+0x9F != 0)
otherwise, re-derive the FINE per-pixel coastal shape (the same table 0x5AA328 used elsewhere for a cell's
    coast shape, but testing only byte+0 bits 0x3C - no "is this really a shore shape" gate) at the unit's
    EXACT current position:
  shape 0 (pure land) or 1 (pure sea)  → drowning
  any boundary shape (2-15)            → drowning unless flags +0x10 bit 0x1000000 is set
```
**Correction, traced this session**: the sink-and-kill sequence described in "Blast push and flight" for a
person **blown into open water** is not a separate, dedicated mechanic - it is this exact state (person state
2, `rev/README.md`'s person_states.tsv row 2, per-turn body `0x4D5B60`). That handler's own outcome
roll (`0x4EF140`, called with the per-type pair `0x5A706A`/`0x5A706C`) is:
```text
every turn while in this state:
  if is_land_at(pos) (0x44F980 - solid support): pop back to the per-type default state (table 0x5A7064) at once
  else: height (+0x41) -= 16                      # the per-type "sink rate", 0x5A706A
        if height <= -256: life = 0 (forced, not a subtraction); state -> 3 (death)
                                                    # the per-type "kill depth", 0x5A706C
        else: no transition, stays drowning (sinks further next turn)
```
Checked across every person type in the exe's table (wildman through angel): **uniformly -16/turn, -256 kill
depth for all eight** - the table is type-indexed but carries no actual per-type variation. A clean kill after
exactly 16 turns (1.33 s at 12 turns/s) of continuous submersion, counted from the first turn `is_land_at`
reads false - **not a per-tick damage subtraction**, and independent of the unit's current or max health (a
high-HP unit like the shaman drowns in the same 16 turns as anyone else). This matches the three live-observed
blast cases below exactly (same -16/turn, 16-turn count, -256 depth, forced-to-0 life), confirming it is the
SAME code path, reached either by walking into deep water (this predicate) or by a blast-blown landing in
water (which sets flags +0xC bit `0x2` on arrival, almost certainly to self-exempt from re-deriving this
per-turn predicate while already locked into the state - the bit clears again at the moment of death).

This runs **every turn, with no timer**: a unit's exact sub-cell position decides drowning fresh each turn, at a
finer grain than the per-cell coastal-shape class used to pick a destination elsewhere (e.g. "Wildmen"'s shore
search). A "shore-shaped" cell is, by construction, part land and part sea at this fine grain - standing
anywhere in one is not inherently safe, it depends on exactly where in the cell.

### Drowning splash [exe, measured]
Exact provenance (function addresses, jump-table entries, the live log) is in pop3-rev: `docs/functions.tsv`,
`docs/effect_states.csv` (effect state 52), `docs/sound.tsv` (0x11, 0x2C) and `docs/cheat.md` "Drowning splash,
live". The splash is its own short-lived effect unit, spawned **once**, when the person goes under:
```text
person enters the drowning state (person state 2), on that turn only:
  play sound 0x11                                   # the drowning cry
  spawn one effect "splash" (effect type 0x41), owner = the person's tribe, at the person's exact x/z
splash, on creation:
  height = the terrain/water surface under it       # 0 on the sea
  play sound 0x2C                                   # its own splash sound
  drawable = a camera-facing billboard sprite, frames 1304-1319 (16 frames), no velocity, never moves
  life = 16 turns
splash, every turn (effect state 52):
  if it stands on land: removed at once            # (on its scheduling turn only, see below)
  else: life -= 1; removed when life reaches 0      # 16 turns = 1.33 s
```
- It does not repeat while the person sinks: one splash per drowning, however long the person stays in the
  state. Both sounds play on the same turn (the person's cry and the splash's own sound).
- Its lifetime equals the drowning time: a person who stays under dies 16 turns after going in, the same turn
  the splash disappears (measured: splash created the turn the person entered the drowning state, life 16
  counting down to 1, gone 16 turns later, the person's life forced to 0 that same turn).
- The visible splash motion is entirely the sprite animation (frames 1304-1319, which sprites.md listed by eye
  as "a water splash (drowning?)" - now confirmed). Its frames advance on the shared per-drawn-frame animation
  clock, not per turn; the exact rate for this draw class was not traced. Seen live from a normal camera
  distance: orange-lit droplets around the person at impact, then thin vertical streaks on the water.
- The land check only runs on the splash's own scheduling turn (its per-class counter at 0), so in practice it
  only matters for a splash spawned over land by one of the other spawners below; a drowning splash is always
  on water.
- The same splash is spawned by: the death spirit's "climbing" rise when the person died in a drowning spot
  ("Death and the spirit rise", at the water surface), flying building debris landing in water, a landing
  routine that picks a dust puff on land and the splash otherwise, and one more object kind at or below water
  level (not identified). It is not Firestorm's water impact effect (effect type 0x2B, sprites 1152-, sound
  0x55, "Fireball impact"), a different effect.
- While drowning, the person is also turned every turn to face its own tribe's camera (the point 16384 units
  out from that tribe's camera focus, behind its yaw), so the drowning pose is shown front-on to that player.

### Stranded [exe, measured]
Our `Action::Stranded` (units.md) is person state 33 (`pop3-rev/docs/person_states.tsv`). Entered when the generic
movement step finds the next step blocked by the mover's own per-type climb limit (`WALK_ALT_DIFF2`) with no way
round (any type, the shaman included). `STRANDED_DAMAGE` is not a named constant in the exe or `constant.dat`: the
value is a literal in the state's handler (0x4D9650).
```text
entry: timer (+0x70) = 0, idle pose (VSTART 6; 10 when carrying wood), sub-state 0
    option flag 0x89D17C bit 0x2: life = 0 (dies at once)
    else, a unit of the local player blocked within 2 turns of the player's move click: sound 0xE1 (the
    shaman 0xE2) and advisor message 0x25B ("no entry", "Notifications")
every turn with class_counter & 7 == 0 (every 8 turns, at the person's own phase):
    ceiling = 32   if its tribe has flag +0x941 bit 0x40 (no breeding: the wildmen's)
              352  if its tribe is human (+0xC1F == 2)
              864  otherwise (computer)
    timer < ceiling: timer += 7                       # the grace period: no damage
    else, unless global flag 0x89C668 bit 0x4: life -= 56
the life step (0x4D43A0) still runs in state 33: heals as anywhere, on turns that are multiples of 8
then the escape attempts (sub-states 0-3, up to 8 waypoints through the same blocked-step test), and the
    per-type default state on their exits: walking again once the ground allows it
```

| Tribe | Grace (8-turn checks) | Grace | Then | Full person dies after the grace (estimate) |
|---|---|---|---|---|
| human | 51 | 408 turns, 34 s | 56 per 8 turns | brave (≤ 999, +4 heal): about 20 hits, 160 turns, 13 s; shaman (≤ 1999, +32 heal): about 84 hits, 670 turns, 56 s |
| computer | 124 | 992 turns, 83 s | the same | the same |
| wildmen | 5 | 40 turns, 3.3 s | one hit kills (life 32) | 48 turns, 4 s, from stranding |

- Leaving the state and coming back restarts the grace (the entry zeroes the timer).
- `0x89C668` bit 0x4 is clear in campaign play ("Starting and maximum life").

### Death and the spirit rise [exe]
Death (state 3, `0x4D5CF0`, entered when life ≤ 0) does the shaman-specific mana-loss ("Shaman death") inline,
pushes the corpse's own pointer onto a small global one-slot-per-death LIFO (`0x892443`), spawns a 7/0x4D
death-puff effect, and allocates a **new class-10 object** - the "spirit" - which is not a state on the dying
unit itself but a separate controller that only references the corpse for cosmetic lookups.

The spirit's own setup (`0x502910`) pops the corpse off the LIFO and picks one of (at least) two different rise
variants for class-10 state 12 (dispatch `0x5029D0`, by its own sub-state `+0x2D`):
```text
sub-state = 3 ("climbing") if the corpse's type is WILD (1) - unconditionally, regardless of cause of death
sub-state = 3 ("climbing") if any OTHER type, but only when 0x4EEFF0 (the drowning predicate above) is
    currently true for the corpse - i.e. it died while standing in a drowning-eligible spot
sub-state = 0 ("calm") for any other type, otherwise
```
```text
sub-state 0, "calm" (0x5029EF): 4-turn timer; a per-type object id (table 0x5A6EA6) → VSTART 38 for every
    follower type (tint only differs by draw class), 85 for the shaman. No altitude change: a stationary rise.
sub-state 3, "climbing" (0x502BA3): 32-turn timer; a per-type object id (table 0x5A6EB8) → VSTART 31 for a
    wildman (the SAME clip already documented as the "flung in the air" blast-knockback tumble animation), 40
    for a follower, 45 for the shaman. Every turn: altitude += 40 world units (no gravity, no deceleration - a
    real, sustained, roughly 2.5-cell vertical launch over the full 32 turns); when the copied type is
    specifically wild, ALSO spins facing by 91/2048 every turn - a continuous spin found nowhere else.
```
**So a wildman's death always looks like a straight, spinning launch into the sky, reusing the tumble/flung
sprite - never the calm rising-ghost pose everyone else normally gets.** Anyone else only gets that same
launch (without the spin) if they happen to die while standing in a drowning-eligible spot; otherwise they get
the brief, stationary, per-type-tinted "ghost" variant. This directly answers "why does a wildman's death look
different" and is a different claim from the existing art-reference note that spirit rising is "a see-through
copy rising, drawn in post" for everyone alike (true-ish for the calm variant, not for the climbing one, which
is a real sprite object with real upward velocity).

Corrected 2026-12-08: the "calm" sub-state 0 is not a 4-turn rise on its own but the start of a full chain, see
"Shaman reincarnation timing". `DROWN_DAMAGE` (60/turn) is **not**
what the original does - see "Drowning" above, traced this session: a fixed 16-turn/-256-depth forced kill, not
a per-tick damage subtraction. A live check to directly observe timing:
`livemem.py` watch a dying unit's new class-10 object's `+0x2C`/`+0x2D`/`+0x41` (altitude)/`+0x74` (copied type)
for ~40 turns, comparing a wildman dying on dry land (expect climb+spin immediately) against a follower dying on
dry land (expect the brief calm variant) and a follower dying in shallow water (expect climb, no spin).

### Shaman reincarnation timing [exe, measured]
Traced 2026-12-08 (spirit, class-10 state 12), and measured on level 1.
```text
spirit sub-states: 0: 4 turns -> 1: 128 turns on the ground -> 2: 3 turns -> 3: 32 turns climbing (+40 height
    per turn) -> 4: 300 turns, hidden -> 5: end
    starts at 0, or at 3 for a wildman or a person dying in a drowning spot
5 turns before the end of 4: shaman, her tribe still has no shaman and has people -> levelling effect 7/8 at
her reincarnation site ("Levelling") 5: shaman, tribe has no shaman -> a new shaman (type 7) at the site, sound
0x6B for the local tribe; delete
no spirit at all: SET_REINCARNATION OFF (tribe +0x93F bit 0x1), or the multiplayer lives counter reached 0
    (then the site sinks, tribe +0x93D bit 0x10000)
```
Timing as a tick chain (traced and measured 2026-12-15; timers loaded on sub-state entry at 0x5029F9 = 4,
0x502A87 = 128, 0x502AF4 = 3, 0x502BAD = 32, 0x502CE9 = 300):
```text
turn D     life <= 0 seen by the life step (0x4D43A0) -> person state 3 (ENTER 0x4D5C70: death voice, life 0)
turn D+1   the death handler (0x4D5CF0) runs on the first state-3 turn -> spirit created (0x502910), first tick
           start sub-state 3 for a wildman, or when the drowning predicate (0x4EEFF0) is true for the body at
           that moment (in water, not on a deck or land pixel); else 0
spirit ticks before the rebirth: 4 + 128 + 3 + 32 + 300 = 467 (land)  |  32 + 300 = 332 (drowning start)
rebirth on the 468th turn after D (land) / the 333rd (drowned)
```
- **Measured live 2026-12-15 (level 1, pop3-rev `scripts/watch_reincarnation.py`)**, counted from the turn she is
  first seen in person state 3:

  | Run | Conditions | Death -> rebirth |
  |---|---|---|
  | A, B | on land, tribe 20 persons, twice | **468**, 468 |
  | C | on land, 1 other person left | **468** |
  | D | drowned (blown into open sea), spirit starts at sub-state 3 | **333** |
  | E | on land, she was the tribe's last person | never: spirit deleted 7 turns later, at a turn divisible by 16 |

  The earlier measurement (2026-12-08, life set to 0 at turn 18 366, reborn at 18 834) was 468 too. In run A the
  sub-states began at +1 (0), +4 (1), +132 (2), +135 (3), +167 (4), +467 (5), rebirth at +468. **So: 468 turns
  (39 s) on land, 333 (27.8 s) after a drowning death** (corrects the earlier "467 / 332 after death", which
  counted spirit ticks only). A drowned shaman first sinks 16 turns in person state 2 ("Drowning"), so from going
  under to rebirth it is 349 turns. A shaman standing on a walkable sea quarter by the beach (height 0-1) does not
  drown; only open water starts state 2.
- **Mana and population do not change it** (static: the spirit never reads mana; the only mana code on her death
  is "Shaman death", rev/economy.md; measured: 20 vs 1 other person, both 468; mana was 0 in every run, a human
  tribe's stored mana being recomputed from its spell charges each turn, so a high-mana run was not possible).
  Population is read twice: the levelling effect 5 turns before the rebirth needs at least one living person,
  and the tribe-out check (every 16 turns, rev/turn.md "Tribe-out check: every 16 turns") takes the tribe out
  when it has no person; its cleanup (0x41B8B0) deletes the shaman's spirit. **So a shaman who was her tribe's last
  person is never reborn** (run E: spirit deleted at the next turn divisible by 16, the tribe's buildings gone
  with it).
- **No spirit**: reincarnation off (`+0x93D` bit 0x10000), or the multiplayer lives running out. Lives
  (`tribe+0xC5B`, the multiplayer lives option 0/1/4/10, 0 = unlimited) go down by 1 on each shaman death while
  nonzero (even with reincarnation already off); the death that reaches 0 (reincarnation still on) sinks the
  site's pillars, calls 0x44FF80(site, -1, 0) and sets the off bit: **with L lives she comes back L - 1 times.**
  **Reincarnation off kills no one**: the death handler only skips the spirit; the rest of the tribe plays on and
  is out when its last person dies (rev/turn.md "Tribe-out check: every 16 turns"; rev/ai.md "Level 1, live: when
  red trains, and what the bridge really triggers" has the correction of the run that suggested otherwise).
- Another shaman already in the tribe at sub-state 5: the spirit is deleted, no rebirth.
- A dead wood carrier's spirit drops its wood as piles (5/0xB, one per 100 carried, sound 0x0B) once 512 above the
  ground.
- Unverified: for a non-shaman, the end sub-state creates a wildman at a chosen spot when a world-population-below-
  cap test passes (never in the tutorial) - this would be a wildman respawn.
- **Level flag 0x20 ("no reincarnation time") is never read by the game** (traced 2026-12-15): the header flag
  byte (file byte 98, kept at 0x89B7A3, copied to the save-state byte 0x96EAD2 by `load_level` 0x42B230) is read
  only for bits 0x1 (fog), 0x2 (shaman omni), 0x4 and 0x8; its copies are read only for 0x1 and 0x2. An editor-only
  flag. The one hint of its purpose: sub-state 4 reloads its 300-turn timer for a shaman spirit (0x502CFD) with the
  same value, a vestigial shaman-only hook (unverified). Not tested live (no shipped level sets it).
