# Buildings, huts and training

Part of the original engine analysis ([index](README.md)).

## Building construction and wear [exe]
Resolves TODO.md's "Construction pace" question. Construction (and wear/dismantling - the same formula runs
both ways) is wood-delivery-driven, not a per-worker animation timer the way `JUMP_TICKS`/`BUILD_TICKS` model
it. The master primitive, `0x4BA2C0` (`fn(stock_companion, delta)`, pop3-rev `functions.tsv`'s own row has the
full trace): every wood delivery (always ±100, one load, the same unit as Chopping's `WOOD_<PERSON>`) adds `delta`
into a per-site stock counter, then recomputes a 0-4 visual **stage** byte from stock vs. a per-type **total
wood cost** (building-type table `0x5A7228`+0x1A):
```text
stage = 4 ("built/operational")              if stock >= cost
stage = clamp((stock*4 - 1) / (cost - 1), 0, 3)   while 0 < stock < cost
stage = 0 ("bare/blueprint")                 if stock <= 0
```
Total wood cost per type (exe, every building type checked): 300 (all 3 hut sizes), 900 (tower, temple), 1100
(spy hut, fire/firewarrior hut), 800 (warrior hut, reconversion), 200 (wall), 500 (gate), 1100 (all 4 vehicle
huts), 0 (guard post, vault, prison - never built/dismantled by braves). A stage change is what drives the
model showing more/fewer pieces, and re-triggers a shadow-footprint recompute.

A separate controller - the "plan" object (`0x4B8BB0`, one per construction/repair site, `+0x92` referencing the
managed building, reached via the generic class-9 dispatch when that same wood-stock companion's own sub-kind is
2; a distinct sub-kind 1, `0x4B8470`, exists and is untraced; `pop3-rev` `functions.tsv`'s own row has the
detailed trace) - owns the assigned-brave roster (`+0x6A`/`+0x9A`, up to 10 workers, pruned every call for
dead/reassigned/wrong-tribe entries), bucketed by current order-kind via a helper (`0x4BA260`). Each tick, past a
one-time startup countdown (`+0x94`, see below), it computes a budget - `max(1, floor(assigned_count / 2)) -
(how many are already out fetching wood)`, clamped to how much wood is still needed before the site's own total
cost - and recruits up to that many MORE idle assigned workers into the wood-fetch order. **So at most half of a
site's currently-assigned braves (rounded down, minimum one) are ever simultaneously sent to fetch wood at
once** - the rest stay in reserve (role not identified). A per-type table (`0x5A723E+0x16`) is read here but
never used again: it is NOT the enforcement point for "each kind has only a maximum" (buildings.md) - that cap is
enforced elsewhere (the Assign-brave command, not traced). No evidence a worker must go through this same budget
to flatten or hammer - only the wood-fetch recruitment was traced.

The "16-tick rhythm" this controller was previously thought to run on does not exist as a recurring cycle in
`0x4B8BB0`: its own `+0x94` countdown is a one-time startup gate (decrements once per tick, floors at 1 via one
code path, reaches a true 0 via a second path gated on "at least one worker assigned"), and on its single 1->0
transition it pokes a nearby decorative effect object's own duration to exactly 16 - not a repeating
budget-reevaluation period. The real source of a recurring "every ~16 turns" figure in construction/growth
pacing is a different function, `0x4050C0` (huts' size-up handler, called unconditionally every turn from the
generic building dispatcher - see "Huts: breeding and growth" below): its own probabilistic growth-accumulator
most likely produces the observed ~16-turn average cadence (the same number as mana accrual, CONTEXT.md), not
this controller. Treat `0x4B8BB0`'s own wood-fetch throttle as "evaluated every turn, gated once by a short
one-time startup delay," not periodic.

`0x4050C0` also seeds a freshly-created building instance's wood-stock companion with `+100` wood (one wood
piece) immediately via `0x4BA2C0`, right after zeroing its stock (confirmed for a hut's own size-up) - matching
the "first piece of wood is brought to the site... as in the game" line above, except the exe grants it by fiat
at creation rather than a brave fetching it. Not confirmed whether plain initial building placement (not a hut
upgrade) reaches this same function or a sibling for its own first piece.

Wood delivery for ordinary construction goes through its own order-kind (7, handler `0x4340A0`), a separate
implementation from vehicle-hut crew's order-kind 6 (`0x495520`, other generic "work" orders) - the two share
only the low-level pickup primitive (`0x4A7860`/`transfer_wood`) and the per-person-type max-carry constant (100,
table `0x5A7074`) for picking wood off a tree/pile, not the orchestrating state machine. **Critically, `0x4340A0`
never calls `transfer_wood` a second time to deposit the carried wood into the site's own stock** (unlike the
vehicle-hut path, `0x496750`, which does, with the hut itself as receiver; every one of the 6 total call sites of
`0x4A7860` and all 7 of `0x4BA2C0` in the whole exe were enumerated, and none else matches "person carry ->
construction-site stock") - instead, on reaching the building, the brave calls a separate helper (`0x4D58C0`)
that drops its entire carry on the ground as an ordinary wood-pile object, matching the "drops the piece on the
ground next to the door" line above. **How that dropped pile actually becomes construction progress is still
unresolved** - two live possibilities, neither confirmed: the same order-kind-7 state machine re-targets the
fresh pile as a resource on a later pass (wood piles are already special-cased in its own chopping state), or
some other, unfound mechanism consumes piles near a site directly. The natural next step is a live memory check
(watch a construction site's own wood-stock field and a nearby brave's carried-wood field across several real
deliveries), not further static search - every call site of the two obvious candidate primitives has already
been checked statically. So the moment-to-moment "brave doing construction work" duration (what would replace
`JUMP_TICKS` 800 ms / `BUILD_TICKS` 5 s) is still not pinned to a confirmed exe number - only the wood-fetch
concurrency throttle and the stage formula are.

### Building placement: spacing, facing, footprints, styles, add-ons [exe]
Traced 2026-12-08 (placement check and cell stamp).
```text
fail if the tribe's buildings + plans >= 80
for each footprint cell of the plan (shape mask bit 0x1):
    another object's id on the cell -> TOO CLOSE (a plan cell may be exempt, below)
    reincarnation site -> "Reincarnation Site"; damaged land -> "Damaged Land"; unexplored (human) -> "Fog of War"
    corner-height spread of the cell > BUILD_ALT_DIFF2 160 (boat hut BOAT_HUT_ALT_DIFF2 160) -> TOO STEEP
        (a computer tribe tests the 3 x 3 cells around it)
    the 3 x 3 cells around it hold another object's id -> TOO CLOSE
        exempt: a plan (not a standing building) that is another tribe's drum tower plan
    any of those 3 x 3 cells not all land -> Water (boat huts: their water cells have their own test)
    ring cells (mask bit 0x4): blocking scenery -> OBSTACLE
NEAR rule, all kinds but drum tower, wall, gate: a footprint cell must see, on the square perimeter at exactly
    N + 1 cells, an own complete non-wall building (or a medium/large hut still building) or an own reincarnation-
    site cell; else TOO FAR. N = NEAR_BLDG_CELLS (exe 1, file 3). The boat hut retries at N + 3.
door point cell: building -> TOO CLOSE, blocked -> OBSTACLE, steep, coast -> Water
```
- So **footprints keep a one-cell gap**, diagonals included (Chebyshev distance >= 2); the ring bit is only an
  obstacle test for scenery. A standing building stamps its id on its footprint cells only. The four
  corner-touching buildings in the shipped levels were placed by the editor.
- Messages: Too Close, Too Far (with the "Try building a Guard Tower" variant before level 4), Water, Too Steep,
  Obstacle, Reincarnation Site, Damaged Land, Fog of War.
- Facing: every kind rotates through 4 shapes (`objects/shapes.dat`, 64 records of 48 bytes: width, height, origin,
  door point, slot points, mask). Door side by facing (angle = facing x 512): 0 -z, 1 -x, 2 +z, 3 +x for all kinds.
  The player's facing is per kind, starts at 0, is kept for the session, and Space turns it by one (sound 0x26); it
  is in world space. Walls and gates have no cells and walls force facing 0.

| Kind | Footprint around the anchor cell |
|---|---|
| huts (all styles), warrior hut, vault | 3 x 3 |
| drum tower, guard post | 1 cell |
| spy hut | 2 x 2 |
| temple | 3 x 4, the long side along the facing axis |
| firewarrior hut | 4 x 4 |
| boat hut | 7 cells inside 3 x 3 |
| balloon hut | 17 cells inside 5 x 5 |

- Villager hut style: random (`rand % 3`) at creation; the level file does not store it, so every load re-rolls
  it; a hut that grows keeps its style.
- General 6/9 "building add-on": the loader skips the ones in the level files; a medium or large hut creates its
  own with chance 6/16 at creation: variant 1-3 (objects 51/52/53, a 3D mesh), placed on one of the shape's slot
  points, the building's facing, built along with the hut (same staged renderer until completion), passed on when
  the hut grows, deleted with it.
- Who brings the wood for a growing hut is not traced (the bigger hut starts in state 2 with 100 wood).

### The hammering pose [exe]
A brave building a structure is in work sub-state 2 (0x4958F0) of the generic work order (order kind 6; the
plan buckets its workers by this sub-state, 2 being "working"). Its hammer step:
```text
every cycle (sub-step 4), if the plan has its building:
    face the plan's work point (0x4BA130), stop
    play action 6 of the animation table (0x4D50D0) = object 27-31 = VSTART 11, the axe swing
    sound 0x14 (build1-5, synced to frame 1)
    wait 16 + (rand & 15) turns (1.3-2.6 s), then the next cycle
else (no building yet):
    stand idle (action 0, or 4 holding wood), wait 8 + (rand & 7) turns
```
- So the original has no separate hammer animation: the hammering IS anim 11, the same axe swing as chopping
  (no other unused brave-body animation exists: the 168-entry object table maps every follower animation, and
  VSTART 26-36, 41-46 are the old shaman body, 47 the wildman's).
- Levelling a building's site (work sub-state 8, 0x497030) is the flattening jump, action 7 = anim 12, or action 4
  (anim 10, standing holding wood) while carrying; each jump pulls the footprint ground (0x44FDE0), sound 0x02.
- The same order's sub-state 7 (0x496750) hands the carried wood to the plan through `transfer_wood`, which for a
  class-9 receiver adds it to the stock and the stage ("Building construction and wear", 0x4BA2C0) - a lead on
  the "dropped pile" question above (static, not checked live).

### Measured on level 1: a warrior hut built by 6 braves [measured]
pop3-rev `docs/cheat.md` "Level 1 from save \"3\"", logs `mesurements/build_level1*.log`. Plan placed at turn 0
(cost 800), no brave selected or ordered.
- **Idle braves took the plan by themselves**: the 6 idle braves standing in the village (7 cells away) went at
  turn 56-60; two more idle braves standing nearer did not, nor did the 6 housed ones. On a rerun from the same
  save all 8 idle braves went. The rule, traced afterwards (a write watchpoint on a brave's order flag caught
  `0x43B3C0` called from `0x4D9BD0` with the plan; `mesurements/gdb_plan_join.txt`):
```text
idle counter +0x87 (u16): +1 a turn while in person state 19 (0x4D7404); reset to 0 by some state changes
every turn, every person (0x4D9BD0, from the person tail), only if:
    not a shaman; its state has flag 0x2 (table 0x5A6F79: states 1, 4, 13, 17, 18, 19); not inside a building or
    vehicle (+0x9F == 0); +0x87 >= 256; a spy only for a computer tribe
  [first a hut-return check for flag +0x10 bit 0x40000, 0x4D9F00/0x43B2A0, not traced]
  if a brave: r = 16 cells (human tribe, controller +0xC1F == 2) or 48 cells (computer, 1)
      take the FIRST plan (class 9, list 0x890324, list order, not the nearest) of its own tribe with
          workers (+0x9A) < the type's maximum (building table +0x16) and
          no building yet, or its building still in state 1 (under construction), and
          cell distance² (wrapping, whole cells, 0x49C720) <= r²
      → join it (0x43B3C0: added to the roster, an order given, +0xC bit 0x10; the person tail then puts it
        in its default state, order execution)
  else for a computer tribe only (controller +0xC1F == 1; brave or shaman): enter the first own built house
      (type flag 0x20, list order, not the nearest) with a free slot within 16 cells (0x43B180) - the
      computer's auto-housing; a human tribe's idle person never searches for a house
  if nothing was joined: +0x87 = 128, i.e. the next try 128 turns later

the hut's door pull - the only auto-housing a HUMAN tribe gets (0x4055F0, from the building's per-turn function,
any tribe; traced 2026-12-04, not live-checked):
every 16 turns (building class_counter & 0xF == 0), each complete hut (types 1-3) with room
    (occupants +0xA6 + incoming +0xAD < slots: small 3, medium 4, big 5; building +0x14 bit 0x40 clear):
  point = the door, moved one cell (512 units) outward along the hut's facing
  scan the 3 x 3 cells round that point, order (-1,+1) (0,+1) (+1,+1) (+1,0) (+1,-1) (0,-1) (-1,-1) (-1,0) (0,0)
  the first person there that is: a brave of the hut's tribe, not in a building or vehicle, in an at-rest state
      (1, 13, 17, 18, 19, 21, 30), standing still (speed 0), idle +0x87 > 16 turns
  → it gets the "enter building" order (kind 8); at most one per hut per scan
```
  So a human brave is housed only once it happens to stand idle just outside a hut's door: about 1.4 s after it
  stops there, at most 2.8 s. Anywhere else it is never housed on its own.
  Maximum workers by building type number (table `+0x16`, read live): 1: 4, 2: 6, 3: 8 (the three hut sizes),
  4: 9, 5: 14, 6: 12, 7: 12 (warrior hut), 8: 12, 9: 14, 10: 2, 11: 9, 12: 14, 13-16: 12, 17-19: 0 (18 vault,
  19 prison). So a new plan is taken by every idle brave of the tribe
  within 16 cells, up to the maximum, each at its next 128-turn check (whence the 56-60 turns and the two
  nearer braves that missed it the first time).
- Walk about 65 turns, then person state 10 sub 8 (levelling): the jump (VSTART 12) about every 25 turns per
  brave, each jump setting one footprint cell straight to the target height (64); about 150 turns for the
  footprint. One brave went for wood at once instead (sub 7).
- Wood (sub 7): at a tree, about 19 turns of axe swings (VSTART 11) then 100 wood at once ("Chopping is a
  countdown"); or a wood pile 5/0x0B nearby. Back at the plan (sub 2) holding the wood (VSTART 10) for about 7
  turns, then the stock rises 100 and the brave hammers (VSTART 11). **The wood goes straight into the stock**:
  no pile is dropped at the site (answers "how a dropped pile becomes progress" above: it does not; the
  hand-over is `transfer_wood`, as the hammering pose section suspected).
- At turn 407 the plan's stock object switched to state 2 and the building record appeared (state 1, stage 0,
  construction look) with 100 in stock. Stock 200 / 400 / 600 at turns 455 / 490 / 565 gave stages 1 / 2 / 3, as
  the formula above; 800 at turn 600 (50 s) = built (state 2, stage 4).
- Up to 4 of the 6 were in the wood sub-state at the same turn (407-423), more than the "half, rounded down" (3)
  budget above: either sub 7 also covers the walk back, or the budget is not the only way in (unverified).
- The six left the order (state 17, then idle) 79 turns after the building was done.

### Drawing a building by stage: per-face stage flags [exe, measured]
There is no separate scaffold model and no height cut. Every building mesh carries its own construction look: each
face says in which stages it is drawn, and in which of those it is drawn as plain dark wood instead of its own
texture. Measured live on level 1 by forcing two built huts through stages 0-3 (`pop3-rev` `docs/cheat.md`).

```text
building state 1 (under construction, also after damage): draw class 0xA -> renderer 0x471C40
building state 2 (built):                                draw class 5   -> renderer 0x4708D0 (every face)
mesh = the building's +0x63 for both (the same object; huts: a random style x tribe, 0x40B170)

construction renderer, per face, with s = stage (+0x78, 0..3; formula above) and b = face byte 59 (+0x3B):
    if b & (1 << s) == 0: the face is not drawn
    elif b & (0x10 << s): drawn with atlas tile 250 (plain dark brown wood, a fixed UV set) instead of its own
    else: drawn with its own tile and UVs (tribe-coloured where the tile is)
```
- Byte 59 is two 4-bit masks, one bit per stage 0-3: the low nibble "shown", the high nibble "shown as wood". A
  face with 0 in the low nibble only appears once built (the thatch, the roof tiles); one with both bits set for
  a stage is a beam of the wooden frame at that stage, and becomes its real texture in a later stage where the high
  bit is clear (e.g. 0x3F: shown in all four stages, wood in 0-1, finished in 2-3; 0x88: only in stage 3, as
  wood; 0x0E: stages 1-3, finished).
- What it looks like (small hut, live): stage 0 a bare wooden frame of posts and beams; stage 1 the frame with the
  roof ribs; stage 2 walls and the door start to show; stage 3 the walls whole, the roof still open ribs; built:
  the thatched roof.
- Faces drawn per stage, of which wood (bank 2 object, the game's bank):

| Object | Faces | Stage 0 | Stage 1 | Stage 2 | Stage 3 | Only once built |
|---|---|---|---|---|---|---|
| 107 small hut (style 1, blue) | 75 | 17 (17) | 39 (29) | 49 (25) | 62 (30) | 13 |
| 119 small hut style 2 | 49 | 13 (13) | 20 (12) | 32 (13) | 46 (15) | 3 |
| 131 small hut style 3 | 55 | 18 (18) | 35 (35) | 54 (54) | 54 (36) | 1 |
| 108 medium hut | 92 | 58 (4) | 62 (6) | 64 (6) | 73 (13) | 19 |
| 109 large hut | 110 | 71 (4) | 79 (12) | 84 (12) | 91 (13) | 19 |
| 79 drum tower | 76 | 12 (12) | 19 (8) | 31 (15) | 49 (21) | 27 |
| 95 temple | 147 | 14 (14) | 29 (23) | 46 (25) | 89 (54) | 58 |
| 91 spy hut | 77 | 8 (8) | 17 (9) | 35 (17) | 52 (18) | 25 |
| 103 warrior hut | 107 | 15 (15) | 35 (22) | 53 (18) | 68 (17) | 39 |
| 99 firewarrior hut | 144 | 26 (26) | 57 (34) | 77 (31) | 102 (37) | 42 |
| 83 boat hut | 133 | 14 (14) | 29 (16) | 43 (17) | 71 (36) | 62 |
| 87 airship hut | 117 | 16 (16) | 48 (32) | 80 (46) | 97 (27) | 20 |
| 152 vault, 7 guard post | 107, 20 | 0 | 0 | 0 | 0 | all |

- Medium and large huts show most of their faces from stage 0 with little wood: they are reached by growing a
  smaller hut, not built from nothing (why their flags differ is not traced). A few faces have a high bit
  without the low one (never drawn at that stage, so the high bit does nothing).
- Which stage a site is at: the formula above. Hut (cost 300): 100 wood -> stage 1, 200 -> stage 2, 300 -> built,
  so a hut never shows stage 3 while building up; a drum tower (900) goes 0, 0, 1, 1, 2, 2, 3, 3, built.
- **Damage uses the same drawing.** A built building has no wood-stock companion. The first damage (a burn's hit,
  an attack's wear, whirlwind or earthquake, some effects; all through 0x498140) gives it one holding the full
  cost and puts the building back in state 1, then takes the wood off: a hut hit once (200 of 300) is drawn at
  stage 2 (walls in part, roof as a frame). It is drawn whole again only when repaired to full (stage 4 ->
  state 2). Faces flying off in a partial explosion are separate effect units ("Attacking a building").
- The stage masks are built from `+0x78`, which on a building is the stage; the companion (class 9 type 1, mesh
  51) mirrors it.

#### Flying faces (the partial explosion) [exe]
When a building (or vehicle) breaks, 0x407860 spawns one debris piece (class 10 type 7) per selected face of its
mesh, and 0x502660 (class-10 state 7) flies it:
```text
piece = a copy of that one face (3 or 4 corners), placed at the face's centre, pulled half way towards the
        building's centre; never per triangle or per vertex
which faces: depends on the caller - everything (topple on uneven ground, vehicles), a staged set keyed by face
        byte 59 (wear to destruction), or a few per turn (a building crumbling over several turns, with a dust puff
        per piece); faces of stages the building has not reached are left out
with random physics (wear to destruction, some vehicles): upward speed 64-95 and three constant spin speeds
        (masks 0x15 / 0xA9 / 0x15 of a random number, per turn on 2048 a turn); without: no spin, it just falls
every turn: spin; tethered to a whirlwind -> no gravity while the whirlwind lives; else the shared
        flying-object step (0x4E7A80, gravity not traced)
on touching the ground:
    water -> deleted, a splash (7/0x41) in its place
    land  -> a dust puff (7/3) and sound 0x13, then deleted (a 50 % roll, and the other half too, since its
             settle counter starts at 24 or 0, under 32)
```
- So every piece disappears the moment it lands, with one puff; none lies on the ground. (A branch that would
  halve the counter and let a piece bounce is unreachable with the values any caller uses.)
- No gameplay effect: a piece's turn only spins, moves, and on landing makes a puff or splash and a sound; no
  damage, no collision, no wood or terrain change (the shared flying step 0x4E7A80 is not fully read, but nothing
  of it is used here except "landed"). In the original the pieces still draw from the game's random generator
  and take object slots; neither matters for us, so they can live in the client, driven by the simulation's
  "this building broke, for this cause, at this stage" (the cause and stage pick the faces).

### Flattening jobs, levelling and plans [exe]
Traced 2026-12-08.
```text
gather: while the plan has no building, each arriving brave walks to a random point on a circle round the plan's
    work point, radius = half the building type's work radius (128 huts/gate/vehicle huts, 256 temple, spy,
    warrior, firewarrior, reconversion; 16 tower, wall), faces it and idles 8 + rand & 7 turns, then moves on
plan controller, every 16 turns, when a worker changed task or one is idle - jobs for idle gathered workers:
    1 wood below 100 in stock -> fetch wood (one brave a round)
    2 a footprint point more than 1 off the plan height (never for walls) -> level, up to the type's cap
      (huts 6/8/10, tower 8, temple 16, spy/warrior/firewarrior 11, reconversion 16, wall 1, gate 8, vehicle huts
          8)
    3 scenery on the footprint -> clear it (one brave, or cap / 2 for a large object)
    4 an own non-worker on the footprint -> move it off;  5 an enemy, 6 a vehicle on it -> wait
    7 own workers on the footprint -> step off and stand by when all are idle
    all clear and a worker standing by -> the building is created; no workers for 50 checks 128 turns apart, or
    the footprint becomes invalid -> the plan is cancelled
levelling job: wait 8 turns; pick the first point off target, scanning cyclically from a random start; walk to a
    spot 128 units from it toward the footprint; wait 3 turns (6 and a short hop for a carrier or the shaman);
    the jump animation; then move that point toward the target by 40 (small hut) or 24 (every other type) and
    play sound 0x02; repeat on the same point until it is level, then pick the next; none left -> gather again
```
- On nearly flat ground every gap is under 24, so one jump finishes a point (the measured "one jump per point").
  No claim of a point was found, so two braves may jump on the same one (inferred).
- Every levelling path wraps correctly at the 128-cell map edge.
- The reincarnation site's levelling only reaches the 45 cells of distance rings 0-3 (about 3.5 cells), each cell
  moving at most 128 a turn toward the site height (the 2560 radius never covers more); the ring iterator's
  repeated first cells get two steps a turn.
- An idle brave joins a plan within 16 cells (human tribe) or 48 (computer tribe); not in the landscape-shaping
  mode.
- Box selection never picks people housed in a building (they are off the map's cell lists) except in a drum
  tower, whose occupant stays on the map; stored groups, the Followers page's Housed row and Shift-click on a type
  do select housed people; a single click cannot (inferred).
- The temple is drawn as the prayer hut (in the tribe's colour); other models: tower, spy, warrior, firewarrior,
  boat and airship huts, vault and prison have their own; type 12 has one; the reconversion has none (probably
  nothing drawn); wall and gate point at empty slots; the guard post is the camp fire.
- A replaced reincarnation pillar is an ordinary full pillar; the site never moves to where a shaman died (its
  anchor changes only at level load and in the landscape-shaping start/end).

## Huts: breeding and growth [exe]
A hut (building types 1-3, small, medium, large) has two counters, updated by the building handler on its own
rhythm. `inside` is the number of people in the hut.

| | Breeding (`breed`) | Growth (`grow`) |
|---|---|---|
| Runs | every 4 turns (`class_counter & 3 == 0`) | every 16 turns (`class_counter & 0xF == 0`) |
| Step | `2 × (inside + 1)` | `8 × inside`: nothing when empty, but not reset either |
| Target | `HUT<n>_SPROG_TIME × SPROG%[band]` | 2400 for small and medium, exe-only (not in `constant.dat`) |
| Depends on population | yes, through `band` | no |
| When full | a brave is born at the door, `breed = 0` | the hut starts growing into the next size |
| When the hut is completed | `breed = target - 54`: the first brave comes quickly | `grow = 0` |

### Breeding
```text
every 4 turns, per hut:
    if not can_breed(tribe): breed = 0; stop
    target = HUT<n>_SPROG_TIME * SPROG%[band] >> 8          # SPROG% in 8.8
    breed += 2 * (inside + 1)
    if breed >= target: alloc a brave (class 1, type 2) at the door, breed = 0     # same pass
```
- `P` is a weighted head count: `sum(count[type] * CONV_<type>)` over braves, warriors, preachers, spies and
  firewarriors. The file's `CONV_<PERSON>` are all 1, so `P` is the number of those people, without the shaman or
  wildmen. The exe defaults are 1 for a brave, 3 for a warrior, preacher or spy, and 6 for a firewarrior.
- `band = (P + 1) / 10`, clamped to 0..19: bands of 10 people, i.e. 5 % of the 200 maximum. It is not a % of the
  tribe's cap.
- `SPROG%` rises with the band, so a bigger tribe breeds slower. All 20 values are in `constant.dat`
  (`P3CONST_SPROG%_POP_BAND_<lo>_<hi>%`, named as a 5 %-of-200 share of `P` - band 0 is the "00-04 %" share,
  band 19 is "95-99 %"), confirmed, not interpolated: 30, 35, 40, 50, 60, 70, 80, 90, 100, 110, 120, 130, 140,
  150, 160, 170, 180, 190, 195, 200.
- `can_breed`: `P + 1 < cap`, where `cap = sum over huts of MAX_POP_VALUE__HUT_<n>` (3, 5, 7) plus a per-tribe base
  (tribe+0x921), at most 200. A tribe flag (tribe+0x941 bit 6) also stops it. At the cap, `breed` is reset to 0,
  not kept full.
- **The per-tribe base is a flat, hardcoded 6** [exe, confirmed 0x42B428]: `load_level` writes `tribe+0x921 = 6`
  for all 4 tribe slots unconditionally, in the same small init loop (stride 0xC65) that resets other per-tribe
  fields on every level load - not read from the level file, not a `constant.dat` entry (unlike every other hut
  number in this section), and identical whether the tribe is human, AI, or unused. So a tribe's real population
  cap is always `min(200, 6 + sum(hut supply))`, 6 higher than what the huts alone would suggest - a brand-new
  tribe with **no huts at all** can still breed up to 6 people before `can_breed` ever blocks it (there is of
  course nowhere to put them without a hut, but the cap check itself does not know that). With two small huts
  (supply 3 each, "visible" capacity 6), the true cap is 6 + 6 = 12: population keeps growing past 6 - 8, 9... -
  until it actually reaches 12, which reads as breeding being faster/longer than the hut count alone implies if
  the base is not accounted for. This resolves the "per-tribe base capacity (tribe+0x921)" item that was
  previously on the open-questions list.

Time to one brave, at 12 turns per second, with the file's values (`SPROG_TIME` 4000 / 3000 / 2000):

| `P` (band) | Small, empty | Small, 3 inside | Medium, 5 inside | Large, 7 inside |
|---|---|---|---|---|
| 0-8 (30 %) | 2376 turns, 198 s | 596, 50 s | 300, 25 s | 152, 13 s |
| 39-48 (60 %) | 398 s | 100 s | 50 s | 25 s |
| 89-98 (110 %) | 732 s | 183 s | 92 s | 46 s |
| 189+ (200 %) | 1333 s | 333 s | 167 s | 83 s |

The `SPROG_TIME` comment in the file ("X 0 - 0.5, 1 - 1.0, 2 - 1.5, 3 - 2.0") matches the step: it is
`(inside + 1) / 2` per turn on average.

### Growth
```text
every 16 turns, per hut whose type has a next size (small -> medium -> large):
    if inside == 0: stop                                   # grow is kept
    grow += 8 * inside
    if grow >= 2400:
        grow = 2400
        if placement_check(hut):                           # 0x40B4F0, probably the bigger footprint
            create the next size on the spot as a construction site (class 2, its shape seeded with 100 wood)
            move the people inside into it
```
- The new site starts with one load (100 wood). With `WOOD_HUT_2` / `_3` 300, braves bring 2 more loads.
- When the placement check fails, the counter stays full, and another branch runs every 128 turns, probably a
  retry (not traced).
- A large hut has no next size and never grows.

Time to start growing, at 12 turns per second:

| Inside | 1 | 2 | 3 (small full) | 5 (medium full) | 7 |
|---|---|---|---|---|---|
| Turns | 4800 | 2400 | 1600 | 960 | 688 |
| Seconds | 400 | 200 | 133 | 80 | 57 |

## Training buildings [exe]
Training buildings (building types 5-9, type flags +0x48 bit 0; not houses, types 1-3) train the people inside
into the type's output person (+0x31):

| Building type | Output | Slots (+0x20) | Cost constant (human / computer) |
|---|---|---|---|
| 5 temple | 4 preacher | 5 | `HUMAN_TRAIN_MANA_PREACH` 3500 / `CP_` 1000 |
| 6 spy training | 5 spy | 5 | `HUMAN_TRAIN_MANA_SPY` 4000 / 1000 |
| 7 warrior training | 3 warrior | 5 | `HUMAN_TRAIN_MANA_WARR` 3500 / 1000 |
| 8 firewarrior training | 6 firewarrior | 5 | `HUMAN_TRAIN_MANA_SWARR` 4000 / 1000 |
| 9 reconversion | 2 brave | 1 | none (person type 2 has no cost: free) |

Trainees queue outside and go in one by one, at least 16 turns apart, until the 5 slots are full: up to 5
people train together and come out together (see "The queue at the door"). This contradicts the [player] note
"one at a time" that our spec follows; settle it in the game.

Values are the file's; the exe defaults of `HUMAN_`/`CP_TRAIN_MANA_*` and `TRAIN_MANA_BAND_*` are all 0.

### The trainee is replaced, not changed
Training never changes a person's type. When the training building has the mana, every occupant that is not
already of the output type is deleted (`remove_person_from_hut` 0x407490, then 0x436CA0, then `delete_unit`
0x4EF180), and new persons are allocated (`alloc_unit(1, type, tribe, door)`, 0x406190): new unit ids, new
records with the type's full life, at the door. So nothing of the old person (life, statuses, kills) carries
over, except:
- its queued orders: if an occupant has queued command groups (+0x8B, 0x43B120), they are given to the new units
  (0x436D00); otherwise each new unit gets a fresh group with one move order (kind 3) to a point one cell
  (0x200) in front of the door (0x436C20, 0x438730);
- the ghost flag: if any occupant is a ghost (+0x10 bit 0x800), every new unit is a ghost (and translucent for the
  player's tribe, +0x36 bit 0x40).
If the unit pool is full before all are allocated, the ones made are deleted and nothing happens (retried later).

### Cost
```text
points = sum over occupants whose type != output of CONV_<type>     # person table +0x1F
n      = points / CONV_<output> if points >= CONV_<output> else 0    # people made of the output type
extra  = points - n * CONV_<output>                                  # braves made from the leftover points
cost   = TRAIN_MANA[output] * n * BAND[count[output]] >> 8           # min(cost, 0xFFFF)
                                                                     # BAND is 8.8: the file % converted at load
TRAIN_MANA = HUMAN_TRAIN_MANA_* if tribe controller (+0xC1F) == 2 else CP_TRAIN_MANA_*
count[output] = the tribe's people of the output type (tribe +0xA27, rebuilt each turn)
```
- `0x41B0C0` "train_cost(building, &cost, type, n)": returns `stored >= cost`.
- Bands (`TRAIN_MANA_BAND_*`, percent constants): 0-3 → 100 %, 4-7 → 125 %, 8-11 → 150 %, 12-15 → 175 %,
  16-20 → 200 %, 21+ → 250 %, by the number of that specialist the tribe already has.
- File `CONV_<PERSON>` are all 1, so `n` is the number of occupants not already of the output type and `extra`
  is 0: one brave in, one specialist out. With the exe defaults (brave 1, warrior / preacher / spy 3, firewarrior
  6) it would take 3 braves for a warrior and 6 for a firewarrior.
- With one trainee inside, `n` is 1: a human's warrior costs 3500 while the tribe has 0-3 warriors, 4375 with 4-7.
- It is recomputed when someone enters (0x407150) and every 16 turns (`class_counter & 0xF == 0`) while training.

### Mana flows into the building, then is spent at once
The training building has its own store (`stored` u16 +0x98) and a target (`cost` u16 +0x96). Training is on
while bit 0x80 of +0x9C is set: set on entry when `n > 0`, cleared by `remove_person_from_hut` (0x4075F1) and on
entry when `n == 0` (0x4073FC).
```text
distribution (every turn, per tribe, 0x41A590), before the spells:
    for each training building (type flag bit 0) of the tribe:
        if not training: give min(stored, 100) back to incoming          # 100 per turn, until empty
        else: list it
    share = (incoming / 2) / listed                                       # half of incoming, split evenly
    per listed building: give = min(share, cost / 32, cost - stored)      # negative when stored > cost
                         stored += give; incoming -= give
                         if give <= 32: +0x14 bit 0x1000 (probably "short of mana" for the panel)
    ... spells charged from incoming (see Distribution) ...
    controller type 1 (computer): stop here, the rest goes to its bank (corrected 2026-12-08: this first pass
        runs for every controller; only the spells and the second pass are human-only)
    if no spell needs mana: second pass, over the training buildings with stored < cost,
        share = incoming / count, give = min(share, cost / 32, cost - stored)
    if incoming < 0 (casts): training buildings give back up to -share each

training building, every turn (0x405B80):
    if training and stored >= cost:
        stored = cost; make n specialists and `extra` braves (see above); delete the converted occupants
        unless an occupant is a ghost:
            stored = 0 (a controller type 1 tribe gets it back: add_mana(stored), 0x406218)
        cost = 0; +0x9D bit 0x4; +0x7E = turn
```
- So the mana is taken along the training, from each income, never from the bank. Ghost trainees still wait
  for a full store but do not empty it.
- Cancelling (everyone leaves): the stored mana goes back to the tribe at 100 per turn; nothing is lost.
- Time: incoming is non-zero only on income turns (every 16 turns) and reservoir turns, and a training building
  gets at most `cost / 32` per pass. So at least 32 income turns, 512 turns (43 s), while spells are still
  charging; 16 income turns, 256 turns (21 s), when every spell is full and income is large enough. A slower income
  (half of it shared between training buildings) stretches it. Estimate, not measured.
- Worked example, estimate: a human with 432 income per 16 turns and one warrior training building at work (3500):
  the first pass gives min(216, 109) = 109 per income, so 33 incomes, 528 turns (44 s), while spells charge.
- `CONV_TIME_TEMPLE/SPY/WARRIOR/SUPER/RECONV` (building table +0x2C, exe 32) have no reader found. The file's
  `CONV_TEMPLE`, `CONV_SPY`, `CONV_WARRIOR`, `CONV_SUPER` (4000) and `CONV_RECONV` (128) match no exe constant
  name, so they are probably ignored.
- A shaman entering a full building pushes one occupant out (0x4071AD).

### The queue at the door
The "go into a building" order (person state 0xA or 0xE, current command kind 8 on the building) runs 0x434610,
sub-state +0x2D. Buildings with type flag +0x48 bit 0x800 have a queue: the training buildings (types 5-9) and the
boat and airship huts (13-16), not the houses. The queue is a linked list: head person id at building +0xA2, next
at person +0x85, the person's rank at +0xAA, person +0x14 bit 0x20 while listed.
```text
sub 0 (start): target = building (+0x89), timeout +0x70 = 256
    already listed (+0x14 bit 0x20)     -> sub 3 at its rank
    standing at the building, queue empty, inside (+0xA6) < slots and entering (+0xAD) < slots -> sub 4
    else walk to the door point (0x4044B0) -> sub 1
sub 1 (walking), every 2 turns:
    queue building, within 0x538 (2.6 cells, per axis) of the door point,
    and (queue not empty or inside >= slots or entering >= slots) -> sub 2
    within 0x70 of the door point -> sub 4
sub 2: append at the end (0x409B10), rank = last rank + 1, walk to the spot of that rank -> sub 3
sub 3 (queued, +0xC bit 0x200000):
    if inside < slots and building gate +0xAB == 0 and I am the head and not walking:
        +0xAB = 16; -> sub 6 (walk to the door point; within 0x70 -> sub 4)
    moving up: when the countdown +0xA9 reaches 0, the one behind gets +0xA9 = 2, my rank = rank of the
        one ahead + 1, walk to that spot: the queue moves up as a ripple, 2 turns per rank
    at my spot, every 16 turns: if I am already of the output type (+0x31) and the one behind is not,
        swap places (so people to convert pass those who would come out unchanged)
    not at the spot: re-walk; while walking +0x70 counts down, at 0 restart (sub 0): 256 turns (21 s)
sub 4/5 (entering): inside < slots: walk in (0x404420), entering count +0xAD += 1 (up to 120; more than
    slots at once sets building +0x14 bit 0x40); every 2 turns, within 0x70: enter_building (0x407150)
    building full: queue building -> sub 8, 9 (back to the door point, then sub 0: queue again)
```
- Admission gate +0xAB: set to 16 when a head is admitted, 12 when anyone leaves (`remove_person_from_hut`
  0x40778C, also the converted occupants of a finished training), minus 1 per building turn (0x4032E0). So one
  person every 16 turns (1.3 s) while there is room, 12 turns (1 s) after someone came out.
- Capacity: `inside < slots` (type +0x20, 5 for types 5-8, 1 for the reconversion building 9), checked by the
  head (0x434AC1) and again on entry (0x4071A5). So 5 trainees can be inside, admitted 16 turns apart, and the
  cost is recomputed on each entry with `n` = all of them (`TRAIN_MANA × n × BAND%`); they all come out at
  once. Not seen in game: with a training at 500 turns, a queue of 5 fills the building in 64 turns.
- Leaving the queue: any other order ends state 0xA/0xE; the queue rebuild (0x409580, run every turn by queued
  people not in sub 3) unlinks anyone no longer queued for this building, stores the first freed rank in
  building +0xAC and sets +0x9C bit 0x2000; the next queued person to run sees the bit and starts the ripple at
  that rank (0x43475D). A finished training sets the bit as well (0x4065E4).
- Entering jam: +0xAD counts people walking in; +0xAE (16 turns) resets it to 0; while +0x14 bit 0x40 is set it
  drops by 1 every 8 turns instead, and newcomers queue instead of going straight in.
- Spots (0x409710(building, rank, &pos)): start at the door point (building pos − shape origin × 256 + door
  offset × 64, 0x4044B0), snapped to 64 units inside the edge of its cell, facing along the wall (the quadrant
  from the door to the building, turned by 90°). Then `rank` steps of 0x80 (a quarter cell, 4 spots per cell):
  each step turns towards the building when that cell is not footprint (shape mask bit 0x1), otherwise goes
  straight, and turns away when the next cell lacks mask bit 0x4 (the ring around the footprint). So the queue
  hugs the building, going round it from the door. What happens past one lap, and off the mask grid: not traced.

### Training speed and shaman stationing [exe]
Traced 2026-12-08.
```text
cost = TRAIN_MANA[out][HUMAN_ if controller == 2 else CP_] * n * BAND[count_out] >> 8
on every turn with incoming != 0 (income every 4 turns, and reservoir drip turns):
    k = the tribe's training buildings that are training
    pass 1, every controller: give = min((incoming * 128 >> 8) / k, cost >> 5, cost - stored)
    computer (controller 1): the rest goes to its bank; no spells, no pass 2
    human: spells, then pass 2 only when no spell is charging: min(incoming / k, cost >> 5, cost - stored)
building turn: stored >= cost -> convert; a computer tribe gets `stored` back (add_mana), stored = 0
time ~= 4 turns * ceil(cost / mana per pass)
```
- A computer tribe trains at the speed of its income, not its bank, and the 1000 mana comes back when the
  specialist comes out: training costs it time only. One warrior (CP cost 1000, cap 31 a pass) takes at least
  33 income turns, about 132 turns. The measured level-1 times fit: 130 (half-income above the cap), 250 (red's
  gain 32, so 16 a pass, 63 passes) and 286 (about 14 a pass, 72 passes); the +1000 refund shows in red's bank.
- A human warrior (cost 3500, cap 109 a pass) takes at least about 132 turns on pass 1 alone and about 68 with
  pass 2 every time; the measured 100 turns needs pass 2 on some income turns (the split is not measured).
- `MANA_F_TRAINING` plays no part in training speed (only in a max() at load).

**A computer shaman stationed by a tower** comes from the script command `STATE_SPELL_DEFENCE x z ON`, not from a
guard task. Each turn, for a computer tribe with the flag on, a live shaman free to act, and no "get wildmen"
task running (inferred task 2), a routine searches 9 cells (centre, then a square spiral) around the
point, one cell per turn, for an own drum tower that is not under construction and that she can reach: she
enters it (evicting the first occupant if it is full). If there is none, she walks to the first reachable cell
of the same 9 and stays there. The whole search restarts every 256 turns. A damaged tower goes back to building
state 1, so she stands beside it until the next restart after the repair, then goes back in. Level 25's red script
puts its spell-defence point on its drum tower.

**Level 2 (prediction from the script, not measured).** Only green (tribe 3) has units: 11 braves, 6 warriors, a
shaman, a warrior hut, 3 large huts and a drum tower. The 6 warriors start placed (1 in the tower, 2 at a marker,
3 between two markers). No `PREF_*` attribute is set, so native training never starts; the script's only training
is "every 64 turns, if more than 10 people and fewer than 2 warriors, train 2 - warriors". So green trains nothing
until blue has killed at least 5 of its warriors, then about 132-170 turns per warrior, probably overshooting to 2
or more as on level 1. It also stations its shaman at (25, 65) and may build a second drum tower there.

### The panel's training bar
The building panel (`draw_ui_panel` 0x504BC0, switch on the panel kind: training buildings are kind 5, case
0x504FDD) shows the building's slot icons and one progress bar:
```text
if building.training (+0x9C bit 0x80):
    value = stored << 12, max = cost << 12                # +0x98, +0x96: the bar is stored / cost
    blocked = building +0x14 bit 0x1000                   # set when its last share was 32 or less
else: no bar
```
- The bar (0x505604): a 5 px tall box as wide as the panel's content (the slot icons row), filled with palette
  0x9A, edged with 0x9D (top, left) and 0x96 (bottom, right), the health bar's colours. The fill is 3 px tall.
- Fill: `value × W / max` pixels in the player's tribe colour (0x5A89CC + 5 × tribe), W the inner width.
- When `max` is far above `W`, finer layers are drawn first (colours 0xF0 − k, up to 0xEF): layer periods
  `p, p × W, ...` below `max`, each `(value mod p) × W / p` long. They run ahead of the main fill, so the bar
  visibly moves even when one income adds less than a pixel (reading of 0x50575A-0x505817, not seen in game).
- Blocked: the fill is drawn only on the frames where the global blink 0x897989 is set, so the bar blinks while
  the building gets 32 mana or less per pass: a cost below 1056 (any computer player, 1000), or a small income
  split between many training buildings and spells.
- The bar jumps on income turns (every 4 turns) and stays still between them.
