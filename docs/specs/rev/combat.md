# Combat

Part of the original engine analysis ([index](README.md)).

## Combat [exe]
- Internal controller units (class 10):

| Type | Role |
|---|---|
| 10/8, 10/9 | fight, pre-fight ("Starting a melee", "Pre-fight (per turn 0x518630...)") |
| 10/1, 10/6 | formations (`process_formation_unit`, `add_unit_to_formation`) |
| 10/0xA | order kind 11's own "melee ring" companion object (`0x519F10`, person sub-state `+0xa9` 0-3: fresh/walking to slot/holding slot/performing a move) - confirmed this is a THIRD combat-adjacent controller, distinct from fight (10/8) and pre-fight (10/9); it is the class-10 member of `guard_control_units` below: the per-turn pass that builds that list takes a controller only when its type is 0xA, and formations (10/6) go to another list. Its only allocators are reached for order kind 11, so it is also the ring of a guard post ([orders.md](orders.md) "Guard posts (the camp fire)") |
| guard_control_units (0x890360) | **Started this session, chasing "guard between markers"**: a genuinely Ghidra-named global list (`backup/backup.xml`, `SYMBOL ADDRESS="00890360" NAME="guard_control_units"`), walked by the main turn loop right after `fight_units`/`pre_fight_units` (same cluster, ~0x4EC7F0-0x4ED340) via a per-CLASS dispatch (byte table `0x4ECA80`, jump table `0x4ECA6C`): class 2 (building) → the ordinary building per-turn function (`unit_processing_class_2_bldg`/0x403280, already documented); classes 3/4/5/6/9 → no-op (skipped); class 7 (effect) → `0x478EE0` (unread); class 8 (shot) → `0x4BBF30` (unread); class 10 (controller) → `unit_processing_class_10_internal_2`/0x5028B0 (Ghidra's own name). **That class-10 handler dispatches by controller TYPE 6 vs. not-6** - i.e. it reads as acting on FORMATION controllers specifically (type 6 is the already-documented formation type, "Formations"), calling `0x51EAB0` (type 6) or `0x51F470` (otherwise), both unread - NOT a dedicated "guard post" controller type of its own. So `guard_control_units` looks like a mixed bag of objects needing a periodic "still being guarded/watched" re-check (buildings, effects, shots, and formation controllers) rather than a single dedicated guard-coordinator object. **Resolved, a later session: this list is NOT the movement/patrol mechanism at all.** The actual "patrol/guard between markers" movement is `0x4BA9B0` (see its own `functions.tsv` row and "Command groups" above) - the confirmed "patrol points, up to 8" implementation (shortcuts.md), which fills multiple secondary command-group slots with kind-6/kind-0xB waypoints that `order_advance`'s existing round-robin logic then cycles through. `guard_control_units`/`0x51EAB0`/`0x51F470` is a SEPARATE, parallel concern - periodically checking for a nearby enemy to react to while guarding/patrolling - not yet traced to completion (still open: `0x51EAB0`/`0x51F470`'s own bodies past the enemy-scan preamble, and what inserts an object into this list). **The AI script's own `GUARD_AT_MARKER`/`SET_MARKER_ENTRY` opcodes' exact call path is now confirmed, a later session**: they enqueue their own task-24 instance directly, not `0x4BA9B0` and not this list - see "PopScript's marker/guard commands, confirmed as task 24" below. **The patrol-point mechanism itself is now fully traced and written up address-free in `docs/specs/units.md` ("Patrol orders") - see `0x4BA9B0`'s own `functions.tsv` row for the full exe-level trace this was built from.** |
| 10/4, 10/0xC | spirit-rise controller (type 0xC created by the universal death handler, `0x4D5CF0`/person state 3, for ANY death, not preacher-specific - corrects this row's previous "from the preachee's own state 3... Preacher conversion" framing, see that section); type 4's own creation site not found |
| 10/0x13 | building-sinking stand-in, created by the foundation check's flooding destroy path ("Building sinking (flooded destruction)") |

- **Preacher conversion (person state 23) creates no class-10 controller at all** - unlike every row above, it is
  pure person-state bookkeeping on the candidate and striker themselves, see "Preacher conversion".

- Per person type, the constants hold `LIFE_`, `FIGHT_DAMAGE_`, `CONV_`, `SW_BLAST_DAMAGE_` and the tower detection
  radius (see "Constant table").
- A melee is two controllers in sequence. A **pre-fight** (10/9) pairs one attacker with one target: the attacker
  runs up, kicks the target away without damage, runs up again, then the pre-fight turns into a **fight** (10/8).
  A fight holds up to 6 people in a ring and is where all the health is lost. People in a pre-fight are in person
  state 29 (0x1D), in a fight in state 25 (0x19); both link to their controller by `+0x9D`.
- Firewarriors (type 6, person-type flag `+0x30` bit 0x40) never join an existing fight, and their own attack
  order uses its own approach sub-states (10, 11) instead of 2, 3 (0x51BC2E), presumably to throw fire from a
  distance (not traced). But a firewarrior attacked by someone else goes through the pre-fight and fights in melee
  like anyone, at half speed (its draw class plays 2 turns per frame: 14-turn moves and hits) [measured].

### Auto-attack: people who see an enemy (0x4D4690) [exe]
Every person runs this check in its per-turn update; it decides who starts an attack on its own.
```text
rhythm: when class_counter & mask == 0 (person table +0x2F: 3 → every 4 turns; preacher 1 → every 2)
skipped: busy (0x4D44E0: in a vehicle or building unless a firewarrior, a state with flag 0x40 in 0x5A6F79,
  i.e. 2, 3, 5, 6, 9, 11, 14-16, 20, 22-29 (fight 25, pre-fight 29, panic/scorched-by-a-blast 26 - see "Panic"
  above), 31, 36-42, 44; and some orders)
radius in cells (0x51FF60): resolves the person's active command group first (below, "Command groups"); when
  there is none, or its flag byte +0x1 bit 0x20 is set, falls through to the "no order" row
  no order being carried out (state not 10), or no active group, or group flag 0x20 set: person table +0x18
  carrying out an order (state 10): per order kind, byte +3 of its 22-byte record in table 0x5A7DC0 (stride 22,
    corrects an earlier "stride 11" here - confirmed from 0x51FF60's own index arithmetic; values below read
    from the exe at 0x5A7DC3 + kind*22, the address 0x51FFCC uses, by two separate reads 2026-12-15, replacing
    an earlier table here that disagreed with the bytes):
    0 (or 4, not handled) → no scan at all: kinds 0-2, 36-38, 39 (byte 4)
    1 → +0x18 (full sight): kinds 11, 16-18, 21, 25, 30-32
    2 → +0x19 (sight at work): kinds 3-10, 12-15, 19-20, 22-24, 26, 28-29, 34
    3 → +0x19 + 2: kinds 27, 33, 35
  firewarrior: the same, × ALT_BAND_<b>_SUPER_INCR % by height, + 4 in a drum tower, then made odd
by type: preacher → its own scan (0x51E7B0, conversion); firewarrior → its own scan when reloaded (0x51E9A0);
  shaman → no melee scan ever; 0x51E7B0's first scan only, and only while her current order (cached +0xA7) is
  kind 4, 19 or 28 (below); ghosts → 0x51E6F0 (from their own cell, half the radius; only another ghost
  or a shaman is a candidate, 0x51EE10); everyone else → the melee scan below
melee scan (0x51E5E0): r = radius rounded down to even; the square of (r + 1) × (r + 1) cells centred on its
  cell, row by row from a corner (0x51EAB0); the first match wins, not the nearest:
    an enemy person (not allied: the looker's own relation mask, `0x9608B6[looker] & (1 << its tribe)`, so a
      one-sided alliance spares only the side that declared it; no tribe (0xFF) counts as allied; alive, visible: not invisible +0x10 bit 0x1000, not inside anything, not
      already in a fight other than a pre-fight, not in state 23, not of an excluded state) → 2
    in a state with flag 0x8 (1, 13, 17-19, 21, 30, 57, 58) and outside, also: a fight controller to join → 1,
      an enemy building on a cell → 3
  a match → the person gives itself an order of kind 0x15 (attack around that cell, 0x438730), then the attack
  order runs as in "Starting a melee"
```
A firewarrior's own scan (0x51F470) can also give an order of kind 0x22 (34), for something found through the cell's
building slot; `order_execute` has no entry for that kind, so it does nothing.

Order kinds come in pairs: an odd kind with a sprite (`hfx0-0.dat` index at record +6) and the even kind after it.
Our guess (not traced): the odd kind is going to the order's place, the even one doing it; the text below reads the
kinds that way. The sprites hint at some kinds, but they are not drawn over people: in the game, a person who
spots an enemy (kind 21) shows no icon [observed]; where the game shows them is open. Sprites: 1 and 21 123 (an
arrow over a figure), 3 131, 5 and 7 139/147 (helmets), 11 163 (a hand over a bowl),
13 171 (a book), 15 179 (a robed figure), 17 187 (logs), 19 195 (a house frame), 23, 37 and 41 211 (two swords),
31 243 "DISGUISE", 33 251 "PREACH", 35 115 (a helmet rim), 39 259 "PORTAL", 43 267 "IN". With the byte table
above (corrected 2026-12-15; the earlier reading here said a person walking under an order never scans), a person
on most orders, the move (3) and the attacks (19, 28) included, checks its sight-at-work square (its own cell
for most types); kinds 11 (melee ring), 16-18, 21 (self-issued attack), 25 and 30-32 keep the full sight; 27, 33
and 35 get sight at work + 2; kinds 0-2 and 36-39 never scan. All of this only with the group flag 0x20 clear:
self-issued attacks pass 0x20 (so full sight), the AI's templates pass 0, and a player's order never has it: the
order templates have two writers, the AI's (0x435730, flags 0) and the player's staged orders (0x444F60), whose
flags byte is only 0x40 (the command's bit 0x4) and 0x80 (an order that does not replace), never 0x20
(0x445042-0x445052). So a player's order uses the per-kind byte above.

**The shaman's own look** (0x4D479E, traced 2026-12-15). She never runs the melee scan. On her rhythm (every 4
turns), not busy, radius non-zero, global 0x895DA7 bit 0x2 clear, not a ghost:
```text
her current order kind (cached +0xA7) is 4, 19 (attack a place) or 28 (attack this person) -> 0x51E7B0
any other order (move 3, self-issued attack 21, casting, guarding, idle)              -> no look at all
0x51E7B0 for her: mode B (seat listeners, building visits) needs type 4, so only mode A, 0x51F030:
  r = 0x51FF60 rounded down to even; the (r + 1) x (r + 1) square round her cell, row by row, first match wins
  match: a class-1 person of type 4 (preacher) or 7 (shaman), not in a fight (+0x9D == 0), not +0xC bit
    0x800000, its state without flag 0x4 (0x5A6F7A), alive, visible (+0xC bit 0x10000 clear), of another tribe
    and not allied, no disguise match either way (0x4DE7B0), +0x11 bit 0x10 clear, not claimed (+0x9F == 0)
  found: kind 21 at her own cell, radius r, flag 0x20, as her primary group (her attack order is released),
    +0xC |= 0x10, ghost-double hand-off 0x520480; kind 21 then runs "Starting a melee" round that cell
```
- She never preaches, seats listeners or rolls a conversion, and ignores ordinary enemies with this look: it is a
  switch to a free enemy priest while she attacks.
- Radius: her sight 3, sight at work 1; kinds 4, 19 and 28 have byte +3 = 2. Group flag 0x20 clear (the AI's
  templates): r = 1 → 0, her own cell only; flag set: r = 3 → 2, a 3 × 3-cell square. A player's order has the flag clear (above), so
  a player's shaman sent to attack looks only at her own cell.
- Kind 4's issuer was not found (handler 0x433800; no literal `order_set` or template with kind 4), so in practice
  kinds 19 and 28 (unverified).
- Measured 2026-12-23 [measured] (pop3-rev `docs/cheat.md` "Hut with 3 people inside, live", `priest_look_*.log`):
  the player's shaman sent at an empty enemy hut (kind 19) hacked it from its walk-in point (step 23/46), and
  an enemy shaman was dropped on her cell. She switched to it (kind 21, a challenge, then a duel), but only 48
  turns later: while she hacks (step 46, `+0xA8` 0x2E) the may-scan gate refuses her (kind 19 at sub-state 3 with
  `+0xA8` 0x2E or 0x35, "Auto-attack"), so she looks only in the 1-2 turns she walks between hacking spots (step
  23) on a turn of her 4-turn phase. The ordinary-enemy half was not isolated (that enemy's own look starts the
  fight anyway); it rests on the traced type test.

| Type | +0x18 (no order) | Melee square | +0x19 (some orders) |
|---|---|---|---|
| wild | 0 | never | 0 |
| brave | 5 | 5 × 5 cells (2 each side) | 1 (1 × 1: its own cell) |
| warrior | 5 | 5 × 5 cells | 1 |
| preacher | 3 | (conversion scan) | 1 |
| spy | 0 | never | 0 |
| firewarrior | 11 | (fire scan: 9.2-17.2 cells by height, see "Firewarrior fire") | 5 |
| shaman | 3 | never (priest look on attack orders only, above) | 1 |
| angel of death | 7 | 7 × 7 cells (3 each side) | 7 |

- Not named constants: `constant.dat` cannot change them. The `<TYPE>_DT_RADIUS` constants (person table +0x22)
  are read only by drum-tower code (0x40B450, 0x40BD20 - see "Watchtower sentry scan and alarm" below), not by
  this scan.
- A preacher attacker only targets preachers and shamans (0x51EC80), angels of death are never targeted by the
  melee scan, and spies and wildmen never scan.

### Starting a melee (the attack-order handler, 0x51A2A0)
```text
attacker within reach of the target (0x439850(person, 224)):
  target already in a fight (+0x9D is a 10/8)  → join it (below)
  target already in a pre-fight (10/9)         → attacker sub-state 8 (not traced further)
  else                                         → new pre-fight(attacker, target, mode)
mode 0: both in the open
mode 1: the attacker stands in an enemy building's middle (not as an occupant) and pulls one occupant out
    (0x407490)
mode 2: the target is at its building (target +0x72 is the building on its cell) - a slower lead-in to the
    SAME pull-out-and-throw mode 1 reaches directly, see "Pre-fight" below (which caller uses which mode: open)
```
Both people take state 29 (their previous state saved in `+0x7D`); the pre-fight keeps the attacker (`+0x6A`),
the target (`+0x6C`), their tribes (`+0x6E`, `+0x6F`) and, for modes 1-2, the building (`+0x68`). A pre-fight or
a fight involving the player's tribe sets 0x89D167 = 2 (probably the fight music or alert, unverified), and
0x431EA0 is called on every new controller (an alert to both tribes, confirmed this session, body not read).

**Creation, traced this session (`start_pre_fight`, 0x51E150, and `start_fight`, 0x51DE60):** both are class
10 (`alloc_unit`), tribe 255 (no owner) - pre-fight type 9, fight type 8 - and both are created, and every
precondition/position checked, off the **target**, never the attacker: `start_pre_fight` bails if the target
already has a controller (its own `+0x9D`) and spawns at the *target's* position; `start_fight` (called from
pre-fight's own sub-state 8, after pre_fight_turn clears both participants' `+0x9D` back to 0) does the same -
bails if the target still has one, spawns at the *target's* position, and the target becomes the fight's
initial **centre person** (`+0x6C`) and ring slot 0 (`+0x70`), with the attacker as slot 1 (`+0x72`) - not the
other way around, despite "attacker" being named first in both function signatures. Both participants get the
new controller's own id written into their `+0x9D` right away (the field every other check in this system reads
to mean "my current combat controller"). Fight additionally starts `+0x68` (its member count) at exactly 2,
rolls a random ring angle (0-359°) into `+0x26`, and immediately runs `0x519D10` once (the "move to suitable
ground" check, confirming it really does run "on creation" as the Fight section below already said) before the
alert call. A person can be checked/reused by neither of these two until it already has an opponent *resolved*
to nothing (`+0x9D == 0`) - there is no separate "is anyone else already about to start a pre-fight with this
target" lock beyond that field itself.

**Joining an existing fight** (`fight_pick_slot`/`fight_join`, 0x51DCC0/0x51DDC0, traced this session - reached
from 0x51A2A0 when a unit's own target already resolves to a type-8 fight): fails outright if the joiner's
tribe is neither of the fight's own two, or if a per-unit-type table (0x5A7090 bit 0x40) marks that type as
unable to melee at all. Otherwise prefers an **empty** ring slot; failing that (the joiner's own tribe already
holds all 3 of its allowed slots - **the ring is capped at 3 per side even though the array holds 6**), it can
**bump an existing same-tribe occupant** whose own unit type ranks lower on a per-type priority table (0x5A7077)
than the joiner's - the bumped unit is ejected (0x4A3920) rather than the count (`+0x68`) changing; the count
only grows on a genuine new addition. Either way the joiner takes state 25, its id goes into the chosen slot,
and the fight's own id goes into its `+0x9D`.

**A challenge is not special-cased from a melee for a third party, settling TODO.md's open "does an idle looker
hold off a challenge target" question**: the auto-attack proximity scan's own candidate filter (`0x51EAB0`,
checked against the per-STATE behaviour-flags table at `0x5A6F79`, 5 bytes/state) excludes a handful of specific
states from being scanned as a target at all (dead/dying, mid-conversion, grabbed by an Angel of Death, on fire,
lightning-carbonized, and a few others) - states 25 (fight) and 29 (pre-fight/challenge) are both absent from
that exclusion list (corrected 2026-12-08: the filter still separates them, a person in a fight is no candidate,
its fight controller is; see "Pre-fight waits, settling and juggling"). And the proximity scan that feeds it is
confirmed to run for
every person every eligible tick regardless of that person's current order - it is not gated on being idle
either. So a third unit's self-issued auto-attack (kind 21) can pick a person who is already mid-challenge
exactly as readily as one already in a full melee, whether the looker is itself idle or busy; `0x51A2A0` (above)
then handles either outcome symmetrically ("target already in a fight -> join it", "target already in a
pre-fight -> attacker sub-state 8"). Corrected 2026-12-08: sub-state 8 is a wait beside the duel (up to 8 turns,
then a rescan), and a challenge is never escalated by a third party ("Pre-fight waits, settling and juggling").

### Pre-fight (per turn 0x518630; person sub-state `+0x2D`, timer `+0x70`)
```text
ends (both freed, +0x9D = 0) when a person is gone, both are of one tribe, a person leaves state 29,
or the attacker's approach timer runs out
mode 0: attacker sub 5, target sub 4
4 target stands: stops, faces the attacker (a held look-at angle, `+0x57`, separate from the person's own
    movement facing `+0x26` - it keeps looking at the attacker even if something else turns its body), idle (6);
    while idle, 1 chance in 8 per turn of a taunt (48, 49 or 50 at random); waits as long as the pre-fight lasts
5 attacker runs: walks (anim 5, 9 carrying wood; walking speed + rand(speed / 4)), 40-turn timer (3.3 s)
    reached when |dx| < 315 and |dz| < 315 (0.6 cell) and the target is in sub 4 → attacker sub 6
6 attacker kicks: speed 0, anim 15 (shaman 57), faces the target; 6 turns (shaman 4)
    2 turns before the end (turn 4 of 6): target sub 7; at the end: sound 13, attacker sub 8
7 target kicked away, at once: velocity 100 + rand(100) units per turn at (heading to the attacker) + 120°..240°
    (+0x2AB + rand(0x2AA) of 2048: away from the kicker, ±60°); no damage; anim 16 (one tilted frame; a shaman
    stays idle, 53) for the first 2 turns of the flight; stopped (+0xE bit 0x8 clear - the same BLOWN flag
    as Fight's own stance 7 below, i.e. this kick is airborne via the universal push physics too, not a
    ground slide) → sub 4
8 attacker runs again (as 5, a new 40-turn timer); reached and the target in sub 4 → the fight starts:
    a fight 10/8 at the target's place, both in state 25, placed by 0x519D10 (below)
global flag 0x89D17C bit 0x40: no kick, reaching the target starts the fight - traced this session to its
    source, a level/script option (set from a token read at 0x48E3D5: token 0x3FF sets it, 0x3FE clears it,
    nowhere else writes it), not a debug/cheat switch; the same flag also suppresses the ordinary knockback
    variant of Melee's own Reeling (see "Fight" below), so it reads as a single "no pushing in combat" option
mode 1 (pulled out of a building): both sub 3; the target is thrown out of the door (0x4044B0, 0x404420):
    speed 100, ×12/16 per turn while ≥ 40 (floor 30), from the door outwards; after 6 turns or on landing
    → target sub 4, attacker sub 5 (then as mode 0). Measured instead ("Attacking a building", blind
    occupants): a steady ~130 units a turn for 17-19 turns, ~4.7 cells from the walk-in point (unexplained)
mode 2: both sub 1: wait up to 100 turns (8.3 s) for 0x439030, then sub 2: walk to the building door, up to
    100 turns; both in sub 2 → sub 3 as mode 1                                   (meaning unverified)
```
So the opening kick exists: a knockback without damage, once per pair, before the first exchange. Nobody is
gathered: a pre-fight is always one attacker and one target.

### Fight (per turn 0x518FB0)
Controller fields: count `+0x68` (≤ 6, exactly 2 at creation), the two tribes `+0x69` (the original target's)
/ `+0x6A` (the original attacker's), winner tribe `+0x6B`, the centre person `+0x6C` (the target at creation,
traced this session - see "Starting a melee" above), the 6 people `+0x70` (u16 ids, slot 0 = the target, slot 1
= the attacker at creation), ring angle `+0x26`. A person's opponent is in its `+0x72`.
```text
every turn:
  drop a person who is gone, not linked any more, dead, in a state without flag 0x10 (state table 0x5A6F79),
    or more than 2048 units (4 cells) from the controller
  fewer than 2 people, or one tribe left → the fight ends: everyone freed, the remaining tribe wins
    (stats[winner][0] += 1, per-tribe counters at 0x969DC6)
  centre = the person alone on its side (0x5199F0); the controller moves onto it, the ring angle turns 180°
  every 32 turns, 1 chance in 2: ring angle ± (113 + rand(341)) of 2048 (20°-80°): the ring turns
  every 32 turns (and on creation): unsuitable ground under the controller (0x51E4B0, below) → move it to the nearest
    suitable cell (spiral search, 0x49A2F0); on a building cell → to its door
slots (0x51E3D0): the centre at the controller, the others on a circle of radius 180 units (0.35 cell):
  2 people: one slot at the ring angle; 3: angle, angle + 90°; 4: angle, +120°, +240°; 5th and 6th: the centre
per person (state 25):
  0 walk to its slot; within 12 units → 1
  1 ready: faces the controller (ring people); r = rand & 15
    opponent: the centre picks a random ring person, a ring person picks the centre
    opponent ready (state 25, sub 1):
      shaman:  r ≤ 6 → move 2, else move 4
      others:  r ≤ 4 → move 2, r ≤ 13 → move 4, else move 3
    opponent busy, r ≤ 3, opponent within 360 units of its slot:
      opponent in state 25 and more than 2 people → move 4 (r even) or 3 (r odd)
      opponent not in state 25 → move 4
    away from its slot → 0
  2, 3, 4 attack: speed 0, anim 15 / 13 / 25 for 6 / 7 / 7 turns (shaman: 57 / 57 / 69, 4 / 4 / 5 turns);
    both turn to face each other
    first turn: hit(target, self, one_sided = (move == 4))
    a ready target reacts: sub 5 if the move is 2 and the target is not a shaman (and flag 0x40 clear), else 6
    at the end: sound 13 (moves 2, 4) or 14 (move 3; a warrior's move 3: 0x27 against a warrior, else 0x2B
      and 0x32 on the target); → 0
  5 hit and knocked: anim 14 for 4 turns (cut short), → 7
  6 hit: anim 14 for its 7 turns (a shaman: idle 53, 7 turns), → 0
  7 knocked back: velocity 35 + rand(70) units per turn backwards; after 2 turns walks (anim 5, 9 when
    carrying wood); on landing → 0 - genuinely airborne, not a ground slide: this stance sets the SAME
    BLOWN flag (+0xC bit 0x80000, cheat.md/person_states.tsv row 19) Blast's own push uses, via the SAME
    push-velocity primitive (0x4E93F0), and only resumes once the universal physics step clears BLOWN on
    landing - confirmed at the exe level (resolves open-populous combat.md's own "[guess: ours does not
    slide on the ground]"/"ground sliding instead of SHOVE_LIFT" doubt: there is no ground-slide variant,
    it is a true lift-and-land knockback like Blast's)
hit(target, attacker, one_sided):                                                (0x4A39C0)
  strength(p) = max(32, FIGHT_DAMAGE_<p> × life / max_life), × BLOODLUST_DAMAGE_X when bloodlusted
  target.life -= strength(attacker)
  unless one_sided: attacker.life -= strength(target)                  (both hit at once)
  each one at life ≤ 0 dies (0x4F3190, killer = the other); stats[its tribe][1] += 1
join(person, fight)                                                    (0x51DDC0, 0x51DCC0)
  only a person of one of the fight's two tribes, never a firewarrior
  its tribe already has 3 or more there → replaces one of its own tribe with a lower rank
    (person table +0x17: brave, preacher, spy 1; warrior, shaman 2; firewarrior 3)
  else the first free slot; state 25
  then split (0x51DF90): both tribes with 2 or more people → the last of each leaves for a new 1-to-1 fight
    at the same place
```
- **Suitable ground for a fight** (0x51E4B0, traced 2026-12-24): the cell has none of the flags 0x206 (building,
  0x4, 0x2) and is not a shore cell (coast bits 0x3C); when the caller asks, no other fight's controller stands on
  it; and the 4 points 180 units out at the ring angle and every 90° from it are all walkable (0x5178D0 = 0).
- **Witnessing and joining a fight**: there is no free-standing "anyone within some fixed reach joins"
  rule - all six call sites of `join` are inside the attack/pre-fight/fight code itself. A person only notices a
  fight on its own **auto-attack scan rhythm** (the melee scan's "a fight controller to join" match category,
  flag 0x8 on the matched unit's state - re-derived this session, unchanged: states 1, 13, 17-19, 21, 30, 57, 58),
  which only runs while that person has no order, or an order whose kind is not in the no-scan bucket
  ("Auto-attack"); once a person is itself mid-attack (kinds 19/21, both no-scan) it stops scanning and only
  joins if its *own* target happens to already be the one fighting. What flag 0x8 itself means is still open:
  neither state 25 (fight) nor 29 (pre-fight) carries it, and several of its state numbers are reused with
  unrelated meaning by other unit classes, so it may be a loosely-reused generic table rather than a
  purpose-built "in combat" flag.
- **Melee ring order (kind 11, 0x519F10)**: a per-fighter order kind, traced this session, that is a close
  numeric match to the per-person state-25 machine just above - same shape (walk to a slot, then hold it, then
  a scripted move), and the EXACT SAME 12-unit arrival threshold for "reached my slot" - but tracked through a
  different pair of fields (the order's own sub-state byte +0xA9, not the person's state/sub-state +0x2C/+0x2D)
  and a different companion object: sub-state 0 (fresh) calls the SAME attack-order handler (0x51A2A0) kinds
  19/21 use, then (success) moves to 1; sub-state 1 walks to the unit's own +0x4F/+0x51 position (within 12
  units -> 2); sub-state 2 holds that position, facing around a shared companion object (allocated once per
  order group, class 10 **type 0xA** - not the documented pre-fight (10/9) or fight (10/8), a third,
  not-yet-cross-referenced controller type) and drifting back to sub-state 1 if it strays too far from a
  radius stored on that companion object (+0x72); sub-state 3 plays a type-specific move animation for an
  RNG-rolled duration (from the same per-type odds table, 0x59DF44, the disguise/building-visit order 0x43A4D0
  also rolls against) then reverts to 2. **Resolved this session**: pre-fight (10/9) and fight (10/8) are
  created by two dedicated functions, `start_pre_fight` (0x51E150) and `start_fight` (0x51DE60) - neither lives
  inside 0x51A2A0 itself, which is why the earlier search of that function's own body came up empty (see
  "Starting a melee" above for both). Kind 11's type-0xA companion is confirmed a genuinely separate, third
  object, not a mis-identification of either - what it's actually for (a melee ring recruiter staged before the
  real fight/pre-fight, something else entirely, e.g. a Guard Post sentry or CONTEXT.md's "Challenge" stage
  under a different internal name) is still open.
- The fight is a series of exchanges, not a kick/guard toggle: the attacker plays one of three attack moves and
  the target one of two hit reactions. Move 2 (anim 15, also the pre-fight kick) knocks a non-shaman target back;
  moves 2 and 3 trade blows (both lose health); move 4 lands without a return blow. A shaman is never knocked
  back in a fight and never uses move 3.
- **A fight is always one against several** (up to 5): joining and splitting keep one side at one person, who
  stands in the centre and takes every ring person's blows.
- Animations [exe]: `0x4D3FF0(person, action)` reads an object id from 0x5A6D50 `[action × 9 + type]`, and
  object `o` is the pair at 0x5A6858 + 4·o: (`VSTART` index × 8 → `+0x33`, draw class → `+0x3A`). So the
  `VSTART-0.ANI` animation is the first value / 8 (checked on idle 6/53, walk 5/77, pray 8, chop 11, flung 19/61).
  Types 2-6 share the body and differ by draw class (14-18, the outfit).

| Use | Action | Followers (types 2-6) | Shaman | Turns (frames from `VFRA-0.ANI`) |
|---|---|---|---|---|
| move 2 and the pre-fight kick | 10 | 15 | 57 staff strike | 6 (shaman 4) |
| move 3 (trade) | 8 | 13 | 57 staff strike | 7 (shaman 4) |
| move 4 (one-sided) | 16 | 25 kick | 69 kick | 7 (shaman 5) |
| hit (fight) | 9 | 14 | 53 idle | 4 (knocked), else 7 |
| kicked away (pre-fight) | 11 | 16 tilted (1 frame, held 2 turns) | 53 idle | 2, then the flight |
| taunt while waiting (0x4D4DA0, table 0x5A6ECA) | | 48, 49 or 50 | 53 idle | its frames (8, 9, 7) |
| running up, back to the slot | 1 / 5 | 5 walk / 9 walk with wood | 77 walk | |

- Timings: one turn per frame for every draw class used (0x5A6AFB[class] = 0; 1 for the firewarrior's, 2 turns
  per frame), so an attack is `frames` turns, counted on the direction-0 loop (`+0x33` = anim × 8; anim 15 has
  6 frames there, 7 in the other directions): a brave's exchange is 6-7 turns (0.5-0.6 s), a shaman's 4-5. An
  idle person in sub 1 attacks again at once if its opponent is ready, so the rhythm is about one blow per
  0.6 s per pair (estimate, not measured).

### Resuming a fight cut short by a push [exe]
TODO.md asked whether an attacker whose target is blasted out of reach chases it via a chained/queued order, a
dedicated pursuit state, or stored "last seen" data. Traced this session: **none of those** - it's simpler, and
falls out of two things already covered above working together.

1. **Nothing about starting or joining a fight ever releases a participant's own command group.** `start_fight`
   (0x51DE60), `start_pre_fight` (0x51E150) and `fight_join` (0x51DDC0) only ever change the person's *state*
   (to 25 or 29) and write the controller's id into `+0x9D` - none of them call `group_release` (0x4364D0). An
   attacker's original attack order (kind 19/21, "Order kinds and player commands") is still sitting in whichever
   slot it was given. It simply goes dormant: `order_execute` only runs for a person in state 0xA, and fighting
   means state 25/29 instead, so the order is paused, not cancelled, for as long as the fight lasts.
2. **Leaving the fight falls back to the person's own per-type default state - which, for an ordinary fighter,
   is state 0xA.** Every turn, state 25's and state 29's entire per-turn body (both reached through the generic
   per-state dispatch table, 0x4D3D18) is one call to 0x518560: if the person's own `+0x9D` still resolves to a
   live controller, nothing happens (stay). If not - dropped by the fight's own roster check (0x519A70, below)
   or by pre-fight ending - it returns the person's per-type fallback from the same table (0x5A7064) state 1's
   handler already uses for "what do I do with nothing assigned": types 2-7 (brave..shaman) fall back to
   **state 0xA**, i.e. straight back into `order_execute`.

Put together: a blast knocks the target out of the ring; next turn, the fight's own roster check (0x519A70,
called first thing by `0x518FB0`) notices it can no longer path back to the ring's own position (`0x450450`,
the same reachability helper formations use to drop a strayed member - this, not a raw distance constant read
anywhere in the function, is the traced identity of the "a fighter farther than some leash leaves" rule) and
drops it: its slot and its own `+0x9D` are both zeroed right there. On that unit's own next turn, `0x518560`
notices `+0x9D` is empty and returns it to state 0xA. `order_execute` resumes - with the SAME, never-touched
attack order, same target id - and the attacker just walks back towards wherever that target actually is now,
because that is exactly what an ordinary, uninterrupted attack order does. **It is the original order quietly
surviving the whole fight, not a new one.** A target with no order of its own (the common case) just goes idle
instead, since it had nothing queued to resume.

