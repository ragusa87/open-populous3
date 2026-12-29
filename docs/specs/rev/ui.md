# In-game UI: messages, panels, input, minimap

Part of the original engine analysis ([index](README.md)).

## Notifications (advisor messages & alerts) [exe]
**Reported baseline (player observation, not yet independently confirmed in full against the running game this
session)**: a notification area sits to the right of the side panels. New notifications fall in as a small
square icon and pile up vertically (older ones get dismissed, probably by category/type). Clicking one of two
kinds opens a modal dialog ("information" notices); clicking a "preaching" one (a unit has started listening to
a sermon) or an enemy-spell-cast one (volcano, Angel of Death, etc. - shown with the spell's own icon) moves the
camera to the event's location instead; enemy-spell notices also carry a small vertical bar tinted in the
casting tribe's own colour. A separate "tower alert" (a sound, when an occupied tower/building spots a nearby
enemy) was also described, distinct from the icon stack.

**The advisor-message system, traced this session (`fire_advisor_message_once`, 0x499D90, `fn(debounce_bit,
message_id)`)**: this is very likely the *"information"* bucket of the reported system above (plain tips the
player can dismiss, debounced to once-ever by default).
```text
bail if: landscape-shaping mode (0x89D17C bit 0x20) or 0x98F746 bit 0x10 or Pre-fight's own "no kick" option
  (0x89D17C bit 0x2) or 0x89C664 bits 0x2/0x4 are set, or `debounce_bit` is already set in the
  "already shown" mask (0x89B739)
decode `debounce_bit` (0x499F40): a literal bitmask -> (category 0/3..10, a bool, a "repeatable" bool, a word)
  only 8 distinct bitmasks are recognised (0x8000/0x10000 -> 3/4, 0x20000/0x40000 -> 5/6, 0x80000/0x100000 -> 7/8,
  0x200000 -> 9, 0x8000000 -> 10, 0x4000000 -> a 9th, special "always repeatable" category); any other bitmask
  decodes to category 0 (unrecognised)
category 0 (unrecognised bitmask) and the "repeat" bit (0x89C66D bit 0x8) not overriding it -> bail
else: mark `debounce_bit` as shown (0x89B739) unless the decode said "repeatable"
category 0 (unrecognised)   -> the generic TEXT-BANNER path (0x499E31): allocate/configure a message SLOT -
    a per-slot struct array at 0x683BB3 (stride ~0x48, holds flag bits and, per 0x683BAE, a countdown word set to
    `-duration`) - set its text (0x430E40), optionally an icon/sound (0x430F30), and (OPEN: not traced this
    session) its own on-screen stacking/fall-in animation and dismissal
category 1 (one of the 8 recognised ones) -> a DIFFERENT path (0x499F16): reads a layout constant (0x5CA850)
    and calls 0x44D7F0(category, 0, scaled_value) - a 10-case dispatch (0x44D7F0, read in full this session,
    see below), writing a SHARED notification record (0x68B6A1/0x68C6xx: a position, a dword, a "kind" byte, a
    formatted text string) that whatever draws the reported icon almost certainly reads - the drawing code
    itself (whoever reads this record each frame) was not located
```
`0x44D7F0`'s 10 categories, as far as traced (its own address is reached from `fire_advisor_message_once` for
categories 3-10, but categories 1-2 are reached ONLY from two OTHER callers, both tied to the level-SCRIPT
interpreter - 0x44A030, a tiny wrapper reading a literal 3-byte script data record, and an inlined call at
0x490D05-0x490D28 inside a function that visibly steps its own script instruction pointer `[+0x3104] += 2`):
```text
1 (0x44D861): walks a linked chain of objects (class 5 / type 9, "head" scenery - docs/unit_types) via each
    object's own "next" field until a head is found (else no message); text built from the head's own data -
    a worship/trigger-head event (ai-scripts.md "TRIGGER_THING"/"GET_HEAD_TRIGGER_COUNT") is the best guess,
    NOT confirmed as the reported "preach" alert
2 (0x44D8F6): resolves an object from a packed id; when the caller also flags it and the object has a real
    tribe, additionally pulls a 10-byte PER-TRIBE record (table 0x8A035C) and draws it - **a strong match for
    the reported enemy-spell notice's small vertical tribe-coloured indicator**
3, 5, 6, 7, 8 (one shared handler): bail unless the LOCAL PLAYER's tribe has a living shaman (table 0x89DA65),
    else show one of 4 literal "about your shaman" text ids - none of these 5 is reached by any of the 11 known
    advisor-message call sites, so they may be unused in the shipped levels, or reached from an unfound caller
4, 10 (one shared handler): plain text only, positioned at the map centre - the two known call sites are both
    "you can't go/build there" tips (see the table below), not an enemy-spell notice as first guessed this
    session - correcting that initial hypothesis
9: reads a position-like global and a small counter into the record, then plays sound 0xE1 - matches its one
    known call site (0x4D9580's local-player, recent-event notice, which also plays 0xE1/0xE2 itself first)
```
Reached this way, category 1/2's trigger is most likely a level-script `DO` command (plausibly one of
`CREATE_MSG_INFORMATION`/`CREATE_MSG_INFORMATION_ZOOM`/`CREATE_MSG_NARRATIVE`, ai-scripts.md "Level events"),
not an automatic runtime scan - though the engine could in principle also call `0x44D7F0` directly with
category 1/2 the same way it does for categories 3-10, which would make it a built-in alert too; which literal
opcode maps to which category wasn't confirmed (the script interpreter's own opcode table wasn't read).
11 call sites found this session, each with its own literal `(debounce_bit, message_id)` pair - most fall
through the generic/unrecognised path (plain text tips), only three decode to a recognised category:

