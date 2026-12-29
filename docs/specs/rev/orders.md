# Orders, formations, command groups and spies

Part of the original engine analysis ([index](README.md)).

### Order kinds and player commands [exe]
`process_tribe_cmd` (0x43E8E0, "Commands") is **not** the move/attack order path (correcting the earlier
assumption in "Open questions"): its ~76 cases are cheats, debug toggles and engine/multiplayer options (reseed
the shared RNG, give mana, pull a person out of a building, toggle screen/speed settings, ring a tribe's
buildings with an "alarm" order); only that last case touches the order-group machinery at all. The real
"give one unit an order" entry points are eight small, separate routines at 0x43B180-0x43BB54, each hard-coding
one kind and building its target from its own arguments, then releasing the unit's old groups and assigning the
new one into its *secondary* slot (`+0x8B[+0xA6]`, not the primary `+0x9B`):

| Kind | Helper | Target built from | Handler |
|---|---|---|---|
| 8 (enter building) | 0x43B180 | building id | 0x434610 `go_into_building` |
| 3 (move) | 0x43B2A0 | a packed position | 0x4336C0 |
| 6 | 0x43B3C0 | unit/building id + own cell; gated by a per-type capability table (0x5A7E48) | 0x495520 |
| 0x13/19 (attack, generic) | 0x43B540 | a unit id | 0x51A2A0 "Starting a melee" |
| 0x1C/28 | 0x43B670 | a unit id | 0x51FCE0 - CORRECTS the previous draft's "inline in order_execute": kind 28's own dispatch-table trampoline is a real out-of-line call, not traced further this session |
| 0x11/17 | 0x43B790 | a cell rounded to a corner grid | 0x43A4D0 (shared with 30, 31) |
| 0xF/15 | 0x43B8E0 | a door/throw point (0x404420) | 0x439D30 |
| 0x16/22 (attack, "doing" half) | 0x43BA10 | a unit id + own cell | 0x435160 |

Kind 3 is the only one of these confirmed to be a plain "move to a point". Kinds 19 and 21 both reach the
attack-order handler but are not a go/do pair of each other: **kind 19** is this generic, externally-issued
attack order (its ~9 confirmed callers are all spell-effect code; the literal UI attack-click call site was not
located); **kind 21** is issued only by the auto-attack scan's own self-order, never by anything else. Kind 22
(above) is confirmed as 21's "doing" half, keeping the full auto-attack radius once an attack is under way. The
~25-call-site kind-3 helper (0x43B2A0) is by far the most used of the eight, mostly from spell-effect code - the
player's own ground-click and attack-click call sites were not located in this pass either; map them with a live
breakpoint on 0x43B2A0/0x43B540 if needed.

**A whole separate subsystem was traced this session and then RULED OUT as a candidate for the click
dispatcher - a per-tribe "command queue":**
```text
0x8979D3  per-tribe queue header, stride 0x5E2 (1506) bytes: +0x0 write-cursor word, +0x4 "slot
            busy" word, +0x6 onward a 100-entry x 15-byte ring buffer
0x897997  per-tribe STAGING record, stride 0xF (15) bytes - the actual pending-command content,
            copied verbatim into the ring buffer when flushed
tribe+0xC1F   per-tribe controller-type byte (1 computer/AI, 2 human - see "Preacher conversion" for a
                third, independent confirmation of this reading)
0x89D18C  per-tribe "active THIS TURN" slot, stride 0xF (15) bytes - what process_tribe_cmd (above)
            actually reads at its own +0xC

inc_tribes_commands (0x43E320): flushes the LOCAL PLAYER's staging record into their own ring
  buffer (skip if already busy)
copy_tribe_commands_from_buffer (0x43E3C0): loops every tribe (stride 0xC65, bound by the active-
  tribe-count global 0x96EAC0 - re-read this session, confirmed a real loop, not a single fixed
  tribe as an earlier pass's wording implied), flushing whichever ones have tribe+0xC1F == 1
  (computer/AI - not a separate "ready" flag, see the Reference table's +0xC1F row), gated by an
  extra AI-pacing modulo check on a global (0x8928FD) - this IS the AI's own flush path, now
  confirmed by the controller-type value itself rather than just the "AI/network" framing guessed
  from context
mld_function_3 (0x43E480), the main loop's per-turn-boundary gate: pops the ring buffer's front
  entry into the active slot each turn - this is what process_tribes_cmd (0x43E890, iterates
  exactly 4 tribe slots) then dispatches via process_tribe_cmd
```
Checked EVERY writer that could feed this pipeline on an ordinary turn (9 call sites of
`inc_tribes_commands`): every one is level-load/session-start code (`load_level_3`/`_4`/`_upper`,
one "game just started" branch of `draw_main`), never an ongoing per-frame handler. **Correction
this session**: `inc_tribes_commands` (0x43E320) itself was re-read in full and writes no byte
anywhere near `tribe+0xC1F` - it only touches the queue header's busy word and write-cursor and the
staging record; the earlier "the single writer of tribe+0xC1F" phrasing was wrong (or referred to
something found near one of its 9 call sites rather than inside the function), and `tribe+0xC1F`'s
actual writer is still not located - its value is set per-tribe at scenario load from the level
file's own player-type data, not written by this queue machinery. **This queue is tribe-wide, coarse-grained event plumbing (session lifecycle,
and very plausibly the AI/network command channel) - it is not how per-unit move/attack orders are
issued.** Ordinary orders go straight through `group_alloc`/`order_set` as already documented above;
the player's actual click→order translation remains unlocated, now with a large neighbourhood of the
exe ruled out as its location. Next place to look: mouse/cursor-polling code, not yet approached
from this angle.

**A related, unresolved thread**: what makes a unit unselectable while being preached at (a real
in-game rule: the preacher stays selectable, the person being preached at does not) was also chased
this session and not settled. The one "can select" gate found, `can_select(unit, mode)` (0x4E3430,
tested only by `unit+0x10` bits 0x80/0x800), is called from ~18 sites, all inside `process_tribe_cmd`'s
own range (so itself not the general selection path either). Of the 8 places in the whole exe that
set those two bits, one is inside the kind-33 preach handler (0x43C7A0) - but it sets the bit on the
PREACHER, not the target, while the preacher is in its approach/face substates - which contradicts the
observed rule rather than explaining it. None of the 8 sites fall inside any fight/pre-fight function
or inside state-5/state-23's own per-turn handlers either. Left open (kept to static analysis); a live
check (watch `+0x10`/`+0x7A` on both participants across a real sermon) would settle it quickly.

**All 31 kinds**, decoded this session from `order_execute`'s own dispatch table (0x432D18 - most entries are a
trampoline that calls out to a separate handler; "inline" means the trampoline IS the whole handler):

| Kind | Handler | What it does |
|---|---|---|
| 3 move | 0x4336C0 | arrival check against the group's own target (above) |
| 4 follow a unit | 0x433800 | read 2026-12-24: walks to the target unit (+0x72), re-aimed as it changes cell; a target inside a building -> to that building's door; within 440 per axis of the destination it runs the auto-attack check, within 312 done; done too when the target is gone. Every 4 turns. No issuer found |
| 5 | inline | unconditionally "done" - a no-op placeholder |
| 6 "go near X" | 0x495520 | reusable approach utility, allocates its own fresh kind-3 order |
| 7 | 0x4340A0 | not traced |
| 8 enter building | 0x434610 `go_into_building` | |
| 9 | inline | arrival check against a SECOND position pair (+0x4F/+0x51, distinct from the group's own target), gated by a turn-parity bit; optionally calls 0x4D58C0 on arrival - "reached an alternate/work position", pairs with kind 10 as its "doing" half |
| 10 | 0x497A30 | not traced (paired with 9 above) |
| 11 "join/hold a melee ring" | 0x519F10 | traced this session - see "Melee ring order (kind 11)" below |
| 12 | none | jumps straight to the shared tail - a true no-op kind |
| 13 | 0x439A00 | not traced |
| 14 | inline | unconditionally "done" |
| 15 | 0x439D30 | door/throw point - the spy arson/firebrand sequence, AI and player (spies only, click an enemy building) - "Spy disguise and infiltration" |
| 16 | inline | reads a byte from the group's own target, passes it to 0x4DE760 (the disguise-application primitive) - LIVE-CONFIRMED as the player's own disguise command, issued by the HUD tribe-square click through the pointer-action command family into the unit's secondary order slot ("Spy disguise and infiltration"); if the unit's own +0x9F resolves to another live unit, calls 0x4DE740 and writes its result into THAT unit's own tribe field (+0x2F) - a strong, not independently confirmed lead for Convert/Hypnotism's actual "switch tribe" application |
| 17 | 0x43A4D0 | cell-rounded approach, shared with 31/32 below; issuer traced a later session - a preacher-specific branch of `0x4CE2C0`, an AI-only per-tribe tasking sweep (`maybe_ai_func_1`), see "Preacher conversion"'s open questions |
| 18 | 0x433A10 | not traced |
| 19 attack (generic) | 0x51A2A0 | "Starting a melee" |
| 20 | inline | unconditionally "done" |
| 21 attack (auto-scan) | 0x51A2A0 | same handler as 19 |
| 22 board a vehicle | 0x435160 | target vehicle id (+0x72), its cell when ordered at group +8: walk to its exit point (a balloon: to it), board within 312 per axis (balloon: radius + 56); from another vehicle within 568 per axis, hop across; gives up when the vehicle is 10+ half cells from that cell or full (corrected 2026-12-23: not an attack half; rev/vehicles.md "The ferry trip") |
| 23 get off | inline-ish | 0x435550(unit, group-target, force 1) then "done": a rider gets off at once, at the point 768 towards the target when plain land, else at its vehicle's exit point (2026-12-23, rev/vehicles.md "Vehicle passengers given an order") |
| 24 | inline | unconditionally "done" |
| 25 | inline | re-runs kind 3's own arrival check first; on arrival, walks a linked chain of class/type 10/0x10 controllers clearing one's own +0x70 field on a match - "arrive, then detach from whatever controller (formation/vehicle/worship group) is tracking you" |
| 26 | inline | unconditionally "done" |
| 27 | 0x43BCC0 | not traced; the order `PRAY_AT_HEAD` gives on a prayer head (rev/ai.md "PRAY_AT_HEAD (task 26)") |
| 28 | 0x51FCE0 | see the table above (0x1C) |
| 29 | inline (0x432961) | **Fully traced a later session, chasing "guard between markers"**: target is a UNIT ID (not a position) - on first entry, computes a destination from that reference unit's CURRENT position ONCE (snapping to its building's door point if it's standing on one), then just waits; every other tick, checks arrival within 56 units and, on success, stops the unit and plays a per-type "arrived" pose (`0x4D4EE0`). Done once the REFERENCE unit's own `+0x7A` becomes nonzero (meaning not traced). Reads as "go to wherever unit X currently is, settle, until X signals something" - a general escort/regroup primitive, NOT a continuous follow (the destination is never re-read after the first tick) and not itself a multi-waypoint patrol. Its own issuer could not be found (checked all 38 literal `order_set` kinds, the multi-unit spell utility, and the one other dynamic-kind call site - none produce kind 29) - still open. See "Guard controller" below for why this doesn't settle guard/patrol either. |
| 30 "alarm" | 0x43DAA0 | given to a tribe's buildings by 0x443B40; completing one has a worship-adjacent side effect in `group_release` (above) |
| 31/32 building-visit | 0x43A4D0 | shared with 17 above; 31 is NOT the disguise command (an old mistake, corrected - "Spy disguise and infiltration") |
| 33 use vault | | shaman only: open a vault of knowledge, fire its trigger, sink it - "Vault order, guard-post groups and the multiplayer flag" (not a preach order) |

A free slot's kind byte is 0 (kinds 0-2 never occur - below the dispatch table's range).

