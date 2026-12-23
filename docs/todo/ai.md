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
- [ ] Goal sweep order (rev/ai.md "The goal sweep's order"): construction first, bring-new-people-back (task 5)
  last, the ten between in a rotating order (each call counted, one bubble pass per sweep puts the least asked
  first); the base watch (task 9) before them. Ours (`tend_native_ai`): construct, train, then preacher or
  defender, fixed.
- [ ] `STATE_FETCH_WOOD` (task 1, rev/ai.md "Wood, housing, converts and spare defenders (tasks 1, 3, 5, 15)", not
  implemented): up to 2 braves (nearest to the centre, none from a building, with a route; else a builder from a
  site with more than 2) cut wood at the first tree found on the spiral (40 cells a run) and drop it as piles at the
  destination (kinds 7, 3, 9); an idle own person already carrying wood found first is just sent there. Two callers:
  a build site whose stage has not moved for about 200 turns (spiral from ring 4, wood to the site), and the sweep
  while `EXTRA_WOOD_COLLECTION` is ON (rings of `SET_WOOD_COLLECTION_RADII` round its point or home, wood to the AI
  home point). At most 2 at once.
- [ ] `STATE_HOUSE_A_PERSON` (task 3, rev/ai.md "Wood, housing, converts and spare defenders (tasks 1, 3, 5, 15)",
  not implemented): on the sweep, the first homeless person at rest (not the shaman, not a ghost, not a trainee or
  crew) goes into a hut: the last small/medium hut within 10 cells with one place left, else the nearest
  small/medium within 10, else the last non-full hut anywhere; with nobody homeless, a lone occupant of a
  small/medium hut or someone in the large hut is moved the same way (no order when the pick is its own hut). Braves
  only under the global flag bit 0x10. Independent of `tend_auto_housing`.
- [ ] `STATE_BRING_NEW_PEOPLE_BACK` (task 5, rev/ai.md "Wood, housing, converts and spare defenders (tasks 1, 3, 5,
  15)", not implemented): new converts (Convert spell, sermon) carry a mark; the sweep's last category sends every
  marked person of the tribe to the AI home point (kind 3) and clears the mark. Without it (and for the player) the
  mark goes after 256 idle turns: the person walks to the nearest own drum tower door, or the tribe position, when
  16+ cells away.
- [ ] `STATE_FIREWARRIOR_DEFEND` (task 15, rev/ai.md "Wood, housing, converts and spare defenders (tasks 1, 3, 5,
  15)") in `ai_post_defender`: gate on bit 15 (not `DEFEND_BASE` alone: task 9 must run, so both) and
  `INT_ATTR_USE_PREACHER_FOR_DEFENCE` != 0, only on a base-watch pass with no intruder, the other half of the
  preacher roll; quota (warriors + firewarriors) / 2 minus those on a guard ring, not `MAX_DEFENSIVE_ACTIONS`; the
  point a random offset of up to (settlement radius - `DEFENSE_RAD_INCR`) cells per axis round home (3 cells before
  any building), then the first of 23 spiral cells on walkable ground inside the settlement area; the nearest
  warrior or firewarrior gets a guard-ring order (kind 11) there.
- [ ] `STATE_FETCH_LOST_VEHICLE`'s ferry (rev/vehicles.md "FETCH_LOST_VEHICLE (task 18, 0x4CA320)", "The ferry
  trip"; ours, `ai_fetch.rs`, skips a lost vehicle he cannot walk to): "can walk" is a straight-line step test,
  not a route; out of reach, the walker boards the ferry (from its exit point, giving up if it moved 10 half cells),
  takes its driver's seat, drives it towards the lost vehicle and hops across once within 568 on both axes; the
  ferry's crew stays aboard and it parks where he left it.
- [ ] Riders given an order stay aboard (rev/vehicles.md "Vehicle passengers given an order", corrected 2026-12-23,
  measured for a balloon): the first rider with a live order (not "board this vehicle"), or a shaman in state 38,
  takes seat 0 each vehicle turn and the vehicle follows that order; a move keeps him aboard to the end. He gets
  off: near his destination on any other order (balloon within 1040; boat at the route's landing waypoint,
  firewarriors on attack orders excepted), by boarding another vehicle within 568, on a guard-ring order at a
  resting place, at the end of a player-flagged order list, or by a task's own put-off. Check ours: a rally's passengers (`SEND_ALL_PEOPLE_TO_MARKER`), a
  pilot's retreat move.
- [ ] `ATTACK_BY_BOAT`/`_BALLOON` landing (rev/vehicles.md "Vehicle passengers given an order"): riders on attack
  orders stay aboard and one drives; a balloon puts its driver off within 1040 (per axis) of his destination (the
  next rider with an order then drives), a boat lands its driver's group at the route's landing waypoint (measured
  on level 18: the boat parks by the shore, the riders' attack orders start aboard, one drives it in and they all
  land together ~2 cells inland, the pilot stays); firewarriors stay aboard and fight from it. Ours
  (`ai_vehicles.rs`) puts them off to attack. With `STATE_FETCH_FAR_VEHICLE` on, the pilot's boat is then driven
  home by task 19 at once. A disguised spy who drives a vehicle makes it his disguise's tribe's.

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
