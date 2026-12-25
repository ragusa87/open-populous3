# Open questions

Part of the original engine analysis ([index](README.md)).

## Open questions
- Object face shading ("Object face shading"): `facs` bytes 56..57 (read by no model renderer); what 0x897987
  (grey vs white hover highlight, also a UI text colour switch) is set by; a screenshot to confirm the darkening
  table (a building at the focus vs near the bottom of the screen).
- Build panel buttons ("Build panel building buttons"): what the tribe's third building mask (availability 3,
  the one that adds the blinking sparkle) stands for; how the renderer's blend flag makes a disabled button's
  frame quads vanish while its sprites stay opaque.
- Convert wild ("Convert wild"): the phase of the effect's own 8-turn counter at birth (measured: first try 2 turns
  after the cast, twice); what `0x4D6660` does when a coast wildman in person state 8/3 "walks" (assumed: start
  moving along its new heading, not confirmed live).
- Reincarnation site ("Build/rebuild ritual", "Levelling"): what reads a rising pillar's `+0x6C` (256 → 0 over 8
  turns); what turns on the "remove the player's shaman" mode (level option byte 0x89B7A3 bit 0x2, only ever
  filled by block copies).
- Route planning ("Route planning and following"): the boat-leg helpers; a live check that a blocked walker keeps
  its route record and waypoint.
- Formations ("Formation membership: exact type match, never mixed"): live, whether a seated vehicle passenger is
  enlisted (statically reachable) and then dropped; a wildman through a push or a Convert (static: never state 10).
- Tribe-out ("Tribe-out check: every 16 turns"): whether housed people die inside under the level-lost trigger
  (static: yes); a live check of an opponent with reincarnation off losing only its shaman.
- Fog of war ("Fog of war"): whether the player's own people auto-attack enemies standing in unexplored cells
  (no fog check exists in the code, not tried live); live check that the D3D sky really never dims (the PNG
  skies are rebuilt only at level load). (Level 99/54, clicking and "in view" are answered.)
- Where `MANA_F_<PERSON>`, `MANA_F_HOUSED/WORKING/TRAINING` and `MANA_F_HUT_LEVEL_1..3` are applied. Only the max
  of the three activity percentages is stored, and its readers are not traced.
- What "busy" means (unit+0xE bit 7, unit+0xA7), and the preacher's extra check.
- Mana: a live check that a human tribe's bank stays 0 and that a cast leaves `poured` untouched ("Mana
  distribution and cast cost").
- Messages ("Messages: icons and the message dialog"): the exact click rules behind the unused `SET_MSG_*` RMB/LMB
  flags; which key maps Return to the dialog's OK.
- Encyclopaedia: the button and scroll-bar sprite ids; the title font; the counter that turns the 3D pictures.
- Front-end menus: what Esc on the main menu does when its two game flags are set (starts the last level?).
- Notifications: who reads the record `0x44D7F0` writes (`0x68B6A1`/`0x68C6xx`) beyond `render_land_ui_1`; which
  level-script `DO` commands map to its categories 1 and 2. (Alerts, the enemy spell cast one included, and the
  tower alert's sound and Space jump: "Alerts, group numbers and tower coverage".)
- Auto-attack: where the kinds' sprites are drawn (the record+6 offset could not be reproduced this session -
  unverified, not disproven); the preacher's own scan (0x51E7B0) is now traced ("Command groups", "Preacher
  conversion"); `0x51F030`'s mode A (the shaman's priest look) is read (2026-12-15, "Auto-attack"), its mode B and
  out-params only partly. The player's own UI → order call sites were not located ("Order kinds and player
  commands": the kind-giving helpers at 0x43B180-0x43BB54 are confirmed, but which exact code calls them from a
  mouse click is not); what flag 0x8 on a matched unit's state actually represents is still open (it may be a
  loosely-reused generic state table, not a purpose-built "in combat" flag - "Fight"); whether ordinary followers
  (not wildmen) ever reach the idle-fidget state 5 on their own ("Idle behaviour"), what order kind (if any) leads a
  person into the gather-wood state autonomously.
- Building ashes: the cliff rows' colours, the volcano cone's clearing, foundation sub 2's condition and its unit
  10/0x13.