**Kinds that walk without a route** (traced 2026-12-15): on (re)entering an order, 0x432DF0 also copies bit 0x1000
of the kind's flag word (0x5A7DC0 + 22 x kind, dword at +0xA) into the unit: set -> unit `+0xC` bit 0x2000000
cleared (no route planning), else set. Kinds **11** (melee ring / guard post), **12** (no-op), **19** and **21**
(attack, generic and auto-scan) have it, so attackers and guard posts steer straight at their target and only
side-step; every other kind (move 3, enter building 8, the work kinds, ...) plans a route (rev/people.md "Route
planning and following").

### Order validation: invisible enemies, wildmen, empty trees [exe]
Traced 2026-12-08. Each frame the cursor context is turned into one candidate order kind,
validated; a click (ui_cmd 0x7E/0x7F) queues it as tribe_cmd 0x37-0x3E/0x57-0x5E with the kind, the
target and the clicked cell. A kind is offered only when a selected unit's type is in its type mask (persons 2-7
for move 3, attack-cell 19 and attack-person 28; braves only for gather 7). Candidate order: hovered enemy person
-> 28, hovered wood source -> 7, an enemy person standing still on the pointed cell -> 19, default -> 3 (move).

```text
hovered person: any other tribe's person (allies included) -> attack this person (kind 28)
                tribe 0xFF (wildman) -> no attack context
pointed cell: each person on it with a tribe, not the player's, not counting as the player's (a disguised spy),
              and not moving -> attack this cell (kind 19)         # no visibility test here
nothing matched -> move (kind 3)
```
- **Invisible enemy**: an invisible enemy (not the player's, and the player tribe lacks the free-spells cheat bit)
  is not drawn, and hover is only found while drawing, so it can never be hovered: no attack-person order on it.
  Standing still on the pointed cell, it still arms the attack-cell order and the attack cursor animates, but that
  order's target check rejects invisible people, so the units walk there and fight nobody. The only
  per-tribe "sees invisible" flag is the free-spells cheat (`+0x93D` bit 0x8), which draws them translucent and
  makes them hoverable. An attack-person order given while the enemy was visible has no invisibility test in its
  path (inferred from the missing checks), so it probably keeps going.
- **Wildman**: no attack kind can be armed on one (tribe 0xFF skipped on hover and on the cell walk), so the click
  is a plain move with the move cursor. The target check also rejects tribe 0xFF.
- **Allies**: the attack-person order can be armed on an allied person (no alliance test).
- **Empty tree**: the gather order holds no tree, only the clicked cell and a tree/pile marker. An emptied tree is
  removed or becomes a dormant stump (scenery type 0x11, not a wood source), which arms no gather order (move
  instead). On arrival the brave searches rings 0..8 around the order cell (MWSEARCH, ring 0 = the clicked cell),
  trees only for a tree click, piles only for a pile click, then any wood source; if its target disappears it
  searches again around the same cell; when nothing is left it finishes. The stock is never checked; a standing
  tree always has at least one load.

### Hidden cheat/debug clusters within `process_tribe_cmd`'s ~76 cases [exe, unconfirmed]
A few of the "cheats, debug toggles" cases mentioned above were pinned down further this session:
- **A hidden developer cheat text-entry overlay** ("BYRNE", named from an already-identified unlock command):
  two more of the ~76 cases share its exact message-template/helper call, suggesting they belong to the same
  hidden subsystem rather than being independent player-facing settings (one of the two also carries a 0-4
  numeric threshold byte that could otherwise look like a "game speed" option).
- **A small cycle-forward/backward stepper** (announces its new selection by name via a message table, range
  0-4 or 0-32 depending on a flag) with no cheat-template signature - plausibly a real, if minor,
  cycle-through-a-list feature; what list it selects from was not identified.
- **A start/stop pair** showing a banner through the same shared dispatcher the watchtower alarm above uses -
  plausible real feature, but neither the banner text nor the trigger for the "start" half was identified, and
  no caller was found for the "stop" half at all.
- **A per-tribe flag toggle**, sibling to the already-documented "unlimited mana" cheat flag (same flags field,
  a different bit) - round-trips cleanly through a dedicated command, but what the flag actually gates is not
  confirmed.
- **A 16-bit word, toggled bit-by-bit by a cluster of roughly 16 of the ~76 cases** (plus 8 more that share one
  handler and read a bit of it back) - looks like a HUD/debug-overlay visibility bitmask (one bit per panel),
  i.e. likely original-developer debug tooling rather than a player-facing feature. A live-memory check (toggle
  a bit, see what (dis)appears on screen) would settle it before ruling it out for good.

None of the above currently has enough identified player-facing behaviour to warrant a TODO.md entry on its own
- flagged here in case a future session resolves what any of them actually does.

### Cheat flags [exe]
Traced 2026-12-08.
- **"Blow Damage Off"** (cheat menu item 39, `level_flags_2` mask 0x04000000): no damage at all while set
  - people, a burning person, buildings (combat and explicit), vehicles, the Angel of Death's fights and throws.
  Only the cheat menu (BYRNE cheats) writes it; default 0.
- Other menu items whose names were wrong in the command catalog: 37 "Auto Guarding Off", 45 "Local Drag Select
  Off", 69 "Human Shaman Omnipresence", 70 "Owned Target Select".
- Triggers: when a fired trigger's target has another trigger on its cell, the firing code meant to enable that
  other trigger sets the firing trigger's own enabled bit instead (a bug), so no trigger ever enables
  another; a `StartInactive` trigger never fires ("Level triggers: walk-in, timed, tribe gone, firing and
  re-arming").
- Selection: drag-box (tribe_cmd 0x6D replace / 0x79 add, box clamped to ±0x2800 per camera axis) and group keys
  (Shift + n store, n select, Alt + n camera to the first member) only take the tribe's own selectable people and
  its occupied vehicles; no fog or visibility test.

### Vault order, guard-post groups and the multiplayer flag [exe]
Traced 2026-12-08.

**Order kind 33 is "use a vault of knowledge"** (handler, shaman only: kind mask 0x80). The pointer
context gives it when a building of type 18 (vault) is under the pointer and the selection holds a shaman
(cursor context bit 0x80000; a prison, type 19, sets 0x200000 instead); in a mixed selection only the shaman
takes it. It is the only issuer found (no `order_set` call passes 33; the native AI was not checked).
```text
target = the vault; trigger = the class-6 type-6 object on the vault's cell
1: walk to the vault's door point (no trigger left: done); on arrival: vault already open -> 4, else 2
2: stand at the door; when the trigger's gauge is full -> 3; pushed away -> 1
3: sound 0x9F, the vault mesh morphs open over 40 turns -> 4
4: walk to the vault's anchor point -> 5
5: 24 turns, then request the trigger to fire -> 6
6: 24 turns -> 7
7: walk back to the door point -> 8
8: sound 0x9F, vault state 5 (sinking), mesh morphs closed over 40 turns -> 9
9: walk 1024 units out from the door, perpendicular to the vault's facing -> done
abort: a vault with no trigger left starts sinking; an open mesh is closed
```
Earlier text that called it a "preach order" is wrong.

**A guard-post group (kind 11) ends when its cell becomes unusable.** The handler itself never reports done, but
the per-turn group sweep re-checks the group's cell every turn (no building, plan or flag-0x4
cell, all land, all four quarter-cells walkable). When the check fails, the group is marked lost, the guard post
marker on that cell is deleted, and the units advance to their next queued slot. So with several guard posts
queued (Ctrl to keep placing, up to 8 per tribe), units hold the first until a building or plan is put on its
cell or its ground turns steep or wet. Nothing else ends it except a new order or death.

**The global game-flags bit 0x8 is the multiplayer-game flag.** One setter (the network lobby start) and one
clearer (leaving a game); about 100 readers, all consistent: the reservoir delay is 50 turns instead of
1000, the cheat keys are disabled, the statue-to-AoD gift effect deletes itself (no winged-death angel from a
totem in multiplayer). Older "cheat/debug flag" names for it are wrong.

**The panel re-hide countdown byte** (set to 4 at the end of a discovery cinematic) is read only by the
recorded-command playback: during playback it re-hides the panel 4 turns after the cinematic. In normal play it is
never read;
there is no "panel kept open 4 turns".

### Formations [exe]
A group move does **not** spread its units across different points: every unit in the same command group reads
the identical target out of the shared record (above). The only spacing mechanism is a **formation**, a class-10
controller (type 1/6, `process_formation_unit` 0x501000) that a unit joins or creates for itself
(`add_unit_to_formation`, 0x5018C0) whenever **both**: a global flag (0x895DA6 bit 0x4, read-only everywhere
found - not traced where it is set, plausibly a per-level/option byte) is **CLEAR** (corrects the previous
draft, which had this backwards - verified against the raw opcode this session: the code jumps PAST the join
call when the bit is tested nonzero, i.e. it reads as a "formations off" switch, normally clear), and the unit's
own `+0x76` bit 0x8 is set, which `order_execute`'s shared tail copies (0x432DF0) from bit 0x10 of byte+0xA of
the *current* order
kind's 22-byte flags record (0x5A7DC0, indexed by the **raw** kind value, not kind−3 as the code-dispatch table
is).
```text
"wants formation" (0x5A7DC0 byte+0xA bit 0x10) is SET for kinds: 3, 4, 7, 9, 20, 22, 25-30, 41, 42
                                                  CLEAR for kinds: 8, 19, 21 (enter building, both attack kinds)
```
So **move** (kind 3) can trigger formation spacing; **attack** (19/21) never does - confirming our own attack
dispatch (giving every selected attacker the identical target, no spreading) already matches the original, while
our move dispatch (grid-based spot search, "Impact on our specs") does not model formations at all.

`add_unit_to_formation`'s preconditions: not already in one (`+0x76` bit 0x20), a 24-turn retry cooldown (`+0xAB`)
at 0, `+0x5F` nonzero, `+0xD` bit 0x8 clear. It looks for a compatible existing controller
(`find_formation_for_unit`, 0x501AB0, criteria read later: "Joining and the leader" below) or creates one, seeded
from the unit's own order target. `process_formation_unit` then holds up to 12 members at a fixed
`(dx, dz) × 16`-unit slot offset around the controller's own position, dropping a member that strays ≥ 568 units
off its slot with a bad heading and an unreachable path (0x450450), jittering the controller's own heading
periodically. Whether several units given one move order are placed into the SAME new formation together, or join
one at a time as each clears its own cooldown, is not traced (live check: give several units one move order where
the flag is on, and watch whether `+0x76` bit 0x20 flips for all of them on the same turn). **Resolved 2026-12-13,
read from the disassembly - see "Formation membership: exact type match, never mixed" below: together, the same
turn.**

### Formations, guard posts and sidestepping [exe]
Traced 2026-12-08. Corrects "Formations" above and the "patrol points" reading in "Command groups".

