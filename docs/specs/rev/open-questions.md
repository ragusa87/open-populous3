# Open questions

Part of the original engine analysis ([index](README.md)).

## Open questions
- Object face shading ("Object face shading"): `facs` bytes 56..57 (read by no model renderer); what 0x897987
  (grey vs white hover highlight, also a UI text colour switch) is set by; a screenshot to confirm the darkening
  table (a building at the focus vs near the bottom of the screen).
- Build panel buttons ("Build panel building buttons"): what the tribe's third building mask (availability 3,
  the one that adds the blinking sparkle) stands for; how the renderer's blend flag makes a disabled button's
  frame quads vanish while its sprites stay opaque.
- Convert wild ("Convert wild"): the phase of the effect's own 8-turn counter at birth (measured: first try 2
  turns after the cast, twice); `0x450450`'s exact metric (nearest wildman); what `0x4D6660` does when a coast
  wildman in person state 8/3 "walks" (assumed: start moving along its new heading, not confirmed live); the
  "3/0" answers of `0x518200` (bitmap `0x96AA74`) do not change Convert, but their meaning is open.
- Reincarnation site ("Build/rebuild ritual", "Levelling"): what reads a rising pillar's `+0x6C` (256 → 0 over 8
  turns); what turns on the "remove the player's shaman" mode (level option byte 0x89B7A3 bit 0x2, only ever
  filled by block copies).
- Route planning ("Route planning and following"): the wall follower's leave rule (0x4222D0) and the second
  post-pass 0x422DF0; the boat-leg helpers and the trim for order kinds with flag 0x4000; 0x517F10, 0x518070,
  0x4655F0; the scale of the "trip longer than 100" vehicle test; who sets 0x895DA6 bit 0x40 and 0x9557C0; a live
  check that a blocked walker keeps its route record and waypoint.
- Formations ("Formation membership: exact type match, never mixed"): live, whether a seated vehicle passenger is
  enlisted (statically reachable) and then dropped; a wildman through a push or a Convert (static: never state 10).