| Call site | debounce_bit | message_id | category | Context (not traced beyond what's shown) |
|---|---|---|---|---|
| 0x41AB9C | 0x4000000 | 0x4A3 (1187) | special/repeatable | the already-documented "mana wasted" tip (spells.md) |
| 0x4D963B | 0x200000 | 0x25B (603) | 9 | a person per-turn handler (0x4D9580) that, only for the LOCAL PLAYER's own tribe and within 2 turns of some other counter (0x89BC22), plays sound 0xE1 (or 0xE2 for a shaman) right before this call - 0x44D7F0's own category-9 handler plays 0xE1 again and builds its text from a position-like global, consistent with a death/loss notice, not confirmed by name |
| 0x4C27BB | 0x8000000 | 0x261 (609) | 10 | a destination-cell validity check (0x4C24F0, shared with the plain-tip sibling at 0x4C278B/msg 0x255/cat 4 just above it) against the coastal-shape table (0x5AA328) - reads as "you can't go/build there", NOT an enemy-spell-cast notice as first guessed - **correction of this session's own initial hypothesis**; category 4 and 10 share the same 0x44D7F0 handler (plain text at the map centre) |
| 0x40B259 | 0x4000 | 0x253 (595) | 0 (plain tip) | gated on a unit/building type == 0x13 (19) |
| 0x41A905 | 0x800000 | 0x25D (605) | 0 (plain tip) | gated on the turn counter >= 0x5A0 (1440 turns, 120 s) |
| 0x43F3CF | 0x2000 | 0x252 (594) | 0 (plain tip) | gated on a tribe-index comparison |
| 0x499D2B | 0x10000 | 0x256 (598) | 0 (plain tip) | |
| 0x4AC1C8 | 0x200 | 0x24B (587) | 0 (plain tip) | |
| 0x4C278B | 0x8000 | 0x255 (597) | 0 (plain tip) | the "invalid destination" sibling of 0x4C27BB above |
| 0x4D5EDA | 0x1000 | 0x251 (593) | 0 (plain tip) | gated on global flag 0x89DB07 bit 0x1 |
| 0x4ECDCC | 0x1000000 | 0x24F (591) | 0 (plain tip) | gated on a counter >= 0xC8 (200) |

**`0x89D167`, a strong candidate for a general "you are in combat" alert** (separate from the message system
above): two different writers. `pre_fight_turn` (0x518630) and `fight_turn`'s own creation path set it
unconditionally to 2 every turn a fight/pre-fight involves the local player's own tribe (a continuous "currently
in a fight" signal). `0x51A2A0` ("Starting a melee") instead writes it edge-triggered - only when it is
currently 0 and a brand-new fight/pre-fight is about to involve the local player's own tribe does it get set
(to a different value than 2, not decoded this session) - a one-shot "a new fight involving you just started"
trigger, the shape an alarm/alert-sound trigger would need. One confirmed reader, `0x4ECA2D`: copies the byte
into `+0x8` of a struct pointed to by global `0x895DBB` (gated on that pointer being non-null) - plausibly a HUD
widget's own state field, not traced further.

### Watchtower sentry scan and alarm (0x40BD20) [exe]
Found this session, tracing from the already-known `<TYPE>_DT_RADIUS` constants ("Constant table") through their
only two readers (`0x40B450`, `0x40BD20`) - **the exe-side mechanism behind the reported "Tower alert"**.
```text
fn(building): only for building+0x2b==4 ("tower", docs/unit_types) AND occupied (+0xa6!=0) AND its first valid
  garrisoned occupant (+0x86, via 0x890390) is specifically TYPE 3 (warrior) - a tower manned only by a brave,
  priest etc. never arms this check
radius = DT_RADIUS[occupant type] (person-type table 0x5a7060/stride 0x32 +0x22; defaults 4/7/5/5/8/3 for
  brave/warrior/religious/spy/super_warrior/medicine_man) + a small building-height bonus (+0x41)
  (0x40B450 computes this same radius standalone - read by two unrelated range-display consumers,
  `add_tribe_unit_to_globe`/0x41F16C and `set_landscape_pos_fields_2`/0x502136 - neither is the scan itself)
scan the disc of MWSEARCH rings 0..radius round the tower's cell (0x49A2F0 mode 2: dx² + dz² < (radius+1)²,
  corrected 2026-12-23, not a square) for ONE
  eligible enemy: different tribe, hostile relationship (both ways), alive, visible (LOS check, not hidden,
  not mid-conversion, not already preaching/attached), and the SAME attacker/candidate type-pairing rule used
  by the melee scan and the Angel of Death's hunting AI - for a plain warrior sentry this means it never
  detects an Angel of Death
found → a SECOND pass over the same cells flags (a bit on +0x14) every OWN unit and OWN building (of a type
  flagged "reacts" in its own type table) in range, then gives each of them (skipping any already busy with an
  excluded order) order KIND 19 ("attack (generic)", `attack_order_handler`/0x51A2A0) via one SHARED command
  group - i.e. a rally-to-defend call, not a direct sound/icon trigger (who exactly: "Call to arms: who answers")
```

#### Call to arms: who answers [exe]
Read 2026-12-23 (`0x40BD20` from 0x40C037 on).
```text
second pass, same disc, cells only (no line of sight):
  every class-1 unit of the tower's tribe on a covered cell, except the tower's own warrior -> marked
  the building on a covered cell, of the tower's tribe, whose type has flag 0x400 in its record word +0x48
    (0x5A7270): building types 1-3, the three hut sizes only -> marked
then for each of the tribe's buildings (list tribe+0x885) that is marked: unmark it, mark every valid occupant
  of its slots (count = the type's +0x20 slots, 0x5A7248) -> the people inside huts answer too
then for each of the tribe's people (list tribe+0x881) that is marked: unmark it, and it answers only when
  its person state has flag 0x10 in the state table 0x5A6F7A (5 bytes a state):
    states 1, 4, 10, 11, 12, 13, 14, 17, 18, 19, 21 (housed), 30, 33, 35, 36, 43 (person_states.tsv)
  and, in state 10 (carrying out an order), its order's kind has no flag 0x80 in the kind table 0x5A7DCC
    (22 bytes a kind): kinds 19, 21, 28 (attacks), 27 (not identified), 31, 32 (preacher approach),
    33 (vault) are left alone; every other order (walking, building, wood, entering, worship...) is dropped
  the first one creates the shared group: order kind 19 aimed at the tower's door point (building +0x7A/+0x7C
    and the shape table 0x59DF3C, as the arson code), with an area of 2R - 4, R = the tower's coverage radius; each
    answering person joins it (0x436D00), +0xC bit 0x10 set, +0x14 bit 0x2000000 set
```
- No person-type filter: a shaman, a spy or a preacher answers when its state and order allow it (unverified in
  play). Fighting people (states 25, 29), burning or dying ones, and people in buildings other than huts (a
  training hut, another tower) do not.
- The order is one group order on a place, not a target per person: the kind-19 handler picks the fight
  (`0x51A2A0`), each person its own.
- **How far they look** (read 2026-12-25, static): the square of cells round the door point's cell, R - 2 cells each way.
  With `WARRIOR_DT_RADIUS` 7 and the tower low down: 5 cells each way (11 x 11), a little inside the tower's own
  coverage; a higher tower adds its height bonus to R. They scan every 4 turns once within
  (area + 2) x 512 + 56 units of the door point on both axes (`0x438AF0`; 12 cells here), so at once, while walking.
  A scan that finds nobody ends the order. A firewarrior scans the same square, once the door point is within its own
  range, and takes only who it can shoot from where it stands.
**No sound or notification-record write exists anywhere in this function.** Kind 19's own handler, `0x51A2A0`,
is where the attack is carried out. **Corrected 2026-12-08**: the tower alert itself is a different mechanism, an
enemy standing inside the local player's tower coverage, with its own sound 0x23 - see "Alerts, group numbers and
tower coverage".

**Correction of this session's own first pass**: `0x40BD20` is never reached from an unconditional "for every
tower, every turn" loop - its only call path is through a small per-[tribe][type] worklist walker (`0x40BCE0`),
which in turn has exactly two callers: `process_tribe_cmd` (0x44191C, raw command id 0x7C) and the level-script
interpreter (`interpret_script`, 0x48E2B7, opcode `CALL_TO_ARMS`/1198 per ai-scripts.md). The first draft of this
section called the `process_tribe_cmd` path "a debug/cheat case" and concluded the whole mechanism was
"script/command-triggered per level, not a native always-on engine check" - **that was wrong, caught when the
user pointed out the alarm also happens in multiplayer, where campaign-style level scripting doesn't apply.**
Tracing further: `process_tribe_cmd`'s command id 0x7C is drained every turn for whichever of the 4 tribe slots
has one queued (`process_tribes_cmd`/0x43E890 - runs in every game mode, not campaign-specific), and that command
is queued by an ordinary **player hotkey**: `process_cmd` (the UI command dispatcher, own command id 0xBF) calls
`set_tribe_command` (0x479CF0) with literal opcode 0x7C for the local player's own tribe - almost certainly
shortcuts.md's already-documented "**B** (double tower alarm): nearby followers help the tower", which this
session hadn't cross-checked before writing the first draft. So the real mechanism is a plain player-triggered
command available in any mode, not level-script content; `CALL_TO_ARMS` is a secondary, rarely-used (1 level
total, per ai-scripts.md's own usage count) way to invoke the identical engine primitive for scripted campaign
moments. The argument
`0x40BCE0` takes from `tribe+0xC22` is the tribe number, not a building type (corrected 2026-12-24): it walks that
tribe's building list and `0x40BD20` itself keeps only the towers (type 4). Space's jump to the tower alert is in
"Alerts, group numbers and tower coverage".

**Correction**: order kind 30 (0x1E), catalogued as "alarm" in `pop3-rev/docs/functions.tsv` from its Ghidra-
adjacent name, turns out on reading its handler (0x43DAA0) to be an ordinary "walk to this building" unit order
(an arrival check against a building, no sound or notification anywhere in it) - the "alarm" label looks like a
guess, not confirmed sentry/tower behaviour; left as-is in the catalog with a note, not renamed outright.

### Guard the shaman (G key) [exe, measured]
**Reported (player observation)**: pressing G with followers selected makes them regroup next to the shaman and
turn to face her; pressing G with nothing selected cancels it.

**First pass of this session's own tracing was wrong, caught by a live memory trace.** A static reading
identified `ui_cmd 0x6D -> tribe_cmd 0x6E` (living-shaman gate, writes a position/mode onto the shaman, sets her
own person state to 38) as a strong-looking candidate for G. A live watch of the running game (`watch_guard2/
3/4.txt`, following the shaman's own fields and every selected unit's command-group slots at 50 Hz) proved this
candidate never fires on an actual G press - a coincidental false lead, not G. State 38 is real, traced code
(left in `person_states.tsv` under a corrected name, trigger unidentified), just not this.

**The real mechanism, confirmed live both ways:**
```text
ui_cmd 0xC1 (process_cmd, Ghidra caseD_c1) -> tribe_cmd 0x82 (process_tribe_cmd, caseD_82, 0x441FA3)
  -> 0x443B40(tribe_idx, bool_arg)
```
`0x443B40` walks the tribe's own person list (not buildings - an earlier pass of this analysis, inherited from
before this session, wrongly called it "rings a tribe's buildings with an alarm order"):
```text
any non-shaman unit currently selected (+0x7A bit 0x80)?
  yes -> give each one order KIND 30 (0x1E) targeting the shaman (the value at her own +0x24 field, plausibly
    her own cached id), sharing one command group, into each follower's SECONDARY group slot (not primary);
    then clear that follower's own selected flag
  no  -> instead scan the whole person list for anyone already in state 10 with +0xA7==0x1E (a "currently
    escorting" marker) and CANCEL that order - "stop guarding"
```
Order kind 30 itself (`0x43DAA0`, also corrected this session - an earlier pass called it an inert one-shot
"walk to a building" order) is a genuine **continuous escort**: every tick it re-reads the reference unit's
*current* live position (not a frozen target), keeps the follower within ~824 units of it on both axes, and
never reports itself done while the reference stays alive (it runs every 4 turns, see "A guard's own look"
below). Live-confirmed exactly: a selected follower given
this order continuously circled the stationary shaman at a ~200-unit working radius, matching "regroup next to
the shaman" - the "turn to face her" half (facing/orientation) wasn't separately instrumented but is consistent
with ordinary walk-facing toward a moving destination. The player also confirmed live that G with no selection
cancels an active guard, matching the second branch above exactly.

**The circling, measured** (`watch_guard4.txt`, one follower around a standing shaman; one trace line taken as one
game turn, which the approach phase confirms: ~80 units per line there, a brave's 70-87 walking speed):

| | Value |
|---|---|
| radius | 198-202 units, steady (0.39 cell) |
| angular speed | ~9.8° per turn, 36-37 turns per lap (~3 s at 12 turns/s) |
| speed along the ring | ~35 units per turn, about half the walking speed |
| direction | constant, one way round for the whole trace |

The approach overshoots her (closest ~47 units), then settles straight onto the ring within 3 turns.
The ring is **not coded as an orbit**: the escort order has no angle or radius anywhere. Inside its ±824 box it
just does nothing that turn (no new walk), so the circle is a side effect of the per-turn person steering chasing
a point it never reaches. Two candidates in the person physics step, not yet told apart: the per-type turn limit
(the brave's is 256/2048 = 45° per turn, which alone would give a ~90-unit ring, not 200), or the proportional
turn mode (heading closes `gap / k` of the gap each turn; `k` ≈ 9 gives exactly 10° per turn at 200 units). Why the
speed halves on the ring is also open. So these numbers hold for one follower (type not logged, its walking speed matches a brave) guarding a standing
shaman; the radius
plausibly varies with type and speed, and several guards together were not traced.

Two open items, both low priority given the mechanism itself is now solid: what the shaman's own `+0x24` field
actually is (read as her target id - plausibly a self-reference, not independently confirmed), and whether the
unread `0x433490`/`0x4999D0`-sourced `bool_arg` changes anything in either branch.

**The shaman is NOT protected from attack while guarded - live-tested and disproven.** The player's own
hypothesis ("an attack on the shaman is absorbed by a guard instead of her") was checked by watching the
shaman's and every guard's own person state for entry into fight/pre-fight (25/29) on a live level with several
guards active (`guard1.txt`). She entered state 25 (an ordinary Fight, not merely a pre-fight) at the exact same
moment as two of her own guards, all three going straight to state 25 together while a fourth unit (not on a
guard order at the time) had gone through the normal pre-fight (29) moments earlier - i.e. she joined the SAME
fight ring as her guards, she was not excluded from it. This reads as the already-documented auto-attack/melee-
scan rule applying normally to her too: one nearby unit's scan starts a fight, and other eligible units nearby -
guards and the shaman alike - then match the scan's own "a fight controller to join" result (Reference,
"Auto-attack") and join the same ring (up to 6 participants) rather than her being specially redirected around.
So guards appearing to "take the hit" in practice is better read as "whoever the attacker's scan reaches first
starts the fight, then everyone nearby piles into the same ring" - not a deliberate protection mechanic.

**A guard's own look (traced 2026-12-23).** Guarding does not silence the auto-attack, and the escort itself has
no enemy logic: a guard defends her only because it stands next to her and keeps its ordinary scan.
```text
the escort, kind 30 (0x43DAA0), acts every 4 turns (class_counter & 3 == 0), not every turn:
  the shaman gone, dead, or in a vehicle or building (her +0x9F) -> the order ends
  first turn: walk to her; then, more than 824 on either axis from her: walk again (re-path only when the
    current destination is 440 or more off on an axis); within 824: nothing
  never reads her fight controller (+0x9D), never scans
the scan (0x4D4690, every 4 turns as for everyone): radius = order kind table 0x5A7DC0 + kind*22, byte +3;
  kind 30's is 1 = the person type's full sight (type +0x18), as for an auto-attack (kind 21)
  the may-scan gate 0x4D44E0 accepts kind 30 explicitly (0x4D4644), before the one test that silences people
    on a player's order (group flag 0x40 with type byte +0x31 bit 0x8); G's group has flags 0
  centred on the GUARD's own cell, a square of (sight rounded down to even) + 1 cells:
    brave, warrior 5 (5x5 cells); preacher 3 (its conversion scan); firewarrior 11 (its own shot scan);
    spy 0: a spy guard never engages
  matches any enemy person, not only her attackers (enemy buildings and fights to join are matched only by
    states with flag 0x8; state 10 has none)
a match: an attack (kind 21) in the PRIMARY order slot; the guard order stays in secondary slot 0
after the fight: back to state 10, which re-initialises the active order (target = the shaman again,
  sub-state 0); the attack done, the order advance picks secondary slot 0: it walks back and guards again
```
So guards fight any enemy within about 2 cells of themselves (braves, warriors), wherever she is in the 824 box,
chase as far as the fight takes them (the escort does not run meanwhile), and return to her. Measured 2026-12-23
(pop3-rev `docs/cheat.md` "Hut with 3 people inside, live", `hut3_guards_win.log`): 5 braves guarding the shaman
as she walked up to an occupied enemy hut each gave themselves an attack (kind 21) on the hut or its occupants;
2 turns after their target was gone or their fight won they were back on kind 30, round her again.

Measured again on level 1 (2026-12-04, pop3-rev `docs/cheat.md` "Level 1 from save \"3\""): G is the only way
to give it from the mouse side. Clicking the shaman with a warrior selected just selects her (no order), and so
does Ctrl + click. Click one warrior then G: it went to state 10 sub 1 at once and walked to her; 8 warriors done
one by one this way, all following her across a Land Bridge afterwards.

### Alerts, group numbers and tower coverage [exe]
Traced 2026-12-08. Every alert below is skipped while a global "alerts off" bit is set (cleared at level setup).
That bit (`level_flags_2` 0x89C66D bit 0x8, also read by the advisor tips 0x499D90) has no setter in this build:
no `or`, no other write, no cheat-menu entry points at it, so the alerts are always on (checked 2026-12-23).

| Kind | Raised by |
|---|---|
| 4, spell cast | creating a spell of another tribe whose record +0x35 is 1 (bolt, whirlwind, swarm, hypnotism, firestorm, erosion, swamp, land bridge, angel of death, earthquake, flatten, volcano); holds the spell, tribe and position; timeout = record word +0x36 (120/360/360/120/360/360/360/360/240/360/120/720 in that order); no distance check |
| 5, battle | a fight or pre-fight starts |
| 8, preaching | a preacher's strike hits one of your people |
| 9, firebolt | a firewarrior's shot hits |
| 6, worship | someone prays at a head and the last counted prayer is not the player's (debounced until nobody prays or the player is last) |
| 3, information | scripts, advisor tips, one text 520 |
| 7, return zoom | no creator found |

Battle alerts (5, 8, 9):
```text
one of the two tribes is the player's
skip if the unit is within 4096 of the camera look point (camera pos + 2048 along the yaw)
skip if a message of the same kind is within 12 half-cells, or a recently deleted alert spot is (16-entry list,
    200 turns, 800 with a slot flag)
zoom target = the unit's cell; return point = the camera; colour = the other tribe
```
The deleted-spot list (0x684132, 16 entries of a cell word and a 14-bit countdown, count 0x6841E4), 2026-12-23:
```text
a message slot is freed (0x432160 from the 4 free paths: timeout loop, eviction when full or over its kind's cap,
    the dialog's Delete, Shift + right click):
  only kinds whose record byte +0x17 is non-zero (the battle family: 5, 8, 9 -> 1, 2, 3), and not when the slot
  was freed by its own timeout running out (slot flag 0x10000, set with the expiry)
  -> spot = the slot's zoom cell, countdown 200 turns; 800 (200 x 4) when slot flag 0x8000 is set, which only
     Shift + right click on the icon sets (0x431140: the click deletes a slot with flag 0x1 and marks 0x8000)
  list full: the entry with the least time left is replaced (not the oldest)
each message tick (0x4314C0 with its "a turn ran" argument, unverified): each live entry's countdown - 1,
  freed at 0
the near test at creation (within 0x90, the same measure as the "same kind still up" test) reads the live
  entries whatever kind they came from
```
So spell-cast and worship alerts never leave a quiet spot, and an alert that simply times out leaves none either.

Tribe colour on an alert's icon (`draw_message_icon` 0x49F9C0, slot `+0x1F` = tribe + 1, set by the spell and
battle alerts), 2026-12-23:
```text
w, h = the icon's size in pixels; inset = max(3, w / 16); bar_h = max(5, h / 8)      (integer division)
rect = left + inset .. right - inset, from bottom - inset - bar_h to bottom - inset     (a bar along the bottom,
       inset from the sides and the bottom by the same amount)
colour = palette index, byte 0 of the tribe's 5-byte colour record (0x5A89C8 + 5 x tribe)
draw 1: the rect filled, translucent (render flag 0x10: alpha = 256 - a global level 0x5DA07C)
draw 2: the same rect as a 1-pixel outline, opaque, same colour (flag 0x4, draw_rect_colour 0x516860)
```
drawn after the frame and the zoom marker (hfx 177), before the kind's picture.
Tower alert: every 16 turns per person, an enemy (not allied, alive, not invisible) standing on a cell covered by
one of the player's towers (a disguised spy counts only on a spy-garrisoned tower's cell) is recorded for 96 turns;
sound **0x23** (`fgtalarm`) repeats every 32 turns, at turn % 32 in {0, 20, 24, 28} when the cell is also seen.
Space jumps the camera to the alert cell and clears it.
The alert holds one unit (0x8922DC) and its cell (0x89C6A1); 2026-12-23: the scan skips the unit already held,
and any other eligible enemy found takes its place (unit, cell, 96 turns again): a new sighting moves an alert
still up, the held unit itself never renews it. The alert ends when the 96 turns run out, or at once when the
held unit is gone (+0xC bit 0x1) or in person state 23, 25 or 29 (0x4F0E00); then the held unit can be
seen again at its next 16-turn look.

