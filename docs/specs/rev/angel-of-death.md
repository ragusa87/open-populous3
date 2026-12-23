# Angel of Death

Part of the original engine analysis ([index](README.md)).

### Angel of Death mechanics [exe]
Cast: no AoD-specific cast dispatch - it follows the generic cast-to-effect pipeline (shot, then the spell's own
effect). The spell's sole component is a class-7 type `0x13` ("AoD" in `docs/unit_types`) controller effect,
`effect_aod` (init `0x5121C0`, per turn `0x512240`, effect state 20) - itself INVISIBLE throughout (no drawable
ever set): its init plays sound `0xAC` once (a "spell landing" cue, before anything visible happens), and its
per-turn tick 0 spawns a class-7 type `0x48` ("meteor") effect at the cast point. **The meteor itself is also
completely invisible** (effect state 59, init `0x50A3E2`, per turn `0x514F60`): it spawns at height 2048 and
falls at -256 units/tick (about 8 ticks, 0.67 s) with no sprite of its own, but its very first tick spawns **42
real, visible "orbiter" spark particles** (class 7 type `0x46`, a glowing billboard sprite, hfx `0x4BA`/1210,
same renderer family as the already-documented bee-dot billboard; corrected 2026-12-23 from 36, see "Opening cast:
the spark globe" below) on a globe around it that turns with it - a shower of sparks around what is otherwise an
invisible falling object. **The instant the meteor
crosses the ground plane, it spawns ONE "ground shockwave" sub-effect** (class 7 type `0x45`, "ground shockwave"
per `docs/unit_types`, effect state 56, init `0x514970`, per turn `0x5149F0`) and plays impact sound `0xDA`. This
shockwave has no sprite either - it is a PURE TERRAIN effect: a 9-tick (0.75 s) **outward-travelling ring that
raises the ground at its own current, growing radius by its own current, decaying amplitude (64 down to 0 in
steps of 8), while simultaneously settling the previous, inner ring back down**, recomputing terrain every tick.
**This is confirmed, code-level, to be a real landscape deformation** - exactly the "ground transforms first,
like a drop hitting water, but on land" visual described: a genuine rising-then-subsiding height wave rippling
outward from the impact point, not a sprite or decal, and not (as a prior pass of this analysis concluded) absent
- that pass simply hadn't opened this specific sub-effect. Once the meteor itself is gone, `effect_aod` calls
`create_aod` (0x4DD700) to spawn the real angel (class 1, type 8) at the same spot, then frees itself - the
literal sequence is: invisible meteor falls trailing sparks, crosses the ground, the ground visibly ripples
outward with an impact sound, the meteor vanishes, then the creature appears. The class-7 type `0x5b` ("statue
to AoD") is NOT part of this sequence: it is a level gift, "The statue angel and its squadron (effect 91)".

#### Opening cast: the spark globe [exe]
Traced 2026-12-23 (meteor per turn `0x514F60`, spark init `0x514C90`, spark per turn `0x514D00`, effect state 57).
What the player sees, turn by turn:
```text
cast:        effect_aod created: sound 0xAC, nothing drawn (it and the meteor never have a sprite)
its turn 0:  meteor allocated at the cast point, height 2048, sound 0xD9
meteor turn 0: 42 sparks spawned at once, then the meteor falls 256 (every turn after too)
  for ring k in 1..6:            elevation e = 170*k - 512        (of 2048: about -60, -30, 0, +30, +60, +89 deg)
    for j in 0..6:               azimuth   a = 341*j              (7 sparks a ring, 341/2048 apart)
      spark: link = meteor, radius R = 512 (meteor +0x74 = 2, << 8), spin = 64 a turn,
             sprite frame staggered by a render-random number of animation steps
while the meteor exists, each spark every turn:
  placed on the globe around the meteor (formula below), then a = (a + 64) & 2047
lands: the first turn the meteor is below ground + 2: shockwave (7/0x45) + sound 0xDA;
       the turn after: meteor deleted
meteor gone, each spark, its first turn: speed 96..223 (96 + rand & 127) along a random heading,
       vertical speed 256..383 (256 + rand & 127); every turn: vertical speed -32, moved by its speed;
       deleted once below the ground
```
The globe formula (each spark, each turn while linked, `R` = 512, `e` its elevation angle, `a` its azimuth):
`x = meteor.x + cos(a) * R*cos(e)`, `z = meteor.z + sin(a) * R*cos(e)`, `height = meteor.height + R*sin(e) / 2`.
So the 42 sparks are a rigid globe of radius 512 (flattened to 256 in height), 6 rings of latitude with 7 sparks
each (the top ring nearly on the pole, so its 7 sparks almost coincide), centred on the invisible meteor and
falling with it, the whole globe turning about the vertical once every 32 turns (2.7 s; it falls for only about 8,
so about a quarter turn). It is not a trail: no spark is left behind at an earlier height. When the meteor is
deleted (the turn after the ripple starts) every spark flies off on its own random heading and arcs down to the
ground. The "beat" with nothing drawn is only the turn(s) between the cast and the meteor's first turn (the exact
count depends on the order newly allocated effects are processed in, unverified: 1 or 2 turns).

**Corrected 2026-12-08** (see "Angel of Death: end, kills, rivals, buildings and flight constants"): `effect_aod`
uses a plain `alloc_unit(1, 8)`; `create_aod` only spawns squadron wingmen, and the shatter-plus-blast below is the
critical-death path, not the spawn. The older reading follows for reference.
`create_aod` places the angel and runs its hunting AI (person **state 28**, 0x4DB980) once, synchronously, the same frame it is created,
setting its outer sub-state (`+0x2D`) to 13 (the dedicated spawn sub-state). That very first tick: optionally
forces player selection/camera onto the angel (a one-shot flag, not confirmed to affect ongoing player control -
"Open questions"); shatters its own ground-shadow companion into flying debris using the SAME mesh-shatter
function building destruction uses; and spawns a real class-7/type-1 "simple blast" at its own position with the
exact same push constants (140/98) Blast/Lightning/building-destruction all share - a genuine damaging impact,
not just a visual. This is a SEPARATE, later impact from the ground-shockwave ripple above: first the meteor's
own ground ripple (a pure terrain effect, no creature yet), then, once the real angel spawns on top of it, this
second debris-and-blast impact. Together they are the exe's actual "meteor hits and the ground ripples, then the
creature appears in its own small blast of debris" sequence.

The angel's entire remaining lifetime runs through state 28 - the only state type 8 ever occupies (the per-type
default-fallback table `0x5A7064` maps type 8, and only type 8, there). Its outer dispatch (`+0x2D`) has several
cases whose bodies are not yet opened (0, 1, 3, 4, 6, 7, 8, 0xA, 0xB nested, 0xF, 0x10 - symbols only, from
`backup.xml`'s own `switchD_`/`caseD_` entries at this function's own switch address); the dominant
"hunting/engaged" case (5) is fully read:
```text
target acquisition:
  scan for a nearby ENEMY type-8 angel first            -- "hunts a rival angel first"
  else scan the per-tribe table (same scan ordinary combat uses)
    type-pairing rule: self type 8 accepts ANY candidate type, including type 7 (shaman)
    skip any candidate in state 23 (mid preacher-conversion roll)
  lock target id into self+0x72

against a non-angel locked target (+0xA8):
  0: engagement roll (1-in-64 roar), arm alert flag; detect a tower-housed target
     (via the target's own cell -> class-2/type-4 building link) to pick a faster
     closing SPEED (200) than an open target (160; corrected 2026-12-08: speeds, not
     standoff distances); wait 2 ticks
  1: close in and GRAB: victim.+0x72 = self.id ("who holds me", unless already
     claimed); victim -> person state 40 (held captive, below); self speed x2
  2: carry for a fixed 28 turns (self+0x70 = 0x1C, "about one kill per 28 turns/2.3s"):
     climb +800 height, slow down, curve 22/2048 a turn to one side (fixed by the
     victim's id parity) whenever 5 cells ahead are clear - "Carry turn" below
       at countdown 8: throw = a velocity kick of 400 along the ANGEL's facing, vertical 138;
                       arm victim.+0x2D = 1 (release); the VICTIM loses its life (no cost to
                       the angel; corrected 2026-12-08, see "Angel of Death: end, kills, ...")
       at countdown 7: 180-degree wind-up turn, reposition, roar again
     release -> the victim's own state-40 handler routes it into the generic death
                pipeline (state 31) next tick - the angel has NO dedicated kill
                function; it only immobilises and carries

against a locked ANGEL target (+0xA8):
  skip the grab sequence entirely; at a tighter range (312 units vs the open-target
  504) run health-compared mutual damage (0x4E0830) instead - "two angels fight by
  health"

every tick, regardless of +0xA8:
  area panic (0x4DB5E0): any eligible enemy within 8 cells is forced into person
    state 26 (panic run) at a random heading - independent of the locked target;
    same per-type exclusion table (0x5A7091) and +0xE bit 0x10 immunity gate
    Insect Plague's own sting uses (shamans and angels excluded)
  flight physics (0x4DDB30): ramp speed/heading, clamp planned altitude to at
    least 100 units above the tallest building/tree top underneath (bare terrain
    while closing in or carrying: it dives, see "Angel of Death flight pose, wing
    beat and dive") - no landing branch exists
    anywhere in this function; also re-syncs the angel's own ground-shadow
    companion object (class 6 type 8, held in self+0x89 - NOT a hunting-target
    reference, an earlier session's misreading) to position/heading/bank
```
Person **state 40** ("grabbed by an Angel of Death", per-turn `0x4E0760`, ENTER case `0x4E05E0`): the ENTER case (run once, the moment a victim is grabbed) zeroes its speed, clears flags and - if it was
inside a building - evicts it the same way combat does; **it sets no pose of any kind on the victim** - there is
no dedicated "held horizontal, as if carried in the mouth" sprite, confirmed by reading this entry case directly.
The victim most likely keeps whatever pose it already had while being carried. The per-turn body is then a short
no-op hold loop - the victim does not move under its own power, the angel's own carry logic moves both of them
together: every turn it holds the victim, the angel's tail (`0x4DD5B0`) moves the victim to its companion model's
point 6 (the mouth, the point the roar's smoke comes from) lowered by 46, raised to the ground if that is below it,
and copies the angel's previous-position field (`+0x43`, the render interpolation's) onto the victim; nothing else
(no pose, no orientation) is copied - until the carrying angel's release step arms it, at which point
it either deletes the victim outright (the standard "ghosts are destroyed, not killed" rule) or routes it into the
ordinary death pipeline (state 31), using a SHAMAN-SPECIFIC death pose/sound table instead of the generic one when
the victim is a shaman - direct code confirmation that a shaman is a valid Angel of Death kill, not just an
ordinary follower.

