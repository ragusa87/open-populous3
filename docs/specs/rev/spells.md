# Spells: casting and components

Part of the original engine analysis ([index](README.md)).

## Spells [exe]
Traced from the disassembly for all 21 spell ids. Values: "file" is `constant.dat` (wins at run time), "exe" the
built-in default; costs below are the file's. Times at 12 turns per second.

### From cast to effect
A cast creates a spell unit (class 11) that only carries the spell to its target; the work is done by the
**component** units it spawns there: effects (class 7) and shots (class 8). The same components are reused by
several spells (and by other game code), so a spell is a small recipe.

```text
cast:       shaman in cast state 0x16 for 10 turns (0.8 s), facing the target
            human tribe: 12-turn (1 s) cooldown on every cast command
+6 turns:   a shot flies from the shaman (z + 0x60) to the target: record +0x27
            (fireball 8/4 for blast, 1000 units/turn; standard shot 8/1 for the others, 1400 units/turn)
            homing on the target unit for spells with record +0x1B bit 0x40
arrival:    if record +0x2F (burn, blast, lightning, whirlwind, insects) and the target cell holds a shielded
            enemy: a new shot of the shield's tribe flies to a random point 8 cells away; repeat there
            else: spawn each effect of record +0x28..+0x2C at the target, delete the spell unit
```
- Homing (record +0x1B bit 0x40, read from the exe 2026-12-23): burn, blast, lightning, whirlwind, insect plague,
  invisibility, hypnotism, ghost army, convert wild, shield, bloodlust. Never homing (the shot keeps the cast
  point): firestorm, erosion, swamp, land bridge, angel of death, earthquake, flatten, volcano, armageddon,
  teleport.
- Nothing appears directly at the target: every spell flies first. Without a shaman the spell fizzles, unless
  the tribe has the "casts without a shaman" flag (+0x93F bit 0x8), as the player's has on level 25 [measured]: then shot
  record +0x26 leaves at once from a point 14 cells from the camera's focus, to one side of the view, 0xA80 high.
- **A deflected spell stays its caster's** [exe, measured]: only the shot in flight takes the shield's tribe. The effect is
  created for the caster (a deflected Whirlwind of blue's came down as blue's), and the check on the next arrival still looks
  for a shielded person of any tribe but the caster's; it has no test for allies.
- Whirlwind and land bridge also receive the caster position (land bridge is created at the caster, aimed at the
  target).

### Range
`range = SP_W_RANGE × altitude %`. The caster's band is `clamp(z >> 7, 0, 7)` (128 height units per band),
interpolated linearly to the next band; `ALT_BAND_0..7_SPELL_INCR` is 80, 90, ..., 150 % (file; exe all 100 %).
A shaman in a finished drum tower gets +1/3. The range is checked by the UI and the shaman's walk-to-cast state,
not again when the command is executed.
- Height: the caster's own z (on the ground, the terrain under her, split along each cell's own diagonal; aboard,
  her vehicle's z + her seat's height, 60 in a balloon, 48 in a boat: rev/vehicles.md "Vehicle huts: crew and wood trips").
- The band percents are kept as percent × 256 / 100, truncated (204, 230, 256, 281, 307, 332, 358, 384), and
  `range = pct × SP_W_RANGE >> 8`: band 4 is 119.9 %, not 120 %. Under 0.5 % short, never more.
- Distance: horizontal, wrapping, a true square root, from the shaman to the target point.
- Target point: the hovered unit's exact position when the cursor is on a unit, else the exact ground point
  under the cursor (not snapped to a cell). With something highlighted, its own position and cell replace the
  ground point and cell under the cursor (the ground seen behind a sprite is never the target): a hovered
  building is itself the target, an own person inside a building or vehicle gives that building or vehicle.
