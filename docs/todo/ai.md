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
- [ ] [spec] The training goal (`train`, task 6, rev/ai.md "The goal sweep's order"), whose evaluator was never read:
  whether people already walking to training or inside count towards the `PREF_*_PEOPLE` share, and the share of what;
  how it chooses between several kinds or buildings (at random?); what `MAX_TRAIN_AT_ONCE` limits; how many it sends a
  sweep. Ours (`ai_next_trainee`, guessed) counts finished people only, takes the first kind short in a fixed order,
  sends 2 a sweep and ignores `MAX_TRAIN_AT_ONCE`: 10 braves wanting 10 % warriors made 6, not 1. The CC0 docs of
  [Populous Ascension](https://github.com/Josh-Ascension/Populous_3_Ascension/blob/main/docs/engine/decodes/ai_train_pace.md)
  say those on their way count and the choice is random: to confirm.

## Script commands and queries
Every command not listed as real in ai-scripts.md "What this means here" falls through `ScriptEnv::do_call`'s no-op.
- [ ] Human check of level 10 with an install (`SPELL_ATTACK`): the computer erodes the player's start island with
  a chain of Erosions over the first minutes.
- [ ] [spec] Script commands the shipped levels use whose effect nobody knows (once or twice each):
  `FIX_WILD_IN_AREA`, `MARVELLOUS_HOUSE_DEATH`, `GET_NUM_PEOPLE_BEING_PREACHED` (the team's listeners, or its preachers'?);
  and what `INT_CP_FREE_ENTRIES` counts (26 reads; ours: free task slots, a guess).
- [ ] Camera commands left (unused by the shipped levels): `TRACK_TO_MARKER`, `TRACK_SHAMAN_TO_ANGLE`, `CAMERA_ROTATION`/
  `STOP_CAMERA_ROTATION`.
- [ ] Message commands left (unused by the shipped levels): `SET_MSG_DELETE_ON_RMB_ZOOM`,
  `_CREATE_RETURN_MSG_ON_RMB_ZOOM`, `_OPEN_DLG_ON_RMB_DELETE`, `SET_MSG_ID`.

## Tooling
- [ ] `cpscr081`/`cpscr099`'s smaller layouts, only if ever needed (no level slot uses them).

## Flybys and camera
- [ ] Zoom's bend/K blend: `terrain_mesh::CurveParams::curvature` stays fixed; tie it to zoom once the preset
  fields are identified (and see [terrain.md](terrain.md)'s vertex-shader curvature: rebuilding the mesh per zoom
  step is costly).
- [ ] Camera zoom from `VCONFIG0.DAT` (rev/camera.md "Flyby zoom presets (VCONFIG0.DAT)"): the smoothly
  changing field is the camera pitch; a script zoom z blends the resolution row's sub-record 0 toward sub-record 2
  (out, z < 0) or 3 (in, z > 0) by |z| / 100 (K, Q, pitch and two more fields), so zoom 80..100 comes from the
  table, not extrapolation; manual zoom keys ease to slots 0-3 including Q, so they change the field of view too.

## `constant.dat`
- [ ] Lockstep constants check: `SpellBook::constants_hash` and `Message::Handshake` exist, but nothing calls them
  (no host/join flow; multiplayer.md "Wire format").