**Visuals**: every drawable-setting call in state 28 targets either the angel's own **companion object**
(class 6 type 8, held in `self+0x89`) or a freshly spawned effect, never the type-8 person record, whose own
per-type default object is the "no object" sentinel: the companion is the visible flying body, a 3D object-bank
mesh like a vehicle. Its poses, wing beat and dive are in "Angel of Death flight pose, wing beat and dive" below
(this replaces earlier notes here that called object 100 "diving", 107 "cruising", the toggle altitude-based,
the 3 blend steps "sub-variants" of an unknown table, and the climb-out pose a separate mesh: all four were wrong).

**No dedicated fire-breath effect was found** anywhere in state 28 or its known callees - the full set of effects
it can spawn (the shadow companion; two ground-impact puffs; a death-path effect; the spawn-moment blast already
described above; one facing-aligned effect that inherits the angel's own heading, a plausible but unconfirmed
breath/exhaust candidate; and one more, unidentified) turned up nothing that reads as a sustained flame weapon -
"breathes fire" most likely describes the spawn-moment blast rather than an ongoing attack.

**Corrected 2026-12-15**: the class-7 type `0x5b` ("statue to AoD") effect, once read here as gated by cheat mode
and never spawned, is a trigger gift gated by the multiplayer flag: "The statue angel and its squadron (effect
91)".

