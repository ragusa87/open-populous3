# Computer players (AI) backlog

Open work on the computer players: the native engine (`game_core::ai`), the PopScript interpreter
(`pop3-ai-script`, `game_core::ai_script`) and what they drive. Facts and traced behaviour:
[ai-scripts.md](../specs/ai-scripts.md) (its "What this means here" lists what is implemented),
[constants.md](../specs/constants.md). Priority tier: 2 (see [TODO.md](../../TODO.md)). Tick/remove an item in the
commit that does it; add what you leave undone.

## Training and defaults (live traces of levels 1 and 2)
Level 1 measured live: ai-scripts.md "Worked example: level 1's opening flyby" and rev/ai.md "Level 1,
live: when red trains, and what the bridge really triggers".
- [ ] Level 2 (rev/buildings.md "Training speed and shaman stationing", a prediction from the script): only
  green plays; no `PREF_*`, so it trains only when it has more than 10 people and fewer than 2 warriors (after blue
  kills 5), about 132-170 turns a warrior, likely overshooting; it stations its shaman at (25, 65). Confirm live,
  compare.
- [ ] Check in a level-1 run that crossing to red's island starts no raid (needs > 2 red warriors, never reached) and
  only red's base defence (radius 7) reacts, sending its warrior and braves together.

## Native engine
- [ ] `SEND_ALL_PEOPLE_TO_MARKER`'s point (rev/ai.md "Rally details, the wildmen task's start check, the drum tower
  garrison, the flyby tooltip"): the spiral never tries the marker's own cell; ring 1 from (-1, +1) cells, then
  ring 2 from (-2, +2), 23 tries, in the original's order. Housed people come out and walk as ours do; passengers
  follow rev/vehicles.md "Vehicle passengers given an order" (off at the vehicle's exit point, else they stay
  aboard and a driver takes the vehicle towards the point).