Tower coverage radius: `R + floor(h * R / 2048)`, `R` = `<TYPE>_DT_RADIUS` of the occupant, `h` = the building's
height (0..1024), so at most 1.5 R (a warrior at h 1024: 10). Spell range does not use it.
Covered cells (0x502090, rebuilt for a tribe when one of its buildings changes, flag byte 0x96EACE): for each
occupied tower, the MWSEARCH rings 0..radius round the tower's cell, i.e. the cells with dx² + dz² < (radius + 1)²
(rev/fog-of-war.md "Revealing": disc r), wrapping round the map; cells holding a building are covered too.
The call to arms uses the same disc ("Call to arms: who answers").

Group numbers (replaces the old "dismiss/clear all notifications" reading): holding the key with scan code 0x33
(`,` on QWERTY, `;` on AZERTY; ui_cmd 0xB7 press, 0xB8 release) shows every grouped unit's group number 1-6 over
it; pressing a group key shows that group's numbers for 6 frames. Static only: a live key test in the headless
rig did not register. 2026-12-23: both bindings (keymap records 94, 95) carry keymap flag 0x2, which the lookup
(0x489470) honours only in cheat mode (0x89C662 bit 0x80, see "Pause, game speed and cheat-mode keys"): holding
the key does nothing in a normal game, which also explains the dead live test. The 6-frame display on a group key
is not gated.

Sound 0xCF (`tweets`): every 8 turns a person with life <= max / 4 gets a low-health bit; while it is set the
low-health sparkles (hfx 1489-1498) are drawn and 0xCF loops, stopped when the bit clears. Not a building sound.

Followers page vehicle rows: rebuilt with the tribe's lists every recount; bit 0x100 when the tribe owns at least
one boat, 0x200 for a balloon, occupied or not (the type cells count only occupied ones).

## Messages: icons and the message dialog [exe, measured]
The level's messages (narrative, objectives, information, alerts) are icons in a column right of the side panel;
a message with text opens as a modal dialog ("OK" box near the top of the view). This is the "information"
bucket of "Notifications" above, now traced end to end. Addresses and records: `pop3-rev/docs/messages.md`;
live check on the tutorial (frame-by-frame memory log of the icons, screen bursts).

### Logic
**Messages**: up to 32 at once. Each has a kind, a dialog text (optional), a zoom position (optional), a timeout
in turns (0 = none) and flags. Kinds (tooltip texts 954-960):

| Kind | Timeout (turns) | Max at once | Bounce k (/256) | Default dialog buttons |
|---|---|---|---|---|
| Narrative | none | 1 | 100 | OK |
| Objective | none | 1 | 100 | OK |
| Information | none | - | 100 | OK, Delete |
| Spell Cast Alert | 500 | - | 64 | OK, Delete |
| Battle Alert (3 variants) | 500 (one: 250) | 8 | 64 | OK, Delete |
| Worship Alert | 500 | 8 | 100 | OK, Delete |
| Return Zoom | 100 | - | 32 | - |

Creating one when 32 exist, or the kind's maximum is reached, removes the oldest. Sound 0xE3 on creation.

**From the level scripts** (ai-scripts.md "Messages"): `CREATE_MSG_NARRATIVE` / `_OBJECTIVE` / `_INFORMATION`,
`CREATE_MSG_INFORMATION_ZOOM`, then options on the message just created (table below).

```text
text id = MESSAGE_TEXT[n]          n = the command's operand; the text is language text "text id" (lang00.dat)
CREATE_MSG_NARRATIVE n             message kind Narrative, text MESSAGE_TEXT[n]
CREATE_MSG_OBJECTIVE n             kind Objective, same
CREATE_MSG_INFORMATION n           kind Information, same
CREATE_MSG_INFORMATION_ZOOM n x z angle
                                   kind Information, same text; zoom target = cell (x, z) rounded down to even,
                                   +1, x 256 (the cell's centre, world units), the angle as given; the current
                                   camera position and angle are kept as the return point; timeout 3000 turns
                                   (250 s); flags DELETE_ON_OK, RETURN_ON_OK, OPEN_DLG_ON_RMB_ZOOM and
                                   ZOOM_ON_LMB_OPEN_DLG set
OPEN_DIALOG n                      plain OK dialog (no icon), text MESSAGE_TEXT[n]
all five: skipped (no message, no dialog) while AUTO_MESSAGES is OFF
```

`MESSAGE_TEXT` is a fixed table of 156 entries in the exe (0x5AE310, u16 each; the next table, 0x5AE448, holds
debug labels). It is **not an offset**: e.g. level 1 (`cpscr010`) `CREATE_MSG_INFORMATION 78` is text 611, the
level's opening message (508 + 78 = 586 is a build-failure text).
The shipped scripts use operands 0..150 only. Values, 16 per row (first index of the row on the left):

```text
  0:  686  688  692  694  697  699  701  707  709  713  710  715  702  717  690  646
 16:  719  525  526  527  528  529  530  531  532  533  534  536  537  538  539  540
 32:  541  548  549  550  551  552  553  554  555  556  559  560  561  562  563  564
 48:  565  566  668  669  672  673  675  676  677  679  680  681  684  567  634  635
 64:  636  637  695  638  644  645  651  657  658  659  661  664  665  568  611  612
 80:  613  614  615  616  617  618  619  620  621  622  623  624  625  626  627  628
 96:  629  630  631  632  670  633  641  642  643  648  649  650  666  652  654  655
112:  656  542  543  544  545  546  547  557  569  570  535  558  572  571  711  703
128:  704  705  662  682  573  574  575 1216 1217 1218 1219  639 1220 1221 1222 1223
144: 1224 1225 1226 1227 1228 1229 1231 1299 1300 1301 1302 1303
```

**`AUTO_MESSAGES on_off`** (ai-scripts.md, "no meaning in the wiki"): OFF sets a global "script messages off"
flag, ON clears it; the level setup clears it. While it is set, the five commands above do nothing, and
`DISABLE_USER_INPUTS` / `ENABLE_USER_INPUTS` are skipped too. It is **not** the user-input lock: the message
commands run normally while user input is disabled (level 1 creates its first message before
`ENABLE_USER_INPUTS`). Used twice, in `cpscr058` and `cpscr059`, both right after the level's last message (059:
once its timer reaches zero, information 131 = text 662, then `AUTO_MESSAGES OFF`), so later script messages
stay silent.

Options on the message just created:

| Option | Effect |
|---|---|
| `SET_MSG_TIMEOUT` | removed after N turns |
| `SET_MSG_DELETE_ON_OK` | OK also removes the icon; no Delete button |
| `SET_MSG_AUTO_OPEN_DLG` | the dialog opens by itself when the icon first lands (most story messages) |
| `SET_MSG_OK_SAVE_EXIT_DLG` | buttons OK, Save, Exit |
| `SET_MSG_RETURN_ON_OK`, `_DELETE_ON_RMB_ZOOM`, `_OPEN_DLG_ON_RMB_ZOOM`, `_CREATE_RETURN_MSG_ON_RMB_ZOOM`, `_OPEN_DLG_ON_RMB_DELETE`, `_ZOOM_ON_LMB_OPEN_DLG` | flags for the right/left-click behaviours; unused by the shipped levels, not read in detail |

`OPEN_DIALOG` (unused in the shipped levels) opens a plain OK dialog with no icon. The game's own messages (the
advisor tips, the alerts) use the same system.

**Icons, clicks** (from the tooltips; the click code is not read line by line): left click on a message with
text opens its dialog; right click zooms to its position (objective, information, alerts; Return Zoom brings the
camera back); Shift + right click deletes it.

**The dialog** (`open_message_dialog`, by type):
```text
buttons: OK only (narrative, or DELETE_ON_OK) | OK, Delete (information, alerts) | OK, Save, Exit (the option)
while it is open or opening: the game turn is not run (single-player also pauses), input goes only to the dialog
OK      close, unpause, remove the icon if DELETE_ON_OK
Delete  close, unpause, remove the icon
Save    quick save (single-player), a one-line result message, the dialog stays
Exit    close, then the pause menu (as Esc)
any button: sound 0x6A; a click on the dialog's own icon = OK; Return dismisses it (live)
```

**Icon physics** (per rendered frame; y and speeds in 1/65536 of the screen height, so 1 line at 480 = 136.5):
```text
order: oldest at the bottom of the screen, each newer one rests on the one before (the stack grows upwards)
new icon: y = 0 (top), v = 1092 + random(0..546) downwards
each frame: y += v;  if y >= floor (the top of the icon below, or the screen bottom):
                         y = floor; touched
                         if v > 1365: v = -(v * k >> 8)  (bounce, sound 0xE4); if the icon below is itself
                                      still moving, the speed goes to it instead and this one stops
                         else: rest
            an icon going up into the one above passes its speed up the same way
            v += 1365   (gravity: 10 lines per frame², about 0.02 of the screen height)
the dialog of an auto-open message starts growing at the first touch, while the icon still bounces
removing an icon re-sorts the stack; the ones above fall with the same rule
```
Bounce as a function of the impact speed V (exact, integer maths): if V <= 1365 it rests; else
`U = floor(V*k/256) - 1365` (upward speed), peak `H = n*U - 1365*n(n-1)/2` after `n = floor(U/1365) + 1` frames,
back down after `ceil(2U/1365) + 1` frames at `V' = (ceil(2U/1365)) * 1365 - U`, repeat. Approximately
`V' = (k/256) V - 683`. A new icon hits its floor at 78-98 lines per frame after 8-10 frames.
Measured (tutorial, ~35 fps): 1399 start, +1365 per frame, impact 13684 after 10 frames, bounce -3980, second
touch 4210 -> -279, rest at the bottom: every frame equal to this rule. At 480 lines a narrative icon bounces
about 57 px then 2 px; an alert about 20 px; a Return Zoom icon barely lifts.