- Tribe-out ("Tribe-out check: every 16 turns"): the game mode of the per-tribe sweep 0x4781D0; whether housed
  people die inside under the level-lost trigger (static: yes); a live check of an opponent with reincarnation off
  losing only its shaman.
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
- Notifications: `0x44D7F0` is now read in full (10 categories - "Notifications" above); still open: whoever reads
  the shared notification record it writes (`0x68B6A1`/`0x68C6xx`) beyond `render_land_ui_1` (the falling/stacking
  icons are the message slots, "Messages: icons and the message dialog"); which level-script `DO` command(s) map to
  its categories 1 and 2, OR to the watchtower scan's own type argument (the script interpreter's own opcode
  dispatch table wasn't read, so none of these are pinned to a named PopScript command yet); whether category 1's
  "head"-chasing is really the reported "preach" alert (unconfirmed guess) or something else (worship/trigger-head
  is the stronger reading of the code itself); the enemy-spell-cast alert's own TRIGGER (category 2's
  tribe-coloured-bar drawing is traced, but nothing was found that calls it automatically when an enemy casts a
  spell - category 2 is only confirmed reached from the script interpreter so far). **Resolved this session**: the
  guard-post/tower "spots a nearby enemy" scan is `0x40BD20` ("Watchtower sentry scan and alarm") - it doesn't play
  a sound itself, it issues a rally/attack order whose handler is the same `0x51A2A0` that edge-triggers
  `0x89D167`, confirming that byte as the tower alert's actual trigger path. It is queued by the player's own **B**
  hotkey (shortcuts.md), not level-script content (an earlier draft of this section wrongly called it
  script/cheat-only - corrected in "Watchtower sentry scan and alarm" above after the player pointed out the alert
  also happens in multiplayer). Still open: exactly what UI code reads `0x89D167`/`0x895DBB+8` to draw the icon and
  play a sound; where `tribe+0xc22` (the scan's own building-TYPE argument) gets set to 4, since the B-key
  command's own args are both 0; and whether **Space**'s "camera to the tower under attack" half reads that same
  state.
- Auto-attack: where the kinds' sprites are drawn (the record+6 offset could not be reproduced this session -
  unverified, not disproven), the firewarrior's own scan (0x51E9A0); the preacher's own scan (0x51E7B0) is now
  traced ("Command groups", "Preacher conversion"); `0x51F030`'s mode A (the shaman's priest look) is read
  (2026-12-15, "Auto-attack"), its mode B and out-params only partly.
  The player's own UI → order call sites were not located ("Order kinds and player commands": the kind-giving
  helpers at 0x43B180-0x43BB54 are confirmed, but which exact code calls them from a mouse click is not); what
  flag 0x8 on a matched unit's state actually represents is still open (it may be a loosely-reused generic state
  table, not a purpose-built "in combat" flag - "Fight"); what sets global flag 0x895DA6 bit 0x4 (gates
  formations - "Formations") is still open (resolved: what `formation_find_leader`/`0x501C00` matches several
  units heading to the same place on - "Formation membership: exact type match, never mixed"); whether ordinary
  followers (not wildmen) ever reach the idle-fidget state 5 on their own
  ("Idle behaviour"), what order kind (if any) leads a person into the gather-wood state autonomously, and
  `0x405B80`'s own kind-4 "doing it" handler (0x433800, not yet read, would settle what its autonomous
  assignment actually produces).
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
- Attacking a building: what sets building +0x9C bit 0x40. Flying faces: the gravity of 0x4E7A80.
- Angel of Death ("Angel of Death mechanics" above): the literal `AOD_KILL_COUNT`/`AOD_DURATION` expiry check (not
  found in its hunting AI, state 28/0x4DB980 - plausibly inside the per-kill self-damage cost charged by 0x4E0A30,
  or one of the still-unopened outer `+0x2D` sub-states); any building-type exclusion for its attack
  (prison/pyramid/totem reported immune); whether it can pull a person out of a vehicle the way it grabs one in the
  open; the selection/order-eligibility check that makes it unselectable and unorderable. Resolved (2026-12-23): a
  grabbed victim is moved each turn to the companion's mouth point, lowered by 46 ("Angel of Death mechanics",
  state 40). Resolved: the visible flying body is the companion object, a 3D "winged death" mesh whose wings beat
  by vertex morphing, with a beating and a gliding pose and a 3-frame transition - see "Angel of Death flight pose,
  wing beat and dive", whose own "Not traced" lists what is left there (position interpolation between turns, the
  draw frame rate). The victim's `+0x1C` grab-height offset, the climb-out's trigger (the statue set-piece only),
  the tilt stepper and the scripted approach are now traced there. The class-7 type `0x5b` ("statue to AoD") effect
  is traced: a level gift released by a trigger, giving the praying tribe a 5-angel squadron ("The statue angel and
  its squadron (effect 91)"). Left open there: how many turns the totem's shatter takes (object 157's face groups,
  not counted); what draw class 10 renders and whether object 157 is the winged death head's breakable twin; the
  head's +0x7C = 1 and how the head's own sink overlaps the shatter; whether the new angel first ticks on the
  firing turn or the next, and whether the climb-out angel moves horizontally.
- Firewarrior fire: the line-of-fire test, whether a building stops the bolts (5 throws at a still preacher did nothing), what sets the reload
  byte to 252-255 (third capture), what the +0x10 bit 0x400000 set on own people under a passing shot does,
  whether hfx 1124-1127 is the shot's fade, and the approach sub-states (10, 11) before the throw.
- Combat: whether a taunt (48-50) plays to its end (0x4D4DA0
  resets a non-idle person to idle the next turn; the per-person `+0x7E` it sets may hold it),
  why pre-fight mode 2 exists as a slower lead-in to the same pull-out-and-throw mode 1 reaches directly (which
  caller passes which mode was not checked), the ground test of a fight's place (0x51E4B0, its own body unread -
  only its usage, "called periodically, false means relocate", is confirmed), the attacker's sub-state 8 when
  its target is already in a pre-fight, and the firewarriors' ranged attack (attack-order sub-states 10, 11).