- [ ] Get-wildmen task (`ai_marker::WildHunt`) start check (rev/ai.md "Rally details, the wildmen task's start
  check, the drum tower garrison, the flyby tooltip"): with no boat or balloon owned, the shaman goes only if a
  route exists from her to the target cell, else the task is dropped; owning any vehicle skips the test (she is not
  put in one).
- [ ] The four `STATE_*` bits ours stores but never reads are the on/off switches of native tasks 1, 3, 5 and 15
  (`FETCH_WOOD`, `HOUSE_A_PERSON`, `BRING_NEW_PEOPLE_BACK`, `FIREWARRIOR_DEFEND`; every `STATE_*` bit N switches
  native task N, rev/vehicles.md "The STATE_* bits are the native tasks' own switches"): gate those tasks on them.
- [ ] Drum tower garrison (`ai_garrison.rs`, rev/ai.md "Rally details, the wildmen task's start check, the drum
  tower garrison, the flyby tooltip"): one tower per goal sweep, the first empty one or (with firewarriors in the
  tribe) one held by a non-firewarrior; the nearest firewarrior or preacher (no warriors, no braves); a brave,
  warrior or spy inside is put out first; a preacher or shaman inside is kept.
- [ ] `STATE_BUILD_VEHICLE` (`ai_vehicles.rs`, rev/vehicles.md "Building vehicles: STATE_BUILD_VEHICLE (task
  16)"): cap by `PEOPLE_PER_BOAT`/`_BALLOON` (stop past population / value vehicles of the class; value 0: never),
  not 2 per hut; a random eligible kind, one empty finished hut per sweep, filled to capacity with the nearest
  braves; needs that many people at rest.
- [ ] `ATTACK_BY_BOAT`/`_BALLOON` (`ai_vehicles.rs` `Voyage`, rev/vehicles.md "ATTACK_BY_BOAT / ATTACK_BY_BALLOON
  (task 20's vehicle part, 0x4CCEB0)"): drop the attack (code 6) when too few vehicles of the type are owned
  instead of walking the rest; `bring_back` = a brave pilot per vehicle kept out of the fight, home only on a
  retreat (code 52), not "vehicles return after the attack"; drivers to free cells round `m1`; riders get off as
  their attack orders start; `EMPTY_AT_WAYPOINT` empties balloons at `m1`; `EMPTY_AT_WAYPOINT`,
  `DONT_USE_BOATS`, `DONT_GROUP_AT_DT` read once per `ATTACK` and reset.
- [ ] `VEHICLE_PATROL` (`ai_vehicles.rs` `VehiclePatrol`, rev/vehicles.md "VEHICLE_PATROL (task 27, 0x4CF970)"):
  `num` firewarriors (recruited near home) in ceil(num / seats) vehicles, the route m1..m4 driven once, not a
  repeating loop of parked vehicles; with too few vehicles nothing happens (the original also wastes a slot).
- [ ] `STATE_FETCH_LOST_VEHICLE` (task 18, rev/vehicles.md "FETCH_LOST_VEHICLE (task 18, 0x4CA320)", not
  implemented): on the slow sweep, while an empty vehicle (own or an unallied tribe's) rests away from the own
  settlement area, the person nearest the home point is sent to board it (via a crewed vehicle with a free seat
  when it cannot walk there), one vehicle after another, each tried once per run, about 600 turns each; a class
  short of `PREF_BOAT_DRIVERS`/`PREF_BALLOON_DRIVERS` crews is always eligible.
- [ ] `STATE_FETCH_FAR_VEHICLE` (task 19, rev/vehicles.md "FETCH_FAR_VEHICLE (task 19, 0x4CAAC0)", not
  implemented): on the slow sweep and every 16 turns, a crewed vehicle whose driver rests away from the
  settlement area is driven home (a boat to its hut's launch water or along its route, a balloon to a free cell
  by the home point); with more crewed vehicles of its class than `PREF_*_DRIVERS`, its riders get off towards
  the home point instead.
- [ ] `ATTACK`'s `damage` (`GameMap::ai_record_sortie_damage`, rev/vehicles.md "The attack's damage budget (task
  record +0x3A)"): a kill score, not hit points or building wear: each person killed by the force in melee or by
  a firewarrior shot adds brave 1, warrior/preacher/spy 2, firewarrior 3, shaman 5 (wildman 0); retreat home
  (result 52) once the score reaches `damage` (0 retreats at the first check); spell kills and buildings add 0.
- [ ] Worker picks as the original (rev/ai.md "Worker selection and building sites"): every AI recruit (builders,
  `ATTACK`, `DEFEND_SHAMEN`, guards, preachers, garrisons) takes the nearest eligible person by the sum of the
  wrapped x and z distances, ties to the better availability tier (idle in the open, then on a kind-6 order, then
  housed: large hut, hut with room, full hut, training hut) then list order; a single pick stops at the first
  within 9 cells on both axes in the best tier (ours: id order, and 18 cells for the preacher).
- [ ] Builders: the 2 nearest braves (housed ones too) per site, topped up by 2 more after 16 checks with fewer
  than 2 on it (same section; ours: idle braves up to the building's crew, in id order).

## Script commands and queries
Every command not listed as real in ai-scripts.md "What this means here" falls through `ScriptEnv::do_call`'s no-op.
- [ ] `SPELL_ATTACK` leftovers (ai-scripts.md "SPELL_ATTACK", rev/ai.md "SPELL_ATTACK and GET_SPELLS_CAST"): the
  short waits (3, then 5) and person state 14 before she sets off, the camera/selection notice at the marker.
- [ ] Human check of level 10 with an install (`SPELL_ATTACK`): the computer erodes the player's start island with
  a chain of Erosions over the first minutes.
- [ ] Queries still answering nothing: the remaining human-watching queries; the rest of `headcount`/`housing` as
  internal variables.
- [ ] Camera commands: `ZOOM_TO`'s angle, `TRACK_TO_MARKER`, `TRACK_SHAMAN_TO_ANGLE`, `CAMERA_ROTATION`/
  `STOP_CAMERA_ROTATION`.
- [ ] Message commands left (unused by the shipped levels): `SET_MSG_DELETE_ON_RMB_ZOOM`,
  `_CREATE_RETURN_MSG_ON_RMB_ZOOM`, `_OPEN_DLG_ON_RMB_DELETE`, `SET_MSG_ID`.
- [ ] Check that levels 2100/2110/2131 (no script file) fall back to no script cleanly end to end.

## Tooling
- [ ] A decompiled-listing pretty-printer in `pop3-ai-script`, so `just level-info` prints the level's tribes' scripts
  next to its things, triggers and markers.
- [ ] `cpscr081`/`cpscr099`'s smaller layouts, only if ever needed (no level slot uses them).

## Flybys and camera
- [ ] `flyby::tooltip_at` (rev/ai.md "Rally details, the wildmen task's start check, the drum tower garrison, the
  flyby tooltip"): no 6-cell search; index 0 = a stone head on the point's own cell, index 1 = the building on that
  cell (any tribe), nothing else; an empty cell shows nothing (and clears the previous notice); the notice follows
  that unit for the duration.
- [ ] A test that `game_core::ai_script` starts level 1's flyby at turn 72 from the script's own gate
  (`EVERY 8`-ish block, `INT_GAME_TURN > 70`, one-shot user variable), not a hardcoded turn.
- [ ] Zoom's bend/K blend: `terrain_mesh::CurveParams::curvature` stays fixed; tie it to zoom once the preset
  fields are identified (and see [terrain.md](terrain.md)'s vertex-shader curvature: rebuilding the mesh per zoom
  step is costly).
- [ ] Camera zoom from `VCONFIG0.DAT` (rev/camera.md "Flyby zoom presets (VCONFIG0.DAT)"): the smoothly
  changing field is the camera pitch; a script zoom z blends the resolution row's sub-record 0 toward sub-record 2
  (out, z < 0) or 3 (in, z > 0) by |z| / 100 (K, Q, pitch and two more fields), so zoom 80..100 comes from the
  table, not extrapolation; manual zoom keys ease to slots 0-3 including Q, so they change the field of view too.

## `constant.dat`
- [ ] The rest of `constant.dat` through `Constants`, one group at a time like `SpellStats` (constants.md "Use here"):
  the trees' wood (`TREE*_WOOD_VALUE`/`_GROW`) and `WOOD_<P>`, key names in constants.md "Contents". `CONV_SPY`'s duplicate entry is read by position: only matters if a future group needs it.
- [ ] Lockstep constants check: `SpellBook::constants_hash` and `Message::Handshake` exist, but nothing calls them
  (no host/join flow; multiplayer.md "Wire format").
- [ ] `SET_ATTACK_VARIABLE`'s later codes (rev/ai.md "ATTACK, PUT_PERSON_IN_DT and the vehicle tasks"): the
  attack overwrites its 0 as it runs, 6 too few vehicles, 4 nobody to send by vehicle, 51 nobody left to attack,
  52 attacked but the regroup timed out, 5 ended otherwise (ours: only 0, 1 and 3).
- [ ] `ATTACK`'s gathering (same section): each type's share of `num`, nearest first, then any type for the rest,
  setting off as soon as anyone was recruited; the group moves together and regroups before the attack orders.
- [ ] `ATTACK_BY_BOAT`/`_BALLOON` (same section): dropped (result 6) when the tribe has fewer than
  `ceil(force / seats)` ready vehicles of the kind; ours lets the rest walk.
- [ ] `PUT_PERSON_IN_DT` (same section): skip when the tower already holds one of that model or the shaman, and put
  out any occupant of another type instead of needing room (ours: only while it has room).
- [ ] `VEHICLE_PATROL` (same section): one errand per call, firewarriors only, a single pass of moves to its
  markers in order (ours: parked vehicles looping the route, no firewarriors recruited).
