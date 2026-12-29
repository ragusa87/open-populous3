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
  green plays; no `PREF_*`, so it trains warriors only from its script, once blue has killed most of its own,
  likely overshooting; it stations its shaman by a drum tower. Confirm live, compare.
- [ ] Check in a level-1 run that crossing to red's island starts no raid (needs > 2 red warriors, never reached) and
  only red's base defence reacts, sending its warrior and braves together.

## Script commands and queries
Every command not listed as real in ai-scripts.md "What this means here" falls through `ScriptEnv::do_call`'s no-op.
- [ ] Marker guards topped up, not doubled (rev/ai.md "PopScript's marker/guard commands, confirmed as task 24"): take the
  tribe's people already on guard at the entry's markers off its counts (braves, warriors, firewarriors, preachers in
  that order), skip a whole group, and skip one with nobody free instead of keeping it at the head of the queue
  (`GameMap::ai_send_guards`). Those who only stand (`ONLY_STAND_AT_MARKERS`) do not count as on guard.
- [ ] `PRAY_AT_HEAD n` as a total (rev/ai.md "PRAY_AT_HEAD (task 26)"): count those already praying, pick by the `AWAY_*`
  shares then anyone, the shaman only when `AWAY_SHAMAN` is set; ours sends `n` more each time (`GameMap::ai_pray_at_head`).
- [ ] `GUARD_WITH_GHOSTS` (same section as the guards): recruits the tribe's ghosts of any kind; ours ignores the token. No shipped
  script uses it.
- [ ] `SPELL_ATTACK` leftovers (ai-scripts.md "SPELL_ATTACK", rev/ai.md "SPELL_ATTACK and GET_SPELLS_CAST"): the
  short waits (3, then 5) and person state 14 before she sets off, the camera/selection notice at the marker.
- [ ] Human check of level 10 with an install (`SPELL_ATTACK`): the computer erodes the player's start island with
  a chain of Erosions over the first minutes.
- [ ] Queries still answering nothing: the remaining human-watching queries; the rest of `headcount`/`housing` as
  internal variables.
- [ ] Camera commands left (unused by the shipped levels): `TRACK_TO_MARKER`, `TRACK_SHAMAN_TO_ANGLE`, `CAMERA_ROTATION`/
  `STOP_CAMERA_ROTATION`.
- [ ] Message commands left (unused by the shipped levels): `SET_MSG_DELETE_ON_RMB_ZOOM`,
  `_CREATE_RETURN_MSG_ON_RMB_ZOOM`, `_OPEN_DLG_ON_RMB_DELETE`, `SET_MSG_ID`.
- [ ] Check that levels 2100/2110/2131 (no script file) fall back to no script cleanly end to end.

## Tooling
- [ ] `cpscr081`/`cpscr099`'s smaller layouts, only if ever needed (no level slot uses them).

## Flybys and camera
- [ ] A test that `game_core::ai_script` starts level 1's flyby at turn 72 from the script's own gate
  (a once-only `EVERY` block gated on the game turn), not a hardcoded turn.
- [ ] Zoom's bend/K blend: `terrain_mesh::CurveParams::curvature` stays fixed; tie it to zoom once the preset
  fields are identified (and see [terrain.md](terrain.md)'s vertex-shader curvature: rebuilding the mesh per zoom
  step is costly).
- [ ] Camera zoom from `VCONFIG0.DAT` (rev/camera.md "Flyby zoom presets (VCONFIG0.DAT)"): the smoothly
  changing field is the camera pitch; a script zoom z blends the resolution row's sub-record 0 toward sub-record 2
  (out, z < 0) or 3 (in, z > 0) by |z| / 100 (K, Q, pitch and two more fields), so zoom 80..100 comes from the
  table, not extrapolation; manual zoom keys ease to slots 0-3 including Q, so they change the field of view too.

## `constant.dat`
- [ ] The rest of `constant.dat` through `Constants`, one group at a time like `SpellStats` (constants.md "Use here"):
  `WOOD_<P>` (the wood carried), key names in constants.md "Contents". `CONV_SPY`'s duplicate entry is read by position: only matters if a future group needs it.
- [ ] Lockstep constants check: `SpellBook::constants_hash` and `Message::Handshake` exist, but nothing calls them
  (no host/join flow; multiplayer.md "Wire format").