- A hovered building (corrected 2026-12-23: never its door point). The hover's highlight point is the shape's
  interior walk-in point (0x404420, objects/shapes.dat bytes +4/+5: the footprint's middle), but the cast
  (ui_cmd 0x6A, 0x4AC26E) carries the building's id (spell +0x6A, shot +0x98) and aims at its own position
  (`+0x3D`, inside its anchor cell, always a footprint cell); a homing spell (record +0x1B bit 0x40: burn,
  blast, lightning, whirlwind, insect plague, invisibility, hypnotise, ghost army, convert wild, shield,
  bloodlust) re-reads it every turn (0x4C1D61, shot 0x4BAE35), the others keep the cast point, the same position.
  The range is measured to that point.
- Lightning on a building (0x511B04): its strike reads the building id stamped on the target point's map cell
  (cell +8, low 10 bits) and, for a class-2 unit, ignites it (0x408CB0: nothing for a fireproof type, building
  type +0x4A bit 0x1, the vault and the prison only; nothing if already burning; the attacker's tribe kept). No
  tribe test: an own or allied building burns too. No radius: a strike on the bare door cell (outside the
  footprint, not stamped) burns nothing. Measured 2026-12-23 (pop3-rev `docs/cheat.md` "Hut with 3 people inside,
  live"): the HUD takes a hovered enemy hut as Lightning's target (the cursor shows the spell badge); the shaman
  in her cast pose (person state 22) at turn 0, the hut burning (building state 4) at turn 8, its 4 people out by
  turn 15, the hut down to a plan (state 1) at turn 134. Not checked: whether a plan's cells carry its id.
- Tutorial Blast step, measured live: from the script's marker on the ridge the range is 7.43 cells and the
  second-to-last brave is 7.81 cells away, so the original is out of range too. Clicking the brave makes the
  shaman walk to cast; walking down the ridge loses distance faster than range, so she is in range about one cell
  lower (half a cell down already, by 0.08 cell). A ground click within range in front of the brave also works: the
  blast hurts within 2 cells and pushes within 2.5. From inside the Guard Tower the last brave is in range by
  0.1 cell: the tutorial's hint to use the tower.
- The same step played live (brave clicked with Blast held, from the marker, out by 0.41 cell): she walks (person
  state 38) straight toward the brave (aimed once, re-aimed every 4 turns, "Walk-to-cast"), is in range after 3
  turns, but state 38 re-checks
  the range only every 4 turns (`class_counter & 3`), so she walks 3 more and stops 0.45 cell inside the range,
  0.9 cell from where she stood (height 566 to 558, range ~7.4 cells all the way); one arrival turn (sub-state 2),
  then person state 22 (the cast pose) for 7 turns, the spell released about 6 turns into it (inferred from the
  generic 6-turn cast wait), the hit 12 turns after the cast pose starts. The click time was not logged: the "about
  10 turns" from click to walk is an estimate, statically one or two turns is expected (unverified).
- The brave dies from the blast itself, not by drowning (corrected 2026-12-08 from the per-turn log): life 891 the
  turn before, -1 on the hit, because the tutorial flag switches Blast's blast to its lethal 1-cell branch (radius
  512, push 140, vertical 30, damage life + 1, "Blast's own cast chain"). Thrown about 382 units a turn toward -z
  for 3 turns on a low arc (height 174, 230, 172, 0), 2.56 cells in all; person state 17 in flight, 3 four turns
  after the hit.
- Clicking a unit aims at the unit's own position (its feet), never at the ground seen behind its sprite.
- **When a click is "on" a person** (traced 2026-12-23, `draw_polygons` person path 0x4697BB-0x46986D): there is no
  world distance at all. Each frame, while drawing, every person sprite whose on-screen rectangle holds the cursor
  becomes the hovered thing (`0x87CAC2`, its box kept at `0x87CAC4..0x87CACA`), each later one overwriting the
  earlier, so the last drawn wins (the frontmost, given the far-to-near draw order, unverified). The rectangle is
  the frame as drawn: its drawn width centred on the sprite's screen anchor, its drawn height up from it, so it
  scales with the zoom and the sprite's own size; a person not drawn (fog, an invisible enemy) cannot be hovered.
  Not hoverable this way: a person on a finished drum tower's platform (`0x4DE610`: own `+0xE` bit 0x80 and its
  cell's building a tower in state 2), and one whose `+0x35` bit 0x80 is clear (role not traced). In a mode flagged
  by `0x89C663` bit 0x40 only the person already hovered is re-confirmed (role not traced). The cast then carries
  that person as its target (`0x46E250`: the target point is its position) and a homing shot follows it.

### Walk-to-cast (person state 38) and move arrival [exe, measured]
Traced 2026-12-08, checked against the tutorial run.
```text
start: speed = profile speed + rand % max(1, speed / 4) (shaman profile 56: 56-69 a turn), doubled for a fast
    person; aimed once at the target point (a vehicle passenger gets a planned route instead)
each turn (normal walking physics): every 4 turns re-aim at the target, turning at most 256/2048 (45 degrees) a
    turn (every person profile); step = speed along the heading
blocked step (building cell, steep quarter, water, flagged cell): no route planning on foot; while still turning,
    no move; else the sidestep search (11 headings at +-170, +-340 ... +-1020, at speed then twice the speed; the
    first legal one is taken and held for a few turns, then she re-aims); if none and the quarter is steep, a blown
    slide; else she stands
every 4 turns (class_counter & 3 == 0): the cast check (range, and the shaman free to cast); passes -> sub-state 2
    no other way out: no timeout, no reachability test; standing on the point out of range she keeps re-aiming
next turn (sub-state 2): if a charge is left: the spell is created at the target cell's centre, one charge (and a
    gifted one, if any) is used, the shaman enters the cast pose (person state 22) for 7 turns, then her default
    state; no charge left: she walks on 8 more turns, then her default state
spell: a 6-turn wait from its first tick, then the shot (so 6 or 7 turns after the cast pose starts); the shaman is
    lifted 48 as it leaves (not in a vehicle or on a door cell)
```
Measured in the tutorial: in range 3 turns into the walk, next check 3 turns later, sub-state 2 one turn, 7 turns
of cast pose, the shot about 6 turns in, the hit 12 turns after the cast pose starts.

A plain move order (and the script's MOVE_SHAMAN_TO_MARKER) aims at the target cell's centre, slows to land on it
exactly, and counts as arrived when, on one of its every-4th-turn checks, the person is within a per-type
tolerance on both axes: `tolerance = byte * 32 + 56` from the person table, 216 for a shaman, 440 for every other
person, 312 for a vehicle (376 with one flag), 568 with a "loose arrival" unit flag. So a shaman stops on the
centre, or anywhere within 216 per axis if a check comes first: the tutorial's (27.37, 9.36) against the centre
(27.5, 9.5) is one such early stop.

### Selecting a spell, then casting it with a second click (HUD) [exe]
A left-click on a spellbook icon arms that spell: a single global byte (one per local player, not per tribe)
holds "the spell id awaiting a target click," `0xFF` meaning none armed. Arming just stores the clicked spell's
id into this byte (plus a minor per-player notification/sound trigger) after a gate rejects the click if the
game is in a specific UI/game mode or a secondary per-spell validity check fails (what that check actually
guards - e.g. a charge/unlock precondition - is not pinned down). A *second*, independent click handler on the
very same icon handles an entirely different action: toggling the spell's own charge/pause bookkeeping (see
"Charges and mana" above for that mechanism's own, separately-documented pair of commands) - the two are
unrelated despite sharing one icon, and which physical input (which mouse button, most plausibly, rather than a
keyboard modifier) selects one handler over the other was not pinned down.

Once armed, the player's next map/target click reads this same byte directly inside the game's central input
dispatcher to attempt the cast, comparing a validity check's result against a specific "ready" value and playing
a denial sound instead of casting if it fails (the precise failure condition - e.g. insufficient charge/mana,
out of range - was not pinned down; "Range" above already covers the separate range check). What clears the
armed-spell byte back to "none" after a successful cast (or a cancel) was not traced.

**Implementation note**: this is the mechanism `SelectedSpell` (`crates/game-client/src/hud/spells.rs`) already
implements by design, independently arrived at - this section is confirmation from the original's own code that
a single "armed spell, consumed by the next target click" global is the right shape, not a prescription to
change anything already working.

### Charges and mana
- Per player (0x96070A + player × 0x38): a learned-spell bitmask, a blocked bitmask, and per spell a byte whose
  low nibble is the charges and high nibble how many of them are gifted one-shots.
- Mana income is shared evenly between the learned, unblocked spells that are not full; a spell gains a charge
  when its share reaches its cost, up to `SP_1_OFF_MAX` (see "Mana rules").
- Casting from a charge costs no mana. No per-spell cooldown exists; `SPELL_<X>_OPT_S` is only read by the
  advisor's mana bookkeeping - this is the HUD mana bar's own fill value, see "The mana bar (HUD)".
- Hidden spells (record +0x00 = 2: armageddon, bloodlust, teleport) are not offered in normal play. Burn is not
  castable (record +0x1A bit 0 clear).
- A timed "landscape shaping" mode (global 0x89D17C bit 0x20, `LSME_DURATION_SECS`, file 120 s) uses record
  +0x2E as the charge cap (5 for erosion, land bridge and flatten, 0 = not offered) and +0x22 as the range
  (7168). What starts it in normal play is not traced.

### Spell grants: vaults, Bloodlust, hidden spells [exe]
Traced 2026-12-08.
```text
discovery of a spell (kind 11), when its 82-turn countdown ends, spell s, tribe t:
    hidden spell (record +0 == 2): the panel rebuilds its slot order with s first
    "once": charges + 1 (below the cap), gifted + 1 (cap 15); the learned bit is NOT set
    permanent / this level: learned bit set; charges + 1 (below the cap); gifted nibble untouched
    cap = SP_1_OFF_MAX (record +0x2D, 4 for most), +0x2E in the landscape-shaping mode
    permanent: also recorded in the per-tribe permanent-discovery table
```
- A vault spell already known gets **+1 charge**, not a refill.
- Header spell bits: the header mask is copied into every tribe's learned mask, then in single player every spell
  whose record +0 is 0 or 2 (Burn, Armageddon 18, Bloodlust 20, Teleport 21) is un-learned with both nibbles
  cleared. Many levels set bits 18/20/21 as filler (1-4, 7, 13, 14, 16, 18-21, 23 and others): they never count.
- Multiplayer: header byte 55 grants one hidden spell to every tribe (bit 0x2 Teleport, 0x4 Bloodlust, 0x8
  Armageddon, 0x10 one of the three at random) and sets a global "hidden spell in play" bit. It is 0 in every
  shipped level.
- Bloodlust in single player comes only from "once" discoveries: level 16 (two, each behind a proximity trigger)
  and the non-campaign levl2128. No script gives it.
- A discovered Bloodlust works in single player [measured, level 16]: the hidden-spell gate (false for
  a hidden spell unless that multiplayer "hidden spell in play" bit) only keeps hidden spells out of mana sharing
  and the
  normal panel slots; a "once" reward still gets a tile. Forcing level 16's trigger to fire gave charge byte 0x11
  (one shot, gifted) with the learned bit clear (the level start had cleared bits 18/20/21: mask 0xFFC9F7FC); the
  tile replaced a "?" slot, a click armed it, a click near the followers cast it (byte back to 0, tile back to "?")
  and 3 of 7 tribe-0 people got the Bloodlust flag (+0x14 bit 0x80000).
- Swamp removal: Shift + right button release over one of your own swamps (keymap record 183, ui_cmd 0xB3) queues
  tribe_cmd 0x78, which sets the swamp's life to 0. Two other Shift + right release records come first in the
  table (own building/vehicle, guard post marker).
- A burning tree lasts **76 turns** (confirms "Ground fire, ignited trees, and a burning building's flame"): its
  timer is 76 at ignition (every caller passes 0 extra); it loses 4 wood per turn while above 7, and is deleted
  (leaving a dormant stump 5/0x11) when below 100 or when the timer ends; the spy's arson keeps a burnt tree.
- Conversion flash (7/0x3A): an 8-frame alpha billboard, hfx 1240-1247 (100 x 100), on the ground at the new
  convert, 8 turns, draw class 0x2D (renderer kind 1). The hypnotism flash 7/0x3B: hfx 1264, draw class 0x2C, 16
  turns.
- Shaman-less cast (omnipresence): a UI cast stores the cast cell as a point 7168 units from the camera focus at
  the camera yaw + 0x438 or + 0x3C7 (random; 4096 at yaw + 0x400 in the shaping mode); the shot (spell row +0x26,
  2 for most spells, 4 for Blast) starts at that cell's centre at height 0xA80, so out of the sky behind the
  viewer (direction inferred).

### Components
| Component | Effect | What it does |
|---|---|---|
| Simple blast | 7/0x01, 0x4E (spell blast), 0x38 | 3 turns; radius 2, 4, 5 cells. Each turn every non-allied person within the radius takes `BLAST_DAMAGE_PERSON` (exe 50, not in the file; live-confirmed exactly, 5 separate turns across 3 persons, including while already airborne), so up to 150; pushed each turn within 2.5 cells, cumulatively (140 outward, +98 up, × (1280 − d) / 1280, scaled by the slope: "Blast push and flight"). Buildings take `BLAST_DAMAGE_BLDG` (exe 40) once, vehicles 50 per turn. Allies: no damage, at most `BLAST_FRIEND_AFFECT` (5) pushed, on the last turn. Not pushed: own shaman, angel of death; immune: shielded units. Ghosts in the centre cell are removed. |
| Burn cell | 7/0x05 | Once, on the target cell: trees, plants, wood piles and fires start burning. No damage to people. |
| Lightning | 7/0x1E (0x511AE0) | On its first turn, at the target point (`+0x57`, not the strike object's own position): sets the building on that cell on fire (0x408CB0, so its occupants come out 8 turns later), burns the trees of the cell or else lights a fire (5/0xA, a scenery object - corrects this row's own earlier "7/0x0A"), and a simple blast. |
| Fireball shots | 8/4 (blast, firestorm), 8/7 and 8/8 (volcano) | Fly or fall to a point; on arrival a caller-configured impact effect (not hardcoded in the shot itself - "Fireball impact"): Firestorm's own is a land/water branch (ground-fire 5/0xA plus a 5-cell simple blast, or an unnamed splash 7/0x2B) and, if a building is there, 0x408CB0 same as Lightning. A second, shot-flag-gated burst of 4 smoke puffs (7/3) at the landing point exists in the same code but is OFF for Firestorm's own shot. |
| Smoke, explosions, sparkles, strands, gloops | 7/0x03, 0x26, 0x27, 0x2A, 0x3C, 0x3E, 0x3F, 0x40 | Visual only. |
| Nearest-N selector | function 0x515E30 | The 3 × 3 cells around the target; applies an action to the N closest units passing a filter. |
| Lava | 7/0x22 flow, 0x28 square | Hot cells set people on fire (state 31) and set buildings and trees burning; the caster's own people too, only the caster's shaman is spared. |

Shared person and building states:
- **"Panic" (person state 0x1A), corrected a second time, 2026-10-29 - the same-day correction above was itself
  incomplete.** That pass checked only the per-turn TICK dispatch (`switchD_004d337f`) and concluded state 26 was
  "purely cosmetic, no movement of its own" - but class-1 persons also have a SEPARATE per-state ENTER dispatch
  (`init_unit_class_1`/0x4D2740, `switchD_004d290b` - the same two-dispatch architecture already confirmed for
  class 10 in `init_unit_class_10`), which that pass didn't check. Its case 0x1a (state 26) genuinely DOES set
  speed `+0x5F = 110`, a duration timer `+0x70 = 64`, and a fresh random heading (`+0x57`, the standard RNG), once
  on entry - **a real "runs at a random heading at speed 110 for 64 turns" effect does exist**, almost exactly the
  original claim, just not as a separate state from "scorched by a blast", and with no scream sound found
  anywhere (sound 0x51, corrected 2026-12-08: it is the `v_onfire` scream, so the panic does scream). See
  `pop3-rev/docs/person_states.tsv` row 26 for the full citation. **Gating, confirmed by direct comparison between
  two spells' own blast-creation code**: a blast's push (`0x50B740`) only forces this run on a pushed person when
  that BLAST INSTANCE's own `+0x7A` bit 0x1 is set - confirmed SET by Firestorm's own impact blast (`0x511800`)
  and confirmed NOT set by Lightning's own companion blast (`0x511AE0`): genuinely different, not a trace gap -
  Firestorm's blast forces the run, Lightning's does not. The burning-building eviction path
  (`0x408AB0`/`0x408B39`, "Burning building" below) is UNCONDITIONAL - it sets state 26 directly, never passing
  through `0x50B740`'s own gate - so every evicted occupant gets the forced run regardless, matching that
  section's original "and panics" wording exactly as first written.
- **On fire** (person state 31): runs about and loses `LIFE_<type>` / 32 per turn for 70 turns, so dies in about
  32 turns (2.7 s). Entered from the person's own life step (0x4D43A0) whenever its status word `+0xC` has bit
  0x8 set and it is not already in state 31 ("Health and healing"). **What actually sets that bit, checked across
  every one of `notify_area`'s (0x44F2F0) 15 call sites exe-wide: only lava (flow mode 3, square mode 2,
  "Volcano lava flow") ever passes the fire bit** - every other terrain-changing effect (land bridge, the
  earthquake's sink, volcano's own ground-moved notify, flatten, erosion) only ever passes mode 1 (ground moved,
  no fire). Lightning's own strike code (0x511AE0, read directly) ignites the struck cell's BUILDING (0x408CB0,
  "Burning building" below - occupants thrown out and panicking, not set alight themselves) or its tree/ground
  fire, never a person's own status bit; this is why "Burn cell" above is separately noted as doing no damage to
  people. **Lava and the volcano's own turn-110 area strike are, so far, the only confirmed ways a person catches
  fire autonomously** - not lightning, not firestorm's fireballs (their "short fire" is the same scenery/building
  ignition, not a person status). The volcano's strike is now traced (confirmed this session, resolving the
  earlier "not yet reconciled" note): `process_volcano`'s per-turn code (0x50E060-0x50E9DE) walks every unit in a
  6×6-cell area once, at a single local-counter value (`ebp == 0x1E`, see "Volcano rocks" below for what `ebp`
  is), and for each person present ORs the same `+0xC` bit `0x8` directly (it does not go through `notify_area`,
  which is why the 15-site survey above missed it) - the caster's own shaman (type 7, same tribe) is the only
  exemption, any other tribe's shaman included. **There is no separate kill path**: this is the ordinary state-31
  fire (32 turns to die), just lit by one direct scan instead of per-turn `notify_area` pressure, contradicting
  the earlier "plausibly a one-shot kill" guess. Buildings in the same scan (unless already in state 3) go
  through the already-documented destruction state 3/sub 1 (0x50E5FB, "partial explosion and a blast 7/1" -
  "Building ashes"), once each, not a direct kill either.