### Original look (specific to the original)
- **Icons**: a column at x = 0.156 x screen width (right after the 100 px panel at 640), 32 x 25 px at 640x480,
  tooltips 954-960. Each icon is a small button: the 9-slice small-button frame (hfx 1005-1013 normal, 1014-1022
  pressed; pressed while its dialog is open or opening), with the kind's picture centred on it (`hfx0-0.dat` ids,
  from the kind record; the same id pressed and not):

  | Kind | Picture |
  |---|---|
  | Narrative | sprite 171 |
  | Objective | sprite 175 |
  | Information | sprite 174 |
  | Spell Cast Alert | the cast spell's own panel icon (spell record, normal / pressed) |
  | Battle Alert | sprite 176 (the two variants: 179 and 178) |
  | Worship Alert | sprite 172 |
  | Return Zoom | no sprite: the letter "R" in the panel font, centred |

  A message with a zoom position also gets sprite 177 near its right edge; an alert with a tribe gets that
  tribe's colour drawn on it (shape not read). What each id looks like is from sprites.md, not checked here.
- **Dialog box**: the info-window frame, hfx 1450-1461 plus the fill 1462 ("Message dialog assets and colours"
  below).
- **Dialog buttons**: the large 9-slice button frame, hfx 821-829 normal, 830-838 hovered, 839-847 pressed (not
  the Build panel's 794/803/812 sets).
- **Dialog layout** (from the dialog font's letter "A", width `aw`, height `ah`): text wrapped at the 3D view's
  width minus 12/32 of it (about 5/8 of the view, 0x4AFEF1), lines left-aligned, one `ah` apart; the text block
  centred horizontally in the box, its top one button height below the box top; button height `1.375 ah`, width = label + 2 button heights, gap `3 aw`, padding `1.5 aw`; box =
  the wider of the text and the button row plus padding, height = text + button + 5 paddings, both rounded up to
  whole frame tiles; centred horizontally in the 3D view, top at 1/32 of the view's height; buttons `0.75 ah` above
  the bottom, a single one under the text's left edge, two or three spread across the text width.
- **Drawing**: frame and fill see-through, then the text and the buttons opaque, in the order and with the
  sources of "Message dialog assets and colours" below. Opening from an icon: the empty frame grows from the
  icon's rect to the box in fps/5 frames (4..16, about 0.2 s); OK/Delete shrink it back into the icon.

### Message dialog assets and colours [exe, files]
Every pixel of the dialog comes from the user's install; nothing is a fixed colour of the exe (Direct3D build,
`draw_message_dialog` 0x525650, frame 0x523D40).

| Part | File and entries | Drawn |
|---|---|---|
| frame corners | `data/hfx0-0.dat` 1450 TL, 1451 TR, 1452 BL, 1453 BR | native size, 1/3 over the scene |
| top / bottom edges | 1454-1457: tile i = 1 .. cols-2, odd i 1455 / 1457, even i 1454 / 1456 | native size, 1/3 over the scene |
| left / right edges | 1458-1461: rows 1 .. rows-2, 1459 / 1461 when cols is even or <= 2, else 1458 / 1460 | native size, 1/3 over the scene |
| fill | 1462, one quad over the inner (cols-2) x (rows-2) tiles, repeated at native size (flags 0x4/0x8 keep the quad's texel extent at the inner size instead of the sprite's, 0x4F995C) | 1/3 over the scene |
| text and button labels | `data/f00t3-0.dat` at 640x480 or more, else `f00t4-0.dat` (`0x8928DE`) | opaque, the glyphs' own colours |
| buttons | `hfx0-0.dat` 9-slice 821-829 normal, 830-838 hovered, 839-847 pressed (0x4A2560); within a set: +0 TL, +1 TR, +2 BL, +3 BR, +4 top, +5 bottom, +6 left, +7 right, +8 centre (table 0x5CACC8 = 821, 825, 822, 827, 829, 828, 823, 826, 824 in TL T TR L C R BL B BR slots); 8x8 pieces, edges and centre repeated to the exact size, the last tile cut | opaque |

```text
palette  = the current game palette: the level theme's pal0-X.dat; every pixel here (frame, fill, glyphs,
           buttons) is a plain palette index, read as a colour. The frame pieces sit in the alpha-sprite id range
           (1090-1499) but this draw path does not use the alpha table: their bytes (151-156, oranges and golds)
           are colours.
tile     = size of sprite 1462 (w, h); box = cols x rows tiles ("Dialog layout")
set sprite flag 0x8 (0x5DA074) for the whole frame:
    corners, edges (table above), then the fill: one textured quad of sprite 1462 at the inner rect
    ((cols-2) tile_w x (rows-2) tile_h), quad flags |= 0xC
    flag 0x8 with no colour table selected (0x5D5708 = 0x974560): vertex colour = (0x5D570C << 24) | 0xFFFFFF,
    render mode 0x51; 0x5D570C = 0x55 (85) in play (exe default; the pause text fade leaves it at 0x55)
    set_renderer_state 0x47D6F0: SRCBLEND SRCALPHA, DESTBLEND INVSRCALPHA; mode bit 0x40 -> TEXTUREMAPBLEND
    MODULATEALPHA when the device offers it (0xAFC2F4 +0xD08), else MODULATE
    -> each frame pixel = 1/3 its palette colour + 2/3 the scene (alpha 85/255)
    8-bit path (software renderer, and the low-colour capture checked): the same flag draws through the level's
           ghost0-X.dat, out = ghost[sprite_index * 256 + background_index]; the table is 0.34 sprite / 0.66
           background (least squares over all 65 536 pairs, themes 0 and c): the same 1/3 mix, quantised to the
           palette [measured: a theme-c screenshot's box colours (203,185,172) and (168,176,186) are exactly
           ghost0-c[151..156 * 256 + its sky indices]]
clear flag 0x8
text: wrapped lines, font above, plain glyph driver (0x591688): each glyph pixel = palette[its index], opaque;
      UI entry 0x89C6F4 is set as the text colour but only the system-font path (0x493210, 0x451BA0) uses it
buttons: 9-slice by state, opaque; label in the same font and colours, centred
```
- **Colours of the text**: f00t3's glyph indices are mostly 197, 159 and 157, with 236-238 on the edges; f00t4's
  are 152, 150 and 130 (with 155-158). Read them through the level's palette, never a hard-coded RGB (themes 0, 7
  and k give the same result: that part of the palette is shared).
- **The see-through look**: no opaque backing: the frame and the fill are their own orange-gold colours at 1/3
  over the 3D view, so over a pale sky the box reads as a flat warm beige, over land darker. Only the text and the
  buttons are opaque.
- **Font by resolution** (0x42BDE0): f00t3 when screen width x height >= 307 200 (640x480), else f00t4 (the
  screenshot checked was below that: its glyph colours are f00t4's 152, 150, 130, 156-158).
- Unverified: whether quad flag 0xC repeats 1462 across the inner rect or stretches it (one tile's texture either
  way); the software build (`POPTB.EXE`, 0x5DA078 set) draws through another path, not read.

## Build panel building buttons [exe, screenshot]
The Build tab (panel 3, page rect x 0, y 204, 100 x 277 in 640x480 units, the same as the Spells page) holds 9
buttons from a fixed exe table: 66-byte widget records at 0x5CC458, ended by a kind-9 record. Each record gives
its own place (+0x19/+0x1B, page-relative; the widget builder 0x44CA80 adds the page origin), its box (+0x21/+0x23,
46 x 52 for all), its building type (+0x37), its tooltip text (+0x2D) and **its idle picture as an absolute
`hfx0-0.dat` sprite id** (+0x25, copied as is into the live widget's +0x4F). Nothing is computed from the
button's row or column:

| Slot | Page x, y | Panel x, y (640x480 units) | Type | Building | Idle sprite (+0x25) | k = sprite - 1028 | Text |
|---|---|---|---|---|---|---|---|
| 0 | 3, 3 | 3, 207 | 1 | hut | 1028 | 0 | 768 |
| 1 | 49, 3 | 49, 207 | 4 | drum tower | 1029 | 1 | 769 |
| 2 | 3, 57 | 3, 261 | 7 | warrior hut | 1030 | 2 | 770 |
| 3 | 49, 57 | 49, 261 | 5 | temple | 1032 | 4 | 771 |
| 4 | 3, 111 | 3, 315 | 6 | spy hut | 1033 | 5 | 772 |
| 5 | 49, 111 | 49, 315 | 8 | firewarrior hut | 1031 | 3 | 773 |
| 6 | 3, 165 | 3, 369 | 13 | boat hut | 1034 | 6 | 774 |
| 7 | 49, 165 | 49, 369 | 15 | airship hut | 1035 | 7 | 775 |
| 8 | 3, 219 | 3, 423 | 17 | camp fire ("guard post" in the keymap section) | 1036 | 8 | 776 |

- Two columns at x 3 and 49 (46 wide, no gap between them), rows 54 apart (52 high plus a 2-unit gap); slot 8 is
  alone on the fifth row and the place right of it (49, 219) has no widget at all. The last row ends at y 475.
- **k is not the slot index.** The sprite ids run in the building cursor's own order (hut, drum tower, warrior,
  firewarrior, temple, spy, boat hut, airship hut, camp fire: the pictures 1028-1036 match `POINT0-0.DAT` 58-66
  one for one), while the panel places temple before firewarrior. So the temple button shows 1032 and the
  firewarrior button 1031. There is no off-by-one: sprite id N is the file's entry N (checked on the frame table:
  794-797 are the TL, TR, BL, BR corners in the file, in the order the exe's 9-slice table names them; 1055 is the
  "?", 350 the sparkle). A reimplementation should key the picture by building type (or store the sprite per
  button, as the exe does), never derive it from the slot.

Each building has three ready-made pictures of the same size (below); no light, saturation or tribe remap is
applied, and they look the same with every level palette:

| Sprite | Look | Drawn when |
|---|---|---|
| 1028 + k | dark brown / purple carved picture, gold outline | available, not pressed (idle or hovered) |
| 1046 + k (idle + 18) | white, pale gold outline | available, a mouse button held down on it |
| 1037 + k (idle + 9) | all gold, with the "?" (1055) centred over it | discoverable |

```text
every turn, per button (0x49DA40):
  visible = 1                       # always: no button is ever hidden, the slots never close up
  enabled = 0; picture = 0; tooltip = 0
  state = availability(type)        # 1-3: the player tribe's three building masks (camp fire, type 17, also
                                    # needs a game flag); else 4 if the type is in the discoverable mask; else 0
  if state in 1..3: enabled = 1, picture = 1, tooltip = the building type record's text id (+0x2)
  if state == 4:    picture = 1, tooltip = text id 900 (the generic not-yet-available one)
draw (0x49D690), in this order:
  frame: 9-slice over the whole 46 x 52 box: 812.. while a button is held on it, else 803.. while the pointer
         is over it (the input loop flags the hovered widget, +0xC, enabled or not), else 794..; when not
         enabled it is drawn with the blend flag (0x5DA074 bit 8) and does not show at all [screenshot]
  picture (if picture): sprite = idle (+18 while held) if enabled, else idle + 9; centred in the box
  state 3: sprite 350 (sparkle) on top, every other pair of frames (frame counter bit 1), its top-left at the
           box's top-left plus half the sparkle's own size, unscaled
  state 4: sprite 1055 ("?") centred in the box, over the gold picture
```
- **Centring.** In screen pixels: `left = (X0 + X1) / 2 - W / 2`, `top = (Y0 + Y1) / 2 - H / 2`, where X0/X1, Y0/Y1
  are the box's edges scaled to the screen (x by width/640, y by height/480) and W, H the sprite's size **both
  scaled by width/640** (integer division, truncated). The sizes differ by building (the idle, gold and white
  pictures of one building share theirs), so the offset from the box's top-left corner at 640x480 does too:

| k | Building | Size | Offset in the box |
|---|---|---|---|
| 0 | hut | 36 x 43 | +5, +5 |
| 1 | drum tower | 35 x 43 | +6, +5 |
| 2 | warrior hut | 38 x 47 | +4, +3 |
| 3 | firewarrior hut | 38 x 43 | +4, +5 |
| 4 | temple | 38 x 44 | +4, +4 |
| 5 | spy hut | 38 x 47 | +4, +3 |
| 6, 7, 8 | boat hut, airship hut, camp fire | 35 x 43 | +6, +5 |
| - | "?" (1055) | 36 x 42 | +5, +5 |

