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
- [ ] `ai::default_attrs`: the original wipes the `cpatr` attributes at load, so every attribute a script does not
  set is 0 (`PREF_*_PEOPLE` included), except `SPELL_DELAY` 12 and `BOAT_HOUSE_BROKEN` (rev/ai.md "AI
  script opcodes: buckets, NAV_CHECK, one-shots, head triggers, flyby end"). Start them at 0 and ignore the file's
  attributes (ai-scripts.md "Attributes").
- [ ] `TRAIN_PEOPLE_NOW`'s refill count: only a finished warrior counts, a brave on its way or inside does not, so the
  128-turn "no warrior: train 1" rule repeats and a level-1 refill gives 2 warriors (measured twice), not 1.
- [ ] `MAX_TRAIN_AT_ONCE` 1: a second trainee waits outside until the first comes out.
- [ ] Training funding (rev/buildings.md "Training speed and shaman stationing"): every controller funds its
  training huts first with half its income per hut, capped at cost/32 per income turn; a computer tribe banks the
  rest and gets the hut's mana back when the specialist comes out (time only); a human adds a second pass when no
  spell charges. Explains 130/250/286 (computer) and about 100 (human). Model the refund and the CP pass in ours.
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
  auto-cast `base` flag and `ai_defend_base` (rev/ai.md "Shaman targeting, guards and the base marker"): with a
  base marker, centre = its cell, radius = the set radius; without, centre = the home point (the first AI building
  site, else the start point) and radius 7 cells, then half the farthest building's distance from the first site
  plus `DEFENSE_RAD_INCR` (at least 1). The base marker never moves the home point.
- [ ] `DEFEND_SHAMEN n` / `SEND_SHAMEN_DEFENDERS_HOME` (same section): one request at a time; pick n free followers,
  n x `AWAY_*` share / 100 of each type then any type for the rest, and give them a guard order on the shaman (our
  G key); "home" sends every follower holding a guard order of the tribe to the home point.
- [ ] `[DONT_]TARGET_FIREWARRIORS` / `_BLUE_SHAMAN` / `_BLUE_DRUM_TOWERS` and `TARGET_PLAYER_DT_AND_S team` (same
  section): before the `SET_SPELL_ENTRY` slots, period 4 x `SHAMEN_BLAST` turns (0 = never; our ticks x 10/12):
  Lightning at the target tribe's shaman in range; Lightning at its first drum tower garrisoned by a firewarrior or
  preacher (half a period later); a Blast near our shaman after a firewarrior shot hit her (mana > Blast cost +
  50 000). Also with `SHAMEN_BLAST` > 0: a Blast on her own cell every period while she fights, and the
  counter-attack's Blast at an intruder in range. Drop ai-scripts.md's "blast damage" reading of `SHAMEN_BLAST`.
- [ ] Shaman orders: the native engine never moves her (only `ai_cast_if_ready` and being an attack target).
  Needed by `PREACH_AT_MARKER`, `CONVERT_AT_MARKER`, `SEND_ALL_PEOPLE_TO_MARKER` (all no-ops) and by the drum-tower
  rally below (ai-scripts.md "People, buildings and orders").
- [ ] Drum-tower rally (live on level 25: red builds its `SET_DRUM_TOWER_POS` tower, the shaman goes in, followers
  gather round): the attack muster at the site or the drum tower before marching (`ai_attack` sets off at once;
  `INT_ATTR_DONT_GROUP_AT_DT` unread), and that spot as the idle followers' default stand (ai-scripts.md "Attacks
  and spells").
- [ ] Repair by a computer tribe: `ai_next_building` only picks kinds the tribe doesn't have, so a worn but standing
  building it owns (drum tower included) is never re-noticed after `work.rs`'s `empty_building`. Add a "built but
  needs repair" check reusing `ai_construct_building`'s `build_orders`.
- [ ] Shaman stationing (`STATE_SPELL_DEFENCE x z ON`, rev/buildings.md "Training speed and shaman
  stationing"): each turn she searches 9 cells around the point for an own, finished drum tower she can reach and
  enters it, else stands on the first reachable cell; restarts every 256 turns. A tower under repair (state 1) is
  skipped, so she waits beside it (level 25). Not DEFEND/guard logic.
- [ ] `ATTACK`'s `damage` threshold for a `Building` goal: `WorldEvent::Wear` carries no attacker, so a building
  sortie cannot count its damage and fights on.
- [ ] The seven `STATE_*` bits stored but never read: `FETCH_WOOD`, `SHAMAN_GET_WILDS`, `HOUSE_A_PERSON`,
  `BRING_NEW_PEOPLE_BACK`, `POPULATE_DRUM_TOWER`, `PREACH`, `FIREWARRIOR_DEFEND` (cpscr021 turns all seven on;
  ai-scripts.md "States").
- [ ] `INT_ATTR_PREF_{SPY,RELIGIOUS,WARRIOR,FIREWARRIOR}_TRAINS`: `ai_next_building` picks by population band only, so
  a script cannot steer which training building comes next (cpscr021's main lever).
- [ ] Garrison and vehicle tasks (`STATE_BUILD_VEHICLE`, `VEHICLE_PATROL`, `ATTACK_BY_BOAT`/`_BALLOON`), and the
  original's worker-selection/site-search tie-breaking (ours: bounded random site search, idle braves in id order).
- [ ] `SET_BUCKET_USAGE`/`SET_BUCKET_COUNT_FOR_SPELL` (rev/ai.md "AI script opcodes: buckets, NAV_CHECK,
  one-shots, head triggers, flyby end"): a per-spell recent-cast bucket; each cast fills one (up to the spell's
  computer max charges), one drains every `n * 64` turns, and the AI may not cast the spell while it is full. Off
  by default, `n` 1.
- [ ] `GIVE_UP_AND_SULK`'s last sweep effect: tear down the tribe's own "soul convert 2" conversions, i.e. abort its
  `Action::Listening` candidates the way `sermon::tend_sermons` already does (ai-scripts.md "Other ON/OFF switches").

## Script commands and queries
Every command not listed as real in ai-scripts.md "What this means here" falls through `ScriptEnv::do_call`'s no-op.
- [ ] `SPELL_ATTACK` leftovers (ai-scripts.md "SPELL_ATTACK", rev/ai.md "SPELL_ATTACK and GET_SPELLS_CAST"): the
  short waits (3, then 5) and person state 14 before she sets off, the camera/selection notice at the marker, the
  home point as the original's (first AI building site, else the start point; ours `ai_base`).
- [ ] Human check of level 10 with an install (`SPELL_ATTACK`): the computer erodes the player's start island with
  a chain of Erosions over the first minutes.
- [ ] `IS_PRISON_ON_LEVEL $v` (rev/worship.md "Worship: totem re-arm, head damage, gift effects, cinematic,
  prison"): 1 while a prison building exists on the map, else 0 (level 15 uses it to stop its countdown).
- [ ] Queries still answering nothing: `NAV_CHECK`, the remaining human-watching queries; the rest of `headcount`/`housing` as
  internal variables.
- [ ] `SET_ATTACK_VARIABLE`, `NAV_CHECK`, `I_HAVE_ONE_SHOT` (same section): ATTACK writes 0/1/2/3 (queued, cap, no
  slot, no target) to the chosen variable (default 0); `NAV_CHECK` gives -1/0/1 and with `remember` hands its
  target to the next ATTACK; `BUILDING_TYPE` reads 1 only while a building one-shot is held.
- [ ] `REMOVE_HEAD_AT_POS` (sink a head; `GameMap::head_triggers_left` exists).
- [ ] `GET_HEAD_TRIGGER_COUNT` is the trigger's `NumOccurences` left (0 also for unlimited, negative when
  disabled); `PARTIAL_BUILDING_COUNT` affects only the next building-count read, then clears (same section).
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
  conversion, clamped 8..24 fps, is an artefact; rev/camera.md "Flyby timing").
- [ ] Draw `FLYBY_SET_EVENT_TOOLTIP` popups (parsed and resolved; x/z need the same half-cell scaling as `POS`).
- [ ] `FLYBY_SET_END_TARGET x z angle zoom`: the 4th field is the zoom; used only when the player skips a flyby,
  the camera glides to it over 2-3 s (same section). Implement on skip.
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
  the other `TRAIN_MANA_BAND_*` bounds, unit speed, `FIGHT_DAMAGE_<P>`, wood (`WOOD_<P>`, `WOOD_<BUILDING>`,
  `TREE*_WOOD_*`), each needing its exact key names confirmed first. Also confirm the guessed `LIFE_<P>` suffixes
  against a decoded file (needs an install). `CONV_SPY`'s duplicate entry is read by position: only matters if a
  future group needs it.
- [ ] Lockstep constants check: `SpellBook::constants_hash` and `Message::Handshake` exist, but nothing calls them
  (no host/join flow; multiplayer.md "Wire format").