**The angel-vs-angel fight (`0x4E0830`) is a pure stat exchange, not a choreographed fight**: read in full this
session (under 0x200 bytes, no movement or pose code at all). Each call compares both angels' current health; the
healthier one's own health (scaled down) is subtracted from the WEAKER one's - a genuine mutual exchange where
both sides always take damage, but scaled by the stronger side's own remaining health, so the stronger angel
snowballs toward winning. The loser is then knocked back 800 world units along the WINNER's own facing, with a
long (~11.5 s) stagger/reel timer. There is no circling, no distinct bite/claw/wing-slam animation call, no
repositioning dance - visually this plays out as a sudden, repeated collide-and-shove exchange rather than a
scripted duel, with the health comparison alone deciding who gets shoved and who keeps closing.

**Confirmed from the exe's own per-type stats table** (`unit_type_person[8]`, 0x5A7060 stride 0x32): `life` =
10 000, matching `LIFE_AOD` exactly; `sw_blast_damage` = 25/256 ~= 9.8%, matching the documented
`SW_BLAST_DAMAGE_AOD` ~= 10% - a firewarrior's bolt does about a tenth of its normal damage to an angel, not zero
("immune to other spells" is close but not literal for firewarrior fire, which is ranged combat damage, not a
spell effect). `process_whirlwind` (0x50F490) explicitly excludes "an angel" from its person-lift branch,
re-confirmed this session - the one spell-damage exclusion directly re-checked in code this session; the others
(Blast, Lightning, Swamp, Insect Plague, Volcano, Earthquake) are per the existing per-spell rows above, not all
individually re-verified against type 8 this session.

**Not located this session**: a literal `AOD_KILL_COUNT` (40) or `AOD_DURATION` (2500-turn) check anywhere in
state 28 itself - the per-kill self-damage cost charged during release (0x4E0A30) is a plausible, unconfirmed
mechanism for the angel eventually dying of its own `LIFE_AOD` hit points instead of an explicit counter; the
still-unopened outer sub-states remain the leading place either literal cap could be hiding. Also not located: a
dedicated "pull a person out of a building" call (the tower-housed-target standoff-distance check above never
actually extracts anyone - the grab mechanic is identical whether the locked target is in the open or in a
tower), any building-type exclusion (prison/pyramid/totem are
user-reported as immune to attack, but no building-attack path or exclusion table was found inside state 28 at
all - most likely it lives in the still-unopened per-tribe fallback scan's own building-candidate path, not
reached this session). No selection/order-eligibility check for type 8 was located either - "cannot be selected
or given orders" is the existing lore/user report, not yet re-derived from code.

**Vehicle passengers [exe]** (resolves the "evict a vehicle's passengers" question above; traced 2026-11-27):
```text
grabbed (person state 40 ENTER, 0x4E05E0), victim aboard a vehicle (+0x9F):
  the vehicle gets a 40-unit push along the angel's heading (slope-scaled, the same push applier as
    Shove/stagger), and its "being pushed" flag (+0x14 bit 0x8, as a simple blast sets)
  the victim is taken off, forced (0x466C80 with force: disembark at the vehicle's own exit point)
  then held and carried like any victim
area panic (0x4DB5E0) on a passenger: no aboard check, so it is put in person state 26 (speed 110, a heading
    away from the angel ± 455/2048, 64 turns) - but it is NOT taken off:
  still attached (+0x9F kept), its physics stays off (+0xC bit 0x4000, re-set by the vehicle's seat sync
    0x465EA0 every turn, which also puts it back in its seat and turns it with the vehicle): its own speed
    and heading never move it
  the one side effect: if it is the DRIVER (seat 0, e.g. a lone passenger), its speed 110 reads as "driver
    moving" ("Driving: the driver is only a moving/stopped switch"): a parked vehicle sets off and a moving one
    keeps going, at its own speed, towards the driver's last destination (+0x53); a balloon within 1040 of it
    on both axes takes the arrival branch, which unloads the driver (0x4EB9A0 -> 0x4659D0)
  after its 64 turns it drops to its type's default state, still aboard (unverified what it then does)
```
So in the original a grab does pull a passenger out of its vehicle and jolts the vehicle, while the panic leaves
passengers seated; only a panicked driver can make a vehicle move, and a balloon that is already near the
driver's last destination can unload it, which may be the "panic makes people jump off" memory (unverified
live: whether `+0x53` is still that close after a normal trip).

