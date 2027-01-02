# Buildings

## Simulation (done: `game_core::building`, view only)
`GameMap::buildings`: `Building { kind, owner, x, z, facing }` from an original level's things of kind 2
(`buildings_from_level`): model = type, owner = tribe (255 = neutral), position in world units, facing in eighths
of a turn (`Thing::facing`, from the `i32` angle at byte 7, 2048 = a full turn; only quarter turns in the files).
In the files a building always sits **exactly on a cell corner** (x, z multiples of 512), unlike other things (cell
centres). The levels are already flattened around them (equal heights over the vertices around that corner):

| Buildings | Flat area |
|---|---|
| huts 1-3, temple, warrior, firewarrior training, airship hut | vertices -1..+2, i.e. 3 x 3 cells |
| drum tower, boat hut | only the cell at the corner (vertices 0..+1) |
| spy hut | vertices 0..+2, 2 x 2 cells (17 of 17, every facing) |
| vault, prison | vertices -2..+3, 5 x 5 cells (23 of 24) |

Whatever the facing, the centre is half a cell off the stored corner (x + 256, z + 256), a whole cell for the spy
hut (`BuildingKind::centre_shift`, `Building::centre`). `Building::flatten` and the view centre the building
there.

The other bits seen in the files and the editor:
- The editor rotates buildings by quarter turns.
- Each of the 91 general things of model 9 ("building add-on", no data) sits within about 2 cells of a medium or
  large hut of the same owner: probably a hut extension (unverified).
- The level header's `BuildingsAvailable` has bit N = building model N (see level-format.md).

Types by model, as numbered in the original's
scripts: 1-3 villager hut size 1-3, 4 drum tower, 5 temple (preachers), 6 spy, 7 warrior, 8 firewarrior training,
9 reconversion, 10 wall, 11 gate, 13-14 boat hut, 15-16 airship hut, 17 guard post, 18 vault of knowledge,
19 prison; others `Other(model)`. Level 19 (two tribes' villages of huts 3 and drum towers, a temple, training
huts, a boat hut) and level 1 (a neutral model 18) fit it. When the map loads, each building levels its
footprint (`BuildingKind::footprint`: a rectangle measured from its original object, half size and shift in its own
frame, world units; the boat hut's jetty left out), turned with its facing (`Building::flatten` =
`Heightmap::level_rect`): height points inside take their average height (at least 64, so never sea nor shore),
those within a cell around it are pulled halfway, except sea, which stays sea (a boat hut keeps its water on the
jetty side). Then the reincarnation sites level their disc (`level_around`, 3/4 cells, at least 32). Level 4 has a
hut on a sea-level shore: it now stands on sand; level 19's boat hut keeps the inlet its jetty points into.
Sea, as placement and walking read it (rev/terrain.md "Sea, shore and land" [exe]): a height point is sea only
when it and its 8 neighbours are at sea level (`Heightmap::is_water`), a cell open sea when its 4 corners are, and
the ground shader draws water from the same rule (`terrain_texture::looks_like_sea` = `unit::is_sea`). The original
also has, not done here: 14 shore shapes with sub-cell land masks (a shore cell is land only in a 128-unit band along
its land corners; ours walks and drowns per whole cell); sea points drawn at the ripple height everywhere (ours lifts
the water near the coast only, `ground_material::drawn_water_lift`); a land-locked sea-level point raised to 1; the
boat hut pulling its footprint's water part to sea level whatever its height (our footprint leaves the jetty out: it
needs the shape table's water cells, objects.md) - probably what turns level 19's height-1 inlet into sea in the
original (to confirm live).
Construction state (`Building`): `used` pieces of wood, `flat`, `dismantling`, `inside` (units in), `shaking`
(ticks left after a hit), `stock` (wood on the pile by the door, not built in yet), `level` (the height a plan's
footprint is flattened to); `Building::stage` works out Blueprint (not flat) / UnderConstruction / Built /
Dismantling from them, and `BuildingKind::wood_cost` / `max_braves` hold the cost table below. Level buildings
load as Built. A vault of knowledge also loads its `reward` (`Reward::Spell` / `Reward::Building`,
`building::vault_reward`): the discovery of the library trigger on its cell (level-format.md "Vault of knowledge");
all 23 vaults of the levels have one, none of the other buildings; with the gauge and phase of `game_core::vault`
(worship.md), its door and top drawn from them. Not prayed at nor granted yet. Braves build plans placed in the game (see "Construction"); nothing else changes the state over
time yet, and there is no health. Sandbox > Buildings (`GameMap::sandbox_buildings`, an island of radius 48 cells): south, one of
every model 1-19 for the player and a few red ones; north, one row per buildable kind in each `showcase_states`
column (blueprint, under construction at 0, 1/3, 2/3 and all but one piece, built, dismantling at half, attacked,
people inside); east, free ground with 8 braves, a pile of 12 wood pieces and 6 trees, to try construction on.

## On screen (client, `buildings.rs`)
Centred on the terrain (`Grounded`) and leaning with it (`grounded::Tilted`: its up follows the drawn ground
normal over 1 cell either side, slopes and the planet's curve, so no side sinks in), turned by the facing
(`facing_yaw`).
- With the original files: the original object (`building_object`: huts `catalog::villager_hut` in their style, drum
  tower, temple = prayer hut, spy/warrior/firewarrior training, boat and airship huts in the owner's colours,
  neutral ones blue; vault = pyramid of knowledge, prison), textured from the level's theme atlas (theme 0 on maps
  without one), cut-out texels see-through, faces drawn from their front only (back faces culled, objects.md
  "facs"). `building_object` is deliberately bank-invariant: it maps a `BuildingKind` to a fixed, named bank-0
  catalog constant, never a raw level-encoded model number, so a building looks the same regardless of the
  level's own object-bank byte (objects.md "Banks": we stay on bank 0; only trees differ per bank).
