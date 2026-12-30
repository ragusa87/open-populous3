# Units backlog

Open work on units. Facts and traced behaviour: [units.md](../specs/units.md), [vehicles.md](../specs/vehicles.md),
[unit-art.md](../specs/unit-art.md), [animations.md](../specs/animations.md). Priority tier: 1 (see
[TODO.md](../../TODO.md)). Tick/remove an item in the commit that does it; add what you leave undone.

## Behaviour
- [ ] Wildmen: state 34 ("noticing" a person, a head or a vehicle nearby) ([units.md "From the levels"](../specs/units.md#from-the-levels-done)).
- [ ] [spec] A computer's spies marching with an attack (units.md "Spies", rev/orders.md "Arson"), ours guessed: which
  10 buildings their list holds and when it is filled (ours: the nearest to the target, when the attack starts); how
  often the attack task runs (ours: every turn); when a spy already tasked may be given the next building (ours: as
  soon as it is done with the last).
- [ ] Spies (units.md "Spies"): the original's reveal cursor sprite (ours: a
  generated punch badge); the throw sound (0x36).
- [ ] Hover (rev/camera.md "The hovered object", ui-and-editor.md): an alerted enemy building is always highlighted (its alert
  is not kept in ours). [spec] How long a target just clicked flashes (ours half a second).

## Statuses and physics
- [ ] Statuses (units.md, spells.md): the colour tables (shield blue #333FCB, red #FF2500, yellow #DB8707, green #2FAB63; sparkles,
  bubbles, halo gold #E7B33F); the health bar drawn as the original's (a 7 x 26 px upright box filled from the
  bottom, at 1:1).

## Vehicles
- [ ] Feet/hull on the ground and never cut by nearby slopes, like units (`units::toward_eye`).
- [ ] Boarding: the original's boarding clip (ours: the `Jump` pose).
- [ ] Steep ground (units.md "Pathfinding", rev/people.md "Walkable slope"): re-check the tutorial's Blast
  lesson walk down the ridge (edges 400-500) now that walkable quarters replaced `MAX_CLIMB`: the original's
  shaman walks straight down it (rev/spells.md "Range").
- [ ] Walk animation rate could follow the slope speed (slower steps uphill).

## Selection
- [ ] Selection of buildings (without the people inside), and of units inside them (`selection::selectable`).
  Vehicles: a click with nothing selected selects the people aboard (vehicles.md).

## Views and animation
- [ ] Check a unit up a drum tower against a capture of the original (`PERCH_PULL` 0.55 cell: the near half of the
  parapet should cover its lower body, only the head and shoulders showing; rev/camera.md "Draw order: faces and
  sprites, and a person up a tower").
- [ ] The shaman's climbing spirit's own frames with an install (VSTART 45: which animation is that? ours the body
  lying); re-examine `DYING_TICKS`
  (the fall before the spirit).
- [ ] Use the shaman's wand gesture (anims 81-84); check the tribe layer flag mapping (animations.md, VELE flags).

## CC0 art (needs Blender authoring and `just bake-units`)
- [ ] Models closer to the original look (feathers and staff for the shaman, tribal outfits); a prayer clip
  (SitDown's end stands in) and a swim/drown clip (RecieveHit sunk stands in)
  ([unit-art.md "Planned poses"](../specs/unit-art.md#planned-poses-cc0-stand-ins)).
- [ ] Wood poses (`chop`, `carry_walk`, `carry_idle`: axe and log props); the braves show idle / walk meanwhile.
- [ ] Tumbling (`flung`: in the air, arms spread; `tumble`: falling down a slope); the fall loops meanwhile.
- [ ] Bored clips (scratch, push-ups; `Pose::fallback` to `Idle`), eat/drink for wildmen.
- [ ] `just bake-units` is not bit-reproducible (1-2 edge pixels differ in a few frames, GPU rasterisation), so
  there is no `--check`: render on the CPU or compare with a tolerance.
