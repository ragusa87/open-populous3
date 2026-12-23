# Buildings backlog

Open work on buildings, huts and training huts. Facts and traced behaviour: [buildings.md](../specs/buildings.md),
[huts-and-training.md](../specs/huts-and-training.md). Priority tier: 1 (see [TODO.md](../../TODO.md)).
Tick/remove an item in the commit that does it; add what you leave undone.

## Placing plans
- [ ] The guard post's own marks while its plan is held (rev/ui.md "Holding a building plan";
  [buildings.md "Blueprint"](../specs/buildings.md#blueprint)).
- [ ] Blueprint: check the door side (local -z) of kinds other than the boat hut against the original objects
  ([buildings.md "Blueprint"](../specs/buildings.md#blueprint)).
- [ ] A refused plan's message as the original (rev/buildings.md "Building placement: spacing, facing, footprints,
  styles, add-ons"): only after a refused click, shown at once by the pointer, kept while the pointer stays on that
  cell, gone when it moves to another (ours: shown all the time the spot is refused).
- [ ] A computer tribe's building spot as the original (rev/ai.md "Worker selection and building sites"): the first
  acceptable cell on a fixed square spiral out from the AI home point (up to 2000 cells, 3500 and open water at the
  launch cell for a boat hut), on the side `SET_BUILDING_DIRECTION` allows, reachable on foot from home, one random
  facing per search (ours: 48 random cells within 8 of its base, facing 0).
- [ ] Facing and footprints (same section): every kind rotates through 4 shapes from `objects/shapes.dat`; door
  side by facing 0 -z, 1 -x, 2 +z, 3 +x; facing per kind kept for the session, Space turns it (sound 0x26), world
  space. Footprints: huts/warrior/vault 3 x 3, tower/guard post 1, spy 2 x 2, temple 3 x 4, firewarrior 4 x 4, boat
  hut 7 cells, balloon hut 17 cells; check ours against the shape masks.

## Construction
- [ ] Plan jobs as the original (rev/buildings.md "Flattening jobs, levelling and plans"): handed out every 16 turns, by
  conditions ours skips - at most the type's cap of levellers, scenery on the footprint cleared, own non-workers moved
  off it, enemies and vehicles on it waited for.
- [ ] Levelling jump timing as the original (rev/buildings.md "Flattening jobs, levelling and plans"): 3 turns'
  wait, a 4-turn jump, the pull on the next turn (8 turns a pull); ours `unit::JUMP_TICKS` waits 3, jumps 10. A shaman
  or a brave holding wood waits 6 and makes a one-turn hop instead. (The gathering circle's centre, the
  footprint's middle, already matches.)
- [ ] Computer tribes' idle brave or shaman entering the first own house with room within 16 cells, and their slow
  join sweep (every ~1024-1279 turns, a plan below a quarter of its hand cap) ([buildings.md
  "Blueprint"](../specs/buildings.md#blueprint), rev/buildings.md "Repairs: who rebuilds a damaged building").
- [ ] Wood claimed across sites: two sites' braves can head for the same piece; braves of another task may take
  wood a site counts on. Refine the dispatch (nearest brave per piece, gatherers vs builders).
- [ ] CC0 sheets: a jump pose for flattening (`Pose::Jump` falls back on arms up) and a hammer pose (`Pose::Hammer`
  falls back on idle). Needs asset authoring.
- [ ] Walls: a boat hut's jetty side stays open to boats, to check with vehicles ([buildings.md "Walking around buildings"](../specs/buildings.md#walking-around-buildings)).
- [ ] The design note "a unit standing on a new site's footprint is moved to the nearest free cell" is not done
  ([buildings.md "Walking around buildings"](../specs/buildings.md#walking-around-buildings)).
- [ ] Units inside a building (rev/buildings.md "Flattening jobs, levelling and plans"): the drag box never
  takes housed people (they are off the map), except a drum tower's occupant; stored groups, the Followers page's
  Housed row and Shift-click on a type do select them; a single click cannot.

## Drawing
- [ ] Generated kit: real per-part meshes revealed/hidden whole by `used / wood_cost` both ways instead of the
  height-sorted triangles; then damage/fire/rubble states, working-production animation, hut style variants and
  add-ons ([buildings.md "On screen"](../specs/buildings.md#on-screen-client-buildingsrs)).
- [ ] Site visuals: update views per building (stable ids) instead of redoing them all on any change; compare the
  part order and structure with the original; chimney position per hut model; busy look for kinds other than huts
  and towers; the door pile drawn as a stack.
- [ ] Building models (rev/buildings.md "Flattening jobs, levelling and plans"): the temple is the prayer hut
  in
  the tribe's colour; the guard post is the camp fire; reconversion has none (probably nothing drawn); wall and
  gate point at empty model slots.
- [ ] Building add-on, general 6/9 (same section): the level files' add-ons are skipped at load; a medium or large
  hut makes its own with chance 6/16 (one of objects 51-53 on a shape slot point, the hut's facing), built along
  with the hut, passed on when it grows, deleted with it. Draw it that way, not from the level files.
- [ ] Building debris: the splash where a piece lands in water ([buildings.md
  "Explosion"](../specs/buildings.md#explosion-drawn)).
- [ ] Burning building's fires from the shape file (rev/fire.md "A burning building's fire points"): read the
  shape record's 6 points (x, multiplier, z bytes at +0x1A, 32-unit steps from the shape grid's corner, all-zero =
  none) instead of `Building::fire_points`' guesses, scale each flame by its multiplier + 1 (32 = a spell fire's),
  135 turns each, 8 more than the building's 127-turn burn, and left burning if the building goes.

## Damage
- [ ] Attacking buildings (rev/combat.md "Burning, flooding, attacks and moving ground"): flying faces by
  the stage lost ([combat.md "Attacking a building"](../specs/combat.md)).
- [ ] Ashes ([combat.md "Ashes"](../specs/combat.md)): the long damage
  smoke over them, the whirlwind's destruction.
- [ ] Moving ground, level 10 (rev/combat.md "Burning, flooding, attacks and moving ground"): no shake; the
  island's buildings are deleted when it sinks and re-created when it rises, one build stage short (small hut at
  stage 2, medium and large at 1), rising 4 a turn from 1100 below over 275 turns with a rumble, then repaired with
  fetched wood as usual ([buildings.md "Damage and repair"](../specs/buildings.md#damage-and-repair)).
- [ ] Effects 89 atlantis set / 90 atlantis invoke (level 10): sink the island at start, raise it back when the
  stone head trigger fires; effect 83 boat hut repair.
- [ ] Sea-level leftovers: shore cells' sub-cell land masks (14 shapes), sea drawn at the ripple height everywhere,
  the land-locked sea-level point raised to 1, the boat hut pulling its footprint's water part to sea level (needs
  the shape table's water cells) ([buildings.md "Simulation"](../specs/buildings.md#simulation-done-game_corebuilding-view-only)).

## Huts, towers, training
- [ ] A hut standing when a level loads starts breeding cold (`buildings_from_level` → `Building::new`). Measured
  (rev/buildings.md "Breeding"): it starts like a just-completed hut, `breed = target - 54`, so an empty hut sends
  out its first brave about 108 turns in (level 1: turns 105 and 108); seed `breed` there
  ([huts-and-training.md rule 5](../specs/huts-and-training.md#rules)).
- [ ] The original's star where a bred brave appears (rev/buildings.md "Breeding"): at the hut's door point, not on
  the brave, `hfx0-0.dat` alpha sprites 1441-1448 looped one frame per drawn frame, 16 turns, sound 0x28 for the
  local player's tribe (ours: our own gold star on the brave, 8 turns).
- [ ] Damage while a hut grows ([ours], unsure): the growing part takes damage first, then the hut falls back a size
  ([huts-and-training.md rule 6](../specs/huts-and-training.md#rules)).
- [ ] Hut pre-gathering as the original (rev/buildings.md "Who builds the next size"): the brave drops its load as
  wood piles at the hut's door before going back in (ours: kept in hand, delivered to the next size's site); the
  wood search walks each ring in `data/MWSEARCH.DAT`'s order from the side opposite the door, +z -> +x -> -z -> -x
  (ours: clockwise from straight out of the door).
- [ ] Training queue, late arrivals: someone let in while another is still walking in restarts its order and joins the
  back of the queue (rev/buildings.md "The queue at the door"); ours only lets one walk in at a time.
- [ ] [spec] A specialist inside an idle training hut gives way to a brave waiting (rev/buildings.md "The queue at
  the door"): not checked live (send a warrior into an empty warriors' hut, then a brave).
- [ ] `game_core::balance`: `Balance::from_constants` (from `pop3_format::constants`, as `SpellStats`); the wood
  topic (`BuildingKind::wood_cost`, tree regrowth) still plain constants; `Balance` in the desync checksum
  ([huts-and-training.md "Balance and game turns"](../specs/huts-and-training.md#balance-and-game-turns)).

## Reincarnation site
- [ ] The levelling's two flags as the original (rev/worship.md "Levelling"): the site build/rebuild converts
  wildmen and hurts nobody; only the levelling a dead shaman's spirit makes 5 turns before her rebirth (her tribe without a
  living shaman, still with people) hurts enemies, and converts nobody (ours: both, always). It sets alight every
  tree, plant and wood piece on the ground not already burning, with no wood test (ours: every tree standing with
  wood).
- [ ] Check the level 7 intro flyby and the site-build input lock do not fight over the camera.
- [ ] The levelling ring's small sparkles live out their 6 turns instead of going with the levelling.