- **Fall**: landing at vertical speed ≤ −100 raises dust and a sound; ≤ −200 costs `FALL_OUT_OF_WW_DAMAGE` (exe 700,
  not in the file), except on cells whose terrain has flag 2 (probably water). Gravity 32 per turn.
- **Burning building** (building state 4, set by 0x408CB0; per turn 0x408AB0, fully traced 2026-11-12): 127
  turns (10.6 s), then back to state 1. The library and the prison never burn (building-type flag `+0x4A` bit
  0x1); a building already burning is not lit again (its timer is not reset). The igniter's tribe is kept in
  `+0xAF`. The burn's own timeline `[exe, measured]` (live-traced 2026-11-12 on a big hut set alight by a spy):
  at ignition, **4 flame objects** appear at points around the footprint (the ground-fire flame below; 4 on a
  big hut - other sizes not measured); **7 turns in**, all occupants (up to 6 slots, 4 live) are thrown out
  into the panic/flee person state (26) with a 24-tick panic timer, and smoke puffs plus glowing embers start
  streaming up along the building; for the first ~47 turns the crackle sound (id 0x53) plays every turn;
  **exactly once per burn, 47 turns (~3.9 s) after ignition, the single damage event fires: -100 wood off the
  building's wood stock.** A completed building normally has no stock record, so one is created right then,
  seeded at the building type's FULL wood cost, and the -100 lands on that - live: a big hut (cost 300) went to
  stock 200 and its build stage dropped from 4 (complete) to 2 (looks two-thirds built). When a stage drops, a
  damaged-ground/ashes element is also armed with `DME_RESTORE_TIME` (exe 6000 turns, ~8.3 min) plus 0-255
  jitter. **If the -100 takes the stock to <= 0 the building is destroyed outright** (killed with an owner
  notification). Otherwise it burns harmlessly until **126 turns (~10.5 s) after ignition**, then ends in
  state 1 ("needs wood"): braves must bring wood to rebuild it to complete. Net: one ignition = exactly one
  -100 hit off the type's full cost, so an unrepaired building dies after cost/100 burns - hut 3, wall 2,
  gate 5, warrior hut 8, tower/temple 9, spy/fire hut 11; a healthy building always SURVIVES one burn, damaged
  but standing (matching the in-play "takes damage but is not necessarily destroyed").