- Training buildings: which test holds the queue head back while one trains (static: not in the order's test;
  live check at 0x434AB6; measured one at a time 2026-12-15,
  every term of the static admission test true; candidates building `+0x14` bit 0x800000 and `+0x9C` bit 0x80,
  both set exactly while a trainee is inside, or a capacity of 1 read somewhere; rev/buildings.md "The queue at
  the door"); the "specialist inside, brave waiting" put-out, live (send a warrior into the empty warrior hut,
  then a brave); why 2 of 8 trainees came out under new ids and 6 kept theirs; the queue spots past one lap, the
  meaning of `+0x9D` bit 0x4 and `+0x7E` set at the end, `+0x14` bit 0x1000 (set when a training building
  receives 32 or less; also hut growth's "no wood nearby"), the reconversion building (type 9). Answered: one at
  a time, 66-68 turns inside for a human warrior, ~100 turns between specialists.
- Hut growth and repairs (rev/buildings.md "Who builds the next size", "Repairs: who rebuilds a damaged
  building"): whether a non-brave occupant really stops the growth dispatch of the braves after it; whether damage
  leaves the occupants inside (no eviction found); the old hut's removal skip on `+0x14` bit 0x40; what kind 10
  does on a building with `+0x9C` bit 0x8000 (0x497A30).
- AI marker commands (rev/ai.md "Rally, preach and convert at a marker (tasks 25, 11, 2)"): what a housed or
  boarded person does with task 25's forced move; the kind-19 extra bytes (2, 2) of task 11; `0x4F6AF0`'s
  vehicle-count reading; `0x4F61F0`'s occupant threshold; how often a tribe's AI tasks run (the waits in turns);
  task 2's shaman check `0x4F2430`.
- The shaman's priest look (rev/combat.md "Auto-attack"): the group flag a player's attack order carries
  (template byte +1 from 0x444F60: her own cell or 3 × 3), kind 4's issuer, and a live check.
- What sets `turns_per_sec` to 14, and whether game options or multiplayer change it.
- Which field holds the gather sub-state: +0xA8 stays 0 while chopping, so the handler's state byte is elsewhere.
- What `TREE_DORMANT_TIME` does (maybe the time before a cut tree regrows or a new tree appears).
- Huts: what the growth placement check tests (footprint, population?), the every-128-turns branch when it fails.
  (The per-tribe base capacity, tribe+0x921, is resolved - see "Huts: breeding and growth".)
- Prayer: the vault (library trigger) branch, what the "contest" countdown at trigger+0x6F does when several tribes
  pray at once, and whether the gauge resets after the trigger fires when `NumOccurences` allows more.
- Vault icon height: answered, see "Model size: the per-object scale". 1072 is in terrain height units (4.19 cells)
  and the pyramid is drawn 1023 high, so the icon is just over its apex.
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
  the angel's velocity-limit row (+0x30); whether the native AI ever gives kind 33; level 2's
  training timeline live. (Answered 2026-12-15: the human training pass-2 split; both passes run every income
  turn, and the 100 turns add the leave gate and the walk in, rev/buildings.md "Training speed and shaman
  stationing".)

- Physics: what the grounded landing routine 0x4E9950 does, so whether ordinary falls ever hurt.
- Blast: why a pushed person gets two movement-and-gravity steps on its push turn (measured, "Who is pushed, how
  often, and the launch"); the first `BLAST_DAMAGE_PERSON` tick. (Answered 2026-12-08: the instance fields read
  live are 1280/140/98 in campaign play; the "vertical 132" is two pushes, 196, minus two gravity steps.)
- Walking: whether slopes change the speed, and the speeds of wildmen, the angel of death and creatures.
- ~~Projection: the per-axis screen scale (0xAFC2F4 + 0xCF8 / 0xCFC)~~ **SOLVED, a later session** - it's
  algebraically inert (X and Y share one real scale, the split is just internal fixed-point precision), and
  which render-block fields the flyby's `ZOOM` channel changes is now identified further too (it includes the
  screen-scale/focal-length factor itself, not just K/bend) - see "Landscape projection" and "The AI-script
  zoom channel" above.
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

- Vehicles: whether anything sets vehicle state 9 at all (no writer found, "Whirlwind leftovers"); the
  boarding range check and the unloading path (0x4659D0, 0x466190, 0x465C50); the 4 neighbouring points of the boat landing flag 0x1000000; cell flag 0x4;
  `+0xC` bit 0x100000 (no stranding, no destruction); the movement passes and the state-7 destination
  searches (0x464AE0, 0x4651B0); 0x466FC0; table +0x6 (838 / 839); whether a parked balloon's passengers can be
  hit; what a passenger put out over water does (drowns?). Live check of the 5000-turn abandon life. Where the
  exit point 0x466190 lands beyond a coast cell; where the route of a boat driven by a state-38 shaman ends at
  the shore (live).
- Volcano lava flow: the unnamed type-0x40 effect's (state 51) own role - spawned deterministically by the
  controller throughout cast-turns 120-240 (`ebp` 40-160, "Volcano rocks") as well as probabilistically by the
  lava spread, but what it actually does once alive is still untraced.
- Wildmen: state 0x22 (what "noticing" a nearby scenery-type-9 object or vehicle-type-3 object leads to) and the
  identity of those two types; the sub-state(8..19) → animation-id mapping in state 16; whether an explicit
  player attack order on a wildman is honoured in the original (only the automatic proximity scan is confirmed
  to skip them); whether wildman creation can ever retrigger mid-level rather than only at load.
- Camera flyby state (tribe_struct, see that section): `+0x28`'s raw-to-pitch-degrees transform; `+0x30`'s
  exact scale/offset (`+0x2c`'s writer is answered: it is the camera pitch copy, set by the zoom blend and
  the preset ease, "Flyby zoom presets (VCONFIG0.DAT)"); whether `FLYBY_SET_EVENT_ANGLE`'s documented "shortest
  way" rule is really contradicted by
  one long-way measurement, or whether that's just the `POS` channel's own confound on yaw (not yet
  separated). (`FLYBY_START`'s turn, `+0x24`'s scale, `+0x32`'s and `+0x34`'s roles are now all confirmed -
  removed from this list.)
- Campaign progress ("Campaign progress and the settings file"): what sets REACHED on level N+1 after level N is
  won (no direct writer found; the 3D star map's own planet records may decide what is clickable there, apart
  from the level strip); the per-level record's results (+0, +12..+163) and flag bits 0x8 / 0x200 / 0x400 /
  0xE00; the header's first 8 bytes (look like spell/building masks: would they carry discoveries between
  levels?); what byte 5012 holds; whether winning writes slot 0 before the next level starts. A live check:
  win level 1 and diff `SAVGAM00.HDR` before and after returning to the star map.
- Tutorial ("The tutorial level"): all 23 tutorial-flag readers are listed ("Campaign progress and the tutorial
  flag"); only the side panel's two display flags are unidentified (`draw_ui_panel`, the test at `0x5052C1`
  clears two locals read further on, e.g. at `0x50536E` and `0x505A38`).
- 2026-12-08 batch: which spell sits on the single-player Spells page's last slot (Volcano sorts past it with the
  file costs; live: dump the order array); what sets the fight-controller "joinable" bits that make a fight a
  target for any looker; the normal-launch look with the level's `al0-X` (relaunch with a quoted path or from the
  game folder, then screenshot the funnel and a shielded person); why the measured training admits one trainee
  at a time (the 100 turns are explained, the gate is not: see "Training buildings" above); whether anything
  ever puts a vehicle in state 9. What the AI shaman's state flag 0x8 means (task 14 only re-orders her to the marker while it is set) and where `0x4F6020`'s "home point" comes
  from (the walk back after a scripted cast); level 10's erosion chain, live (timings, the island's end state).
