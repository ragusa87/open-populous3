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
- [ ] [spec] A tribe going out (outcome.md "Automatic elimination", rev/turn.md "Tribe-out check: every 16 turns",
  cleanup): the fast decay clock's rate (ours: `OUT_DECAY` 40 wear a turn, a guess) and how fast the site's
  pillars sink (ours: 4 s, a guess).
- [ ] Check in a level-1 run that crossing to red's island starts no raid (needs > 2 red warriors, never reached) and
  only red's base defence (radius 7) reacts, sending its warrior and braves together.

## Native engine
- [ ] [spec] `SEND_ALL_PEOPLE_TO_MARKER` with housed or boarded people (rev/ai.md "Rally, preach and convert at a
  marker"): what the held move does to them (ours: out at the door, then the move), and the spiral's turn order.
- [ ] [spec] The get-wildmen task's own target search without a `CONVERT_AT_MARKER` cell (ours: the wildman nearest
  home), the unit of its 6-step drift (ours: cells), and its start check on vehicles and reachability (ours: none)
  (rev/ai.md "Rally, preach and convert at a marker").
- [ ] [spec] Task 9's preacher patrol radius: the term `(0x9607F8[tribe] - settlement radius) * 4` (ours: always
  24, its value when 0) and the tribe flag 0x8 that blocks it (rev/ai.md "Rally, preach and convert at a marker").
- [ ] The four `STATE_*` bits stored but never read: `FETCH_WOOD`, `HOUSE_A_PERSON`, `BRING_NEW_PEOPLE_BACK`,
  `FIREWARRIOR_DEFEND` (cpscr021 turns them on; ai-scripts.md "States").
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

- [ ] `SET_AUTO_BUILD` / `SET_AUTO_HOUSE` are game-wide (rev/ai.md "Global idle and push switches"): OFF stops
  every tribe's idle plan join / every hut's door pull, computer tribes included, whichever tribe's script ran it.
  Ours keeps them per tribe and the scripts set blue's only (`ai_script.rs`, `GameMap::auto_work`/`auto_housing`);
  make each one flag for all tribes. A computer tribe's own house search ignores `SET_AUTO_HOUSE`; ours gates it
  by `auto_housing` too (`tend_auto_housing`, `enter.rs`).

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
- [ ] [spec] Native AI findings §6i-§6r of `pop3-rev` docs/for-open-populous.md (archived-plans/pop3-rev-port.md):
  `SET_ATTACK_VARIABLE` (§6j), worker selection by nearest eligible candidate, not id order (§6k, likely a code
  change once ported), `ATTACK`'s gather/regroup states (§6l), guard/patrol groups never walk (§6m),
  `PUT_PERSON_IN_DT`'s tower chain (§6n), task 2's shaman Convert (§6o), task 19's vehicle loading (§6p), task 27's
  firewarrior vehicle coordinator (§6q), the vehicle-attack loop (§6r); port into rev/ai.md and ai-scripts.md.