Not traced this session (ordinary attack-order behaviour, not fight-specific): how long/far the resumed order
keeps chasing before giving up on its own, if at all - that is whatever 0x51A2A0's own ordinary termination
rules already do for any attack order that can't reach its target, not a special case added for this.

**This "orders pause, they are never cancelled by a forced state" pattern is not Fight-specific - it is how the
original's state machine works in general, traced further this session.** The state-transition mechanism itself
(every "set this person's state" site in the exe: `push unit; call 0x4ED6F0; mov state; push unit; call
0x4ED640`) has no generic "forget your plans" step at all: `0x4ED6F0` (always called first) is a confirmed no-op
(a single `ret`), and `0x4ED640` only dispatches into the NEW state's own entry case - there is no shared,
state-agnostic cleanup anywhere in this pair, by design or by omission. Each state's own entry case resets only
what it specifically needs to - **exhaustively confirmed this session for both forced states, not just inferred**:
person state 26 ("scorched by a blast", the forced panic run, `0x4D2D74`) and state 31 ("on fire", `0x4D8FC0`,
which turns out to run the exact same forced-random-run setup as panic, not just damage-over-time as this doc
previously had it) were each read start to finish. Between them they touch: a cosmetic per-type prop, physics
flags (`+0xC`/`+0x10`), speed, a heading roll, a duration timer, and a "clear my own selected-UI highlight" call
(`0x445750`, also read in full - confirmed to only touch `+0x7A`/`+0x14` selection flags and UI-selection globals).
**Neither one anywhere touches the person's own command-group slot (`+0x9B`/`+0x8B`/`+0xA6`) or calls
`group_release` (`0x4364D0`)** - the same slot Fight leaves alone. So this is no longer an inference from Fight's
own proven behaviour alone: **the original's forced-interruption states (Fight, Panic, and On-fire, all three now
independently confirmed) pause a person's current task, they do not cancel it** - the task resumes automatically,
unmodified, the moment the person falls back to its per-type default state (table `0x5A7064`, the same one
`order_execute`'s own fallback and state 1's idle hand-off both already use). `person_states.tsv`'s own rows 26/31
carry the full citation.

