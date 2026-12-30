# Reference: addresses and layouts

Part of the original engine analysis ([index](README.md)).

## Reference

### Executable layout [exe]
Addresses are virtual addresses in that build. `.text` 0x401000 is at file offset 0x400, `.rdata` 0x58F000 at
0x18D800, and `.data` 0x598000 at 0x195E00.

| Address | Function |
|---|---|
| 0x4ECAC0 | `init_tribe_struct`, "tribe_recount_and_mana_income": rebuilds unit lists, income; `+0x91D` persons = class-1 units except wildmen, angels and ghosts, housed and aboard included - "Tribe-out check: every 16 turns" |
| 0x4A5590 / 0x4EC6F0 | `main_loop_outer` (command drain, AI, catch-up) / `main_loop_inner` (one turn) - "Order of work inside a turn" |
| 0x4C21E0 | spell shot creation: shot destination/target, Lightning's 1536-short, +1024 destination |
| 0x4E9BE0 | move a unit to a new position with building collision: push-out in 8-unit steps, bounce (reverse vel.x or vel.z) |
| 0x4D9BD0 | per-person idle helper, every turn: join a plan (idle brave, 16/48 cells), computer auto-housing; idle counter +0x87 |
| 0x4055F0 | hut door pull: every 16 turns an idle brave standing in the 3 x 3 cells outside the door enters (any tribe) |
| 0x511340 | swamp init: life 32000, 30-per-tribe cap (oldest deleted) |
| 0x43B3C0 | add a person to a plan's roster and give it the plan's order |
| 0x49C720 | squared cell distance between two packed cells (wrapping) |
| 0x511F70 | `process_lightning_bolt`, effect state 18: puts the target point's cell's people in person state 44 (life 0), spawns the strike 7/0x1E with the target point - "Lightning, from cast to corpse" |
| 0x511AE0 | `lightning_strike`, effect state 30: at the target point (`+0x57`) burns a building, else trees, else a ground fire, and a simple blast (5 cells, 140/98); strands from its own position down to the target |
| 0x4D3A80 | person state 44 per turn: sub-state +1; carbonized object at 2 (table 0x5A6F36); death (state 3) at 18 |
| 0x5126A0 / 0x512700 | flatten effect: init (T, 15 turns, spread 5120) / per turn (Ghidra's `process_lightning`, a misnomer) - "Flatten (effect state 31)" |
| 0x44DF40 / 0x44F980 | terrain recompute (sea bit = blend 0, cell shape via 0x5AA318, land-locked 0 raised to 1) / `is_land_at` (shape + 8 × 8 mask) - "Sea, shore and land" |
| 0x4ED700 | per-unit class dispatch (11 classes, table 0x4ED7EC), run for every unit of the list 0x890324 (newest first), then the local list 0x890330 |
| 0x47AAC0 / 0x43E320 / 0x47AC30 | stage / enqueue / clear the local player's command, after this step's commands ran |
| 0x41AF80 | `get_unit_mana(person)` |
| 0x4DF0E0 | preacher's extra check in income |
| 0x41A4F0 | `add_mana`: `tribe->mana_in += amount` |
| 0x41A500 | "give_mana_delayed(tribe_index, amount)" |
| 0x41A550 | calls the distribution for each active tribe, every turn |
| 0x41A590 | "tribe_distribute_mana"; its refill loop at 0x41ACCB |
| 0x41AD70 | picks a learned/unblocked/not-full spell to fund (and its share); feeds both the distribution loop and the advisor estimate below |
| 0x415F70 | looks up a render colour by index from a system palette |
| 0x49E8B0 | "draw_mana_bar": the HUD mana bar; see "The mana bar (HUD)" |
| 0x41AEB0 | charge reset (callers 0x44139B, 0x50AFAC) |
| 0x4C2D50 | `charges(spell)`: `SP_1_OFF_MAX` |
| 0x41AE60 | sum of stored training building mana |
| 0x406218 | adds a training building's stored mana to a type 1 tribe |
| 0x405B80 | "training_building_turn": cost, conversion (delete occupants, alloc new persons) |
| 0x41B0C0 | "train_cost(building, &cost, type, n)": cost by band, returns `stored >= cost` |
| 0x407150 | "enter_building(person, building)": slot, training flag, cost |
| 0x434610 | "go_into_building" (person state 0xA/0xE): walk, queue (sub 1-3), admission, entry (sub 4-9) |
| 0x409580 | rebuild a building's queue: unlink who left, first freed rank to `+0xAC`, `+0x9C` bit 0x2000 |
| 0x409710 | queue spot of a rank: wall-following steps of 0x80 from the door point |
| 0x409B10 / 0x409BD0 / 0x409C50 | append to the queue / the one ahead of a person / the person at a rank (-1: last) |
| 0x4044B0 | a building's door point (pos, shape origin, door offset) |
| 0x40BBE0 | recomputes a training building's cost |
| 0x4EF180 | "delete_unit" |
| 0x504BC0 | `draw_ui_panel`: building panel, training bar at 0x504FDD (values) and 0x505604 (drawing) |
| 0x436C20 / 0x436D00 / 0x4364D0 / 0x438730 | alloc / assign (primary or `+0x8B` slot) / release / set-kind-and-target for a command group - "Command groups" |
| 0x432590 / 0x432D18 / 0x4366B0 | `order_execute` / its 31-entry kind table / `order_advance` (picks what a unit runs next once its current order finishes) - "Command groups" |
| 0x43A4D0 | `order_building_approach`: shared approach-and-RNG-idle machine for order kinds 17/31/32, calls preacher_strike_scan on a roll success - "Preacher conversion" |
| 0x43ABF0 | `preacher_strike_scan`: the real trigger into person state 23 (the conversion roll), NOT preacher-exclusive despite the name - "Preacher conversion" |
| 0x43AEC0 | sibling of 0x43ABF0: reverts a nearby stuck state-23 roll after a failed kind-32 visit times out |
| 0x4D6F90 | **corrected, a later session: NOT the disguise command** - person state 17's own on-enter handler (a generic landed/knocked-down settle-or-wander hook); never calls `order_set` - "Spy disguise and infiltration" |
| 0x4DEFF0 | issues order kind 17 (default) or 31, gated to `self.type == 4` (preacher), reached from `init_unit_class_1` (0x4D2740) - "Preacher conversion" |
| 0x43B790 | "give this unit an order" helper for kind 17, called from an untraced dispatcher (0x4CE2C0) - "Preacher conversion" |
| 0x4DE760 | the disguise-application primitive: writes a chosen tribe + `SPY_DISGUISE_DELAY` into a spy's own `+0xB2` - "Spy disguise and infiltration" |
| 0x4DE740 / 0x4DE700 / 0x4DE720 / 0x4DE7B0 / 0x4DE7F0 | the disguise-byte's own getters/checks/reveal (apparent tribe; still-transitioning; a disagreeing second accessor; the real gameplay tribe-match, 36 callers; reveal) - "Spy disguise and infiltration" |
| 0x439D30 | order kind 15's handler: the firebrand/building-ignite arson sequence, issued only by the AI - "Spy disguise and infiltration" |
| 0x439C30 | the arson sequence's own early-abort check (a genuine member of the disguise tribe at the door) - "Spy disguise and infiltration" |
| 0x43B8E0 | "give this unit an order" helper for kind 15 (arson); all 4 call sites are the AI's own spy branch of 0x4CE2C0 - "Spy disguise and infiltration" |
| 0x4CE2C0 | per-tribe-member AI sweep (shared with kind 17's preacher branch above); its SPY branch redisguises and tasks spies to burn a worklist of buildings - "Spy disguise and infiltration" |
| 0x4D42A0 | a firewarrior-only `+0xB2` reload countdown decrementer (type-gated, 0x5A7090 bit 0x40) - ruled out as the spy's own disguise-countdown decrementer, which remains unfound - "Spy disguise and infiltration" |
| 0x43C7A0 | order kind 33, `order_use_vault` (shaman only): walk to the vault door, open it (40 turns), stand 24, fire its trigger, close and sink it - "Vault order, guard-post groups and the multiplayer flag" (earlier "preach order" naming was wrong) |
| 0x51A2A0 | a person's attack order: reach, then join a fight or start a pre-fight |
| 0x51C3C0 | attack target eligibility by attacker type; a preacher/non-preacher gate on order kind 0x1C specifically - a dead end for "Preacher conversion", see that section |
| 0x51CE50 | preacher/shaman-only nearest-person scan, called from 0x51C3C0 for a preacher attacker |
| 0x4D6970 | person state 5 per-turn handler: walk to the reference unit (`+0x72`, a wildman's tree); within 120 units → state 15 |
| 0x4D2A5D | person state 5 entry (init switch case 5): `+0x72` = 0, `+0x70` = 128 |
| 0x4D6BE0 | person state 15 per-turn handler: eat beside the tree, eat sound 0x03/0xBE whenever none is attached |
| 0x4D2B93 | person state 15 entry (init switch case 0xF): `+0x70` = 50 + rand(50), faces the reference unit |
| 0x51E150 | "start_pre_fight(attacker, target, mode)" |
| 0x518630 | "pre_fight_turn": approach, kick, knockback, then the fight |
| 0x51DE60 | "start_fight(a, b)" from a pre-fight |
| 0x518FB0 | "fight_turn": slots, opponents, moves, hit reactions |
| 0x519A70 | fight roster check (drops gone, dead, unlinked, > 4 cells), winner |
| 0x5199F0 | picks the fight's centre (the side with one person) |
| 0x519D10 | moves a fight to suitable ground, every 32 turns |
| 0x51E3D0 | ring slot position (radius 180) |
| 0x51DDC0, 0x51DCC0 | join a fight; slot choice and rank replacement |
| 0x51DF90 | split a fight into a new 1-to-1 when both sides have 2 or more |
| 0x4A39C0 | "melee_hit(target, attacker, one_sided)" |
| 0x4D4690 | auto-attack check (rhythm, busy test 0x4D44E0, per-type scan) |
| 0x51FF60 | auto-attack radius in cells (by order kind, type, height for firewarriors) |
| 0x51E5E0, 0x51EAB0 | melee auto-attack scan: square of cells, first enemy found |
| 0x51E7B0 | `preacher_auto_scan`: person-or-building auto-attack scan, explicitly checks `self.type == 4` before the building branch - confirms order kind 32 is preacher-exclusive at issuance, "Preacher conversion" |
| 0x51F030 | scan helper used by 0x51E7B0 (two out-params; mode flag); mode A read: the first free enemy preacher or shaman in the square (the shaman's priest look, "Auto-attack") |
| 0x4D479E | auto-attack, the shaman's branch: 0x51E7B0 only while her cached order kind is 4, 19 or 28, never the melee scan |
| 0x436B90 | "order_kind_allowed(unit, kind)": type mask at order record +4 (0x5A7DC4 + kind*22), ghosts use +0xD bit 0x4 |
| 0x4B9CC0 | "plan_add_worker(person, companion)": roster +0x6A / count +0x9A, cap building type +0x14; false when full - "Repairs: who rebuilds a damaged building" |
| 0x4E66E0 / 0x4CF4C0 | `PRAY_AT_HEAD`: queue task 26 {n, marker, AWAY_* shares} / task 26 - "PRAY_AT_HEAD (task 26)" |
| 0x4F34A0 / 0x4F3590 / 0x4F3560 | prayer head by a marker / its trigger's flag +0x6D bit 0x1 / how many of the tribe pray there |
| 0x4F3880 | how many of the tribe's people already guard a marker (task 24) |
| 0x4CF2E0 | AI task 25, `SEND_ALL_PEOPLE_TO_MARKER`'s rally - "Rally, preach and convert at a marker (tasks 25, 11, 2)" |
| 0x4C8C50 | AI task 11, preach (`PREACH_AT_MARKER`, task 9's preacher spawn) - same section |
| 0x4C7370 | AI task 2, get wildmen (`MED_MAN_GET_WILD_PEEPS`, `CONVERT_AT_MARKER`'s target) - same section |
| 0x4F44B0, 0x4F4520, 0x4E6440 | helpers of `CONVERT_AT_MARKER`, `PREACH_AT_MARKER`, `SEND_ALL_PEOPLE_TO_MARKER` - same section |
| 0x4F5C80, 0x4F63A0 | per-tribe AI order lock (`tribe+0x596` bit 0x2, owner `tribe+0x5B3`) |
| 0x4359B0, 0x418CE0 | AI hand-out of queued order templates to held people; release of state-14 people to their default state |
| 0x406432 | training building, not training: a specialist inside is put out for a brave waiting - "The queue at the door" |
| 0x4D3D18 | person per-turn state dispatch table (`unit_processing_class_1_person`, keyed by `+0x2C − 1`) |
| 0x4D5CF0 | person state 3: universal DEATH, reached from the life-step (0x4D43A0, life <= 0), NOT preach-specific - spawns a 7/0x4D effect and a 10/0xC spirit controller at its own place, corrects this row's previous "a preachee struck"; shaman: no spirit when reincarnation is off, spends multiplayer lives, never kills the tribe - "Shaman reincarnation timing" |
| 0x41A590 | mana distribution: training share, spell split in id order, debt drain, "nowhere to go" flash and message 1187 - "Mana distribution and cast cost" |
| 0x41A850 | `advisor_eta` and message 605 - "The mana bar (HUD)" |
| 0x4C29A0 | `cast_mode`: 0 none, 1 learned without charge, 3 charge or free spells |
| 0x4C28A0 | cast-mode check (+0x1A bit 0 gate, then charge or bank) |
| 0x43FBEC | tribe_cmd 0x4F/0x50/0x51 cast: 0x51 costs 0 and one charge |
| 0x4AC172 | ui_cmd 0x6A/0x6B (spell aim, LMB release): needs `cast_mode` 3, else message 587 |
| 0x4A4710 | per frame: blink bytes `(frame_counter / k) & 1`, k = 1..7 |
| 0x4FB270 | trigger per turn: walk-in/prayer, timed, tribe gone, firing and re-arming - "Level triggers" |
| 0x419480 | `tribe_gone`: slot not in play or defeat timer > 96 |
| 0x4FBF40 | trigger fire request (script `TRIGGER_THING`, preacher) |
| 0x486550 | loads `header[88] - 1` opponent scripts |
| 0x4D9080 | person state 31 (on fire) per turn - "Blast panic flag and burning people" |
| 0x5136D0 | fireball splash 7/0x2B init (hfx 1152, sound 0x2C on water) |
| 0x4E9160 | blown settle: default state, firewarrior resumes - "Knockback and landing" |
| 0x422A60 | walkable quarter-cell bitmaps (384 and 210; the 210 one is the route search's first pass) - "Walkable slope" |
| 0x5178D0 | walk step verdict: 0 ok, 1 building, 2 flag/shore, 3 steep, 4 water |
| 0x4E9D80 | `set_walk_route`: the only route-planning walk start - "Route planning and following" |
| 0x4E9E80 | plan a walk route: door/shore endpoint adjustment, shared record else search, waypoint 0 |
| 0x4EA550 | shared-route lookup: same start and goal cells, or same goal and start within 1 cell |
| 0x4EA970 | route planner: failed-route cache, free record (400 x 0x6D at 0x955C29), vehicle legs, ground search, 23 waypoints |
| 0x420840 | ground route search, returns 0 found / 1 failed: goal images, shallow (210) then normal (384) bitmap |
| 0x421130 | route search core: greedy 4-connected staircase, two wall followers (0x4222D0) when blocked, budget 1500 |
| 0x421B70 / 0x421CB0 | route shortcut pass (jump 4/3/2 points) / straight staircase open test |
| 0x421960 | route search output: trail to waypoints, torus-seam midpoint |
| 0x422020 | route search half-cell step test: bitmap, building footprint, water / boat legs |
| 0x4EADC0 | route follower, end of every person physics turn: 224 per axis (576 at boat legs), replan request at the last waypoint |
| 0x4D42A0 | (tail) serves the replan request (`+0xC` bit 0x80000000) first thing in a person's turn |
| 0x4EC390 | failed-route cache countdown (8 slots at 0x955BD9, 16 turns) |
| 0x4EA3B0 / 0x4EA400 / 0x4EA460 | take a route record / take it pinned (stranded escape) / release it |
| 0x418E30 | tribe-out check, every 16 turns - "Tribe-out check: every 16 turns" |
| 0x41B8B0 | a tribe goes out: pillars sink, buildings decay, angels life 2, shaman spirit deleted |
| 0x4996B0 | Ghidra `clear_tribe_commands`, really "remove a tribe" (every person killed, tribe inactive) |
| 0x437750 | candidate order kind from the cursor context - "Order validation" |
| 0x4A74E0 | wood search in rings 0..8 around the gather order's cell |
| 0x4C3C40 | level id -> level-name text |
| 0x41B4F0 | leave a finished level: queue pseudo-level 54 |
| 0x5029D0 | spirit sub-states, shaman reborn at the site - "Shaman reincarnation timing" |
| 0x406600 | vehicle hut turn: crew recruit, launch at 600/1000 - "Vehicle huts: crew and wood trips" |
| 0x4DA5B0 | vehicle-hut crew sub-machine (mill, wood trip) |
| 0x44F220 | too-close test: 3 x 3 around a footprint cell - "Building placement" |
| 0x44ECA0 | too-far test: own building on the perimeter at N + 1 |
| 0x40B170 | building model pick: random hut style |
| 0x4FC330 | building add-on (6/9) init |
| 0x412960 | leaving a finished level: REACHED rules - "Campaign progress and the tutorial flag" |
| 0x4F2720 | `COUNT_BLUE_SHAPES`: tribe 0 plans without a building |
| 0x4F2100 | AI spell bucket gate - "AI script opcodes" |
| 0x491DB0 | `NAV_CHECK` |
| 0x449080 | flyby skip: glide to the end target |
| 0x431EA0 | battle alerts 5/8/9 - "Alerts, group numbers and tower coverage" |
| 0x4DA2A0 | tower alert: enemy in tower coverage |
| 0x4449D0 | drag-box selection: own tribe only - "Cheat flags" |
| 0x4C2CA0 | hidden-spell gate (multiplayer bit) - "Spell grants" |
| 0x42CA00 | level-start spell setup: hidden spells un-learned in single player |
| 0x50D9A0 | earthquake: fissure and lava flows - "Earthquake lava flows" |
| 0x4E0830 | angel vs angel: each loses the other's whole life - "Angel of Death: end, kills, ..." |
| 0x4E0A30 | angel release/throw: victim loses its life, velocity +400 along the angel's facing, vertical 138, blown flag |
| 0x4DB5E0 | angel panic: once per grab, 3 × 3 cells round the target |
| 0x4DDB30 | angel flight physics (acceleration, turn rate, floors) |
| 0x4A9030 | rising/sinking head: 3 × 3 cell damage, final pass ignites scenery - "Worship: ..." |
| 0x479890 | effect 91 "statue to AoD" per turn - "The statue angel and its squadron (effect 91)" |
| 0x4815A0 | discovery swirl cinematic (mana and other rewards) |
| 0x4E2770 | person state 42 enter: imprisoned shaman |
| 0x5018C0 | join or create a formation - "Formations, guard posts and sidestepping" |
| 0x501700 | formation slot offsets (grid / wedge) |
| 0x4E9720 | walk sidestep search |
| 0x43ABF0 | sermon scan: strikes every eligible person in the square - "Sermon and wildmen timings" |
| 0x4DA9E0 | wildman respawn cap test - "Wildman respawn and hut-growth wood" |
| 0x5022D0 | random walkable spot for a respawned wildman |
| 0x4050C0 | hut growth: occupants fetch wood, new size's work order - "Who builds the next size" |
| 0x436DB0 | per-turn group sweep: a guard-post group (kind 11) whose cell fails 0x43D960 is lost and its marker deleted - "Vault order, guard-post groups and the multiplayer flag" |
| 0x43D960 | guard cell still usable: no building/plan/flag 0x4, all land, 4 walkable quarters |
| 0x4B3920 | `process_rddata`: recorded-command playback per turn; the only reader of 0x98F74C |
| 0x45FF30 | `STATE_SPELL_DEFENCE` shaman stationing per computer tribe - "Training speed and shaman stationing" |
| 0x450D50 | cell shadow nibble from buildings and scenery - "Terrain shading, footprints, sky and water scroll" |
| 0x4BF630 | footstep: 4 footprint marks into the 65 536-mark ring |
| 0x524A30, 0x523830 | `draw_sky`, per-frame sky angle/scroll update |
| 0x4B60D0 | `init_sky`: loads DSky0-Xb/X1/X2, sky mode 0/1/2 |
| 0x500C59, 0x502EB0, 0x5030C0 | guard post marker: init, per turn (smoke, sound 0xC0, 3000-turn age), recount/cap - "Guard posts (the camp fire)" |
| 0x4D3EA0 | pose picker: state -> action - "Poses, invisibility, cursors and spell art" |
| 0x4DA170 | `break_invisibility` (5 callers, including the fight entry 0x5184E0) |
| 0x47A8B0, 0x524CF0 | pointer sprite per mode (gold arrow 30-33), cursor overlays (badge, no-cast, out of range) |
| 0x46FC30 | lightning strand renderer: screen line primitive |
| 0x4D8300 | arms a new state-23 candidate's `+0x70` timer: `PREACHEE_CONV_FREQ`, halved unless the tutorial flag `0x89C668 & 0x4`, ± FREQ/16 - "Preacher conversion" |
| 0x4D83B0 | person state 23: the conversion roll, entered directly by preacher_strike_scan (0x43ABF0), requires the striker's own order kind to be 17/31/32 - "Preacher conversion" |
| 0x4D8E40 | person state 24 (Whirlwind's lift, its only user): n += 1, spiral step (0x49BCF0) while n < 19 and the holder is active, else the 192 / 230 throw - "Whirlwind mechanics" |
| 0x4D4B50 | destroy a unit (called on the preachee once its conversion roll succeeds) |
| 0x500E20, 0x500EC0 | class 10 controller init and per-turn dispatch (by state `+0x2C`; generic housekeeping) |
| 0x409140, 0x409200 | building damage: add to its accumulator `+0x9E` (per attacker turn, or an amount) |
| 0x4092A0 | building accumulator: decay, structural hits of 100 wood, destruction |
| 0x407810 | shake a building (timer `+0xA7`, offsets `+0x6C`/`+0x6E`) |
| 0x4B8BB0 | damaged building's plan per turn (repair delay `+0x94`) |
| 0x51F990 | firewarrior range and line of fire |
| 0x51FBF0 | "firewarrior_fire(thrower, target, point)": two shots 8/6, reload |
| 0x4BBCF0, 0x4BBF30 | shot 8/6 init and per turn (homing, trail, arrival) |
| 0x514410 | firewarrior shot hit: the impact cell, the target, buildings, throws |
| 0x4D42A4 | firewarrior reload countdown |
| 0x4010B0 | `sunlight_update_unit_landscape`: a dynamic ground light following a unit (50 at most) |
| 0x41B550 | per-tribe combat counters at 0x969DC6 (`[tribe × 12 + k]`: 0 fights won, 1 people killed) |
| 0x4D3FF0 | a person's action animation (`[action × 9 + type]` at 0x5A6D50) |
| 0x4C16E5 | cast cost in `init_unit_type_11`; parameter queue at 0x892443 |
| 0x43F21F | `process_tribe_cmd` mana command |
| 0x491A82 | AI-script mana opcode, through `get_tribe_data` |
| 0x48F350 | `get_tribe_data`: a script field's value (constant, user or internal variable) - "INT_MY_MANA and the spell costs in a script" |
| 0x48EF00 | script `SET`, `INCREMENT`, `DECREMENT`: a user variable, or an attribute's byte (ids 1000-1047 only) |
| 0x48ED90 | script `MULTIPLY`, `DIVIDE`: same destinations |
| 0x48F130 | one script comparison, signed 32-bit |
| 0x4D5FE0 | shaman death |
| 0x42B752 | `clear_tribe`: `START_MANA` |
| 0x49C1A0 | `read_levels_const` |
| 0x4D32B0 | `unit_processing_class_1_person` |
| 0x4C1940 | `unit_processing_class_11_spell` |
| 0x4A7860 | `FUN_004a7860`, "transfer_wood(src, dst, max)" |
| 0x4A79F0 | removes wood from a tree (tree, -amount, tribe) |
| 0x495D70 | `FUN_00495d70`, a person's gather-wood state; chop step at 0x4960CC |
| 0x4958F0 | work sub-state 2, building: the hammer cycle (axe swing, sound 0x14, 16-31 turns) |
| 0x4D50D0 | stop and play action 6 (the axe swing, anim 11) |
| 0x497030 | work sub-state 8, levelling a building site: flattening jump (anim 12) or holding wood (anim 10) |
| 0x4342BF | wood pile pickup: timer 3 (scenery type 0x0B) |
| 0x4A5590 | main loop; `step_ms = 1000 / turns_per_sec` at 0x4A5595, fixed-step catch-up at 0x4A57B4 |
| 0x4EC6F0 | one game turn: `turn += 1` at 0x4EC703 |
| 0x43EC3C | changes `extra_turns` (clamped 0..4, or 0..32 with bit 7 of 0x89C662) |
| 0x404C80 | hut breeding, every 4 turns; spawns the brave at 0x404E2C |
| 0x404BEE | hut completion: `grow = 0`, `breed = target - 54` |
| 0x41B3F0 | "sprog_target(tribe, hut_type)": `SPROG_TIME × SPROG%[band] >> 8` |
| 0x41B240 | "can_breed(tribe)": weighted head count against the hut capacity |
| 0x4050C0 | hut growth, every 16 turns; creates the next size at 0x4051FE |
| 0x40B4F0 | growth placement check |
| 0x4FA8F0 | `unit_processing_class_6_general` |
| 0x4FB270 | trigger handler; prayer count at 0x4FB48D, gauge at 0x4FB71F, drain at 0x4FB788 |
| 0x4FB1D0 | trigger defaults when created without a level record (`TriggerCount` 1, `PrayTime` 192) |
| 0x485C82 | level loader, discovery record: kind, reward, availability; a marker (6/10) for each permanent one |
| 0x485660 | level hdr + CPATR load (opponent spell records) |
| 0x4854C0 / 0x486240 | multiplayer level load / records cleared, setup masks |
| 0x4FAAF0 | discovery (6/2) init: state 4, icon sprite, position over a vault's slot 1 or ground + 800 |
| 0x471C40 | construction renderer (draw class 0xA, buildings in state 1): stage masks `1 << s` / `0x10 << s` from `+0x78`; face loop at 0x4724C3 tests face byte 59 (shown / wood tile 250) |
| 0x40B170 | a building's mesh `+0x63`: huts a random style (0x6B / 0x77 / 0x83 + size) + tribe × 3, others type table +0x0 |
| 0x498140 | give a building its wood-stock companion (class 9 type 1, stock = full cost); a built one goes back to state 1 |
| 0x4BA130 | plan work point (shapes.dat +4/+5 x 64) |
| 0x4982E0 | gathering point on the circle round the work point |
| 0x4FACF0 | discovery per turn (state 4): glow, pickup by a person on its cell with order kind 29, hide after +0x7F turns and cinematic, reward after the 82-turn countdown |
| 0x4FC570 | discovery marker (6/10) per turn (state 8): icon, position, glow (6/8, hfx 1417) 80 below |
| 0x481550 | discovery cinematic start, by kind: building 0x4819C0, spell 0x4841B0, other 0x4815A0; plus the sparkle burst 0x481490 |
| 0x480EA0 | per-frame driver of the cinematics (from draw_1); also draws the button sparkle (struct 0x988A68) |
| 0x4819C0 / 0x4839F0 | building cinematic: init (mesh, one piece per face, stages 18/22/30/100) / per frame (struct 0x986BA0) |
| 0x4841B0 / 0x484320 / 0x484870 | spell cinematic: init (stages 1/160/4/160) / per frame (struct 0x98C5A8) / glyph draw |
| 0x481490 / 0x482290 | sparkle burst init (200 particles, 20 frames) / swirl per frame (struct 0x988A88), shared with the soul swirl |
| 0x481900 | cinematic start point: the discovery's screen position if visible, else a panel widget centre |
| 0x44BC10 / 0x44BE00 | screen rectangle of a panel element by id / of a spell's panel button |
| 0x473210 / 0x472DA0 | building cinematic draw: the exploded mesh and the flight to the button / the whole mesh |
| 0x4FC790 | marker init height offset: vault slot 1 (0x404540), door point, or 800 |
| 0x4EF26C | delete, class 6: a discovery takes its marker (same kind and reward) and its glow; a marker takes its glow |
| 0x485D00 | level loader: trigger record fields to the unit |
| 0x4A66C0 | scenery look: draw class and model/sprite from the scenery table (+0, +0xA), position variant (flag 0x20), per-instance scale flag for wood holders |
| 0x4FBD20 | prayer-head look: model and morph state of the scenery 9 on a trigger's cell from `TriggerType` and its flags 0x10/0x20 ("Scenery looks") |
| 0x4851E0 | level load, triggers: resolve targets, flag 0x20 / 0x10 for a once / permanent discovery target, set the head's look |
| 0x4C14C0 | `init_unit_type_11`: spell unit, mana, cooldown; cast setup 0x4C1B80 |
| 0x4C1D10 | spell unit per turn: sub-state 3 waits 6 turns, launches the shot (0x4C21E0), sub-state 2 deflects or spawns the effects (0x4C1EA0) |
| 0x4C2E30 | cast range with altitude bands; 0x4C24F0 can-cast check |
| 0x4BAF00, 0x4BB440 | standard shot and fireball shot per turn |
| 0x4BB290 | fireball impact: creates the shot's own caller-configured effect (class/type/queued params from the shot's own +0x7C-0x86), see "Fireball impact" |
| 0x511800 | Firestorm's own impact effect (type 0x1C) init: land/water branch, ground-fire or splash, a blast, building ignite |
| 0x4A8C60 | "arm burn countdown": `fn(thing,ticks)`, 3 visual-decay bands by ticks' size, "Ground fire..." below |
| 0x4A7170 | ground-fire scenery object per turn (state 3): crackle sound, smoke puff almost every tick, final ember, countdown |
| 0x4A7B60 | shared "ignite this scenery object" trigger: re-arms an existing fire, or moves a tree/plant into state 5 |
| 0x4A7BD0 | ignited tree/plant per turn (state 5): own 76-turn clock (set on state entry, `0x4A6304`), spawns its own companion fire object on its first tick, shrinks its own wood/height every turn via `0x4A79F0` |
| 0x4A79F0 | "remove wood and rescale": adds a signed delta to a scenery object's wood/height stock, rescales its visible height, deletes it once the stock crosses 100 |
| 0x4A8950 | scenery states 11/12: a stone head or totem rising or sinking, with its damage pass (never a fire) |
| 0x520250 | battle cry queue flush, filled at 0x51A52D - rev/sound.md "When a few sounds play" |
| 0x4772E0 | Armageddon per turn: muster, then fight - rev/sound.md "When a few sounds play" |
| 0x408840 | class-2 state-4 (burning) ENTRY: spawns the building's own door-point companion fire object |
| 0x408CB0 | building-ignite entry: fireproof check (same `+0x4A` bit 0x1 flag as the library/prison, read as table 0x5A7272 = per-type base + 0x4A), building state -> 4, attacker's tribe into `+0xAF` |
| 0x50A750 | effect per turn: switch on +0x2C (table 0x50AFD4); effect init by type: table 0x50A59C. Both tables are indexed `state−1`/`type−1` (`dec eax` before the bounds check and `jmp [eax*4+table]` in both dispatchers, confirmed by reading them directly, 2026-10-20) - an off-by-one trap when computing a row's address by hand, see "Insect plague" for a worked example |
| 0x50B630, 0x50B6F0, 0x50B740 | simple blast: default init, init with parameters, per turn (rings 0..r, friendly last tick only, at most 5; "Who is pushed, how often, and the launch") |
| 0x49A3F0 | distance-ring iterator next cell; re-emits each ring's first cell when it moves to the next ring |
| 0x4EBC20, 0x4EBD10 | blown-ground slope push: 3/8 of the triangle's height drop, valley-crease zeroing at ±76 |
| 0x51A2A0, 0x4391A0 | attack order: chase, wait beside a pre-fight (8 turns), rescan; the wait tick - "Pre-fight waits, settling and juggling" |
| 0x51A2A0 (+0x2D 3, +0xA8 30/31/37/23/46/52/53) | attack on a building: door, walk in to the middle, 16-turn shake, pull-out, hacking spots - "Attacking a building" |
| 0x404420, 0x4044B0 | a building's walk-in point (shapes.dat +4/+5 × 64, the footprint's middle) and door point (+6/+7) |
| 0x43D510, 0x409ED0 | a housed person starting an order leaves its building unless the kind keeps it in; take a person out of its building - "Occupants defending their building" |
| 0x51FF60 | auto-attack look radius: on an order the kind table's byte, else the type's full sight (firewarrior: height band, +4 in a tower, odd) |
| 0x51E300 | building defended: people inside, or for a plan an enemy person on its cells |
| 0x43DAA0, 0x4D44E0 | guard escort (every 4 turns, ±824 box); may-scan gate (kind 30 accepted at 0x4D4644) - "Guard the shaman" |
| 0x511B04 | Lightning strike: the struck cell's building id, ignite (0x408CB0) - "Range" |
| 0x51EAB0, 0x51C4C0 | candidate filter: people linked to a fight rejected, fight controllers for joinable lookers |
| 0x4D73E0 | person state 19: wood drop, ceil(wood/100) piles after 10 turns at the spot |
| 0x4B8470, 0x4958F0, 0x497030 | plan controller (7 conditions), gather circle, levelling job - "Flattening jobs, levelling and plans" |
| 0x408840 | burning building: up to 6 fires from the shape's fire points - "Burning, flooding, attacks and moving ground" |
| 0x503550, 0x503E60 | flooded sinking stand-in, tilt step |
| 0x51E300 | building "defended" test (occupants, or people on the plan cells) |
| 0x478C60, 0x478EE0 | moving ground (level 10): save and flatten; destroy, re-create, raise |
| 0x492B40 -> 0x4F6A10 | `SPELL_ATTACK`: queue AI task 14 {spell, marker, direction} if castable and none queued - "SPELL_ATTACK and GET_SPELLS_CAST" |
| 0x4C9580 | AI task 14: walk the shaman to the marker, cast in range, walk home |
| 0x492790 | `GET_SPELLS_CAST`: reads the per-spell casts byte `tribe+0xC26+spell` |
| 0x4C18A6 | in `init_unit_type_11`: a new spell object raises its tribe's casts byte |
| 0x4F3040 / 0x4F2100 | AI cast gates: marker within range^2 + 2 / recent-casts bucket (usage flag `tribe+0x598` bit 4) |
| 0x4D0860 | AI shaman's per-turn casting: fight self-Blast, `TARGET_*` Blast/Lightning (period 4 x `SHAMEN_BLAST`), then the `SET_SPELL_ENTRY` slots - "Shaman targeting, guards and the base marker" |
| 0x4F2A60..0x4F2AB0 | `[DONT_]TARGET_FIREWARRIORS` / `_BLUE_SHAMAN` / `_BLUE_DRUM_TOWERS`: set/clear `tribe+0x596` 0x2000 / 0x4000 / 0x8000 |
| 0x491690 | `TARGET_PLAYER_DT_AND_S team`: target tribe `tribe+0x5BA` |
| 0x4F1D00 | a firewarrior shot hit a computer tribe's unit: shaman hit -> `tribe+0x596` bit 0x1000, plus the intrusion alert |
| 0x4E68E0 / 0x4D04C0 | `DEFEND_SHAMEN`: queue task 28 {n, AWAY_* shares} / task 28: claim followers by share, guard order (kind 30) on the shaman |
| 0x4F3280 | `SEND_SHAMEN_DEFENDERS_HOME`: guards (state 10/33, order kind 30) move to the home point |
| 0x4F6020 | the AI home point: first building site `tribe+0x36A` once set (`+0x5B4`), else `tribe+0x5A2` |
| 0x4F52D0 / 0x4F52F0 | `SET_BASE_MARKER` (`tribe+0x5B7`, flag 0x10) / `SET_BASE_RADIUS` (`tribe+0x5B8`); read by the base-watch goal 0x4E5B60 |
| 0x4F42C0 | refresh person availability tier (+0x76 bits 12-14), one tribe per turn - "Worker selection and building sites" |
| 0x4F3DB0 | SET_BUILDING_DIRECTION setter: tribe+0x5B2 |
| 0x4F3DC0 | AI site direction gate (tribe+0x5B2, 0-8) |
| 0x4F6B50 | boat-hut site check: launch cell reaches >= 100 water cells (0x4F6FD0) |
| 0x4F5D20 | AI builders wanted: constant 2 |
| 0x4E6880 | VEHICLE_PATROL enqueue (task 27; num, type, 4 markers) |
| 0x4CA320 | task 18 FETCH_LOST_VEHICLE - vehicles.md "FETCH_LOST_VEHICLE (task 18, 0x4CA320)" |
| 0x4CAAC0 | task 19 FETCH_FAR_VEHICLE - vehicles.md "FETCH_FAR_VEHICLE (task 19, 0x4CAAC0)" |
| 0x4E5F30 / 0x4E5F80 | goal evaluators, slow sweep positions 6 / 7 (tasks 18 / 19) |
| 0x4F9180 / 0x4F9050 / 0x4F92B0 | lost-vehicle pick / ferry pick / far-vehicle pick |
| 0x4F77E0 / 0x4F7870 | crewed vehicle counts |
| 0x4F3B20 | vehicle parked by the tribe's settlement area |
| 0x4F3190 | attack kill credit (task record +0x00 += victim type +0x1E) |
| 0x485E60 / 0x486160 / 0x4860C0 | level_copy_1 (star-map start) / level_copy_4 (direct load) / win write-back |
| 0x4E5CA0 | BUILD_VEHICLE goal evaluator (queues task 16) - "Computer players' vehicles" |
| 0x4E5BF0 | POPULATE_DRUM_TOWER goal evaluator (queues task 7) |
| 0x4F6A90 | finished boat-hut (13+14) or balloon-hut (15+16) count |
| 0x4F67B0 | people at rest, not the shaman |
| 0x43D690 | building busy (+0xA2) or full |
| 0x4F2440/0x4F2460 | person task claim +0xAF set / test; 0x63 = standing marker guard, kept for good |
| 0x4E5580 | construct goal evaluator (queues task 0) - "What the computer builds next, and when it wants a hut" |
| 0x4F6480 | count of a building model: built + plans + task 0s still looking for a site |
| 0x4F6520 | housing places of the tribe: finished + plans |
| 0x4F2E00 | true when DELAY_MAIN_DRUM_TOWER is off (tribe+0x596 bit 0x400 clear) |
| 0x4F24C0/0x4F2490/0x4F24A0 | vehicle task claim +0xA2 set / get / test |
| 0x4F3AF0 | ATTACK record's bring_back (+0x27) |
| 0x4F3B00/0x4F3B10 | pilot mark +0x7F bit 0x1 test / set |
| 0x4D1D90 | AI boarding pass |
| 0x4D21E0 | boarding wait (gives up past 1800) |
| 0x4F39F0 | person stuck (state 33) |
| 0x49C890 | square spiral (ring order) |
| 0x4F0F90 | a unit's name text id |
| 0x499960 | `IS_PRISON_ON_LEVEL`: 1 while the prison pointer `0x8922E8` is set (set by the recount 0x4ECF9E, read by the Lightning bolt 0x512011) |
| 0x44FBD0, 0x42AF10 | animated texture tiles (anibl0-0.dat), loaded with the tiles - "Effect sprites, animated tiles and the frame clock" |
| 0x4107F0, 0x5261B0 | tint table: level al0-X, else generated and written to alpha.dat; base folder from the command line - "Alpha tables and colour classes" |
| 0x41C700, 0x47F480 | zoom blend over VCONFIG0.DAT sub-records; camera matrix (pitch) - "Flyby zoom presets (VCONFIG0.DAT)" |
| 0x41E5B0, 0x4AE200, 0x42DF80 | globe marks, camera keys on the globe, globe light - "Planet view, dialog and panel details" |
| 0x509C41, 0x50BC90, 0x50BC10 | effect type 2 ring: init, ring parameters (colour, life, size, restart, minimum, step), per-turn shrink (effect state 2) - "Planet view, dialog and panel details" |
| 0x4E78F0 | velocity caps from the movement profile (+0x8 horizontal, +0xA vertical) |
| 0x4DF670 | person state 38, walk-to-cast: aim once, cast check every 4 turns, spell created in sub-state 2 |
| 0x43BB60 | move-order arrival: per axis below the person table byte * 32 + 56 |
| 0x515E30 | nearest-N selector (invisibility, shield, bloodlust, hypnotism) |
| 0x4DA080 | person damage (unit, tribe, amount, ignore_shield) |
| 0x5156B0 | whom Magical Shield may cover (own followers, not shielded, hypnotised or ghosts) |
| 0x4F1ED0 | delete the smoke effects around a point (script `DELETE_SMOKE_STUFF`, case 0x490BA0) |
| 0x492920 | script `GET_HEIGHT_AT_POS`: height of one point |
| 0x4E6D00 | person physics, every turn: follow the ground, falling (0x4E71CD), blown mode with landing and sliding (0x4E7307) |
| 0x4A7D80 | reincarnation pillar init: snap to the cell centre, angle from the site, rise (0x4A7EB0) |
| 0x50C690 | "move rs pillar" (7/7): replace a slot's pillar, fired by the standard shots below |
| 0x419790 | `set_tribe_start_pos`: per-tribe level-load bookkeeping, snaps to the shaman's coarse cell |
| 0x419810 | `clear_tribe_1`: derives the RC anchor from the shaman's position, reserves/flattens its land |
| 0x419880 | `process_tribe_1`: gives the shaman order-kind 18 "(re)build the RC", target = the anchor |
| 0x419A20 / 0x419A60 / 0x419A90 | camera follow start / mode / per-frame step and end tests - rev/ui.md "Follow (`\`)" |
| 0x433A10 | order-kind 18: the shaman's 4-state build/rebuild task (walk, settle, flatten, fire pillars) |
| 0x467130, 0x46CB90 | `draw_land`, `main_landscape_mesh_generation`: the vertex grid |
| 0x46DE00 | per-vertex projection with the planet bend |
| 0x416F50, 0x46E700 | render block defaults (K 46 000), copy into the draw state |
| 0x4D4F40, 0x4D6660 | walk speed: `SPEED + rand % (SPEED / 4)`, doubled when bloodlusted, to unit+0x5F |
| 0x4E6A70 | move a position by length and angle |
| 0x50EE00, 0x50F010, 0x50ECC0 | land bridge: per turn, walk along the line, per point (smoke, height step, refresh, notify) |
| 0x511640 | firestorm per turn (state 23, Ghidra's `process_firestorm` is correct): gated spawn, see "Firestorm fireballs" |
| 0x509DC8 | erosion init (class-7 type 0x17 case of `init_unit_type_7`'s dispatch): state -> 24, duration +0x6C -> 64 |
| 0x50FF30 | erosion per turn (state 24, Ghidra's `process_erosion` is correct, despite living in the shot code area): jitter + one pass via 0x4983A0, 63 passes over 64 ticks, see "Erosion passes" |
| 0x50F270 | whirlwind effect 7/0x14 init: state 21, timers 200/100, speed 120, home = target, builds the 16-segment chain - "Whirlwind mechanics" |
| 0x50F490 | `process_whirlwind` (state 21): move, re-stack and recolour the segments, act on the bottom segment's cell, drop dust, steer, dissipate |
| 0x509FBB | whirlwind segment 7/0x29 init: effect state 11, draw class 0x22 (renderer kind 0x11), hfx 1136 |
| 0x5136D0 | whirlwind dust 7/0x2B init: on the ground, effect state 40 (8 turns), draw class 0x20, hfx 1152, colour by cell, splash sound over sea |
| 0x50A0BE, 0x513930 | torn-off branch 7/0x39 init (state 44, draw class 0x26, hfx 1584) and per turn: carried (0x4A8220), then physics, removed on landing |
| 0x4A8220 | carry step for a held branch or wood pile: spiral while the holder lives and n < 19, then the 192 / 230 throw |
| 0x49BCF0 | the whirlwind spiral: rise 75.8 n ± 37, radius 0.177 × rise, angle 323 n around the holder's centre |
| 0x4A73D0 | wood pile (scenery 0xB) airborne per turn: carried by its holder (+0x91), physics, back to state 2 on landing |
| 0x4D2CF5 | person state 24 entry: off any vehicle, stopped, n = rand & 7 |
| 0x46F9E0 | queue a renderer-kind-0x11 sprite (primitive 0x12) with the unit's +0x68 / +0x6A scales |
| 0x46AE97 | `draw_polygons` primitive 0x12: scaled, bottom-centred sprite, alpha + colour-table tint when +0x3C is -15..15 |
| 0x510020 | insect plague (swarm) effect 7/0x15 init: height/speed/duration/insect-budget/home position/heading, never sets a drawable - "Insect plague" |
| 0x510120 | `process_insect_plague` (Ghidra's own name is correct), state 0x16 (22) per turn: sound, home-leash steering, bee-dot spawning - "Insect plague" |
| 0x510D40 | insect plague's bee-dot spawner (its own sub-state 0): `alloc_unit(7, 0x1B, ...)` at a jittered point near the cloud, gated by the insect-budget counter +0x72; also, 1-in-16, tints the new bee-dot with its tribe's own colour (+0x8A, from table 0x5A89CA) - "Insect plague" |
| 0x509E19 | bee-dot effect 7/0x1B init: the ONE drawable call in this whole chain, `0x4EE700(&unit+0x33, 0, 0x1A)` (table 0x5A6AF8 row 26, renderer byte 0x0D, not otherwise identified this session) - "Insect plague" |
| 0x510CB0 | bee-dot per turn: a ~19-step sub-state cycle, repositioning relative to a held reference unit (+0x74) once set - "Insect plague" |
| 0x5A89CA | per-tribe 5-byte struct (same table "Status markers over people" calls 0x5A89CB for the shield's tribe_colour, a different field of the same record): byte+0 is the tribe's own flag-colour palette index (blue/red/gold/green for tribes 0-3, confirmed against pal0-0.dat), read by the bee-dot tint roll - "Insect plague" |
| 0x46AE3D | `draw_polygons`: reads a unit's own +0x8A tint byte, looks it up (×4) in a runtime-built RGB cache (0x87EFF8), and draws a flat-coloured point via 0x4B7F90 - the bee-dot's likely real blit, not fully pinned to its exact dispatch case - "Insect plague" |
| 0x4983A0 | one hydraulic-erosion pass over an 8x8-cell window: per cell, steepest of its 8 neighbours (diagonals weighted 0xB505/0x10000), flow normalised against the window's own max then scaled by a per-cell factor and randomised terms (0xC350, 0xFA0, prng), floored at 0, written back to the live heightmap, then the usual 0x44DDF0/0x44F2F0 notify pair; exact magnitude formula not fully traced |
| 0x44DDF0 | recompute the landscape around a cell after a height change |
| 0x44F2F0 | notify units and buildings around a cell: mode 1 "ground moved", mode 2 "set on fire" |
| 0x408080 | building foundation check: re-level the footprint or collapse |
| 0x40B230 | make the ashes: footprint cells flagged damaged ground, damage smoke, scorch list entry |
| 0x4509D0, 0x450A70, 0x450B30 | scorch list: add, tick every 16 turns, fade / clear an area |
| 0x406F40 | building state 3: thrown out, explode, removed (no ashes) (Ghidra: `alloc_spell_blast_or_sinking`) |
| 0x50D9A0 | earthquake effect 7/0x1A per turn (Ghidra: `process_explode_building`), spawned only by the earthquake spell (spell table effect 26) |
| 0x50D910 | earthquake init: duration 120, `+0x74 = rand & 3` (way) |
| 0x50FE60 | effect 7/0xE init: shake one building (−100 wood via 0x4980A0, partial explosion) |
| 0x4E7FB0, 0x4E8F00 | boat and balloon movement passes (balloon hover height) |
| 0x466CF0, 0x44FAD0 | balloon hover sample (ground + 560 / 200 by cell flags 0x202); keeps cell flag 0x2 (tall scenery) - "Balloon height, look-ahead and bobbing" |
| 0x466A20 | vehicle speed: accelerate to profile +0x4 (110) while the driver moves, else decelerate |
| 0x463370, 0x463780 | vehicle class init (by state) and per turn (by state) |
| 0x463CB0 | "vehicle_life_step": −1 per turn, refill while moving or manned, destroy at 0, strand on land |
| 0x466F00 | "damage_vehicle"(vehicle, tribe, amount) |
| 0x463BA0 | vehicle creation: heading off the coast, model (0x4EE700 draw class 2), life |
| 0x4650D0, 0x465650 | boat may park here; empty vehicle at a resting place |
| 0x4657D0 | "board_vehicle"(vehicle, person): seat, animation, the vehicle takes the person's tribe |
| 0x464710, 0x4648A0 | stranded boat: entry (put everyone off, 160-287 turns of life), per turn (keel over) |
| 0x44F980 | "is_land_at"(pos): the cell's coast shape and its 8 × 8 land mask (table 0x5AA328) |
| 0x513830 | splash (effect type 0x41) init: surface height, effect state 52, sound 0x2C, sprites 1304-, 16-turn life |
| 0x50ACA7 | effect state 52 per turn (splash): removed at once on land, else the shared 16-turn countdown |
| 0x4EE700 | set a unit's drawable (`+0x33` index, `+0x3A` draw class from table 0x5A6AF8, 11 bytes per class) |
| 0x4E93F0 | add a push to a velocity, scaled by the slope along it |
| 0x4EBC20 | slope vector at a position (ground sliding) |
| 0x4503F0 | horizontal distance between two positions (wrapping, square root) |
| 0x50C780, 0x50C840 | "prepare rs land" (7/8): init (site height at tribe+0x915), levelling per turn (disc, conversions, sparkle spiral, "Levelling") |
| 0x50C820, 0x50C830 | levelling flag 1 (convert) / flag 2 (hurt) |
| 0x4A7EB0 | reincarnation pillar rise/sink: 16 turns of +16 from ground − 256 to ground; sink 32 turns of −8 then delete |
| 0x4D7FD0 | replace a unit by a new one of another tribe/type (the levelling's and Convert's wildman → brave) |
| 0x5122E0, 0x512350 | Convert wild (7/0x49, effect state 60): init (life 18/22, sound 0xB4), per turn (8-turn tries, sparkles, "Convert wild") |
| 0x518200 | cell kind at a position: 1 building, 2 cell flag 0x4, 4 not all land (coast shape ≠ 0), else 3/0 by a bitmap at 0x96AA74 |
| 0x465580 | heading away from a coast cell's water: ((shape direction + 4) & 7) × 256 |
| 0x4D6523 | person state 8 sub-state 3 (wildman): 64 turns, walk off a coast cell, then stand still |
| 0x41C140, 0x41C520 | rarer, all-8-pillars-at-once site rebuild path (flag-gated, not the ordinary level-load path - see 0x419880/0x433A10 above), pillars from 0x5A9F10 |
| 0x468E1C-0x4694F2 | in `draw_polygons`: health bar, low health, shield, bloodlust, hypnosis and selection markers |
| 0x525450 | health bar of a person |
| 0x4D43A0 | person regeneration and the low-health flag, every 8 turns |
| 0x4D5920 | `init_person`: life `LIFE_<type>`, maximum and starting life rolled in [3/4 L, L) for types that heal ("Starting and maximum life") |
| 0x4D9580, 0x4D9650 | person state 33 (stranded): entry (timer 0, pose, "no entry" notice), per turn (grace 352/864/32 by 7 per 8 turns, then 56 life per 8 turns) |
| 0x4D41F2 | translucent / hidden flags for ghosts and invisible people |
| 0x4D92B0 | "hypnosis_tick": every 8 turns counts +0xAC down, then restores the person to tribe +0xAD |
| 0x516270 | select the colour table for the next sprite draw (0x974560 = none) |
| 0x4D3386 | person state 1: counts down +0x70, then next-state by type from table 0x5A7064 byte 0 ("Idle behaviour") |
| 0x5A7064 | 9×50-byte per-type table: byte 0 state-1's next state, bytes 3+ state-5's fidget-odds (0x5A7067) |
| 0x4D60D0 | person state 8 (wildmen only): picks a "reference unit", may enter state 5 (fidget) or 6 ("Idle behaviour") |
| 0x4E32A0 | "settle and go idle": next state for a person with no group - type table +5 (17; 8 for wildmen), or 41 |
| 0x4D73E0 | person state 19: standing loop (sub-state 5), shuffle (6/7: a ±135° turn on the spot held 4-31 turns, no step), bored pose (10) every 32 turns, worship (9) ("Bored poses") |
| 0x4E0270 | shaman recruits worshippers: standing own-tribe people in her 3 x 3 cells go to state 19 sub-state 9, every 8 turns, `cap` per pass ("Worshipping the shaman") |
| 0x4D6B10 | prayer cycle of a worshipper: one arm cycle, then a 4-11 turn hold from the cosmetic generator 0x89BC72 |
| 0x4D48E0 | wildman "find a nearby tree/plant" search (radius byte 12, scenery-type flags table 0x5A79C4) - state 5 |
| 0x4D4A00 | wildman shore-destination search (12 cells, coastal-shape table 0x5AA328, rejects land/open sea) |
| 0x4D342A, 0x4D6E40 | wildman states 6 (walk to the shore destination) and 16 (idle/ambient animation there) ("Wildmen") |
| 0x4D66E0 | wildman state 6's "notice a nearby object/vehicle/enemy" check, binds into untraced state 0x22 |
| 0x4D4040 | `unit_set_object`: generic attached-prop setter, ~80 callers exe-wide; not an animation-id table |
| 0x514330 | `effect_place_wild_man`: one-shot level-placement scatter of up to 5 wildmen - the only wildman creator |
| 0x43B180-0x43BA10 | eight "give one unit an order" helpers, one kind each ("Order kinds and player commands") |
| 0x432DF0 | copies order-kind flags byte+0xA bit 0x10 ("wants formation") into person+0x76 bit 0x8 |
| 0x5018C0, 0x501AB0, 0x501C00, 0x501E90, 0x501000 | join or find-compatible/create a formation, find a compatible existing one, ring-0-3 leader pick, enlist the other marked candidates same turn, per-turn formation controller - "Formation membership: exact type match, never mixed"; joining by lowest free slot index, leader = slot 0, column close-up after a drop - "Formations, guard posts and sidestepping" |
| 0x4EE580 | commit a unit position: on a cell change, unlink from the old cell's unit chain and link at the new head (vehicle seat sync uses it, so passengers stay in cell chains) - "Formation membership: exact type match, never mixed" |
| 0x402E30 | person default state from the per-type table 0x5A7064 (wildman 8, brave..shaman 10, angel 28; shaman 0x27 under flag 0x89D17C bit 0x2) |
| 0x443B40 | ring a tribe's buildings of one type with a kind-0x1E "alarm" order (process_tribe_cmd's one order-related case) |
| 0x4BC500, 0x4BC660 | volcano fireball (shot 8/7 small, 8/8 big) init and per-turn (state 7): shared flight, size-specific trail/landing effects ("Volcano fireballs") |
| 0x4BE330 | `set_texture_landscape_main`: per-quad blend/altitude-colour and bigfade row/brightness sampling and interpolation ("Building ashes", "Terrain land colour") |
| 0x4BDB50 | `set_cliff_palette`: builds the 64-row cliff/lava colour table at level load, never again (no animation) |
| 0x4BD760 | `alloc_mem_1` (part of): builds `DISP_SENSITIVITY` (table 0x5D45B8, 1152 signed i16, `clamp(3*index-64, 320, 1024)`) at level load ("Terrain land colour") |
| 0x4BE230 | `compute_cell_light`: map-cell `+0xD` brightness byte from the cell's own height gradient dotted against the sun vector (0x937AA8/AA/AC) plus an ambient term from `+0xE`'s low nibble, clamp 0..255; called from `level_land_processing_2` per dirty cell ("Terrain land colour") |
| 0x4BE0B0 | bulk/loop-restructured copy of `compute_cell_light`'s own formula (re-disassembled 2026-10-20: bit-for-bit the same dx/dz/÷350/ambient/clamp math, same sun-vector reads, same `+0xD` write), for a multi-cell sweep rather than a single call - not a different formula or neighbour convention |
| 0x4BDE94 | tail of a third, whole-map bulk variant of the same `+0xD` computation, run at level load (start address not reverified this session) |
| 0x401040 | `sunlight_init_default`: sets `ShadeStart`/`ShadeRange`/`Inclination` (0x937AAE/AF/B0) to the exe defaults 28/15/32, and `sunX`/`sunZ`/`sunBase` (0x937AA8/AA/AC) to the literal immediate 0x93 (147) - a flat constant, NOT derived from `ShadeStart`/`ShadeRange`/`Inclination`; live-confirmed on two levels with different on-disk `Inclination` |
| 0x401090 | near-duplicate of part of `sunlight_init_default`: resets `sunX`/`sunZ`/`sunBase` to the same flat 147 without touching `ShadeStart`/`ShadeRange`/`Inclination`, then falls into `sunlight_init_2` |
| 0x401790 | `sunlight_init_2`: builds the 1024-entry object face shade tables from the sun vector and `ShadeStart`/`ShadeRange`: 0x89BC8E[code] = `ShadeStart + ShadeRange * max(0, sun . dir(code)) / 65536`, 0x89C08E[code] = the same with a light from straight below ("Object face shading") |
| 0x401350 | per-turn sun-angle tick, gated behind flag `0x895DA5 & 0x8` (live-confirmed OFF in normal play, 2026-10-20): when set and every 8th turn, increments `Inclination` and recomputes `sunX`/`sunBase` from the real sin/cos tables - the exe's actual day/night-style animation, distinct from the level's static sunlight block |
| 0x401920 | unconditionally forces `Inclination` to 0x40 (64, overwriting the level's value) and `sunX`/`sunBase` (0x937AA8/AC) from two FIXED scalar memory cells (0x5DE9E8/0x5DE1E8) - not an array indexed by `Inclination` (no write to either address found in the exe's code, i.e. build-time data, not level-derived); gated behind the same `0x895DA5 & 0x8` flag as 0x401350 |
| 0x40CD00 | `calc_normal_maybe`: 10-bit normal code of a triangle, `((pitch+32)/64 & 31) * 32 + ((yaw+32)/64 & 31)` from the cross product of its edges ("Object face shading") |
| 0x4708D0, 0x471490, 0x471C40 | `object_to_polygons`, `render_object_with_faces`, `object_to_polygons_2`: per frame, write each face's word 0 = its normal code (recomputed if face word 4 bit 0, else `facs` +0x30 code[heading / 512]), shade = table 0x89BC8E[code] (0x89C08E for byte 59 bit 0 / object flag 0x2 in the second), emit its polygons ("Object face shading") |
| 0x4718C0 | `add_polygon_to_draw_3v_2`: queues a type-6 (model face) polygon by depth; applies the depth fade to the shade, stores it per vertex ("Object face shading") |
| 0x46C340 | shade to Direct3D vertex colour: below 32 grey `shade*8`, else white plus specular `colour * min(5*shade-160, 256)/256` (inlined the same in `draw_polygons`' type-6 case 0x469947 with colour 0xFDB935, but drawn with specular off) |
| 0x49D690, 0x49DA40 | Build panel button draw and per-turn update: the record's own sprite id (live +0x4F), +18 while pressed, +9 when discoverable (with the "?" 1055), centred in the 46 x 52 box; always visible, enabled only when available ("Build panel building buttons") |
| 0x4A1DD0 | widget frame: 9-slice over the box, normal / pressed (+0x18 or +0x1C held counters) / hovered (+0xC) tables; with the blend flag when not enabled, which leaves no visible frame ("Build panel building buttons") |
| 0x44C650 / 0x44CA80 | `open_panel` / builds a panel's live widgets (0x71 bytes, pool 0x68452C) from its 66-byte definitions - "Side panel" |
| 0x44B130 / 0x44AC00 | GUI input (update callbacks, hit test, hover, auto-repeat clicks) / GUI draw - "Side panel" |
| 0x4A1F50 / 0x4A1DD0 | 9-slice frame drawer (tables 0x5CA950-0x5CAE78) / frame picker: pressed, hovered, normal - "Side panel" |
| 0x49E800 / 0x4C3110 / 0x4C31E0 | spell tile update / spell tile state 0/1/3/4 / discoverable test (mask 0x96AA82) - "Side panel" |
| 0x49DAF0 | spell tiles draw: grey frame set when not learned (0x49DDAA), glyph dark/faded/bright from spell table +0x10/+0x12/+0x14, pips - "Side panel" |
| 0x49E7D0 / 0x49D5F0 / 0x49DA20 | hover callbacks: spell (0x5CAE78), tribe colour button (0x5CAE80), build button (0x5CAE74) |
| 0x4A1170 / 0x4A0800 / 0x4A0510 | followers row update / "all" cell (total + housing bar) / type cell; counts tribe +0xA27, Commandee +0xA39 |
| 0x4A1A30 / 0x4A1680 | Commandee toggle draw / click (tribe +0x93D bit 0x80); 24-cell filter 0x4518C0 |
| 0x49D540 | colour button click: Shift/Alt in multiplayer queues the alliance toggle (tribe_cmd 0x49, mask 0x9608B6) |
| 0x44D470 / 0x44A2F0 | tooltip timer and format / tooltip text draw at pointer + (8, 20) |
| 0x44D2A0 | world tooltip(cell, mode): delay, text, pointer + (8,20) |
| 0x4AF340 | per-frame world tooltip chooser; placement refusal as mode 7 |
| 0x49A060 | placement refusal "show now" flag |
| 0x4206E0 / 0x420100 / 0x4202D0 / 0x41FCE0 | minimap base image / wrap round the focus / dots / rotated 5/6 quad - "Minimap" |
| 0x523560 | minimap view marker: circle and north needle |
| 0x451150 / 0x418890 | minimap left click (camera jump, ui command 0x4D) / right click and Enter: planet view toggle |
| 0x41CEE0 / 0x41D730 / 0x41E5B0 | `draw_globe` / `draw_persons_and_buildings_globe` (fills 10 buckets) / bucket draw - "Planet view" |
| 0x42DAE0 / 0x42DE90 / 0x42EA10 / 0x42EDB0 | globe projection / its inverse / sphere mesh / stars |
| 0x418950 / 0x417470 | planet view transition states 0xB-0x10 (0x89CE36) / its frame count N |
| 0x41F680 / 0x41F160 / 0x41EFB0 / 0x41F370 | globe person shapes / own tower disc / enemy tower disc / circle outline |
| 0x4F1280 / 0x4F1370 | `can_show_unit_icon` (globe visibility) / inside own tower discs or settlement |
| 0x4BEE20 / 0x4BF1B0 | globe texture cell (8x8 texels) / fog variant through the fade table |
| 0x40AB50, 0x40ABC0 | can the player tribe build this type (1-3 from its three building masks; camp fire also needs a game flag), else 4 if discoverable ("Build panel building buttons") |
| 0x512A00, 0x512A60 | lava flow (effect 34/state 33) init and per-turn: downhill spread, then fade, then ash ("Volcano lava flow") |
| 0x5134C0, 0x513570 | lava square (state 38) init and per-turn: a static, decaying hot cell |
| 0x44DDF0 | `land_level_processing_1`: queues a cell after a height change, flushes to 0x44DF40 at 0x400 queued |
| 0x44DF40 | `level_land_processing_2`: per cell, recomputes blend (+0xA), the downhill-direction nibble (+0xE) and, via `compute_cell_light` 0x4BE230, the light byte (+0xD) |
| 0x44F2F0 | notify_area(mode bitmask, cell, radius, tribe): bit 0 ground-moved, bit 1 set-on-fire (shaman exempt) |
| 0x5121C0 | `effect_aod_init`: spell cast lands (sound 0xAC), itself invisible - "Angel of Death mechanics" |
| 0x512240 | `effect_aod` (per turn, class-7 type 0x13, effect state 20): spawns the falling meteor, then `create_aod` once it's gone - "Angel of Death mechanics" |
| 0x50A3E2, 0x514F60 | the meteor (type 0x48, effect state 59), init/per turn: invisible, trails 36 "orbiter" spark sprites, spawns the ground shockwave on impact - "Angel of Death mechanics" |
| 0x514970, 0x5149F0 | "ground shockwave" (type 0x45, effect state 56), init/per turn: a real expanding-then-subsiding terrain-height ring, no sprite - "Angel of Death mechanics" |
| 0x514C90 / 0x514D00 | AoD spark init / per turn (globe around the meteor, scatter once it is gone) - "Opening cast: the spark globe" |
| 0x450610 | "reveal(mode, cell)": marks map cells explored (flag 0x8): whole map, disc 5, disc 14 or one cell - "Fog of war" |
| 0x443910 | fog-of-war apply: `level_flags` bit 0x2 (requested) -> bit 0x4 (active) - "Fog of war" |
| 0x4E69C0 | "unexplored ahead": own cell or one of the 4 cells ahead along the heading is unexplored - "Fog of war" |
| 0x50A4B1, 0x50AE80 | effect 81 "reveal fog area" (type 0x51, effect state 66): init, reveal a 3x3 block of disc-5s and delete - "Fog of war" |
| 0x49A2F0, 0x49A3F0, 0x49A5D0 | ring iterator over `MWSEARCH.DAT` (start, next cell, end): rings of cells by distance - "Fog of war" |
| 0x44EE50 | building-placement check of one footprint cell (unexplored -> text 590) - "Fog of war" |
| 0x494F50 | registers a newly explored tree/wood pile with the tribes' wood-search records - "Fog of war" |
| 0x4DD700 | `create_aod`: spawns the type-8 angel, runs its hunting AI (person state 28) once synchronously - "Angel of Death mechanics" |
| 0x4DB980 | person state 28, the angel's entire hunting/combat/grab AI (huge, outer `+0x2D` dispatch mostly unopened) - "Angel of Death mechanics" |
| 0x4DB5E0 | `aod_area_panic`: the angel's own nearby-bystander panic (8-cell radius, person state 26), independent of its locked target |
| 0x4DDB30 | `aod_flight_physics`: speed/heading ramp, altitude clamped >= ~100 above terrain (never lands), syncs the shadow-companion object |
| 0x4DE440 | companion pose setter: snap, or step a 0-5 counter per turn through transition frames 76-78 (bank-0 114-116) before switching between the beating (0x3E) and gliding (0x45) poses - "Angel of Death flight pose, wing beat and dive" |
| 0x4E6C80 | angle stepper `(angle, target, rate)`: moves `rate` per turn the short way round, snaps when within it; the angel's pitch/bank (and other rocking animations) - "Angel of Death flight pose, wing beat and dive" "Tilt" |
| 0x4E9B70, 0x4E9BA0 | absolute heading difference (0..1024), turn direction (+1/-1 from a - b the short way round) |
| 0x4DB420 | angel look-ahead `(self, heading) -> bool`: the 5 cells (2560 units) ahead are free of buildings/doors, on the route bitmap, without vehicles - picks the carry curve or the blocked stop ("Carry turn") |
| 0x4D80E0 | person into/out of a building; for a guard tower places it on the tower's platform slot and stores the slot height in person `+0x1C` |
| person `+0x1C` | standing height above the ground on a building (tower platform, 70/116 at boat/balloon huts), 0 in the open; added to the height a firewarrior throws from and the angel dives to |
| 0x40CC30 | starts a one-shot morph on a drawable: from object, to object, step count; clock reset |
| 0x40C9F0 | `animate_3d_morph`: per drawn frame, overwrites a morphing base object's points with the interpolation of its current cycle segment, or of the active one-shot morph |
| 0x40CC60 | point interpolation `base.p = from.p + (to.p - from.p) × t / n` over the base object's points, integer |
| 0x40CE30 | `process_morph0`: after loading `morph0-N.dat`, rebuilds every record's segment table from its key frame list and step counts, marks the base object (flag 0x80, byte 7 = record) |
| 0x40CB90, 0x40CBB0, 0x40CBD0, 0x40CBF0, 0x40CC10 | morph control bits on a drawable: hold at a frame, play to a frame, end a one-shot (hold its target), release a hold, "is held" |
| 0x4EE770, 0x4EE7B0 | per drawn frame (from `draw_main`), every drawable's animation clock: sprite frames, `aniob` frame lists, or the morph cycle/one-shot clock (+4 per frame) |
| 0x40C670, 0x40C790 | `load_objs_1` (a level's bank 0 is loaded as bank 2) and the loader reading `aniob0-N.dat`/`morph0-N.dat` with the bank |
| 0x44E860 | terrain height plus the top of the building or tree on that cell: the angel's normal flight floor |
| 0x479840 | class-7 type 0x5b ("statue to AoD") init: self-deletes when the multiplayer-game flag (0x89C661 bit 0x8) is set, else effect state 76 (0x4C), sub-state 0 - "The statue angel and its squadron (effect 91)" (corrects "cheat mode") |
| 0x4DCCBE | person state 28 raw 11 (climb-out, Ghidra `caseD_a`): height = ground + 600, hold, rise 8 then 4 a turn while the statue effect says, 18-turn cruise, then raw 12; entered only from the statue effect |
| 0x4DCE7D | person state 28 raw 12 (squadron launch, Ghidra `caseD_b`): leader slot 1, `create_aod` slots 2-5 in two pairs sliding 116 a turn sideways, 16/8/8/16/8/8/16-turn phases, then raw 4 (hunt) |
| 0x4DD2C5 | person state 28 raw 17 (escort release): waits slot × 16 turns, random heading, raw 4 |
| 0x4D2E3B | person state 28 enter hook (`switchD_004d290b caseD_1c`): outer sub-state 0, kills +0xB2 = 0, duration +0x97 = `AOD_DURATION`; every type-8 alloc reaches it |
| 0x4FBAB3 | trigger fire loop (in 0x4FB270): per target, alloc_unit + 0x4EDE10 copy (new keeps id, links, position, class_counter, state), tribe = driving tribe with `CreatePlayerOwned`, first tick run at once (0x4ED700) |
| 0x4E0760, 0x4E05E0 | person state 40, "grabbed by an Angel of Death" (per turn, ENTER case): hold loop until release, then delete (ghost) or generic death (state 31, shaman-specific pose table); ENTER case evicts a housed victim but sets no carried pose - "Angel of Death mechanics" |
| 0x4E0830 | `aod_vs_aod_damage`: pure health-proportional mutual damage + 800-unit knockback when the angel's locked target is itself an angel, no movement/pose code - "Angel of Death mechanics" |
| 0x4E0A30 | `aod_release_throw`: adds 400 to the victim's velocity along the ANGEL's facing, vertical 138, sets the blown flag; takes the victim's life, counts the kill; the caller arms the release; no cost to the angel |
| 0x4E94F0 | adds a distance along a heading to a 2D vector (x, z): a velocity kick or a point offset - the angel's throw and knockbacks |
| 0x466630 | does the cell's object chain hold a building whose type has flag bit 0 (`0x5A794D`)? gated by `0x89BC82`; picks the angel's flight-mode-1/5 target speed (48 / 8) |
| 0x5D5DE8 | default keymap: 188 records of 12 bytes (key, command dword, event byte, modifier byte, flags, condition) |
| 0x489300 | builds the keymap's per-key lists from that table (256 heads plus a held-key list) |
| 0x489470 | keymap lookup `(key, modifiers, press/release)`, first matching binding's command |
| 0x4A9D90 | keyboard event handler: modifier byte 0x98E91C, key-state arrays, chat / message-box / keymap routing |
| 0x4AA1C0 | mouse-button event handler: buttons as keys 0xF0/0xF1/0xF2, then the keymap |
| 0x4AEE40 | opens the chat line (panel 6) |
| 0x49EB50 | chat recipient toggle click |
| 0x47AE00 | right-click query: resolves the hovered thing or cell and shows its query |
| 0x4ACBAD | place the held plan (`ui_cmd 0x77`, `0x78` keeps holding it) |
| 0x4A0F00 | followers panel type/shaman icon click: Shift / Ctrl / plain into `0x450F30` |
| 0x4A1090 | followers panel "all" icon click |
| 0x450F30 | queues the follower-pick command (6 variants) with the camera's cell |
| 0x451720 | best not-yet-selected follower of a type, nearest the camera, by activity group |
| 0x4513E0 | Followers page row of a person (1 selected-row, 2 idle, 3 housed, 4 busy, 5 vehicle, 0 none) - "Followers page" |
| 0x4518C0 | nearest follower of a type in a Followers page row (row 1: a selected one), Commandee range |
| 0x4A0200 / 0x4A0E70 / 0x4A1580 | Followers page draws: icon column with row total / type cell / vehicle cell (shared cell drawer 0x4A0BF0) |
| 0x4A11E0 / 0x4A14E0 | Followers page updates: type cell enabled while the type exists / vehicle row shown by tribe flag |
| 0x4A1240 / 0x4A1340 | Followers page left click (tribe commands 0x7D / 0x72 / 0x55 / 0x54 with the row) / right click camera cycle 0x4DE810 |
| 0x4A13C0 / 0x4A14B0, 0x451080 | Followers page vehicle rows: left click (tribe commands 0x81 / 0x80 / 0x7F) / right click 0x4DEB40 |

Timing globals: turn counter 0x89D188 (u32), `turns_per_sec` 0x89D161 (u8, copied from the option at 0x98F712),
`next_turn_time` 0x5CD92C, `step_ms` 0x5CD930 (83 in the exe image), `extra_turns` 0x895DAC (i8). Under Wine the
exe is mapped at its image base 0x400000, so these addresses can be read as they are.

### Multiplayer [exe]
Messages and their handlers: `pop3-rev/docs/network/udp-game-messages.md`.

| address | role |
|---|---|
| 0x43E480 | the per-turn gate: collects or waits for the turn's commands - "Turn exchange" |
| 0x414610 | host: merges the clients' queued commands into the turn |
| 0x4148A0 / 0x414A20 | client: stores a received bundle / takes a turn from the pending list, asks for a missing one |
| 0x414F20 | compares the players' sync bytes - "Sync check and recovery" |
| 0x442F40 / 0x442E10 / 0x443260 | checkpoint: save tentative / confirm / reload |
| 0x494930 / 0x462D70 | save fix-ups: wood-search pointers to numbers and back / tribes' function pointers set again |
| 0x486240 | multiplayer setup: every tribe's masks, fog, lives from the lobby options |
| 0x40EC80 / 0x4C3A00 | lobby: what is shown each frame, session states / level list for the player count - "The lobby screen" |
| 0x40F7C0 / 0x410730 | lobby Start / click in the player table |
| 0x486C10 / 0x486B70 | connection-lost dialog: opens / its two buttons |
| 0x516EB0 | game start: allies the players who chose the same side |

### Front end, Encyclopaedia and messages [exe]
Record layouts and every function: `pop3-rev/docs/frontend-navigation.md`, `frontend-rendering.md`,
`encyclopedia.md`, `messages.md` and `functions.tsv` (feature_area `frontend`). Entry points:

| Address | Function |
|---|---|
| 0x457A60 | `process_fenew`: the front-end mode (mode 7) frame |
| 0x5D9C98 | page table (22 x 32 bytes), current page 0x749CD8 |
| 0x45AE30 / 0x45A500 / 0x45B6E0 | page input (mouse), key handler, page draw |
| 0x458060 | "open_pause_menu" (Esc in a level, page 16) |
| 0x4FDBB0 / 0x4FDBC0 | pause text fade reset (from open_pause_menu) / main menu text pass (in-game: 0.5 s sine fade-in) |
| 0x45DB60 / 0x45E730 / 0x45EA00 | Encyclopaedia toggle / frame / click |
| 0x49D150 | "?" query button click |
| 0x430BD0 / 0x431C40 | "create_message" / "message_icons_physics" |
| 0x4AF440 / 0x4AF780 / 0x525650 | "open_message_dialog" / its click / its draw |
| 0x432160 | records a freed battle alert's place (200/800 turns) |
| 0x4F0E00 | tower alert upkeep: 96-turn countdown, ends when the held unit dies or fights |
| 0x5AE310 | `MESSAGE_TEXT`: 156 u16 language text ids, indexed by the `CREATE_MSG_*` / `OPEN_DIALOG` operand |
| 0x48EA80 / 0x48EAB0 / 0x48EAE0 | script narrative / objective / information message (create + set text) |
| 0x491040 | `CREATE_MSG_INFORMATION_ZOOM` handler (zoom target, timeout 3000, flags) |
| 0x48E6F1 | `AUTO_MESSAGES` (case 0xC2): OFF sets 0x89C669 bit 0x1000000, ON clears it; read as 0x89C66C bit 0 |
| 0x49F9C0 | "draw_message_icon": small-button frame + the kind's picture (record +0xD mode, +0x11/+0x13 sprite) |
| 0x459940 | `load_fe`: background set N (table 0x5D71F0: image, palette, fade, ghost) - menus.md "Files and widget placement" |
| 0x4FD7C0 | `init_font_array`: the 12 front-end fonts by code page (table 0x5D5B08, 48-byte records) |
| 0x459B70 | "fe_load_logo": `felgsp<l>` / `felgsd<l>` by language (table 0x5D72C0, map 0x459CCC), top-left (W/2 - w/2, 60 - h/2) |
| 0x459D60 / 0x459E70 | "fe_draw_through_fade" / "fe_draw_through_ghost": PSFB blits, sign-extended source byte |
| 0x459420 / 0x459580 | "fe_box_size" / box draw: whole-tile 9-slice of `feboxes` tiles 0-10 |
| 0x4FE730 | `fe_place_text`: fraction, anchor and justify placement, then `fe_queue_text` 0x4FE4B0 (state font) |
| 0x4C3290 / 0x4C4840 | main-menu on-enter layout (rows 139 + 30k) / options per-frame restack (140 + 30 per shown control) |

### Campaign progress and settings files [exe]
| Address | Function / data |
|---|---|
| 0x5A9A60 | settings list: 59 x 20 bytes (target address, bit mask, default, last value, size i16, kind i8, flags) |
| 0x49A940 / 0x49A9D0 / 0x49AD20 | `clear_config` / `load_config00` / `write_config00` |
| 0x89A3A9 | campaign header in memory (5016 bytes); level records at 0x89A401 + slot x 0xA4, flags at +8 |
| 0x89B739 / 0x89B73F | header dword "advisor shown" bits (offset 5008) / current level slot (offset 5014) |
| 0x426B60 | `write_level_hdr_savegame`: campaign reset (New Game), writes slot 0 |
| 0x426D70 | in-level save: sets SAVED / REACHED (and WON if set) in the result buffer, writes the level |
| 0x4270B0 | `write_savgam_hdr(header, slot)` |
| 0x427730 | `load_savegame`: reads a slot's header, writes it over slot 0 |
| 0x4858F0 | campaign start (from the star map): sets the current level and slot, writes slot 0 |
| 0x485DF0 / 0x485E40 | level number -> slot (via the 30-entry level table 0x89A059, stride 0x18) / slot WON test |
| 0x485E60 / 0x486160 / 0x4860C0 | load a slot's record into the result buffer 0x9606FE.. / fill it from the level just played / commit it to the slot's record |
| 0x41903E | level won: WON into the result buffer (0x9608B2), committed to slot (level - 1) |
| 0x4C34B7 | New Game: REACHED on slot 0 |
| 0x47E530 / 0x47E660 | star map level strip (`plspanel.spr`): click / draw; shown when flags & (WON or REACHED) |
| 0x4B1E10 | tutorial setup: option bit `0x895DA8` 0x400000 ("tutorial offered"), tutorial flag `0x89C665` 0x4000000, level 0x4F |
| 0x4C5A40 / 0x4583E0 | menu "Tutorial" / pause "Restart Level" (the tutorial restarts through 0x4B1E10) |
| 0x486350 | loads `levels/levlspc2.dat` (924 bytes) into 0x89A00D: slot table 0x89A059 (30 x 0x18), special level 0x89A315 = 54 |
| 0x486450 | load_objective_dat (objectiv.dat, 48 x 16 B, at 0x89917B) - "Campaign bonus objectives" |
| 0x4E5030 | bonus-objective test, 8 kinds |

### Unit record [ghidra]
- `unit_struct`, 0xB3 bytes. Pool of 2000 (`unit_array` 0x8E0428), two free lists split at index 640
  (`alloc_unit`, `move_unit_to_free_list`).
- Fight links: controller id +0x9D (pre-fight or fight), state saved on entering one +0x7D, fight opponent +0x72.
- Fields: `unit_class` +0x2A, `unit_type` +0x2B, `state` +0x2C, `state_2` +0x2D, `tribe_index` +0x2F, `unit_obj`
  (model or sprite) +0x33, `pos` +0x3D, last attacker's tribe +0xB0.
- `pos` (6 bytes, confirmed from the person physics step, 0x4E6D00/0x4e6d1d-0x4e6d7b): `x` (i16, low word of the
  dword at +0x3D), `z` (i16, high word of that same dword, i.e. +0x3F), `height`/altitude (i16, +0x41) - the same
  x/z-packed-plus-height convention as the tribe's reincarnation site (+0x911/+0x915). Confirmed live (a blown
  unit's `height` moves by exactly its `vel.y` each turn, `x`/`z` by `vel.x`/`vel.z`). Six bytes follow (+0x43 to
  +0x48, before velocity starts at +0x49) that live-tracked the same values as velocity in one trial - not a
  separately confirmed field, open.
- Training building fields: occupants +0x86 (6 × u16 unit ids, the type's +0x20 used), training cost +0x96 (u16),
  stored mana +0x98 (u16), training on +0x9C bit 0x80, next training building in the distribution list +0xA0.
- Queue fields (buildings with type flag 0x800): queue head id +0xA2, inside count +0xA6, admission gate +0xAB
  (turns), first freed rank +0xAC, entering count +0xAD and its reset timer +0xAE, queue changed +0x9C bit
  0x2000, entering jam +0x14 bit 0x40. Person: next in queue +0x85, ripple countdown +0xA9, rank +0xAA, listed
  +0x14 bit 0x20, target building +0x89.
- Wood fields: a person's state timer +0x70 and carried wood +0x78, a tree's wood left +0x84, a shape's wood +0x96,
  and +0xA4 for the building types that hold wood. The gather handler switches on a byte read as +0xA8, but that field stays 0 while
  chopping (measured), so the offset is unconfirmed.
- Hut fields: `grow` +0xA0, `breed` +0xA4 (the same offset as wood in other building types), people inside +0xA6,
  "brave ready" flag bit 14 of the word at +0x9C. `class_counter` +0x2E gives each unit its 4- or 16-turn phase:
  +1 per turn for every unit whose state is not 0, just before its handler (0x4EC8B3).
- Trigger fields (from the level record, 0x485D00): `TriggerType` +0x68, `CellRadius` +0x69, `RandomValue` +0x6A,
  `NumOccurences` +0x6B, `StartInactive` +0x70, `ThingIdxs` +0x72 (10 × u16), `TriggerCount` +0x8E,
  `InactiveTime` +0x94, `PrayTime` +0x9A (i32). Run time: prayers per tribe +0x86 (4 × u16), `gauge` +0x96 (i32),
  leading tribe +0xA0, flags +0x6D, contest countdown +0x6F.
- Effect state (+0x2C) per component, for the per-turn table: simple blast 1, smoke 3, burn cell 6, ghost army
  13, invisibility 14, earthquake 15, volcano 16, hypnotism 17, lightning bolt 18, swamp 19, angel of death 20,
  whirlwind 21, insect plague 22, firestorm 23, erosion 24, land bridge 25, lightning 30, flatten 31, lava flow
  33, lava square 38, convert wild 60, shield 68, armageddon 71, bloodlust 72, teleport 73 (33/38 now confirmed,
  not just matched by guess - "Volcano lava flow"); state 51 (effect type 0x40) exists and is spawned by both
  the volcano controller and lava flow's own spread, but is otherwise unnamed - open.
- Person statuses: invisible +0x10 bit 0x1000 (timer +0xA3), shield +0x14 bit 0x8000 (timer +0xA5), bloodlust
  +0x14 bit 0x80000 (timer +0xB1), hypnotised +0x10 bit 0x4000 (timer +0xAC, original tribe +0xAD; the code behind
  this status - setter 0x50EB00, per-tick countdown/revert 0x4D92B0 - was found this session, see "Per spell" 7 and
  "Preacher conversion"'s resolved contradiction), ghost +0x10 bit 0x800 (this same bit also explains three
  previously-separate "mystery exemption flag" sightings elsewhere - preacher_strike_scan, 0x4D4B50, 0x4D83B0 - see
  "Preacher conversion"), low health +0x14 bit 0x1000; the timers count down every 8 turns. On fire: +0xC bit 0x8 leads to
  state 31. Life +0x6E, maximum life +0x6C. Drawing: translucent +0x36 bit 0x40, hidden +0x35 bit 0x10,
  selected +0x7A bit 0x80.
- A spy's own disguise byte, +0xB2 (type 5 only - the same offset means a firewarrior's reload countdown or the
  Angel of Death's own kill counter on other types, never a shared convention): top 2 bits the apparent/disguise
  tribe, bottom 6 bits a transition countdown armed to `SPY_DISGUISE_DELAY` - "Spy disguise and infiltration".
- Movement: profile index +0x30 (into 0x5A7B90), walk speed +0x5F, heading +0x5D, velocity +0x49 (x),
  +0x4B (vertical), +0x4D (z).
- Per-cell index `unit_land_array` (the original "mapwho"), filled by `insert_unit_into_land_tile`.
- Global lists: `wild_units`, `fight_units`, `pre_fight_units`, `guard_control_units`, `boat_units`,
  `airship_units`, `trigger_units`, `head_units`, `swamp_effect_units`.
- Each class has `init_unit_type_N`, `init_unit_class_N` and a per-turn `unit_processing_class_N_*`.
- Full catalogs of each class's own `+0x2C` per-turn state (number, name, status, handler, role) are kept
  separately, one file per class, not duplicated here: `pop3-rev/docs/person_states.tsv` (class 1, states like 3
  "death" or 23 "the conversion roll"), `pop3-rev/docs/effect_states.csv` (class 7, states like 21 "whirlwind" or
  38 "lava square"), `pop3-rev/docs/controller_states.csv` (class 10, states like 12 "post-death spirit" or 18
  "sinking-building animation"). **These are three SEPARATE numbering spaces** - the same number means something
  different in each class (e.g. person state 24 is Whirlwind's own lift state, while effect state 24 is erosion,
  and controller states only go up to 18) - always say which class a bare "state N" refers to.

| Class | Kind | Class | Kind |
|---|---|---|---|
| 1 | person | 7 | effect (~93 types) |
| 2 | building | 8 | shot |
| 3 | creature | 9 | shape (building plan) |
| 4 | vehicle | 10 | internal (controllers) |
| 5 | scenery | 11 | spell (21 types) |
| 6 | general (lights, triggers, discoveries) | | |

Person types: 1 wild, 2 brave, 3 warrior, 4 preacher, 5 spy, 6 firewarrior, 7 shaman, 8 angel of death. Types per
class are in `pop3-rev/docs/unit_types`.

### Commands [ghidra]
`set_tribe_command`, `tribe_commands`, `process_tribe_cmd`: a 15-byte `cmd_pop` record (opcode, two args), run with
`mld_turn` (MLDPlay network turn) and the global `pseudo_random`.

### Tribe record [ghidra][exe]
4 tribes at `tribes_array` 0x89D1C8, 0xC65 bytes each. The player's tribe index is at 0x89C6F0.

| Offset | Meaning |
|---|---|
| +0x00 .. +0x23 | camera rotation matrix (the active player's own tribe only - "Camera flyby state (tribe_struct)") |
| +0x24 | camera focus position (x low half, z high half) - direction confirmed by a live joint fit AND by the manual-pan code itself ("Manual camera pan/rotate"); exact scale/offset still not pinned down |
| +0x28, +0x2c, +0x30, +0x34 | candidate camera path fields (pitch, distance, interpolation progress) - see "Camera flyby state (tribe_struct)", none of their exact scale/offset confirmed |
| +0x32 | camera yaw, confirmed (2048-unit circle) - read/written directly by the manual mouse-drag rotate function, see "Manual camera pan/rotate (mouse drag)" |
| +0x881 .. +0x899 | heads of the person, building, shape, formation and beacon lists |
| +0x89D | shaman |
| +0x91D | number of people (reaching 200 calls 0x499D90, probably an error or limit report) |
| +0x93D | flags; bit 3: spells are free |
| +0x94D | `bank`, clamped to `MAX_MANA` |
| +0x951 | `reservoir` |
| +0x955 | `incoming` |
| +0x959 | `needed` |
| +0x95D | `last_income` |
| +0x961 | `advisor_eta`, player tribe only: see "The mana bar (HUD)" |
| +0x969 + 4·spell | `charge[spell]`, spells 1-21 |
| +0xA27 + 2·type | number of people per person type (rebuilt each turn) |
| +0xB7D + 2·type | finished buildings (state 2) per building type, recounted every turn: huts 1-3 for the capacity, +0xB85 the drum towers |
| +0xBAF + 2·type | buildings in any state per building type, recounted every turn |
| +0x921 | base population capacity, added to the huts' (confirmed flat `6` for every tribe, written by `load_level` at 0x42B428 - not level data, not in `constant.dat`) |
| +0x941 | flags; bit 6: no breeding |
| +0xA05, +0xA07 | reservoir `delay` and `rate` |
| +0x911, +0x915 | reincarnation site position (x, z) and height |
| +0xA0D + 2·slot | the site's 8 pillar unit ids |
| +0xC1F | controller type: 2 human, 1 computer/AI (confirmed, "Preacher conversion" - gates the whole per-tribe AI tick, not just mana), others unknown |
| +0xC22 | tribe number |

Other globals: the per-tribe level header `struct_56B` (0x38 bytes per tribe at 0x96070A) holds the spells:
learned bitmask +0x00, blocked bitmask +0x10, and per spell a byte at +0x14 + spell (low nibble charges, high
nibble gifted one-shots; `set_struct_56B_array_spell_val`); the reservoir short-delay flag is bit 3
of 0x89C661, the multiplayer-game flag ("Reservoir").

### Constant table [exe]
- At 0x5AA60F, 340 records of 31 bytes: `char name[25]`, `u8 size` (1, 2 or 4), `u8 flags`, `u32 value_ptr`.
  Read by `read_levels_const`.
- Flag bit 0, percent: stored as `value * 256 / 100` (0x49C4C1). The exe defaults are already in that form
  (512 = 200 %).
- Flag bit 1 (`WALK_ALT_DIFF2` only): the value is also copied into a per-type table.
- After loading, `max(MANA_F_HOUSED, MANA_F_TRAINING, MANA_F_WORKING)` is stored at 0x5AA448.
- Per-type records the constants point into:

| Table | Base | Stride | Fields |
|---|---|---|---|
| person types | 0x5A7060 | 0x32 | `HUMAN_TRAIN_MANA_` +0x24, `CP_TRAIN_MANA_` +0x28, `MANA_F_` +0xE, `LIFE_` +0x10, `WOOD_` +0x14, `FIGHT_DAMAGE_` +0x1B, chop time (u8, not a named constant) +0x1D, `CONV_` +0x1F, tower detection radius +0x22, `SW_BLAST_DAMAGE_` +0x2C, per-type default/fallback next-state (the table elsewhere in this doc addressed as "0x5A7064") +0x4, flags +0x30 (bit 0x20: preacher/firewarrior-only conversion-target eligible, "Preacher conversion"'s `preacher_strike_scan`; bit 0x40: melee-ring eligible, `fight_pick_slot`/0x51DCC0, "Fight" - same byte, two unrelated readers), disguise-gate flags +0x31 (bit 0x4: brave/warrior/spy only, clear for preacher/firewarrior/shaman/angel/wildman - "Preacher conversion"), per-type auto-scan rhythm mask +0x2F (`class_counter` tested against this byte to gate the generic auto-attack-rhythm check, 0x4D4690 - "Preacher conversion"), default idle pose id +0x5 (read by `order_execute`'s "settle and go idle" fallback, 0x4E32A0 - "Idle behaviour") |
| building types | 0x5A7228 | 0x4C | slots +0x20 (u8), output person +0x31 (u8), `CONV_TIME_` +0x2C, `WOOD_` +0x1A, next size +0x34 (u8), growth target +0x36 (2400, not a named constant), mana factor +0x38, `MAX_POP_VALUE__HUT_` +0x3A, `HUT_SPROG_TIME` +0x3C, flags +0x48 (bit 0: trains; bit 10: breeds; bit 6: holds wood), foundation re-level rate +0x44 (2) and tolerance +0x46 (200), work-site capacity (u16, >>2 before use) +0x14 ("Idle behaviour" - `0x4D9B50`'s AI work-assignment scan) |
| scenery types | 0x5A79B0 | 0x18 | object +0x0A (12: 30), `TREE_WOOD_VALUE` +0x4, `TREE_WOOD_GROW` +0x6, `TREE_DORMANT_TIME` +0x8, flags +0x14 |
| movement profiles | 0x5A7B90 | 0x1A | speed +0x4 (`<TYPE>_SPEED`: brave profile 2, warrior 14, preacher 15, spy 16, firewarrior 17, shaman 18), velocity caps +0x8 / +0xA and +0xC / +0xE (horizontal / vertical: 192 / 512 for persons), `WALK_ALT_DIFF2` +0x10 (copied for flagged profiles), gravity +0x12 (32), ground friction +0x14 (28) / +0x16 (72), flags +0x18 |
| spells | 0x5A80D0 | 0x3E | kind +0x00 (1 normal, 2 hidden), cost (u32) +0x4, id +0x8, flags +0x1A (bit 0 castable) and +0x1B (0x40 homing), `SP_W_RANGE_` +0x1E, mode-0x20 range +0x22, shot without shaman +0x26, shot from shaman +0x27, effects +0x28..+0x2C, `SP_1_OFF_MAX_` +0x2D, mode-0x20 charges (`LSME_1_OFF_MAX_`) +0x2E, deflectable +0x2F, sound +0x30, enemy-cast alert +0x35/+0x36, `OPT_S` +0x3A |

- `LAND_BRIDGE_MAX_CHANGE`: record size 4, flags 0, value at 0x5AA518, exe default 256 (the file's is 256 too,
  spells.md "Effect constants").
- The shipped `constant.dat` wins over the exe defaults, e.g. `SPELL_BLAST` 18 000 in the exe and 10 000 in the
  file, `LIFE_BRAVE` 1400 and 1000.
- Not in the table: 0x5AA44C (default 3) is masked with the turn number like `MANA_UPDATE_FREQ` should be, so it is
  probably that constant (unverified). The `MANA_IDLE_*`/`MANA_BUSY_*` values are exe-only too.

### Sound bank decoding [exe]
| Address | Function |
|---|---|
| 0x570590 | bank source factory: picks the source class from the SDT entry flags |
| 0x571150 | builds a PCM WAVEFORMATEX from an SDT entry header |
| 0x577960 | MicroTalk source, in memory (vtable 0x5949A0) |
| 0x577C30 | MicroTalk source, streamed |
| 0x577B20 | MicroTalk pull: frames to interleaved int16 |
| 0x577AF0 | float sample to int16 clamp |
| 0x578B10 | MicroTalk open: leading stereo bit, header, channel states |
| 0x578C00 | same, streamed (refills 0x2000 bytes) |
| 0x578AB0 | per-channel state init (gain table, zeroed history) |
| 0x578900 | excitation decode (multipulse / RELP) |
| 0x578D00 | one channel's frame decode |
| 0x5798E0 | one frame for each channel, left then right |
| 0x57A2D0 | EA-XA ADPCM chunk decode for the FMV movies |
| 0x4C3340 | `start_campaign`: New Game intro movie by language, then the star map (menus.md "Intro movie") |
| 0x49CC80 | `play_fmv(file, a, b, soundtrack, volume)`: full-screen movie; `volume` unread |
| 0x579A40 | movie player setup: soundtrack pick (1-based, falls back to 1) |
| 0x57C750 | movie destination rectangle: frame size, x2 width (flag 0x40) / height (0x10, 0x20), centred (0x4, 0x8) |
| 0x57B0D8 | movie frame blit: one stretched Blt, or line by line when the height is doubled |
