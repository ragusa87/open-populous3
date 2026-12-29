# Fire spells: volcano, firestorm, lightning, blast

Part of the original engine analysis ([index](README.md)).

### Volcano rocks [exe]
Purely decorative: the volcano's per-turn function (0x50E060) makes one scenery 13 ("rock", `create_unit(5, 13)`
0x4ED8A0, at 0x50E34B) per turn on volcano turns 105-130 (26 in all). No level places one; the volcano is their
only creator.

`process_volcano`'s own local counter `ebp` (used by this, the fireball windows below, and the turn-110 strike
above) is `160 - (turns left on the effect's own countdown, +0x6C)`: confirmed this session by converting its
windows to absolute cast-turns and matching the figures already on record from elsewhere - `ebp` in `[0x19,0x32]`
(25-50) + 80 reproduces this section's own "105-130", and `ebp == 0x1E` (30) + 80 reproduces "turn 110" above, so
`ebp + 80` is turns since cast (the 80-turn offset itself - most likely the rumbling phase ending before this
handler starts counting - is inferred from the match, not read directly off an init). The fireballs below spawn
on `ebp` in `[0x23,0x46]` (35-70), i.e. cast-turns 115-150, not the same window as these rocks (they overlap but
are not identical - correcting this session's own earlier note that treated all three as one shared window).
- Placement: a random angle (`rand & 0x7FF`) and distance `(rand & 0x1FF) × 2 + 0x600` (1536-2558 units, 3-5 cells:
  the cone's outer slope) from the centre, then a random point in that cell (scenery init 0x4A5EF0, model 13 at
  0x4A604A), at the crater's height when cast.
- Motion: no initial velocity. State 7 (0x4A650C) runs the generic mover 0x4E7A80 with movement profile 11 (speed 4,
  caps 192 / 512, gravity 32, ground friction 8, 72 on terrain flags 0x3E): it falls, and slides downhill while the
  slope (0x44F750, max − min height of its triangle) is above 24; blocking cells (flags 0x80200) push it out and
  reflect it. No bounce, no damage, no sound, no effect spawned, no terrain change (0x517F10 in the collision
  helper not checked).
- Stop: not sliding, its speed is scaled by 22/32 per turn; at 2 or below it goes to state 1 with 128 turns to
  live (0x4A6F40), then is deleted (0x4A6E20 → 0x4EDCF0), about 10.7 s at rest. "Ground moved" in state 1 (0x4A80B0)
  sends it sliding again.
- Drawn: a camera-facing sprite of `hfx0-0.dat` (sprite table `[0x59DF14]`, draw type 0 of the table 0x5A6AF8, draw
  kind 1 at 0x46895E), bottom-centred on its position, no rotation, opaque: frame `346 + ((x >> 6) + (z >> 6)) & 3`
  (scenery flag 0x20), so it seems to roll, changing every 1/8 cell. Its ground shadow is hfx 22 (draw kind 15,
  0x46ACF6). Which palette the game uses for hfx in a level is open.
- Related: "volcano explosions" 7/0x23 is deleted at init (0x509EE9). "Rock debris" 7/0x33 (init 0x5137C0) is not a
  rock but a 20-turn dust burst at ground − 112 (alpha sprites hfx 1160-1179, draw type 0x25, 20
  frames, animator 0x4EE7B0), made by the rising reincarnation pillars. "Rock explosion" 7/0x3F (init 0x50A278) is the
  16-turn fire blast where a big volcano fireball 8/8 lands (alpha hfx 1194-1209, sound 0xB2); small 8/7 ones make
  7/0x3E instead.

### Volcano fireballs [exe]
The small (8/7) and big (8/8) fireballs spawned by 0x50E461/0x50E47F (above) share one init function (0x4BC500,
both types' slot in `init_unit_type_8`'s table) and one per-turn function (0x4BC660, state 7, a state neither
Blast's nor Firestorm's own fireball shot - 8/4, state 4, 0x4BB440 - ever enters): the two sizes fly identically
and differ only in which effects they spawn.
```text
init (0x4BC500), both sizes alike:
  state = 7; draw class 29 (a single camera-facing sprite, same class the shot 8/6 ball uses), sprite = hfx 1120
    for type 7 (small - the SAME ball sprite as the firewarrior's own bolt, "The shot 8/6"), hfx 1248 for type 8
    (big) - the only difference at this stage
  launch kick, same formula both sizes: horizontal speed 96-223 (random), random direction (0-2047), vertical
    speed 256-383 (random) - sets off at a random angle and strength from the crater, not aimed; sound 0xBC

per turn (0x4BC660), while flying:
  height -= 32 (gravity, same as elsewhere); land once height <= ground
  every turn, 4 trailing puffs along the path travelled since last turn (interpolated):
    type 7 (small): effect 7/0x03, the plain grey smoke puff (hfx 314-321, 4-turn life - "The shot 8/6",
      the SAME puff the firewarrior's own bolt trails)
    type 8 (big): effect 7/0x42, the "smoke cloud" (hfx 1224-1239, a cream puff growing for 8 frames then
      fading for 8); the 4 per-turn instances start at frames +0, +4, +8, +12 (1224, 1228, 1232, 1236) and
      their life is set to 0, so each is removed on its first turn - a trail that looks older further back,
      redrawn every turn, rather than long-lived puffs; plus the "hot" render flag

on landing, both sizes alike:
  effect 7/0x05 (Burn cell) at the impact cell
  one more trail puff at the impact point (7/0x03 small; 7/0x42 big, keeping its default 16-turn life: the
    whole 1224-1239 puff, 1.33 s)
  a simple blast (0x50B6F0, the same 140/98 magic constants as "Blast push and flight" - size-independent)
  the size-specific burst: 7/0x3E small, 7/0x3F big (16-turn fire blast, alpha hfx 1194-1209, sound 0xB2 -
    "Volcano rocks" above)
  the shot deletes itself (0x4EDCF0) the following turn
```
So **the big fireball is not a scaled-up small one in flight or physics** - same arc, same random launch kick,
same gravity, same 4-puffs-a-turn cadence - it only renders bigger: a different ball sprite (hfx 1248 vs 1120),
a distinct trail effect (7/0x42, the cream "smoke cloud" frames 1224-1239, shown at four ages per turn)
instead of the shared 4-turn smoke puff, a full 16-turn smoke cloud where it lands, and the already-documented
bigger impact burst (7/0x3F vs 7/0x3E). The trail's one-turn life is read from the code, not yet seen live.

Where they come from and how far they go [exe] (the landing point is never chosen - no area, no distance cap):
```text
each turn of the fireball window (cast turns 115-150, 36 turns):
  launch point = the volcano's own position (and height) moved 0-254 units in a random direction
  roll 0-7:  0-1 (1/4): a burst of 0-7 small fireballs (random count), all from that launch point
             2-3 (1/4): one big fireball, 100 units higher
             4-7 (1/2): none
each fireball, from its own random launch kick (above):
  every turn: vertical speed -= 32; position += velocity (horizontal speed never changes: no drag)
  lands the first turn its height is at or below the ground under it - wherever that is
```
- Counts are random per cast: about 31 small and 9 big on average (an estimate from the rolls above), not a fixed
  number; the older "about 22 small and 6 big" figure was never traced.
- Range (estimate, flat ground at launch height): 15-23 turns in the air, 2.8 to 10 cells from the launch point
  (1440 units for the slowest, 5129 for the fastest kick), uniformly random direction - a wide ring around the
  crater, not a filled square. Real terrain changes it: ground higher than the launch point (the rising cone, its
  rim up to 1024 at 2.5 cells) catches the slower ones early, lower ground (a valley, the sea) lets them fly further.
  Nothing stops a fireball in the air: it flies until it meets the ground.

### Volcano lava flow [exe]
Effect type 34 ("lava flow", state 33, init 0x512A00, per turn 0x512A60) is spawned once when the cone finishes
rising. It is a downhill-following spread, not a disc interpolated between two radii:
```text
init: radius (+0x74) = 3 internal units (1.5 cells), growth timer (+0x70) = 192, accumulator (+0x76) = 0

growing (state_2 = 0), every turn, no rhythm gate:
  scan a (2×radius+1)² window of cells around the cast point
  for each cell with blend > 0xC4 (196, "mature"):
    d = that cell's precomputed downhill direction (map-cell +0xE high nibble, 0 flat, 1-8 the 8 compass dirs)
    flat (d = 0): deepen the cell itself, height += 10 (no spread)
    sloped: push lava one cell in direction d: source height -= 2, target blend += 32, target height += 4,
      both flagged lava + damaged ground; radius grows to cover the farthest point actually reached
    accumulator += 16 per spread step, -= 8 per flat (no-spread) step
  ends (→ state_2 = 1) when the timer hits 0 (192 turns, 16.0 s) OR the accumulator exceeds 0x20000 (131072),
    whichever first - a volcano spreading fast downhill can finish under 16 s; flat ground around the cone
    hits the 16 s cap instead
fading (state_2 = 1), 16 turns (1.3 s): blend -= 8/turn only, no more spread, no more burning
finished: the whole reached footprint becomes an ordinary building-ash scorch record (scorch_add, kind 2
  rectangle, the same 6000-turn hold + 288-turn fade as a destroyed building's ashes - "Building ashes"),
  then the effect frees itself

every turn a cell's blend > 0x9F (159): notify_area(mode 3 = ground-moved + set-on-fire, 0x44F2F0) - the
  caster's own shaman is exempt from the fire bit; every other unit of any tribe (including the caster's own
  people) is set on fire (state 31) every turn it stays on a hot cell; no shield check found in this function
```
Total life: up to 208 turns (~17.3 s) from the cast's end to becoming permanent ash. **It never kills outright**:
only the state-31 fire/evacuation mechanic (already implemented) does. "Lava square" (effect state 38, init
0x5134C0, per turn 0x513570, used e.g. by Earthquake's own fissure) is the same flag/burn mechanics on a single,
static cell: no spreading, blend decays −2/turn below its 0xC4 starting value, self-destructs once it drops
below 0x7F, same per-turn fire-only notify while blend > 0x9F.

The rendered "glowing, linked blobs" look (confirmed this session, see "Building ashes" "Drawn" for the mechanism
in full) is this same blend byte, nothing lava-specific: each cell's +0xA feeds straight into the landscape's
ordinary per-corner colour interpolation, so a hot cell peaks at its own corners and fades toward cold
neighbours (reading as a soft round-ish glow) while two adjacent hot cells keep a bright, undipped shared edge
(reading as linked) - and the brighten-then-fade over a cell's life is +0xA itself rising to 0xFF then cooling
back to 0x7F exactly as traced above, not a separate animation.

**The downhill-direction field is frozen at height-change time, not read live, and is a general terrain
property shared by the whole engine, not computed for lava** (confirmed this session): lava's own spread
(0x512A60) only ever reads map-cell +0xE; it never writes it. The write lives in `level_land_processing_2`
(0x44DF40), the same function that recomputes the blend byte above, reached through `land_level_processing_1`
(0x44DDF0, "recompute the landscape after a height change" - lava's own call to it, right after each spread step,
is what keeps the field current around a growing flow). 0x44DF40 is called from about 32 sites exe-wide having
nothing to do with lava - ordinary terrain-shaping (`landscape_move_2` 0x4043CB, `set_level_height_100` 0x49838F),
level load (`load_level2` 0x484C29), and other effects (firecloud 0x50C618) - so every cell's direction nibble
exists independently of lava and can go briefly stale exactly as our own code worried: it is whatever it was set
to the last time *any* height edit touched that cell or (for untouched cells) at level load, not recomputed every
turn.
```text
for the cell and its 8 neighbours, compass order N, E, S, W, NE, SE, SW, NW (the engine's standard ±2-unit
  3x3 walk, same one the blend recompute above uses):
    start: minimum = the cell's own height, direction = 0 (flat)
    for each of the 8 neighbours in that fixed order:
      if neighbour height < minimum: minimum = neighbour height, direction = that neighbour's number (1-8)
  store: cell +0xE = (cell +0xE & 0xF) | (direction << 4)        # low nibble (another, untraced field) kept
```
No slope-magnitude threshold exists: a neighbour even 1 unit lower than the running minimum wins, so "flat"
means only "no neighbour is strictly lower", not "the terrain here is actually level". Ties are broken purely by
scan order, never randomly: the cell's own height beats every neighbour (a tie keeps "flat"), and among
neighbours of equal height the fixed order above wins - N beats E beats S beats W beats NE beats SE beats SW
beats NW. (A defensive `clamp(direction, ..., 15)` in the same code is never reached: only 9 candidates are ever
compared, so the result is always 0-8.)

Open: **A magical shield does not block catching fire**, now confirmed on both ends: no shield check (+0x14 bit
0x8000) in `notify_area` (0x44F2F0, where the fire flag is set) nor in the person's own life step (0x4D43A0,
where it is consumed into state 31 - "Components"). Still open: the volcano controller's own rock/fireball spawn
windows (0x50E34B/0x50E461/0x50E47F, counted against a local per-function turn counter not yet reconciled with
the absolute cast turn, the fireball window and counts are now settled in "Volcano fireballs"; the rock window
"turns 105-130" is not yet cross-checked against this session's `[40,160]` window); an extra, unnamed effect (type 0x40, state 51) spawned both
probabilistically by the lava's own spread (~1/128 per hot cell per turn) and deterministically by the volcano
controller - role not traced.

### Earthquake lava flows [exe]
Traced 2026-12-08. The fissure is a 2 x 10-cell strip, its orientation from the effect's +0x74 (0-3):
```text
for each strip cell:
    open sea: skip
    lava square 7/0x28
    rng odd: no flow; any coast shape: no flow
    the cell is one of the 2 ends of one long edge of the strip: lava flow 7/0x22 with growth timer / 8
```
So 0, 1 or 2 flows, each on a 50 % roll at an all-land end cell, each growing for **24 turns** (not 192), then the
volcano flow's 16-turn fade.

**Which of the 4 ways** (traced 2026-12-23, init `0x50D910`, per turn `0x50D9A0`): a plain random roll, `rand & 3`
from the game's random number generator when the earthquake effect is created (`+0x74`); nothing about the
terrain, the caster or the camera enters it. The same value picks the half of the sink and the fissure, relative
to the cast cell `c` (offsets in cells along the map's x and z axes):
```text
way  sunk half (also within 8 cells of c)   fissure strip (lava squares)   flow ends (cell pair)
0    z in -10..-1, x in -10..9               x -5..4, z -1..0               (-5, 0), (4, 0)
1    x in 0..9,   z in -10..9                x -1..0, z -5..4               (0, -5), (0, 4)
2    z in 0..9,   x in -10..9                x -5..4, z -1..0               (-5, -1), (4, -1)
3    x in -10..-1, z in -10..9               x -1..0, z -5..4               (-1, -5), (-1, 4)
```
So the fissure always lies along the straight edge (diameter) of the sunk half-disc, centred on the cast cell;
its flows start from the long edge on the unsunk side for ways 0 and 2 and on the sunk side for ways 1 and 3.

**Flow directions after a height edit**: every height change queues the cells of a square around it for the
landscape recompute (`land_level_processing_1` 0x44DDF0, `(2r + 1)²` cells, `r` by the caller: 3 for a lava
spread step, 6 for Flatten, 10 for the earthquake's sink), and the queue is processed once a turn by the main loop
(`0x4EC9F5`, or as soon as 1024 cells are queued). That recompute rewrites each queued cell's downhill direction
("Volcano lava flow" above), so the cells around an edit have fresh directions from the next turn on; only a cell
whose 3 × 3 neighbourhood was never touched keeps its load-time direction, which is still correct for it.

### Firestorm fireballs [exe]
Per-turn (state 23, per-turn 0x511640 - Ghidra's own name `process_firestorm` is correct here; init pushes
state 23 then loads `FIRESTORM_DURATION` straight from its named address into the duration counter +0x6C, a
direct constant reference, not a coincidental immediate):
```text
every turn: duration -= 1; 0 -> end (0x4EDCF0)
sub-state (+0x2D): 0 -> += 1, return (one turn of nothing right after the cast); 1 -> continue
only when (duration & 3) == 0 (one call in four - this traces, not just infers, "about 55 over 220 turns"):
  two PRNG draws (0x89D178, "x = ror(x*0x9E3D+0x24DF,13)"), each reduced mod 0xC00 (3072) and recentred by
    -0x600 (-1536): an offset up to +-1536 units (+-3 cells) on each axis from the effect's own position - a
    random point in a 6x6-cell square, matching "Per spell" above
  create_unit(class 8, type 4, tribe, point) - the fireball shot ("Fireball shots" in Components); sound 0xB3
  the new shot: speed (+0x5F) = 250, start position (+0x70/+0x74) = the jittered point, aim height (+0x76/+0x7A)
    = ground height there (0x44E940) minus 20 (so the homing check below lands it slightly into the ground);
    flags +0x6E: bit 0 cleared, bit 1 set (the self-attached flame below; NOT the impact smoke burst - see
    "Drawn"); impact spec +0x7C/+0x7D/+0x7E = 7/0x1C/4 and params +0x80/+0x82/+0x84/+0x86 = 80/8/32/0 - what
    effect the shot creates on arrival, read by 0x4BB290 ("Fireball impact" below) - corrects an earlier draft
    of this row, which called these four bytes "movement-arc fields": they were never read as a trajectory, only
    by the impact dispatcher
```
Drawn (the fireball shot itself, 0x4BB440, shared with Blast's own fireball shot - "Fireball shots" in
Components): a dynamic ground light under it while it flies (`sunlight_update_unit_landscape` 0x4010B0, the
same mechanism the firewarrior's own bolt carries, "Drawn" under "The shot 8/6" above); up to 4 trailing
effect 7/0x0A instances, one spawned per turn of flight (clamped 0-4, unconditional) - traced this session
(0x50C410): **hfx 1120, draw class 29, the EXACT SAME sprite the fireball's own glowing ball uses** (confirmed
by eye elsewhere in this doc as "a 16x16 white-yellow fireball") - not a separate dim ember sprite, a trail of
small bright fireball-coloured sprites left behind every turn; not the plain grey smoke puff (7/3) the
firewarrior's bolt leaves; and a self-attached effect 7/0x4F
riding the shot itself (a flame/glow, its sprite cached into the shot's own +0x94) when the shot's flags (+0x6E
bit 1) ask for it - true for Firestorm's own shot, confirmed above. A second, separate burst of 4 randomly
jittered plain smoke puffs (7/3) scattered right at the landing point exists in this same function, gated by
+0x6E bit 0 - **Firestorm's own shot has that bit cleared, so it does not get this burst** (corrects "Fireball
shots" in Components, which describes "smoke" as shared by both Blast and Firestorm; whether Blast's own shot
sets bit 0 was not checked this session).

### Fireball impact (Firestorm, Blast) [exe]
On arrival (0x4BB440's own sub-state 2), before the shot deletes itself next turn: 0x4BB290 reads the shot's own
+0x7C/+0x7D/+0x7E (class, type, "has extra params" flag) and, when that flag is set, first copies +0x80/+0x82/
+0x84/+0x86 into the shared creation-parameter queue (0x892443, already known from `init_unit_type_11`'s own
cast-cost parameter) - then `create_unit(class, type, tribe, pos)`, i.e. **the shot does not hardcode what
happens on impact: the caster's own cast code configures it per spell**. For Firestorm (type 0x1C, init 0x511800):
```text
read the impact cell's terrain-type nibble (map-cell +0xC) and look up table 0x5AA328 (14 bytes/record, the
  same coastal-shape table "Wildmen" uses) bit 0x2 - water:
  water: create_unit(7, 0x2B, tribe, pos) - an unnamed splash/hiss effect (state 40, draw class 32, hfx 1152,
    sound 0x55); not traced further
  land: push params [1, 0, 32, 0] to the queue, then create_unit(5, 0xA, tribe, pos) - a ground-fire SCENERY
    object (the exact same object Lightning's own strike creates, "Lightning" in Components - the Components
    table's own "7/0x0A" for that case is a typo for "5/0xA", this class/type), then 0x4A8C60(fire, 0x16) to
    set its own burn-length countdown - **now fully decoded, "Ground fire, ignited trees, and a burning
    building's flame" below: 22 turns (~1.83s)** - and sound 0xB6
  either way: create_unit(7, 1, tribe, pos) - a "simple blast" effect, its own fields set directly rather than
    through its usual init: radius (+0x6C) = 5 cells (1280 units, matching R in "Blast push and flight") and the
    same push constants 140/98 from that section - this is the "fireball's own simple-blast-that-panics" already
    named in "Per spell" and spells.md, now pinned to exact numbers
  either way, regardless of the branch above: if the impact cell holds a building, 0x408CB0(building, tribe) -
    the SAME call Lightning's own strike uses to set a building burning (occupants out 8 turns later)
```
**No terrain height or blend write happens anywhere in this chain** - the only read of the terrain is the
water/land check above. "The ground is altered" is, concretely, a scenery object placed on top of it (the
ground-fire) plus whatever that building call or the blast's own push/damage do to what's standing there; the
landscape's own heightmap and blend are untouched by Firestorm, unlike Volcano/Earthquake/lava or the land-change
spells. 0x50CCD0 (called at the very start of the impact effect's own init, before the water check, to read the
queue back into local fields) looked like a shared "spawn N debris fragments from queued params" helper common
to several effects - not followed further, since it only affects a debris burst, not terrain.

This session also decoded `hfx0-0.dat` locally to check sprites.md's "by eye, unconfirmed" notes against the
real art (`pal0-0.dat` is 4 bytes/entry - R, G, B, flag - not 3; decoding it as 3 misreads every colour past
the first few, the pitfall that first made these look wrong):
- hfx 1120-1123 (the "shot" sprite already cited under "The shot 8/6") is now confirmed by eye: a small round
  bright ball, shrinking through 1124-1127 down to a single pixel - the flying fireball itself, not a ground
  patch;
- hfx 90-93 is confirmed by eye: a standing, opaque 4-frame upward flame lick - this is the ground-fire scenery
  object's own sprite (class 5 type 0xA, "Fireball impact" above), not a separate "short fire" effect;
- hfx ~1180-1210 are confirmed by eye as a growing/fading smoke cloud then a separate explosion burst - an
  impact effect, distinct from the flying ball.

Net: the authentic look is dozens of small bright balls, each with its own light, ember trail and self-flame,
falling one at a time to scattered points across a several-cell square over about 18 s, each landing in a
brief burst and leaving a small standing flame behind - never a single persistent ground-fire patch. Impact on
our specs: if our own view renders firestorm as one static fire effect instead of a stream of individually
falling, lit, trailed fireball objects, that view (not the already-correct scheduling in `firestorm`/
`EffectKind::Firestorm`, spells.md) is where the "rain of fire" look is missing.

### Lightning, from cast to corpse [exe, measured]
Measured live on level 1 (pop3-rev `docs/cheat.md` "Level 1 from save \"3\"" and "runs 4-6", six casts, logs
`mesurements/lightning_level1*.log`), the rules read from the strike code afterwards.
```text
cast   : the spell shot (8/1) leaves the shaman; a line of 7/0x04 sparks is laid shaman → target
         (about 70 units apart, 20 a turn, 4 turns); the target POINT is stored in the shot and handed on
         Lightning only (shot creation 0x4C21E0, spell type 3): the shot's destination is raised by 1024 and
         pulled back 1536 units (3 cells) towards the caster; the real target goes to +0x57 of the shot and of
         the spell. Each arrival spawns its payload at the destination with the shot's +0x57 copied (0x4BB290)
turn 0 : lightning bolt 7/0x11 at that destination: ground + 1024 there (0x511EF0), 3 cells short of the
         target on the caster's side (measured 1536 in run 3); a cast on a person homes on it, so the bolt
         stood on the person (run 1)
         every person of the TARGET point's cell (not the bolt's), in the cell's list order, at most
         LIGHTNING_NUM_KILLS + 1, except the caster's own shaman, angels of death, +0x14 bits 0x20000/0x8000:
           life = 0, kill credited to the caster, previous state kept in +0x7D, person state 44, +0xC 0x100000
turn 1 : strike 7/0x1E + flash 7/0x20 (state 36) at the bolt; then, at the TARGET point:
           a building on its cell → set burning (0x408CB0); else burn the cell's flammable trees;
           if no tree burnt → ground fire 5/0x0A (24 turns); always a simple blast 7/0x01:
           radius 5 cells (1280), push 140, up 98, 3 turns, no panic flag (see "Blast push and flight")
         8 strands 7/0x2A (state 39) from the strike down to the target, 128 apart in height, for 3 turns
person state 44, one sub-state a turn (0x4D3A80):
  sub 2  : carbonized pose (per-type table 0x5A6F36), shown for that one turn: brave, warrior, preacher, spy,
           firewarrior VSTART 97; wildman VSTART 1 (standing); shaman object 0x1A = VSTART 77, her walk, so
           not carbonized. VSTART 98 sits in the angel's column, and an angel is never struck: never shown
           (corrected 2026-12-29: the row was read one type off)
  sub 3+ : nothing of its own; the companion blast throws the body like any blasted person (BLOWN,
           VSTART 19 tumbling). The blast's +0x7D flag gives every tribe person it pushes a trail counter
           +0xA4 = 16 + rand(0..15) (0x50BA89): a smoke 7/3 every turn and, while the counter is above 8, an
           ember 7/0x0A (hfx 1120, the fireball's glow) - "trail_effect_tick", "Blast push and flight"
  sub 18 : clear +0xC 0x100000, state 3 (death) - always: nobody survives state 44
state 44 skips the per-turn life step (state flags 0x5A6F79 bit 0x1), so no healing and no drowning
check: a body landing in the sea does not enter person state 2
```
Measured (6 braves in one cell each time, no shield):
- Shot to bolt 4 turns (9.6 cells); bolt to death exactly 17 turns (1.4 s); the body is removed the turn after
  and a corpse controller 10/0x0C (state 12) takes its place.
- Flight: the 3 blast turns add up ("Blast push and flight"): horizontal 190 a turn per axis at the cap, −2 a
  turn; vertical +88..+132 at first, −32 a turn; peaks 1100-1980 over ground at 345, i.e. thrown 2-6 cells.
  Life goes negative while flying (−100 … −300) and a landing costs 700 more for some, irrelevant since the death
  is on the clock. A body still airborne at sub 18 dies in the air (1 in 6 each time) and keeps falling as a
  corpse.
- Landing in water: velocity damped to about 30 % then 0, BLOWN cleared, ordinary standing/walk object; no
  drowning, no splash. No landing on dry ground was seen (both group casts threw everyone into the sea).
- Corpse: died in water → 12/3 at once, 12/4 (the spirit rises, h 1280) 31 turns later, gone at +332 (27.7 s);
  died in the air or on land → 12/0, 12/1 at +3, 12/2 on the ground at +131, 12/3, 12/4 at +166, gone at +467.
- Direction (six casts, runs 1-6): **straight away from the target point on both axes**, as "Blast push and
  flight" (e.g. target north of a group: all thrown south; target on its west edge: all thrown east). A body
  thrown into a building's side bounces: red's large hut stopped everyone thrown north at its footprint edge on
  the next turn and reversed their z velocity. The first runs read as "always towards −z" because of that hut.
  The collision (0x4E9BE0, called by the blown-mode physics with bounce on) has no height test:
```text
new position's cell has flags 0x80200 (0x200 = building) and the unit is not exempt (0x517F10, for +0x10 bits
0x10007 on a 0x200 cell, rev/people.md "Route planning and following"):
    step the position back 8 units against the velocity's sign on x and on z, until the cell is free
    bounce: if the cell column (x) changed between the blocked and the freed point, vel.x = −vel.x,
            else vel.z = −vel.z (speed kept; drag/gravity as usual afterwards)
```
  So a building is an infinitely tall wall for anything thrown (the run-6 body that rose over 1000 stayed in
  front of it too).
- Landing on dry ground (struck body): it slides about 3 turns with its speed damped (158 → 57) then lies still
  until its death turn. Thrown 5-6 cells inland, most died still in the air and fell on as corpses.
- Neighbours (alive, outside the target cell but within the blast's 5 cells) are thrown the same way, as Blast
  victims (person state 19, then 17), 100 damage on each of the 3 blast turns; landing in the sea drowns them
  (state 2, dead 16 turns later), a hard landing (700) killed 4 of 12, the other 3 on land stood up again.
  Lightning therefore kills well beyond its cell in practice.
- No terrain height changes. One smoke puff from the ground fire every ~10 turns.

**The look** [exe] (read 2026-12-29):
```text
sparks : one 7/0x04 each 70 units of the shot's flight, x and z each off by -7..+8; the line ends at the BOLT's
         start (the shot's destination, within 108 units per axis), not at the target
         a spark does not fall: it has no speed and no gravity, it hangs where it was laid
         hfx 322-325 for 4 turns, then 326-329 for 3 turns, gone; one sprite per drawn frame, looping, each
         spark starting on one of the 4 at its birth
flash  : hfx 1361-1368 at the bolt's start, 8 turns
strands: every one of the 3 turns a new chain of 9 points, i = 0..8:
           on the straight line from the bolt to the target, i / 8 of the way horizontally,
           height = ground under the bolt + 1024 - 128 i
           moved aside by exactly 200 - 25 i units at a random angle (all 2048), so less and less downwards;
           point 0 is put back on the bolt itself, point 8 has no offset: both ends are fixed
         8 lines join them: white, alpha 200, 8 px wide
forks  : at the upper end of EACH strand, redrawn at random on every drawn frame, screen pixels:
           fork(size 100, alpha 128): n = size / 2; length = n + rand % n; side = left or right, once per fork
             alpha = alpha x 7 / 8
             (length + 11) / 12 lines, each 12 px down and 0..11 px to that side, white, 4 px wide
             after each line, 1 chance in 4 of a fork(n, alpha) starting there; none from size 4 down
```
So there is no burst of sparks at the bolt's start: what flickers there, and all down the bolt, are the forks.
- On a building (run 2, the cursor over red's warrior hut): bolt inside the footprint, hut burning (state 4) at
  once with 6 ground fires 5/0x0A within 1-1.5 cells of its centre; nobody killed (people inside are not in the
  cell list); stage 4 → 3 (−100 wood, a wood stock 9/1 with 700 appears) at +47 turns; back to state 1 (needs
  wood, construction look) at +126 ("Burning building" above). On screen the roof burns down to the frame.
- Red's answer to both strikes: its housed people came out after 18 turns and gathered round its shaman, in
  front of the warrior hut; no counter-attack.
- Range: 12 cells from the caster was refused (she walked 3 cells closer first), 9.6 was fine.

### Ground fire, ignited trees, and a burning building's flame [exe]
One shared scenery object (class 5, type 0xA "fire" - `docs/unit_types`; a standing, opaque 4-frame upward
flame lick, hfx 90-93, confirmed by eye above) is the SOLE visible carrier of flame, ground smoke and embers in
every fire context in the game - a bare-ground patch (Lightning's or Firestorm's own impact, "Lightning" in
Components, "Fireball impact" above), a newly-ignited tree/plant, and a burning building alike. It is entered
three ways: created directly for a bare-ground strike; spawned once, on its very first tick, by a flammable
scenery object (tree/plant) that has just caught fire (scenery state 5, entered through the shared "ignite"
trigger - `docs/scenery_states.csv`), at that object's own position; or spawned by a building entering its
own burning state (state 4, "Burning building" above), one per fire point of its shape (corrected 2026-12-23,
"A burning building's fire points" below; not one at its door). Neither the
tree's own mesh nor the building's own mesh changes pose or texture while burning - the whole visible fire is
this one companion object, placed once and otherwise independent of what it is burning.

Its burn length is armed by one shared helper (`fn(thing, ticks)`, see Reference `0x4A8C60`), which writes the
raw per-turn countdown and, purely by that value's SIZE, picks one of three visual-decay bands for its own
flame-intensity field:
```text
ticks <= 0 or ticks >= 38:  flat intensity, no decay (left at whatever created it)
28 <= ticks < 38:           a late-stage-only decay rate, recomputed again once the countdown drops under 28
1 <= ticks < 28:            decays steadily from the start down to a floor of 1 over its whole remaining life
```
Concretely, every known trigger in the exe: Firestorm's own bare-ground impact patch, 22 turns (~1.83 s, band
3); Lightning's own bare-ground strike patch, 24 turns (~2.0 s, band 3); an ignited tree/plant's own companion
fire, a FIXED 76 turns (~6.33 s, band 1) regardless of which spell lit it; a burning building's fires, 135
turns each (band 1, `0x4089AC` arms each new fire object, not the building; corrected 2026-12-23), 8 more than
the building's own 127-turn burn.

#### A burning building's fire points [exe, files]
Traced 2026-12-23 (0x408840, the building's state-4 entry). The shape is byte +0x2C + facing (`+0x26` / 512) of the
building's object record (`objs0` record of `+0x33`; four bytes, one per facing; rev/buildings.md "Shape records"); the shape record is the 48-byte record
of that index in `objects/shapes.dat` (from offset 0, as the footprint masks).
```text
base = building anchor (+0x7A, +0x7C) - shape origin (bytes +2, +3) x 256      # the shape grid's corner
for k in 0..5: point = shape bytes +0x1A + 3k: (x, mult, z), unsigned
    all three 0 -> no fire for this point
    fire at (base.x + x x 32, base.z + z x 32), ground height there (0x44E940)
    scenery 5/0xA, tribe = the building's, queued record {first: 1 for k = 0 else 0, snap 0, mult + 1, 1, 0}
        first -> the fire's light/flare call (0x4010B0, only the first fire)
        mult + 1 -> its intensity: +0x7E = (mult + 1) x objs0[fire look].+0xC / 16 (spell fires pass 32)
        4th field 1 -> +0x90 bit 0x10; then +0x90 |= 0x1 | 0x4 (no smoke puffs)
    countdown 135 turns (0x4A8C60)
    every own-tribe person on the point's cell, not of a type with person flag 0x1 (0x5A7091): panic
        (state 26, previous state kept, +0xA4 = 8 + rand & 7)
```
- Offsets are 32-unit steps (16 per cell) from the grid corner. In the shipped file the house shapes have 4-6
  points with multipliers about 17-86: the 3 x 3-grid shapes (1-4) 5 points, the 4 x 4 (5-8) 4, the 5 x 5 (9-12)
  6; some shapes have none (13, 14, 19-22, 27-34, 59-62: no fire), 51-54 one. Read them from the file; do not
  transcribe them.
- The fires are independent objects: they outlive the building's 127-turn burn by 8 turns, and a building
  destroyed by its burn leaves them burning; each then ends like any ground fire (final ember).

**The ignited tree/plant's own visible shrink, now fully traced**: the SAME fixed 76 turns above also governs
the tree/plant object itself, independently of its companion fire - its own ignite trigger runs through the
generic class-5 "on state enter" dispatch (`init_unit_class_5`, the same architecture already confirmed for
class 1/10's own per-state ENTER tables), whose state-5 case sets the object's own burn-length field to 76
directly (this is what the companion fire's own 76-turn arm, above, happens to match: two independent clocks
set to the same constant, not one shared field). Every turn of those 76, for ordinary trees/plants (gated by a
per-type flag): the object's own wood/height stock (0-400 for a full size-4 tree, matching `WOOD_PER_SIZE` ×
`MAX_SIZE`) drops by 4, and its own rendered height is recomputed as a smooth, continuous interpolation between
1/6 of its placed height (a "stump" floor) and that full height, proportional to the remaining stock - **this
is the original's actual "tree gets visibly smaller while it burns" effect**, a continuous shrink, not a
sudden drop. At -4/turn, a full tree's 400-unit stock crosses the shared helper's own absolute 100-unit
delete-floor in ~75 turns - matching the 76-turn clock almost exactly, evidently deliberate. The moment it
crosses that floor, the object deletes itself outright (every spell-ignited case - Lightning, Firestorm, the
lava/firecloud spreader) rather than visibly reaching a bare trunk or size 0 first: **the tree disappears,
typically a turn or so before or after its own companion fire (an independent clock) finishes its own settling
sequence** - exactly the "shrinks, then disappears, while the flame is still burning" sequence reported in
play. A separate, rarer ignition path (one unidentified order-kind-13 timer, not reachable from any traced
spell) instead floors the stock at a tiny stub (5 units) and remaps the object into a per-type "burnt
appearance" state rather than deleting it.

Every turn the fire object lives: an ambient crackle sound; once every 8 ticks it re-faces its sprite to the
camera; almost every tick (unless a "no more puffs" flag is set) it spawns a short-lived drifting grey smoke
puff ("smoke", effect 7/3 - `docs/effect_states.csv`) jittered about 32 units from its own position - **this is
the only source of ground smoke around a lightning-struck tree or building**, there is no separate smoke
mechanism, and the last such puff is marked specially. Exactly 4 turns before its countdown reaches 0, it also
spawns one extra "final ember" effect (7/0x4C). Once the countdown reaches 0 it is deleted at once. (Corrected
2026-12-29: the "settling ash" finish told here before is the sinking of a stone head, which shares the routine; a
fire never enters it.)

Impact on our specs:
- `ground_fire::TICKS` (9 turns, "a guess, ... the exact turn count stays a guess") is now exactly known and
  caster-dependent: 24 turns for Lightning's own patch, 22 for Firestorm's - not one shared guessed constant.
- `tree::BURN_TICKS` (127 turns, "a guess, as long as a building") is now known exactly, and is NOT 127: a
  tree's own burn-to-gone timer is a fixed 76 turns (~6.33 s), independently confirmed both from its own state's
  ENTER case and from the companion fire's own matching arm. It should also not just flip `size` straight to 0
  at expiry - see the next bullet, a tree's own stock visibly drains throughout, continuously, not in one jump.
- `tree::Tree::tick`'s own burning branch keeps `size` constant for the whole fire, dropping straight to 0 only
  on the final tick - the original instead drains the underlying wood stock by 4 every turn throughout (visible
  as a continuous height shrink, not our own 0-4 discrete `size` steps at all) and deletes the object outright
  partway through its own 76-turn clock, once that stock crosses an absolute floor - not at the clock's very end.
- `burning_trees.rs`/`buildings.rs` [client]: both attach several flame billboards directly onto the structure's
  own mesh (a tree's trunk/crown at `BASES`'s 5 points scaled by its height; a grid of flames over a building's
  footprint, `fire_bases`), fading as a shared `fire_height` curve runs down. The original instead places a
  SINGLE standing flame sprite at one fixed point (the tree's own base; the building's own door) via an
  independent companion object - and that object alone, not the structure's own view, is what emits the
  continuous drifting smoke puffs and the pre-extinguish ember, neither of which exists in either view today (a
  building's only smoke today is `smoke::damage`'s one-shot wood-loss puff at turn 48, not a continuous one).
- **Flame billboard size, RESOLVED (2026-11-09, live memory + file decode)**: `fire_flame::SIZE` (0.35) and
  `ground_fire::SIZE` (0.45) are both still "[ours]" guesses in the code, and both are confirmed WRONG - the
  real original is smaller and simpler than either guess. A live ground-fire object (spawned by a real Blast
  cast in the Docker headless rig, `docs/cheat.md` "Docker headless rig", read via `scripts/scan_ground_fire.py`
  - pop3-rev's own tool) gave its true drawable fields directly: `self+0x3A` (draw class, table `0x5A6AF8`) = 2,
  byte0 of that row = `0x03` ("3D object-bank mesh" renderer - a real 3D prop, NOT an `hfx0-0.dat` billboard
  sprite, contrary to this doc's own earlier "hfx 90-93 is the ground-fire's own sprite" reading, which was
  wrong); `self+0x33` (model id) = 5, and that row's own previously-undecoded byte3 (`0x02`) turns out to be an
  `OBJS0`/`PNTS0`/`FACS0` BANK SELECTOR - model id 5 is an empty slot in bank 0, but bank **2**'s object 5 is
  real, and is byte-for-byte identical (same points, same faces) to **bank 0's own object 12** - "the camp fire
  object with tile-136 logs, a third see-through" (`docs/specs/objects.md`'s own banks-2-7-to-bank-0 mapping,
  `0-5 -> 7-12`). Its 8 alpha/`FLAME_TILE`(92) faces give the exact same flame-board bounding box as the ordinary
  camp fire (`catalog::CAMP_FIRE`, bank-0 object 0): `x -80..80, y 0..160, z -80..80` world units (512/cell) = a
  flat **160x160-unit square = 0.3125 cells, exactly matching the existing `campfire::SIZE = 0.31`** (now
  confirmed correct, not a guess, independently of this finding). **Net: the ground-fire scenery object (class 5
  type 0xA) - and therefore the tree-ignition and burning-building companion fire too, which spawn this exact
  same object type, same section above - renders its standing flame at the SAME size as an ordinary camp fire,
  not bigger.** `fire_flame::SIZE`/`ground_fire::SIZE` should both become the confirmed 0.3125 (or reuse
  `campfire::SIZE` directly), not their current independent, oversized guesses. Full static+live trace:
  `pop3-rev`'s `docs/functions.tsv` row `0x4a66c0` (type-0xA follow-up) and `docs/trace-backlog.md` (now
  resolved, left in place as the record of how this was found).
- **The ground-fire's own smoke puff (class 7 type 3, "smoke"), traced in full (2026-11-09)**: it is NOT a
  dedicated mechanism - it reuses the exact same generic "fall + periodic frame-advance" object the falling-spark
  effect (type 4) and the lightning-strand chain also use (`pop3-rev`'s `docs/functions.tsv` rows `0x50bf60`
  init/`0x50bd70`/`0x50beb0`, `docs/effect_states.csv` row 3). Concretely: spawns showing `hfx0-0.dat` sprite
  **314** (an ordinary camera-facing billboard, ~15x16 px) for **4 ticks**, then jumps to sprite **318** (314+4)
  for **3 more ticks**, then deletes - **one object, two sprite frames, ~7 ticks (~0.58 s) total life, no particle
  spread of its own.** The ground-fire object (`0x4A7170`'s own row) spawns a FRESH one of these almost every
  single tick, jittered ~32 world units (~0.06 cells) from its own position - the "continuous drifting cloud"
  look is many short-lived, tightly-clustered puffs overlapping in time, not a few long-lived ones.
  **This is a real mismatch with `fire_flame::FIRE_SMOKE`'s current model** (`Puffs{count:4, life:2.4,
  emit:Loop, spread:(0,0.35), size:(0.1,0.3), opacity:(0.45,0),...}`): `Emit::Loop` spreads a small, fixed count
  of puffs evenly over one shared 2.4s cycle, each individually drifting/rising/fading the whole time - the
  original instead starts a brand new ~0.58s puff almost every tick, each jittered independently, for as long as
  the fire itself lives. `effects.rs`'s own `Emit::Run{gap, until}` (already used by `SINKING`'s totem smoke -
  "puffs round its base, one every quarter second while it sinks") is the right shape for this, not a new
  mechanism: `gap` ~1 tick (`TICK_SECS`), `life` ~7 ticks (~0.58s, not 2.4s), `until` the companion fire's own
  76-turn life, and enough `count` slots to cover `until/gap` so a fresh one starts every tick throughout. The
  real jitter is also a small, roughly CONSTANT ~32-unit (~0.06-cell) random offset at spawn, not a `spread`
  that grows from 0 over each puff's own lifetime - `spread` should stay close to flat (e.g. `(0.06, 0.06)`)
  rather than ramping like `DUST`/`SINKING`'s own outward-moving puffs do. A straightforward retune of the
  existing `Puffs` config along `SINKING`'s own pattern, not a new emission mode or a dedicated view.

### Blast's own cast chain [exe]
Traced this session, since the heading above only ever covered Firestorm's own impact code. The spell's own
class-11 "cast in progress" controller (type 2, `init_unit_type_11`/0x4C14C0 for setup, `spell_unit_processing_1`/
`_2` for its own per-turn state machine) reads its key fields straight out of the SPELL TABLE's own row
(0x5A80D0 + type×0x3E, the already-known per-spell constant table) rather than hardcoding anything per spell:
```text
+0x26 (byte): the shot's own class-8 type to fire               - Blast: 4 (the shared fireball ball, "Fireball
                                                                    shots" above)
+0x28..+0x2C (5 bytes): up to 5 class-7 effect types to create   - Blast: 0x05, 0x03, 0x4E, 0x26, 0x00
    at the controller's own position once the shot phase ends      (0x00 entries skipped)
```
`spell_unit_processing_2` (0x4C23E0, own row) is where this actually happens: its sub-state 5 fires the shot
(`create_unit(8, +0x26 byte, tribe, pos)`, copying the controller's own heading into it) then switches itself to
sub-state 1; sub-state 1 walks the 5-byte list above and `create_unit(7, each nonzero byte, tribe, pos)`. For
Blast (type 2) that resolves the per-spell row's own "fireball shot, then simple blast, burn cell, smoke,
explosion" line to concrete effect types: 0x05 Burn cell, 0x03 the plain grey smoke puff (hfx 314-321, "The shot
8/6"), 0x4E "spell blast" (`docs/unit_types`) - the actual damaging/pushing simple blast, see below - and 0x26
"explosion 1" - a dedicated visual, own init `0x509F03` (own row): a 30-frame alpha sprite burst at **hfx
1099-1128** (`0x4EE700(ptr, 0x1E, 0x44B)`, the already-documented drawable-setter), 9-turn life, sound 0xB2, plus
the same dynamic ground-light call the flying shot itself carries. This is a different, exact sprite range from
this file's own earlier "by eye, unconfirmed" guess of hfx ~1180-1210 for "a growing/fading smoke cloud then a
separate explosion burst" - that guess most likely described a different effect (a volcano fireball's own "Rock
explosion" burst, hfx 1194-1209, already documented under "Volcano fireballs", sits right next to it and shares
the same sound 0xB2).

**"Simple blast" 0x4E's own init (`0x50A467`, own row) resolves this file's long-standing "which exact behaviour
maps to 0x50B630/0x50B6F0/0x50B740" uncertainty**: 0x4E calls the PLAIN, no-parameters init (`0x50B630`, own row)
- not the parametrized one a hand-tuned caller (e.g. the boat-destruction land explosion, already cited as
`0x50B6F0 with 3,2,5,0x62,0x8C,1,0`) uses - then overwrites one extra byte, `+0x7D = 1`. `0x50B630` itself
branches on the global tutorial/special-level flag ("Starting and maximum life"),
**corrected 2026-12-08: the jump is taken when the bit is clear**: flag clear (all campaign play) -> radius 1280
(2.5 cells), max 5 cells, push_k 140, vert_k 98, growth 2 (this section's own "140"/"98"/"1280" defaults); flag
set (tutorial, level 54) -> radius 512 (1 cell), max 2, push_k 140, vert_k 30, and the per-turn blast makes the
hit lethal (damage = life + 1 instead of `BLAST_DAMAGE_PERSON`). Earlier text had the two branches swapped. So
in campaign play Blast's own blast is the 140/98/1280 one; the live vert_k of 132 is still unexplained.

**A second, previously untraced "trailing spark" path, gated on this same `+0x7D` byte** (`0x50B740`, the
per-turn simple blast, around `0x50ba3b`): separately from the already-documented `+0x7A`-bit-1-gated forced
64-turn panic run (fixed counter 24), when `+0x7D` is set AND the pushed person is **hostile** to the blast's
tribe AND stands in the blast's **own centre cell** AND has a tribe (the code compares the scanned cell with the
centre cell; corrected 2026-12-08, earlier text said "shares the blast's tribe"), the trailing-effect counter
(`+0xA4`) is set to a random value in `[16,31]`. Since `trail_effect_tick` ("Blast push and flight")
only shows the bright trail while this counter is above 8, enemies at ground zero of a Blast (and of Firestorm,
Lightning and Volcano blasts, which also set `+0x7D`) get a short bright trail without the panic run.

**"Burn cell" (class 7 type 5, effect state 6) traced (2026-11-09), resolving what actually lights a tree a
Blast hits, and where the smoke comes from**: its own init (`0x509CA3`) just enters state 6; the real body,
`process_burn_cell_obstacle`/`0x50C510` (Ghidra's own name, already cited by address in `docs/scenery_states.csv`
state 5 as one of several callers of the shared ignite trigger, now connected to its own identity/trigger
condition) runs every tick: reads its own cell's occupant list and, for every class-5 (scenery) thing there whose
type is flagged flammable (table `0x5A79C4` bit `0x20`), calls the shared ignite trigger `0x4A7B60` on it -
self-deleting the instant its own cell has no occupant left. **This effect itself never spawns smoke** - it is
pure ignition logic. The actual smoke seen after a Blast hits a tree has two different, already-documented
sources: a one-shot plain grey puff (class 7 type 3) Blast's own effect list creates once at the impact point
regardless of what's there, and - if the tree actually catches fire via this mechanism - the CONTINUOUS smoke
of the companion ground-fire object scenery state 5 spawns at the tree's own base (class 5 type 0xA, emitting a
drifting puff almost every tick for ~76 turns, "Ground fire, ignited trees, and a burning building's flame"
above) - the same object/visual this doc's "Flame billboard size" finding just pinned an exact size to (0.3125
cells). `open-populous`'s own `blast::impact_events`/`ground_fire::burn_cell` (TODO.md "Blast push and flight")
already models "a tree there catches fire, or else a short ground fire" at the mechanism level - this doesn't
change behaviour, it fills in exactly how the original decides "is there something flammable here" (a per-tick
occupant scan, not an instant check) and confirms the smoke is two layered effects, not one.
Re-read 2026-12-23: the burn cell runs ONCE (one scan of its cell's occupants, then it deletes itself the same
turn) and never lights a fire on bare ground. The only bare-ground fires are Lightning's own strike (24 turns, when
it lit nothing on its target cell) and every Firestorm fireball landing on land (22 turns, whatever stands there,
plus the building on that cell set burning): a Blast on bare ground leaves no ground fire.

### Blast panic flag and burning people [exe]
Traced 2026-12-08.

Who panics a pushed person. The per-turn simple blast, for each person it pushes:
```text
if blast.panic (+0x7A bit 0x1) and target is a person not already in state 26:
    unless it is in a building: save its state, person state 26 (64-turn panic run); trail counter = 24
if blast.trail (+0x7D) and target is hostile and stands in the blast's centre cell and has a tribe:
    trail counter = 16 + rand & 15
damage, hostile only: life + 1 under the tutorial flag, else BLAST_DAMAGE_PERSON (50)
```

| Blast maker | panic (+0x7A bit 1) | trail (+0x7D) |
|---|---|---|
| Firestorm fireball impact | **yes, the only one** | yes |
| Volcano fireball landing (3 turns, 2 cells growing to 5, vert 98, push 140) | no | yes |
| Blast's own blast (7/0x4E) | no | yes |
| Lightning companion blast | no | yes |
| Whirlwind, building, vehicle, Angel of Death blasts | no | no |

So only Firestorm panics; Volcano fireballs and Blast push without panic.

Volcano fireball landing: it lands when below the ground height, with **no water branch**: a burn cell
(7/5, tribe 0), a smoke puff (7/3 small, 7/0x42 big), the simple blast above and an explosion (7/0x3E small: hfx
1180, 14 turns; 7/0x3F big: hfx 1194, 16 turns; both sound 0xB2 and a light). It never makes a ground fire (5/0xA)
itself: fire only comes from the burn cell igniting a tree in its landing cell, whose ignition brings the ground
fire ("Ground fire, ignited trees, and a burning building's flame"). No splash or 0x55 on water.

Firestorm fireball on water: a splash 7/0x2B with sound 0x55; its init gives effect state 40,
draw class 32, hfx 1152, 8 turns, speed 0, and on a water cell a second sound 0x2C. No blast, no fire.

A person on fire (person state 31), entry and per turn, its own handler, not Panic's:
```text
enter: a ghost is deleted; speed 110; deselected; timer = 70; heading = rand & 0x7FF (heading-walk mode)
every turn:
    every 8 turns: new heading = rand & 0x7FF (a full re-roll, not a jitter)
    smoke trail counter = 4; scream sound 0x51 (v_onfire)
    life -= LIFE_<type> >> 5 (bloodlust: halved again, BLOODLUST_HEALTH_X); skipped under the "Blow Damage Off"
        cheat
    timer -= 1; below 0: the type's default state (10 for followers), destination = where it stands
life step: drowning check -> person state 2; life <= 0 -> state 3
```
- It walks at 110 towards its heading, turning at its profile's turn rate. A walker cannot step into water (the
  step check refuses a water point), so it never runs into the sea by itself; it drowns only if pushed in.
- Nothing puts the fire out. At `LIFE / 32` per turn from at most full life it dies in about 32 turns (2.7 s),
  about 64 with bloodlust, always before its 70-turn timer ends.
- Panic (state 26) for comparison rolls one heading for its 64 turns, with no re-roll and no damage.