- Terrain land colour (2026-10-20, resolved): `sunX`/`sunZ`/`sunBase` do NOT derive from `ShadeStart`/
  `ShadeRange`/`Inclination` in normal play - `sunlight_init_default` (0x401040) sets all three to a flat
  hardcoded 0x93 (147), live-confirmed identical on a level with on-disk `Inclination` 0x40 and one with 0x20.
  The day/night-style tick that would vary them (0x401350) and the alternate fixed-value path (0x401920) are
  both gated behind flag `0x895DA5 & 0x8`, live-confirmed off (`Inclination` unchanged after 77+ turns on both
  test levels). `game_core::shading::SunParams::default` now ships the flat 147/147/147 confirmed here, replacing
  the `ShadeRange`/`ShadeStart`-scaled guess it used to have. Still open: the `+0xE` low nibble's own derivation
  (the ambient term `cell_light` adds, `(low_nibble + 8) * 16`) - kept as a constant 0 placeholder; and whether
  flag `0x895DA5 & 0x8` is ever set in some game mode (multiplayer, a specific level, a graphics setting) where
  the day/night tick or the fixed-Inclination-64 path would actually run. Re-checked 2026-10-20 (prompted by a
  report that our render looks too bright overall): re-read both candidate write sites byte for byte
  (`level_land_processing_2` 0x44DF40 and the bulk level-load light pass 0x4BDD40) - both only ever READ this
  nibble (`and dl, 0xf` before folding it into the ambient term), never write it, and the level `.dat` file itself
  carries no separate per-cell field that could seed it (level-format.md: only per-vertex heights plus
  `LandBlocks`/`LandOrients`, byte-identical across all 41 levels, and `NoAccessSquares`). Nothing found this
  session writes it anywhere - raises confidence the placeholder 0 is actually right, not just unverified, though
  still not a positive proof (a write via some bulk memcpy/initialisation path not yet located would still be
  possible). The "too bright" report's cause turned out to be on our own rendering side, not this
  field - see TODO.md "Terrain" and terrain-textures.md "Our bake" (a palette texture colour-space bug, confirmed
  and fixed). **Correction, 2026-10-21: the "nothing writes it" conclusion above was wrong** - it only checked
  terrain-specific functions. A live read on `levl2001.dat` (the white-patch repro level) found this nibble
  nonzero (6) at the one cell under/near the hill's temple, zero everywhere else nearby, reproducible across a
  full game restart - so it is neither always 0 nor stale garbage. The real writers live in unit/object-movement
  code: `landscape_move_1` (0x403A00) and `landscape_set_unit_shadow` (0x403C10) both do
  `cell[+0xE] = (cell[+0xE] & 0xF0) | clamp(calc_unit_shade_value(cell), 0, 0xF)`, i.e. they replace only this
  low nibble, preserving the downhill-direction high nibble. `calc_unit_shade_value` (0x450D50) walks the things
  placed on/near that cell (via two separate thing-index fields in the cell record, +0x6 and +0x8, into the
  global thing-pointer table 0x890390) and sums a per-object-type/size shadow contribution (tables at 0x5A7271/
  0x5A725D/0x5A79C3) for every non-person thing found, clamped to 15. **So this nibble is not an ambient light
  constant at all - it's a dynamic 0-15 shadow intensity cast onto the ground by standing buildings/trees/
  scenery**, recomputed whenever an object is placed or moves, which is exactly why it's nonzero only under this
  hill's temple. `game_core::shading::CellShading`'s hardcoded `ambient_nibble = 0` is a real gap on any cell
  near a building, tree, or other scenery object, separate from (and unrelated to) the divisor/clamp question
  resolved just above - see `pop3-rev/docs/functions.tsv` rows `0x403a00`/`0x403c10`/`0x450d50`, and
  `pop3-rev/docs/plans/terrain-white-patch.md`. Not yet traced: what distinguishes the two thing-index roles
  (+0x6 vs +0x8) on the same cell, or the exact object-class/sub-kind values the weighting tables key on - left
  for a future session.
- Terrain land colour on flat low land: whether the land branch guards the displaced `bigfade` row against the
  water-authored rows (a row floor for land cells, or a smaller jitter near the shore); the traced formula has none
  ("Terrain land colour: the bigfade row and brightness").
- Flying faces: the per-turn gravity of a debris piece (`0x4E7A80` takes it from the piece's own movement profile,
  which row is not pinned down).
- Angel of Death (rev/angel-of-death.md): the check that makes it unselectable and unorderable; what draw class 10
  renders and whether object 157 is the winged death head's breakable twin; the head's +0x7C = 1 and how the head's
  own sink overlaps the shatter; whether the statue's angel first ticks on the firing turn or the next;
  interpolation between turns and the draw frame rate.
- Firewarrior fire: whether hfx 1124-1127 is the shot's fade; why 5 throws at a still preacher did nothing (a shield, or
  a preacher inside something; not a building in the way).
- Combat: whether a taunt (48-50) plays to its end (0x4D4DA0 resets a non-idle person to idle the next turn; the
  per-person `+0x7E` it sets may hold it), why pre-fight mode 2 exists as a slower lead-in to the same
  pull-out-and-throw mode 1 reaches directly (which caller passes which mode was not checked), the attacker's
  sub-state 8 when its target is already in a pre-fight.