- **The three looks** (a render of the frame tables and pictures matches in-game screenshots of the hovered and
  pressed drum tower button, down to the fill colour):
  - idle: frame 794..802, a mid-gold fill (RGB 231,179,63) with a raised bevel (light top and left edges, dark
    brown bottom and right); the dark carved picture.
  - hovered: frame 803..811, the same raised bevel over a lighter, paler fill (247,215,123); still the dark
    picture.
  - pressed: frame 812..820, the same light fill as hovered with the bevel reversed (dark top and left, light
    bottom and right: the button looks pushed in); the white picture. The info strip shows the button's tooltip.
- **Disabled buttons show no frame** [screenshot]. State 0 (unknown building) and state 4 (discoverable) are not
  enabled, so their frame goes through the blend flag, and on screen nothing of it is left: no bevel, no fill,
  only the page's parchment (every pixel of an empty slot in a screenshot is a parchment colour). State 0 is
  therefore a blank patch of parchment, with no picture, no tooltip and no click; the other buttons keep their
  places. State 4 shows only the gold picture 1037+k and the "?" over it, both opaque (their exact palette
  colours are on screen), straight on the parchment; the gold picture is close to the parchment's own colours,
  so it reads as faint pale traces behind the "?". Neither reacts to a click: a press or a click callback only
  runs on an enabled widget (0x44BF50 and 0x44B130 test it); hovering one still shows its tooltip (state 4: 900).
  How the blend flag hides the frame quads but not the sprites (same flag, white colour 0x5DA0E0) is not traced
  in the renderer.
- **White picture = pressed only.** The white picture and the 812 frame both read the widget's left/right
  "button held" counters (+0x18/+0x1C, counting up while held for auto-repeat), set only by a press on an enabled
  widget. Hovering lightens the frame only; it also records the hovered type (0x5CAE74, used outside the panel)
  and shows the tooltip.
- Clicks: left (0x49D9B0, refused in some game modes) picks the plan and queues tribe_cmd 0x7A; right (0x49DA00)
  is the "look at the next one" of that type.
The small white icons 1075..1083 are not the panel's: they are the building type table's +0xA sprite, read only
by the reward icon floating over a vault ("The reward icon over a vault"). Static trace; the idle and pressed
looks are confirmed on screenshots, the rest not yet compared live.

## Player input: the keymap and HUD clicks [exe]
Every key press and release, and every mouse-button press and release over the 3D view, goes through one table:
the keymap. The exe ships a default keymap (188 bindings, a static table) that a saved keys file can override at
start. The keyboard handler tracks the modifier keys itself, then looks the event up; the mouse handler does the
same for the three buttons, which the keymap treats as three extra keys (left, right, middle).

```text
binding = (key, press_or_release, modifiers, condition, player_command)
  key: a scan code (arrows, F-keys, Enter, Esc, Backspace, Tab, the mouse buttons), or a character
       ('p', ' ', '+', '1'...) turned into the layout's scan code at load
  modifiers: required set and tolerated set over {Shift, Ctrl, Alt} (left or right key alike), or "any"
    matches when (held | tolerated) == (required | tolerated)
  condition: an optional predicate on the game's mode ("a building plan is held", "a flyby is running"...)
  flags (record +7, 2026-12-23, 0x489470): 0x2 = cheat mode only (skipped unless 0x89C662 bit 0x80);
    0x1 = kept in a networked game when a per-player network test (0x89C661 bit 0x8 and 0x894CFF) would
    otherwise drop the binding (exact rule not decoded)
on a key event:
  if a chat line is being typed: the key goes to the line editor, never to the keymap
  if a message box is open: only Esc and Space do anything (below)
  if the level status screen is open (below): a press closes it
  else: walk the bindings of that key in table order; the first whose press/release and modifiers match and
        whose condition holds wins, and its command runs (with the cursor's position)
```
- Bindings of one key are tried in table order, so a key has a priority list, not one meaning. **Space** has
  four, tried in this order:
  1. a building plan is held: turn the plan a quarter turn (4 orientations, a click sound);
  2. a level flyby is running: skip it ("Flyby cancel");
  3. the level is won or lost (any modifiers): open the level status screen (below);
  4. otherwise: jump the camera to the current combat alert, if one is pending (nothing happens if none is).
- The level status screen: `S` toggles it during play; after a win or a loss Space opens it (hiding the side
  panel, and pausing outside multiplayer). While it is open the HUD overlays are not drawn and the next key press
  closes it; after a win or a loss only Space does. (That this flag is the status screen is inferred from `S` and
  Space sharing its command, not checked live.)
- While a message box is open: Shift+Esc closes the box, Esc alone opens the in-game menu; Space only acts at the
  end of a level (the status screen above); every other key is ignored.
- The keymap also explains several earlier ambiguities: Esc is bound to seven commands, each under its own
  condition (close a plan, a query, the menu...), which is why one key looked like many commands.

### Chat (multiplayer) [exe]
- `M` opens the chat line (only in a networked game, unverified: the gate is a game flag earlier notes called
  "cheat mode"). While it is open every key edits the line (insert at the cursor, at most 80 characters), Enter
  sends it, and the game's other keys do nothing meanwhile.
- The chat panel holds a 2 x 2 block of recipient toggles, one per other tribe plus "All", each a name box next to
  a tick icon. Clicking one toggles it; turning "All" on ticks the three tribes too; ticking the last unticked
  tribe ticks "All"; unticking one tribe unticks "All"; the last ticked recipient cannot be unticked.
- On send: with nothing ticked or "All" ticked, one broadcast; otherwise one message to each ticked tribe.

### Right-click query [exe]
- Pressing the right button over the world (nothing held, no modifier) queries what is under the cursor: the
  hovered thing first, then the cell's occupant, by a per-class lookup. If something answers, the query shows and
  stays while the button is held; it is refreshed every frame, and closes once the button is up and the cursor has
  left the queried thing. Releasing the button only ends the "held" part. The tab switches are separate keys
  (Insert, Home, PgUp), not these commands.
- **On a person** [exe] (read 2026-12-29): only the player's own people answer; a wildman or another tribe's person shows
  nothing. An enemy spy passing for one of the player's opens no window: the click queues the tribe command 0x4E on
  it (the reveal, rev/orders.md "Spy disguise and infiltration").
- The person's window has no text, neither name nor kind: a life bar (life of maximum life), and a row of order
  icons, the order being carried out first, then those waiting, in turn order. Icons are `hfx0-0.dat` sprites:
```text
no order                                             39
move and most plain orders (3, 4, 5, 9, 14, 17, 18, 20, 23, 24, 26, 32)   25
attack (19, 21, 28)  26   | 8, 31, 34  27 | 7  28 (37 with the group's flag 0x8) | spy arson (13, 15)  29
work on a site (6)   30   | 22  31, or 32 when its target is a boat | 10  33 | 27, 33 (vault)  34
disguise (16)        35   | guard (11), 25, 30  36 | 29  38 | 0, 1, 2, 12  39
```

