# Buildings backlog

Open work on buildings, huts and training huts. Facts and traced behaviour: [buildings.md](../specs/buildings.md),
[huts-and-training.md](../specs/huts-and-training.md). Priority tier: 1 (see [TODO.md](../../TODO.md)).
Tick/remove an item in the commit that does it; add what you leave undone.

## Placing plans
- [ ] Shift + right click while a plan is held removes a plan of the player's under the cursor (ours puts the held
  plan away); the guard post's own marks ([buildings.md "Blueprint"](../specs/buildings.md#blueprint)).
- [ ] Blueprint: tune `STEEP_SPREAD` (200, placeholder); check the door side (local -z) of kinds other than the boat
  hut against the original objects ([buildings.md "Blueprint"](../specs/buildings.md#blueprint)).
- [ ] Spacing between buildings (pop3-rev-analysis.md "Building placement: spacing, facing, footprints, styles,
  add-ons"): the original keeps **footprints** one cell apart, diagonals included (the 3 x 3 cells around each
  footprint cell must hold no other building or plan; another tribe's drum tower plan is exempt), not walls.
  Replace `placement::walls_touch` and `door_blocked` with that gap; also the NEAR rule (own building on the
  perimeter at `NEAR_BLDG_CELLS` + 1, boat hut + 3), the 80-buildings-and-plans cap, and steepness per footprint
  cell: corner spread > `BUILD_ALT_DIFF2` 160 (ours `STEEP_SPREAD` 200).
- [ ] Facing and footprints (same section): every kind rotates through 4 shapes from `objects/shapes.dat`; door
  side by facing 0 -z, 1 -x, 2 +z, 3 +x; facing per kind kept for the session, Space turns it (sound 0x26), world
  space. Footprints: huts/warrior/vault 3 x 3, tower/guard post 1, spy 2 x 2, temple 3 x 4, firewarrior 4 x 4, boat
  hut 7 cells, balloon hut 17 cells; check ours against the shape masks.

## Construction
- [ ] Construction pace as the original: the client draws the stage from the wood stock already; the simulation
  still runs on `JUMP_TICKS`/`BUILD_TICKS`/`JUMP_STEP` and the `wood_on_the_way` throttle. Move it to the stock
  formula, the per-type costs and the half-the-braves fetch budget ([buildings.md "Building it"](../specs/buildings.md#building-it-design-deterministic-integer-state)).
- [ ] Flattening as the original (pop3-rev-analysis.md "Flattening jobs, levelling and plans"): braves gather on a
  circle round the plan (half the type's work radius) and idle 8-15 turns; the plan hands out jobs every 16 turns
  by 7 conditions (wood below 100, unlevel points up to the type's cap, scenery, own non-workers, enemies,
  vehicles, workers on the footprint); a leveller waits 3 turns, jumps, moves the point 40 (small hut) or 24
  (others) toward the plan height and repeats on the same point until it is level ([buildings.md "Building
  it"](../specs/buildings.md#building-it-design-deterministic-integer-state)).
- [ ] Idle braves join plans by the traced rule (idle counter 256 then every 128, first unbuilt plan of the tribe in
  creation order within 16 cells, 48 for computer tribes) instead of ours (`tend_auto_work`, 3 cells, 4 workers);
  bring `BuildingKind::max_braves` in line with the traced maxima; computer tribes' idle brave/shaman entering the
  first house with room within 16 cells ([buildings.md "Blueprint"](../specs/buildings.md#blueprint)).
- [ ] Idle-unit work-site search (pop3-rev-analysis.md "Flattening jobs, levelling and plans"): not AI-only; the
  human tribe's idle braves join within 16 cells, a computer tribe's within 48 (ours: check the radius,
  [huts-and-training.md rule 8](../specs/huts-and-training.md#rules)).
- [ ] Race in `work_on`: `fetch_wood` before `flatten_step` can starve a crowded site's last flatten point (seen at
  16 workers on 8 points) ([buildings.md "Done"](../specs/buildings.md#done-game_corework)).
- [ ] Wood claimed across sites: two sites' braves can head for the same piece; braves of another task may take
  wood a site counts on. Refine the dispatch (nearest brave per piece, gatherers vs builders).
- [ ] A brave stands idle 8-15 turns while the plan has no building yet, as the original (ours only hammers once it
  has) ([buildings.md "Done"](../specs/buildings.md#done-game_corework)).
- [ ] CC0 sheets: a jump pose for flattening (`Pose::Jump` falls back on arms up) and a hammer pose (`Pose::Hammer`
  falls back on idle). Needs asset authoring.
- [ ] Walls: replan only walkers whose route crosses a changed wall (every walker replans today); a boat hut's
  jetty side stays open to boats, to check with vehicles ([buildings.md "Walking around buildings"](../specs/buildings.md#walking-around-buildings)).
- [ ] Units trapped behind a door sealed other than by a new placement (a level's layout, two plans placed before
  either has a door): add a recovery, e.g. move a unit whose door has had no free cell for a while to the nearest
  free cell outside; un-ignore `work::tests::a_worker_trapped_when_its_only_door_cell_gets_walled_never_gets_out`.
  Also the design note "a unit standing on a new site's footprint is moved to the nearest free cell" is not done
  ([buildings.md "Walking around buildings"](../specs/buildings.md#walking-around-buildings)).
- [ ] Units inside a building (pop3-rev-analysis.md "Flattening jobs, levelling and plans"): the drag box never
  takes housed people (they are off the map), except a drum tower's occupant; stored groups, the Followers page's
  Housed row and Shift-click on a type do select them; a single click cannot.

## Drawing
- [ ] Generated kit: real per-part meshes revealed/hidden whole by `used / wood_cost` both ways instead of the
  height-sorted triangles; then damage/fire/rubble states, working-production animation, hut style variants and
  add-ons ([buildings.md "On screen"](../specs/buildings.md#on-screen-client-buildingsrs)).
- [ ] Site visuals: update views per building (stable ids) instead of redoing them all on any change; compare the
  part order and structure with the original; chimney position per hut model; busy look for kinds other than huts
  and towers; the door pile drawn as a stack.
- [ ] Building models (pop3-rev-analysis.md "Flattening jobs, levelling and plans"): the temple is the prayer hut
  in
  the tribe's colour; the guard post is the camp fire; reconversion has none (probably nothing drawn); wall and
  gate point at empty model slots.
- [ ] Villager hut style (same section): random (`rand % 3`) when the hut is created, re-rolled on every level
  load, kept when the hut grows. Ours always draws style 0.
- [ ] Building add-on, general 6/9 (same section): the level files' add-ons are skipped at load; a medium or large
  hut makes its own with chance 6/16 (one of objects 51-53 on a shape slot point, the hut's facing), built along
  with the hut, passed on when it grows, deleted with it. Draw it that way, not from the level files.
- [ ] Building debris: the dust puff and sound 0x13 where a piece lands (a splash in water) ([buildings.md
  "Explosion"](../specs/buildings.md#explosion-drawn)).
- [ ] Burning building (pop3-rev-analysis.md "Burning, flooding, attacks and moving ground"): up to 6 fires, one
  per
  fire point of the footprint shape, each 135 turns (grow 10 turns, fade the last 28); the building's own people on
  a fire point panic; no second building flame ([buildings.md "Damage and
  repair"](../specs/buildings.md#damage-and-repair)).
- [ ] Flooded sinking (pop3-rev-analysis.md "Burning, flooding, attacks and moving ground"): 80 turns; lean toward
  the side with the most land (8 directions, neighbours summed), sink rate 1 growing by 2 every 8 turns to 20, a
  yaw swing (+2 toward, -6 away, cap 56), tilt 8 a turn per axis to +-625, then a slide along the lean 2..26 a
  turn; no splash ([buildings.md "Foundation"](../specs/buildings.md#foundation-done-game_corefoundation)).

## Damage
- [ ] Attacking buildings (pop3-rev-analysis.md "Burning, flooding, attacks and moving ground"): one occupant
  pulled
  out per 32 turns after 16 turns of shaking (ours: all onto the porch); all thrown out only by a wear hit at old
  build stage 3 or more, or by fire; a plan counts as defended while anyone not of the attacker's tribe stands on
  its cells; flying faces by the stage lost; the ±2 is a tilt (ours tilts); at most one alert a turn; Firestorm's
  blast wears buildings 40 on its first turn ([combat.md "Attacking a building"](../specs/combat.md)).
- [ ] Ashes ([combat.md "Ashes"](../specs/combat.md)): the hover text ("damaged ground", our words), the long damage
  smoke over them, the whirlwind's destruction.
- [ ] Moving ground, level 10 (pop3-rev-analysis.md "Burning, flooding, attacks and moving ground"): no shake; the
  island's buildings are deleted when it sinks and re-created when it rises, one build stage short (small hut at
  stage 2, medium and large at 1), rising 4 a turn from 1100 below over 275 turns with a rumble, then repaired with
  fetched wood as usual ([buildings.md "Damage and repair"](../specs/buildings.md#damage-and-repair)).
- [ ] Effects 89 atlantis set / 90 atlantis invoke (level 10): sink the island at start, raise it back when the
  stone head trigger fires; effect 83 boat hut repair.
- [ ] Sea-level leftovers: shore cells' sub-cell land masks (14 shapes), sea drawn at the ripple height everywhere,
  the land-locked sea-level point raised to 1, the boat hut pulling its footprint's water part to sea level (needs
  the shape table's water cells) ([buildings.md "Simulation"](../specs/buildings.md#simulation-done-game_corebuilding-view-only)).

## Huts, towers, training
- [ ] Drum tower: a preacher inside converts enemies around the tower ([buildings.md "Towers"](../specs/buildings.md#towers)).
- [ ] Auto-housing as the original: drop the brave's own search for the human tribe; each hut with room scans the
  3 × 3 cells outside its door every 16 turns for a still brave idle over 16 turns; keep the brave's search for
  computer tribes only ([huts-and-training.md rule 3](../specs/huts-and-training.md#rules)).
- [ ] Shift + left click on a vehicle: one follower gets out (same mechanism as `Command::Eject`, on
  `Vehicle::passengers`) ([huts-and-training.md "Done"](../specs/huts-and-training.md#done)).
- [ ] A hut standing when a level loads starts breeding cold (`buildings_from_level` → `Building::new`). Guess, to
  check live: such huts are already well along (maybe ~80 % of the target); if confirmed, seed `breed` there only
  ([huts-and-training.md rule 5](../specs/huts-and-training.md#rules)).
- [ ] Star animation where a bred brave appears ([huts-and-training.md rule 5](../specs/huts-and-training.md#rules)).
- [ ] Damage while a hut grows ([ours], unsure): the growing part takes damage first, then the hut falls back a size
  ([huts-and-training.md rule 6](../specs/huts-and-training.md#rules)).
- [ ] [spec] Who fetches and builds when a hut grows or is repaired: its own occupants automatically, or braves sent
  by hand ([huts-and-training.md "Open questions"](../specs/huts-and-training.md#open-questions)).
- [ ] [spec] Training huts (the code: 5 slots, admission every 16 turns, all trained at once, pop3-rev-analysis.md
  "Burning, flooding, attacks and moving ground"): one at a time or five together in play, and the 100-turn spacing
  the store rule cannot give -
  one live log of a fresh warrior hut's cost/store/occupants first ([huts-and-training.md "Training huts"](../specs/huts-and-training.md#training-huts)).
  Then: the queue's ripple (2 turns per rank), those already of the hut's kind letting the others pass.
- [ ] Training, the rest: the computer players' cost (`CP_` 1000) once tribes have a controller; the trainee's
  queued orders given to the new unit; damage cancelling the queue and sending the trainee out
  ([huts-and-training.md "Training huts"](../specs/huts-and-training.md#training-huts)).
- [ ] `game_core::balance`: `Balance::from_constants` (from `pop3_format::constants`, as `SpellStats`); the wood
  topic (`BuildingKind::wood_cost`, tree regrowth) still plain constants; `Balance` in the desync checksum
  ([huts-and-training.md "Balance and game turns"](../specs/huts-and-training.md#balance-and-game-turns)).

## Reincarnation site
- [ ] The levelling as the original: a 5-cell disc grown over about 21 turns (ours instant, radius 3, blend 4),
  acting on enemies, trees and swamps; the wildmen's conversion flash. Mind the torus-wrap regression on
  `levl2010.dat` ([buildings.md "Reincarnation site"](../specs/buildings.md#reincarnation-site-the-build-ritual)).
- [ ] Site levelling (pop3-rev-analysis.md "Flattening jobs, levelling and plans"): it wraps correctly; only the 45
  cells of distance rings 0-3 (about 3.5 cells) are levelled, each at most 128 a turn.
- [ ] Pillar rise as traced (256 below, +16 a turn for 16 turns) instead of `RISE_DEPTH`/`RISE_SECS` guesses; a
  replaced pillar is an ordinary full one, and the site never relocates to a dead shaman's position
  (pop3-rev-analysis.md "Flattening jobs, levelling and plans").
- [ ] Check the level 7 intro flyby and the site-build input lock do not fight over the camera.
- [ ] The levelling ring's small sparkles live out their 6 turns instead of going with the levelling.
