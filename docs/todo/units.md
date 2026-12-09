# Units backlog

Open work on units. Facts and traced behaviour: [units.md](../specs/units.md), [vehicles.md](../specs/vehicles.md),
[unit-art.md](../specs/unit-art.md), [animations.md](../specs/animations.md). Priority tier: 1 (see
[TODO.md](../../TODO.md)). Tick/remove an item in the commit that does it; add what you leave undone.

## Behaviour
- [ ] `Unit::panic`/`Unit::catch_fire` call `drop_plans()`, wiping route, targets, queue, patrol and work; the
  original never does (confirmed divergence, [units.md "Interrupted, not forgotten"](../specs/units.md#interrupted-not-forgotten)).
  Make them interrupt the current task like a fight (`resume_attack`-style) and resume after; make `Drowning`'s
  hand-picked partial reset (`teleport_to`/`spell` only) consistent with whichever rule they get.
- [ ] Settling after a tumble ([units.md](../specs/units.md), the `Settling` row): relocate to a nearby clear spot
  before settling (48/216-unit thresholds, an 8-direction offset table, pop3-rev-analysis.md "Tumbling and ground
  recovery"); the original's open-ended per-32-turn reroll (ours: one round plus at most one more).
- [ ] Settling with wood (pop3-rev-analysis.md "Pre-fight waits, settling and juggling"): a carrier walks back
  with the walk-with-wood pose, waits with the holding pose, and 10 turns after arriving drops all its wood as
  `ceil(wood / 100)` wood piles with sound 0x0B each (not a debris puff). Juggling: no immunity in the original
  either (a unit can be re-pushed indefinitely), as ours.
- [ ] Wildmen: whether the shore search runs during the tree rest (ours: no); state 34 ("noticing" a person, a
  head or a vehicle nearby); the conversion flash when the levelling disc converts one (7/0x3A, 8 turns) and a new
  id for the brave (ours keeps the wildman's) ([units.md "From the levels"](../specs/units.md#from-the-levels-done)).
- [ ] Wildmen timings (pop3-rev-analysis.md "Sermon and wildmen timings"): cooldowns tick every 4 turns, searches
  every 16; shore cooldown 116-228 turns, tree 128-252; the shore search runs during the tree rest too; state 6
  gives up after 128 turns; drinking 50-99 turns facing the sea. Replace `GRAZE_TICKS`/`SEEK_EVERY`.
- [ ] Wildman respawn (pop3-rev-analysis.md "Wildman respawn and hut-growth wood"): a non-shaman spirit's end makes
  a wildman at a random walkable spot when wildmen + tribes' people < wildmen at load + 6 per tribe; inert in
  shipped levels, but ours never respawns.
- [ ] Spies (units.md "Spies"): check ours against the traced player arson rule (spies alone selected: a click on
  a complete foreign building sets it on fire, on a tree too; a mixed selection or a site gives the ordinary
  attack); spies marching with an attack party (re-disguised every 4 × `SPY_CHECK_FREQUENCY` runs of the attack
  task, the party's 10-building worklist, its filling untraced); the original's reveal cursor sprite (ours: a
  generated punch badge); the throw sound (0x36).
- [ ] Spies (pop3-rev-analysis.md "Spy discovery cadence"): the computer checks for spies every 64 turns (ours 32),
  and only with `STATE_DEFEND_BASE` on; one roll per disguised spy per run.
- [ ] Shaman reincarnation (pop3-rev-analysis.md "Shaman reincarnation timing"): the site's levelling effect starts
  5 turns before she appears (ours levels as she appears, or through the site's build ritual after).
- [ ] [spec] Shaman reincarnation: one measured death only (level 1, killed on land). Measure again with a high and a
  low mana income and population, and from a drowning spot (332 is derived from the trace, never measured); find
  what level flag 0x20 ("no reincarnation time") does, no reader found yet.

- [ ] Tutorial braves' life (pop3-rev-analysis.md "Starting and maximum life" [exe]): in the tutorial every
  new brave of tribe 0 (the player) is rolled again on twice its `LIFE_`: 1500-1999 instead of 750-999, a second
  generator draw after the normal one. Ours (`Health::at_birth`) never doubles, so tutorial braves die twice as
  fast as the original's.

## Statuses and physics
- [ ] Statuses (units.md, spells.md): invisible enemies hidden (sprite, shadow, hover, selection); invisibility
  flickering faster near its end (timer >= 24 steady, then blink masks 4 / 2 / 1 at 14-23 / 6-13 / 1-5, one step
  per 8 turns); the colour tables (shield blue #333FCB, red #FF2500, yellow #DB8707, green #2FAB63; sparkles,
  bubbles, halo gold #E7B33F); the optional health bar over own damaged people (commands 100/101); the low-health
  looping sound 0xCF. Invisibility ends on its timer, spy arson, a preacher strike, an attack order on a building,
  a firewarrior shot and on entering a fight (both fighters), not on attack only (pop3-rev-analysis.md "Poses,
  invisibility, cursors and spell art").
- [ ] Physics ([units.md "Physics"](../specs/units.md#physics-done-game_corephysics)): spinning 26° per turn in the
  air and a scream on take-off; dust and a sound on landing at vertical speed <= -100, and the shape-class skip of
  the fall damage; facing the slide (`Tumble` pose); landing on a cliff
  (stands up meanwhile); bumping into buildings and cliffs in flight.
- [ ] Physics after a fling (pop3-rev-analysis.md "Knockback and landing"): two firebolt pushes add up (64
  horizontal + 110 vertical each, caps 192/512), matching ours; a living warrior or preacher is not flung, its
  vertical speed is set to 36 instead. The order is kept: on settling the person returns to its type's default
  state, which re-runs its current order.

## Vehicles
- [ ] Feet/hull on the ground and never cut by nearby slopes, like units (`units::toward_eye`).
- [ ] Boarding: people of the same group within 440 units join the vehicle's group (pop3-rev-analysis.md
  "Boarding and driving"); the original's boarding clip (ours: the `Jump` pose).
- [ ] Whirlwind on a vehicle (only the simple blast so far): everyone aboard put out, it spins (roll +204, pitch
  +153 /2048 per tick) for 10 ticks (boat; ends early when the ground reaches it) or 2 (balloon), then explodes
  like a destroyed boat on land (pop3-rev-analysis.md "Life, damage and destruction", state 9).
- [ ] The partial explosion of a boat on land: its faces flying off (`explosion.rs`).
- [ ] The shaman's health lowered while she is in a vehicle, back to normal when she leaves it.
- [ ] Casting from a vehicle (pop3-rev-analysis.md "Vehicle huts: crew and wood trips"): every spell but Land
  Bridge; nothing while she is still climbing aboard; she waits for the target to come in range and skips her cast
  pose.
- [ ] Balloons: the original's fires and portals as tall scenery (not modelled).
- [ ] Vehicle huts (same section): no per-turn increment; replace `LAUNCH_WORK` with crew wood trips (100 per trip,
  boat 600, balloon 1000), crew 4 (boat) / 6 (balloon), one sent per turn while (n + 1) / 2 > busy, a lone crew
  member after 80 turns idle; no door queue for types 13-16; a computer hut evicts its crew after each launch.

## Pathfinding
- [ ] Steep ground (pop3-rev-analysis.md "Walkable slope"): the original tests quarter-cells (256 units), not cell
  edges: a quarter is unwalkable when the corner-height spread of its triangle exceeds `WALK_ALT_DIFF2` (384).
  Routes avoid unwalkable quarters, a step into one is refused, and a person standing on one slides down (blown
  slide, no friction) until it settles on a walkable quarter. Replace ours (`MAX_CLIMB` 300 per edge). The tutorial
  ridge (edges 400-500) may be under 384 per triangle in places, or slid down: re-check that walk once ported.
  The original caches this as a bitmap rebuilt locally the turn the ground changes (the changed square, or a
  cell whose blocking objects change, radius 1); computing it from the heights on demand, as `is_cliff` does
  today, gives the same answer without a rebuild step - only a cached port needs that rebuild.
- [ ] Replanning: every walker replans on any terrain write; replan only when the change touches its route
  (`DirtyRect`) once there are many units. Group moves could share a flow field.
- [ ] Walk animation rate could follow the slope speed (slower steps uphill).
- [ ] Walking trails: footprints / worn paths left on the ground where units walk, fading over time.

## Selection
- [ ] Selection of buildings (without the people inside), and of units inside them (`selection::selectable`).
  Vehicles: a click with nothing selected selects the people aboard (vehicles.md).

## Views and animation
- [ ] A unit up a drum tower is drawn over the tower instead of inside it (pop3-rev-analysis.md "Draw order:
  faces and sprites, and a person up a tower" [exe, files]). `PERCH_PULL` (0.7 cell) pulls the sprite out to the
  drum's near rim or past it, so no part of the tower is in front of it any more. The original leaves the person
  in the tower's middle on slot 1 (the cell's middle, assuming its anchor is the cell corner; 64 units off it for three of the four rotations). Against the drum's faces it counts as only
  about 0.55 cell nearer, so the near half of the parapet (about 0.88 cell out) covers its lower body and only the
  head and shoulders show. Pull the lookout by about 0.55 cell, as much as an ordinary sprite's `PULL_TO_EYE`
  (0.6) at most and less than the rim's drawn radius, and check against a capture of the original.
- [ ] Unit views are indexed by position and rebuilt whenever a unit leaves the map: key them by unit id.
- [ ] The wildman's continuous facing spin while its spirit climbs (91/2048 per turn): needs a client-only
  approximation over 8 sprite directions. Wire the per-type spirit VSTART ids (38/85 calm, 31/40/45 climbing);
  re-examine `DYING_TICKS` (the fall before the spirit).
- [ ] Drowning splash leftovers: the splash on building debris landing in water (debris is client-only,
  `explosion.rs`), the landing routine that picks dust or splash, the drowning cry (0x11) and splash sound (0x2C).
- [ ] Use the shaman's wand gesture (anims 81-84); check the tribe layer flag mapping (animations.md, VELE flags).
- [ ] Original poses (pop3-rev-analysis.md "Poses, invisibility, cursors and spell art"): stranded = plain idle
  (VSTART 6, or 10 carrying wood); drowning = the panic run (52) for followers, walk for wildman/shaman; the
  wildman's death = the spirit's climbing pose (31); anim 16 is the pre-fight kick only, the whirlwind uses 19
  (wildman 31, shaman 61). Replace our stand-ins.
- [ ] Bored poses (pop3-rev-analysis.md "Sermon and wildmen timings"): warriors and firewarriors do push-ups only
  when alone on their standing spot (shared-spot count <= 1).

## CC0 art (needs Blender authoring and `just bake-units`)
- [ ] Models closer to the original look (feathers and staff for the shaman, tribal outfits); a prayer clip
  (SitDown's end stands in) and a swim/drown clip (RecieveHit sunk stands in)
  ([unit-art.md "Planned poses"](../specs/unit-art.md#planned-poses-cc0-stand-ins)).
- [ ] Wood poses (`chop`, `carry_walk`, `carry_idle`: axe and log props); the braves show idle / walk meanwhile.
- [ ] Tumbling (`flung`: in the air, arms spread; `tumble`: falling down a slope); the fall loops meanwhile.
- [ ] Bored clips (scratch, push-ups; `Pose::fallback` to `Idle`), eat/drink for wildmen.
- [ ] `just bake-units` is not bit-reproducible (1-2 edge pixels differ in a few frames, GPU rasterisation), so
  there is no `--check`: render on the CPU or compare with a tolerance.