- Otherwise, and for named types without an identified original object: the generated kit in
  `assets/3d/buildings/` (16 models: all named kinds; the three hut sizes are the artwork repository's own models, brought
  to the same contract, the others made by our script). Procedurally textured clay,
  timber, thatch and stone with only the `Tribe` material recoloured (grey when neutral).
  `generated_buildings.rs` reads embedded GLB Body/Scaffold meshes into the same `MeshData` stage path;
  material colours become linear vertex colours, multiplied by a shared 512 x 512 grayscale surface atlas.
  `TEXCOORD_0` supplies face-projected UVs; padded tiles and five mip levels keep surfaces readable at distance.
  Each GLB links the atlas next to it, `surfaces.png`, for Blender. Geometry is already in cell units, entry local -z,
  boat piers +z. See [asset inventory](assets.md) and [authoring contract](../../assets/3d/buildings/README.md).
  Reconversion, wall, gate and guard post have no original object and no use in the levels: the generated models
  stand in for them even with the original files (objects.md). The temple is drawn as the prayer hut object
  (unconfirmed). Villager huts have 3 styles in the objects: each hut takes one when it is added
  (`Building::style`, `building::hut_style`; rev/buildings.md "Building placement: spacing, facing, footprints,
  styles, add-ons": `rand % 3` at creation, re-rolled at every level load, kept when it grows) [ours: drawn from its
  id rather than the game's random numbers]. The generated kit has one style.
- Only unknown model IDs (e.g. 12) or an invalid bundled model keep the labelled diagnostic box,
  1.6 x 0.8 x 1.6 cells. Generated maps still show buildings only in Sandbox > Buildings.

By stage (`Building::stage`, client `construction.rs`):
- Blueprint: the same white mark as the Build tab's blueprint (`blueprint::mark_mesh`), draped on the ground and
  redrawn every frame, no model.
- Under construction, dismantling or damaged, an original model as the original draws it [exe, measured]
  (rev/buildings.md "Drawing a building by stage"; `original_models::staged_object_mesh`): no beams from edges
  and no height cut. Its stage (0-3, `construction::construction_stage`: `(stock × 4 - 1) / (cost - 1)` in wood,
  a hut 0, 1, 2) picks the faces its per-face stage byte (objects.md `facs` byte 59, `Face::at_stage`) shows then,
  some of them in plain wood: atlas tile 250 over the whole face, a wooden border round a see-through middle, so
  such a face is drawn as the beams along its edges. Later stages give those faces their own texture and add the
  walls, then the roof once built. Their inner side is drawn in the model's own textures (a copy pushed 0.006
  cells along each face's normal, `pushed`, so two faces back to back on one plane do not flicker).
- Under construction and dismantling, the generated kit and the unknown-ID box (ours, kept): the generated kit's
  authored timber scaffold (the box: corner posts and a ring per piece of wood) with the built part of the model
  inside it (`built_part`: its triangles sorted by height, the lowest `used / wood_cost` of them; the box stacked
  in one layer per piece), so it fills from the ground up, one band per piece, its inner side in the plain tribe
  colour so the inside is not seen through the structure. Generated material colours and texture UVs survive the
  triangle selection; timber frames share the atlas. This height sort only approximates the part-by-part reveal
  "Building it" asks for: a part can show half cut, and nothing reads as a distinct stage of the building (reported
  live as construction and destruction looking "off" next to the original). The mechanism needs no new trace: real
  per-part kit meshes keyed to the piece count the simulation already tracks (`used` / `wood_cost`), whole parts
  shown or hidden in that order both ways, then damage/fire/rubble on top.
- Built: the whole model.
- Attacked (`shaking` > 0, someone inside damaging it): the model (not the structure) rocks about its base, the
  walls move and the base stays: a blow every 0.7 s tilts it by up to 0.012 rad, a quick wobble dying out before
  the next, in a new direction each time (`blow_tilt`).
- A built building people stay in (huts, drum towers: `BuildingKind::capacity`) with people inside (`inside` >
  0): grey puffs rise from the middle of its highest points
  (`construction::chimney`, the top of the roof; where the model has a node named `Chimney`, there instead: on our huts the
  highest point is the flag, `generated_buildings::chimney`), growing and drifting, then shrinking away (`effects::CHIMNEY`). Other kinds show
  nothing for busy yet.
- Torches: a built building's flames burn, animated like the camp fire's (`flame.rs`, see "Camp fire"; each
  building starts at its own frame), and cast no shadow. Original objects: their blended faces (tile 92, see
  [objects.md](objects.md) "Blended faces") are left out of the model, its structure and its built part, and drawn
  as the flame instead: the firewarrior training hut's 2 torches, the prayer hut's (temple) 4. Under construction
  or dismantling, no flame. Generated kit: two crossed flame boards, 0.7 cell, standing on each bowl of the
  firewarrior hut's braziers (`generated_buildings::flame_bases`), around the kit's static ember cone.
Kit meshes are made the first time one shows and shared per kind and owner: the built model and the timber frame
(a built building never paints its frame); the built part under construction is made per building.
Views are rebuilt only when the map resource changes; once the simulation changes buildings during ticks they
need stable ids and updates per building.

What huts and training huts do once built: [huts-and-training.md](huts-and-training.md).

### Towers
A drum tower holds one unit (going in: `game_core::enter`), which gets a longer reach from there and nothing else
changes: a firewarrior throws `firebolt::TOWER_CELLS` (4) cells farther, reloading in `RELOAD_IN_TOWER` turns
("Firewarrior fire" [exe]); the shaman casts a third farther (`cast_range::range`); a preacher preaches over 5 x 5
cells round its door instead of 3 x 3 (combat.md "Sermon").

What it watches (`game_core::tower`, rev/ui.md "Alerts, group numbers and tower coverage", "Watchtower sentry scan and
alarm", "Call to arms: who answers"): the cells within `coverage_radius` (`<TYPE>_DT_RADIUS` of its occupant, up to
half more with the height it stands at) of it: the disc dx² + dz² < (radius + 1)² round the tower's cell, wrapping
round the map, cells holding a building included.
- Each person is looked at every 16 turns: another tribe's, alive, not allied, not invisible, in the local player's
  coverage (a spy disguised as the player's only in a spy's tower) is the tower alert (`GameMap::tower_alert`) for 96
  turns. A new sighting moves an alert still up to the new person (the one it holds never renews it); it ends early
  when the held person is gone or fighting.
- Call to arms (`B`, `Command::CallToArms`; the scripts' `CALL_TO_ARMS`): around each of the tribe's towers with a
  warrior up it, the tribe's people on its covered cells, and the people inside huts there, go for a fight by the
  tower's door: each the nearest enemy in the square of cells round it, 2 less each way than the tower's radius
  (`tower::by_the_door`, rev/ui.md "How far they look"). Any person type answers (the shaman too, not the tower's own
  warrior); not those fighting, burning or dying, inside other buildings, or carrying out an attack, preach or vault
  order. [ours] (`GameMap::call_to_arms`): they choose once, at the call (the original looks every 4 turns until nobody is
  left), and someone with nobody to fight there keeps doing what it did.

## Construction
Only these are built and taken apart by braves: villager hut (placed at size 1, it grows later), drum tower, the
training huts (warrior, firewarrior, temple = preachers, spy), boat hut and airship hut. The reincarnation site,
prison, vault/pyramid of knowledge and totems can never be built nor dismantled.

### Build tab (HUD)
Like the Spells tab: one tile per buildable kind, per tribe `Availability` (Hidden / Discoverable "?" / Available),
taken from the level (`.hdr`) and unlocked by triggers. Clicking an available tile picks a blueprint.

Done (a click picks the blueprint, see below): `game_core::build_book::BuildBook`, the original panel's 8 kinds (`BUILDABLE`: hut,
drum tower, temple, spy, warrior and firewarrior training, boat hut, airship hut). `BuildBook::from_level`: the
header's `BuildingsAvailable` (hut = model 1, boat hut 13, airship hut 15) are Available, building discoveries
(`DiscoveryType 2`, any hut size = the hut) not yet available are "?". Stored per player as `GameMap::tribe_state[owner].buildings` (`tribes::TribeState`)
(original levels; generated maps and sandboxes: all available). The campaign is consistent: each level discovers one kind that
the next level's header has (warrior hut 1 -> 2, temple 3 -> 4, drum tower 4 -> 5, firewarrior 8 -> 9, boat hut
9 -> 10, spy 12 -> 13, airship hut 13 -> 14). Models 12 ("curr OE slot") and 17 (guard post) are set in many
masks but are not on the panel; 18 and 19 (vault, prison) are always set and never built. Client: `hud/build.rs`,
tiles named (`panel_name`), "?" for discoverable, empty slot for hidden, hover describes. A last tile, always
available, is the camp fire (see "Camp fire"). Icons are drawn, indexed in the cursor's order, which is right: the
original stores each button's own sprite id, in that order (temple 1032, firewarrior 1031), so the index is not the
slot index and must not be shifted (rev/ui.md "Build panel building buttons"). The "?" is drawn alone, not
over the gold 1037+k. Not drawn: the blinking sparkle (sprite 350) of availability 3, its meaning not known.

### Blueprint
- Follows the cursor as a white mark drawn on the ground, the building's footprint draped over the terrain
  heights, with an arrow showing the door side (the facing).
- Space turns it a quarter turn (facing + 2).
- On the planet view it follows the globe's cell under the pointer instead, drawn as cells over the globe and
  placed by a left click the same way (ui-and-editor.md "Planet view").