### Holding a building plan [exe]
Picking a building on the panel puts the game in a "plan held" input mode; the keymap then gives the mouse and
Space plan-specific meanings (each binding's condition is that mode):
```text
left button released, no modifier      -> place the plan, then stop holding it
left button released, Ctrl or Alt      -> place the plan and keep holding it (several plans)
  walls (type 10) stay held even without Ctrl
  guard post (type 17): a free cell queues a guard post; a cell already marked for a guard post removes the
    marks there; anything else is refused
  other types: placed directly, except under one game option (not identified) where an extra site check (not
    fully read) must pass and the click then queues a different command (not identified)
  placed: click sound 0x24; refused: error sound 0x25 and the plan stays held
Space (no modifier)                    -> turn the plan a quarter turn (4 orientations, sound 0x26)
right button released or Esc           -> put the plan away (back to the normal input mode)
Shift + right button released          -> remove the player's plan under the cursor, or a guard post marker
```

### Follow (`\`) [exe]
Read 2026-12-23. `\` (scan code 0x2B, no modifier) is ui_cmd 0x60, Shift + `\` is 0x61.
```text
follow target 0x969E8A: a unit id, written whenever the player's commands pick or order a unit
  (0x435CB0, 0x435EF0, several process_tribe_cmd selection cases, the selection helper 0x4458D0); writing a
  DIFFERENT unit there also switches following off (0x969E94 = 0)
\        : camera mode 3 (0x419A60(3, 0, 0)), then following on (0x419A20: 0x969E94 = 1, its counters reset)
           - pressing it again turns it on again; it is not a toggle
Shift + \: when word tribe+0xA37 is non-zero (read as "has an Angel of Death", unverified): the player's
           Angel of Death (person type 8) nearest the camera point becomes the target (switching following
           off if it changed), then as `\`
each drawn frame while on (0x419A90 from 0x4A4B9C): the camera point glides toward the target's position
  (step capped by (game speed + 1) x 192 per frame), and following ends when:
    no target, the target gone or not a person, or of no tribe
    the target stands still: walking speed +0x5F == 0, not housed (+0x76 bit 0x20 clear), +0xD bit 0x8 clear,
      for more than 8 consecutive frames (counter 0x969E9C, reset whenever it moves)
following is also switched off by: a mouse-drag camera move (0x4ADBB0), the camera jumps and modes that write
  0x969E94 (alert / message zooms through 0x417CA0, the landscape-shaping start and end, the flybys, the
  pointer-mode setter 0x47A550 in some modes, a level load), and any change of target as above
```
- So the original's `\` follows whatever the player last commanded until it stops walking; it does not end by a
  second `\`. Arrow-key scrolling was not found among the writers (unverified: the held-key camera path was not
  read).

### Stored groups [exe]
Read 2026-12-23 (keymap 0x5D5DE8; ui_cmd 0x84-0x89 store, 0x8A-0x8F select, 0x90-0x95 camera, 0x98 Shift +
Backspace; queue helper 0x47C350; tribe_cmd 0x46 store, 0x47 select).
```text
a person's +0x7A byte: bit 0x80 = selected, bit (1 << n) = member of group n (n = 1..6), bit 0x1 = "group 0"
Shift + n (store, tribe_cmd 0x46): for every person of the tribe:
    selected -> sets bit (1 << n) and bit 0x1;  not selected -> clears bit (1 << n) only
  -> group n becomes exactly the current selection; other groups' bits are untouched, so a person can be in
     any number of groups at once
n (select, tribe_cmd 0x47): if at least one member can be selected (0x4E3430 mode 1), the current selection is
  dropped and every selectable member of group n is selected; an empty group changes nothing. The drop is skipped
  when the command's flag is 0, which the key handler computes from the Ctrl key-state bytes (0x9845AE...):
  Ctrl + n adds the group to the selection (unverified reading of those bytes)
Alt + n: the same select, and at once (locally) the camera jumps to the first member found in the tribe's
  person list (tribe+0x881 order, 0x417CA0) - when the group has a member
Shift + Backspace (ui_cmd 0x98): the select of group 0 with the flag 0 (the selection is kept), i.e. bit 0x1:
  adds every person ever stored in any group
  and still carrying the bit (it is cleared only by entering certain buildings, 0x434D50 in go_into_building,
  and by the record being reset at death); not "the previous selection"
pressing a group key (any of the three) also shows that group's numbers for 6 frames ("Alerts, group numbers
  and tower coverage")
```
- Person state 14's entry sets bits 0x80 | 0x1 as well (the computer tribes' held recruits), so for a computer
  tribe those count as selected and grouped; the player's people never enter state 14 through the player's
  commands (no player path found).
- Plain Backspace (ui_cmd 0xAF) is unrelated: it calls the message-dialog opener 0x4AF440 when a count
  (0x89BB89) is non-zero (unverified: which dialog).

### Pause, game speed and cheat-mode keys [exe]
Read 2026-12-23 (pop3-rev `docs/for-open-populous.md` §1 to §5, rechecked against the keymap).
```text
P (ui_cmd 0x0F; nothing while the chat line is open, nor under the 0x451370(2) gate):
    single player: 0x479F00(5, ...) at once = pause toggle (the paused bit 0x89C661 bit 0x2, clock frozen,
                   "Paused" banner); networked: queued as tribe_cmd 0x1D for every machine, the banner then
                   names the tribe that paused
    (tribe_cmd 0x1F / 0x20 set / clear the same bit; 0x1F is queued by `t`, a cheat-mode binding)
Shift + '+' / Shift + '-' (ui_cmd 0x3F / 0x3E -> tribe_cmd 0x15 with +1 / -1):
    refused in the tutorial (0x89C668 bit 0x4), and in a networked game unless cheat mode is on
    extra = clamp(extra + step, 0, 4), or 0..32 in cheat mode; reset to 0 at level load
    each main-loop step then runs 1 + extra turns (rev/turn.md "Turns and timing"): x1 to x5, one step a key
    banner "<label> N" with N = extra + 1
cheat mode = 0x89C662 bit 0x80 (0x89C661 bit 0x8000): set by typing one of two code words in the text-entry
    overlay, cleared by ui_cmd 0x51's handler; it enables every keymap binding with flag 0x2
```
- Cheat-mode bindings (flag 0x2 or 0x3): the Tab + F-key cheats (mana, spells, buildings...), `O` held + arrows
  (the 76-item debug menu, tribe_cmd 0x17; `o` press / release set / clear 0x98E908 bit 0x1), `t` (pause via
  tribe_cmd 0x1F), F6 / F7 with Ctrl, Shift or both (ui_cmd 0x36-0x3D: offsets and counters at 0x89CE41,
  0x89CE42, 0x89CE45, 0x89CE49 read only by the landscape drawer around 0x46E9C0, a render-tuning aid), `a` held
  + arrows / Home / End (ui_cmd 0xA0-0xAB), `,` held (group numbers). ui_cmd 0x32-0x35 (the 0x89CE3F / 0x89CE40
  pair) have no default key at all.
- 0x98E908 / 0x98E909 is not a debug-overlay mask: its bits are held-key states the keymap's conditions read
  (0x1 `O` held, 0x2 Tab held, 0x8 / 0x20 `a` / Ctrl + `a` held, 0x40 a right-click query showing, 0x400 Shift
  held, 0x800 Alt held).
- The debug menu's items that matter for testing (names read from the exe, tribe_cmd 0x17 row of pop3-rev
  `docs/commands.tsv`): index 24 the fog of war (level flag 0x1 of 0x895DA4, rev/fog-of-war.md), 28 "Computer
  Player off" (0x895DA4 bit 0x100000, apply callback 0x461EC0), 71 "Autocast Spell" (0x895DA8 bit 0x20000, its
  readers not traced).

### Followers panel icons: click, Ctrl + click, Shift + click [exe]
The followers panel has a shaman icon above a row of five type icons (brave, warrior, firewarrior, preacher, spy)
and an "all" icon at the row's start. The modifier is read on the click itself (Shift tested first, so Shift wins
over Ctrl), and each click queues one player command carrying the type and the camera's cell:
```text
type icon:   click         -> select ONE: the best not-yet-selected follower of that type
             Ctrl + click  -> repeat that pick MULTIPLE_SELECT_NUM times (5): the 5 best
             Shift + click -> select EVERY follower of that type (no count limit)
"all" icon:  click / Ctrl + click -> the same picks over every type except the shaman
             Shift + click -> select every follower except the shaman
shaman icon: click (or Shift + click) -> select the shaman (if the tribe has one); Ctrl does nothing different
"best" pick: among the tribe's selectable, not yet selected people of that type (never the shaman), take
             them by activity group (a 3-bit field of the person, groups tried in the order 0, 2, 4, 3, 1, 5, 6;
             what each group means is not traced), and within the first group that has any, the one nearest
             the camera's cell
```
- The clicks are ignored in a few game and input modes (not identified).
- A picked follower inside a vehicle brings the vehicle's other passengers along (unverified: the call it makes on
  them is not read). After a pick the input mode becomes "followers selected" (orders by click).
- Shift + click uses a looser "can be selected" test than the other two: it accepts a flag the others refuse;
  the shortcut list's "spies included" may be that flag (unverified).
- Whether a click first clears the current selection is not traced (the commands only add the "selected" flag).

## Side panel: layout, spell tiles, followers row, tooltips [exe]
The left panel is a small data-driven GUI drawn from `hfx0-0.dat` pieces, not one image. A rebuild from the exe's
tables matches a screenshot almost pixel for pixel; the grey tile and the counts are static reading only.

**Machinery.** Panels (62-byte records at 0x5CD080) hold a widget list for single player and one for multiplayer,
a rect and background/init/tick callbacks: 1 the root panel (0,0,100,480), 2 Spells, 3 Build, 4 Followers, 6 the
chat recipient bar (7, a 9-slot spells page, is never opened). Widgets (66-byte records) carry a kind (decoration,
plain, minimap, toggle, radio tab), draw/hit rects, left/right/hover/update callbacks, a sprite, a text id, a help
id and flags (single-player only, multiplayer only, disabled, click sound, tooltip format). Rects are kept as
fractions of a 640x480 layout, so the panel scales with the screen, x and y separately: 100/640 of its width.
Each frame: input (update callbacks, hit test, hover, clicks with auto-repeat after 5 frames), then drawing.
Frames are 9-slices (TL, T, TR, L, fill, R, BL, B, BR sprite ids; corners at native size, edges and fill tiled).
A frame picker draws the pressed set while a mouse button is held on the widget, the hovered set while it is
hovered, else the normal set; a disabled widget is drawn translucent.

**Panel size and screen resolution** [exe]. The whole layout is authored in 640x480 units and converted to pixels
on every draw, so the panel follows the current resolution with no rebuild:
```text
on open:  fx = x * 65536 / 640, fy = y * 65536 / 480        # 16.16 fractions, truncated; a widget's fraction
                                                            # is its page's origin fraction plus its own
on draw:  px = (W * fx) >> 16,  py = (H * fy + H / 2) >> 16 # W, H the screen size; H / 2 is a negligible bias
          right / bottom edges: the same of (x + w) and (y + h) fractions
sprites:  s = W * 65536 / 640;  drawn size = (w * s) >> 16 by (h * s) >> 16   # both axes from the WIDTH
frames:   9-slice corners drawn at native size, edges and fill tiled at native size (UV = span / sprite size)
```
- **Width**: always 100/640 of the screen width (15.6 %): 100 px at 640, 125 at 800, 160 at 1024, 200 at 1280,
  250 at 1600. **Height**: the full screen height (0..480 units). x and y scale apart, so on a screen that is not
  4:3 every box changes shape.
- **Pictures keep their own shape**: icons and pictures scale by width/640 on both axes, centred in boxes that
  scale by width/640 and height/480. At 1280x1024 a build button is 92 x 111 px and a 38 x 47 picture 76 x 94.
- **Frames do not scale**: corners, edges and fills keep their native pixel size (the bevels stay 8 px thick, the
  fill pattern its own size) and only the tiled spans stretch to fill the box; the build button's sparkle (350)
  is drawn unscaled too.
- **Truncation**: positions are truncated twice (fraction, then pixels), so an edge can land one pixel short of
  the exact `x * W / 640`. Build buttons at 640x480 land at x 2 / 48, y 206 + 54 x row, 46 x 52 (not 3 / 49,
  207); at 800x600 at x 3 / 61, y 258, 58 x 65 (the right column 57 wide).
- Resolution switches: the minimap frame corners use 86-89 at 512 px wide or less, the "?" query glyph 106
  above 800 px wide (105 otherwise).
- Not traced: whether the 3D view is drawn under the panel (full width) or starts at its right edge.

Layout in 640x480 units (all sprites `hfx0-0.dat`):

| Element | Rect | Sprites |
|---|---|---|
| Minimap ("Minimap and planet view") | 0,0 100x96 | round rock frame 690-697 (86-89 at 512 px wide or less) |
| Tabs Build / Spells / Followers (radio, Spells on at start) | x 0/32/64, y 86, 34x27 | bodies, the same three for every tab: 740 closed, 758 open, 749 hovered or a mouse button held on it; icons 676 / 678 / 680, +1 only while a mouse button is held on the tab (the open tab keeps the plain, dark icon) |
| Info and followers backing | y 110 and 149, 100x64 | 701-706, bottom edge 559/562/560 |
| Commandee toggle (below) | 6,122 24x18 | frames 767 off, 785 on (also when hovered or held: on wins, 0x4A1F0B), 776 hovered or held while off; icon 875 off (the globe in the large square), 877 on (the small square), +1 while a mouse button is held on it |
| Shaman box (live figure) | 33,114 30x35 | frames 713, 722 hovered; filled inside (see below), then the figure |
| "?" query button | 64,114 13x12 | frames 1005 / 1014 / 996; glyph 105 (106 above 800 px wide) |
| Shaman life bar, vertical | 64,126 10x22 | thin frame 1014-1021; fill below |
| Other tribes' colour buttons | 78, y 114/126/138, 20x11 | blue 879, red 906, yellow 933, green 960 (+9 hovered, +18 pressed) |
| Followers row: all, brave, warrior, firewarrior, preacher, spy | y 153, x step 16, 15x36 | frames 1005 / 1014 / 996; figures 666 / 668 / 670 / 672 / 674 (+1 pressed) |
| Mana bar ("The mana bar (HUD)") | 4,190 92x13 | thin frame 1014-1021; 1 px stripes every 2 px, below |
| Page parchment | 0,204 100x277 | 712 tiled, frame 707-711 |
| Spell tiles | 31x43, x 2/34/66, rows 44 apart; single player's top row 2 tiles at x 18/50 | gold 821 / 830 hovered / 839 pressed; grey 510 / 519 / 528 |

**Box and bar fills** [exe]. F4 and F5 are the UI colour entries of rev/menus.md "Encyclopaedia": the level
palette's entries nearest (255, 255, 255) and (12, 12, 12), so white and black. The mana bar's are raw
indices of the level palette.
```text
shaman box   inside the frame (inset 2 left/top, 3 right/bottom), before the figure:
               F5; F4 while a mouse button is held on it; the (125, 4, 4) entry while the shaman is in
               person state 25 or 29 (a fight), her life is at least max life - 225, and bit 0x4 of the
               frame counter 0x897981 (+1 per drawn frame, 0x4A4710) is set: a blink, 4 frames on, 4 off
               (0x49FF62-0x49FF98); she lost more than 225 life: F5 even in a fight
life bar     inside the frame (inset 2): F5, then F4 from the bottom up to height * life / max
               (all F4 when life > max; all F5 with no shaman or max 0)
mana bar     inside the frame (inset 2): F5, then a 1 px vertical line every 2 px from the left;
               fill point = left + width * fraction ("The mana bar (HUD)" in economy.md)
               line at x: filled when x < fill point, else empty
               colours, table 0x5CD2A8: x < left + width * 200/256: filled 0x82, empty 0xAF
                                        beyond:                     filled 0xE7, empty 0xE1
               flash ("mana wasted", blink byte 0): every line in the (255, 0, 0) entry
               computer-player mode (0x89D17C bit 0x20): no lines
```
No colour here depends on the tribe.

An invisible widget (6x287 at 97,194, no callback) only makes the pointer count as over the panel there, so a
click on the page's right edge, 3 px past the panel, never reaches the 3D view. The colour buttons stand for the
other tribes in index order (own skipped), hidden when that tribe is not in play.

**Spell tile state**, asked every frame per slot:
```text
learned = the spell's bit in the player's permanent "learned" mask
charges = low nibble of the spell's charge byte; gifted = high nibble (one-shot charges a totem gives)
state 3  charges > 0 (learned or not)              -> tile with the spell's glyph
state 1  learned, no charge                        -> tile with the faded glyph
state 4  not learned, no charge, discoverable      -> "?" (tooltip 834)
         the widget stays disabled: its gold frame and the "?" 1056, centred, are both drawn translucent
         (blend flag, 1/3 over the parchment, as the message dialog's frame); the tooltip still shows
state 0  otherwise                                 -> empty slot
frame set: grey (510/519/528) when the slot holds a spell, is not "?", and is not learned
           (held only through gifted charges); else gold (821/830/839)
glyph: 3 sprites per spell in the spell table: dark 354-371, faded 372-389, bright 390-407
       (Shield 408-410, Bloodlust 411-413)
  bright while a mouse button is held on the tile
  faded when the tile is disabled, or when the spell has no charge and its "blocked" bit is clear
  dark otherwise (a charge, or blocked: plausibly the right-click on/off toggle, unverified)
pips: one 4x6 pip per max charge, i from 0
  i < charges: red 65 if i < gifted, else blue 54
  i >= charges: 55 on a gold tile (68 while pressed), 66 on a grey tile (67 while pressed)
  charging progress and pause do not change the pips; progress is the bar under the tile
```
The 1057-1074 white glyphs are not the panel's: only the discovery cinematic and the reward icons use them.

**Followers row.** Each type cell shows the tribe's count of that type (every person except wildmen and ghost
army, recounted every turn); 0 leaves the cell disabled (translucent frame, no figure, no count, no tooltip), so it
almost vanishes into the parchment. Counts are text, `%02d` under 100 else `%03d`, centred 10 px above the cell
bottom, in a 6x10 digit font (4 px wide digits at 100 and over or below 640x480); the white and gold is in the
font. The "all" cell shows the total of the five and a vertical housing bar, split at population / room (room =
huts x their room + a tribe bonus, at most 200; population = type counts x a per-type weight, + 1), one blinking
colour when full. The shaman box is hidden while the tribe has no shaman to show.

**Commandee toggle** (the small globe icon left of the shaman, text "Commandee Toggle"): while on, the row's
counts (drawn cyan) and the follower-icon picks count only the player's people within 24 cells of the camera
focus (squared distance, wrapping round the map); the followers page has the same pair of grids. It does not
change the minimap. One player command toggles it.

**Hover publishes what is under the pointer**: a hovered spell tile makes the 3D view draw that spell's range
halo round the shaman and the planet view its range circle (an armed spell wins over the hovered one; spells
flagged "no halo" get none); a hovered colour button makes that tribe the target of the armed action (how a spy's
disguise picks a tribe) and lets the click through; a hovered build button makes that type the pointer target.

**Alliances** (multiplayer only): Shift or Alt + left click on a colour button toggles that tribe in the player's
ally mask, one-sided, announced by texts 292 / 293 (both tribes' names).

**Tooltips.** After the pointer rests on one widget for the measured frame rate in frames (about 1 s, at least
12), its text id (language file string N) is drawn at the pointer + (8, 20), formatted as is, with a number, with
a tribe's name (colour buttons) or with population and room (the "all" cell, text 761 with two numbers). Ids:
753 Map, 754-756 Buildings / Spells / Follower panel, 758 Commandee Toggle, 759 Shaman, 761 total, 762-766 the
five types (click, Ctrl + click and Shift + click: select one, 5, all), 952 / 953 tribe icon, 965 help, 966 Spell
Charge Rate (mana bar), 968 the shaman's health, 814-833 the spells (left click selects, right click toggles), 900 the build
buttons. `{}` and `|}` are the left and right mouse buttons. Tooltips are an option (off: none). In query mode (the
"?" button) a click on a widget opens the Encyclopaedia at its help id (1046 The Control Panel by default, 1047
Map, 1049-1056 the toggle, shaman, query button, enemy tribes, total followers, the three pages).

### Followers page [exe]
The third tab's page is a table of the player's followers by task, with the five type columns of the followers
row above it (brave, warrior, firewarrior, preacher, spy) and an icon column on the left. Its tooltip is text 756,
its Encyclopaedia entry 1056.

```text
layout (640x480 units, page at (0,204), cells 15x34, columns x 0/16/32/48/64/80):
  row          y    icon col   cell figure
  Selected     6    639        1084
  Idle         47   641        1085
  Housed       88   643        1086
  Busy         129  645        1087
  Boats        190  653        655
  Balloons     231  647        1088
  (hfx0-0.dat sprites; the icon column's icon is +1 while pressed. Tooltips: texts 777-812, by row and type.
   No header row: the columns sit under the followers row's figures. Frames are the followers row's 1005 / 1014 / 996.)

icon column: row icon, then the row's total over the five types; always enabled; no number when 0
type cell:   figure, then the count; enabled (solid, with its tooltip) only while the player has at least one
             follower of that type at all, else see-through with no tooltip; no number when 0
counts:      rebuilt every turn for the player's tribe only; under the Commandee toggle, only followers within
             24 cells of the camera focus (and the cyan digits), as for the followers row

row of a follower (shaman excluded; the first rule that applies):
  aboard a boat or balloon                   -> vehicle (not in rows 1-4), unless its state's row is "1" below
  carrying out an order (person state 10)    -> Busy, except order kinds 12, 18, 20, 24 -> no row
  inside a building (person state 21, inside flag)
                                             -> by building type: huts, walls, gates -> Housed;
                                                guard post -> no row; every other building -> Busy
  any other state                            -> by state (person states, docs/person_states.tsv):
       Idle:   1, 4, 13, 17, 18, 19, 24, 26, 30, 33, 41
       Busy:   20, 23, 25, 29, 31, 35, 36, 38, 39, 40, 43
       Housed: 21
       "1":    11, 12, 14 (counted in the Selected row, see below)
       no row: 0, 2, 3, 5-9, 15, 16, 22, 27, 28, 32, 34, 37, 42, 44
  then: a preacher outside buildings standing on a conversion-ready order (kinds 17, 31, 32) -> Idle
Selected row count = followers whose row is "1" + every selected follower (a selected follower is counted in
  its own task row as well)

vehicle rows (count vehicles, not people): per occupied boat (balloon) of the player:
  icon column += 1; each type column += 1 if at least one passenger is of that type
  a vehicle row is shown only while a per-tribe flag is set (its setter is not found)

left click, a task row (Idle / Housed / Busy), on a type cell or the icon column (any type):
  click        -> the nearest follower to the camera's cell of that type in that row, not yet selected, joins
  Ctrl + click -> the same pick 5 times (MULTIPLE_SELECT_NUM)
  Shift + click-> every follower of that type (icon column: every type) in that row, joins
  (within 24 cells of the camera focus under the Commandee toggle; a picked follower in a vehicle brings it)
left click, Selected row:
  click        -> the nearest selected follower of that type is deselected
  Shift + click-> every selected follower of that type (icon column: all) is deselected
right click on any cell -> the camera jumps to the next follower of that type and row after the one it showed
  last, wrapping round the tribe's list
vehicle rows: click / Ctrl / Shift select one / five / every occupied vehicle carrying that type (by their
  tooltips; the commands' handlers are not read); right click cycles the camera over them (not read)
```
- The page is the only consumer of the row rule; the followers row's own icons pick from every row (see "Followers
  panel icons"), so its "activity group" order is a different field, not these rows.
- **Unverified:** person states 11, 12 and 14 count in the Selected row even when not selected (a selected one
  twice). That may be intended (if those states only follow a selection) or a quirk; a live check would settle it.
  2026-12-23: state 14 is the computer tribes' "held" state, whose entry (0x4D2B37) marks the person selected
  (+0x7A bits 0x80 | 0x1), so it does follow a selection; states 11 and 12 enter with the same stand-still setup
  (+0x76 bit 0x10, speed 0, +0xC bit 0x1000000) but no setter of either was found statically. For the player's
  own followers none of the three is reached by a player command found so far.
- The order kinds in no row (2026-12-23, `order_execute`'s table 0x432D18): 12 has no handler, 20 and 24 report
  "done" at once (placeholder kinds: a follower holds them for at most a turn), 18 is the shaman's reincarnation
  site rebuild (shaman only, and the shaman is not on the page). None matches an order of ours.

### Encyclopaedia: the query button, inline pictures, the site's area [exe]
Read 2026-12-23; the rest of the Encyclopaedia is rev/menus.md "Encyclopaedia".
- **No book button.** The side panel has no Encyclopaedia button of its own: it opens by F1 (ui_cmd 0x16, a
  toggle, 0x45DB60(0); keymap flag 0x1) or through the "?" query button (64,114, 13x12, panel units; "Side
  panel"). A click on "?" enters query mode (pointer mode 0x11); in query mode a click on a panel widget opens the
  Encyclopaedia at that widget's help id (0x44B720: 0x45DB60(1)), and a click on "?" itself closes it and leaves
  query mode (0x49D150: 0x45DB60(-1), the previous pointer mode back). 0x45DB60's argument: > 0 open, < 0 close,
  0 toggle.
- **Inline pictures** `<i N>` (table 0x59BDC0, 21 dwords, read by 0x425400): hfx0-0.dat sprite per N
  ```text
  N:      0    1    2    3    4    5    6    7    8    9-15        16    17-20
  sprite: 1598 1599 1601 1602 1600 1595 1596 1597 1594 1603-1609  1609  1611-1614
  ```
  1594-1597 are 16 / 48 / 64 / 80 px wide, 24 high (one figure, then three, four, five: a hut's places,
  unverified from the widths); 1598-1602 are 51x15 to 68x45 (wood piles, unverified). 1603-1614 are the
  12-step bar, all 104x10: the filled part grows from step to step (pixel count of the fill colour 6, 8, 13, 17,
  19, 25, 31, 33, 38, 41, 44, 50 on the middle row), so N 9 is the least and 20 the most. N 16 repeats N 15's
  sprite (1609) and 1610 is never shown: a data quirk of the table.
- **The reincarnation site's area** (cell flag 0x10000, what the Encyclopaedia's ground test reads): written by
  0x44FF80 (from `SET_REINCARNATION` and the site rebuild): for each of the 45 cells of disc 3 round the site's
  cell (0x49C7A0: dx² + dz² < 16), its 3 x 3 cell neighbourhood, skipping cells with a building: 77 cells, a 9 x 9
  square without its 4 corners, centred on the site's cell (4 cells out along the axes). The same walk stores the
  site's index + 1 in the low nibble of cell +0xB, and clears the flag when the site is turned off.

## Minimap and planet view [exe, measured]
Two different views, two different renderers: the flat **minimap** in the panel's round window, and the
full-screen **planet view** globe (Enter, or right click on the minimap). Checked live on level 1 (rotation, north
needle, frame, globe size and drawing, spin, tower disc); the rest is static reading.

### Minimap
```text
base image (one byte per widget pixel, rebuilt only on level load, height change or exploration):
  pixel -> nearest map cell over the whole 128x128 map
  sea point: land colour table row (height + 120), column 64 (flat sea colour)
  land:      row min(height + 140, 0x47F), column = the cell's slope light; no noise, no cliff texture
  fog on and cell unexplored: near-black
each frame:
  copy into a 256x256 work texture wrapped so the camera focus is at its centre, draw the dots, upload
  one quad, UVs = the widget's corners turned by a = 2047 - camera yaw and scaled 5/6:
    u = ((dx cos a + dy sin a) 5/6 + w/2) / T,  v = ((-dx sin a + dy cos a) 5/6 + h/2) / T
  -> centred on the camera focus, turns with the camera (forward is up), about 107 of the 128 cells across,
     no zoom; point filtering; the frame's opaque corners hide what lies outside the circle
```
Dots, placed by cell relative to the camera cell (none on unexplored cells with fog on):

| Thing | Mark |
|---|---|
| Wildman | 1 px, palette 0xBF |
| Person | 2x2 px, tribe colour 1 (a dormant trigger template is skipped; the unit a trigger releases is a new copy and shows) |
| Shaman | disc (hfx 1503, 1502 at low detail) in tribe colour, near-black ring |
| Building | 2x2 px, tribe colour 2 |
| Discovery | 1 px near-black |
| Fight | crossed swords hfx 59, centred, blinking 4 turns on / 4 off |
| Vehicles, trees, scenery, effects | nothing |

Where a mark lands (in the w x h base image, before the 5/6 magnification of the quad):
```text
cx, cz = camera focus cell * 2 (a byte, 2 per cell, 256 = the 128-cell map), tx, tz = the thing's cell * 2
u = (tx - cx + 128) mod 256,  v = (tz - cz + 128 + 6) mod 256
px = u * w / 256,  py = h - v * h / 256                       # integer, truncated
person / building: pixels (px, py), (px+1, py), (px, py+1), (px+1, py+1)   # a 2 x 2 square
wildman / discovery: (px, py) only
shaman: filled disc sprite of diameter 2 size - 1 centred there in the tribe colour, then a ring of the same
        size in near-black; size = 3 at full detail, 2 at medium, 1 at low
fight swords: sprite 59 centred at (px, py), unscaled
```
- So a person or building is a 2 x 2 square of base-image pixels: about 2.4 screen pixels at any resolution
  (the base image has one pixel per widget pixel). Only the shaman's mark and the view marker below are circles.
- The terrain copy has no `+ 6`, and neither has the base image (`0x4206E0`: row r, counted from the bottom,
  samples z = r * 256 / h with no offset). So the marks really sit 3 cells further toward +z than the cell under
  them: on the minimap a building's square is drawn 3 cells "north" of its footprint (static reading; a live look
  at a lone building would confirm it).
- Colours: palette bytes 1 (persons) and 2 (buildings) of the tribe's 5-byte colour record, drawn opaque.

Enemy dots always show in play (two debug-menu items can hide enemies outside the player's tower discs and
settlement). On top, at the centre: a circle of radius w/16 + 2 (about 8 px) in the player's colour and a filled
white triangle (tip at r + 4, base on r, ±0x50 wide) that always points to world +z: a north needle turning with
the map, not the view direction [measured].

Clicks: left inside the circle (radius min(w, h)/2 - 2) moves the camera at once, yaw kept, to camera cell +
2 x (pixel offset x 0.83, turned by the yaw), plays sound 0xDE and puts the pointer back at the centre; held 5
frames it repeats every frame, so holding and moving drags the view. Right click cancels an armed action (spell,
plan) and opens the planet view, or closes it. In the planet view the minimap stays on screen but is not
clickable [measured, user].

### Planet view
```text
disc: centre ((panel width + W) / 2, H / 2), radius R = 0.4 H; no zoom
map -> screen (height ignored): d = offset from the globe centre in cells, wrapped (signed)
  screen = centre + d * 80R / (|d|^2 + 1600), y flipped     (inverse stereographic, 40-cell scale)
  only |d| < 40 is drawn: an 80-cell front hemisphere; map +x right, +z up: always north-up, not the camera yaw
screen -> map (pointer): rho = |p - centre| / 80R; off the sphere when 1 - 6400 rho^2 < 0,
  else |d| = (1 - sqrt(1 - 6400 rho^2)) / (2 rho) along the pointer's direction
mesh: 4-cell grid, checkerboard diagonals, extra subdivision on the rim and near the centre; smooth (no relief)
texture: 8 texels per cell, the terrain's own colours (heights, slope light, noise); with fog: each corner fades
  to about 1/4 brightness when its cell is unexplored, interpolated over the cell
light per vertex, n = (p - centre) / R, y down:
  L = 0.8 sqrt(1.05 - |n|^2) - 0.4 n_y + 0.4 n_x
  shade = clamp(64 (max(0.4 L, -0.2) + max(2 (|n|^2 - 0.9), 0) + 0.2 L^4 + 0.4), 20, 63), 32 neutral
  -> lit from the upper right, a bright atmosphere rim, a small highlight
stars: 1000 fixed points (seed 123456789) in 8 whites/greys/blues, 16 layers scrolling at 1/8..1/2 of the spin
```
Input: the globe centre is written into the camera focus every frame. No auto-rotation. A left drag on the sphere
grabs it (25/R cells per pixel); on release the last frame's move (at most 4 cells a frame) keeps spinning with
no friction until the next press, a plain click stops it [measured: a 60 px flick kept 30 cells/s for 15 s].
Right click on the sphere spins the shortest way to that cell in N frames, then zooms in there. Right click on the
minimap or Enter zooms back in where the globe centre is; Shift or Ctrl + Enter switches at once.

Transition, N = 3/4 of the frame rate, even, 8..32 frames (about 0.75 s): music paused and sounds stopped; the
camera blends to its highest preset and the yaw eases to 0 over N frames; then the flat-to-sphere morph
`p = ((256 - t) sphere + t flat) / 256`, t 256 -> 0 over 6 frames (flat scale 21 px per cell). Out: t 0 -> 256 over
6 frames (N/2 after a jump; 18 px per cell), shading fading to neutral, then the camera and yaw blend back to the
saved ones over N frames, then the music resumes. The game is not paused.

What the globe shows:
```text
people: shapes in tribe shade 0, near-black outline: wildman/brave 5 px disc, warrior diamond, preacher plus,
  spy upward triangle, firewarrior 9x9 square, shaman 7 px disc, Angel of Death 11 px disc;
  the player's ghost army translucent; people inside a building not drawn
buildings: every footprint cell in the owner's shade 2, translucent; a finished one also gets an icon:
  huts 134 / 138 / 143 + occupants (the player's own; enemy huts always the empty icon),
  drum tower 120 empty, else by the last garrison slot: brave 163, warrior 116, preacher 118, spy 119,
  firewarrior 117, shaman 133; temple 166, spy hut 167, warrior hut 164, firewarrior hut 165, boat hut 168,
  airship hut 169, camp fire 1083, vault 121, prison 149, other 1076
vehicles: boats 125 + tribe, balloons 129 + tribe
scenery: trees and wood piles a green triangle over a black one; reincarnation pillar a grey disc with two
  tribe-colour rings; prayer heads 123 (stone or winged-death totem), 124 (stone head), 122 (totem pole)
creatures: a small square (x..x+2, y..y+2) in the creature type's colour
effects, only four kinds (all others are never drawn):
  type 2 "sprite circles": a ring sprite of its current size in its own colour (see "Planet view, dialog and
    panel details" for its shrink)
  types 3 smoke, 4 falling spark, 10 fireball: their own current 3D sprite, bottom-anchored, with their tint
  type 0x1B "fly thingummy": six small black squares, at the effect and at its five satellite points
never: discoveries, shots, spells
size: full within R/sqrt(2) of the centre, then shrinking to half at the rim
fight: the fight controller itself, hfx 59 bottom-centred on the fight's centre person, blinking 4/4 turns,
  one per fight for exactly its life, shown through fog and for every tribe
the player's towers: a filled disc in the tribe's shade 2, alpha about 0.16 [measured; static 48/255], radius =
  the tower's detection radius (the occupant's DT_RADIUS plus the height bonus, 2 cells empty, "Watchtower
  sentry scan and alarm"), plus a solid outline at the slot-0 occupant's attack reach (preacher 2.5 cells,
  firewarrior 11, 15 at a tower door)
enemy towers: a fixed 2-cell disc in their colour, once explored
spell range: a pulsing outline (alpha 64-192) round the shaman for the hovered or armed spell
cells: the plan being placed in the player's colour (blinking light grey where it cannot go); laid-out plans in
  their owner's colour
visibility: the player's own things always; another tribe's (allies too) hidden on unexplored cells with fog
  on, inside that tribe's spy-garrisoned towers' discs, or riding a vehicle that carries a spy
```
The live rig also showed a 1 px orange line from the minimap centre to the right of the frame: a Wine texel
bleed of the frame's bottom-right corner sprite (693), not part of the game; not to reproduce.

### Planet view, dialog and panel details [exe]
Traced 2026-12-08.
- Reincarnation stone on the globe: a light grey 5 × 5 filled disc, then a tribe-coloured 5 × 5 ring, then a
  tribe-coloured 3 × 3 ring: a coloured circle with a plus inside.
- Hut icons (re-read 2026-12-13): the occupant count is not drawn as a number; it picks the sprite.
  ```text
  only a hut in building state 2 (built) with a footprint cell drawn this frame gets an icon
  n = the hut's occupant count (people inside, the same count that gates "room to enter") if the hut is the
      viewer's own, else 0
  sprite = 134 + n (small hut, 3 places: 134..137)
           138 + n (medium hut, 4 places: 138..142)
           143 + n (large hut, 5 places: 143..148)
  no clamp: n never exceeds the hut's places (3 / 4 / 5), so each range is exactly places + 1 sprites
  drawn centred on the hut, at the icon size rule (full inside R / sqrt 2, half at the rim)
  ```
  Each sprite is a little hut drawing with as many rooms as places, n of them shown occupied (sprites.md, read
  by eye). An enemy hut always shows its empty sprite, whatever its occupants.
  Seen live 2026-12-13 (level 1, 1600 × 1200): the player's two large huts with 5 braves each showed 148 (five
  dots), the red AI's large hut with 5 people inside (a warrior and 4 braves) showed 143, the empty grid.
- Live look, 2026-12-13, level 1 at 640 × 480 and 1600 × 1200 (Wine rig) [measured]:
  - Marks keep their screen-pixel size at every resolution: only the disc (0.4 H) grows. At 1600 × 1200 a
    brave, a hut icon or a stone head is exactly as many pixels as at 640 × 480, so tiny next to the globe.
  - A brave is a 5 × 5 near-black square with a 3 × 3 tribe-colour square in its bottom-right corner: the dark
    edge shows only on the top and left (2 px), none on the right and bottom. The shaman is a near-black disc of
    about 7 px with the tribe-colour disc (about 6 × 5) shifted the same way, down and right. So "5 px disc,
    near-black outline" is the whole mark's size, outline included; the cause of the one-sided outline (draw
    order, rounding, or the Wine Direct3D path) is not traced.
  - The reincarnation site's 8 pillars each show as a 5 × 5 mark, tribe colour on the top-left half, light grey
    on the bottom-right: the stone-and-rings mark above, with the same down-right shift.
  - Stars: one pixel each, sparse (fixed count), so fewer per area at higher resolutions. Space is (8, 16, 8),
    not pure black (could be the Wine clear colour, unverified).
  - Sea shading at nine matching points agrees with the formula within about 10 per cent; the surface is
    visibly grainy (texture noise), the shallow fringe round islands sharp.
- Vehicle icons: boats 125-128, balloons 129-132, by tribe, colours baked in (blue, red, yellow, green envelopes).
- A tower's sight mark is a filled translucent disc (alpha 48/255); a solid ring is added only when its first
  garrison slot holds a preacher or a firewarrior; an enemy tower shows a 2-cell disc.
- The tower disc's occupant is whoever is in the building's occupant list: a real tower's garrison, or (in the
  live test where a hut was poked to the tower type) the hut's residents, which share that list. A brave
  resident gives 4 cells plus the height bonus, the measured 4.8; so nothing hut-specific is involved.
- Arrow keys on the globe pan it (no rotation): about 15 cells a second at 20 frames per second or more, Up =
  north, Left = west. The fast modifier is Shift (left or right, while held): four times the speed. The same
  key makes the 3D camera keys fast.
- Globe light: the shade multiplier is 64, not 16 (`shade = clamp(64 S, 20, 63)`); at the centre shade 52.
  Per vertex, with g = 8 shade (16.16 shade >> 13):
  ```text
  diffuse  = opaque grey min(g, 255)                       # below shade 32 it darkens, from 32 up it is white
  specular = 0 when g <= 255
             else grey min((g - 352)^2 / 200, 255) when g > 352, else 0   # integer division, R = G = B
           -> 0 up to shade 44, 11 at shade 50, 20 at the centre's 52, 115 at 63 (the maximum, 45 %)
  specular added only when the device supports it (else the globe has no highlight)
  ```
  A neutral white highlight, not the orange of the object faces ("Object face shading").
- Effect type 2 ("sprite circles") is a shrinking ring. Its init sets the 3D drawable to ring draw class 8,
  raises it 64 above the ground and sets: colour = UI entry `0x89C6F4` (the current palette's entry nearest to
  white, menus.md "Encyclopaedia", "Original look (specific to the original)"), life 7, size 16, restart size 16, minimum 2, step -2. Each turn (effect state 2): life - 1; size += step, back to the restart
  size if it passes the minimum; it snaps back onto the ground when flagged; deleted on the turn its life was
  already 0. So the ring goes 14, 12, ... 2 and is gone after 8 turns (0.67 s). On the globe it is the ring
  sprite (hfx 1519 + size, diameter 2 size - 1, size clamped 0..18). No code in the exe creates it by its type
  number: it comes only from data (a level's things or a template table read at run time), so it is rare in
  play (unverified which levels have one).
- The four window items the tutorial hides every frame are a leftover with no visible effect.
- Message dialog: font 3 (glyph "A" 10 × 19) at 640 × 480 or more, else font 4 (6 × 10); padding = 1.5 glyph
  widths; columns = ceil((max(text, buttons) + 4 pads) / 16), rows = ceil((text + buttons + 5 pads) / 16), in
  16 × 16 tiles. Top and bottom edges alternate two tiles per column; the side edges do not alternate (they keep
  the parity of the last top tile). OK, Delete and keyboard OK shrink the dialog back into its icon when it grew
  from one; Exit closes it at once. Button texts: 227 OK, 278 Save, 279 Exit, 323 Delete.
- Commandee button: off 875 (876 pressed), on 877 (878 pressed); a click plays 0x6E/0x6F and toggles it.
- Spell tile order: slot 0 is a discovered hidden spell (else empty); then every spell with a non-zero record,
  sorted by cost, ascending. Armageddon (cost 999 999) can only appear in slot 0; with the file costs Volcano
  sorts past the single-player page's last slot (open, needs a live check).
- Tribe colour tooltip: text 952 with the tribe's name: single player "Player", "Dakini", "Chumara", "Matak".
- The planet view draws either the 3D landscape or the globe, never both: at the morph's flat end only the flat
  globe mesh, the stars and the overlay are drawn. The globe mesh starts from a 4-cell grid and splits triangles
  down to 1 cell along 80 rim points and in a 10 × 10-cell patch off the centre.