- **The visible flame itself**: entering state 4 (the class-2 ENTER dispatch, same per-state-ENTER-table
  convention already confirmed for class 1/class 10, switch at `0x4030C0` states 1-6, state 4 -> `0x408840`)
  spawns class-5/type-0xA "fire" scenery objects (live 2026-11-12: FOUR on a big hut, at distinct points
  around the footprint - corrected 2026-12-08: up to 6 fires, one per fire point of the building's shape, "Burning,
  flooding, attacks and moving ground") (the same scenery type Firestorm's and Lightning's own
  impact code create for their ground-fire patches, `0x511800`/`0x511AE0`) at the building's own door-adjacent
  point - computed via the same shape/offset table (`0x59DF3C`) already used for a building's door-point and a
  vehicle hut's spawn point, sampling real ground height there (`0x44E940`) before creating it. That object is
  not a bare sprite: it runs the SAME full ground-fire lifecycle a tree's own companion fire does (ambient
  crackle, a drifting smoke puff almost every tick, a final ember, then a settling finish) - see "Ground fire,
  ignited trees, and a burning building's flame" below for the full mechanism, now fully decoded. Not
  independently cross-checked against `objects.md`'s own flame-board rendering for buildings-on-fire, and
  whether this same mechanism is what lights guard post/firewarrior/prayer hut torches (TODO.md "Camp fire")
  was not checked (2026-12-08: the "camp fire" is the guard post's own model and objects 190-193 are the vault
  of knowledge, see "Guard posts (the camp fire)"). The entry trigger (reaching building state 4) is specific to
  the burn-damage path above, so
  a permanent door torch, if it uses this same primitive, would need its own separate caller into `0x408840`
  (not found; only one caller exists in the whole exe, from this exact state-4 entry case). Separately, a
  distinct, not-fully-identified caller (`0x4089AC`, inside a function reached from `0x4031A3`) ALSO arms the
  BUILDING's own `+0x7c`/`+0x82`/`+0x68` fields - the exact same field layout the companion fire object itself
  uses - directly on the building, for 135 turns (~11.25s): answered 2026-12-08: the 135 turns are each fire
  object's own countdown; there is no second, building-local flame ("Burning, flooding, attacks and moving
  ground").