- Parts of the footprint that cannot be built on are drawn red: sea, another building or construction site, a tree
  that still has wood (size > 0), unexplored land. Any red part blocks placement. All of it is red when the plan as
  a whole is refused (`placement::plan_refused`, rev/buildings.md "Building placement: spacing, facing, footprints,
  styles, add-ons" [exe]):
  - a footprint cell's corners differ by more than 160 in height (smaller unevenness is fine, the braves flatten it);
  - a footprint cell would be, or touch, even by a corner, another building's or plan's (another tribe's drum tower
    plan may be touched): a free cell always runs between two buildings, so walkers pass;
  - its door's cell is on another building, blocked by an object, on the coast, or too steep for anyone to stand on
    (`placement::door_refusal`; rev/buildings.md "Building placement: spacing, facing, footprints, styles, add-ons"
    [exe]; that "steep" is the walkers' limit there is a guess), or it would stand on another's door [ours] (an
    install's door points can lie two cells from our walls, past the free cell);
  - no own complete building (or medium or large hut still building) nor own reincarnation site exactly 4 cells
    from a footprint cell (7 too for a boat hut); drum towers and walls may stand anywhere;
  - the tribe already has 80 buildings and plans;
  - a boat hut has its jetty side off the sea or its door side off the land (its blueprint turns itself to fit); any
    other kind has sea in the cells around its footprint.

  The sandboxes skip the distance to an own building and the 80 [ours, `GameMap::build_anywhere`]. A hut growing in
  place checks only the ground and the spacing.
- A left click on a valid spot places it (`Command::PlaceBuilding { player, kind, x, z, facing, braves }`): the
  blueprint stays drawn on the ground as a construction site, a `Building` with a `stage` (Blueprint / Under
  construction / Built / Dismantling) and its wood counts. A size-0 tree under it stays invisible and does not grow back while covered.
- As the original (rev/ui.md "Holding a building plan" [exe]; `blueprint::keeps_holding`): a plain click
  places it and stops holding the plan; Ctrl or Alt + click keeps it for another (walls stay held anyway); a
  refused spot plays the "wrong" buzz (0x25) and keeps it, and why it is refused stands by the pointer at once,
  until the pointer leaves that cell (`placement::refusal`, the original's reasons and order, our words;
  `blueprint::RefusedAt`; rev/buildings.md "Building placement: spacing, facing, footprints, styles, add-ons"); a placed one the stamp
  (0x24), a turn (Space) its sound
  (0x26); right click or Esc puts it away (Esc then does not pause the game); Shift + right click keeps it and
  removes the player's plan (or camp fire) under the cursor (`selection::shift_right_click`). Not done from that
  section: the guard post's own marks.
- Plans placed in a row are built in turn by the selected braves (rev/buildings.md "Several plans at once: built in
  turn" [exe]; `Blueprint::in_turn`, `GameMap::chain_build`): the first since the Build tab's tile was clicked replaces
  their orders, the next are chained, the last plain click's too; at most 8, later ones are laid with nobody sent. A
  brave whose turn comes at a full site goes on to his next plan and walks to the full one after them all; a cancelled
  plan is skipped. Selected people who are not braves go to the first plan's door [ours]. A plan in a brave's chain
  does not go for want of workers [ours].
- The braves selected when placing are assigned to it. Later, selecting braves and clicking the site assigns them
  (`Command::Assign { player, site, units }`).
- A site needs at least one assigned brave to progress (none: it just waits); each kind has only a maximum.
  The original differs (rev/buildings.md "Measured on level 1: a warrior hut built by 6 braves", measured):
  with no brave selected, idle braves take a plan by themselves. Each person keeps an idle counter, +1 a turn while
  standing idle; at 256, every turn, a brave outside any building joins the FIRST plan of its own tribe (plan
  creation order, not the nearest) that is not built yet, has fewer workers than its kind's maximum, and lies within
  16 cells (squared whole-cell distance, wrapping; computer tribes 48 cells) - joining is our `Command::Assign` for
  that one brave; if none qualifies the counter goes back to 128 (retry every 128 turns). Housed people never join.
  Maximum workers by kind [exe]: hut 4/6/8 by size, drum tower 9, temple 14, spy hut 12, warrior hut 12,
  firewarrior hut 12, reconversion 14, wall 2, gate 9 (the idle cap of the "Cost" table below). The same helper, computer tribes only: an idle brave or shaman enters the first own built house with a
  free slot within 16 cells. Ours: the idle join as traced (huts-and-training.md rule 8, `tend_auto_work`); the
  computer tribes' house-entering half for braves only (`tend_auto_housing`; the helper's own first test leaves the
  shaman out, whatever its last branch says). More
  braves work faster: each flattens, fetches and builds on its own, so the work is shared between them.
- More braves than the site's maximum: the first ones (by unit id, deterministic) up to the maximum are assigned,
  the others walk to the site and stand idle, not assigned.

Done:
- `game_core::placement`: `blocked_at(map, point)` (Sea: drawn height < 1; Building: `Building::covers` its turned
  footprint; Site: within `SPAWN_FLAT_RADIUS` of a reincarnation site; Tree: a cell with a tree that has wood; Campfire: its cell; Totem: within
  `worship::TOTEM_MARGIN` of a totem not sunk yet, `GameMap::totem_at`),
  `too_steep`, `shore_ok`, `too_close`, `too_far`, `at_most`, `plan_refused` (all of them), `can_place` (the ground
  and the spacing) and `can_plan` (a new plan: those, near enough, not too many).
- Boat hut (`shore_ok`): its jetty is local +z, its door local -z (all 11 boat huts of the levels: only sea within
  2.5 cells past +z, land past -z). A cell past the jetty side, the middle and at least one corner must be sea (a
  loaded level's levelling lifts one corner of level 10's hut off the sea); a cell past the door side, no sea.
  `best_facing` turns a boat hut blueprint to the first quarter turn from the player's that fits. Tests cover each
  coast of an island, inland / at sea / a thin spit, other blockers, and every boat hut of the original levels
  when an install is found.
- Client `blueprint.rs`: a click on an available Build tab tile picks it (white border; picking a spell puts it
  away and the other way round). Over the map it snaps to the nearest cell corner like the levels' buildings and is
  drawn centred as they are, on a grid through the terrain's cell lines every quarter cell, split along the cells'
  own diagonal, so it lies exactly on the drawn triangles (no terrain poking through on hills), with a door arrow
  out of the local -z side (the boat huts' land side; other kinds unverified); vertices red where `blocked_at`, all
  red when `too_steep` or a boat hut is off the shore, arrow red when any part is. Boat huts turn themselves
  (`best_facing`).
  Space turns it (and no longer looks at the shaman meanwhile), right click on the map puts it away, left click
  where it can stand places it (`blueprint::place_command`, `Command::PlaceBuilding`, `GameMap::place_building`
  checks `can_place` again), sends the selected braves to it (`GameMap::build_orders`) and puts the blueprint
  away; units are not selected or ordered while it is out. Leaving the game or changing level puts it
  away.

### Tooltip
Done (client `tooltip.rs`, [tooltips.md](tooltips.md)): after resting the cursor `HOVER_SECS` on a building,
plans included, a box above it with the kind's name; for the player's buildings that take wood a people row
(braves assigned while a plan or site, the people inside once built: huts, drum towers, a training hut's
trainee; a click adds one to the selection) and a wood row (provided / cost, then the wood in it, what dismantling
gives back); a pyramid also names what it teaches. Other tribes' buildings show their name only. A right click on
the building shows it at once.

### Orders and selection
- Any new order to an assigned brave (`Command::OrderUnit`: move, pray, stop...) unassigns it from the site,
  inside the simulation, so replays match. It can be assigned again by hand (`Command::Assign`). A piece of wood it
  carries stays with it until it is idle, then it is put down where it stands (units.md "Wood").
- Assigned braves can be selected all along, as usual (click, box), wherever they are: away fetching wood, around
  the site or inside the building.
- A brave inside a building under construction given an order (move...) leaves through the door first (see "Doors" below), then goes on.
- Shift + click on a blueprint (footprint not flat yet) cancels it (`Command::Cancel { player, site }`): the site
  is removed, its braves are unassigned and stand idle, the ground keeps whatever flattening was done. Wood already
  brought to it is lost (cancelling never gives wood back). Once the footprint is flat it is a building under
  construction: Shift + click does nothing, it can only be dismantled, which gives back its wood one piece at a time.

### Done (`game_core::work`)
- `Command::PlaceBuilding { player, kind, at, facing }` (`at`: the stored corner) adds a plan
  (`Building::placed`: `level` = average height of its footprint points, at least `MIN_GROUND`). Building kinds
  with no wood cost (vault, prison...) are refused.
- Each building gets an id from `GameMap::add_building` (shared with units and effects, never given twice), so
  `buildings` stays sorted by id and `GameMap::building(id)` is a binary search. State holds ids (`Unit::work`,
  `Unit::inside`, the walls, `Command::Dismantle`); a removed building's id finds None. Orders name a position
  instead, resolved when they start, because a plan's braves are ordered in the same tick it is placed.
- Braves are assigned with `Order::Build { site }` (`site`: the stored corner) through `Command::OrderUnit` /
  `QueueOrder`, as `Unit::work` (the building's id). `GameMap::build_orders` makes them for a click: braves in id order (the first
  ones up to `max_braves` are assigned, the others walk to the door unassigned), other kinds walk to the door.
  Any other order to an assigned brave (direct or chained, when it starts) unassigns it, with the piece it carries. Dying unassigns too.
- Each tick, every assigned brave that is free (idle or holding wood, nothing chained) goes on (`GameMap::work`):
  1. Carrying wood: walks to the door (`Building::door`, `DOOR_GAP` past the middle of the local -z side) and
     holds it `HAND_OVER` turns once within a cell of it (`Action::Building`, the carrying pose), then it is `stock`,
     built in at once where the building is made (`build_in`).
  2. Plan (not flat): gathers and idles first (`Gather`, below). Then he waits for a job, handed out every 16 turns
     (`PLAN_JOBS`, rev/buildings.md "Flattening jobs, levelling and plans" [exe]). While wood is wanted (`wood_wanted`: 1 piece before
     flat, as in the game, then the rest of the cost) and fewer braves bring wood than missing pieces, he fetches wood
     (`Order::FetchWood`'s rule). Else, unless `most_levellers` of its kind do already (6 at a small hut, 11 at a warrior hut...
     [exe]), he levels it until no point is left, then gathers again: walks to the nearest footprint height point off the site's level that no other
     brave is on or going to, and jumps on it (`Action::Flattening`, the jump pose: original anim 12). With nothing to do
     he idles where he stands by the site (`wait_at_site`: within `AROUND` of the footprint or a cell of the door, else
     walks back to the door). With no point left and the first wood there, those standing on the footprint, the workers too, step off it
     (`footprint_held`) and the plan is flat: the ring around is blended
     (`Building::flatten`) and it is under construction: walled (see "Walking around buildings"). Wood lying in
     its walls is moved out in front of its door (`clear_wood_under`); braves never go for wood or trees
     behind walls (`GameMap::behind_walls`). Walls going up stop anyone walking to a spot behind them (they go
     on with their next order or task); a walk whose target is behind walls ends idle, never stranded.
  3. Under construction: fetches wood under the dispatch rule below (out by the door first); with nothing to fetch,
     hammers where he stands by it, facing it, or walks in by the door and hammers there when away from it (`Action::Hammering`, open-ended, free for
     the next step). No brave stands idle.
  4. Built: the moment the last piece is in, the braves who worked on it (`GameMap::release_builders`: whoever is
     inside AND still assigned, `work == Some(site)`) walk out by the door to a free spot around it
     (`slots::dispatch` from the door), released (`work` cleared), and stand idle. Anyone else inside stays put: a
     damaged building keeps its occupants housed throughout its repair ("Damage and repair" below); a growing hut
     has nobody inside but its builders (huts-and-training.md rule 6).
  Braves bringing wood (`wood_on_the_way`): carrying, fetching or cutting;
  not one stranded on its way. A hammering brave is free, so the moment a fetcher is lost (killed, ordered
  elsewhere, stranded) one of those waiting goes for the wood instead.
- `Command::CancelBuilding { player, at }`: the player's plan (not flat) whose footprint holds `at` is removed,
  its braves stop, the wood brought is lost. Once flat it can only be dismantled.
- A hut with 3 braves and wood around (Sandbox > Buildings) takes about 20 s.
- Client: a left click on one of the player's sites (within `AROUND`) with units selected sends braves to it
  (`selection::ground_click`); Shift + right click on a plan cancels it (`shift_right_click`, after the camp
  fires). Wood on a pile is drawn as wood pieces around the door (`Building::pile_point`, `wood::PileView`).
  A building's view is redone when its look changes (`buildings::redraw`), the others keep theirs; what they are drawn
  with is made once per theme (`buildings::Skins`), the original's atlas read then only. Units standing inside a built building are not
  drawn nor picked (`units::hidden_inside`), except up a lookout (`buildings::lookout`: a drum tower's
  platform, at 0.56 of the drawn model's height, `ModelHeights`), where they stand in its middle, pulled
  `PERCH_PULL` (0.55 cell) towards the camera, their head and shoulders seen over the drum's rim (the height is
  world cells, divided by the units' drawing scale inside their view); inside a building under construction (open frame), and walking in
  or out, they are. Dev: `BUILD=hut@90,62 BUILD_TICKS=150` places a plan
  with all the player's braves and runs that many ticks before the shot.

Not done yet: the gathering look, the tooltip's brave icons, and a jump
per point being the game's rule (to check). Hammering itself is the original's (rev/buildings.md "The hammering
pose"): anim 11, swung once every 16-31 turns with its sound (`art::hammer_turn`); the original also has a brave
stand idle 8-15 turns while the plan has no building yet (ours only hammers once it has).

Crowded sites [ours], resolved: on a site crowded with workers, the last flatten point could wait a long time
(seen live with 16 workers on a training hut's points, never with 5). First blamed on `work_on` trying `fetch_wood`
before `flatten_step`; the real cause was the claim rule: a brave walking to a point claimed it, but could not stand
on it while another brave was there, and the brave on it kept deferring to that claim and hammered instead, walkers
taking turns. A walker's claim now counts only when it is nearer the point than the brave asking (ties by id), so the
brave already there jumps (`flatten_step`; test `a_crowded_site_finishes_its_last_flatten_point`: 130 turns
instead of 326).

The original's pace (rev/buildings.md "Building construction and wear" [exe]) is NOT a per-worker timer: the
building's 0-4 visual stage follows a wood-stock counter against a per-type total cost (300/900/1100/800/200/500/1100
wood by kind, as listed there), `stage = clamp((stock × 4 - 1) / (cost - 1), 0, 3)` - the client draws it so
(`construction::construction_stage`), and so does the simulation: a delivered load is held `HAND_OVER` (7) turns by the
door, then is part of the building at once (`work::build_in`), the last one finishing it; nobody builds it in from the
pile. Its wood-fetch throttle: a separate "plan" controller per site recruits at most
half of the site's currently assigned braves (rounded down, at least one), minus those already out fetching, clamped
to how much is still needed - not on a 16-turn cycle (that rhythm is the huts' growth check), and not where "each kind
has only a maximum" is enforced. Ours follows it (`work::fetch_budget`): a free assigned brave goes for wood only
while fewer than `min(max(1, assigned / 2), pieces still needed)` of the others bring some (`wood_on_the_way`:
carrying, fetching or cutting); every turn, with no startup delay [ours: the plan's one-time
startup countdown is not modelled]. The others wait in reserve: with nothing on the pile to build with, one
within `RESERVE_AROUND` (2 cells) of the footprint hammers where he stands instead of walking in by the door
[guess: the original's reserve role is not identified]. Vehicle-hut crews keep their own rule (vehicles.md). A delivered load goes straight into the stock (no pile dropped at the site), the stock rising 100
and the stage following the formula. Measured on level 1 (rev/buildings.md "Measured on level 1: a warrior hut
built by 6 braves"): 6 braves built a warrior hut in 600 turns, levelling one jump per about 25 turns per brave, each
jump setting a footprint cell straight to the target height; up to 4 of the 6 in the wood sub-state at once (more
than the half budget).

Before that, at a plan (rev/buildings.md "Flattening jobs, levelling and plans" [exe]; `work::Gather`): each brave walks
up to a random point on a circle round its middle (`gather_radius`: 128 huts, gate and vehicle huts, 256 temple and
training huts, 16 tower and wall; the middle is the original's too, the footprint's middle from the shape
file), faces it and idles 8 to 15 turns, then takes a job: the first piece of wood (one brave),
or a height point more than 1 off the level, which a jump (`JUMP_TICKS`) moves 40 at a small hut, 24 elsewhere
(`jump_step`); with nothing to do he idles 8 to 15 turns again. The original's jump (rev/buildings.md "Flattening
jobs, levelling and plans"): a 3-turn wait, a 4-turn jump (4 frames, one a turn), the pull on the next turn, so 8
turns a pull, as ours (`JUMP_TICKS` 8; the shaman's and a wood carrier's 6-turn wait and one-turn hop also come
to 8, ours draws them all the same jump). Once every point is level and the first wood has
come, the building is made, unless someone is in the way (`footprint_held`, the same section's jobs 4 to 6 [exe]): its
tribe's people, its own workers too, are sent to the nearest free spot off it, an enemy or a vehicle on its cells is
waited for, 8 to 15 turns at a time; allies, wild people and whoever prays or keeps to a guard ring there do not count
[ours]. A builder reaching a taken spot is not moved aside to a free one like others: he would never get to a
crowded door.

### Building it (design, deterministic, integer state)
1. Gather: assigned braves walk up to the plan and idle a short while (above).
2. Flatten (stage Blueprint): each brave walks onto a footprint point off the target height (average of the footprint, at
   least 64, as `Building::flatten`), jumps, which moves that point toward it, until it is there, then goes to the next.
   Done when every point is at the target and the first piece of wood, brought meanwhile, is there; it is lost if the
   blueprint is cancelled.
3. Flat: the braves leave the footprint and spread around the building; the stage becomes Under construction
   (no cancel any more) and it is drawn as a wooden structure. From here they work around it and can also go
   inside it to work.
4. Wood: each brave fetches one piece at a time, the nearest he can walk to (`GameMap::on_foot_to`: `path::Regions`,
   the land joined on foot, worked out once per ground; the original's wood search asks the same, rev/people.md
   "Route planning and following" [exe]): a piece lying on the ground, else a tree with size > 0, where it cuts one piece (`Tree::cut`, cutting takes a while). It brings the piece to
   the door. First dispatch rule: a brave only goes for wood if delivered + claimed < needed, where
   claimed = pieces being fetched or carried by other braves; so at most needed - delivered braves are out at once
   (a hut needing 3 sends at most 3, one piece each). The others wait at the site. A spot with wood takes as many braves as it
   has pieces, a tree as many as it has wood, whatever their site or tribe (`GameMap::piece_to_spare`, `tree_claims`).
5. Build: a piece brought is part of the building at once; those with nothing to fetch hammer by it. The tooltip shows
   wood provided and needed.
6. Done when all the wood is used: the stage becomes Built, assigned braves are released (idle).

On screen (as in the game):
- Blueprint: the white mark on the ground while the footprint is flattened, even once wood is brought.
- Under construction: from the moment the footprint is flat, a wooden structure of the building's shape. As pieces
  are used it turns, part after part, into the final building: more and more parts of the real model show and
  replace the wood, until the whole building stands (Built). Pieces used / wood needed picks how many parts.
- Dismantling and damage go the other way (parts back to wood, then removed). In the original a damaged built
  building goes back to the construction drawing at the stage its remaining wood gives [exe].

### Dismantling
Switched by the tooltip's toggle (tooltips.md, `Command::Dismantle`/`GameMap::set_dismantling`). On a built
building it stops working and the people inside walk out first - its own braves among them (not the shaman or
any other kind) are picked up as dismantling workers right there, up to `max_braves`, with no separate build
order needed (`[ours]`: switching the toggle alone used to leave the building sitting in `Stage::Dismantling`
forever unless the player separately selected braves and clicked it again, same as a fresh plan - a brave
leaving the building now can be the one that dismantles it). A brave assigned to it (`Order::Build`, same
assignment as normal construction, or picked up this way) goes in and, after a round of `Action::Building`
(`GameMap::dismantle_step`, same pose and `BUILD_TICKS` as building — no "unbuilding" animation is traced
either), one piece of wood is pulled out (`GameMap::dismantle_piece`): dropped on the ground near the door as a
wood piece (`Building::pile_point`, a real `WoodPiece`, see trees.md, usable by any construction) — nothing is
fetched or carried in, unlike building up. A building switched on with nothing built in yet (`used == 0`, e.g. a
freshly flattened plan) sits untouched: there is nothing to take apart. Once all its wood is out, the building is
removed (`GameMap::remove_building`, releasing every assigned brave) and its ground is free again right away, no
ashes (a covered tree grows back, unlike a building destroyed by wear or fire, `ashes.rs`). Switching back to
Build makes braves rebuild it with wood again, from wherever dismantling left it.

### Explosion (drawn)
A building that blows up is drawn only, the simulation just removes it (`game-client` `explosion`): a
`BuildingExploded { building, start }` message copies the building's view while it is still drawn, whatever drew it
(original model, generated kit, stand-in box). Each polygon (triangles sharing a corner: a quad, a flat face) flies
on its own: out from the middle and a little to the side, up, spinning about its own axis, falls back under gravity
and is gone the moment it lands, as the original's (rev/buildings.md "Flying faces (the partial explosion)"
[exe]); the explosion is let go 3 s after the blast. Poses are functions of the start
tick and the drawn moment, seeded by the building's id. The buildings sandbox has a row of built huts (sizes 1-3),
training units (not the temple), vehicle huts and the prison (`SANDBOX_BLASTS`, south) that blows up in a loop: it
stands 2 s, blows up, and is built again (new ids, so each round flies its own way) once the explosion is over.
Started by that loop, the dev hook `EXPLODE=building:N`, and for real by a building's own foundation check
shattering it on uneven ground ("Foundation" below).
Up to 14 of an explosion's pieces [ours] raise a puff of dust and clatter (sound 0x13) where they land on ground,
a pale spray and a splash (0x2C) at sea (`explosion::lands`).

### Damage and repair
The level files store every building as a finished one (level-format.md, building union). A damaged building looks
and works like one under construction, which braves repair with wood.

#### The sunken island (done: `game_core::sunken`)
Level 10's island sinks when the level starts (level effect 89 "atlantis set") and praying at the stone head brings
it back (its trigger creates effect 90 "atlantis invoke"), traced in rev/combat.md "Burning, flooding, attacks and
moving ground":
- **Sinking**, as the level is loaded (`GameMap::with_sunken_island`): the heights of the 25 x 25 cells round the
  effect are kept with up to 50 objects, the ground goes to 0. We keep buildings first, then people (never a shaman),
  then trees [ours: which go first is not traced]; the area's plants are gone for good [ours].
- **Rising** (`Reward::RaiseIsland`, `EffectKind::IslandRise`): whatever was built there since is destroyed; the land
  comes up 4 a turn from 1100 below, 275 turns; heights 15 to 145 only show over the last 36. It never lowers ground
  that is there [ours]: a land bridge up to it stays.
- **Its buildings** come back as the praying tribe's, short of wood: a small hut at build stage 2, a medium or large
  one at 1 [exe], any other kind at 3 (one stage short, traced only as "one stage's worth"). Seen in the game once
  the island is up (wood in / needed): huts 1/3, warrior training 6/8, firewarrior training 7/8, temple 5/8, drum tower
  4/5, boat hut 2/5, so the others lose 1 to 3 pieces with no rule known. Braves then repair them as usual.
- Each object is there again when its own ground is dry [ours: the original has them under the sea during the rise].
- The rumble (0xAF) loops during the rise, 0xB0 plays as the first land shows [guess: when]; the screen trembles
  (`GroundShake`, strength and reach guessed). There is no Earthquake-style shake of the buildings.

Effect 83 "boat hut repair", on a boat hut of the same level, is unknown and not done.

Corrected: an earlier version of this section took the lost pieces for an Earthquake-type shake; the trace shows
plain re-creation at a lower stage.

#### Foundation (done: `game_core::foundation`)
A standing building (`Stage::Built`) checks its own footprint on its own rhythm (`foundation::CHECK_EVERY`, 4
turns; every turn for a water-sited kind, `BuildingKind::is_water_sited`, today only the boat hut): it re-levels
towards its base (`Building::level`, repurposed from its construction-time target: recomputed as the average of
its footprint's height points, or - water-sited - just clamped to a floor, `WATER_BASE_MIN`, never averaged), or
collapses:
- **Too-steep ground**: its footprint's height points spread more than `PULL_RANGE` (200, highest minus lowest)
  shatters the building on the spot (`Collapse::Shattering`) instead of being pulled back, the same spread
  `placement::too_steep` already refuses to place a blueprint on - never checked for a water-sited kind (no
  single target height to diverge from). **A footprint-wide spread, not a deviation from the recomputed
  average**: a live case (two footprint corners 202 apart, each individually within 200 of their shared
  average) confirmed a per-point "distance from the average" reading of the trace's own wording does not
  actually destroy a building that uneven - the spread does. Removed the tick after (one tick left standing so
  the client can still catch it and play the ordinary building-explosion visual, `explosion::BuildingExploded` -
  `buildings.rs`'s `respawn_buildings` fires it the instant it sees the transition).
- **Flooding** (ordinary buildings only): before the per-point pass, if more than `FLOOD_FRACTION` (5/8) of the
  footprint's fine cells (`Building::walled_cells`) are at or below sea level, it starts sinking
  (`Collapse::Sinking`, `foundation::SINK_TICKS` = 80 turns) instead - a water-sited kind is immune, it just sits
  there. Drawn as the original (`building_sink.rs`, rev/combat.md "Burning, flooding, attacks and moving ground"
  [exe]): it leans to the one of 8 directions with the most land by its walls (neighbours counted), sinks 1 unit a
  turn, 2 more every 8 turns up to 20, swings about itself (+2 a turn towards the lean, -6 away, at most 56), tilts 8
  a turn along the lean up to 625 per axis, and past 56 slides that way too, 2 to 26 units a turn. No splash. The
  lean's own angle does not turn from anywhere first [guess].
- Otherwise, every point within range is pulled `PULL_RATE` (2) towards its target each time the check fires - a
  water-sited building's own water-side footprint points target sea level instead of its base.

Neither collapse reason leaves ashes (`GameMap::remove_building`, not `burn_down`), unlike wear or fire
destruction; occupants are put out first either way (`GameMap::throw_out`).

**[ours] A periodic per-building scan, not a reactive hook on every terrain write** (`WorldEvent::Terrain` in
`GameMap::apply_event`, this doc's own earlier plan): simpler, and it reacts to the ground under a building
exactly as it is whenever its own rhythm fires, whatever changed it (a spell, erosion, construction settling, a
reincarnation site's own re-levelling) - at the cost of up to `CHECK_EVERY`'s own latency (0.33 s) before it
notices, against the original's own likely-reactive design.

Attackers wear buildings down and burnt or worn-down buildings leave ashes: combat.md "Attacking a building",
"Ashes". Blasts (40, `blast::DAMAGE_BLDG`) and firewarrior bolts (100, `firebolt::TARGET_DAMAGE`) add wear too.
Blast's own `SimpleBlast` wears each building it ever reaches once (confirmed - not every turn as for people and
vehicles), a Firestorm fireball (`PanickingBlast::wear`) those it reaches on its first turn, by the same 40. Lava and earthquake ground share the ashes' mark (`lava.rs`'s
`WorldEvent::Scorch`, both `Mode::Static` and `Mode::Flowing`).

Model: damage takes wood out of a building (its used count drops below the kind's wood cost, the pieces are lost,
not dropped): it is under construction again, its view goes back to the wooden frame, and braves sent to it bring it
back up like a construction - already falls out of the ordinary construction system once braves are assigned
(`work.rs` `a_damaged_building_is_repaired_like_a_fresh_construction_once_braves_are_assigned`), no special-casing
needed. Whoever already lives or works inside (a hut's people, a drum tower's lookout) stays put the whole time,
released only if they are themselves a construction worker (`GameMap::release_builders`,
`residents_stay_housed_through_a_repair_only_the_builder_is_released`) - fixed, this used to wrongly walk every
occupant out the door the moment the repair finished, same as a fresh building's own completion. Its wood is its
health. To check in the game: whether repairs need fetched wood.

Who repairs [exe] (rev/buildings.md "Repairs: who rebuilds a damaged building"), as ours does: a hit puts the
building back "under construction", which stops its building work (a hut's breeding and growth, training, a vehicle
hut's work: each runs on `Stage::Built` only) until it is whole again; its occupants stay inside; **nobody is
dispatched**. Idle braves of its tribe take it by themselves, as any plan (huts-and-training.md rule 8: idle 256
turns, outside, within 16 cells, 48 for a computer tribe, while its roster is below the kind's idle cap). The
player sends braves by clicking an own damaged building with braves selected (`GameMap::site_at` takes any
building not built, ahead of `shelter_at`; a click on an intact one houses them instead); hand-sent braves fill the
roster up to the larger cap (`max_braves`), beyond it they only walk there. Computer tribes add their construct
task (`ai_send_builders`, rev/ai.md "Worker selection and building sites"): the 2 braves nearest the site, idle or
housed (out of their hut), by the computer's worker pick (`ai_pick`: wrapped Manhattan distance, ties to the more
available); then 2 more after 16 checks in a row with fewer than 2 on it. Their slow sweep: every 1025 to
1280 turns (by its id) an idle computer brave joins the first site of its tribe with fewer hands than a quarter of its
hand cap, however far (`tend_join_sweep`; the original's order also goes to a busy one [ours: not]). A growing hut is different: its occupants come out to build the next size (huts-and-training.md
rule 6, done).

Fire (done: `game_core::fire`, `WorldEvent::SetFire`, set by lightning): a building past its plan, not already
burning, burns for `BURN_TICKS` (127 turns, `Building::burning`). On its 8th turn (`THROW_OUT_AT`) everyone inside
runs out by the door in panic (a `Panic` each, `Action::Panicking`), builders inside are released; on its 48th
(`HIT_AT`) it loses one piece of the wood its blueprint asks for (the original's structural hit of 100 wood) with
damage smoke (a `smoke::damage` effect, 3 s, drawn by `smoke::SmokeView` as dark puffs), and with none left it is
removed. A wall has 2 pieces to lose, a gate 5 (rev/spells.md "Burning building" [exe]); a guard
post's wood is not known, so it stands [guess]. While it burns,
its braves only fetch wood and nobody builds in it. The library (vault) and the prison never burn
(`BuildingKind::fireproof`). Those of its own people standing outside on the cell of one of its
fires panic when it is lit (`GameMap::set_fire`). Drawn (rev/combat.md "Burning, flooding, attacks and moving ground"
[exe]; client `burning_buildings.rs`): a companion fire (`fire_flame::CompanionFire`, shared with burning trees,
trees.md) without smoke puffs on each fire point (`GameMap::building_fires`): with the install, the points of its shape
(`building_shape::ShapeTable`, loaded with the level: the shape its object (`building_object`, `objs0-0.dat` byte
44 + its quarter facing) names in `objects/shapes.dat`, up to 6, none for some shapes), counted in 32-unit steps
from the shape grid's corner (the corner of its cell less the shape's origin in half cells), each flame sized by its
multiplier + 1 against a spell fire's 32 (rev/fire.md "A burning building's fire points", rev/buildings.md "Shape
records: anchor, origin, points (objects/shapes.dat)" [exe, files]); without it, `Building::fire_points`' guesses (6
round a large footprint, 2 across a small one) at a spell fire's size, the camp fire's (`campfire::SIZE`, 0.3125
cell). Each fire is its own object (`EffectKind::BuildingFire { size }`, `fire::building_fire`, spawned by
`GameMap::set_fire`), burning `fire::FIRE_TICKS` (135 turns, 8 more than the building's own burn) whether its building
still stands or not [exe]. A fire grows to its full height in 10 turns, holds, fades over its last 28, with one
brighter ember `EMBER_BEFORE_END` (4 turns) before the end. No other building flame.
Dev: `LIGHTNING=x,z` on a building (`POP3_START=sandbox-buildings`, a hut at 52.5,70.5).

`Building::ignite` (lightning, firestorm's fireball landings, lava, a firewarrior's bolt) now also
takes the lighting tribe, kept on `Building::ignited_by` past the fire itself (never cleared back to `None`, same
persistence as a unit's own `last_attacker`/`death_cause`, "Health"). When a fire finishes a building off
(`fire::tend_fires`'s `FireTurn::Hit { destroyed: true }`), that tribe's `GameMap::fires_put_out` is tallied
(`WorldEvent::BuildingBurnedDown`, "The tick" [exe] `stats[tribe][7]`) - fire-specific, unlike the building's own
owner: `burn_down`/`ashes.rs` itself stays cause-agnostic and untouched, so an explosion or terrain destruction
(`WorldEvent::Destroy`) never raises it. The status and end screens show it (`status_screen.rs`). Not yet: the fire's own sound.

### Doors
Units enter and leave a building only through its door (the facing's side, local -z), the same way in and out:
- Where (`Building::door`, `Building::middle`): with an install, its shape's own door and walk-in points
  (rev/buildings.md "Shape records: anchor, origin, points (objects/shapes.dat)"; `ShapeTable::entry_of`, kept as
  `Building::entry` when the building is added or its hut grows). Read from the file [files]: the door is on the
  facing's side for every kind (0 -z, 1 -x, 2 +z, 3 +x), one cell outside the footprint, 896-960 from the centre
  for a hut, 1024 for a boat hut and a vault, about 1408 for a temple and a firewarrior hut; aside of the middle by up
  to 192 for the warrior and firewarrior huts, 768 for the balloon hut. The walk-in point is not always the middle:
  up to 640 towards the back for a warrior hut and one hut style. Without an install, or for a kind with no shape:
  `DOOR_GAP` past the middle of the footprint's -z side (further for the boat hut, vault and prison, whose door would
  fall in their own walls at some facings), and the footprint's middle.
- Entering: walk to the door, then from the door to the building's centre.
- Leaving: walk from where they are to the building's centre, then to the door, then on along their route.
- The model's own doorway [ours] (client `doorway.rs`, our own models only): the simulation keeps the line above for
  every model, so that games stay in step whatever art each player has; the picture bends it. A model says where its
  door is with a node named `Door` (`generated_buildings::doorway`: the middle of that mesh, or an empty node's place);
  our three huts do, the medium and the large one's a little beside the middle and turned 15 degrees.
  People are then drawn from the door point to 0.35 cells in front of the doorway, square over its threshold, then on to
  the middle, and back out the same way; an attacker breaking in to the middle too. They take the simulation's time for
  it: how far along the straight line they are is how far along this way they are drawn. Once 0.15 cells past the
  doorway of a built building they are hidden, with their shadow, health bar and markers (not the attacker, nor a
  prison's shaman). So the three hut sizes keep one footprint and one door point, and a smaller house, its wall
  further in, only has a longer walk up to it. A model without the node: the straight line, seen up to the middle.
  The wood pile, the queue and the fights at the door stay at the simulation's door point.
A blueprint is not a building yet: braves walk on and off its footprint freely to flatten it. As soon as it turns
into a wooden structure (footprint flat, Under construction) it is a building: from then on, including while
dismantling, braves go in and out by the door. Later the same holds for any building units go into (houses,
training huts, towers, boat and airship huts).

### Walking around buildings
Done (`path::Walls`, `GameMap::update_walls`, each tick): every building past its plan stage walls the cells whose
centre its footprint covers (`Building::walled_cells`). `path::Ground` is what movers cross: bare terrain, or
`Walled` (terrain + walls, as one unit sees it: the building it is `inside` does not stop it). Walkers never
cross a wall (A*, straight legs, steps, standing spots, teleport landing), boats and balloons ignore walls, plans
and the reincarnation site are not walled. A wall change makes no one replan: a walker whose route a
new wall crosses replans when its step into it is refused (units.md "Pathfinding"). A unit
standing in a newly walled cell is inside that building (`Unit::inside`, with its door), but not an attacker knocked
down in the middle of one it had already broken into. A unit inside going
anywhere first walks straight to the door, then plans its route; if the door is blocked it stays inside, idle, and
keeps retrying the door, never another way out, however often it is given a new order - fine for a block that
clears (someone else steps off the door cell), a dead end for one that never does (a second building's wall on the
only cell outside the door): `placement::door_refusal` refuses a *new* plan that would shut a door or have its own shut
(`a_plan_never_shuts_a_door_two_cells_out_nor_has_its_own_shut`), but a door already sealed some other way
(a layout already on the map) would trap whoever is inside: anyone ordered
away from such a building is put down on the nearest open cell outside, and walks on from there `[ours]`
(`GameMap::free_the_walled_in`). A plan nobody has worked on for 50 checks 128 turns apart is taken away, its wood
lost (`GameMap::drop_unattended_plans`; rev/buildings.md "Flattening jobs, levelling and plans").
Units inside a building are hidden but can still be selected with a box (what the original allows is not checked).
Into a building only `Unit::enter`: straight from the door. Design notes:
Buildings and construction sites block walking over their footprint (`BuildingKind::footprint` turned with the
facing, the cells it covers): `path::Mobility::Walk` gets a blocked-cell mask from `GameMap` besides the terrain,
so routes go around them, and a unit never stands inside one. Exceptions:
- Flying units and vehicles (`Mobility::Fly`) ignore it.
- The reincarnation site is walked on (it is not in the mask).
- Braves assigned to a site or a building being dismantled may walk on its footprint (their own path query leaves
  it out of the mask): anywhere on a blueprint to flatten it; once it is under construction, only in and out
  through the door (Doors).
- A boat hut's jetty side stays open to boats (`Mobility::Sail`), to check with vehicles.
Placing a site or finishing/removing a building changes the mask: walkers whose route crosses it replan once a step
into it is refused (as for a terrain write). Whoever stands on a plan's footprint is sent off it as the building is about to be made (Blueprint, above).

### Cost
From the original game (tooltips on level 10's atlantis island, see "Damage and repair", and the game's
construction limits).

| Kind | Wood | Roster: sent by hand / joining idle |
|---|---|---|
| Villager hut | 3 (large huts on the island show x/3) | 6 / 4, 8 / 6, 10 / 8 by size |
| Drum tower | 5 | 12 / 9 |
| Temple (preachers) | 8 | 20 / 14 |
| Warrior training | 8 | 16 / 12 |
| Firewarrior training | 8 | 16 / 12 |
| Spy training | 8 | 16 / 12 |
| Boat hut | 5 | 16 / 12 |
| Airship hut | 11 | 16 / 12 |

The rosters are the original's type table (rev/buildings.md "Repairs: who rebuilds a damaged building",
`BuildingKind::max_braves` / `max_joiners`): braves sent by hand join up to the first number, past it they only
walk to the site; an idle brave joins by itself only below the second. The wood costs in wood units are listed
under "Building it" (the original's pace).

## Reincarnation site: the build ritual
Code: `game_core::site`, client `sites.rs`, `site_shot.rs`, `levelling_ring.rs`. The site's data and pillars:
units.md "Reincarnation site". From rev/worship.md "Reincarnation sites", "Build/rebuild ritual", "Pillars" [exe]:
- Not instant, and driven by the shaman: she walks to the anchor, settles 12 turns, triggers a ground levelling to
  the site height over a 5-cell disc in about 21 turns (with effects on enemies, trees and swamps), then fires one
  projectile per pillar slot a turn apart (slot order 7..0), each pillar appearing 1-3 turns after its shot lands and
  rising on its own (up to 3 mid-rise at once), about 15 turns (1.25 s) for all 8. A pillar rises from 256 below to
  exactly ground level, +16 a turn for 16 turns (1.33 s). The same ritual runs on a relocation (a new site at a dead
  shaman's last position); a pillar replaced in place is a smaller version of it (destroyed with a burst, the new one
  spawned, a second burst as a pop-in flash). Only for a tribe whose site is enabled: a level's AI script can turn it
  off first (level 1's red tribe at turn 0, ai-scripts.md "Worked example: level 1's opening flyby"), and then there
  is no site and no build at all.
- The shot's in-flight look is a tiny, tribe-coloured, four-point twinkle, the same small sparkle as the levelling
  ring's (another tint) - not a lightning bolt. Not pursued: its exact 20-point density and slight per-sub-step wobble.
- Ours: `ReincarnationSite::height` is captured once from the real terrain when the site is made (the original keeps
  a fixed height too, measured 127-128 there) and `flatten_for_spawn` levels to it (`MIN_SPAWN_HEIGHT` only a
  last-resort floor) - it used to recompute a live average each time, which on some sites read as water. That one is
  instant, radius 3 with a blend to 4 (`SPAWN_FLAT_RADIUS`/`SPAWN_BLEND_RADIUS`), for sites without the ritual only.
- The ritual's own levelling (`level_growing`, [exe] rev/buildings.md "Flattening jobs, levelling and plans"): its disc
  grows 160 a turn over 21 turns, but only the 45 cells of distance rings 0-3 take part, each moving at most 128 a
  turn (`LEVEL_STEP`) towards the site's height, twice for a ring's first cell; it wraps at the map's edge. What it
  reaches (`GameMap::sweep_levelling`, rev/worship.md "Levelling", "The two flags"): wildmen become the tribe's braves,
  enemies untouched; every tree, plant and wood piece not already burning catches fire, whatever its wood; swamps
  go. The levelling a dead shaman's spirit makes 5 turns before her rebirth (`UnitEvent::LevelSiteSoon`, her tribe
  still with people) does the same but hurts instead of converting: enemies but the shaman panic and lose half
  their kind's life, no wildman converted (`site::Levelling::Rebirth`).
- `ReincarnationSite::animated` (real levels, `sites_from_level`; false for sandboxes, generated maps and dev sites,
  which keep an instantly usable shaman) gates `Action::BuildingSite`/`SiteBuildState` on the shaman (`site.rs`):
  settle 12 turns, the levelling, then one `SiteShot` (standard shot, 1400 units a turn) per slot a turn apart in
  order 7..0, each slot's pillar built (`ReincarnationSite::pillars`) the instant its shot lands, a burst
  (`blast::explosion_effect`) first if one stood there. It runs at level load and on every reincarnation, and aborts
  to idle with no pillars if the site gets disabled. Not done: relocation (the site stays where it is, every
  reincarnation reruns the ritual in place); a replaced pillar rises like a fresh one, as the
  original's.
- Client: each pillar rises as traced (rev/worship.md "Pillars"): from 256 world units (half a cell) below its
  resting height, 16 a turn from its build turn on, that first turn included, for 16 turns; before that it is hidden
  (`HIDDEN_DEPTH` below); a gone-out tribe's pillars go down 8 a turn for 32 turns, then are hidden
  (`sites::pillar_height`). The site never moves (no relocation to where a shaman died, as the original). The
  player's input is locked while their shaman is in `Action::BuildingSite` (`sites::site_build_active`, with
  `armageddon::input_locked` and `flyby::flyby_active`). The intro flyby can overlap the build (level 7: flyby from
  turn 12 orbiting the site, last stone up at turn 68): that the two do not fight over the camera is not checked.
  The 32 levelling sparkles are drawn (`levelling_ring.rs`; ours: their height and twinkle, the small ones gone
  with the levelling instead of living out their 6 turns). The shot is drawn as `FIREFLIES` (4) tribe-coloured
  twinkles jittered within `JITTER` of its position on a `PERIOD` of 4 turns [ours], built from `sparkles.rs`'s
  `twinkle_at`/`star_texture`; an earlier version drew lightning bolts (`lightning.rs`'s zigzag, its `pub(crate)`
  exports left in place). One `ground_dust` burst per pillar the turn it is built (worship.md).
- Low frame rate seen through the ritual is not its own: the same per-frame mesh/image churn shows without it
  ([performance backlog](../todo/performance.md)).

## Camp fire (done: `game_core::campfire`)
Not a building: always on the Build tab (after the panel's buildings), lit in one click, no wood nor braves.
Its blueprint is the cell under the mouse (white, red where it cannot be lit) with cursor icon 66; a left click
lights it and puts the blueprint away. Clicking one of the player's fires with units selected sends them round
it (instead of walking there).
- Placed at a cell's centre (`Command::PlaceCampfire`, `GameMap::place_campfire`), only on flat free land
  (`campfire::can_place`), the original's guard-post rule (rev/orders.md "Guard posts (the camp fire)"): every corner
  above sea level (`campfire::all_land`), all 4 quarter-cells walkable (the 384 slope rule, `walkable::steep`), and no
  building, site platform, tree with wood, totem or other camp fire on it. It blocks buildings on its cell
  (`placement::Blocked::Campfire`).
- Lighting it sends the selected people to guard it (`Command::PlaceCampfire`'s `units`); with Ctrl the plan stays
  out and each new post is chained after those they hold (`chain`, at most `CHAINED_POSTS`, 8, held at once):
  they hold the first until it is put out, then take the next (rev/orders.md "Vault order, guard-post groups and
  the multiplayer flag"). A post is put out, its guards going on with their next post or order, when it is
  removed, burns out, or its cell can no longer be guarded (`campfire::still_usable`: a corner in the sea, a
  quarter-cell too steep, a building, plan or site platform on it), checked every turn.
- Units sent to it (`GameMap::gather`, `Order::Campfire`) walk to its ring, then guard it (`Action::AroundFire`).
  The ring is the post's own controller (`campfire::Ring`, `GameMap::tend_guard_rings`, every turn before the units
  move; rev/orders.md "Guard posts (the camp fire)" [exe, measured]): it counts its guards (its tribe's people
  guarding it within 4 cells), holds `RING_HOLD` (6) turns, then rolls 32: under 2 with 6 or more guards a dance
  wave (the next slot every 2 turns, slot by slot: each guard standing on its point plays the flattening jump once,
  4 turns, a firewarrior 8, a wood carrier and the shaman just standing: `GameMap::guard_dance`, `art::dance_frame`, rev/orders.md "Guard posts
  (the camp fire)" [exe]; our own sheets jump in their pictures too), under 4 with 4 or more a
  shrink (`RING` 608 down to `RING_SMALL` 152 by 57 a turn, then back up), else a turn (`RING_TURN` 45/2048 a turn
  for 6 turns); it turns while shrinking and growing too. Its m = min(n, 100) points sit at the ring's angle +
  i × 2048 / m, `RING` out, `RING_SIDE` (224) on a side whose cells cannot be stood on (`campfire::side_radius`: by the
  direction's larger axis [ours: the original blends between sides]); laid out when the count changed or the ring
  moves, shared out again when the count changed, each guard taking the nearest free point (`share_points`; more
  than 100 share [ours: the original draws one at random]). A guard steers at its point (lagging behind a turning
  ring, as measured: a loose crowd round the fire), stands within `unit::GUARD_ARRIVE` (12) of it facing along the
  ring (a quarter turn from the bearing to the fire), and `unit::GUARD_STRAY` (2048) from the fire walks back by a
  route.
- It is the original's guard post (rev/orders.md "Guard posts (the camp fire)"). Its age grows a turn at a time and
  past `BURN_OUT` (3000 turns, about 250 s) it goes out (removed), as it does once a corner of its cell is sea;
  every `GUARD_RESET` (256 turns) one with someone of its tribe going to it or round it goes back to age 0, so a
  guarded one never goes out. A tribe keeps at most `MAX_POSTS` (64): lighting one more puts out its oldest (ties:
  the lowest id) [ours: the original counts the local player's posts, the only ones it creates, and on a tie of
  age deletes the farthest]. Its tribe's idle people standing on its cell when it is lit run off it
  (`GameMap::scatter_from`, `Action::Scattering`): straight on a random heading at their walk speed for
  `campfire::SCATTER_TICKS` (12) turns or until a step is refused, then idle where they stand; those carrying out an
  order stay [ours: the original also spares the selected ones, the simulation does not know the selection]. Only its own tribe sees it, on the ground
  (`campfire::view_changes`) and on the globe (`planet_view::marks`), as the original creates the marker for the
  local player only [ours: it is still in the shared simulation, so it still blocks another tribe's building or
  camp fire on its cell]. It puffs smoke, the original's short trail puff 7/3 (the ground fire's, `fire_flame`), one
  every 2 turns while its tribe has up to 12, every 4 up to 21, every 8 up to 32, none above
  (`game-client` `campfire::smoke_gap`), and crackles (sound `0xC0`, sound.md).
- Shift + right click on one of the player's fires (mouse over its cell, on the map) puts it out
  (`Command::RemoveCampfire`, with or without a selection, which is kept): the units going to it or round it
  stop, idle. The same gesture will remove a placed building plan.
- Drawn (`campfire.rs`) with original object 0: its logs from the theme atlas, its flame boards (blended faces,
  objects.md) through the theme's alpha table with the faint board around the flame left out, animated by
  warping the picture (`flame.rs`: 8 frames at 10 fps, the tip sways with a wave climbing up, the flame stretches
  and flickers; each fire starts at its own frame). Without the original files: four generated logs, two crossed
  boards and a generated flame tile through the same steps. Its flame size (`campfire::SIZE`, 0.3125 cell) is reused
  by ground fires and burning trees and buildings.
- Hovering one of the player's camp fires shows its tooltip (tooltips.md "Per target"). Not done: a hover cursor
  over one with units selected (the client has no cursor shapes yet).
- Correction: the torches on objects 190-193 (blended tile 92) are not a guard post's. They are the vault of
  knowledge mesh's own flame faces, always drawn, nothing lights them (rev/orders.md "Guard posts (the camp fire)").
  Ours already draws them with the vault: its flame faces posed with its door and top (`vault::VaultModel`'s flame).
  The generated vault has none.