- Training buildings (rev/buildings.md "The queue at the door"): what lowers the slot count from the exe's 5 to the
  1 read at run time (that 1 is why one trains at a time); why 2 of 8 trainees came out under new ids and 6 kept
  theirs; the queue spots past one lap; the meaning of `+0x9D` bit 0x4 and `+0x7E` set at the end; the reconversion
  building (type 9).
- Hut growth and repairs (rev/buildings.md "Who builds the next size", "Repairs: who rebuilds a damaged
  building"): whether a non-brave occupant really stops the growth dispatch of the braves after it; whether damage
  leaves the occupants inside (no eviction found); the old hut's removal skip on `+0x14` bit 0x40; what kind 10
  does on a building with `+0x9C` bit 0x8000 (0x497A30).
- AI marker commands (rev/ai.md "Rally, preach and convert at a marker (tasks 25, 11, 2)"): the kind-19 extra bytes
  (2, 2) of task 11; `0x4F61F0`'s occupant threshold; how often a tribe's AI tasks run, live (about once per k turns
  with k busy slots, an estimate).
- The shaman's priest look (rev/combat.md "Auto-attack"): who issues order kind 4 (no issuer found).
- Which field holds the gather sub-state: +0xA8 stays 0 while chopping, so the handler's state byte is elsewhere.
- What `TREE_DORMANT_TIME` does (maybe the time before a cut tree regrows or a new tree appears).
- Huts: what the growth placement check tests (footprint, population?).
- Prayer: what the "contest" countdown at trigger+0x6F does when several tribes pray at once.
- Vault icon: whether the clone discovery's own icon is drawn during its 6 turns (drawable flag 0x80 at +0x35, kept
  by the discovery and cleared by the marker), which glow sprite each animation clock value shows (14 steps, 16
  sprites), what game mode 3 is (no markers), and the ground light's parameters (4, 4, 0).
- Building stages: the fixed UV set the wood faces use (global 0x87CB03, filled at run time), why medium and
  large huts have mostly unflagged-as-wood faces, whether the class-9 companion (mesh 51) is drawn.