- Lightning on a building (spells.md "Range"): whether a plan's cells carry its id. The person hover test
  (0x4697C2-0x4697CC): the role of `+0x35` bit 0x80 and `0x89C663` bit 0x40 is not traced.
- Pre-fight throw out of a building (combat.md "Pre-fight", "Attacking a building"): measured a steady ~130 units
  a turn for 17-19 turns (~4.7 cells), not the traced 100 decaying by 12/16 over 6 turns: what really moves the
  thrown person. Why an occupant that went out on its own goes back in after a won duel (kind 8) and a pulled one
  stays outside (inferred: the kept order). The occupant that left once on kind 8 and came back the next turn.
- Native AI (rev/ai.md "Worker selection and building sites", "ATTACK, PUT_PERSON_IN_DT and the vehicle
  tasks"): what 0x48C680 tests before code 5; whether tribe+0x5B2 (the build direction) resets at level start;
  the screen direction of +z for SET_BUILDING_DIRECTION; ATTACK sub-states 9-16 and 18-23.
- Computer players' vehicles (rev/vehicles.md "Computer players' vehicles"): what tasks 18 / 19 (0x4CA320,
  0x4CAAC0) do with vehicles; the attack's time budget +0x3A; the uninitialised flag in 0x432260's aboard branch
  with land ahead (maybe "click several times to unload"); a VEHICLE_PATROL short of vehicles never ends and
  keeps its task slot (sub-state 18, never handled).
- Campaign bonus objectives (rev/levels.md "Campaign bonus objectives"): reward kind 3's word 0x96073E, kind 5's
  global 0x89BC76; whether a reward persists into the next level (live: meet one, start the next level, look at
  the panel).
- Keys and orders (rev/ui.md): the setters of person states 11 / 12; the readers of "Autocast Spell"; the keymap
  flag 0x1 rule.
- Vehicle tasks 18/19 (vehicles.md): what clears vehicle `+0x92` bit 0x200 (0x433420, 0x465823); how task 18's
  walker gets from the ferry to the lost vehicle; `0x421DA0`'s return values.