No AoD-specific intro/appear state was found: the angel is spawned straight into state 28's own dedicated spawn
sub-state (13, above), not the universal state-1 idle hand-off every other fresh unit goes through - so "faces the
camera, wings moving, before hunting" is not a bespoke intro animation, but most likely just how the spawn
sub-state's own impact-and-settle sequence (debris shatter, blast, then falling through to its first ordinary
flight pose) reads in play before it locks onto a target and starts actively hunting.

### Angel of Death: end, kills, rivals, buildings and flight constants [exe]
Traced 2026-12-08. Corrects several statements above (marked there).

Spawn: `effect_aod` drops the meteor (7/0x48, sound 0xD9) and, once it is gone, allocates the angel with
a plain `alloc_unit(1, 8)`, so the type-8 init applies (outer sub-state 0, `AOD_DURATION` 2500). Its first live
tick is outer sub-state 1 (36 turns): height = max(height, ground) + 100, sound 0xB2, its ground companion grows
from scale 0 over 24 turns, 2 smoke puffs (7/3) a turn at random spots within 640; then the scripted approach
(sub-state 9). `create_aod` only spawns squadron wingmen (slots 2-5); the squadron is launched only by the
statue angel (raw 12, "The statue angel and its squadron (effect 91)").

End: duration and kill count (`AOD_KILL_COUNT` 40) are checked in the shared tail only on ticks that state 28 flags
(the engagement roll, the angel-vs-angel hit, target loss), so an angel never expires or explodes while closing in
or carrying: it finishes the carry first. Endings:
```text
time or kills used up: 16-turn graceful exit (cruise 500, climb 12), then deleted
critical (life <= 2): companion shatters, a simple blast (98/140), deleted at once
its tribe wiped out: life set to 2 -> critical
```
State 28 is exempt from the generic life step, so the angel never goes to state 3.

Release: the victim loses its whole life (half under Bloodlust, `>> BLOODLUST_HEALTH_X`), the kill is credited to
the angel's tribe and counted (not for a ghost); the throw (`0x4E0A30`) adds 400 to the victim's horizontal
velocity along the angel's facing (the victim's own heading if the angel is gone), sets its vertical speed to 138
and its blown flag (`+0xC` 0x80000, with 0x2000): from its next physics step it is an ordinary blown person
("Person physics", people.md), so the 400 is clipped to the 192 cap on each axis (192 along an axis, about 270
diagonally), then gravity 32 and drag 2 a turn; the fall damage on landing is that mode's. Its velocity before the
kick is whatever it had when grabbed (the hold loop and the grab never write it), normally 0; at countdown 7 the
angel kicks back 256 and roars 4 turns. A released (or orphaned) victim goes to person state **31 (on fire)**,
ghosts are deleted; a normal victim already has life 0 and dies next turn, a Bloodlust one burns. No hit-point cost
to the angel.

Angel versus angel, once per engagement, hit range |dx|, |dz| < 312: each loses the **other's whole
current life** (halved under Bloodlust); the weaker (both if equal) is flagged critical and explodes; the target is
pushed 800 along the attacker's facing, vertical 138, and the attacker's kill counter goes up. The winner keeps its
life minus the loser's. Not a quarter.

Targets: rival angels and people are both scanned map-wide (no radius). The engaged-target refresh scans 13 × 13
cells; a building there yields its first live occupant, which is pulled out (the building takes one wear step: one
100-wood chunk); the building itself is never a target. Panic runs once per grab, two turns after
commit, on the 3 × 3 cells round the **target**: enemy people (not shamans or angels) there get a heading away from
the angel ±455/2048 and person state 26; people inside buildings are not on those cells. Only firewarriors (and
other angels) auto-target an angel; it does not react to being shot (only a whirlwind hit: 16 turns of spin).

Flight constants:

| Quantity | Value |
|---|---|
| Acceleration | below target speed ×38/32 a turn (at least +4), above ×30/32, clamped to the target |
| Turn rate | 56/2048 a turn, 112 while closing in |
| Roaming speed | 160 (target `+0x68` = 0xA0) while searching between victims (raw 2: starts at 32, 32 turns, cruise height 768) and on the scripted approach (starts at 56); no other cruising speed exists |
| Closing-in speed | 160, or 200 for a tower occupant, a still person on a door cell, or an angel; doubles on the grab |
| Carry speed | (speed / 2) × 30/32 at the start; target half of that when clear, 0 when blocked |
| Climb rate | appear 8, wander 16, carry 48, hit reaction 64, retire 12 |
| Floor | terrain, or the top of the building/tree on that cell, + 100 (bare terrain + 100 while closing in or carrying); rises 64 a turn |
| Cruise height | 600 (500 retiring) + rand 0..31, re-rolled every 8-23 turns |