- Discovery cinematic: it advances once per drawn frame, uncapped ("Effect sprites, animated tiles and the frame
  clock"); the frame rate is the machine's own, nothing pins it (checked live, "Discovery cinematic: the reward
  flies to the panel"); still open: which side of the depth peak releases a face; whether the building path's
  arrival cut works; sound 0xCE's stop, the burst trails and heading, the mana swirl, all unchecked live. (The
  panel byte set after it is command-replay only, "Vault order, guard-post groups and the
  multiplayer flag".)
- Round 3/4 (2026-12-08): the level-15 prison execution live (a non-local Lightning kills the imprisoned shaman);
  the angel's velocity-limit row (+0x30); whether the native AI ever gives kind 33; level 2's training timeline
  live.

- Blast: why a pushed person gets two movement-and-gravity steps on its push turn (measured, "Who is pushed, how
  often, and the launch"); the first `BLAST_DAMAGE_PERSON` tick. (Answered 2026-12-08: the instance fields read
  live are 1280/140/98 in campaign play; the "vertical 132" is two pushes, 196, minus two gravity steps.)
- Walking: whether slopes change the speed, and the speeds of wildmen, the angel of death and creatures.
- Sites: whether the levelling forces every cell of its disc (which code creates/staggers the pillars at level
  load is now answered - "Build/rebuild ritual" above).
- Whirlwind ("Whirlwind mechanics"): who writes the segments' `+0x6A` (256 live, no writer found); the look over
  the two bright land bands (tints −2/−1, not crossed live) and in the software renderer over sea. Also: what a
  person flagged `+0x11` bit 0x8 is (skipped, only marked), the deselect call on entering state 24, a wood pile
  thrown
  onto water. (Bees and vehicles: "Whirlwind leftovers".)
- Spells: burning trees (scenery state 5), the partial building explosion of the earthquake, whether ghosts
  expire, what starts the landscape-shaping mode, what a person does when the ground under it floods, the
  building's second destroy reason (sub-state 2).
- Status markers: whether `frame_counter` 0x897981 advances per rendered frame or per turn, the anchor of the
  screen position the height offsets are taken from, what the colour tables (0x87D000 + n × 0x1000) do to an alpha
  sprite, the key behind commands 100/101 (health bars), and what +0x3C (a colour table index −15..15, 0x468B50)
  tints a person for. (Tribe +0x93D bit 0x8 is not "sees invisible people" - that guess is answered below, see
  "Tribe record" and "Spells".)

- Vehicles: whether anything sets vehicle state 9 at all (no writer found, "Whirlwind leftovers"); the 4
  neighbouring points of the boat landing flag 0x1000000; cell flag 0x4; `+0xC` bit 0x100000 (no stranding, no
  destruction); the movement passes and the state-7 destination searches (0x464AE0, 0x4651B0); 0x466FC0; table +0x6
  (838 / 839); whether a parked balloon's passengers can be hit; what a passenger put out over water does (drowns?).
  Live check of the 5000-turn abandon life. Where the exit point 0x466190 lands beyond a coast cell; where the route
  of a boat driven by a state-38 shaman ends at the shore (live).
- Volcano lava flow: the unnamed type-0x40 effect's (state 51) own role - spawned deterministically by the
  controller throughout cast-turns 120-240 (`ebp` 40-160, "Volcano rocks") as well as probabilistically by the
  lava spread, but what it actually does once alive is still untraced.
- Wildmen: state 0x22 (what "noticing" a nearby scenery-type-9 object or vehicle-type-3 object leads to) and the
  identity of those two types; the sub-state(8..19) → animation-id mapping in state 16.
- Camera flyby state (tribe_struct, see that section): `+0x28`'s raw-to-pitch-degrees transform; `+0x30`'s
  exact scale/offset (`+0x2c`'s writer is answered: it is the camera pitch copy, set by the zoom blend and
  the preset ease, "Flyby zoom presets (VCONFIG0.DAT)"); whether `FLYBY_SET_EVENT_ANGLE`'s documented "shortest
  way" rule is really contradicted by
  one long-way measurement, or whether that's just the `POS` channel's own confound on yaw (not yet
  separated). (`FLYBY_START`'s turn, `+0x24`'s scale, `+0x32`'s and `+0x34`'s roles are now all confirmed -
  removed from this list.)
- Campaign progress ("Campaign progress and the settings file"): the per-level record's results (+0, +12..+163);
  what byte 5012 holds. A live check: win level 1 and diff `SAVGAM00.HDR` before and after returning to the star
  map.
- Tutorial ("The tutorial level"): all 23 tutorial-flag readers are listed ("Campaign progress and the tutorial
  flag"); only the side panel's two display flags are unidentified (`draw_ui_panel`, the test at `0x5052C1`
  clears two locals read further on, e.g. at `0x50536E` and `0x505A38`).
- 2026-12-08 batch: which spell sits on the single-player Spells page's last slot (Volcano sorts past it with the
  file costs; live: dump the order array); what sets the fight-controller "joinable" bits that make a fight a target
  for any looker; the normal-launch look with the level's `al0-X` (relaunch with a quoted path or from the game
  folder, then screenshot the funnel and a shielded person); whether anything ever puts a vehicle in state 9. What
  the AI shaman's state flag 0x8 means (task 14 only re-orders her to the marker while it is set); level 10's
  erosion chain, live (timings, the island's end state).
- Lightning on a building (spells.md "Range"): whether a plan's cells carry its id. The person hover test
  (0x4697C2-0x4697CC): the role of `+0x35` bit 0x80 and `0x89C663` bit 0x40 is not traced.
- Pre-fight throw out of a building (combat.md "Pre-fight", "Attacking a building"): measured a steady ~130 units
  a turn for 17-19 turns (~4.7 cells), not the traced 100 decaying by 12/16 over 6 turns: what really moves the
  thrown person. Why an occupant that went out on its own goes back in after a won duel (kind 8) and a pulled one
  stays outside (inferred: the kept order). The occupant that left once on kind 8 and came back the next turn.
- Native AI (rev/ai.md "Worker selection and building sites", "ATTACK, PUT_PERSON_IN_DT and the vehicle tasks"):
  whether tribe+0x5B2 (the build direction) resets at level start; the screen direction of +z for
  SET_BUILDING_DIRECTION; ATTACK sub-states 9-16 and 18-23.
- Computer players' vehicles (rev/vehicles.md "Computer players' vehicles", its "Open"): the vehicle filter's
  `+0xA3` byte; which route waypoint task 19 takes for a boat.
- Campaign bonus objectives (rev/levels.md "Campaign bonus objectives"), live: meet one, win, start the next level
  and look at the panel (static: the reward carries over after a win).
- Keys and orders (rev/ui.md): the setters of person states 11 / 12; the readers of "Autocast Spell"; the keymap
  flag 0x1 rule.
- Multiplayer (rev/multiplayer.md): what makes a client ask for the full state snapshot (never seen live); one of
  several clients dropped by silence (one run left the dropped tribe with 1 person, unexplained); whether the lobby options
  survive a game or a new session; what Force 640x480 does in a match; the meaning of tribe `+0x931`, which
  blocks the alliance button.
- Computer guards and construction (rev/ai.md "A standing guard stays claimed", "What the computer builds next, and
  when it wants a hut"): what drops a standing guard's claim. Land bridge smoke
  (rev/spell-effects.md "Land bridge smoke"): whether a puff drifts.
