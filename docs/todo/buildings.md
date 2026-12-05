# Buildings backlog

Open work on buildings, huts and training huts. Facts and traced behaviour: [buildings.md](../specs/buildings.md),
[huts-and-training.md](../specs/huts-and-training.md). Priority tier: 1 (see [TODO.md](../../TODO.md)).
Tick/remove an item in the commit that does it; add what you leave undone.

## Placing plans
- [ ] Shift + right click while a plan is held removes a plan of the player's under the cursor (ours puts the held
  plan away); the guard post's own marks ([buildings.md "Blueprint"](../specs/buildings.md#blueprint)).
- [ ] Blueprint: tune `STEEP_SPREAD` (200, placeholder); check the door side (local -z) of kinds other than the boat
  hut against the original objects ([buildings.md "Blueprint"](../specs/buildings.md#blueprint)).
- [ ] [spec] Spacing between buildings: ours refuses walls sharing a side (`placement::walls_touch`, read off the
  levels' layouts). Trace the original's own placement rule (candidate: the shape mask's ring bit 0x4) and whether
  it keeps the walls or the footprints apart ([buildings.md "Blueprint"](../specs/buildings.md#blueprint)).
- [ ] [spec] Check the facing of kinds other than the boat hut against the game, and the cells each footprint takes
  (used by the walking mask) ([buildings.md "Simulation"](../specs/buildings.md#simulation-done-game_corebuilding-view-only)).

## Construction
- [ ] Construction pace as the original: the client draws the stage from the wood stock already; the simulation
  still runs on `JUMP_TICKS`/`BUILD_TICKS`/`JUMP_STEP` and the `wood_on_the_way` throttle. Move it to the stock
  formula, the per-type costs and the half-the-braves fetch budget ([buildings.md "Building it"](../specs/buildings.md#building-it-design-deterministic-integer-state)).
- [ ] [spec] Whether braves gather and watch the site before flattening, and whether one jump per point is the
  game's rule ([buildings.md "Building it"](../specs/buildings.md#building-it-design-deterministic-integer-state)).
- [ ] Idle braves join plans by the traced rule (idle counter 256 then every 128, first unbuilt plan of the tribe in
  creation order within 16 cells, 48 for computer tribes) instead of ours (`tend_auto_work`, 3 cells, 4 workers);
  bring `BuildingKind::max_braves` in line with the traced maxima; computer tribes' idle brave/shaman entering the
  first house with room within 16 cells ([buildings.md "Blueprint"](../specs/buildings.md#blueprint)).
- [ ] [spec] Is the original's idle-unit work-site search really AI-only? A player recalls a human tribe's idle
  brave joining a site; ours does it for the player ([huts-and-training.md rule 8](../specs/huts-and-training.md#rules)).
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
- [ ] [spec] Units inside a building are hidden but still box-selectable: check what the original allows.

## Drawing
- [ ] Generated kit: real per-part meshes revealed/hidden whole by `used / wood_cost` both ways instead of the
  height-sorted triangles; then damage/fire/rubble states, working-production animation, hut style variants and
  add-ons ([buildings.md "On screen"](../specs/buildings.md#on-screen-client-buildingsrs)).
- [ ] Site visuals: update views per building (stable ids) instead of redoing them all on any change; compare the
  part order and structure with the original; chimney position per hut model; busy look for kinds other than huts
  and towers; the door pile drawn as a stack.
- [ ] [spec] Is the temple the prayer hut object? Reconversion, wall, gate and guard post have no object.
- [ ] [spec] Villager hut style (3 styles in the objects, style 0 always drawn): what picks it.
- [ ] [spec] General model 9 "building add-on" (91 of them, each near a medium/large hut of the same owner): what it
  is (hut extension?), then draw it ([buildings.md "Simulation"](../specs/buildings.md#simulation-done-game_corebuilding-view-only)).
- [ ] Building debris: the dust puff and sound 0x13 where a piece lands (a splash in water) ([buildings.md
  "Explosion"](../specs/buildings.md#explosion-drawn)).
- [ ] [spec] Burning building: whether a second, untraced mechanism also drives a building-local flame intensity
  besides the door companion fire ([buildings.md "Damage and repair"](../specs/buildings.md#damage-and-repair)).
- [ ] [spec] Flooded sinking: the original's lean target, oscillator and final spiral/splash flourish (ours an
  approximation, no flourish) ([buildings.md "Foundation"](../specs/buildings.md#foundation-done-game_corefoundation)).

## Damage
- [ ] [spec] Attacking buildings ([combat.md "Attacking a building"](../specs/combat.md)): whether occupants come out
  one per turn or all at once (ours: all onto the porch); enemies on a plan's cells counting as its people; the
  partial explosion's flying faces; the jitter ±2 units (ours tilts); the player warned once; whether Firestorm's
  blast wears buildings like Blast ([buildings.md "Damage and repair"](../specs/buildings.md#damage-and-repair)).
- [ ] Ashes ([combat.md "Ashes"](../specs/combat.md)): the hover text ("damaged ground", our words), the long damage
  smoke over them, the whirlwind's destruction.
- [ ] [spec] Damage from moving ground (level 10's atlantis island: buildings back missing 1-3 pieces): check
  whether the rise runs an Earthquake-type shake (the likely match), and whether repairs need fetched wood
  ([buildings.md "Damage and repair"](../specs/buildings.md#damage-and-repair)).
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
- [ ] [spec] Training huts: one at a time or five together, and the 100-turn spacing the store rule cannot give -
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
- [ ] [spec] Does the original's 5-cell levelling reach across the torus wrap?
- [ ] Pillar rise as traced (256 below, +16 a turn for 16 turns) instead of `RISE_DEPTH`/`RISE_SECS` guesses; a
  replaced pillar as a smaller version; site relocation to a dead shaman's last position.
- [ ] Check the level 7 intro flyby and the site-build input lock do not fight over the camera.
- [ ] The levelling ring's small sparkles live out their 6 turns instead of going with the levelling.
