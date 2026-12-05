# Computer players (AI) backlog

Open work on the computer players: the native engine (`game_core::ai`), the PopScript interpreter
(`pop3-ai-script`, `game_core::ai_script`) and what they drive. Facts and traced behaviour:
[ai-scripts.md](../specs/ai-scripts.md) (its "What this means here" lists what is implemented),
[constants.md](../specs/constants.md). Priority tier: 2 (see [TODO.md](../../TODO.md)). Tick/remove an item in the
commit that does it; add what you leave undone.

## Training and defaults (live traces of levels 1 and 2)
Level 1 measured live: ai-scripts.md "Worked example: level 1's opening flyby" and pop3-rev-analysis.md "Level 1,
live: when red trains, and what the bridge really triggers".
- [ ] [spec] Trace level 2 the same way: when each computer tribe starts training, which trainings, at what turn,
  how many; compare with ours.
- [ ] `ai::default_attrs` starts every computer tribe at `PREF_WARRIOR_PEOPLE` 20, `PREF_FIREWARRIOR_PEOPLE` 10,
  `PREF_RELIGIOUS_PEOPLE` 10, `PREF_SPY_PEOPLE` 5: the original's live values, when the script sets none, are 0 (red
  on level 1 never trains on its own). Start them at 0 and re-check the other guessed defaults the same way (the only
  unset non-zero value read live was `SPELL_DELAY` 12) (ai-scripts.md "Attributes").
- [ ] `TRAIN_PEOPLE_NOW`'s refill count: only a finished warrior counts, a brave on its way or inside does not, so the
  128-turn "no warrior: train 1" rule repeats and a level-1 refill gives 2 warriors (measured twice), not 1.
- [ ] `MAX_TRAIN_AT_ONCE` 1: a second trainee waits outside until the first comes out.
- [ ] [spec] Time inside a training hut: 100 turns (human, measured 4 times), 130-286 turns (computer); the spread
  is unexplained.