**Our own `Unit::panic`/`Unit::catch_fire` (`unit.rs`) both call `drop_plans()`** - a full cancel: route, planned
destination, teleport target, pending spell, every "go do X" field (`to_fire`/`to_tree`/`to_wood`/`to_house`/
`to_shrine`/`to_vehicle`), the order queue, the patrol list and any work assignment, all cleared outright. This is
now a confirmed divergence from the original, not just a suspected one: a person who panics or catches fire in
the original keeps its current order queued, exactly like a fighter blasted out of its ring, and resumes it
unprompted once the forced state ends - ours instead sends it back to a genuinely blank slate. (One thing already
right: `catch_fire`'s own forced run, `run_in_panic` applied for the whole burn, already matches the original's
newly-confirmed on-fire-forces-a-run behaviour - only the `drop_plans()` call is the actual gap.) `Unit::die` calling `drop_plans()` is unaffected by this - a dead person has nothing to
resume, and the original's own universal death state (3) does push the body onto the spirit-rise handoff and
otherwise tear it down, so clearing everything there is correct either way. See TODO.md "Units" for the concrete
follow-up.

### A blasted person fighting back [exe, measured]
TODO.md asked whether getting hit by an offensive spell (Blast specifically) makes an otherwise-idle person fight
back against the caster, the way a struck firewarrior does, or via some other "remember who hit me" mechanism.
Watched live this session with `pyramid_fight_watch.py` (follows a person's state/order fields for turns after any
life-loss or newly-set BLOWN flag): **there is no such mechanism, and the question's own guess was right** - it is
nothing but the already-documented generic Auto-attack scan (`0x4D4690`, above) running into a person who happens
to have landed near an enemy.