```text
on fire:  timer +0xA7 = 127
per turn: timer -= 1
  timer 119 (turn 8, 0.67 s): every occupant (6 slots at +0x86) is thrown out (`remove_person_from_hut`
    0x407490) and panics (person state 0x1A/26, `0x408B39` - a real forced-run effect, confirmed unconditional
    for this trigger, see "Panic" above)
  timer > 79: fire sound 0x53
  timer 79 (turn 48, 4 s): one structural hit of 100 wood (0x4BA2C0(shape, −100)) with damage smoke;
    no wood left → the building is destroyed, stats[tribe][7] += 1
  timer 0 (turn 127): state 1
```

### Blast push and flight
Push direction: the angle from the blast centre to the person (atan2 of centre minus person, plus half a
turn), full `push_k` at the centre falling linearly to 0 at the radius. A person exactly on the centre gets the
atan2 helper's (0, 0) answer, 0, so it is pushed at angle 0x400, toward -z: never straight up. Measured on the
tutorial Blast (a near-centre hit): the brave flew almost straight toward -z.

Who is pushed, how often, and the launch [exe, measured 2026-12-08: a logging stub patched over the push in the
running game, pop3-rev blast_push_records.txt; 5 ms position sampling, blast_push_hf.log]:
```text
each of the blast's 3 ticks (k = 3, 2, 1 in its tick counter +0x68):
    rings = 0 .. r, r = 2 on the first tick, then + growth (2), capped at max (5): 2, 4, 5 cells in campaign play
            (tutorial branch: max 2, so 2, 2, 2)
    walk those cells with the distance-ring iterator (MWSEARCH.DAT order, ring 0 = the blast's own cell, ring k
        starting at offset (0, +k)); quirk: when a ring is exhausted the iterator returns that ring's FIRST cell
        once more, so the cells (0,0), (0,1), (0,2) ... (straight along +z) are processed twice per tick
    for each person in a processed cell (not the caster's shaman, not an angel, not inside something):
        friendly to the blast's tribe (allied, own, or a wildman - the same test that spares them damage):
            pushed only on the last tick, and only while fewer than BLAST_FRIEND_AFFECT (5) friendly pushes were
            made this tick (duplicate visits count)
        hostile: pushed on every tick it is found
        push, added straight to its velocity at once (nothing is stored):
            d = horizontal distance to the blast point, capped at R (1280; tutorial 512); f = (R - d) / R
            sideways += push_k * f along the push angle (slope rule), capped later at 192 per axis
            up       += vert_k * f
        it is flagged blown even when f = 0
every turn a person is pushed, it then gets two movement-and-gravity steps (measured: 5 ms samples show no
    intermediate state; the brave pushed +196 rose 328 and moved 382 sideways in that one turn, ending at 132 up);
    turns without a push run one step. So a friendly person (pushed on the last tick only) doubles once; an enemy
    pushed on all three ticks doubles on all three (the tutorial brave moved 382 toward -z on each of its 3 turns,
    the enemy in the patched run was 0, 382, 764 from the centre on the three ticks); a person killed in flight is
    not doubled afterwards (measured: life set to 0 after its launch, then one step a turn). Cause not traced.
ring order: MWSEARCH.DAT's own list - each ring starts at (0, +k) and runs clockwise through +x
    (ring 1: (0,1) (1,1) (1,0) (1,-1) (0,-1) (-1,-1) (-1,0) (-1,1)); from ring 3 the rings are distance rings,
    not squares, so read the file. The repeat happens only on moving to the next ring: the last ring scanned
    in a tick is NOT walked twice (the iterator reports "done" without a cell).
```