- [ ] Killing a tribe's shaman when it has no reincarnation (level 1's red) kills every person of that tribe the same
  turn, which wins the level. Ours: she only becomes a spirit (`unit.rs`'s no-site fallback).
- [ ] Check in a level-1 run that crossing to red's island starts no raid (needs > 2 red warriors, never reached) and
  only red's base defence (radius 7) reacts, sending its warrior and braves together.

## Native engine
- [ ] Guard and patrol groups from markers: `ONLY_STAND_AT_MARKERS`, `SET_MARKER_ENTRY`, `MARKER_ENTRIES`,
  `GUARD_AT_MARKER`, `GUARD_BETWEEN_MARKERS`, `CLEAR_GUARDING_FROM` (ai-scripts.md "Markers, guards and the base";
  `GameMap::markers` is threaded in). Likely the source of level-1-style "red attacked me early" reports: nothing
  confines a tribe's people to their markers, and `ai_defend_base`'s guessed radius has nothing to stay narrow
  against. The group's walk/circle order was never found: reuse our patrol points (units.md "Patrol orders"), tag it
  `[guess]`; losses are not replaced.
- [ ] `SET_BASE_MARKER`/`SET_BASE_RADIUS` (and `RESET_BASE_MARKER`) in place of `AI_BASE_RADIUS_GUESS`, used by the
  auto-cast `base` flag and `ai_defend_base`.
- [ ] Shaman orders: the native engine never moves her (only `ai_cast_if_ready` and being an attack target).
  Needed by `PREACH_AT_MARKER`, `CONVERT_AT_MARKER`, `SEND_ALL_PEOPLE_TO_MARKER` (all no-ops) and by the drum-tower
  rally below (ai-scripts.md "People, buildings and orders").
- [ ] Drum-tower rally (live on level 25: red builds its `SET_DRUM_TOWER_POS` tower, the shaman goes in, followers
  gather round): the attack muster at the site or the drum tower before marching (`ai_attack` sets off at once;
  `INT_ATTR_DONT_GROUP_AT_DT` unread), and that spot as the idle followers' default stand (ai-scripts.md "Attacks and
  spells").
- [ ] Repair by a computer tribe: `ai_next_building` only picks kinds the tribe doesn't have, so a worn but standing
  building it owns (drum tower included) is never re-noticed after `work.rs`'s `empty_building`. Add a "built but
  needs repair" check reusing `ai_construct_building`'s `build_orders`.
- [ ] [spec] Whether the shaman stands guard beside a building under repair (seen on level 25) comes from the generic
  AI positioning (DEFEND/guard logic): the shaman-specific "stand guard" person state is gated behind a debug option
  off in normal play (pop3-rev-analysis.md "Native AI").
- [ ] `ATTACK`'s `damage` threshold for a `Building` goal: `WorldEvent::Wear` carries no attacker, so a building
  sortie cannot count its damage and fights on.
- [ ] The seven `STATE_*` bits stored but never read: `FETCH_WOOD`, `SHAMAN_GET_WILDS`, `HOUSE_A_PERSON`,
  `BRING_NEW_PEOPLE_BACK`, `POPULATE_DRUM_TOWER`, `PREACH`, `FIREWARRIOR_DEFEND` (cpscr021 turns all seven on;
  ai-scripts.md "States").
- [ ] `INT_ATTR_PREF_{SPY,RELIGIOUS,WARRIOR,FIREWARRIOR}_TRAINS`: `ai_next_building` picks by population band only, so
  a script cannot steer which training building comes next (cpscr021's main lever).
- [ ] Garrison and vehicle tasks (`STATE_BUILD_VEHICLE`, `VEHICLE_PATROL`, `ATTACK_BY_BOAT`/`_BALLOON`), and the
  original's worker-selection/site-search tie-breaking (ours: bounded random site search, idle braves in id order).
- [ ] [spec] `SET_BUCKET_USAGE`/`SET_BUCKET_COUNT_FOR_SPELL` (cpscr021 rescales the 16 spells' counts by population
  band every 90 turns): meaning unknown (wiki "?"); then implement (ai-scripts.md "Attacks and spells").
- [ ] `GIVE_UP_AND_SULK`'s last sweep effect: tear down the tribe's own "soul convert 2" conversions, i.e. abort its
  `Action::Listening` candidates the way `sermon::tend_sermons` already does (ai-scripts.md "Other ON/OFF switches").

## Script commands and queries
Every command not listed as real in ai-scripts.md "What this means here" falls through `ScriptEnv::do_call`'s no-op.
- [ ] Queries still answering nothing: `NAV_CHECK`, `GET_SPELLS_CAST` (needs a casts counter), `IS_PRISON_ON_LEVEL`
  (no `var_field` in its table), the remaining human-watching queries; the rest of `headcount`/`housing` as internal
  variables.
- [ ] [spec] What `SET_ATTACK_VARIABLE` receives, `NAV_CHECK`'s `remember`, and `I_HAVE_ONE_SHOT`'s `BUILDING_TYPE` form.
- [ ] `REMOVE_HEAD_AT_POS` (sink a head; `GameMap::head_triggers_left` exists).
- [ ] [spec] Confirm `GET_HEAD_TRIGGER_COUNT` gives the activations left (ours, read from three levels' scripts) and
  that `PARTIAL_BUILDING_COUNT` lasts one read (ai-scripts.md "Level events", "People, buildings and orders").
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
- [ ] Flyby timing: keyframe `start`/`duration` are tenths of a second (1.2 turns each), but `flyby.rs` reads them as
  turns (`now.turns_since`): every flyby plays 17 % too fast. Keep the 0.1 s intent only (the original's frame-rate
  conversion, clamped 8..24 fps, is an artefact; pop3-rev-analysis.md "Flyby timing").
- [ ] Draw `FLYBY_SET_EVENT_TOOLTIP` popups (parsed and resolved; x/z need the same half-cell scaling as `POS`).
- [ ] `FLYBY_SET_END_TARGET`'s 4th field (maybe a marker to snap to): [spec] confirm on a second script, then implement.
- [ ] A test that `game_core::ai_script` starts level 1's flyby at turn 72 from the script's own gate
  (`EVERY 8`-ish block, `INT_GAME_TURN > 70`, one-shot user variable), not a hardcoded turn.
- [ ] Zoom's bend/K blend: `terrain_mesh::CurveParams::curvature` stays fixed; tie it to zoom once the preset fields
  are identified (and see [terrain.md](terrain.md)'s vertex-shader curvature: rebuilding the mesh per zoom step is
  costly).
- [ ] [spec] Camera flyby state, left open (ai-scripts.md "Flyby camera"): what moves the camera field that changes
  smoothly during level 1's flyby, which none of the 5 channels writes (correlates with the `TOOLTIP` span); what
  advances the current camera preset, so zoom 80..100 can be read from the preset table instead of extrapolated;
  whether manual zoom moves the screen scale (FOV) like the flyby does; the ~50 px constant offset in the screen
  origin X.

## `constant.dat`
- [ ] The rest of `constant.dat` through `Constants`, one group at a time like `SpellStats` (constants.md "Use here"):
  the other `TRAIN_MANA_BAND_*` bounds, unit speed, `FIGHT_DAMAGE_<P>`, wood (`WOOD_<P>`, `WOOD_<BUILDING>`,
  `TREE*_WOOD_*`), each needing its exact key names confirmed first. Also confirm the guessed `LIFE_<P>` suffixes
  against a decoded file (needs an install). `CONV_SPY`'s duplicate entry is read by position: only matters if a
  future group needs it.
- [ ] Lockstep constants check: `SpellBook::constants_hash` and `Message::Handshake` exist, but nothing calls them
  (no host/join flow; multiplayer.md "Wire format").
