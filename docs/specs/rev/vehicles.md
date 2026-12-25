# Vehicles

Part of the original engine analysis ([index](README.md)).

## Vehicles [exe]
Class 4: types 1, 2 boat, 3, 4 balloon (airship). Init `init_unit_class_4` 0x463370 (state entry, jump table
0x46372C), per turn `unit_processing_class_4_vehicle` 0x463780 (jump table 0x463B78 by state `+0x2C`), then the
life step 0x463CB0 every turn in every state. Vehicle table 0x5A7938, stride 0x17 (types 1-2 and 3-4 identical):

| Field | Boat | Balloon | Meaning |
|---|---|---|---|
| +0x0 (u32) | 8000 (file 5000) | 8000 (file 5000) | `VEHICLE_LIFE_BOAT` / `_BALLOON`: life `+0x98` at creation and refill |
| +0x4 | 143 | 144 | object index of the model (`+0x33`, draw class 2) |
| +0x6 | 838 | 839 | not read by the vehicle code (unverified: a text id) |
| +0x8 | 5 | 2 | seats: passenger ids at `+0x7A`, count `+0x9E` |
| +0xA, +0xB | 1, 3 | 2, 4 | the type's parked and moving states |
| +0xD, +0xF | 0, 0 | 560, 200 | hover heights (see "Terrain changes"; parked balloon: ground + 200) |
| +0x13 | 600 (file 400) | 1000 (file 300) | `WOOD_VEHICLE_BOAT1` / `_AIRSHIP_1`, the hut's cost |
| +0x15 | 0 | 1 | flag 1: flies (selects the balloon branch everywhere) |

### Vehicle huts: how the hut itself produces a vehicle [exe]
Resolves TODO.md's "Vehicle huts" crew/work/spawn questions. Traced this session from `unit_processing_class_2_bldg`'s
(`0x403280`) own per-type-flag dispatch for state-2 ("operational") buildings (type-table `0x5A7228`+0x48 bit
`0x40`, set only for building types 13-16): the operational handler is `0x406600` (pop3-rev `functions.tsv`'s
own row has the full trace). Building type maps straight to vehicle type via the SAME per-type table's `+0x31`
field - a clean 1:1, confirmed by reading the exe's own table: type 13 -> vehicle 1 (boat), 14 -> vehicle 2
(boat), 15 -> vehicle 3 (balloon), 16 -> vehicle 4 (balloon).
```text
every turn:
  validate the hut's own +0x84 reference (a transient marker object, see below), clear if stale
  prune/count the crew array (+0x86, 6 word slots - not type-dependent, our CREW=4 guess is likely wrong):
      each slot resolved live; an idle crew member (own +0xA9 clear) is counted separately from a busy one
  if more than half the resolved crew would be idle: pick one idle crew member, mark it (own +0xA8=0x1F,
      +0x76 bit 0x10 set) - reads as "assign one more idle crew member to come help", not confirmed further
  if there is at least one idle crew member, the hut's own +0xA4 (word) is nonzero, and +0x84 is NOT already
      set: spawn a transient class-6/type-7 marker object at a per-type offset point near the hut (door-
      relative, through the same position table `0x59DF3C` "Training buildings"'s own row calls "none
      decoded" - decoded here), store its id in +0x84
  separately, gated on a clearance/pathing check (`0x4B9EF0`) at the spawn point:
      if +0xA4 < vehicle_table[+0x13] (the wood cost above, 600 boat / 1000 balloon): do nothing more this turn
      else: +0xA4 = 0; recompute the (possibly different) per-type spawn point; create the real vehicle
          (class 4, the mapped type, alloc_unit); delete the +0x84 marker if one existed
```
**+0xA4 is the hut's own wood-delivery accumulator for the SAME `WOOD_VEHICLE_*` cost already in the table
above** - not a separate "work in crew-turns" measure, and not the flat 1200 our own guess used: 600 for either
boat hut type, 1000 for either balloon hut type. This reads as the vehicle-hut analogue of the generic wood-
stock/stage primitive `0x4BA2C0` ("Building construction and wear") - a vehicle hut likely gets built normally
through that mechanism first (reaching stage 4, "operational"), then this separate `+0xA4` accumulator tracks
the ADDITIONAL wood spent producing each vehicle once operational - **what actually increments `+0xA4` per turn
was not located this session** (not written anywhere inside `0x406600` itself), so the real-world rate/time to
produce one vehicle is still open; the per-vehicle wood cost itself is now exact, though. The transient `+0x84`
marker's own class-6/type-7 behaviour (visual? a simple delay object?) was not traced either - open-populous's
"door queue" claim for building types 13-16 is a plausible read of the crew array above but not independently
confirmed by this pass.

### Vehicle huts: crew and wood trips [exe]
Traced 2026-12-08 (hut and crew). No per-turn production increment exists: the hut's store
(`+0xA4`) grows only when a crew member brings wood, up to 100 per trip. A boat costs 600 (6 trips), a balloon 1000
(10 trips).
```text
crew capacity = building type +0x20: boat huts 4, balloon huts 6 (entering refused when full; a shaman entering
evicts the first occupant) hut turn: n = crew inside, busy = crew on a trip
    n >= 2 and (n + 1) / 2 > busy: send the first idle one on a trip (one per turn)
    n == 1, idle, waited >= 80 turns: send it
    store >= cost, an idle crew member and a free spawn spot: store = 0; create the vehicle; that member boards
        as pilot; a computer tribe's hut then evicts every occupant (a human's crew stays)
idle crew mill about (0x4DA5B0, crew sub-states +0xA8 0x2F/0x30/0x31, steps run on even turns):
    0x2F walk out: walk (0x4E9DD0) to the hut's crew point P (0x409F90, below); there once within 568 of P on
        both axes (is_within 56 + 512)
    0x30 pick: a random angle (rand & 0x7FF), the point 128 from P along it (building type +0x24: 128 for all
        four vehicle huts); walk there; arrived within 112 on both axes (56 + 56)
    0x31 stand: anim, wait 16 + rand % 32 turns (+0xAA), counting +0x70 up; then back to 0x2F
  P = the hut's walk-in point (shapes.dat +4/+5, as 0x404420) moved 512 along the hut's facing for a boat hut
      (types 13/14), 1280 along facing - 512 (a quarter turn off) for a balloon hut (types 15/16)
trip: find wood near the hut -> walk -> chop / pick up 100 -> walk back -> 8-turn wait -> dump the load
```
- So the idle crew stand within about 240 of P (128 + the 112 arrival slack), not round the walls: in front of a
  boat hut's door side, beside a balloon hut. The same P is where 0x406600 creates the vehicle (unverified: its
  spawn-point call was not re-read).