`MWSEARCH.DAT` (`data/`, 8320 bytes) [files, checked against every ring]:
```text
header: 32 records of (u16 offset, u16 count), little-endian; ring r = record r
offset: byte offset of the ring's first cell, counted from byte 128 (the end of the header); rings are contiguous
cells:  count pairs of signed bytes (dx, dz) in cells; 3205 cells in all (rings 0-31), the rest of the file is
    padding
ring r  = every (dx, dz) with floor(sqrt(dx^2 + dz^2)) == r            # exact for all 32 rings
order   = by angle clockwise from +z: atan2(dx, dz) taken in 0 .. 2*pi, increasing      # exact, no ties
the iterator may start a ring at a rotated index (angle * count) >> 11 (angle in 2048ths); the blast passes 0
```
So the table can be computed with no file: integer square root for the ring, angle from +z for the order.
So for own people (all of the level-16 and October samples): one push on the last tick, two if they stand in the
blast's own cell or a cell straight +z of it and the friendly limit is not yet reached; with more than 5 friendly
visits the rest are not pushed at all (October: two braves 2 cells away untouched). An enemy within 2 cells is
pushed on all 3 ticks (3 x 98 f up, 6 on the doubled cells), between 2 and 2.5 cells on 2 ticks. Effect of two
pushes on the centre, campaign: 196 up, rises 328 and leaves at 132 after its push turn, a curve peaking about 536
up and landing about 4.3 cells away; one push 1.25-2 cells out (98 f - 64 < 0): a ground slide, standing next
turn. The tutorial branch (R 512, push 140, vert 30, damage life + 1) goes through the same code: same rings rule
with r = 2, same friendly rule, same duplicates (its brave on the centre made a 3-turn hop).

