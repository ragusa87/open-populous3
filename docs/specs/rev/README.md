# Original engine internals (`pop3-rev` analysis)

What the reverse engineering of the original executable says about game logic, spells, combat, mana, wood, huts
and prayer, laid out for implementation: the rules first, then what they change for us, then the addresses and
layouts as reference.

Sources:
- [exe]: disassembly of `D3DPOPTB.EXE` (French release, 1998, Direct3D build) with `objdump`.
- [ghidra]: the `pop3-rev` Ghidra project. Function names in `code style` are its names, names in quotes are our
  proposed renames.
- [measured]: live memory reads of the running game, on `D3DPOPTB.EXE` or on `POPTB.EXE` (software build of the
  same release, same game code).
  The rig is Wine with its built-in ddraw/wined3d. d7vk 2.5 (Direct3D 7 over Vulkan, its `ddraw.dll` beside the
  exe with `WINEDLLOVERRIDES="ddraw=n,b"`, never over Wine's own ddraw, which makes it load itself) also runs
  `D3DPOPTB.EXE`, which it reports as "D3D5 compatibility mode", from splash to a whole level (2026-12-15, CPU-only
  container): same picture to the eye and same speed as wined3d there (17.6 against 17.5 fps). With
  `ddraw.forceLegacyPresent` in `dxvk.conf` it crashed inside d7vk (page fault at d7vk+0xB1C64) in
  both runs. On a real GPU (2026-12-15, Wayland via XWayland, d7vk 2.4 and 2.5): with no config the retail exe
  leaves cursor trails (it restores the pixels under its cursor from the front buffer, which d7vk discards);
  `ddraw.emulateFrontBuffer` fixes them, `ddraw.forceLegacyPresent` reduces the white flashes left, and
  `forceLegacyPresent` needs `ddraw.forceMultiThreaded` or it crashes at the level's first frame. The GOG exe runs
  clean with no config. Not a better rig than wined3d for the retail exe; wined3d stays the default.
  Cause: the GOG exe differs only by defaulting `FRAMERATEMOUSE` (`0x5D54D8`) to 1 (plus a section's executable
  flag). Off, the retail exe redraws its cursor from a timer straight onto the screen (`0x4FC9A0`); the
  `-framerateMouse` switch draws it once per frame instead. Live checks launch with `-allres -framerateMouse`.
  Under both d7vk and wined3d the terrain is cut at a flat horizon while objects beyond it still draw; GOG's own
  DirectDraw wrapper draws the far terrain on the same exe, so the cut is a renderer bug, not the original's
  behaviour.

Every address in this file is a `D3DPOPTB.EXE` address. `POPTB.EXE` runs the same rules at other addresses
(`pop3-rev/docs/poptb_map.tsv`: game state shifted by −0x17A68, per-type tables by −0x7220, functions one by one),
so a live measurement may run on it with the addresses translated.


## Files

Split from the single `pop3-rev-analysis.md` (its history: `git log -- docs/specs/pop3-rev-analysis.md`;
`tools/check_rev_split.py` checks the split lost no line). Each file holds whole sections, in their original order;
`see "X" above/below` inside a section may now point into another file. To find a section someone cites:
`grep -rn '^#.*<name>' docs/specs/rev`.
- Cite a section as `rev/<file>.md "Section name"` (its heading without the `[exe]` tags), from anywhere.
- A new topic gets its own file (a `# Title`, the "Part of the original engine analysis" line, its sections) and a
  line below; a new section is added to its file's line. Past about 100 KB, a file gives whole sections to a new
  one, headings unchanged (citations quote them).

- [takeaways.md](takeaways.md): Takeaways for the implementation.
- [turn.md](turn.md): Turns and timing; Order of work inside a turn; Tribe-out check: every 16 turns.
- [economy.md](economy.md): Mana rules; Every turn, per tribe; Income; Reservoir; Mana distribution and cast cost; Charges; Spending and other sources; Shaman death; Start; The mana bar (HUD); Wood rules; Transfer; Chopping (a person's gather-wood state); Regrowth; Tree size on screen; Values.
- [buildings.md](buildings.md): Building construction and wear; Repairs: who rebuilds a damaged building; Building placement: spacing, facing, footprints, styles, add-ons; Shape records: anchor, origin, points (objects/shapes.dat); The hammering pose; Measured on level 1: a warrior hut built by 6 braves; Drawing a building by stage: per-face stage flags; Flattening jobs, levelling and plans; Huts: breeding and growth; Breeding; Growth; Who builds the next size; Training buildings; The trainee is replaced, not changed; Cost; Mana flows into the building, then is spent at once; The queue at the door; Training speed and shaman stationing; The panel's training bar.
- [worship.md](worship.md): Prayer at triggers; The gauge; Level triggers: walk-in, timed, tribe gone, firing and re-arming; Smoking ground, and what a script can do about it; A totem a trigger creates rises out of the ground; The vault (`TriggerType` 4, "library"); The reward icon over a vault; Discovery cinematic: the reward flies to the panel; Worship: totem re-arm, head damage, gift effects, cinematic, prison; Reincarnation sites; Pillars; Build/rebuild ritual; Levelling ("prepare rs land", 7/8, 0x50C840).
- [spells.md](spells.md): Spells; From cast to effect; Range; Walk-to-cast (person state 38) and move arrival; Selecting a spell, then casting it with a second click (HUD); Charges and mana; Spell grants: vaults, Bloodlust, hidden spells; Components; Blast push and flight.
- [spell-effects.md](spell-effects.md): Per spell; What Magical Shield stops; Convert wild; Whirlwind mechanics; Whirlwind leftovers; Erosion passes; Swamp: drawing, and the reedy-grass / mist ground dressing; Insect plague ("Swarm"): the cloud itself is invisible, drawn only by its own spawned bee-dots; Flatten (effect state 31); Terrain changes: what reacts; Building sinking (flooded destruction); Ghost Army mechanics; Land bridge smoke.
- [fire.md](fire.md): Volcano rocks; Volcano fireballs; Volcano lava flow; Earthquake lava flows; Firestorm fireballs; Fireball impact (Firestorm, Blast); Lightning, from cast to corpse; Ground fire, ignited trees, and a burning building's flame; A burning building's fire points; Blast's own cast chain; Blast panic flag and burning people.
- [spell-art.md](spell-art.md): Poses, invisibility, cursors and spell art; Effect sprites, animated tiles and the frame clock; Alpha tables and colour classes; Status markers over people.
- [angel-of-death.md](angel-of-death.md): Angel of Death mechanics; Opening cast: the spark globe; Angel of Death: end, kills, rivals, buildings and flight constants; Angel of Death flight pose, wing beat and dive; The statue angel and its squadron (effect 91).
- [camera.md](camera.md): Landscape projection; Model size: the per-object scale; Object face shading: a fixed sun, one shade per face; Draw order: faces and sprites, and a person up a tower; Scenery looks: plants and prayer heads; Camera flyby state (tribe_struct); The AI-script zoom channel, traced end to end; The AI-script POS and ANGLE channels, also traced end to end; Flyby zoom presets (VCONFIG0.DAT); Flyby timing; Flyby cancel; Manual camera pan/rotate (mouse drag); Possible debug/free-camera stepper commands.
- [terrain.md](terrain.md): Terrain land colour: the bigfade row and brightness; Water rendering (watdisp.dat); Terrain shading, footprints, sky and water scroll; Sea, shore and land.
- [people.md](people.md): Walking speed; Person physics; Knockback and landing; Walkable slope; Route planning and following; Blown on the ground: slope push and friction; Idle behaviour; The idle hand-off: state 1, then state 10; Idle-fidget animations: confirmed for wildmen, not (yet) for followers; Bored poses: a follower standing idle (person state 19, sub-state 10); Worshipping the shaman (person state 19, sub-state 9); Wildmen; Two deliberate destinations: a tree/plant first, the shore otherwise; Eating at a tree: walk (state 5), then eat (state 15); No hunger or thirst stat, but drowning at the shore is real and common; Population: fixed per level, no respawn (corrected: see "Wildman respawn and hut-growth wood"); Wildman respawn and hut-growth wood; Health and healing; Starting and maximum life; Drowning; Drowning splash; Stranded; Death and the spirit rise; Shaman reincarnation timing.
- [combat.md](combat.md): Combat; Auto-attack: people who see an enemy (0x4D4690); Starting a melee (the attack-order handler, 0x51A2A0); Pre-fight (per turn 0x518630; person sub-state `+0x2D`, timer `+0x70`); Fight (per turn 0x518FB0); Resuming a fight cut short by a push; A blasted person fighting back; Pre-fight waits, settling and juggling; Tumbling and ground recovery (person state 19); Attacking a building; Occupants defending their building; Burning, flooding, attacks and moving ground; Building ashes ("Damaged Ground"); Firewarrior fire; Measured (a level against tribe 1, `fightwatch.py`, about 500 turns).
- [orders.md](orders.md): Order kinds and player commands; Order validation: invisible enemies, wildmen, empty trees; Hidden cheat/debug clusters within `process_tribe_cmd`'s ~76 cases; Cheat flags; Vault order, guard-post groups and the multiplayer flag; Formations; Formations, guard posts and sidestepping; Formation membership: exact type match, never mixed; Guard posts (the camp fire); Command groups (the shared order record); Spy disguise and infiltration; Spy discovery cadence.
- [preach.md](preach.md): Preacher conversion ("soul convert"); Sermon and wildmen timings.
- [vehicles.md](vehicles.md): Vehicles; Vehicle huts: how the hut itself produces a vehicle; Vehicle huts: crew and wood trips; Drawing; Balloon height, look-ahead and bobbing; States; Life, damage and destruction; Boarding and driving; Parking and the shore; Stranded boat (state 8); Computer players' vehicles; The STATE_* bits are the native tasks' own switches; Building vehicles: STATE_BUILD_VEHICLE (task 16); Vehicle passengers given an order; Boarding pass (0x4D1D90, shared by ATTACK and VEHICLE_PATROL); ATTACK_BY_BOAT / ATTACK_BY_BALLOON (task 20's vehicle part, 0x4CCEB0); The attack's damage budget (task record +0x3A); VEHICLE_PATROL (task 27, 0x4CF970); Vehicle marks and counts shared by tasks 18 and 19; FETCH_LOST_VEHICLE (task 18, 0x4CA320); FETCH_FAR_VEHICLE (task 19, 0x4CAAC0); Open.
- [ui.md](ui.md): Notifications (advisor messages & alerts); Watchtower sentry scan and alarm (0x40BD20); Call to arms: who answers; Guard the shaman (G key); Alerts, group numbers and tower coverage; Messages: icons and the message dialog; Logic; Original look (specific to the original); Message dialog assets and colours; Build panel building buttons; Player input: the keymap and HUD clicks; Chat (multiplayer); Right-click query; Holding a building plan; Follow (`\`); Stored groups; Pause, game speed and cheat-mode keys; Followers panel icons: click, Ctrl + click, Shift + click; Side panel: layout, spell tiles, followers row, tooltips; Followers page; Encyclopaedia: the query button, inline pictures, the site's area; Minimap and planet view; Minimap; Planet view; Planet view, dialog and panel details.
- [ai.md](ai.md): Native AI: how a computer-controlled tribe actually decides what to do; Worker selection and building sites; PopScript's marker/guard commands, confirmed as task 24; PRAY_AT_HEAD (task 26); A standing guard stays claimed; AI script opcodes: buckets, NAV_CHECK, one-shots, head triggers, flyby end; INT_MY_MANA and the spell costs in a script; SPELL_ATTACK and GET_SPELLS_CAST: scripted casts at a marker (level 10's erosion); Shaman targeting, guards and the base marker; Rally, preach and convert at a marker (tasks 25, 11, 2); ATTACK, PUT_PERSON_IN_DT and the vehicle tasks; Level 1, live: when red trains, and what the bridge really triggers; Rally details, the wildmen task's start check, the drum tower garrison, the flyby tooltip; The goal sweep's order; What the computer builds next, and when it wants a hut; Wood, housing, converts and spare defenders (tasks 1, 3, 5, 15).
- [fog-of-war.md](fog-of-war.md): Fog of war.
- [levels.md](levels.md): Level header tribes, level 54 and level names; Campaign progress and the settings file; The settings file (`CONFIG00.DAT`, 177 bytes); The campaign header (`SAVGAMnn.HDR`, 5016 bytes); The tutorial level; Campaign progress and the tutorial flag; Campaign bonus objectives.
- [multiplayer.md](multiplayer.md): Turn exchange; Lost bundles; Sync check and recovery; During the match; The lobby screen; Lobby options; Leaving.
- [sound.md](sound.md): Low-quality sound bank codec; When a few sounds play.
- [menus.md](menus.md): Front-end menus; Navigation logic; Intro movie; Original look (rendering, specific to the original); Files and widget placement; Encyclopaedia; Logic; Original look (specific to the original).
- [impact.md](impact.md): Impact on our specs.
- [open-questions.md](open-questions.md): Open questions.
- [reference.md](reference.md): Reference; Executable layout; Front end, Encyclopaedia and messages; Campaign progress and settings files; Unit record; Commands; Tribe record [ghidra]; Constant table; Sound bank decoding.
