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
- [ ] [spec] Settling, live checks: does a brave tumbled while carrying wood show the holding-wood pose while
  relocating and drop a debris puff with a sound once per 100 wood while settling? Can a fast attacker juggle a
  unit through repeated tumbles indefinitely, as ours can?
- [ ] Wildmen: whether the shore search runs during the tree rest (ours: no); state 34 ("noticing" a person, a
  head or a vehicle nearby); the conversion flash when the levelling disc converts one (7/0x3A, 8 turns) and a new
  id for the brave (ours keeps the wildman's) ([units.md "From the levels"](../specs/units.md#from-the-levels-done)).
- [ ] [spec] Wildmen: the shore cooldown (rerolled on arriving, numbers untraced), state 6's walk timer and state
  16's drinking length (`GRAZE_TICKS` stands in), the rhythm of the tree search (`SEEK_EVERY`, a guess).
- [ ] Spies (units.md "Spies"): check ours against the traced player arson rule (spies alone selected: a click on
  a complete foreign building sets it on fire, on a tree too; a mixed selection or a site gives the ordinary
  attack); spies marching with an attack party (re-disguised every 4 × `SPY_CHECK_FREQUENCY` runs of the attack
  task, the party's 10-building worklist, its filling untraced); the original's reveal cursor sprite (ours: a
  generated punch badge); the throw sound (0x36).
- [ ] [spec] Spies: the computer's spy-discovery task cadence (`ai_spy.rs`'s 32 turns, a guess).
- [ ] [spec] The shaman's reincarnation delay: ours waits a fixed `RESPAWN_TICKS` (3 s); find how long the original
  waits and what it depends on (mana, population, both).

- [ ] Tutorial braves' life (pop3-rev-analysis.md "Starting and maximum life" [exe]): in the tutorial every
  new brave of tribe 0 (the player) is rolled again on twice its `LIFE_`: 1500-1999 instead of 750-999, a second
  generator draw after the normal one. Ours (`Health::at_birth`) never doubles, so tutorial braves die twice as
  fast as the original's.

## Statuses and physics
- [ ] Statuses (units.md, spells.md): invisible enemies hidden (sprite, shadow, hover, selection); invisibility
  flickering faster near its end; the original's colour tables (our shield tint is a guess); the optional health
  bar over own damaged people (commands 100/101); the low-health looping sound 0xCF. Invisibility ending on attack
  only is a guess (`attack::go_attack`).
- [ ] Physics ([units.md "Physics"](../specs/units.md#physics-done-game_corephysics)): spinning 26° per turn in the
  air and a scream on take-off; dust and a sound on landing at vertical speed <= -100, and the shape-class skip of
  the fall damage; on the ground, sliding down a slope over ±76 units with friction 28 per turn per axis (72 on
  special terrain), facing the slide (`Tumble` pose; a grounded tumbler does not move yet); landing on a cliff
  (stands up meanwhile); bumping into buildings and cliffs in flight.
- [ ] [spec] Physics: whether two firebolt knockbacks add up (ours: `Unit::fling` adds pushes, landing hard enough
  to hurt); a unit landing in water (ours drowns, or dies at once with no life left); whether a flung unit's task
  is dropped or kept.

## Vehicles
- [ ] Feet/hull on the ground and never cut by nearby slopes, like units (`units::toward_eye`).
- [ ] Boarding: people of the same group within 440 units join the vehicle's group (pop3-rev-analysis.md
  "Boarding and driving"); the original's boarding clip (ours: the `Jump` pose).
- [ ] Whirlwind on a vehicle (only the simple blast so far): everyone aboard put out, it spins (roll +204, pitch
  +153 /2048 per tick) for 10 ticks (boat; ends early when the ground reaches it) or 2 (balloon), then explodes
  like a destroyed boat on land (pop3-rev-analysis.md "Life, damage and destruction", state 9).
- [ ] The partial explosion of a boat on land: its faces flying off (`explosion.rs`).
- [ ] The shaman's health lowered while she is in a vehicle, back to normal when she leaves it.
- [ ] [spec] Which spells the shaman may cast from a vehicle (Land Bridge refused, done; fire-type probably yes).
- [ ] Balloons: the original's fires and portals as tall scenery (not modelled).
- [ ] [spec] Vehicle huts ([vehicles.md "Vehicle huts"](../specs/vehicles.md#vehicle-huts-done-in-game-core)): what
  increments the hut's accumulator per turn (then replace the `LAUNCH_WORK` guess); confirm crew 4/6 live (the
  occupant field reads as 6 slots, ~20 for training buildings: unresolved); the door queue (types 13-16).

## Pathfinding
- [ ] [spec] Steep ground (units.md "Pathfinding"): does the original stop walkers on steep cells at all? Ours makes
  a cell a cliff when an edge rises over `MAX_CLIMB` (300, a guess). In the tutorial's Blast lesson the shaman walks
  from marker 123 (cell 27, 9) straight down the ridge's south-west face toward the brave at (22.5, 15.5), height
  566 to 558 (pop3-rev-analysis.md "Range"); that face is a cliff for us (edges of 400-500), so ours goes the long
  way round to the shore and casts from there.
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
- [ ] [spec] Original anims not yet identified: the stranded pose (frame 1 of anim 12, the flattening jump, stands
  in); the wildman's death (47, falling down a slope, stands in; shared with the warrior/preacher death group);
  the drowning pose (the shaman still tumbles); whether anim 16 (tilted) is also the tornado's.
- [ ] [spec] Bored poses: the gate on the warriors'/firewarriors' push-ups (pop3-rev-analysis.md "Bored poses").

## CC0 art (needs Blender authoring and `just bake-units`)
- [ ] Models closer to the original look (feathers and staff for the shaman, tribal outfits); a prayer clip
  (SitDown's end stands in) and a swim/drown clip (RecieveHit sunk stands in)
  ([unit-art.md "Planned poses"](../specs/unit-art.md#planned-poses-cc0-stand-ins)).
- [ ] Wood poses (`chop`, `carry_walk`, `carry_idle`: axe and log props); the braves show idle / walk meanwhile.
- [ ] Tumbling (`flung`: in the air, arms spread; `tumble`: falling down a slope); the fall loops meanwhile.
- [ ] Bored clips (scratch, push-ups; `Pose::fallback` to `Idle`), eat/drink for wildmen.
- [ ] `just bake-units` is not bit-reproducible (1-2 edge pixels differ in a few frames, GPU rasterisation), so
  there is no `--check`: render on the CPU or compare with a tolerance.