| d from centre | pushes measured | vertical after the push turn: measured / pushes * 98 * f - 64 |
|---|---|---|
| 0 (own cell, doubled) | 2 | 132 / 132 |
| 151 (own cell) | 2 | 108 / 109 |
| 512, cell (0, +1) (doubled) | 2 | 52 / 54 |
| 512, other cells | 1 | -6 / -5 |
| 642, 836, 1012 | 1 | -48, -30, -44 (old velocity + 98 f - 64) |
| 1024, 1145 (friendly limit reached) | 0 | unchanged |

Each turn of a simple blast (0x50B740), for every person it may push in its current radius (disassembled
this session, `0x50b9a6`-`0x50ba05`; `edi` is the blast instance, `esi` the candidate person):
```text
d     = horizontal distance to the centre (2D, wrapping, square root; 0x4503F0), clamped to 0..R
R     = the blast instance's OWN radius field (+0x6C, i32) - NOT a fixed 1280; read fresh every turn
f     = (R − d) / R                               # 1 at the centre, 0 from 2.5 cells on: no push, damage only
angle = direction from the centre to the unit     # straight outward, no randomness
len   = push_k × f, then the slope rule           # push_k = blast instance +0x74 (i16, "140"); slope rule 0x4E93F0
h     = ground(unit) − ground(unit + 32 units along the push)
len  += len × clamp(|h|, 1, 16) / 16 if h ≥ 0 else −that; at least 3
vel.x += len × sin(angle); vel.z += len × cos(angle)        # added to the velocity, not replacing it
vel.y += vert_k × f                               # vert_k = blast instance +0x78 (i16, "98"); no slope rule here
flags  : airborne (+0xC |= 0x2000 | 0x80000)
```
`push_k`/`vert_k`/`R` are per-instance config, not immediates in this shared code - set by whichever spell
creates the blast (Blast, Firestorm's fireball, Volcano's), so "140"/"98"/"1280" are this spell's own
defaults, not universal constants of the function itself. The slope rule's `0x4E93F0` call only ever touches
`vel.x`/`vel.z` (it's passed `len` and writes through a pointer into those two fields) - the vertical term is
a plain `add`, confirming the slope rule is horizontal-only.
- The slope rule gives ×1.06 on flat ground, up to ×2 when the ground falls away along the push, and almost
  nothing (3) against a rising one.
- The pushes add up: a person still within 2.5 cells on the 2nd and 3rd turn is pushed again, less as it got
  farther. Not pushed: the caster's shaman, angels of death, shielded units, units inside something (+0x9F);
  allies only on the last turn, at most `BLAST_FRIEND_AFFECT` (5).

**The fire trail, traced this session**: right before the push above, a per-instance blast flag (+0x7A bit
0x1 - **confirmed 2026-10-29: SET by Firestorm's own impact blast (0x511800), NOT set by Lightning's own
companion blast**; 2026-12-08: Firestorm's impact is the **only** setter in the exe,
Blast's own blast, Volcano fireballs, Whirlwind, buildings, vehicles and the Angel of Death never set it, see
"Blast panic flag and burning people") puts a pushed person not already there into **state 26**
("scorched by a blast") - which, besides the trailing visual below, ALSO forces a 64-turn random-heading run at
speed 110 on entry (`init_unit_class_1`'s own per-state ENTER dispatch, see "Panic" above - NOT purely cosmetic,
correcting this section's own former wording) - and sets a trailing-effect counter (+0xA4) to **24**. That counter is read by a single shared function
(`trail_effect_tick`, 0x4D9200) called for every person every turn its own +0xA4 is nonzero, independent of
state: it always spawns a short-lived grey smoke puff (the same "7/3" effect documented as the firewarrior
bolt's own trail puff) at the person's position, and - only while the counter is still above 8 - ALSO spawns
the SAME trail effect a flying fireball shot leaves (0x50C410): **hfx 1120, confirmed by eye elsewhere in this
doc as "a 16x16 white-yellow fireball"** - not a dim ember, a trail of small bright fireball-coloured sprites.
With state 26 starting the counter at 24, that means the first several turns of being airborne get both the
grey smoke puff and the bright fireball-sprite trail together - **the bright trail is what actually reads as
"fire"**, tapering to smoke-only as the counter drops to 8 or below, then nothing once it reaches 0. **This is
purely visual**: state 26 deals no damage of its own (the damage is the already-documented
`BLAST_DAMAGE_PERSON` ticks) and is a different mechanism from actually being on fire (state 31, "Person
physics" below) - a scorched-by-blast person is not thereby burning in the damage sense, even though the
smoke-puff part of this same shared counter/function is also what an ACTUALLY burning person uses (state 31
resets the same +0xA4 to 4 each tick - always ≤ 8, so ordinary burning never gets the bright trail, only
intermittent smoke).

Then the person physics moves it every turn ("Person physics", blown mode).

Worked examples (hand estimates, flat ground, not measured):
- Hit once at the centre: 149 outward and 98 up; it rises about 200, lands after about 8 turns at about −126
  (dust, no damage), having travelled about 2.2 cells in the air and 0.8 sliding: about 3 cells.
- At the centre on all 3 turns: the vertical kicks add up (98, then about 153, then about 196); it rises about
  950 and lands at about −220: 700 fall damage on top of the 150 blast damage, 850 of a brave's 1000. Horizontal
  speed reaches the 192 cap.

Live-measured (two sessions, 11 pushed persons total, pop3-rev/docs/cheat.md "Live memory: measuring a
Blast"): the downstream physics this section hands off to ("Person physics") matched exactly - gravity
-32/turn and air drag -2/turn on velocity while airborne, zero exceptions across ~150 logged turns, and the
192 horizontal velocity cap, seen both untouched (192 itself, on two axes at once) and one drag-tick later
(190) - cross-checked against the movement-profile table on disk, not just live memory. Direct damage while
already blown is confirmed too: exactly **-50** life on five separate turns across three persons (even while
still rising, not just once grounded) matches `BLAST_DAMAGE_PERSON` exactly, and exactly **-700** life on
three separate landings (persons 1666, 1694, 1320) matches `FALL_OUT_OF_WW_DAMAGE` exactly, applied the turn
after `height` first reaches the ground rather than the same turn.

Third session, logging every person every turn unconditionally (not just already-blown ones, 192 persons,
14 real casts): finally caught the push itself pre-to-post, and found a processing-order detail this section
didn't have - **a pushed person's position and velocity stay completely frozen for the blast's own 3 active
turns**, even sitting exactly at the impact point throughout; the push (and the blown flags) only becomes
visible the turn *after* the blast effect itself disappears. Externally, the 3-turn effect commits as a
single step, not three incremental ones. Direction is confirmed clean: across ~15 detections, the push points
from the centre to the person to within 0-10°, matching "straight outward, no randomness" exactly.

Fourth session, a controlled flat-ground trial (15 units, 3 casts, every turn logged, no gaps): on flat
ground, horizontal push vs. predicted `140 × f` lands at **0.97-1.04x** on the cleanest single-push
detections - essentially an exact match (the small excess matches the slope rule's own flat-ground floor,
×1.0625). But vertical push at the centre (`f = 1`) measured **exactly 132, not 98 - reproduced identically
across this session and the third one**, different persons, different casts both times. Away from `f = 1`
the vertical readings get noisy (confounded by at least one unit's own unrelated vel.y wobble, unconnected
to any blast). The ~2x horizontal outliers seen both sessions are not a second push: since the slope rule
is horizontal-only (see the formula above), a bigger slope multiplier explains a ~2x horizontal ratio
sitting next to an unchanged ~1x vertical one, which a doubled push could not. "98"/"140" are independently
confirmed as real, used values: "Vehicles"/"Life, damage and destruction" already cites a destroyed boat's own
land-explosion call as `0x50B6F0 with 3, 2, 5, 0x62, 0x8C, 1, 0` - `0x62` = 98, `0x8C` = 140 decimal, passed
as literal init params to the very same shared function. So 98/140 are correct for at least that call site;
the Blast spell's own cast measuring 132 instead is consistent with the disassembly (every caller sets its
own `push_k`/`vert_k`), not a doc error - still worth reading `vert_k` straight off a live `kind=blast` row
(now logged by `measure_blast.py`) to confirm which spell's instance uses which value.

**What happens to a person landing in water, confirmed**: a blown person whose landing point is water
doesn't just land - height stays at the water surface (`0`, locally) for one extra turn, then its blown flag
(+0xC bit `0x80000`) clears and a *sinking* sub-state takes over: flags gain bits `0x2`/`0x10000`/`0x100000`/
`0x40000000`, and height now drops by a fixed **-16/turn regardless of the stored velocity** (which freezes,
unused) for exactly **16 turns**, reaching **-256**, at which point life is forced to exactly **0** (a clean
kill, not a subtraction) and the flags lose bit `0x2`. Confirmed identically 3 times (persons 1827, 1831,
1272 across two sessions) - same -16/turn rate, same 16-turn count, same -256 kill depth, every time. This is
independent of the ordinary hard-landing fall damage (`FALL_OUT_OF_WW_DAMAGE` 700, conditional on vel.y ≤
-200 the turn height first reaches 0): person 1827 took both (-700 first, then drowned 17 turns later),
while 1831 and 1272 touched down too gently for the fall damage (vel.y -188, -188) but still drowned on
schedule - drowning here looks unconditional on impact speed, only on the landing point being water. This
mirrors a destroyed boat's own sinking ("Vehicles", height -8/turn, deleted at -192) - the same kind of
fixed-rate sink-then-remove mechanic, different per-thing-type constants.

Still not measured precisely: the very first `BLAST_DAMAGE_PERSON` tick that turns a standing person into a
blown one (invisible to a blown-only filter; the person's velocity jump these sessions caught is the
*committed* push already past that point) - see the open item under "Open
questions" ("Blast") for what a corrected trial needs to catch instead.
