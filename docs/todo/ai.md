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
- [ ] Remove `GameMap::die_with_shaman` (outcome.md "Automatic elimination", rev/turn.md "Tribe-out check: every
  16 turns"): it has no original counterpart. A tribe whose reincarnation is off (or that is out of multiplayer
  lives) keeps its people when the shaman dies and is out only when its last person dies; the level-1 "measurement"
  behind it was one Lightning strike that killed all of red.
- [ ] Elimination cadence (same sections): the original checks every 16 turns (turn % 16 == 0, after turn 16), not
  every tick; a tribe is out with no living person (people inside buildings and vehicles count, buildings, wildmen,
  angels and spirits do not); going out removes its shaman's pending spirit.
- [ ] Check in a level-1 run that crossing to red's island starts no raid (needs > 2 red warriors, never reached) and
  only red's base defence (radius 7) reacts, sending its warrior and braves together.

## Native engine
- [ ] `SEND_ALL_PEOPLE_TO_MARKER` (`GameMap::ai_send_all_to`): every person of the tribe but the dying, the shaman,
  busy, housed and boarded people included; one shared point, the first walkable land cell of a square spiral round
  the marker (23 tries, 2x2-snapped; none found: nobody moves); ghosts get no order; nobody returns; no state gate,
  two calls queue two rallies (ai-scripts.md "People, buildings and orders", rev/ai.md "Rally, preach and convert
  at a marker (tasks 25, 11, 2)"). What a housed or boarded person does with the move is unverified: take them out
  by the door [guess] until a live check says otherwise.
- [ ] `PREACH_AT_MARKER` (`GameMap::ai_preach_at`) as the original's preach task: gates (`STATE_PREACH`, no other
  preach task in the tribe, a preacher, more than 4 of the 10 task slots free), skip when one of the tribe already
  preaches on that cell or a preacher is ordered there, the nearest eligible preacher (hut-resting ones in, tower
  garrisons, ghosts and staffed-building occupants out), an attack walk to the marker then a sermon there that
  repeats until re-tasked; no return (same sections).
- [ ] `CONVERT_AT_MARKER`: drop the `SPELL_ATTACK` errand; store a one-shot target for the get-wildmen task, and
  implement that task under `STATE_MED_MAN_GET_WILD_PEEPS` (`SHAMAN_GET_WILDS`): only while a wildman exists, the
  shaman only if at rest, walk to the target, drift toward the densest wildmen in 6-unit steps, cast Convert in
  range when mana and the recent-casts bucket allow (or early on the way with more than 4 wildmen round her), stop
  where she is, give up after the busy-slot counter passes 600 (same sections). Also lets the shaman stationing
  search pause while it runs (item below). The target search used without a marker is not traced: round home
  [guess].
- [ ] Task 9's preacher patrol: with `STATE_PREACH` on and `INT_ATTR_USE_PREACHER_FOR_DEFENCE` != 0, the base-watch
  task sends, on a 1-in-2 roll (else a spare defender), the nearest eligible preacher to preach at a random point
  round home (same sections).
- [ ] Shaman stationing leftover (ai-scripts.md "States" `SPELL_DEFENCE`): the "get wildmen" task (2) that pauses
  the search does not exist here. (A tower that lost wood is under construction again, so it is skipped until
  repaired, as the original's building state 1.)
- [ ] The six `STATE_*` bits stored but never read: `FETCH_WOOD`, `SHAMAN_GET_WILDS`, `HOUSE_A_PERSON`,
  `BRING_NEW_PEOPLE_BACK`, `PREACH`, `FIREWARRIOR_DEFEND` (cpscr021 turns them on; ai-scripts.md "States").
  `PREACH` and `SHAMAN_GET_WILDS` are now traced (the items above).
- [ ] [spec] Garrison and vehicle tasks as the original runs them: how task 14/16 picks and evicts a drum tower's
  garrison, what `STATE_BUILD_VEHICLE` builds and how many, how `ATTACK_BY_BOAT`/`_BALLOON` boards, lands and
  brings back, how `VEHICLE_PATROL` uses its 4 markers. Ours are guesses (`ai_garrison.rs`, `ai_vehicles.rs`,
  ai-scripts.md "States", "Attacks and spells", "Markers, guards and the base").
- [ ] [spec] The original's worker-selection/site-search tie-breaking (ours: bounded random site search, idle braves
  in id order; rev/ai.md "Native AI" "Open for a future session").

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
- [ ] Draw `FLYBY_SET_EVENT_TOOLTIP` popups (parsed and resolved; x/z need the same half-cell scaling as `POS`).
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
  the trees' wood (`TREE*_WOOD_VALUE`/`_GROW`) and `WOOD_<P>`, key names in constants.md "Contents"; speed's
  100-125 % roll per walk (rev/people.md "Walking speed") is not done. `CONV_SPY`'s duplicate entry is read by position: only matters if a future group needs it.
- [ ] Lockstep constants check: `SpellBook::constants_hash` and `Message::Handshake` exist, but nothing calls them
  (no host/join flow; multiplayer.md "Wire format").