- The wood cost is the vehicle record's +0x13, and `constant.dat` overwrites it through the constant table's
  pointer, which names only vehicle types 1 and 3 (`WOOD_VEHICLE_BOAT1` at 0x5A7962, `WOOD_VEHICLE_AIRSHIP_1` at
  0x5A7990): the panel's boat hut (13) and airship hut (15) cost the file's 400 / 300 (4 and 3 trips); types
  14 / 16 (vehicles 2 / 4, never on the build panel) keep the exe's 600 / 1000. `VEHICLE_LIFE_*` has a record
  for each type, so all four take the file's 5000.
- Vehicle huts have no door queue or door pull (building flag 0x20 is clear for types 13-16): crew only arrive
  when ordered in.
- Shaman casting from a vehicle: every spell except Land Bridge (refused, plus advisor message 0x261 in a balloon);
  nothing while she is still climbing aboard (+0x10 bit 0x400, until the seat animation's countdown reaches 3);
  skips her own cast pose. Out of range she DRIVES (corrects an earlier "she waits"): walk-to-cast (person state
  38, 0x4DF670) on entry sets her walk speed (0x4D6660) and, aboard (+0x9F set), sets the route flag (+0xC bit
  0x2000000) and plans a route (0x4E9D80) instead of steering on foot (0x4E9DD0); `vehicle_driver` (0x466760)
  moves a shaman in state 38 into seat 0; a parked vehicle sets off once its driver's speed is nonzero (0x463E80)
  and steers to the driver's +0x53/+0x55 (0x466A20); the cast check (0x4C24F0, every 4th turn) casts once in
  range. So any tribe's shaman, computer or human, is carried towards her target by her own vehicle; no AI task is
  needed (unverified live: how a boat's route ends at the shore, and the +0x9A start wait).
- **Her height aboard, so her range** (traced 2026-12-23; the rider's height measured live): the cast range
  (`0x4C2E30`, rev/spells.md "Range") reads the caster's own z (+0x41), and the seat pass (`vehicle_seat_sync`
  0x465EA0) sets a passenger's z = the vehicle's z + the seat's height, from the seat table `0x5A89E0` (layout =
  vehicle table +0x9; 12 seats of (forward, side, height) per layout):
  ```text
  boat (layout 1, 5 seats):    side -128, -64, -16, 64, 128 (forward -40), height +48
  balloon (layout 2, 2 seats): side -64, 64 (forward 0),               height +60
  while climbing in (+0x7E countdown): eased from her own z towards it, plus 40 / 100 / 100 / 20 at countdown 1-4
  the bobbing (+-4) is added to every passenger with the balloon
  ```
  So a shaman in a balloon casts from ground + 200 + 60 (ground + 560 + 60 over a building, tree, totem or other tall
  scenery): about 2 altitude bands higher than on the ground beneath (4.8 over tall things), i.e. about +20 points
  of `SP_W_RANGE` (+48) with the shipped file's 10 % per band, capped at band 7 (150 %). In a boat, the sea surface
  + 48. The drum tower's +1/3 does not apply aboard (it needs her inside a finished tower). The balloon's own
  height changes as it flies (it looks ahead), so her range does too; the walk-to-cast check reads it every 4th
  turn. Live: a brave in a balloon's seat 0 sat exactly 60 above it (pop3-rev `mesurements/balloon_rider_move.log`).

### Drawing
- The model is a 3D object, not a sprite: `0x4EE700(&vehicle+0x33, 2, table+0x4)` sets the object index 143
  (boat) or 144 (balloon) and draw class 2 (`0x5A6AF8` row 2: renderer 3, the object path `0x4708D0`, the same
  as buildings and trees). The object record is `[0x895EC1] + 54 × index` (the `objs` record of objects.md).
- 143 and 144 are the boat and the airship in the layout of object banks 2-7 (objects.md: bank 0's 181 and
  182). In bank 0 they are warrior training huts, so the game's loaded object table follows the banks 2-7 layout
  (which file the game loads for a bank-0 level is still open, objects.md).
- The model is turned by the heading `+0x26` and two tilt angles, `+0x6C` (pitch, `0x47F930`) and `+0x6E`
  (roll, `0x47FA30`), 2048 per turn: the sinking, beaching and spinning below are these angles, not other models.
- Heading at creation (0x463BA0, called by the type inits 0x463220-0x46333D): on a coast cell, away from the shore
  (cell shape direction + 4, × 256).
- A parked balloon floats at ground + 200 (+0xF, 560 over a building or tall scenery); a moving one samples the
  ground ahead (0x4E8F00). Every balloon bobs, parked or not, carrying its passengers: "Balloon height,
  look-ahead and bobbing" below.
- Sounds: moving loop 0x4F (boat) / 0x4E (balloon), started with flag 0x40 (0x48A050) and stopped when it parks
  (0x48A770); destruction 0x4D (boat) / 0x4C (balloon), played on the blast.

### Balloon height, look-ahead and bobbing [exe]
Answers TODO.md "Balloons". The hover update (0x4E8F00) runs at the end of every moving turn (after the
movement pass 0x4E89A0), and in any state on a turn flagged "re-float" (`+0x92` bit 0x8000: set when the ground
moved under it, it was pushed, or the previous update had not arrived yet):
```text
hover_target(balloon):
  if its speed (+0x5F) is 0, or +0x92 bit 0x4 (a hold flag, setter not traced): sample only under itself
  else: sample 3 points straight ahead along its heading (+0x5D), at 2, 4 and 6 × speed
        (at cruise speed 110: 220, 440, 660 ahead) - NOT under itself
  sample(p) = ground at p (interpolated) + (cell flag 0x200 building or 0x2 tall scenery ? 560 : 200)
  target = max(0, highest sample)
climb towards it: at most 22 up / 16 down a turn (movement profile 13 +0xA / +0x12); within that, lands on it
  exactly and stops re-floating; otherwise flags itself to re-float next turn
```
- 560 and 200 are vehicle table `+0xD` / `+0xF`. The "tall scenery" cell flag 0x2 is kept by 0x44FAD0: set while
  the cell holds a scenery object whose type has scenery-table flag 0x80000. That is **trees (types 1-6, fruit
  trees included), totem heads (9), fires (0xA), reincarnation pillars (0xC), portals (0xE), islands and bridges
  (0xF, 0x10) and the level-scenery types (0x12, 0x13)**; not plants (7, 8), wood piles (0xB), rocks (0xD) or the
  stump (0x11). So a balloon hovers 560 over a tree or a totem exactly as over a building, never 450.
- No minimum clearance and no easing: the climb is linear, so a fast approach to a cliff can still be lower than
  200 over the new ground for a few turns.
- Speed (movement profile 13, the same 110 for boats, profile 12): cruise `+0x4` = 110 units/turn; while the
  driver moves, the vehicle's own speed goes up ×56/32 a turn (from at least 10) to 110, a balloon heading 56/2048
  (10°) or more away from the driver's destination aims at 110/4 = 27 instead; when the driver stops, ×22/32 a turn
  down to 1 (0x466A20).
- **Bobbing, every balloon, every turn, in every state** (the common tail of the vehicle turn, 0x463AC6):
  ```text
  t = class_counter (+0x2E) & 15;  tri = t <= 8 ? t : 16 - t                 ; 0..8..0
  d = tri × 128 / 256 (0, 0, 1, 1, 2, 2, 3, 3, 4, 3, 3, 2, 2, 1, 1, 0)      ; negated when +0x2E bit 0x10 is set
  height += d; every passenger's height += d
  ```
  The steps add up to 28 over 16 turns, then −28: a 32-turn (2.7 s) cycle. Parked, nothing pulls the height back,
  so it swings 28 units peak to peak. Moving, the hover update lands it back on its target each turn (d is never
  more than 4, under the climb rate), so it only shows as target + d, a ±4 wobble.

### States
| State | Kind | Per turn |
|---|---|---|
| 1 | boat parked | movement pass, starts moving (state 3) when its driver (0x466760) moves |
| 2 | balloon parked | same, state 4 |
| 3 | boat moving | 0x463F20 |
| 4 | balloon moving | 0x4641D0 |
| 5 | boat destroyed | sinks or explodes (0x4638E6) |
| 6 | balloon destroyed | rises, then explodes (0x4639C8) |
| 7 | empty, drifting to a resting place | 0x464480 |
| 8 | boat stranded on land | keels over (init 0x464710, per turn 0x4648A0) |
| 9 | caught by a whirlwind: spins, then explodes | 0x4649B0 (whirlwind [player]; the setter is not traced) |

### Life, damage and destruction
`+0x98` is both the hull's health and an abandon timer:
```text
life step (0x463CB0), every turn, every state:
  life -= 1
  life <= 0 (and not +0xC bit 0x100000):
      state 8 → +0x92 |= 0x400000
      boat: state 5;  balloon: state 6
  else if speed (+0x5F) != 0 or anyone aboard (+0x9E):
      life = VEHICLE_LIFE (file 5000)              ; full again every turn

damage_vehicle(vehicle, tribe, amount)  0x466F00:
  skipped when global 0x895DA7 bit 4 is set or the vehicle is of that tribe
  life -= amount
  callers: simple blast 7/1 (0x50B8C8): BLAST_DAMAGE_PERSON (exe 50) per turn of the blast, any vehicle in
           its radius; firewarrior bolt (0x514583): 100 to every enemy vehicle in the impact cell
```
- So damage only sinks an empty, stopped vehicle: a manned or moving one is refilled to the full 5000 every turn,
  and would need 5000 damage between two of its turns (100 blast turns, 50 bolts). No spell writes the vehicle
  states directly (only 0x463CB0 sets 5 and 6); whirlwind and blast reach vehicles through the simple blast.
- An abandoned vehicle (empty and still) is destroyed after 5000 turns: 417 s, about 7 minutes (exe 8000: 667 s).
- Destroyed boat (state 5). Entry (0x463532): everyone aboard is put out at its position (0x4659D0, 0x432520,
  0x402E70, person `+0xC` |= 0x10). Then, by the 8 × 8 land mask of its cell (0x44F980):
  - on water: sinks, height −8 and pitch +8 per turn (pitch up to 398, 70°), deleted (0x4EF180) at height
    −192: 24 turns (2 s) from the sea surface, no explosion;
  - on land: at once a partial explosion (0x407860: the model's faces fly off, smoke), a simple blast 7/1
    (0x50B6F0 with 3, 2, 5, 0x62, 0x8C, 1, 0), sound 0x4D, and the boat is deleted.
- Destroyed balloon (state 6): passengers put out the same way (they fall), then it rises 80 per turn and, at
  height 1024 or more, explodes like a boat on land (sound 0x4C). From 300 that is 10 turns (0.8 s).
- State 9 (a whirlwind's victim, as seen in play): speed 0, passengers put out, a countdown `+0x9A` of 10 (boat) or
  2 (balloon) turns; a boat spins (roll +204, pitch +153 per turn) and its countdown ends early when the ground
  reaches its height; at 0 the same explosion.

### Boarding and driving [exe, player]
```text
board(vehicle, person)  0x4657D0:
  no free seat among the type's seats (table +0x8: boat 5, balloon 2)  →  refused (a hard limit)
  the person plays its boarding animation (table 0x5A6DCE by type, 0x5A6D98 when +0x78 is set), its +0x9F =
    the vehicle; in a balloon its +0x10 bit 0x2000000 (aloft) is set
  seat = the person, +0x9E += 1, +0x9A = 7 (the vehicle waits 7 turns before moving off)
  vehicle tribe (+0x2F) and +0xA1 = the person's tribe (a spy: 0x4DE740, probably its disguise)
  a person of the same group (+0x63) as the vehicle's leader (0x4668B0) within 440 units joins its group
```
- Ownership follows whoever boards: an empty enemy or neutral vehicle becomes yours when one of your people gets
  in [player]; the exe rewrites the tribe on every boarding.
- Anyone can drive: there is no driver type; the vehicle moves when its leading passenger (0x466760) is given a
  move [player].

**Driving: the driver is only a moving/stopped switch [exe].** The driver is the passenger in seat 0 (0x466760
moves a passenger with a live order there). Each turn the vehicle reads the driver's own speed `+0x5F`, but only
tests it against 0:
```text
parked (0x463E80): driver speed != 0 and its boarding wait (+0x9A) over  ->  moving state
moving, driver speed == 0  ->  vehicle speed ×22/32 a turn (1 below 6); parks at the next cell centre once <= 1
moving, driver speed != 0  ->  vehicle speed towards ITS OWN profile speed +0x4 (110, boat and balloon alike):
                               ×56/32 a turn from at least 10; a balloon turned 10° or more off the driver's
                               destination (+0x53) aims at 110 / 4 = 27 (0x466A20); steers to that destination
```
So a passenger's speed never scales the vehicle's. A firewarrior throwing from a balloon (its own speed halved,
"Firewarrior fire") changes nothing unless it was already at 0 or 1; in a boat its speed is set to 0, so only when
that thrower is the driver does the boat take it as "driver stopped" and slow down and park (how soon the
driver's speed comes back after the throw is unverified). Entering any state, a firewarrior aboard whose cached
order kind is 0x15 (auto-attack) also gets speed 0 (0x4D30CC).
- Getting on and off [player]: the person walks under the vehicle or within 1-2 cells of it, then jumps on
  (boat) or the balloon lands on it; getting off is the reverse. A passenger stays selected, and a move order
  given to it moves the vehicle instead. The vehicle's tooltip has the unload button; clicking the ground
  several times also unloads (minor).

### Parking and the shore
Map cells (0x8A03E4, 16 bytes): the low nibble of `+0xC` is the cell's coast shape, read through the table
0x5AA328 (14 bytes per shape: +0 class bit, +1 direction 0-7 or none, +6..+13 an 8 × 8 land mask, one byte per
row):

| Shape | Class | Land in the cell |
|---|---|---|
| 0 | 0x01 | all land |
| 1 | 0x02 | none (open sea) |
| 2-5 | 0x04 | a strip along one side (straight coast) |
| 6-9 | 0x08 | a small corner (water cell by a headland) |
| 10-13 | 0x10 | two sides (water cell in a bay corner) |
| 14-15 | 0x20 | two opposite corners |

```text
moving (states 3, 4), each turn: movement pass, then when the driver has stopped, the vehicle's speed <= 1 and
it stands on a cell centre (x and z & 0x1FF == 0x100):
  boat may park (0x4650D0) when its cell has no flag 0x204, holds no other vehicle, and is
      open sea (shape 1), or a coast cell (shapes 2-15) with cell flag 0x1000000 that is not a bay corner (10-13)
  balloon may park when its cell has no flag 0x204, holds no other vehicle, and, when empty, is not open sea
      (shape 1) and has no cell flag 0x2
  parks: speed 0, the moving sound stops, state 1 / 2;  else 0x466FC0(vehicle, 12) and it goes on
```
- Cell flag 0x1000000 ("boat landing", partly traced): set by `level_land_processing_2` (0x44E2CF) when four of
  the cell's neighbouring points are at height 0, cleared when one of its 8 neighbours has flag 0x200 (a
  building stands there, its id at cell +0x8), and cleared on a boat hut's cells by `init_boat_hut` (0x40B7F0).
  Flag 0x4 of the 0x204 test is not identified.
- An empty vehicle not at a resting place (0x465650: boat on a coast cell, shapes 2-15, without cell flags
  0x100004; balloon anywhere but open sea without 0x100204) goes to state 7 at the next 64-turn check: it picks a
  destination (boat 0x464AE0, balloon 0x4651B0) and moves there at speed 8 for up to 128 turns (or, without one,
  towards a random point 4096 away for 64 turns), parking within 80 units of it at a resting place. Abandoned
  boats drift back to a shore.

### Stranded boat (state 8)
```text
check (0x463CB0), boats only, every 16 turns (+0x2E & 15 == 0) or when "ground moved" (+0xC & 0x2004):
  its cell is all land (shape 0), not +0xC bit 0x100000, not already state 8  →  state 8
entry (0x464710): speed 0; everyone aboard is put off on the ground, each at its cell's centre (or by the
  building there, 0x4044B0); life = 160 + rand(128) turns; roll (+0x6E) = 1 or −1 at random (its side)
per turn (0x4648A0): kept on the ground; while the cell is still all land the roll grows 8 per turn up to 512
  (90°, on its side, 64 turns = 5.3 s); when the cell is water again: back to state 1 (parked)
the life step then counts the 160-287 turns down (13-24 s): state 5 on land, the boat explodes
```
- This is what Raise Land, Land Bridge, Earthquake and the like do to a boat whose cell becomes land; boats on
  coast cells (shapes 2-15) are not stranded.

## Computer players' vehicles [exe]
Traced 2026-12-23 (static). How a computer tribe builds, boards, drives and empties its boats and balloons. The
task queue, the order lock and the "hold in state 14, hand out templates, release" idiom are rev/ai.md "Native
AI" and "Rally, preach and convert at a marker (tasks 25, 11, 2)"; the `ATTACK`/`VEHICLE_PATROL` overview is
rev/ai.md "ATTACK, PUT_PERSON_IN_DT and the vehicle tasks", which this section extends and corrects where noted.
"Claimed" below: a task marks its people with `+0xAF` = slot + 1 (`0x4F2440`, tested by `0x4F2460`) and its
vehicles with `+0xA2` = slot + 1 (`0x4F24C0`, `0x4F24A0`); an unclaimed person (`+0xAF` 0) is the only kind the
"at rest" test (`0x4F25B0`) accepts, and a building or vehicle with `+0xA2` set counts as busy (`0x43D690`).

### The STATE_* bits are the native tasks' own switches
`0x4627F0(tribe, task, extra)`, the gate every native goal calls before queueing task N, first tests `tribe+0x59A`
bit N: the bit a script's `DO STATE_x ON` sets (token 1028 + N). So for N = 0..20 the internal state number IS the
native task number it switches; the "coincidence" was only for the commands with no token (24-28). Confirmed by
the evaluators' own (gate, task) pairs: 0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 11, 13, 15, 16, 17, 18, 19, 20. For the
vehicle states this gives `BUILD_VEHICLE` = task 16, `FETCH_LOST_PEOPLE` = 17, `FETCH_LOST_VEHICLE` = 18,
`FETCH_FAR_VEHICLE` = 19 (the earlier "task 18 patrol" and "task 19 mission readiness" labels are these). After
the bit, a per-task check: task 16 needs no task 16 running and more than 4 of the 10 slots free; 7, 17, 18, 19
need none of their own kind running.

### Building vehicles: STATE_BUILD_VEHICLE (task 16)
Goal evaluator `0x4E5CA0`, one of the 12 goal categories of the slow sweep (template `0x59D878`, position 3):
```text
gate: STATE_BUILD_VEHICLE on, no task 16 running, more than 4 slots free
for each hut kind k of (13 -> boat 1, 14 -> boat 2, 15 -> balloon 3, 16 -> balloon 4)   ; tables 0x5D5518..
  eligible when: the tribe may build hut type k (0x408DD0)
                 it has a finished hut of its class (boat huts 13+14, or balloon huts 15+16; counts +0xB97..)
                 a = INT_ATTR_PEOPLE_PER_BOAT (k 13-14) or _PER_BALLOON (k 15-16), a != 0
                 population (+0x91D) / a >= vehicles it owns of that class (types 1+2, or 3+4; +0xBA7..+0xBAD)
none eligible -> no
k = one eligible kind at random (uniform)
people at rest (0x4F67B0: state flag 0x8, unclaimed, not the shaman) >= the hut type's capacity (4 or 6), else no
hut = the first of the tribe's buildings (list order) of type k that is finished (state 2), not claimed by a
      running task 16, not busy or full (0x43D690) and empty (+0xA6 == 0); none -> no
queue task 16 {hut}
task 16 (0x4C9920):
  0: take the order lock -> 2
  2: n = capacity - occupants - already recruited (at most 100); the n braves (type 2) nearest the hut
     (0x4F8490, mode 1) -> state 14, +0x77 |= 0x8; none found and none before -> abandon;
     full count reached -> 4 (cooldown tribe+0x5B1 = 20); else try again next tick
  4: next tick
  5: hut still ours and not being built: one template, kind 8 (go into a building) at the hut; hand out, release
     -> done; else abandon
```
- What it builds: the hut's own vehicle type (boat for 13/14, balloon for 15/16). The crew then gather wood and
  the hut makes one vehicle ("Vehicle huts: crew and wood trips"); a computer tribe's hut then puts its whole
  crew out, so the hut is empty and eligible again at a later sweep.
- How many: a kind stays eligible while the tribe owns at most population / `PEOPLE_PER_*` vehicles of that class
  (integer division, inclusive), so it stops at population / a + 1. With a = 0 that class is never built.
  `PREF_BOAT_HUTS`/`PREF_BALLOON_HUTS` and the drivers attributes are not read here.
- Only empty huts are crewed, and only by braves; one hut per sweep, one task at a time.

### Vehicle passengers given an order
Every order a passenger starts goes through the order start (`0x432260`), whose aboard branch is what puts AI
riders ashore (and the player's, when it clicks the ground):
```text
person aboard (+0x14 bit 0x80, +0x9F = a live vehicle), starting an order:
  p = a point 768 units (1.5 cells) from it towards the order's target
  p is not plain walkable land (0x518200 != 0: water, coast, building...):
      ok = the vehicle's exit point (0x466190: on a coast cell, the cell centre moved 384 towards the land side)
  p is plain land: ok = a local the code never writes on this path (in practice nonzero; unverified)
  ok: disembark there (0x4659D0, +0x432520, +0x402E70); +0x14 bit 0x80 cleared; the order then runs on foot
  else: it stays aboard; if it is the driver (seat 0) the vehicle follows its order ("Driving")
```
**Correction (2026-12-23, static):** the branch above, and its twin in `order_execute` (0x432620, every 8 turns:
`0x435550`, the same test), need the person's `+0x14` bit 0x80, and nothing sets that bit on a person: its only
writer is the building init (0x403739, buildings whose type flag +0x49 bit 0x80 is set). So a rider is not put
off when an order starts. What does put a rider off:
```text
kind 22 (board) aimed at another vehicle, within 568 of it on both axes: off this one and onto that one (the hop)
kind 23 (0x435550 forced): off at once, at the point 768 towards its target if plain land, else the exit point
kinds 11 and 25 (guard ring, arrive-detach; order flag +0xC bit 0x4), on entering the order (0x432DF0) and
    each run: the vehicle at a resting place (0x465650) with an exit point (0x466F30) -> off there (0x466C80)
the person's last order ends (no next slot, 0x4366B0) while +0x14 bit 0x10000000 is set, or the order's group
    has flag 0x40 without 0x80 and is not kind 22 -> off (0x466C80); the AI's templates (0x435730) have flags 0
the task code's own put-offs (boarding pass 0x4D1D90, ATTACK_BY_BOAT/BALLOON, VEHICLE_PATROL)
a balloon in flight (state 4, 0x4641D0 -> 0x4EB9A0), each turn: the driver's destination (+0x53/+0x55) within
    1040 of the balloon on both axes and his +0x10 bit 0x8000000 clear -> he gets off at his destination point
    (+0x4F); set -> the balloon itself lands or stops there (0x464F90 / 0x464AE0). The bit is set on entering an
    order (0x432DF0) whose kind flag word (+0xA) has bit 0x4000 (move, kind 3; board, kind 22), or, for a
    firewarrior, bit 0x100000 (kinds 3, 19, 21, 28, 29: a firewarrior fights from the vehicle); cleared otherwise
a boat's route (route follower 0x4EADC0, at 0x4EB7D3): when the driver's route reaches its landing waypoint
    (a water-to-land leg), every rider of the driver's group (+0x63) gets off there, unless the driver's +0xC bit
    0x8000000; the riders of other groups get a replan request (+0xC bit 0x80000000)
```
**Measured 2026-12-23** (pop3-rev `docs/cheat.md` "Orders by command injection, guard post ring and give-way, live", a blue balloon with one rider): a move to a land cell
kept the rider aboard driving the balloon there, all over land (so the old rule is wrong); an attack at a place
put him off 1.8 cells short of the target (inside 1040), after which he walked on. The boat route landing is
static only (no player boat in the saves).
Every other order a rider holds makes him the driver instead (0x466760: each vehicle turn, the first seated
person with a live order that is not "board this vehicle", or a shaman in state 38, is swapped into seat 0), and
the vehicle goes where that order goes. Not checked live (unverified).

### Boarding pass (0x4D1D90, shared by ATTACK and VEHICLE_PATROL)
Run every tick of the boarding step with the task's slot and vehicle type:
```text
for each vehicle claimed by the task:
  at a resting place (0x465650):
    riders not claimed by the task: put off at the vehicle's exit point, stand point = that cell (or the door of
        the building on it, 0x4044B0)
    one per free seat: the first person in the tribe's list claimed by the task, not already on a kind-22 order,
        not aboard (and passing 0x4F25E0) or aboard a vehicle the task did not claim -> order kind 22 (go to it
        and board, 0x43BA10)
  elsewhere: no driver -> released (+0xA2 = 0)
             driver: a boat of type 1 -> a move to a point of the route (route planner 0x4F3A70) towards the AI
             home point, else released; other types -> a move to the home point
  full (riders == seats) -> counted
all claimed vehicles full -> done; claimed people left ashore are unclaimed
```
The wait that follows (`0x4D21E0`): a claimed person ashore that is stuck (person state 33 at sub-state 3, or 2
after more than 4 tries, `0x4F39F0`) is unclaimed, its orders wiped, back to its default state, stand point its
own cell; one ashore and not on a kind-22 order sends the task back to the boarding pass. It ends when nobody
claimed is ashore, or when the task's counter (the sum, each tick, of the busy task slots) passes 1800; then the
ones still ashore are unclaimed and the vehicles leave without them.

### ATTACK_BY_BOAT / ATTACK_BY_BALLOON (task 20's vehicle part, 0x4CCEB0)
The call (`0x4E5FD0`) stores in the task: `attack_type` (`+0x26`; forced to 1, boat, when the target is a shaman
who is aboard a vehicle), the vehicle type (`+0x29`: 1 for a boat, 3 for a balloon: the type-1 boat or
type-3 balloon only), `bring_back` (`+0x27`), `m1`'s cell (`+0xE`, `0xFFFF` when -1), and one-shot copies of
three attributes it then resets to 0 in the tribe: `EMPTY_AT_WAYPOINT` (`+0x2A`), `DONT_USE_BOATS` (`+0x67`
bit 0x1) and `DONT_GROUP_AT_DT` (`+0x67` bit 0x2): a script must set them again before every `ATTACK` they apply
to. `RETREAT_VALUE` (`+0x2B`) and `BASE_UNDER_ATTACK_RETREAT` (`+0x2C`) are copied too.
```text
0: seats = the type's seats (boat 5, balloon 2), minus 1 when bring_back (0x4F3AF0 reads +0x27: a seat is kept
   for the pilot); vehicles needed = ceil(num / seats); fewer owned of that exact type -> code 6, dropped
   boat: its type-13 hut's door side must have water 2 cells out, else dropped
2: crew, over the tribe's vehicles of the type at a resting place, unclaimed:
     carrying people (driver at rest): claim it; bring_back: put riders off at the exit point until one is
         left, that one claimed and marked pilot (+0x7F bit 0x1, 0x4F3B10); no bring_back: put every rider off
     empty: claim it; bring_back: the nearest brave (one-person search, flags 4) ordered to board it (kind 22),
         claimed and marked pilot; no bring_back: left empty
   fewer claimed than needed -> code 6, dropped; people wanted = min(num, seats x claimed)
3-9: recruit and gather the force as on land (the same helpers as task 20's states 3-8)
10-12: lock, then the boarding pass and its wait above
13: m1 set: every claimed vehicle's driver gets a move to the next free cell of the 3 x 3 grid round m1
    (0x4CEC10: cells with no vehicle); no free cell -> m1 dropped
14: wait until every claimed vehicle's driver is at rest (state flag 0x8: it stopped), or the counter passes 1800;
    a balloon with EMPTY_AT_WAYPOINT: everyone aboard is put off at its exit point (+0x14 |= 0x2000), the pilot
    excepted when bring_back
15-16: lock; hold the claimed people (the pilots excepted, 0x4F3B00, in a vehicle attack); templates: a move to
    m1 when set, then kind 19 (attack a place) at the target, by type groups (0x4CE0A0); hand out, release
17: each tick, the attack sweep (0x4CE2C0); nobody able to attack -> code 51, done
    retreat when: the kill score reached `damage` (+0x3A, "The attack's damage budget" below), or 32
    re-targets, or attackers left < RETREAT_VALUE% of num, or BASE_UNDER_ATTACK_RETREAT and the base is under
    attack (tribe+0x596 bit 0x4):
    every claimed person, pilots included, gets a move to the AI home point -> code 52, done
18: every claimed vehicle released; code 5 unless one was written
```
- Boarding: the attackers walk to the claimed vehicles and get in (kind 22), one per free seat, the first claimed
  person in list order first. A vehicle not at a resting place is driven home first.
- Landing: none as such. With `m1` the vehicles go to `m1` first; otherwise they move with the force's orders.
  A balloon empties at `m1` only with `EMPTY_AT_WAYPOINT`. Corrected 2026-12-23: riders are not put off as their
  attack orders start; their attack orders make one of them the driver, and they get off near the target: a
  balloon's driver within 1040 of his destination (measured), a boat's driver group at its route's landing
  waypoint, "Vehicle passengers given an order".
- **Measured 2026-12-23, level 18, red's boat attack on blue** (pop3-rev `docs/cheat.md` "An AI boat attack, level
  18", one boat with a pilot): the attackers (two preachers, a spy) boarded one at a time (kind 22), the brave
  pilot already aboard; the pilot's move took the boat across and it parked by the target shore (moving state ->
  parked). The riders' attack orders then started aboard (spy kind 19, preachers kind 17); one of them drove the boat
  on to the shore (2 cells, 14 turns) and all three got off on the same 2 turns, about 2 cells inland, the pilot
  staying aboard. 3 turns later the pilot drove the boat home: that tribe runs `STATE_FETCH_FAR_VEHICLE` (task 19:
  a crewed vehicle resting away from home is driven back), not the attack's retreat. The boat then belonged to the
  target tribe (`+0x2F` = blue, `+0xA1` = red): the disguised spy's tribe, as boarding and driving rewrite the
  owner from the rider (a spy's disguise).
- `bring_back`: one seat per vehicle goes to a pilot (a brave), who stays out of the fight. Only the retreat
  (code 52) sends him and everyone else home; an attack that ends with code 51 leaves him where he is. Without
  `bring_back`, nothing brings the vehicles back: empty ones drift to a resting place ("Parking and the shore").
  A pilot's home move keeps him aboard and makes him the driver, so he drives the vehicle home (static,
  unverified in play).
- Corrects rev/ai.md "ATTACK, PUT_PERSON_IN_DT and the vehicle tasks": `0x4F3AF0` is `bring_back`, not the
  shaman; code 52 is a retreat home (kill score, re-target cap, `RETREAT_VALUE` or base under attack), not a
  regroup.

### The attack's damage budget (task record +0x3A)
Traced 2026-12-23 (static). Not a time: `ATTACK`'s `damage` operand. `ATTACK` (`0x4E5FD0`) queues task 20 through
`set_sub_struct` (`0x462790`) with the target's id, `num` and `damage` as its three parameters, so the record
holds the target at `+0x32`, `num` at `+0x36` (the `RETREAT_VALUE` base) and `damage` at `+0x3A`. The record's
first dword (`+0x00`) is the attack's kill score, set to 0 when the task starts (land `0x4CB55E`, vehicle part
`0x4CCFB1`) and raised from outside the task:
```text
kill credit (0x4F3190(killer, victim)), called when a hit leaves the victim at life <= 0:
    melee hit (0x4A39C0, both ways) and firewarrior shot (0x514410, two sites)
  killer's tribe is computer-controlled (tribe+0xC1F == 1), killer is a person, killer+0xAF = n in 1..9 (claimed
  by the task in slot n - 1):
    that task's record +0x00 += the victim type's kill value (person table 0x5A7060 + 0x1E, stride 0x32):
      wildman 0, brave 1, warrior 2, preacher 2, spy 2, firewarrior 3, shaman 5, Angel of Death 0
check (state 17, land 0x4CC239 and vehicle 0x4CDED8, after each sweep that found attackers):
  damage <= score -> retreat (code 52)
```
- So `damage` counts kills weighted by the victim: 10 is about ten braves or five warriors or two shamans. 999 is
  never reached in practice ("to the death"). Spell kills (the shaman's casts) and building damage add nothing:
  only the two calls above credit the task.
- The test is `<=`, so `damage` 0 retreats at the first check after the attack orders go out (unverified that a
  shipped script passes 0).
- The person table's `+0x1E` byte is also read on a preaching branch (rev/preach.md lists it as untraced there).

### VEHICLE_PATROL (task 27, 0x4CF970)
`VEHICLE_PATROL num m1 m2 m3 m4 BOAT_TYPE|BALLOON_TYPE` (case `0x4923B0`): `num`, the four markers and the type
(`BOAT_TYPE` 1, `BALLOON_TYPE` 3; any other token makes the type the value of `m1`, an oddity) go into task 27,
queued whenever a slot is free: no `STATE_*` gate, no check for one already running.
```text
0: num people; vehicles needed = ceil(num / seats); fewer owned of that exact type -> sub-state 18, which the
   task's dispatch does not handle: it never ends and keeps its slot (unverified whether anything frees it)
2: claim vehicles, over the tribe's vehicles of the type with no other task's claim:
     A: carrying people, every rider claimed by this task or a firewarrior at rest -> claim it and its riders
     B (still short): at a resting place: empty -> claim; driver at rest -> claim, firewarriors at rest aboard
           claimed, every other rider put off at its exit point
        elsewhere, carrying at least num / 2 firewarriors at rest and nobody else -> this vehicle alone, num =
           its riders
   short -> done; else num = min(num, seats x vehicles)
3: lock
4: claimed riders held (state 14); still wanted = num - held: that many firewarriors (type 6) nearest the AI
   home point (0x4F8490, mode 1, flags 0x47), claimed and held; nobody -> done; cooldown 20
5-6: the boarding pass and its wait ("Boarding pass")
7: lock
8: every claimed vehicle's driver (seat 0) held
9: one move template per marker m1, m2, m3, m4 that is not -1, in that order; hand out to everyone held, release
10: claims dropped, done
```
- What it patrols with: firewarriors only, `num` of them, as many vehicles as they fill.
- The 4 markers: one route, driven once, `m1` -> `m2` -> `m3` -> `m4` (slot 0 first, unused markers skipped).
  The orders go to the drivers, so the vehicles carry the firewarriors along; nothing loops back to `m1` or
  queues the task again; a script repeats the call to keep a patrol going (inferred from the scripts' use).
- Corrects rev/ai.md "ATTACK, PUT_PERSON_IN_DT and the vehicle tasks" on the short case: with too few vehicles the
  task does not end, it stays stuck in an unhandled sub-state.

### Vehicle marks and counts shared by tasks 18 and 19
Traced 2026-12-23 (static). Vehicle `+0x92` bits these tasks use: `0x200` "brought home" (set by task 19, cleared
by task 18 on the vehicle it picks, whenever someone boards the vehicle, `0x4657D0`, and when a passenger enters a new
order, `0x432DF0`); `1 << (tribe + 10)`
"task 18 tried this one" and `1 << (tribe + 3)` "task 19 passed on this one", each cleared on every vehicle when
its task ends (`0x4F76A0`, `0x4F7660`).
```text
crewed count (0x4F77E0(tribe, t1, t2), and 0x4F7870 for boats and balloons at once): vehicles of type t1 or t2
    carrying someone (+0x9E > 0) whose driver (+0x7A) is of this tribe and at rest (state flag 0x8)
parked by home (0x4F3B20(tribe, vehicle)): at a resting place (0x465650); a balloon also on plain land with no
    building (cell flags 0x206 clear); and one of the 8 cells round it carries the tribe's settlement-area bit
    (cell +0xF bit 1 << (4 + tribe), rev/orders.md "Disguise: a packed byte, not an order"); its own cell is
    not tested
crew wanted: PREF_BOAT_DRIVERS (attribute 1037) for boats (types 1, 2), PREF_BALLOON_DRIVERS (1038) for balloons
    (types 3, 4); a class is short while its crewed count < the attribute
```

### FETCH_LOST_VEHICLE (task 18, 0x4CA320)
Traced 2026-12-23 (static). Puts someone aboard an empty vehicle left away from home; it does not drive it back
(task 19 does).
```text
queued: goal evaluator 0x4E5F30, slow sweep position 6 (category 7): gate STATE_FETCH_LOST_VEHICLE on and no
    task 18 running (0x4627F0), and a lost vehicle exists; task 18 queued with no parameter
lost vehicle (0x4F9180), the first in the object list that is:
    a vehicle, empty (+0x9E == 0), unclaimed (+0xA2 == 0), no tried mark of this tribe
    owned by this tribe, or by a tribe it is not allied with (neutral and allied ones skipped, 0x4F6800)
    at a resting place but not parked by home (0x4F3B20 false), not the target of a running task 18 (0x4F76E0)
    of a class short of crew, or without the "brought home" mark
3: lost = that vehicle (none -> 10); clear its 0x200 mark; +0x32 = its id -> 4
4: ferry (0x4F9050) = the first vehicle of any type carrying someone, unclaimed, +0xA3 == 0, with a free seat
   (riders < the type's seats), whose driver is of this tribe, at rest and unclaimed (+0xAF == 0); none -> 10;
   ferry and its driver claimed (+0xA2 / +0xAF = slot + 1) -> 5
   (a search record round the home point, radius 2000, 30 tries, class 4 is written first but 0x4F9050 reads
   only the class, tribe and type fields of it)
5: order lock -> 6
6: walker = the person nearest the AI home point (one-person search 0x4F7DC0, any type, flags 0: rev/ai.md
   "Worker selection and building sites"); none -> 10; held (state 14); cooldown 20 -> 2
2: walker gone -> unlock, 3
   dest = the first plain-land point (0x518200 == 0) of up to 16 on a spiral round the lost vehicle (0x49C890,
       from index 8); none -> the vehicle's own cell
   walker can walk to dest (0x421DA0 == 0, below): no ferry used -> 7
   else: ferry kept -> 7; no ferry -> unlock, lost marked tried, 3
7 -> 8
8: templates: with the ferry, kind 22 (board) on the ferry; a water cell within 2 cells of the lost vehicle
   (0x4F2D40): kind 3 (move) there; kind 22 (board) on the lost vehicle; hand out to the walker, release;
   counter = 0 -> 9
9: each tick: walker gone -> the task's vehicle claims dropped (0x4F24D0), lost marked tried, 3
   counter += the number of busy task slots; counter > 600: walker not driving a vehicle -> his orders wiped, his
       default state back, his stand point his cell (or the door of the building on it); either way lost
       marked tried, 3
   walker at rest (state flag 0x8) -> the task's vehicle claims dropped, lost marked tried, 3
10: vehicle and person claims of the slot dropped (0x4F24D0, 0x4F2520), every tried mark cleared, task ends
```
- One task works through the lost vehicles one at a time, each tried once per run, until none is left; success and
  failure are not told apart: either way the vehicle is marked tried and the next one is taken.
- Who goes: a single person, the nearest to the home point whatever its type, not a brave by rule. He ends at
  rest as the lost vehicle's only rider, so its driver; nothing here moves the vehicle.
- The counter is the one the boarding wait uses: about one per turn (each task runs once every k turns with k
  busy slots and adds k; estimate), so the walker gets about 600 turns, 50 s.
- Picked vehicles include an unallied tribe's empty ones: an enemy boat left on a shore can be taken.
- "Can walk there" (`0x421DA0`, traced 2026-12-23): a straight 4-connected staircase of route-search steps from
  the walker's cell to dest (`0x421F30`, each step tested by `0x422020`, rev/people.md "What blocks a half-cell
  step"); 0 when every step passes, else the first blocking code (1 building, 3 not walkable, 4 water, 5 land
  from water). Not a route search: a lost vehicle behind a lake, a building or a cliff counts as out of reach
  even when a way round exists, and then the ferry is used (or, with none, the vehicle is skipped).

**The ferry trip** (traced 2026-12-23, static). The walker's three templates run in turn; the ferry's own
driver gets no order and stays aboard.
```text
1. kind 22 (board, 0x435160) on the ferry: he walks to the ferry's exit point (0x466190, below) and boards
   once within 312 on both axes (a balloon: walks to the balloon itself when it stands on walkable ground,
   boards within its type's radius + 56). The order gives up when the ferry is 10 or more half cells
   (squared half-cell distance 0x450590 >= 100) from the cell it was picked on, or has no free seat (0x4666F0).
2. kind 3 (move) to the water cell next to the lost vehicle, started aboard: it does not put him off (the
   aboard branch of the order start never runs, "Vehicle passengers given an order"). He now holds a live order
   that is not "board this vehicle", so the ferry's seat pass (0x466760, each vehicle turn) swaps him into seat 0:
   he is the driver, and the ferry steers to his destination ("Boarding and driving"). His seat keeps him with
   the ferry, so the move ends when the ferry gets there.
3. kind 22 on the lost vehicle, still aboard the ferry: still a live order for another vehicle, so he stays the
   driver and the ferry steers to this order's destination (the lost boat's exit point, or a lost balloon's own
   position). Within 568 of the lost vehicle on both axes, the hop: he gets off the ferry (at the point 768 from
   him towards the lost vehicle when that is plain land, else at the ferry's exit point; stand point set there)
   and boards the lost vehicle on the same turn. The order is done once he is aboard it.
```
- So the ferry does carry him: he drives it, not its crew. After the hop the ferry's driver is back in seat 0
  (seat compaction, 0x4668B0) with no order, so the ferry parks where it is ("Parking and the shore"); task 18
  drops its claim when it next ends a vehicle (states 9-10).
- A lost boat's exit point is on the land beside it, so the ferry heads for the shore by the lost boat; the hop
  normally comes as it closes in, at 568 per axis.
- If the ferry is moved 10 half cells before he reaches it, step 1 ends without boarding; steps 2 and 3 then run on
  foot and fail, and the task's 600-turn wait ends it.

**The exit point** (`0x466190(vehicle) -> found, point`, traced 2026-12-23): on a coast cell (terrain record
`0x5AA328` bits 0x3C), the cell centre moved 384 along x, z or both towards the land side the record names (one of
8 directions); elsewhere, the point 512 (boat) or 1024 (balloon) ahead along the vehicle's heading (+0x26).
Not plain walkable land (0x518200 mode 1) -> the 7 other eighth turns round the vehicle are tried in order,
each 768 (boat) or 1024 (balloon) out; the first walkable one wins. None -> not found, the point is the
vehicle's own position. So it fails only out in open water.

### FETCH_FAR_VEHICLE (task 19, 0x4CAAC0)
Traced 2026-12-23 (static; corrects rev/ai.md "ATTACK, PUT_PERSON_IN_DT and the vehicle tasks" on task 19: its
counts are against `PREF_*_DRIVERS`, not a difficulty value, and it drives vehicles home and empties surplus
ones, it does not load troops for a mission).
```text
far vehicle (0x4F92B0, and the same walk inline): in the tribe's person list order, a person aboard (+0x9F) and at
    rest who is his vehicle's driver (+0x7A); the vehicle carries someone, +0xA3 == 0, unclaimed, no "brought
    home" mark, and is not parked by home (0x4F3B20 false)
queued: goal evaluator 0x4E5F80, slow sweep position 7 (category 8): gate STATE_FETCH_FAR_VEHICLE on and no task
    19 running, a far vehicle exists -> task 19 from sub-state 0
    and every 16 turns ((tribe x 2 + turn + 3) & 15 == 0, process_tribe_2 0x4619AC): same gate, a free slot, the
    first far vehicle -> task 19 at sub-state 3 with it (+0x16)
0 -> 2
2: +0x16 = a far vehicle (0x4F92B0); none -> 12; else -> 3
3: vehicle gone -> 2
   boat (types 1, 2): driver gone -> 2
     at a resting place, or no route home: target = 3 cells out of the door side of the tribe's first boat hut
         (type 13; facing +0x26 / 512 -> 0..3), pushed out one cell at a time, at most 2 more, while the next
         cell is water; no boat hut: target = the AI home point (0x4F6020) -> 4
     else route from the driver to the AI home point (0x4F3A70): target = one of its waypoints (unverified which)
         crewed boats > PREF_BOAT_DRIVERS: target = the AI home point
         else also a water cell within 2 cells of it (0x4F2D40), kept as a second point
         -> 4
       no usable waypoint: vehicle marked "brought home" and "passed on" -> 8
   balloon (types 3, 4): empty it at home = crewed balloons > PREF_BALLOON_DRIVERS
     target = the first vehicle-free cell of the 3 x 3 grid round the AI home point (0x4CEC10; none: the point)
     within 10 cells of the target (squared distance <= 0x1900000) and parked by home: marked "brought home" and
         "passed on" -> 8
     else -> 4
4: order lock -> 5
5: vehicle gone -> 2; driver at rest: held (state 14), cooldown 20 -> 6; else vehicle marked "passed on" -> 2
6 -> 7
7: templates: kind 3 (move) to the water point if any, kind 3 (move) to the target, and when emptying at home
   kind 23 (get off towards a point, 0x435550) at the AI home point; hand out to the driver, release;
   a boat is marked "brought home" (a balloon is not); -> 12
8 (vehicle at home, carrying someone): crewed vehicles of its class <= PREF_*_DRIVERS -> 2
   else take the order lock (wait for it), cooldown 20 -> 9
9: everyone aboard (seats from +0x7A, the driver included) held -> 10 -> 11
11: kind 23 at the AI home point (everyone gets off towards home); hand out, release -> 2
12: every "passed on" mark cleared, task ends
```
- What it does: a crewed boat or balloon sitting idle away from the base is driven back, one per task run: a boat
  to its hut's launch water (or along its route home), a balloon to a free cell next to the home point. A
  vehicle of a class with more crews than `PREF_*_DRIVERS` is emptied at home instead (a balloon on arrival,
  a boat with nowhere to go at once), its riders getting off towards the home point.
- `PREF_BOAT_DRIVERS`/`PREF_BALLOON_DRIVERS` (0 when the script never sets them, rev/ai.md "Level 1, live") are
  how many crewed vehicles of each class the tribe keeps manned; task 18 uses them too, to prefer the short
  class.
- Tasks 18 and 19 chain: 18 puts a walker aboard a lost vehicle, who then sits at rest as its driver away from
  home, which is what 19 looks for.

### Open
- The vehicle filter's `+0xA3` byte.
- The vehicle filter's `+0xA3` byte is still open (above). AI riders on an attack: measured for a balloon (one rider)
  and for red's boat attack on level 18 (below).
- Task 19's boat waypoint: which route point (`0x4F3A70`'s route record, flag bit 0x1, waypoint list) it takes.