Trial: a tribe-1 brave (person state 1, flags `+0xC` bit 0x80000 = BLOWN) was hit by two separate Blast casts.
- First cast: 2 damage ticks (-50 each), tumbling (person **state 19**, substate cycling through its flung/landing
  sub-poses - not previously catalogued, see `person_states.tsv`), lands with no enemy nearby. It then sits idle
  for ~90 turns (7.5 s) doing nothing - no order, no target, exactly "a target with no order of its own just goes
  idle instead" from "Resuming a fight cut short by a push" above.
- Second cast on the same brave, ~90 turns later: 3 more damage ticks, tumbles again, and this time lands a few
  cells from an enemy shaman. Four turns after landing, the brave's **primary** order slot (`unit+0x9B`) gets
  populated with a fresh group, **kind 21** (`0x15`, "attack around that cell" - confirmed self-issued: the group's
  `flags` word is `0x30`, matching the doc's own "0x20 seen on self-issued auto-attack/scan orders"), its `target`
  field a packed **cell position** (`0x404f8fe`), not a unit id - matches "Auto-attack"'s own wording exactly: the
  scan targets a cell, not a remembered attacker. One turn later the brave's resolved target (`+0x89`) becomes the
  shaman's own id, state goes to 10 (`order_execute`), and it walks straight to her; by turn 20 it is in a fight
  (state 25) and dies in it ~170 turns later (state 3, "death"), having done comparatively little damage back
  (the shaman's `LIFE_SHAMAN` dwarfs a brave's, confirming "Shaman has by far the highest HP" live).

So: **a blasted person's only path back into a fight is the same passive, rhythm-gated scan everyone always runs**
(the first cast's landing spot simply had nobody in range, the second one did) - not a spell-specific reaction, not
a stored "last attacker", and not targeted at the caster in particular: whichever enemy the scan's square happens
to contain first. This resolves TODO.md's open question for Blast; the same should hold for any spell that moves
or stuns a person without giving it an order (Lightning, Swarm, Whirlwind), since the mechanism is generic to being
idle-with-no-order, not Blast-specific.

### Pre-fight waits, settling and juggling [exe]
Traced 2026-12-08.
```text
attack order on a person, checked every 4 turns:
    target cell holds a building -> attack the building
    not within reach (224): if within 280 on both axes and the target has a fight link -> wait (below)
    within reach: target free -> start a pre-fight with it
                  target in a pre-fight -> wait beside the duel
                  target in a fight -> re-resolve the target (its fight controller)
wait beside a duel: speed 0, a timer of 8 turns (a random look-around every 32 turns)
    each turn: the duel is no longer a pre-fight, or the timer ran out -> rescan around itself for a target:
    a fight controller -> walk to it and join within 224 (join fails -> give up); a person -> chase again
a pre-fight becomes a fight only through its own second-approach step, never through a third party
candidate filter (auto-attack scan and attack-order resolution):
    person: rejected when linked to a fight (pre-fight links are fine), inside something, being converted, or in
            a state flagged unscannable
    fight controller: a candidate only for lookers in a "can join fights" state and not inside anything
```
So there is no "challenge escalation" step: the third party holds beside the pair and joins once their own
pre-fight has become a fight.

A person returning to its standing spot (person state 19) walks with the wood pose (walk-with-wood) when carrying
wood and waits with the holding pose; 10 turns after arriving it drops all its wood at once: `ceil(wood / 100)`
wood piles (scenery 0xB) at its feet, each with sound 0x0B, in the same turn. A thrown carrier reaches this through
its type's default state after landing. Pushes have no immunity window: the blast and firebolt push code never
tests the blown flag, so a person can be re-pushed indefinitely (only the velocity caps limit it).

### Tumbling and ground recovery (person state 19) [exe, measured]
Traced this session, following up on "A blasted person fighting back" above: state 19's dispatch-table entry
(`0x4D36F1`, trampoline) leads to its real body, **`0x4D73E0`** (not previously catalogued; Ghidra's own function
range for this address, ending at `0x4D80B9`, is wrong - a different, unrelated function, the death/spirit-rise
record push also used by state 3, actually starts at `0x4D7FD0`, well inside that claimed range).

- **No velocity, height or gravity field (`+0x49`/`+0x4B`/`+0x4D`/`+0x41`) is read anywhere in this function.**
  Confirms the actual ballistic flight (gravity, drag, friction, velocity caps - "Person physics", "Blast push and
  flight") runs entirely in the separate, universal per-unit physics step (`0x4E6D1D`/`0x4E6D6D`, already cited by
  `measure_blast.py`), independent of the per-state dispatch. **State 19 itself is the GROUND recovery choreography
  that runs once a blown/tumbling person has landed and physics has gone quiet - not the fall itself.**
- Its own sub-state (`+0x2D`) is a two-layer machine: an initial 0/1/2 arrival phase (checks the person's position
  against a reference point - probably where it's meant to end up standing - within a 48-unit, then a 216-unit,
  threshold on each axis) feeds into a second 8-way jump table for sub-states 3-10, matching exactly the substate
  values seen live in "A blasted person fighting back" (4, 5, 6, 7, 10 observed cycling for ~90 turns while the
  unit sat still).
- That 8-way machine picks a clear nearby resting cell (an 8-direction offset table, `0x895ED9`, indexed by a
  facing nibble, with a default at `0x895EF1`, added to a reference position and moved to via `0x4E9DD0` -
  the same low-level "place a unit" primitive used elsewhere) and waits short randomized timers (`+0x70`, 4-31
  turns, rolled off the shared LCG at `0x89D178` - the same generator used for ambient idle rolls elsewhere).
- **Correction (the live trial did not actually exercise this - caught after presenting it as settled): `+0x78` is
  NOT a trailing-effect counter - the Reference table above already documents it as a person's plain **carried
  wood** amount ("Wood fields"), an earlier draft of this note wrongly equated it with state 26's own counter
  (that one is `+0xA4`, a different field entirely). Read correctly, this handler's two checks on `+0x78`
  (threshold `< 1`) are simply "is this person currently carrying wood" - picking the matching Idle/Walk vs.
  holding-wood/Walk-with-wood pose pair (see the animation note below) so a wood-carrying brave still looks like
  it's carrying wood while it relocates. Separately, in the branch reached once the first wait timer expires with
  wood still carried (same `+0x78`), it spawns a small class-5 type-0xB debris effect once per **exactly 100**
  wood decremented from `+0x78` (the standard one-load unit, "Wood rules") until it reaches 0, playing a sound each
  time - read as **the person spilling/dropping its carried wood in a small debris puff per load** as part of
  settling, not a generic "effect burst" (the same `+0x78`-countdown-by-100-while-spawning-type-0xB-effects pattern
  also appears, unexplained at the time, in "Preacher conversion"'s sub-state 4 - almost certainly the same
  wood-drop mechanic there too, now that `+0x78`'s real meaning is pinned down). **Not actually observed live**:
  the one live trial (the brave above) never logged `+0x78`/wood, so whether this specific brave was carrying wood
  - and so whether the holding-wood pose or the wood-drop puffs ever fired for it - is unknown; a carrying brave
  specifically would be needed to confirm this branch live.
- **Animations, resolved this session from the exe's own static tables (not from the live trial - see correction
  above)**: this phase has no dedicated "lying down" sprite of its own. It calls the same generic per-person
  animation picker everything else uses (`0x4D3FF0(person, action)`, `[action × 9 + type]` at `0x5A6D50`, "Fight"
  above) with actions **1/5** (the already-documented Walk / Walk-with-wood pair, picked by the `+0x78` wood check)
  while moving to the picked spot, and **0/4** while settling - resolved directly from `0x5A6D50`/`0x5A6858`
  (cross-checked against the 7 already-confirmed action values in "Fight"'s own table, all matching exactly):
  action 0 is plain **Idle** (VSTART 6/53, already named), action 4 is **VSTART 10**, already named too ("standing
  still, holding wood", brave-specific) - both picked precisely when the person is carrying wood, not arbitrarily.
  So the visible read during this whole recovery window is most likely an ordinary standing/idle (or, if carrying
  wood, holding-wood) person that simply isn't taking orders yet, with a few dropped-wood debris puffs along the
  way if it had any - not a visibly prolonged "struggling on the ground" animation, correcting this write-up's own
  first-pass framing below and in units.md/TODO.md.
- **While grounded, every 32 turns it rerolls the shared LCG twice more** and, with roughly 13/32 odds, kicks back
  into sub-state 6, or with roughly 3/64 odds into sub-state 10 (both also setting flags `+0xC` bit `0x40000000`,
  the same bit cheat.md's live drowning trace already found set on entering the water-sink sequence - this looks
  like a general "lying/struggling" pose-variant bit reused by this handler, not a water-exclusive signal, but that
  is not confirmed independently here) - **this is why the live log showed substates wandering non-monotonically
  (4→5→10→5→6→7…) rather than counting through a fixed sequence**. **Corrected later**: these are not "still
  down" variants at all - sub-state 5 is ordinary standing, 6/7 a short shuffle, and 10 the bored pose
  (scratching, push-ups); the bit `0x40000000` is the generic "sub-state just changed" marker. State 19 is the
  standing-idle loop every idle follower ends in, which a landing person simply joins - see "Bored poses".
- A later sub-state (7, "getting up") rerolls a new facing and a fresh wait timer before looping back into the
  resting sub-states again, so a person can cycle through several more rounds of this before actually standing.
- **Exit**: two return epilogues at the function's end return a next-state value exactly like state 1's own
  per-type-default lookup (`table 0x5A7064`, `type*50 + offset 0`, same formula/table already documented for
  `0x4D3386`) - confirming state 19 eventually hands off to the person's ordinary per-type state (10 for
  brave..shaman) once recovery finishes, matching units.md's "back to Idle once on the ground and still". A third
  epilogue returns a fixed state `0x27` (39) for the shaman's own global debug-mode override, the same pattern
  already documented for `0x518560` and others.
- **Gap against our implementation** (units.md "Tumbling"): ours goes straight from flung/off-the-ground back to
  Idle the instant it lands and stops moving. The original instead stays locked (no orders) for a visible stretch
  of time (tens of turns, longer with bad luck on the 1-in-several rerolls) while it picks a clear spot and settles
  - visually an ordinary Idle/Walk/holding-wood person, per the animation note above, just unresponsive - before
  resuming its ordinary per-type behaviour. Worth adding as a short, randomized "locked, settling" grace period
  rather than an instant recovery; no new animation asset is needed for it. See TODO.md.
- **Traced this session, following a question about whether this is specifically about avoiding landing on a
  building**: `0x4D5420` (the "is this candidate spot OK" check, called from the sub-state-3 case above) does
  **not** check for buildings at all - it walks the candidate cell's own per-cell linked list (`0x8A03E4`) filtering
  strictly for CLASS-1 (person) entries, checking only (a) the per-type terrain-climbability limit
  (`WALK_ALT_DIFF2`, movement-profile table `0x5A7B90+0x10`, the same field "blocked (stuck on terrain)"/state 33
  already uses) against the candidate cell's height, and (b) whether another living person is already claiming the
  exact same resting spot (same stored target word, same facing group, not itself). A building (class 2) sitting
  on that cell is invisible to this particular check - it only ever matches/skips over class-1 entries.
- The OTHER untraced function from the initial arrival dispatch, `0x4D5120`, is more involved and does surface one
  new, unconfirmed lead worth flagging: it reads a per-CELL linked-list HEADER flag (`[cell_list_head+0x1]` bit
  `0x2`, not a per-object field) and, when set, re-places something via `0x4044B0` (the same cell-linked-list
  placement primitive "Preacher conversion"'s success path uses) before continuing - plausibly "this cell is
  occupied by something solid" (a building footprint is the obvious candidate, but scenery or a different unit
  class would fit equally well), not confirmed either way this session.
- **Resolved, same session, by tracing the physics/landing step itself ("Person physics" below): landing on a
  building gets no special handling at all.** `ground(pos)` (`0x44E940`) is a pure terrain-mesh height
  interpolation with no building/class check anywhere in it - a cliff is handled correctly as steep terrain (same
  function), but a building sitting on the cell is simply invisible to it. So a thrown person lands at raw ground
  height there regardless, same as open ground; this state's own spot-picking logic (confirmed above, person-only)
  was never going to be the place building-awareness lived, and now neither is the landing step - there just isn't
  any. Not
  traced further this session: the exact semantics of the two closeness thresholds (48/216 units) and what the
  "reference point" they check against actually is (a pre-fall position? a nearby clear cell picked at the moment
  of landing? not confirmed), the precise facing/sprite calls (`0x4EA460`), the new cell-header flag `0x2` lead
  above, and whether `0x895ED9`'s table is shared with any other "pick a free adjacent cell" code elsewhere in the
  exe.

### Attacking a building [exe]
An attack order on an enemy building (`+0x89` the building; person sub-state `+0x2D` 3, its own steps in
`+0xA8`, 0x51A2A0; corrected and completed 2026-12-23):
```text
entry: +0xA8 = 52 for the prison (type 19), else 30
30: timer 64; walk to the door point (0x4044B0); within 56 per axis (0x438F20) -> 31; timeout -> rescan
31: invisibility broken (0x4DA170); timer 64; walk in by the door to the walk-in point (0x404420, where a
    person entering steps to: the shape's bytes +4/+5 × 64 in objects/shapes.dat, the footprint's middle,
    within 64 units, for every building shape: 768,768 in a 3 x 3 shape, 1024,1024 in 4 x 4, 1280,1280 in
    5 x 5; the door point, bytes +6/+7, about 450 out from it); precise steering within 312 of the door;
    within 112 per axis (0x439030):
      not defended (0x51E300: no one inside, or for a plan no enemy on its cells) -> 23
      defended and the building is a plan (state 1) -> rescan;  defended -> 37;  timeout -> rescan
    rescan: person sub-state 0 (0x51BD08), the order's target scan again, which then finds the defenders on the
      plan's cells
37: 16 turns at the walk-in point: axe animation (action 6: anim 11; a shaman stays idle), shake(building, 6)
    and the attacked flag every turn, NO damage; then:
      not defended -> 23
      defended and the building's eviction bit (+0x9C bit 0x4) set -> one occupant pulled out (0x407490: the
        first occupied slot, back on the map, the bit cleared) and pre-fight mode 1 (attacker, occupant)
      defended, bit clear -> stays in 37 (shaking, no damage) until the bit is set
23: a random angle; target = the walk-in point + that angle × building type +0x22 (huts, gate, boat and
    balloon huts 256; tower, wall 32; temple, spy, warrior, firewarrior and reconversion huts 512); the shaman
    takes no offset (the walk-in point itself); walk there -> 46
46: hacking (0x51B37D): anim 11, sound 1, for 8 + rand(16) turns; every turn:
    shake(building, 6) (0x407810), building +0x9C bit 0x10 (attacked)
    damage(building, attacker) (0x409140): unless the attacker is a ghost (+0x11 bit 0x8),
      building +0x9E += person table +0x16 >> 2: brave, preacher, spy 7; warrior 12; shaman 10; firewarrior 16;
      angel 31; the attacker's tribe kept in +0xAF (what its owner gets: "What the owner is told", below)
    -> 23
52/53 (prison only): a point 360 units (its +0x22) from the cell centre (0x51B42E), pushed out of the footprint
    in 32-unit steps; hacks there for good, with damage; a spy hacking it is revealed (0x4DE7F0) every turn
the building's side: its own turn sets the eviction bit when class_counter & 31 == 0 (0x4032D9), each eviction
  clears it: at most one occupant out per 32 turns (2.7 s) per building, however many attack it
```
- **The attacker walks in, but never becomes an occupant.** Nothing in this branch enters the building
  (`0x407150`), joins its occupant list or hides the attacker: it walks in by the door to the building's middle
  (the walk-in point) and stays there, drawn, inside the walls; the occupant is pulled out from there towards the
  door. Empty, it hacks at spots around that middle at the type's distance: inside the footprint (a 3 x 3 hut:
  256 from the middle, its walls 768 out). So "it goes in, throws them out one by one, then wears it down from
  inside" is the original's picture.
- **The pulled occupant** is the pre-fight's target: in pre-fight sub-state 3 it faces from the walk-in point
  towards the door point (outwards) and is pushed at 100 units a turn, × 12/16 a turn while 40 or more (floor 30),
  thrown animation, while it stands on footprint cells (cell flag 0x200); after 6 turns, or once it is no longer
  airborne, the ordinary duel follows (the attacker, held at the door meanwhile, runs at it). While the attacker
  is in pre-fight or fight, its order does not run; the duel over, it resumes the attack from step 30, so a next
  pull of its own comes after a new 16-turn wait at the door (inferred: the resume was not re-read).
- **Occupants who see the attacker come out by themselves first** ("Occupants defending their building",
  measured): the shake and the pull-out above only come into play when nobody inside sees the attacker.
- **Measured with blind occupants [measured]** (pop3-rev `docs/cheat.md` "Hut with 3 people inside, live",
  `hut3_attack_noscan*.log`: the same hut with every auto-attack look muted by the cheat "Auto Guarding Off",
  5 braves ordered at it): the steps above as traced. Each attacker reached the walk-in point and shook (step
  37) without damage (wear 0); the first pull came 17 turns after the first arrival (both runs: the 16-turn
  timer, then the building's eviction bit, already set); the second 10 turns later, by another attacker, on the
  building's next 32-turn tick; the third 32 turns after that. The others kept shaking at the middle meanwhile;
  once it was empty they hacked at spots ~0.5 cell round the walk-in point (huts: 256), wear rising from then. The
  pulled occupant is carried straight out along the door line at a steady ~130 units a turn (100-150 per turn at
  the logger's 0.1-cell rounding, no decay seen) for 17-19 turns, from the walk-in point to ~4.7 cells out,
  ~2 cells past the door point, then pre-fight sub-state 4 and the duel there. An attacker that won its duel
  was back on step 30 (walk to the door) 1-2 turns later and, the building now empty, went on to hack. A pulled
  occupant that won its duel stayed outside, idle (person state 19), for 400+ turns: it never went back in.
- **Who does what with an attack on a building** (the target scan 0x51C4C0 returns a building as result 3):
  brave, warrior, shaman and a spy in a mixed selection: the door, the pull-outs, the hacking above. The shaman
  deals her 10 a turn (only her animation is idle). A selection of spies alone is armed with arson instead
  (rev/orders.md "Arson"). Firewarrior: result 3 becomes sub-state 11, the ranged branch (0x51B839): it throws
  fire from range (0x51F990, 0x51FBF0), never goes to the door; its shot's hit wears the building and sets it
  burning ("Firewarrior fire"); an empty building is accepted only on an explicit attack (kind 19), its own
  auto-attack (kind 21) only takes occupied ones. Preacher: its scan (0x51C3C0 -> 0x51CE50) only ever returns a
  preacher or shaman, never a building: its attack on a building finds nothing and ends (0x51A784), it never
  hacks. Angel of Death: never in a player's selection (types 2-7), so never given the order; its own hunt turns
  a building into its first occupant (rev/angel-of-death.md), it never hacks.
The building's side, every turn (`unit_processing_class_2_bldg` 0x403280, 0x4092A0):
```text
shaking (+0x9C bit 0x2, timer +0xA7 = 6, refreshed by every blow; not while burning): draw offsets +0x6C, +0x6E
  each ±2, flipping with class_counter bits 1 (x, z out of phase): a small jitter of the whole model, gone 6
  turns after the last blow
+0x9C bit 0x40: the accumulator also gains 24 + rand(128) per turn (set for every building of a tribe going out, rev/turn.md "Tribe-out check")
every 4 turns: accumulator −1
accumulator >= threshold (building type +0x2E: 2000; wall 16 000, prison 22 000; library 0: never):
  accumulator −= threshold;  one structural hit: −100 wood (0x4BA2C0), with:
    old build stage >= 3 with people inside: everyone thrown out (corrected: build stage, not size)
    a damage smoke (0x40B320) at one of the model's smoke points, lasting DME_RESTORE_TIME (6000) + rand(256)
      turns (8.3 min)
    a partial explosion (0x407860: internal 10/7 "object face" units, the model's faces flying off, and smoke 7/3)
    repair delay: the building's plan +0x94 = SW_BLDG_DAMAGE_DELAY (exe 2000, file 1200 turns: 100 s), counted
      down by the plan (0x4B8BB0, state 2): no repair until it reaches 0; at 0, 0x40AFD0 (probably the smoke
      removal)
    the plan's +0xA0 = the attacker's tribe
  no wood left: the building is destroyed (stats[tribe][7] += 1, sound 0x34)
```
- So damage goes through an accumulator, not straight to wood: one brave hacking (7 per turn, −1 per 4 turns
  decay) takes about 300 turns (25 s) per 100 wood, plus its walks between spots; a small hut (300 wood) about
  75 s, a warrior about 14 s per 100 wood (estimates, not measured). Several attackers add up. Firewarrior shots
  (100 file) and blasts (`BLAST_DAMAGE_BLDG` 40) feed the same accumulator.
- **What the owner is told** (read 2026-12-25, static): of the hacking itself, no message, icon or alert.
  - A hit on the player's own building (0x409140, 0x409200), as a fight of theirs, sets tribe flag `+0x93D` bit 0x8000
    and a map position (0x89C6E5), once a turn (0x89CE60 is cleared every turn). Nothing in the exe reads either: a
    leftover.
  - What there is: the building shakes; and it creaks, sound 0x34 at the building, while it is "attacked" (`+0x9C` bit
    0x10) and shaking: every 4 turns, 1 chance in 4, about every 16 turns (0x408ED0). The bit goes once no enemy who
    could fight stands on its cells. Not reserved to its owner.
  - The alerts come from what goes with it (rev/ui.md "Alerts, group numbers and tower coverage"): "battle" when an
    occupant is challenged or comes out to fight, "firebolt" when a firewarrior's shot arrives, on a building too.
- "Unusable for a while": a building destroyed this way leaves ashes on its footprint, which cannot be built on
  for about 8.7 min ("Building ashes").

### Occupants defending their building [exe, measured]
Traced and measured 2026-12-23 (pop3-rev `docs/cheat.md` "Hut with 3 people inside, live",
`mesurements/hut3_*.log`: level 1, red's big hut with a warrior and 2 braves, the computer AI off, blue braves
walking up or ordered at it).
A person inside a building keeps its own auto-attack look and walks out on a hit:
```text
every person with a tribe, every turn (unit_processing_class_1_person 0x4D3B3F) -> auto-attack check 0x4D4690:
  its own rhythm (type mask, every 4 turns for braves and warriors) as anywhere ("Auto-attack")
  the gate 0x4D44E0 refuses people in a vehicle or tower (+0x9F, firewarriors excepted) - a hut's occupant has
    +0x9F = 0 (being inside is +0xE bit 0x80), so it is not refused (measured)
  radius (0x51FF60): not on an order (state 21, housed) -> the type's full sight (type +0x18): brave, warrior 5,
    preacher 3 (its conversion look), firewarrior 11 (its own shot look), spy and wildman 0 (never)
  centre: the occupant's own stored position - where it stood when it went in (the walk-in point, measured
    (2.1, 13.5) for this hut); square of (sight rounded down to even) + 1 cells: 2 cells round for a brave
  state 21 has state flag 0x8: the look also matches enemy buildings and fights to join, as an idle person's
a hit -> a self-issued attack (kind 21) like anyone's; the order start (0x432260) calls 0x43D510:
  a person inside a building (+0xE bit 0x80) starting an order leaves it at once (0x409ED0 -> 0x407490: out of
    the occupant list, back on the map at its position), except:
      kind 8 (enter a building) whose target is the building it is in
      kind 21 for a firewarrior in a tower (it shoots from there); kind 28 for one in a tower within range
      kind 31
then the ordinary attack: walk at the enemy, challenge (pre-fight), fight
```
Measured with 5 braves ordered at the hut from 4 cells off its door side (about 1.2 cells a second, sub-state 3):
- The 3 occupants came out within 3 turns of each other as the leading attackers got within 2 cells of their
  stored cell (turns 7409, 7409, 7410), each on kind 21; none was pulled out, no 16-turn shake happened.
- Each occupant challenged an attacker (pre-fight: the occupant in sub-state 2, the attacker 1: by those
  sub-states mode 2, "the target is at its building"). The challenged attackers, standing at the occupants' spot,
  were then carried straight back out along the door line (sub-state 3, as a pulled occupant is: ~4.7 cells,
  ending at the same spot ~2 cells past the door point), the occupants following; then the duel ran as usual.
- Idle blue braves 2-3 cells from the hut (not ordered) gave themselves an attack on the hut (kind 21 at the
  building, sub-state 3) the turn after they appeared; the occupants came out one a turn (on their own 4-turn
  phases) as soon as those braves were in their look. Braves 4 cells off (outside every look) stood 250 turns
  without anyone coming out.
- One occupant left once on an order of kind 8 and was back in the next turn, the turn before the real exit
  (unexplained).
- After the duels: occupants that went out on their own and won took an order of kind 8 (enter a building) and
  walked back into their hut (`hut3_guards*.log`, 3 of 3), while one that was pulled out and won stayed outside
  idle ("Attacking a building", blind occupants). Inferred: the one that went out on its own resumes the order
  kept under its self-issued attack (its housing, kind 8), the one pulled out had none (unverified).
- Guards (rev/ui.md "Guard the shaman") walked with the shaman up to the hut: all 5 gave themselves attacks (kind
  21) on it and on the occupants, and went back to guarding (kind 30) 2 turns after their target was gone or
  their fight won (`hut3_guards_win.log`, occupants' life poked to 60).
**Training huts and vehicle huts** (read 2026-12-25, static; not tried live). Their people are not housed (state 21) but
still on their "enter a building" order (kind 8, state 10), which changes the look:
```text
training hut, someone in training: every occupant of its tribe gets +0x76 bit 0x4 (0x407150, again when one leaves
    0x407490), which the gate 0x4D44E0 refuses -> they never look, never come out by themselves; the bit goes when
    the training stops, or for whoever is put out (0x4D80E0)
vehicle hut (and a training hut with nobody to train): kind 8 uses the short sight (type +0x19): 1 for a brave,
    warrior, preacher or shaman, so its own cell only; a firewarrior 5 (then by height, as its range); a spy 0, never
  state 10 has not the flag 0x8: enemy people only, not enemy buildings or fights to join
  a hit -> a self-issued attack (kind 21), and it leaves the hut (0x43D510), as a housed person
```
So a vehicle hut's crew comes out only against an enemy on its own cell, and a trainee has to be pulled out.

So the pull-out and the door shake ("Attacking a building") apply only when no occupant sees the attacker:
occupants that never look (spies, wildmen; a preacher's look only challenges priests), or an attacker coming at
the building from outside every occupant's square (measured with every look muted: "Attacking a building").

### Burning, flooding, attacks and moving ground [exe]
Traced 2026-12-08.

**Burning.** Entering the burning state, a building creates up to 6 fires (scenery 0xA), one per fire point of
its footprint shape (each point gives an offset in 32-unit steps and an intensity multiplier), each with a
135-turn countdown and no smoke puffs; the building's own people standing on a fire point's cell panic. A fire
grows to full intensity in about 10 turns, holds, fades over its last 28 turns, with a final ember at 4 turns
left. There is no second, building-local flame.

**Flooded sinking** (the stand-in controller lives 80 turns, no splash, spawns nothing):
```text
lean direction: count the land cells round the footprint in 8 compass buckets; score of d = buckets d-1, d, d+1;
    the best wins (ties: lowest), re-picked only while some footprint cell is under water; lean = d * 256
every turn: sink rate starts at 1 and grows by 2 every 8 turns up to 20; height -= rate
    lean angle steps toward the target by 5 a turn
    yaw swing: speed +2 while turning toward the lean, -6 otherwise; at 0 the direction flips; speed cap 56
    tilt += the lean sector's unit vector * 8 per axis, clamped at +-625
    once a tilt axis passes 56: the building also slides along the lean, 2, 4 ... up to 26 units a turn
```

**Attacks.** At the door an attacker shakes the building every turn for 16 turns, then pulls out one occupant
(who becomes its pre-fight opponent) at most once per 32-turn window of the building's own (the attacker
stands in the building's middle, never one of its occupants: "Attacking a building"). Everyone is thrown out
at once only by a wear hit when the building's old build stage is 3 or more, or by fire. In build state 1 a building counts as
defended while any person not of the attacker's tribe stands on its plan's cells (its builders included). A
partial explosion throws off the faces of the stage being lost (stage 0: faces of the first stage; stages 1-3:
that stage's and the previous stage's wood faces; finished: the finished-only faces plus the last wood faces).
The "±2" shake is a tilt of 2/2048 of a turn, not a position jitter (inferred). The attack alert is limited to
one per turn. Firestorm's fireball blast wears every building it reaches by 40 on its first turn.

**Moving ground (level 10).** A "set" effect saves a 25 × 25-cell area's heights and up to 50 objects, flattens
the area to 0 and deletes them. An "invoke" effect later destroys whatever stands there, re-creates the saved
objects for its own tribe, already damaged (their wood reduced by one stage's worth: a small hut comes back at
stage 2, medium and large huts at stage 1), raises the land by 4 a turn from 1100 below (275 turns, about 23 s)
with sounds 0xAF and 0xB0 and a screen rumble, then puts the buildings in build state 1 needing wood, repaired as
usual. There is no Earthquake-style shaking.

**Training huts** have 5 slots; the queue head is admitted every 16 turns and a training converts every
non-output occupant at once. The measured one-at-a-time, 100-turn spacing is not the computer's script: a human
player gets the same (8 braves sent on one order, measured 2026-12-15). Which test keeps it to one is not yet
identified; the spacing is the 12-turn leave gate, ~20 turns walking in and the store fill (rev/buildings.md
"Training buildings", "The queue at the door").

### Building ashes ("Damaged Ground") [exe]
The ashes are a mark on the landscape, not a sprite, a model or a unit: the destroyed building's footprint cells
get the map-cell flag 0x4000000 and their blend byte (cell +0xA) forced to 127, the landscape texture then draws
its darkest "cliff" colour row there. Mouse-over text: lang00 string 0x348 (840).
```text
map cells: 0x8A03E4, 16 bytes, 128 per row; +0 flags (0x2 units, 0x10000 reincarnation site, 0x4000000 damaged
  ground, 0x8000000 lava), +4 height, +0xA blend byte (normally clamp((max neighbour height − min) / 8, 1, 127),
  0 at height 0, from level_land_processing_2 0x44DF40, which skips flagged cells), +0xD precomputed brightness
  byte for the landscape texture (see "Terrain land colour"), +0xE high nibble downhill direction (0 flat, 1-8
  compass, low nibble a precomputed ambient-light term, also "Terrain land colour") - same 0x44DF40, see
  "Volcano lava flow"

a building losing its last wood (wood +0x96 <= 0 on its shape +0x82):
  attack accumulator 0x4092A0 (branch 0x409498), fire 0x408AB0 (0x408C38), whirlwind 0x4980A0 → 0x40B130
    make_ashes(shape)  0x40B230
    delete the shape and the building, stats[tribe][7] += 1
make_ashes 0x40B230:
  own tribe, not type 0x13: 0x499D90(0x4000, 0x253)   (probably the "building lost" alert, not checked)
  every footprint cell (0x4B9E20, building-type table 0x59DF3C, mask bit 0x2): +0xA = 127, flags |= 0x4000000
  damage smoke 7/0x4C (0x40B320) lasting DME_RESTORE_TIME + rand(256)
  scorch_add(kind 1, position, building type)   0x4509D0
scorch list 0x969E9F: 100 slots × 8 bytes (age, kind 1 footprint / 2 rectangle, phase, size, position);
  full: the oldest slot is cleared at once and reused
scorch_tick 0x450A70 (from 0x4ECA09), on turns where turn & 15 == 0, every slot: age += 16
  phase 1: age >= DME_RESTORE_TIME (exe and file 6000) → phase 2
  phase 2 (0x450B30): every flagged cell with +0xA >= 0x5C: +0xA −= 2, at <= 0x5C the flag is cleared;
    a pass changing nothing → phase 3, the area's blend recomputed from its slopes (0x44DDF0)
  phase 3: slot freed
placement 0x44EE50: a cell with flags & 0x4010000 cannot be built on
```
- Durations: 6000 turns (500 s, ±15 from the 16-turn check) of full ashes, then a 288-turn (24 s) fade, 127 to 91
  in 18 steps of 2; the building ban lasts about 6290 turns (8 min 44 s) per cell.
- Drawn (`set_texture_landscape_main` 0x4BE330, texels 0x4BEC09-0x4BECB1): for each rendered quad (the 4 cells at
  (x,z), (x+2,z), (x+2,z+2), (x,z+2)), each corner samples that ONE cell's own +0xA directly (no averaging across
  neighbours at this step) - +0xA / 4 picks one of the 64 rows of the 128-wide table 0x5D45CC (8 KB, named
  `set_cliff_palette`, probably `data/cliff0-N.dat`, guessed from its size); a non-zero +0xA also adds 0x4B to
  that corner's own altitude colour index (height + 0x4B, max 0x3FE). Both values are then interpolated smoothly
  across the quad like any other vertex colour (the code computes per-corner deltas scaled by 0x1000 for the
  fill) - **this, not any lava-specific effect, is why adjoining hot cells visually read as a soft round blob
  per cell that fuses into a connected glow where two hot cells share an edge**: a single hot cell peaks at its
  own corners and fades toward cold neighbours, while two adjacent hot cells keep their shared edge bright, with
  no dip between them. The SAME mechanism colours every slope/cliff/ash tile; lava is just the fastest-moving,
  highest-contrast case of it. Ashes are row 31, the darkest a normal slope reaches; lava goes up to 0xFF (rows
  32-63, presumably glowing) and cools back to 127. **No animation exists in this draw path or the palette
  table itself** (confirmed: `set_cliff_palette`/0x4BDB50 has only 2 call sites, both one-shot level-asset
  loaders - `load_al0`, `load_bigf0_cliff0_disp0` - never called again per frame or per turn, and nothing in
  `set_texture_landscape_main` reads the turn counter, a PRNG or any oscillator) - **the "brighter, then fading"
  look is the blend byte's own real value doing exactly what "Volcano lava flow" and the ash table above already
  describe** (rising to 0xFF as a cell matures and spreads, falling 8/turn over its 16-turn wind-down, then 2/turn
  as the resulting permanent ash cools from 0xFF back to 127), reflected straight into this same per-cell colour
  lookup every frame - not a separate pulsing/flicker effect layered on top. The row colours themselves were not
  checked. Only other visual: the long damage smoke.
- No elevation-vs-theme override sits anywhere above this mechanism: both lookups (bigfade row, cliff row) are
  keyed by height/blend into whichever table the level's own theme loaded once, never by a global height band
  independent of theme (see terrain-textures.md "bigfade"/"cliff" and TODO.md "Terrain" for the reimplementation
  gap this explains - a hardcoded universal "snow at high elevation" band with no counterpart here).
- Ashes or not:

| Destroyed by | Path | Ashes |
|---|---|---|
| attackers (melee, shots, blasts) emptying the wood | 0x4092A0 → 0x40B230 | yes |
| fire (lightning 0x408CB0, firestorm, lava → state 4) | 0x408AB0: fire timer +0xA7 127, occupants out at 0x77, one −100 wood hit at 0x4F | yes, if that hit empties the wood; else back to state 1 |
| whirlwind pulling the wood out | 0x4980A0 → 0x40B130 → 0x40B230 | yes |
| earthquake shake (turns 24, 56, 88, 20/128 chance per building) | 0x50D9A0 → effect 7/0xE (init 0x50FE60) → 0x4980A0(b, 1): −100 wood dropped as a pile 5/0xB, then a partial explosion | yes, if the wood runs out |
| foundation check (terrain no longer fits): the earthquake's sinking, swamp, flatten, land changes | 0x408080 → state 3 sub 1 | no: explodes |
| volcano | 0x50E5FB → state 3 sub 1 | no (its own lava cells are damaged ground) |
| foundation sub 2 | 0x4082A0 | no |

- State 3 (0x406F40, from the class-2 dispatcher 0x403280): a 2-turn countdown (+0x67); at 1 everyone inside is
  thrown out (0x407490); at 0, sub 1 a partial explosion (0x407860) and a blast 7/1, sub 2 a unit 10/0x13; then the
  building is removed (0x403860, landscape 0x403A00) without calling 0x40B230.
- Other damaged ground, same flag and list: lava squares (0x512B94, kind-2 rectangle at 0x513096), the earthquake
  effect 7/0x1A (0x50D9A0, rectangle at 0x50DFB7), one cell at 0xC4 (0x5134C0); the volcano cone sets the flag
  without a list entry (how it clears is not traced); 0x515AC0 clears a cell outright (caller not traced).

### Firewarrior fire [exe]
A firewarrior attacks from a distance with its own attack-order sub-states (person `+0xA8`, in 0x51A2A0): it
faces the target, throws, then waits for its reload.
```text
range (0x51F990), a square per axis around the firewarrior:
  cells = 11 (person table +0x18 of type 6) × ALT_BAND_<b>_SUPER_INCR / 256,  b = clamp(height / 128, 0, 7)
  + 4 in a drum tower;  cells |= 1;  reach = cells × 256 + 56 units
  then the line of fire ("Line of fire", below)
  the caller at 0x4E938B passes a flag adding 2 cells after the odd step (0x51FA10); option 0x89D17C bit 0x2:
  19 cells whatever the height
  file (80 % at band 0 .. 150 % at band 7), reach per axis: bands 0-1 9 cells (2360 units), band 2 11 (2872),
  bands 3-4 13 (3384), bands 5-6 15 (3896), band 7 17 (4408); a drum tower adds 4 before the odd step
  (exe: 100 % everywhere, 11 cells)
throw (+0xA8 = 0x2C): anim 7 (the firewarrior throwing fire, 5 frames, 1 turn each), speed 0 (halved instead
  when aboard AND aloft, `+0x10` bit 0x2000000: only in a balloon; in a boat it is 0 - and neither slows the
  vehicle itself, see "Driving: the driver is only a moving/stopped switch"), and at once fire(self, target)
  (0x51FBF0):
    two shots 8/6, one per hand: started 96 units to the left and to the right of the thrower, at its height
      + its own height (+0x1C) + 16; launch sound 0xA1
    only the second (right) one hits; the left one only flies (its arrival does nothing)
    a ghost firewarrior's shots are ghosts too (+0x10 bit 0x800): they do nothing
    reload (+0xB2) = SW_FIRE_RATE (exe 36, file 25), SW_FIRE_RATE_TOWER (36) in a drum tower;
      bloodlusted: >> BLOODLUST_SW_BLAST_X (exe 2, file 3: 25 → 3 turns)
reload (0x4D42A4, every turn for type 6): −1 per turn; its last step only on a turn where class_counter & 3 == 0,
  so 25-28 turns (2.1-2.3 s) between throws with the file values
```
**Line of fire** (0x51FAA2, read 2026-12-25, static): only the ground blocks it, never a building.
```text
n = distance / 384, kept in 1..16; n equal steps from the thrower's position to the target's (a building: its own
  position, though its range is measured to its door), the height going evenly from the thrower's to the target's
blocked when, at any step (the last one is the target itself), the ground (0x44E940) is more than 140 above the line
```
The same test (range and line) filters the persons its look and its order's scan find (0x51D0B0, 0x51F470), so a
firewarrior does not pick an enemy behind a hill.

**The approach** (the attack order 0x51A2A0 for a firewarrior, read 2026-12-25, static):
```text
sub 0, an order (kind 19): walk to the ordered place at its walk speed; every 4 turns, once within its own range of
    that place on both axes: scan the ordered area -> a person: sub 10, a building: sub 11; nothing: the order ends
  self-issued (kind 21): no walk of its own at the start
on a hit (0x520300): face the target; in range with a line of fire -> stop where it is; not yet -> keep walking
sub 10 / 11, first turn: target dead (10) or the building now its own tribe's (11), or no range or no line ->
    back to sub 0 (scan again)
  reload 0 -> face it, throw (+0xA8 0x2C, the anim's length) -> 0x28: wait until the shot is gone, 6 turns at most
  reloading -> 0x2D: wait until reloaded, 32 turns at most
  then back to sub 0; a self-issued attack (any kind but 19) ends there instead: one throw per look
```
- **Firewarriors standing together** (0x51BA82, at the start of a throw): every other firewarrior of its tribe in the
  thrower's own cell has its reload shortened by 0, 1, 2, ... turns in the cell's list order, which spreads their throws.
  Nothing stops it at 0: one that was reloaded wraps to 255, 254, ... and stands idle up to 21 s. These are the 252-255
  readings of the third capture below.
- Its own look (0x4D4690 -> 0x51FCD0) runs only when its reload is 0.

The shot 8/6 (init 0x4BBCF0, per turn 0x4BBF30, in the main loop's own list):
```text
speed 512 units per turn (1 cell), homing: aims at the target's position + its height + 16 every turn (a building:
  its door point at ground height); arrived when within one turn's move (3D), then a last 15/16 step
every turn: a smoke puff 7/3 at its position (a trail); own people standing still in the 3 × 3 cells around it get
  +0x10 bit 0x400000 (cleared each turn by their own update): drawn as VSTART 96, first frame, meanwhile (0x468C3E);
  a look only
in flight nothing stops it: no building test, and where the ground is higher it slides along it
the hitting shot carries a ground light (`sunlight_update_unit_landscape` 0x4010B0(shot, 2, 4, 0): one of 50
  dynamic lights that brighten the landscape under it)
arrival of the hitting shot: snapped onto the target, sound 0xB2, then hit (0x514410):
  every enemy (not of an allied tribe, 0x416D70) in the impact cell:
    person: 100 (× BLOODLUST_DAMAGE_X when the shot is bloodlusted), killed → credited to the thrower
    vehicle: 100;  tree (scenery flag 4): set burning (+0x65 = 1, +0x61 = its cell)
  the target, if it was in that cell:
    person: + SW_BLAST_DAMAGE (exe 400, file 100; SW_BLAST_DAMAGE_TOWER 400 from a drum tower)
              × SW_BLAST_DAMAGE_<type> % (exe 100 % all, angel 10 %; file: warrior 5 %)
            a shaman inside a building or vehicle: max_life / 2 instead (0x5AA5E8 = 128 / 256)
            a firewarrior target fires back (0x520610), an angel of death reacts (0x4DE570)
    building (its own cell): structural damage SW_BLAST_DAMAGE (0x409200) and set burning (+0x65, +0x61)
  every person hit is thrown: dead, or a type without person-table +0x31 bit 0x2 (brave, spy, firewarrior,
    shaman): 64 units per turn away from the thrower + 110 up (blown, "Person physics"); a living warrior or
    preacher only hops (vertical speed 36); a building or vehicle holding the person is flagged (+0xA0)
```
So with the file values a firewarrior's hit costs a brave 200 (100 in the cell + 100 targeted), a warrior 104
(5 % stored as 12 / 256, so 4), and
anyone else standing in the target's cell 100. The live capture of "Combat" shows those 200-life steps.

Drawn:
- The shot: hfx 1120-1123 (`hfx0-0.dat`, alpha range: a 16 × 16 white-yellow fireball, 4 frames), draw class 29
  (table 0x5A6AF8 row 29); the volcano's small fireball 8/7 uses the same sprite (0x4BC537), the big 8/8 hfx 1248.
  1124-1127 (the same ball shrinking: 14, 11, 9, 5 pixels) follow it, probably its fade (not traced).
- The trail: a smoke puff 7/3 every turn (init 0x50BF60): hfx 314-321 (a 15 × 16 puff dissipating over 8 frames),
  rising 20 units per turn, 4 turns of life, its randomness from a second generator (0x89BC72, not the game's).
- A light on the ground following the hitting shot; no explosion sprite at the impact (none spawned by the hit),
  only sound 0xB2 and the victims thrown.
- The thrower: anim 7 (5 frames, gear drawn in).

### Measured (a level against tribe 1, `fightwatch.py`, about 500 turns) [measured]
- Timings as traced: the opening blow 6 turns, the target flung when the attacker has 2 left; moves 2, 3, 4 last
  6, 7, 7 turns, a hit 7 (4 then the knockback for move 2); a firewarrior's move or hit 14. A pair exchanges
  about every 8 turns (0.67 s). With the attacker already in reach, a pre-fight lasts about 8 turns before the fight.
- The ring radius is 180 (two fighters 179 apart). Fights were always 1 against 1-3, never 2 against 2.
- Moves 2 and 3 cost both fighters health, move 4 only the target, as traced.
- The opening blow's flight: 190-370 units on its first turn, then slowing: 0.7 to 2.5 cells in all (the long ones
  kept sliding for up to 10 turns, probably downhill: "Person physics"). The fight's knockback (sub 7): about 50.
- Damage fits `FIGHT_DAMAGE × life / max_life` only with each person's own maximum (`+0x6C`), which is not always
  `LIFE_<type>`: these braves fitted about 800 (tribe 0) and 970 (tribe 1), and a warrior's blows (270-320 against
  braves) fit about 1450-1620 instead of 1800. Explained since: the maximum is rolled per person in
  [3/4 `LIFE_`, `LIFE_`) ("Starting and maximum life").
- Healing, outside and inside fights, every 8 turns (turns that are multiples of 8): brave and preacher +4,
  warrior and firewarrior +6, as traced ("Health and healing").
- A second capture (4 tribes, about 1700 turns) adds:
  - a shaman target is flung by the pre-fight's opening blow like anyone (about 3 cells, sliding): only the fight's
    knockback spares her, as traced; in the fight she only used moves 4 (5 turns) and the 7-turn hit, and healed
    +32 every 8 turns;
  - the same id was read in 2-3 slots of one fight (#1620 in fight #1134, turns 904-941; #1298, #1292), `n`
    counting them, and that person's move timer then dropped 2 per turn (turns 911-913: 6, 4, 2) as if handled
    once per slot. Doubtful (not seen in the game, the watcher reads memory while the game runs): unverified, to
    check with a raw dump of the fight's `+0x70` slots and the person's `+0x9D`;
  - pre-fight mode 2 seen: both people walking side by side (about 82 units per turn) for up to 100 turns, the
    target stopping at its building's door, then thrown away from it (about 2.8 cells over 10 turns, the speed
    rising to about 185 per turn before slowing, faster than the traced ejection; slope not checked) while the
    attacker runs up (sub 5);
  - people leave a fight or a pre-fight into state 10 (an order), state 2 (drowning), state 14 (both cases were
    preachers, so probably preaching; not traced), kept in the fight's list for 15+ turns, and state 44 (struck by lightning).
- Edge cases seen: the attacker in one pre-fight became the target of another, and the first one stood
  stalled (attacker in sub 4) until a fight took it away; a fighter walked off by an order was pulled into a new
  pre-fight and its fight ended; a person kept running in a pre-fight for 11 turns at negative life (hurt by
  something else) before dying.
- A third capture (`fightwatch.py --fire --no-fights`, turns 2548-2901, 4 tribes) of firewarriors:
  - damage as traced: a brave or preacher target loses 200 per throw, a warrior target 104 and the warriors standing
    in its cell 100 each (up to 6 hit by one throw); throws stack: 2 firewarriors on one brave 400, 3 of them 600
    (the shots arriving the same turn);
  - the bolts fly 3-8 turns, their aim point updated every turn while the target walks (homing);
  - one firewarrior on its own threw every 27-28 turns; between throws it went to state 19 (not traced) for about
    20 turns, then back to its attack order (state 10, sub 10 or 11);
  - throws happened at up to 9.4 cells (per axis) from height 0 and 13 cells from height band 3, within the reach
    above (the target walking away after the check);
  - one firewarrior at height 0 threw 5 times at the same preacher, standing still at height 186 about 5.8 cells
    away: each pair ended within one move of it, at the same spot every time, and it never lost life. Not a building
    in the way (nothing stops a shot, above). Statically two things spare a target the shot reaches: a Magical
    Shield (0x4DA080, +0x14 bit 0x8000), or not being in that cell's unit list (inside a building); which one it was
    is open;
  - the reload byte (`+0xB2`) sometimes read 252-255 on firewarriors that had read 0 a turn or two before, then
    counted down one per turn as usual: five of them stood in their attack order (sub 10, `+0xA8` = reload) next
    to their target for 20+ turns without throwing: "Firewarriors standing together", above;
  - healing as traced: +6 per 8 turns for firewarriors, on turns that are multiples of 8;
  - wildmen (type 1, tribe 255) going from 32 life to 0 about every 40 turns: they walk into water on their own
    and drown, unrelated to fighting (out of scope here).

Strength per type (exe default / `constant.dat`); it falls with the attacker's health, never under 32:

| Type | `LIFE_` | `FIGHT_DAMAGE_` | Full-health blows to kill a full brave (file, estimate) |
|---|---|---|---|
| brave | 1400 / 1000 | 60 / 60 | about 21 (60 falling to 32 as the attacker weakens) |
| warrior | 1800 / 1800 | 180 / 360 | 3 |
| preacher | 1400 / 1100 | 60 / 60 | about 21 |
| spy | 1400 / 600 | 60 / 60 | about 21 |
| firewarrior | 1200 / 700 | 180 / 60 | about 21, at half the rhythm |
| shaman | 900 / 2000 | 60 / 60 | about 21 |

- The file spells the shaman's constant `FIGHT_DAMAGE_SHAMAN`, the exe table `FIGHT_DAMAGE_SHAMEN`; if
  `read_levels_const` matches names exactly, the file's line is ignored (both are 60: no effect).
