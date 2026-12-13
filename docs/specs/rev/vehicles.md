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
idle crew mill about: walk out, go to a random point at the type's radius, stand 16-47 turns, repeat
trip: find wood near the hut -> walk -> chop / pick up 100 -> walk back -> 8-turn wait -> dump the load
```
- Vehicle huts have no door queue or door pull (building flag 0x20 is clear for types 13-16): crew only arrive
  when ordered in.
- Shaman casting from a vehicle: every spell except Land Bridge (refused, plus advisor message 0x261 in a balloon);
  nothing while she is still climbing aboard (+0x10 bit 0x400, until the seat animation's countdown reaches 3). In
  a vehicle she does not walk to the target, she waits for it to come in range, and skips her own cast pose.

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