No fixed 400/300/250 clearance heights exist. The carry look-ahead bitmap is the walkable quarter map ("Walkable
slope"). Each roar tick (sound 0xDC) also puffs smoke from the mouth.

### Angel of Death flight pose, wing beat and dive [exe]
Answers the user report "wings not moving, no animation, no dive, transitions not working". Everything below is
code-level; the frame rate of the draw loop (and so the wing beat in seconds) is not measured.

**Object numbering.** In a game the exe never loads object bank 0: a level's bank 0 is loaded as bank 2
(`load_objs_1`), and banks 2-7 number the winged death 38 lower than bank 0 (objects.md "Banks 2-7 index"). The
exe's literal ids are bank-2 ids; bank-0 equivalents (what our client loads) in brackets:

| Bank-2 id | Bank 0 | Role |
|---|---|---|
| 62 (0x3E) | 100 | textured "beating" pose: faces drawn, points replaced by the morph (morph record 4) |
| 63-68 | 101-106 | its key frames, wings spread sideways, never drawn with their own faces |
| 69 (0x45) | 107 | textured "gliding" pose (morph record 5) |
| 70-75 | 108-113 | its key frames, wings swept back |
| 74 (0x4A) | 112 | the climb-out freeze frame (one of the glide key frames) |
| 76, 77, 78 | 114, 115, 116 | the three transition frames between the two poses |

All of 100-116 have the same 87 points in the same order; only 100 and 107 carry textured faces. Object 7 (bank-0
"front") is not used by the flying angel.

**Morph records** (`objects/morph0-N.dat`, loaded with the bank, 25 records of 368 bytes): a base object, a key
frame count `n`, a list of `n` key frame objects and `n` step counts. At load the exe rebuilds each record's
segment table from those lists (the segment table stored in the file is ignored, and is stale in banks 2-7) and
marks the base object as morphing (object flag 0x80, object byte 7 = record index):
```text
segment i: from = key[i], to = key[(i + 1) mod n], spans frames start_i .. start_i + steps[i]
           start_0 = 0, start_i = end_(i-1) + 1;  cycle length L = end_(n-1) + 1
```
Records 4 and 5 (the angel): 6 key frames, every step count 1, so L = 12 frames:
`101, ½(101+102), 102, ½(102+103), ..., 106, ½(106+101)` for the beating pose, the same over 108-113 for the glide.

**Drawing a morphing object** (each frame it is drawn):
```text
base = morph[rec].base                       -- faces, textures: always the base object's own
if no one-shot morph is active:              -- the looping cycle
  f = (anim_clock / 4) mod L
  segment s with start_s <= f <= end_s
  for each point p: base.p = key_from.p + (key_to.p - key_from.p) * (f - start_s) / (steps_s + 1)
  remember key_from as "current frame"
else:                                        -- one-shot morph (pose transition, freeze)
  t = min(oneshot_clock / 4, oneshot_steps)
  for each point p: base.p = from.p + (to.p - from.p) * t / oneshot_steps
```
Integer arithmetic, truncating toward zero, on the object's own 16-bit point values. The base object's point
buffer is overwritten in place right before that drawable is transformed (from the per-thing draw dispatcher), so
each angel shows its own frame from its own clock; the original keeps no per-angel copy of the points.

**The animation clock** advances once per drawn frame (`draw_main`, not the game turn; skipped while the game is
paused), for every drawable: the angel's draw class (4) adds 4 to `anim_clock`, i.e. one cycle frame per drawn
frame, and wraps at `4 × L`; a one-shot morph's own clock also gains 4 per frame and stops (holds `to`) once it
reaches `4 × oneshot_steps`. So a full wing beat is 12 drawn frames (1 s at 12 frames per second, faster if the
original draws more often than it simulates: unverified). Setting a new pose restarts the cycle at frame 0 and
cancels any one-shot morph.

**Which pose** (every turn, from the angel's flight step):
```text
beating (62 / bank-0 100) if the angel is not in its death sequence (outer sub-states 7, 8) and
                          (flight mode == "closing in" (3)  or  (hunting and carrying a victim))
gliding (69 / bank-0 107) otherwise (cruise, approach, standoff, climb-out, scripted approach, dying)
```
Gliding is the default: the angel glides while hunting and only beats its wings from the moment it commits to
the grab until it releases its victim.

**Pose transition** (same per-turn call, a 0..5 transition counter on the companion):
```text
request differs from the drawn pose:
  toward beating: counter += 1 up to 5;  toward gliding: counter -= 1 down to 0
  counter not yet at its end before this step:
      one-shot morph from the current cycle frame ("current frame" above) to object 76 + counter / 2
      (bank-0 114, 115, 116), 2 steps (so it lands in 2 drawn frames and holds until the next turn)
  counter already at its end: switch the pose (new base object, new morph record, cycle from frame 0)
```
Toward beating the counter goes 1..5 (frames 114, 115, 115, 116, 116), then the switch on the 6th turn; toward
gliding 4..0 (116, 115, 115, 114, 114), then the switch: 6 turns, 0.5 s, each way. A request reversed half-way
just walks the counter back. Every one-shot step starts again from the same frozen cycle frame, so a transition
reads as the wings snapping through three set positions, not a smooth blend. The angel starts gliding, set at
once with no transition (counter 0).

**Climb-out freeze** (outer sub-state 11, the climb-out: snap to the ground height, then climb 600): sets the
glide pose at once, then a one-shot morph from object 74 to itself (bank-0 112), 1 step: the glide pose frozen on
that key frame, wings still, until the next pose change. It is not a third mesh.

What enters it: only the "statue to AoD" set-piece. Sub-state 11 is reached solely through sub-state 10 (the
state step promotes 10 to 11 on the next turn), and the only code that puts an angel in sub-state 10 is that
set-piece's per-turn effect (class 7 type `0x5b`): it claims a stone head (scenery type 9) and spawns its own
angel directly, without `create_aod`. A cast angel never reaches sub-state 10 or 11: `create_aod` starts it in
sub-state 13, and no hunting, carrying, fighting or ending path writes 10 or 11. So the freeze belongs to the
statue's angel rising out of the head, not to anything a cast angel does; with no statue set-piece in our game
there is nothing to attach it to. (A level places the set-piece as a dormant trigger target and firing clones it:
"The statue angel and its squadron (effect 91)".)

**Tilt.** Pitch and bank are applied when the companion is drawn (see "Angel of Death mechanics"); both move
every turn through the same angle stepper, which is not an easing but a constant rate:
```text
step(angle, target, rate):                       -- angles in 2048 per turn, wrapping
  gap = target - angle, taken the short way round (-1024..1024)
  if |gap| > rate: angle = (angle + sign(gap) × rate) mod 2048
  else:            angle = target                 -- snaps the last part
```
So the three numbers are degrees per turn, not divisors: 1 (0.18° a turn), 45 (7.9°), 56 (9.8°), plus 34 (6°).
```text
pitch target = 0, rate 1          -- closing in, carrying, flight modes 0, 1, 5, 7 (unit flag 0x20), or 0x8000,
                                     or speed already at its target
  otherwise (speed < target speed):
    deficit = 100 if speed <= target speed / 3 else target speed - speed, clamped 0..100
    pitch target = deficit × 455 / 100 (up to 455 = 80°), rate 45
  scripted approach (outer sub-state 9, step 1): pitch target -256 (2048 - 256, -45°, the opposite way to the
    455 above), rate 34: reached in 8 turns
bank target = 0 unless the heading error exceeds 512 (90°):
    then direction × min(341, heading error / 3), rate 56
  0 in the cases where pitch is level, except carrying
  flight mode 4 (carry turn, below), on a turn where its heading changed: direction × 170 (30°), rate 56
direction = +1 if (current heading - wanted heading), the short way round, is >= 0, else -1
heading error = |current heading - wanted heading|, the short way round (0..1024)
```
Consequence of rate 1: pitch comes back to level very slowly. An angel pitched 455 when it starts closing in
(slow, then committing) levels out at 1 a turn - 455 turns, 38 s - so it effectively keeps its slow-flight
pitch through the whole dive and carry. In steady cruise the pitch has already shrunk with the speed deficit
(4 at a deficit of 1) before rate 1 takes over.

**Carry turn (flight mode 4).** When the carry starts, the angel looks 5 cells (2560 units) ahead along its
current heading, cell by cell. The way is clear unless one of those cells holds a building or door (map flags
`0x206`), is off a per-cell map bitmap the ground route search also reads (meaning not traced), or has a
vehicle on it:
```text
clear  -> flight mode 4: keep flying along that heading, target speed halved
blocked -> flight mode 0: target speed 0, no steering, pitch and bank level, the wanted heading turned 180°
           (flag 0x8000, cleared at countdown 7 or when the carry ends)
every carry turn while not blocked: try heading + 22 (victim's id odd) or - 22 (even); if 5 cells ahead along
  it are clear, take it
```
So the carry is a steady curve to one side, about 3.9° a turn (105° over the 28 turns at most), not a zigzag,
with the companion banked 30° into it (rate 56) on every turn the heading moved, and swinging back toward level
on a turn it did not. At countdown 7 it stops, gets a 256-unit kick backward and the wind-up turn starts.

**Scripted approach (outer sub-state 9).** The angel's first live turn goes here instead of straight to the
target scan when neither cheat mode nor a second global flag (meaning not traced) is set:
```text
step 0 (up to 120 turns): fly toward a point 6656 units from the local player's camera focus (along the
  camera's own angle + 180°), at height 2816, target speed 160 (flight mode 6)
  -> step 1 once within 568 on both axes; -> step 2 if 120 turns pass, it is over 12288 away, or the camera moves
step 1 (32 turns, then until within 32 of its target height): drift slowly facing the player's camera (flight
  mode 5, whose own speed rule gives 8, or 48 over a certain vehicle), height about 2816 (+0..31, rerolled every
  8-23 turns); roars on turns 14-22; pitch to -256 at 34 a turn
step 2 (32 turns): turn round (+180°, then ±341 alternating by angel), height 768, speed 32 to 160
  -> sub-state 4 (target scan)
```
It shows itself to the player before it hunts. Flight mode 5 also sets flag 0x20, which is why its pitch target
would otherwise be level; the step-1 rule above overrides it.

**Dive to grab.** When the angel commits to a grab (flight mode 3, "closing in"), every turn:
```text
target position = victim's position
target height   = victim's ground height + victim's standing offset (unit record +0x1C, below)
vertical speed  = |target height − height| / max(1, distance to target / speed)
                  -- so it reaches the victim's height when it reaches the victim
height moves toward the target height by vertical speed, halved when within 2 × that speed of it and halved
  again within 1 × (an ease-in)
floor: height >= bare terrain under the angel + 100 (while closing in or carrying), instead of
       >= top of any building or tree under it + 100 (the rest of the time)
turn rate doubled (0x70 instead of 0x38 per turn)
grab when both |dx| and |dz| < 504 (open target): speed doubled, carry starts
carry: target height = own height + 800, climb at 48 per turn
```
So the original swoops: it beats its wings, descends to about 100 above the victim's ground and grabs there, then
climbs 800 while still beating. The standoff before it (2 turns, flight mode 2) uses the same vertical-speed
formula toward the then-current target height.

The victim's `+0x1C` is how high above the ground it stands, on top of a building; its own `+0x41` height stays
the ground's. It is 0 for a person in the open. A person put into a guard tower stands on the tower's platform:
`+0x1C` = that slot's height from the tower's shape (the same field a firewarrior adds to throw from a tower,
"Firewarrior fire"). A person at a boat hut or balloon hut reads 70 or 116 from the building type table (0 for
every other building type). Grabbing zeroes it (state 40's entry), and walking off clears it. So the angel dives
to the tower top for a guard on a tower and to the ground for anyone else; the floor of 100 above the bare
ground still applies, and the approach before it already flies higher and farther for a tower-housed target
("Angel of Death mechanics").

**Not traced**: whether the renderer interpolates positions between turns (our report: the angel jumps once per
tick); the actual frame rate of the draw loop under the original's own frame pacing; `objects/aniob0-N.dat`, a
second, frame-list animation format (10-byte records: 8 object ids and a frame count, read by draw classes of
animation kind 3) - its shipped records hold zero-terminated 9-byte lists of the angel's ids, which the exe's
10-byte reading turns into frame count 0; it is not the angel's path (draw class 4 uses the morph) and is
otherwise left alone. Also: which way the positive pitch tips the mesh (nose up is assumed; -256 in the scripted
approach is the other way), the second global flag that skips the scripted approach, and the per-cell map bitmap
the carry look-ahead requires (the ground route search reads the same one).

### The statue angel and its squadron (effect 91) [exe]
Traced 2026-12-15, statically (nothing measured live). Effect 91 (class 7, type 0x5B, "statue to AoD") is a level
gift: placed dormant on a winged death totem's cell as a trigger target, it is released when a shaman finishes
praying there. It gives the praying tribe **five** angels with the full spell lifetime. Corrects the earlier
readings that the statue angel never gets `AOD_DURATION`, retires after about 17 turns and never hunts, that raw
sub-state 12 is unreachable from it, and that the init is gated by cheat mode (it is the multiplayer flag).

**Release** (trigger fire loop 0x4FBAB3-0x4FBBCA in 0x4FB270; rev/worship.md "Level triggers: walk-in, timed,
tribe gone, firing and re-arming"):
```text
tribe = trigger driving tribe (+0xA0) if CreatePlayerOwned (+0x71) and it is not 0xFF, else the template's
new = alloc_unit(template class, type, tribe, template pos)     -- runs the type-0x5B init below
copy_unit(new, template)   -- 0x4EDE10: whole record, except new keeps its id, list links, position,
                           --   class_counter (+0x2E) and state (+0x2C), so new.state = 76 from the init
if CreatePlayerOwned and driving tribe != 0xFF: new.tribe = tribe
run_unit_turn(new)         -- 0x4ED700: its first per-turn tick runs at once, on the firing turn
```
Trigger type 5 counts shamans only, so the driving tribe is the tribe whose shaman filled the gauge. The template
itself is assumed to sit in state 0 (never ticks; the loader's flags for an effect target not re-read). Init
(0x479840): with the multiplayer-game flag (0x89C661 bit 0x8) set it deletes itself (no statue angel in
multiplayer); otherwise effect state 76 (0x4C), sub-state 0, "state entered" flag (+0xC bit 0x40000000).

**The effect, state 76, every turn** (0x479890), before its own sub-state step:
```text
angel  = live unit for id +0x74, else +0x74 = 0
statue = live unit for id +0x72, else +0x72 = 0
if no angel:
    if no statue:
        walk the occupants of the effect's own cell for scenery (class 5) type 9 (a prayer head) whose look byte
        +0x97 == 5 (the winged death head); claim it: +0x72 = its id    -- no check of another claim
    spawn point = statue ? (statue x, z, statue height + 600) : the effect's own position
    angel = alloc_unit(1 person, 8 angel of death, effect tribe, spawn point)
    heading = (statue ? statue facing : 0) + 1024          -- half a turn: faces away from the totem's front
    angel facing/heading = heading; angel outer sub-state (+0x2D) = 10; "state entered"; +0x74 = its id
    if no statue: effect sub-state = 4                       -- a lone angel, the effect ends this same turn
if statue: objs0[statue model] byte f1 = 10                 -- write-only, no reader in the exe
if class_counter & 3 == 0: sound 0xC5 on the effect         -- every 4 turns, its whole life
if angel and sub-state in 1..3:
    sub 1: on even class_counter, amplitude +0x6C += 3 (clamped 0..170);
           angel heading = statue facing + 1024 + rand(0..amp-1) - amp/2           -- a widening sway
    sub 2, 3: angel heading += 22 on even class_counter turns, -= 22 on odd ones
```
The angel is re-spawned whenever it is gone: killed while the effect lives, a fresh one appears.

Own sub-states (+0x2D, jump table 0x479CBC):

| Sub | Turns | What happens |
|---|---|---|
| 0 | the firing turn | sway amplitude = 5, then sub 1 |
| 1 | 99 | first turn: the head's drawable becomes draw class 10, object 157 (0x4A66C0(head, 10, 157), its `morph_index` copied to head +0x3B), 3 stages to go (head +0x78 and effect +0x76 = 4, then 3). Every turn: up to 3 faces (class_counter & 3 == 0) or 2 of the current stage shatter into flying debris (0x407860 mode 1, physics randomised, a smoke puff each), see "Shatter" below; a turn that shatters nothing ends the stage; after the 3rd stage, sub 2 |
| 2 | 1 | pause, then sub 3 |
| 3 | 24 (2 s) | on entry: sound 0xB2 once, angel inner step +0xA8 = 4 (start the rise); counts down, then sub 4 |
| 4 | same turn | angel inner step = 2 (end the rise), head +0x7C = 1 (meaning not traced), objs0 f1 = 5, the effect deletes itself |

**Shatter** (0x479B4A, 0x407860 with mode 1; face flag byte facs0 +0x3B):
```text
stage 3 takes the faces with bit 3 clear; stage 2 those with bit 3 set and bit 2 clear;
stage 1 those with bit 2 set and bit 1 clear (in face order)
turn k of a stage (k = 0, 1, ...; effect +0x78): skip the stage's first k faces, shatter the next 2 or 3
the turn with k = the stage's face count shatters nothing: the stage ends
```
The skip grows by one face a turn while 2-3 faces go each turn, so most faces fly off two or three times (a
sliding window, not a partition). A stage of N faces lasts N + 1 turns. Object 157 in banks 2-7 (every level: a
header bank 0 loads bank 2) has 120 faces: 60, 25 and 11 for stages 3, 2, 1 (24 never shatter), so sub 1 lasts
61 + 26 + 12 = **99 turns (8.25 s)**, from the shipped object data.

**No sideways motion while it rises** (0x4DDB30, the angel's flight step, run every turn from state 28's shared
tail 0x4DD482): flight mode 7 (the climb-out) skips the speed ramp and the move entirely, so only the climb code
changes the angel's height. In the cruise and the squadron launch (flight mode 1) the speed `+0x5F`, zeroed at the
promotion, ramps toward the target speed `+0x68`. Correction (2026-12-23): an earlier pass inferred that target to
be 0 (no writer found), but the flight step itself writes it in flight modes 1 and 5 (`0x4DDC0B`): 48, or 8 when
`0x466630` (a walk of the angel's cell's object chain for a building whose type has flag bit 0 at `0x5A794D`,
gated by the global `0x89BC82`; not traced further) finds none; it is read at the step's start, so it applies
the next turn. So the leader turns (the sway, the 512 turn) and may drift forward at up to 48 a turn rather than
stay over the head (unverified live). The wingmen's sideways slides are the explicit 116-a-turn position steps
above.

**The angel** is a real, fully initialised one: `alloc_unit` runs `init_unit_class` (0x4ED580; the one-shot skip
flag 0x89CE37 is not set here), so type 8's init plays sound 0xD8 and `init_person` puts it in person state 28,
whose enter hook (0x4D2E3B) sets outer sub-state 0, kills +0xB2 = 0 and duration +0x97 = `AOD_DURATION` (2500).
The statue code then overwrites its facing and sets outer sub-state 10. It hunts and ends like a cast angel ("Angel
of Death: end, kills, rivals, buildings and flight constants"), but never does the cast angel's appear (raw 1) or
scripted approach (raw 9). Its outer sub-states (raw +0x2D; the switch at 0x4DBBC3 indexes raw - 1, so Ghidra's
`caseD_a` is raw 11 and `caseD_b` raw 12):
```text
raw 10  prologue (0x4DBA54) promotes 0, 10 and 13 by one on the angel's next tick (speed zeroed)
raw 11  climb-out (0x4DCCBE), on entry: height = ground under it + 600 (also height target +0x6A),
        inner +0xA8 = 5, flight mode +0x67 = 7, glide pose frozen on key frame 112 ("Climb-out freeze" above)
  inner 5: hold, no handler                                   -- while the totem shatters
  inner 4 (set by the effect's sub 3): companion = glide body (draw class 4, object 69), height += 64 at once,
           climb speed +0x99 = 32, then inner 3
  inner 3: climb speed /= 4 a turn (at least 4), height += speed  -- 8 then 4 a turn for the effect's 24 turns
  inner 2 (set by the effect's sub 4): inner 1
  inner 1: on entry flight mode 1, cruise height +0x83 = 600, climb 4; 18 turns, then raw 12
raw 12  squadron launch (0x4DCE7D), this angel the leader:
        entry: formation slot +0x7C = 1, flight mode 1, cruise 600, clears global 0x89D17C bit 0x80
  inner 0: 16 turns
  inner 1: create_aod(self, 2), create_aod(self, 3): two wingmen; 8 turns
  inner 2: each turn slots 2 and 3 slide 116 sideways (slot 2 toward its heading - 512, slot 3 + 512); 8 turns
  inner 3: 16 turns
  inner 4: slot 2 spawns slot 4, slot 3 spawns slot 5 (create_aod(parent, slot)); 8 turns
  inner 5: slots 4 and 5 slide 116 a turn sideways the same way; 8 turns
  inner 6: 16 turns; with 8 left, slots 2-5 go to raw 17; at 0, leader heading += 512, raw 4 (the hunt)
raw 17  escort release (0x4DD2C5): waits slot x 16 turns (32/48/64/80), then a random heading and raw 4
```
`create_aod` (0x4DD700) allocates an angel of the same tribe at the parent's position (sound 0xD8 from its init),
copies the **parent's whole record** onto it (0x4EDE10: a wingman carries its parent's remaining duration and kill
count), sets its slot +0x7C and raw 13 (promoted to 14, which has no handler: the wingman hovers until raw 17), and
runs state 28 once at once; its ground-shadow companion is copied from the parent's too.

**Timeline** at 12 turns a second, from the firing turn T (estimate, not measured):
- T: the angel of the praying tribe appears 600 above the head facing away (sound 0xD8) and hovers, swaying more
  and more widely; sound 0xC5 every 4 turns.
- Sub 1: the totem breaks up in 3 stages, 2-3 pieces a turn, 99 turns (8.25 s).
- One turn's pause, then sound 0xB2 and 24 turns (2 s) of the angel rising slowly out of the head.
- The effect ends. The angel cruises 18 turns (1.5 s), then over 72 turns (6 s) calls up its squadron: 2 wingmen,
  32 turns later 2 more, each pair spreading sideways into a V.
- The leader starts hunting 72 turns after the launch began; wingmen 2-5 follow 24, 40, 56 and 72 turns after it.
- From then on: five ordinary hunting angels of the praying tribe.

**Not traced**: what draw class 10 renders and whether
object 157 is the winged death head's breakable twin; the head's +0x7C = 1, and how the head's own sink (when the
firing used up the trigger, rev/worship.md "Worship: totem re-arm, head damage, gift effects, cinematic, prison")
overlaps the shatter; whether the new angel first ticks on the firing turn or the next (list order).