**The 8-slot mechanism is placement queuing, not patrols.** Its two callers: placing a building plan while
followers are selected (each plan fills the next slot with kind 6 "work on target", braves only, run in turn), and
placing a guard post / camp fire (build slot 8, type 17; tribe_cmd 0x62): kind 11 at the clicked **cell** with scan
radius 6, 6. The cell may not hold a building or plan, so a guard post never targets a building. Engagement is
reactive only (the ring's companion scans 6 × 6 cells). Kind 11 never reports done, so with two guard posts queued
the units hold the first.

**Marker guard groups** (task 24): orders go through the AI template queue to the selected recruits (state 14 sets
the selection bits), then every state-14 person is released to its default state. Two markers: a guard ring at each
(slot 0, slot 1), so statically the group holds the first; one marker: preachers move there, then a guard ring for
all; with the "only stand at markers" field: enter the building on the marker's cell, else move there.

**Formations** (cheat "No Formations" off by default):
```text
join: not in one, cooldown 0 (every attempt sets 24), moving, not sidestepping, >= 24 turns walked
  existing controller: same type, |dx|,|dz| < 2104, heading within 113/2048, a free slot (max 11 members),
                       the first free slot (lowest index) no farther from the formation's target than the
                       joiner is from its own (squared distances, 64 slack; "Joining and the leader" below)
  else create: rings 0-3 around the unit, same tribe and type, state 10, same order intent, heading within 113;
               needs >= 2; leader = closest to its own target; controller at the leader, fixed heading, speed
               SPEED + SPEED/16; all candidates enlisted the same turn (later units join one at a time)
slots (x16 units, rotated by the heading): grid 4 rows x 3 (rows 0/288/576/864 behind, columns centre, ±288);
       wedge (units of 128): tip, arms (±1,-1)(±2,-2)(±3,-3), back row (0,-3)(±1,-3)(±2,-3)
rhythm: timer 32 + rand&31; at 0, 1/8 chance -> wedge for 64 turns, then grid with timer 24 + rand&7
drop a member: gone, blown or sidestepping, within 568 of ITS OWN order target on both axes, heading off by > 113,
               or > 2048 units from its slot; dropped members get cooldown 24 and walk on alone
<= 1 member: dissolve. member speed: at its slot (72) the controller's if the leader is in place, else wait;
             away: its own SPEED x 1.5, heading snapped
advance: when the leader is within 72 of the controller point, the point moves on along the fixed heading
```
So the formation advances in a straight line; the heading never jitters (the earlier "jitter" is the grid/wedge
switch).

**Joining and the leader** (traced 2026-12-15, `find_formation_for_unit` 0x501AB0, `process_formation_unit`
0x501000, `formation_enlist_marked` 0x501E90). Controller fields: `+0x57` target (the creating leader's own order
target `+0x53`, copied once), `+0x5D` fixed heading, `+0x5F` speed, `+0x2D` required person type, `+0x68` member
count, `+0x69` first free slot index, `+0x6A` 12 member ids (word, slot order), `+0x82` 12 slot offsets, `+0x3B`
shape (0 grid, 1 wedge). There is **no leader field**.
```text
join an existing formation: the FIRST controller in the tribe's formation list (tribe+0x88D) passing
    active, required type == joiner's type, |dx|,|dz| < 2104 (controller point), heading diff < 113,
    f = first free index (+0x69) < 11
    d_slot = dist2(controller target, controller point + slot_offset[f] * 16)     # 0x450450, squared, wrap-aware
    d_self = dist2(joiner's own order target, joiner position)
    d_slot - d_self <= 64
  -> joiner written into slot f, count +1, first free recomputed, +0x76 |= 0x20, +0xC |= 0x200000,
     one-off +0x5F = controller speed / 2
create: the leader is written first (slot 0); then rings 0-3 are re-walked around the SEED (the walker whose join
    attempt failed) and every marked candidate takes the next free index in scan order (ring by ring outward,
    within a cell its unit chain order)
leader = whoever is in slot 0 (grid front centre / wedge tip); never stored, never re-picked by distance
after a drop (member count went down this turn):
    for each column c in 0..2 (slots c, c+3, c+6, c+9), front to back: an empty slot takes the first occupied
        slot behind it in the same column
    slot 0 still empty (centre column emptied): slot 1 if occupied, else slot 2, moves into slot 0, and that
        member's old column closes up the same way (0x501FF0)
    every member re-targeted to the controller point + its (new) slot offset
point, heading, target and speed: those of the first leader, never re-read
```
- The "<= 64" test compares two squared distances to the destination (64 squared units, at most 8 units of slack):
  **a walker joins only if the slot it would take is no farther from the destination than it already is.** A
  walker already ahead of that slot never falls back to join; a straggler behind or level with it joins and
  hurries up (SPEED x 1.5).
- **Slots are given by index, never by proximity: a joiner takes the lowest free index.** Slot 0 is always held
  while the formation lives and holes are pushed to the back of their column, so the lowest free index is the
  front-most row with a gap, row by row: in the grid each row is centre, then the heading-512 side, then the
  heading+512 side (0x501700); in the wedge the index order is 0 tip (0,0); 1 (-1,-1); 2 (+1,-1); 3 (-2,-2);
  4 (+2,-2); 5 (-3,-3); 6 (+3,-3); 7 (0,-3); 8 (-1,-3); 9 (+1,-3); 10 (-2,-3); 11 (+2,-3) (table 0x5D6BC8, units
  of 128). Index 11 is never handed out (the `< 11` test). At creation the seed itself usually gets slot 1.
- The leader chosen at creation (`formation_find_leader` 0x501C00: true distance 0x4503F0 to its own order target,
  strictly smaller replaces, ties to the first in scan order) only decides who is put in slot 0 first. **When it
  drops, the member directly behind it in the centre column steps up (slot 3, else 6, else 9); only when that
  column is empty does slot 1, else slot 2, step across.** In the wedge, slot 3 (the left arm's second place)
  moves to the tip. Every member behind any hole moves up one row in its column.
- **The block keeps its course and does not dissolve** until 1 or 0 members remain (each released with cooldown
  24, re-aimed at its own target; controller freed). **It pauses briefly**: the point advances only while the
  slot-0 member is within 72 of it on both axes. After a re-pick the new leader is a row behind (288 in the grid,
  128-256 per axis in the wedge), so members at their slots wait (speed 0) while the new leader and everyone who
  moved up walk to their new slots at SPEED x 1.5; the march resumes once the new leader reaches the point.
- In practice the leader most often drops by coming within 568 of its own target, so a formation peels off from
  the front, each new slot-0 member dropping in turn, until one is left and it dissolves (seen live, "Formation
  membership: exact type match, never mixed").

**Sidestepping** (every walker, panicking people included): a refused step (building, flag-4 cell, steep quarter,
water) triggers a search of headings ±170, ±340 ... ±1020/2048, alternating sides, at speed s then 2s; the first
legal one is taken for a short timer that grows with repeated blocks, then the walker re-steers to its heading.
With none legal it stands (or slides if on a steep quarter). A panicking person thus slides along walls and coasts.

**How long the way round is kept** (traced 2026-12-23, `walk_sidestep` 0x4E9720, its per-walk-turn tick 0x4E9950
called from person physics 0x4E7061, reset 0x4E9B40). Fields: `+0x61` detour timer (word), `+0x66` block count
(byte), `+0x65` clear turns (byte, walk turns since the last detour ended or the last route plan, cap 100).
```text
refused step:
    if clear > 64: count = 0; request a replan (+0xC bit 0x80000000, served next turn unless in heading mode)
    else count = min(count + 1, 48)
    first side: count even -> -170 first, odd -> +170; tries k = 0..10: (−s)170, (+s)170, (−s)340, ... ±1020
    first legal try k: heading = its angle; if timer <= 0: timer = (count + 1) * (k / 2 + 1) / 2   (integer)
        (a block during a running detour only changes the heading and bumps the count)
walk turn while detouring: timer -= 1; at <= 0: detour over (+0xC bit 0x800 off, re-steer 0x1000 to +0x57),
    clear = 0
walk turn otherwise: clear = min(clear + 1, 100)
count = 0 and timer = 0 (0x4E9B40, ~39 callers): a new order (0x432DF0), the replan served (0x4D42A0),
    state entries
```
- The timer is in walk turns: the first block after an order or plan (count 1) keeps the way round k/2 + 1
  turns (1 for ±170 up to 6 for ±1020); count 2 gives 1, 3, 4, 6, 7, 9; at the cap (48) 24 up to 147 turns.
- The count grows over every block met within 64 walk turns of the previous detour's end; a block after more
  than 64 clear turns starts again at 0 (a 1-turn detour at ±170: (1 × 1) / 2 = 0, over on the next tick) and asks
  for a new route, so a walker that meets a fresh obstacle far into its walk replans (corrects "a refused step
  never replans", rev/people.md "Route planning and following"; heading-mode walkers, the attack kinds, only
  side-step).
- A walker standing on a building cell (cell flag 0x2) takes a separate branch: +0xC bit 0x20000000, timer 0, and
  each tick it heads for that building's door point (0x4044B0) until off the footprint.
Sound 0x51 (`v_onfire01..03`) is a **scream**, played every turn of a panic run or a burn with no sound attached.

### Formation membership: exact type match, never mixed [exe]
Traced 2026-12-13 (user question: formations looked mixed - braves, warriors, preachers together - in the original;
settles which field "same type" means in both the join path and the create path above, before a coding session
implements formations in `game-core`).

**Both candidate scans compare the same field: the PERSON's own `+0x2B` TYPE byte** (1 wild, 2 brave, 3 warrior,
4 preacher, 5 spy, 6 firewarrior, 7 shaman - pop3-rev's `docs/unit_types`) - never the controller's own class-level
type (1 at creation, see below), never a broader category:
```text
join (find_formation_for_unit/0x501AB0): candidate's +0x2B == controller's own +0x2D - a repurposed generic
  sub-state slot the controller does not otherwise use, seeded once from its creating leader's +0x2B
create (formation_find_leader/0x501C00, the ring 0-3 scan - previously mis-cited as find_formation_for_unit in
  "Open questions" below, a different function, 0x501AB0): candidate's +0x2B == the seed unit's own +0x2B,
  read once before the ring walk
```
The TRIBE match is structural, not a separate runtime check inside either loop: the candidate list `find_formation_
for_unit` walks is already single-tribe (`tribe+0x88D`, the per-tribe formation-controller list head), and the ring
scan compares the candidate's own `+0x2F` to the seed unit's. So a disguised spy - still TYPE 5 at its own `+0x2B`
no matter what it is disguised as, "Spy disguise and infiltration" - is matched on its REAL tribe and type here,
never on its disguise; it can only ever join or form a formation with its own tribe's other spies.

**A formation can never hold mixed person types.** A brave only ever joins or creates with other braves, a warrior
only with other warriors, and so on. The user-remembered "mixed block marching together" is several formations -
one per type - all seeded from the same move order, starting the same turn (below) and marching at the same fixed
heading toward the same destination: never literally one shared controller, but visually indistinguishable from
one when, say, braves and warriors are selected together and sent to the same spot.

**Several units given one move order that end up CREATING a new controller are enlisted together on the SAME
turn, not one at a time** (resolves the open question in "Formations" above). `add_unit_to_formation`/0x5018C0
tries `find_formation_for_unit` (join) first; only on failure does it call `formation_find_leader`/0x501C00,
which marks every ring-0-3 candidate matching tribe/type/state 10/heading (`+0x14` bit 0x10) and picks the one
closest to its own order target as leader (needs >= 2 total, counting the seed unit). `add_unit_to_formation`
then allocates the controller itself (`alloc_unit(class=10, type=1, tribe, pos)` - a controller is type 1 at
birth, never type 6 from this path) at the LEADER's position, seeds `controller+0x2D` from the leader's own
`+0x2B`, and immediately calls `formation_enlist_marked`/0x501E90, which re-walks the same ring and enlists every
candidate `formation_find_leader` had marked - up to 11 members, before the triggering unit's own turn ends. A
unit alone in its ring (no compatible candidate) just fails the attempt and retries after its 24-turn cooldown.

**Controller speed is fixed at creation from the LEADER's own type, never recomputed per member.**
`add_unit_to_formation` reads the per-movement-profile table (0x1A-byte records, SPEED at record+4) indexed by
the LEADER's own movement-profile byte, computes `SPEED + SPEED/16` once, and stores it on the controller (already
given in "Formations" above; this session traced WHOSE speed it is). Since every member necessarily shares the
leader's exact TYPE by construction, every member's own movement-profile SPEED is identical to the leader's -
"at slot: the controller's speed" and "away: its own SPEED x 1.5" can never actually disagree on which type's
SPEED is in play, because a formation is never mixed. (The leader itself also gets a one-tick transient
`+0x5F = controller_speed / 2` right at creation, overwritten by `process_formation_unit`'s own rule next turn -
a creation-only easing value, not otherwise documented.)

**Which person kinds can join at all**: any class-1 person currently in state 10 ("carrying out an order", the
default ongoing state for every type except wildman and an active Angel of Death - pop3-rev's `person_states.tsv`)
whose current order kind "wants formation" (move, kind 3, among others - "Formations" above), not already in one,
past its own cooldown/24-turn-walked gates. Covers brave/warrior/preacher/spy (disguised or not)/firewarrior/
shaman alike - the type match above is what keeps them apart, not eligibility.

**Wildman** (traced 2026-12-15, static): **no path sets a wildman to state 10, so a wildman is never a
candidate.** Both entry points need state 10 (`add_unit_to_formation`'s only caller is `order_execute`'s shared
tail, the state-10 handler, 0x432A4E; the ring scan marks only `+0x2C == 10`). Every person state write was
checked: the three literal state-10 writes in the exe are none on a person (0x4791E0, 0x50288E, 0x50CEA0); no
register-sourced write or `set_state` call gives 10; every table-driven default comes from the per-type table
0x5A7064 (50-byte stride: wildman 8, brave..shaman 10, angel 28; 0x402E30 only swaps the shaman to 0x27 under a
flag); the saved-previous-state restores (`+0x7D`) only give back a state the wildman already had. A converted
wildman stops being type 1 before it gets the brave default 10. Live: no type-1 person was seen in state 10 in
about 4 000 turns of level 1 (weak evidence: few wildmen, none pushed or converted).

**Vehicle passenger** (traced 2026-12-15, static; **corrects** the earlier inference here that a passenger sits
off the per-cell unit list): **a seated passenger stays in the cell chain, so the ring scan reaches it.**
`board_vehicle` (0x4657D0) neither unlinks the person from its cell's unit chain nor changes its state or order,
and `vehicle_seat_sync` (0x465EA0) moves each passenger to its seat through 0x4EE580, which unlinks the unit from
the old cell's chain and links it at the head of the new cell's chain on every cell change. So a passenger is
always in the chain of the cell its vehicle is over, which the ring 0-3 scan (cell array 0x8A03E4, head at cell+6,
next at unit+0x20) walks with no aboard test. It is then marked if its own gates pass: active, same tribe and
type, state 10, a live order in its current group slot, not in a formation, `+0x76` bit 0x8 (kind 22 has it, and
the `order_execute` tail copies it every run), heading to its target within 113 of the seed's. Boarding keeps
state and order, so **a passenger can be marked and enlisted** `(unverified live)`. It can seed a formation itself
only with `+0x5F` nonzero, `+0xD` bit 0x8 clear and `+0x65 >= 24`, not traced for a seated person. Once enlisted,
the seat sync re-places it every vehicle turn, so it cannot follow its slot and would most likely be dropped by the
"> 2048 from its slot" or heading rule `(unverified)`. `order_execute`'s aboard (`+0x9F`) branch near its entry
(0x432629, 0x4326D0: an order kind with flags byte +0xC bit 0x4 checks the vehicle via 0x466F30 and may disembark
via 0x466C80) is not traced further.

**Confirmed live 2026-12-15 (level 1, `D3DPOPTB.EXE`, pop3-rev `scripts/watch_formations.py`):** warriors and
braves selected together by one drag box and given one move order over open ground made **two controllers on the
same turn, one per type, never mixed**:

| Order (turn) | Selected | Controllers created (turn) | Members |
|---|---|---|---|
| 13662 | 6 warriors | one, `+0x2D` 3 (13685) | 6 warriors |
| ~14240, target ~1.5 cells away | 6 warriors + 4 braves | `+0x2D` 2 and `+0x2D` 3 (both 14265) | 4 braves; 1 warrior (the others had already arrived) |
| 15629 | 5 warriors + 4 braves | `+0x2D` 3 and `+0x2D` 2 (both 15652) | 5 warriors; 4 braves |

- **Formations appear 23 turns after the order**, in both clean runs, not at the order: consistent with the seed
  gate `+0x65 >= 24` (turns since the order; the link is inferred, the delay was exact twice). On a short walk the
  people are already near the target by then, so the formation lives only a few turns: members drop one by one as
  each comes close (5 -> 4 -> 3, 4 -> 2) and the controller is freed at 1 or 0 members - the peel-off of "Joining
  and the leader" above.
- Person `+0x76` bit 0x20 is set while a member and cleared on the drop; bit 0x8 was set on all of them. The
  controller's owner byte `+0x2F` is the tribe. Controller ids are reused from the thing pool (nothing more).
- Not tested live: a vehicle passenger (level 1 has no boat hut), a wildman pushed or converted.

### Guard posts (the camp fire) [exe]
Traced 2026-12-08. **The "camp fire" is the original's Guard Post**: build slot 8, building type 17, mesh 7 = the
camp fire model (bank-0 object 0); tooltip and encyclopaedia text "Guard Post" (texts 776, 848, 1004: no wood,
placed anywhere, invisible to the enemy, followers circle it, Ctrl chains posts, Shift + right click removes it).
```text
placement (tribe_cmd 0x62): the cell must have no building or plan, all land, all 4 quarter-cells walkable
        (the 384 slope rule), no scenery except a stump, no post already there
    selected followers get a guard order (kind 11) at the cell
    own unselected people standing on the cell are scattered (person state 43, a 12-turn run)
    the marker object (class 10 type 0x10) is created only for the LOCAL player: other tribes never see it
marker, every turn: ground light; smoke puff (7/3) at the throttle rate; looping sound 0xC0
    age += 1; age > 3000 (about 250 s) or the cell no longer all land: deleted
    guards on the post reset its age every 256 turns, so a guarded post never burns out
count: smoke throttle every 2 turns (<= 12 posts), 4 (<= 21), 8 (<= 32), none above; at 64 posts the
    oldest (else the farthest) is deleted
```
- Guards stand on a **ring of points** handed out by a per-turn pass over kind-11 groups (`0x4EF7F0`, from
  `main_loop_inner` 0x4EC91A), around a ring controller (class 10 type 0xA, init 0x5027E0: at the post's cell,
  scan radius `+0x76`/`+0x77` 6 cells, ring radius `+0x74` = 608, state `+0x2D` 0) that the first guard past its
  approach creates (0x519F10). Traced 2026-12-23; corrects "guards all aim at the post's centre, radius emergent".
  A group ends as "Vault order, guard-post groups and the multiplayer flag" describes.
```text
members, every turn: own-tribe persons in state 10 within 4 cells of the controller's cell whose current group
    is kind 11 on this controller and past its approach (+0xA9 != 0); n = their count, chained through +0x74
controller state (+0x79 / +0x7A timers, +0x26 ring angle):
    0 hold: 6 turns, then r = rand & 31: r < 2 and n >= 6 -> 4; r < 4 and n >= 4 -> 2; else -> 1
    1 turn: angle += 45 a turn for 6 turns, then 0
    2 shrink: angle += 45, radius -= 57 a turn down to 152, then 3
    3 grow:   angle += 45, radius += 57 a turn up to 608, then 1
    4 wave:   every 2 turns the next slot index (from 0) dances (person sub-state 3, below),
              until the index passes n or 100, then 1
points, when n changed or the state is not 0: m = min(n, 100) points, point i at angle +0x26 + i * (2048 / m),
    controller position + (sin, cos) x R. R = the ring radius, unless one of the 3 x 3 cells round the post
    fails the guard-cell test (0x43D960: no flags 0x604, land, 4 walkable quarters): then each side's radius is 224
    if one of its 3 cells failed, else the ring radius, R blended between neighbouring sides by the angle
slots, only when n changed: each member in chain order takes the nearest free point (squared distance
    0x450450) into +0xAE; none free (n > 100): a random point
each member: farther than 12 on either axis from its point: steer at it (0x4E9DD0), sub-state 1; there: hold
    (sub-state 2), facing a quarter turn from the bearing to the controller; every 16 turns more than
    (6 + 2) x 256 = 2048 from the controller: walk back to it
```
- **The dance** [exe] (read 2026-12-29) is the flattening jump: VSTART 12 (crouch, arms up, jump) from its first frame
  for brave, warrior, preacher, spy and firewarrior alike; one carrying wood stands holding it (VSTART 10), the
  shaman plays her idle (VSTART 53). Only a guard within 12 units of its point dances, and it goes back to holding after
  frames x (draw-class step + 1) turns: 4 turns, a firewarrior 8 (its frames last twice as long), the shaman 5, a
  wood carrier 1. The next guard starts 2 turns later, so neighbours overlap.
- So for 1, 4 or 12 guards alike the ring is 608 from the post's cell centre (1.2 cells; 224 on a side next to an
  unusable cell), the guards evenly spread (2048 / n apart), arriving within 12 per axis. The ring turns 45/2048 a
  turn for 6 turns in every 12 (about 47 degrees, the guards walking round with it); with 4 or 5 guards 1 roll in 8
  shrinks it to 152 and back (8 + 8 turns); with 6 or more, 1 in 16 shrinks it and 1 in 16 sends a dance round
  the ring. Nothing caps the guards; past 100 they share points.
- **Measured 2026-12-23** (pop3-rev `docs/cheat.md` "Orders by command injection, guard post ring and give-way,
  live"; a post placed for 3, then 6 braves): the controller appears the next turn at the post's cell centre with
  radius 608 and counts the guards at once; points 608 out, 2048 / n apart. Hold 6 turns, turn 6 turns at +45 a
  turn; with 6 guards shrink (608 to 152 by 57 a turn, 8 turns, still turning), grow (8 turns), dance (slot index
  0..n every 2 turns, ring still), each about 6 % of the rolls and followed by a turn; with 3 guards only hold and
  turn. The points move only while the ring turns. The guards lag: 40-960 from the post (mostly 500-700), more
  than 100 from their point 86 % of the time, cutting across the ring when their point has gone far round, so the
  ring reads as a loose, drifting crowd round the fire rather than people standing on a circle.
- **The scatter** (tribe_cmd 0x62 at 0x440861..0x4408F0, person state 43 0x4E2FE0): on placement, every person of
  the placing tribe on the post's cell, not selected (+0x7A bit 0x80), not flagged +0xC bit 0x100000, and in an
  idle state (per-state flag 0x5A6F79 bit 0x8: states 1, 13, 17, 18, 19, 21, 30; so not someone carrying out an
  order, e.g. a guard already on a ring) enters state 43 (old state saved in +0x7D). State 43: heading mode on a
  random heading (rand & 0x7FF into +0x57), walk speed SPEED + rand % (SPEED / 4) (doubled when bloodlusted, as
  0x4D6660), the walk animation, timer +0x70 = 12; each turn -1; it ends at 0 or on its first refused step
  (+0xC bit 0x800, a side-step), and the person returns to its type's default state, its idle anchor (+0x68, via
  0x405090) reset to where it stands (a building cell's door point if it stands on one). No target point: a
  straight 12-turn run, about 840-1040 units for a brave (file `BRAVE_SPEED` 70), less if blocked. Other tribes'
  people and wildmen stay. Live check: `+0x2C` 43, `+0x70`, `+0x57`, `+0x5F`, start and end `+0x3D`/`+0x3F`.
- Object 12 (bank 2 object 5) is the ground-fire scenery, never the guard post. The torches on objects 190-193 are
  ordinary flame faces of the vault of knowledge mesh (type 18), always drawn; nothing lights them.
- WoodCrack (0x12): a whirlwind hit on a building (25 %) or an earthquake knocking 100 wood off one. BranchSnap
  (0xD4): a whirlwind hit on a tree with at least 100 wood (50 %), on the falling branch effect 7/0x39.
- Trees are not walking obstacles (no walk code reads their cell flag 0x2); they only block building and guard post
  placement. A tree's yaw is the level record's i16 at +0xA, copied once at load and used as the mesh yaw.

### Command groups (the shared order record) [exe]
Selecting several units and giving one order does not copy that order into each unit: they share one **command
group**, a 10-byte record in a fixed array of 800 at `0x938830 + group_id × 10` (confirms and details the
one-line guess already in "Reference": "new command group / give a group to a unit / add an order to a group").
This session fully re-traced the add/remove machinery and the kind-dispatch table - the picture below replaces
and corrects the previous draft in several places (noted inline).

**The queue model, consolidated across several sessions' findings (user-requested summary) [exe]**: each unit
holds exactly **2 kinds of slot**, not a single queue:
```text
PRIMARY   unit+0x9B, ONE slot. Reserved exclusively for self-issued "always-on" autonomous scanning (confirmed
            exhaustively: of 41 group_assign call sites exe-wide, only 5 ever pass slot=-1, and all 5 are
            per-type auto-attack/auto-scan functions - preacher_auto_scan and its 4 siblings). order_execute
            ALWAYS runs primary over secondary when both are populated - primary outranks, it does not erase
            whatever is parked in secondary.
SECONDARY unit+0x8B[0..7], EIGHT independent slots plus a rotating cursor unit+0xA6 (not a FIFO queue of
            sequential tasks from one source - several unrelated systems CAN each hold one standing order
            without clobbering each other). order_execute only ever runs the slot the cursor points at;
            order_advance (0x4366B0), once that slot's order finishes, scans forward from the cursor for the
            next populated, non-stale slot.
```
**Correction, a later session (user asked directly: is slot N always the same mechanism, or does each mechanism
pick its own slot?) - neither, mostly - but one confirmed exception exists.** Surveyed every writer found
exe-wide: ALL 8 numbered player/spell helpers, both idle-dispatch fallbacks (`0x43D0E0`/`0x43D2F0`), the AI
work-scan (`0x4D9B50`), and the per-tribe sweep (`0x41CC20`) hardcode **literal slot 0** (after resetting the
cursor to 0 first) - none of them search for a free slot, and none of them is "reserved" to a slot other than 0.
Non-zero literal slots used across SEVERAL DIFFERENT UNITS (`0x405585`-`0x4055A5`'s 0/1/2, the training building's
own `0x406310` loop) aren't one unit's own second task either - they're one shared group handed to several
different units, each at its own index.

**The one genuine exception, found a later session by chasing shortcuts.md's "Ctrl+Alt + left click (with
followers): patrol points, up to 8" row - `0x4BA9B0`, called from `process_tribe_cmd` (0x440857)**: a per-tribe
counter (`tribe+0xC5C`, capped at 8 - the literal "up to 8") tracks how many patrol points have been set so far.
On the FIRST point of a new sequence (counter == 0), every currently-selected unit (`+0x7A` bit 0x80) has its
ENTIRE order state wiped (`0x436CA0`, the same full wipe the 8 numbered helpers inline). Every call then allocates
ONE shared group (kind 6 "go near X", or kind 0xB/11 "melee ring" reused for a unit-targeted point, depending on
whether the click hit a unit or open ground) and assigns it into **secondary slot `tribe+0xC5C` specifically -
without wiping the other slots first**, for every selected unit; the counter increments afterward. So repeated
Ctrl+Alt+clicks genuinely populate DISTINCT secondary slots (0, 1, 2, …) on the same units, and `order_advance`'s
own already-documented round-robin scan (starting right after the cursor, wrapping at 8) is what then cycles the
unit through all of them in sequence, wrapping back to the start once it passes slot 7. **Corrected 2026-12-08**:
it has only two callers, both placements (queued building plans for braves, and guard posts); it is not a patrol
or "attack this unit" system, see "Formations, guard posts and sidestepping". Older text: **this is the real
"guard/patrol between markers" implementation**, not `guard_control_units` (whose own class-10 dispatch turned out
to be formation-controller enemy-scanning, not movement - see the Guard controller note elsewhere in this
section). Not yet pinned down: the exact unit-vs-ground boolean semantics, what `tribe+0x931` (a precondition this
function also checks) gates, or when/how `tribe+0xC5C` resets for a later, unrelated direct order to the same
units. So: outside this one confirmed mechanism, essentially everything else funnels through secondary slot 0; the
other 7 slots are NOT generally unused headroom as an earlier draft of this note concluded - they are exactly how
patrol points work, just not used by anything else found so far.
**There is no "replace primary and clear secondary" helper** - no confirmed code path ever writes a fresh,
player-facing order into primary. Every "give this unit an order" path found anywhere in the exe - all 8 numbered
player/spell helpers (0x43B180-0x43BB54), the multi-unit spell-target utility, the per-tribe sweep, AND
`order_advance`'s own idle-dispatch fallbacks below - targets SECONDARY instead, via one of two patterns:
```text
"replace everything" (all 8 numbered helpers, the multi-unit spell utility): reset cursor to 0, release ALL 8
  secondary slots AND primary if set, THEN install the fresh group into secondary slot 0. From the player's
  perspective this looks exactly like "my new order replaces whatever I was doing" - it does, but structurally
  it's "wipe then occupy slot 0", not a write to a literal primary field. A primary-slot autonomous order, if one
  is active, survives this wipe untouched and keeps outranking the freshly-wiped secondary order (see "Preacher
  conversion" for the concrete case).
"insert without wiping" (order_advance's own idle-dispatch fallbacks, 0x43D0E0/0x43D2F0, and the AI-only work
  scan 0x4D9B50 via 0x43B3C0): reset cursor to 0, write slot 0 directly, no release pass over the other 7 slots
  first. In practice this only matters if some OTHER system already parked something in a secondary slot other
  than 0 - slot 0 itself still gets overwritten either way.
```
So: think of it as **one always-on "combat reflex" layer (primary) sitting on top of one "current task" slot
(secondary slot 0 - the only secondary slot any confirmed single-unit mechanism actually writes to) with 7 more
slots that exist as unused structural headroom**, not a primary/secondary pair where either side can "chain or
queue", and not 8 actively-scheduled roles either. Shift-clicking several destinations is not modelled by this
array at all - a direct order is always a full replacement, never an append (already confirmed, "What 'adding an
order' actually does" below).
```text
group record (0x938830 + id × 10):
  +0x0 kind       the order kind (3-33)
  +0x1 flags      bits OR'd in by whoever creates the order; 0x20 seen on self-issued auto-attack/scan orders
                    (0x51FF60 skips the auto-attack radius lookup above when it is set); 0x40 gates a kind-0x1C
                    attack-eligibility check (0x51C3C0/0x51FCE0) - traced this session to a dead end for
                    "Preacher conversion" (its only setter, 0x41CC20, is an unrelated per-tribe PERSON sweep -
                    corrected, separate session: the list it walks, tribe+0x881, is named `person_units` in the
                    Ghidra export's own `tribe_struct` type, not buildings; see functions.tsv's own 0x41CC20 row -
                    that never issues kind 33); bit 0x1 marks a slot stale/not a real pending order (consumed
                    by order_advance below, which garbage-collects it instead of running it); the rest not traced
  +0x2 ref_count  word, how many units currently point at this group (0 = free slot)
  +0x4 helper     word, NOT padding (corrects the previous draft, which didn't give it a role): a disposable
                    "helper unit" id, deleted (delete_unit, 0x4EF180) the moment ref_count reaches 0 - zeroed by
                    every "give an order" helper on allocation; which order kinds actually populate it is open
  +0x6 target     dword, a target unit id (word) or a packed cell position; meaning depends on kind

alloc    0x436C20(): scans forward from a rotating cursor (0x96AA78) for ref_count == 0, wrapping past the array
                    end back to id 1 (id 0 is skipped); returns the free id. The eight "give an order" helpers
                    (below) each inline this same scan themselves rather than calling it.
assign   0x436D00(unit, group_id, slot): ref_count += 1 (and a global active-group counter when it was 0);
                    slot < 0  → releases the unit's current primary group (0x4364D0(unit, -1)) and
                                 sets unit+0x9B = group_id (its one, exclusive primary group - always wins over
                                 any secondary slot)
                    slot >= 0 → sets unit+0x8B[slot] = group_id (one of 8 secondary slots, confirmed count this
                                 session - see below for what the slot array is actually for)
release  0x4364D0(unit, slot), traced this session (was a stub before): resolves the group the same way as
                    assign; if there is one, tells the UI about it when the unit is player-visible (0x4DA1D0) -
                    resolves the unit's own "target" word (+0x89) to a live unit and calls 0x51FF40 on it, a
                    completion reaction/sound/deselect, not traced further; two per-KIND side effects before the
                    generic cleanup - kind 7 sets the unit's own +0x77 bit 0x80 (meaning not traced), kind 30
                    ("alarm") decrements a per-tribe counter and, on it reaching 0, rerolls a building's own
                    +0x5F field (a worship-adjacent side effect of an alarm order completing, not traced
                    further); then always: ref_count -= 1, and if that reaches 0, frees the +0x4 helper unit (see
                    above) and decrements the global active-group counter (0x96AA7A); finally zeroes the unit's
                    own +0x9B or +0x8B[slot], clears +0xA7 (a cached copy of the kind just released, read by
                    order_advance below) and calls 0x501BE0 (plausibly "leave formation", not traced)
set      0x438730 `order_set`(group_id, kind, target_or_pos_ptr, extra_flags): no-op if the group already has
                    this exact kind and target; else writes kind/flags/target above, then snaps the target to a
                    cell or a building's door point (per-kind flags dword at 0x5A7DC0 + kind × 22 + 0xA, via
                    0x4044B0); one of those flags (bit 0x80000) can later overwrite the group's own kind to 0xA
                    once its target resolves to a unit with +0x9D bit 0x80 set (not traced further)
run      order_execute (0x432590, called from unit_processing_class_1_person only while a person is in state
                    0xA "carrying out an order"): resolves the person's active group (+0x9B if set, else
                    +0x8B[+0xA6]), reads its kind byte, and jumps a 31-entry table (0x432D18, kinds 3-33) to the
                    matching handler - full kind list in "Order kinds and player commands" below. CORRECTS the
                    previous draft's "two further redirects (group flag +0x1 bit 0x1, or the unit's own +0x13
                    bit 0x10) were seen but not traced": those addresses are not per-kind branches at all - every
                    one of the 31 handlers returns a "done" boolean that flows into this SAME shared tail, which:
                    (1) joins/creates a formation (`add_unit_to_formation`, below) when eligible; (2) if the
                    handler reported done, releases the group from whichever slot held it (0x4364D0, above)
                    unless the kind's own flags record says not to (bit 0x80 at 0x5A7DC0+kind×22+0xB - a few
                    self-managing kinds skip auto-release); (3) calls `order_advance` (below) to pick what runs
                    next; only if THAT finds nothing does the generic "settle and go idle" code run (snap
                    position/facing, maybe stop the current animation, then 0x4E32A0 picks default idle
                    behaviour)
advance  0x4366B0 `order_advance`, traced this session (not in the previous draft at all): called right after a
                    finished order's group is released, decides what the unit runs next. For an ordinary kind
                    (flags bit 0x80 clear): scans the 8 secondary slots starting right after the current cursor
                    (+0xA6), wrapping, for the first one holding a group whose own flags byte bit 0x1 is clear -
                    garbage-collecting (releasing) any stale/flagged one it passes along the way; if none found,
                    falls back to two built-in "is there autonomous work?" checks (0x43D2F0, then 0x43D0E0,
                    neither traced) which can point the cursor at slot 0 instead. For a self-managing kind (flags
                    bit 0x80 set): a different, narrower rule - look for ANOTHER secondary slot whose group kind
                    also has that bit set and matches the kind just finished, sweeping every other populated slot
                    (including the primary) clean along the way if nothing matches. Either way, a slot found is
                    written to +0xA6 and re-derives the formation-eligibility flag (0x432DF0) for the newly
                    active kind.
```
**What "adding an order" actually does** (traced this session from two of the eight "give an order" helpers,
0x43B180 and 0x43B2A0, byte-identical preambles): allocate/reuse a free group, write the order into it
(`order_set`), then **release every slot the unit currently holds - all 8 secondary slots AND the primary, if
set** - before installing the fresh group into secondary slot 0 (the cursor +0xA6 is reset to 0 first). A
directly-given order is not appended to a queue: it wipes everything the unit was doing and becomes the one and
only thing it's doing, confirmed identically on both helpers checked.

**Correction, a later session (re-read while chasing "Preacher conversion"'s kind-33 pre-emption question)**: "the
auto-attack scan does the same" above is wrong - re-read `preacher_auto_scan` (0x51E7B0) and its direct siblings
(the ordinary per-type auto-attack issuer inside 0x4F0460, the firewarrior ranged-auto-attack issuer near
0x51E9A0, two further "if genuinely idle, self-issue something" functions at 0x40BD20 and 0x520480) end to end:
none of them run the 8-iteration wipe loop at all. Each calls `order_set` then `group_assign(unit, group, -1)`
directly, with nothing in between - and `group_assign`'s own `slot<0` branch only ever releases whatever is
CURRENTLY in the PRIMARY slot (`0x4364D0(unit, -1)`), never touching the 8 secondary slots. **A full, exe-wide
survey of every `group_assign` (0x436D00) call site this session (41 total) found a clean, total split**: every
self-issued autonomous-behaviour scanner (the five functions just listed) passes `slot=-1` (primary) and ONLY
those do; every other order-issuing path found anywhere in the exe - all 8 numbered "give an order" helpers
(0x43B180-0x43BB54, re-verified for all 8 this session, not just the 2 originally spot-checked), the multi-unit
spell-target assigners, the per-tribe sweep (0x41CC20), and every other one-off issuer - targets a secondary slot,
overwhelmingly slot 0 after the wipe. So primary (`+0x9B`) is reserved exclusively for self-issued autonomous
behaviour, and it pre-empts by outranking, not by wiping: `order_execute`'s own resolve step (`0x4325A7`-`0x4325DF`,
re-verified this session) checks primary first and runs ONLY that group when it's nonzero, so an autonomous order
claiming primary leaves whatever is sitting in a secondary slot untouched but completely inert until primary frees
up again - see "Preacher conversion" for the concrete case (a self-issued kind-32 building-visit order silently
out-prioritizing an in-progress player-issued kind-33 preach order without destroying it).

So the 8-secondary-slot array plus its rotating cursor is not a sequential, player-authored task queue in the
way a "shift-click to chain three moves" UI might suggest - it is **several independent systems each able to
hold one standing order on the same unit at once without clobbering each other's slot** (a spell effect, a
building's own autonomous assignment such as 0x405B80's occupant positioning, and whatever else calls
`order_set`/`assign` directly rather than through one of the eight wipe-everything helpers - the auto-attack
scanner is NOT one of these: it always runs in primary, outside this round-robin entirely), with the unit
round-robining between whichever secondary slots are still populated only once its *currently active* one
finishes (`order_advance`), falling back to a couple of built-in autonomous-behaviour checks and finally true
idle only when every slot is empty. Open: exactly which non-player systems populate a secondary slot directly
(bypassing the wipe). The two "autonomous work" checks are now traced - see "Idle behaviour": 0x43D0E0 returns a
unit to a remembered cell's own occupant (enter a building in state 2, else walk over and stand near it); 0x43D2F0
returns it to a remembered class-4 (vehicle) reference instead.

### Spy disguise and infiltration [exe]
Traced from a static disassembly only (a cloud session, no `constant.dat`, no Wine, no live memory) - every
exact number below is the exe's own compiled-in default, not confirmed against a real playthrough, and flagged
`(exe default, unverified live)` where it matters. **Corrects an old mistake repeated in "Preacher conversion"
above: disguise is NOT order kind 31, and is NOT issued by `0x4D6F90`** (that function is person state 17's own
unrelated on-enter handler - a generic "landed/knocked-down, settle or wander" hook, never calling `order_set`
at all). The real mechanism is a pair of unrelated things that happen to share one packed byte, `+0xB2`, on a
spy (person type 5) - this offset means something different again on other types (a firewarrior's own reload
countdown, "Firewarrior fire"; the Angel of Death's own kill counter, "Angel of Death mechanics") - never a
shared convention, just the same spare byte reused per type.

#### Disguise: a packed byte, not an order
```text
+0xB2 on a type-5 (spy) person: top 2 bits = the tribe it currently counts as ("apparent tribe"); bottom 6 bits
  = a transition countdown, armed by disguising to SPY_DISGUISE_DELAY (exe default 63 - a named exe constant,
  consts.txt: ptr=0x5AA594)

0x4DE760(spy, tribe) - the disguise-APPLICATION primitive: writes `tribe` into the top 2 bits and
  SPY_DISGUISE_DELAY (clamped 0-63) into the bottom 6, in the same write - i.e. one call both re-tags the spy
  and re-arms the transition countdown
0x4DE740(person) -> byte: the "apparent tribe" getter, the top 2 bits, unconditionally (a non-spy's own real
  tribe, since nothing else ever changes those bits for it)
0x4DE700(spy) -> bool: "is the transition still running" (bottom 6 bits nonzero)
0x4DE7F0(person): REVEAL/reset - re-stamps the top 2 bits from the real tribe (+0x2F) and clears the rest,
  i.e. "stop counting as anyone but yourself". Confirmed callers: the `GIVE_UP_AND_SULK` AI command (above, its
  own force-success flag discussion) sweeps every one of a tribe's own spies through this; the arson sequence's
  own early-abort and discovery-roll paths (below) call it on the SPY being disguised, from its own side
```
**The gameplay effect - not just the colour - is the transition countdown, read by `0x4DE7B0`, called from 36
sites across essentially every targeting/eligibility path in the game** (the watchtower sentry scan, the
preacher's own conversion-strike scan above, the generic melee attacker-eligibility path, the firewarrior/angel
ranged scan, the kind-28 melee handler, several AI worker-finder helpers):
```text
0x4DE7B0(unit, tribe) -> bool "does unit currently count as tribe":
  unit+0x2B != 5 (not a spy) -> false, always - every other type is simply never matched by this check
  spy, transition countdown still running (+0xB2 bottom 6 bits nonzero) -> true iff tribe == the spy's REAL
    tribe (+0x2F)
  spy, settled (bottom 6 bits == 0) -> true iff tribe == the spy's APPARENT/disguise tribe (+0xB2 top 2 bits)
```
So **for the `SPY_DISGUISE_DELAY` window right after disguising, a spy still counts as its real tribe for every
one of these 36 call sites - the "short vulnerable transition" from real play** [game, user-confirmed: disguise
is a spy-only command, select the spy and right-click a tribe's HUD icon; a short vulnerable transition, then
the unit counts as that tribe - no auto-attack on it - until spotted by another spy or explicitly attacked].
Only once the countdown reaches 0 does it actually start fooling these checks as the disguise tribe. **What
decrements the countdown each tick - resolved in a later pop3-rev session.** It is a plain `-1` per turn, floored
at 0 (never wraps negative), leaving the top 2 bits (apparent tribe) untouched - found inside
`unit_processing_class_1_person`, the engine's own per-person per-turn entry point, gated on `type==5` a few
hundred bytes before the big per-state dispatch table. That function runs exactly once per living person per
turn, so the `SPY_DISGUISE_DELAY`=63 transition is exactly **63 turns** - at the ~12 turns/second rate this
exe's own turn counter runs while simulating, that's **~5.25 real seconds** of vulnerability after disguising
(the turn-rate equivalence itself wasn't independently re-confirmed live this session, so treat the seconds
figure as a good estimate, the 63-turn count as solid). One earlier lead was chased and ruled out: `0x4D42A0`,
a per-tick `+0xB2` decrementer also called from every person's own per-turn tail, is gated on a per-type table
(`0x5A7090` bit 0x40) that is set only for firewarrior (type 6), clear for spy - it decrements a firewarrior's
own, unrelated reload countdown (the same `0x4D42A4` already documented in "Firewarrior fire"'s reload rule,
cross-confirming both readings), never a spy's disguise byte. A second, differently-framed accessor, `0x4DE720`
(if the countdown is 0, returns the REAL tribe; else the apparent one - the opposite split from `0x4DE7B0` above),
has only 2 confirmed callers, neither fully reconciled with `0x4DE7B0`'s own framing (below) - open.

The same split feeds the spy's rendered tribe-colour. In the main 3D view (re-read 2026-11-27) there is no
viewer check: while the transition is running EVERY viewer sees it blink between real and apparent colour
(`simulation_turn` bit 0x2: 2 turns each); once settled, it shows the apparent tribe steadily - **the "blink to
the other tribe's colour, then settle" the player described**. Only the minimap globe's dots split by viewer:
the owner gets the blink, any other tribe the second accessor (`0x4DE720`) - real colour until settled, then a
hard cut to the apparent one.

**Look: another tribe's spy is always drawn as a plain brave [exe, 2026-11-27]**. Every spy carries a
render flag from birth, and the 3D renderer, for a flagged unit whose REAL tribe is not the local player's,
swaps its draw class for the one three entries earlier - the spy's for the brave's (and the spy's arson
pose's for the brave's equivalent) - whose outfit is none. So:
```text
viewer = the spy's own tribe   -> the spy outfit (long dark hair, `0x20/3` layer), colour as above
any other viewer               -> a brave: no outfit layer, whatever its disguise, settled or not, while
                                  setting fire too (anim 17 drawn plain); colour as above
```
An undisguised enemy spy therefore looks like an enemy brave, and a settled one disguised as you like one of
your own braves; the firewarrior layer of anim 17 is never used for a spy.

**What un-disguises a spy - the complete caller map of the reveal primitive (`0x4DE7F0`, every call site in
the exe checked, 2026-11-12)**, i.e. the full list of ways a disguise ends:
```text
- ordering an ATTACK on the spy: when a unit's "attack this person" order (one specific order kind) becomes
  active and its target is a spy, that spy is revealed on the spot - no distance, tribe or line-of-sight
  check, so the reveal lands one turn after the click, long before the attacker reaches pre-fight range or
  deals damage. The attack option itself arms from the target's REAL tribe, not its disguise, so a spy
  disguised as you is still attackable. Other orders aimed at a spy (move to it, etc.) do NOT reveal it
  (corrects an earlier draft that said any order did)
- taking a hit: the generic attack-order handler reveals a type-5 victim right after applying damage; two
  small combat settle/snap helpers do the same; Swarm (insect plague) reveals a type-5 victim as it sends it
  fleeing - combat contact of any kind strips the disguise
- being hypnotised: Hypnotism recreates the person in the caster's tribe as a fresh unit, and a fresh spy
  starts with its apparent tribe = its own real tribe and no countdown, so a hypnotised spy is simply an
  undisguised member of the caster's tribe; the same happens on the way back when the spell expires, so it
  returns to its own tribe undisguised as well (the old disguise is lost, not restored)
- meeting an enemy spy: every 4 turns each spy checks its own map cell, and every spy of another real tribe
  standing on that same cell has its disguise removed on the spot (countdown cleared too). Mutual, no
  alliance check, no AI needed - human-controlled spies unmask each other this way; it does not have to be a
  spy of the imitated tribe, any other tribe's spy will do
- being discovered: an ENEMY-AI TASK (not a passive engine rule, and no spy of its own needed) walks a target
  tribe's person roster (or its buildings) looking for units that currently count as the AI's own tribe -
  i.e. spies disguised as it - and standing inside the AI's own settlement area (below). For each one found it
  rolls the shared LCG mod 100 against the AI's own `SPY_DISCOVER_CHANCE` attribute (the same attribute the
  arson outing roll reads; live 45 for every AI tribe in a level-25 save) and, failing that, still catches
  the spy if it has spent more than `ENEMY_SPY_MAX_STAND` ticks in its current state (live 255, ~21 s) - an
  anti-loitering rule, so a spy standing idle in enemy land is caught for sure; on success it sweeps the 3x3
  cells centred on the spy's own cell (radius 1 cell, settled 2026-11-27) and un-disguises every enemy
  person there that currently counts as the sweeping tribe (same-real-tribe and allied-tribe members are skipped via the alliance table).
  It only ever matches SPIES: the "counts as this tribe" test is false for every non-spy type, so hypnotised
  people - genuinely recreated in the caster's tribe for the spell's duration, not disguised - are never
  caught by it.
  The settlement area (traced 2026-11-27): every 128 turns each tribe stamps its own bit on the cells of a
  rounded disc around each of its buildings (standable terrain only; erased again around a building that
  sinks or is blasted away): radius 10 cells for a human tribe; for a computer tribe set by its script's
  `SET_DEFENCE_RADIUS` - 5, 7, 9 give radius 4, 6, 8 cells, any other value (and the default) 10. A spy
  outside every such disc of the tribe it imitates is never rolled for. (The same bit bounds the computer's
  random-destination searches, so it is plausibly its "defence area" in general.)
- the arson sequence's own aborts (a genuine member of the imitated tribe standing at the door; the
  post-throw discovery roll) - already documented above
- the GIVE_UP_AND_SULK AI command's sweep over the tribe's own spies - already documented
- the explicit per-unit reveal command, now pinned down (2026-11-12): it is queued by the player's ordinary
  SELECT click. When you click to select what looks like one of your own people but is an enemy spy whose
  disguise as YOUR tribe has fully taken effect, it is not selected - the reveal is queued on it instead. No
  selection is needed (the click is the selection attempt). It cannot fire during the 63-turn transition,
  because then the spy still counts as its real, enemy tribe and is simply an enemy under the cursor
```
For our implementation: disguise ends on (a) an attack order targeting the spy, as soon as it starts, (b) any
combat contact, (c) a probabilistic AI discovery check while inside the victim tribe's area, (d) explicit reveal -
and nothing else: walking around, time passing, or being looked at never ends it on their own.

**The player-facing disguise command path - LIVE-CONFIRMED end to end (a 2026-11-11 session: the user drove
the real game over VNC while hardware breakpoints/watchpoints captured each stage; full methodology and raw
captures in pop3-rev `docs/cheat.md` "Spy disguise player path")**:
```text
1. HOVER/ARM (traced statically the next day, anchored on the captures): the per-tribe HUD squares are
   ordered by NON-player tribe index (own tribe skipped - square N maps to the Nth other tribe); hovering
   one stores that tribe id in a "hovered tribe square" global, which a per-frame context rebuild turns
   into one bit of a what's-under-the-pointer mask. A parallel per-frame pass maintains a bitmask of the
   SELECTED person types (1 << type for every selected person). An armed-action chooser then walks an
   ordered list of candidate order kinds, each gated on a context bit and on a per-kind selected-type
   compatibility mask (order-kind flags table) - the disguise kind (16) requires the tribe-square context
   bit AND a selected SPY (its compat mask is exactly 1 << 5, type 5 only). The armed kind is validated
   each frame into a "a click here would act" flag (very likely also what changes the cursor visual)
2. COMMIT: the click lands as ui_cmd 0x7e, whose handler (0x4AA8B0) queues a per-tribe command carrying
   the armed ORDER KIND (16) and the hovered tribe id in its argument fields plus the cached click
   position; the opcode itself only names the tribe's pending-order staging-ring slot (ring cursor
   tribe+0x8C0, ring records tribe+0x8C1, 10-byte stride - the live captures' 0x5c-0x5e trio = slots 5-7
   of the 0x57-based family; ui_cmd 0x7f is a modifier-driven variant committing with the 0x37 base,
   plausibly queue-vs-replace, which-input-is-which unconfirmed)
3. DISPATCH: the per-tribe command drain hands it to the pointer-action dispatcher (0x444F60), which
   writes the staging record and builds ONE command group - order kind 16, the chosen tribe id in the
   group's own packed target - assigning that one group to EVERY currently selected unit's secondary
   order slot (+0x8B[0], NOT the primary +0x9B; ordering 4 spies at once produced one shared group id in
   all four, live-read)
4. EXECUTE: next sim turn, order_execute's kind-16 handler runs per unit and calls 0x4DE760(spy, tribe) -
   captured live twice, once frozen mid-write of +0xB2 (read back mid-transition, then tribe<<6 | 63,
   then settling to tribe<<6 once the 63-turn countdown elapsed, all as specified above)
```
So kind 16 IS the disguise order, confirmed (its other, +0x9F-gated branch - the Convert/Hypnotism lead -
remains separate and unconfirmed). Notable for our implementation: the disguise is an ordinary QUEUED order
on the unit (one turn of latency, groupable over a multi-unit selection, carried in the secondary order slot),
not an instant HUD effect; the disguise option arms only while the selection contains at least one spy and the
pointer is over a tribe square (squares ordered by other-tribe index, self skipped); and re-clicking an
already-disguised spy's square simply re-issues the order, re-arming the full 63-turn vulnerable transition.
Still open on this path: which real input maps to the 0x7e-vs-0x7f commit variant, and the per-code validation
cases of the armed-action machinery (a map of every pointer action the HUD can arm) - pop3-rev
`docs/trace-backlog.md` carries these as concrete leads.

#### Arson: a separate order, kind 15, found only issued by the AI
Order kind 15 ("door/throw point", handler `0x439D30`) is a full approach/aim/throw/ignite/withdraw sequence -
the likely match for "a disguised spy sneaks up to an enemy building, lights a fire, and it catches fire and
takes damage":
```text
substate 0: walk to a point on the target building's own FOOTPRINT - the first footprint cell flagged as a
  designated wall/perimeter cell (cell flag bit 0x20), within 12 units on both axes (user-observed in play
  and confirmed in the code 2026-11-12: the spy stands at the middle of a WALL, not the door side; the door
  point is only a path-blocked fallback). Completed 2026-11-27 from the shape file: in the regular
  rectangular footprints that flag sits on exactly one cell, the MIDDLE cell of the side OPPOSITE THE DOOR
  (the back wall), whatever side the spy comes from; footprints without one use the door cell instead.
  Inside that cell the spy stands at the middle of the edge facing the building's centre, 32 units in -
  i.e. on the footprint's outer ring, pressed against the building's body (a big hut: ~800 units from its
  centre, matching the live ~830)
substate 1: settle, then face the door for 10 ticks (exe default, unverified live) - the aim/windup, the "draw
  with fire" cosmetic flag pair set throughout; every tick from here on, also checks for a genuine member of
  the tribe the spy is disguised AS standing right at the door (0x439C30) - a hit calls 0x4DE7F0 (reveal) at
  once, aborting the whole sequence before anything is thrown
substate 2 (the throw): on entry, attaches a prop (anim/object id 0x65 - plausibly "holding a lit firebrand",
  a different prop from the conversion-roll's own 0x61/0x62/0x63 trio above) and computes a windup delay: one full
  loop of the firebrand animation (anim 17, 12 frames) at its draw class's rate (2 turns a frame) = 24 turns,
  matching the live measurement below (settled 2026-11-27; the "runtime pointer" table is just the per-animation
  frame counts built from the animation files at load); once it expires, spawns a real class-7 type-0x1D (29) projectile - the
  firebrand itself - launched from the spy's own anchor toward the door at speed 80 (world units/turn), stamped
  with the spy's own REAL tribe (not the disguise), plays the throw sound (id 0x36), advances. The
  firebrand itself is purely cosmetic: an effect object with its own sprite and a 64-turn lifetime that
  deletes itself, with no ignition logic (corrects a same-day claim that it reused lightning's strike-point
  state - that was an off-by-one in the effect tables); the spy's order does the igniting, below
substate 3: faces away from the door for 8 ticks (exe default, unverified live - the firebrand's own flight
  time), then back toward it, then **ignites the building** (`0x408CB0`, class-2 state 4 "Burning building" -
  same mechanism Lightning's own strike-point handler uses, "Terrain changes"), stamped with the spy's REAL
  tribe as the attacker, advances
substate 4: settle for 24 ticks (exe default, unverified live) - the withdrawal/cooldown before the order
  completes. Once, on entry, rolls a "did anyone notice" check (settled 2026-11-27): if the SPY's own tribe is
  computer-controlled there is no roll at all; otherwise roll mod 100 < the BUILDING OWNER's
  `SPY_DISCOVER_CHANCE` AI attribute (live 45 for computer tribes; 0, i.e. never, against a human-owned
  building, whose attribute block is empty) -> reveal (never in a multiplayer game: the skip flag is the multiplayer flag, per 389fec6) - **the "the owning tribe notices
  the arson and your spy gets outed" roll, which only ever applies to a human player's spy**. (The two
  "tables" an earlier session read here are just each tribe's controller-type byte and tribe number.)
```
Confirmed to set the building on fire with the SAME mechanism Lightning already uses ("Ground fire, ignited
trees, and a burning building's flame"), not a separate fire system - once ignited, the existing building-wear/
destruction rules ("Building construction and wear") apply as normal.

**Live trace (2026-11-12, `[exe, measured]`)** - a spy disguised as tribe 3, handed this order against a tribe-3
big hut (the order had to be injected into memory, since the player cannot arm it - see below):
```text
turn T0          order starts, spy walks (162 turns for ~7000 world units)
T0+162           substate 1: arrives on the hut's flagged wall cell (~830 units from its center, the side
                 facing the spy's approach - NOT the door), settles and aims: 10 turns
T0+172           substate 2: windup with the firebrand prop in hand: 24 turns
T0+196           throw: sound 0x36, the firebrand ember flies off at speed 80
T0+196..204      substate 3: 8 turns (the ember's flight), then the hut is IGNITED by the order itself,
                 the attacker recorded as the spy's REAL tribe (not the disguise)
T0+204..228      substate 4: 24-turn withdrawal; order done, the spy idles at the scene
```
Arrival to done: 66 turns (5.5 s). **The disguise survived the whole sequence** - the substate-4 outing roll
is probabilistic and missed this time. Arson itself never reveals the spy. **What does is the imitated
tribe's computer AI**, caught in the act on a second run (a freezing watchpoint on the disguise byte, the
call chain read off the frozen stack): that tribe's AI tick runs a spy-discovery task (the random roll plus
anti-loitering guarantee plus area sweep in "What un-disguises a spy") with no combat, no enemy spy and no order
involved. The roll can strike at any time while the spy is in that tribe's area: in run 1 it fired ~13 s
after the fire while the spy idled at the scene; in run 2 it fired during the windup - the unmasked spy was
then attacked, knocked back to the start of its order, restarted the sequence twice and was killed, and the
hut never caught fire (the order has no abort-on-reveal; it retries until the spy dies). Since the check is
part of the computer AI, a human-controlled tribe never runs it (inference) - a human opponent has to find
spies by targeting/hovering them or by fighting them.

**Every confirmed issuer of kind 15 is the native AI, never a player command.** The helper that issues it
(`0x43B8E0`, "give this unit an order" style, target = the door/throw point) has exactly 4 call sites in the
whole exe, and all 4 sit inside `0x4CE2C0`'s own SPY branch (the same per-tribe-member sweep "Preacher
conversion" documents issuing kind 17 for its PREACHER branch) - i.e. **the native AI only ever hands this order
to its own spies**, even though the handler itself has no type restriction and would run identically for any
class-1 unit given it. Whether a player's own spy can reach kind 15 at all through some other, unlocated path -
matching the in-play report that the human player also sets fires with a disguised spy - was not settled.

**Corrected 2026-12-04 (static; the user: "you order an attack and it puts it on fire"): the player DOES arm
arson.** The armed-action chooser (0x437750) is not a fixed one-kind-per-context list. Where the pointer is on a
complete building (context bit 0x20) that is not the player's (bit 0x80 clear), it picks kind 15 when the
selected-type mask `tribe+0xC23` is exactly the spy bit (0x20), else the attack kind 19 (0x437C74). On an
ignitable tree (context bit 0x8: scenery whose type flag `0x5A79C4+t*24` bit 0x4 is set, trees 1-6 and type 20)
it picks kind 13 when spies alone are selected, else 7 (0x437A3F). The validator accepts kind 15 only on a target
that is not the player's (allied and neutral buildings are not excluded). The order then follows the ordinary
player-command path (tribe_cmd 0x37-0x3E/0x57-0x5E, 0x444F60, 0x435780 storing the clicked cell's centre) and
kind 15's handler resolves the building from that cell's occupant. So:

```text
click a building with spies selected:
  only spies, complete building, not ours  -> arson (kind 15): walk to the back-wall point, 10-turn aim,
                                              24-turn windup, firebrand, building burns (state 4) 8 turns later
  mixed selection, or building under construction -> attack (kind 19): spies chop like everyone else
  fireproof building type                  -> the spy goes through the motions, nothing burns
click an ignitable tree with only spies selected -> scenery arson (kind 13, below)
```

**The spy never goes in (checked 2026-12-23).** Kind 15 has no enter step: its handler calls nothing that puts
a person into a building (its callees are the back-wall point, the door point, walking, the firebrand effect, the
ignition 0x408CB0, the reveal and the sound), the 2026-11-12 live trace saw the spy stand at the back wall outside
the walls throughout, and once the building burns the spy only waits the 24 turns of substate 4 where it stands,
then idles there. No other order lets a person enter an enemy building to light it; the building's own people
come out through the burning state ("Burning, flooding, attacks and moving ground" in rev/combat.md).

Not live-checked. The paragraph below is the superseded 2026-11-12 reading, kept for its kind-13 and mask details.

**Superseded (2026-11-12): "the player CANNOT arm arson through the pointer-action machinery that arms
disguise."** The order-kind flags table carries a per-kind
"which SELECTED person types may receive this as a pointer order" bitmask (1 << type), and it marks a clean
spy-only block - kinds 13, 14, 15 (arson) and 16 (disguise) all have mask = spy only - but the armed-action
chooser's hardcoded candidate list (one candidate kind per cursor-context bit) contains ONLY kind 16 of that
block: nothing ever offers 13, 14 or 15 as an armable action, no literal order-queue call passes them, and the
AI path above stays their only issuer. So arson was DESIGNED as a player-armable spy action (the data is all
there) but never wired into the HUD - the in-play memory of personally setting fires most likely conflates the
AI's own disguised spies, or a different mechanism entirely. Bonus finding from the same sweep: **kind 13 is a
previously-unknown second arson variant - "spy, go set a WOOD PILE on fire"** (walk to the order target, find
the wood-pile scenery object there, approach within 112 units, attach the same lit-firebrand prop and run the
same windup tables as kind 15's throw, then ignite it through the shared scenery-ignition trigger - the same
state-5 burning-scenery mechanism ground fire uses). It too has no issuer anywhere - a fully implemented,
fully orphaned behaviour. Kind 14 (the no-op placeholder) completes the block. The per-kind selected-type
masks are themselves a useful implementation table: work orders (6, 7, 9, 10) are brave-only, the
strike-scan/building-visit family (17, 31, 32) preacher-only, the RC rebuild (18) and a few others
shaman-only, the attack/move family open to all armed types - the full dump is in pop3-rev
`docs/functions.tsv` (`0x437750`'s row and the kind rows).

The AI's own spy branch, read in full:
```text
0x4CE2C0's SPY case (entry 0x4CE5F7) - corrected 2026-11-27: this sweep runs inside an ATTACK task (task 20),
  over the spies of the attack party; the 48-byte table is the AI attribute block and 0x960805 is
  SPY_CHECK_FREQUENCY (F), which gates ONLY the redisguise step, not the tasking:
  if F != 0 and (the attack task's own run counter & (4F - 1)) == 0 - every 4F runs of that task when 4F
    is a power of two - and the spy is not in person state 25 or 29 (fight/pre-fight):
    if its apparent tribe (0x4DE740) differs from the attack's target tribe, 0x4DE760(spy, target tribe) -
    redisguise it as the attacked tribe (re-arming the 63-turn transition)
  (F = 0: spies sent with an attack never disguise)
  a per-spy sticky flag (+0x10 bit 0x40, "already tasked this round") then gates whether a single pre-picked
    target building, if not already burning (state 4), gets kind 15 directly; failing that, walks a 10-entry
    worklist of candidate building ids for the first one not already burning and issues kind 15 on it instead
```
**So an attack party's spies don't each burn one building - the attack keeps a worklist of up to 10 target
buildings and its spies work through it, redisguised as the attacked tribe every 4 x SPY_CHECK_FREQUENCY runs
of the attack task, skipping anything already on fire**, until the worklist is exhausted or no eligible spy
remains (the worklist's filling, 0x4F5950 around the attack's target, is not traced).

**Sabotage raids are a separate task (task 13, traced 2026-11-27)**, enabled by the script's `STATE_SABOTAGE`
(it is the task-type enable bit 13), considered by the AI's "decide on a new goal" pass (~every 64 turns):
```text
enqueue a raid only if: the tribe's active raids (task-13 slots) < MAX_SPY_ATTACKS, and it has >= 1 spy
target: a random enemy (non-allied) tribe, then a random one of that tribe's buildings (walls excluded) -
  not the nearest
the raid: one spy picked by the shared worker finder, disguised as the target's tribe, sent to the building,
  arson (kind 15), then a move back (the chain "0x4C9340" documents in pop3-rev functions.tsv)
```
So `MAX_SPY_ATTACKS` is the number of sabotage raids (one spy each) a computer tribe runs at once, and
`SPY_CHECK_FREQUENCY` is how often spies marching with an attack refresh their disguise - neither is the
discovery task's cadence (that task's own rhythm is not traced).

#### Open questions
- Lightning ("Lightning, from cast to corpse"): which units 0x517F10 lets through a building cell (exempt from
  the bounce); the 0x511F70 special case - global 0x8922E8 is the level's prison building (registered by the
  class-2 type-0x13 case of the unit-list switch, 0x4ECF9E): while one exists, a Lightning cast by any tribe but
  the local player also kills the local player's shaman, wherever she is, if she is in person state 42
  (probably held in that prison, not checked); never seen live.
- Wildman respawn from a dead person's spirit. Reader of level
  flag 0x20. What raises alert kind 7. (Who brings wood to a growing hut: its occupant braves, rev/buildings.md
  "Who builds the next size".)
- Plans taken by idle braves ("Measured on level 1: a warrior hut built by 6 braves"): the hut-return branch
  (+0x10 bit 0x40000, 0x4D9F00/0x43B2A0) and exactly which state changes reset the idle counter +0x87; why 4 of 6
  builders were in the wood sub-state at once against the "half, rounded down" budget.
- Training: answered 2026-12-15 (one trainee at a time; ~100 turns = 12-turn leave gate + ~20 walking in +
  66-68 store fill; the 1 752 turns was the player's late order). What holds the queue head back is open:
  rev/buildings.md "The queue at the door".
- Followers page ("Followers page"): what turns the boat and balloon rows on (a per-tribe flag with no setter
  found); the vehicle rows' select commands and the right-click camera cycles; whether person states 11/12/14
  really add to the Selected row's count in play.
- Minimap and planet view ("Minimap and planet view"): the spell tile's "blocked" bit
  that keeps the dark glyph with no charge (plausibly the right-click on/off toggle); the grey tile not yet seen
  live.
- ~~The player-facing command path for disguise~~ RESOLVED live 2026-11-11, ARM half traced 2026-11-12 (see
  the confirmed path above); still open within it: which real input (button/modifier) maps to the two commit
  variants, and the full per-code map of the armed-pointer-action machinery (the disguise kind is one of a
  whole ordered candidate list - the same mechanism must arm attack/move/convert/etc. pointer actions).
- ~~Whether a player-controlled spy can reach kind 15 (arson) through any path~~ SETTLED 2026-11-12: no - the
  armed-pointer-action candidate list never offers kinds 13/14/15 despite their spy-only type masks (see the
  "Settled statically" paragraph above); arson and the newly-found wood-pile arson (kind 13) are AI-only /
  orphaned respectively, and the in-play "I set fires myself" memory needs another explanation.
- ~~The real numbers behind the windup delay and the discovery-roll percentages~~ SETTLED 2026-11-27: the
  windup is one loop of anim 17 (24 turns), the post-arson roll is the building owner's `SPY_DISCOVER_CHANCE`,
  rolled only for a human player's spy; the discovery task's sweep is the 3x3 cells around the spy, and it only
  rolls for spies inside the AI's settlement area (substate 4 and "What un-disguises a spy").
- ~~`0x4DE720` vs `0x4DE7B0`'s disagreeing framing~~ RESOLVED 2026-11-12: a byte-level re-read shows the
  earlier description of `0x4DE720` had its branches swapped; both apply the same rule (real tribe during the
  transition, disguise after).
- ~~Whether the hover pick hides a disguised spy~~ SETTLED 2026-11-12 (user-confirmed from play, matching the
  code): it does not, by design. The manual attack option is armed from the hovered person's REAL tribe, so
  a player holding fighters can always attack a disguised spy by hand (which reveals it, see above), while
  every AUTOMATIC targeting path (auto-attack scans, watchtower sentries, preacher strikes) asks "which tribe
  does it count as" and so ignores a settled spy - it is never auto-attacked, which is what lets it do its
  job. Implementation rule: manual targeting uses real tribe, automatic targeting uses the apparent tribe.

### Spy discovery cadence [exe]
Traced 2026-12-08. A computer tribe looks for spies only inside task 9, which it runs only with `STATE_DEFEND_BASE`
ON:
```text
decide tick: (tribe + turn + 1) & 63 == 0 and a task slot is free -> start task 9 if DEFEND_BASE is on and no
    task 9 runs
task 9, one slot run per turn: one enemy tribe per run (own and allied skipped); pass 1 its persons, pass 2 its
    buildings, then done
    disguised spy in our settlement area: SPY_DISCOVER_CHANCE roll, else caught if it stood > ENEMY_SPY_MAX_STAND
    other intruder, not near an existing task-8 target: stop, queue task 8 (defend)
```
So the check is offered every **64 turns** (not 32), each disguised spy gets at most one roll per run, and a long
run can skip a decide tick (128).
