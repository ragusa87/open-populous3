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

Every address in this file is a `D3DPOPTB.EXE` address. `POPTB.EXE` runs the same rules at other addresses
(`pop3-rev/docs/poptb_map.tsv`: game state shifted by −0x17A68, per-type tables by −0x7220, functions one by one),
so a live measurement may run on it with the addresses translated.

## Takeaways for the implementation
- **12 turns per second** [exe, measured]: a fixed timestep of 83 ms. Every "turns" value below converts at that
  rate. Our simulation runs at the same rate: one tick is one turn (`game_core::time`).
- **Life is rolled per person, and stranding is slow then steady** [exe, measured]: a new person's maximum and
  starting life is a roll in [3/4, 1) of its type's `LIFE_` (file values at run time); wildmen 32, fixed. A
  stranded person loses nothing for 34 s (human tribe) or 83 s (computer), then 56 life every 8 turns, still
  healing meanwhile. See "Starting and maximum life" and "Stranded".
- **A sermon converts in about 42 s, and always in ~17 s in the tutorial** [file, exe, measured]: the shipped
  constant.dat sets `PREACHEE_CONV_FREQ` 200 and `PREACHEE_CONV_CHANCE` 3 (the exe's own 500 / 5 never apply): a
  1-in-3 roll 100 turns after the listener sits, then every 200. The tutorial flag makes the first roll, after the
  full 200, always succeed. See "Preacher conversion", Numbers.
- **Lockstep is the original design** [ghidra]. Orders are queued tribe commands applied on the network turn, with
  one global pseudo-random generator. Our `Command` + `map::Lcg` model (multiplayer.md) matches it.
- **Everything is a unit** [ghidra]. People, buildings, scenery, shots, spells and invisible controllers share one
  record and one fixed pool, each class with its own per-turn handler. A spell is a unit that spawns effect units,
  and the effects do the work. Fights, formations and guard posts are controller units that people link to, not
  person states.
- **An order is a shared "command group", not a per-person copy** [exe]: selecting several units and giving one
  order makes them all point at one 10-byte record (kind, flags, target, a reference count) in a fixed array of
  800; a person just resolves and runs whichever group it currently points to. See "Command groups".
- **One turn is one interleaved pass over every unit** [exe]: commands first (a click acts on a later turn), then
  the computer AI, then fights' controllers, then every unit of every kind in creation order (newest first),
  then the tribe recount and income, the terrain recompute, and the mana distribution near the very end. See
  "Order of work inside a turn".
- **Sea is a 3 × 3 rule, not a height threshold** [exe]: a point is sea only when it and its 8 neighbours are at
  0; drawing, walking and drowning all use that same per-cell shape. See "Sea, shore and land".
- **Mana is a per-tribe pipeline run every turn** [exe]: income every 4 turns (measured; `constant.dat`'s
  `MANA_UPDATE_FREQ` never reaches the gate), then spell charging first, the surplus lost for a human tribe, a
  delayed reservoir for gifts. See "Mana rules".
- **Income is busy/idle per person**, from constants that `constant.dat` cannot change. It is not the
  `MANA_F_<PERSON>` × activity % model of huts-and-training.md. See "Impact on our specs".
- **The HUD mana bar is not `bank / MAX_MANA`** [exe]: with nothing charging it is full by construction; with a
  spell charging it shows last turn's income against an "advisor" pacing estimate for that spell, so a short bar
  means income fell behind the estimate, not that the bank is low. See "The mana bar (HUD)".
- **Chopping is a countdown, then one transfer** [exe, measured]: 20 turns next to the tree, then a whole load
  (100 wood, one of our pieces) moves at once. A wood pile takes 3 turns. See "Wood rules".
- **A hut has two independent counters** [exe]: breeding (a brave at the door, slower as the tribe grows) and
  growth (the next size, only with people inside, independent of population). See "Huts: breeding and growth".
- **Training deletes the trainee and creates a new person** [exe]: a training building (not a house) stores mana
  taken from each income (at most `cost / 32` per pass, before the spells), and when the store reaches the cost
  the trainee is replaced by a new unit of the building's kind. See "Training buildings".
- **Training buildings take up to 5 at once** [exe]: queued people (a wall-hugging queue from the door) go in
  one every 16 turns while fewer than 5 are inside, and train together for `n × cost`. See "The queue at the door".
- **Prayer gauges fill in `PrayTime / 3` seconds at full count** [exe]: one `PrayTime` unit is 4 turns, and each
  missing prayer slows the gauge sharply (`C² / (C − n + 1)²`). See "Prayer at triggers".
- **Lightning victims are thrown, then die on a clock** [exe, measured]: everyone in the target point's cell gets
  life 0 and person state 44 (carbonized one turn), the strike's own simple blast throws them 2-6 cells high and
  wide, and they die 17 turns (1.4 s) after the strike wherever they are; no drowning, no survivor. The kill,
  fire and blast follow the stored target point; the drawn bolt falls 3 cells short towards the caster on
  purpose (ground-aimed casts); the same blast throws the living around it, often to their death (falls, the
  sea), and anything thrown bounces off buildings. See "Lightning, from cast to corpse".
- **Idle braves take a new building plan by themselves** [exe, measured]: every idle brave of the tribe within
  16 cells (48 for a computer tribe) joins the first unfinished plan with room, at its next 128-turn idle check;
  six built a warrior hut in 600 turns (50 s), their wood going straight into the site's stock. See
  "Measured on level 1: a warrior hut built by 6 braves".
- **A spell is a recipe of reusable components** [exe]: the shaman fires a shot, and on arrival the spell spawns
  effects (a shockwave, fire, a status on the N nearest...) that do the work. See "Spells".
- **The Angel of Death drives itself; the player never touches it** [exe]: a meteor spawns a flying, never-landing
  creature that autonomously hunts the nearest enemy (a rival angel first, shamans included), grabs and carries
  one victim 28 turns before releasing it to die normally, and panics bystanders just by being near them - all
  through one state machine, with no player order path into it at all. See "Angel of Death mechanics".
- **The Angel of Death's wings beat by vertex morphing, and it really dives to grab** [exe]: each of its two
  textured poses (bank-0 objects 100 and 107) is drawn with its points overwritten every frame by a 12-step cycle
  through six untextured key frames (101-106, 108-113, half-way points in between), as listed in
  `objects/morph0-N.dat`; a pose change steps through key frames 114-116 over about 6 turns. 100 is the beating
  pose used while swooping in and carrying, 107 the default glide. While closing in it descends to the victim's
  height at a rate timed to arrive with it. See "Angel of Death flight pose, wing beat and dive".
- **The whirlwind is an invisible mover dragging 16 sprite segments** [exe, measured]: each turn it steps 120
  units, re-stacks its translucent gold segments 90 units apart with a fresh random wobble, passes the ground
  colour up the column one segment per turn, and lifts whatever stands under its bottom segment (people, wood
  piles, torn-off branches) onto a fixed spiral to the funnel's top. It ends by lifting off: the column leaves the
  ground and shrinks upward. See "Whirlwind mechanics".
- **The planet bend is a parabola of 0.011 × d² cells** [exe, measured], applied in camera space; heights are
  256 units per cell (1024 = 4 cells) and the camera looks down at a fixed 20°. See "Landscape projection".
- **Walking speed is per type, in world units per turn** [exe]: `<TYPE>_SPEED` plus up to 25 % at random per
  walk; a brave walks 1.6-2.0 cells per second. See "Walking speed".
- **A melee is a pre-fight, then a fight** [exe]: the attacker runs up, kicks the target away without damage,
  runs up again; then a ring fight of one against up to five, where every blow costs
  `max(32, FIGHT_DAMAGE × life / max_life)` and most blows hit both fighters. See "Combat".
- **A firewarrior throws two homing fire bolts, one hits** [exe]: 1 cell per turn, 100 to every enemy in the
  impact cell plus `SW_BLAST_DAMAGE` × a per-type % to the target, every 25-28 turns, at 9.2-17.2 cells by altitude.
  See "Firewarrior fire".
- **A disguised spy counts as its real tribe until its transition settles, only then as the disguise** [exe]: the
  spy-only "vulnerable transition" the player reported is real and mechanical, not cosmetic - one shared counter
  (armed to `SPY_DISGUISE_DELAY`, exe 63) gates both the spy's rendered colour (blinking while it runs) and every
  combat/targeting check in the game (showing the real tribe while it runs, the disguise tribe once it hits 0).
  Arson is a separate order (a firebrand thrown at a building's door, then it catches fire). The player gives it
  too: with only spies selected, clicking a complete building that is not the player's arms arson instead of the
  attack, and clicking an ignitable tree arms the second, scenery arson order (corrected 2026-12-04). The PLAYER's own disguise command is live-confirmed (2026-11-11): the
  HUD tribe-square click queues an ordinary per-tribe command that becomes order kind 16 on every selected
  unit (one turn of latency, one shared group over a multi-unit selection), which applies the disguise and
  re-arms the full transition each time. See "Spy disguise and infiltration".
- **Preaching rerolls a 1-in-`PREACHEE_CONV_CHANCE` chance every `PREACHEE_CONV_FREQ` turns** [exe, file]
  (constant.dat 3 and 200 turns / 16.7 s, the first roll after half of it; the exe's own 500 / 5 are overwritten at
  load; the tutorial flag makes the first roll, at the full interval, always succeed - "Preacher conversion"): on success the preachee is destroyed and a person of its own type, in the preacher's tribe, takes its
  place (capped by the preacher's tribe population); instant for a wildman or other "no breeding" tribe. The
  reroll's own entry trigger is now found: `preacher_strike_scan` (0x43ABF0), called from the shared handler for
  order kinds 17/31/32 - **not preacher-exclusive** (kind 31 "disguise" is issued to brave/warrior/spy, never a
  preacher), and its own per-type target table restricts valid targets to enemy preachers/firewarriors only - this
  does NOT cover the "ordinary follower" conversion seen in play, which is a different spell entirely (Hypnotism,
  "Per spell" 7); see "Preacher conversion" for the resolved history of this distinction.
- **A vehicle's life is also its abandon timer** [exe]: 5000, −1 per turn, refilled every turn while it moves or
  carries anyone; blasts (50 per turn) and bolts (100) only sink an empty, still one. A boat whose cell turns to
  land is emptied, keels over and explodes 13-24 s later. Both are 3D objects 143 / 144. See "Vehicles".
- **A group order is one shared target, not spread units** [exe]: every unit in a selected group gets the
  identical point or target id; the only thing that can space units out is the separate "formation" system,
  wired to the move order (kind 3) but not the attack order (kinds 19/21). See "Order kinds and formations".
- **"Idle" is not one state** [exe]: a person cycles a short state-1 hand-off into state 10 ("carrying out an
  order, or nothing"), which does nothing at all - no wandering, no autonomous wood-gathering was found - when
  no command group is assigned. Wildmen cycle their own idle-fidget loop (state 8 -> 5). A follower with
  nothing to do settles into a standing loop (state 17, then 19) whose bored pose (a brave scratching, a
  warrior or firewarrior doing push-ups) is a 3/64 roll every 32 turns: no idle-time threshold, ~57 s on
  average. See "Bored poses".
- **Lava flow spreads downhill, one cell at a time, for a fixed 16 s** [exe]: a per-cell precomputed downhill
  direction decides where each "mature" lava cell pushes next; it never kills outright, only sets people on
  fire (state 31) every turn a cell is hot; after growth it fades for 16 more turns, then becomes ordinary
  building-ash scorch. The direction field itself is a general terrain property (map-cell +0xE), frozen at the
  last height edit rather than read live, shared with ordinary terrain-shaping and level load, not lava-only.
  See "Volcano lava flow".
- **Wildmen seek a tree first, the shore otherwise, and respawn only below a world cap** [exe]: unable to take
  orders, they search for a nearby tree/plant, walk to it (state 5) and eat beside it for 50-99 turns with the eat
  sound back to back
  (state 15, measured on level 17) and, failing that, deliberately walk to a shore cell
  to idle there instead (states 6/16, "drinking") - confirmed from the exe's own scenery-type and coastal-shape
  tables, not a random destination. No hunger/thirst/age stat exists even so, and the only way to create a
  wildman is a one-shot level-placement routine, never a per-turn spawn. They are also immune to ordinary units'
  auto-attack (tribeless, tribe 0xFF). Idling at the shore genuinely drowns them sometimes (the shore search is
  only cell-grained, drowning is checked pixel-grained, every turn, no timer), and whatever kills a wildman, its
  death always plays the rare "climbing + spinning" spirit-rise variant everyone else only gets by drowning too -
  never the calm rising-ghost pose. See "Wildmen", "Death and the spirit rise".
- **Land colour's brightness is a precomputed per-cell byte fed by a sun vector that, live-confirmed, is a flat
  constant in normal play - not the level's sunlight block; its row is pure height + blend, no sunlight** [exe,
  measured]: `bigf0-X.dat`'s row comes from `height + 75 (+75 again if the cell isn't perfectly flat)`, clamped
  to 1022, jittered by `disp0-X.dat` noise scaled by a fixed altitude-dependent sensitivity curve (320 on
  low/flat ground, up to 1024 high up) - no per-theme constant; the column comes from a map-cell byte (+0xD)
  precomputed from each cell's own height gradient dotted against a sun vector, recomputed live on every height
  edit - but that vector is `sunX=sunZ=sunBase=147` always (`sunlight_init_default` 0x401040's hardcoded
  constant), NOT derived from the level's `ShadeStart`/`ShadeRange`/`Inclination`, confirmed live on two levels
  with different on-disk `Inclination`. See "Terrain land colour".
- **A model face is lit flat, from a world-fixed sun: 88 % to 100 % plus a warm glint up close, darker with
  distance (about 47 % to 91 % at the focus point)** [exe]: `facs` bytes 48..55 are the face's normal as a 10-bit (pitch, yaw) code for each of the 4 heading
  quarters; the code indexes a 1024-entry table `ShadeStart + ShadeRange * max(0, n . sun)` (28..42 with the
  shipped 28/15 and the fixed sun (1, 1, 1)/√3), and a shade below 32 is grey `shade * 8`, 32 and up full white
  plus an orange specular; from 12 cells in front of the camera the shade drops one step per cell. Face word 0 is
  that code at run time, not a colour. See "Object face shading".
- **Constants**: `constant.dat` overrides the exe defaults, which differ a lot. Percent constants are 8.8 fixed
  point at run time (`value * 256 / 100`), which fits our integer-only simulation.
- **The camera's pitch is fixed only at the idle zoom level - manual zoom input AND an AI-script flyby both
  animate it independently of yaw** [exe, measured]: level 1's opening flyby was measured dipping pitch to
  about 55° mid-flight before returning; live-confirmed manual zoom (`+`/`-` in normal play) swings the same
  pitch field continuously from ~-10.5° (zoomed furthest in) to ~-88.6° (the whole-planet globe view), while
  `flyby.rs` currently never varies pitch. The camera's rotation matrix itself turned out to live inside the
  active player's own tribe record, not a separate struct. See "Camera flyby state (tribe_struct)" - most of
  its candidate fields (position, distance, raw pitch, interpolation progress) are still unconfirmed, this
  investigation is ongoing.
- **The manual mouse-drag camera moves by reusing the current yaw by default** (forward along it, strafe at
  yaw-90°), separate code from the flyby and confirms the camera-yaw field as the raw yaw cell. See "Manual
  camera pan/rotate (mouse drag)" - matches our own `CameraRig::move_by`/`forward`/`right` already, no gap.
- **All three of the flyby's primary channels (`ZOOM`/`POS`/`ANGLE`) are now traced end to end** [exe], from
  the AI-script opcode down to the exact field each one writes - `POS` drives the camera-focus field
  (`world=(cell+1)*256`, map wraps), `ANGLE` drives the camera-yaw field (shortest-way, confirmed in code),
  `ZOOM` blends two named camera presets' render parameters (bend etc.), never touching actual camera
  distance - confirmed live for manual zoom too (same mechanism, camera distance never moves). What actually
  drives the "camera gets closer/farther" impression during a flyby is still unfound (none of the five
  channels write it), and `flyby.rs`'s `zoom_to_distance` needs rethinking (pitch-driven, not distance-driven)
  rather than just a scale fix - almost certainly why our flyby camera's elevation looks wrong next to the
  original. See "Camera flyby state (tribe_struct)".
- **Level 1's opening `FLYBY_START` is turn 72, exactly** [files]: read straight from the compiled
  `cpscr010.dat` script's own gating logic via `cargo run -p pop3-ai-script --example ai_script_info`,
  instead of curve-fitting camera motion - no live memory needed. See "Camera flyby state (tribe_struct)".
- **Cancelling a flyby skips to its own scripted end, it does not return the camera to where the player
  started** [exe, measured]: two independent live captures - one cancelled mid-flight, one left to finish on
  its own - settle on the same final camera orientation, confirming our `flyby.rs` design (`cancel_from` eases
  toward `final_pose`) already matches. Only the measured grace-period length (about 3 seconds) differs from
  ours (1 second). See "Flyby cancel" under "Camera flyby state (tribe_struct)".
- **Drowning splash is one 16-turn sprite** [exe, measured]: going under spawns one stationary billboard
  splash (sprites 1304-1319, its own sound) that lives exactly as long as the drowning takes, then vanishes; it
  is not repeated while sinking. See "Drowning splash".
- **The low-quality sound bank is EA MicroTalk** [exe, measured]: `soundd2low.SDT`'s compressed entries are
  standard MicroTalk frames (the public utkencode decoder applies unchanged) in a raw stream with one leading
  mono/stereo bit and a per-frame left/right alternation for stereo. See "Low-quality sound bank codec".
- **Fog of war is a permanent "explored" shroud, not line of sight** [exe]: one bit per map cell, set for good
  when one of the player's units comes within about 5 cells, never cleared during play. Unexplored cells draw
  black and hide every object on them (an enemy firewarrior there is invisible, its fireball shows once over
  explored land); explored cells show everything live. Gameplay is unchanged except: no building on unexplored
  cells, and the player's tribe ignores unexplored trees. See "Fog of war".
- **The reincarnation site builds itself during the intro** [exe, measured on level 7]: the levelling disc
  (turns 14-35) converts the starting wildmen as it reaches them, under a widening spiral of 32 sparkles; the
  stones rise 16 turns each from 256 below to ground level (last one up at turn 68), and the level's flyby may
  already be orbiting the site meanwhile. See "Reincarnation sites".
- **Convert lasts as long as it keeps converting** [exe, measured on level 17]: every 8 turns the nearest
  wildman in a 5 × 5 cell square (7 × 7 for the computer) becomes a brave and the effect's life goes back to 18
  turns; it never draws wildmen in. Its ring is 4 random sparkles a turn on a circle of radius 2.5 cells, each
  twinkling 4-7 turns. See "Convert wild".
- **A vault's icon is its own thing, not part of the building** [exe, measured on level 1]: at level load every
  permanent discovery gets a "discovery marker" showing the reward's panel glyph (hfx 1056-1083) as a fixed
  billboard 1072 units over the vault's ground, with an animated glow (hfx 1417, white core, cycling colour
  fringe) 80 below it and a ground light. Both go the turn the vault fires. See "The reward icon over a vault".
- **The panel is 100/640 of the screen wide, full height** [exe]: its boxes scale x and y apart, its pictures by
  the width on both axes, and its 9-slice frames not at all (native pixels) ("Side panel: layout, spell tiles,
  followers row, tooltips").
- **Build buttons: fixed places, sprite stored per button** [exe]: 46 x 52 boxes at x 3 / 49, y 207 + 54 x row
  (640x480); each record holds its absolute picture id, in the cursor's order, not the slot's (temple 1032,
  firewarrior 1031): no off-by-one; a disabled button (unknown or to discover) shows no frame, only parchment
  ("Build panel building buttons").
- **A granted building or spell flies to the panel** [exe]: a building's model bursts into its faces from the
  vault's screen position, rebuilds in front of the camera (19 + 23 frames), turns (31), then peels face by face
  onto its panel button; a spell's glyph flies to the screen centre at 8× and on to its button. Per drawn frame,
  not per turn; the reward lands when it arrives. See "Discovery cinematic: the reward flies to the panel".
- **A building under construction or damaged is its own mesh with faces switched per stage** [exe, measured]:
  each face's byte 59 holds a "shown" and a "shown as wood" bit for each of the 4 stages; no separate scaffold, no
  height cut. Damage puts a built building back on this drawing at its new stage. See "Drawing a building by
  stage".
- **One keymap drives every key and mouse click** [exe]: a static default table of (key or mouse button,
  press/release, modifiers, condition, command); the first matching binding wins, so one key has a priority list
  (Space: turn the held plan, skip the flyby, the status screen after a win or loss, else jump to the combat
  alert). See "Player input: the keymap and HUD clicks".
- **Scenery 9 is four different prayer places, picked by the trigger on its cell** [exe]: the stone head (a "once"
  gift), the stone totem (shaman-only trigger), the winged-death totem (type 5: shaman only, brings an Angel of Death) or a totem pole (no
  discovery gift), with their morph animations; plants 7 and 8 are single hfx sprites (2 and 3), and a tree's size
  follows its wood. See "Scenery looks: plants and prayer heads" and "Tree size on screen".
- **Hammering is the axe swing** [exe]: a building brave plays anim 11 (the chop animation) facing the site, with
  sound 0x14, one swing cycle every 16-31 turns; there is no separate hammer animation. See "The hammering pose".
- **The minimap is a flat map, the planet view a separate globe** [exe, measured]: the panel's round window shows
  the flat 128x128 map centred on the camera and turning with it, dots only (swords at fights, a north needle);
  Enter or a right click opens a full-screen north-up globe (inverse stereographic, 80-cell hemisphere) with
  icons, tower discs (alpha about 0.16) and a frictionless drag spin. See "Minimap and planet view".
- **The Followers page sorts followers by task from their state** [exe]: rows Selected / Idle / Housed / Busy,
  then boats and balloons counted per vehicle; the row comes from the person's state (an order is Busy, inside a
  hut is Housed, a guard post counts nowhere). Clicks pick in that row, nearest the camera; on the Selected row
  they deselect. See "Followers page".
- **A grey spell tile is a gift, not knowledge** [exe]: a spell held only through a totem's one-shot charges
  (not in the learned mask) gets the grey frame; red pips are gifted charges. See "Side panel: layout, spell
  tiles, followers row, tooltips".
- **The menus are one data-driven page system, and the original's look is separable** [exe, measured]: 22
  pages of 13 widget kinds, keyboard focus and mouse hover kept apart, settings applied at once; the look (palette
  fonts, highlight = a brighter font, text shadows cast by the cursor as a point light, a spark-glow cursor) is a
  layer on top. See "Front-end menus".
- **The Encyclopaedia is language texts with links** [exe]: topic N = text 983 + N, a five-tag markup, topics
  locked until their spell or building is available, opened on what is under the pointer, pauses single-player.
  See "Encyclopaedia".
- **Messages are falling icons with real physics, and a dialog that stops the game** [exe, measured]: 32 slots,
  7 kinds, `SET_MSG_*` flags; icons fall under gravity (1365/65536 of the screen per frame²), bounce at 100, 64 or
  32 /256 and stack from the bottom; the dialog (OK / OK+Delete / OK+Save+Exit) skips game turns while open. See
  "Messages: icons and the message dialog".
- **Campaign progress is in the slot-0 save header, not in the settings file** [exe, checked on saves]:
  `CONFIG00.DAT` is 59 options only; `SAVGAM00.HDR` has one record per level with WON / REACHED bits, and loading
  any save copies its header over slot 0, replacing the progress. The tutorial is one level, `levl2079`, outside
  the campaign records. See "Campaign progress and the settings file" and "The tutorial level".
- **A human cast costs a charge, never mana; surplus mana is lost, not banked** [exe]: the share is split in
  spell id order, the remainder lost unless a spell fills; a human tribe's bank stays 0. See "Mana distribution and
  cast cost".
- **Walk-in versus prayer triggers is decided by `PrayTime`, and `NumOccurences` 0 is unlimited** [exe]: type 1
  counts turns, type 2 waits 96 turns after a tribe's elimination; `InactiveTime` lengthens later prayers. See
  "Level triggers: walk-in, timed, tribe gone, firing and re-arming".
- **Only Firestorm's blast panics; a burning person re-rolls its heading every 8 turns and dies in ~32 turns**
  [exe]. See "Blast panic flag and burning people".
- **Pushes add up, an order survives a fling, and slopes over 384 per triangle are slides** [exe]. See "Knockback
  and landing" and "Walkable slope".
- **Invisible enemies and wildmen cannot be ordered attacked; a gather order holds a cell, not a tree** [exe]. See
  "Order validation: invisible enemies, wildmen, empty trees".
- **Level names come from a switch table, and "level 54" is not a map** [exe]. See "Level header tribes, level 54
  and level names".
- **The shaman returns 467 turns (39 s) after death, whatever the mana or population** [exe, measured]. See
  "Shaman reincarnation timing".
- **Footprints keep a one-cell gap and every building rotates in 4 world facings** [exe]. See "Building placement:
  spacing, facing, footprints, styles, add-ons".
- **Vehicle huts build from crew wood trips (600/1000), and a shaman casts anything but Land Bridge from a
  vehicle** [exe]. See "Vehicle huts: crew and wood trips".
- **AI attribute files are wiped at load: unset attributes are 0** [exe]. See "AI script opcodes: buckets,
  NAV_CHECK, one-shots, head triggers, flyby end".
- **Hidden spells never count from a single-player header; Bloodlust only from level 16's discoveries** [exe]. See
  "Spell grants: vaults, Bloodlust, hidden spells".
- **The tower alert is enemies in tower coverage (sound 0x23); the "dismiss" key shows group numbers** [exe]. See
  "Alerts, group numbers and tower coverage".
- **Campaign REACHED is set when leaving a won level, with branch rules for 16-21** [exe]. See "Campaign progress
  and the tutorial flag".
- **The Angel of Death kills by draining its victim, fights rivals by trading whole lives, and never dies
  mid-carry** [exe]. See "Angel of Death: end, kills, rivals, buildings and flight constants".
- **Formations are 11-unit grid/wedge blocks that march straight; the "patrol points" are placement queues** [exe].
  See "Formations, guard posts and sidestepping".
- **A formation is always exactly one person type - brave, warrior, preacher, ... - never mixed; a "mixed" one is
  several same-type formations marching to the same spot at once** [exe]. See "Formation membership: exact type
  match, never mixed".
- **A sermon strikes everyone in 3 × 3 (5 × 5 from a building) and converts at the candidate's spot** [exe]. See
  "Sermon and wildmen timings".
- **Wildmen respawn only below a world-population cap; rising heads burn nearby trees** [exe, measured]. See
  "Wildman respawn and hut-growth wood" and "Worship: totem re-arm, head damage, gift effects, cinematic, prison".
- **The camp fire is the Guard Post** [exe]: an enemy-invisible marker followers circle, burning out after 3000
  turns unless guarded; groups move to the next post only when the cell becomes unusable. See "Guard posts (the
  camp fire)" and "Vault order, guard-post groups and the multiplayer flag".
- **Order kind 33 is the shaman's vault order, not a preach order** [exe]. See "Vault order, guard-post groups
  and the multiplayer flag".
- **Computer training runs at income speed and is refunded** [exe]: half its income per hut, capped at cost/32
  per income turn, the mana returned on completion. See "Training speed and shaman stationing".
- **Shadows, footprints, fog edges, the sky and the sea scroll are all decoded** [exe, measured]. See "Terrain
  shading, footprints, sky and water scroll".
- **Poses and cursors** [exe]: stranded is plain idle, drowning the panic run, invisibility also ends in a fight;
  cursor badges and the gold arrow are mapped. See "Poses, invisibility, cursors and spell art".

- **A blast pushes enemies every tick and friends once, and repeats the first cell of each ring** [exe, measured]:
  only people near the centre fly; own people 1.25 cells out just slide. See "Blast push and flight", "Who is
  pushed, how often, and the launch".

- **A third party waits beside a pre-fight, and a thrown carrier drops its wood as piles** [exe]: no challenge
  escalation; no push immunity. See "Pre-fight waits, settling and juggling".
- **Builders gather, then level a point until it is flat; a plan has 7 conditions** [exe]. See "Flattening jobs,
  levelling and plans".
- **A burning building lights up to 6 fires; a flooded one sinks, leans and slides for 80 turns** [exe]. See
  "Burning, flooding, attacks and moving ground".
- **Every alpha effect uses the level's al0 table; the gold seen in the rig is a fallback** [exe, measured]. See
  "Alpha tables and colour classes".
- **Camera zoom is a blend of VCONFIG0.DAT presets, including the pitch** [exe]. See "Flyby zoom presets
  (VCONFIG0.DAT)".
## Turns and timing [exe]
```text
step_ms = 1000 / turns_per_sec                    # 1000 / 12 = 83 (integer)
loop:
    if GetTickCount() > next_turn_time:
        repeat 1 + extra_turns times: run one game turn (turn += 1)
        next_turn_time += step_ms                 # at most 4 catch-up steps per frame
    render
```
- `turns_per_sec` is 12 in a normal game. It is copied from a saved option, and one code path forces 14 for a
  while (not traced).
- `extra_turns` is 0 in a normal game. It is clamped to 0..4, or 0..32 with a flag set: probably a fast-forward or
  cheat (unverified).
- Measured under Wine by reading the turn counter from `/proc/<pid>/mem` once a second: +12 per second in a level,
  `turns_per_sec` 12, `extra_turns` 0. Before the level ran normally (loading, intro), the counter moved 1-3 per
  second.
- A turn is therefore 1/12 s. 16 turns (one mana income) is 1.33 s, and 1000 turns is 83 s.

## Order of work inside a turn [exe]
One main-loop step (`main_loop_outer`) handles the tribe commands, then runs the turn itself (`main_loop_inner`)
once (or `1 + extra_turns` times, "Turns and timing"). Everything runs in this order:
```text
step:
  1. pop each tribe's queued command into its active slot (the local player's from its ring buffer,
     a computer tribe's from its scripted record); no turn due -> stop
  2. run every tribe's active command (process_tribes_cmd, all game modes)
  3. stage the local player's newest UI command and push it onto the ring buffer, clear the staging
     -> a click made now is run at step 2 of a later step, never in the turn it was made
  4. repeat 1 + extra_turns times:
       computer tribes' native AI (one tick each, skipped under a level flag)
       a small global countdown (unidentified)
       the turn below

turn:
  0. paused: nothing at all, the turn counter does not move
  1. turn += 1; per-tribe byte countdown; per-turn statistics reset; "a fight involving you" alert re-armed
  2. tribe elimination check; every 16 turns (after turn 16) the level header's conditional grants
  3. command groups whose target unit is gone are marked lost
  4. wood-search pacing (tree re-scans)                     5. a small countdown list (unidentified)
  6. formations (each formation controller holds its members at their slots)
  7. pre-fights (challenges), each one's turn
  8. fights (melee rings), each one's turn, then the battle-loop sound level
  9. THE UNIT PASS: every unit whose state is not 0, in list order, newest first:
       class_counter += 1, then its class handler - person, building, creature, vehicle, scenery,
       general, effect, shot, shape, controller, spell; kinds are interleaved, not grouped;
       a unit created during the pass first runs next turn
 10. the guard list (buildings, some effects and shots, guard controllers): a second, class-specific turn
 11. melee-ring command groups re-linked to their controller
 12. per tribe with a shaman: her escort group (command-group kind 30) upkeep
 13. local-only units (cursor markers, sparkles made by the HUD/renderer): class_counter += 1, handler
 14. tribe recount (every per-tribe list and headcount rebuilt) and mana INCOME (every 4 turns)
 15. sun-angle tick (off in normal play)
 16. deferred deletion: a deleted unit waits its own countdown, then goes back to the free pool
 17. an unidentified list upkeep                           18. tower coverage map, only when flagged
 19. triggers forget their dead things; a trigger with none left is deleted
 20. the tracked person is forgotten once dead
 21. per flagged tribe, every 16 turns: scripted orders re-issued
 22. TERRAIN: every cell queued by this turn's height changes recomputed (blend, downhill, sea/shore shape,
     light, "Sea, shore and land")
 23. autosave every 64 turns (option)                     24. combat alerts expire
 25. failed-route cache countdown                         26. scorch marks fade (every 16 turns)
 27. MANA DISTRIBUTION per tribe: reservoir, training buildings, spell charging, the rest banked ("Mana rules")
 28. reincarnation-site intro poll
 29. person activity tag for ONE tribe per turn (turn mod number of tribes)
```
- Everything a person, building, effect or shot does (walking, fighting blows, healing, stranding, breeding,
  training, foundation checks, spell effects, terrain edits) happens inside step 9, in the order the units were
  created (a new unit is put at the head of the list). Nothing orders "people before effects" or the reverse.
- Income (14) and spell charging (27) both come after every unit has run; income first, as "Mana rules" says.
- Terrain edits made in step 9 change heights at once, but blend, shore shape and light are only rebuilt at
  step 22: a unit later in the same pass reads the new heights with the old shore shape.
- Periodic work keys on the global turn (`turn & 15` and so on), except per-unit rhythms, which key on the
  unit's own `class_counter` (incremented just before its handler, so phases differ between units).
- Paused means no turn at all, not a turn with nothing in it: the counter stops.

## Mana rules [exe]
A tribe holds:
- `bank`: mana banked, clamped to `0..MAX_MANA`. Only a controller-type-1 tribe ever banks; a human tribe's bank
  stays 0 (written only by the tribe reset and a cheat);
- `incoming`: mana gained this turn, not yet distributed;
- `reservoir`, `delay`, `rate`: delayed mana (gifts, shaman kills);
- `poured[spell]`: per spell, the mana poured toward its next charge so far (it counts **up** from 0 to the cost);
- `poured_total`: the sum of `poured` over the spells;
- `last_income`.

Corrected 2026-12-08: earlier text had `charge[spell]` counting down ("mana still needed") and `needed` as their
sum; the code adds the share to the per-spell total (see "Mana distribution and cast cost").

### Every turn, per tribe
```text
if income turn: incoming += income(tribe)            # see Income
release_reservoir(tribe)                               # see Reservoir
distribute(tribe)                                      # see Distribution
```

### Income
- Only on turns where `turn & mask == 0`, and never when level flag 0x20 is set. The mask is a dword the
  income check reads, which is **not** one of the exe's named constants: `constant.dat`'s
  `P3CONST_MANA_UPDATE_FREQ` (15) never reaches it, and it stays at the exe's 3, so income comes **every 4 turns**
  (3 per second). Measured 2026-12-08 on level 1: live value 3, and the player's poured spell mana grew by exactly
  `last_income` every 4 turns (turns 301, 306, 308, 313, 316: +105 each).
- `sum` over the tribe's people of:

| Person | Busy | Idle | Constants |
|---|---|---|---|
| brave | 15 | 4 | `MANA_BUSY_BRAVES`, `MANA_IDLE_BRAVES` |
| warrior, spy, firewarrior | 5 | 4 | `MANA_BUSY_SPECIALS`, `MANA_IDLE_SPECIALS` |
| preacher | as specialists, with one extra check (maybe "is preaching") | | same |
| shaman | 30 | 30 | `MANA_F_SHAMEN` (file) |
| wild, angel of death | 0 | 0 | |

  The busy/idle values are exe defaults; those constants are not in `constant.dat`. "Busy" is probably "inside a
  building" or "working" (unverified). **Note for whoever chases this next**: busy generates MORE mana than idle
  (15 vs 4 for a brave) - the opposite of "stay idle to generate mana" - so if "busy" does turn out to mean
  "currently running an order/state other than plain idle" (state 10 with no group at all, "Idle behaviour"), the
  economic incentive this creates is "get idle units into SOME task quickly", not "let them sit idle for income";
  not confirmed this session which field/state the income routine actually reads for this flag.
- `gain = sum * adjust >> 8`, `adjust` being `HUMAN_MANA_ADJUST` for a human tribe and `COMPUTER_MANA_ADJUST`
  otherwise, in 8.8 (file: 125 % and 50 %; exe: 200 % and 25 %).
- `incoming += gain`, `last_income = gain`.

Example: 20 busy braves, 4 idle warriors and the shaman make 300 + 16 + 30 = 346, ×1.25 for a human = 432 mana every
4 turns (0.33 s), about 1296 mana per second.

### Reservoir
- `give_mana_delayed(tribe, amount)`: `reservoir += amount`, `delay = 1000` turns, 83 s (50 turns, 4 s, in a
  multiplayer game).
- The flag is `game_flags_1` (0x89C661) bit 0x8, the **multiplayer game** flag [exe]. Its one setter is the
  network lobby's loop (0x40F16D), when the lobby state (0x894CF9) is 5, "start the game": the host sets it once
  every player is ready (0x40F81F), a client on the host's start message (0x413CB0). It is cleared when a game is
  left (`clear_tribe_session`, 0x445430). Campaign games never set it: 1000 turns there.
- Earlier notes read this bit as the BYRNE cheat switch. The cheat keys (Tab+F2 mana, and the rest of that
  cluster) run only when it is **clear**: it switches the cheats off in multiplayer, it does not turn them on.
- Only two things give mana through the reservoir: the shaman killer's share ("Shaman death") and a mana
  discovery (kind 6, its amount, when its 82-turn countdown ends, "The reward icon over a vault"). Every other
  gift (scripts, refunds, cheats) goes straight to `incoming` (`add_mana`, 0x41A4F0); no totem path reaches it.
- While `delay` counts down, nothing is released. Then `reservoir` flows into `incoming` at `rate` per turn.
- `rate` is set when the release starts, from the amount left:

| Amount left | Rate per turn |
|---|---|
| below 36 000 | amount / 24, at least 1 |
| 36 000 .. 361 500 | 1500 |
| above 361 500 | amount / 240 |

### Mana distribution and cast cost [exe]
Traced 2026-12-08. Supersedes the older "the rest goes to `bank`" reading.

Positive `incoming`:
```text
training buildings first: up to half of incoming, at most cost/32 each ("Training buildings");
    buildings not training give their store back, 100 per turn
loop:
    restart = false
    n = spells that are learned, allowed by kind, unblocked, charges < max
    if n == 0: go to "nowhere to go" below
    if n >= incoming: stop                       # needs incoming > n
    share = incoming / n                         # integer division; the remainder stays in incoming
    for spell in 1..21 (spell id order, same filters):
        poured[spell] += share; incoming -= share
        while charges < max and poured[spell] >= cost: charges += 1; poured[spell] -= cost
        if it gained a charge and is now full: incoming += poured[spell]; poured[spell] = 0; restart = true
    if restart: loop
incoming = 0                                     # whatever is left is lost
poured_total = sum of poured
```
- The remainder of `incoming / n` is re-split only if some spell filled up in that pass; otherwise it is thrown
  away with the rest at the end of the turn. A spell that gains a charge without filling keeps its leftover in
  `poured`.
- A human (controller type 2) tribe never banks: mana no spell and no training building takes is lost.
  `START_MANA` goes into `incoming` at the tribe reset, so it charges spells like any income.
- Controller type 1: the leftover (or a negative `incoming`) goes into `bank`, clamped at 0.

"Nowhere to go" (n == 0), local tribe only, `incoming > 0`, no training building took mana,
and at least one learned, not-full spell is **blocked**: a global "mana wasted" flag is set (the mana bar's flash,
"The mana bar (HUD)") and, through the advisor gate, the one-shot message text 1187 ("Shaman, you are
wasting Mana that you could use to charge up other spells. Right-click on a spell's icon to begin charging it.",
debounce `level_flags` bit 0x1000000). If every spell is simply full, the mana is dropped silently.

Negative `incoming` (a debt: a cast cost on the AI path, the shaman death loss):
```text
debt = -incoming
training buildings that are training give back first: each (debt * 128 >> 8) / n_training, capped at its store
    loop: n = learned, kind-allowed spells with poured > 0          # blocked and full ones are NOT excluded
    if n == 0 or n >= debt: drop the rest of the debt
    share = debt / n
    for spell with poured > 0: poured -= share; debt -= share
        if poured < 0: debt += -poured; poured = 0; repeat the loop
incoming = 0
```
A debt never takes back a charge, only poured mana.

Cast cost:
```text
human cast: LMB release in spell-aim mode -> ui_cmd 0x6A (Ctrl: 0x6B)
    cast_mode = the cast-mode check(tribe, spell); if cast_mode != 3: message 587 ("not enough Mana"), stop
    queue tribe_cmd 0x51
tribe_cmd 0x4F/0x50/0x51:
    if cmd == 0x51 and human tribe and charges == 0: abort
    cost = 0 if cmd == 0x51 else spell.cost
    create the spell unit; its init does add_mana(tribe, -cost) unless free-spells (+0x93D bit 0x8)
    if cmd == 0x51 and charges > 0: charges -= 1; gifted -= 1 if gifted > 0
AI cast: cost 0 and charges -= 1 when cast_mode == 3, otherwise cost = spell.cost
cast_mode: 0 = not learned, no charge; 1 = learned, no charge; 3 = has a charge or free-spells
the check adds, for modes other than 3 on a non-free tribe: spell flag +0x1A bit 0 set and cost <= bank
```
So a human cast always pays exactly one charge and no mana; `incoming -= cost` exists but a human cast pushes 0.

### Charges
- On a reset (two callers, see Reference), each available spell's `poured` is cleared and its charge count
  set to `SP_1_OFF_MAX` (the second count with level flag 0x20).
- A tribe of controller type 1 gets `bank = MAX_MANA` instead (probably a "full mana" mode, unverified).

### Spending and other sources
- Casting: a human cast costs one charge and no mana; only the AI's mana-paid cast puts `-cost` into `incoming`
  (see "Mana distribution and cast cost"). The free-spells flag (`tribe+0x93D` bit 0x8, set by tribe_cmd 0x41, a
  cheat) skips the cost and makes every spell castable. Costs are `SPELL_<X>` (spells.md "Original balance").
- A tribe command adds a signed amount, and a PopScript opcode adds a script expression (ai-scripts.md).
- Training buildings hold the mana they collect (+0x98, see "Training buildings"); 0x41AE60 sums it over the
  tribe's training buildings (used by the shaman death loss), and a controller type 1 tribe gets it back when a
  training ends.
- The bank (+0x94D) is written in the distribution only on the controller type 1 path; other tribes'
  surplus is lost (see "Mana distribution and cast cost").

### Shaman death
- `base = bank`; for a human tribe (controller type 2), `base = poured_total + stored building mana`. The loss
  goes through `add_mana(-loss)`, so it is drained by the negative-`incoming` path above.
- The tribe loses `base * SHAMEN_DEAD_MANA_%_LOST`.
- If `SHAMEN_DEAD_MANA_%_GAIN` is non-zero and the shaman's last attacker is another tribe, that tribe gets
  `base * %_GAIN` through `give_mana_delayed`, so after a 1000-turn delay.
- File: 25 % and 25 %. Exe: 25 % and 0 %.

### Start
- `bank = START_MANA` (file 30 000, exe 42 000).
- `CONVERT_MANA` (exe 6000) and `SOUL_GRAB` (exe 30 000) exist, but no reader is found yet.

### The mana bar (HUD)
The spell tab's one HUD mana bar (`draw_mana_bar` 0x49E8B0), between the population strip and the spell list,
always for the local player's own tribe. It is not `bank` against `MAX_MANA`: it shows how well last turn's
income kept pace with an "advisor" estimate of what the currently-charging spell needs.
```text
advisor_eta = tribe.advisor_eta                   # +0x961; kept from an earlier turn when nothing is picked
if advisor_eta <= 0:
    value, scale = 256, 256                       # => always full
else:
    scale = advisor_eta * 456 / 256                # advisor_eta x ~1.78
    value = min(last_income, scale)
fraction = value / scale
```
- `advisor_eta` (inside the distribution turn) is recomputed on each turn with `incoming > 0`, not for a
  controller-type-1 tribe:
  ```text
  (n, best) = spell picker(tribe) # best = the costliest spell still charging; ties keep the lowest id
  periods = turns_per_sec * best.OPT_S / (MANA_UPDATE_FREQ + 1) # exe default 3, so /4
  eta = best.cost * n / periods + T  # T = (incoming * 128 >> 8) / n_training if a training building trains, else 0
  ```
  `turns_per_sec` is a global byte (game speed: `1000 / it` is the main-loop step, the script timer
  multiplies seconds by it); it copies the option byte, except one site that forces 14. When
  `n == 0`, no spell is picked or `OPT_S == 0`, `advisor_eta` is **not rewritten** and keeps its old value (the
  earlier "0 when nothing is picked" was wrong). It is the only reader of `SPELL_<X>_OPT_S`.
- So with `advisor_eta <= 0` the bar is full by construction. With a spell charging, a full bar means last turn's
  income kept pace with the estimate; a short bar means it fell behind.
- Message 605 ("Your Spell Charge Rate is too low, Shaman..."): local tribe, not in the tutorial,
  `(eta * 38) >> 8 >= last_income`, turn `>= 1440`; once (debounce bit 0x800000).
- Fill colour: left of the fill point, the tribe's own UI-accent colour ("Status markers over
  people"); right of it, a second, tribe-independent colour from a small fixed table.
- Flash: when the "mana wasted" flag is set and the blink byte is 0, the whole bar is drawn in a tribe colour
  instead of the fill. The flag is set by the "nowhere to go" case of the distribution (see
  "Mana distribution and cast cost") and cleared at the start of every distribution call for the local tribe, so
  it shows for about one turn per wasted-income turn (inferred). Seven blink bytes are written
  every frame as `(frame_counter / k) & 1` for k = 1..7: the mana bar's is `(counter / 6) & 1`, the
  training bar's `(counter / 4) & 1`. Suppressed in the "landscape shaping" mode.
- The same "nowhere to go" case fires message 1187 once (wasting mana, blocked spells); text in the section
  above.

## Wood rules [exe]
Wood is an amount, in units of 100 per load (one of our pieces). Four kinds of units hold it:

| Holder | Field | Cap |
|---|---|---|
| person | `carried` | `WOOD_<PERSON>` |
| tree (scenery) | `left` | `TREE<N>_WOOD_VALUE` |
| shape (building plan) | `received` | the planned building's `WOOD_<BUILDING>` |
| building | `stored` | a per-type cap, only for building types with a flag set (others take none) |

### Transfer
`transfer_wood(src, dst, max)` moves `min(src wood, max, dst cap - dst wood)` in one step. A tree source goes
through a separate routine that removes its wood, with the cutter's tribe.

### Chopping (a person's gather-wood state)
```text
on arrival:   play the chop animation; timer = CHOP_TIME (20 at a tree, 3 at a wood pile)
every call:   if not within 0x70 world units of the tree on both axes: walk to it again
              else timer -= 1; if timer == 0 and carried < WOOD_<PERSON>:
                  transfer_wood(tree, person, WOOD_<PERSON>)
```
- A full load moves at once, at the end of the countdown. Wood does not trickle in during it.
- Measured live on 5 braves: the timer reads 19, 18, ..., 1 on consecutive turns (it is set to 20 and decremented
  in the same turn), and `carried` jumps from 0 to 100 on the next turn. That is 20 turns per load with no
  every-8th-turn gate.
- A person already full skips the transfer.
- `CHOP_TIME` is exe-only (not in the constant table): 20 for all six person types that can carry wood, 3 from a
  wood pile (scenery type 0x0B), so picking up is about 7× faster than cutting.
- Only braves carry wood with the file's values (`WOOD_<SPECIALIST>` is 0).

### Regrowth
A tree regains `TREE<N>_WOOD_GROW` every 16 turns, up to `TREE<N>_WOOD_VALUE`. `TREE<N>_DORMANT_TIME` is read
next to them; what it does is open.

### Tree size on screen [exe]
A tree (scenery 1-6) is drawn at a per-instance scale that follows its wood, recomputed on every wood change
(0x4A79F0, the same call that adds or removes the wood), and used instead of the model's own scale
("Model size: the per-object scale"):
```text
scale = s / 6 + (s - s / 6) * wood / TREE<N>_WOOD_VALUE      # s = the model's scale, 160 for every bank-2 tree
```
- Below 100 wood the tree is removed (replaced first by a dormant tree, scenery 0x11, when its type has one), so
  the visible range is 100 to `TREE<N>_WOOD_VALUE`. With the file's 400: 37.5 % at 100 wood, 58 % at 200, 79 % at
  300, full at 400. It is continuous: a burning tree (-4 wood a turn) shrinks every turn.
- A placed tree starts full: creation adds `TREE<N>_WOOD_VALUE` to its empty stock. The level record has no size.
- Plants (7, 8) get a wood stock of 100 the same way, but they are sprites (below), drawn at the sprite's size.

### Values

| Value | Exe | File |
|---|---|---|
| `CHOP_TIME` (tree / wood pile) | 20 / 3 | - |
| `WOOD_BRAVE` (one load) | 100 | 100 |
| `WOOD_WARR`, `_PREACH`, `_SPY`, `_SWARR`, `_SHAMAN` | 100 | 0 |
| `WOOD_HUT_1` | | 300 |
| `TREE1..6_WOOD_VALUE` (full tree) | 200 | 400 |
| `TREE1..6_WOOD_GROW` (per 16 turns) | 6 | 2 |
| `TREE1..6_DORMANT_TIME` | 855 968 .. 1 183 648 | - |

Example with the file's values, at 12 turns per second:
- one load is 20 turns of chopping, 1.67 s (measured); a wood pickup is 3 turns, 0.25 s;
- a full tree is 4 loads, 80 turns (6.7 s) of chopping plus the walks; a small hut is 3 loads;
- an emptied tree regrows one load in 800 turns (67 s), and is full again after 3200 turns (4 min 27 s).

## Building construction and wear [exe]
Resolves TODO.md's "Construction pace" question. Construction (and wear/dismantling - the same formula runs
both ways) is wood-delivery-driven, not a per-worker animation timer the way `JUMP_TICKS`/`BUILD_TICKS` model
it. The master primitive, `0x4BA2C0` (`fn(stock_companion, delta)`, pop3-rev `functions.tsv`'s own row has the
full trace): every wood delivery (always ±100, one load, the same unit as Chopping's `WOOD_<PERSON>`) adds `delta`
into a per-site stock counter, then recomputes a 0-4 visual **stage** byte from stock vs. a per-type **total
wood cost** (building-type table `0x5A7228`+0x1A):
```text
stage = 4 ("built/operational")              if stock >= cost
stage = clamp((stock*4 - 1) / (cost - 1), 0, 3)   while 0 < stock < cost
stage = 0 ("bare/blueprint")                 if stock <= 0
```
Total wood cost per type (exe, every building type checked): 300 (all 3 hut sizes), 900 (tower, temple), 1100
(spy hut, fire/firewarrior hut), 800 (warrior hut, reconversion), 200 (wall), 500 (gate), 1100 (all 4 vehicle
huts), 0 (guard post, vault, prison - never built/dismantled by braves). A stage change is what drives the
model showing more/fewer pieces, and re-triggers a shadow-footprint recompute.

A separate controller - the "plan" object (`0x4B8BB0`, one per construction/repair site, `+0x92` referencing the
managed building, reached via the generic class-9 dispatch when that same wood-stock companion's own sub-kind is
2; a distinct sub-kind 1, `0x4B8470`, exists and is untraced; `pop3-rev` `functions.tsv`'s own row has the
detailed trace) - owns the assigned-brave roster (`+0x6A`/`+0x9A`, up to 10 workers, pruned every call for
dead/reassigned/wrong-tribe entries), bucketed by current order-kind via a helper (`0x4BA260`). Each tick, past a
one-time startup countdown (`+0x94`, see below), it computes a budget - `max(1, floor(assigned_count / 2)) -
(how many are already out fetching wood)`, clamped to how much wood is still needed before the site's own total
cost - and recruits up to that many MORE idle assigned workers into the wood-fetch order. **So at most half of a
site's currently-assigned braves (rounded down, minimum one) are ever simultaneously sent to fetch wood at
once** - the rest stay in reserve (role not identified). A per-type table (`0x5A723E+0x16`) is read here but
never used again: it is NOT the enforcement point for "each kind has only a maximum" (buildings.md) - that cap is
enforced elsewhere (the Assign-brave command, not traced). No evidence a worker must go through this same budget
to flatten or hammer - only the wood-fetch recruitment was traced.

The "16-tick rhythm" this controller was previously thought to run on does not exist as a recurring cycle in
`0x4B8BB0`: its own `+0x94` countdown is a one-time startup gate (decrements once per tick, floors at 1 via one
code path, reaches a true 0 via a second path gated on "at least one worker assigned"), and on its single 1->0
transition it pokes a nearby decorative effect object's own duration to exactly 16 - not a repeating
budget-reevaluation period. The real source of a recurring "every ~16 turns" figure in construction/growth
pacing is a different function, `0x4050C0` (huts' size-up handler, called unconditionally every turn from the
generic building dispatcher - see "Huts: breeding and growth" below): its own probabilistic growth-accumulator
most likely produces the observed ~16-turn average cadence (the same number as mana accrual, CONTEXT.md), not
this controller. Treat `0x4B8BB0`'s own wood-fetch throttle as "evaluated every turn, gated once by a short
one-time startup delay," not periodic.

`0x4050C0` also seeds a freshly-created building instance's wood-stock companion with `+100` wood (one wood
piece) immediately via `0x4BA2C0`, right after zeroing its stock (confirmed for a hut's own size-up) - matching
the "first piece of wood is brought to the site... as in the game" line above, except the exe grants it by fiat
at creation rather than a brave fetching it. Not confirmed whether plain initial building placement (not a hut
upgrade) reaches this same function or a sibling for its own first piece.

Wood delivery for ordinary construction goes through its own order-kind (7, handler `0x4340A0`), a separate
implementation from vehicle-hut crew's order-kind 6 (`0x495520`, other generic "work" orders) - the two share
only the low-level pickup primitive (`0x4A7860`/`transfer_wood`) and the per-person-type max-carry constant (100,
table `0x5A7074`) for picking wood off a tree/pile, not the orchestrating state machine. **Critically, `0x4340A0`
never calls `transfer_wood` a second time to deposit the carried wood into the site's own stock** (unlike the
vehicle-hut path, `0x496750`, which does, with the hut itself as receiver; every one of the 6 total call sites of
`0x4A7860` and all 7 of `0x4BA2C0` in the whole exe were enumerated, and none else matches "person carry ->
construction-site stock") - instead, on reaching the building, the brave calls a separate helper (`0x4D58C0`)
that drops its entire carry on the ground as an ordinary wood-pile object, matching the "drops the piece on the
ground next to the door" line above. **How that dropped pile actually becomes construction progress is still
unresolved** - two live possibilities, neither confirmed: the same order-kind-7 state machine re-targets the
fresh pile as a resource on a later pass (wood piles are already special-cased in its own chopping state), or
some other, unfound mechanism consumes piles near a site directly. The natural next step is a live memory check
(watch a construction site's own wood-stock field and a nearby brave's carried-wood field across several real
deliveries), not further static search - every call site of the two obvious candidate primitives has already
been checked statically. So the moment-to-moment "brave doing construction work" duration (what would replace
`JUMP_TICKS` 800 ms / `BUILD_TICKS` 5 s) is still not pinned to a confirmed exe number - only the wood-fetch
concurrency throttle and the stage formula are.

### Building placement: spacing, facing, footprints, styles, add-ons [exe]
Traced 2026-12-08 (placement check and cell stamp).
```text
fail if the tribe's buildings + plans >= 80
for each footprint cell of the plan (shape mask bit 0x1):
    another object's id on the cell -> TOO CLOSE (a plan cell may be exempt, below)
    reincarnation site -> "Reincarnation Site"; damaged land -> "Damaged Land"; unexplored (human) -> "Fog of War"
    corner-height spread of the cell > BUILD_ALT_DIFF2 160 (boat hut BOAT_HUT_ALT_DIFF2 160) -> TOO STEEP
        (a computer tribe tests the 3 x 3 cells around it)
    the 3 x 3 cells around it hold another object's id -> TOO CLOSE
        exempt: a plan (not a standing building) that is another tribe's drum tower plan
    any of those 3 x 3 cells not all land -> Water (boat huts: their water cells have their own test)
    ring cells (mask bit 0x4): blocking scenery -> OBSTACLE
NEAR rule, all kinds but drum tower, wall, gate: a footprint cell must see, on the square perimeter at exactly
    N + 1 cells, an own complete non-wall building (or a medium/large hut still building) or an own reincarnation-
    site cell; else TOO FAR. N = NEAR_BLDG_CELLS (exe 1, file 3). The boat hut retries at N + 3.
door point cell: building -> TOO CLOSE, blocked -> OBSTACLE, steep, coast -> Water
```
- So **footprints keep a one-cell gap**, diagonals included (Chebyshev distance >= 2); the ring bit is only an
  obstacle test for scenery. A standing building stamps its id on its footprint cells only. The four
  corner-touching buildings in the shipped levels were placed by the editor.
- Messages: Too Close, Too Far (with the "Try building a Guard Tower" variant before level 4), Water, Too Steep,
  Obstacle, Reincarnation Site, Damaged Land, Fog of War.
- Facing: every kind rotates through 4 shapes (`objects/shapes.dat`, 64 records of 48 bytes: width, height, origin,
  door point, slot points, mask). Door side by facing (angle = facing x 512): 0 -z, 1 -x, 2 +z, 3 +x for all kinds.
  The player's facing is per kind, starts at 0, is kept for the session, and Space turns it by one (sound 0x26); it
  is in world space. Walls and gates have no cells and walls force facing 0.

| Kind | Footprint around the anchor cell |
|---|---|
| huts (all styles), warrior hut, vault | 3 x 3 |
| drum tower, guard post | 1 cell |
| spy hut | 2 x 2 |
| temple | 3 x 4, the long side along the facing axis |
| firewarrior hut | 4 x 4 |
| boat hut | 7 cells inside 3 x 3 |
| balloon hut | 17 cells inside 5 x 5 |

- Villager hut style: random (`rand % 3`) at creation; the level file does not store it, so every load re-rolls
  it; a hut that grows keeps its style.
- General 6/9 "building add-on": the loader skips the ones in the level files; a medium or large hut creates its
  own with chance 6/16 at creation: variant 1-3 (objects 51/52/53, a 3D mesh), placed on one of the shape's slot
  points, the building's facing, built along with the hut (same staged renderer until completion), passed on when
  the hut grows, deleted with it.
- Who brings the wood for a growing hut is not traced (the bigger hut starts in state 2 with 100 wood).

### The hammering pose [exe]
A brave building a structure is in work sub-state 2 (0x4958F0) of the generic work order (order kind 6; the
plan buckets its workers by this sub-state, 2 being "working"). Its hammer step:
```text
every cycle (sub-step 4), if the plan has its building:
    face the plan's work point (0x4BA130), stop
    play action 6 of the animation table (0x4D50D0) = object 27-31 = VSTART 11, the axe swing
    sound 0x14 (build1-5, synced to frame 1)
    wait 16 + (rand & 15) turns (1.3-2.6 s), then the next cycle
else (no building yet):
    stand idle (action 0, or 4 holding wood), wait 8 + (rand & 7) turns
```
- So the original has no separate hammer animation: the hammering IS anim 11, the same axe swing as chopping
  (no other unused brave-body animation exists: the 168-entry object table maps every follower animation, and
  VSTART 26-36, 41-46 are the old shaman body, 47 the wildman's).
- Levelling a building's site (work sub-state 8, 0x497030) is the flattening jump, action 7 = anim 12, or action 4
  (anim 10, standing holding wood) while carrying; each jump pulls the footprint ground (0x44FDE0), sound 0x02.
- The same order's sub-state 7 (0x496750) hands the carried wood to the plan through `transfer_wood`, which for a
  class-9 receiver adds it to the stock and the stage ("Building construction and wear", 0x4BA2C0) - a lead on
  the "dropped pile" question above (static, not checked live).

### Measured on level 1: a warrior hut built by 6 braves [measured]
pop3-rev `docs/cheat.md` "Level 1 from save \"3\"", logs `mesurements/build_level1*.log`. Plan placed at turn 0
(cost 800), no brave selected or ordered.
- **Idle braves took the plan by themselves**: the 6 idle braves standing in the village (7 cells away) went at
  turn 56-60; two more idle braves standing nearer did not, nor did the 6 housed ones. On a rerun from the same
  save all 8 idle braves went. The rule, traced afterwards (a write watchpoint on a brave's order flag caught
  `0x43B3C0` called from `0x4D9BD0` with the plan; `mesurements/gdb_plan_join.txt`):
```text
idle counter +0x87 (u16): +1 a turn while in person state 19 (0x4D7404); reset to 0 by some state changes
every turn, every person (0x4D9BD0, from the person tail), only if:
    not a shaman; its state has flag 0x2 (table 0x5A6F79: states 1, 4, 13, 17, 18, 19); not inside a building or
    vehicle (+0x9F == 0); +0x87 >= 256; a spy only for a computer tribe
  [first a hut-return check for flag +0x10 bit 0x40000, 0x4D9F00/0x43B2A0, not traced]
  if a brave: r = 16 cells (human tribe, controller +0xC1F == 2) or 48 cells (computer, 1)
      take the FIRST plan (class 9, list 0x890324, list order, not the nearest) of its own tribe with
          workers (+0x9A) < the type's maximum (building table +0x16) and
          no building yet, or its building still in state 1 (under construction), and
          cell distance² (wrapping, whole cells, 0x49C720) <= r²
      → join it (0x43B3C0: added to the roster, an order given, +0xC bit 0x10; the person tail then puts it
        in its default state, order execution)
  else for a computer tribe only (controller +0xC1F == 1; brave or shaman): enter the first own built house
      (type flag 0x20, list order, not the nearest) with a free slot within 16 cells (0x43B180) - the
      computer's auto-housing; a human tribe's idle person never searches for a house
  if nothing was joined: +0x87 = 128, i.e. the next try 128 turns later

the hut's door pull - the only auto-housing a HUMAN tribe gets (0x4055F0, from the building's per-turn function,
any tribe; traced 2026-12-04, not live-checked):
every 16 turns (building class_counter & 0xF == 0), each complete hut (types 1-3) with room
    (occupants +0xA6 + incoming +0xAD < slots: small 3, medium 4, big 5; building +0x14 bit 0x40 clear):
  point = the door, moved one cell (512 units) outward along the hut's facing
  scan the 3 x 3 cells round that point, order (-1,+1) (0,+1) (+1,+1) (+1,0) (+1,-1) (0,-1) (-1,-1) (-1,0) (0,0)
  the first person there that is: a brave of the hut's tribe, not in a building or vehicle, in an at-rest state
      (1, 13, 17, 18, 19, 21, 30), standing still (speed 0), idle +0x87 > 16 turns
  → it gets the "enter building" order (kind 8); at most one per hut per scan
```
  So a human brave is housed only once it happens to stand idle just outside a hut's door: about 1.4 s after it
  stops there, at most 2.8 s. Anywhere else it is never housed on its own.
  Maximum workers by building type number (table `+0x16`, read live): 1: 4, 2: 6, 3: 8 (the three hut sizes),
  4: 9, 5: 14, 6: 12, 7: 12 (warrior hut), 8: 12, 9: 14, 10: 2, 11: 9, 12: 14, 13-16: 12, 17-19: 0 (18 vault,
  19 prison). So a new plan is taken by every idle brave of the tribe
  within 16 cells, up to the maximum, each at its next 128-turn check (whence the 56-60 turns and the two
  nearer braves that missed it the first time).
- Walk about 65 turns, then person state 10 sub 8 (levelling): the jump (VSTART 12) about every 25 turns per
  brave, each jump setting one footprint cell straight to the target height (64); about 150 turns for the
  footprint. One brave went for wood at once instead (sub 7).
- Wood (sub 7): at a tree, about 19 turns of axe swings (VSTART 11) then 100 wood at once ("Chopping is a
  countdown"); or a wood pile 5/0x0B nearby. Back at the plan (sub 2) holding the wood (VSTART 10) for about 7
  turns, then the stock rises 100 and the brave hammers (VSTART 11). **The wood goes straight into the stock**:
  no pile is dropped at the site (answers "how a dropped pile becomes progress" above: it does not; the
  hand-over is `transfer_wood`, as the hammering pose section suspected).
- At turn 407 the plan's stock object switched to state 2 and the building record appeared (state 1, stage 0,
  construction look) with 100 in stock. Stock 200 / 400 / 600 at turns 455 / 490 / 565 gave stages 1 / 2 / 3, as
  the formula above; 800 at turn 600 (50 s) = built (state 2, stage 4).
- Up to 4 of the 6 were in the wood sub-state at the same turn (407-423), more than the "half, rounded down" (3)
  budget above: either sub 7 also covers the walk back, or the budget is not the only way in (unverified).
- The six left the order (state 17, then idle) 79 turns after the building was done.

### Drawing a building by stage: per-face stage flags [exe, measured]
There is no separate scaffold model and no height cut. Every building mesh carries its own construction look: each
face says in which stages it is drawn, and in which of those it is drawn as plain dark wood instead of its own
texture. Measured live on level 1 by forcing two built huts through stages 0-3 (`pop3-rev` `docs/cheat.md`).

```text
building state 1 (under construction, also after damage): draw class 0xA -> renderer 0x471C40
building state 2 (built):                                draw class 5   -> renderer 0x4708D0 (every face)
mesh = the building's +0x63 for both (the same object; huts: a random style x tribe, 0x40B170)

construction renderer, per face, with s = stage (+0x78, 0..3; formula above) and b = face byte 59 (+0x3B):
    if b & (1 << s) == 0: the face is not drawn
    elif b & (0x10 << s): drawn with atlas tile 250 (plain dark brown wood, a fixed UV set) instead of its own
    else: drawn with its own tile and UVs (tribe-coloured where the tile is)
```
- Byte 59 is two 4-bit masks, one bit per stage 0-3: the low nibble "shown", the high nibble "shown as wood". A
  face with 0 in the low nibble only appears once built (the thatch, the roof tiles); one with both bits set for
  a stage is a beam of the wooden frame at that stage, and becomes its real texture in a later stage where the high
  bit is clear (e.g. 0x3F: shown in all four stages, wood in 0-1, finished in 2-3; 0x88: only in stage 3, as
  wood; 0x0E: stages 1-3, finished).
- What it looks like (small hut, live): stage 0 a bare wooden frame of posts and beams; stage 1 the frame with the
  roof ribs; stage 2 walls and the door start to show; stage 3 the walls whole, the roof still open ribs; built:
  the thatched roof.
- Faces drawn per stage, of which wood (bank 2 object, the game's bank):

| Object | Faces | Stage 0 | Stage 1 | Stage 2 | Stage 3 | Only once built |
|---|---|---|---|---|---|---|
| 107 small hut (style 1, blue) | 75 | 17 (17) | 39 (29) | 49 (25) | 62 (30) | 13 |
| 119 small hut style 2 | 49 | 13 (13) | 20 (12) | 32 (13) | 46 (15) | 3 |
| 131 small hut style 3 | 55 | 18 (18) | 35 (35) | 54 (54) | 54 (36) | 1 |
| 108 medium hut | 92 | 58 (4) | 62 (6) | 64 (6) | 73 (13) | 19 |
| 109 large hut | 110 | 71 (4) | 79 (12) | 84 (12) | 91 (13) | 19 |
| 79 drum tower | 76 | 12 (12) | 19 (8) | 31 (15) | 49 (21) | 27 |
| 95 temple | 147 | 14 (14) | 29 (23) | 46 (25) | 89 (54) | 58 |
| 91 spy hut | 77 | 8 (8) | 17 (9) | 35 (17) | 52 (18) | 25 |
| 103 warrior hut | 107 | 15 (15) | 35 (22) | 53 (18) | 68 (17) | 39 |
| 99 firewarrior hut | 144 | 26 (26) | 57 (34) | 77 (31) | 102 (37) | 42 |
| 83 boat hut | 133 | 14 (14) | 29 (16) | 43 (17) | 71 (36) | 62 |
| 87 airship hut | 117 | 16 (16) | 48 (32) | 80 (46) | 97 (27) | 20 |
| 152 vault, 7 guard post | 107, 20 | 0 | 0 | 0 | 0 | all |

- Medium and large huts show most of their faces from stage 0 with little wood: they are reached by growing a
  smaller hut, not built from nothing (why their flags differ is not traced). A few faces have a high bit
  without the low one (never drawn at that stage, so the high bit does nothing).
- Which stage a site is at: the formula above. Hut (cost 300): 100 wood -> stage 1, 200 -> stage 2, 300 -> built,
  so a hut never shows stage 3 while building up; a drum tower (900) goes 0, 0, 1, 1, 2, 2, 3, 3, built.
- **Damage uses the same drawing.** A built building has no wood-stock companion. The first damage (a burn's hit,
  an attack's wear, whirlwind or earthquake, some effects; all through 0x498140) gives it one holding the full
  cost and puts the building back in state 1, then takes the wood off: a hut hit once (200 of 300) is drawn at
  stage 2 (walls in part, roof as a frame). It is drawn whole again only when repaired to full (stage 4 ->
  state 2). Faces flying off in a partial explosion are separate effect units ("Attacking a building").
- The stage masks are built from `+0x78`, which on a building is the stage; the companion (class 9 type 1, mesh
  51) mirrors it.

#### Flying faces (the partial explosion) [exe]
When a building (or vehicle) breaks, 0x407860 spawns one debris piece (class 10 type 7) per selected face of its
mesh, and 0x502660 (class-10 state 7) flies it:
```text
piece = a copy of that one face (3 or 4 corners), placed at the face's centre, pulled half way towards the
        building's centre; never per triangle or per vertex
which faces: depends on the caller - everything (topple on uneven ground, vehicles), a staged set keyed by face
        byte 59 (wear to destruction), or a few per turn (a building crumbling over several turns, with a dust puff
        per piece); faces of stages the building has not reached are left out
with random physics (wear to destruction, some vehicles): upward speed 64-95 and three constant spin speeds
        (masks 0x15 / 0xA9 / 0x15 of a random number, per turn on 2048 a turn); without: no spin, it just falls
every turn: spin; tethered to a whirlwind -> no gravity while the whirlwind lives; else the shared
        flying-object step (0x4E7A80, gravity not traced)
on touching the ground:
    water -> deleted, a splash (7/0x41) in its place
    land  -> a dust puff (7/3) and sound 0x13, then deleted (a 50 % roll, and the other half too, since its
             settle counter starts at 24 or 0, under 32)
```
- So every piece disappears the moment it lands, with one puff; none lies on the ground. (A branch that would
  halve the counter and let a piece bounce is unreachable with the values any caller uses.)
- No gameplay effect: a piece's turn only spins, moves, and on landing makes a puff or splash and a sound; no
  damage, no collision, no wood or terrain change (the shared flying step 0x4E7A80 is not fully read, but nothing
  of it is used here except "landed"). In the original the pieces still draw from the game's random generator
  and take object slots; neither matters for us, so they can live in the client, driven by the simulation's
  "this building broke, for this cause, at this stage" (the cause and stage pick the faces).

### Flattening jobs, levelling and plans [exe]
Traced 2026-12-08.
```text
gather: while the plan has no building, each arriving brave walks to a random point on a circle round the plan's
    work point, radius = half the building type's work radius (128 huts/gate/vehicle huts, 256 temple, spy,
    warrior, firewarrior, reconversion; 16 tower, wall), faces it and idles 8 + rand & 7 turns, then moves on
plan controller, every 16 turns, when a worker changed task or one is idle - jobs for idle gathered workers:
    1 wood below 100 in stock -> fetch wood (one brave a round)
    2 a footprint point more than 1 off the plan height (never for walls) -> level, up to the type's cap
      (huts 6/8/10, tower 8, temple 16, spy/warrior/firewarrior 11, reconversion 16, wall 1, gate 8, vehicle huts
          8)
    3 scenery on the footprint -> clear it (one brave, or cap / 2 for a large object)
    4 an own non-worker on the footprint -> move it off;  5 an enemy, 6 a vehicle on it -> wait
    7 own workers on the footprint -> step off and stand by when all are idle
    all clear and a worker standing by -> the building is created; no workers for 50 checks 128 turns apart, or
    the footprint becomes invalid -> the plan is cancelled
levelling job: wait 8 turns; pick the first point off target, scanning cyclically from a random start; walk to a
    spot 128 units from it toward the footprint; wait 3 turns (6 and a short hop for a carrier or the shaman);
    the jump animation; then move that point toward the target by 40 (small hut) or 24 (every other type) and
    play sound 0x02; repeat on the same point until it is level, then pick the next; none left -> gather again
```
- On nearly flat ground every gap is under 24, so one jump finishes a point (the measured "one jump per point").
  No claim of a point was found, so two braves may jump on the same one (inferred).
- Every levelling path wraps correctly at the 128-cell map edge.
- The reincarnation site's levelling only reaches the 45 cells of distance rings 0-3 (about 3.5 cells), each cell
  moving at most 128 a turn toward the site height (the 2560 radius never covers more); the ring iterator's
  repeated first cells get two steps a turn.
- An idle brave joins a plan within 16 cells (human tribe) or 48 (computer tribe); not in the landscape-shaping
  mode.
- Box selection never picks people housed in a building (they are off the map's cell lists) except in a drum
  tower, whose occupant stays on the map; stored groups, the Followers page's Housed row and Shift-click on a type
  do select housed people; a single click cannot (inferred).
- The temple is drawn as the prayer hut (in the tribe's colour); other models: tower, spy, warrior, firewarrior,
  boat and airship huts, vault and prison have their own; type 12 has one; the reconversion has none (probably
  nothing drawn); wall and gate point at empty slots; the guard post is the camp fire.
- A replaced reincarnation pillar is an ordinary full pillar; the site never moves to where a shaman died (its
  anchor changes only at level load and in the landscape-shaping start/end).

## Huts: breeding and growth [exe]
A hut (building types 1-3, small, medium, large) has two counters, updated by the building handler on its own
rhythm. `inside` is the number of people in the hut.

| | Breeding (`breed`) | Growth (`grow`) |
|---|---|---|
| Runs | every 4 turns (`class_counter & 3 == 0`) | every 16 turns (`class_counter & 0xF == 0`) |
| Step | `2 × (inside + 1)` | `8 × inside`: nothing when empty, but not reset either |
| Target | `HUT<n>_SPROG_TIME × SPROG%[band]` | 2400 for small and medium, exe-only (not in `constant.dat`) |
| Depends on population | yes, through `band` | no |
| When full | a brave is born at the door, `breed = 0` | the hut starts growing into the next size |
| When the hut is completed | `breed = target - 54`: the first brave comes quickly | `grow = 0` |

### Breeding
```text
every 4 turns, per hut:
    if not can_breed(tribe): breed = 0; stop
    target = HUT<n>_SPROG_TIME * SPROG%[band] >> 8          # SPROG% in 8.8
    breed += 2 * (inside + 1)
    if breed >= target: alloc a brave (class 1, type 2) at the door, breed = 0     # same pass
```
- `P` is a weighted head count: `sum(count[type] * CONV_<type>)` over braves, warriors, preachers, spies and
  firewarriors. The file's `CONV_<PERSON>` are all 1, so `P` is the number of those people, without the shaman or
  wildmen. The exe defaults are 1 for a brave, 3 for a warrior, preacher or spy, and 6 for a firewarrior.
- `band = (P + 1) / 10`, clamped to 0..19: bands of 10 people, i.e. 5 % of the 200 maximum. It is not a % of the
  tribe's cap.
- `SPROG%` rises with the band, so a bigger tribe breeds slower. All 20 values are in `constant.dat`
  (`P3CONST_SPROG%_POP_BAND_<lo>_<hi>%`, named as a 5 %-of-200 share of `P` - band 0 is the "00-04 %" share,
  band 19 is "95-99 %"), confirmed, not interpolated: 30, 35, 40, 50, 60, 70, 80, 90, 100, 110, 120, 130, 140,
  150, 160, 170, 180, 190, 195, 200.
- `can_breed`: `P + 1 < cap`, where `cap = sum over huts of MAX_POP_VALUE__HUT_<n>` (3, 5, 7) plus a per-tribe base
  (tribe+0x921), at most 200. A tribe flag (tribe+0x941 bit 6) also stops it. At the cap, `breed` is reset to 0,
  not kept full.
- **The per-tribe base is a flat, hardcoded 6** [exe, confirmed 0x42B428]: `load_level` writes `tribe+0x921 = 6`
  for all 4 tribe slots unconditionally, in the same small init loop (stride 0xC65) that resets other per-tribe
  fields on every level load - not read from the level file, not a `constant.dat` entry (unlike every other hut
  number in this section), and identical whether the tribe is human, AI, or unused. So a tribe's real population
  cap is always `min(200, 6 + sum(hut supply))`, 6 higher than what the huts alone would suggest - a brand-new
  tribe with **no huts at all** can still breed up to 6 people before `can_breed` ever blocks it (there is of
  course nowhere to put them without a hut, but the cap check itself does not know that). With two small huts
  (supply 3 each, "visible" capacity 6), the true cap is 6 + 6 = 12: population keeps growing past 6 - 8, 9... -
  until it actually reaches 12, which reads as breeding being faster/longer than the hut count alone implies if
  the base is not accounted for. This resolves the "per-tribe base capacity (tribe+0x921)" item that was
  previously on the open-questions list.

Time to one brave, at 12 turns per second, with the file's values (`SPROG_TIME` 4000 / 3000 / 2000):

| `P` (band) | Small, empty | Small, 3 inside | Medium, 5 inside | Large, 7 inside |
|---|---|---|---|---|
| 0-8 (30 %) | 2376 turns, 198 s | 596, 50 s | 300, 25 s | 152, 13 s |
| 39-48 (60 %) | 398 s | 100 s | 50 s | 25 s |
| 89-98 (110 %) | 732 s | 183 s | 92 s | 46 s |
| 189+ (200 %) | 1333 s | 333 s | 167 s | 83 s |

The `SPROG_TIME` comment in the file ("X 0 - 0.5, 1 - 1.0, 2 - 1.5, 3 - 2.0") matches the step: it is
`(inside + 1) / 2` per turn on average.

### Growth
```text
every 16 turns, per hut whose type has a next size (small -> medium -> large):
    if inside == 0: stop                                   # grow is kept
    grow += 8 * inside
    if grow >= 2400:
        grow = 2400
        if placement_check(hut):                           # 0x40B4F0, probably the bigger footprint
            create the next size on the spot as a construction site (class 2, its shape seeded with 100 wood)
            move the people inside into it
```
- The new site starts with one load (100 wood). With `WOOD_HUT_2` / `_3` 300, braves bring 2 more loads.
- When the placement check fails, the counter stays full, and another branch runs every 128 turns, probably a
  retry (not traced).
- A large hut has no next size and never grows.

Time to start growing, at 12 turns per second:

| Inside | 1 | 2 | 3 (small full) | 5 (medium full) | 7 |
|---|---|---|---|---|---|
| Turns | 4800 | 2400 | 1600 | 960 | 688 |
| Seconds | 400 | 200 | 133 | 80 | 57 |

## Training buildings [exe]
Training buildings (building types 5-9, type flags +0x48 bit 0; not houses, types 1-3) train the people inside
into the type's output person (+0x31):

| Building type | Output | Slots (+0x20) | Cost constant (human / computer) |
|---|---|---|---|
| 5 temple | 4 preacher | 5 | `HUMAN_TRAIN_MANA_PREACH` 3500 / `CP_` 1000 |
| 6 spy training | 5 spy | 5 | `HUMAN_TRAIN_MANA_SPY` 4000 / 1000 |
| 7 warrior training | 3 warrior | 5 | `HUMAN_TRAIN_MANA_WARR` 3500 / 1000 |
| 8 firewarrior training | 6 firewarrior | 5 | `HUMAN_TRAIN_MANA_SWARR` 4000 / 1000 |
| 9 reconversion | 2 brave | 1 | none (person type 2 has no cost: free) |

Trainees queue outside and go in one by one, at least 16 turns apart, until the 5 slots are full: up to 5
people train together and come out together (see "The queue at the door"). This contradicts the [player] note
"one at a time" that our spec follows; settle it in the game.

Values are the file's; the exe defaults of `HUMAN_`/`CP_TRAIN_MANA_*` and `TRAIN_MANA_BAND_*` are all 0.

### The trainee is replaced, not changed
Training never changes a person's type. When the training building has the mana, every occupant that is not
already of the output type is deleted (`remove_person_from_hut` 0x407490, then 0x436CA0, then `delete_unit`
0x4EF180), and new persons are allocated (`alloc_unit(1, type, tribe, door)`, 0x406190): new unit ids, new
records with the type's full life, at the door. So nothing of the old person (life, statuses, kills) carries
over, except:
- its queued orders: if an occupant has queued command groups (+0x8B, 0x43B120), they are given to the new units
  (0x436D00); otherwise each new unit gets a fresh group with one move order (kind 3) to a point one cell
  (0x200) in front of the door (0x436C20, 0x438730);
- the ghost flag: if any occupant is a ghost (+0x10 bit 0x800), every new unit is a ghost (and translucent for the
  player's tribe, +0x36 bit 0x40).
If the unit pool is full before all are allocated, the ones made are deleted and nothing happens (retried later).

### Cost
```text
points = sum over occupants whose type != output of CONV_<type>     # person table +0x1F
n      = points / CONV_<output> if points >= CONV_<output> else 0    # people made of the output type
extra  = points - n * CONV_<output>                                  # braves made from the leftover points
cost   = TRAIN_MANA[output] * n * BAND[count[output]] >> 8           # min(cost, 0xFFFF)
                                                                     # BAND is 8.8: the file % converted at load
TRAIN_MANA = HUMAN_TRAIN_MANA_* if tribe controller (+0xC1F) == 2 else CP_TRAIN_MANA_*
count[output] = the tribe's people of the output type (tribe +0xA27, rebuilt each turn)
```
- `0x41B0C0` "train_cost(building, &cost, type, n)": returns `stored >= cost`.
- Bands (`TRAIN_MANA_BAND_*`, percent constants): 0-3 → 100 %, 4-7 → 125 %, 8-11 → 150 %, 12-15 → 175 %,
  16-20 → 200 %, 21+ → 250 %, by the number of that specialist the tribe already has.
- File `CONV_<PERSON>` are all 1, so `n` is the number of occupants not already of the output type and `extra`
  is 0: one brave in, one specialist out. With the exe defaults (brave 1, warrior / preacher / spy 3, firewarrior
  6) it would take 3 braves for a warrior and 6 for a firewarrior.
- With one trainee inside, `n` is 1: a human's warrior costs 3500 while the tribe has 0-3 warriors, 4375 with 4-7.
- It is recomputed when someone enters (0x407150) and every 16 turns (`class_counter & 0xF == 0`) while training.

### Mana flows into the building, then is spent at once
The training building has its own store (`stored` u16 +0x98) and a target (`cost` u16 +0x96). Training is on
while bit 0x80 of +0x9C is set: set on entry when `n > 0`, cleared by `remove_person_from_hut` (0x4075F1) and on
entry when `n == 0` (0x4073FC).
```text
distribution (every turn, per tribe, 0x41A590), before the spells:
    for each training building (type flag bit 0) of the tribe:
        if not training: give min(stored, 100) back to incoming          # 100 per turn, until empty
        else: list it
    share = (incoming / 2) / listed                                       # half of incoming, split evenly
    per listed building: give = min(share, cost / 32, cost - stored)      # negative when stored > cost
                         stored += give; incoming -= give
                         if give <= 32: +0x14 bit 0x1000 (probably "short of mana" for the panel)
    ... spells charged from incoming (see Distribution) ...
    controller type 1 (computer): stop here, the rest goes to its bank (corrected 2026-12-08: this first pass
        runs for every controller; only the spells and the second pass are human-only)
    if no spell needs mana: second pass, over the training buildings with stored < cost,
        share = incoming / count, give = min(share, cost / 32, cost - stored)
    if incoming < 0 (casts): training buildings give back up to -share each

training building, every turn (0x405B80):
    if training and stored >= cost:
        stored = cost; make n specialists and `extra` braves (see above); delete the converted occupants
        unless an occupant is a ghost:
            stored = 0 (a controller type 1 tribe gets it back: add_mana(stored), 0x406218)
        cost = 0; +0x9D bit 0x4; +0x7E = turn
```
- So the mana is taken along the training, from each income, never from the bank. Ghost trainees still wait
  for a full store but do not empty it.
- Cancelling (everyone leaves): the stored mana goes back to the tribe at 100 per turn; nothing is lost.
- Time: incoming is non-zero only on income turns (every 16 turns) and reservoir turns, and a training building
  gets at most `cost / 32` per pass. So at least 32 income turns, 512 turns (43 s), while spells are still
  charging; 16 income turns, 256 turns (21 s), when every spell is full and income is large enough. A slower income
  (half of it shared between training buildings) stretches it. Estimate, not measured.
- Worked example, estimate: a human with 432 income per 16 turns and one warrior training building at work (3500):
  the first pass gives min(216, 109) = 109 per income, so 33 incomes, 528 turns (44 s), while spells charge.
- `CONV_TIME_TEMPLE/SPY/WARRIOR/SUPER/RECONV` (building table +0x2C, exe 32) have no reader found. The file's
  `CONV_TEMPLE`, `CONV_SPY`, `CONV_WARRIOR`, `CONV_SUPER` (4000) and `CONV_RECONV` (128) match no exe constant
  name, so they are probably ignored.
- A shaman entering a full building pushes one occupant out (0x4071AD).

### The queue at the door
The "go into a building" order (person state 0xA or 0xE, current command kind 8 on the building) runs 0x434610,
sub-state +0x2D. Buildings with type flag +0x48 bit 0x800 have a queue: the training buildings (types 5-9) and the
boat and airship huts (13-16), not the houses. The queue is a linked list: head person id at building +0xA2, next
at person +0x85, the person's rank at +0xAA, person +0x14 bit 0x20 while listed.
```text
sub 0 (start): target = building (+0x89), timeout +0x70 = 256
    already listed (+0x14 bit 0x20)     -> sub 3 at its rank
    standing at the building, queue empty, inside (+0xA6) < slots and entering (+0xAD) < slots -> sub 4
    else walk to the door point (0x4044B0) -> sub 1
sub 1 (walking), every 2 turns:
    queue building, within 0x538 (2.6 cells, per axis) of the door point,
    and (queue not empty or inside >= slots or entering >= slots) -> sub 2
    within 0x70 of the door point -> sub 4
sub 2: append at the end (0x409B10), rank = last rank + 1, walk to the spot of that rank -> sub 3
sub 3 (queued, +0xC bit 0x200000):
    if inside < slots and building gate +0xAB == 0 and I am the head and not walking:
        +0xAB = 16; -> sub 6 (walk to the door point; within 0x70 -> sub 4)
    moving up: when the countdown +0xA9 reaches 0, the one behind gets +0xA9 = 2, my rank = rank of the
        one ahead + 1, walk to that spot: the queue moves up as a ripple, 2 turns per rank
    at my spot, every 16 turns: if I am already of the output type (+0x31) and the one behind is not,
        swap places (so people to convert pass those who would come out unchanged)
    not at the spot: re-walk; while walking +0x70 counts down, at 0 restart (sub 0): 256 turns (21 s)
sub 4/5 (entering): inside < slots: walk in (0x404420), entering count +0xAD += 1 (up to 120; more than
    slots at once sets building +0x14 bit 0x40); every 2 turns, within 0x70: enter_building (0x407150)
    building full: queue building -> sub 8, 9 (back to the door point, then sub 0: queue again)
```
- Admission gate +0xAB: set to 16 when a head is admitted, 12 when anyone leaves (`remove_person_from_hut`
  0x40778C, also the converted occupants of a finished training), minus 1 per building turn (0x4032E0). So one
  person every 16 turns (1.3 s) while there is room, 12 turns (1 s) after someone came out.
- Capacity: `inside < slots` (type +0x20, 5 for types 5-8, 1 for the reconversion building 9), checked by the
  head (0x434AC1) and again on entry (0x4071A5). So 5 trainees can be inside, admitted 16 turns apart, and the
  cost is recomputed on each entry with `n` = all of them (`TRAIN_MANA × n × BAND%`); they all come out at
  once. Not seen in game: with a training at 500 turns, a queue of 5 fills the building in 64 turns.
- Leaving the queue: any other order ends state 0xA/0xE; the queue rebuild (0x409580, run every turn by queued
  people not in sub 3) unlinks anyone no longer queued for this building, stores the first freed rank in
  building +0xAC and sets +0x9C bit 0x2000; the next queued person to run sees the bit and starts the ripple at
  that rank (0x43475D). A finished training sets the bit as well (0x4065E4).
- Entering jam: +0xAD counts people walking in; +0xAE (16 turns) resets it to 0; while +0x14 bit 0x40 is set it
  drops by 1 every 8 turns instead, and newcomers queue instead of going straight in.
- Spots (0x409710(building, rank, &pos)): start at the door point (building pos − shape origin × 256 + door
  offset × 64, 0x4044B0), snapped to 64 units inside the edge of its cell, facing along the wall (the quadrant
  from the door to the building, turned by 90°). Then `rank` steps of 0x80 (a quarter cell, 4 spots per cell):
  each step turns towards the building when that cell is not footprint (shape mask bit 0x1), otherwise goes
  straight, and turns away when the next cell lacks mask bit 0x4 (the ring around the footprint). So the queue
  hugs the building, going round it from the door. What happens past one lap, and off the mask grid: not traced.

### Training speed and shaman stationing [exe]
Traced 2026-12-08.
```text
cost = TRAIN_MANA[out][HUMAN_ if controller == 2 else CP_] * n * BAND[count_out] >> 8
on every turn with incoming != 0 (income every 4 turns, and reservoir drip turns):
    k = the tribe's training buildings that are training
    pass 1, every controller: give = min((incoming * 128 >> 8) / k, cost >> 5, cost - stored)
    computer (controller 1): the rest goes to its bank; no spells, no pass 2
    human: spells, then pass 2 only when no spell is charging: min(incoming / k, cost >> 5, cost - stored)
building turn: stored >= cost -> convert; a computer tribe gets `stored` back (add_mana), stored = 0
time ~= 4 turns * ceil(cost / mana per pass)
```
- A computer tribe trains at the speed of its income, not its bank, and the 1000 mana comes back when the
  specialist comes out: training costs it time only. One warrior (CP cost 1000, cap 31 a pass) takes at least
  33 income turns, about 132 turns. The measured level-1 times fit: 130 (half-income above the cap), 250 (red's
  gain 32, so 16 a pass, 63 passes) and 286 (about 14 a pass, 72 passes); the +1000 refund shows in red's bank.
- A human warrior (cost 3500, cap 109 a pass) takes at least about 132 turns on pass 1 alone and about 68 with
  pass 2 every time; the measured 100 turns needs pass 2 on some income turns (the split is not measured).
- `MANA_F_TRAINING` plays no part in training speed (only in a max() at load).

**A computer shaman stationed by a tower** comes from the script command `STATE_SPELL_DEFENCE x z ON`, not from a
guard task. Each turn, for a computer tribe with the flag on, a live shaman free to act, and no "get wildmen"
task running (inferred task 2), a routine searches 9 cells (centre, then a square spiral) around the
point, one cell per turn, for an own drum tower that is not under construction and that she can reach: she
enters it (evicting the first occupant if it is full). If there is none, she walks to the first reachable cell
of the same 9 and stays there. The whole search restarts every 256 turns. A damaged tower goes back to building
state 1, so she stands beside it until the next restart after the repair, then goes back in. Level 25's red script
puts its spell-defence point on its drum tower.

**Level 2 (prediction from the script, not measured).** Only green (tribe 3) has units: 11 braves, 6 warriors, a
shaman, a warrior hut, 3 large huts and a drum tower. The 6 warriors start placed (1 in the tower, 2 at a marker,
3 between two markers). No `PREF_*` attribute is set, so native training never starts; the script's only training
is "every 64 turns, if more than 10 people and fewer than 2 warriors, train 2 - warriors". So green trains nothing
until blue has killed at least 5 of its warriors, then about 132-170 turns per warrior, probably overshooting to 2
or more as on level 1. It also stations its shaman at (25, 65) and may build a second drum tower there.

### The panel's training bar
The building panel (`draw_ui_panel` 0x504BC0, switch on the panel kind: training buildings are kind 5, case
0x504FDD) shows the building's slot icons and one progress bar:
```text
if building.training (+0x9C bit 0x80):
    value = stored << 12, max = cost << 12                # +0x98, +0x96: the bar is stored / cost
    blocked = building +0x14 bit 0x1000                   # set when its last share was 32 or less
else: no bar
```
- The bar (0x505604): a 5 px tall box as wide as the panel's content (the slot icons row), filled with palette
  0x9A, edged with 0x9D (top, left) and 0x96 (bottom, right), the health bar's colours. The fill is 3 px tall.
- Fill: `value × W / max` pixels in the player's tribe colour (0x5A89CC + 5 × tribe), W the inner width.
- When `max` is far above `W`, finer layers are drawn first (colours 0xF0 − k, up to 0xEF): layer periods
  `p, p × W, ...` below `max`, each `(value mod p) × W / p` long. They run ahead of the main fill, so the bar
  visibly moves even when one income adds less than a pixel (reading of 0x50575A-0x505817, not seen in game).
- Blocked: the fill is drawn only on the frames where the global blink 0x897989 is set, so the bar blinks while
  the building gets 32 mana or less per pass: a cost below 1056 (any computer player, 1000), or a small income
  split between many training buildings and spells.
- The bar jumps on income turns (every 4 turns) and stays still between them.

## Prayer at triggers [exe]
Totems, stone heads and other prayer places are driven by the level's trigger on their cell (class 6, type 6;
level-format.md "General (6), model 6, trigger"). The trigger handler (`FUN_004fb270`) switches on `TriggerType`:

| `TriggerType` | Path |
|---|---|
| 0 proximity, 3 shaman proximity, 5 shaman only, firing brings an Angel of Death | prayer gauge, below (3 and 5 count only shamans) |
| 1 timed | a counter +1 per call, fires at `TriggerCount` |
| 2 player death | its own check (0x419480 with `TriggerCount`) |
| 4 library (vaults) | its own branch (0x4FB813), not traced |

### The gauge
```text
every 4 turns (class_counter & 3 == 0):
    count[tribe] = people of each tribe praying within (2 * CellRadius + 1)² cells of the trigger
    n = min(max over tribes of count, C)                  # C = TriggerCount
    if n > 0:
        gauge += C² / (C − n + 1)²                        # integer division
        if gauge >= PrayTime * C²: gauge = PrayTime * C²; the trigger fires
    else:
        gauge = max(0, gauge − C²)                        # linear drain
```
- A unit counts if it is a person of a tribe and in the prayer state (0x4F62C0 with 0x1B); for types 3 and 5,
  only shamans.
- With `PrayTime` 0 the trigger does not use the gauge: it fires on presence alone (walk-in triggers).
- There is one gauge per trigger, not per tribe. The tribe with the most prayers drives it (the lowest tribe
  index on a tie), and its index is kept at trigger+0xA0.
- Speed: at full count (`n >= C`) the gauge gains `C²` per update, so it is full after `PrayTime` updates, i.e.
  `PrayTime × 4` turns or **`PrayTime / 3` seconds**. Each missing prayer divides the speed by `(C − n + 1)²`.
- Draining takes the same time as filling at full count.

Example, a totem needing 8 (C 8) with `PrayTime` 64 (level 3's stone head):

| Praying | Gain per update | Speed | Time to fill |
|---|---|---|---|
| 8 or more | 64 | 100 % | 256 turns, 21 s |
| 7 | 16 | 25 % | 85 s |
| 6 | 7 | 11 % | 3 min 15 s |
| 5 | 4 | 6 % | 5 min 41 s |
| 4 | 2 | 3 % | 11 min 23 s |
| 1 | 1 | 1.6 % | 22 min 45 s |

At full count, the levels' totems (`PrayTime` 15-1000) take 5 s to 5 min 33 s, and the shaman-only triggers
(5-35) take 1.7 s to 12 s.

### Level triggers: walk-in, timed, tribe gone, firing and re-arming [exe]
Traced 2026-12-08 (per-turn handler and loader). Trigger fields: `TriggerType`, `CellRadius`, `RandomValue`,
`NumOccurences`, `TriggerCount`, `ThingIdxs` (10), `PrayTime`, `StartInactive`, `CreatePlayerOwned`,
`InactiveTime` (0 is replaced by `TRIGGER_REACTIVE`, 768). The loader forces every trigger's owner to tribe 0.
All triggers are skipped while the "landscape shaping" flag is set.

```text
types 0/3/5, every 4 turns:
    square = (2R+1)² cells around the trigger (R = CellRadius)
    if PrayTime == 0:   count[t] = people of tribe t on the square, not ghosts      # walk-in, no prayer needed
    else:               the same, but only people praying there (order kind 0x1B); when a head stands on the
                        cell, the square is moved R cells toward the head's facing
    (types 3/5: shamans only)
    gauge as in "The gauge"; with PrayTime 0 the cap is 0, so any person present fires on this update
type 1, every turn: counter += 1; fire when counter >= TriggerCount
type 2, every turn: fire when tribe TriggerCount is gone: its slot is not in play, or its defeat timer > 96
    defeat timer (every 16 turns): set to 1 when the tribe's person count reaches 0, then +16 per run
    -> a type-2 trigger fires about 96 turns (8 s) after the tribe is found eliminated
```
So walk-in versus prayer is decided by `PrayTime`, not by the trigger having no object: of the 29 triggers with no
linked object in the shipped levels, only 2 are real walk-ins (level 9, type 0, `PrayTime` 0; level 18, type 2,
red gone, reveals the map). The other 27 have `PrayTime` 20-222 and need praying people (probably only fired by a
script's `TRIGGER_THING`, inferred). No level uses type 1.

Firing:
```text
if "fire requested" (set by the script's TRIGGER_THING on that cell, or by a preacher's handler): fire
elif RandomValue != 0: a ready trigger fires with chance 1 / RandomValue
type 3: first a 51-turn countdown plays the head's "fired" animation; it fires 50 turns later
after firing: gauge = 0
    NumOccurences > 0: -= 1; at 0: delete every target no other trigger links to, then delete the trigger
    NumOccurences == 0 (unlimited) or still > 0: re-arm
        first time only: PrayTime += InactiveTime / 4
        disable; re-enabled 1 turn later; the turn after that clears the request, the gauge and the counters
    NumOccurences < 0: disabled for good (the trigger stays)
```
- `NumOccurences` 0 means **unlimited**, not "once".
- `InactiveTime` is not a lock-out: it lengthens the prayer needed after the first firing by `InactiveTime / 4`
  gauge updates (`InactiveTime` turns at full prayer). A repeating timed trigger fires every `TriggerCount + 2`
  turns.
- `StartInactive != 0` starts the trigger disabled and it never fires: every write of the enabled bit was
  enumerated (the loader, the defaults of a trigger created without a level record, the re-arm and its
  countdown), no script opcode enables a trigger, and `TRIGGER_THING` is only honoured while enabled (traced,
  "Cheat flags"). No shipped level uses it.
- `CreatePlayerOwned`: each clone takes the driving tribe (+0xA0) when that is set, else the target's own tribe.

### A totem a trigger creates rises out of the ground [exe, files]
A trigger's targets are not on the map at level load. When the trigger fires, each target is copied into a new
thing at its own place. A stone head and the prayer trigger on its cell are two separate targets, so one firing
can bring up a whole new totem, ready to be prayed at. A stone head made this way (any time after the level's
first 2 turns) does not appear at once: it starts buried and rises.
```text
first turn:  depth by look: stone totem 700, stone head 600, any other look 550
             the winged death totem (look 5) first waits 128 turns (10.7 s), buried
every turn:  depth -= 3;  height = ground height under it - depth
every 32 turns of the rise: rock-rise sound (0x9F) and a damage pass on a building at its place
depth 0:     one last damage pass; the head switches to its normal per-turn state (talking, prayer looks)
```
- Rise time: 700 / 3 = 234 turns (19.5 s) for a stone totem, 200 turns (16.7 s) for a stone head, 184 turns
  (15.3 s) otherwise.
- The look comes from the trigger on the head's cell ("Scenery looks: plants and prayer heads"), and so does its
  animation: being woken changes nothing about it. A stone totem (shaman-only trigger) spirals its rocks when its
  own trigger fires: the look setter is called with "fired" set only there, just before the fire loop. A stone
  head nods, and a totem pole swings while prayed at. The tutorial's four heads are all stone totems. Not traced: which
  look a new head has on its first turn, when its trigger was created in the same firing (a head with no look
  yet rises from 550).
- The damage pass is the one a burnt-out ground fire makes on a building on its cell; how far it reaches is not
  traced.
- Not traced: whether the head can be prayed at, hovered or shown on the minimap while it rises. During the
  rise it carries a flag it drops at depth 0.
- **Going underground** uses the same machinery in reverse. Removing a head that stands alone on its cell
  (and is not rising) does not delete it: it switches to its sinking state, goes down 3 a turn from ground level
  to the same depth by look (700 / 600 / 550), then is deleted. The winged death totem waits 128 turns first
  here too, and the rock-rise sound and damage pass come every 32 turns. A used-up trigger deletes itself at the
  end of the turn it fires (after its last gift), and deleting a trigger removes the head on its cell, so **an
  exhausted totem starts sinking the turn it gives its last gift**, at the same time as a stone totem's spiral:
  234 turns (19.5 s) for a stone totem, 200 (16.7 s) for a stone head, 184 (15.3 s) otherwise. (Ours: turn 2 s,
  hold 1 s, sink 4 s, worship.md.)
- **Dust while rising and sinking.** It is not spawned by the head's own logic but by the model drawing code,
  every drawn frame, for any object carrying the "moving through the ground" flag (`+0x14` bit 0x400000). The
  head sets this flag for the whole rise or sink (after the winged death totem's wait) and clears it when done; a
  building sinking into the ground sets it too.
  ```text
  per drawn frame of such an object (so only while it is on screen):
      ground = ground height under the object's position
      for every second point of its model (odd or even points, alternating each frame), at most 2 bursts:
          if ground - 300 < point height <= ground:          # a point just under the ground line
              at the point's map position, height ground - 32:
                  skip if a dust burst (7/0x33) already stands in the same 128 x 128 square
                  skip if the 7/0x33 pool is full
                  create a dust burst 7/0x33 ("rein rock debris"), +0x14 |= 0x400, +0x3B = 232
  ```
  7/0x33 is the reincarnation pillars' dust: a 20-turn alpha sprite burst at ground − 112 (hfx 1160-1179, see
  "Rock debris" under Volcano). So the dust appears all round the base, where the model meets the ground, and
  follows its outline: a ring of up to 2 new bursts per frame, for as long as the head moves.
- Not traced: a second variant of the same drawing code, for objects with bit 0x200000 (set by the scenery class
  init and one other place).
- Heads placed at level load and not targeted by any trigger stand at once, with no rise.

The tutorial (`levl2079`) chains its totems this way [files]. A walk-in trigger with no thing on its cell (one of
the markers the tutorial script fires) creates the first head and its shaman-only trigger (`PrayTime` 10); being
a trigger target, this first head rises out of the ground too. The script (`cpscr057`) fires that marker from its
`EVERY 64 4` block, once its opening steps are done, long past the level's first 2 turns, so the first head rises
exactly like the three after it, and the flyby started on the same line shows it coming up.
Praying there creates three more heads at once, rising the same way, each with its own shaman-only trigger
(`PrayTime` 15). Each of those teleports the shaman (effect 88) elsewhere when it fires; one also gives a small
hut and six braves. So praying at the first totem raises the other three. Levels 10, 20 and 23 chain heads the same way (level-format.md "What
triggers stand on").

### The vault (`TriggerType` 4, "library") [exe, measured]
Traced this session (previously "not traced" above) and checked live with `pyramid_fight_watch.py` against level 1's
pyramid of knowledge - this is the answer to TODO.md's "check `PrayTime`'s unit and the drain speed in the game"
for vaults specifically.

- The type-4 branch of the trigger handler (`0x4fb813`) does its own preamble - record the driving tribe at
  `trigger+0xA0` from a global per-tribe loop counter, then validate a single referenced object (`trigger+0x92`) is
  still a live, intact building in the right state - **but `trigger+0x92` is the vault's own BUILDING id, constant
  for the trigger's whole life, not a tracked "current occupant" person id** (an earlier in-session reading of this
  preamble guessed the latter; live data disproved it: the object at `+0x92` was unit #628, person-type byte 18 -
  `docs/unit_types`'s building type 18, "vault" - sitting still with `hp0`, `tribe255`, the whole session, including
  before the shaman ever started walking there). Who is actually praying is tracked by the gauge engine below, not
  by this field.
- Past that preamble, a vault falls into the **same shared gauge engine as totems** (the gauge table, `+0x72`'s
  10-slot occupant array, the `+0x96`/`+0x9A` counter/cap and `0x4fbd20`'s add/remove calls) - this is literally the
  totem formula above with `C` (`TriggerCount`) at its degenerate value of 1 (one shaman slot), which collapses
  `C²/(C−n+1)²` to exactly 1 (full speed) whenever she's praying there and 0 otherwise - no vault-specific math.
- **Live-confirmed, cleanly**: `trigger+0x96` (gauge) rose by exactly 1 every 4 turns, 32 times in a row with zero
  gaps or skips, until it hit `trigger+0x9A` (cap) = 32 and stopped. 32 turns × 4 turns/step = 128 turns = 10.67 s
  at 12 turns/s - matches "`PrayTime / 3` seconds" above exactly (`PrayTime` = 32 for this vault, cap = `PrayTime`
  directly since `C² = 1`). **`PrayTime`'s unit is confirmed the same 4-turn tick as the totem formula, not
  something vault-specific** - answers the open-populous question directly.
- Before the gauge itself starts moving, there is real travel time: the order (self-issued? by the player - not
  traced which) appeared on the shaman (`+0xA7` order-kind-cache = **33**, a correction/addition to "Order kinds"
  above where 33 was only guessed as preacher's own "PREACH" banner - live, a shaman walking to and entering a
  vault of knowledge carries the same kind-cache value, so kind 33 looks like a shared "stand and perform a
  stationary ritual at a target building" primitive, not preach-specific; traced 2026-12-08: kind 33 is the
  shaman's vault order, see "Vault order, guard-post groups and the multiplayer flag") 36 turns (3 s) before
  the gauge took its first step, consistent with "fills ... while she prays at the door" (worship.md) rather than
  from the moment the order was given.
- Not measured live this session: the drain rate with nobody praying (no drain happened in this trial - she
  prayed straight through to full). Not in doubt statically though: "The gauge" above already traces the drain
  branch as a flat `gauge -= C²` every 4-turn step (not the `(C−n+1)²`-divided partial-attendance rate, which
  only applies to filling), and this vault is confirmed to run the same shared code with no vault-specific math
  - so a vault drains at the same `C²`-per-step rate as a full-staffed fill, same as any totem, without needing
  a separate live trial.

### The reward icon over a vault [exe, measured on level 1]
The icon floating over a pyramid of knowledge is not drawn by the building. It is a separate thing, the
**discovery marker** (class 6 type 10), with a second thing under it for the **glow** (class 6 type 8).

Where the markers come from (level load, 0x485C82):
```text
for each discovery (class 6 type 2) in the level file:
    copy kind (+0x7C: 2 building, 6 mana, 11 spell), reward index (+0x74), availability (+0x80)
    if availability == 1 (permanent) and the game mode byte is not 3:
        create a marker (class 6 type 10) at the discovery's position, with the same kind and reward index
```
The discovery itself stays dormant (state 0, never processed) until its trigger fires; only the marker shows.
In the campaign, permanent discoveries are exactly the vaults' rewards (level-format.md "Vault of knowledge"),
so every vault, and only vaults, gets an icon. Totem rewards (`Once`) get none, which matches the player's
report that a totem's tooltip does not name its reward either (only a pyramid's does); whether the tooltip reads
the marker is not traced.

Marker, first turn of its state 8 (0x4FC570; it redoes this when the thing is moved):
```text
sprite = icon of (kind, reward)                     # table below; draw class 0 = a plain hfx billboard,
                                                    # one fixed frame, no animation
show it (clears drawable flags 0x10 and 0x80 at +0x35, sets 0x8000)
thing on its cell:
    a vault (building 18)  -> position = the vault's slot-1 point (0x404540), height = ground there + slot offset
    a class-9 shape        -> its point (0x4B9FC0); anything else -> its door point (0x4044B0)
    nothing                -> its own position, height = ground + 800
glow = new class 6 type 8 at the same place, tribe 255:
    draw class 0x2B, sprite hfx 1417 (an animated billboard), +0x14 |= 0x400, +0x3B = 1
    a dynamic ground light on it (0x4010B0 with 4, 4, 0; a shot uses 2, 4, 0)
glow height = marker height - 80                    # kept every turn while the marker lives
```
Neither moves afterwards: the icon does not bob or turn. The glow's own per-turn (state 9, 0x4F1530) does nothing
here (it only follows a parent linked at +0xA4, which is 0).

| Reward kind | Icon (hfx0-0.dat) |
|---|---|
| spell (11) | spell table +0xE: models 1-17 -> 1057-1073 in order, 18 -> 1056 ("?"), 19 -> 414, 20 -> 415, 21 -> 1074 |
| mana (6) | 1056, a small "?" |
| building (2) | building table +0xA: huts 1-3 1075, drum tower 1076, warrior 1077, firewarrior 1078, temple 1079, spy 1080, boat huts 1081, airship huts 1082, guard post 1083, others 1075 |

- The icons are the panel's white spell and building glyphs (sprites.md "1028-1083"), 28 × 25 pixels for a
  spell, about 22 × 23 for a building, not the cursor's icons (`POINT0-0.DAT`).
- The glow is a 16-sprite alpha run, hfx 1417-1432 (81 × 68): a white core whose fringe cycles yellow, red, blue,
  green and back to yellow. Its draw class has animation kind 1: the clock `+0x37` gains 4 per drawn frame (not per
  turn) and wraps at 4 × 14, so it loops with the frame rate; which of the 16 sprites it shows per clock value is
  not traced. Seen in the game from far away: a yellow blob high over the vault.
- Measured (level 1, live): vault at ground 75; its dormant discovery at 875 (ground + 800); the marker at 1147,
  so the slot-1 offset of a vault is 1072; the glow at 1067; the marker 14 units
  from the vault's own position (the apex). Level 1's vault teaches building 7 and the marker had sprite 1077.
- 1072 is the slot height byte of the vault's shape × 16, not read from the pyramid model. Heights are terrain
  units (256 a cell), so it is 4.19 cells, not 2.1. The pyramid is drawn 1023 high (see "Model size"), so the icon
  sits 49 units (0.19 cell) over its apex and the glow 31 under the icon, 18 over the apex.

When the vault is used (trigger fire, 0x4FBA90; static, not seen live):
```text
the trigger clones its dormant discovery (new class 6 type 2, state 4, per turn 0x4FACF0) and, as it has a
driving tribe: clone.tribe = that tribe, countdown +0x7A = 82, hide delay +0x7F = 6, sound 0x70
if the trigger is used up (NumOccurences reaches 0): its dormant targets are deleted
    deleting a discovery also deletes the first marker with the same kind and reward index, and its glow
clone, first turn: the same icon, place and glow as a marker
clone, after 6 turns: drawable flag 0x10 set; for the player's tribe the discovery cinematic starts
    (0x481550, see "Reference" 0x482290 / 0x4839F0); its glow is deleted
clone, after 82 turns (6.8 s): the reward is granted, then the clone is deleted (and any marker left for it)
```
- So the marker and its glow go on the turn the vault fires, and a second icon and glow (the clone's) stand in
  the same place for 6 turns (0.5 s). Whether the clone's icon is really drawn is not settled: it keeps flag 0x80
  at +0x35, which the marker clears; the renderer tests 0x80 (draw_polygons 0x4697CC) for a different draw path,
  not traced.
- A discovery can also be picked up on its own (state 4, every 4 turns): a person of a tribe on its cell whose
  current order is kind 29 (0x4F62C0) takes it, with the same sound 0x70, a 1-turn hide delay and the 82-turn
  countdown. A dormant vault discovery never runs this.

### Discovery cinematic: the reward flies to the panel [exe]
When the player's tribe gets a discovery (6 turns after the vault fires, "The reward icon over a vault"), the game
plays a screen-space cinematic: a building's model breaks into its faces and rebuilds itself in front of the
camera; a spell's glyph flies to the screen centre and on to its panel button. Traced statically, not checked
live; addresses in "Reference".
- **Timing is per drawn frame**, not per game turn: every stage length, speed, spin and fade below advances once
  per frame (the driver runs from the draw loop), so the cinematic is faster on a faster machine. While paused it
  stops moving but is still drawn. Frame counts are given as such; seconds depend on the frame rate.
- Kind of reward: building (2) -> the building cinematic, plus the sparkle burst; spell (11) -> the spell
  cinematic, plus the sparkle burst; anything else (mana) -> a swirl of sparkles only (0x4815A0, not traced here).
- **Start point**: the discovery's screen position (the icon over the vault) if it is drawn inside the 3D view;
  otherwise the centre of a panel widget rectangle (which one is not traced).
- **Target**: the centre of the reward's panel button, from the panel layout (fractions of the screen size): a
  building's slot is building table `+0xE` (huts 2, drum tower 3, temple 4, spy 5, warrior 6, firewarrior 7, boat
  hut 8, airship hut 9, guard post 10); a spell's is the panel slot holding that spell. The game switches the side
  panel to that page first (building page, spell page) so the button is on screen.
- **When the flight reaches the button** (stage 4 of either cinematic), the discovery's 82-turn countdown is cut
  to 1: the reward lands the turn after the animation arrives, not 6.8 s after the vault fired. At the end the
  panel stays forced open 4 more turns.

Building (0x4819C0 init, 0x4839F0 per frame):
```text
mesh = building table +0x0 (objs0 index): huts 107/108/109, drum tower 79, temple 95, spy 91, warrior 103,
       firewarrior 99, boat hut 83, airship hut 87, guard post 7
one piece per face of the mesh; each piece: tumble angles a, b, c = random 0..2047, yaw 0, yaw rate random 0..33
view: orthographic, screen = centre + model × scale / 256; model spun about its vertical axis by `spin`, tilted
       by `tilt`; faces textured (tinted with the player's colour where the texture is), two-sided
start: scale 8, tilt 0x600, spin 0, centre = start point; sounds 0xCC and 0xCB (circling the listener)

stage 1, 19 frames (fly out):  sound 0xCE on the first frame; spin speed 0x38 (56/2048 a frame)
    each frame, eased linearly over the frames left (x += (target − x) / frames_left):
        spread radius 0 -> 700 model units, scale 8 -> 40, centre -> screen centre, tilt 0x600 -> 0x7A4
    every piece sits `radius` out from the model centre (horizontally, in the direction of its first vertex,
    turned by its yaw) and tumbles about its own centre: a += 2·(i mod 16) + 2, c += ((i+5) mod 16) + 1,
    b += 2·((i−7) mod 16) + 2, yaw += its rate (all mod 2048)
stage 2, 23 frames (assemble): each piece's radius and yaw ease to 0 and its tumble angles to 2048 (a whole turn):
    the faces fly back into place and the building is whole at the end
stage 3, 31 frames (show): the whole mesh; spin speed starts at 0xB6 (182) and drops by 8 a frame (to −66):
    it turns fast, slows down and starts to turn back
stage 4, up to 101 frames (to the panel): sound 0xCD; side panel to the building page; spin speed −6 a frame
    down to −273
    frames 0-11: the whole mesh
    from frame 12: the faces peel off one by one as they pass the depth peak of the turn (at most 4 a frame);
        a released face keeps its orientation, tumbles faster, shrinks to nothing and travels in a straight
        line onto the button in 10 frames
    frame 16: a 6-frame sparkle animation (hfx 1288-1293) starts on the button, 100 frames long
    frame 24: sound 0xCE stops
    every 20 frames from frame 22: a ring burst at the button (0x4811A0; draws nothing in this build)
    once every face is flying, the stage ends about 10 frames later
    end: the sparkle on the button replays for 4 frames
```

Spell (0x4841B0 init, 0x484320 per frame):
```text
sprite = the spell's panel glyph (spell table +0xE, hfx 1057-1074), drawn as one rotated, scaled quad
start: sound 0x71 (circling the listener); position = start point, scale 52/32 (1.6×), rotation 0
stage 1, 1 frame: aim at the screen centre
stage 2, 13 frames (to the centre): speed = distance × 36/256 a frame for frames 0-4, then × (11 − t)/7
    (at least 2): about 1.1 × the distance in all, a slight overshoot; scale grows to 256/32 (8×) by frame 4;
    rotation eases to 1934 by frame 8, then the spin drops by 51 a frame
stage 3, 4 frames: speed 2; spin −45 a frame
stage 4, up to 160 frames (to the panel): aim at the button; spin −28 once, then −34 a frame (halved at frame 6,
    then −22 a frame); scale −20 a frame down to 52/32; speed × 1.5 a frame up to 80 pixels a frame
    frame 4: the 6-frame sparkle (hfx 1288-1293) starts on the button, 100 frames
    when 3 × speed ≥ the distance left: side panel to the spell page, the ring burst, the discovery's countdown
    cut to 1
    when speed > the distance left: snaps onto the button, the stage ends; the sparkle replays 4 frames
```
- The spell path's only sound is 0x71. It never plays 0x72 ('discoend'), which belongs to the other swirl
  stages (mana and the shaman-death soul swirl).

Sparkle burst, with both (0x481490, run by 0x482290): 200 particles in one frame at the start point, each at
14-43 pixels a frame in a direction within ±45° of a common heading (the heading's screen direction is not
settled: its aim point is still 0 when they spawn), sprite hfx 1294-1299 (one in 16: 1288-1293) on a random frame
of 6, each in a random tribe's colour; 10 are removed per frame, so all are gone after 20 frames. Each leaves 3
fading trail copies (sprites 318-321, bank not identified) moving at 6/16 of its speed.

### Worship: totem re-arm, head damage, gift effects, cinematic, prison [exe]
Traced 2026-12-08.

**A stone totem that fires but is not used up** (`NumOccurences` > 1 or 0): it plays its spiral (to frame 49),
gives its gifts 50 turns later, and one turn after that, when it is re-enabled, **snaps back to its fresh pose at
once**: no reverse animation, no smoke (the dust seen while sinking is the 7/0x33 ground dust). `NumOccurences` < 0
leaves it disabled and twisted; on its last firing the trigger is deleted and the head sinks still twisted. Sound
0xC1 plays for any morphing head except look 1, totem poles included. The soft curve is exactly "The gauge"
formula.

**A head rising or sinking damages 3 × 3 cells**: every 32 turns, each building cell among the 9 takes a
quarter of its type's wear threshold (a building covering several cells is hit once per cell). When a head finishes
**rising** (not sinking) one final pass hits each building cell with the full threshold (one 100-wood loss),
deletes plans on the cells, and **sets every flammable tree or plant on the 9 cells on fire** (and ends ground
fires there).

**Gift effects a trigger releases:**

| Effect | Level | What it does |
|---|---|---|
| 5 burn cell | 9 | each turn sets the flammable scenery on its cell alight; placed on the trees around the totem, so praying burns them |
| 39 explosion 2 | 21 | cosmetic: hfx 1108 at ground height, 12 turns, sound 0xB2, a light; no damage |
| 91 statue to AoD | 5 | claims the winged-death head on its cell and spawns an angel of the **praying** tribe 600 above it; the totem shatters 2-3 faces a turn (sound 0xC5 every 4 turns) while the angel wobbles, then the angel climbs out (24 turns, sound 0xB2) and hunts |
| 92 fill spell one-shots | 22 | the owner's learned spells all get full charges (human tribe), or the bank is set to `MAX_MANA` (computer tribe) |

**Discovery cinematic details:** the spark trails are hfx0-0.dat sprites 318-321 by age (a 4-slot ring, each drawn
4 frames, slowing ×6/16 a frame). The burst heading points to screen pixel (0, 0), ±45° (the aim is filled in later
the same frame, so this is a bug that is the behaviour). When the reward is off screen the start is the centre of
the minimap. The mana and other-reward swirl (200 sparks, sound 0x71, target the shaman box): 1 frame
spawn at speed 14-27, 3 frames slowing, 16 frames steering to the view centre with a wobble, a drift right, then up
to 26 frames homing on the target (Spells tab, sound 0x72; sparkle at frame 4, ring burst at frame 10). Colours go
from random tribe colours to the player's over 16 frames.

**The imprisoned shaman (level 15) [measured start].** A shaman standing on a prison at load goes to person
state 42 instead of the reincarnation-site order (measured): she is an occupant of the prison and paces inside
it (waits 16-47 turns). Nothing else protects her. While a prison exists, **any Lightning cast by a tribe other
than the local player kills the local
player's shaman in state 42**, wherever it lands (the level's scripted execution). She is freed when the prison is
removed (it can be worn down, threshold 22 000; it never burns and whirlwinds skip it): she walks to its door,
stands 32 turns while every idle brave of her tribe around her kneels (worship, cap 200), then is released. Units
attacking the prison are released when it goes.

## Reincarnation sites [exe, measured]
No level file has pillars (scenery 12): the game creates them when the level loads, for each tribe that has a
site. The site (tribe+0x911) is on a cell centre; its height is kept at tribe+0x915.

### Pillars
| Slot | 0 | 1 | 2 | 3 | 4 | 5 | 6 | 7 |
|---|---|---|---|---|---|---|---|---|
| Offset (cells x, z) | 0, 3 | 2, 2 | 3, 0 | 2, −2 | 0, −3 | −2, −2 | −3, 0 | −2, 2 |
| Angle (2048 = full turn) | 0 | 256 | 512 | 768 | 1024 | 1280 | 1536 | 1792 |

- An octagon: 3 cells out on the axes, (2, 2) on the diagonals (2.8 cells). The offsets are a table at 0x5A9F10
  (in map-index units, 2 per cell). Each pillar sits on the centre of its cell, at that cell's ground height.
- Angle: `atan2(dx, −dz)` of the pillar's offset from the site (0x4A7D80), so each pillar faces the line from the
  centre; it comes out as slot × 256.
- Model: object 30 (the reincarnation stone, objects.md), from the scenery-12 record (`+0xA` = 30). The pillar
  belongs to its tribe; between tribes only the low byte of its model flags differs (3 for blue, 2 for yellow),
  probably the tribe colour (unverified).
- A new pillar rises out of the ground [exe, measured]: on its first tick it is put 256 below its own cell's
  ground and given a 16-tick counter, and every tick (that first one included) it climbs 16, so it stands with
  its base exactly at ground level after 16 turns (1.33 s). Its first tick also spawns one rock debris burst
  (7/0x33) and, for every second pillar (a global counter's odd values), sound 0x9F (0x4A7EB0). A second field
  (`+0x6C`) starts at 256 and drops 32 a turn to 0 over the first 8 turns; what reads it is not traced. Live
  (level 7): first seen at ground − 240 (the first tick has already climbed), +16 a turn, final height = that
  cell's ground (128 on flat ground, 127/116/105 for three stones on lower cells). **Correction**: an earlier
  version of this bullet said "8 steps, ends 128 below the ground, partly buried"; neither the code nor the live
  heights support that. The sinking reverse (sub-state 2) is 32 turns of −8 with sound 0xC5, then the pillar is
  deleted. "delete rs pillars" (7/0x4D) removes them; "move rs pillar" (7/7,
  0x50C690) replaces a slot's pillar, with an explosion at the old and the new place - see "Build/rebuild
  ritual" below for what actually fires it on an ordinary level load.
- Measured on a level (live memory): blue and yellow sites, 8 pillars each at exactly these offsets and angles;
  heights 127-128 around a site at 128, except one pillar at 107 on lower ground.

### Build/rebuild ritual [exe, measured]
The 8 pillars are not simply placed at level load; they are built by the tribe's own shaman carrying out a
dedicated order (order-kind 18 of `order_execute`'s dispatch), one shaman-side ritual that also covers a later
relocation (e.g. after the shaman dies and a new site forms at her last position):

```text
load_level, for every active tribe (the ordinary path):
  set_tribe_start_pos(tribe)   # snaps a start-position bookkeeping field to the shaman's coarse cell
  clear_tribe_1(tribe)         # anchor = shaman's position, rounded to the coarse (2-cell) grid;
                                # reserves/flattens the site's land
  process_tribe_1(tribe)       # gives the shaman order-kind 18, target = anchor
                                # (no-op if the tribe has no shaman, or the shaman has no active order group)

order-kind 18, a 4-state task on the shaman:
  state 0: walk to the anchor
  state 1: 12-turn settle/face-the-site wait
  state 2: box-clear a +/-5-cell area around the anchor, compute the platform height, spawn the
           "prepare rs land" levelling effect below (~21 turns), wait for it to finish
  state 3: finalise the land reservation, then fire one "standard shot" projectile per pillar slot -
           one shot per turn, in slot order 7,6,5,4,3,2,1,0 (reverse of the slot table), each aimed at
           that slot's own target cell
```

Each shot is an ordinary `class 8 / type 1` "standard shot" (the same projectile spells.md's "From cast to
effect" describes, 1400 units/turn) pre-loaded with a generic "on arrival, spawn this" payload (effect class
7 / type 7, the slot index, the target position) instead of a spell's usual damage payload - it runs through
the same shot-arrival code every shot in the game uses, which here spawns "move rs pillar" (7/7, 0x50C690) for
that one slot: destroy any pillar already standing there with a "sphere explode 1" burst (7/9), create the new
pillar (the ordinary rising animation above), then a second "sphere explode 1" burst at its own position (a
pop-in flash).

Measured, one fresh level load: the 8 pillars' thing-ids appear at turns 37, 40, 41, 44, 45, 48, 49, 52 (slot 7
first, slot 0 last - gaps of 3, 1, 3, 1, 3, 1, 3 turns, a 15-turn/1.25 s spread), each then rising
independently (so up to 3 pillars can be mid-rise at different heights at once). The stagger is pure shot
travel time on top of the one-per-turn firing order (the octagon's 8 slots sit at only two distances from the
centre, 3 and 2.8 cells, so flight time alternates between two close values) - nothing polls per turn to place
a pillar; the whole staggered "rebuild" is a side effect of firing 8 ordinary projectiles one turn apart.

Measured again on level 7 (live memory, every turn, 2026-11-24): same pattern one turn later - the levelling runs
turns 14-35 (the same 21 turns as level 1), the pillars appear at turns 38, 41, 42, 45, 46, 49, 50, 53 (slot 7
first, gaps 3/1 again), each rises for 16 turns (above), so the last stone (slot 0) stands at turn 68. When the
last pillar appears (turn 53) the tribe's site flags (`tribe+0x93D`) gain bit 0x2, "site built": the shaman's
build order sets it when it has fired its last pillar shot (bit 0 is the levelling's busy bit, set 14-35). Its
only use: a "remove the player's shaman" mode (tribe bit 0x80000, applied to the human tribe only) deletes the
shaman at once if her site is built, else as soon as her build order ends - so she always finishes the site
first. What turns that mode on is a level/game option not found (it is never set on a normal campaign level). The other tribe on that level (yellow) runs its own levelling in the same
turns. Recipe to load a given campaign level live: pop3-rev `docs/cheat.md` "Level 7 RC, live".

A second, rarer path (0x41C140/0x41C520) rebuilds all 8 pillars in one uninterrupted loop with no stagger at
all, gated by two flags not observed set on any ordinary level load - plausibly a scripted mid-level
reset/relocation path distinct from the first build.

**The shot's own visual while in flight** [exe, live-measured; corrected after an earlier pass in this same
section got the look wrong - see below]: not a beam, not a bolt, not any kind of connected line at all. Each
turn it hasn't yet arrived, the shot samples up to 20 small LCG-jittered points scattered near its own current
position (re-aimed toward its destination fresh each sub-step rather than along one fixed line) and spawns a
small decorative point-light/sparkle at each one - a tiny object that just falls briefly under its own gravity
and fades. **Live-confirmed by screenshot** (an earlier pass here had guessed this component's look from its
internal name alone, without ever checking what it draws - wrong: it assumed a dramatic lightning-bolt shape,
but on screen it is a tiny, tribe-coloured, four-point twinkle, visually indistinguishable in style from the
small sparkles the Reincarnation Centre's own ground-levelling ring already shows nearby, just a different
tint). So the real player-visible effect is a sparse scatter of a few small twinkles drifting near the shot as
it crosses from the shaman to the target slot, not a connecting beam of any kind - a much subtler effect than
"crackling lightning," closer to dust motes or fireflies. The shot's own position (what the pillar-placement
math actually cares about) is nudged a fixed step toward the destination once per sub-step too (not just the
sparkle spawning), giving the flight itself a slightly wobbly, non-arrow-straight path - confirmed live over a
real level load (a shot's own tracked position measurably advances turn to turn, not a single jump to the
target). **Confirmed harmless**: neither the per-turn flight code nor the generic shot-arrival handler it uses
(already noted above: "a generic 'on arrival, spawn this' payload instead of a spell's usual damage payload")
contains any damage, push or life-field write anywhere - unlike every other shot type in the game (the
fireball shots `spells.md` "From cast to effect" describes do carry real damage payloads), this one is
harmless to anything it passes near or lands on; the only things it affects are its own pillar-slot's stone
and the general-purpose lightning-elem decoration objects it spawns along the way.

Precondition: a tribe only has a Reincarnation Centre at all while it's enabled for that tribe - the per-tribe
`SET_REINCARNATION ON`/`OFF` switch ai-scripts.md documents (tribe+0x93D bit 0x10000, 0x48DC26), which a
level's own AI script can and does turn off before this would otherwise run: level 1's red
script opens with `DO SET_REINCARNATION OFF` at turn 0 (ai-scripts.md "Worked example: level 1's opening
flyby") even though red does have a shaman thing on that level, so no site - and no build ritual - ever shows
for red. Exactly where the native per-tribe loop (0x42B446) consults this flag before issuing order 18 was not
traced this session (unverified which check it is), but a disabled site functionally cannot run this ritual,
matching play.

### Levelling ("prepare rs land", 7/8, 0x50C840)
Over about 21 turns (1.75 s) a disc grows by 160 world units per turn up to 2560 (5 cells), and every cell inside is
brought to the site height (corrected 2026-12-08: only the 45 cells of distance rings 0-3, about 3.5 cells, are
candidates, and each moves at most 128 a turn; "Flattening jobs, levelling and plans"). Inside it, enemy braves and
specialists panic and lose half their `LIFE`, wildmen are
converted (when the effect's flag 1 is set), trees catch fire and swamps are removed; 32 sparkles orbit the site.
Spawned by the build/rebuild ritual's own state 2, above.

Per turn, in detail [exe, measured on level 7]:

```text
first tick:  32 "sparkles" (7/0x3C) at angles 0, 64, ..., 1984 (of 2048) on a circle of radius 320
             around the site, each tied to the levelling effect (they die with it)
every tick:  cells = the cells within the levelling radius R (R grows 160 a turn, capped at 2560);
             a cell is tested at its corner (its half-cell map index rounded down to even), so with the
             site on a cell centre the cells on the + side are reached a few turns before the − side
             for each such cell: set its height to the site height, then for each thing on it:
               wildman (tribe neutral, type 1), if flag 1:  replace it by a brave of the site's tribe
                                                           + a "conversion flash" (7/0x3A, 8 turns)
               enemy person (type 2..6, other tribe, not already state 26), if flag 2:
                                                           person state 26 + half its type's LIFE as damage
               tree whose scenery flags have 0x20:         a burn cell (7/0x05)
               effect 7/0x12:                              deleted
             each sparkle steps 91/2048 of a turn round the site (16°) and 160 outward (ring radius
             capped at 2048, 4 cells), and drops one "small sparkle" (7/0x3D) where it stands
after 20 ring steps: clear the busy bit (tribe+0x93D bit 0); the effect and its 32 sparkles go
```

So the visible effect is a spiral: a ring of 32 sparkles (0.6 cell out at first) that turns slowly and widens by
160 a turn to 4 cells in 11 turns, then turns in place until the end, each sparkle leaving a trail of small sparkles that
last 6 turns. Measured on level 7: sparkles alive turns 15-35 (20 turns), 32 small sparkles a turn from 15 to 35
on circles of radius 0, 320, 480, ..., 1920, then 2048 from turn 27 on (world units, 512 per cell).

Look: both are camera-facing hfx billboards (draw kind 1). Sparkle: animation 0x508, 16 frames (draw class 0x2C);
small sparkle: animation 0x50E, 6 frames (draw class 0x2E), 6-turn life, started at its parent's height and
angle. Frames (`hfx0-0.dat`, alpha sprites in gold, tint 2): the sparkle is hfx 1288-1303, a 16-frame twinkle
(a big four-point flare shrinking to a dot, then growing back); the small sparkle plays only 1294-1299, the dot
part of the same cycle. Both loop, one frame per drawn frame (not per turn), for their whole life.

**Wildmen into braves** [measured]: the conversion is not instant, and it is this levelling effect, not the
pillars, that does it. On level 7 the player starts with the shaman alone and 6 wildmen standing 1 to 1.5 cells
from the site; they turn into braves at turns 17 (2), 20 (3) and 21 (1), 3 to 7 turns into the 21-turn
levelling, while the sparkle ring is passing them (+x side first, the corner rounding above). Each one is a
new unit (new id) in person state 10 for one turn, then the standing-idle loop (person state 19); the wildman
disappears the same turn. Nothing converts during the pillar rise (turns 38-68).

**Flyby overlap** [measured, level 7]: the build does NOT finish before the level's intro flyby. On level 7 the
flyby is started by the yellow AI script (cpscr021) on its first 8-turn tick, with no turn gate (unlike
level 1's `INT_GAME_TURN > 70`, see "Camera flyby"); its first keyframe is the site itself (map index 198,228, i.e. cell 99,114, the
site's own cell). The camera starts moving at turn 12, before the levelling (turn 14). It orbits the site
(focus fixed, yaw turning from 256 to about 1290) through the whole levelling and pillar rise, and leaves for
the second keyframe at turn 63, while pillars 0-2 are still rising (they finish at 64, 65 and 68). It returns
to the site about turn 300. On level 1 the build (pillars done at about 67) does finish before the flyby
(turn 72). Keyframe times are tenths of a second played in drawn frames (see "Flyby timing"): this run
calibrated 23 fps (every time ×2.3, read live from the event table) but then drew about 21 frames a second,
so keyframe time `s` landed at turn ≈ 11 + 1.29 × `s`.

## Spells [exe]
Traced from the disassembly for all 21 spell ids. Values: "file" is `constant.dat` (wins at run time), "exe" the
built-in default; costs below are the file's. Times at 12 turns per second.

### From cast to effect
A cast creates a spell unit (class 11) that only carries the spell to its target; the work is done by the
**component** units it spawns there: effects (class 7) and shots (class 8). The same components are reused by
several spells (and by other game code), so a spell is a small recipe.

```text
cast:       shaman in cast state 0x16 for 10 turns (0.8 s), facing the target
            human tribe: 12-turn (1 s) cooldown on every cast command
+6 turns:   a shot flies from the shaman (z + 0x60) to the target: record +0x27
            (fireball 8/4 for blast, 1000 units/turn; standard shot 8/1 for the others, 1400 units/turn)
            homing on the target unit for spells with record +0x1B bit 0x40
arrival:    if record +0x2F (burn, blast, lightning, whirlwind, insects) and the target cell holds a shielded
            enemy: the shot is deflected to a random point 8 cells away, owned by the shield's tribe; repeat
            else: spawn each effect of record +0x28..+0x2C at the target, delete the spell unit
```
- Nothing appears directly at the target: every spell flies first. Without a shaman the spell fizzles (a debug
  tribe flag instead drops record +0x26 from the tribe's base).
- Whirlwind and land bridge also receive the caster position (land bridge is created at the caster, aimed at the
  target).

### Range
`range = SP_W_RANGE × altitude %`. The caster's band is `clamp(z >> 7, 0, 7)` (128 height units per band),
interpolated linearly to the next band; `ALT_BAND_0..7_SPELL_INCR` is 80, 90, ..., 150 % (file; exe all 100 %).
A shaman in a finished drum tower gets +1/3. The range is checked by the UI and the shaman's walk-to-cast state,
not again when the command is executed.
- Height: the caster's own z (on the ground, the terrain under her, split along each cell's own diagonal).
- The band percents are kept as percent × 256 / 100, truncated (204, 230, 256, 281, 307, 332, 358, 384), and
  `range = pct × SP_W_RANGE >> 8`: band 4 is 119.9 %, not 120 %. Under 0.5 % short, never more.
- Distance: horizontal, wrapping, a true square root, from the shaman to the target point.
- Target point: the hovered unit's exact position when the cursor is on a unit, else the exact ground point
  under the cursor (not snapped to a cell). With something highlighted, its own position and cell replace the
  ground point and cell under the cursor (the ground seen behind a sprite is never the target): a hovered
  building gives its door point, an own person inside a building or vehicle gives that building or vehicle.
- Tutorial Blast step, measured live: from the script's marker on the ridge the range is 7.43 cells and the
  second-to-last brave is 7.81 cells away, so the original is out of range too. Clicking the brave makes the
  shaman walk to cast; walking down the ridge loses distance faster than range, so she is in range about one cell
  lower (half a cell down already, by 0.08 cell). A ground click within range in front of the brave also works: the
  blast hurts within 2 cells and pushes within 2.5. From inside the Guard Tower the last brave is in range by
  0.1 cell: the tutorial's hint to use the tower.
- The same step played live (brave clicked with Blast held, from the marker, out by 0.41 cell): she walks (person
  state 38) straight toward the brave (aimed once, re-aimed every 4 turns, "Walk-to-cast"), is in range after 3
  turns, but state 38 re-checks
  the range only every 4 turns (`class_counter & 3`), so she walks 3 more and stops 0.45 cell inside the range,
  0.9 cell from where she stood (height 566 to 558, range ~7.4 cells all the way); one arrival turn (sub-state 2),
  then person state 22 (the cast pose) for 7 turns, the spell released about 6 turns into it (inferred from the
  generic 6-turn cast wait), the hit 12 turns after the cast pose starts. The click time was not logged: the "about
  10 turns" from click to walk is an estimate, statically one or two turns is expected (unverified).
- The brave dies from the blast itself, not by drowning (corrected 2026-12-08 from the per-turn log): life 891 the
  turn before, -1 on the hit, because the tutorial flag switches Blast's blast to its lethal 1-cell branch (radius
  512, push 140, vertical 30, damage life + 1, "Blast's own cast chain"). Thrown about 382 units a turn toward -z
  for 3 turns on a low arc (height 174, 230, 172, 0), 2.56 cells in all; person state 17 in flight, 3 four turns
  after the hit.
- Clicking a unit aims at the unit's own position (its feet), never at the ground seen behind its sprite.

### Walk-to-cast (person state 38) and move arrival [exe, measured]
Traced 2026-12-08, checked against the tutorial run.
```text
start: speed = profile speed + rand % max(1, speed / 4) (shaman profile 56: 56-69 a turn), doubled for a fast
    person; aimed once at the target point (a vehicle passenger gets a planned route instead)
each turn (normal walking physics): every 4 turns re-aim at the target, turning at most 256/2048 (45 degrees) a
    turn (every person profile); step = speed along the heading
blocked step (building cell, steep quarter, water, flagged cell): no route planning on foot; while still turning,
    no move; else the sidestep search (11 headings at +-170, +-340 ... +-1020, at speed then twice the speed; the
    first legal one is taken and held for a few turns, then she re-aims); if none and the quarter is steep, a blown
    slide; else she stands
every 4 turns (class_counter & 3 == 0): the cast check (range, and the shaman free to cast); passes -> sub-state 2
    no other way out: no timeout, no reachability test; standing on the point out of range she keeps re-aiming
next turn (sub-state 2): if a charge is left: the spell is created at the target cell's centre, one charge (and a
    gifted one, if any) is used, the shaman enters the cast pose (person state 22) for 7 turns, then her default
    state; no charge left: she walks on 8 more turns, then her default state
spell: a 6-turn wait from its first tick, then the shot (so 6 or 7 turns after the cast pose starts); the shaman is
    lifted 48 as it leaves (not in a vehicle or on a door cell)
```
Measured in the tutorial: in range 3 turns into the walk, next check 3 turns later, sub-state 2 one turn, 7 turns
of cast pose, the shot about 6 turns in, the hit 12 turns after the cast pose starts.

A plain move order (and the script's MOVE_SHAMAN_TO_MARKER) aims at the target cell's centre, slows to land on it
exactly, and counts as arrived when, on one of its every-4th-turn checks, the person is within a per-type
tolerance on both axes: `tolerance = byte * 32 + 56` from the person table, 216 for a shaman, 440 for every other
person, 312 for a vehicle (376 with one flag), 568 with a "loose arrival" unit flag. So a shaman stops on the
centre, or anywhere within 216 per axis if a check comes first: the tutorial's (27.37, 9.36) against the centre
(27.5, 9.5) is one such early stop.

### Selecting a spell, then casting it with a second click (HUD) [exe]
A left-click on a spellbook icon arms that spell: a single global byte (one per local player, not per tribe)
holds "the spell id awaiting a target click," `0xFF` meaning none armed. Arming just stores the clicked spell's
id into this byte (plus a minor per-player notification/sound trigger) after a gate rejects the click if the
game is in a specific UI/game mode or a secondary per-spell validity check fails (what that check actually
guards - e.g. a charge/unlock precondition - is not pinned down). A *second*, independent click handler on the
very same icon handles an entirely different action: toggling the spell's own charge/pause bookkeeping (see
"Charges and mana" above for that mechanism's own, separately-documented pair of commands) - the two are
unrelated despite sharing one icon, and which physical input (which mouse button, most plausibly, rather than a
keyboard modifier) selects one handler over the other was not pinned down.

Once armed, the player's next map/target click reads this same byte directly inside the game's central input
dispatcher to attempt the cast, comparing a validity check's result against a specific "ready" value and playing
a denial sound instead of casting if it fails (the precise failure condition - e.g. insufficient charge/mana,
out of range - was not pinned down; "Range" above already covers the separate range check). What clears the
armed-spell byte back to "none" after a successful cast (or a cancel) was not traced.

**Implementation note**: this is the mechanism `SelectedSpell` (`crates/game-client/src/hud/spells.rs`) already
implements by design, independently arrived at - this section is confirmation from the original's own code that
a single "armed spell, consumed by the next target click" global is the right shape, not a prescription to
change anything already working.

### Charges and mana
- Per player (0x96070A + player × 0x38): a learned-spell bitmask, a blocked bitmask, and per spell a byte whose
  low nibble is the charges and high nibble how many of them are gifted one-shots.
- Mana income is shared evenly between the learned, unblocked spells that are not full; a spell gains a charge
  when its share reaches its cost, up to `SP_1_OFF_MAX` (see "Mana rules").
- Casting from a charge costs no mana. No per-spell cooldown exists; `SPELL_<X>_OPT_S` is only read by the
  advisor's mana bookkeeping - this is the HUD mana bar's own fill value, see "The mana bar (HUD)".
- Hidden spells (record +0x00 = 2: armageddon, bloodlust, teleport) are not offered in normal play. Burn is not
  castable (record +0x1A bit 0 clear).
- A timed "landscape shaping" mode (global 0x89D17C bit 0x20, `LSME_DURATION_SECS`, file 120 s) uses record
  +0x2E as the charge cap (5 for erosion, land bridge and flatten, 0 = not offered) and +0x22 as the range
  (7168). What starts it in normal play is not traced.

### Spell grants: vaults, Bloodlust, hidden spells [exe]
Traced 2026-12-08.
```text
discovery of a spell (kind 11), when its 82-turn countdown ends, spell s, tribe t:
    hidden spell (record +0 == 2): the panel rebuilds its slot order with s first
    "once": charges + 1 (below the cap), gifted + 1 (cap 15); the learned bit is NOT set
    permanent / this level: learned bit set; charges + 1 (below the cap); gifted nibble untouched
    cap = SP_1_OFF_MAX (record +0x2D, 4 for most), +0x2E in the landscape-shaping mode
    permanent: also recorded in the per-tribe permanent-discovery table
```
- A vault spell already known gets **+1 charge**, not a refill.
- Header spell bits: the header mask is copied into every tribe's learned mask, then in single player every spell
  whose record +0 is 0 or 2 (Burn, Armageddon 18, Bloodlust 20, Teleport 21) is un-learned with both nibbles
  cleared. Many levels set bits 18/20/21 as filler (1-4, 7, 13, 14, 16, 18-21, 23 and others): they never count.
- Multiplayer: header byte 55 grants one hidden spell to every tribe (bit 0x2 Teleport, 0x4 Bloodlust, 0x8
  Armageddon, 0x10 one of the three at random) and sets a global "hidden spell in play" bit. It is 0 in every
  shipped level.
- Bloodlust in single player comes only from "once" discoveries: level 16 (two, each behind a proximity trigger)
  and the non-campaign levl2128. No script gives it.
- A discovered Bloodlust works in single player [measured, level 16]: the hidden-spell gate (false for
  a hidden spell unless that multiplayer "hidden spell in play" bit) only keeps hidden spells out of mana sharing
  and the
  normal panel slots; a "once" reward still gets a tile. Forcing level 16's trigger to fire gave charge byte 0x11
  (one shot, gifted) with the learned bit clear (the level start had cleared bits 18/20/21: mask 0xFFC9F7FC); the
  tile replaced a "?" slot, a click armed it, a click near the followers cast it (byte back to 0, tile back to "?")
  and 3 of 7 tribe-0 people got the Bloodlust flag (+0x14 bit 0x80000).
- Swamp removal: Shift + right button release over one of your own swamps (keymap record 183, ui_cmd 0xB3) queues
  tribe_cmd 0x78, which sets the swamp's life to 0. Two other Shift + right release records come first in the
  table (own building/vehicle, guard post marker).
- A burning tree lasts **76 turns** (confirms "Ground fire, ignited trees, and a burning building's flame"): its
  timer is 76 at ignition (every caller passes 0 extra); it loses 4 wood per turn while above 7, and is deleted
  (leaving a dormant stump 5/0x11) when below 100 or when the timer ends; the spy's arson keeps a burnt tree.
- Conversion flash (7/0x3A): an 8-frame alpha billboard, hfx 1240-1247 (100 x 100), on the ground at the new
  convert, 8 turns, draw class 0x2D (renderer kind 1). The hypnotism flash 7/0x3B: hfx 1264, draw class 0x2C, 16
  turns.
- Shaman-less cast (omnipresence): a UI cast stores the cast cell as a point 7168 units from the camera focus at
  the camera yaw + 0x438 or + 0x3C7 (random; 4096 at yaw + 0x400 in the shaping mode); the shot (spell row +0x26,
  2 for most spells, 4 for Blast) starts at that cell's centre at height 0xA80, so out of the sky behind the
  viewer (direction inferred).

### Components
| Component | Effect | What it does |
|---|---|---|
| Simple blast | 7/0x01, 0x4E (spell blast), 0x38 | 3 turns; radius 2, 4, 5 cells. Each turn every non-allied person within the radius takes `BLAST_DAMAGE_PERSON` (exe 50, not in the file; live-confirmed exactly, 5 separate turns across 3 persons, including while already airborne), so up to 150; pushed each turn within 2.5 cells, cumulatively (140 outward, +98 up, × (1280 − d) / 1280, scaled by the slope: "Blast push and flight"). Buildings take `BLAST_DAMAGE_BLDG` (exe 40) once, vehicles 50 per turn. Allies: no damage, at most `BLAST_FRIEND_AFFECT` (5) pushed, on the last turn. Not pushed: own shaman, angel of death; immune: shielded units. Ghosts in the centre cell are removed. |
| Burn cell | 7/0x05 | Once, on the target cell: trees, plants, wood piles and fires start burning. No damage to people. |
| Lightning | 7/0x1E (0x511AE0) | On its first turn, at the target point (`+0x57`, not the strike object's own position): sets the building on that cell on fire (0x408CB0, so its occupants come out 8 turns later), burns the trees of the cell or else lights a fire (5/0xA, a scenery object - corrects this row's own earlier "7/0x0A"), and a simple blast. |
| Fireball shots | 8/4 (blast, firestorm), 8/7 and 8/8 (volcano) | Fly or fall to a point; on arrival a caller-configured impact effect (not hardcoded in the shot itself - "Fireball impact"): Firestorm's own is a land/water branch (ground-fire 5/0xA plus a 5-cell simple blast, or an unnamed splash 7/0x2B) and, if a building is there, 0x408CB0 same as Lightning. A second, shot-flag-gated burst of 4 smoke puffs (7/3) at the landing point exists in the same code but is OFF for Firestorm's own shot. |
| Smoke, explosions, sparkles, strands, gloops | 7/0x03, 0x26, 0x27, 0x2A, 0x3C, 0x3E, 0x3F, 0x40 | Visual only. |
| Nearest-N selector | function 0x515E30 | The 3 × 3 cells around the target; applies an action to the N closest units passing a filter. |
| Lava | 7/0x22 flow, 0x28 square | Hot cells set people on fire (state 31) and set buildings and trees burning; the caster's own people too, only the caster's shaman is spared. |

Shared person and building states:
- **"Panic" (person state 0x1A), corrected a second time, 2026-10-29 - the same-day correction above was itself
  incomplete.** That pass checked only the per-turn TICK dispatch (`switchD_004d337f`) and concluded state 26 was
  "purely cosmetic, no movement of its own" - but class-1 persons also have a SEPARATE per-state ENTER dispatch
  (`init_unit_class_1`/0x4D2740, `switchD_004d290b` - the same two-dispatch architecture already confirmed for
  class 10 in `init_unit_class_10`), which that pass didn't check. Its case 0x1a (state 26) genuinely DOES set
  speed `+0x5F = 110`, a duration timer `+0x70 = 64`, and a fresh random heading (`+0x57`, the standard RNG), once
  on entry - **a real "runs at a random heading at speed 110 for 64 turns" effect does exist**, almost exactly the
  original claim, just not as a separate state from "scorched by a blast", and with no scream sound found
  anywhere (sound 0x51, corrected 2026-12-08: it is the `v_onfire` scream, so the panic does scream). See
  `pop3-rev/docs/person_states.tsv` row 26 for the full citation. **Gating, confirmed by direct comparison between
  two spells' own blast-creation code**: a blast's push (`0x50B740`) only forces this run on a pushed person when
  that BLAST INSTANCE's own `+0x7A` bit 0x1 is set - confirmed SET by Firestorm's own impact blast (`0x511800`)
  and confirmed NOT set by Lightning's own companion blast (`0x511AE0`): genuinely different, not a trace gap -
  Firestorm's blast forces the run, Lightning's does not. The burning-building eviction path
  (`0x408AB0`/`0x408B39`, "Burning building" below) is UNCONDITIONAL - it sets state 26 directly, never passing
  through `0x50B740`'s own gate - so every evicted occupant gets the forced run regardless, matching that
  section's original "and panics" wording exactly as first written.
- **On fire** (person state 31): runs about and loses `LIFE_<type>` / 32 per turn for 70 turns, so dies in about
  32 turns (2.7 s). Entered from the person's own life step (0x4D43A0) whenever its status word `+0xC` has bit
  0x8 set and it is not already in state 31 ("Health and healing"). **What actually sets that bit, checked across
  every one of `notify_area`'s (0x44F2F0) 15 call sites exe-wide: only lava (flow mode 3, square mode 2,
  "Volcano lava flow") ever passes the fire bit** - every other terrain-changing effect (land bridge, the
  earthquake's sink, volcano's own ground-moved notify, flatten, erosion) only ever passes mode 1 (ground moved,
  no fire). Lightning's own strike code (0x511AE0, read directly) ignites the struck cell's BUILDING (0x408CB0,
  "Burning building" below - occupants thrown out and panicking, not set alight themselves) or its tree/ground
  fire, never a person's own status bit; this is why "Burn cell" above is separately noted as doing no damage to
  people. **Lava and the volcano's own turn-110 area strike are, so far, the only confirmed ways a person catches
  fire autonomously** - not lightning, not firestorm's fireballs (their "short fire" is the same scenery/building
  ignition, not a person status). The volcano's strike is now traced (confirmed this session, resolving the
  earlier "not yet reconciled" note): `process_volcano`'s per-turn code (0x50E060-0x50E9DE) walks every unit in a
  6×6-cell area once, at a single local-counter value (`ebp == 0x1E`, see "Volcano rocks" below for what `ebp`
  is), and for each person present ORs the same `+0xC` bit `0x8` directly (it does not go through `notify_area`,
  which is why the 15-site survey above missed it) - the caster's own shaman (type 7, same tribe) is the only
  exemption, any other tribe's shaman included. **There is no separate kill path**: this is the ordinary state-31
  fire (32 turns to die), just lit by one direct scan instead of per-turn `notify_area` pressure, contradicting
  the earlier "plausibly a one-shot kill" guess. Buildings in the same scan (unless already in state 3) go
  through the already-documented destruction state 3/sub 1 (0x50E5FB, "partial explosion and a blast 7/1" -
  "Building ashes"), once each, not a direct kill either.
- **Fall**: landing at vertical speed ≤ −100 raises dust and a sound; ≤ −200 costs `FALL_OUT_OF_WW_DAMAGE` (exe 700,
  not in the file), except on cells whose terrain has flag 2 (probably water). Gravity 32 per turn.
- **Burning building** (building state 4, set by 0x408CB0; per turn 0x408AB0, fully traced 2026-11-12): 127
  turns (10.6 s), then back to state 1. The library and the prison never burn (building-type flag `+0x4A` bit
  0x1); a building already burning is not lit again (its timer is not reset). The igniter's tribe is kept in
  `+0xAF`. The burn's own timeline `[exe, measured]` (live-traced 2026-11-12 on a big hut set alight by a spy):
  at ignition, **4 flame objects** appear at points around the footprint (the ground-fire flame below; 4 on a
  big hut - other sizes not measured); **7 turns in**, all occupants (up to 6 slots, 4 live) are thrown out
  into the panic/flee person state (26) with a 24-tick panic timer, and smoke puffs plus glowing embers start
  streaming up along the building; for the first ~47 turns the crackle sound (id 0x53) plays every turn;
  **exactly once per burn, 47 turns (~3.9 s) after ignition, the single damage event fires: -100 wood off the
  building's wood stock.** A completed building normally has no stock record, so one is created right then,
  seeded at the building type's FULL wood cost, and the -100 lands on that - live: a big hut (cost 300) went to
  stock 200 and its build stage dropped from 4 (complete) to 2 (looks two-thirds built). When a stage drops, a
  damaged-ground/ashes element is also armed with `DME_RESTORE_TIME` (exe 6000 turns, ~8.3 min) plus 0-255
  jitter. **If the -100 takes the stock to <= 0 the building is destroyed outright** (killed with an owner
  notification). Otherwise it burns harmlessly until **126 turns (~10.5 s) after ignition**, then ends in
  state 1 ("needs wood"): braves must bring wood to rebuild it to complete. Net: one ignition = exactly one
  -100 hit off the type's full cost, so an unrepaired building dies after cost/100 burns - hut 3, wall 2,
  gate 5, warrior hut 8, tower/temple 9, spy/fire hut 11; a healthy building always SURVIVES one burn, damaged
  but standing (matching the in-play "takes damage but is not necessarily destroyed").
- **The visible flame itself**: entering state 4 (the class-2 ENTER dispatch, same per-state-ENTER-table
  convention already confirmed for class 1/class 10, switch at `0x4030C0` states 1-6, state 4 -> `0x408840`)
  spawns class-5/type-0xA "fire" scenery objects (live 2026-11-12: FOUR on a big hut, at distinct points
  around the footprint - corrected 2026-12-08: up to 6 fires, one per fire point of the building's shape, "Burning,
  flooding, attacks and moving ground") (the same scenery type Firestorm's and Lightning's own
  impact code create for their ground-fire patches, `0x511800`/`0x511AE0`) at the building's own door-adjacent
  point - computed via the same shape/offset table (`0x59DF3C`) already used for a building's door-point and a
  vehicle hut's spawn point, sampling real ground height there (`0x44E940`) before creating it. That object is
  not a bare sprite: it runs the SAME full ground-fire lifecycle a tree's own companion fire does (ambient
  crackle, a drifting smoke puff almost every tick, a final ember, then a settling finish) - see "Ground fire,
  ignited trees, and a burning building's flame" below for the full mechanism, now fully decoded. Not
  independently cross-checked against `objects.md`'s own flame-board rendering for buildings-on-fire, and
  whether this same mechanism is what lights guard post/firewarrior/prayer hut torches (TODO.md "Camp fire")
  was not checked (2026-12-08: the "camp fire" is the guard post's own model and objects 190-193 are the vault
  of knowledge, see "Guard posts (the camp fire)"). The entry trigger (reaching building state 4) is specific to
  the burn-damage path above, so
  a permanent door torch, if it uses this same primitive, would need its own separate caller into `0x408840`
  (not found; only one caller exists in the whole exe, from this exact state-4 entry case). Separately, a
  distinct, not-fully-identified caller (`0x4089AC`, inside a function reached from `0x4031A3`) ALSO arms the
  BUILDING's own `+0x7c`/`+0x82`/`+0x68` fields - the exact same field layout the companion fire object itself
  uses - directly on the building, for 135 turns (~11.25s): answered 2026-12-08: the 135 turns are each fire
  object's own countdown; there is no second, building-local flame ("Burning, flooding, attacks and moving
  ground").
```text
on fire:  timer +0xA7 = 127
per turn: timer -= 1
  timer 119 (turn 8, 0.67 s): every occupant (6 slots at +0x86) is thrown out (`remove_person_from_hut`
    0x407490) and panics (person state 0x1A/26, `0x408B39` - a real forced-run effect, confirmed unconditional
    for this trigger, see "Panic" above)
  timer > 79: fire sound 0x53
  timer 79 (turn 48, 4 s): one structural hit of 100 wood (0x4BA2C0(shape, −100)) with damage smoke;
    no wood left → the building is destroyed, stats[tribe][7] += 1
  timer 0 (turn 127): state 1
```

### Blast push and flight
Push direction: the angle from the blast centre to the person (atan2 of centre minus person, plus half a
turn), full `push_k` at the centre falling linearly to 0 at the radius. A person exactly on the centre gets the
atan2 helper's (0, 0) answer, 0, so it is pushed at angle 0x400, toward -z: never straight up. Measured on the
tutorial Blast (a near-centre hit): the brave flew almost straight toward -z.

Who is pushed, how often, and the launch [exe, measured 2026-12-08: a logging stub patched over the push in the
running game, pop3-rev blast_push_records.txt; 5 ms position sampling, blast_push_hf.log]:
```text
each of the blast's 3 ticks (k = 3, 2, 1 in its tick counter +0x68):
    rings = 0 .. r, r = 2 on the first tick, then + growth (2), capped at max (5): 2, 4, 5 cells in campaign play
            (tutorial branch: max 2, so 2, 2, 2)
    walk those cells with the distance-ring iterator (MWSEARCH.DAT order, ring 0 = the blast's own cell, ring k
        starting at offset (0, +k)); quirk: when a ring is exhausted the iterator returns that ring's FIRST cell
        once more, so the cells (0,0), (0,1), (0,2) ... (straight along +z) are processed twice per tick
    for each person in a processed cell (not the caster's shaman, not an angel, not inside something):
        friendly to the blast's tribe (allied, own, or a wildman - the same test that spares them damage):
            pushed only on the last tick, and only while fewer than BLAST_FRIEND_AFFECT (5) friendly pushes were
            made this tick (duplicate visits count)
        hostile: pushed on every tick it is found
        push, added straight to its velocity at once (nothing is stored):
            d = horizontal distance to the blast point, capped at R (1280; tutorial 512); f = (R - d) / R
            sideways += push_k * f along the push angle (slope rule), capped later at 192 per axis
            up       += vert_k * f
        it is flagged blown even when f = 0
every turn a person is pushed, it then gets two movement-and-gravity steps (measured: 5 ms samples show no
    intermediate state; the brave pushed +196 rose 328 and moved 382 sideways in that one turn, ending at 132 up);
    turns without a push run one step. So a friendly person (pushed on the last tick only) doubles once; an enemy
    pushed on all three ticks doubles on all three (the tutorial brave moved 382 toward -z on each of its 3 turns,
    the enemy in the patched run was 0, 382, 764 from the centre on the three ticks); a person killed in flight is
    not doubled afterwards (measured: life set to 0 after its launch, then one step a turn). Cause not traced.
ring order: MWSEARCH.DAT's own list - each ring starts at (0, +k) and runs clockwise through +x
    (ring 1: (0,1) (1,1) (1,0) (1,-1) (0,-1) (-1,-1) (-1,0) (-1,1)); from ring 3 the rings are distance rings,
    not squares, so read the file. The repeat happens only on moving to the next ring: the last ring scanned
    in a tick is NOT walked twice (the iterator reports "done" without a cell).
```

`MWSEARCH.DAT` (`data/`, 8320 bytes) [files, checked against every ring]:
```text
header: 32 records of (u16 offset, u16 count), little-endian; ring r = record r
offset: byte offset of the ring's first cell, counted from byte 128 (the end of the header); rings are contiguous
cells:  count pairs of signed bytes (dx, dz) in cells; 3205 cells in all (rings 0-31), the rest of the file is
    padding
ring r  = every (dx, dz) with floor(sqrt(dx^2 + dz^2)) == r            # exact for all 32 rings
order   = by angle clockwise from +z: atan2(dx, dz) taken in 0 .. 2*pi, increasing      # exact, no ties
the iterator may start a ring at a rotated index (angle * count) >> 11 (angle in 2048ths); the blast passes 0
```
So the table can be computed with no file: integer square root for the ring, angle from +z for the order.
So for own people (all of the level-16 and October samples): one push on the last tick, two if they stand in the
blast's own cell or a cell straight +z of it and the friendly limit is not yet reached; with more than 5 friendly
visits the rest are not pushed at all (October: two braves 2 cells away untouched). An enemy within 2 cells is
pushed on all 3 ticks (3 x 98 f up, 6 on the doubled cells), between 2 and 2.5 cells on 2 ticks. Effect of two
pushes on the centre, campaign: 196 up, rises 328 and leaves at 132 after its push turn, a curve peaking about 536
up and landing about 4.3 cells away; one push 1.25-2 cells out (98 f - 64 < 0): a ground slide, standing next
turn. The tutorial branch (R 512, push 140, vert 30, damage life + 1) goes through the same code: same rings rule
with r = 2, same friendly rule, same duplicates (its brave on the centre made a 3-turn hop).

| d from centre | pushes measured | vertical after the push turn: measured / pushes * 98 * f - 64 |
|---|---|---|
| 0 (own cell, doubled) | 2 | 132 / 132 |
| 151 (own cell) | 2 | 108 / 109 |
| 512, cell (0, +1) (doubled) | 2 | 52 / 54 |
| 512, other cells | 1 | -6 / -5 |
| 642, 836, 1012 | 1 | -48, -30, -44 (old velocity + 98 f - 64) |
| 1024, 1145 (friendly limit reached) | 0 | unchanged |

Each turn of a simple blast (0x50B740), for every person it may push in its current radius (disassembled
this session, `0x50b9a6`-`0x50ba05`; `edi` is the blast instance, `esi` the candidate person):
```text
d     = horizontal distance to the centre (2D, wrapping, square root; 0x4503F0), clamped to 0..R
R     = the blast instance's OWN radius field (+0x6C, i32) - NOT a fixed 1280; read fresh every turn
f     = (R − d) / R                               # 1 at the centre, 0 from 2.5 cells on: no push, damage only
angle = direction from the centre to the unit     # straight outward, no randomness
len   = push_k × f, then the slope rule           # push_k = blast instance +0x74 (i16, "140"); slope rule 0x4E93F0
h     = ground(unit) − ground(unit + 32 units along the push)
len  += len × clamp(|h|, 1, 16) / 16 if h ≥ 0 else −that; at least 3
vel.x += len × sin(angle); vel.z += len × cos(angle)        # added to the velocity, not replacing it
vel.y += vert_k × f                               # vert_k = blast instance +0x78 (i16, "98"); no slope rule here
flags  : airborne (+0xC |= 0x2000 | 0x80000)
```
`push_k`/`vert_k`/`R` are per-instance config, not immediates in this shared code - set by whichever spell
creates the blast (Blast, Firestorm's fireball, Volcano's), so "140"/"98"/"1280" are this spell's own
defaults, not universal constants of the function itself. The slope rule's `0x4E93F0` call only ever touches
`vel.x`/`vel.z` (it's passed `len` and writes through a pointer into those two fields) - the vertical term is
a plain `add`, confirming the slope rule is horizontal-only.
- The slope rule gives ×1.06 on flat ground, up to ×2 when the ground falls away along the push, and almost
  nothing (3) against a rising one.
- The pushes add up: a person still within 2.5 cells on the 2nd and 3rd turn is pushed again, less as it got
  farther. Not pushed: the caster's shaman, angels of death, shielded units, units inside something (+0x9F);
  allies only on the last turn, at most `BLAST_FRIEND_AFFECT` (5).

**The fire trail, traced this session**: right before the push above, a per-instance blast flag (+0x7A bit
0x1 - **confirmed 2026-10-29: SET by Firestorm's own impact blast (0x511800), NOT set by Lightning's own
companion blast**; 2026-12-08: Firestorm's impact is the **only** setter in the exe,
Blast's own blast, Volcano fireballs, Whirlwind, buildings, vehicles and the Angel of Death never set it, see
"Blast panic flag and burning people") puts a pushed person not already there into **state 26**
("scorched by a blast") - which, besides the trailing visual below, ALSO forces a 64-turn random-heading run at
speed 110 on entry (`init_unit_class_1`'s own per-state ENTER dispatch, see "Panic" above - NOT purely cosmetic,
correcting this section's own former wording) - and sets a trailing-effect counter (+0xA4) to **24**. That counter is read by a single shared function
(`trail_effect_tick`, 0x4D9200) called for every person every turn its own +0xA4 is nonzero, independent of
state: it always spawns a short-lived grey smoke puff (the same "7/3" effect documented as the firewarrior
bolt's own trail puff) at the person's position, and - only while the counter is still above 8 - ALSO spawns
the SAME trail effect a flying fireball shot leaves (0x50C410): **hfx 1120, confirmed by eye elsewhere in this
doc as "a 16x16 white-yellow fireball"** - not a dim ember, a trail of small bright fireball-coloured sprites.
With state 26 starting the counter at 24, that means the first several turns of being airborne get both the
grey smoke puff and the bright fireball-sprite trail together - **the bright trail is what actually reads as
"fire"**, tapering to smoke-only as the counter drops to 8 or below, then nothing once it reaches 0. **This is
purely visual**: state 26 deals no damage of its own (the damage is the already-documented
`BLAST_DAMAGE_PERSON` ticks) and is a different mechanism from actually being on fire (state 31, "Person
physics" below) - a scorched-by-blast person is not thereby burning in the damage sense, even though the
smoke-puff part of this same shared counter/function is also what an ACTUALLY burning person uses (state 31
resets the same +0xA4 to 4 each tick - always ≤ 8, so ordinary burning never gets the bright trail, only
intermittent smoke).

Then the person physics moves it every turn ("Person physics", blown mode).

Worked examples (hand estimates, flat ground, not measured):
- Hit once at the centre: 149 outward and 98 up; it rises about 200, lands after about 8 turns at about −126
  (dust, no damage), having travelled about 2.2 cells in the air and 0.8 sliding: about 3 cells.
- At the centre on all 3 turns: the vertical kicks add up (98, then about 153, then about 196); it rises about
  950 and lands at about −220: 700 fall damage on top of the 150 blast damage, 850 of a brave's 1000. Horizontal
  speed reaches the 192 cap.

Live-measured (two sessions, 11 pushed persons total, pop3-rev/docs/cheat.md "Live memory: measuring a
Blast"): the downstream physics this section hands off to ("Person physics") matched exactly - gravity
-32/turn and air drag -2/turn on velocity while airborne, zero exceptions across ~150 logged turns, and the
192 horizontal velocity cap, seen both untouched (192 itself, on two axes at once) and one drag-tick later
(190) - cross-checked against the movement-profile table on disk, not just live memory. Direct damage while
already blown is confirmed too: exactly **-50** life on five separate turns across three persons (even while
still rising, not just once grounded) matches `BLAST_DAMAGE_PERSON` exactly, and exactly **-700** life on
three separate landings (persons 1666, 1694, 1320) matches `FALL_OUT_OF_WW_DAMAGE` exactly, applied the turn
after `height` first reaches the ground rather than the same turn.

Third session, logging every person every turn unconditionally (not just already-blown ones, 192 persons,
14 real casts): finally caught the push itself pre-to-post, and found a processing-order detail this section
didn't have - **a pushed person's position and velocity stay completely frozen for the blast's own 3 active
turns**, even sitting exactly at the impact point throughout; the push (and the blown flags) only becomes
visible the turn *after* the blast effect itself disappears. Externally, the 3-turn effect commits as a
single step, not three incremental ones. Direction is confirmed clean: across ~15 detections, the push points
from the centre to the person to within 0-10°, matching "straight outward, no randomness" exactly.

Fourth session, a controlled flat-ground trial (15 units, 3 casts, every turn logged, no gaps): on flat
ground, horizontal push vs. predicted `140 × f` lands at **0.97-1.04x** on the cleanest single-push
detections - essentially an exact match (the small excess matches the slope rule's own flat-ground floor,
×1.0625). But vertical push at the centre (`f = 1`) measured **exactly 132, not 98 - reproduced identically
across this session and the third one**, different persons, different casts both times. Away from `f = 1`
the vertical readings get noisy (confounded by at least one unit's own unrelated vel.y wobble, unconnected
to any blast). The ~2x horizontal outliers seen both sessions are not a second push: since the slope rule
is horizontal-only (see the formula above), a bigger slope multiplier explains a ~2x horizontal ratio
sitting next to an unchanged ~1x vertical one, which a doubled push could not. "98"/"140" are independently
confirmed as real, used values: "Vehicles"/"Life, damage and destruction" already cites a destroyed boat's own
land-explosion call as `0x50B6F0 with 3, 2, 5, 0x62, 0x8C, 1, 0` - `0x62` = 98, `0x8C` = 140 decimal, passed
as literal init params to the very same shared function. So 98/140 are correct for at least that call site;
the Blast spell's own cast measuring 132 instead is consistent with the disassembly (every caller sets its
own `push_k`/`vert_k`), not a doc error - still worth reading `vert_k` straight off a live `kind=blast` row
(now logged by `measure_blast.py`) to confirm which spell's instance uses which value.

**What happens to a person landing in water, confirmed**: a blown person whose landing point is water
doesn't just land - height stays at the water surface (`0`, locally) for one extra turn, then its blown flag
(+0xC bit `0x80000`) clears and a *sinking* sub-state takes over: flags gain bits `0x2`/`0x10000`/`0x100000`/
`0x40000000`, and height now drops by a fixed **-16/turn regardless of the stored velocity** (which freezes,
unused) for exactly **16 turns**, reaching **-256**, at which point life is forced to exactly **0** (a clean
kill, not a subtraction) and the flags lose bit `0x2`. Confirmed identically 3 times (persons 1827, 1831,
1272 across two sessions) - same -16/turn rate, same 16-turn count, same -256 kill depth, every time. This is
independent of the ordinary hard-landing fall damage (`FALL_OUT_OF_WW_DAMAGE` 700, conditional on vel.y ≤
-200 the turn height first reaches 0): person 1827 took both (-700 first, then drowned 17 turns later),
while 1831 and 1272 touched down too gently for the fall damage (vel.y -188, -188) but still drowned on
schedule - drowning here looks unconditional on impact speed, only on the landing point being water. This
mirrors a destroyed boat's own sinking ("Vehicles", height -8/turn, deleted at -192) - the same kind of
fixed-rate sink-then-remove mechanic, different per-thing-type constants.

Still not measured precisely: the very first `BLAST_DAMAGE_PERSON` tick that turns a standing person into a
blown one (invisible to a blown-only filter; the person's velocity jump these sessions caught is the
*committed* push already past that point) - see the open item under "Open
questions" ("Blast") for what a corrected trial needs to catch instead.

### Per spell
| # | Spell (file cost, range, charges) | Mechanism |
|---|---|---|
| 1 | Burn (exe 12 000; not castable) | Standard shot, burn cell, smoke, explosion. No damage to people. |
| 2 | Blast (10 000, 3072, 4) | Fireball shot, then simple blast, burn cell, smoke, explosion. No thrown state: people are pushed (see "Blast push and flight"), and only a hard landing hurts them. |
| 3 | Lightning (80 000, 6144, 4) | Kills up to `LIGHTNING_NUM_KILLS` + 1 (file 7) people in the cell of the target point (stored in the shot, not where the drawn bolt falls), any tribe except the caster's shaman, angels of death and shielded units: own followers and enemy shamans die too (0x511F70, walking the cell's unit list). Not outright: life 0 and person state 44 (carbonized for a turn, thrown by the companion blast), death on its 18th turn whatever happens ("Lightning, from cast to corpse", measured). People inside a building are not in that list (leaving a hut puts a person back into it, 0x4D80E0 → `insert_unit_into_land_tile`), so they are not killed (inferred): the building catches fire and throws them out, panicking, 8 turns later. Plus the lightning component. |
| 4 | Whirlwind (90 000, 4096, 3) | 200 + 24 turns (18.7 s), 120 units per turn: homes on the target with ±40° noise for 100 turns, drifts away from the caster's cast position for 100, then lets go of the ground and shrinks upward for 24. Each active turn acts on every unit of the cell under its bottom segment: people (any tribe, not angels or shielded) spiral up around it for 11-18 turns to the funnel's top (1440), then are thrown (push 192, up 230; the landing costs 700); wood piles and branches torn off trees (50 %, while the tree has 100 wood) are carried the same way; a building loses 100 wood with 25 % chance (dropping a wood pile, debris on a stage loss; library and prison immune); trees lose 100 wood (50 %); plants are deleted; vehicles get a simple blast. Drawn as 16 tinted, jittering sprite segments (hfx 1136-1151, widest at the top) and a trail of 8-turn dust puffs: "Whirlwind mechanics" below. |
| 5 | Insect plague (40 000, 6144, 4) | 60 insects for 200 turns (16.7 s), at most 6 cells from the target. Every 8 turns, enemies in its 3 × 3 cells take `SWARM_PERSON_DAMAGE` (100) and panic; shamans and angels immune; ghosts destroyed. Up to 3 times it raids an enemy building: occupants thrown out, damaged and panicked. |
| 6 | Invisibility (50 000, 4096, 4) | The `INVIS_NUM_PEOPLE` (file 6) nearest own followers (not the shaman), for `INVISIBLE_COUNT_X8` × 8 turns (120 s). Enemy auto-targeting skips them; some actions end it early. |
| 7 | Hypnotism (85 000, 4096, 3) | The `HYPNO_NUM_PEOPLE` (file 6) nearest persons of other tribes (not wildmen, shamans, angels) are recreated in the caster's tribe for `HYPNO_COUNT_X8` × 8 turns (file 440, 36.7 s), then return. If their tribe is gone, they stay. Ghosts are destroyed. Exe code found and traced this session (previously derived from file/constant analysis only): `process_hypnotism` (0x50EA60) fires the scan 5 ticks after cast via the shared nearest-N selector (0x515E30) with predicate 0x50EAB0 (the exclusion list) and action 0x50EB00 (the actual kill-and-recreate-under-new-tribe primitive, preserving type/life/max-life/carried wood); the "then return"/"tribe is gone" half is 0x4D92B0 (a per-person-per-tick hook, countdown `+0xAC`, cancelled via a per-tribe wipeout table at 0x89DB11 keyed by the stored original tribe `+0xAD`). This is also, independently, the mechanism behind 7 live-captured GONE/NEW conversion pairs that an earlier session mistook for "Preacher conversion" - see that section's own resolved contradiction. |
| 8 | Firestorm (400 000, 4096, 2) | `FIRESTORM_DURATION` (file 220 turns, 18.3 s); one fireball every 4 turns (about 55) falling on a random point of a 6 × 6-cell square around the target. Each, on a land cell: a 5-cell simple blast that panics plus a ground-fire scenery object (same as Lightning's); on water: an unnamed splash effect instead, no fire; either way, a building there is set alight (0x408CB0, same as Lightning). No terrain height or blend change ("Fireball impact"). |
| 9 | Ghost army (18 000, 4096, 4) | Copies the best own unit type near the target (shaman > firewarrior > preacher > spy > warrior > brave, ties/nothing found default to brave): 6 brave ghosts, 3 specialists or 1 shaman, scattered up to ±2 cells from the target; at most 60 per tribe (overflow culls an existing ghost per type-bucket through the ordinary death pipeline, not a refusal). Confirmed no expiry exists in the spawn code itself, not just absent by search - genuinely permanent until killed. They attack only enemy ghosts and shamans, their shots do nothing; melee untested. Blast and insects destroy them outright (the engine-wide "ghosts are destroyed, not damaged" rule), and dying this way skips the normal spirit-rise for a short flash+sound instead. Not counted toward headcount/population/mana-income tallies; a ghost shaman is never cached as "the tribe's shaman", so Lightning/lava's own spare-the-caster's-shaman exemption very likely does not extend to it. Full trace, including how the cast resolves tick by tick: "Ghost Army mechanics" below. |
| 10 | Erosion (210 000, 4096, 2) | 63 hydraulic-erosion passes, one per turn (5.25 s), on an 8 × 8-cell window jittered around the target: ground washed downhill. No direct effect on units. |
| 11 | Swamp (100 000, 4096, 3) | No terrain change. Lasts 32 000 turns (44 min). Every 4 turns it kills outright every person on its 3 × 3 cells, any tribe, until `SWAMP_NUM_PEOPLE` (exe 10) are dead. At most 30 per tribe (the oldest goes). Removed when 5 or more of its 3 × 3 cells are bad: open sea (coast shape 1; shores count as good) or lava-heated (blend >= 0x80); checked with the kill sweep, every 4 turns. No slope test. Kills through Magical Shield. |
| 12 | Land bridge (70 000, 5120, 4) | From the caster to the target, 4 cells wide (−1, 0, +1, +2 across the line), heights on a straight slope between both ends (at least 90): each turn `h += clamp(T − h, ±LAND_BRIDGE_MAX_CHANGE) / (64 − turn)` (`LAND_BRIDGE_MAX_CHANGE` 256, 64 being `LAND_BRIDGE_DURATION`), so every cell reaches its height after 62 turns (5.2 s) when the gap is small: the cap makes large gaps fall short (gap 256: 251 reached, 500: 488, 800: 759, 1000: 900); sea cells raised too; a smoke puff on every bridge cell every turn. Buildings left on ground uneven by more than 200 collapse ("Terrain changes: what reacts"). |
| 13 | Angel of death (510 000, 3072, 1) | A falling meteor, then an angel (person type 8, `LIFE_AOD` 10 000, confirmed in the exe's own per-type table) appears already flying and hunts the nearest enemy on the whole map, shamans included; grabs one victim at a time, carries it a fixed 28 turns (2.3 s), then releases it to die through the ordinary death pipeline - the angel has no dedicated kill move of its own. Two angels fight each other by health instead of grabbing. Never lands (code-level: altitude is clamped above terrain every tick), is immune to a firewarrior's bolt beyond ~10% damage and to Whirlwind's lift (both re-confirmed in code); `AOD_KILL_COUNT`/`AOD_DURATION` are documented constants but their enforcement was not located in the angel's own hunting AI this session. Fully traced this session (spawn sequence, grab/carry/release, area panic, vs-angel combat, flight physics) beyond a prior session's opening-scan-only pass - see "Angel of Death mechanics" below for the complete breakdown, including what is still open (building-type exclusions, vehicle-passenger grabbing, the literal kill-count/duration check, and several outer sub-states of its hunting AI). |
| 14 | Earthquake (175 000, 4096, 2) | 120 turns (10 s) of shake. At turns 24, 56 and 88 each building in 16 × 16 cells has a 20/128 chance to be shaken (occupants out, partial explosion). At turn 60, a half-disc of radius 8 cells sinks by up to 600 (`600 × (4096 − d) / 4096`), with a lava fissure of short-lived lava squares and possibly two lava flows. |
| 15 | Flatten (125 000, 4096, 3) | 15 turns (1.25 s): a 45-cell disc (about 3.5 cells radius) converges to the ground height of the target point, `h += (T − h) / turns_left`, levelling from the middle outwards; see "Flatten (effect state 31)". |
| 16 | Volcano (800 000, 3072, 1) | 160 turns (13.3 s): 80 turns of rumbling, then a cone rises over 59 turns (rim 1024 at 2.5 cells, slopes to 5 cells, a plug in the crater). At turn 110 every building in 6 × 6 cells is destroyed and every person there (but the caster's shaman) set on fire; lava flow, 16 s growth + 1.3 s fade ("Volcano lava flow"); a random number of fireballs (about 31 small and 9 big on average) thrown ballistically 3-10 cells out, landing in simple blasts ("Volcano fireballs") and 26 decorative rocks ("Volcano rocks"). |
| 17 | Convert wild (10 000, 8192, 4) | Every 8 turns the nearest wildman on an all-land cell in the 5 × 5 cells around the cast cell (7 × 7 for a computer caster) becomes a brave of the caster (if the tribe is under 200); wildmen on coast cells there step inland instead. Life 18 turns (22 computer), reset to 18 by each conversion. A scatter of gold sparkles on a 2.5-cell-radius circle, 4 a turn, 4-7 turns each. See "Convert wild". |
| 18 | Armageddon (hidden) | Clears the map, turns every building into one person, gathers every tribe on an arena around the target and makes them fight; the weakest shaman is struck by blast or lightning at intervals; anyone more than 9 cells away dies. |
| 19 | Shield (60 000, 4096, 4) | The `SHIELD_NUM_PEOPLE` (file 6) nearest own followers (not shaman, wildmen, angels, ghosts) for 120 s: immune to blast and whirlwind, other damage ignored too, except melee; deflects burn, blast, lightning, whirlwind and insect shots. |
| 20 | Bloodlust (hidden) | 6 nearest own followers for `BLOODLUST_COUNT_X8` × 8 turns (file 120 s): melee and firewarrior damage × `BLOODLUST_DAMAGE_X` (3), damage taken >> `BLOODLUST_HEALTH_X` (3, i.e. / 8), firewarrior reload >> `BLOODLUST_SW_BLAST_X`. |
| 21 | Teleport (hidden, 65 536) | Moves the caster's own shaman to the target 8-12 turns after arrival (out of any vehicle or building; boards a friendly or empty vehicle there). |

Friendly fire: lightning, whirlwind, swamp, volcano and lava hurt the caster's own people; blast, firestorm and
insects do not damage allies. Lightning and swamp kill regardless of health.

### Convert wild [exe, measured]
One effect (7/0x49, effect state 60, `pop3-rev/docs/effect_states.csv`) at the target point, with its own life
counter `+0x6C`. It never moves; conversions and sparkles are both centred on the cast cell, not the exact point.

```text
init (0x5122E0):  life = 22 if the caster's tribe is computer-controlled (tribe+0xC1F == 1), else 18
                  sound 0xB4 ("Conv_bg") once
every turn (0x512350):
  if life > 0: life -= 1
  if tribe population (tribe+0x91D) < 200 and (effect's own turn counter & 7) == 0:     # every 8 turns
      r = 3 if computer-controlled else 2
      scan the (2r+1) x (2r+1) whole cells around the cast cell (5 x 5 human, 7 x 7 computer):
        every wildman (person type 1) there:
          its cell is not all land (coast shape != 0, i.e. shore or sea):
              not a candidate; forced into person state 8 sub-state 3 ("step inland and wait", below)
          else: candidate, keep the nearest to the effect (0x450450)
      nearest candidate found:
          tribe in "give up and sulk" (tribe+0x941 bit 0x40): life = 0           # ends, no conversion
          else: life = 18; replace the wildman by a brave of the caster's tribe (0x4D7FD0)
  if life > 0:
      4 sparkles (7/0x3C), each at a random angle (rand & 2047), 1280 from the centre of the cast cell,
      snapped to the ground there then lowered by 24, life 4 + (rand & 3) = 4..7 turns
  else: delete the effect
```

- Duration: 18 turns (1.5 s) for a human caster, 22 (1.8 s) for a computer one, but every conversion resets it to
  18, so it lasts as long as there is a wildman to convert every 8 turns, then 18 turns more. With nobody in reach
  it gets 2 or 3 tries. The population cap only skips the try (life still runs down).
- Reach: a square, not a circle: 2 whole cells around the cast cell for a human (edges 2.5 cells out on each
  axis, about 3.5 cells at the corners), 3 for the computer. Measured: conversions at (−2.91, +0.11),
  (+2.78, +2.02) and (+2.93, −2.20) cells from a computer's cast.
- The new brave is a new unit (new id) in person state 10 for one turn, then idle (state 19), with the conversion
  flash and chime of 0x4D7FD0 (as in "Levelling"). The wildman's current activity does not matter: one eating at
  a tree (person state 15) was converted.
- Wildmen are not attracted: none walks towards the spell (measured). The only movement it causes is on wildmen
  standing on a coast or sea cell inside the square: they are not converted that try but put into person state 8
  sub-state 3 (0x4D6523): for 64 turns, every 4 turns, while their cell is not all land they turn to the cell's
  coast direction + 180° (0x465580, the shape's direction byte + 4, of 8) and walk; once on land they stop and
  play the idle animation, their tree/shore wander timers held at 16, so they stand still to be converted on a
  later try. Measured: a wildman found in 8/3 was converted 7 turns later on the same spot.

Look: the "ring" is a scatter of short-lived sparkles on one circle of radius 1280 (2.5 cells, diameter 5 cells)
around the cast cell's centre, 4 new ones a turn at random angles, about 22 alive at once (measured 21-24). They
are the same 7/0x3C gold four-point twinkle as the levelling's (hfx 1288-1303, camera-facing billboard,
animation 0x508, one frame per drawn frame, see "Levelling"), but standalone: they do not move, orbit or drop
small sparkles; each twinkles in place for 4-7 turns and vanishes. They follow the ground (24 below the terrain
at their own point; −24 over the sea). For a human caster the circle is the one inscribed in the 5 × 5 cell
square that is actually scanned; the computer's 7 × 7 square reaches beyond it.

Measured on level 17 (three AI casts, `pop3-rev/mesurements/convert_level17.log`, `scripts/watch_convert.py`):
life 22 at birth, conversions on turns where the effect's counter is a multiple of 8 (life back to 18 each time),
deletion exactly 18 turns after the last one; every sparkle born 1279-1281 from the cell centre, living 4-7 turns.

### Volcano rocks [exe]
Purely decorative: the volcano's per-turn function (0x50E060) makes one scenery 13 ("rock", `create_unit(5, 13)`
0x4ED8A0, at 0x50E34B) per turn on volcano turns 105-130 (26 in all). No level places one; the volcano is their
only creator.

`process_volcano`'s own local counter `ebp` (used by this, the fireball windows below, and the turn-110 strike
above) is `160 - (turns left on the effect's own countdown, +0x6C)`: confirmed this session by converting its
windows to absolute cast-turns and matching the figures already on record from elsewhere - `ebp` in `[0x19,0x32]`
(25-50) + 80 reproduces this section's own "105-130", and `ebp == 0x1E` (30) + 80 reproduces "turn 110" above, so
`ebp + 80` is turns since cast (the 80-turn offset itself - most likely the rumbling phase ending before this
handler starts counting - is inferred from the match, not read directly off an init). The fireballs below spawn
on `ebp` in `[0x23,0x46]` (35-70), i.e. cast-turns 115-150, not the same window as these rocks (they overlap but
are not identical - correcting this session's own earlier note that treated all three as one shared window).
- Placement: a random angle (`rand & 0x7FF`) and distance `(rand & 0x1FF) × 2 + 0x600` (1536-2558 units, 3-5 cells:
  the cone's outer slope) from the centre, then a random point in that cell (scenery init 0x4A5EF0, model 13 at
  0x4A604A), at the crater's height when cast.
- Motion: no initial velocity. State 7 (0x4A650C) runs the generic mover 0x4E7A80 with movement profile 11 (speed 4,
  caps 192 / 512, gravity 32, ground friction 8, 72 on terrain flags 0x3E): it falls, and slides downhill while the
  slope (0x44F750, max − min height of its triangle) is above 24; blocking cells (flags 0x80200) push it out and
  reflect it. No bounce, no damage, no sound, no effect spawned, no terrain change (0x517F10 in the collision
  helper not checked).
- Stop: not sliding, its speed is scaled by 22/32 per turn; at 2 or below it goes to state 1 with 128 turns to
  live (0x4A6F40), then is deleted (0x4A6E20 → 0x4EDCF0), about 10.7 s at rest. "Ground moved" in state 1 (0x4A80B0)
  sends it sliding again.
- Drawn: a camera-facing sprite of `hfx0-0.dat` (sprite table `[0x59DF14]`, draw type 0 of the table 0x5A6AF8, draw
  kind 1 at 0x46895E), bottom-centred on its position, no rotation, opaque: frame `346 + ((x >> 6) + (z >> 6)) & 3`
  (scenery flag 0x20), so it seems to roll, changing every 1/8 cell. Its ground shadow is hfx 22 (draw kind 15,
  0x46ACF6). Which palette the game uses for hfx in a level is open.
- Related: "volcano explosions" 7/0x23 is deleted at init (0x509EE9). "Rock debris" 7/0x33 (init 0x5137C0) is not a
  rock but a 20-turn dust burst at ground − 112 (alpha sprites hfx 1160-1179, draw type 0x25, 20
  frames, animator 0x4EE7B0), made by the rising reincarnation pillars. "Rock explosion" 7/0x3F (init 0x50A278) is the
  16-turn fire blast where a big volcano fireball 8/8 lands (alpha hfx 1194-1209, sound 0xB2); small 8/7 ones make
  7/0x3E instead.

### Volcano fireballs [exe]
The small (8/7) and big (8/8) fireballs spawned by 0x50E461/0x50E47F (above) share one init function (0x4BC500,
both types' slot in `init_unit_type_8`'s table) and one per-turn function (0x4BC660, state 7, a state neither
Blast's nor Firestorm's own fireball shot - 8/4, state 4, 0x4BB440 - ever enters): the two sizes fly identically
and differ only in which effects they spawn.
```text
init (0x4BC500), both sizes alike:
  state = 7; draw class 29 (a single camera-facing sprite, same class the shot 8/6 ball uses), sprite = hfx 1120
    for type 7 (small - the SAME ball sprite as the firewarrior's own bolt, "The shot 8/6"), hfx 1248 for type 8
    (big) - the only difference at this stage
  launch kick, same formula both sizes: horizontal speed 96-223 (random), random direction (0-2047), vertical
    speed 256-383 (random) - sets off at a random angle and strength from the crater, not aimed; sound 0xBC

per turn (0x4BC660), while flying:
  height -= 32 (gravity, same as elsewhere); land once height <= ground
  every turn, 4 trailing puffs along the path travelled since last turn (interpolated):
    type 7 (small): effect 7/0x03, the plain grey smoke puff (hfx 314-321, 4-turn life - "The shot 8/6",
      the SAME puff the firewarrior's own bolt trails)
    type 8 (big): effect 7/0x42, the "smoke cloud" (hfx 1224-1239, a cream puff growing for 8 frames then
      fading for 8); the 4 per-turn instances start at frames +0, +4, +8, +12 (1224, 1228, 1232, 1236) and
      their life is set to 0, so each is removed on its first turn - a trail that looks older further back,
      redrawn every turn, rather than long-lived puffs; plus the "hot" render flag

on landing, both sizes alike:
  effect 7/0x05 (Burn cell) at the impact cell
  one more trail puff at the impact point (7/0x03 small; 7/0x42 big, keeping its default 16-turn life: the
    whole 1224-1239 puff, 1.33 s)
  a simple blast (0x50B6F0, the same 140/98 magic constants as "Blast push and flight" - size-independent)
  the size-specific burst: 7/0x3E small, 7/0x3F big (16-turn fire blast, alpha hfx 1194-1209, sound 0xB2 -
    "Volcano rocks" above)
  the shot deletes itself (0x4EDCF0) the following turn
```
So **the big fireball is not a scaled-up small one in flight or physics** - same arc, same random launch kick,
same gravity, same 4-puffs-a-turn cadence - it only renders bigger: a different ball sprite (hfx 1248 vs 1120),
a distinct trail effect (7/0x42, the cream "smoke cloud" frames 1224-1239, shown at four ages per turn)
instead of the shared 4-turn smoke puff, a full 16-turn smoke cloud where it lands, and the already-documented
bigger impact burst (7/0x3F vs 7/0x3E). The trail's one-turn life is read from the code, not yet seen live.

Where they come from and how far they go [exe] (the landing point is never chosen - no area, no distance cap):
```text
each turn of the fireball window (cast turns 115-150, 36 turns):
  launch point = the volcano's own position (and height) moved 0-254 units in a random direction
  roll 0-7:  0-1 (1/4): a burst of 0-7 small fireballs (random count), all from that launch point
             2-3 (1/4): one big fireball, 100 units higher
             4-7 (1/2): none
each fireball, from its own random launch kick (above):
  every turn: vertical speed -= 32; position += velocity (horizontal speed never changes: no drag)
  lands the first turn its height is at or below the ground under it - wherever that is
```
- Counts are random per cast: about 31 small and 9 big on average (an estimate from the rolls above), not a fixed
  number; the older "about 22 small and 6 big" figure was never traced.
- Range (estimate, flat ground at launch height): 15-23 turns in the air, 2.8 to 10 cells from the launch point
  (1440 units for the slowest, 5129 for the fastest kick), uniformly random direction - a wide ring around the
  crater, not a filled square. Real terrain changes it: ground higher than the launch point (the rising cone, its
  rim up to 1024 at 2.5 cells) catches the slower ones early, lower ground (a valley, the sea) lets them fly further.
  Nothing stops a fireball in the air: it flies until it meets the ground.

### Volcano lava flow [exe]
Effect type 34 ("lava flow", state 33, init 0x512A00, per turn 0x512A60) is spawned once when the cone finishes
rising. It is a downhill-following spread, not a disc interpolated between two radii:
```text
init: radius (+0x74) = 3 internal units (1.5 cells), growth timer (+0x70) = 192, accumulator (+0x76) = 0

growing (state_2 = 0), every turn, no rhythm gate:
  scan a (2×radius+1)² window of cells around the cast point
  for each cell with blend > 0xC4 (196, "mature"):
    d = that cell's precomputed downhill direction (map-cell +0xE high nibble, 0 flat, 1-8 the 8 compass dirs)
    flat (d = 0): deepen the cell itself, height += 10 (no spread)
    sloped: push lava one cell in direction d: source height -= 2, target blend += 32, target height += 4,
      both flagged lava + damaged ground; radius grows to cover the farthest point actually reached
    accumulator += 16 per spread step, -= 8 per flat (no-spread) step
  ends (→ state_2 = 1) when the timer hits 0 (192 turns, 16.0 s) OR the accumulator exceeds 0x20000 (131072),
    whichever first - a volcano spreading fast downhill can finish under 16 s; flat ground around the cone
    hits the 16 s cap instead
fading (state_2 = 1), 16 turns (1.3 s): blend -= 8/turn only, no more spread, no more burning
finished: the whole reached footprint becomes an ordinary building-ash scorch record (scorch_add, kind 2
  rectangle, the same 6000-turn hold + 288-turn fade as a destroyed building's ashes - "Building ashes"),
  then the effect frees itself

every turn a cell's blend > 0x9F (159): notify_area(mode 3 = ground-moved + set-on-fire, 0x44F2F0) - the
  caster's own shaman is exempt from the fire bit; every other unit of any tribe (including the caster's own
  people) is set on fire (state 31) every turn it stays on a hot cell; no shield check found in this function
```
Total life: up to 208 turns (~17.3 s) from the cast's end to becoming permanent ash. **It never kills outright**:
only the state-31 fire/evacuation mechanic (already implemented) does. "Lava square" (effect state 38, init
0x5134C0, per turn 0x513570, used e.g. by Earthquake's own fissure) is the same flag/burn mechanics on a single,
static cell: no spreading, blend decays −2/turn below its 0xC4 starting value, self-destructs once it drops
below 0x7F, same per-turn fire-only notify while blend > 0x9F.

The rendered "glowing, linked blobs" look (confirmed this session, see "Building ashes" "Drawn" for the mechanism
in full) is this same blend byte, nothing lava-specific: each cell's +0xA feeds straight into the landscape's
ordinary per-corner colour interpolation, so a hot cell peaks at its own corners and fades toward cold
neighbours (reading as a soft round-ish glow) while two adjacent hot cells keep a bright, undipped shared edge
(reading as linked) - and the brighten-then-fade over a cell's life is +0xA itself rising to 0xFF then cooling
back to 0x7F exactly as traced above, not a separate animation.

**The downhill-direction field is frozen at height-change time, not read live, and is a general terrain
property shared by the whole engine, not computed for lava** (confirmed this session): lava's own spread
(0x512A60) only ever reads map-cell +0xE; it never writes it. The write lives in `level_land_processing_2`
(0x44DF40), the same function that recomputes the blend byte above, reached through `land_level_processing_1`
(0x44DDF0, "recompute the landscape after a height change" - lava's own call to it, right after each spread step,
is what keeps the field current around a growing flow). 0x44DF40 is called from about 32 sites exe-wide having
nothing to do with lava - ordinary terrain-shaping (`landscape_move_2` 0x4043CB, `set_level_height_100` 0x49838F),
level load (`load_level2` 0x484C29), and other effects (firecloud 0x50C618) - so every cell's direction nibble
exists independently of lava and can go briefly stale exactly as our own code worried: it is whatever it was set
to the last time *any* height edit touched that cell or (for untouched cells) at level load, not recomputed every
turn.
```text
for the cell and its 8 neighbours, compass order N, E, S, W, NE, SE, SW, NW (the engine's standard ±2-unit
  3x3 walk, same one the blend recompute above uses):
    start: minimum = the cell's own height, direction = 0 (flat)
    for each of the 8 neighbours in that fixed order:
      if neighbour height < minimum: minimum = neighbour height, direction = that neighbour's number (1-8)
  store: cell +0xE = (cell +0xE & 0xF) | (direction << 4)        # low nibble (another, untraced field) kept
```
No slope-magnitude threshold exists: a neighbour even 1 unit lower than the running minimum wins, so "flat"
means only "no neighbour is strictly lower", not "the terrain here is actually level". Ties are broken purely by
scan order, never randomly: the cell's own height beats every neighbour (a tie keeps "flat"), and among
neighbours of equal height the fixed order above wins - N beats E beats S beats W beats NE beats SE beats SW
beats NW. (A defensive `clamp(direction, ..., 15)` in the same code is never reached: only 9 candidates are ever
compared, so the result is always 0-8.)

Open: **A magical shield does not block catching fire**, now confirmed on both ends: no shield check (+0x14 bit
0x8000) in `notify_area` (0x44F2F0, where the fire flag is set) nor in the person's own life step (0x4D43A0,
where it is consumed into state 31 - "Components"). Still open: the volcano controller's own rock/fireball spawn
windows (0x50E34B/0x50E461/0x50E47F, counted against a local per-function turn counter not yet reconciled with
the absolute cast turn, the fireball window and counts are now settled in "Volcano fireballs"; the rock window
"turns 105-130" is not yet cross-checked against this session's `[40,160]` window); an extra, unnamed effect (type 0x40, state 51) spawned both
probabilistically by the lava's own spread (~1/128 per hot cell per turn) and deterministically by the volcano
controller - role not traced.

### Earthquake lava flows [exe]
Traced 2026-12-08. The fissure is a 2 x 10-cell strip, its orientation from the effect's +0x74 (0-3):
```text
for each strip cell:
    open sea: skip
    lava square 7/0x28
    rng odd: no flow; any coast shape: no flow
    the cell is one of the 2 ends of one long edge of the strip: lava flow 7/0x22 with growth timer / 8
```
So 0, 1 or 2 flows, each on a 50 % roll at an all-land end cell, each growing for **24 turns** (not 192), then the
volcano flow's 16-turn fade.

### Firestorm fireballs [exe]
Per-turn (state 23, per-turn 0x511640 - Ghidra's own name `process_firestorm` is correct here; init pushes
state 23 then loads `FIRESTORM_DURATION` straight from its named address into the duration counter +0x6C, a
direct constant reference, not a coincidental immediate):
```text
every turn: duration -= 1; 0 -> end (0x4EDCF0)
sub-state (+0x2D): 0 -> += 1, return (one turn of nothing right after the cast); 1 -> continue
only when (duration & 3) == 0 (one call in four - this traces, not just infers, "about 55 over 220 turns"):
  two PRNG draws (0x89D178, "x = ror(x*0x9E3D+0x24DF,13)"), each reduced mod 0xC00 (3072) and recentred by
    -0x600 (-1536): an offset up to +-1536 units (+-3 cells) on each axis from the effect's own position - a
    random point in a 6x6-cell square, matching "Per spell" above
  create_unit(class 8, type 4, tribe, point) - the fireball shot ("Fireball shots" in Components); sound 0xB3
  the new shot: speed (+0x5F) = 250, start position (+0x70/+0x74) = the jittered point, aim height (+0x76/+0x7A)
    = ground height there (0x44E940) minus 20 (so the homing check below lands it slightly into the ground);
    flags +0x6E: bit 0 cleared, bit 1 set (the self-attached flame below; NOT the impact smoke burst - see
    "Drawn"); impact spec +0x7C/+0x7D/+0x7E = 7/0x1C/4 and params +0x80/+0x82/+0x84/+0x86 = 80/8/32/0 - what
    effect the shot creates on arrival, read by 0x4BB290 ("Fireball impact" below) - corrects an earlier draft
    of this row, which called these four bytes "movement-arc fields": they were never read as a trajectory, only
    by the impact dispatcher
```
Drawn (the fireball shot itself, 0x4BB440, shared with Blast's own fireball shot - "Fireball shots" in
Components): a dynamic ground light under it while it flies (`sunlight_update_unit_landscape` 0x4010B0, the
same mechanism the firewarrior's own bolt carries, "Drawn" under "The shot 8/6" above); up to 4 trailing
effect 7/0x0A instances, one spawned per turn of flight (clamped 0-4, unconditional) - traced this session
(0x50C410): **hfx 1120, draw class 29, the EXACT SAME sprite the fireball's own glowing ball uses** (confirmed
by eye elsewhere in this doc as "a 16x16 white-yellow fireball") - not a separate dim ember sprite, a trail of
small bright fireball-coloured sprites left behind every turn; not the plain grey smoke puff (7/3) the
firewarrior's bolt leaves; and a self-attached effect 7/0x4F
riding the shot itself (a flame/glow, its sprite cached into the shot's own +0x94) when the shot's flags (+0x6E
bit 1) ask for it - true for Firestorm's own shot, confirmed above. A second, separate burst of 4 randomly
jittered plain smoke puffs (7/3) scattered right at the landing point exists in this same function, gated by
+0x6E bit 0 - **Firestorm's own shot has that bit cleared, so it does not get this burst** (corrects "Fireball
shots" in Components, which describes "smoke" as shared by both Blast and Firestorm; whether Blast's own shot
sets bit 0 was not checked this session).

### Fireball impact (Firestorm, Blast) [exe]
On arrival (0x4BB440's own sub-state 2), before the shot deletes itself next turn: 0x4BB290 reads the shot's own
+0x7C/+0x7D/+0x7E (class, type, "has extra params" flag) and, when that flag is set, first copies +0x80/+0x82/
+0x84/+0x86 into the shared creation-parameter queue (0x892443, already known from `init_unit_type_11`'s own
cast-cost parameter) - then `create_unit(class, type, tribe, pos)`, i.e. **the shot does not hardcode what
happens on impact: the caster's own cast code configures it per spell**. For Firestorm (type 0x1C, init 0x511800):
```text
read the impact cell's terrain-type nibble (map-cell +0xC) and look up table 0x5AA328 (14 bytes/record, the
  same coastal-shape table "Wildmen" uses) bit 0x2 - water:
  water: create_unit(7, 0x2B, tribe, pos) - an unnamed splash/hiss effect (state 40, draw class 32, hfx 1152,
    sound 0x55); not traced further
  land: push params [1, 0, 32, 0] to the queue, then create_unit(5, 0xA, tribe, pos) - a ground-fire SCENERY
    object (the exact same object Lightning's own strike creates, "Lightning" in Components - the Components
    table's own "7/0x0A" for that case is a typo for "5/0xA", this class/type), then 0x4A8C60(fire, 0x16) to
    set its own burn-length countdown - **now fully decoded, "Ground fire, ignited trees, and a burning
    building's flame" below: 22 turns (~1.83s)** - and sound 0xB6
  either way: create_unit(7, 1, tribe, pos) - a "simple blast" effect, its own fields set directly rather than
    through its usual init: radius (+0x6C) = 5 cells (1280 units, matching R in "Blast push and flight") and the
    same push constants 140/98 from that section - this is the "fireball's own simple-blast-that-panics" already
    named in "Per spell" and spells.md, now pinned to exact numbers
  either way, regardless of the branch above: if the impact cell holds a building, 0x408CB0(building, tribe) -
    the SAME call Lightning's own strike uses to set a building burning (occupants out 8 turns later)
```
**No terrain height or blend write happens anywhere in this chain** - the only read of the terrain is the
water/land check above. "The ground is altered" is, concretely, a scenery object placed on top of it (the
ground-fire) plus whatever that building call or the blast's own push/damage do to what's standing there; the
landscape's own heightmap and blend are untouched by Firestorm, unlike Volcano/Earthquake/lava or the land-change
spells. 0x50CCD0 (called at the very start of the impact effect's own init, before the water check, to read the
queue back into local fields) looked like a shared "spawn N debris fragments from queued params" helper common
to several effects - not followed further, since it only affects a debris burst, not terrain.

This session also decoded `hfx0-0.dat` locally to check sprites.md's "by eye, unconfirmed" notes against the
real art (`pal0-0.dat` is 4 bytes/entry - R, G, B, flag - not 3; decoding it as 3 misreads every colour past
the first few, the pitfall that first made these look wrong):
- hfx 1120-1123 (the "shot" sprite already cited under "The shot 8/6") is now confirmed by eye: a small round
  bright ball, shrinking through 1124-1127 down to a single pixel - the flying fireball itself, not a ground
  patch;
- hfx 90-93 is confirmed by eye: a standing, opaque 4-frame upward flame lick - this is the ground-fire scenery
  object's own sprite (class 5 type 0xA, "Fireball impact" above), not a separate "short fire" effect;
- hfx ~1180-1210 are confirmed by eye as a growing/fading smoke cloud then a separate explosion burst - an
  impact effect, distinct from the flying ball.

Net: the authentic look is dozens of small bright balls, each with its own light, ember trail and self-flame,
falling one at a time to scattered points across a several-cell square over about 18 s, each landing in a
brief burst and leaving a small standing flame behind - never a single persistent ground-fire patch. Impact on
our specs: if our own view renders firestorm as one static fire effect instead of a stream of individually
falling, lit, trailed fireball objects, that view (not the already-correct scheduling in `firestorm`/
`EffectKind::Firestorm`, spells.md) is where the "rain of fire" look is missing.

### Lightning, from cast to corpse [exe, measured]
Measured live on level 1 (pop3-rev `docs/cheat.md` "Level 1 from save \"3\"" and "runs 4-6", six casts, logs
`mesurements/lightning_level1*.log`), the rules read from the strike code afterwards.
```text
cast   : the spell shot (8/1) leaves the shaman; a line of 7/0x04 sparks is laid shaman → target
         (about 70 units apart, 20 a turn, 4 turns); the target POINT is stored in the shot and handed on
         Lightning only (shot creation 0x4C21E0, spell type 3): the shot's destination is raised by 1024 and
         pulled back 1536 units (3 cells) towards the caster; the real target goes to +0x57 of the shot and of
         the spell. Each arrival spawns its payload at the destination with the shot's +0x57 copied (0x4BB290)
turn 0 : lightning bolt 7/0x11 at that destination: ground + 1024 there (0x511EF0), 3 cells short of the
         target on the caster's side (measured 1536 in run 3); a cast on a person homes on it, so the bolt
         stood on the person (run 1)
         every person of the TARGET point's cell (not the bolt's), in the cell's list order, at most
         LIGHTNING_NUM_KILLS + 1, except the caster's own shaman, angels of death, +0x14 bits 0x20000/0x8000:
           life = 0, kill credited to the caster, previous state kept in +0x7D, person state 44, +0xC 0x100000
turn 1 : strike 7/0x1E + flash 7/0x20 (state 36) at the bolt; then, at the TARGET point:
           a building on its cell → set burning (0x408CB0); else burn the cell's flammable trees;
           if no tree burnt → ground fire 5/0x0A (24 turns); always a simple blast 7/0x01:
           radius 5 cells (1280), push 140, up 98, 3 turns, no panic flag (see "Blast push and flight")
         8 strands 7/0x2A (state 39) from the strike down to the target, 128 apart in height, for 3 turns
person state 44, one sub-state a turn (0x4D3A80):
  sub 2  : carbonized pose (per-type table 0x5A6F36: wildman..spy object 0xA6 = VSTART 97, shaman 0xA7 =
           VSTART 98, firewarrior 0x1A) - shown for that one turn
  sub 3+ : nothing of its own; the companion blast throws the body like any blasted person (BLOWN,
           VSTART 19 tumbling). The blast's +0x7D flag gives every tribe person it pushes a trail counter
           +0xA4 = 16 + rand(0..15) (0x50BA89): a smoke 7/3 every turn and, while the counter is above 8, an
           ember 7/0x0A (hfx 1120, the fireball's glow) - "trail_effect_tick", "Blast push and flight"
  sub 18 : clear +0xC 0x100000, state 3 (death) - always: nobody survives state 44
state 44 skips the per-turn life step (state flags 0x5A6F79 bit 0x1), so no healing and no drowning
check: a body landing in the sea does not enter person state 2
```
Measured (6 braves in one cell each time, no shield):
- Shot to bolt 4 turns (9.6 cells); bolt to death exactly 17 turns (1.4 s); the body is removed the turn after
  and a corpse controller 10/0x0C (state 12) takes its place.
- Flight: the 3 blast turns add up ("Blast push and flight"): horizontal 190 a turn per axis at the cap, −2 a
  turn; vertical +88..+132 at first, −32 a turn; peaks 1100-1980 over ground at 345, i.e. thrown 2-6 cells.
  Life goes negative while flying (−100 … −300) and a landing costs 700 more for some, irrelevant since the death
  is on the clock. A body still airborne at sub 18 dies in the air (1 in 6 each time) and keeps falling as a
  corpse.
- Landing in water: velocity damped to about 30 % then 0, BLOWN cleared, ordinary standing/walk object; no
  drowning, no splash. No landing on dry ground was seen (both group casts threw everyone into the sea).
- Corpse: died in water → 12/3 at once, 12/4 (the spirit rises, h 1280) 31 turns later, gone at +332 (27.7 s);
  died in the air or on land → 12/0, 12/1 at +3, 12/2 on the ground at +131, 12/3, 12/4 at +166, gone at +467.
- Direction (six casts, runs 1-6): **straight away from the target point on both axes**, as "Blast push and
  flight" (e.g. target north of a group: all thrown south; target on its west edge: all thrown east). A body
  thrown into a building's side bounces: red's large hut stopped everyone thrown north at its footprint edge on
  the next turn and reversed their z velocity. The first runs read as "always towards −z" because of that hut.
  The collision (0x4E9BE0, called by the blown-mode physics with bounce on) has no height test:
```text
new position's cell has flags 0x80200 (0x200 = building) and the unit is not exempt (0x517F10, for +0x10 bits
0x10007 on a 0x200 cell, not traced):
    step the position back 8 units against the velocity's sign on x and on z, until the cell is free
    bounce: if the cell column (x) changed between the blocked and the freed point, vel.x = −vel.x,
            else vel.z = −vel.z (speed kept; drag/gravity as usual afterwards)
```
  So a building is an infinitely tall wall for anything thrown (the run-6 body that rose over 1000 stayed in
  front of it too).
- Landing on dry ground (struck body): it slides about 3 turns with its speed damped (158 → 57) then lies still
  until its death turn. Thrown 5-6 cells inland, most died still in the air and fell on as corpses.
- Neighbours (alive, outside the target cell but within the blast's 5 cells) are thrown the same way, as Blast
  victims (person state 19, then 17), 100 damage on each of the 3 blast turns; landing in the sea drowns them
  (state 2, dead 16 turns later), a hard landing (700) killed 4 of 12, the other 3 on land stood up again.
  Lightning therefore kills well beyond its cell in practice.
- No terrain height changes. One smoke puff from the ground fire every ~10 turns.
- On a building (run 2, the cursor over red's warrior hut): bolt inside the footprint, hut burning (state 4) at
  once with 6 ground fires 5/0x0A within 1-1.5 cells of its centre; nobody killed (people inside are not in the
  cell list); stage 4 → 3 (−100 wood, a wood stock 9/1 with 700 appears) at +47 turns; back to state 1 (needs
  wood, construction look) at +126 ("Burning building" above). On screen the roof burns down to the frame.
- Red's answer to both strikes: its housed people came out after 18 turns and gathered round its shaman, in
  front of the warrior hut; no counter-attack.
- Range: 12 cells from the caster was refused (she walked 3 cells closer first), 9.6 was fine.

### Ground fire, ignited trees, and a burning building's flame [exe]
One shared scenery object (class 5, type 0xA "fire" - `docs/unit_types`; a standing, opaque 4-frame upward
flame lick, hfx 90-93, confirmed by eye above) is the SOLE visible carrier of flame, ground smoke and embers in
every fire context in the game - a bare-ground patch (Lightning's or Firestorm's own impact, "Lightning" in
Components, "Fireball impact" above), a newly-ignited tree/plant, and a burning building alike. It is entered
three ways: created directly for a bare-ground strike; spawned once, on its very first tick, by a flammable
scenery object (tree/plant) that has just caught fire (scenery state 5, entered through the shared "ignite"
trigger - `docs/scenery_states.csv`), at that object's own position; or spawned once by a building entering its
own burning state (state 4, "Burning building" above), at the building's own door-adjacent point. Neither the
tree's own mesh nor the building's own mesh changes pose or texture while burning - the whole visible fire is
this one companion object, placed once and otherwise independent of what it is burning.

Its burn length is armed by one shared helper (`fn(thing, ticks)`, see Reference `0x4A8C60`), which writes the
raw per-turn countdown and, purely by that value's SIZE, picks one of three visual-decay bands for its own
flame-intensity field:
```text
ticks <= 0 or ticks >= 38:  flat intensity, no decay (left at whatever created it)
28 <= ticks < 38:           a late-stage-only decay rate, recomputed again once the countdown drops under 28
1 <= ticks < 28:            decays steadily from the start down to a floor of 1 over its whole remaining life
```
Concretely, every known trigger in the exe: Firestorm's own bare-ground impact patch, 22 turns (~1.83 s, band
3); Lightning's own bare-ground strike patch, 24 turns (~2.0 s, band 3); an ignited tree/plant's own companion
fire, a FIXED 76 turns (~6.33 s, band 1) regardless of which spell lit it; a burning building's own door-point
companion fire, assumed to share the building's structural 127-turn fire (not separately re-armed by a traced
call - the one other `0x4A8C60` caller found, `0x4089AC`/band 1/135 turns, writes these same fields directly
onto the BUILDING object itself, not this companion fire, and was not resolved as render-affecting - see
"Burning building" above).

**The ignited tree/plant's own visible shrink, now fully traced**: the SAME fixed 76 turns above also governs
the tree/plant object itself, independently of its companion fire - its own ignite trigger runs through the
generic class-5 "on state enter" dispatch (`init_unit_class_5`, the same architecture already confirmed for
class 1/10's own per-state ENTER tables), whose state-5 case sets the object's own burn-length field to 76
directly (this is what the companion fire's own 76-turn arm, above, happens to match: two independent clocks
set to the same constant, not one shared field). Every turn of those 76, for ordinary trees/plants (gated by a
per-type flag): the object's own wood/height stock (0-400 for a full size-4 tree, matching `WOOD_PER_SIZE` ×
`MAX_SIZE`) drops by 4, and its own rendered height is recomputed as a smooth, continuous interpolation between
1/6 of its placed height (a "stump" floor) and that full height, proportional to the remaining stock - **this
is the original's actual "tree gets visibly smaller while it burns" effect**, a continuous shrink, not a
sudden drop. At -4/turn, a full tree's 400-unit stock crosses the shared helper's own absolute 100-unit
delete-floor in ~75 turns - matching the 76-turn clock almost exactly, evidently deliberate. The moment it
crosses that floor, the object deletes itself outright (every spell-ignited case - Lightning, Firestorm, the
lava/firecloud spreader) rather than visibly reaching a bare trunk or size 0 first: **the tree disappears,
typically a turn or so before or after its own companion fire (an independent clock) finishes its own settling
sequence** - exactly the "shrinks, then disappears, while the flame is still burning" sequence reported in
play. A separate, rarer ignition path (one unidentified order-kind-13 timer, not reachable from any traced
spell) instead floors the stock at a tiny stub (5 units) and remaps the object into a per-type "burnt
appearance" state rather than deleting it.

Every turn the fire object lives: an ambient crackle sound; once every 8 ticks it re-faces its sprite to the
camera; almost every tick (unless a "no more puffs" flag is set) it spawns a short-lived drifting grey smoke
puff ("smoke", effect 7/3 - `docs/effect_states.csv`) jittered about 32 units from its own position - **this is
the only source of ground smoke around a lightning-struck tree or building**, there is no separate smoke
mechanism, and the last such puff is marked specially. Exactly 4 turns before its countdown reaches 0, it also
spawns one extra "final ember" effect (7/0x4C). Once the countdown reaches 0 it does not simply vanish: it
hands off into a brief shared "settling ash" finish - a lingering, lower-frequency re-damage tick on whatever
building still occupies its cell every 32 ticks, and a visible multi-tick sink into the ground - before finally
being removed (or, only for the one ignition trigger that is not reachable from any traced spell, remapped into
a per-type "burnt appearance" instead of deleted).

Impact on our specs:
- `ground_fire::TICKS` (9 turns, "a guess, ... the exact turn count stays a guess") is now exactly known and
  caster-dependent: 24 turns for Lightning's own patch, 22 for Firestorm's - not one shared guessed constant.
- `tree::BURN_TICKS` (127 turns, "a guess, as long as a building") is now known exactly, and is NOT 127: a
  tree's own burn-to-gone timer is a fixed 76 turns (~6.33 s), independently confirmed both from its own state's
  ENTER case and from the companion fire's own matching arm. It should also not just flip `size` straight to 0
  at expiry - see the next bullet, a tree's own stock visibly drains throughout, continuously, not in one jump.
- `tree::Tree::tick`'s own burning branch keeps `size` constant for the whole fire, dropping straight to 0 only
  on the final tick - the original instead drains the underlying wood stock by 4 every turn throughout (visible
  as a continuous height shrink, not our own 0-4 discrete `size` steps at all) and deletes the object outright
  partway through its own 76-turn clock, once that stock crosses an absolute floor - not at the clock's very end.
- `burning_trees.rs`/`buildings.rs` [client]: both attach several flame billboards directly onto the structure's
  own mesh (a tree's trunk/crown at `BASES`'s 5 points scaled by its height; a grid of flames over a building's
  footprint, `fire_bases`), fading as a shared `fire_height` curve runs down. The original instead places a
  SINGLE standing flame sprite at one fixed point (the tree's own base; the building's own door) via an
  independent companion object - and that object alone, not the structure's own view, is what emits the
  continuous drifting smoke puffs and the pre-extinguish ember, neither of which exists in either view today (a
  building's only smoke today is `smoke::damage`'s one-shot wood-loss puff at turn 48, not a continuous one);
  neither view plays the settling-ash finish before the flame disappears either.
- **Flame billboard size, RESOLVED (2026-11-09, live memory + file decode)**: `fire_flame::SIZE` (0.35) and
  `ground_fire::SIZE` (0.45) are both still "[ours]" guesses in the code, and both are confirmed WRONG - the
  real original is smaller and simpler than either guess. A live ground-fire object (spawned by a real Blast
  cast in the Docker headless rig, `docs/cheat.md` "Docker headless rig", read via `scripts/scan_ground_fire.py`
  - pop3-rev's own tool) gave its true drawable fields directly: `self+0x3A` (draw class, table `0x5A6AF8`) = 2,
  byte0 of that row = `0x03` ("3D object-bank mesh" renderer - a real 3D prop, NOT an `hfx0-0.dat` billboard
  sprite, contrary to this doc's own earlier "hfx 90-93 is the ground-fire's own sprite" reading, which was
  wrong); `self+0x33` (model id) = 5, and that row's own previously-undecoded byte3 (`0x02`) turns out to be an
  `OBJS0`/`PNTS0`/`FACS0` BANK SELECTOR - model id 5 is an empty slot in bank 0, but bank **2**'s object 5 is
  real, and is byte-for-byte identical (same points, same faces) to **bank 0's own object 12** - "the camp fire
  object with tile-136 logs, a third see-through" (`docs/specs/objects.md`'s own banks-2-7-to-bank-0 mapping,
  `0-5 -> 7-12`). Its 8 alpha/`FLAME_TILE`(92) faces give the exact same flame-board bounding box as the ordinary
  camp fire (`catalog::CAMP_FIRE`, bank-0 object 0): `x -80..80, y 0..160, z -80..80` world units (512/cell) = a
  flat **160x160-unit square = 0.3125 cells, exactly matching the existing `campfire::SIZE = 0.31`** (now
  confirmed correct, not a guess, independently of this finding). **Net: the ground-fire scenery object (class 5
  type 0xA) - and therefore the tree-ignition and burning-building companion fire too, which spawn this exact
  same object type, same section above - renders its standing flame at the SAME size as an ordinary camp fire,
  not bigger.** `fire_flame::SIZE`/`ground_fire::SIZE` should both become the confirmed 0.3125 (or reuse
  `campfire::SIZE` directly), not their current independent, oversized guesses. Full static+live trace:
  `pop3-rev`'s `docs/functions.tsv` row `0x4a66c0` (type-0xA follow-up) and `docs/trace-backlog.md` (now
  resolved, left in place as the record of how this was found).
- **The ground-fire's own smoke puff (class 7 type 3, "smoke"), traced in full (2026-11-09)**: it is NOT a
  dedicated mechanism - it reuses the exact same generic "fall + periodic frame-advance" object the falling-spark
  effect (type 4) and the lightning-strand chain also use (`pop3-rev`'s `docs/functions.tsv` rows `0x50bf60`
  init/`0x50bd70`/`0x50beb0`, `docs/effect_states.csv` row 3). Concretely: spawns showing `hfx0-0.dat` sprite
  **314** (an ordinary camera-facing billboard, ~15x16 px) for **4 ticks**, then jumps to sprite **318** (314+4)
  for **3 more ticks**, then deletes - **one object, two sprite frames, ~7 ticks (~0.58 s) total life, no particle
  spread of its own.** The ground-fire object (`0x4A7170`'s own row) spawns a FRESH one of these almost every
  single tick, jittered ~32 world units (~0.06 cells) from its own position - the "continuous drifting cloud"
  look is many short-lived, tightly-clustered puffs overlapping in time, not a few long-lived ones.
  **This is a real mismatch with `fire_flame::FIRE_SMOKE`'s current model** (`Puffs{count:4, life:2.4,
  emit:Loop, spread:(0,0.35), size:(0.1,0.3), opacity:(0.45,0),...}`): `Emit::Loop` spreads a small, fixed count
  of puffs evenly over one shared 2.4s cycle, each individually drifting/rising/fading the whole time - the
  original instead starts a brand new ~0.58s puff almost every tick, each jittered independently, for as long as
  the fire itself lives. `effects.rs`'s own `Emit::Run{gap, until}` (already used by `SINKING`'s totem smoke -
  "puffs round its base, one every quarter second while it sinks") is the right shape for this, not a new
  mechanism: `gap` ~1 tick (`TICK_SECS`), `life` ~7 ticks (~0.58s, not 2.4s), `until` the companion fire's own
  76-turn life, and enough `count` slots to cover `until/gap` so a fresh one starts every tick throughout. The
  real jitter is also a small, roughly CONSTANT ~32-unit (~0.06-cell) random offset at spawn, not a `spread`
  that grows from 0 over each puff's own lifetime - `spread` should stay close to flat (e.g. `(0.06, 0.06)`)
  rather than ramping like `DUST`/`SINKING`'s own outward-moving puffs do. A straightforward retune of the
  existing `Puffs` config along `SINKING`'s own pattern, not a new emission mode or a dedicated view.

### Blast's own cast chain [exe]
Traced this session, since the heading above only ever covered Firestorm's own impact code. The spell's own
class-11 "cast in progress" controller (type 2, `init_unit_type_11`/0x4C14C0 for setup, `spell_unit_processing_1`/
`_2` for its own per-turn state machine) reads its key fields straight out of the SPELL TABLE's own row
(0x5A80D0 + type×0x3E, the already-known per-spell constant table) rather than hardcoding anything per spell:
```text
+0x26 (byte): the shot's own class-8 type to fire               - Blast: 4 (the shared fireball ball, "Fireball
                                                                    shots" above)
+0x28..+0x2C (5 bytes): up to 5 class-7 effect types to create   - Blast: 0x05, 0x03, 0x4E, 0x26, 0x00
    at the controller's own position once the shot phase ends      (0x00 entries skipped)
```
`spell_unit_processing_2` (0x4C23E0, own row) is where this actually happens: its sub-state 5 fires the shot
(`create_unit(8, +0x26 byte, tribe, pos)`, copying the controller's own heading into it) then switches itself to
sub-state 1; sub-state 1 walks the 5-byte list above and `create_unit(7, each nonzero byte, tribe, pos)`. For
Blast (type 2) that resolves the per-spell row's own "fireball shot, then simple blast, burn cell, smoke,
explosion" line to concrete effect types: 0x05 Burn cell, 0x03 the plain grey smoke puff (hfx 314-321, "The shot
8/6"), 0x4E "spell blast" (`docs/unit_types`) - the actual damaging/pushing simple blast, see below - and 0x26
"explosion 1" - a dedicated visual, own init `0x509F03` (own row): a 30-frame alpha sprite burst at **hfx
1099-1128** (`0x4EE700(ptr, 0x1E, 0x44B)`, the already-documented drawable-setter), 9-turn life, sound 0xB2, plus
the same dynamic ground-light call the flying shot itself carries. This is a different, exact sprite range from
this file's own earlier "by eye, unconfirmed" guess of hfx ~1180-1210 for "a growing/fading smoke cloud then a
separate explosion burst" - that guess most likely described a different effect (a volcano fireball's own "Rock
explosion" burst, hfx 1194-1209, already documented under "Volcano fireballs", sits right next to it and shares
the same sound 0xB2).

**"Simple blast" 0x4E's own init (`0x50A467`, own row) resolves this file's long-standing "which exact behaviour
maps to 0x50B630/0x50B6F0/0x50B740" uncertainty**: 0x4E calls the PLAIN, no-parameters init (`0x50B630`, own row)
- not the parametrized one a hand-tuned caller (e.g. the boat-destruction land explosion, already cited as
`0x50B6F0 with 3,2,5,0x62,0x8C,1,0`) uses - then overwrites one extra byte, `+0x7D = 1`. `0x50B630` itself
branches on the global tutorial/special-level flag ("Starting and maximum life"),
**corrected 2026-12-08: the jump is taken when the bit is clear**: flag clear (all campaign play) -> radius 1280
(2.5 cells), max 5 cells, push_k 140, vert_k 98, growth 2 (this section's own "140"/"98"/"1280" defaults); flag
set (tutorial, level 54) -> radius 512 (1 cell), max 2, push_k 140, vert_k 30, and the per-turn blast makes the
hit lethal (damage = life + 1 instead of `BLAST_DAMAGE_PERSON`). Earlier text had the two branches swapped. So
in campaign play Blast's own blast is the 140/98/1280 one; the live vert_k of 132 is still unexplained.

**A second, previously untraced "trailing spark" path, gated on this same `+0x7D` byte** (`0x50B740`, the
per-turn simple blast, around `0x50ba3b`): separately from the already-documented `+0x7A`-bit-1-gated forced
64-turn panic run (fixed counter 24), when `+0x7D` is set AND the pushed person is **hostile** to the blast's
tribe AND stands in the blast's **own centre cell** AND has a tribe (the code compares the scanned cell with the
centre cell; corrected 2026-12-08, earlier text said "shares the blast's tribe"), the trailing-effect counter
(`+0xA4`) is set to a random value in `[16,31]`. Since `trail_effect_tick` ("Blast push and flight")
only shows the bright trail while this counter is above 8, enemies at ground zero of a Blast (and of Firestorm,
Lightning and Volcano blasts, which also set `+0x7D`) get a short bright trail without the panic run.

**"Burn cell" (class 7 type 5, effect state 6) traced (2026-11-09), resolving what actually lights a tree a
Blast hits, and where the smoke comes from**: its own init (`0x509CA3`) just enters state 6; the real body,
`process_burn_cell_obstacle`/`0x50C510` (Ghidra's own name, already cited by address in `docs/scenery_states.csv`
state 5 as one of several callers of the shared ignite trigger, now connected to its own identity/trigger
condition) runs every tick: reads its own cell's occupant list and, for every class-5 (scenery) thing there whose
type is flagged flammable (table `0x5A79C4` bit `0x20`), calls the shared ignite trigger `0x4A7B60` on it -
self-deleting the instant its own cell has no occupant left. **This effect itself never spawns smoke** - it is
pure ignition logic. The actual smoke seen after a Blast hits a tree has two different, already-documented
sources: a one-shot plain grey puff (class 7 type 3) Blast's own effect list creates once at the impact point
regardless of what's there, and - if the tree actually catches fire via this mechanism - the CONTINUOUS smoke
of the companion ground-fire object scenery state 5 spawns at the tree's own base (class 5 type 0xA, emitting a
drifting puff almost every tick for ~76 turns, "Ground fire, ignited trees, and a burning building's flame"
above) - the same object/visual this doc's "Flame billboard size" finding just pinned an exact size to (0.3125
cells). `open-populous`'s own `blast::impact_events`/`ground_fire::burn_cell` (TODO.md "Blast push and flight")
already models "a tree there catches fire, or else a short ground fire" at the mechanism level - this doesn't
change behaviour, it fills in exactly how the original decides "is there something flammable here" (a per-tick
occupant scan, not an instant check) and confirms the smoke is two layered effects, not one.

### Blast panic flag and burning people [exe]
Traced 2026-12-08.

Who panics a pushed person. The per-turn simple blast, for each person it pushes:
```text
if blast.panic (+0x7A bit 0x1) and target is a person not already in state 26:
    unless it is in a building: save its state, person state 26 (64-turn panic run); trail counter = 24
if blast.trail (+0x7D) and target is hostile and stands in the blast's centre cell and has a tribe:
    trail counter = 16 + rand & 15
damage, hostile only: life + 1 under the tutorial flag, else BLAST_DAMAGE_PERSON (50)
```

| Blast maker | panic (+0x7A bit 1) | trail (+0x7D) |
|---|---|---|
| Firestorm fireball impact | **yes, the only one** | yes |
| Volcano fireball landing (3 turns, 2 cells growing to 5, vert 98, push 140) | no | yes |
| Blast's own blast (7/0x4E) | no | yes |
| Lightning companion blast | no | yes |
| Whirlwind, building, vehicle, Angel of Death blasts | no | no |

So only Firestorm panics; Volcano fireballs and Blast push without panic.

Volcano fireball landing: it lands when below the ground height, with **no water branch**: a burn cell
(7/5, tribe 0), a smoke puff (7/3 small, 7/0x42 big), the simple blast above and an explosion (7/0x3E small: hfx
1180, 14 turns; 7/0x3F big: hfx 1194, 16 turns; both sound 0xB2 and a light). It never makes a ground fire (5/0xA)
itself: fire only comes from the burn cell igniting a tree in its landing cell, whose ignition brings the ground
fire ("Ground fire, ignited trees, and a burning building's flame"). No splash or 0x55 on water.

Firestorm fireball on water: a splash 7/0x2B with sound 0x55; its init gives effect state 40,
draw class 32, hfx 1152, 8 turns, speed 0, and on a water cell a second sound 0x2C. No blast, no fire.

A person on fire (person state 31), entry and per turn, its own handler, not Panic's:
```text
enter: a ghost is deleted; speed 110; deselected; timer = 70; heading = rand & 0x7FF (heading-walk mode)
every turn:
    every 8 turns: new heading = rand & 0x7FF (a full re-roll, not a jitter)
    smoke trail counter = 4; scream sound 0x51 (v_onfire)
    life -= LIFE_<type> >> 5 (bloodlust: halved again, BLOODLUST_HEALTH_X); skipped under the "Blow Damage Off"
        cheat
    timer -= 1; below 0: the type's default state (10 for followers), destination = where it stands
life step: drowning check -> person state 2; life <= 0 -> state 3
```
- It walks at 110 towards its heading, turning at its profile's turn rate. A walker cannot step into water (the
  step check refuses a water point), so it never runs into the sea by itself; it drowns only if pushed in.
- Nothing puts the fire out. At `LIFE / 32` per turn from at most full life it dies in about 32 turns (2.7 s),
  about 64 with bloodlust, always before its 70-turn timer ends.
- Panic (state 26) for comparison rolls one heading for its 64 turns, with no re-roll and no damage.

### Whirlwind mechanics [exe, measured]
Re-traced in full: the whirlwind effect (class 7 type 0x14, effect state 21, `process_whirlwind`), its funnel
segments (7/0x29), dust (7/0x2B), torn-off branch (7/0x39), the shared carry step, the person's lift state (person
state 24) and the segments' renderer (a scaled-sprite primitive of `draw_polygons`); addresses and field offsets in
`pop3-rev/docs/functions.tsv` and `effect_states.csv` / `person_states.tsv`. Corrects the previous draft on four
points: the whole cell is scanned, not one occupant; the scanned cell is the one under the funnel's bottom segment,
not under its centre; scenery types 7-8 are plants, not wood piles; wood piles (scenery 0xB) are lifted and
carried, not ignored.

Measured live (2026-11-18, `D3DPOPTB.EXE` in the Docker rig, save "25bis", four casts, one moved onto the sea by
memory; `pop3-rev/scripts/watch_whirlwind.py`, write-up in `pop3-rev/docs/cheat.md` "Whirlwind, live"): every
timing, height, width, frame offset, the steering intervals, the colour lag and the spiral below matched.

The tornado unit itself is invisible (its init sets no drawable): what is seen is a chain of 16 segment units it
owns and moves, plus a dust puff it drops every turn.

```text
spawn (spell arrival, at the target T; the spell unit also copies the caster's position C into it):
    state 21, sub-state 0 (active)
    active = 200
    wander = 100                   # turns spent homing on T
    steer  = rand & 7              # re-aim countdown
    heading = rand & 0x7FF         # 2048 per turn
    speed  = 120                   # world units per turn, constant for the whole life
    home   = T
    16 segments, i = 0 (top) .. 15 (bottom), a linked list from the top one:
        p = T + (0, 0, 1440); for each i: p.x += J(); p.z += J(); p.h -= 90; segment i at p
        width scale  = 512 / (i + 1)             # /256: 512, 256, 170, 128, ... 32: top widest
        sprite       = 1136 + ((frame_counter - i) & 15)   # hfx0-0.dat 1136-1151, staggered by 1 per segment
        colour class = 5 if the target cell is sea, else the segment default 4
    J() = (rand & 0x27) - 20     # one of -20..-13 or 12..19: never 0, mean -0.5

every turn:
    active -= 1; if wander > 0: wander -= 1
    if active == 0 and sub-state != 0: end (below)
    if sub-state == 0: (re)start the wind loop sound 0xA3
    else if active < 12: stop sound 0xA3
    move: pos += 120 along heading (no terrain or water test: it crosses sea); pos.h = ground height under it
    lift = 0 if sub-state == 0 else (active - 8) × 90
    p = pos + (0, 0, 1440 + lift)
    for each segment, top to bottom:
        p.x += J(); p.z += J(); p.h -= 90; put the segment at p
        segment.colour = colour of the segment below it (one-turn lag per segment)
    bottom segment's colour from the cell under p (the last p):
        sea → 5; else by the cell's blend byte: > 0xD4 → -1, > 0xC8 → 3, > 0x7F → -2, else 4
    if sub-state == 0: act on every unit of the cell under p (below)
    if sub-state != 0: delete the top segment (one per turn)
    spawn a dust puff (7/0x2B) at p, tribe = the tornado's
    steer -= 1; if steer <= 0:
        if wander > 0: steer = rand & 7;  heading = angle(pos → home)   + rand % 455 - 227   # ±40°
        else:          steer = rand & 31; heading = angle(C → pos)      + rand % 853 - 426   # away from C, ±75°
    if active == 0: active = 24; sub-state += 1   # first time: start dissipating; second time: end
```
Times: 200 active turns (16.7 s), of which the first 100 home on the target and the last 100 drift away from the
caster; then 24 dissipating turns (2 s); 224 turns (18.7 s) in all. At 120 units per turn the funnel covers 0.23
cell per turn; homing with ±40° of noise re-aimed every 1-7 turns, it circles around the target cell rather than
stopping on it (measured: it stayed within about one cell of its target for the 100 turns, then left in a nearly
straight line, 2 cells per 16 turns).

**Dissipation, as drawn**: on the first dissipating turn the whole chain is redrawn 1350 higher (lift = (23 − 8) ×
90), and lift then drops by 90 per turn while the top segment is deleted each turn. The two cancel at the bottom:
the lowest segment stays 1350 above the ground for the whole phase while the column shortens from the top, so the
funnel visibly lets go of the ground and shrinks upward into nothing over 16 turns (1.3 s); the last 7 turns have
no segment left, only the dust (still spawned at the tornado's position) and the dying wind sound. No victim is
taken during dissipation, and a person already lifted is thrown at once (its holder's sub-state is no longer 0).

**The wobble**: each turn every segment is re-placed from the one above it with a fresh random step of 12-20 units
per axis, so the column is a random walk recomputed from scratch every turn: the bottom is typically about 65 units
(1/8 cell) off the tornado's centre, at most 320, and the whole funnel jitters every turn instead of swaying
smoothly. The heights are fixed: segment i is drawn 1350 − 90 i above the ground (top 1350, bottom 0).

**Colour, progressive**: only the bottom segment samples the ground; each other segment takes the colour the one
below it had, so a new colour climbs the funnel one segment per turn (16 turns, 1.3 s, bottom to top) and climbs
back the same way when the tornado leaves the sea (measured: 8 turns after reaching the sea the bottom 8 segments
were class 5, the top 8 still 4; all 16 after 16 turns). Dust puffs take their colour from their own cell at spawn,
with a quirk: over land the 0xD4 and 0xC8 thresholds are written and then overwritten, so dust is only ever -2
(blend > 0x7F) or 4 over land, 5 over sea (and over sea each puff plays the water splash sound 0x2C).

#### What is drawn
| Piece | Unit | Sprites (`hfx0-0.dat`) | Draw class | Life | How |
|---|---|---|---|---|---|
| funnel segment ×16 | 7/0x29, effect state 11 (passive: the tornado moves it) | 1136-1151, one fixed frame per segment | 0x22: renderer kind 0x11 | the tornado's | camera-facing sprite, bottom-centred, scaled by its width scale/256 in width and 1× in height, alpha-blended and tinted by its colour class |
| dust puff (the same unit Firestorm drops on water, "Fireball impact") | 7/0x2B, effect state 40 | 1152-1159 (class byte 1: 8 frames) | 0x20: renderer kind 1 (billboard) | 8 turns, does not move | on the ground (height snapped), one per turn, so a trail of ~8 puffs behind the funnel |
| torn-off branch | 7/0x39, effect state 44 | 1584-1592 (9 frames) | 0x26: renderer kind 1 | until it lands | carried, then thrown like a person (below) |
| lifted person | the person, state 24 | its pose kind 12: anim 19 (followers), 31 (wildman), 61-64 (shaman) | the person's | 11-18 turns per catch | spiral (below), then the ordinary flung/tumbling flight |

Segment renderer (renderer kind 0x11 queues a scaled-sprite primitive): the segment's sprite (no animation: draw
class 0x22 has 0 frames), width = sprite width × width scale / 256, height = sprite height × height scale / 256,
drawn bottom-centred on the screen point of the segment. If the colour class is −15..15 the sprite is drawn
alpha-blended through colour table `c` of `data/alpha.dat` (64 KB, loaded as the base of a run of 4 KB tables, one
per class); in this Direct3D build a table is reduced to one vertex tint: the palette colour the table gives to row
0x2F (tint 2 at full strength) over palette colour 0x82, white for none. Read from the shipped files (every
`pal0-*.dat` gives the same answer): class −2 → palette 139 (#FF2500), −1 → 153 (#DB8707), 3, 4 and 5 → palette 130
(#FFFFFF, no tint); the live palette gives the same colours [measured]. So in this build the funnel keeps the
sprite's own gold (measured on screen: average funnel pixel RGB 210/160/65 over dark land (class 4) and 210/160/65
over sea (class 5): no visible change), and only ground whose blend byte is above 0x7F (classes −2 and −1, not
crossed in the measurement) tints it red-orange (#FF2500) or orange (#DB8707) - expected from the code, not seen.
Any "it changes colour over water" therefore belongs to the software renderer, where the table remaps every pixel
(not measured). Height scale: it reads 256 (1×) on every live segment [measured], although no writer was found
statically (the spawner writes only the width scale): segments are drawn at the sprite's own height, widths 2×, 1×,
0.67×, ... 0.125× from top to bottom.

**The sprites and their blending** [exe, measured]: all three pieces are alpha sprites of `hfx0-0.dat` (no mask, no
shadow: transparent runs of the RLE are simply not drawn, every drawn pixel is `tint << 4 | strength`, sprites.md
"Alpha"). Funnel frames 1136-1151: 80 × 50 each, a soft horizontal elliptical ring (a slice of swirling air), all
tint 2 at strengths 1-15 (thin, mostly faint: 18 % of the pixels at strength 1); the 16 frames are the ring at 16
phases, and a segment keeps the frame it was given at spawn for its whole life (measured: 58 of 61 segments never
changed), so the column does not spin: its life comes from the staggered phases and the per-turn jitter. Dust
1152-1159: 80 × 41, tint 2 at strengths 1-6, a puff that spreads and thins into specks over its 8 frames. Branch
1584-1592: 60 × 40, the darkening tints 8-15 (a dark twig silhouette tumbling over 9 frames). On screen (Direct3D)
tint 2 comes out gold, #E7B33F (`alpha.dat`, palette 155), not the cream of the level's `al0-X` tables: the funnel
and the dust are a translucent gold, opacity strength / 15, multiplied by the segment's colour-class tint (white
for 3/4/5; red-orange for −2, orange for −1). Expected on bright ground (from the code, not seen): gold × #DB8707 ≈
#C65F02, gold × #FF2500 ≈ #E71A00. Corrected 2026-12-08: the gold is the rig's fallback table; with the level's
`al0-X` (the normal case) the funnel and dust are cream, brown over land and cyan-grey over sea ("Alpha tables
and colour classes").

#### What it does to the cell under the bottom segment (active phase only)
Every unit linked in that cell's unit list, by class:
- **Person** (any tribe, own shaman included):
  - skipped: an angel of death (type 8), shielded, already lifted (state 24), or carrying an untraced flag (that
    one only gets marked: not traced what it is);
  - inside a building: pulled out first (the eviction combat uses);
  - then (unless it is in a state transition): old state saved, **state 24**, holder = the tornado; scream: 0x1A
    (own shaman) / 0x89 (another tribe's shaman) / 0xD2 (anyone else).
- **Effect 7/0x1B** (an insect-plague bee) with sub-state < 4: sub-state 4-7 (`(rand & 3) + 4`) and held by the
  tornado - the swarm's bees get caught (the bee's side not traced).
- **Building**, unless its type is exempt (a per-type flag, the library and prison among them): with a 2/8 chance,
  one wood pull: a real, unowned wood pile (scenery 0xB) is dropped at the building and 100 wood leaves its stock,
  the stage drops when the stock crosses a stage; the building is notified (the impact accumulator lightning and
  firestorm use). If it lost its stage or was destroyed, that stage's pieces fly off as mesh debris (the old
  stage's) with the wood-crack sound 0x12. A building at 0 wood is destroyed by the same pull (ashes). Buildings
  never fly; the wood piles they shed do, if the funnel is still over them next turn.
- **Scenery**:
  - trees (types 1-6), 4/8 chance: if the tree still holds 100 wood or more, a **torn-off branch** (7/0x39) is
    spawned at it with the snapping sound 0xD4 and held by the tornado; then the tree loses 100 wood (which shrinks
    it and removes it at 0);
  - plants (types 7-8): deleted outright, no effect;
  - **wood pile** (type 0xB) not already held: held by the tornado and flagged airborne, so its own per-turn
    carries it;
  - anything else: nothing.
- **Vehicle**: a simple blast (7/1) at it with the tornado's tribe, radius 5, push 140 / 98 (the Blast/Lightning
  values). Its own "spin" state 9 is set elsewhere (not found).

#### The spiral: lifted people, branches and wood piles
One step shared by all three, `n` being the carried thing's own counter (its sub-state):
```text
rise   = 19402 n / 256                       # ≈ 75.8 n
height = tornado ground height + rise + rand % 19402 / 256 − 37     # ±37 of noise
radius = 255 × rise / 1440                    # ≈ 0.177 × rise: 13 at n = 1, 241 at n = 18
angle  = 323 n (2048 per turn)                # ≈ 57° more per turn: about 3.3 turns per revolution
pos    = tornado centre + radius × (cos angle, sin angle); height never drops below the previous one
```
The spiral is around the tornado's centre, not around the wobbling segments. A rise of 1440 (the funnel's top) is
reached at n = 19, which is exactly where it ends.
- **Person** (state 24; entering it drops it from any vehicle, stops it, runs an untraced helper and starts n at
  `rand & 7`): each turn n += 1; while n < 19 and the tornado exists and is still active (sub-state 0), one spiral
  step. Otherwise it is **thrown**: velocity zeroed, a 192 push at a random angle (the slope-scaled push helper),
  vertical velocity 230, last attacker = the tornado's tribe, and back to the type's default state: the ordinary
  flight and landing take over (`FALL_OUT_OF_WW_DAMAGE` 700 on a hard landing). Lifted for 18 − start turns (11-18)
  when nothing interrupts, from a first height of 75.8 × (start + 1): a person caught with start 7 appears 600
  units up at once. **Caught again** [measured]: a thrown person still in the cell under the bottom segment next
  turn is caught again with a new `rand & 7` start, and since the spiral never lowers it, it keeps the height the
  throw gave it and circles there; repeated catches ratchet it up (one spy: 1560, 1860, 2058, 2334 above sea level
  over four catches, airborne from turn 0 to turn 107 of the tornado). Measured rises matched the formula (n = 4:
  341 above the ground for 303 ± 37; n = 18: about 1395 for 1364 ± 37).
- **Branch** and **wood pile**: the same spiral with n from 0 while the holder exists (the dissipation does not
  release them); at n = 19, or when the holder is gone (n then restarts at `rand & 7`), the same throw (192, 230);
  measured on two wood piles: n 0 → 19 in 20 turns. A branch is removed on landing; a wood pile lands as a wood
  pile (state 2, unless it lands on a water cell: then not traced) wherever the throw takes it.

So, to the question "what can be lifted": people (not angels, not shielded), wood piles (including the ones it
pulls out of buildings) and branches torn off trees. Trees, plants, buildings and vehicles are hit in place.

### Whirlwind leftovers [exe]
Traced 2026-12-08.
- A person thrown out lands with the ordinary blown landing: 700 damage when falling at 200 or faster, which a
  throw from the funnel always reaches (kills spies and firewarriors with the file values); landing in water
  drowns it anyway.
- Over sea the funnel and dust are tinted cyan-grey (with the level's `al0-X`, "Alpha tables and colour
  classes"), climbing one segment per turn; the rig's all-gold look is the fallback table.
- Its end is as traced (lifted 1350, shrinking from the top over 16 turns); the "splash" seen on water is the
  dust puffs still spawned at ground level during the 24 dissipation turns, each with sound 0x2C.
- Drawn height: segment anchors from the ground to 1350 (the start's 1440 loses 90 before the first segment),
  each an 80 × 50 sprite drawn bottom-centred, so the visible top is 1350 plus 50 sprite pixels.
- A vehicle under the funnel gets a simple blast every active turn (radius 5, push 140, up 98): 50 damage a hit
  to another tribe's vehicle, which is wrecked at 0 life. The vehicle's spin-then-explode state 9 exists but no
  writer was found: it looks unreachable from the whirlwind.
- A bee caught by the funnel spirals with it for 16-19 turns (through the dissipation too), then is released and
  hangs where it was, about 1440 up (inferred: nothing in its handler lowers it).

### Erosion passes [exe]
Per-turn (state 24, per-turn 0x50FF30 - Ghidra's own name `process_erosion` is correct, despite sitting in the
same code area as the shot handlers; init at 0x509DC8, the class-7 type 0x17 case of `init_unit_type_7`'s
dispatch table, pushes state 24 then sets the duration counter +0x6C to a bare 64, not a named constant):
```text
every turn: duration -= 1; duration == 0 -> end (teardown, no pass this tick)
  else: two PRNG draws, each "& 7, - 4": a jitter of -4..+3 half-cells on each axis around the own position
        call 0x4983A0(jittered point, 4) - one hydraulic-erosion pass
```
Decrement happens before the end check, so the effect runs 64 ticks (5.33 s) but only **63 actual passes**
(the 64th tick just ends it) - 5.25 s of visible erosion, matching the per-spell table above.

0x4983A0 scans an 8 x 8-cell window centred on the jittered point (the `4` argument is doubled internally to
the window's full side length) and, per cell, compares its height against each of its 8 neighbours - the 4
diagonals weighted by 0xB505/0x10000 (~=0.707, a genuine distance correction), the 4 orthogonal ones
unweighted - keeping the steepest downhill one and the count of neighbouring cells that flow into it. That
per-cell flow count is normalised against the single largest flow count found anywhere in the window this
pass (divide 1.0 by the max, in 16.16 fixed point), then combined with a per-cell factor and randomised
multiplicative terms (constants 0xC350 = 50000 and 0xFA0 = 4000, plus a `(prng & 0x7FFF) + 0xC000` term, i.e.
roughly a 0.75-1.0x jitter) to get the actual height change applied to that cell, all carried internally in
16.16 fixed point. **The exact closed-form combination of those terms (and so the literal height-per-pass
number) is still open** - this session traced as far as identifying the pieces (next step: finish reading
0x498741-0x498883's fixed-point chain, or measure live - cast Erosion on a sloped area in a test level and
sample several cells' heights every turn with `livemem.py`, which would settle it faster than finishing the
static trace).

Two things are now confirmed that were open before: the write-back **floors each cell at height 0** (`cmp
[cell],0 / jge / else set 0` immediately before the store, 0x4988EA-0x4988EF) - ground never goes negative,
it erodes down to sea level and stops, confirming "it can go down to 0 (water)" literally; and the result is
converted back from 16.16 fixed point (`sar ebx, 0x10`) and written as a plain integer into the live
heightmap, then followed by the same two calls every terrain-changing effect ends a cell change with -
`0x44DDF0(cell, r, 1)` (landscape recompute) and `0x44F2F0(1, cell, r, -1)` ("ground moved" flag, "Terrain
changes: what reacts") - so persons/buildings/vehicles on eroded ground react exactly as they do to any other
terrain change, nothing erosion-specific.

This is a real steepest-descent slope pick, a different algorithm from land bridge/flatten's "converge toward
a target height": erosion looks at local slope only, confirming "ground washed downhill" literally rather
than as a figure of speech.

Impact on our specs: ours applies one instant, flat, radius-4, -120 height drop (spells.md); the original
instead runs 63 of these small, locally-slope-following passes over 64 ticks (5.25 s), each jittered within a
few cells of the target and touching only an 8 x 8-cell window, following the real local slope (diagonal
neighbours weighted ~0.707) rather than a fixed radius and depth, with each cell individually floored at 0 -
a visibly gradual, small-footprint erosion that approaches sea level and stops, never a sudden crater and
never undershoots into negative height. The exact per-pass height delta is still open (see above).

### Swamp: drawing, and the reedy-grass / mist ground dressing [exe]
The Swamp spell's effect (7/18, init 0x511340 → 0x511400 for the kill state, "Per spell" above) sets its own
draw class directly (`mov [unit+0x3A], 0x34`, i.e. 52) without going through the usual drawable setter
`0x4EE700`, so its sprite index `+0x33` stays 0 (the class-7 default, set by the shared init 0x50BCD0 as
`0x4EE700(&unit+0x33, 0, 0)`). It has no in-world ground sprite: its only visible trace is the aerial/overview
map icon `hfx0-0.dat` 81 (a small grey-teal striped shape, read as a headstone; `sprites.md` "swamp (RIP
tombstone)"). This matches "No terrain change" in the per-spell table: casting Swamp does not paint anything
on the ground, it only marks the map and starts killing people in its 3x3 cells (state 19, 0x511400).

The actual marsh/swamp ground look comes from two separate, unrelated class-7 effect types that level
designers place directly (not spawned by casting the spell): 7/84 "reedy grass" and 7/85 "swamp mist"
(level-format.md's effect-model list, "81-90").
- 7/84 "reedy grass" (init 0x513620): a plain opaque billboard, same renderer as the volcano rock (draw class
  0, `0x46895E`): `0x4EE700(&unit+0x33, 0, 0x219 + rand(0x89BC72) % 12)`, i.e. one of 12 `hfx0-0.dat` frames
  537-548 picked at random — olive-green tufts of reed/grass, no flower head (checked by decoding and viewing
  all 12 frames against `pal0-0.dat`).
- 7/85 "swamp mist" (init 0x50C050): an alpha-blended billboard, draw class 0x33 (51):
  `0x4EE700(&unit+0x33, 0x33, 0x626)`, hfx sprite 1574 (within the 1538-1592 alpha range) — a dark muddy-brown
  blotch, not a drifting fog despite the name; it is painted flat, presumably tinting the ground to look wet/
  mired.
- Neither type's sprites (checked: hfx 2-6, 78-85, 537-548, 1574-1576) show anything resembling a flower; no
  "flower" sprite tied to swamp was found. Open: what sprite the user means by "the flower on it" — possibly a
  specific frame not yet checked, or a different system (level editor decoration, generated-map flora) not
  traced here.

### Insect plague ("Swarm"): the cloud itself is invisible, drawn only by its own spawned bee-dots [exe]
Traced this session (2026-10-20) to answer "how are the bees rendered", complementing the already-documented
mechanics in "Per spell" row 5 (60 insects, 200 turns, 6-cell leash). The spell's single effect byte (spell
record, model 5, `base = 0x5A80D0 + model*0x3E`, the per-type effect byte at `+0x28`) is class-7 type 0x15; its
init thunk (table 0x50A59C, index `type−1`) is a one-liner forwarding to a dedicated function, `0x510020`
(the cloud's own setup) — not the generic drawable path every other traced class-7 type above uses:
```text
init 0x510020:
  height = ground(cast point) + 200          # hovers 200 units above the ground, not on it
  speed  = 80                                # SPEED, already cross-confirmed ("Walking speed")
  duration (+0x6C) = 200                     # 16.7 s - matches "Per spell"'s 200 turns exactly
  insects-left (+0x72) = 60                  # matches "Per spell"'s "60 insects" exactly - this is that counter
  home position (+0x75) = the cast point     # its own anchor, read back every turn (below)
  heading (+0x57) = random 0..2047; re-aim timer (+0x70) = random 0..31 turns
  5 target slots (+0x79..+0x89) cleared; a "flying/no-collision"-style flag (+0xC bit 0x80) set
```
**It never calls `0x4EE700`, the usual drawable setter, anywhere in its init or its per-turn code** (checked the
full body of both) - so it keeps whatever the shared class-7 init (`0x50BCD0`, run before every type's own init)
already set: `0x4EE700(&unit+0x33, index=0, class=0)`, the same "class-7 default" the Swamp write-up above
names and confirms draws nothing. The swarm's own wandering point is therefore invisible in the world, same
convention as Swamp's own body - not an oversight unique to this session's trace, a shared pattern for effects
whose role is pure simulation, not a drawn shape.

Per turn (state 0x16/22, not 23 - an easy off-by-one trap in this table, see the Reference row below -
`0x510120`, Ghidra's own name `process_insect_plague` is correct):
```text
every turn: play ambient sound 0xA4 (unconditional unless a flag is set) - the only direct audible trace
sub-state 0 (the first 4-ish turns after cast): just a delay, then falls into the main loop below
main loop, every turn:
  d2 = squared distance from home (+0x75) to current position
  if d2 > 0x900000 (~6 cells, matching "at most 6 cells from the target"):
      heading = angle(current -> home) (0x586074) + a small random jitter (±63)   # steers back toward the cast point
  else, once every re-aim timer expiry (random 0..31 turns): heading = a fresh random angle
  move one step at speed 80 along the current heading (the standard move helper, 0x4E6A70)
  every 64 turns (duration's own low 6 bits == 0): look for a nearby enemy to "raid" (not re-traced this
    session - the kill/panic/building-raid mechanics are already in "Per spell" row 5)
  while insects-left (+0x72) > 0: spawn one class-7 type-0x1B "bee-dot" (below) at a random offset up to about
    ±320 world units (roughly half a cell) from its own current position, on every tick this runs (0x510D40)
```
The visible "bees" are these separately-spawned type-0x1B instances, not the cloud itself - up to 60 of them
over the spell's life, matching "Per spell"'s own count. Type 0x1B's init (table index 0x1A, `0x509E19`) DOES
call the normal drawable setter: `0x4EE700(&unit+0x33, index=0, class=0x1A)` (table `0x5A6AF8` row 26, renderer
byte 0x0D - not one of the already-named renderer bytes 0/1/3 elsewhere in this doc, so its exact visual
(a single hfx sprite id? a special multi-point renderer?) is not identified this session), hovering 50 units
above the ground. Its own per-turn (`0x510CB0`) idles for its first 4 sub-states, then cycles a ~19-step
sub-state loop (wrapping at 23): while it holds a "reference unit" (+0x74, the same per-unit target-tracking
field style as the wildmen's own "idle near a reference unit", "Wildmen") it repositions itself each step
relative to THAT unit's current position (`0x49BCF0`) rather than its own spawn point - i.e. once the cloud has
picked a victim, its bee-dots visibly orbit the victim, not the cloud's own wandering point. Not confirmed this
session: whether the spawner (`0x510D40`) copies the cloud's own current target into each new bee-dot's `+0x74`
at spawn (plausible from the shared field convention, the actual write wasn't single-stepped), and the bee-dot's
own expiry condition (its own duration field wasn't read this session).

**A few bee-dots ARE tribe-coloured, confirmed (2026-10-20, following up a direct question):** right after
`0x510D40` allocates each new bee-dot, one more LCG draw (`& 0xF`) gives a 1-in-16 chance (about 6%); on that
roll it reads the new bee-dot's own tribe (`+0x2F`, inherited from the caster at `alloc_unit` time) into a
per-tribe byte table at `0x5A89CA` (stride 5) and stores the result in the bee-dot's own `+0x8A`; the other
15/16 of spawns instead store one fixed global byte (`0x89C6F5`, not tribe-dependent) there. `0x5A89CA` is the
SAME underlying table "Status markers over people" already names as `0x5A89CB` for the shield rings' own
`tribe_colour[tribe]` (that code reads the record's byte+1; the swarm reads byte+0 - one shared 5-byte-per-tribe
struct, two different fields, not two tables) - **and byte+0, read directly against the shipped `pal0-0.dat`
this session, is each tribe's own flag-coloured palette index**: tribe 0 `0xDA` → RGB (35, 51, 111) dark blue,
tribe 1 `0xF2` → (95, 7, 7) dark red, tribe 2 `0xEC` → (163, 119, 19) mustard/gold, tribe 3 `0xE2` → (23, 103, 63)
dark green - an exact match to the four player colours. `draw_polygons` (`0x46AE3D`) reads a unit's own `+0x8A`
back, multiplies by 4 into a small cached RGB table (`0x87EFF8`, runtime-built, not static exe data - likely a
fast palette-index→RGB cache shared with other flat-colour draws, not bee-specific) and passes the result to a
dedicated flat-coloured-point draw call (`0x4B7F90`), distinct from the ordinary textured hfx billboard path -
strong circumstantial fit (it is reached reading the SAME `+0x3A`/table-`0x5A6AF8`-row fields the bee-dot's own
init sets, right in the same code neighbourhood) but the exact dispatch value that selects this specific branch
over `draw_polygons`'s many other small per-kind cases was not pinned down this session. Net picture: roughly one
spawned bee-dot in sixteen flashes the caster's own tribe colour as a plain coloured point, the rest share one
fixed neutral tint - matching "probably a few are coloured" exactly, not an all-or-nothing effect.
- Impact on our specs: TODO.md "Spells" - Swarm isn't implemented client-side yet; when it is, the original's
  own look is a diffuse, slow-wandering scatter of ~60 small point-sprites hovering above the ground (clustering
  around a current victim once one is picked), not one big cloud sprite or a ground-level mist like Swamp's own
  (deliberately absent) rendering - with roughly 1 in 16 of those points recoloured to the caster's own tribe
  colour (the same four flag colours `0x5A89CA` gives, see above), the rest a fixed neutral tint.

### Poses, invisibility, cursors and spell art [exe]
Traced 2026-12-08.

**Pose picker**: state -> action, then `[action x 9 + type]` -> object -> VSTART:
```text
blown: action 12 (or 2); states 1,3,12,19,25,29,39,44 -> 0 (idle); 11,14 -> 3; 24 (whirlwind) -> 12
states 26,31,40 -> 25; 15 / 16 -> objects 2 / 3; any other state -> 1 (walk), or 0 when not moving
carrying wood: action 0 -> 4, 1 -> 5
```

| Action | Followers | Wildman | Shaman |
|---|---|---|---|
| 0 idle | 6 | 1 | 53 |
| 1 walk | 5 | 0 | 77 |
| 2 | 37 | 31 | 73 |
| 11 | 16 | - | 53 |
| 12 | 19 | 31 | 61 |
| 20 | 40 | 31 | 45 |
| 25 / 26 | 52 | 0 | 77 |

- Stranded: plain idle (VSTART 6), or 10 when carrying wood; not a special arms-up pose.
- Drowning: action 26 = VSTART 52 for followers (the panic run), walk for wildman and shaman; the body lying with
  the spirit rising is the spirit's climbing sub-state (VSTART 40), not the drowning pose.
- Wildman death: the spirit's climbing sub-state, VSTART 31.
- VSTART 16 is the pre-fight kick only; the whirlwind uses action 12 (19 / 31 / 61).

**Invisibility ends** when its timer runs out, and also on spy arson, a preacher's strike, an attack order on a
building, a firewarrior's shot, and **on entering a fight (person state 25)** - for both fighters; pre-fight does
not. **Flicker near the end** (own tribe only), by the timer `t` (one step per 8 turns): `t >= 24` steady
translucent; 14-23 blink with mask 4, 6-13 mask 2, 1-5 mask 1 (`frame_counter & mask` translucent, else opaque).

**Cursors.** While aiming a spell the pointer is the gold arrow, POINT0 30-33 looping one frame per drawn frame,
with the spell badge (spell record +0xC: Burn/Blast 41, Lightning 49, Whirlwind 44, Swarm 46, Invisibility 45,
Hypnotism 47, Firestorm 54, Ghost Army 43, Erosion 50, Swamp 53, Land Bridge 48, Angel 55, Earthquake 52,
Flatten 51, Volcano 56, Convert 42, Armageddon 40, Shield 39, Bloodlust 38, Teleport 57). A cast not allowed draws
hfx 589 (a red "no" circle) over the badge; out of range adds a walking figure (POINT0 80-83) beside it (inferred
"will walk"). Order cursors advance 12 steps a second of real time.

**Panel icons:** Shield hfx 408/409/410 (castable/faded/held), Bloodlust 411/412/413. **Lightning's bolt** has no
sprites: it is screen lines (white, alpha 200) between strand points, plus a spark burst at the start and the
flash hfx 1361. **Tints** (D3D: one vertex colour per table): shield rings blue #333FCB, red #FF2500, yellow
#DB8707, green #2FAB63; low-health sparkles, bloodlust bubbles and the hypnosis halo gold #E7B33F (computed from
the tables, not measured). These values hold for the rig's fallback table only; with the level's `al0-X` see
"Alpha tables and colour classes".

### Effect sprites, animated tiles and the frame clock [exe]
Traced 2026-12-08. Effect sprites (`hfx0-0.dat`) per effect type; the frame advances once per drawn frame and
loops, except the one-shot ones, which end on a blank sprite; life counts in turns:

| Effect type | Name | Sprites | Frames | Life |
|---|---|---|---|---|
| 0x1D | big fire | 1090-1098 | 9 | 64 |
| 0x26 | explosion 1 | 1099-1107, one-shot | 9 | 9 |
| 0x27 | explosion 2 | 1108-1119, one-shot | 12 | 12 |
| 0x0A | ember trail | 1120-1123 | 4 | |
| 0x29 | whirlwind element | 1136 | | |
| 0x2B | whirlwind dust | 1152-1159 | 8 | 8 |
| 0x33 | site rock debris | 1160-1179 | 20 | |
| 0x3E | explosion 3 | 1180-1193, one-shot | 14 | 14 |
| 0x3F | rock explosion | 1194-1209, one-shot | 16 | 16 |
| 0x43 | smoke cloud, constant | 1210-1223 | 14 | 14 |
| 0x42 | smoke cloud | 1224-1239 | 16 | 16 |
| 0x3A | conversion flash | 1240-1247, one-shot | 8 | 8 |
| 0x44 | fireball 2 | 1248-1263 | 16 | |
| 0x3B, 0x10 | hypnosis flash, hypnotism | 1264-1279, one-shot | 16 | 16 |
| 0x40 | lava gloop | 1280-1287 | 8 | 8 |
| 0x3C | sparkle | 1288-1303 | 16 | 16 |
| 0x3D | small sparkle | 1294-1299 | 6 | 6 |
| 0x46, 0x47 | orbiter, big sparkle | 1288-1291 | 4 | 4 |
| 0x41 | splash | 1304-1319, one-shot | 16 | 16 |
| 0x4A / 0x4B | building smoke full / part | 1329-1344 / 1385-1400 | 16 | forever / 16 |
| 0x4C | building damaged smoke | 1345-1360 | 16 | |
| 0x20 | lightning flash / ghost poof | 1361-1368 / 1401-1416 | 8 / 16 | - / 15 |
| 0x4F | firestorm smoke | 1369-1380, then 1369-1384 for 16 turns | 12, 16 | |
| 0x55 | swamp mist | 1574-1583 | 10 | |
| 0x39 | tumbling branch | 1584-1592 | 9 | |

Smoke puffs (7/3) and building smoke (7/0x37) use 314-317 then 318-321; falling sparks 322-325; swamp reeds
537 + rand % 12. Outside the effects: shots 1433-1440, hut breeding 1441-1448, discovery glow 1417-1430.

**Animated tiles.** `data/anibl0-0.dat` (25 records of 20 bytes: original tile, up to 12 frame tiles, target tile,
frame count, current frame) cycles texture tiles once per drawn frame: tile 92 through 92-95, 100-103, 108 (9
frames), 88 through 88-91, 96-99, 72 through 72-75, 80-83, 232 through 232-239, 84 through 84-87. So the guard
post's camp-fire boards and the vault's torches flicker at the frame rate.

**The frame clock.** Sprite animations and the discovery cinematic advance once per drawn frame, with no frame
cap; game turns run on real time (a turn when its due time has passed). So a cinematic's length in seconds is
its frame count over the achieved frame rate (about 174 frames for a building reward, 178 or so for a spell).
Object positions are extrapolated between turns from the time since the last turn.

**Reveal cursor.** There is none: hovering an enemy spy disguised as one of your own gives the same pointer as any
enemy person, with or without fighters selected.

### Alpha tables and colour classes [exe, measured]
Traced 2026-12-08; the fallback measured live. One 64 KB tint table colours every alpha effect (funnel, dust,
smoke clouds, markers, sparkles): the level's `data/al0-X.dat`. When the game cannot find that file it builds a
fallback (16 tints toward fixed colours: red, orange, yellow, green, blue, white...) and writes it to
`data/alpha.dat`. The lookup takes its base folder from the first word of the command line, so an unquoted path
with spaces makes it fail: that happens in the Wine rig (measured: `alpha.dat` rewritten at each level load), so
every gold tint measured there is rig-only.
```text
pixel of an alpha sprite: tint t, strength s -> table colour of tint t, opacity s * 15ths
drawn as alpha only when the colour class c is in -15..15 (15 counts as 0); otherwise an ordinary sprite
colour = pixel colour x the tint of class c (row c + 2 of the table)
default c = the draw class's own byte; spawners may override it
```
- Default classes: none (ordinary sprite) for most, including smoke puffs and the tumbling branch; 15 for the
  explosion and dust classes; 0 for the funnel, smoke clouds and sparkles; 7 for building damage smoke. Overrides:
  funnel and dust −2/−1/3/4/5 by the ground under them; 7/0x43 green (1); 7/0x41 −2.
- Markers: low-health sparkles, bloodlust bubbles and the hypnosis halo use class 0; shield rings use the
  tribe's own colour table.

| Effect | Rig (fallback table) | Normal (level `al0-X`, theme 0) |
|---|---|---|
| tint 2 sprites | gold #E7B33F | cream #E5DCD6 |
| funnel / dust over land | #E7B33F | brown #845F42 |
| funnel / dust over sea | #E7B33F | cyan-grey #8BBCB4 |
| sparkles | #D17D0F | #CDBDB3 |
| bloodlust bubbles | #E71900 | #E54012 |
| shield ring, blue tribe | near-black #2E2C32 | blue #2D36AA |

### Status markers over people [exe]
All drawn with the person's sprite in `draw_polygons` (0x468B3F-0x4694F2), straight from the status flags: no
effect unit. Sprites are `hfx0-0.dat` (table `[0x59DF14]`); `h` is the height of the person's current frame (VFRA
record byte +3), offsets go up the screen from the sprite's anchor; `n` is `frame_counter` (u32 0x897981).
```text
translucent = person[+0x36] & 0x40                  # whole person sprite alpha-blended (draw flag 0x5DA074 bit 3)
if own_tribe and life < max_life and not low_health and not ghost and health_bars_on:   # 0x468E1C
    health_bar(x, y - 0.75 h)                        # 0x525450, lines, not a sprite
if low_health:                                        # +0x14 bit 0x1000 (0x468EF5)
    draw hfx[1489 + n % 10] at y - 1.11 h, alpha, colour table 0x87F000; start sound 0xCF (0x48A050, mode 2)
elif person[+0x10] & 0x10: stop sound 0xCF (0x48A770)
if shielded and (timer +0xA5 >= 16 or class_counter & 2 == 0):           # +0x14 bit 0x8000 (0x469021)
    colour table = 0x87D000 + tribe_colour[tribe] << 12 (byte table 0x5A89CB, stride 5)
    for ring k in 0, 1, 2:                            # three rings, each one step behind the previous
        i = ((person[+0x24] + n) & 15 - k) & 15
        (s, f) = SHIELD_PATH[i]                       # table 0x59D9D8, 16 × (i16 sprite, i16 height × 256)
        draw hfx[s + 5k] at y - h / 8 - f × 7h / 8, alpha
if bloodlust and (timer +0xB1 >= 16 or class_counter & 2 == 0):         # +0x14 bit 0x80000 (0x4691F4)
    draw hfx[1478 + n % 10] at y - 1.11 h, alpha, colour table 0x87F000
if hypnotised:                                        # +0x10 bit 0x4000 (0x46930B)
    draw hfx[1553 + n % 11] at y - 1.25 h, alpha, colour table 0x87F000
if own_tribe and class == 1 and person[+0x7A] & 0x80:                    # selected (0x469415)
    draw hfx[53] at y - h, opaque
```
All markers are centred horizontally on the person. When zoomed (`[esp+0x3C]` set) they are scaled (0x476090,
drawn by 0x516430), otherwise drawn 1:1 (0x5162E0).

| Status | Flag | Marker | Sprites (`hfx0-0.dat`) | Above the feet | Blinks |
|---|---|---|---|---|---|
| Low health | +0x14 bit 0x1000 | white sparkles circling, plus the looping sound 0xCF | 1489-1498 (10 frames, 41 x 29) | 1.11 h | no |
| Shield | +0x14 bit 0x8000 | three rings in the tribe's colour sliding up and down the body | 1538-1552 (3 rings x 5 sizes, 32 x 16) | h/8 to h | last 15 steps (10 s) |
| Bloodlust | +0x14 bit 0x80000 | red bubbles | 1478-1487 (10 frames, 30 x 25) | 1.11 h | last 15 steps (10 s) |
| Hypnotised | +0x10 bit 0x4000 | a yellow ring turning, a halo | 1553-1563 (11 frames, 27 x 19) | 1.25 h | no |
| Invisible | +0x10 bit 0x1000 | no marker: own people drawn translucent, enemies not drawn | - | - | own, last 23 timer steps |
| Ghost | +0x10 bit 0x800 | no marker: own ghosts drawn translucent, enemy ones look normal | - | - | no |
| Selected | +0x7A bit 0x80 | yellow down arrow, own people only | 53 (9 x 7, opaque) | 1.0 h | no |

- All marker sprites are alpha sprites (`hfx0-0.dat` 1090..1499 and 1538..1592), except the arrow. Sparkles and
  rings are cream/white, bubbles red, the halo yellow at about half strength. What the colour tables do to an alpha
  sprite is open; for the shield it is the only thing that makes the rings tribe-coloured.
- `SHIELD_PATH` (index: sprite offset, height): 0: 0, 0; 1: 1, 1/8; 2: 2, 2/8; 3: 3, 3/8; 4: 4, 4/8; 5: 3, 5/8;
  6: 2, 6/8; 7: 1, 7/8; 8: 0, 1; then back down, 9: 1, 7/8 ... 15: 1, 1/8. A ring rises from the feet to the head
  over 8 frames and comes back, largest (offset 4) at mid-height; rings 0, 1, 2 are bright, medium and faint. The
  phase is offset per person by `+0x24` (probably its index), so shielded people do not move in step.
- Blinking (shield, bloodlust): the timer (+0xA5 / +0xB1, a byte) starts at `SHIELD_COUNT_X8` / `BLOODLUST_COUNT_X8`
  (0x5156F0 / 0x515690; file 180 each, exe 180 / 90) and loses 1 on the turns where `class_counter & 7 == 0`
  (0x4D3C74), the flag being cleared when it reaches 0. While it is 15..1 the marker is drawn only when
  `class_counter & 2 == 0`. `class_counter` +0x2E goes up once per turn for every active unit, just before its
  handler (`main_loop_inner` 0x4EC8B3 → 0x4ED700), so:
  - full duration 1433-1440 turns (179 steps of 8, the first one 1-8 turns after the cast): 119.4-120 s;
  - blinking for the last 15 steps, exactly 120 turns = 10 s;
  - 2 turns on, 2 off (167 ms each), 3 blinks per second, 30 blinks, in phase with the timer steps (each step is
    two full blinks) and phased per person by its `class_counter`.
- Low health (0x4D43A0, every 8 turns, person types with flag 8 at person table +0x30): life +0x6E regains the
  type's byte +0x1A while below the maximum +0x6C (when full, the last attacker +0xB0 is reset to 0xFF); the flag
  is set when `max_life / 4 >= life` (a quarter or less), cleared otherwise. Buildings use the same bit for
  something else (set in the mana distribution 0x41A7CA and hut growth 0x4055BA).
- Health bar (0x525450): a 7 x 26 px box (lines in palette 0x9A, 0x9D, 0x96) filled from the bottom with
  `24 × life / max_life` px in colour `[0x89C6F4]`, at 1:1 whatever the zoom. Only the player's damaged people,
  only while display flag 0x87CA1C bit 3 is on: player commands 100 (on) and 101 (off) in `process_cmd`
  (0x4AB4EA, 0x4AB4F6); which key sends them is not traced.
- Translucency (+0x36 bit 0x40, decided when the sprite is chosen, 0x4D41F2): a ghost of the player's tribe; an
  invisible person of the player's tribe, or any invisible person when the player's tribe has flag 0x8 at
  +0x93D (meaning not traced); other invisible people get +0x35 bit 0x10 and are not drawn. Near the end of
  invisibility the player's people flicker (0x4D3BA4): timer 14-23 toggles every 4 turns, 6-13 every 2, 0-5 every
  turn (`turn & mask`). Ghost army sets the same bit on its ghosts (0x50D84F).
- `frame_counter` is incremented once per pass of the loop at 0x4A4710 (`main_3`), not by the game turn: if that
  loop runs per rendered frame, the markers animate at the frame rate (unverified).
- The hypnotised halo lasts as long as the flag: 0x4D92B0 counts the timer +0xAC down every 8 turns, then
  recreates the person in its original tribe +0xAD; the flag is cleared at once if that tribe is gone.

### Flatten (effect state 31) [exe]
The spell's shot spawns one effect at its arrival point `P` (exact world position). Its whole life:
```text
create:   T = ground height interpolated at P (the same bilinear surface units stand on)
          turns_left = 15, spread = 5120, sound 0xAE once
1st turn: r = 380; 32 sparkles (7/0x3C) on a ring around P, linked to the effect
each turn, turns_left = 15, 14, ..., 1:
    for each of the 45 height points around P's cell corner (offsets dx, dz in cells with dx² + dz² < 16,
            i.e. up to (3, 2); the corner is P rounded DOWN to its cell, not the nearest corner):
        if distance²(P, point) <= r²:              # P exact, the point at its cell corner
            h += trunc((T - h) / turns_left)       # integer division towards zero
            h = clamp(h, 0, 1024)
    "ground moved" around P's cell (terrain recompute, people and buildings told, radius 6)
    each sparkle drops a small sparkle (7/0x3D, 48 turns) and moves on round its ring
    step = spread / turns_left; r += step; sparkle ring radius += step; spread -= step
    turns_left -= 1; at 0 the sparkles and the effect are deleted
```
- The curve is linear in time: the gap divided by the turns left gives equal steps (truncation aside), and the
  last turn (`turns_left` 1) closes whatever is left, so every point the radius has reached is exactly at `T`
  after 15 turns (1.25 s). That is our formula.
- The radius grows 380, 721, 1062, 1403, 1744, 2085, 2426, 2767... units from `P` (5120 spread over the 15
  turns). The points next to `P` move from the first turn; the disc's outer points join on turns 3 to 7 depending
  on where `P` lies in its cell, then make bigger steps (their gap over fewer turns). The ground visibly levels
  from the middle outwards; the sparkle ring grows with it, 380 units inside the levelling edge.
- Centring: the 45 candidate points are fixed by `P`'s cell (floor), the radius test and the target height by
  `P` itself. For a point near a cell's far corner the disc is lopsided by up to a cell.
- Land bridge is separate code (effect state 25, "Per spell" 12): a step clamped to ±256 then divided by
  `64 - turn`, so large gaps fall short; flatten has no clamp.

### Terrain changes: what reacts
Every terrain-changing effect (land bridge, flatten, erosion, earthquake, volcano...) ends each cell change with the
same two calls:
- `0x44DDF0(cell, r, 1)`: the landscape around the cell is recomputed (radius r);
- `0x44F2F0(1, cell, r, −1)`: every unit and building on the (2r + 1)² cells around gets the "ground moved" flag
  (+0xC bit 2), and building cells the cell flag 0x20000. Mode 2 of the same call is the lava's "set on fire".

Land bridge example (0x50EE00, per cell 0x50ECC0, r = 2 so 5 × 5 cells): a smoke puff (7/3, 2 turns) on every
bridge cell every turn, which is the dust seen along it (there is no sparkle effect); the height step; then both
calls. Two sounds (0xAB, 0x29) when it starts.

| Unit | Reaction to "ground moved" |
|---|---|
| Person | Nothing beyond clearing the flag at the end of its turn (0x4D3CEA): the person physics follows the ground every turn, lifting people when it rises and letting them fall when it drops ("Person physics"). No push, no damage. |
| Building (0x408080) | Runs this check every 4 turns, or every turn for a "water-sited" type (boat huts 13/14 and any other type sharing the flag). The base becomes the average height of its footprint's fine-grid cells, except a water-sited type, which instead just keeps its base clamped to a minimum of 1 (never recomputes an average). **This is the slow "building flattens the floor back" case**: every footprint cell within 200 of the base (building record +0x46, every type) is pulled back towards it, 2 units/turn (0x44FDE0, rate +0x44), each pull re-notifying "ground moved" for that one cell; no damage, no destruction - a water-sited type's own water footprint cells are pulled towards sea level (0) instead of the base. Separately, **two destroy reasons** (checked before/instead of the pull-back, never together with it for the same cell): **(1) uneven ground, sub-state 1** - the first footprint cell found MORE than 200 away from its target (i.e. outside the range the pull-back above would have handled) destroys the building on the spot instead of being pulled back, and stops the rest of that call's cell checks/pulls - "too steep/uneven", never checked for a water-sited type (no single target height to diverge from). **(2) flooding, sub-state 2**, ordinary (non-water-sited) types only - before the per-cell pass even starts, if more than 5/8 (62.5%) of the footprint's fine-cells are at or below sea level (height <= 0), the building is destroyed right away; this is the "second destroy reason" the TODO previously listed as untraced/guessed-flooding - now confirmed flooding, not steepness, and confirmed exclusive to ordinary buildings (a water-sited type instead keeps sitting there, base clamped to a minimum of 1, immune to this check). The two reasons are also visibly different: sub-state 1 shatters the building's own mesh into flying debris then triggers a "simple blast" explosion on it (0x406F40, Ghidra's own name for it is `alloc_spell_blast_or_sinking`); sub-state 2 instead hands it to the same pending-object slot person-death's spirit controller uses, spawning a dedicated "building sinks and rocks" animation ("Building sinking (flooded destruction)" below). Either reason sets state 3 and fires the destroy/explosion pair (0x4ED6F0/0x4ED640) unless already suppressed (+0xe bit 0x10); no ashes are made by this path either way (0x40B230 is attack/fire-destruction only). |
| Boat (vehicle types 1, 2) | One forced movement pass (0x4E7FB0); no damage or destroy call in it. A boat whose cell becomes all land is stranded at the next 16-turn check (state 8): passengers put off, it keels over, explodes 160-287 turns later ("Vehicles"). |
| Balloon (vehicle types 3, 4) | Never explodes from it. Each turn (0x4E8F00) it samples the ground ahead, takes the highest point plus a hover height of its type (560 over a building or tall scenery, else 200: vehicle table 0x5A7938, stride 0x17, +0xD / +0xF) and climbs or sinks towards it at its profile's vertical rate (22 up, 16 down a turn): a bridge under it lifts it. Details: "Balloon height, look-ahead and bobbing". |

### Building sinking (flooded destruction) [exe]
What the flooding destroy reason above (sub-state 2) actually spawns: a class-10, type-0x13 stand-in object (`alloc_spell_blast_or_sinking`'s own sink branch, 0x406F40 -> creation handler 0x500D1B -> per-turn animation 0x503550), copying the dying building's position, facing and a large block of its own instance fields so the stand-in keeps looking and sitting exactly like it did. It lives for a fixed 80 turns (6.7 s) and runs two things at once over most of that time, before a short final flourish:

- **Sinks**: every 8 turns, a ramping counter (0 up to 20, growing by 2 each step) is subtracted from the stand-in's own base height - i.e. it drops lower and lower, accelerating from a slow start up to 20 units/8 turns (2.5 units/turn) at full ramp.
- **Rocks**: every turn, a damped oscillator (amplitude up to 56 units, reflecting - flipping sign - whenever it crosses zero) is added straight into the stand-in's own facing/yaw angle, wrapped to a full circle. This is a genuine orientation change, not a position wobble: **the building's own angle oscillates and decays, like a structure physically tipping back and forth as it founders** - confirming the original does tilt the building while it drowns, not just sink it straight down. The oscillator's target lean is picked from an 8-direction compass histogram of nearby land cells (closest shore wins), recomputed each turn until the rocking settles (both axes of a secondary shake displacement under ~56 units), at which point a short spiral/settle flourish plays (the object nudges itself along a small interpolated path, with something spawned at each point along it - plausibly a splash/bubble, not independently confirmed) before the 80-turn timer runs out and it's removed, same as the blast reason, with no ashes either way.

Not traced further this session: the exact oscillator math (a handful of small trig/angle helpers, 0x586074/0x4E9BA0/0x4E9B70/0x4E6C80 - their role is clear enough from how the result is used above, just not their internal formulas) and the object spawned during the final spiral (0x4EE580, plausibly a splash/bubble particle).

### Ghost Army mechanics [exe]
Cast: no dedicated cast dispatch - spell type 9 goes through exactly the generic pipeline of "From cast to
effect", now confirmed for this type (the spell unit's per-turn dispatch sends types 1-21 to one shared handler
with no per-type branch, and the shared init puts it into the 6-turn wait whenever the tribe has a shaman):

```text
cast + 6 turns:  a standard shot (8/1, row byte +0x27 = 1, 1400 units/turn) flies from the shaman to the target
                 row +0x1B bit 0x40 set: it follows a targeted unit; row +0x2F = 0: never shield-deflected
shot gone:       next spell-unit turn, the row's only effect byte (0x0C) spawns the controller at the target
controller + 5:  the ghosts appear (tick 5 below)
total:           6 + ceil(distance / 1400) + 5 turns, e.g. 4096 away: 6 + 3 + 5 = 14 turns (1.2 s); the ±1 turn
                 from the order the shot and the spell unit are processed in is unverified
```

Its sole component is a class-7 type `0xc` ("ghost army") controller (effect state 13, `process_ghost_army`). The controller runs for
exactly 5 ticks (0.4 s) then unconditionally self-deletes - it is never an ongoing presence. Tick 1 scatters 81
cosmetic smoke puffs around the cast point (a materialising-mist burst, unrelated to the actual spawn). Ticks 2-4
are no-ops. Tick 5 does the real work:

- **Which unit type gets copied**: scans a fixed 3x3-cell grid centred on the cast point for the caster's own
  living units and keeps whichever has the highest priority - shaman > firewarrior > preacher > spy > warrior >
  brave (ties, and no candidate found at all, both fall back to brave). **An existing ghost is just as eligible a
  candidate as a live unit** - Ghost Army can "copy" an already-ghosted unit, nothing excludes it.
- **How many**: brave (or no candidate found) -> 6; warrior/preacher/spy/firewarrior -> 3; shaman -> 1 - exactly
  matching this doc's own "Per spell" row 9.
- **Where**: each new ghost lands independently jittered up to ±256 world units (~±2 cells) on x and z from the
  cast point - a loose scatter, not a tight formation or cluster.
- **The 60-per-tribe cap**: enforced live, not at spawn/despawn time - the tribe's current ghost count is
  recomputed every turn by the same per-tribe recount pass that rebuilds population bookkeeping (below). If the
  new batch would push the tribe over 60, the cast still spawns the full batch, but first force-kills one
  existing ghost per affected type-bucket (brave/shaman/specialist) through the ordinary death pipeline (not a
  silent removal) to make room.
- **No duration of any kind**: confirmed from the spawn code itself, not just by absence of a timer - the newly
  created unit gets the ghost status bit and (if it belongs to the locally-viewed tribe) the translucency draw
  bit, and nothing else. Combined with the engine-wide rule that a ghost is always destroyed outright rather than
  damaged/converted normally (independently confirmed in Hypnotism, Insect Plague, the preacher-conversion roll,
  and generic death handling), a Ghost Army unit has no expiry at all: it lasts until something kills it, or until
  the cap above retires it.
- **Dying looks different**: when a ghost is removed through the ordinary death teardown, it skips the normal
  spirit-rise animation (no calm rising ghost, no wildman sky-tumble) - instead it plays a sound cue and a short
  (0.67 s) generic flash/puff effect at its position (the same reusable timed-sprite effect also used for
  lightning's own bolt-flash), gated purely on the ghost status bit regardless of tribe or cause of death.

**Population/mana/targeting side effects, traced this session (resolving open questions from the implementation
side):**
- **Not counted toward headcount or per-type population, confirmed from the per-tribe recount pass** that rebuilds
  these tallies every turn: it checks the ghost status bit immediately after relinking each person into the
  tribe's own unit list, and a ghost contributes to a dedicated running ghost-count ONLY (the same counter the
  60-cap above reads) - it never reaches the headcount increment, the 200-population-cap check, the per-type
  count, or the "this tribe's shaman" pointer cache that follows. This also means ghosts ARE relinked into the
  tribe's ordinary unit list by this periodic pass (just excluded from the bookkeeping that follows), even though
  Ghost Army's own spawn code never does that linking itself.
- **A ghost shaman is never installed as "the tribe's shaman"**, confirmed by the same recount pass (the
  shaman-pointer cache is skipped for a ghost the same way the headcount is) - whatever damage code spares "the
  caster's own shaman" (Lightning, lava) almost certainly checks against that exact cached pointer, so a ghost
  shaman is very likely NOT exempt and dies like an ordinary victim to those effects (matches a live-play report:
  lightning/lava kill a ghost shaman; neither Lightning's own strike code nor the lava/volcano damage code test the
  ghost bit anywhere in the disassembly, which is consistent with no special-casing either way).
- **A ghost shaman almost certainly contributes no mana income**: not independently confirmed at the income
  computation itself, but strongly implied - the per-type/headcount counters a ghost is excluded from (above) are
  the same population tallies the mana-income mechanic is built on.
- **As an auto-attack target, a ghost is exactly an ordinary person of its type** [exe]: every read of the ghost
  status bit in the exe (48) was enumerated, and none sits on the candidate side of a target scan or attack check
  (the generic melee, preacher and firewarrior auto-scans, the shared square-area candidate scan, the per-attacker
  eligibility dispatcher and its three branches). An enemy's looker finds, accepts and ranks a ghost like a live
  unit; the only difference is what happens on a hit (a ghost is destroyed outright, above). The combat-side reads
  all concern the ghost as the ACTOR: its own restricted scan (only enemy ghosts and shamans), the hand-off of its
  attack to a ghost double on its cell, its preacher strike bailing out, and - new - **a ghost attacking a building
  never damages it**: the attack-order handler skips the building's per-hit damage (and a later follow-up step) for
  a ghost attacker, while the building-alarm calls just before it still run.

### Angel of Death mechanics [exe]
Cast: no AoD-specific cast dispatch - it follows the generic cast-to-effect pipeline (shot, then the spell's own
effect). The spell's sole component is a class-7 type `0x13` ("AoD" in `docs/unit_types`) controller effect,
`effect_aod` (init `0x5121C0`, per turn `0x512240`, effect state 20) - itself INVISIBLE throughout (no drawable
ever set): its init plays sound `0xAC` once (a "spell landing" cue, before anything visible happens), and its
per-turn tick 0 spawns a class-7 type `0x48` ("meteor") effect at the cast point. **The meteor itself is also
completely invisible** (effect state 59, init `0x50A3E2`, per turn `0x514F60`): it spawns at height 2048 and
falls at -256 units/tick (about 8 ticks, 0.67 s) with no sprite of its own, but its very first tick spawns **36
real, visible "orbiter" spark particles** (class 7 type `0x46`, a glowing billboard sprite, hfx `0x4BA`/1210,
same renderer family as the already-documented bee-dot billboard) scattered around it with staggered lifetimes -
a trailing shower of sparks around what is otherwise an invisible falling object. **The instant the meteor
crosses the ground plane, it spawns ONE "ground shockwave" sub-effect** (class 7 type `0x45`, "ground shockwave"
per `docs/unit_types`, effect state 56, init `0x514970`, per turn `0x5149F0`) and plays impact sound `0xDA`. This
shockwave has no sprite either - it is a PURE TERRAIN effect: a 9-tick (0.75 s) **outward-travelling ring that
raises the ground at its own current, growing radius by its own current, decaying amplitude (64 down to 0 in
steps of 8), while simultaneously settling the previous, inner ring back down**, recomputing terrain every tick.
**This is confirmed, code-level, to be a real landscape deformation** - exactly the "ground transforms first,
like a drop hitting water, but on land" visual described: a genuine rising-then-subsiding height wave rippling
outward from the impact point, not a sprite or decal, and not (as a prior pass of this analysis concluded) absent
- that pass simply hadn't opened this specific sub-effect. Once the meteor itself is gone, `effect_aod` calls
`create_aod` (0x4DD700) to spawn the real angel (class 1, type 8) at the same spot, then frees itself - the
literal sequence is: invisible meteor falls trailing sparks, crosses the ground, the ground visibly ripples
outward with an impact sound, the meteor vanishes, then the creature appears. The still-untraced class-7 type
`0x5b` ("statue to AoD" in `docs/unit_types`) is NOT part of this sequence as traced and remains unexplained.

**Corrected 2026-12-08** (see "Angel of Death: end, kills, rivals, buildings and flight constants"): `effect_aod`
uses a plain `alloc_unit(1, 8)`; `create_aod` only spawns squadron wingmen, and the shatter-plus-blast below is the
critical-death path, not the spawn. The older reading follows for reference.
`create_aod` places the angel and runs its hunting AI (person **state 28**, 0x4DB980) once, synchronously, the same frame it is created,
setting its outer sub-state (`+0x2D`) to 13 (the dedicated spawn sub-state). That very first tick: optionally
forces player selection/camera onto the angel (a one-shot flag, not confirmed to affect ongoing player control -
"Open questions"); shatters its own ground-shadow companion into flying debris using the SAME mesh-shatter
function building destruction uses; and spawns a real class-7/type-1 "simple blast" at its own position with the
exact same push constants (140/98) Blast/Lightning/building-destruction all share - a genuine damaging impact,
not just a visual. This is a SEPARATE, later impact from the ground-shockwave ripple above: first the meteor's
own ground ripple (a pure terrain effect, no creature yet), then, once the real angel spawns on top of it, this
second debris-and-blast impact. Together they are the exe's actual "meteor hits and the ground ripples, then the
creature appears in its own small blast of debris" sequence.

The angel's entire remaining lifetime runs through state 28 - the only state type 8 ever occupies (the per-type
default-fallback table `0x5A7064` maps type 8, and only type 8, there). Its outer dispatch (`+0x2D`) has several
cases whose bodies are not yet opened (0, 1, 3, 4, 6, 7, 8, 0xA, 0xB nested, 0xF, 0x10 - symbols only, from
`backup.xml`'s own `switchD_`/`caseD_` entries at this function's own switch address); the dominant
"hunting/engaged" case (5) is fully read:
```text
target acquisition:
  scan for a nearby ENEMY type-8 angel first            -- "hunts a rival angel first"
  else scan the per-tribe table (same scan ordinary combat uses)
    type-pairing rule: self type 8 accepts ANY candidate type, including type 7 (shaman)
    skip any candidate in state 23 (mid preacher-conversion roll)
  lock target id into self+0x72

against a non-angel locked target (+0xA8):
  0: engagement roll (1-in-64 roar), arm alert flag; detect a tower-housed target
     (via the target's own cell -> class-2/type-4 building link) to pick a faster
     closing SPEED (200) than an open target (160; corrected 2026-12-08: speeds, not
     standoff distances); wait 2 ticks
  1: close in and GRAB: victim.+0x72 = self.id ("who holds me", unless already
     claimed); victim -> person state 40 (held captive, below); self speed x2
  2: carry for a fixed 28 turns (self+0x70 = 0x1C, "about one kill per 28 turns/2.3s"):
     climb +800 height, slow down, curve 22/2048 a turn to one side (fixed by the
     victim's id parity) whenever 5 cells ahead are clear - "Carry turn" below
       at countdown 8: throw destination = 400 units along the VICTIM's OWN facing;
                       arm victim.+0x2D = 1 (release); the VICTIM loses its life (no cost to
                       the angel; corrected 2026-12-08, see "Angel of Death: end, kills, ...")
       at countdown 7: 180-degree wind-up turn, reposition, roar again
     release -> the victim's own state-40 handler routes it into the generic death
                pipeline (state 31) next tick - the angel has NO dedicated kill
                function; it only immobilises and carries

against a locked ANGEL target (+0xA8):
  skip the grab sequence entirely; at a tighter range (312 units vs the open-target
  504) run health-compared mutual damage (0x4E0830) instead - "two angels fight by
  health"

every tick, regardless of +0xA8:
  area panic (0x4DB5E0): any eligible enemy within 8 cells is forced into person
    state 26 (panic run) at a random heading - independent of the locked target;
    same per-type exclusion table (0x5A7091) and +0xE bit 0x10 immunity gate
    Insect Plague's own sting uses (shamans and angels excluded)
  flight physics (0x4DDB30): ramp speed/heading, clamp planned altitude to at
    least 100 units above the tallest building/tree top underneath (bare terrain
    while closing in or carrying: it dives, see "Angel of Death flight pose, wing
    beat and dive") - no landing branch exists
    anywhere in this function; also re-syncs the angel's own ground-shadow
    companion object (class 6 type 8, held in self+0x89 - NOT a hunting-target
    reference, an earlier session's misreading) to position/heading/bank
```
Person **state 40** ("grabbed by an Angel of Death", per-turn `0x4E0760`, ENTER case `0x4E05E0`): the ENTER case (run once, the moment a victim is grabbed) zeroes its speed, clears flags and - if it was
inside a building - evicts it the same way combat does; **it sets no pose of any kind on the victim** - there is
no dedicated "held horizontal, as if carried in the mouth" sprite, confirmed by reading this entry case directly.
The victim most likely keeps whatever pose it already had while being carried. The per-turn body is then a short
no-op hold loop - the victim does not move under its own power, the angel's own carry logic moves both of them
together (whether the victim's carried position is offset to a fixed mouth/claw point on the angel, rather than
simply sharing its coordinates, is not resolved) - until the carrying angel's release step arms it, at which point
it either deletes the victim outright (the standard "ghosts are destroyed, not killed" rule) or routes it into the
ordinary death pipeline (state 31), using a SHAMAN-SPECIFIC death pose/sound table instead of the generic one when
the victim is a shaman - direct code confirmation that a shaman is a valid Angel of Death kill, not just an
ordinary follower.

**Visuals**: every drawable-setting call in state 28 targets either the angel's own **companion object**
(class 6 type 8, held in `self+0x89`) or a freshly spawned effect, never the type-8 person record, whose own
per-type default object is the "no object" sentinel: the companion is the visible flying body, a 3D object-bank
mesh like a vehicle. Its poses, wing beat and dive are in "Angel of Death flight pose, wing beat and dive" below
(this replaces earlier notes here that called object 100 "diving", 107 "cruising", the toggle altitude-based,
the 3 blend steps "sub-variants" of an unknown table, and the climb-out pose a separate mesh: all four were wrong).

**No dedicated fire-breath effect was found** anywhere in state 28 or its known callees - the full set of effects
it can spawn (the shadow companion; two ground-impact puffs; a death-path effect; the spawn-moment blast already
described above; one facing-aligned effect that inherits the angel's own heading, a plausible but unconfirmed
breath/exhaust candidate; and one more, unidentified) turned up nothing that reads as a sustained flame weapon -
"breathes fire" most likely describes the spawn-moment blast rather than an ongoing attack.

**Still unexplained, separate session**: the class-7 type `0x5b` ("statue to AoD") effect's init is now traced far
enough to know it is gated by the game's cheat-mode flag - with cheat mode ON it deletes itself immediately and
never appears at all; with cheat mode OFF it hands off into its own, still-unopened running state. No drawable is
set in the init itself, and no caller for this effect type was found this session - what it actually looks like,
and when (if ever, outside a removed/debug path) the game spawns it, remains open.

**The angel-vs-angel fight (`0x4E0830`) is a pure stat exchange, not a choreographed fight**: read in full this
session (under 0x200 bytes, no movement or pose code at all). Each call compares both angels' current health; the
healthier one's own health (scaled down) is subtracted from the WEAKER one's - a genuine mutual exchange where
both sides always take damage, but scaled by the stronger side's own remaining health, so the stronger angel
snowballs toward winning. The loser is then knocked back 800 world units along the WINNER's own facing, with a
long (~11.5 s) stagger/reel timer. There is no circling, no distinct bite/claw/wing-slam animation call, no
repositioning dance - visually this plays out as a sudden, repeated collide-and-shove exchange rather than a
scripted duel, with the health comparison alone deciding who gets shoved and who keeps closing.

**Confirmed from the exe's own per-type stats table** (`unit_type_person[8]`, 0x5A7060 stride 0x32): `life` =
10 000, matching `LIFE_AOD` exactly; `sw_blast_damage` = 25/256 ~= 9.8%, matching the documented
`SW_BLAST_DAMAGE_AOD` ~= 10% - a firewarrior's bolt does about a tenth of its normal damage to an angel, not zero
("immune to other spells" is close but not literal for firewarrior fire, which is ranged combat damage, not a
spell effect). `process_whirlwind` (0x50F490) explicitly excludes "an angel" from its person-lift branch,
re-confirmed this session - the one spell-damage exclusion directly re-checked in code this session; the others
(Blast, Lightning, Swamp, Insect Plague, Volcano, Earthquake) are per the existing per-spell rows above, not all
individually re-verified against type 8 this session.

**Not located this session**: a literal `AOD_KILL_COUNT` (40) or `AOD_DURATION` (2500-turn) check anywhere in
state 28 itself - the per-kill self-damage cost charged during release (0x4E0A30) is a plausible, unconfirmed
mechanism for the angel eventually dying of its own `LIFE_AOD` hit points instead of an explicit counter; the
still-unopened outer sub-states remain the leading place either literal cap could be hiding. Also not located: a
dedicated "pull a person out of a building" call (the tower-housed-target standoff-distance check above never
actually extracts anyone - the grab mechanic is identical whether the locked target is in the open or in a
tower), any building-type exclusion (prison/pyramid/totem are
user-reported as immune to attack, but no building-attack path or exclusion table was found inside state 28 at
all - most likely it lives in the still-unopened per-tribe fallback scan's own building-candidate path, not
reached this session). No selection/order-eligibility check for type 8 was located either - "cannot be selected
or given orders" is the existing lore/user report, not yet re-derived from code.

**Vehicle passengers [exe]** (resolves the "evict a vehicle's passengers" question above; traced 2026-11-27):
```text
grabbed (person state 40 ENTER, 0x4E05E0), victim aboard a vehicle (+0x9F):
  the vehicle gets a 40-unit push along the angel's heading (slope-scaled, the same push applier as
    Shove/stagger), and its "being pushed" flag (+0x14 bit 0x8, as a simple blast sets)
  the victim is taken off, forced (0x466C80 with force: disembark at the vehicle's own exit point)
  then held and carried like any victim
area panic (0x4DB5E0) on a passenger: no aboard check, so it is put in person state 26 (speed 110, a heading
    away from the angel ± 455/2048, 64 turns) - but it is NOT taken off:
  still attached (+0x9F kept), its physics stays off (+0xC bit 0x4000, re-set by the vehicle's seat sync
    0x465EA0 every turn, which also puts it back in its seat and turns it with the vehicle): its own speed
    and heading never move it
  the one side effect: if it is the DRIVER (seat 0, e.g. a lone passenger), its speed 110 reads as "driver
    moving" ("Driving: the driver is only a moving/stopped switch"): a parked vehicle sets off and a moving one
    keeps going, at its own speed, towards the driver's last destination (+0x53); a balloon within 1040 of it
    on both axes takes the arrival branch, which unloads the driver (0x4EB9A0 -> 0x4659D0)
  after its 64 turns it drops to its type's default state, still aboard (unverified what it then does)
```
So in the original a grab does pull a passenger out of its vehicle and jolts the vehicle, while the panic leaves
passengers seated; only a panicked driver can make a vehicle move, and a balloon that is already near the
driver's last destination can unload it, which may be the "panic makes people jump off" memory (unverified
live: whether `+0x53` is still that close after a normal trip).

No AoD-specific intro/appear state was found: the angel is spawned straight into state 28's own dedicated spawn
sub-state (13, above), not the universal state-1 idle hand-off every other fresh unit goes through - so "faces the
camera, wings moving, before hunting" is not a bespoke intro animation, but most likely just how the spawn
sub-state's own impact-and-settle sequence (debris shatter, blast, then falling through to its first ordinary
flight pose) reads in play before it locks onto a target and starts actively hunting.

### Angel of Death: end, kills, rivals, buildings and flight constants [exe]
Traced 2026-12-08. Corrects several statements above (marked there).

Spawn: `effect_aod` drops the meteor (7/0x48, sound 0xD9) and, once it is gone, allocates the angel with
a plain `alloc_unit(1, 8)`, so the type-8 init applies (outer sub-state 0, `AOD_DURATION` 2500). Its first live
tick is outer sub-state 1 (36 turns): height = max(height, ground) + 100, sound 0xB2, its ground companion grows
from scale 0 over 24 turns, 2 smoke puffs (7/3) a turn at random spots within 640; then the scripted approach
(sub-state 9). `create_aod` only spawns squadron wingmen (slots 2-5).

End: duration and kill count (`AOD_KILL_COUNT` 40) are checked in the shared tail only on ticks that state 28 flags
(the engagement roll, the angel-vs-angel hit, target loss), so an angel never expires or explodes while closing in
or carrying: it finishes the carry first. Endings:
```text
time or kills used up: 16-turn graceful exit (cruise 500, climb 12), then deleted
critical (life <= 2): companion shatters, a simple blast (98/140), deleted at once
its tribe wiped out: life set to 2 -> critical
```
State 28 is exempt from the generic life step, so the angel never goes to state 3.

Release: the victim loses its whole life (half under Bloodlust, `>> BLOODLUST_HEALTH_X`), the kill is
credited to the angel's tribe and counted (not for a ghost); the throw adds 400 along the angel's facing and sets
vertical speed 138; at countdown 7 the angel kicks back 256 and roars 4 turns. A released (or orphaned) victim goes
to person state **31 (on fire)**, ghosts are deleted; a normal victim already has life 0 and dies next turn, a
Bloodlust one burns. No hit-point cost to the angel.

Angel versus angel, once per engagement, hit range |dx|, |dz| < 312: each loses the **other's whole
current life** (halved under Bloodlust); the weaker (both if equal) is flagged critical and explodes; the target is
pushed 800 along the attacker's facing, vertical 138, and the attacker's kill counter goes up. The winner keeps its
life minus the loser's. Not a quarter.

Targets: rival angels and people are both scanned map-wide (no radius). The engaged-target refresh scans 13 × 13
cells; a building there yields its first live occupant, which is pulled out (the building takes one wear step: one
100-wood chunk); the building itself is never a target. Panic runs once per grab, two turns after
commit, on the 3 × 3 cells round the **target**: enemy people (not shamans or angels) there get a heading away from
the angel ±455/2048 and person state 26; people inside buildings are not on those cells. Only firewarriors (and
other angels) auto-target an angel; it does not react to being shot (only a whirlwind hit: 16 turns of spin).

Flight constants:

| Quantity | Value |
|---|---|
| Acceleration | below target speed ×38/32 a turn (at least +4), above ×30/32, clamped to the target |
| Turn rate | 56/2048 a turn, 112 while closing in |
| Closing-in speed | 160, or 200 for a tower occupant, a still person on a door cell, or an angel; doubles on the grab |
| Carry speed | (speed / 2) × 30/32 at the start; target half of that when clear, 0 when blocked |
| Climb rate | appear 8, wander 16, carry 48, hit reaction 64, retire 12 |
| Floor | terrain, or the top of the building/tree on that cell, + 100 (bare terrain + 100 while closing in or carrying); rises 64 a turn |
| Cruise height | 600 (500 retiring) + rand 0..31, re-rolled every 8-23 turns |

No fixed 400/300/250 clearance heights exist. The carry look-ahead bitmap is the walkable quarter map ("Walkable
slope"). Each roar tick (sound 0xDC) also puffs smoke from the mouth.

### Angel of Death flight pose, wing beat and dive [exe]
Answers the user report "wings not moving, no animation, no dive, transitions not working". Everything below is
code-level; the frame rate of the draw loop (and so the wing beat in seconds) is not measured.

**Object numbering.** In a game the exe never loads object bank 0: a level's bank 0 is loaded as bank 2
(`load_objs_1`), and banks 2-7 number the winged death 38 lower than bank 0 (objects.md "Banks 2-7 index"). The
exe's literal ids are bank-2 ids; bank-0 equivalents (what our client loads) in brackets:

| Bank-2 id | Bank 0 | Role |
|---|---|---|
| 62 (0x3E) | 100 | textured "beating" pose: faces drawn, points replaced by the morph (morph record 4) |
| 63-68 | 101-106 | its key frames, wings spread sideways, never drawn with their own faces |
| 69 (0x45) | 107 | textured "gliding" pose (morph record 5) |
| 70-75 | 108-113 | its key frames, wings swept back |
| 74 (0x4A) | 112 | the climb-out freeze frame (one of the glide key frames) |
| 76, 77, 78 | 114, 115, 116 | the three transition frames between the two poses |

All of 100-116 have the same 87 points in the same order; only 100 and 107 carry textured faces. Object 7 (bank-0
"front") is not used by the flying angel.

**Morph records** (`objects/morph0-N.dat`, loaded with the bank, 25 records of 368 bytes): a base object, a key
frame count `n`, a list of `n` key frame objects and `n` step counts. At load the exe rebuilds each record's
segment table from those lists (the segment table stored in the file is ignored, and is stale in banks 2-7) and
marks the base object as morphing (object flag 0x80, object byte 7 = record index):
```text
segment i: from = key[i], to = key[(i + 1) mod n], spans frames start_i .. start_i + steps[i]
           start_0 = 0, start_i = end_(i-1) + 1;  cycle length L = end_(n-1) + 1
```
Records 4 and 5 (the angel): 6 key frames, every step count 1, so L = 12 frames:
`101, ½(101+102), 102, ½(102+103), ..., 106, ½(106+101)` for the beating pose, the same over 108-113 for the glide.

**Drawing a morphing object** (each frame it is drawn):
```text
base = morph[rec].base                       -- faces, textures: always the base object's own
if no one-shot morph is active:              -- the looping cycle
  f = (anim_clock / 4) mod L
  segment s with start_s <= f <= end_s
  for each point p: base.p = key_from.p + (key_to.p - key_from.p) * (f - start_s) / (steps_s + 1)
  remember key_from as "current frame"
else:                                        -- one-shot morph (pose transition, freeze)
  t = min(oneshot_clock / 4, oneshot_steps)
  for each point p: base.p = from.p + (to.p - from.p) * t / oneshot_steps
```
Integer arithmetic, truncating toward zero, on the object's own 16-bit point values. The base object's point
buffer is overwritten in place right before that drawable is transformed (from the per-thing draw dispatcher), so
each angel shows its own frame from its own clock; the original keeps no per-angel copy of the points.

**The animation clock** advances once per drawn frame (`draw_main`, not the game turn; skipped while the game is
paused), for every drawable: the angel's draw class (4) adds 4 to `anim_clock`, i.e. one cycle frame per drawn
frame, and wraps at `4 × L`; a one-shot morph's own clock also gains 4 per frame and stops (holds `to`) once it
reaches `4 × oneshot_steps`. So a full wing beat is 12 drawn frames (1 s at 12 frames per second, faster if the
original draws more often than it simulates: unverified). Setting a new pose restarts the cycle at frame 0 and
cancels any one-shot morph.

**Which pose** (every turn, from the angel's flight step):
```text
beating (62 / bank-0 100) if the angel is not in its death sequence (outer sub-states 7, 8) and
                          (flight mode == "closing in" (3)  or  (hunting and carrying a victim))
gliding (69 / bank-0 107) otherwise (cruise, approach, standoff, climb-out, scripted approach, dying)
```
Gliding is the default: the angel glides while hunting and only beats its wings from the moment it commits to
the grab until it releases its victim.

**Pose transition** (same per-turn call, a 0..5 transition counter on the companion):
```text
request differs from the drawn pose:
  toward beating: counter += 1 up to 5;  toward gliding: counter -= 1 down to 0
  counter not yet at its end before this step:
      one-shot morph from the current cycle frame ("current frame" above) to object 76 + counter / 2
      (bank-0 114, 115, 116), 2 steps (so it lands in 2 drawn frames and holds until the next turn)
  counter already at its end: switch the pose (new base object, new morph record, cycle from frame 0)
```
Toward beating the counter goes 1..5 (frames 114, 115, 115, 116, 116), then the switch on the 6th turn; toward
gliding 4..0 (116, 115, 115, 114, 114), then the switch: 6 turns, 0.5 s, each way. A request reversed half-way
just walks the counter back. Every one-shot step starts again from the same frozen cycle frame, so a transition
reads as the wings snapping through three set positions, not a smooth blend. The angel starts gliding, set at
once with no transition (counter 0).

**Climb-out freeze** (outer sub-state 11, the climb-out: snap to the ground height, then climb 600): sets the
glide pose at once, then a one-shot morph from object 74 to itself (bank-0 112), 1 step: the glide pose frozen on
that key frame, wings still, until the next pose change. It is not a third mesh.

What enters it: only the "statue to AoD" set-piece. Sub-state 11 is reached solely through sub-state 10 (the
state step promotes 10 to 11 on the next turn), and the only code that puts an angel in sub-state 10 is that
set-piece's per-turn effect (class 7 type `0x5b`): it claims a stone head (scenery type 9) and spawns its own
angel directly, without `create_aod`. A cast angel never reaches sub-state 10 or 11: `create_aod` starts it in
sub-state 13, and no hunting, carrying, fighting or ending path writes 10 or 11. So the freeze belongs to the
statue's angel rising out of the head, not to anything a cast angel does; with no statue set-piece in our game
there is nothing to attach it to. (How the set-piece itself is spawned is still open, "Angel of Death mechanics".)

**Tilt.** Pitch and bank are applied when the companion is drawn (see "Angel of Death mechanics"); both move
every turn through the same angle stepper, which is not an easing but a constant rate:
```text
step(angle, target, rate):                       -- angles in 2048 per turn, wrapping
  gap = target - angle, taken the short way round (-1024..1024)
  if |gap| > rate: angle = (angle + sign(gap) × rate) mod 2048
  else:            angle = target                 -- snaps the last part
```
So the three numbers are degrees per turn, not divisors: 1 (0.18° a turn), 45 (7.9°), 56 (9.8°), plus 34 (6°).
```text
pitch target = 0, rate 1          -- closing in, carrying, flight modes 0, 1, 5, 7 (unit flag 0x20), or 0x8000,
                                     or speed already at its target
  otherwise (speed < target speed):
    deficit = 100 if speed <= target speed / 3 else target speed - speed, clamped 0..100
    pitch target = deficit × 455 / 100 (up to 455 = 80°), rate 45
  scripted approach (outer sub-state 9, step 1): pitch target -256 (2048 - 256, -45°, the opposite way to the
    455 above), rate 34: reached in 8 turns
bank target = 0 unless the heading error exceeds 512 (90°):
    then direction × min(341, heading error / 3), rate 56
  0 in the cases where pitch is level, except carrying
  flight mode 4 (carry turn, below), on a turn where its heading changed: direction × 170 (30°), rate 56
direction = +1 if (current heading - wanted heading), the short way round, is >= 0, else -1
heading error = |current heading - wanted heading|, the short way round (0..1024)
```
Consequence of rate 1: pitch comes back to level very slowly. An angel pitched 455 when it starts closing in
(slow, then committing) levels out at 1 a turn - 455 turns, 38 s - so it effectively keeps its slow-flight
pitch through the whole dive and carry. In steady cruise the pitch has already shrunk with the speed deficit
(4 at a deficit of 1) before rate 1 takes over.

**Carry turn (flight mode 4).** When the carry starts, the angel looks 5 cells (2560 units) ahead along its
current heading, cell by cell. The way is clear unless one of those cells holds a building or door (map flags
`0x206`), is off a per-cell map bitmap the ground route search also reads (meaning not traced), or has a
vehicle on it:
```text
clear  -> flight mode 4: keep flying along that heading, target speed halved
blocked -> flight mode 0: target speed 0, no steering, pitch and bank level, the wanted heading turned 180°
           (flag 0x8000, cleared at countdown 7 or when the carry ends)
every carry turn while not blocked: try heading + 22 (victim's id odd) or - 22 (even); if 5 cells ahead along
  it are clear, take it
```
So the carry is a steady curve to one side, about 3.9° a turn (105° over the 28 turns at most), not a zigzag,
with the companion banked 30° into it (rate 56) on every turn the heading moved, and swinging back toward level
on a turn it did not. At countdown 7 it stops, gets a 256-unit kick backward and the wind-up turn starts.

**Scripted approach (outer sub-state 9).** The angel's first live turn goes here instead of straight to the
target scan when neither cheat mode nor a second global flag (meaning not traced) is set:
```text
step 0 (up to 120 turns): fly toward a point 6656 units from the local player's camera focus (along the
  camera's own angle + 180°), at height 2816, target speed 160 (flight mode 6)
  -> step 1 once within 568 on both axes; -> step 2 if 120 turns pass, it is over 12288 away, or the camera moves
step 1 (32 turns, then until within 32 of its target height): drift slowly facing the player's camera (flight
  mode 5, whose own speed rule gives 8, or 48 over a certain vehicle), height about 2816 (+0..31, rerolled every
  8-23 turns); roars on turns 14-22; pitch to -256 at 34 a turn
step 2 (32 turns): turn round (+180°, then ±341 alternating by angel), height 768, speed 32 to 160
  -> sub-state 4 (target scan)
```
It shows itself to the player before it hunts. Flight mode 5 also sets flag 0x20, which is why its pitch target
would otherwise be level; the step-1 rule above overrides it.

**Dive to grab.** When the angel commits to a grab (flight mode 3, "closing in"), every turn:
```text
target position = victim's position
target height   = victim's ground height + victim's standing offset (unit record +0x1C, below)
vertical speed  = |target height − height| / max(1, distance to target / speed)
                  -- so it reaches the victim's height when it reaches the victim
height moves toward the target height by vertical speed, halved when within 2 × that speed of it and halved
  again within 1 × (an ease-in)
floor: height >= bare terrain under the angel + 100 (while closing in or carrying), instead of
       >= top of any building or tree under it + 100 (the rest of the time)
turn rate doubled (0x70 instead of 0x38 per turn)
grab when both |dx| and |dz| < 504 (open target): speed doubled, carry starts
carry: target height = own height + 800, climb at 48 per turn
```
So the original swoops: it beats its wings, descends to about 100 above the victim's ground and grabs there, then
climbs 800 while still beating. The standoff before it (2 turns, flight mode 2) uses the same vertical-speed
formula toward the then-current target height.

The victim's `+0x1C` is how high above the ground it stands, on top of a building; its own `+0x41` height stays
the ground's. It is 0 for a person in the open. A person put into a guard tower stands on the tower's platform:
`+0x1C` = that slot's height from the tower's shape (the same field a firewarrior adds to throw from a tower,
"Firewarrior fire"). A person at a boat hut or balloon hut reads 70 or 116 from the building type table (0 for
every other building type). Grabbing zeroes it (state 40's entry), and walking off clears it. So the angel dives
to the tower top for a guard on a tower and to the ground for anyone else; the floor of 100 above the bare
ground still applies, and the approach before it already flies higher and farther for a tower-housed target
("Angel of Death mechanics").

**Not traced**: whether the renderer interpolates positions between turns (our report: the angel jumps once per
tick); the actual frame rate of the draw loop under the original's own frame pacing; `objects/aniob0-N.dat`, a
second, frame-list animation format (10-byte records: 8 object ids and a frame count, read by draw classes of
animation kind 3) - its shipped records hold zero-terminated 9-byte lists of the angel's ids, which the exe's
10-byte reading turns into frame count 0; it is not the angel's path (draw class 4 uses the morph) and is
otherwise left alone. Also: which way the positive pitch tips the mesh (nose up is assumed; -256 in the scripted
approach is the other way), the second global flag that skips the scripted approach, and the per-cell map bitmap
the carry look-ahead requires (the ground route search reads the same one).

## Landscape projection [exe, measured]
(Exact exe addresses for every function/field named below: pop3-rev `docs/functions.tsv` and `docs/camera.md` -
kept out of this file by the clean-room boundary (AGENTS.md); this is the behavioural spec, pop3-rev is the
reverse-engineering reference.)

The landscape is drawn as a grid of vertices around the camera (±55 cells), built in 220 strips. Render units are
world units / 2, so **256 per cell**; a vertex stores its camera-relative x, z and the cell height unscaled
(0..1024).

Each vertex is then projected:
```text
(x', y', z') = M · (x, height, z) >> 14             # camera rotation, 14-bit fixed point
y'  -= ((2x')² + (2z')²) · K >> 32                    # the planet bend
z'  += D                                             # camera distance
screen = (x', y') · (1 << (S + 16)) / z'             # S = perspective shift, then a per-axis screen scale
```

| Value | Default / measured | Meaning |
|---|---|---|
| K | 46 000, constant at the idle zoom level | bend: drop = `4 d² K / 2³²` render units = **0.01097 × d² cells** (d in cells) |
| D | 6500 | camera distance: 6500 render units (25.4 cells) behind the focus |
| S | 11 | perspective shift |
| Q | 40 786, idle default | **a later session**: the per-axis screen-scale/focal-length factor this section used to leave as "not checked" - see below |
| M | pure rotation (column norms 16 384) | yaw follows the player; pitch sits at ~20.4° (cos 15 357/16 384, sin 5709/16 384) only at the **idle zoom level** - confirmed live (pop3-rev `docs/camera.md` "Manual zoom is a pitch+bend orbit") to vary continuously with manual zoom input too, from ~-10.5° (zoomed furthest in) down to ~-88.6° (the whole-planet globe view), not just during AI-script flybys - see "Camera flyby state" below |

- The bend is measured in view space (the camera's horizontal and depth axes after rotation), not around the
  focus point on the ground; with a 20° pitch the two are close.
- Examples: 1.1 cells of drop at 10 cells, 4.4 at 20, 33 at the 55-cell edge of the grid.
- Heights share the horizontal scale (the matrix is a pure rotation), so the highest ground (1024) is **4 cells**
  above the sea.
- **The camera pivots on sea level, not on the ground under the focus.** A vertex's height goes into the rotation
  raw: only x and z are made camera-relative, and nothing subtracts the focus cell's height, before or after the
  rotation. So the eye stays at a fixed `D · sin(pitch)` above the sea (idle: 6500 · 5709/16384 = 2265 render
  units, 8.8 cells), however high the ground is under the focus. Panning over a hill never moves the camera up or
  down: the hill rises towards the eye and shows above the screen centre (the centre is the sea-level point under
  the focus). The eye still clears the highest ground (4 cells) at every zoom level: 4.6 cells when fully zoomed in.
- **The per-axis screen scale, SOLVED a later session** (full derivation: pop3-rev `docs/functions.tsv`'s
  `0x46de00`/`coord_pnts_global_convert` row, `docs/camera.md` "The per-axis screen scale SOLVED"): past the
  `screen = (x',y')*2^(S+16)/z'` step above, each axis multiplies by a shared factor `Q` (read live off the
  active tribe's own record) with a per-axis integer/float split (`shiftA`/`shiftB`, chosen from video-mode
  flags) that **algebraically cancels out of the final result** - confirmed both symbolically and by hand-computing
  a worked example. So the screen really does scale both axes alike, exactly as this section used to assume
  without checking: `focal_px = Q · 2^(S-16)` (one real number, pixels, same for X and Y), then
  `screen_x = origin_x + focal_px·x'/z'`, `screen_y = origin_y - focal_px·y'/z'` (Y subtracted, screen-down vs
  math-up). At idle (`Q=40786`, `S=11`): `focal_px ≈ 1274.6`. `origin_x`/`origin_y` = screen center, computed as
  `render_block[+0x2a or +0x2c] + screen_width_or_height/2` - live-confirmed exact for Y, off by a constant
  ~50px for X for a reason not yet found (doesn't affect `focal_px` either way).
- **`Q` is itself one of the flyby `ZOOM` channel's blended fields** - see "The AI-script zoom channel" below;
  "zoom" changes effective FOV, not just pitch+bend.
- K can change: a camera-preset blend mechanism (two variants - a multi-frame ease and a single-step blend, see
  the AI-script `ZOOM` channel below) reshapes K and a few other render parameters towards a target preset.
  During normal play it stayed at 46 000 on three levels (including levels 3 and 24) while rotating, and while
  idle: it is not a per-level setting. **Correction, a later session**: it does change while actually zooming
  (an earlier pass through this measurement apparently never exercised live zoom input) - live-confirmed (pop3-rev
  `docs/camera.md`) that `K` and pitch move together, continuously and reversibly, across the entire manual zoom
  range (idle 46 000/-20.4° down to 0/-88.6° at the whole-planet globe view, and up to 58 800/-10.5° zoomed in
  past idle), while **`D` (camera distance) and `S` never move at all** - manual zoom is a pitch+bend orbit
  around a constant-radius arc, not a distance dolly, the same architecture already traced for the AI-script
  flyby's own `ZOOM` channel below.
- Defaults are set once by a render-block-defaults function and a draw-state-defaults function, then copied into
  the live draw state every frame by a dedicated copy function.
- M decoded in full (column order `M00 M01 M02 / M10 M11 M12 / M20 M21 M22`):
  `M00=cosY, M02=sinY, M10=sinP·sinY, M11=cosP, M12=-sinP·cosY, M20=-cosP·sinY, M21=sinP, M22=cosP·cosY` - so
  `yaw = atan2(M02, M00)` and `pitch = asin(M21/16384)` read straight off the matrix, live, every frame.

### Model size: the per-object scale [exe]
Every 3D model (buildings, huts, vehicles, the pyramid, trees, scenery) is drawn at its own scale, the u32 at
offset 12 of its `objs` record (objects.md "Records"):
```text
scale = the object's own scale, or the thing's per-instance override when it has one
v = point * scale / 256                          # all three axes, in render units
v = rotate(v)                                    # heading, plus pitch/bank for things that have them
map x, z = thing x, z + 2 * v.x, 2 * v.z         # render units are map units / 2
height   = ground (or thing height) + v.y        # terrain height units, unscaled
```
Render units are 256 a cell on every axis (horizontal = map / 2, vertical = terrain height units), so a model
point is `scale / 65536` cells, the same on all three axes.
- Bank-2 scales: 160 for nearly every building, hut, vehicle and the prison; 150 for the pyramid of knowledge and
  its door models; trees and small scenery have their own (12 to 300).
- At 160 a model is 1.25 × (point / 512 cells); at 150, 1.17 ×. The file's own bounding box (offset 32) is the
  points already multiplied by `scale / 128`, the "about 1.25×" objects.md noted.
- The pyramid of knowledge (points 1746 high, ±536 wide): 1023 high (4.0 cells), 2.45 cells across in x and 2.54 in z.
- A building on a cell whose flag 0x2 is set takes the ground height under each vertex, otherwise the thing's height.

### Object face shading: a fixed sun, one shade per face [exe]
Every face of a 3D model (buildings, huts, vehicles, scenery models) gets ONE brightness, flat over the face,
from its normal against a sun fixed in the world. Nothing follows the camera; no face is ever dark.

**The face's normal is stored in the file, as a 10-bit code, once per quarter turn.** `facs` bytes 48..55 (offset
0x30) are four u16 codes, one per heading quarter (bytes 56..57, a fifth u16, are read by no model renderer).
A code packs two angles of 64 steps of the 2048-step circle (11.25°):
```text
code  = pitch_step * 32 + yaw_step              # 0..1023; pitch_step, yaw_step 0..31
yaw   = yaw_step * 64,  pitch = pitch_step * 64 # 2048 = a full turn
dir   = (cos pitch * sin yaw,  sin pitch,  cos pitch * cos yaw)   # (A, B, C), B = up
```
Checked on every bank-0 face against the normal of its own points ((p1 - p0) x (p2 - p0), objects.md "Records"):
code 0 gives `A = n.z, B = n.y, C = n.x` (94 % of faces within the 11° quantisation; the rest are the winged
death's morphed frames and faces flagged dynamic, below), and codes 1-3 are the same normal turned by 1, 2, 3
quarter turns. The exe never computes them at load: they come straight from the file.

Per frame, before drawing, each face picks its code (written over the face's word 0, which is therefore not a
colour - see "Impact"):
```text
if face word 4 bit 0:            code = encode(normal of the face's points, already rotated into the world)
else:                            code = face.codes[heading / 512]          # heading 0..2047, the thing's angle
```
Bit 0 of word 4 is set on the trees (bank-0 objects 14 and 17 seen), whose points move.

**Shade table** (`sunlight_init_2`, rebuilt at level load and whenever the sun or the sunlight block change):
```text
for code in 0..1023:
    (A, B, C) = dir(code)                       # unit vector, x 256
    dot = sunZ*A + sunBase*B + sunX*C            # sunX = sunZ = sunBase = 147 in play ("Terrain land colour")
    shade[code] = ShadeStart + (ShadeRange * max(dot, 0)) / 65536
```
With the fixed 147s the sun is the direction (A, B, C) = (1, 1, 1) / √3: in a model's own axes at heading 0,
up and towards +x and +z (whether that is the terrain's sun corner too depends on how model axes map to map axes,
not checked). The model turns with its building, the sun does not: the light is fixed in the world.
With the level's ShadeStart 28 and ShadeRange 15 (both levels measured; the level load reads its 3-byte sunlight
block, then rebuilds the table):

| Face normal | dot / 65536 | shade |
|---|---|---|
| facing the sun exactly | 0.99 | 42 |
| straight up, or a wall facing +x or +z | 0.57 | 36 |
| a wall facing between +x and +z | 0.81 | 40 |
| turned away from the sun (any, down included) | 0 (clamped) | 28 |

A second 1024 table (`ShadeStart + ShadeRange * max(0, -B * 200 * 256) / 65536`: lit only from BELOW, up to
+11) is used instead by one model path, draw class 0x1C (`render_object_with_faces`), which only the island and
the bridge scenery (5/15, 5/16, scenery table draw class 0x1C) use: for their faces whose byte 59 bit 0 is set or
whose object has flag 0x2 (the stage bits of byte 59 only mean something to the construction renderer).

**Depth darkening**, then **shade to colour** (all three vertices of a face get the face's shade; Direct3D vertex
colours). `depth` is the face's first point in camera space, measured from the focus point (0 at the focus,
negative towards the camera, which sits at -6500, `D` of "Landscape projection"; 256 units a cell):
```text
if depth > -3328:  shade = max(1, shade - (depth + 3328) / 256)  # from 12.4 cells in front of the camera on
if shade < 32:     diffuse = grey(shade * 8),  specular = 0       # 28 -> 224 (88 %), 15 -> 120 (47 %)
else:              diffuse = white (255),       specular = (253, 185, 53) * min(5*shade - 160, 256) / 256
```
The darkening is 13 shades at the focus point and one more per cell beyond it, so the same building is drawn:

| Face | near the bottom of the screen (no darkening) | at the focus point (-13) | 8 cells beyond (-21) |
|---|---|---|---|
| turned from the sun (28) | 224, 88 % | 120, 47 % | 56, 22 % |
| roof or +x/+z wall (36) | 255 + glint (20, 14, 4) | 184, 72 % | 120, 47 % |
| facing the sun (42) | 255 + glint (49, 36, 10) | 232, 91 % | 168, 66 % |

So up close a face away from the sun is 88 % of its texture colour against 100 % plus an orange-gold glint
(`0xFDB935`, the colour the other polygon paths pass too); at the usual viewing distance (the focus) it is about
half against nine tenths, and everything darkens towards the horizon. Never black, except far away. Texture ×
diffuse + specular is the usual Direct3D modulate (blend states not read). No ambient term, no shadows.
(Depth arithmetic traced; the table is computed, not measured - a screenshot would confirm it.)

**The hovered object** (`object_to_polygons`; 0x87CACE, the thing under the mouse, while object highlighting is
on): an enemy or neutral thing, any vehicle, anything at all in two cursor modes (0x89C6E7 = 12 or 13), or another
tribe's angel of death, is drawn flat - every face the explicit colour grey 200 (78 %) or white, picked by a
global display byte (0x897987, which also picks between two UI text colours elsewhere). Explicit colours skip the
sun, the depth darkening and the glint. The player's own buildings and people are not highlighted.

**Untextured faces are not meant to be drawn**: every face with tile 0xFFFF (3047 in bank 0) belongs to an animation
frame object - the morph key frames (2-4, 8-11, 83-84, 101-106, 108-113), the angel's transition frames 114-116
and 92-93 (untextured copies of 91, objects.md) - whose points a textured base borrows (for 92-93 and 114-116,
inferred: they are in no morph record). Were one drawn, it would sample atlas tile 255 at UV 0 (the face's tile
low byte + 1 = 0 picks the entry just before the tile table), not a palette colour.
Byte 58 of a face, plus byte 6 of its object, is a draw-order bias: subtracted from the face's depth bucket
(depth / 16) when it is queued.

### Draw order: faces and sprites, and a person up a tower [exe, files]
The 3D view is one painter's pass. Every model face and every person is queued into one of 3585 depth buckets
(depth / 16, depth measured along the view in render units, 256 a cell, offset so the nearest bucket is 0), and
the buckets are drawn from the farthest to the nearest. Each face and each sprite is drawn whole, at one depth.
The Direct3D z-buffer is on (test less-or-equal, write on for opaque polygons), but it only replays that order:
each polygon's z comes from a counter that starts at 0.999 and drops by 2^-14 for each polygon in queue order,
never from its geometry. That lets the device draw the polygons grouped by texture without changing the result.
```text
face bucket   = (mean depth of its 3 points) / 16 - (object byte 6 + face byte 58)    # signed bias, in buckets
person bucket = (depth of its feet point - 300) / 16                                     # unless a per-unit draw
                                                                                          # flag gives its own bias
feet point    = its position, raised by its standing height (+0x1C: a tower slot's height, 0 in the open)
the person is one screen-aligned sprite, drawn whole after every face of a farther bucket and before every face
of a nearer one
```
So a person counts as 300 render units (about 1.2 cells) nearer than its feet. The bias on a model's faces works the
same way, so a face at the same depth as the feet covers the person only if its own bias is larger.

**A person up a drum tower is drawn inside it** [exe, files]. The garrison stands on slot 1 of the tower's shape:
half a cell along x and z from the building's anchor point (the middle of its cell, if that point is the cell's
corner; not checked), 64 world units off that along one axis for three of the four rotations, at the slot's height
(30 × 16). The drum's faces (bank 0 objects 117-120) carry object bias 10 and mostly face bias 0. A few have 3,
and 12 have -30 or -61, which push them 320 or 816 render units back (which faces those are was not checked). So, against a face of bias 10:
```text
the face is drawn over the person  <=>  face mean depth < feet depth - 300 + 160 = feet depth - 140
```
140 render units is 0.55 cell, and the drum's parapet runs about 0.88 cell from the middle (points at 943-1002
model units high, radius 350-370, scale 160/65536 cells per unit). The parapet faces on the camera's side are drawn
over the person, which hides its lower body. The faces at the sides and back are drawn under it. Only the head
and shoulders show above the rim, and the person never appears in front of the drum's near wall. A renderer with
per-pixel depth gets the same look by leaving the sprite at the tower's middle, pulled towards the camera by less
than the rim's radius (about 0.55 cell, the original's net bias), so the near half of the rim stays in front of
it.

### Scenery looks: plants and prayer heads [exe]
A scenery thing takes its look from the scenery table (24 bytes a type): a draw class (word +0) and a model or
sprite (word +0xA), set at creation (0x4A66C0). Model numbers are bank-2 numbers (objects.md "Banks 2-7 index ->
bank 0 index"); draw class 0 is a camera-facing `hfx0-0.dat` sprite, 2 a static model, 4 a morphing model.

| Scenery | Class | Look |
|---|---|---|
| 1-6 trees | 2 | models 13-18 (the bank's trees), scaled by their wood ("Tree size on screen") |
| 7 plant 1 | 0 | hfx 2, one 20 x 15 frame: a tuft of dry brown reeds |
| 8 plant 2 | 0 | hfx 3, one 25 x 22 frame: a clump of reeds with orange flower heads (bulrushes) |
| 9 "head" (prayer place) | 2 or 4 | chosen by the trigger on its cell, below; model 45 (the stone head) until then |
| 10 ground fire | 2 | model 5 = bank 0's 12, camp-fire flames ("Ground fire, ignited trees, and a burning building's flame") |
| 13 rock | 0 | hfx 346-349 ("Volcano rocks") |

Plants are drawn like the volcano rock: one sprite, bottom-centred on the thing, no rotation, opaque, no
animation and no position variant (scenery flag 0x20 is clear for 7 and 8). Palette: as for every hfx sprite in a
level, open.

**Prayer heads (scenery 9)**: the level's scenery 9 is not one model. Its look comes from the trigger on its cell
(0x4FBD20, run once at level load by 0x4851E0 and again whenever the trigger changes state):
```text
at load, per trigger: flag 0x20 if one of its targets is a discovery with AvailabilityType 3 (once),
                      flag 0x10 if one is a discovery with AvailabilityType 1 (permanent)
TriggerType 3 (shaman only):   model 8 = bank 0's 1, the stone totem, morph 8 (keys 9, 10, 11 = bank 0's 2-4;
                               24, 24 and 1 steps). Held on frame 1; when the trigger fires it plays to frame 49
                               and holds there (the rocks turn into line, objects.md "Totem rocks")
TriggerType 5 (shaman only, fires an AoD): model 157 = bank 0's 19, the winged-death totem, static
else flag 0x20 (a "once" gift): model 45 = bank 0's 82, the stone head, morph 1 (keys 46, 47 = bank 0's 83, 84,
                               8 + 8 steps, back and forth: the head tips one way then the other, a nod).
                               Morphs while the trigger is active, held on frame 1 once inactive; while it
                               morphs, sound 0xC1 on the key frame of each loop
else flag 0x10:                model 146 (147 while not prayed at): both empty in bank 2, nothing drawn; no level
                               uses it
else (no discovery target):    model 149 = bank 0's 187, a totem pole, morph 7 (keys 150, 151 = bank 0's 188,
                               189, 8 + 8 steps: one part swings, 12 points move). Morphs only while the trigger is
                               active and someone prays (trigger flag 0x8, set while the gauge rises), held on
                               frame 7 while active and idle, frame 1 when inactive
```
- Morph speed: one step per drawn frame (draw class 4), so a nod or a pole swing is 16 drawn frames.
- In the shipped levels (41 `levl` files of this install, all 98 scenery 9 with a prayer trigger on their cell):
  65 stone heads (32 levels), 21 stone totems (levels 15, 22, 79, 83, 100, 111, 131), 11 totem poles (levels 2,
  3, 5, 6, 9, 10, 21, 79), 1 winged-death totem (level 5). Pyramids are not among them: they are vaults (building
  18, 23 in the levels). The stone head scale is 150 (1.17 x), the others 160.

## Camera flyby state (tribe_struct) [exe, partial]
Where the matrix actually comes from, and how it behaves during an AI-script flyby (ai-scripts.md "Worked
example: level 1's opening flyby") rather than normal play. Confirmed:
- The matrix is copied each frame from the active player's own tribe record's first bytes - not a separate
  camera struct (pop3-rev `docs/cheat.md` "Relevant addresses" for the tribe-record layout). Fits a hot-seat
  design (each tribe keeps its own last camera orientation); means any further camera-path fields live inside
  the tribe record too, not elsewhere.
- Pitch is not a fixed per-game constant - it's only fixed while the player drives the camera (the 20.4° figure
  above). Measured live through level 1's opening flyby: pitch swings from that idle 20.4° down to about 55°
  (measured turn ~130-140 after the flyby starts) and back, then holds flat for a long stretch (about 7s) while
  yaw keeps changing continuously underneath it - yaw and pitch are driven independently during a flyby, not
  locked together.
- **`FLYBY_START`'s own turn is now known exactly: turn 72** - read directly from the compiled script
  (`cpscr010.dat`, level 1's AI script number per its `.hdr` byte 89) via
  `cargo run -p pop3-ai-script --example ai_script_info -- <path>`, rather than curve-fitting camera motion.
  The script's own gate: `Every{period:8}` (checked only on turns where `turn % 8 == 0`) wrapping
  `IF INT_GAME_TURN > 70` wrapping `IF $57 == 0` - the first turn satisfying both is 72, and that exact tick
  also pops the reincarnation-centre's intro message (`CREATE_MSG_INFORMATION`), calls `ENABLE_USER_INPUTS`,
  sets `$57 = 1`, and starts the flyby, all together.

Candidate fields found by diffing the tribe record's still-undocumented range live during a flyby (exact offsets:
pop3-rev `docs/camera.md`):

| Field | Shape observed | Role | Confidence |
|---|---|---|---|
| Camera focus (x low half, z high half) | packed value, two halves move independently | directly written by the `POS` channel's tick callback; world units = `(cell+1)*256` - see "The AI-script POS and ANGLE channels" below | confirmed |
| Raw-pitch candidate | wraps like a cyclic angle; flat exactly when pitch is flat even while yaw keeps moving | shape strongly correlates with pitch; raw-to-degrees transform not solved (tried simple ratios, inconsistent) | unconfirmed |
| Unidentified render parameter | smoothly monotonic, quantised steps in this capture | correlates with the script's `ZOOM` timing but NOT written by the zoom channel (traced fully below) or any of the other four flyby channels - mechanism still unfound, pop3-rev `docs/camera.md` "Open questions" | unconfirmed |
| Interpolation-progress candidate | ramps between 0 and its max, direction flips at each transition | per-segment interpolation progress (0.0-1.0) | plausible shape, not cross-checked against a known progress value |
| Zoom-channel accumulator | live signed Q14 fixed-point accumulator (16384 = 1.0, same scale as the rotation matrix), clamped to ±16384, stepped every turn while a zoom keyframe is active | see "The AI-script zoom channel, traced end to end" below | confirmed |

A joint least-squares fit (grid search on `FLYBY_START`'s turn, affine regression per channel) of the unidentified
render parameter against the `ZOOM` channel and the camera-focus field's two halves against the `POS` channel's
x/z gives R² of 0.1-0.6 depending on the channel and candidate start turn - clearly the right general shape, not
a solved formula; linear interpolation fit marginally better than smoothstep easing at every candidate turn
tried, but not decisively. ai-scripts.md "Flybys" notes `FLYBY_SET_EVENT_ANGLE` goes "the shortest way" - one
measurement during this investigation saw yaw take what looked like the long way round, but since yaw is a
confound of this `ANGLE` channel and the `POS` channel's own continuous re-aiming (not yet separated), that is
not a solid refutation of "shortest way" either.

### The AI-script zoom channel, traced end to end [exe]
Traced the level-script bytecode VM's handling of `FLYBY_SET_EVENT_ZOOM` all the way from the opcode to its
on-screen effect (pop3-rev `docs/camera.md` "The real AI-script zoom chain", pop3-rev `docs/functions.tsv` for
every function involved):

```text
script value (-100..100) --rescale--> Q8.8, sign-flipped: q8 = -(value * 256) / 100
at the keyframe's `start` turn: q14 = q8 << 6                     # Q8.8 -> Q14 (16384 = 1.0)
                                 target_delta = q14 - zoom_accumulator
every turn while active:        zoom_accumulator += per-tick-increment(target_delta, duration)
                                 clamp zoom_accumulator to [-16384, +16384]
                                 preset_blend_by_fraction(zoom_accumulator, 16384)
```

`preset_blend_by_fraction` picks the tribe's CURRENT named camera preset and the adjacent one in the zoom-out
(positive value) or zoom-in (negative value) direction, then linearly interpolates `result = A + (B - A) *
|value| / 16384` into a handful of fields of the live render block used for landscape projection ("Landscape
projection" above) - confirmed fields: K/bend, **`Q` (the per-axis screen-scale/focal-length factor, named
a later session - "Landscape projection" above)**, **the Y screen-origin offset (also named a later session)**,
plus 2 more still not named. **It does NOT touch D, the actual camera-distance field that formula uses**, and it
does NOT write the still-unidentified render parameter from the candidates table above either (a different
structure, despite sharing a similarly small offset by coincidence).

**New, a later session: "zoom" changes effective FOV too, confirmed live** (headless capture of level 1's own
opening flyby, pop3-rev `docs/camera.md` "Zoom changes effective FOV too"). `Q` swings from ~40786 (idle) to
~39251 (the already-documented -55.4° dive plateau) to ~71207 (the already-documented -12.7° "zoomed in"
plateau, "Camera flyby state" below) - at the idle `S=11`, that's `focal_px` swinging from ~1275 (idle) to
~1227 (dive, barely wider FOV) to ~2225 (zoomed in, noticeably NARROWER FOV, ~12-16° vs idle's ~21-28° at
640x480). The screen's Y-origin term swings in lockstep (16 -> 103 at the same turns). **So the original's
"zoom" is a coordinated four-way blend - pitch (the matrix), K/bend, focal-length (`Q`), and a vertical
recenter - not just a pitch+bend orbit at a fixed FOV.** This is the real mechanism behind a "zoomed in" shot
looking like an actual telephoto shot, more than camera distance ever could (distance is proven constant, see
"Distance vs. FOV" / `0x41c700`'s own row above and below).

**Impact on our specs**: this means the original's "zoom" during a flyby is not a continuous change to camera
distance at all - it blends between two preset views' render parameters (bend and a few others). `flyby.rs`'s
`zoom_to_distance` (mapping the script's -100..100 directly onto `CameraRig.distance`) may be the wrong shape
entirely, not just missing a scale/offset constant - worth reconsidering once the preset table's own fields are
understood, rather than just tuning `zoom_to_distance`'s existing curve. Separately, whatever actually produces
the unidentified render parameter's own measured motion during a flyby (the thing that actually reads as "the
camera gets closer/farther" - pop3-rev `docs/camera.md` "Zoom channel...") is still unexplained - see below, it
is now ruled out from all three of the flyby's primary channels, not just `ZOOM`.

**Correction (zoom value 0 means "idle", not "midpoint of `PITCH_RANGE`")**: a user comparison of level 1's own
closing screenshot (last keyframe `FLYBY_SET_EVENT_ZOOM 0 202 63`) against our flyby found the original's end
pitch reads as shallow, close to idle (~20.4°), not `flyby.rs::zoom_to_pitch(0)`'s ~49.5° (the arithmetic
midpoint of `PITCH_RANGE` 10.5°..88.6°). This connects two findings already on record here: the idle-default
raw accumulator value is exactly what script zoom 0 settles back to ("0 really is neutral, not an arbitrary
midpoint", pop3-rev `docs/camera.md` "Zoom channel (`+0x2c`) trajectory..."), and that same accumulator/preset
system drives pitch directly ("Manual zoom is a pitch+bend orbit", above). So script zoom 0 should map to the
**idle pitch** (~20.4°, `camera::GROUND_PITCH_DEG`), not `PITCH_RANGE`'s arithmetic midpoint - and since idle
sits much closer to the "in" end (10.5°) than the "out" end (88.6°), the real -100..100 -> pitch curve is
asymmetric around 0, not the straight line `zoom_to_pitch` currently implements (consistent with the
already-documented "out"/"in" slope asymmetry in the raw accumulator, Δraw/Δzoom ≈ +2.0 "out" vs +0.55 "in").
**Solved, a later session, with real calibration data**: re-running the same flat-hold-detection pipeline built
for the `ANGLE` check (above) against `cam5.txt`/`cam7.txt`'s matrix pitch instead of yaw, matched to level 1's
4 `FLYBY_SET_EVENT_ZOOM` keyframes in script order, gives 4 real (zoom, pitch) pairs, tight across both
independent captures (<=0.3° apart):

| zoom (script) | observed pitch | current `zoom_to_pitch` | error |
|---|---|---|---|
| -100 ("fully out") | -55.37° | 88.60° | 33.2° |
| 10 | -19.51° | 45.64° | 26.1° |
| 80 | -12.70° | 18.31° | 5.6° |
| 0 (final) | -20.56° | 49.55° | 29.0° |

Every point is wrong, not just the zero-point - confirms this is a wrong SHAPE, not a wrong offset.
`PITCH_RANGE` (10.5°-88.6°) is real (confirmed live, "Manual zoom is a pitch+bend orbit" above) but it's the
range reached by physically holding the manual zoom key all the way to the whole-planet globe view - a
completely different input than the AI script's bounded `-100..100` argument. Level 1's own script never drives
the camera anywhere near that: its practical range is roughly -55.4° (script -100) to -12.7° (script 80,
the steepest "in" value this script happens to use), through an idle default of -20.4° at script 0 - `zoom_to_pitch`
was fit against the wrong input's range entirely, not just missing its zero-point. The already-documented
out/in slope asymmetry in the raw zoom accumulator (ratio ~3.6) reproduces almost exactly in pitch-degree units
too (0.35°/zoom-unit "out" vs 0.097°/zoom-unit "in", ratio ~3.6) - an independent cross-check of the same
asymmetric curve shape, now in the units that actually matter for `flyby.rs`.

**Practical fix**: replace `zoom_to_pitch`'s target values, not just retune its zero-point - a piecewise curve
through `(-100,-55.4) (0,-20.4) (10,-19.5) (80,-12.7)` would already fit this level's own script far better than
one linear span across `PITCH_RANGE`; more levels' own flyby scripts, run through the same pipeline, would pin
the shape further (level 1 never exercises zoom past 80, so the curve from 80 to 100 is still unconstrained).
Regression-test fixtures ready to use (assert `zoom_to_pitch(z).abs()` within ~6° of these):
`(-100, 55.37), (10, 19.51), (80, 12.70), (0, 20.56)`. The negation/shape here is exactly the kind of "looks
like an arbitrary guess" code a later cleanup could simplify away without a test pinning it down - same risk as
`render_yaw`'s mirror, below. Full derivation: pop3-rev `docs/camera.md` "`flyby.rs::zoom_to_pitch` calibrated
against the same traces".

**Camera distance (`D`) and FOV - raised by a screenshot comparison, now SOLVED**: the user felt the camera's
distance "should be ~10 cells," with the caveat that distance and FOV are confounded in a single screenshot
(`1/(distance*tan(fov/2))`). `D` is one of the best-measured constants in this file (6500 render units/25.4
cells, confirmed constant three independent ways now - a live manual-zoom round trip across the ENTIRE range,
a static trace showing the flyby's zoom chain never touches it, and the `CREATE_MSG_INFORMATION_ZOOM`/`ZOOM_TO`/
`TRACK_TO_MARKER` alternate-mechanism lead checked and RULED OUT against level 1's real script, `cpscr010.dat`,
below) while `camera::DEFAULT_FOV` (35°) was, by its own code comment, never traced from the exe at all
("matched by eye"). **The mismatch is confirmed to be FOV, not distance - and FOV itself isn't a single
constant, it moves with zoom.** This exe's landscape renderer isn't a standard D3D perspective-matrix pipeline
(see "Landscape projection" above, now fully solved past the `S`/per-axis-scale step) - at idle,
`focal_px = Q·2^(S-16) ≈ 1274.6` gives `FOV_y≈21.3°`/`FOV_x≈28.2°` at a 640x480 window (narrower than
`DEFAULT_FOV`'s 35° guess, not wider); at level 1's own "zoomed in" extreme (`Q≈71207`), `focal_px≈2225` gives
`FOV_y≈12.3°`/`FOV_x≈16.3°` - markedly narrower still, an actual telephoto effect. **Practical fix**: `flyby.rs`
needs a `zoom_to_fov` alongside `zoom_to_pitch`, both driven by the same script zoom value - see TODO.md "Camera
flyby state" for calibration points and the exact formula. Full write-up: pop3-rev `docs/camera.md` "The
per-axis screen scale SOLVED" and "Zoom changes effective FOV too".

### The AI-script POS and ANGLE channels, also traced end to end [exe]
Same per-kind dispatch as the `ZOOM` channel above (pop3-rev `docs/camera.md` "POS and ANGLE channels", every
function in pop3-rev `docs/functions.tsv`):

- **`POS`**: the script's raw x/z values (0-255, packed into a single byte each by the queueing code) convert
  with `world = (cell + 1) * 256` (confirms 256 render units/cell, "Landscape projection"). The per-turn
  callback eases two independent accumulators (x, z) and writes the result straight into the camera-focus
  field - confirms that's exactly what `POS` drives, and solves the former "decode the `POS` channel's own
  coordinate units" open item below. The delta-to-target computation explicitly handles wraparound on the
  16-bit domain (shortest path across the map edge) - the world map wraps, at least as far as camera-focus
  tracking goes.
  **Correction (raw byte is HALF-cell, not a literal cell index)**: an earlier pass through this file called
  the raw byte a "cell index" directly - that can't be literal, since this level's own script uses values up
  to 252/254 (ai-scripts.md's worked example) on a hard-confirmed 128-cell map (`pop3_format::MAP_SIZE`, fixed
  by the real `.dat` file's own binary layout). The raw byte is at **half-cell resolution**: `actual cell =
  raw / 2`, wrapping at raw=256/cell=128 - `(cell+1)*256` and "256 render units/cell" both already presume
  this halving. Found by comparing a level-1 screenshot against our own flyby, then confirmed from data
  already on hand: every one of the 11 x/z values in level 1's own script (`POS`, `TOOLTIP`, `END_TARGET`) is
  even - expected if the designer placed waypoints on whole cells and the compiler doubled them; and
  `FLYBY_SET_END_TARGET 20 216` halved is cell `(10, 108)`, 1.5 cells from this level's own independently-known
  site position `(8.5, 107.5)` (`crates/game-client/src/sites.rs`'s `site_cell_pos`, read from the level
  file's Thing record) - matching the screenshot's camera parked on the stone circle/shaman, where the raw
  byte taken 1:1 lands at `(20, 88)`, 20+ cells off over the sea. **`flyby.rs` currently uses the raw byte
  unscaled as a `CameraRig.focus` cell coordinate - it needs `* 0.5` applied first (TODO.md "Camera flyby
  state").** Full cross-checks: pop3-rev `docs/camera.md` "Correction: POS/TOOLTIP/end-target raw x/z are
  HALF-cell units".
- **`ANGLE`**: reads the current yaw straight from the camera-yaw field (the same field the manual mouse-drag
  rotate function uses, "Manual camera pan/rotate" above) and the event's target angle, computes both
  possible signed deltas around the 2048-unit circle, and picks one by a per-event direction-preference flag
  - this is the documented "goes the shortest way" rule, now seen directly in code (with an explicit
  override, so not unconditional as the rule implied).
- **The unidentified render parameter is ruled out of all FIVE flyby channels AND the tooltip/notification
  pipeline now** - `INT_POINT` (a "turn to face this point" yaw channel, confirmed, but unused by level 1's
  own script) and `TOOLTIP` (resolves to a generic advisor-notification system, not flyby-specific - its
  `idx=0` case walks to a "head"/monument scenery object, almost certainly the reported "a building/pyramid
  is presented" behaviour) were traced on BOTH the creation side and the per-frame rendering side; neither
  touches it, the render-block distance field, or the camera-transition counter anywhere (pop3-rev
  `docs/camera.md` "INT_POINT and TOOLTIP channels"). The earlier "zoom while a popup is open" hypothesis is
  therefore ruled out too. Level 1's own `TOOLTIP` keyframe timing still correlates with this parameter's
  motion far better than `ZOOM`'s does, but that correlation's cause is now genuinely unknown - not a code
  path found so far.

**D3D axis caveat**: D3D's coordinate convention is left-handed, differing from this engine's own on at least the
Z axis - any of the above values, once their scale/offset is pinned down, need an explicit axis/handedness
conversion before they inform `flyby.rs` or any other spec. One concrete instance already found: the matrix's
pitch sign is flipped relative to how this section used to state the pitch constants (now corrected above).

**Resolved for yaw specifically, a later session**: using the model `yaw_true = s*raw*360/2048 + c` (a user's
own suggestion - one data point can't separate scale `s` from offset `c`, at least two independent raw/true-yaw
pairs are needed), re-analysis of two already-captured full-flyby traces (pop3-rev `docs/camera.md`'s `cam5.txt`/
`cam7.txt`) found four of the script's six `ANGLE` keyframes settle to a genuine flat hold, in script order, each
within ~0.5-4° of `s=-1, c=0` (a pure sign flip) in BOTH captures - `s=+1` (no flip) is off by 100-150° on every
non-trivial point, which is exactly what the earlier "~180° apart, a single data point, not proof" note above
was seeing from the wrong sign. **`s=-1` is not a new convention to add**: `crates/game-client/src/flyby.rs`'s
`render_yaw` already calls `nature::angle_yaw(raw).render()`, and `GameYaw::render()` (`game_frame.rs`) already
negates as the documented general left-handed/right-handed mirror (used for trees, the level-start camera, etc.,
not written for the flyby) - this session's live-data fit independently reproduces that same existing
convention for the flyby `ANGLE` channel specifically. **No code change needed for yaw's sign/scale.** Full
derivation: pop3-rev `docs/camera.md` "D3D axis caveat for YAW - RESOLVED for the ANGLE channel".

Not yet done, see TODO.md "Camera flyby state": solve the raw-pitch candidate's transform to degrees, and find
what actually drives the unidentified render parameter.

### Flyby zoom presets (VCONFIG0.DAT) [exe]
Traced 2026-12-08; checked against the earlier live captures.
```text
VCONFIG0.DAT: 50 records of 94 bytes = 10 resolution rows x 5 sub-records (0 normal, 2 zoomed out, 3 zoomed in,
    4 globe); fields used: K (+0), Q (+8, the focal scale), pitch (+0x20, 2048ths), +0x2C, +0x2E
a script zoom z (-100..100): f = |z| / 100; field = sub0 + (sub2 or sub3 - sub0) * f  (out for z < 0, in for
    z > 0); z = 0 copies sub 0
pitch angle in degrees = (2048 - pitch) * 360 / 2048
```
Row 0 (640 × 480):

| Sub | K | Q | Pitch | Degrees | +0x2C | +0x2E |
|---|---|---|---|---|---|---|
| 0 normal | 46000 | 40786 | 1932 | 20.39 | 16 | 195 |
| 2 out | 0 | 39250 | 1732 | 55.55 | 16 | 0 |
| 3 in | 58800 | 79186 | 1988 | 10.55 | 126 | 343 |
| 4 globe | 0 | 17746 | 1536 | 90 | −16 | 222 |

Checks: z = 80 predicts K 56200, Q 71386, pitch 12.66° (live 56140, 71207, 12.70°); z = −100 predicts K 0 and
55.55° (live 9, 55.37°). The smoothly changing camera field is this pitch, written only by the zoom blend and the
preset ease. Nothing advances the preset: the zoom blend sets it. Manual zoom keys pick slots 0-3 (the planet view
slot 4) and ease every field, Q included, so a manual zoom changes the field of view whenever the slot's Q
differs. Other resolutions have their own rows.

### Flyby timing [exe, measured]
A flyby's keyframe `start` and `duration` values are **tenths of a second**, not turns, and the flyby runs on
drawn frames, not on the simulation:

```text
FLYBY_START (0x448EE0):   calibration = 6 drawn frames
each drawn frame (0x449320, from draw_main; skipped while paused):
  while calibrating:      f = (f + frames drawn in the last second) / 2
  when it ends:           fps = clamp(f, 8, 24); clock = 0
                          every keyframe: start = start * fps / 10, duration = duration * fps / 10
  then:                   clock += 1 per drawn frame; a keyframe starts when clock >= its start
```

- At 8..24 fps a script unit is 0.1 s whatever the frame rate (1.2 turns). Above 24 fps the scale stays ×2.4
  while frames come faster, so the original's flybys play faster than written on a fast machine (×2.5 at 60 fps).
- The script's own gating (`EVERY`, `INT_GAME_TURN > 70`) stays in turns; only the keyframe times are in tenths.
- Measured (level 7, headless): table read live after calibration: 1→2, 15→34, 40→92, 45→103, 70→161,
  180→414 (×2.3, 23 fps); the drawn rate then was about 21 fps, so keyframes landed at 1.29 turns per unit.

### Flyby cancel [exe, measured]
What the camera does when the player interrupts a flyby (pressing the interrupt key, confirmed live as Space
in level 1). Two live captures this session, in a headless automated session of level 1's opening flyby:
one interrupted partway through (while the zoom channel was mid-dive, well before the flyby's own natural
end), one left completely uninterrupted to its own scripted finish. Both captures converge on the exact same
final camera orientation (matching yaw within half a degree, same idle pitch/zoom constants, same camera
distance).

```text
on interrupt:
    remaining channels do NOT reset or hold in place
    camera (pitch/zoom and yaw together) eases smoothly toward the flyby's own final keyframe
    the ease takes about 3 seconds (measured once, not yet cross-checked against a second interrupt point)
    once it arrives, the camera is in the identical pose an uninterrupted flyby settles into on its own
```

So interrupting is "skip to the end of the scripted camera path", not "abort and return to the pre-flyby
view" and not "freeze in place" - the flyby always ends up at the same place, interrupted or not, only the
time it takes differs. Camera distance does not move during this either (consistent with "Camera flyby
state" and "Landscape projection" above - zoom is always a pitch+bend orbit at constant distance, cancel
included).

**Impact on our specs**: this confirms `flyby.rs`'s existing cancel design (ease from `cancel_from` toward
`final_pose` over a grace period, TODO.md "Flybys") is the right shape - no rework needed there. The one
concrete number to fix is the grace period itself: `FLYBY_CANCEL_GRACE_TICKS` is currently 1 second; the
measured original value is closer to 3 seconds. Not yet checked: whether the real camera-focus position
(not just pitch/zoom/yaw) follows the same "skip to the end" rule, or whether the ease duration is constant
regardless of how far into the flyby the player interrupts (only one interrupt point was measured).

## Manual camera pan/rotate (mouse drag) [exe]
(Exact exe addresses: pop3-rev `docs/functions.tsv`.) How the player's own mouse-drag camera control works,
separate from the AI-script flyby above (confirmed: it does **not** share any code with the flyby - see "Not
the flyby" below).

A shared primitive, `move_pos_angle_length(pos, angle, length)`: if `length` is 0, no-op; else `pos.x +=
sin(angle)*length`, `pos.z += cos(angle)*length` (`angle` masked to an 11-bit, 2048-unit circle; both trig
values come from one shared Q16 sine table, `cos(angle) = sin_table[angle + 512]` - the standard
quarter-circle-offset trick, not two separate tables as the Ghidra export's naming implies). Used ~100+ times
exe-wide for anything stepping along a heading (units, spells, buildings); not camera-specific by itself.

Three sibling functions wrap it for the camera, called from the mouse-drag handler, all working on the active
player's own tribe record:

```text
yaw = camera-yaw field                               # confirmed: the raw camera yaw, 2048-unit circle
scaled_delta = mouse_delta_px * 12                   # per-frame cursor delta, X or Y axis
if pan_scale_enabled: scaled_delta = scaled_delta * pan_scale_q8 / 256   # see "Pan speed scale" below

cam_pan_strafe(delta_x):  move_pos_angle_length(focus, yaw - quarter_circle, scaled_delta)
cam_pan_dolly(delta_y):   move_pos_angle_length(focus, yaw,                 scaled_delta)
rotate_main_cam(delta):   yaw = (yaw + scaled_delta) & 0x7FF
```

- `cam_pan_strafe`/`cam_pan_dolly` are the per-axis calls during an ongoing drag; both write into the same
  `focus` field (`+=`), so a diagonal drag composes a normal forward+strafe move relative to the camera's
  current facing - **the angle argument always defaults to reusing the current yaw** (dolly: yaw itself;
  strafe: yaw minus a quarter circle/90°), never an independent or absolute angle.
- `rotate_main_cam` is a different operation entirely (an earlier pass through this file wrongly stated it also
  calls `move_pos_angle_length`): it adds straight onto the yaw cell and wraps it, i.e. it's the rotation
  update, fired on the drag-START transition rather than per-axis.
- **Pan speed scale**: the Q8 pan-speed multiplier has no meaningful "default" value of its own - passing it 0
  or 0x100 (Q8 1.0) is defined as "disable scaling" (a dedicated setter function), so the un-scaled case is the
  normal one. One call site (a larger scene/mode-transition routine, not fully traced) forces it to a
  deliberately slowed ~0.1875x while also snapshotting the live focus/yaw into a scratch struct - looks like
  entering some other special camera mode, not identified.
- **Not the flyby**: these three functions' only callers are the mouse-drag handler. The scripted flyby's
  `POS`/`ZOOM`/`ANGLE` channels write the camera-focus, zoom-accumulator and camera-yaw fields directly from
  time-indexed keyframes (see "Camera flyby state" above) through a still-unfound separate function - this
  trace does not touch that gap.
- A likely momentum/coast system was also surfaced but not traced: all three functions mirror their scaled
  delta into one of three adjacent global words, decayed every frame by another function with fixed-constant
  damping - plausibly why the camera keeps drifting briefly after the mouse button is released.

**Impact on our specs**: `game-client/src/camera.rs`'s `CameraRig::move_by(forward, right)` already reuses
`forward()`/`right()` (both derived from `yaw`) for exactly this decomposition, and `flyby.rs` already bypasses
it and writes `focus`/`yaw`/`distance` directly from keyframes - both match the original's actual split. No
code change indicated by this trace; it confirms the existing design rather than finding a gap.

## Possible debug/free-camera stepper commands [exe, unconfirmed]
A cluster of player commands manipulates a separate set of four global values, distinct from the tribe-record
camera fields the flyby and mouse-drag camera above use - checked against pop3-rev `docs/camera.md`, no overlap
found there as of this session:
- A min/max BYTE pair with an enforced minimum gap of 3 between them (one floors at 2, the other ceilings at
  50) - shape fits a near/far clip-plane pair or a zoom-distance min/max, not confirmed.
- Two independent signed DWORD axes, each stepped ±200 per command and clamped to roughly ±28160 - shape fits a
  camera pan/offset pair on two axes.
- Two unclamped byte counters, incremented/decremented with no limit at all.
All eight commands are plain inc/dec pairs reachable only through the player-command dispatcher (no script
caller found) - most likely an original-developer free/debug camera scheme rather than anything exposed to
players in the shipped game, but not confirmed either way. Not pursued further: no corresponding feature in our
own `camera.rs`/`flyby.rs`, and no evidence this was ever player-facing.

## Terrain land colour: the bigfade row and brightness [exe]
The missing half of `set_texture_landscape_main` (0x4BE330): "Building ashes" "Drawn" already covers the
blend-driven cliff/lava/ash row (`cliff[(blend/4)*128 + colour]`); this is the ordinary land colour that
feeds `colour` into that lookup - the `bigf0-X.dat` row/column pick, terrain-textures.md "bigfade"/"disp"'s
open questions.

**How the original actually draws this, confirmed from the exe (2026-10-20): there is no baked ground texture
at all.** `set_texture_landscape_main` computes each quad's 4 corner values (height/blend/light below), then
dispatches to one of three pixel-fill routines by colour depth - `landscape_texture_32` (0x4BF860, 32-bit
surfaces), `landscape_texture_16` (0x4C0380), `landscape_texture_16_fade` (0x4C0EC0) - that rasterize the quad
at its OWN current on-screen pixel span. `landscape_texture_32` re-reads the same 4 corner cells itself and
sizes its scratch buffer to the quad's live screen extent, not a fixed tile; none of the three makes a single
Direct3D (or any other vtable/COM) call - the whole landscape colour pipeline is CPU software rasterization,
even in this Direct3D-build exe, evaluating the `bigfade`/`disp`/`cliff` formula below **fresh, per rendered
output pixel, every frame**, at whatever resolution the quad is actually drawn at (near or far, zoomed in or
out). There is no intermediate fixed-resolution "landscape texture" surface anywhere in this path to mip-map,
filter, or otherwise manage at draw time - the concept doesn't apply, because the original never samples a
pre-rendered bitmap for land colour; it recomputes the formula per pixel instead. The `disp0-X.dat` noise term
(below) is still a raw, unfiltered point-sample of a small 256x256 tiling table at each pixel's own tile
coordinate - so the original's own grain is always evaluated at native output resolution (reading as fine,
consistent dithering, part of the intended "weathered ground" look) rather than upsampled/downsampled from a
lower-resolution source. Impact on our implementation: see terrain-textures.md "Our bake" and TODO.md "Terrain" -
baking into one coarse, fixed-resolution colour texture up front (ours: 8 px/cell) and then having the GPU
magnify/minify it is a reasonable performance shortcut, but it is the reason that texture needs its own mip/
filtering care at all; the original's own architecture never has that problem in the first place.

Besides height and the already-documented blend byte, two more per-map-cell fields drive it (table 0x8A03E4, 16
bytes/cell, same record as height/blend/downhill):
```text
+0xA blend   (already documented)
+0xD light   - a precomputed BRIGHTNESS byte, 0..255, NOT read live from a sun vector at draw time
+0xE downhill direction, high nibble (already documented); low nibble - also already-precomputed, feeds light
```
`+0xD` is written by a small function family (`compute_cell_light` 0x4BE230, sibling 0x4BE0B0 for the opposite
neighbour pair, a bulk whole-map variant ending at 0x4BDE94 for level load) - called from the SAME per-dirty-cell
pass that recomputes blend and downhill-direction after every height edit (`level_land_processing_2` 0x44DF40,
from 0x44E7C9/0x44E7D1), so lighting tracks terrain edits live, not baked once at load:
```text
dx = height(cell) - height(cell at x+2, same z)        # height drop to the +x neighbour 2 units over
dz = height(cell at same x, z+2) - height(cell)         # height rise to the +z neighbour 2 units over
light = clamp( (sunBase + dz*sunZ - dx*sunX) / 350 + (low_nibble(+0xE) + 8) * 16,  0, 255 )
```
`sunX`, `sunZ`, `sunBase` are three signed 16-bit globals (0x937AA8, 0x937AAA, 0x937AAC), not computed per draw
call - confirming the earlier guess that this, not the bigfade row, is where sunlight feeds in. But **they are
NOT derived from the level's own `ShadeStart`/`ShadeRange`/`Inclination` sunlight block** as a prior pass of this
section assumed: `sunlight_init_default` (0x401040) sets all three to the literal immediate **0x93 (147)**, a
flat hardcoded constant, independent of the level data - `ShadeStart`/`ShadeRange`/`Inclination`
(0x937AAE/0x937AAF/0x937AB0, exe defaults 0x1C=28/0xF=15/0x20=32, level-format.md's own measured values) are
still read from the level and stored, but nothing in the live-measured path uses them to shape `sunX`/`sunZ`/
`sunBase`. **Live-measured this session**, two running levels with different on-disk `Inclination` (0x40 and
0x20, both `ShadeStart`=28/`ShadeRange`=15): `sunX=sunZ=sunBase=147` in both, confirming the constant is
level-independent in practice. `0x401790` (`sunlight_init_2`) does not set the vector either - it only *reads*
the already-set `sunX`/`sunZ`/`sunBase` to build the two 1024-entry shade tables of the 3D models (0x89BC8E,
0x89C08E: "Object face shading"). Two other paths exist that could move the vector away from 147, both gated
behind the same flag bit (`0x895DA5 & 0x8`), live-confirmed OFF this session (`Inclination` on both measured
levels sat unchanged at its on-disk value after 77+ turns, 9+ of the 8-turn checks below):
- `0x401350`, a per-turn tick: when the turn counter's low 3 bits are all set (every 8th turn), increments
  `Inclination` by 1 and recomputes `sunX`/`sunBase` from the REAL sin/cos tables (0x5DE5E8/0x5DDDE8, indexed by
  the new `Inclination`) - the exe's actual day/night-style sun-angle animation, not the level's static block.
- `0x401920`: unconditionally forces `Inclination` to 0x40 (64, overwriting the level's own value) and
  `sunX`/`sunBase` from two FIXED scalar memory cells (0x5DE9E8/0x5DE1E8) - not an array indexed by
  `Inclination` despite the name suggesting a per-angle branch (no write to either address exists anywhere in
  the exe's code, so they are build-time data, not computed from the level).
Net effect, confirmed live: for ordinary single-level play, terrain brightness contrast from slope is driven by
a **fixed** sun vector (147/147/147), not one that varies with a level's declared sunlight. The `+0xE` low
nibble (previously unidentified, see "Open questions") is this same precomputed ambient term, untouched by the
downhill-direction write to the high nibble.

The row itself is purely height + blend, same inputs as the already-documented cliff path, no sunlight:
```text
altitude_index = height(cell)                                 # the SAME cell the corner sits on, no averaging
altitude_index += 0x4B                                         # +75, unconditional
if blend != 0: altitude_index += 0x4B                          # +75 again (blend is 0 only on a SEA point: it and
                                                                #   its 8 neighbours all at height 0, "Sea, shore and
                                                                #   land"; flat land has blend 1, corrected 2026-11-27)
altitude_index = clamp(altitude_index, 0, 0x3FE)                # 1022 of bigfade's 1152 rows
```
Each of a quad's 4 corners gets its own `altitude_index` and `light` this way (no cross-cell averaging at this
step, same as blend); both are then interpolated across the quad with the same Gouraud setup as the cliff path
(value << 16 at the corners, per-step delta << 12). Per rendered pixel:
```text
sensitivity = DISP_SENSITIVITY[round_down(interpolated altitude_index)]   # table 0x5D45B8, 1152 signed i16 entries,
                                                                           #   built once at level load:
                                                                           #   clamp(3 * index - 64, 320, 1024)
                                                                           #   (flat 320 below index 129, a +3/index
                                                                           #   ramp to 1022 at index 362, flat 1024
                                                                           #   above - i.e. disp noise barely moves
                                                                           #   the row on low/flat ground and moves
                                                                           #   it up to ~3.2x as much on high ground)
row_jitter_rows = (sensitivity * disp_sample) >> 10              # disp_sample: SIGNED byte from disp0-X.dat (movsx,
                                                                 #   never treated as unsigned or re-centred by a
                                                                 #   theme constant - a theme's own narrow byte
                                                                 #   range, e.g. file 1's 45..127 vs file 5's
                                                                 #   130..193, already IS the per-theme bias once
                                                                 #   read as signed, no separate constant needed).
                                                                 #   A signed ROW-COUNT jitter, not a small raw
                                                                 #   value - see the correction note below.
altitude_int = (interpolated altitude_index fixed-point value) >> 16   # plain floor - the SAME integer
                                                                        #   DISP_SENSITIVITY was indexed by above;
                                                                        #   no fraction retained past this point
row = altitude_int + row_jitter_rows                              # the TRUE effective row: an integer altitude
                                                                   #   index, shifted by a potentially large
                                                                   #   disp-driven jitter on steep/high terrain
brightness  = clamp( ((disp_sample_at_next_tile_row - disp_sample) >> 2) + (interpolated_light_fixed_point >> 16),
                     0, 255 )                                   # `light` (the +0xD field above) interpolated the
                                                                 #   same way, nudged by disp's OWN row-to-row
                                                                 #   difference - a second, smaller use of disp
index = row*256 + brightness                                     # one flat offset: a large `brightness` can
                                                                   #   legitimately roll over into the next row,
                                                                   #   this is not guarded against
colour = bigf0-X.dat[index]                                      # 0..111 land colour, same byte then fed into
                                                                   # cliff[(blend/4)*128 + colour] (Building ashes)
```
**Correction 2026-10-21 (spec-session follow-up, instruction-level re-read of `row_jitter`/`brightness`'s own
shifts, pop3-rev docs/functions.tsv 0x4C0EC0/0x4BF860/0x4C0380 - the same depth of care that found the masking
below): `row_jitter` carries the SAME undocumented masking-before-shift trick `row_fraction`/`altitude_int` does,
previously missed.** The exe builds it as `imul ecx,ebp` (= `sensitivity*disp_sample`, call it `P`), then
`and ecx,0xFFFFFC03; sar ecx,0x2` - verified algebraically and numerically (signed 32-bit, both positive and
negative `P`) that this ALWAYS equals `(P>>10)<<8`, not `P>>10` as a prose-only reading of the shift amount
suggested: the AND clears bits 2:9 of `P` (the same "clear a bit-window, then shift" idiom `altitude_int`'s own
masking uses, just a narrower window ahead of a smaller shift) before the `sar 2`, so the result always lands
pre-multiplied by 256 - in **row** units, exactly like `altitude_int`, not in small raw-value units comparable to
`brightness`. The pseudocode above is written with that already divided back out (`row_jitter_rows`, the quotient
before the implicit x256) folded into `row` alongside `altitude_int`, then multiplied by 256 once, explicitly, to
avoid the ambiguity the original "`row_jitter + row_fraction*256 + brightness`" phrasing had (both `row_jitter`
and the old `row_fraction` are, as the exe actually computes them, ALREADY multiples of 256 - summing one of them
again `*256` would have doubled that scaling). Net effect: disp noise genuinely jitters the ROW by up to roughly
`sensitivity*disp_sample/1024` - on high terrain where `DISP_SENSITIVITY` reaches its 1024 ceiling and a theme's
`disp` byte is near its extreme, this can be dozens of rows, not a small sub-row perturbation. `brightness`'s own
two shifts (the disp-row-difference `>>2`, `light_fixed>>16`) have NO preceding AND anywhere in any of the three
functions - confirmed plain, undoctored shifts in all three; `brightness`'s formula was already accurate.
**Confirmed 2026-10-21 (instruction-level re-read, pop3-rev docs/functions.tsv 0x4C0EC0/0x4BF860/0x4C0380): this
`bigf0-X.dat` read happens EXACTLY ONCE per pixel, at this one flat `index` - there is no second read at an
adjacent row and no weighted blend of two rows anywhere in any of the three pixel-fill functions.** The row a
pixel lands on is a hard floor of the interpolated altitude (the same truncated integer used for the
`DISP_SENSITIVITY` lookup above), not a value blended with its neighbour - open-populous's own row/row+1 RGB
blend (`terrain-textures.md` "Our bake") has no basis in the traced exe, and the "fraction" in `row_fraction`
above is explicitly discarded by the exe's own masking before it ever reaches this index, which is also why
feeding that same fraction into the column axis directly (the earlier reverted attempt, terrain-textures.md "Our
bake") produced a wrong, dense zigzag: it kept live, per-pixel-changing sub-row entropy that the real game
throws away at this exact step. See terrain-textures.md "Our bake" and TODO.md "Terrain" for the reimplementation
fix this resolves.
- No per-theme or per-level constant exists anywhere in this path beyond the loaded `bigf0-X.dat`/`disp0-X.dat`
  files and the sunlight-derived `sunX`/`sunZ`/`sunBase`: `POP3_ROW_SCALE`'s single global multiplier has no
  counterpart - the original's disp sensitivity is a fixed, altitude-dependent CURVE (320..1024, the table
  above), not a flat per-theme or per-level scale, and it is multiplicative on disp, not on height.
- `light`'s divide-by-350 and the `(low_nibble + 8) * 16` ambient term are now live-verified on a flat cell (`dx
  = dz = 0`): measured `light = 128` exactly, matching `clamp(147/350 + 128, 0, 255)` with the `147/350` term
  flooring to 0 - consistent with the formula and the flat 147/147/147 sun vector above. A live spot-check on
  sloped cells did not reproduce the formula from a naive `base + (z*128+x)*16` cell-address read; `compute_cell_
  light` (0x4BE230) builds its map-cell address with `x`/`z` masked by `0xFE`/`0xFE00` before scaling
  (pop3-rev/docs/functions.tsv), which a plain row-major calc does not reproduce bit-for-bit.
  **First pass 2026-10-20 claimed this was inert and the neighbour distance matched - that was WRONG, caught
  and corrected the same session.** The error: treating `compute_cell_light`'s own raw `x`/`z` argument as if
  it were the same unit as open-populous's real 0..127 file-cell coordinate, when it provably is not.
  **Corrected, cross-checked against `load_level2`'s height-table populate loop** (0x484C9A-0x484CB8,
  pop3-rev/docs/functions.tsv): that loop runs exactly 0x4000 (16384 = 128*128) iterations, advances the
  `0x8A03E4` table pointer by a flat `+0x10` (16 bytes) on **every** iteration, and reads the level file's
  height values sequentially in the file's own `(z*128+x)` order - i.e. the table's real, ground-truth layout
  is `base + 16*(z_real*128 + x_real)`, one record per real file cell, `x_real`/`z_real` each 0..127, no
  doubling, no skipping. For `compute_cell_light`'s own address formula (`base + (x&0xFE)*8 + (z&0xFE)*1024`)
  to land on that same record, its raw inputs must satisfy `x_raw = 2*x_real`, `z_raw = 2*z_real` - its x/z
  are provably DOUBLE the real file-cell coordinate, not equal to it. So its internal `+2` neighbour step
  (`x_raw -> x_raw+2`) lands on real cell `x_real+1` - the immediately adjacent real cell, a ONE-cell step.
  open-populous's `height(x, z)` takes real 0..127 file-cell coordinates directly (confirmed separately,
  byte-for-byte, against `levl2001.dat`'s own `(z*128+x)*2`-byte layout), so `height(x, z) - height(x+2, z)`
  measures across TWO real cells where the original measures across ONE - the overshoot the original
  hypothesis suspected, now proven from the load-loop's address formula rather than a block-granularity guess.
  Re-read `0x4BE0B0` the same session regardless: identical single formula, identical `+2` raw-unit step inside
  a nested x/z loop over a rectangular range (a bulk sweep, not a second diagonal pass whose result needs
  combining with `0x4BE230`'s) - that part of the first pass still holds. Net: `cell_light`'s neighbour should
  read `height(x+1, z)` / `height(x, z+1)` in open-populous's own (undoubled) coordinate convention, not `+2` -
  see TODO.md "Terrain".
- Impact on our specs: see terrain-textures.md "bigfade"/"disp"/"Our bake" and TODO.md "Terrain" - in particular,
  `game_core::shading::SunParams::default` now ships the flat 147/147/147 confirmed above, not the
  `ShadeRange`/`ShadeStart`-scaled guess it used to.
- Re-read 2026-10-20: `set_texture_landscape_main`'s own preamble, before the corner/quad math above, walks the
  mesh's vertex-grid points and for each one reads its cell's coastal shape (`+0xC` low nibble, table 0x5AA328,
  the same field "Parking and the shore" documents) and skips the whole land-colour computation only when the
  shape's class byte has bit 0x2 set ("open sea", shape 1). Confirms land cells AND shore cells (shapes 0, 2-15
  alike) both go through the ordinary blend/bigfade/cliff pipeline above - a coastline's own steep land-to-seabed
  height delta (the heightmap is per-vertex and continues under the water, level-format.md) legitimately pushes
  `blend` high almost everywhere along a shore, which is why the original shows a visibly rockier/"cracked"
  cliff-table colour right at the coastline: it falls out of the existing blend/cliff formula at a steep edge,
  not a separate shore-specific decal or texture. Only pure open sea is excluded from this pipeline and drawn
  separately - its own water surface, traced this session below.

## Water rendering (watdisp.dat) [exe]
A separate, global asset from the per-theme terrain tables above: `data\watdisp.dat`, 65536 bytes (256x256,
same size class as `disp0-X.dat`'s own noise table), but with **no theme suffix** - one single file shared by
every level, confirmed by its only 4 call sites all being level lifecycle functions (`load_level`,
`load_level_conditional`, and two others) rather than the per-theme asset loaders `al0`/`bigf0`/`cliff0`/`disp0`
use. Loaded (and the water buffers rebuilt) on every level load, not once at engine start.
```text
load: malloc 0x10000 bytes, read the whole file into it, keep the pointer at a fixed global (0x5D45BC) -
  a small state machine (one Ghidra-named function with 3 entry points, plus a 4th separate "load_watdisp_2")
  also allocates two much larger derived caches on the same trigger (0x80000 and 0x28000 bytes, exactly
  65536 x 8-byte and 16384 x 10-byte entries) and fills them with an invalid sentinel - traced 2026-12-08:
  they are the FOOTPRINT marks (a 65536-mark ring and a per-cell list), nothing to do with water; see "Terrain
  shading, footprints, sky and water scroll"
draw (main_landscape_mesh_generation, 0x46CB90's per-vertex body): a vertex whose cell is pure open sea (the
  same coastal-shape test "Parking and the shore"/"is_land_at" uses - land and shore vertices take the real
  heightmap value instead, no watdisp involved) reads watdisp.dat TWICE:
    base = 4096 * z + 16 * x;  k = (turn & 0xFF) * 257                     # corrected 2026-12-08: x16, +0x4C
    index1 = (base - k + 0x4C) & 0xFFFF;  index2 = (base + k) & 0xFFFF
    sample1 = watdisp[index1]; sample2 = watdisp[index2]                  # scrolling in opposite diagonals
    height_offset = (sample1 + sample2) / 8                                # the ripple
    light        = clamp((sample1 + sample2) / 16 + 16, 1, 32)             # the shimmer
```
No fluid simulation: the "wave" look is two reads of one static 256x256 noise texture, scrolling diagonally in
opposite directions as the turn counter advances (wrapping every 256 turns, ~21 s), summed into a small height
perturbation and a brightness value - cheap, fully data-driven, and the reason the pattern both ripples and
visibly "flows" without the engine ever simulating water. `turn % 256 x 257` shifts the sampled texel by (1, 1)
per turn in the packed coordinate space, i.e. the two layers drift along the texture's own diagonal at a
constant rate, one each way - not random per-frame jitter.

**What consumes `height_offset`/`light` downstream, confirmed by [peterderivaz/populous](
https://github.com/peterderivaz/populous)** (a third-party reverse-engineering writeup, not traced independently
this session - README "References"): the sea is drawn through the same static per-cell lighting algorithm the
land uses, EXCEPT both its vertex altitudes and its lighting are different - the vertices' altitude is adjusted
by `height_offset` (not the real heightmap value, confirming "pure open sea... takes... no watdisp involved" above
is about LAND/shore vertices only, not that sea skips watdisp - it reads watdisp INSTEAD of the heightmap), and
the lighting there is computed from those adjusted altitudes rather than the land's own (distance/slope-derived)
scheme - i.e. `light` is a genuine per-vertex dynamic lighting term reacting to the live ripple height, not a
static value. The writeup also explains WHY two counter-scrolling samples, not one: a single scrolling sample
would show "a fixed wave pattern moving in a fixed direction" (a visible prevailing wind); summing two samples
scrolling in opposite directions cancels that net directional drift while still producing "lots of local swirls
and seemingly non-uniform motion" - the sea should read as animated and swirling, never as a frozen static
surface, but never as a simple flow in one direction either.

### Terrain shading, footprints, sky and water scroll [exe, measured]
Traced 2026-12-08; sky mode and the in-view window measured on level 15.

**Object shadow on a cell** (the 0-15 nibble; higher is darker, each step 16 `bigfade` columns):
```text
shade(cell) = min(15, building_term + sum of scenery_term over class-5 objects on the cell)
building_term = type +0x35 (6 for types 1-19, 0 for the guard post), or 6 * stage / 3 while under construction
                (not for the medium/large hut, whose type flag keeps the full 6)
scenery_term  = scenery type +0x13: trees 6, plants 4, head 6, fire 4, wood pile 2, pillar 4, rock 4,
                portal 6, island/bridge 6, types 17-19 6
```
Written only on the footprint cells of the object being placed or removed (buildings: their shape for their facing;
scenery: trees, head, portal and types 18/19 only), then the area is relit. No distance falloff: a tree darkens
only its own cell's vertex, blended into the neighbours by Gouraud shading.

**The table after `cliff0-X.dat` is `data/fade0-X.dat`** (64 rows x 256 palette indices; row 32 identity, below
darker, above brighter). Its 4th per-corner attribute is the fog explored factor (32 if the cell is explored,
else 0): with fog on, each pixel is `fade[interpolated explored][colour]`, so unexplored land fades to black with a
soft one-cell edge.

**Footprints.** Each footstep (an animation-frame event, unless option bits turn it off) stores 4 marks (the foot
point and 16 units -x, -z, +x) in a ring of 65 536 marks, at most 1500 per cell. Each mark adds 3 (cap 12) to a
32x32 texel tile of the cell; the ground there is drawn with `fade[32 + n]`, so footprints lighten the ground.

**Sky (D3D).** Three textures per theme: `DSky0-Xb` (128x128 backdrop), `DSky0-X1` and `DSky0-X2` (512x512 RGBA).
Sky mode 2 uses all three (measured: mode 2 in the default game); mode 0 the backdrop only; mode 1 a texture
built from palette entries 112-127. With "Sky On" (cheat-menu item, measured on by default), the layers are drawn
through `skylens.dat` (26 x 81 UV pairs, a perspective map of a flat cloud plane):
```text
per frame: sky_angle += camera_yaw_change / 2              # the sky turns at half the camera's rate
           scroll -= rotate(sky_angle - yaw) * camera_pan; one texture repeat per 65 536 units (the whole map)
           scroll += rotate(...) * (17, 9) * frame_time * 64 >> 9   # a slow constant drift
mesh: 31 points / 42 triangles over the screen rows 0..sky_rows (a per-camera-preset row, not a horizon)
dim:  backdrop RGB 255 at the top to 191 at sky_rows; cloud layers alpha 255 -> 95
```
With "Sky On" off, the backdrop is a static screen quad. The fog level's sky dim rewrites palette entries 112-127
only, and the D3D sky textures are rebuilt only at level load, so the PNG skies never dim (inferred).

**Fog "in view"** (the sky dim count) is the number of explored cells under the landscape mesh drawn this frame:
measured on level 15, the mesh window is the camera's view quadrilateral (rotated by yaw), not a disc.

## Sea, shore and land [exe]
There is no height threshold such as "height <= N is sea". One per-vertex bit, recomputed with the terrain
(step 22 of "Order of work inside a turn"), drives both the drawing and the simulation:
```text
per height point p (after any height change around it, and at level load):
    m = max(0, height of p and of its 8 neighbours)
    sea(p) = (m == 0)                    # stored as blend 0; otherwise blend = clamp((max - min) / 8, 1, 127)
per cell (its 4 corner points):
    shape = table[sea bits of the 4 corners]    # 16 shapes: 0 land, 1 open sea, 2-15 shore
per height point p at height exactly 0 whose 4 surrounding cells are all shape 0 (land):
    height(p) = 1                        # a land-locked sea-level point is raised (off under one level flag)
```
- A point is sea only if it AND all 8 neighbours are at height 0 (or below). Every point at height 1 or more is
  land, and so is every height-0 point next to one: the coastline sits one point further out to sea than a plain
  `height == 0` test puts it. A flat land point gets blend 1, never 0.
- Drawing: a sea point is drawn as water, at the ripple height of "Water rendering" (0..62, about 32 on average),
  not at 0; every other point is drawn at its own height. The land colour row is `height + 75`, plus 75 more for a
  land point, so a sea corner of a shore quad takes row 75 and land starts at row 150. In 25 of the 36
  `bigf0-X.dat` themes the rows below about 130-150 are water colours, so low land picks up water-coloured
  speckle through the disp jitter (up to about ±40 rows at that altitude): in level 19's theme (13, `d`) 21 % of a
  height-1 point's pixels, 12 % at height 8, none from about 40.
- Simulation: `is_land_at` and the drowning check read the cell's shape; a shore cell is land only inside an 8 × 8
  mask of 64-unit pixels, and every mask is a band 2 pixels (128 units) wide along the land corners: a cell with
  three land corners is still mostly water. Open sea (shape 1) is all water, shape 0 all land.
- The flooding check of buildings is the one exception: it counts footprint points at height <= 0 directly.
- Level 19: the inlet next to the red boat hut (cell 68, 84) is a block of height-1 points in the level file. In
  the original the boat hut pulls the cells its footprint marks as its water part towards 0, 2 per turn, every
  turn, whatever their current height ("Terrain changes: what reacts"); once the inlet points there are 0 and so
  are their neighbours, they are sea and drawn as water. That is the likely reason the original shows water there
  (unverified: read those heights live a few turns into level 19).

## Walking speed [exe]
Each person type has a movement profile (table 0x5A7B90, 26 bytes each, picked by unit+0x30) whose speed at +4 is
a named constant. When a person starts a walk (0x4D4F40, 0x4D6660):
```text
speed = SPEED + rand % max(1, SPEED / 4)          # 100 to 125 % of the constant, kept at unit+0x5F
if bloodlusted: speed *= 2
```
The speed is in world units per turn (512 per cell): the move helper 0x4E6A70 adds `speed × sin/cos(angle)`
(table 0x5DDDE8, 2048 = full turn, 16.16) to the position. A walking person moves through its velocity vector
(+0x49, +0x4D), applied by the person physics step 0x4E6D00; the walk code checks that vector against `speed²`
(0x4E9207).

| Type | Constant | Exe | File | Per turn (file) | Cells per second |
|---|---|---|---|---|---|
| brave | `BRAVE_SPEED` | 64 | 70 | 70-87 | 1.64-2.05 |
| spy | `SPY_SPEED` | 64 | 66 | 66-82 | 1.55-1.93 |
| warrior | `WARRIOR_SPEED` | 48 | 59 | 59-73 | 1.38-1.72 |
| preacher | `RELIGIOUS_SPEED` | 48 | 58 | 58-72 | 1.36-1.70 |
| shaman | `MEDICINE_MAN_SPEED` | 56 | 58 | 58-72 | 1.36-1.70 |
| firewarrior | `SUPER_WARRIOR_SPEED` | 32 | 55 | 55-68 | 1.29-1.60 |

Other speeds seen in the spell code, same unit: panic and burning runs 110 (2.6 cells per second), the angel of
death's throw 400, whirlwind 120, insect swarm 80.

Not traced: whether slopes change the walking speed (no slope factor seen in a first pass over 0x4E6D00), and the
movement profiles of wildmen, the angel of death and creatures.

## Person physics [exe]
Every person, every turn, goes through one physics step (0x4E6D00), with the numbers of its movement profile
(table 0x5A7B90, see "Walking speed"). It has three modes:

```text
blown (+0xC bit 0x80000, set by a blast push):           # 0x4E7307
    if ground(pos) < height:  in the air: scream once on take-off, gravity, air drag, spin, move
    else:                     landing (dust, fall damage), then slide downhill with friction until still
otherwise:
    ground = ground(new position)
    if ground >= height:      height = ground              # rising ground lifts it: slopes, bridges, hills
    else:                     falling (0x4E71CD): gravity, air drag, move, until the ground is reached (0x4E72E9)
```

| Rule | Value (persons: braves and specialists) |
|---|---|
| Velocity caps | 192 on each horizontal axis, 512 vertical (profile +0x8 / +0xA and +0xC / +0xE), applied every step |
| Gravity | 32 per turn off the vertical speed (profile +0x12), while above the ground |
| Air drag | 2 per turn off each horizontal axis, towards 0 (falling and blown) |
| Blown, in the air | the unit spins: its heading turns by 147 (of 2048, about 26°) per turn; a scream when it takes off (one sound for the player's shaman, another for other shamans, a third for others rising faster than 90) |
| Blown, landing | vertical speed ≤ −100: dust (7/3) and a sound; ≤ −200: `FALL_OUT_OF_WW_DAMAGE` (700, ignoring the shield), not on terrain with flag 2 - live-confirmed exactly (-700 life, the turn after `height` reaches ground), 3 separate landings, pop3-rev/docs/cheat.md |
| Blown, on the ground | a slope push (3/8 of the cell's height drop, "Blown on the ground: slope push and friction") is added, then friction takes 28 per turn off each horizontal axis (profile +0x14), 72 on shore/sea shapes (+0x16), only on a walkable quarter; the unit faces where it slides |
| Ordinary fall | ground dropping under a person (earthquake, erosion, flatten lowering) makes it fall with gravity and drag; the fall damage above is only in the blown mode, so an ordinary fall seems harmless (unverified: the grounded path also calls a landing routine, 0x4E9950, not read) |

- People do not need the terrain's "ground moved" flag: this step follows the ground every turn ("Terrain
  changes: what reacts").
- Example: an earthquake's drop of up to 600 under a person: it falls for about 6 turns (0.5 s) and lands at
  about −190, below the fall-damage threshold even in the blown mode.
- **`ground(pos)` identified and traced this session, answering TODO.md's open "landing on a cliff or a building"
  question: `0x44E940`.** It is a pure TERRAIN-MESH height query - bilinear interpolation of a cell's 4 corner
  heights (read straight from the per-cell struct at `0x8A03E4`, picking the diagonal split from the cell's own
  flag bit, falling back to an edge-interpolation table `0x8A03E8` when the position straddles a cell boundary) -
  **with no class, building, or unit check anywhere in it.** So: a cliff is handled correctly for free (it's just
  steep terrain, the same interpolation everywhere), but **a building gets no special treatment at all** - a
  falling/thrown person's touchdown height is always the raw ground height of the cell, regardless of whether a
  building sits on it. There is no "stands up on the roof" behaviour to trace; if a blown person's flight carries
  it over a building's footprint, it lands at ground level there exactly as it would on open ground (visually
  passing through/landing inside the building's base, not on top of it) - this resolves that TODO item as "no
  special handling exists", not as "not yet found".
- The landing-effects block (dust/sound at vel.y ≤ −100, `FALL_OUT_OF_WW_DAMAGE` at ≤ −200) is gated by the
  landing cell's own terrain-shape-class byte (table `0x5AA328`, bit `0x2`) skipping it entirely on that one shape
  class (not identified further this session) - on top of the already-documented "none on water cells". The scream
  on touchdown (not to be confused with the take-off scream above) is per-type: a shaman plays sound group `0x1B`,
  a wildman stays silent, everyone else plays group `9` - only when life is still above 0 after any fall damage.
  The fall-damage amount itself is read from a named tunable, `0x5AA534` (`FALL_OUT_OF_WW_DAMAGE`, matching the
  live-measured 700 exactly), applied via `0x4DA080` with no attacker (−1).

### Knockback and landing [exe]
Traced 2026-12-08.
- **Pushes add up.** A firewarrior's bolt adds to the velocity: horizontal 64 along the thrower-to-
  victim angle (scaled by the slope rule, at least 3) and vertical +110, with no "already blown" exemption. Two
  bolts give twice the push; the caps (192 per horizontal axis, 512 vertical) still apply. A living warrior or
  preacher is not flung: its vertical speed is **set** to 36 (a hop), which can cancel a fall and its damage. A
  person inside something is not flung either.
- **Settling** (every blown turn): once grounded, on a walkable quarter-cell ("Walkable slope"), and
  slow enough (`vx² + vz² <= s² + s/4`, `s` = the profile's speed), the blown flag is cleared and:
```text
firewarrior with a target still in range: save state, person state 36 (resume throwing)
other person: save state; clear its walk; person state = the type's default (10 for brave..shaman, 8 for a
              wildman, 28 for an angel of death)
```
  State 10 re-runs the current command group, so **the order is kept** and only the state in progress is
  replaced (an idle person then goes on to state 19 as usual). The person's state handler keeps running during the
  flight, but it cannot walk.
- **Landing in water**: no instant death, and no landing sound or fall damage on water (shape class bit 0x2); the
  landing dust puff does appear, on every landing (corrected 2026-12-08).
  The person slides with the shore/sea friction (72 per axis) until it settles, then the drowning check (escaped
  while airborne) applies: person state 2, the same as walking in; state 3 if its life is already 0. Flat sea
  quarters are walkable for the settle test (measured on level 1: no cell carries flag 0x4, and every open-sea
  quarter's walkable bit is set, 65 528 of 65 536 quarters walkable), so a person thrown into the sea settles there
  and drowns in place.

### Walkable slope [exe]
Traced 2026-12-08. Steepness is tested per **quarter-cell** (256 × 256 units), from a bitmap (rebuilt
locally by every terrain change):
```text
walkable(quarter) = not (cell flags & 0x80004) and max(corners) - min(corners) <= WALK_ALT_DIFF2 (384)
corners: the corner heights of the cell triangle the quarter lies in (diagonal split from cell bit 0x1),
         all four for the two quarters the diagonal crosses
```
- Route search treats a non-walkable quarter as blocked, and a walk step into one is refused (the step check's
  verdict 3).
- A person standing on a non-walkable quarter (after a refused step, or every turn when its walk flags ask for
  it) is switched to the blown slide: it slides down the slope with no friction until it reaches a walkable
  quarter slowly enough, then settles as above. So walking down a face steeper than 384 per triangle means sliding.
- A second bitmap with `WALK_ALT_DIFF2_SHALLOW` (210) is built too; no reader was found.
- When it is rebuilt (traced 2026-12-08): never globally during play. At level load the whole map; then locally,
  the same turn the ground changes: every height-changing effect (the levelling step of Flatten, plan flattening
  and site levelling, Volcano, lava flows, Earthquake, Lightning's ground hit and the other land effects) calls
  the shared "ground moved" area notification, which rebuilds both bitmaps over the changed square (the cell plus
  the caller's radius); and when a cell's blocking flags change (a tree, building or other blocking object added
  or removed), that cell is rebuilt with a radius of 1.
- The two forbidding cell flags (traced and measured 2026-12-08): flag 0x4 is the level's **no-access** square, set
  at load from the level file's `NoAccessSquares` section (any non-zero byte) and cleared when a level is cleared;
  only levels 2 (40 cells) and 79, the tutorial (174 cells, the live flagged set matches the file exactly), have
  any. Flag 0x80000 is a **blocking object** on the cell, recomputed whenever the cell's objects change: a prayer
  head (scenery 9) standing on the map, not the inert templates a trigger clones later, or an active portal
  (scenery 14). Checked live on levels 2, 9, 18 and 79: the flagged cells are exactly the cells of the placed
  heads. Either flag makes all four quarters unwalkable; flag 0x4 also refuses walk steps outright and building or
  guard-post placement.
- The cell's diagonal (cell flag 0x1), recomputed with the cell's other terrain fields whenever its corners change
  (and at load), verified on every cell of levels 2, 9, 18 and 79 (the no-access set matched the file on all four):
  ```text
  A = h(x, z), B = h(x+1, z), C = h(x, z+1), D = h(x+1, z+1); avg = (A + B + C + D) >> 2
  m = the largest |corner - avg|
  flag 0x1 set   if |A - avg| == m or |D - avg| == m     # ties count; a flat cell is set
  flag 0x1 set   -> the cell is split along B-C; clear -> along A-D
  ```
  So the split always isolates the corner that sticks out most in a triangle of its own (when that corner is A or
  D the fold runs B-C, otherwise A-D).

### Blown on the ground: slope push and friction [exe]
Traced 2026-12-08. Each turn a blown person starts on the ground, in this order:
```text
landing turn only: the landing pose and a dust puff (7/3), always, water included; sound and fall damage only
    when vy <= -100 and not on water (damage when vy <= -200)
slope push, at the position before the move:
    the terrain triangle under the person (the cell split along its own diagonal); sx, sz = its height drop
    across the cell (512 units) along x and z, downhill positive toward +axis
    push = (floor(3 * sx / 8), 0, floor(3 * sz / 8))          # arithmetic shift: -1 stays -1
    valley crease: if the slope 76 units to the +x side points -x and 76 to the -x side points +x, push.x = 0
    (same along z); added on every grounded blown turn, walkable quarter or not; no cap of its own
friction, only if the quarter under the person (before the move) is walkable:
    d = 28 on plain land, 72 on any shore or sea shape (profile +0x14 / +0x16; the same for every person profile)
    each horizontal axis: |v| < d -> 0, else v -= sign(v) * d             # snaps to 0, never flips the sign
caps: 192 per horizontal axis, 512 vertical (profile +0x8 / +0xA)
move by (vx, vy, vz); heading = the direction moved; building collision; settle check at the new position;
height = max(height, ground)
```
So on a walkable quarter a sliding person keeps accelerating only where 3/8 of the height drop beats the friction
(a drop of 78 or more per cell on land, 195 on shore or sea); elsewhere it stops. On an unwalkable (steep) quarter
there is no friction, so it slides on down. Measured: a brave landing on land at -170 slid -142, -140, -138... (28
of friction against about 26 of slope) until it settled.

## Idle behaviour [exe]
A person's per-turn state dispatch (`unit_processing_class_1_person`, table at 0x4D3D18, keyed by `+0x2C − 1`,
decoded in full: 44 entries, state N's handler at row N−1) was read end to end for the states below.

Auto-housing (traced 2026-12-04): a human tribe's idle brave never looks for a house. Each hut with room pulls in,
every 16 turns, one brave of its tribe standing idle (more than 16 turns) in the 3 × 3 cells just outside its door;
only computer tribes' idle people search for a house (16 cells, after 256 idle turns). Pseudocode under "Building
construction and wear", after the per-person idle helper.

### The idle hand-off: state 1, then state 10
State 1 is **not** the persistent idle state (correcting the earlier unconfirmed guess). Its handler (0x4D3386)
only counts down `+0x70`; on expiry (or global flag byte 0x89D17C bit 0x2 forcing it early, not traced) it reads
the person's type (`+0x2B`) into a 9-row table at 0x5A7064 (byte 0) for the next state:

| Type | wild | brave..shaman (types 2-7) | angel |
|---|---|---|---|
| Next state | **8** | **10** | 28 (not traced) |

Every ordinary tribe person lands in **state 10**, which is a one-line forward to `order_execute` (0x432590,
"Command groups"): if the person's command group resolves to nothing at all, `order_execute` does only minor
facing/cell housekeeping and returns "no change" - **the person does nothing observable, forever, until
something external assigns it a group**. No wandering and no autonomous order-taking (wood-gathering included)
was found in this path. State 10 completing a group's order returns to state 1, forming a short 1 ⇄ 10 cycle.

**Corrected a later session - this was only checking state 10's own per-turn body, not the fallback `order_advance`
(0x4366B0) itself runs once a unit's own order queue is empty**: that fallback calls two functions, both now
traced (previously just "neither traced" placeholders in "Command groups"):
```text
0x43D0E0, fn(unit) -> bool: reads the unit's own remembered TARGET CELL (`+0x83`, setter not found this session);
  if none, no-op. Else resolves whichever unit currently occupies that cell (via the map-cell's own unit-list head
  and the global id table 0x890390) and requires it be the SAME TRIBE as this unit (any class, not person-only);
  on a match, auto-issues either:
    kind 8 "enter building" (target the occupant's own `+0x24` id) IF that occupant is itself in person/building
      state 2 AND the cell's own flags byte+1 bit 0x2 is set (a "this is a structure cell" marker, the same bit
      family the preach-order handler's own door-point lookup reads)
    kind 6 "go near X" (target the occupant's own position) otherwise
  gated by a per-kind eligibility table (0x5A7DC4/0x5A7DCD, two more fields of the already-documented 22-byte
  kind-flags record at 0x5A7DC0); either way the remembered cell (`+0x83`) is cleared once this runs, hit or miss.
  **This reads exactly as "if you remember a spot with one of your own tribe's buildings/units on it and have
  nothing else to do, go rejoin it - enter it if it's a ready building, otherwise just walk over and stand near
  it"** - a strong match for the in-game behaviour of an idle follower walking itself into a nearby hut. Not a
  general "search for the nearest house" though: it only ever acts on this ONE remembered cell, never searches.

  **`+0x83`'s writer(s), traced a later session, chasing the user's own follow-up question**: it turns out to be a
  heavily overloaded word, reused for at least four unrelated purposes across the exe (per-state/per-function
  scratch is clearly a common idiom here) - only one of which is the "remembered cell" `0x43D0E0` reads:
  ```text
  group_assign (0x436D00), the ONLY confirmed writer of the "remembered cell" meaning: on a SECONDARY-slot
    assignment, unconditionally ZEROES `+0x83`; on a PRIMARY-slot assignment (`slot=-1`, confirmed exclusive to
    the 5 self-issued autonomous scanners - "Command groups"), UNLESS a flag (`unit+0x17` bit 0x2, setter not
    found) is set, STAMPS `+0x83` with the unit's own CURRENT CELL at that exact moment (packed from `+0x3D`/
    `+0x3F`, the same `>>8 & 0xFE` idiom used for cell coordinates everywhere else in this codebase). So the
    field is not "my assigned home" at all - it's **"where I was standing the moment my last autonomous order
    began"**, and `0x43D0E0` then reads as "once that autonomous task is done and you're otherwise idle, drift
    back toward wherever you started it from" - which, if a unit happened to be standing right by (or about to
    re-enter) its home hut when an auto-attack/auto-scan function grabbed it, looks exactly like "idle unit walks
    itself back into the nearest hut".
  unit_processing_class_1_person (~0x4D3719-0x4D3775), gated to AI-CONTROLLED TRIBES ONLY (reads the person's own
    tribe's controller-type byte, `tribe_struct+0xC1F == 1`, the same byte "Preacher conversion" already uses for
    its own AI-only gates) - runs every turn regardless of the person's own state: INCREMENTS `+0x83` as a plain
    counter, and once it exceeds `(unit+0x24 & 0xFF) + 0x400` (roughly 1024-1279 turns, 85-107 s) resets it to 0
    and calls a new function, `0x4D9B50` (exempts shamans, type 7, outright). **This is a second, independent,
    more direct autonomous work-assignment mechanism**: it walks a GLOBAL linked list of class-9 objects (not yet
    identified by name - plausibly worship/work-site markers, one of the few remaining uncatalogued object
    classes), filters to the unit's own tribe, and for the first one whose own building-type-indexed capacity
    field (a new field in the canonical building-type table, `+0x14`, halved twice before use) exceeds its current
    occupant count (`+0x9A`, the SAME occupancy field "Training buildings" already documents) - **self-issues the
    unit a kind-6 "go near X" order targeting that work site** (via `0x43B3C0`, the kind-6 "give an order" helper
    itself traced earlier this session). This is a MUCH more direct match for "an idle unit periodically looks for
    a workplace with room and walks itself there" than the remembered-cell theory above, but it is exclusively an
    AI-tribe mechanism - for a human-controlled tribe, this whole block never runs, so `+0x83` stays available for
    `group_assign`'s own "remembered cell" meaning instead. **So there are two distinct, non-overlapping causes for
    "idle unit autonomously heads to a building"**, selected by which tribe's controller type the unit belongs to:
    `0x43D0E0`/`group_assign` for human-controlled tribes (passive, only returns to a spot it was already at),
    `0x4D9B50` for AI-controlled ones (active, periodically searches for free capacity and relocates there) - worth
    confirming live which one the user is actually observing (their own tribe vs. an AI one).
  Angel of Death's own state-28 handler (`0x4DB980`, already documented) separately writes literal constants
    (0x1F4/500, 0x258/600) into `+0x83` as its own countdown scratch - unrelated to either mechanism above, just
    the same offset reused by a totally different state.
  The gather-wood state handler (`0x495D70`, "Chopping") takes `&unit+0x83` as a transient 2-byte scratch buffer
    for an internal helper call, never persisting a meaningful value there across turns - also unrelated.
  A handful of other sites (`0x4DAB60`, `0x4DDB30`, `0x4E5FD0`, `0x4E66E0`) read/write `+0x83` too and were not
    chased this session; `find_formation_for_unit`'s own read of a SIGNED BYTE at `+0x83` is a different struct
    entirely (a formation CONTROLLER, class 10, not a person) and is unrelated by construction.
  ```
  So: no, this is not "go fetch wood to grow a building" in the sense of a dedicated wood-gathering AI - the
  gather-wood state itself (`0x495D70`) still has no autonomous caller found anywhere. It's either "drift back to
  wherever you were last doing something" (human tribes) or "periodically relocate to any work site with spare
  capacity" (AI tribes) - neither one specifically about wood, though both would visibly look like "idle unit
  walks into a nearby hut".

  **A candidate explanation for the
  user-observed "idle units tend to form small circles together"**: this fallback's kind-6 branch is the ordinary
  move-family order used all over the exe, and "Formations" above documents several move-ish kinds joining a
  shared formation controller (`add_unit_to_formation`) via a per-kind "wants formation" table bit - if kind 6 is
  one of them, several idle units all autonomously walking toward the same reference point via this fallback would
  naturally cluster at fixed slot offsets around a shared controller, which would look exactly like a loose circle.
  **Not confirmed**: an attempted direct read of kind 6's own "wants formation" bit this session did not reproduce
  the already-documented SET/CLEAR pattern for the kinds that session DID verify (3/4/7/9/20/22 SET, 8/19/21
  CLEAR) even for those same kinds, so the read was against either the wrong address/field or a different
  table-access instruction than the one `0x432DF0` (the actual bit-copy site, itself only partially re-read this
  session) really uses - left as an open hypothesis, not a finding, until that's resolved properly.
0x43D2F0, fn(unit) -> bool: a SEPARATE fallback, reads a different remembered REFERENCE OBJECT (`+0xA1`); if it
  resolves to a live unit of CLASS 4 (**vehicle**, not building - "docs/unit_types" class list) of an
  eligible per-type-table-gated type, same or compatible tribe, with room (0x465750) and not already
  boarded/claimed (0x5178D0) and within reach (0x4503F0 <= 0x3000 units), auto-issues kind 0x16 (the "attack,
  doing half" kind, same handler, 0x435160, already catalogued for ordinary combat) targeting it. Despite sharing
  a handler with combat, the actual precondition chain here (class-4/vehicle, room, reachability) reads as
  "return to / board your remembered vehicle", not combat - worth a second look at 0x435160 itself to see whether
  it is generic "approach and interact with a referenced unit" rather than attack-specific, since this call site
  doesn't fit "attack" at all.
```

**The idle-dispatch cycle, confirmed (user-requested summary) [exe]**: when a unit's own group (primary or
secondary) finishes and `order_advance` finds every secondary slot empty, it does NOT just leave the unit idle -
it runs the save/dispatch/return cycle traced above:
```text
save:     whenever a PRIMARY (autonomous) order is newly assigned, group_assign stamps the unit's CURRENT cell
            into +0x83 (its "last known spot") - unless unit+0x17 bit 0x2 suppresses it
dispatch: the autonomous order runs (see the action list below)
return:   once nothing else is queued, order_advance's own fallbacks re-read +0x83 (or +0xA1 for a vehicle) and
            issue a fresh secondary-slot-0 order back to that remembered spot - entering it if it resolves to a
            same-tribe BUILDING in state 2, otherwise just walking over and standing beside whatever is there
clear:    the remembered field is zeroed the moment this fallback runs, whether or not anything was found
```
This is confirmed code, not a guess - but it's exclusively the HUMAN-tribe path (`0x43D0E0`/`0x43D2F0`); AI tribes
instead get the more deliberate, periodic `0x4D9B50` work-site search (also landing in secondary slot 0, also
clearing/reusing the same `+0x83` field) - see above.

**Known actions that can occupy PRIMARY and so trigger this save/return cycle (not exhaustive - todo: keep
extending as more are traced)**:
| Issuer | Kind issued | What it does |
|---|---|---|
| `preacher_auto_scan` (0x51E7B0), preacher only | 0x15 (21) attack, or 0x20 (32) building-visit | "Preacher conversion" |
| per-type auto-attack scanner inside `0x4F0460` | 0x15 (21) attack | ordinary auto-attack, not preacher-specific |
| firewarrior ranged auto-attack, near `0x51E9A0` | 0x15 (21) attack | ranged variant of the above |
| `0x40BD20`, trigger not pinned down this session | 0x13 (19) attack | self-issue condition not traced |
| `0x520480`, trigger not pinned down this session | not captured this session | gated on `unit+0xA7 == 0` ("no cached order kind yet") |
Followed, once idle, by the return-cycle fallbacks themselves (landing in SECONDARY, not primary, but still
autonomously dispatched): `0x43D0E0` → kind 8 (enter building) or kind 6 (go near X); `0x43D2F0` → kind 0x16
(return to/board a vehicle); `0x4D9B50` (AI tribes only) → kind 6 via `0x43B3C0` (go to a work site with room).
Only one other non-player, non-combat source of an autonomous command-group assignment was found: a training
building's own per-turn code (0x405B80, "Training buildings") gives a handful of its occupants a kind-3 "go to a
position" order from a per-building-type zone table - read so far as occupant/queue positioning (a training or
worship spot), not a wood-fetch assignment; its own "doing it" handler (kind 4, 0x433800) is not yet read, so
this is inferred, not proven. No caller of the gather-wood state (0x495D70, "Chopping") was found outside the
player's own `Order::FetchWood`/`CutTree`-equivalent command path.

**Where an idle follower goes [exe]**: `order_execute`'s OTHER fallback - reached only when a unit has no group
at all, not even a stale one, the generic "settle and go idle" path - calls `0x4E32A0`, which returns the
person's **next state**, not a pose (correcting an earlier draft that read it as an idle pose id): state 41 (0x29,
"forced eviction") for one specific condition (the unit's tribe matches the player tribe byte `0x89C6F0`, under a
couple of other global flag bits, not chased), and otherwise the person-type table's `+5` field (`0x5A7065`, a
sibling of `+4` next-state and `+7` fidget odds in the same 50-byte record): **17 for every type from brave to
shaman**, 8 for a wildman. State 17 waits until the person is back on its remembered spot (`+0x4F`), then hands
off to state 19, the standing loop that holds the bored poses ("Bored poses", below). The pose is not a per-type
table entry here: it is picked by type inside state 19.

### Idle-fidget animations: confirmed for wildmen, not (yet) for followers
Wildmen (type 1) alone reach **state 8** (0x4D60D0) from state 1. Every turn it runs its own LCG (seed 0x89BC72,
the same `x*0x9E3D+0x24DF; ror 13` shape as the shared 0x89D178 generator) for a ~1-in-256 chance of an ambient
sound; every 4 turns it ticks two sub-timers (`+0x7B`/`+0x7C`); every 16 turns, once either hits 0, it looks for
a nearby tree or plant (0x4D48E0, only while `+0x7B` is 0) and on success enters **state 5** (0x4D6970). For a
wildman, state 5 is the walk to the tree and state 15 the eating; the 0x5A7067 byte is not an animation picker
but the tree-search cooldown state 5 re-arms on arrival - corrected, see "Wildmen" "Eating at a tree". On failure
to find one it instead tries a second search (0x4D4A00, only while `+0x7C` is 0) and may enter state 6 - now
fully traced, see "Wildmen".

Whether an ordinary follower (brave, warrior, ...) ever reaches state 5 on its own was **not confirmed**: no
write of state 5 was found inside `order_execute` or its kind-3/kind-6 handlers, only inside the preach-order
handler (0x43C7A0, setting the *target's* state, already flagged as probably unrelated to conversion) and about
seven other call sites across the exe that were not read this session. So the fidget-picking mechanism itself is
real and precisely rhythm-gated, but as traced it is wildman-only. Followers have a separate mechanism of their
own, below.

### Bored poses: a follower standing idle (person state 19, sub-state 10) [exe]
State 19's body (`0x4D73E0`, also the landing recovery of "Tumbling and ground recovery") is the generic "stand on
my spot" loop. Its sub-state 5 is plain standing (Idle, or holding wood when `+0x78` > 0). Rolls use the shared
generator `0x89D178`; checks run on the unit's own `class_counter` (`+0x2E`), so each unit has its own phase.

```text
sub-state 5 (standing), every turn:
    if class_counter & 31 == 0:              # every 32 turns, 2.7 s
        if rnd() & 31 > 18:  sub = 6         # 13/32: a shuffle, a turn on the spot held 4-31 turns as
                                             #   sub-state 7 (below), then back to 5
        if rnd() & 63 > 60:  sub = 10        # 3/64: the bored pose; wins over the shuffle
sub-state 10 (bored pose), first turn:
    brave        -> object 0xA1 (anim 89, scratching)
    warrior      -> object 0xA2 (anim 91, push-ups, headband)   only if (+0x82 & 0xF0) <= 0x10
    firewarrior  -> object 0xA3 (anim 90, push-ups, firewarrior gear)  same gate
    other types  -> nothing, back to sub-state 5 next turn
    timer = (frames of anim 89) x (turns per frame of the object's draw class) + 1
each turn: timer -= 1; when it reaches 0, or the animation reaches its last frame -> Idle, sub-state 5
```

| | Value | Seconds |
|---|---|---|
| Check rhythm | every 32 turns | 2.7 s |
| Chance per check | 3/64 (4.7 %) | |
| Wait before the first pose | geometric: mean ~683 turns, median ~470 | mean ~57 s, median ~39 s |
| Earliest possible | first check after settling | ~2.7 s |
| Pose length | one loop of the animation (brave/warrior 1 turn per frame, firewarrior 2) | ~1-2 s |

- No idle-time threshold: the chance does not grow with time spent idle, and a pose can repeat back to back.
- The timer always reads anim 89's frame count (a single global, `0x5A6ADC`), whatever the type; the animation's
  own last frame usually ends the pose first.
- The live trial in "Tumbling and ground recovery" saw sub-states 4→5→10→5→6→7 on a brave that had landed: the
  same loop, the 10 there being a scratch.
- **The spy never juggles** [exe]: the juggling (anim 92) has its own entry in the person object table, with the
  spy's outfit, but nothing in the exe ever selects it - no code sets that object, and no per-type action table
  holds it (re-checked 2026-11-27). A spy reaching sub-state 10 does nothing and is back to standing next turn.
  The `+0x82` gate on the warrior/firewarrior pose is not understood (`+0x80..0x82` is the remembered
  spot plus a facing nibble).

The shuffle (sub-states 6 and 7, 0x4D79D5) takes no step: it is a turn on the spot.
```text
sub-state 6 (the turn after the roll), then straight on to 7:
    hold = 4 + rnd() % 28                                 # 4-31 turns
    heading goal = current heading + 768 if hold is odd, - 768 if even      # 135 degrees (2048 a full turn)
    with the snap flag (+0xC bit 0x200000): the person physics sets the heading to the goal in one turn
sub-state 7: hold -= 1 each turn; at 0: back to standing (sub-state 5), steer goal = its own spot
```
- Speed stays 0: it was zeroed when the person reached its spot (sub-state 3 puts it exactly on the spot) and
  neither sub-state sets it, so the person physics only turns it. The new facing stays: the goal at the end is the
  spot it already stands on, so there is no turn back, and the facing drifts by ±135° from shuffle to shuffle.
- The pose does not change (standing, or holding wood): on screen, a person turning round, standing a while.
- The sign comes from the hold's parity, so both draws are the one lockstep roll.

### Worshipping the shaman (person state 19, sub-state 9) [exe]
Followers standing idle near their shaman kneel and pray to her. It is a sub-state of the standing loop
(`0x4D73E0`, "Bored poses"), so any order ends it like any idle moment. The shaman recruits; her own state does
not matter.
```text
recruit (0x4E0270(person, cap)), does nothing unless the person is a shaman (type 7) and her
        class_counter & 7 == 0 (every 8 turns, her own phase):
    the 3 x 3 cells around her cell, her own included (whole cells of the map grid, not a distance)
    every person of her tribe there, not herself, in state 19 at sub-state 5 (standing), 7 (holding a shuffle
        turn) or 8 (settling): sub-state 9, turned to face her; stop after `cap` recruits
    cap 1:   the per-person turn (0x4D333E) calls it for every person in every state, so a shaman walking,
             casting, fighting or praying still draws one more worshipper every 8 turns
    cap 200: her state 42 sub-state 5 (corrected 2026-12-08: state 42 is the imprisoned shaman; sub-state 5 is
             her 32 turns outside a removed prison, "Worship: totem re-arm..."): everyone eligible at once
worshipper, sub-state 9 (0x4D7BA6):
    first turn: prayer pose (person action 3: anim 8 for types 2-6), timer = 32, prayer cycle reset
    every turn: the prayer cycle (0x4D6B10): the arms go up and down once, then hold still 4-11 turns, again
    every 4 turns (own class_counter & 3 == 0): turn to face her
    timer out (32 turns): her tribe still has a shaman within 2360 units (4.6 cells) on both axes: timer = 32
                          else: back to standing (sub-state 5)
```
- Recruiting reach: the eight cells around hers and her own, so 0.5 to 2 cells away depending on where both stand
  in their cells; staying reach: 4.6 cells per axis, checked every 32 turns (2.7 s), the worshipper turning to
  follow her meanwhile.
- One worshipper per 8 turns (0.67 s) away from the reincarnation site: ten idle braves around her take about
  80 turns (6.7 s) to all kneel. Walking, working or carrying followers are not recruited.
- No type filter: every follower type (2-6) can be recruited, and so can a ghost (no ghost check). The wildman row
  of action 3 is empty, and wildmen are another tribe anyway.
- The hold between two arm cycles comes from a second generator (`0x89BC72`), not the lockstep one: cosmetic.

## Wildmen [exe]
A wildman (person type 1) cannot be given an order: state 1's per-type next-state table ("Idle behaviour") routes
only types 2-7 to state 10 (`order_execute`) - type 1 alone goes to state 8, and no wildman-reachable state ever
touches the command-group machinery. Wildmen are also always tribe `0xFF` (tribeless).

### Two deliberate destinations: a tree/plant first, the shore otherwise
**Correcting an earlier draft of this section, which wrongly called the destination "random, not a deliberate
resource target"** - re-reading both search functions in full, and the scenery-type flags table they key off,
directly from the exe shows both searches are deliberately targeted, not random:

From state 8, it first calls **0x4D48E0** - a ring search, radius 12 (per-type table 0x5A7069; the wildman row is
the byte 0x5A709B = 12, the same byte the shore search below reads, so both searches share one radius - an
earlier draft said 18, which is not what the exe holds), over
nearby cells' unit lists, matching the first **scenery (class 5) object whose type has bit 0 set** in a per-type
flags table at **0x5A79C4** (24 bytes/record, read directly from the exe):

| Scenery type (`pop3-rev/docs/unit_types`) | Bit 0 |
|---|---|
| 1-3 mass/special tree | set |
| 4-6 mass/special fruit tree | set |
| 7-8 plant 1/2 | set |
| 9 head, 0xA fire, 0xB wood pile, 0xC pillar, 0xD rock, 0xE portal, 0xF island, 0x10 bridge, 0x12/0x13 scenery | clear |

Only the 6 tree variants and 2 plant types are flagged; nothing else is, and a class-1 person is never matched by
this loop. On success the wildman alone (the tree's own state is untouched) stores the tree's id in `+0x72` and
enters **state 5**, the walk to the tree, then **state 15**, the eating beside it - see "Eating at a tree" below.

Only if no tree/plant is found within 12 cells does state 8 fall back to **0x4D4A00** - a second, separate ring
search, fixed radius 12 cells (scalar byte 0x5A709B), that **rejects** any candidate cell whose coastal-shape
class (table 0x5AA328, 14 bytes/record - the SAME table `is_land_at`/0x44F980 uses for a cell's coast shape,
"Parking and the shore") lacks bits 0x3C (straight-coast/corner/bay/opposite-corners), rejects the
opposite-corners class alone, and requires a parallel sanity table (0x5AA32C, confirmed 1 for shapes 2-13, 0 for
0/1/14/15) to be nonzero, plus a walkability/occupancy flag. **Net effect, confirmed from the raw exe tables:
only straight-coast/corner/bay SHORE cells are ever returned - pure inland and pure open-sea cells are explicitly
rejected.** This is the "drinking" destination: the wildman writes it to `+0x4F` and enters **state 6**
(0x4D342A):
```text
state 6, every turn:
  0x4D66E0 ("notice something nearby", unrelated to the tree/shore search above): pick one random cell at a
    -2/0/+2-per-axis offset, scan its unit list
    scenery class 5 type 9 ("head", docs/unit_types - not a tree) or vehicle class 4 type 3 (identity
      unconfirmed) → accept at once
    a person of a DIFFERENT tribe → accept with 18.75% (24/128) chance; a same-tribe person is always skipped
    on accept: both units' state → 0x22 (34, untraced - the natural next trace), cross-linked via +0x72
      (same reciprocal shape as state 5's binding); state 6 itself does not change this turn
  otherwise, decrement +0x70; while time remains:
    the destination +0x4F is re-checked against the SAME coastal-shape-class test as the 0x4D4A00 search itself
      (0x405050 + table 0x5AA328 bits 0x3C) - not generic walkability: if the cell ever stops being shore-shaped,
      that is treated as "done", same as a timeout, not "keep walking toward now-invalid terrain"
    not yet arrived (0x432DA0, within 56 units both axes) → keep walking there (generic movement system)
    arrived → reroll +0x7C (0x4D4870) → state 16 (below)
    invalid terrain, or +0x70 runs out → give up, fall back to the per-type default next state (0x5A7064
      byte 0) → state 8 for wildmen
```
**State 16** (0x4D6E40, the "at the shore" idle): while its own `+0x70` runs, cycles a sub-state in [8..19] every
few turns through **0x4D4040** - read in full and confirmed to be a generic "set the unit's secondary attached
prop" routine (called from ~80 unrelated combat/order/construction sites exe-wide), **not** an animation-id
table as an earlier draft assumed - toggling between two near-identical descriptor records (table 0x5A6858
entries 3/4, object ids 32/24) by comparing `+0x33` to `ds:0x5A6864`; no terrain/scenery read happens in this
specific toggle. State 16 also rolls its own ~50% per-turn ambient-sound chance (the same 0x89BC72 LCG seed as
state 8); on timeout, the same per-type fallback closes the loop back to **state 8**.

### Eating at a tree: walk (state 5), then eat (state 15) [exe, measured]
A person state handler returns the next state (0 = stay). The tree stop is two states, not one:
```text
state 5 (walk to the tree), entry: +0x72 = the tree, +0x70 = 128
  every turn: 0x4D66E0 "notice something nearby" (as in state 6) may take over first
  tree gone → per-type default (wildman: state 8)
  +0x70 -= 1; reaches 0 → per-type default (gave up walking after 128 turns, 10.7 s)
  every 8th turn: walk toward the tree
  within 120 units of the tree on both axes →
    tree-search cooldown +0x7B = 32 + rand(32)   (from the per-type byte 0x5A7067 = 64, halved; state 8 ticks it
                                                  down every 4 turns, so 128-252 turns before the next tree search)
    → state 15
state 15 (eat beside the tree), entry: +0x70 = 50 + rand(50), animation counter reset, faces the tree (0x4A79F0)
  every turn: no sound attached to the wildman → play 0x03 (eat) or 0xBE (wildman eat), 50/50
  tree gone → look in the wildman's own cell for a person of another type with +0x78 set:
    found → state 34 ("noticing") with it; none → the timer ends now
  +0x70 -= 1; reaches 0 (or unit flags 0x2004) → per-type default (wildman: state 8)
```
So a meal lasts 50-99 turns (4.2-8.3 s), with the eat sound restarted each time the previous one ends: one sound
at a time, back to back, not every N turns.

**Measured live, level 17, 2500 turns** (`pop3-rev/scripts/watch_wildman_states.py`): 285 state 5 → 15
transitions, every one still pointing at its tree (scenery types 1-3); state 15 then went to 8 (275) or to 34
(15, noticed something). Time in state 15: median 73 turns, max 99; in state 5: median 56, max 128. No person
other than a wildman was seen in state 15.

The full cycle observed in play is **1 → 8 → (5 → 15, or 6 → 16) → 8 → ...**: an idle tick that checks for a
tree/plant first and only wanders to the shore when none is near. **Confirmed in play
[observed]: it is always fruit-eating at the tree/plant stop and always drinking at state 16 (the
shore stop), never the other way round or ambiguous** - the animation is not a separate choice at all, it falls
out of which search succeeded: state 15 only ever follows a walk to a tree/plant, so whatever it plays IS the eat
animation; state 16 only ever triggers at the shore, so whatever it plays IS the drink animation. What is still
not pinned to a specific line of code is the literal VSTART id each state resolves to for wildmen (already known
from sprite inspection: eat-fruit = 2, drink = 4) - `0x4D4040`'s own 3/4 toggle looks too generic/cosmetic to be
it (it is reused ~80 times elsewhere for unrelated props), so that specific animation-id lookup likely lives in
the main VSTART/VFRA system (the per-type `[action × 9 + type]` table at 0x5A6D50, "Fight") rather than this
`+0x33` "attached object" system - open, not confirmed either way.

### No hunger or thirst stat, but drowning at the shore is real and common
No field read by any wildman-reachable state (1, 5, 6, 8, 15, 16) is ever compared against a "starved"/"aged-out"
threshold, and none of them touch the health field `+0x6E` at all - **confirmed absent, not merely untraced**:
visiting a tree or the shore never consumes anything, it only picks where an idle animation plays.

**But a wildman parked at its shore spot (state 16) does genuinely, and fairly often, drown** [observed] - this
is not a special wildman mechanic, it falls out of two mismatched granularities. The shore SEARCH (`0x4D4A00`)
only checks the coarse, per-CELL coastal shape; the generic drowning check (`0x4EEFF0`, "Drowning") re-tests the
FINE, per-pixel shape at the unit's *exact* position every single turn, with no bias toward the dry side -
and a "shore-shaped" cell is by construction part land, part sea at that fine grain. A wildman idling there is
effectively re-rolling whether its exact spot counts as water every turn, with no timer and no special-casing by
type. Besides that, a wildman's health drops the same way anyone else's does: melee (`melee_hit`/0x4A39C0) or an
area-damage spell (0x514579/0x514732, health-gated, no type check) - both call the shared "dies" function
(0x4F3190, 4 call sites in the whole exe). Wildmen remain **harder to reach via ordinary combat**: the
auto-attack melee scan's target-eligibility check (inside 0x51EAB0) explicitly treats a candidate as not-an-enemy
whenever either side's tribe is `0xFF` - since a wildman always is, **no ordinary unit ever auto-initiates combat
against one**; only an explicit player attack order, an untargeted area spell, or drowning at the shore can hurt
it. Whether an explicit attack order itself also respects that tribe filter was not confirmed this session (live
check below).

**Whatever kills it, a wildman's death always looks different from everyone else's** - see "Death and the
spirit rise": it unconditionally gets the long, spinning, straight-up "climbing" spirit variant (reusing the
already-documented "flung in the air" tumble sprite), never the brief calm rising-ghost pose followers normally
get. Death anim 47 ("falling down a slope", TODO.md) is the shared combat-DYING animation group with warrior/
preacher (the fall itself, before the spirit rises) - the spirit-rise AFTER that is where the wildman-specific
difference actually is.

### Population: fixed per level, no respawn (corrected: see "Wildman respawn and hut-growth wood")
The only code found that creates a wildman is **`effect_place_wild_man`** (0x514330): scatters up to
`LSME_WILDS_PER_SHOT` (exe default 5) wildmen in a circle around a point, via `alloc_unit(class 1, type 1,
tribe 0xFF, pos)` - confirmed the only hardcoded class-1/type-1 allocation among all 188 `alloc_unit` call sites
in the exe (register-passed sites were not individually re-derived, so this is strong but not airtight). Its only
caller is a level/scenario placement-marker dispatch (`init_unit_type_7`, alongside `place_shaman` and
`clear_unit`, paired with the identical "scatter trees" constant family) - a one-shot map-population tool, not a
spell or a per-turn routine. **No periodic or per-turn creator was found anywhere**: a level's wildman population
can only shrink (Convert, Hypnotism's temporary flip, or death), never regrow on its own.

### Wildman respawn and hut-growth wood [exe, measured]
Traced 2026-12-08.

**Wildmen can respawn, from any non-shaman death, but only in a nearly empty world.** When the spirit of any dead
person other than a shaman (any tribe, wildmen included) ends (spirit sub-state 5, about 467 turns after death), a
wildman (tribe 0xFF) is created when
```text
wildmen now + sum over active tribes of their people  <  wildmen at level load + 6 per active tribe
(never in the tutorial)
```
at a random spot: a random start cell and direction, up to 4 directions × 128 steps of 2 cells, the first fully
walkable land cell with no building (else the spirit's own spot). Shipped levels sit far above the cap (level 16 at
turn 3712: 34 wildmen + 134 people against 104 + 24), so it does not fire in normal play. Measured on level 16 with
the load count poked to 500: new wildmen kept appearing over 860 turns while the AI fights killed people; at the
real cap the count only fell.

**Hut growth and repair wood.** A growing hut's own occupants bring the wood: in the last quarter of growth
(checked every 128 turns) one occupant is sent to chop at a tree near the hut and bring it back; when the next size
is created every occupant is given the new site's work order, and idle braves nearby may join. Repair dispatches
nobody: idle braves (idle 256+ turns) join a damaged building's plan within 16 cells (human tribe) or 48
(computer).

Also settled: level header flag 0x20 has no reader in the exe; nothing creates message kind 7 ("return zoom" is the
icon's own right-click flag on battle alerts, which jumps back to the view saved at creation).

Open: state 0x22 (what "noticing" a matched head/vehicle/enemy actually produces); the identity of vehicle
type 3's accept list; which exact sub-state(8..19)/toggle in state 16 (or a different, not-yet-found
animation system) actually selects the eat-fruit(2)/drink(4) VSTART ids; whether an explicit attack order on a
wildman is accepted in the original (live check: `livemem.py` watch a wildman's `+0x6E` health and `+0x2C` state
while (a) parking an idle enemy nearby for a long time - health should never move - and (b) issuing an explicit
attack order at it); whether wildman creation can ever be re-triggered mid-level rather than only at load (live
check: watch the unit pool's wildman count, `+0x2A==1 && +0x2B==1` over the pool, across a long
session); live confirmation of the tree/shore targeting itself (watch a wildman's `+0x72` reference-unit field on
entering state 5 and read the pointed object's class/type live; watch `+0x4F`'s terrain coast-shape byte on
entering state 6).

## Combat [exe]
- Internal controller units (class 10):

| Type | Role |
|---|---|
| 10/8, 10/9 | fight, pre-fight ("Starting a melee", "Pre-fight (per turn 0x518630...)") |
| 10/1, 10/6 | formations (`process_formation_unit`, `add_unit_to_formation`) |
| 10/0xA | order kind 11's own "melee ring" companion object (`0x519F10`, person sub-state `+0xa9` 0-3: fresh/walking to slot/holding slot/performing a move) - confirmed this is a THIRD combat-adjacent controller, distinct from fight (10/8) and pre-fight (10/9); supersedes the earlier "guard control" guess, not yet reconciled with it |
| guard_control_units (0x890360) | **Started this session, chasing "guard between markers"**: a genuinely Ghidra-named global list (`backup/backup.xml`, `SYMBOL ADDRESS="00890360" NAME="guard_control_units"`), walked by the main turn loop right after `fight_units`/`pre_fight_units` (same cluster, ~0x4EC7F0-0x4ED340) via a per-CLASS dispatch (byte table `0x4ECA80`, jump table `0x4ECA6C`): class 2 (building) → the ordinary building per-turn function (`unit_processing_class_2_bldg`/0x403280, already documented); classes 3/4/5/6/9 → no-op (skipped); class 7 (effect) → `0x478EE0` (unread); class 8 (shot) → `0x4BBF30` (unread); class 10 (controller) → `unit_processing_class_10_internal_2`/0x5028B0 (Ghidra's own name). **That class-10 handler dispatches by controller TYPE 6 vs. not-6** - i.e. it reads as acting on FORMATION controllers specifically (type 6 is the already-documented formation type, "Formations"), calling `0x51EAB0` (type 6) or `0x51F470` (otherwise), both unread - NOT a dedicated "guard post" controller type of its own. So `guard_control_units` looks like a mixed bag of objects needing a periodic "still being guarded/watched" re-check (buildings, effects, shots, and formation controllers) rather than a single dedicated guard-coordinator object. **Resolved, a later session: this list is NOT the movement/patrol mechanism at all.** The actual "patrol/guard between markers" movement is `0x4BA9B0` (see its own `functions.tsv` row and "Command groups" above) - the confirmed "patrol points, up to 8" implementation (shortcuts.md), which fills multiple secondary command-group slots with kind-6/kind-0xB waypoints that `order_advance`'s existing round-robin logic then cycles through. `guard_control_units`/`0x51EAB0`/`0x51F470` is a SEPARATE, parallel concern - periodically checking for a nearby enemy to react to while guarding/patrolling - not yet traced to completion (still open: `0x51EAB0`/`0x51F470`'s own bodies past the enemy-scan preamble, and what inserts an object into this list). **The AI script's own `GUARD_AT_MARKER`/`SET_MARKER_ENTRY` opcodes' exact call path is now confirmed, a later session**: they enqueue their own task-24 instance directly, not `0x4BA9B0` and not this list - see "PopScript's marker/guard commands, confirmed as task 24" below. **The patrol-point mechanism itself is now fully traced and written up address-free in `docs/specs/units.md` ("Patrol orders") - see `0x4BA9B0`'s own `functions.tsv` row for the full exe-level trace this was built from.** |
| 10/4, 10/0xC | spirit-rise controller (type 0xC created by the universal death handler, `0x4D5CF0`/person state 3, for ANY death, not preacher-specific - corrects this row's previous "from the preachee's own state 3... Preacher conversion" framing, see that section); type 4's own creation site not found |
| 10/0x13 | building-sinking stand-in, created by the foundation check's flooding destroy path ("Building sinking (flooded destruction)") |

- **Preacher conversion (person state 23) creates no class-10 controller at all** - unlike every row above, it is
  pure person-state bookkeeping on the candidate and striker themselves, see "Preacher conversion".

- Per person type, the constants hold `LIFE_`, `FIGHT_DAMAGE_`, `CONV_`, `SW_BLAST_DAMAGE_` and the tower detection
  radius (see "Constant table").
- A melee is two controllers in sequence. A **pre-fight** (10/9) pairs one attacker with one target: the attacker
  runs up, kicks the target away without damage, runs up again, then the pre-fight turns into a **fight** (10/8).
  A fight holds up to 6 people in a ring and is where all the health is lost. People in a pre-fight are in person
  state 29 (0x1D), in a fight in state 25 (0x19); both link to their controller by `+0x9D`.
- Firewarriors (type 6, person-type flag `+0x30` bit 0x40) never join an existing fight, and their own attack
  order uses its own approach sub-states (10, 11) instead of 2, 3 (0x51BC2E), presumably to throw fire from a
  distance (not traced). But a firewarrior attacked by someone else goes through the pre-fight and fights in melee
  like anyone, at half speed (its draw class plays 2 turns per frame: 14-turn moves and hits) [measured].

### Auto-attack: people who see an enemy (0x4D4690) [exe]
Every person runs this check in its per-turn update; it decides who starts an attack on its own.
```text
rhythm: when class_counter & mask == 0 (person table +0x2F: 3 → every 4 turns; preacher 1 → every 2)
skipped: busy (0x4D44E0: in a vehicle or building unless a firewarrior, a state with flag 0x40 in 0x5A6F79,
  i.e. 2, 3, 5, 6, 9, 11, 14-16, 20, 22-29 (fight 25, pre-fight 29, panic/scorched-by-a-blast 26 - see "Panic"
  above), 31, 36-42, 44; and some orders)
radius in cells (0x51FF60): resolves the person's active command group first (below, "Command groups"); when
  there is none, or its flag byte +0x1 bit 0x20 is set, falls through to the "no order" row
  no order being carried out (state not 10), or no active group, or group flag 0x20 set: person table +0x18
  carrying out an order (state 10): per order kind, byte +3 of its 22-byte record in table 0x5A7DC0 (stride 22,
    corrects an earlier "stride 11" here - confirmed from 0x51FF60's own index arithmetic):
    0 or 4 → no scan at all: kinds 0-5, 7-21 odd, 23, 25-31 odd, 33, 35, 37, 39 and up (4 is not handled)
    2 → +0x19: kinds 6-20 even, 24-30 even, 38
    1 → +0x18: kinds 22, 32, 34, 36
  firewarrior: the same, × ALT_BAND_<b>_SUPER_INCR % by height, + 4 in a drum tower, then made odd
by type: preacher → its own scan (0x51E7B0, conversion); firewarrior → its own scan when reloaded (0x51E9A0);
  shaman → 0x51E7B0 only during some orders; everyone else → the melee scan below
melee scan (0x51E5E0): r = radius rounded down to even; the square of (r + 1) × (r + 1) cells centred on its
  cell, row by row from a corner (0x51EAB0); the first match wins, not the nearest:
    an enemy person (not allied, alive, visible: not invisible +0x10 bit 0x1000, not inside anything, not
      already in a fight other than a pre-fight, not in state 23, not of an excluded state) → 2
    in a state with flag 0x8 (1, 13, 17-19, 21, 30, 57, 58) and outside, also: a fight controller to join → 1,
      an enemy building on a cell → 3
  a match → the person gives itself an order of kind 0x15 (attack around that cell, 0x438730), then the attack
  order runs as in "Starting a melee"
```

Order kinds come in pairs: an odd kind with a sprite (`hfx0-0.dat` index at record +6) and the even kind after it.
Our guess (not traced): the odd kind is going to the order's place, the even one doing it; the text below reads the
kinds that way. The sprites hint at some kinds, but they are not drawn over people: in the game, a person who
spots an enemy (kind 21) shows no icon [observed]; where the game shows them is open. Sprites: 1 and 21 123 (an
arrow over a figure), 3 131, 5 and 7 139/147 (helmets), 11 163 (a hand over a bowl),
13 171 (a book), 15 179 (a robed figure), 17 187 (logs), 19 195 (a house frame), 23, 37 and 41 211 (two swords),
31 243 "DISGUISE", 33 251 "PREACH", 35 115 (a helmet rim), 39 259 "PORTAL", 43 267 "IN". With the guess, a
person walking under an order never auto-attacks, a person doing most orders only checks its own cell, and the
second halves of the attack (22), disguise (32), preach (34) and kind 36 keep the full radius.

| Type | +0x18 (no order) | Melee square | +0x19 (some orders) |
|---|---|---|---|
| wild | 0 | never | 0 |
| brave | 5 | 5 × 5 cells (2 each side) | 1 (1 × 1: its own cell) |
| warrior | 5 | 5 × 5 cells | 1 |
| preacher | 3 | (conversion scan) | 1 |
| spy | 0 | never | 0 |
| firewarrior | 11 | (fire scan: 9.2-17.2 cells by height, see "Firewarrior fire") | 5 |
| shaman | 3 | (only during some orders) | 1 |
| angel of death | 7 | 7 × 7 cells (3 each side) | 7 |

- Not named constants: `constant.dat` cannot change them. The `<TYPE>_DT_RADIUS` constants (person table +0x22)
  are read only by drum-tower code (0x40B450, 0x40BD20 - see "Watchtower sentry scan and alarm" below), not by
  this scan.
- A preacher attacker only targets preachers and shamans (0x51EC80), angels of death are never targeted by the
  melee scan, and spies and wildmen never scan.

### Order kinds and player commands [exe]
`process_tribe_cmd` (0x43E8E0, "Commands") is **not** the move/attack order path (correcting the earlier
assumption in "Open questions"): its ~76 cases are cheats, debug toggles and engine/multiplayer options (reseed
the shared RNG, give mana, pull a person out of a building, toggle screen/speed settings, ring a tribe's
buildings with an "alarm" order); only that last case touches the order-group machinery at all. The real
"give one unit an order" entry points are eight small, separate routines at 0x43B180-0x43BB54, each hard-coding
one kind and building its target from its own arguments, then releasing the unit's old groups and assigning the
new one into its *secondary* slot (`+0x8B[+0xA6]`, not the primary `+0x9B`):

| Kind | Helper | Target built from | Handler |
|---|---|---|---|
| 8 (enter building) | 0x43B180 | building id | 0x434610 `go_into_building` |
| 3 (move) | 0x43B2A0 | a packed position | 0x4336C0 |
| 6 | 0x43B3C0 | unit/building id + own cell; gated by a per-type capability table (0x5A7E48) | 0x495520 |
| 0x13/19 (attack, generic) | 0x43B540 | a unit id | 0x51A2A0 "Starting a melee" |
| 0x1C/28 | 0x43B670 | a unit id | 0x51FCE0 - CORRECTS the previous draft's "inline in order_execute": kind 28's own dispatch-table trampoline is a real out-of-line call, not traced further this session |
| 0x11/17 | 0x43B790 | a cell rounded to a corner grid | 0x43A4D0 (shared with 30, 31) |
| 0xF/15 | 0x43B8E0 | a door/throw point (0x404420) | 0x439D30 |
| 0x16/22 (attack, "doing" half) | 0x43BA10 | a unit id + own cell | 0x435160 |

Kind 3 is the only one of these confirmed to be a plain "move to a point". Kinds 19 and 21 both reach the
attack-order handler but are not a go/do pair of each other: **kind 19** is this generic, externally-issued
attack order (its ~9 confirmed callers are all spell-effect code; the literal UI attack-click call site was not
located); **kind 21** is issued only by the auto-attack scan's own self-order, never by anything else. Kind 22
(above) is confirmed as 21's "doing" half, keeping the full auto-attack radius once an attack is under way. The
~25-call-site kind-3 helper (0x43B2A0) is by far the most used of the eight, mostly from spell-effect code - the
player's own ground-click and attack-click call sites were not located in this pass either; map them with a live
breakpoint on 0x43B2A0/0x43B540 if needed.

**A whole separate subsystem was traced this session and then RULED OUT as a candidate for the click
dispatcher - a per-tribe "command queue":**
```text
0x8979D3  per-tribe queue header, stride 0x5E2 (1506) bytes: +0x0 write-cursor word, +0x4 "slot
            busy" word, +0x6 onward a 100-entry x 15-byte ring buffer
0x897997  per-tribe STAGING record, stride 0xF (15) bytes - the actual pending-command content,
            copied verbatim into the ring buffer when flushed
tribe+0xC1F   per-tribe controller-type byte (1 computer/AI, 2 human - see "Preacher conversion" for a
                third, independent confirmation of this reading)
0x89D18C  per-tribe "active THIS TURN" slot, stride 0xF (15) bytes - what process_tribe_cmd (above)
            actually reads at its own +0xC

inc_tribes_commands (0x43E320): flushes the LOCAL PLAYER's staging record into their own ring
  buffer (skip if already busy)
copy_tribe_commands_from_buffer (0x43E3C0): loops every tribe (stride 0xC65, bound by the active-
  tribe-count global 0x96EAC0 - re-read this session, confirmed a real loop, not a single fixed
  tribe as an earlier pass's wording implied), flushing whichever ones have tribe+0xC1F == 1
  (computer/AI - not a separate "ready" flag, see the Reference table's +0xC1F row), gated by an
  extra AI-pacing modulo check on a global (0x8928FD) - this IS the AI's own flush path, now
  confirmed by the controller-type value itself rather than just the "AI/network" framing guessed
  from context
mld_function_3 (0x43E480), the main loop's per-turn-boundary gate: pops the ring buffer's front
  entry into the active slot each turn - this is what process_tribes_cmd (0x43E890, iterates
  exactly 4 tribe slots) then dispatches via process_tribe_cmd
```
Checked EVERY writer that could feed this pipeline on an ordinary turn (9 call sites of
`inc_tribes_commands`): every one is level-load/session-start code (`load_level_3`/`_4`/`_upper`,
one "game just started" branch of `draw_main`), never an ongoing per-frame handler. **Correction
this session**: `inc_tribes_commands` (0x43E320) itself was re-read in full and writes no byte
anywhere near `tribe+0xC1F` - it only touches the queue header's busy word and write-cursor and the
staging record; the earlier "the single writer of tribe+0xC1F" phrasing was wrong (or referred to
something found near one of its 9 call sites rather than inside the function), and `tribe+0xC1F`'s
actual writer is still not located - its value is set per-tribe at scenario load from the level
file's own player-type data, not written by this queue machinery. **This queue is tribe-wide, coarse-grained event plumbing (session lifecycle,
and very plausibly the AI/network command channel) - it is not how per-unit move/attack orders are
issued.** Ordinary orders go straight through `group_alloc`/`order_set` as already documented above;
the player's actual click→order translation remains unlocated, now with a large neighbourhood of the
exe ruled out as its location. Next place to look: mouse/cursor-polling code, not yet approached
from this angle.

**A related, unresolved thread**: what makes a unit unselectable while being preached at (a real
in-game rule: the preacher stays selectable, the person being preached at does not) was also chased
this session and not settled. The one "can select" gate found, `can_select(unit, mode)` (0x4E3430,
tested only by `unit+0x10` bits 0x80/0x800), is called from ~18 sites, all inside `process_tribe_cmd`'s
own range (so itself not the general selection path either). Of the 8 places in the whole exe that
set those two bits, one is inside the kind-33 preach handler (0x43C7A0) - but it sets the bit on the
PREACHER, not the target, while the preacher is in its approach/face substates - which contradicts the
observed rule rather than explaining it. None of the 8 sites fall inside any fight/pre-fight function
or inside state-5/state-23's own per-turn handlers either. Left open (kept to static analysis); a live
check (watch `+0x10`/`+0x7A` on both participants across a real sermon) would settle it quickly.

**All 31 kinds**, decoded this session from `order_execute`'s own dispatch table (0x432D18 - most entries are a
trampoline that calls out to a separate handler; "inline" means the trampoline IS the whole handler):

| Kind | Handler | What it does |
|---|---|---|
| 3 move | 0x4336C0 | arrival check against the group's own target (above) |
| 4 | 0x433800 | the training building's own "doing it" half of its own kind-3 zone-positioning order (0x405B80's note); not independently traced |
| 5 | inline | unconditionally "done" - a no-op placeholder |
| 6 "go near X" | 0x495520 | reusable approach utility, allocates its own fresh kind-3 order |
| 7 | 0x4340A0 | not traced |
| 8 enter building | 0x434610 `go_into_building` | |
| 9 | inline | arrival check against a SECOND position pair (+0x4F/+0x51, distinct from the group's own target), gated by a turn-parity bit; optionally calls 0x4D58C0 on arrival - "reached an alternate/work position", pairs with kind 10 as its "doing" half |
| 10 | 0x497A30 | not traced (paired with 9 above) |
| 11 "join/hold a melee ring" | 0x519F10 | traced this session - see "Melee ring order (kind 11)" below |
| 12 | none | jumps straight to the shared tail - a true no-op kind |
| 13 | 0x439A00 | not traced |
| 14 | inline | unconditionally "done" |
| 15 | 0x439D30 | door/throw point - the spy arson/firebrand sequence, AI and player (spies only, click an enemy building) - "Spy disguise and infiltration" |
| 16 | inline | reads a byte from the group's own target, passes it to 0x4DE760 (the disguise-application primitive) - LIVE-CONFIRMED as the player's own disguise command, issued by the HUD tribe-square click through the pointer-action command family into the unit's secondary order slot ("Spy disguise and infiltration"); if the unit's own +0x9F resolves to another live unit, calls 0x4DE740 and writes its result into THAT unit's own tribe field (+0x2F) - a strong, not independently confirmed lead for Convert/Hypnotism's actual "switch tribe" application |
| 17 | 0x43A4D0 | cell-rounded approach, shared with 31/32 below; issuer traced a later session - a preacher-specific branch of `0x4CE2C0`, an AI-only per-tribe tasking sweep (`maybe_ai_func_1`), see "Preacher conversion"'s open questions |
| 18 | 0x433A10 | not traced |
| 19 attack (generic) | 0x51A2A0 | "Starting a melee" |
| 20 | inline | unconditionally "done" |
| 21 attack (auto-scan) | 0x51A2A0 | same handler as 19 |
| 22 attack "doing" half | 0x435160 | |
| 23 | inline-ish | unconditionally calls 0x435550(unit, group-target, extra=1) then always "done" - single-shot, fire-and-forget; address falls near the attack-order code |
| 24 | inline | unconditionally "done" |
| 25 | inline | re-runs kind 3's own arrival check first; on arrival, walks a linked chain of class/type 10/0x10 controllers clearing one's own +0x70 field on a match - "arrive, then detach from whatever controller (formation/vehicle/worship group) is tracking you" |
| 26 | inline | unconditionally "done" |
| 27 | 0x43BCC0 | not traced |
| 28 | 0x51FCE0 | see the table above (0x1C) |
| 29 | inline (0x432961) | **Fully traced a later session, chasing "guard between markers"**: target is a UNIT ID (not a position) - on first entry, computes a destination from that reference unit's CURRENT position ONCE (snapping to its building's door point if it's standing on one), then just waits; every other tick, checks arrival within 56 units and, on success, stops the unit and plays a per-type "arrived" pose (`0x4D4EE0`). Done once the REFERENCE unit's own `+0x7A` becomes nonzero (meaning not traced). Reads as "go to wherever unit X currently is, settle, until X signals something" - a general escort/regroup primitive, NOT a continuous follow (the destination is never re-read after the first tick) and not itself a multi-waypoint patrol. Its own issuer could not be found (checked all 38 literal `order_set` kinds, the multi-unit spell utility, and the one other dynamic-kind call site - none produce kind 29) - still open. See "Guard controller" below for why this doesn't settle guard/patrol either. |
| 30 "alarm" | 0x43DAA0 | given to a tribe's buildings by 0x443B40; completing one has a worship-adjacent side effect in `group_release` (above) |
| 31/32 building-visit | 0x43A4D0 | shared with 17 above; 31 is NOT the disguise command (an old mistake, corrected - "Spy disguise and infiltration") |
| 33 use vault | | shaman only: open a vault of knowledge, fire its trigger, sink it - "Vault order, guard-post groups and the multiplayer flag" (not a preach order) |

A free slot's kind byte is 0 (kinds 0-2 never occur - below the dispatch table's range).

### Order validation: invisible enemies, wildmen, empty trees [exe]
Traced 2026-12-08. Each frame the cursor context is turned into one candidate order kind,
validated; a click (ui_cmd 0x7E/0x7F) queues it as tribe_cmd 0x37-0x3E/0x57-0x5E with the kind, the
target and the clicked cell. A kind is offered only when a selected unit's type is in its type mask (persons 2-7
for move 3, attack-cell 19 and attack-person 28; braves only for gather 7). Candidate order: hovered enemy person
-> 28, hovered wood source -> 7, an enemy person standing still on the pointed cell -> 19, default -> 3 (move).

```text
hovered person: any other tribe's person (allies included) -> attack this person (kind 28)
                tribe 0xFF (wildman) -> no attack context
pointed cell: each person on it with a tribe, not the player's, not counting as the player's (a disguised spy),
              and not moving -> attack this cell (kind 19)         # no visibility test here
nothing matched -> move (kind 3)
```
- **Invisible enemy**: an invisible enemy (not the player's, and the player tribe lacks the free-spells cheat bit)
  is not drawn, and hover is only found while drawing, so it can never be hovered: no attack-person order on it.
  Standing still on the pointed cell, it still arms the attack-cell order and the attack cursor animates, but that
  order's target check rejects invisible people, so the units walk there and fight nobody. The only
  per-tribe "sees invisible" flag is the free-spells cheat (`+0x93D` bit 0x8), which draws them translucent and
  makes them hoverable. An attack-person order given while the enemy was visible has no invisibility test in its
  path (inferred from the missing checks), so it probably keeps going.
- **Wildman**: no attack kind can be armed on one (tribe 0xFF skipped on hover and on the cell walk), so the click
  is a plain move with the move cursor. The target check also rejects tribe 0xFF.
- **Allies**: the attack-person order can be armed on an allied person (no alliance test).
- **Empty tree**: the gather order holds no tree, only the clicked cell and a tree/pile marker. An emptied tree is
  removed or becomes a dormant stump (scenery type 0x11, not a wood source), which arms no gather order (move
  instead). On arrival the brave searches rings 0..8 around the order cell (MWSEARCH, ring 0 = the clicked cell),
  trees only for a tree click, piles only for a pile click, then any wood source; if its target disappears it
  searches again around the same cell; when nothing is left it finishes. The stock is never checked; a standing
  tree always has at least one load.

### Hidden cheat/debug clusters within `process_tribe_cmd`'s ~76 cases [exe, unconfirmed]
A few of the "cheats, debug toggles" cases mentioned above were pinned down further this session:
- **A hidden developer cheat text-entry overlay** ("BYRNE", named from an already-identified unlock command):
  two more of the ~76 cases share its exact message-template/helper call, suggesting they belong to the same
  hidden subsystem rather than being independent player-facing settings (one of the two also carries a 0-4
  numeric threshold byte that could otherwise look like a "game speed" option).
- **A small cycle-forward/backward stepper** (announces its new selection by name via a message table, range
  0-4 or 0-32 depending on a flag) with no cheat-template signature - plausibly a real, if minor,
  cycle-through-a-list feature; what list it selects from was not identified.
- **A start/stop pair** showing a banner through the same shared dispatcher the watchtower alarm above uses -
  plausible real feature, but neither the banner text nor the trigger for the "start" half was identified, and
  no caller was found for the "stop" half at all.
- **A per-tribe flag toggle**, sibling to the already-documented "unlimited mana" cheat flag (same flags field,
  a different bit) - round-trips cleanly through a dedicated command, but what the flag actually gates is not
  confirmed.
- **A 16-bit word, toggled bit-by-bit by a cluster of roughly 16 of the ~76 cases** (plus 8 more that share one
  handler and read a bit of it back) - looks like a HUD/debug-overlay visibility bitmask (one bit per panel),
  i.e. likely original-developer debug tooling rather than a player-facing feature. A live-memory check (toggle
  a bit, see what (dis)appears on screen) would settle it before ruling it out for good.

None of the above currently has enough identified player-facing behaviour to warrant a TODO.md entry on its own
- flagged here in case a future session resolves what any of them actually does.

### Cheat flags [exe]
Traced 2026-12-08.
- **"Blow Damage Off"** (cheat menu item 39, `level_flags_2` mask 0x04000000): no damage at all while set
  - people, a burning person, buildings (combat and explicit), vehicles, the Angel of Death's fights and throws.
  Only the cheat menu (BYRNE cheats) writes it; default 0.
- Other menu items whose names were wrong in the command catalog: 37 "Auto Guarding Off", 45 "Local Drag Select
  Off", 69 "Human Shaman Omnipresence", 70 "Owned Target Select".
- Triggers: when a fired trigger's target has another trigger on its cell, the firing code meant to enable that
  other trigger sets the firing trigger's own enabled bit instead (a bug), so no trigger ever enables
  another; a `StartInactive` trigger never fires ("Level triggers: walk-in, timed, tribe gone, firing and
  re-arming").
- Selection: drag-box (tribe_cmd 0x6D replace / 0x79 add, box clamped to ±0x2800 per camera axis) and group keys
  (Shift + n store, n select, Alt + n camera to the first member) only take the tribe's own selectable people and
  its occupied vehicles; no fog or visibility test.

### Vault order, guard-post groups and the multiplayer flag [exe]
Traced 2026-12-08.

**Order kind 33 is "use a vault of knowledge"** (handler, shaman only: kind mask 0x80). The pointer
context gives it when a building of type 18 (vault) is under the pointer and the selection holds a shaman
(cursor context bit 0x80000; a prison, type 19, sets 0x200000 instead); in a mixed selection only the shaman
takes it. It is the only issuer found (no `order_set` call passes 33; the native AI was not checked).
```text
target = the vault; trigger = the class-6 type-6 object on the vault's cell
1: walk to the vault's door point (no trigger left: done); on arrival: vault already open -> 4, else 2
2: stand at the door; when the trigger's gauge is full -> 3; pushed away -> 1
3: sound 0x9F, the vault mesh morphs open over 40 turns -> 4
4: walk to the vault's anchor point -> 5
5: 24 turns, then request the trigger to fire -> 6
6: 24 turns -> 7
7: walk back to the door point -> 8
8: sound 0x9F, vault state 5 (sinking), mesh morphs closed over 40 turns -> 9
9: walk 1024 units out from the door, perpendicular to the vault's facing -> done
abort: a vault with no trigger left starts sinking; an open mesh is closed
```
Earlier text that called it a "preach order" is wrong.

**A guard-post group (kind 11) ends when its cell becomes unusable.** The handler itself never reports done, but
the per-turn group sweep re-checks the group's cell every turn (no building, plan or flag-0x4
cell, all land, all four quarter-cells walkable). When the check fails, the group is marked lost, the guard post
marker on that cell is deleted, and the units advance to their next queued slot. So with several guard posts
queued (Ctrl to keep placing, up to 8 per tribe), units hold the first until a building or plan is put on its
cell or its ground turns steep or wet. Nothing else ends it except a new order or death.

**The global game-flags bit 0x8 is the multiplayer-game flag.** One setter (the network lobby start) and one
clearer (leaving a game); about 100 readers, all consistent: the reservoir delay is 50 turns instead of
1000, the cheat keys are disabled, the statue-to-AoD gift effect deletes itself (no winged-death angel from a
totem in multiplayer). Older "cheat/debug flag" names for it are wrong.

**The panel re-hide countdown byte** (set to 4 at the end of a discovery cinematic) is read only by the
recorded-command playback: during playback it re-hides the panel 4 turns after the cinematic. In normal play it is
never read;
there is no "panel kept open 4 turns".

### Formations [exe]
A group move does **not** spread its units across different points: every unit in the same command group reads
the identical target out of the shared record (above). The only spacing mechanism is a **formation**, a class-10
controller (type 1/6, `process_formation_unit` 0x501000) that a unit joins or creates for itself
(`add_unit_to_formation`, 0x5018C0) whenever **both**: a global flag (0x895DA6 bit 0x4, read-only everywhere
found - not traced where it is set, plausibly a per-level/option byte) is **CLEAR** (corrects the previous
draft, which had this backwards - verified against the raw opcode this session: the code jumps PAST the join
call when the bit is tested nonzero, i.e. it reads as a "formations off" switch, normally clear), and the unit's
own `+0x76` bit 0x8 is set, which `order_execute`'s shared tail copies (0x432DF0) from bit 0x10 of byte+0xA of
the *current* order
kind's 22-byte flags record (0x5A7DC0, indexed by the **raw** kind value, not kind−3 as the code-dispatch table
is).
```text
"wants formation" (0x5A7DC0 byte+0xA bit 0x10) is SET for kinds: 3, 4, 7, 9, 20, 22, 25-30, 41, 42
                                                  CLEAR for kinds: 8, 19, 21 (enter building, both attack kinds)
```
So **move** (kind 3) can trigger formation spacing; **attack** (19/21) never does - confirming our own attack
dispatch (giving every selected attacker the identical target, no spreading) already matches the original, while
our move dispatch (grid-based spot search, "Impact on our specs") does not model formations at all.

`add_unit_to_formation`'s preconditions: not already in one (`+0x76` bit 0x20), a 24-turn retry cooldown
(`+0xAB`) at 0, `+0x5F` nonzero, `+0xD` bit 0x8 clear. It looks for a compatible existing controller
(`find_formation_for_unit`, 0x501AB0, search criteria not read) or creates one, seeded from the unit's own order
target. `process_formation_unit` then holds up to 12 members at a fixed `(dx, dz) × 16`-unit slot offset around
the controller's own position, dropping a member that strays ≥ 568 units off its slot with a bad heading and an
unreachable path (0x450450), jittering the controller's own heading periodically. Whether several units given
one move order are placed into the SAME new formation together, or join one at a time as each clears its own
cooldown, is not traced (live check: give several units one move order where the flag is on, and watch whether
`+0x76` bit 0x20 flips for all of them on the same turn). **Resolved 2026-12-13, read from the disassembly - see
"Formation membership: exact type match, never mixed" below: together, the same turn.**

### Formations, guard posts and sidestepping [exe]
Traced 2026-12-08. Corrects "Formations" above and the "patrol points" reading in "Command groups".

**The 8-slot mechanism is placement queuing, not patrols.** Its two callers: placing a building plan while
followers are selected (each plan fills the next slot with kind 6 "work on target", braves only, run in turn), and
placing a guard post / camp fire (build slot 8, type 17; tribe_cmd 0x62): kind 11 at the clicked **cell** with scan
radius 6, 6. The cell may not hold a building or plan, so a guard post never targets a building. Engagement is
reactive only (the ring's companion scans 6 × 6 cells). Kind 11 never reports done, so with two guard posts queued
the units hold the first.

**Marker guard groups** (task 24): orders go through the AI template queue to the selected recruits (state 14 sets
the selection bits), then every state-14 person is released to its default state. Two markers: a guard ring at each
(slot 0, slot 1), so statically the group holds the first; one marker: preachers move there, then a guard ring for
all; with the "only stand at markers" field: enter the building on the marker's cell, else move there.

**Formations** (cheat "No Formations" off by default):
```text
join: not in one, cooldown 0 (every attempt sets 24), moving, not sidestepping, >= 24 turns walked
  existing controller: same type, |dx|,|dz| < 2104, heading within 113/2048, a free slot (max 11 members),
                       slot distance check (<= 64 difference)
  else create: rings 0-3 around the unit, same tribe and type, state 10, same order intent, heading within 113;
               needs >= 2; leader = closest to its own target; controller at the leader, fixed heading, speed
               SPEED + SPEED/16; all candidates enlisted the same turn (later units join one at a time)
slots (x16 units, rotated by the heading): grid 4 rows x 3 (rows 0/288/576/864 behind, columns centre, ±288);
       wedge (units of 128): tip, arms (±1,-1)(±2,-2)(±3,-3), back row (0,-3)(±1,-3)(±2,-3)
rhythm: timer 32 + rand&31; at 0, 1/8 chance -> wedge for 64 turns, then grid with timer 24 + rand&7
drop a member: gone, blown or sidestepping, within 568 of ITS OWN order target on both axes, heading off by > 113,
               or > 2048 units from its slot; dropped members get cooldown 24 and walk on alone
<= 1 member: dissolve. member speed: at its slot (72) the controller's if the leader is in place, else wait;
             away: its own SPEED x 1.5, heading snapped
advance: when the leader is within 72 of the controller point, the point moves on along the fixed heading
```
So the formation advances in a straight line; the heading never jitters (the earlier "jitter" is the grid/wedge
switch).

**Sidestepping** (every walker, panicking people included): a refused step (building, flag-4 cell, steep quarter,
water) triggers a search of headings ±170, ±340 ... ±1020/2048, alternating sides, at speed s then 2s; the first
legal one is taken for a short timer that grows with repeated blocks, then the walker re-steers to its heading.
With none legal it stands (or slides if on a steep quarter). A panicking person thus slides along walls and coasts.
Sound 0x51 (`v_onfire01..03`) is a **scream**, played every turn of a panic run or a burn with no sound attached.

### Formation membership: exact type match, never mixed [exe]
Traced 2026-12-13 (user question: formations looked mixed - braves, warriors, preachers together - in the original;
settles which field "same type" means in both the join path and the create path above, before a coding session
implements formations in `game-core`).

**Both candidate scans compare the same field: the PERSON's own `+0x2B` TYPE byte** (1 wild, 2 brave, 3 warrior,
4 preacher, 5 spy, 6 firewarrior, 7 shaman - pop3-rev's `docs/unit_types`) - never the controller's own class-level
type (1 at creation, see below), never a broader category:
```text
join (find_formation_for_unit/0x501AB0): candidate's +0x2B == controller's own +0x2D - a repurposed generic
  sub-state slot the controller does not otherwise use, seeded once from its creating leader's +0x2B
create (formation_find_leader/0x501C00, the ring 0-3 scan - previously mis-cited as find_formation_for_unit in
  "Open questions" below, a different function, 0x501AB0): candidate's +0x2B == the seed unit's own +0x2B,
  read once before the ring walk
```
The TRIBE match is structural, not a separate runtime check inside either loop: the candidate list `find_formation_
for_unit` walks is already single-tribe (`tribe+0x88D`, the per-tribe formation-controller list head), and the ring
scan compares the candidate's own `+0x2F` to the seed unit's. So a disguised spy - still TYPE 5 at its own `+0x2B`
no matter what it is disguised as, "Spy disguise and infiltration" - is matched on its REAL tribe and type here,
never on its disguise; it can only ever join or form a formation with its own tribe's other spies.

**A formation can never hold mixed person types.** A brave only ever joins or creates with other braves, a warrior
only with other warriors, and so on. The user-remembered "mixed block marching together" is several formations -
one per type - all seeded from the same move order, starting the same turn (below) and marching at the same fixed
heading toward the same destination: never literally one shared controller, but visually indistinguishable from
one when, say, braves and warriors are selected together and sent to the same spot.

**Several units given one move order that end up CREATING a new controller are enlisted together on the SAME
turn, not one at a time** (resolves the open question in "Formations" above). `add_unit_to_formation`/0x5018C0
tries `find_formation_for_unit` (join) first; only on failure does it call `formation_find_leader`/0x501C00,
which marks every ring-0-3 candidate matching tribe/type/state 10/heading (`+0x14` bit 0x10) and picks the one
closest to its own order target as leader (needs >= 2 total, counting the seed unit). `add_unit_to_formation`
then allocates the controller itself (`alloc_unit(class=10, type=1, tribe, pos)` - a controller is type 1 at
birth, never type 6 from this path) at the LEADER's position, seeds `controller+0x2D` from the leader's own
`+0x2B`, and immediately calls `formation_enlist_marked`/0x501E90, which re-walks the same ring and enlists every
candidate `formation_find_leader` had marked - up to 11 members, before the triggering unit's own turn ends. A
unit alone in its ring (no compatible candidate) just fails the attempt and retries after its 24-turn cooldown.

**Controller speed is fixed at creation from the LEADER's own type, never recomputed per member.**
`add_unit_to_formation` reads the per-movement-profile table (0x1A-byte records, SPEED at record+4) indexed by
the LEADER's own movement-profile byte, computes `SPEED + SPEED/16` once, and stores it on the controller (already
given in "Formations" above; this session traced WHOSE speed it is). Since every member necessarily shares the
leader's exact TYPE by construction, every member's own movement-profile SPEED is identical to the leader's -
"at slot: the controller's speed" and "away: its own SPEED x 1.5" can never actually disagree on which type's
SPEED is in play, because a formation is never mixed. (The leader itself also gets a one-tick transient
`+0x5F = controller_speed / 2` right at creation, overwritten by `process_formation_unit`'s own rule next turn -
a creation-only easing value, not otherwise documented.)

**Which person kinds can join at all**: any class-1 person currently in state 10 ("carrying out an order", the
default ongoing state for every type except wildman and an active Angel of Death - pop3-rev's `person_states.tsv`)
whose current order kind "wants formation" (move, kind 3, among others - "Formations" above), not already in one,
past its own cooldown/24-turn-walked gates. Covers brave/warrior/preacher/spy (disguised or not)/firewarrior/
shaman alike - the type match above is what keeps them apart, not eligibility. Wildmen (type 1) default to state
8, not 10, and are not normally player-orderable before a conversion changes their type away from 1 anyway, so in
practice a wildman is never seen in a formation as a wildman - **inferred from the state-1 per-type default table
only, not independently traced or live-checked**. A person aboard a vehicle sits off the ordinary per-cell unit
list the ring scan walks (the Angel of Death grab code needs its own dedicated branch just to find and pull out a
"vehicle passenger victim" - "Angel of Death: end, kills, ..."), so an embarked crew member cannot be scanned as a
formation candidate while aboard - **inferred, not independently traced or live-checked**. No live check was run
this session (no Wine/display available in this environment): the live check in "Formations" above (select braves
and warriors together, give one move order, watch `+0x76` bit 0x20 and the resulting controller ids/member lists)
would settle the two inferred points above as well.

### Guard posts (the camp fire) [exe]
Traced 2026-12-08. **The "camp fire" is the original's Guard Post**: build slot 8, building type 17, mesh 7 = the
camp fire model (bank-0 object 0); tooltip and encyclopaedia text "Guard Post" (texts 776, 848, 1004: no wood,
placed anywhere, invisible to the enemy, followers circle it, Ctrl chains posts, Shift + right click removes it).
```text
placement (tribe_cmd 0x62): the cell must have no building or plan, all land, all 4 quarter-cells walkable
        (the 384 slope rule), no scenery except a stump, no post already there
    selected followers get a guard order (kind 11) at the cell
    own unselected people standing on the cell are scattered (person state 43, a 12-turn run)
    the marker object (class 10 type 0x10) is created only for the LOCAL player: other tribes never see it
marker, every turn: ground light; smoke puff (7/3) at the throttle rate; looping sound 0xC0
    age += 1; age > 3000 (about 250 s) or the cell no longer all land: deleted
    guards on the post reset its age every 256 turns, so a guarded post never burns out
count: smoke throttle every 2 turns (<= 12 posts), 4 (<= 21), 8 (<= 32), none above; at 64 posts the
    oldest (else the farthest) is deleted
```
- Guards all aim at the post's cell centre (or the nearest usable cell), arrive within 12 units and face along
  the ring (a quarter turn from the bearing to the post); they walk back when 6 units off their point or 2048
  from the post. No slot table and no cap on guards; the circle's radius is emergent (not measured). A group ends
  as "Vault order, guard-post groups and the multiplayer flag" describes.
- Object 12 (bank 2 object 5) is the ground-fire scenery, never the guard post. The torches on objects 190-193 are
  ordinary flame faces of the vault of knowledge mesh (type 18), always drawn; nothing lights them.
- WoodCrack (0x12): a whirlwind hit on a building (25 %) or an earthquake knocking 100 wood off one. BranchSnap
  (0xD4): a whirlwind hit on a tree with at least 100 wood (50 %), on the falling branch effect 7/0x39.
- Trees are not walking obstacles (no walk code reads their cell flag 0x2); they only block building and guard post
  placement. A tree's yaw is the level record's i16 at +0xA, copied once at load and used as the mesh yaw.

### Command groups (the shared order record) [exe]
Selecting several units and giving one order does not copy that order into each unit: they share one **command
group**, a 10-byte record in a fixed array of 800 at `0x938830 + group_id × 10` (confirms and details the
one-line guess already in "Reference": "new command group / give a group to a unit / add an order to a group").
This session fully re-traced the add/remove machinery and the kind-dispatch table - the picture below replaces
and corrects the previous draft in several places (noted inline).

**The queue model, consolidated across several sessions' findings (user-requested summary) [exe]**: each unit
holds exactly **2 kinds of slot**, not a single queue:
```text
PRIMARY   unit+0x9B, ONE slot. Reserved exclusively for self-issued "always-on" autonomous scanning (confirmed
            exhaustively: of 41 group_assign call sites exe-wide, only 5 ever pass slot=-1, and all 5 are
            per-type auto-attack/auto-scan functions - preacher_auto_scan and its 4 siblings). order_execute
            ALWAYS runs primary over secondary when both are populated - primary outranks, it does not erase
            whatever is parked in secondary.
SECONDARY unit+0x8B[0..7], EIGHT independent slots plus a rotating cursor unit+0xA6 (not a FIFO queue of
            sequential tasks from one source - several unrelated systems CAN each hold one standing order
            without clobbering each other). order_execute only ever runs the slot the cursor points at;
            order_advance (0x4366B0), once that slot's order finishes, scans forward from the cursor for the
            next populated, non-stale slot.
```
**Correction, a later session (user asked directly: is slot N always the same mechanism, or does each mechanism
pick its own slot?) - neither, mostly - but one confirmed exception exists.** Surveyed every writer found
exe-wide: ALL 8 numbered player/spell helpers, both idle-dispatch fallbacks (`0x43D0E0`/`0x43D2F0`), the AI
work-scan (`0x4D9B50`), and the per-tribe sweep (`0x41CC20`) hardcode **literal slot 0** (after resetting the
cursor to 0 first) - none of them search for a free slot, and none of them is "reserved" to a slot other than 0.
Non-zero literal slots used across SEVERAL DIFFERENT UNITS (`0x405585`-`0x4055A5`'s 0/1/2, the training building's
own `0x406310` loop) aren't one unit's own second task either - they're one shared group handed to several
different units, each at its own index.

**The one genuine exception, found a later session by chasing shortcuts.md's "Ctrl+Alt + left click (with
followers): patrol points, up to 8" row - `0x4BA9B0`, called from `process_tribe_cmd` (0x440857)**: a per-tribe
counter (`tribe+0xC5C`, capped at 8 - the literal "up to 8") tracks how many patrol points have been set so far.
On the FIRST point of a new sequence (counter == 0), every currently-selected unit (`+0x7A` bit 0x80) has its
ENTIRE order state wiped (`0x436CA0`, the same full wipe the 8 numbered helpers inline). Every call then allocates
ONE shared group (kind 6 "go near X", or kind 0xB/11 "melee ring" reused for a unit-targeted point, depending on
whether the click hit a unit or open ground) and assigns it into **secondary slot `tribe+0xC5C` specifically -
without wiping the other slots first**, for every selected unit; the counter increments afterward. So repeated
Ctrl+Alt+clicks genuinely populate DISTINCT secondary slots (0, 1, 2, …) on the same units, and `order_advance`'s
own already-documented round-robin scan (starting right after the cursor, wrapping at 8) is what then cycles the
unit through all of them in sequence, wrapping back to the start once it passes slot 7. **Corrected 2026-12-08**:
it has only two callers, both placements (queued building plans for braves, and guard posts); it is not a patrol
or "attack this unit" system, see "Formations, guard posts and sidestepping". Older text: **this is the real
"guard/patrol between markers" implementation**, not `guard_control_units` (whose own class-10 dispatch turned out
to be formation-controller enemy-scanning, not movement - see the Guard controller note elsewhere in this
section). Not yet pinned down: the exact unit-vs-ground boolean semantics, what `tribe+0x931` (a precondition this
function also checks) gates, or when/how `tribe+0xC5C` resets for a later, unrelated direct order to the same
units. So: outside this one confirmed mechanism, essentially everything else funnels through secondary slot 0; the
other 7 slots are NOT generally unused headroom as an earlier draft of this note concluded - they are exactly how
patrol points work, just not used by anything else found so far.
**There is no "replace primary and clear secondary" helper** - no confirmed code path ever writes a fresh,
player-facing order into primary. Every "give this unit an order" path found anywhere in the exe - all 8 numbered
player/spell helpers (0x43B180-0x43BB54), the multi-unit spell-target utility, the per-tribe sweep, AND
`order_advance`'s own idle-dispatch fallbacks below - targets SECONDARY instead, via one of two patterns:
```text
"replace everything" (all 8 numbered helpers, the multi-unit spell utility): reset cursor to 0, release ALL 8
  secondary slots AND primary if set, THEN install the fresh group into secondary slot 0. From the player's
  perspective this looks exactly like "my new order replaces whatever I was doing" - it does, but structurally
  it's "wipe then occupy slot 0", not a write to a literal primary field. A primary-slot autonomous order, if one
  is active, survives this wipe untouched and keeps outranking the freshly-wiped secondary order (see "Preacher
  conversion" for the concrete case).
"insert without wiping" (order_advance's own idle-dispatch fallbacks, 0x43D0E0/0x43D2F0, and the AI-only work
  scan 0x4D9B50 via 0x43B3C0): reset cursor to 0, write slot 0 directly, no release pass over the other 7 slots
  first. In practice this only matters if some OTHER system already parked something in a secondary slot other
  than 0 - slot 0 itself still gets overwritten either way.
```
So: think of it as **one always-on "combat reflex" layer (primary) sitting on top of one "current task" slot
(secondary slot 0 - the only secondary slot any confirmed single-unit mechanism actually writes to) with 7 more
slots that exist as unused structural headroom**, not a primary/secondary pair where either side can "chain or
queue", and not 8 actively-scheduled roles either. Shift-clicking several destinations is not modelled by this
array at all - a direct order is always a full replacement, never an append (already confirmed, "What 'adding an
order' actually does" below).
```text
group record (0x938830 + id × 10):
  +0x0 kind       the order kind (3-33)
  +0x1 flags      bits OR'd in by whoever creates the order; 0x20 seen on self-issued auto-attack/scan orders
                    (0x51FF60 skips the auto-attack radius lookup above when it is set); 0x40 gates a kind-0x1C
                    attack-eligibility check (0x51C3C0/0x51FCE0) - traced this session to a dead end for
                    "Preacher conversion" (its only setter, 0x41CC20, is an unrelated per-tribe PERSON sweep -
                    corrected, separate session: the list it walks, tribe+0x881, is named `person_units` in the
                    Ghidra export's own `tribe_struct` type, not buildings; see functions.tsv's own 0x41CC20 row -
                    that never issues kind 33); bit 0x1 marks a slot stale/not a real pending order (consumed
                    by order_advance below, which garbage-collects it instead of running it); the rest not traced
  +0x2 ref_count  word, how many units currently point at this group (0 = free slot)
  +0x4 helper     word, NOT padding (corrects the previous draft, which didn't give it a role): a disposable
                    "helper unit" id, deleted (delete_unit, 0x4EF180) the moment ref_count reaches 0 - zeroed by
                    every "give an order" helper on allocation; which order kinds actually populate it is open
  +0x6 target     dword, a target unit id (word) or a packed cell position; meaning depends on kind

alloc    0x436C20(): scans forward from a rotating cursor (0x96AA78) for ref_count == 0, wrapping past the array
                    end back to id 1 (id 0 is skipped); returns the free id. The eight "give an order" helpers
                    (below) each inline this same scan themselves rather than calling it.
assign   0x436D00(unit, group_id, slot): ref_count += 1 (and a global active-group counter when it was 0);
                    slot < 0  → releases the unit's current primary group (0x4364D0(unit, -1)) and
                                 sets unit+0x9B = group_id (its one, exclusive primary group - always wins over
                                 any secondary slot)
                    slot >= 0 → sets unit+0x8B[slot] = group_id (one of 8 secondary slots, confirmed count this
                                 session - see below for what the slot array is actually for)
release  0x4364D0(unit, slot), traced this session (was a stub before): resolves the group the same way as
                    assign; if there is one, tells the UI about it when the unit is player-visible (0x4DA1D0) -
                    resolves the unit's own "target" word (+0x89) to a live unit and calls 0x51FF40 on it, a
                    completion reaction/sound/deselect, not traced further; two per-KIND side effects before the
                    generic cleanup - kind 7 sets the unit's own +0x77 bit 0x80 (meaning not traced), kind 30
                    ("alarm") decrements a per-tribe counter and, on it reaching 0, rerolls a building's own
                    +0x5F field (a worship-adjacent side effect of an alarm order completing, not traced
                    further); then always: ref_count -= 1, and if that reaches 0, frees the +0x4 helper unit (see
                    above) and decrements the global active-group counter (0x96AA7A); finally zeroes the unit's
                    own +0x9B or +0x8B[slot], clears +0xA7 (a cached copy of the kind just released, read by
                    order_advance below) and calls 0x501BE0 (plausibly "leave formation", not traced)
set      0x438730 `order_set`(group_id, kind, target_or_pos_ptr, extra_flags): no-op if the group already has
                    this exact kind and target; else writes kind/flags/target above, then snaps the target to a
                    cell or a building's door point (per-kind flags dword at 0x5A7DC0 + kind × 22 + 0xA, via
                    0x4044B0); one of those flags (bit 0x80000) can later overwrite the group's own kind to 0xA
                    once its target resolves to a unit with +0x9D bit 0x80 set (not traced further)
run      order_execute (0x432590, called from unit_processing_class_1_person only while a person is in state
                    0xA "carrying out an order"): resolves the person's active group (+0x9B if set, else
                    +0x8B[+0xA6]), reads its kind byte, and jumps a 31-entry table (0x432D18, kinds 3-33) to the
                    matching handler - full kind list in "Order kinds and player commands" below. CORRECTS the
                    previous draft's "two further redirects (group flag +0x1 bit 0x1, or the unit's own +0x13
                    bit 0x10) were seen but not traced": those addresses are not per-kind branches at all - every
                    one of the 31 handlers returns a "done" boolean that flows into this SAME shared tail, which:
                    (1) joins/creates a formation (`add_unit_to_formation`, below) when eligible; (2) if the
                    handler reported done, releases the group from whichever slot held it (0x4364D0, above)
                    unless the kind's own flags record says not to (bit 0x80 at 0x5A7DC0+kind×22+0xB - a few
                    self-managing kinds skip auto-release); (3) calls `order_advance` (below) to pick what runs
                    next; only if THAT finds nothing does the generic "settle and go idle" code run (snap
                    position/facing, maybe stop the current animation, then 0x4E32A0 picks default idle
                    behaviour)
advance  0x4366B0 `order_advance`, traced this session (not in the previous draft at all): called right after a
                    finished order's group is released, decides what the unit runs next. For an ordinary kind
                    (flags bit 0x80 clear): scans the 8 secondary slots starting right after the current cursor
                    (+0xA6), wrapping, for the first one holding a group whose own flags byte bit 0x1 is clear -
                    garbage-collecting (releasing) any stale/flagged one it passes along the way; if none found,
                    falls back to two built-in "is there autonomous work?" checks (0x43D2F0, then 0x43D0E0,
                    neither traced) which can point the cursor at slot 0 instead. For a self-managing kind (flags
                    bit 0x80 set): a different, narrower rule - look for ANOTHER secondary slot whose group kind
                    also has that bit set and matches the kind just finished, sweeping every other populated slot
                    (including the primary) clean along the way if nothing matches. Either way, a slot found is
                    written to +0xA6 and re-derives the formation-eligibility flag (0x432DF0) for the newly
                    active kind.
```
**What "adding an order" actually does** (traced this session from two of the eight "give an order" helpers,
0x43B180 and 0x43B2A0, byte-identical preambles): allocate/reuse a free group, write the order into it
(`order_set`), then **release every slot the unit currently holds - all 8 secondary slots AND the primary, if
set** - before installing the fresh group into secondary slot 0 (the cursor +0xA6 is reset to 0 first). A
directly-given order is not appended to a queue: it wipes everything the unit was doing and becomes the one and
only thing it's doing, confirmed identically on both helpers checked.

**Correction, a later session (re-read while chasing "Preacher conversion"'s kind-33 pre-emption question)**: "the
auto-attack scan does the same" above is wrong - re-read `preacher_auto_scan` (0x51E7B0) and its direct siblings
(the ordinary per-type auto-attack issuer inside 0x4F0460, the firewarrior ranged-auto-attack issuer near
0x51E9A0, two further "if genuinely idle, self-issue something" functions at 0x40BD20 and 0x520480) end to end:
none of them run the 8-iteration wipe loop at all. Each calls `order_set` then `group_assign(unit, group, -1)`
directly, with nothing in between - and `group_assign`'s own `slot<0` branch only ever releases whatever is
CURRENTLY in the PRIMARY slot (`0x4364D0(unit, -1)`), never touching the 8 secondary slots. **A full, exe-wide
survey of every `group_assign` (0x436D00) call site this session (41 total) found a clean, total split**: every
self-issued autonomous-behaviour scanner (the five functions just listed) passes `slot=-1` (primary) and ONLY
those do; every other order-issuing path found anywhere in the exe - all 8 numbered "give an order" helpers
(0x43B180-0x43BB54, re-verified for all 8 this session, not just the 2 originally spot-checked), the multi-unit
spell-target assigners, the per-tribe sweep (0x41CC20), and every other one-off issuer - targets a secondary slot,
overwhelmingly slot 0 after the wipe. So primary (`+0x9B`) is reserved exclusively for self-issued autonomous
behaviour, and it pre-empts by outranking, not by wiping: `order_execute`'s own resolve step (`0x4325A7`-`0x4325DF`,
re-verified this session) checks primary first and runs ONLY that group when it's nonzero, so an autonomous order
claiming primary leaves whatever is sitting in a secondary slot untouched but completely inert until primary frees
up again - see "Preacher conversion" for the concrete case (a self-issued kind-32 building-visit order silently
out-prioritizing an in-progress player-issued kind-33 preach order without destroying it).

So the 8-secondary-slot array plus its rotating cursor is not a sequential, player-authored task queue in the
way a "shift-click to chain three moves" UI might suggest - it is **several independent systems each able to
hold one standing order on the same unit at once without clobbering each other's slot** (a spell effect, a
building's own autonomous assignment such as 0x405B80's occupant positioning, and whatever else calls
`order_set`/`assign` directly rather than through one of the eight wipe-everything helpers - the auto-attack
scanner is NOT one of these: it always runs in primary, outside this round-robin entirely), with the unit
round-robining between whichever secondary slots are still populated only once its *currently active* one
finishes (`order_advance`), falling back to a couple of built-in autonomous-behaviour checks and finally true
idle only when every slot is empty. Open: exactly which non-player systems populate a secondary slot directly
(bypassing the wipe). The two "autonomous work" checks are now traced - see "Idle behaviour": 0x43D0E0 returns a
unit to a remembered cell's own occupant (enter a building in state 2, else walk over and stand near it); 0x43D2F0
returns it to a remembered class-4 (vehicle) reference instead.

### Starting a melee (the attack-order handler, 0x51A2A0)
```text
attacker within reach of the target (0x439850(person, 224)):
  target already in a fight (+0x9D is a 10/8)  → join it (below)
  target already in a pre-fight (10/9)         → attacker sub-state 8 (not traced further)
  else                                         → new pre-fight(attacker, target, mode)
mode 0: both in the open
mode 1: the attacker is in an enemy building and pulls one occupant out (0x407490)
mode 2: the target is at its building (target +0x72 is the building on its cell) - a slower lead-in to the
    SAME pull-out-and-throw mode 1 reaches directly, see "Pre-fight" below (which caller uses which mode: open)
```
Both people take state 29 (their previous state saved in `+0x7D`); the pre-fight keeps the attacker (`+0x6A`),
the target (`+0x6C`), their tribes (`+0x6E`, `+0x6F`) and, for modes 1-2, the building (`+0x68`). A pre-fight or
a fight involving the player's tribe sets 0x89D167 = 2 (probably the fight music or alert, unverified), and
0x431EA0 is called on every new controller (an alert to both tribes, confirmed this session, body not read).

**Creation, traced this session (`start_pre_fight`, 0x51E150, and `start_fight`, 0x51DE60):** both are class
10 (`alloc_unit`), tribe 255 (no owner) - pre-fight type 9, fight type 8 - and both are created, and every
precondition/position checked, off the **target**, never the attacker: `start_pre_fight` bails if the target
already has a controller (its own `+0x9D`) and spawns at the *target's* position; `start_fight` (called from
pre-fight's own sub-state 8, after pre_fight_turn clears both participants' `+0x9D` back to 0) does the same -
bails if the target still has one, spawns at the *target's* position, and the target becomes the fight's
initial **centre person** (`+0x6C`) and ring slot 0 (`+0x70`), with the attacker as slot 1 (`+0x72`) - not the
other way around, despite "attacker" being named first in both function signatures. Both participants get the
new controller's own id written into their `+0x9D` right away (the field every other check in this system reads
to mean "my current combat controller"). Fight additionally starts `+0x68` (its member count) at exactly 2,
rolls a random ring angle (0-359°) into `+0x26`, and immediately runs `0x519D10` once (the "move to suitable
ground" check, confirming it really does run "on creation" as the Fight section below already said) before the
alert call. A person can be checked/reused by neither of these two until it already has an opponent *resolved*
to nothing (`+0x9D == 0`) - there is no separate "is anyone else already about to start a pre-fight with this
target" lock beyond that field itself.

**Joining an existing fight** (`fight_pick_slot`/`fight_join`, 0x51DCC0/0x51DDC0, traced this session - reached
from 0x51A2A0 when a unit's own target already resolves to a type-8 fight): fails outright if the joiner's
tribe is neither of the fight's own two, or if a per-unit-type table (0x5A7090 bit 0x40) marks that type as
unable to melee at all. Otherwise prefers an **empty** ring slot; failing that (the joiner's own tribe already
holds all 3 of its allowed slots - **the ring is capped at 3 per side even though the array holds 6**), it can
**bump an existing same-tribe occupant** whose own unit type ranks lower on a per-type priority table (0x5A7077)
than the joiner's - the bumped unit is ejected (0x4A3920) rather than the count (`+0x68`) changing; the count
only grows on a genuine new addition. Either way the joiner takes state 25, its id goes into the chosen slot,
and the fight's own id goes into its `+0x9D`.

**A challenge is not special-cased from a melee for a third party, settling TODO.md's open "does an idle looker
hold off a challenge target" question**: the auto-attack proximity scan's own candidate filter (`0x51EAB0`,
checked against the per-STATE behaviour-flags table at `0x5A6F79`, 5 bytes/state) excludes a handful of specific
states from being scanned as a target at all (dead/dying, mid-conversion, grabbed by an Angel of Death, on fire,
lightning-carbonized, and a few others) - states 25 (fight) and 29 (pre-fight/challenge) are both absent from
that exclusion list (corrected 2026-12-08: the filter still separates them, a person in a fight is no candidate,
its fight controller is; see "Pre-fight waits, settling and juggling"). And the proximity scan that feeds it is
confirmed to run for
every person every eligible tick regardless of that person's current order - it is not gated on being idle
either. So a third unit's self-issued auto-attack (kind 21) can pick a person who is already mid-challenge
exactly as readily as one already in a full melee, whether the looker is itself idle or busy; `0x51A2A0` (above)
then handles either outcome symmetrically ("target already in a fight -> join it", "target already in a
pre-fight -> attacker sub-state 8"). Corrected 2026-12-08: sub-state 8 is a wait beside the duel (up to 8 turns,
then a rescan), and a challenge is never escalated by a third party ("Pre-fight waits, settling and juggling").

### Pre-fight (per turn 0x518630; person sub-state `+0x2D`, timer `+0x70`)
```text
ends (both freed, +0x9D = 0) when a person is gone, both are of one tribe, a person leaves state 29,
or the attacker's approach timer runs out
mode 0: attacker sub 5, target sub 4
4 target stands: stops, faces the attacker (a held look-at angle, `+0x57`, separate from the person's own
    movement facing `+0x26` - it keeps looking at the attacker even if something else turns its body), idle (6);
    while idle, 1 chance in 8 per turn of a taunt (48, 49 or 50 at random); waits as long as the pre-fight lasts
5 attacker runs: walks (anim 5, 9 carrying wood; walking speed + rand(speed / 4)), 40-turn timer (3.3 s)
    reached when |dx| < 315 and |dz| < 315 (0.6 cell) and the target is in sub 4 → attacker sub 6
6 attacker kicks: speed 0, anim 15 (shaman 57), faces the target; 6 turns (shaman 4)
    2 turns before the end (turn 4 of 6): target sub 7; at the end: sound 13, attacker sub 8
7 target kicked away, at once: velocity 100 + rand(100) units per turn at (heading to the attacker) + 120°..240°
    (+0x2AB + rand(0x2AA) of 2048: away from the kicker, ±60°); no damage; anim 16 (one tilted frame; a shaman
    stays idle, 53) for the first 2 turns of the flight; stopped (+0xE bit 0x8 clear - the same BLOWN flag
    as Fight's own stance 7 below, i.e. this kick is airborne via the universal push physics too, not a
    ground slide) → sub 4
8 attacker runs again (as 5, a new 40-turn timer); reached and the target in sub 4 → the fight starts:
    a fight 10/8 at the target's place, both in state 25, placed by 0x519D10 (below)
global flag 0x89D17C bit 0x40: no kick, reaching the target starts the fight - traced this session to its
    source, a level/script option (set from a token read at 0x48E3D5: token 0x3FF sets it, 0x3FE clears it,
    nowhere else writes it), not a debug/cheat switch; the same flag also suppresses the ordinary knockback
    variant of Melee's own Reeling (see "Fight" below), so it reads as a single "no pushing in combat" option
mode 1 (pulled out of a building): both sub 3; the target is thrown out of the door (0x4044B0, 0x404420):
    speed 100, ×12/16 per turn while ≥ 40 (floor 30), from the door outwards; after 6 turns or on landing
    → target sub 4, attacker sub 5 (then as mode 0)
mode 2: both sub 1: wait up to 100 turns (8.3 s) for 0x439030, then sub 2: walk to the building door, up to
    100 turns; both in sub 2 → sub 3 as mode 1                                   (meaning unverified)
```
So the opening kick exists: a knockback without damage, once per pair, before the first exchange. Nobody is
gathered: a pre-fight is always one attacker and one target.

### Fight (per turn 0x518FB0)
Controller fields: count `+0x68` (≤ 6, exactly 2 at creation), the two tribes `+0x69` (the original target's)
/ `+0x6A` (the original attacker's), winner tribe `+0x6B`, the centre person `+0x6C` (the target at creation,
traced this session - see "Starting a melee" above), the 6 people `+0x70` (u16 ids, slot 0 = the target, slot 1
= the attacker at creation), ring angle `+0x26`. A person's opponent is in its `+0x72`.
```text
every turn:
  drop a person who is gone, not linked any more, dead, in a state without flag 0x10 (state table 0x5A6F79),
    or more than 2048 units (4 cells) from the controller
  fewer than 2 people, or one tribe left → the fight ends: everyone freed, the remaining tribe wins
    (stats[winner][0] += 1, per-tribe counters at 0x969DC6)
  centre = the person alone on its side (0x5199F0); the controller moves onto it, the ring angle turns 180°
  every 32 turns, 1 chance in 2: ring angle ± (113 + rand(341)) of 2048 (20°-80°): the ring turns
  every 32 turns (and on creation): unsuitable ground under the controller (0x51E4B0) → move it to the nearest
    suitable cell (spiral search, 0x49A2F0); on a building cell → to its door
slots (0x51E3D0): the centre at the controller, the others on a circle of radius 180 units (0.35 cell):
  2 people: one slot at the ring angle; 3: angle, angle + 90°; 4: angle, +120°, +240°; 5th and 6th: the centre
per person (state 25):
  0 walk to its slot; within 12 units → 1
  1 ready: faces the controller (ring people); r = rand & 15
    opponent: the centre picks a random ring person, a ring person picks the centre
    opponent ready (state 25, sub 1):
      shaman:  r ≤ 6 → move 2, else move 4
      others:  r ≤ 4 → move 2, r ≤ 13 → move 4, else move 3
    opponent busy, r ≤ 3, opponent within 360 units of its slot:
      opponent in state 25 and more than 2 people → move 4 (r even) or 3 (r odd)
      opponent not in state 25 → move 4
    away from its slot → 0
  2, 3, 4 attack: speed 0, anim 15 / 13 / 25 for 6 / 7 / 7 turns (shaman: 57 / 57 / 69, 4 / 4 / 5 turns);
    both turn to face each other
    first turn: hit(target, self, one_sided = (move == 4))
    a ready target reacts: sub 5 if the move is 2 and the target is not a shaman (and flag 0x40 clear), else 6
    at the end: sound 13 (moves 2, 4) or 14 (move 3; a warrior's move 3: 0x27 against a warrior, else 0x2B
      and 0x32 on the target); → 0
  5 hit and knocked: anim 14 for 4 turns (cut short), → 7
  6 hit: anim 14 for its 7 turns (a shaman: idle 53, 7 turns), → 0
  7 knocked back: velocity 35 + rand(70) units per turn backwards; after 2 turns walks (anim 5, 9 when
    carrying wood); on landing → 0 - genuinely airborne, not a ground slide: this stance sets the SAME
    BLOWN flag (+0xC bit 0x80000, cheat.md/person_states.tsv row 19) Blast's own push uses, via the SAME
    push-velocity primitive (0x4E93F0), and only resumes once the universal physics step clears BLOWN on
    landing - confirmed at the exe level (resolves open-populous combat.md's own "[guess: ours does not
    slide on the ground]"/"ground sliding instead of SHOVE_LIFT" doubt: there is no ground-slide variant,
    it is a true lift-and-land knockback like Blast's)
hit(target, attacker, one_sided):                                                (0x4A39C0)
  strength(p) = max(32, FIGHT_DAMAGE_<p> × life / max_life), × BLOODLUST_DAMAGE_X when bloodlusted
  target.life -= strength(attacker)
  unless one_sided: attacker.life -= strength(target)                  (both hit at once)
  each one at life ≤ 0 dies (0x4F3190, killer = the other); stats[its tribe][1] += 1
join(person, fight)                                                    (0x51DDC0, 0x51DCC0)
  only a person of one of the fight's two tribes, never a firewarrior
  its tribe already has 3 or more there → replaces one of its own tribe with a lower rank
    (person table +0x17: brave, preacher, spy 1; warrior, shaman 2; firewarrior 3)
  else the first free slot; state 25
  then split (0x51DF90): both tribes with 2 or more people → the last of each leaves for a new 1-to-1 fight
    at the same place
```
- **Witnessing and joining a fight**: there is no free-standing "anyone within some fixed reach joins"
  rule - all six call sites of `join` are inside the attack/pre-fight/fight code itself. A person only notices a
  fight on its own **auto-attack scan rhythm** (the melee scan's "a fight controller to join" match category,
  flag 0x8 on the matched unit's state - re-derived this session, unchanged: states 1, 13, 17-19, 21, 30, 57, 58),
  which only runs while that person has no order, or an order whose kind is not in the no-scan bucket
  ("Auto-attack"); once a person is itself mid-attack (kinds 19/21, both no-scan) it stops scanning and only
  joins if its *own* target happens to already be the one fighting. What flag 0x8 itself means is still open:
  neither state 25 (fight) nor 29 (pre-fight) carries it, and several of its state numbers are reused with
  unrelated meaning by other unit classes, so it may be a loosely-reused generic table rather than a
  purpose-built "in combat" flag.
- **Melee ring order (kind 11, 0x519F10)**: a per-fighter order kind, traced this session, that is a close
  numeric match to the per-person state-25 machine just above - same shape (walk to a slot, then hold it, then
  a scripted move), and the EXACT SAME 12-unit arrival threshold for "reached my slot" - but tracked through a
  different pair of fields (the order's own sub-state byte +0xA9, not the person's state/sub-state +0x2C/+0x2D)
  and a different companion object: sub-state 0 (fresh) calls the SAME attack-order handler (0x51A2A0) kinds
  19/21 use, then (success) moves to 1; sub-state 1 walks to the unit's own +0x4F/+0x51 position (within 12
  units -> 2); sub-state 2 holds that position, facing around a shared companion object (allocated once per
  order group, class 10 **type 0xA** - not the documented pre-fight (10/9) or fight (10/8), a third,
  not-yet-cross-referenced controller type) and drifting back to sub-state 1 if it strays too far from a
  radius stored on that companion object (+0x72); sub-state 3 plays a type-specific move animation for an
  RNG-rolled duration (from the same per-type odds table, 0x59DF44, the disguise/building-visit order 0x43A4D0
  also rolls against) then reverts to 2. **Resolved this session**: pre-fight (10/9) and fight (10/8) are
  created by two dedicated functions, `start_pre_fight` (0x51E150) and `start_fight` (0x51DE60) - neither lives
  inside 0x51A2A0 itself, which is why the earlier search of that function's own body came up empty (see
  "Starting a melee" above for both). Kind 11's type-0xA companion is confirmed a genuinely separate, third
  object, not a mis-identification of either - what it's actually for (a melee ring recruiter staged before the
  real fight/pre-fight, something else entirely, e.g. a Guard Post sentry or CONTEXT.md's "Challenge" stage
  under a different internal name) is still open.
- The fight is a series of exchanges, not a kick/guard toggle: the attacker plays one of three attack moves and
  the target one of two hit reactions. Move 2 (anim 15, also the pre-fight kick) knocks a non-shaman target back;
  moves 2 and 3 trade blows (both lose health); move 4 lands without a return blow. A shaman is never knocked
  back in a fight and never uses move 3.
- **A fight is always one against several** (up to 5): joining and splitting keep one side at one person, who
  stands in the centre and takes every ring person's blows.
- Animations [exe]: `0x4D3FF0(person, action)` reads an object id from 0x5A6D50 `[action × 9 + type]`, and
  object `o` is the pair at 0x5A6858 + 4·o: (`VSTART` index × 8 → `+0x33`, draw class → `+0x3A`). So the
  `VSTART-0.ANI` animation is the first value / 8 (checked on idle 6/53, walk 5/77, pray 8, chop 11, flung 19/61).
  Types 2-6 share the body and differ by draw class (14-18, the outfit).

| Use | Action | Followers (types 2-6) | Shaman | Turns (frames from `VFRA-0.ANI`) |
|---|---|---|---|---|
| move 2 and the pre-fight kick | 10 | 15 | 57 staff strike | 6 (shaman 4) |
| move 3 (trade) | 8 | 13 | 57 staff strike | 7 (shaman 4) |
| move 4 (one-sided) | 16 | 25 kick | 69 kick | 7 (shaman 5) |
| hit (fight) | 9 | 14 | 53 idle | 4 (knocked), else 7 |
| kicked away (pre-fight) | 11 | 16 tilted (1 frame, held 2 turns) | 53 idle | 2, then the flight |
| taunt while waiting (0x4D4DA0, table 0x5A6ECA) | | 48, 49 or 50 | 53 idle | its frames (8, 9, 7) |
| running up, back to the slot | 1 / 5 | 5 walk / 9 walk with wood | 77 walk | |

- Timings: one turn per frame for every draw class used (0x5A6AFB[class] = 0; 1 for the firewarrior's, 2 turns
  per frame), so an attack is `frames` turns, counted on the direction-0 loop (`+0x33` = anim × 8; anim 15 has
  6 frames there, 7 in the other directions): a brave's exchange is 6-7 turns (0.5-0.6 s), a shaman's 4-5. An
  idle person in sub 1 attacks again at once if its opponent is ready, so the rhythm is about one blow per
  0.6 s per pair (estimate, not measured).

### Resuming a fight cut short by a push [exe]
TODO.md asked whether an attacker whose target is blasted out of reach chases it via a chained/queued order, a
dedicated pursuit state, or stored "last seen" data. Traced this session: **none of those** - it's simpler, and
falls out of two things already covered above working together.

1. **Nothing about starting or joining a fight ever releases a participant's own command group.** `start_fight`
   (0x51DE60), `start_pre_fight` (0x51E150) and `fight_join` (0x51DDC0) only ever change the person's *state*
   (to 25 or 29) and write the controller's id into `+0x9D` - none of them call `group_release` (0x4364D0). An
   attacker's original attack order (kind 19/21, "Order kinds and player commands") is still sitting in whichever
   slot it was given. It simply goes dormant: `order_execute` only runs for a person in state 0xA, and fighting
   means state 25/29 instead, so the order is paused, not cancelled, for as long as the fight lasts.
2. **Leaving the fight falls back to the person's own per-type default state - which, for an ordinary fighter,
   is state 0xA.** Every turn, state 25's and state 29's entire per-turn body (both reached through the generic
   per-state dispatch table, 0x4D3D18) is one call to 0x518560: if the person's own `+0x9D` still resolves to a
   live controller, nothing happens (stay). If not - dropped by the fight's own roster check (0x519A70, below)
   or by pre-fight ending - it returns the person's per-type fallback from the same table (0x5A7064) state 1's
   handler already uses for "what do I do with nothing assigned": types 2-7 (brave..shaman) fall back to
   **state 0xA**, i.e. straight back into `order_execute`.

Put together: a blast knocks the target out of the ring; next turn, the fight's own roster check (0x519A70,
called first thing by `0x518FB0`) notices it can no longer path back to the ring's own position (`0x450450`,
the same reachability helper formations use to drop a strayed member - this, not a raw distance constant read
anywhere in the function, is the traced identity of the "a fighter farther than some leash leaves" rule) and
drops it: its slot and its own `+0x9D` are both zeroed right there. On that unit's own next turn, `0x518560`
notices `+0x9D` is empty and returns it to state 0xA. `order_execute` resumes - with the SAME, never-touched
attack order, same target id - and the attacker just walks back towards wherever that target actually is now,
because that is exactly what an ordinary, uninterrupted attack order does. **It is the original order quietly
surviving the whole fight, not a new one.** A target with no order of its own (the common case) just goes idle
instead, since it had nothing queued to resume.

Not traced this session (ordinary attack-order behaviour, not fight-specific): how long/far the resumed order
keeps chasing before giving up on its own, if at all - that is whatever 0x51A2A0's own ordinary termination
rules already do for any attack order that can't reach its target, not a special case added for this.

**This "orders pause, they are never cancelled by a forced state" pattern is not Fight-specific - it is how the
original's state machine works in general, traced further this session.** The state-transition mechanism itself
(every "set this person's state" site in the exe: `push unit; call 0x4ED6F0; mov state; push unit; call
0x4ED640`) has no generic "forget your plans" step at all: `0x4ED6F0` (always called first) is a confirmed no-op
(a single `ret`), and `0x4ED640` only dispatches into the NEW state's own entry case - there is no shared,
state-agnostic cleanup anywhere in this pair, by design or by omission. Each state's own entry case resets only
what it specifically needs to - **exhaustively confirmed this session for both forced states, not just inferred**:
person state 26 ("scorched by a blast", the forced panic run, `0x4D2D74`) and state 31 ("on fire", `0x4D8FC0`,
which turns out to run the exact same forced-random-run setup as panic, not just damage-over-time as this doc
previously had it) were each read start to finish. Between them they touch: a cosmetic per-type prop, physics
flags (`+0xC`/`+0x10`), speed, a heading roll, a duration timer, and a "clear my own selected-UI highlight" call
(`0x445750`, also read in full - confirmed to only touch `+0x7A`/`+0x14` selection flags and UI-selection globals).
**Neither one anywhere touches the person's own command-group slot (`+0x9B`/`+0x8B`/`+0xA6`) or calls
`group_release` (`0x4364D0`)** - the same slot Fight leaves alone. So this is no longer an inference from Fight's
own proven behaviour alone: **the original's forced-interruption states (Fight, Panic, and On-fire, all three now
independently confirmed) pause a person's current task, they do not cancel it** - the task resumes automatically,
unmodified, the moment the person falls back to its per-type default state (table `0x5A7064`, the same one
`order_execute`'s own fallback and state 1's idle hand-off both already use). `person_states.tsv`'s own rows 26/31
carry the full citation.

**Our own `Unit::panic`/`Unit::catch_fire` (`unit.rs`) both call `drop_plans()`** - a full cancel: route, planned
destination, teleport target, pending spell, every "go do X" field (`to_fire`/`to_tree`/`to_wood`/`to_house`/
`to_shrine`/`to_vehicle`), the order queue, the patrol list and any work assignment, all cleared outright. This is
now a confirmed divergence from the original, not just a suspected one: a person who panics or catches fire in
the original keeps its current order queued, exactly like a fighter blasted out of its ring, and resumes it
unprompted once the forced state ends - ours instead sends it back to a genuinely blank slate. (One thing already
right: `catch_fire`'s own forced run, `run_in_panic` applied for the whole burn, already matches the original's
newly-confirmed on-fire-forces-a-run behaviour - only the `drop_plans()` call is the actual gap.) `Unit::die` calling `drop_plans()` is unaffected by this - a dead person has nothing to
resume, and the original's own universal death state (3) does push the body onto the spirit-rise handoff and
otherwise tear it down, so clearing everything there is correct either way. See TODO.md "Units" for the concrete
follow-up.

### A blasted person fighting back [exe, measured]
TODO.md asked whether getting hit by an offensive spell (Blast specifically) makes an otherwise-idle person fight
back against the caster, the way a struck firewarrior does, or via some other "remember who hit me" mechanism.
Watched live this session with `pyramid_fight_watch.py` (follows a person's state/order fields for turns after any
life-loss or newly-set BLOWN flag): **there is no such mechanism, and the question's own guess was right** - it is
nothing but the already-documented generic Auto-attack scan (`0x4D4690`, above) running into a person who happens
to have landed near an enemy.

Trial: a tribe-1 brave (person state 1, flags `+0xC` bit 0x80000 = BLOWN) was hit by two separate Blast casts.
- First cast: 2 damage ticks (-50 each), tumbling (person **state 19**, substate cycling through its flung/landing
  sub-poses - not previously catalogued, see `person_states.tsv`), lands with no enemy nearby. It then sits idle
  for ~90 turns (7.5 s) doing nothing - no order, no target, exactly "a target with no order of its own just goes
  idle instead" from "Resuming a fight cut short by a push" above.
- Second cast on the same brave, ~90 turns later: 3 more damage ticks, tumbles again, and this time lands a few
  cells from an enemy shaman. Four turns after landing, the brave's **primary** order slot (`unit+0x9B`) gets
  populated with a fresh group, **kind 21** (`0x15`, "attack around that cell" - confirmed self-issued: the group's
  `flags` word is `0x30`, matching the doc's own "0x20 seen on self-issued auto-attack/scan orders"), its `target`
  field a packed **cell position** (`0x404f8fe`), not a unit id - matches "Auto-attack"'s own wording exactly: the
  scan targets a cell, not a remembered attacker. One turn later the brave's resolved target (`+0x89`) becomes the
  shaman's own id, state goes to 10 (`order_execute`), and it walks straight to her; by turn 20 it is in a fight
  (state 25) and dies in it ~170 turns later (state 3, "death"), having done comparatively little damage back
  (the shaman's `LIFE_SHAMAN` dwarfs a brave's, confirming "Shaman has by far the highest HP" live).

So: **a blasted person's only path back into a fight is the same passive, rhythm-gated scan everyone always runs**
(the first cast's landing spot simply had nobody in range, the second one did) - not a spell-specific reaction, not
a stored "last attacker", and not targeted at the caster in particular: whichever enemy the scan's square happens
to contain first. This resolves TODO.md's open question for Blast; the same should hold for any spell that moves
or stuns a person without giving it an order (Lightning, Swarm, Whirlwind), since the mechanism is generic to being
idle-with-no-order, not Blast-specific.

### Pre-fight waits, settling and juggling [exe]
Traced 2026-12-08.
```text
attack order on a person, checked every 4 turns:
    target cell holds a building -> attack the building
    not within reach (224): if within 280 on both axes and the target has a fight link -> wait (below)
    within reach: target free -> start a pre-fight with it
                  target in a pre-fight -> wait beside the duel
                  target in a fight -> re-resolve the target (its fight controller)
wait beside a duel: speed 0, a timer of 8 turns (a random look-around every 32 turns)
    each turn: the duel is no longer a pre-fight, or the timer ran out -> rescan around itself for a target:
    a fight controller -> walk to it and join within 224 (join fails -> give up); a person -> chase again
a pre-fight becomes a fight only through its own second-approach step, never through a third party
candidate filter (auto-attack scan and attack-order resolution):
    person: rejected when linked to a fight (pre-fight links are fine), inside something, being converted, or in
            a state flagged unscannable
    fight controller: a candidate only for lookers in a "can join fights" state and not inside anything
```
So there is no "challenge escalation" step: the third party holds beside the pair and joins once their own
pre-fight has become a fight.

A person returning to its standing spot (person state 19) walks with the wood pose (walk-with-wood) when carrying
wood and waits with the holding pose; 10 turns after arriving it drops all its wood at once: `ceil(wood / 100)`
wood piles (scenery 0xB) at its feet, each with sound 0x0B, in the same turn. A thrown carrier reaches this through
its type's default state after landing. Pushes have no immunity window: the blast and firebolt push code never
tests the blown flag, so a person can be re-pushed indefinitely (only the velocity caps limit it).

### Tumbling and ground recovery (person state 19) [exe, measured]
Traced this session, following up on "A blasted person fighting back" above: state 19's dispatch-table entry
(`0x4D36F1`, trampoline) leads to its real body, **`0x4D73E0`** (not previously catalogued; Ghidra's own function
range for this address, ending at `0x4D80B9`, is wrong - a different, unrelated function, the death/spirit-rise
record push also used by state 3, actually starts at `0x4D7FD0`, well inside that claimed range).

- **No velocity, height or gravity field (`+0x49`/`+0x4B`/`+0x4D`/`+0x41`) is read anywhere in this function.**
  Confirms the actual ballistic flight (gravity, drag, friction, velocity caps - "Person physics", "Blast push and
  flight") runs entirely in the separate, universal per-unit physics step (`0x4E6D1D`/`0x4E6D6D`, already cited by
  `measure_blast.py`), independent of the per-state dispatch. **State 19 itself is the GROUND recovery choreography
  that runs once a blown/tumbling person has landed and physics has gone quiet - not the fall itself.**
- Its own sub-state (`+0x2D`) is a two-layer machine: an initial 0/1/2 arrival phase (checks the person's position
  against a reference point - probably where it's meant to end up standing - within a 48-unit, then a 216-unit,
  threshold on each axis) feeds into a second 8-way jump table for sub-states 3-10, matching exactly the substate
  values seen live in "A blasted person fighting back" (4, 5, 6, 7, 10 observed cycling for ~90 turns while the
  unit sat still).
- That 8-way machine picks a clear nearby resting cell (an 8-direction offset table, `0x895ED9`, indexed by a
  facing nibble, with a default at `0x895EF1`, added to a reference position and moved to via `0x4E9DD0` -
  the same low-level "place a unit" primitive used elsewhere) and waits short randomized timers (`+0x70`, 4-31
  turns, rolled off the shared LCG at `0x89D178` - the same generator used for ambient idle rolls elsewhere).
- **Correction (the live trial did not actually exercise this - caught after presenting it as settled): `+0x78` is
  NOT a trailing-effect counter - the Reference table above already documents it as a person's plain **carried
  wood** amount ("Wood fields"), an earlier draft of this note wrongly equated it with state 26's own counter
  (that one is `+0xA4`, a different field entirely). Read correctly, this handler's two checks on `+0x78`
  (threshold `< 1`) are simply "is this person currently carrying wood" - picking the matching Idle/Walk vs.
  holding-wood/Walk-with-wood pose pair (see the animation note below) so a wood-carrying brave still looks like
  it's carrying wood while it relocates. Separately, in the branch reached once the first wait timer expires with
  wood still carried (same `+0x78`), it spawns a small class-5 type-0xB debris effect once per **exactly 100**
  wood decremented from `+0x78` (the standard one-load unit, "Wood rules") until it reaches 0, playing a sound each
  time - read as **the person spilling/dropping its carried wood in a small debris puff per load** as part of
  settling, not a generic "effect burst" (the same `+0x78`-countdown-by-100-while-spawning-type-0xB-effects pattern
  also appears, unexplained at the time, in "Preacher conversion"'s sub-state 4 - almost certainly the same
  wood-drop mechanic there too, now that `+0x78`'s real meaning is pinned down). **Not actually observed live**:
  the one live trial (the brave above) never logged `+0x78`/wood, so whether this specific brave was carrying wood
  - and so whether the holding-wood pose or the wood-drop puffs ever fired for it - is unknown; a carrying brave
  specifically would be needed to confirm this branch live.
- **Animations, resolved this session from the exe's own static tables (not from the live trial - see correction
  above)**: this phase has no dedicated "lying down" sprite of its own. It calls the same generic per-person
  animation picker everything else uses (`0x4D3FF0(person, action)`, `[action × 9 + type]` at `0x5A6D50`, "Fight"
  above) with actions **1/5** (the already-documented Walk / Walk-with-wood pair, picked by the `+0x78` wood check)
  while moving to the picked spot, and **0/4** while settling - resolved directly from `0x5A6D50`/`0x5A6858`
  (cross-checked against the 7 already-confirmed action values in "Fight"'s own table, all matching exactly):
  action 0 is plain **Idle** (VSTART 6/53, already named), action 4 is **VSTART 10**, already named too ("standing
  still, holding wood", brave-specific) - both picked precisely when the person is carrying wood, not arbitrarily.
  So the visible read during this whole recovery window is most likely an ordinary standing/idle (or, if carrying
  wood, holding-wood) person that simply isn't taking orders yet, with a few dropped-wood debris puffs along the
  way if it had any - not a visibly prolonged "struggling on the ground" animation, correcting this write-up's own
  first-pass framing below and in units.md/TODO.md.
- **While grounded, every 32 turns it rerolls the shared LCG twice more** and, with roughly 13/32 odds, kicks back
  into sub-state 6, or with roughly 3/64 odds into sub-state 10 (both also setting flags `+0xC` bit `0x40000000`,
  the same bit cheat.md's live drowning trace already found set on entering the water-sink sequence - this looks
  like a general "lying/struggling" pose-variant bit reused by this handler, not a water-exclusive signal, but that
  is not confirmed independently here) - **this is why the live log showed substates wandering non-monotonically
  (4→5→10→5→6→7…) rather than counting through a fixed sequence**. **Corrected later**: these are not "still
  down" variants at all - sub-state 5 is ordinary standing, 6/7 a short shuffle, and 10 the bored pose
  (scratching, push-ups); the bit `0x40000000` is the generic "sub-state just changed" marker. State 19 is the
  standing-idle loop every idle follower ends in, which a landing person simply joins - see "Bored poses".
- A later sub-state (7, "getting up") rerolls a new facing and a fresh wait timer before looping back into the
  resting sub-states again, so a person can cycle through several more rounds of this before actually standing.
- **Exit**: two return epilogues at the function's end return a next-state value exactly like state 1's own
  per-type-default lookup (`table 0x5A7064`, `type*50 + offset 0`, same formula/table already documented for
  `0x4D3386`) - confirming state 19 eventually hands off to the person's ordinary per-type state (10 for
  brave..shaman) once recovery finishes, matching units.md's "back to Idle once on the ground and still". A third
  epilogue returns a fixed state `0x27` (39) for the shaman's own global debug-mode override, the same pattern
  already documented for `0x518560` and others.
- **Gap against our implementation** (units.md "Tumbling"): ours goes straight from flung/off-the-ground back to
  Idle the instant it lands and stops moving. The original instead stays locked (no orders) for a visible stretch
  of time (tens of turns, longer with bad luck on the 1-in-several rerolls) while it picks a clear spot and settles
  - visually an ordinary Idle/Walk/holding-wood person, per the animation note above, just unresponsive - before
  resuming its ordinary per-type behaviour. Worth adding as a short, randomized "locked, settling" grace period
  rather than an instant recovery; no new animation asset is needed for it. See TODO.md.
- **Traced this session, following a question about whether this is specifically about avoiding landing on a
  building**: `0x4D5420` (the "is this candidate spot OK" check, called from the sub-state-3 case above) does
  **not** check for buildings at all - it walks the candidate cell's own per-cell linked list (`0x8A03E4`) filtering
  strictly for CLASS-1 (person) entries, checking only (a) the per-type terrain-climbability limit
  (`WALK_ALT_DIFF2`, movement-profile table `0x5A7B90+0x10`, the same field "blocked (stuck on terrain)"/state 33
  already uses) against the candidate cell's height, and (b) whether another living person is already claiming the
  exact same resting spot (same stored target word, same facing group, not itself). A building (class 2) sitting
  on that cell is invisible to this particular check - it only ever matches/skips over class-1 entries.
- The OTHER untraced function from the initial arrival dispatch, `0x4D5120`, is more involved and does surface one
  new, unconfirmed lead worth flagging: it reads a per-CELL linked-list HEADER flag (`[cell_list_head+0x1]` bit
  `0x2`, not a per-object field) and, when set, re-places something via `0x4044B0` (the same cell-linked-list
  placement primitive "Preacher conversion"'s success path uses) before continuing - plausibly "this cell is
  occupied by something solid" (a building footprint is the obvious candidate, but scenery or a different unit
  class would fit equally well), not confirmed either way this session.
- **Resolved, same session, by tracing the physics/landing step itself ("Person physics" below): landing on a
  building gets no special handling at all.** `ground(pos)` (`0x44E940`) is a pure terrain-mesh height
  interpolation with no building/class check anywhere in it - a cliff is handled correctly as steep terrain (same
  function), but a building sitting on the cell is simply invisible to it. So a thrown person lands at raw ground
  height there regardless, same as open ground; this state's own spot-picking logic (confirmed above, person-only)
  was never going to be the place building-awareness lived, and now neither is the landing step - there just isn't
  any. Not
  traced further this session: the exact semantics of the two closeness thresholds (48/216 units) and what the
  "reference point" they check against actually is (a pre-fall position? a nearby clear cell picked at the moment
  of landing? not confirmed), the precise facing/sprite calls (`0x4EA460`), the new cell-header flag `0x2` lead
  above, and whether `0x895ED9`'s table is shared with any other "pick a free adjacent cell" code elsewhere in the
  exe.

### Preacher conversion ("soul convert") [exe, measured]
**Correction this session, replacing the previous model below almost entirely**: the earlier draft assumed a
struck preachee passed through person state 3 ("struck") before reaching state 23 (the conversion roll), and that
state 24 was conversion's own "building occupant" variant. Both are now disproven by direct, independent reads:
state 3 is `0x4D5CF0`, which is reached only from the universal life-step (`0x4D43A0`, life ≤ 0) and is ordinary
**death** (the spirit-rise controller every death gets, not preach-specific - see "Combat"'s own 10/0xC row, which
needs the same correction); state 24 is `0x4D8E40`, confirmed this session (exhaustive search for every literal
"set state to 24" in the exe) to be **Whirlwind's own lift state and nothing else** ("Whirlwind mechanics"). State
23 is entered directly, with no state-3 step in between, by a dedicated scan function - traced this session.
```text
preacher_strike_scan (0x43ABF0), fn(striker, radius_byte, out_angle_ptr) -> bool found, called from
  order_building_approach (0x43A4D0) on an RNG-roll success (same substate-4 roll "Auto-attack" already documents,
  odds table 0x59DF44 by type) - and order_building_approach is NOT preacher-specific: it is the shared handler
  for order kinds 17, 31 AND 32 alike, with no attacker-type branch anywhere in it (re-verified this session)
  kind 32 "preach here" (corrected 2026-12-08: issued at the preacher's own position, not a building visit):
  issued only by preacher_auto_scan, which DOES check
    `self.type == 4` explicitly before considering it - this one IS preacher-exclusive
  kind 31 is NOT the disguise command - **correction, a later session**: the earlier draft of this row attributed
    its issuance to 0x4D6F90; that function is unrelated (person state 17's own on-enter handler, never calling
    `order_set` at all). Disguise itself turns out to be a wholly separate mechanism from this whole kind
    17/31/32 strike-scan family - see "Spy disguise and infiltration" for the real one (`0x4DE760` and friends).
    Kind 31 itself still exists and still shares this handler and strike scan with 17/32; what issues kind 31
    specifically, and under what name/purpose, is open again (not re-derived this session).
  kind 17: issued by 0x43B790, itself called from an untraced per-tribe/per-candidate dispatcher (0x4CE2C0 - now
    partly traced, see "Spy disguise and infiltration" for its SPY branch; its preacher branch, which issues kind
    17 here, is still untraced), AND (as kind 17's own default, see 0x4DEFF0) by a preacher-gated function reached
    from `init_unit_class_1` (0x4D2740, a per-new-state hook, dispatch key not fully traced) - neither issuer's
    own trigger condition was pinned down this session
  scans an expanding square of cells around the striker (same per-cell "other object" list "Terrain land
    colour"'s shadow code also walks) for a class-1 (person) candidate passing every one of:
    a per-type table (0x5A7090 byte+0, stride 50/type, bit 0x20) - **correction, a later session: read three
      independent ways directly from the exe (a raw file read, `objdump -s`, `od`), all agreeing**: set for
      brave/warrior/spy/firewarrior, CLEAR for wildman/preacher/shaman/angel - the OPPOSITE of this row's own
      earlier claim (preacher/firewarrior only), which did not survive a cross-checked re-read. So the scan's
      real targets are ordinary followers plus firewarrior, never preacher/shaman/angel/wildman - consistent
      with, not a contradiction of, this conversion model (any ordinary follower, never a preacher/shaman)
    not the striker's own tribe; a per-state table (0x5A6F79, stride 5/state, bit 0x20); a tribe-relations
      bitmask (table 0x9608B6, by striker tribe then candidate tribe) unless either tribe is 0xFF or they match;
      candidate +0x16 bit 0x8 clear; candidate +0x9F == 0 (not already claimed by another striker); a
      disguise-aware tribe-match check (0x4DE7B0 - corrects this row's own earlier "mutual shield check" guess:
      it is the same spy-disguise-aware "does this count as tribe X" test "Spy disguise and infiltration"
      documents, applied here to exclude a candidate - genuine same-tribe or a settled disguised spy posing as
      one - that already counts as the striker's own tribe); candidate +0xE bit 0x10 clear (not already being
      removed)
  first candidate to pass: **struck immediately** - set candidate state to 23 (0x4D83B0), seed candidate +0x89
    with the striker's own id (the "who's affecting me" reference read back below); if the candidate's own tribe
    is 0 (the human player) also raises a camera-alert marker (global flag 0x89DB05 bit 0x80000000, position word
    0x98CECC); notifies both tribes (0x431EA0, mode 2 - mode 1 is a fight starting, "Combat")
  no candidate struck, kind 32 specifically, and the wait timer (+0x70) exceeds 32 turns: calls 0x43AEC0 (a
    sibling scan) which instead REVERTS any OTHER nearby person already in state 23 back to its default state -
    a stuck-roll cleanup, plausibly for when the original striker died or walked off mid-roll

state 23 (0x4D83B0), the candidate while a roll is in progress; `+0x89` the striker, `+0x70` the timer:
  abort (idle) if the striker is gone, or not carrying out an order (state != 0xA/10) and not in state 0x21/33
    (**correction, separate session, now fully confirmed against live play**: this is NOT "itself preaching" as
    previously guessed - it is a unit whose walk got physically BLOCKED by terrain its own type can't climb
    (user-observed: a unit visibly halts arms-up on a slope, then starts losing life after a while - matches
    exactly). The real trigger: the generic movement-step helper (0x4EA920, used for ordinary walking everywhere,
    not preach-specific) calls a blocked-step check (0x4EA970, almost certainly the per-type `WALK_ALT_DIFF2`
    terrain-height-difference test) and sets a flag (`unit+0x13` bit 0x10) when a step can't go through;
    `order_execute`'s own shared tail reads that exact flag and transitions the unit straight into state 33 instead
    of continuing its order. State 33's own per-turn body then runs a tribe-scaled grace timer before periodic life
    loss kicks in (56 every 8 ticks), while trying up to 8 waypoints to find a way out - see person_states.tsv's own
    state-33 row for the full trace. The precondition most likely just means "carrying out an order (10), including
    this transient blocked-by-terrain state (33) it can momentarily fall into mid-approach" - the striker doesn't
    need to be doing anything preach-specific to pass this check, just not idle or busy elsewhere); **then
    independently requires the striker's own active
    command-group kind to be
    0x11/0x1F/0x20 (17/31/32)** - confirmed this session to be the exact same three kinds preacher_strike_scan's
    own caller handles, with no person-type check anywhere in this function either. **Re-read in full this
    session** (chasing `0x43AEC0`, see below): the striker's "active command-group kind" is resolved as the
    primary group reference at striker `+0x9B` if nonzero, else a secondary-group array at striker `+0x8B`
    indexed by a byte at striker `+0xA6` (the same `+0x8B` slot the command-group assign helper, `0x436D00`,
    documents as its own "primary or `+0x8B` slot" choice). Also requires striker `+0x5F == 0` - this is not an
    unidentified field, it is the striker's own WALK SPEED (already in "Unit record": "walk speed `+0x5F`") -
    i.e. **the striker must be standing completely still** for a roll to even be attempted, matching the
    in-game picture of a preacher stopping in place to preach rather than converting on the move.
  every turn: timer -= 1
  timer < 0, OR the candidate's own tribe has the "no breeding" flag (tribe +0x941 bit 6: set for, at least,
    wildmen) which forces a roll every turn regardless of the timer:
    (the timer was armed when the candidate entered state 23: PREACHEE_CONV_FREQ halved, or the full FREQ when
      the tutorial flag 0x89C668 & 0x4 is set, jittered by the pop3 PRNG by ± FREQ/16 turns; FREQ is 200 from the
      shipped constant.dat, the exe's built-in 500 is overwritten at load - measured 2026-12-05, see below)
    roll: success if rng() % PREACHEE_CONV_CHANCE (constant.dat 3, exe built-in 5) == 1, or the tutorial flag
      0x89C668 & 0x4 is set, or the candidate's tribe has the bit-6 "no breeding" flag (both make every roll
      succeed)
    roll failed → rearm the timer at the full PREACHEE_CONV_FREQ ± FREQ/16 (never halved), and continue running
      the sermon's own "being preached to" animation sequence below (0x4D880A) - **this never escalates to combat**,
      see "The sermon's candidate sub-state (0-6)" just below
    roll succeeded:
      the striker's tribe is at its population cap (tribe +0x89DAE5 array >= 200, "Village growth") and the
        candidate's tribe does not have the bit-6 flag → nothing happens this turn, try again later
      else → (corrected 2026-12-08: this push is a creation-parameter record, not a visual; see "Sermon and
        wildmen timings") queue a trailing visual (particle list, the shared creation-parameter queue) at the
        candidate's position; spawn a person of the candidate's own type in the striker's tribe, at the candidate's
        position,
        with a random short-range offset and a movement-profile-scaled random speed; copy the striker's facing
        bits; play a sound (0x48A050(striker, 5, 0)); spawn a class 7 type 0x3A ("soul") effect at the striker's
        position and link it to the new person (`+0x72` = the new person's id, presumably so the effect's own
        per-turn routine flies the sprite from the striker to the new body - not traced)
      destroy the candidate (0x4D4B50) either way once a roll has succeeded this check
```
#### The sermon's candidate sub-state (0-6) [exe]
Every tick that does not end this check in a successful roll (whether the timer hasn't expired yet this tick, or
it has and the roll itself failed), `0x4D83B0` falls through to `0x4D880A`, which re-arms the timer (above) then
runs a SEPARATE 0-6 sub-state byte on the candidate (own field, independent of person state 23 itself) that
choreographs the visible "being preached to" sequence - confirmed this session to never include any order-set,
attack call or fight-related state write anywhere in it:
```text
0: walk to a spot near the striker (direction from the wrapped striker-candidate delta; on failure, falls back to
   the candidate's own per-type default animation and stays at 0) → 1
1: rhythm gate, runs only on even ticks (`+0x2E` bit 0, the ordinary `class_counter` field, NOT a disturbance
   flag - see the correction below); on a tick it runs: wait for arrival within 112 units on both axes, then
   snap into position facing the striker and spawn a placement visual, or reset to 0 to retry the approach calc
2: compute and lock a facing angle toward the striker (`+0x57`); hold still → 3 (same tick)
3: rhythm gate, runs only once every 16 ticks (`+0x2E & 0xF == 0`), AND a 50% RNG coin flip within that tick;
   on pass, start a per-type "listening" animation and arm a countdown → 4
4: wait out the countdown; once it expires, start a second per-type animation and spawn a looping burst of
   small visual-effect objects at the candidate's own position (one every few ticks, via the SAME alloc_unit
   the conversion success path itself uses) → 5
5: steady "just keep listening" loop (literally the function's own do-nothing tail) - unblocked only by the
   independent roll above eventually succeeding (conversion), or state 23 being left some other way
6: rhythm gate, runs only on even ticks (same `+0x2E` bit 0 as sub-state 1); once arrival/settle conditions are
   met, finishes cell-placement bookkeeping and reverts the candidate to its per-type DEFAULT behaviour state
   (table 0x5A7064, the same per-type fallback table every other "done" state in this codebase uses) - this is
   also exactly what happens at every other exit from `0x4D83B0` (striker gone, busy fighting, or no longer
   running an order kind 17/31/32 approach): a plain revert to ordinary behaviour, never a forced attack order
```
**Correction, confirmed live this session (`preachwatch5.py`, `DIAG8.TXT`, ~760 turns of logged activity, 70+
sermons watched end to end)**: candidate `+0x2E` bits 0-3, which an earlier read of this session called an
"interrupted" flag that aborts the sub-state machine for a tick when set, is NOT a disturbance flag at all - it
is the ordinary per-unit `class_counter` field already documented elsewhere in this doc ("Unit record", `+0x2E`,
"+1 per turn for every unit whose state is not 0"). Live proof: watching it on every tracked candidate, every
"cleared" reading is exactly 0 and every "set" reading is exactly 1, the gap from clear to the next set is
ALWAYS exactly 1 turn, and the gap between consecutive sets is 16 turns in 309 of 330 measured cases (the rest
are small multiples of 16, from gaps while a candidate wasn't being tracked) - textbook evidence of a counter
that increments by 1 every turn and wraps mod 16, not a flag that toggles in response to an event. So
`test [candidate+0x2E],0x1`/`0xF` in sub-states 1/3/6 are plain **rhythm gates** (run this step only every 2, or
every 16, ticks), the exact same `class_counter & mask == 0` idiom "Auto-attack" and others already document -
there is no disturbance-detection mechanism inside this sub-state machine at all.

**Settles a long-open question: a failed conversion roll never falls back to melee combat against the striker**
[game, the user's own account re-tested against this trace: "if the preaching doesn't pass it's then close range"
is NOT what the code does]. Nowhere in this sub-state machine, nor in any of `0x4D83B0`'s other exits, is there a
call into the order system or a write of a combat-related state; every exit is either a no-op/retry, a further
choreography step, or a revert to the candidate's own ordinary default behaviour. This matches two independently
traced facts elsewhere in this doc: `0x51D0B0` (firewarrior/angel ranged scan) and `0x4DB980` (Angel of Death's
hunting AI) both explicitly SKIP any candidate currently in state 23 from their own targeting - state 23 reads as
structurally excluded from THEIR combat consideration, not a gateway into it.

**However, live data shows state 23 is NOT a blanket combat immunity**: of 71 sermons that ended during the
`DIAG8.TXT` capture, 8 ended in a direct transition to person **state 29 (pre-fight)** and 1 to **state 3
(death)** - the candidate was pulled straight out of state 23 into ordinary melee or killed outright, with no
state-10 "default" step in between. The remaining 46 reverted to the ordinary default (state 10) and 8 vanished
entirely (conversion success, see "Numbers confirmed live" below). **This resolves the open question below about
`0x51C4C0`** (the generic attacker-eligibility path used by anyone except a preacher or firewarrior): unlike
`0x51D0B0`, it does NOT exclude state-23 candidates - an ordinary brave/warrior/spy/shaman attacker can engage a
mid-sermon candidate directly, dropping it out of state 23 into pre-fight. This is very likely the real mechanism
behind the user's original account ("if the preaching doesn't pass it's then close range combat"): not the
*sermon's own failed roll* escalating to melee (confirmed false above), but a **third party attacking the
candidate while it's mid-sermon**, unrelated to whether any conversion roll on it is currently succeeding or
failing.

**Numbers confirmed live**: all 8 conversions (candidate vanished, not reverted) happened at exactly `timer == -1`
(i.e. the very tick the resist timer crosses below 0 and a roll is attempted), independent of the candidate's own
sub-state - 7 of 8 from the steady sub-state 5 ("just keep listening") and 1 from sub-state 3 (a candidate stuck
retrying its listening-animation roll for ~100 turns) - confirming the success roll is entirely independent of
how far the 0-6 choreography has progressed, exactly as the static read above describes.

**`0x43AEC0` re-read in full this session, confirms the original description, does NOT just reset sub-state**:
it scans an expanding square of cells around the striker (same `0x8A03E4+0x6` cell-list convention as elsewhere)
for a DIFFERENT class-1 person whose own tribe differs from the striker's, type is not 4/7 (preacher/shaman), and
whose state is exactly 23 - i.e. exactly "some other stuck conversion-roll candidate nearby", matching the
existing description. On a match (after a guard call to `0x4E9B40`, not traced, and an "not already being
removed" `+0xE` bit-0x10 check): saves the candidate's current state into `+0x7D` (the SAME field "a fight/
pre-fight controller saves the state you had on entering" documents elsewhere, reused here too), then runs the
exact generic `set_state`-style sequence (`0x4ED6F0` remove-from-list, write the per-type default from table
0x5A7064 into `+0x2C`, `0x4ED640` re-add-to-list) - this is a full eviction from person state 23 to the
candidate's own ordinary default behaviour, byte for byte the same pattern `0x401B10` uses elsewhere. It never
touches `+0x2D` (the sub-state byte) directly at all.

This means the live-observed "sub-state resets back to 0 while still counted as state 23" (27 cases, mostly
several candidates under the same still-live striker) are NOT `0x43AEC0` resetting a sub-state in place - they
are most likely a full evict-by-`0x43AEC0`-then-immediately-re-struck-by-the-same-preacher's-own-scan cycle that
completes within a single turn: `preachwatch5.py` only samples once per turn boundary, so a candidate leaving
state 23 and re-entering it (sub-state 0) within that same turn is indistinguishable in the log from a plain
sub-state reset. This fits the data better than a hidden in-place reset: the SAME striker id is present before
and after in nearly every case, consistent with one preacher managing several claimed listeners and periodically
cycling a stuck one back out (via `0x43AEC0`) and a fresh one back in (via its own `preacher_strike_scan` pass
moments later), both inside one 83 ms turn.

- **Numbers, corrected 2026-12-05 [file, exe, measured]**: the shipped `levels/constant.dat` sets
  `PREACHEE_CONV_FREQ = 200` and `PREACHEE_CONV_CHANCE = 3` (its own comments describe the ± FREQ/16 jitter and
  the 1-in-CHANCE roll per FREQ); the exe's built-in 500 / 5 are only
  the pre-load defaults and never apply in play (read live: 200 / 3 at `0x5AA500`/`0x5AA504`). At 12 turns/s:
  - normal play: first roll 100 ± 6 turns (8.3 s) after the strike, then every 200 ± 12 turns (16.7 s), 1 in 3
    each: on average 3 rolls, about 500 turns (42 s) per conversion; instantly for a wildman or any other member
    of a "no breeding" tribe.
  - tutorial (`0x89C668 & 0x4`, set only by the tutorial / level 79 and level 54): the first timer is NOT halved
    (200 ± 12) but that first roll always succeeds - every listener converts exactly when its first timer runs out.
  - Measured live in the tutorial's preacher step (one preacher, three warriors, pop3-rev
    `mesurements/preach_tutorial.log`): all three were struck in the same 2 turns as the preacher stopped next to
    them, armed 187 / 192 / 208, and converted 189 / 194 / 210 turns later (timer + 2: one turn to reach -1, one
    for the new person to appear) - 15.8 to 17.5 s, the last 17.6 s after the preacher arrived. Each convert is a
    new id of the same type in the preacher's tribe, at the listener's spot.
  - So the tutorial is not "accelerated" beyond guaranteeing the roll; a reimplementation still on 500 / 250 / 5
    is about 4.5 times slower than real play on average (2 250 turns, 3 min 7 s per conversion) and ~11 times
    slower than the tutorial.
- A converted person keeps its original type (a converted warrior stays a warrior, in the striker's tribe), not
  the striker's own type.
- **Former "open contradiction", now RESOLVED [exe, measured]**: an earlier session read the per-type target
  table above (0x5A7090 bit 0x20) as "only enemy preachers and firewarriors can ever be struck into state 23",
  contradicting `combat.md`'s own `may_preach` rule (ordinary followers, never preachers/shamans, from the user's
  confirmed account of real play). A dedicated live watcher (`preachwatch4.py`, tracking GONE/NEW unit ids per
  turn by type/tribe/position rather than assuming a same-id tribe flip) caught 7 clean conversions during real
  play: every one an ORDINARY follower (type 2 brave or type 3 warrior), exact position match, tribe flipped
  (enemy → the converting preacher's tribe), type preserved, e.g. `turn 16722: GONE #1749 tr3 type2 pos=0xdc710723
  <-> NEW #1074 tr0 type2 pos=0xdc710723`. The previous write-up here called this "settled" in favour of
  preacher_strike_scan/state 23 and declared the table 0x5A7090 bit 0x20 reading "the wrong one" - **that
  conclusion is itself wrong, found by a later session that went back to re-verify it.** Two independent checks
  this session both confirm the ORIGINAL static reading, not the live-data override: (1) the raw table bytes at
  0x5A7090 were read directly from the exe again (stride 50, byte 0, bit 0x20) - set ONLY for type 4 (preacher)
  and type 6 (firewarrior), clear for every other type including 2 (brave) and 3 (warrior); (2) an exhaustive
  exe-wide search for every literal `mov BYTE PTR [reg+0x2C],0x17` (the only way to write person state 23) found
  exactly ONE site in the whole exe - `0x43AD67`, inside preacher_strike_scan itself, reached only after that same
  type-4/6-only gate. **State 23 is therefore provably unreachable for a type-2/3 person - the 7 GONE/NEW
  brave/warrior pairs in `diag6.txt` cannot have gone through preacher_strike_scan or 0x4D83B0 at all**, whatever
  they actually are. The kind-33 player-issued preach order was re-checked as the other candidate and ruled out
  too (see its own bullet below - it never calls `alloc_unit` anywhere in its body). So **neither of the two known
  preacher mechanisms can produce what `diag6.txt` recorded**, not settled by either preacher pathway found so far.

  **Resolved in the same session, by chasing the "separate mechanism" hypothesis**: the real cause is **Hypnotism**
  (shaman spell 7, "Per spell" above), not preaching at all - a completely different mechanism that happens to
  produce an outwardly identical kill-and-replace signature. Traced end to end: `process_hypnotism` (0x50EA60,
  Ghidra-named, not catalogued before this session) scans a radius-3 area 5 ticks after cast via the shared
  "nearest-N selector" (`0x515E30`, already catalogued only as "invisibility, shield, bloodlust, hypnotism" with no
  detail); its eligibility predicate (`0x50EAB0`) accepts any class-1 person **except type 7/8/1 (shaman, angel,
  wildman)** - i.e. ordinary followers of ANY type, exactly where preacher_strike_scan's type-4/6-only table
  excludes them; its action callback (`0x50EB00`) is the actual "person now belongs to a different tribe"
  primitive - kill via the same spirit-rise handoff, allocate a new person of the SAME type under the new tribe at
  the same position, copy life/max-life/carried wood across. This is a byte-for-byte match for every clause of
  this document's own pre-existing "Per spell" 7 entry ("the `HYPNO_NUM_PEOPLE` nearest persons of other tribes
  (not wildmen, shamans, angels) are recreated in the caster's tribe... then return... if their tribe is gone, they
  stay... ghosts are destroyed") - that entry was previously derived from file/constant analysis only; this session
  found the exe code implementing it and had simply never cross-referenced it against this section's own open
  contradiction. The "return" and "tribe gone" halves are `0x4D92B0` (already catalogued, but only as a 1-line
  guess before this session - see its own row): it re-fires the same kill-and-replace back to the person's
  original tribe once a per-new-record countdown (`+0xAC`, seeded from constant `0x5AA4F4`) expires, unless a
  per-tribe wipeout table (`0x89DB11`) shows the original tribe is gone, in which case the change is cancelled and
  stays permanent. **Bonus resolution**: `0x50EB00`'s own "ghosts are destroyed" branch tests `self+0x10` bit
  0x800 - the ALREADY-DOCUMENTED Ghost status (Unit record reference, "ghost +0x10 bit 0x800") - which is the exact
  same bit as the long-mysterious `candidate+0x11`/`striker+0x11` bit 0x8 this whole investigation kept running
  into without identifying (preacher_strike_scan bailing on a ghost striker; `0x4D4B50` spawning a special death
  effect for a dying ghost; `0x4D83B0`'s `0x4D850C` branch destroying a ghost candidate with no replacement) - all
  four are the same one rule ("a ghost has no real body to hand off"), not four separate mysteries.

  So: `combat.md`'s `may_preach` rule and the exe's type-4/6-only preacher candidate table were never actually in
  conflict - they describe two different spells (Hypnotism vs. the preacher's own conversion roll) that both
  happen to use the identical kill-and-replace idiom. `diag6.txt`'s 7 pairs were a Hypnotism cast (or several),
  not a sermon. The kill-and-replace mechanism itself (kill old record, allocate a new one under the new tribe at
  the same position, not an in-place tribe-byte flip) is shared code/idiom between the two spells, confirmed now
  from both sides. **A genuine implementation gap found along the way**: our own `hypnotism.rs`
  (`GameMap::change_owner`) does the tribe swap in place and resets health to FULL and carrying to 0, where the
  exe explicitly preserves the captured person's current life, max life and carried wood across the capture -
  flagged in TODO.md. **Bit 0x20's role no longer needs re-deriving**: the earlier suspicion that it "plausibly
  gates something equally unrelated to preach-targeting" only existed because the live data seemed to contradict
  it; now that the live data is explained by a different spell entirely (Hypnotism, above), there is no more reason
  to doubt the straightforward reading - bit 0x20 is exactly what it looks like, preacher_strike_scan's own
  candidate-eligibility gate (enemy preacher/firewarrior only). Read as a deliberate design split rather than a
  puzzle: the preacher's own subversion mechanic (kind 17/31/32, `preacher_strike_scan`) specifically targets an
  enemy's specialist defenders (preacher, firewarrior), while Hypnotism (a shaman spell, separate mana cost and
  cast) handles mass ordinary-follower capture - two different "join my tribe" tools for two different jobs, not
  one mechanic with an unreliable target table. This table is still not single-purpose in general: `fight_pick_slot`
  (`0x51DCC0`, "Fight") independently reads the SAME table's bit 0x40 for an unrelated purpose ("can this person
  type join a melee ring at all") - a different bit, a different per-type eligibility rule entirely, on the same
  50-byte-stride record.
- **Reopened, a later session: the table-0x5A7090-bit-0x20 reading above (preacher/firewarrior only) does NOT
  survive a more careful re-check, so the whole "two different spells, not one unreliable table" resolution just
  above rests on a byte read that was itself wrong.** `pop3-rev/docs/functions.tsv`'s own later session re-read
  the same table bytes three independent ways (a direct file read through the confirmed `.data` VMA/file-offset
  mapping, `objdump -s -j .data`, and `od -tx1` - all three agreeing, and the identical method independently
  reproducing this doc's own already-trusted `0x5A7076` building-damage-table values as a sanity check): byte 0 of
  the 50-byte stride is actually set for brave/warrior/**spy**/firewarrior and CLEAR for wildman/preacher/
  shaman/angel - the exact opposite of "preacher/firewarrior only" claimed above. The exhaustive single-call-site
  search for the literal state-23-setting instruction (`0x43AD67`, inside `preacher_strike_scan`, still the only
  place in the whole exe that writes state 23) is unaffected by this and still holds - state 23 genuinely has no
  other entry point - but what it actually proves is different: **`preacher_strike_scan` CAN strike an ordinary
  brave or warrior after all**, so it is a live candidate again for `diag6.txt`'s 7 GONE/NEW brave/warrior pairs,
  alongside Hypnotism. Whether that specific capture was one spell or the other (or both) is genuinely open again
  - a fresh live session correlating the capture's exact turns/positions against an actual Hypnotism cast (mana
  spent, `HYPNO_COUNT_X8` timer) would settle it; not attempted this session (no live access, static exe only).
  The Hypnotism mechanism itself (`0x50EA60`/`0x50EAB0`/`0x50EB00`, the ghost-bit unification, our own
  `change_owner` gap) stays correct and useful regardless of which spell produced this one capture - only the
  "therefore preacher_strike_scan is ruled out, and bit 0x20 needs no further doubt" framing is withdrawn.
- **Closed this session**: does preacher_strike_scan's candidate selection ever favour "whoever is currently
  attacking the striker", as opposed to pure proximity? No - re-read the whole scan loop (the expanding-square
  cell walk plus every per-candidate gate) specifically for this; nothing in it reads a candidate's own order,
  order target, or any "who's attacking me" back-reference. Selection is proximity (nearest eligible cell found
  first, radius capped by the caller's own `radius_byte` argument) plus the static eligibility gates already
  listed above, full stop - independent of whether the candidate is currently fighting someone else or not.
- Other open questions:
  - **Kind 17's own issuer traced, a later session**: `0x4CE2C0` is a per-tribe-member sweep (walks `tribe+0x881`'s
    linked list, the same convention `0x41CC20`/`0x4CB400` use), called from `0x4CCEB0` called from `0x4CB400`
    called from `maybe_ai_func_1` (0x4623E0, Ghidra's own guessed name) - **this whole chain looks like the computer
    AI's own per-tribe unit-management logic, not a player-facing or universal mechanic**. Per member: braves/
    warriors (and other types via a further unread branch) that pass a per-state eligibility check (table
    `0x5A6F79` bit 0x8) get an ordinary attack order (kind 19/0x13, via `0x43B540`); a PREACHER specifically
    (dispatched separately, `0x4CE43D`) gets kind 17 instead, gated by a per-unit flag (`+0x10` bit 0x40) and a
    resolved target position (`0x4F5770`, not traced) - reads as "go investigate/approach this position", a
    separate behaviour from the attack branch, not "attack" and not confirmed as "defend the building" either.
    `0x4DF0E0` ("preacher's extra check") gates whether a preacher instead falls through toward that SAME attack
    branch later in the same function. Still open: where the position/reference parameters threaded through this
    whole chain actually originate (an enemy sighting? an attacker reference?).
    **Resolved, a later session, tracing `maybe_ai_func_1` itself**: `maybe_ai_func_1` (0x4623E0) and its
    "decide a new goal" sibling (0x4625E0) are both called only from `process_tribe_2`'s own per-tribe turn
    processing (0x4615F0), and `process_tribe_2`'s own caller, `process_tribe_1` (0x461510, re-read this
    session), explicitly gates which per-tribe function runs on `tribe+0xC1F == 1` (the controller-type byte,
    see the Reference table and its own "Order kinds" subsection - 1 is computer/AI, 2 human, set once per
    tribe at level load by `clear_tribe`/0x42B660): a tribe with `0xC1F == 1` gets `process_tribe_2` (which
    ticks `maybe_ai_func_1`'s whole task-slot scheduler, 10 slots/tribe, 29 possible task types including this
    kind-17 dispatcher at task id 20); any other value (in practice 2, human) instead gets `0x4F6C20` directly
    as its ONLY per-turn work from this dispatcher, never `process_tribe_2`/the AI tick. (`0x4F6C20` itself, a
    per-building housekeeping pass unrelated to AI task slots, is not human-exclusive - `process_tribe_2` also
    calls it, near its own end, for the AI-tribe case; only the AI task-slot machinery above is gated.) **So
    a human-controlled tribe's preacher can never receive an unprompted kind-17 approach through this path at
    all** - it structurally only runs for computer-controlled tribes. A human player's preacher is left with kind 32
    via `preacher_auto_scan` (self-issued auto-attack/building-visit) only - **correction, a later session: kind
    31 is NOT the player's disguise command** (that attribution to `0x4D6F90` was wrong, see this section's own
    correction above and "Spy disguise and infiltration"), so what actually issues kind 31, and whether a human
    player's preacher ever receives it at all, is open again. `0x4CE2C0`'s own dispatch is itself also the AI's
    spy-tasking branch for a completely different purpose (arson, "Spy disguise and infiltration") - the same
    per-tribe-member sweep handles both, one case per person type. See `pop3-rev/docs/functions.tsv`'s rows for
    `0x461662`/`0x4623E0`/`0x4625E0` for the full scheduler trace.
  - still untraced: 0x5A707E (a per-type byte read on a model-variant branch) and the exact meaning of flag byte
    0x89C668 (many unrelated systems read other bits of the same byte, so it is unlikely to be preach-specific).
  - **Checked this session: the Ghidra project export (`backup/backup.xml`) adds nothing new to any open question
    here.** None of `preacher_strike_scan` (0x43ABF0), its sibling (0x43AEC0), state 23's handler (0x4D83B0), the
    player-issued preach order (0x43C7A0) or state 5's handler (0x4D6970) have a real (non-auto-generated) name or
    comment anywhere in the export - all four are plain `FUN_<addr>`, and the address ranges they cover carry zero
    `<COMMENT>` entries (checked directly). The one relevant cross-check it does offer: its independently-built
    `unit_type_person` structure (50 bytes, never actually applied to a data address in the export, so it's a
    standalone type recovery, not a placement) assigns real field names lining up exactly with this doc's own
    already-derived offsets into the person-type table at 0x5A7060 - `next_state` at +0x4 (the already-documented
    "0x5A7064" per-type fallback-state table used throughout this section and "Combat"/Whirlwind) and `flags` at
    +0x30 (this section's own preacher/firewarrior target-eligibility byte, bit 0x20) - folded into the reference
    table above. No bit-level names, no help on `candidate+0x11` bit 0x8, the 0x89C668 byte, or the kind-33/state-5
    reconciliation below.
  - **`0x4D850C` now fully resolved** (`test candidate+0x11,0x8; jne 0x4D87E8`): on a roll SUCCESS there are two
    distinct "no new unit" outcomes, not one, both read in full this session. (a) this bit set on the candidate
    skips straight to destroying it via `0x4D4B50` with nothing spawned - confirmed real code, but
    `candidate+0x11` bit 0x8's own meaning is still not pinned down (tested as a bail/exemption flag in at least
    three unrelated functions exe-wide - including preacher_strike_scan bailing on the STRIKER having it set - but
    never found being set at runtime anywhere; every direct write to this byte found this session is a whole-byte
    `mov`, mostly zeroing it, so it looks like a per-type/per-scenario value baked in at allocation rather than
    something toggled in play). (b) separately, just before the spirit-rise push: a per-tribe population counter
    at `[tribe*4+0x89DAE5]` is compared against `0xC8` (200) - at or over that cap, with the force-success tribe
    flag clear, the roll succeeds but NEITHER the old record is destroyed NOR a new one spawned (presumably
    retried on a later tick) - this is the literal mechanism and exact 200-head number behind this section's own
    "capped by the preacher's tribe population" line above, not previously connected to it. Neither path has been
    directly observed live (all 7 real conversions captured so far had a clean GONE+NEW pair), but (b) is now a
    fully understood, confirmed-to-exist mechanic either way, not just a hypothesis.
  - **This same per-tribe force-success flag is PopScript's `GIVE_UP_AND_SULK` switch** (`ai-scripts.md`): `ON`
    sets it - not a dedicated "surrender" flag, it also forces other level-script-dictated outcomes to succeed,
    this preacher-roll cap bypass among them - and calls one more function, `0x41CA10`, since traced to
    completion in a later session; `OFF` just clears it. **The wiki's "everyone retreats to guard the shaman"
    claim is debunked**: `0x41CA10` contains no order reassignment, movement command, group formation or retreat
    of any kind. It is instead a one-shot per-tribe cleanup/punishment sweep (full breakdown in `ai-scripts.md`
    "Other ON/OFF switches"): forced vehicle disembark for non-shaman followers, Angel-of-Death life-crippling,
    hypnotism-timer re-rolling (the normal countdown - `+0xAC`, seeded from `HYPNO_COUNT_X8`/`0x5AA4F4` at
    capture time, `0x4D92B0` ticking it down every 8 turns - is replaced wholesale with `8 + rand(0..63)`,
    uniform in `[8, 71]` steps, regardless of what was left), a ghost sweep, spy-disguise reveal, and "soul
    convert 2" coordinator teardown.
    A further session (checking every real `cpscrNNN.dat`, base game plus the Undiscovered Worlds expansion)
    found all 61 script call sites gated by one of two reused condition templates
    (`INT_MY_NUM_PEOPLE < 8 AND INT_MY_NUM_KILLED_BY_HUMAN > 10`, or `...BY_BLUE > 5`) and never sharing a
    conditional block with a `DO ATTACK` call anywhere - so there is no scripted "all-in attack when
    outnumbered" baked into this command either; where that pattern exists at all (e.g. `cpscr010`/level 1) it's
    a separate, unrelated piece of level script with its own threshold, not connected to `GIVE_UP_AND_SULK`.
  - the candidate sub-state 4 effect burst above (the "sermon's candidate sub-state" subsection) allocates
    `alloc_unit(class=5, type=0xB, tribe=0xFF, pos)` - class 5 is scenery, and `pop3-rev/docs/unit_types` lists
    scenery type 0xB as "wood pile". **Narrowed, not fully settled, in a later session**: `alloc_unit` (0x4ED8A0)
    itself has no per-class/per-type init dispatch at all (checked directly, reading it start to end) - it only
    allocates, zeroes, and stamps class/type/tribe/position, so there is no `init_unit_type_5` to check (that
    premise was wrong). The call site itself is more telling: it fires in a tight loop (while a counter at
    `candidate+0x78` stays positive, decrementing by 100 each time) producing a BURST of several of these objects
    in quick succession, each immediately re-positioned via `0x4EE580` (a generic "snap to the right cell" utility,
    not scenery-specific) and followed by `0x48A050(candidate, 0xB, 0)` (the same "play a canned sound/reaction
    kind" call used all over this codebase) - this is a rapid, linked, self-targeted particle/sound burst
    accompanying the "listening" animation, not a world-placed stockpile, and `tribe=0xFF` (no owner) is consistent
    with a transient effect rather than a real resource pile. Leaning toward "scenery type 0xB is overloaded" (a
    genuine wood pile at level load, the same type id reused for a short-lived visual when spawned this way) over
    "the catalog entry is wrong", but still not proven without either a sprite-selection check for `tribe==0xFF`
    scenery or a live screenshot of the actual burst.
  - the player-issued preach order (kind 33, the preach-order handler 0x43C7A0) walks the preacher up to its
    target and, on arrival, plays a sound (0x9F) on the target and sets the target's own state to 5, chaining its
    command group's kind 0x98 → 0x9B → 0x99 over 40 ticks; state 5's own per-turn handler (0x4D6970) reads as a
    generic "idle near a reference unit" behaviour and never writes the person's own state - this still looks
    unconnected to state 23/preacher_strike_scan, a third, separate preacher mechanism.
    **Re-read end to end this session, both this function and state 5's handler, instruction by instruction (all
    9 of 0x43C7A0's own sub-states plus its cleanup tail, and the whole of 0x4D6970) - confirms the disconnect is
    total, not a tracing gap**: neither function ever calls `alloc_unit`, writes person state 23, or issues order
    kind 17/31/32 anywhere, and state 5 itself is a short, self-expiring 40-tick "face the preacher, play an
    idle-fidget animation from the per-type odds table (0x5A7067, already catalogued under "0x5A7064's" own row)"
    state with no re-arm - once its own `+0x70` timer or the preacher reference runs out it unconditionally reverts
    to the candidate's per-type default (table 0x5A7064), regardless of anything else, exactly like every other
    "give up" exit in this document. Two more findings from the same pass: (1) `preach_order_handler`'s target
    validity check only requires `target+0x2A` (`unit_class`) to be nonzero, never checking for class 1 specifically,
    and its own sub-state 2→3 gate reads `target+0x96`/`target+0x9A` - the same occupant-count/capacity pair
    documented elsewhere as a BUILDING's own occupancy fields - so the kind-33 order's code path is shared,
    unconditionally, with a "preach at a building" target, not a person-only mechanic requiring a separate branch
    (the long-flagged "building variant" TODO item is this same function, not a separate one, though the exact
    gameplay meaning of that occupancy check as applied to a building target is still unconfirmed); (2) the moment a
    target is actually pushed into state 5 (both at sub-state 8's own write and in the cleanup tail's unconditional
    fallback), `target+0xA7` is also set to `0x28` (40) - the same generic "busy" field this document's own open
    questions list elsewhere ("What 'busy' means (unit+0xE bit 7, unit+0xA7)") has never pinned a concrete setter
    for; this is the first confirmed write site found for it.

    **The actual reconciliation, found this session by chasing the OTHER side - what calls `preacher_auto_scan`
    (0x51E7B0, kind 32's issuer) and when**: `preacher_auto_scan` is reached from the generic per-person
    auto-attack rhythm scan (`0x4D4690`→`0x4D4723` for a type-4 unit, already catalogued at 0x4D4690's own row,
    re-read this session for this specific question) which runs for EVERY person every eligible tick regardless of
    its current order - **it is not gated on being idle**. Inside the preacher branch, it skips calling
    `preacher_auto_scan` for exactly one case: the preacher's own active (primary, else secondary) command group has
    kind 0x11/0x1F/0x20 (17/31/32) AND a flag bit (`self+0x76` bit 0x40, setter not traced) is set; for every other
    active kind - including 33 - it calls `preacher_auto_scan` unconditionally. **So a preacher running the
    player's kind-33 preach order keeps getting `preacher_auto_scan` evaluated on it every eligible tick, exactly as
    if it had no order at all.** `preacher_auto_scan` itself consults a second, previously-uncatalogued check,
    `0x4DF140` (traced this session - see its own new row below) to pick between its two modes: that check returns
    true only when the preacher's active group is ALREADY kind 17/31/32, past its own first sub-state, and
    standing still (`+0x5F == 0`) - conditions a kind-33 order never satisfies (its own group kind is 33) - so a
    mid-sermon preacher always falls into `preacher_auto_scan`'s "mode B" (building-candidate only, per that
    function's own row). If `0x51F030`'s building scan finds an eligible candidate, `preacher_auto_scan` allocates a
    brand-new group and assigns it to the preacher's PRIMARY slot via `group_assign(preacher, group, slot=-1)`
    (confirmed from the raw push order at its own call site, matching `group_assign`'s already-documented
    `slot<0` → primary convention).

    **Refined this session, having now surveyed every `group_assign` (0x436D00) call site in the exe (41 total) to
    settle exactly what "pre-empt" means here**: `group_assign(unit, group, -1)` only releases whatever group is
    CURRENTLY sitting in the unit's own PRIMARY slot (`+0x9B`) - it never touches the secondary-slot array at all.
    The player's kind-33 preach order does not live in primary to begin with: **every "give this unit an order"
    path that isn't a self-issued autonomous scan - all 8 of the numbered player/spell order-issuing helpers at
    0x43B180-0x43BB54 (confirmed this session for all 8, not just the 2 previously spot-checked: every one reads
    its own `+0xA6` cursor, just reset to 0, and passes THAT as the slot argument), plus every other one-off
    order-issuing site found in this survey (spell effects, building logic, the per-tribe sweep at 0x41CC20) -
    targets a SECONDARY slot, overwhelmingly slot 0 after the universal "wipe everything first" idiom. The ONLY
    call sites in the whole exe that ever pass `slot=-1` (primary) are self-issued autonomous behaviour scanners:
    `preacher_auto_scan` and its direct siblings for other person types (the ordinary auto-attack issuer inside
    0x4F0460, the firewarrior ranged-auto-attack issuer inside 0x51E9A0/nearby, and two further "if genuinely idle,
    self-issue something" functions at 0x40BD20 and 0x520480) - a clean, exe-wide split between "autonomous
    behaviour always claims primary" and "every directed/externally-triggered order always claims a secondary
    slot". kind 33's own issuer was not located this session (none of the 41 `order_set`/0x438730 call sites pass
    a literal kind of 0x21; it must come from one of the small number of call sites that forward a kind value from
    a register/struct field instead of a literal, not chased further), but every other directed-order path in the
    exe uses a secondary slot, so there is no reason to expect kind 33 to be the one exception - it almost
    certainly lives in a secondary slot too, not primary.

    **So the correct picture is "outranked and parked", not "destroyed and replaced"**: a self-issued kind-32
    order claims PRIMARY without touching whatever secondary slot holds the kind-33 group, but `order_execute`'s
    own resolve step (re-verified this session, `0x4325A7`-`0x4325DF`) always checks primary first and runs ONLY
    that group when primary is nonzero - so the kind-33 group sits alive but completely inert in its secondary
    slot for as long as the autonomous order occupies primary. Per `order_advance`'s own already-documented
    behaviour (above), once that autonomous primary order finishes and releases, `order_advance` scans the
    secondary slots from the cursor and would find the still-live kind-33 group there, making it primary-eligible
    again (i.e. the sermon would resume on its own, not restart from a fresh player click) - PROVIDED nothing else
    wrote over that secondary slot in the meantime. One real wrinkle this doesn't resolve: `preach_order_handler`'s
    own sub-state counter lives at the UNIT's `+0x2D`, a field this document already established elsewhere is a
    generic, shared "current order's own scratch" byte, not a per-group field - and `order_building_approach`
    (kind 32's handler) uses that SAME byte for its own sub-state while it runs as primary. So even though the
    kind-33 GROUP record survives untouched, the PREACHER's own `+0x2D` progress marker for it does not - whatever
    sub-state the sermon had reached is clobbered by the interim kind-32 approach, and what `preach_order_handler`
    sees on resuming (sub-state 0, since nothing was found resetting `+0x2D` back to 0 between orders, so it is
    most likely whatever kind-32 left behind) was not pinned down this session. This resolves the standing question
    of how an explicit player preach command can ever result in a real conversion despite kind 33 itself never
    touching state 23: **it can't, directly - any conversion that follows a player's preach order is actually
    produced by that same preacher's own concurrent autonomous auto-scan, which keeps running throughout, claims
    execution priority over the manual order without destroying it, and is the only path that ever reaches
    `preacher_strike_scan`/state 23.** This is a fully traced, static mechanism; none of it (the pre-emption, the
    later resume, or the `+0x2D` collision) has been confirmed against live play this session, and `0x51F030`'s own
    building-candidate scan radius/eligibility remains unread, so how OFTEN this actually fires in a typical sermon
    is still open.
  - **`preach_order_handler` (0x43C7A0) never calls `alloc_unit` (0x4ED8A0)** - unlike fight/pre-fight (class-10
    controller types 8/9), the sermon/listening mechanism creates no controller object at all; it is pure
    person-state bookkeeping (the preacher's own substates, state 5 on the listener). Our own `combat.md`
    "Sermon" coordinator (`Sermon{preacher,listener,left}`) is plausibly not a faithful structural mirror of this -
    flagged for whoever next reconciles combat.md against this section.
  - **Ordinary attack-eligibility (0x51C4C0, used by brave/warrior/spy/shaman attacking anyone) vs. the
    firewarrior/angel ranged scan (0x51D0B0): RESOLVED live this session**, see the "However, live data shows
    state 23 is NOT a blanket combat immunity" note above (`DIAG8.TXT`) - `0x51C4C0` does NOT exclude state-23
    candidates (8 of 71 observed sermons ended with the candidate pulled straight into pre-fight, state 29);
    only `0x51D0B0` (firewarrior/angel) explicitly does. So "a preacher is attackable unless preaching, and only
    another preacher/shaman can close in to disturb it" does not hold as a general rule either - an ORDINARY
    attacker (not just preacher/shaman) can disturb a mid-sermon candidate directly. The per-candidate-STATE
    table lookup (0x5A6F79, byte offset +1, feeding `candidate+0x11` bit 0x4) that looked like a plausible
    "state changes whether you're attackable" mechanism is now a dead end for explaining this specifically, since
    the live data shows ordinary attacks reaching state-23 candidates regardless; its true role (table layout
    still not re-derived, cross-check against 0x4D3B21's byte+0 bit 0x1 use and 0x41CC20's byte+1 bit 0x20 use)
    is still open, just not for this question. **Correction**: candidate `+0x2E` bits 0-3 are NOT an
    "interrupted" flag at all - confirmed live to be the ordinary `class_counter` rhythm field, see the
    correction above; there is no disturbance-detection mechanism found anywhere inside the state-23 sub-state
    machine itself - the disturbance plainly comes from outside it, via ordinary combat targeting pulling the
    candidate into a different person state altogether (29 or 3), which the sub-state machine never gets a
    chance to react to since it stops running the moment state 23 ends. Still not looked at: whether listener(s)
    in the OTHER, seemingly-unconnected sermon mechanism (person state 5, set by the player-issued preach order
    `0x43C7A0`) have any equivalent re-engage behaviour.

### Sermon and wildmen timings [exe]
Traced 2026-12-08.

Sermon (scan):
- Range: a square of 3 × 3 cells round the preacher, **5 × 5** when it preaches from inside a building standing
  on that building's door cell. No listener limit: every eligible person in the square is struck, every even turn.
  With 4 or fewer listeners the preacher faces the first one; with more it sweeps (every 16 turns: a 40-turn slow
  turn or a snap turn).
- Kind 32 is "preach here": the auto-scan issues it at the preacher's own position when an eligible enemy is
  within 3 × 3 cells; an enemy preacher or shaman in sight gets an attack (kind 21) instead.
- Candidates: **brave, warrior, spy, firewarrior** (never wildman, preacher, shaman, angel) of another,
  non-allied tribe; not in states 2, 3, 14, 20, 23-26, 28, 29, 31, 37, 39-42, 44; not in a vehicle, not disguised,
  not inside.
- First check after `PREACHEE_CONV_FREQ` halved (94-105 turns), not halved in the tutorial (188-212, and the roll
  always succeeds there); after a failed roll 188-212.
- Animations: raise the book (anim 20, once), hold it across the chest (21) for up to 840 turns, with a gesture
  every 16 turns at 50 %: anim 22 or 23 (50/50), voice 0x33 (own tribe) or 0xBD when it has listeners. Anim 24 is
  never used. After 840 turns: release the listeners if another order waits, else start again. A kind-32 sermon
  ends once past 32 turns with no listener.
- A successful roll: no soul flies. A person of the candidate's type is created in the preacher's tribe **at the
  candidate's position** and walks to a point 1280 from the preacher (one of 64 directions) at its speed plus up to
  a quarter; the conversion flash (7/0x3A, hfx 1240-1247) rides on the new person for 8 turns; sound 0x05 plays on
  the candidate, which is then removed.

Wildmen (state 8):
- Tree and shore cooldowns count down every 4 turns while in state 8; a search runs every 16 turns when one is 0.
  The shore search also runs while the tree cooldown is running. Shore cooldown on reaching the shore: 29 + rand 29
  (116-228 turns); tree cooldown 32 + rand 32 (128-252 turns).
- State 6 (walk to the shore): gives up after 128 turns; arrives within 56 units, then state 16.
- State 16 (drinking): 50-99 turns, facing the sea; a prop toggle at turn 25 then every 8-19 turns; sound 0x04 or
  0xBF; then back to state 8.
- Idle between searches: walk a random heading 32-63 turns, then stand 64-127 turns re-facing every 32.

Bored poses: `+0x82` is a shared-standing-spot slot (low nibble the slot, high nibble how many share the spot), so
warriors and firewarriors do push-ups only when standing alone on their spot.

### Spy disguise and infiltration [exe]
Traced from a static disassembly only (a cloud session, no `constant.dat`, no Wine, no live memory) - every
exact number below is the exe's own compiled-in default, not confirmed against a real playthrough, and flagged
`(exe default, unverified live)` where it matters. **Corrects an old mistake repeated in "Preacher conversion"
above: disguise is NOT order kind 31, and is NOT issued by `0x4D6F90`** (that function is person state 17's own
unrelated on-enter handler - a generic "landed/knocked-down, settle or wander" hook, never calling `order_set`
at all). The real mechanism is a pair of unrelated things that happen to share one packed byte, `+0xB2`, on a
spy (person type 5) - this offset means something different again on other types (a firewarrior's own reload
countdown, "Firewarrior fire"; the Angel of Death's own kill counter, "Angel of Death mechanics") - never a
shared convention, just the same spare byte reused per type.

#### Disguise: a packed byte, not an order
```text
+0xB2 on a type-5 (spy) person: top 2 bits = the tribe it currently counts as ("apparent tribe"); bottom 6 bits
  = a transition countdown, armed by disguising to SPY_DISGUISE_DELAY (exe default 63 - a named exe constant,
  consts.txt: ptr=0x5AA594)

0x4DE760(spy, tribe) - the disguise-APPLICATION primitive: writes `tribe` into the top 2 bits and
  SPY_DISGUISE_DELAY (clamped 0-63) into the bottom 6, in the same write - i.e. one call both re-tags the spy
  and re-arms the transition countdown
0x4DE740(person) -> byte: the "apparent tribe" getter, the top 2 bits, unconditionally (a non-spy's own real
  tribe, since nothing else ever changes those bits for it)
0x4DE700(spy) -> bool: "is the transition still running" (bottom 6 bits nonzero)
0x4DE7F0(person): REVEAL/reset - re-stamps the top 2 bits from the real tribe (+0x2F) and clears the rest,
  i.e. "stop counting as anyone but yourself". Confirmed callers: the `GIVE_UP_AND_SULK` AI command (above, its
  own force-success flag discussion) sweeps every one of a tribe's own spies through this; the arson sequence's
  own early-abort and discovery-roll paths (below) call it on the SPY being disguised, from its own side
```
**The gameplay effect - not just the colour - is the transition countdown, read by `0x4DE7B0`, called from 36
sites across essentially every targeting/eligibility path in the game** (the watchtower sentry scan, the
preacher's own conversion-strike scan above, the generic melee attacker-eligibility path, the firewarrior/angel
ranged scan, the kind-28 melee handler, several AI worker-finder helpers):
```text
0x4DE7B0(unit, tribe) -> bool "does unit currently count as tribe":
  unit+0x2B != 5 (not a spy) -> false, always - every other type is simply never matched by this check
  spy, transition countdown still running (+0xB2 bottom 6 bits nonzero) -> true iff tribe == the spy's REAL
    tribe (+0x2F)
  spy, settled (bottom 6 bits == 0) -> true iff tribe == the spy's APPARENT/disguise tribe (+0xB2 top 2 bits)
```
So **for the `SPY_DISGUISE_DELAY` window right after disguising, a spy still counts as its real tribe for every
one of these 36 call sites - the "short vulnerable transition" from real play** [game, user-confirmed: disguise
is a spy-only command, select the spy and right-click a tribe's HUD icon; a short vulnerable transition, then
the unit counts as that tribe - no auto-attack on it - until spotted by another spy or explicitly attacked].
Only once the countdown reaches 0 does it actually start fooling these checks as the disguise tribe. **What
decrements the countdown each tick - resolved in a later pop3-rev session.** It is a plain `-1` per turn, floored
at 0 (never wraps negative), leaving the top 2 bits (apparent tribe) untouched - found inside
`unit_processing_class_1_person`, the engine's own per-person per-turn entry point, gated on `type==5` a few
hundred bytes before the big per-state dispatch table. That function runs exactly once per living person per
turn, so the `SPY_DISGUISE_DELAY`=63 transition is exactly **63 turns** - at the ~12 turns/second rate this
exe's own turn counter runs while simulating, that's **~5.25 real seconds** of vulnerability after disguising
(the turn-rate equivalence itself wasn't independently re-confirmed live this session, so treat the seconds
figure as a good estimate, the 63-turn count as solid). One earlier lead was chased and ruled out: `0x4D42A0`,
a per-tick `+0xB2` decrementer also called from every person's own per-turn tail, is gated on a per-type table
(`0x5A7090` bit 0x40) that is set only for firewarrior (type 6), clear for spy - it decrements a firewarrior's
own, unrelated reload countdown (the same `0x4D42A4` already documented in "Firewarrior fire"'s reload rule,
cross-confirming both readings), never a spy's disguise byte. A second, differently-framed accessor, `0x4DE720`
(if the countdown is 0, returns the REAL tribe; else the apparent one - the opposite split from `0x4DE7B0` above),
has only 2 confirmed callers, neither fully reconciled with `0x4DE7B0`'s own framing (below) - open.

The same split feeds the spy's rendered tribe-colour. In the main 3D view (re-read 2026-11-27) there is no
viewer check: while the transition is running EVERY viewer sees it blink between real and apparent colour
(`simulation_turn` bit 0x2: 2 turns each); once settled, it shows the apparent tribe steadily - **the "blink to
the other tribe's colour, then settle" the player described**. Only the minimap globe's dots split by viewer:
the owner gets the blink, any other tribe the second accessor (`0x4DE720`) - real colour until settled, then a
hard cut to the apparent one.

**Look: another tribe's spy is always drawn as a plain brave [exe, 2026-11-27]**. Every spy carries a
render flag from birth, and the 3D renderer, for a flagged unit whose REAL tribe is not the local player's,
swaps its draw class for the one three entries earlier - the spy's for the brave's (and the spy's arson
pose's for the brave's equivalent) - whose outfit is none. So:
```text
viewer = the spy's own tribe   -> the spy outfit (long dark hair, `0x20/3` layer), colour as above
any other viewer               -> a brave: no outfit layer, whatever its disguise, settled or not, while
                                  setting fire too (anim 17 drawn plain); colour as above
```
An undisguised enemy spy therefore looks like an enemy brave, and a settled one disguised as you like one of
your own braves; the firewarrior layer of anim 17 is never used for a spy.

**What un-disguises a spy - the complete caller map of the reveal primitive (`0x4DE7F0`, every call site in
the exe checked, 2026-11-12)**, i.e. the full list of ways a disguise ends:
```text
- ordering an ATTACK on the spy: when a unit's "attack this person" order (one specific order kind) becomes
  active and its target is a spy, that spy is revealed on the spot - no distance, tribe or line-of-sight
  check, so the reveal lands one turn after the click, long before the attacker reaches pre-fight range or
  deals damage. The attack option itself arms from the target's REAL tribe, not its disguise, so a spy
  disguised as you is still attackable. Other orders aimed at a spy (move to it, etc.) do NOT reveal it
  (corrects an earlier draft that said any order did)
- taking a hit: the generic attack-order handler reveals a type-5 victim right after applying damage; two
  small combat settle/snap helpers do the same; Swarm (insect plague) reveals a type-5 victim as it sends it
  fleeing - combat contact of any kind strips the disguise
- being hypnotised: Hypnotism recreates the person in the caster's tribe as a fresh unit, and a fresh spy
  starts with its apparent tribe = its own real tribe and no countdown, so a hypnotised spy is simply an
  undisguised member of the caster's tribe; the same happens on the way back when the spell expires, so it
  returns to its own tribe undisguised as well (the old disguise is lost, not restored)
- meeting an enemy spy: every 4 turns each spy checks its own map cell, and every spy of another real tribe
  standing on that same cell has its disguise removed on the spot (countdown cleared too). Mutual, no
  alliance check, no AI needed - human-controlled spies unmask each other this way; it does not have to be a
  spy of the imitated tribe, any other tribe's spy will do
- being discovered: an ENEMY-AI TASK (not a passive engine rule, and no spy of its own needed) walks a target
  tribe's person roster (or its buildings) looking for units that currently count as the AI's own tribe -
  i.e. spies disguised as it - and standing inside the AI's own settlement area (below). For each one found it
  rolls the shared LCG mod 100 against the AI's own `SPY_DISCOVER_CHANCE` attribute (the same attribute the
  arson outing roll reads; live 45 for every AI tribe in a level-25 save) and, failing that, still catches
  the spy if it has spent more than `ENEMY_SPY_MAX_STAND` ticks in its current state (live 255, ~21 s) - an
  anti-loitering rule, so a spy standing idle in enemy land is caught for sure; on success it sweeps the 3x3
  cells centred on the spy's own cell (radius 1 cell, settled 2026-11-27) and un-disguises every enemy
  person there that currently counts as the sweeping tribe (same-real-tribe and allied-tribe members are skipped via the alliance table).
  It only ever matches SPIES: the "counts as this tribe" test is false for every non-spy type, so hypnotised
  people - genuinely recreated in the caster's tribe for the spell's duration, not disguised - are never
  caught by it.
  The settlement area (traced 2026-11-27): every 128 turns each tribe stamps its own bit on the cells of a
  rounded disc around each of its buildings (standable terrain only; erased again around a building that
  sinks or is blasted away): radius 10 cells for a human tribe; for a computer tribe set by its script's
  `SET_DEFENCE_RADIUS` - 5, 7, 9 give radius 4, 6, 8 cells, any other value (and the default) 10. A spy
  outside every such disc of the tribe it imitates is never rolled for. (The same bit bounds the computer's
  random-destination searches, so it is plausibly its "defence area" in general.)
- the arson sequence's own aborts (a genuine member of the imitated tribe standing at the door; the
  post-throw discovery roll) - already documented above
- the GIVE_UP_AND_SULK AI command's sweep over the tribe's own spies - already documented
- the explicit per-unit reveal command, now pinned down (2026-11-12): it is queued by the player's ordinary
  SELECT click. When you click to select what looks like one of your own people but is an enemy spy whose
  disguise as YOUR tribe has fully taken effect, it is not selected - the reveal is queued on it instead. No
  selection is needed (the click is the selection attempt). It cannot fire during the 63-turn transition,
  because then the spy still counts as its real, enemy tribe and is simply an enemy under the cursor
```
For our implementation: disguise ends on (a) an attack order targeting the spy, as soon as it starts, (b) any
combat contact, (c) a probabilistic AI discovery check while inside the victim tribe's area, (d) explicit reveal -
and nothing else: walking around, time passing, or being looked at never ends it on their own.

**The player-facing disguise command path - LIVE-CONFIRMED end to end (a 2026-11-11 session: the user drove
the real game over VNC while hardware breakpoints/watchpoints captured each stage; full methodology and raw
captures in pop3-rev `docs/cheat.md` "Spy disguise player path")**:
```text
1. HOVER/ARM (traced statically the next day, anchored on the captures): the per-tribe HUD squares are
   ordered by NON-player tribe index (own tribe skipped - square N maps to the Nth other tribe); hovering
   one stores that tribe id in a "hovered tribe square" global, which a per-frame context rebuild turns
   into one bit of a what's-under-the-pointer mask. A parallel per-frame pass maintains a bitmask of the
   SELECTED person types (1 << type for every selected person). An armed-action chooser then walks an
   ordered list of candidate order kinds, each gated on a context bit and on a per-kind selected-type
   compatibility mask (order-kind flags table) - the disguise kind (16) requires the tribe-square context
   bit AND a selected SPY (its compat mask is exactly 1 << 5, type 5 only). The armed kind is validated
   each frame into a "a click here would act" flag (very likely also what changes the cursor visual)
2. COMMIT: the click lands as ui_cmd 0x7e, whose handler (0x4AA8B0) queues a per-tribe command carrying
   the armed ORDER KIND (16) and the hovered tribe id in its argument fields plus the cached click
   position; the opcode itself only names the tribe's pending-order staging-ring slot (ring cursor
   tribe+0x8C0, ring records tribe+0x8C1, 10-byte stride - the live captures' 0x5c-0x5e trio = slots 5-7
   of the 0x57-based family; ui_cmd 0x7f is a modifier-driven variant committing with the 0x37 base,
   plausibly queue-vs-replace, which-input-is-which unconfirmed)
3. DISPATCH: the per-tribe command drain hands it to the pointer-action dispatcher (0x444F60), which
   writes the staging record and builds ONE command group - order kind 16, the chosen tribe id in the
   group's own packed target - assigning that one group to EVERY currently selected unit's secondary
   order slot (+0x8B[0], NOT the primary +0x9B; ordering 4 spies at once produced one shared group id in
   all four, live-read)
4. EXECUTE: next sim turn, order_execute's kind-16 handler runs per unit and calls 0x4DE760(spy, tribe) -
   captured live twice, once frozen mid-write of +0xB2 (read back mid-transition, then tribe<<6 | 63,
   then settling to tribe<<6 once the 63-turn countdown elapsed, all as specified above)
```
So kind 16 IS the disguise order, confirmed (its other, +0x9F-gated branch - the Convert/Hypnotism lead -
remains separate and unconfirmed). Notable for our implementation: the disguise is an ordinary QUEUED order
on the unit (one turn of latency, groupable over a multi-unit selection, carried in the secondary order slot),
not an instant HUD effect; the disguise option arms only while the selection contains at least one spy and the
pointer is over a tribe square (squares ordered by other-tribe index, self skipped); and re-clicking an
already-disguised spy's square simply re-issues the order, re-arming the full 63-turn vulnerable transition.
Still open on this path: which real input maps to the 0x7e-vs-0x7f commit variant, and the per-code validation
cases of the armed-action machinery (a map of every pointer action the HUD can arm) - pop3-rev
`docs/trace-backlog.md` carries these as concrete leads.

#### Arson: a separate order, kind 15, found only issued by the AI
Order kind 15 ("door/throw point", handler `0x439D30`) is a full approach/aim/throw/ignite/withdraw sequence -
the likely match for "a disguised spy sneaks up to an enemy building, lights a fire, and it catches fire and
takes damage":
```text
substate 0: walk to a point on the target building's own FOOTPRINT - the first footprint cell flagged as a
  designated wall/perimeter cell (cell flag bit 0x20), within 12 units on both axes (user-observed in play
  and confirmed in the code 2026-11-12: the spy stands at the middle of a WALL, not the door side; the door
  point is only a path-blocked fallback). Completed 2026-11-27 from the shape file: in the regular
  rectangular footprints that flag sits on exactly one cell, the MIDDLE cell of the side OPPOSITE THE DOOR
  (the back wall), whatever side the spy comes from; footprints without one use the door cell instead.
  Inside that cell the spy stands at the middle of the edge facing the building's centre, 32 units in -
  i.e. on the footprint's outer ring, pressed against the building's body (a big hut: ~800 units from its
  centre, matching the live ~830)
substate 1: settle, then face the door for 10 ticks (exe default, unverified live) - the aim/windup, the "draw
  with fire" cosmetic flag pair set throughout; every tick from here on, also checks for a genuine member of
  the tribe the spy is disguised AS standing right at the door (0x439C30) - a hit calls 0x4DE7F0 (reveal) at
  once, aborting the whole sequence before anything is thrown
substate 2 (the throw): on entry, attaches a prop (anim/object id 0x65 - plausibly "holding a lit firebrand",
  a different prop from the conversion-roll's own 0x61/0x62/0x63 trio above) and computes a windup delay: one full
  loop of the firebrand animation (anim 17, 12 frames) at its draw class's rate (2 turns a frame) = 24 turns,
  matching the live measurement below (settled 2026-11-27; the "runtime pointer" table is just the per-animation
  frame counts built from the animation files at load); once it expires, spawns a real class-7 type-0x1D (29) projectile - the
  firebrand itself - launched from the spy's own anchor toward the door at speed 80 (world units/turn), stamped
  with the spy's own REAL tribe (not the disguise), plays the throw sound (id 0x36), advances. The
  firebrand itself is purely cosmetic: an effect object with its own sprite and a 64-turn lifetime that
  deletes itself, with no ignition logic (corrects a same-day claim that it reused lightning's strike-point
  state - that was an off-by-one in the effect tables); the spy's order does the igniting, below
substate 3: faces away from the door for 8 ticks (exe default, unverified live - the firebrand's own flight
  time), then back toward it, then **ignites the building** (`0x408CB0`, class-2 state 4 "Burning building" -
  same mechanism Lightning's own strike-point handler uses, "Terrain changes"), stamped with the spy's REAL
  tribe as the attacker, advances
substate 4: settle for 24 ticks (exe default, unverified live) - the withdrawal/cooldown before the order
  completes. Once, on entry, rolls a "did anyone notice" check (settled 2026-11-27): if the SPY's own tribe is
  computer-controlled there is no roll at all; otherwise roll mod 100 < the BUILDING OWNER's
  `SPY_DISCOVER_CHANCE` AI attribute (live 45 for computer tribes; 0, i.e. never, against a human-owned
  building, whose attribute block is empty) -> reveal (never in a multiplayer game: the skip flag is the multiplayer flag, per 389fec6) - **the "the owning tribe notices
  the arson and your spy gets outed" roll, which only ever applies to a human player's spy**. (The two
  "tables" an earlier session read here are just each tribe's controller-type byte and tribe number.)
```
Confirmed to set the building on fire with the SAME mechanism Lightning already uses ("Ground fire, ignited
trees, and a burning building's flame"), not a separate fire system - once ignited, the existing building-wear/
destruction rules ("Building construction and wear") apply as normal.

**Live trace (2026-11-12, `[exe, measured]`)** - a spy disguised as tribe 3, handed this order against a tribe-3
big hut (the order had to be injected into memory, since the player cannot arm it - see below):
```text
turn T0          order starts, spy walks (162 turns for ~7000 world units)
T0+162           substate 1: arrives on the hut's flagged wall cell (~830 units from its center, the side
                 facing the spy's approach - NOT the door), settles and aims: 10 turns
T0+172           substate 2: windup with the firebrand prop in hand: 24 turns
T0+196           throw: sound 0x36, the firebrand ember flies off at speed 80
T0+196..204      substate 3: 8 turns (the ember's flight), then the hut is IGNITED by the order itself,
                 the attacker recorded as the spy's REAL tribe (not the disguise)
T0+204..228      substate 4: 24-turn withdrawal; order done, the spy idles at the scene
```
Arrival to done: 66 turns (5.5 s). **The disguise survived the whole sequence** - the substate-4 outing roll
is probabilistic and missed this time. Arson itself never reveals the spy. **What does is the imitated
tribe's computer AI**, caught in the act on a second run (a freezing watchpoint on the disguise byte, the
call chain read off the frozen stack): that tribe's AI tick runs a spy-discovery task (the random roll plus
anti-loitering guarantee plus area sweep in "What un-disguises a spy") with no combat, no enemy spy and no order
involved. The roll can strike at any time while the spy is in that tribe's area: in run 1 it fired ~13 s
after the fire while the spy idled at the scene; in run 2 it fired during the windup - the unmasked spy was
then attacked, knocked back to the start of its order, restarted the sequence twice and was killed, and the
hut never caught fire (the order has no abort-on-reveal; it retries until the spy dies). Since the check is
part of the computer AI, a human-controlled tribe never runs it (inference) - a human opponent has to find
spies by targeting/hovering them or by fighting them.

**Every confirmed issuer of kind 15 is the native AI, never a player command.** The helper that issues it
(`0x43B8E0`, "give this unit an order" style, target = the door/throw point) has exactly 4 call sites in the
whole exe, and all 4 sit inside `0x4CE2C0`'s own SPY branch (the same per-tribe-member sweep "Preacher
conversion" documents issuing kind 17 for its PREACHER branch) - i.e. **the native AI only ever hands this order
to its own spies**, even though the handler itself has no type restriction and would run identically for any
class-1 unit given it. Whether a player's own spy can reach kind 15 at all through some other, unlocated path -
matching the in-play report that the human player also sets fires with a disguised spy - was not settled.

**Corrected 2026-12-04 (static; the user: "you order an attack and it puts it on fire"): the player DOES arm
arson.** The armed-action chooser (0x437750) is not a fixed one-kind-per-context list. Where the pointer is on a
complete building (context bit 0x20) that is not the player's (bit 0x80 clear), it picks kind 15 when the
selected-type mask `tribe+0xC23` is exactly the spy bit (0x20), else the attack kind 19 (0x437C74). On an
ignitable tree (context bit 0x8: scenery whose type flag `0x5A79C4+t*24` bit 0x4 is set, trees 1-6 and type 20)
it picks kind 13 when spies alone are selected, else 7 (0x437A3F). The validator accepts kind 15 only on a target
that is not the player's (allied and neutral buildings are not excluded). The order then follows the ordinary
player-command path (tribe_cmd 0x37-0x3E/0x57-0x5E, 0x444F60, 0x435780 storing the clicked cell's centre) and
kind 15's handler resolves the building from that cell's occupant. So:

```text
click a building with spies selected:
  only spies, complete building, not ours  -> arson (kind 15): walk to the back-wall point, 10-turn aim,
                                              24-turn windup, firebrand, building burns (state 4) 8 turns later
  mixed selection, or building under construction -> attack (kind 19): spies chop like everyone else
  fireproof building type                  -> the spy goes through the motions, nothing burns
click an ignitable tree with only spies selected -> scenery arson (kind 13, below)
```

Not live-checked. The paragraph below is the superseded 2026-11-12 reading, kept for its kind-13 and mask details.

**Superseded (2026-11-12): "the player CANNOT arm arson through the pointer-action machinery that arms
disguise."** The order-kind flags table carries a per-kind
"which SELECTED person types may receive this as a pointer order" bitmask (1 << type), and it marks a clean
spy-only block - kinds 13, 14, 15 (arson) and 16 (disguise) all have mask = spy only - but the armed-action
chooser's hardcoded candidate list (one candidate kind per cursor-context bit) contains ONLY kind 16 of that
block: nothing ever offers 13, 14 or 15 as an armable action, no literal order-queue call passes them, and the
AI path above stays their only issuer. So arson was DESIGNED as a player-armable spy action (the data is all
there) but never wired into the HUD - the in-play memory of personally setting fires most likely conflates the
AI's own disguised spies, or a different mechanism entirely. Bonus finding from the same sweep: **kind 13 is a
previously-unknown second arson variant - "spy, go set a WOOD PILE on fire"** (walk to the order target, find
the wood-pile scenery object there, approach within 112 units, attach the same lit-firebrand prop and run the
same windup tables as kind 15's throw, then ignite it through the shared scenery-ignition trigger - the same
state-5 burning-scenery mechanism ground fire uses). It too has no issuer anywhere - a fully implemented,
fully orphaned behaviour. Kind 14 (the no-op placeholder) completes the block. The per-kind selected-type
masks are themselves a useful implementation table: work orders (6, 7, 9, 10) are brave-only, the
strike-scan/building-visit family (17, 31, 32) preacher-only, the RC rebuild (18) and a few others
shaman-only, the attack/move family open to all armed types - the full dump is in pop3-rev
`docs/functions.tsv` (`0x437750`'s row and the kind rows).

The AI's own spy branch, read in full:
```text
0x4CE2C0's SPY case (entry 0x4CE5F7) - corrected 2026-11-27: this sweep runs inside an ATTACK task (task 20),
  over the spies of the attack party; the 48-byte table is the AI attribute block and 0x960805 is
  SPY_CHECK_FREQUENCY (F), which gates ONLY the redisguise step, not the tasking:
  if F != 0 and (the attack task's own run counter & (4F - 1)) == 0 - every 4F runs of that task when 4F
    is a power of two - and the spy is not in person state 25 or 29 (fight/pre-fight):
    if its apparent tribe (0x4DE740) differs from the attack's target tribe, 0x4DE760(spy, target tribe) -
    redisguise it as the attacked tribe (re-arming the 63-turn transition)
  (F = 0: spies sent with an attack never disguise)
  a per-spy sticky flag (+0x10 bit 0x40, "already tasked this round") then gates whether a single pre-picked
    target building, if not already burning (state 4), gets kind 15 directly; failing that, walks a 10-entry
    worklist of candidate building ids for the first one not already burning and issues kind 15 on it instead
```
**So an attack party's spies don't each burn one building - the attack keeps a worklist of up to 10 target
buildings and its spies work through it, redisguised as the attacked tribe every 4 x SPY_CHECK_FREQUENCY runs
of the attack task, skipping anything already on fire**, until the worklist is exhausted or no eligible spy
remains (the worklist's filling, 0x4F5950 around the attack's target, is not traced).

**Sabotage raids are a separate task (task 13, traced 2026-11-27)**, enabled by the script's `STATE_SABOTAGE`
(it is the task-type enable bit 13), considered by the AI's "decide on a new goal" pass (~every 64 turns):
```text
enqueue a raid only if: the tribe's active raids (task-13 slots) < MAX_SPY_ATTACKS, and it has >= 1 spy
target: a random enemy (non-allied) tribe, then a random one of that tribe's buildings (walls excluded) -
  not the nearest
the raid: one spy picked by the shared worker finder, disguised as the target's tribe, sent to the building,
  arson (kind 15), then a move back (the chain "0x4C9340" documents in pop3-rev functions.tsv)
```
So `MAX_SPY_ATTACKS` is the number of sabotage raids (one spy each) a computer tribe runs at once, and
`SPY_CHECK_FREQUENCY` is how often spies marching with an attack refresh their disguise - neither is the
discovery task's cadence (that task's own rhythm is not traced).

#### Open questions
- Lightning ("Lightning, from cast to corpse"): which units 0x517F10 lets through a building cell (exempt from
  the bounce); the 0x511F70 special case - global 0x8922E8 is the level's prison building (registered by the
  class-2 type-0x13 case of the unit-list switch, 0x4ECF9E): while one exists, a Lightning cast by any tribe but
  the local player also kills the local player's shaman, wherever she is, if she is in person state 42
  (probably held in that prison, not checked); never seen live.
- Wildman respawn from a dead person's spirit. Reader of level
  flag 0x20. Who brings wood to a growing hut. What raises alert kind 7.
- Plans taken by idle braves ("Measured on level 1: a warrior hut built by 6 braves"): the hut-return branch
  (+0x10 bit 0x40000, 0x4D9F00/0x43B2A0) and exactly which state changes reset the idle counter +0x87; why 4 of 6
  builders were in the wood sub-state at once against the "half, rounded down" budget.
- Training: the 2026-12-04 hut made 8 warriors 100 turns apart after the second, but the store rule ("Mana
  flows into the building") needs at least 256-512 turns per batch; and 1 752 turns passed between the first two.
  Live check: log the hut's `+0x96` cost, `+0x98` store, `+0x9C` bit 0x80 and its occupants every turn while 8
  braves queue into a fresh warrior hut.
- Followers page ("Followers page"): what turns the boat and balloon rows on (a per-tribe flag with no setter
  found); the vehicle rows' select commands and the right-click camera cycles; whether person states 11/12/14
  really add to the Selected row's count in play.
- Minimap and planet view ("Minimap and planet view"): the spell tile's "blocked" bit
  that keeps the dark glyph with no charge (plausibly the right-click on/off toggle); the grey tile not yet seen
  live.
- ~~The player-facing command path for disguise~~ RESOLVED live 2026-11-11, ARM half traced 2026-11-12 (see
  the confirmed path above); still open within it: which real input (button/modifier) maps to the two commit
  variants, and the full per-code map of the armed-pointer-action machinery (the disguise kind is one of a
  whole ordered candidate list - the same mechanism must arm attack/move/convert/etc. pointer actions).
- ~~Whether a player-controlled spy can reach kind 15 (arson) through any path~~ SETTLED 2026-11-12: no - the
  armed-pointer-action candidate list never offers kinds 13/14/15 despite their spy-only type masks (see the
  "Settled statically" paragraph above); arson and the newly-found wood-pile arson (kind 13) are AI-only /
  orphaned respectively, and the in-play "I set fires myself" memory needs another explanation.
- ~~The real numbers behind the windup delay and the discovery-roll percentages~~ SETTLED 2026-11-27: the
  windup is one loop of anim 17 (24 turns), the post-arson roll is the building owner's `SPY_DISCOVER_CHANCE`,
  rolled only for a human player's spy; the discovery task's sweep is the 3x3 cells around the spy, and it only
  rolls for spies inside the AI's settlement area (substate 4 and "What un-disguises a spy").
- ~~`0x4DE720` vs `0x4DE7B0`'s disagreeing framing~~ RESOLVED 2026-11-12: a byte-level re-read shows the
  earlier description of `0x4DE720` had its branches swapped; both apply the same rule (real tribe during the
  transition, disguise after).
- ~~Whether the hover pick hides a disguised spy~~ SETTLED 2026-11-12 (user-confirmed from play, matching the
  code): it does not, by design. The manual attack option is armed from the hovered person's REAL tribe, so
  a player holding fighters can always attack a disguised spy by hand (which reveals it, see above), while
  every AUTOMATIC targeting path (auto-attack scans, watchtower sentries, preacher strikes) asks "which tribe
  does it count as" and so ignores a settled spy - it is never auto-attacked, which is what lets it do its
  job. Implementation rule: manual targeting uses real tribe, automatic targeting uses the apparent tribe.

### Spy discovery cadence [exe]
Traced 2026-12-08. A computer tribe looks for spies only inside task 9, which it runs only with `STATE_DEFEND_BASE`
ON:
```text
decide tick: (tribe + turn + 1) & 63 == 0 and a task slot is free -> start task 9 if DEFEND_BASE is on and no
    task 9 runs
task 9, one slot run per turn: one enemy tribe per run (own and allied skipped); pass 1 its persons, pass 2 its
    buildings, then done
    disguised spy in our settlement area: SPY_DISCOVER_CHANCE roll, else caught if it stood > ENEMY_SPY_MAX_STAND
    other intruder, not near an existing task-8 target: stop, queue task 8 (defend)
```
So the check is offered every **64 turns** (not 32), each disguised spy gets at most one roll per run, and a long
run can skip a decide tick (128).

### Attacking a building [exe]
An attack order on an enemy building (`+0x89` the building; sub-states in `+0xA8`, 0x51A2A0):
```text
at the door, 16 turns: hacking anim (action 6: anim 11, the axe chop; a shaman stays idle) and the building shakes
  then occupied (0x51E300: people inside, or enemies on a plan's cells) → one occupant is pulled out
    (0x407490) and a pre-fight mode 1 starts ("Starting a melee"), again while people are inside
  empty → hacking turns:
hacking (0x51B37D): anim 11, sound 1, for 8 + rand(16) turns; every turn:
    shake(building, 6) (0x407810), building +0x9C bit 0x10 (attacked)
    damage(building, attacker) (0x409140): unless the attacker is a ghost,
      building +0x9E += person table +0x16 >> 2: brave, preacher, spy 7; warrior 12; shaman 10; firewarrior 16;
      angel 31; the attacker's tribe kept in +0xAF; the player warned once (0x89CE60, map position 0x89C6E5)
  then → walk to a random point 360 units from the building's cell centre (0x51B42E), and hack again
```
The building's side, every turn (`unit_processing_class_2_bldg` 0x403280, 0x4092A0):
```text
shaking (+0x9C bit 0x2, timer +0xA7 = 6, refreshed by every blow; not while burning): draw offsets +0x6C, +0x6E
  each ±2, flipping with class_counter bits 1 (x, z out of phase): a small jitter of the whole model, gone 6
  turns after the last blow
+0x9C bit 0x40: the accumulator also gains 24 + rand(128) per turn (what sets the bit: not traced)
every 4 turns: accumulator −1
accumulator >= threshold (building type +0x2E: 2000; wall 16 000, prison 22 000; library 0: never):
  accumulator −= threshold;  one structural hit: −100 wood (0x4BA2C0), with:
    old build stage >= 3 with people inside: everyone thrown out (corrected: build stage, not size)
    a damage smoke (0x40B320) at one of the model's smoke points, lasting DME_RESTORE_TIME (6000) + rand(256)
      turns (8.3 min)
    a partial explosion (0x407860: internal 10/7 "object face" units, the model's faces flying off, and smoke 7/3)
    repair delay: the building's plan +0x94 = SW_BLDG_DAMAGE_DELAY (exe 2000, file 1200 turns: 100 s), counted
      down by the plan (0x4B8BB0, state 2): no repair until it reaches 0; at 0, 0x40AFD0 (probably the smoke
      removal)
    the plan's +0xA0 = the attacker's tribe
  no wood left: the building is destroyed (stats[tribe][7] += 1, sound 0x34)
```
- So damage goes through an accumulator, not straight to wood: one brave hacking (7 per turn, −1 per 4 turns
  decay) takes about 300 turns (25 s) per 100 wood, plus its walks between spots; a small hut (300 wood) about
  75 s, a warrior about 14 s per 100 wood (estimates, not measured). Several attackers add up. Firewarrior shots
  (100 file) and blasts (`BLAST_DAMAGE_BLDG` 40) feed the same accumulator.
- "Unusable for a while": a building destroyed this way leaves ashes on its footprint, which cannot be built on
  for about 8.7 min ("Building ashes").

### Burning, flooding, attacks and moving ground [exe]
Traced 2026-12-08.

**Burning.** Entering the burning state, a building creates up to 6 fires (scenery 0xA), one per fire point of
its footprint shape (each point gives an offset in 32-unit steps and an intensity multiplier), each with a
135-turn countdown and no smoke puffs; the building's own people standing on a fire point's cell panic. A fire
grows to full intensity in about 10 turns, holds, fades over its last 28 turns, with a final ember at 4 turns
left. There is no second, building-local flame.

**Flooded sinking** (the stand-in controller lives 80 turns, no splash, spawns nothing):
```text
lean direction: count the land cells round the footprint in 8 compass buckets; score of d = buckets d-1, d, d+1;
    the best wins (ties: lowest), re-picked only while some footprint cell is under water; lean = d * 256
every turn: sink rate starts at 1 and grows by 2 every 8 turns up to 20; height -= rate
    lean angle steps toward the target by 5 a turn
    yaw swing: speed +2 while turning toward the lean, -6 otherwise; at 0 the direction flips; speed cap 56
    tilt += the lean sector's unit vector * 8 per axis, clamped at +-625
    once a tilt axis passes 56: the building also slides along the lean, 2, 4 ... up to 26 units a turn
```

**Attacks.** At the door an attacker shakes the building every turn for 16 turns, then pulls out one occupant
(who becomes its pre-fight opponent) at most once per 32-turn window. Everyone is thrown out at once only by a
wear hit when the building's old build stage is 3 or more, or by fire. In build state 1 a building counts as
defended while any person not of the attacker's tribe stands on its plan's cells (its builders included). A
partial explosion throws off the faces of the stage being lost (stage 0: faces of the first stage; stages 1-3:
that stage's and the previous stage's wood faces; finished: the finished-only faces plus the last wood faces).
The "±2" shake is a tilt of 2/2048 of a turn, not a position jitter (inferred). The attack alert is limited to
one per turn. Firestorm's fireball blast wears every building it reaches by 40 on its first turn.

**Moving ground (level 10).** A "set" effect saves a 25 × 25-cell area's heights and up to 50 objects, flattens
the area to 0 and deletes them. An "invoke" effect later destroys whatever stands there, re-creates the saved
objects for its own tribe, already damaged (their wood reduced by one stage's worth: a small hut comes back at
stage 2, medium and large huts at stage 1), raises the land by 4 a turn from 1100 below (275 turns, about 23 s)
with sounds 0xAF and 0xB0 and a screen rumble, then puts the buildings in build state 1 needing wood, repaired as
usual. There is no Earthquake-style shaking.

**Training huts** have 5 slots; the queue head is admitted every 16 turns and a training converts every
non-output occupant at once. The measured one-at-a-time, 100-turn spacing is not explained by the code (probably
the computer's script sending trainees one by one; unverified).

### Building ashes ("Damaged Ground") [exe]
The ashes are a mark on the landscape, not a sprite, a model or a unit: the destroyed building's footprint cells
get the map-cell flag 0x4000000 and their blend byte (cell +0xA) forced to 127, the landscape texture then draws
its darkest "cliff" colour row there. Mouse-over text: lang00 string 0x348 (840).
```text
map cells: 0x8A03E4, 16 bytes, 128 per row; +0 flags (0x2 units, 0x10000 reincarnation site, 0x4000000 damaged
  ground, 0x8000000 lava), +4 height, +0xA blend byte (normally clamp((max neighbour height − min) / 8, 1, 127),
  0 at height 0, from level_land_processing_2 0x44DF40, which skips flagged cells), +0xD precomputed brightness
  byte for the landscape texture (see "Terrain land colour"), +0xE high nibble downhill direction (0 flat, 1-8
  compass, low nibble a precomputed ambient-light term, also "Terrain land colour") - same 0x44DF40, see
  "Volcano lava flow"

a building losing its last wood (wood +0x96 <= 0 on its shape +0x82):
  attack accumulator 0x4092A0 (branch 0x409498), fire 0x408AB0 (0x408C38), whirlwind 0x4980A0 → 0x40B130
    make_ashes(shape)  0x40B230
    delete the shape and the building, stats[tribe][7] += 1
make_ashes 0x40B230:
  own tribe, not type 0x13: 0x499D90(0x4000, 0x253)   (probably the "building lost" alert, not checked)
  every footprint cell (0x4B9E20, building-type table 0x59DF3C, mask bit 0x2): +0xA = 127, flags |= 0x4000000
  damage smoke 7/0x4C (0x40B320) lasting DME_RESTORE_TIME + rand(256)
  scorch_add(kind 1, position, building type)   0x4509D0
scorch list 0x969E9F: 100 slots × 8 bytes (age, kind 1 footprint / 2 rectangle, phase, size, position);
  full: the oldest slot is cleared at once and reused
scorch_tick 0x450A70 (from 0x4ECA09), on turns where turn & 15 == 0, every slot: age += 16
  phase 1: age >= DME_RESTORE_TIME (exe and file 6000) → phase 2
  phase 2 (0x450B30): every flagged cell with +0xA >= 0x5C: +0xA −= 2, at <= 0x5C the flag is cleared;
    a pass changing nothing → phase 3, the area's blend recomputed from its slopes (0x44DDF0)
  phase 3: slot freed
placement 0x44EE50: a cell with flags & 0x4010000 cannot be built on
```
- Durations: 6000 turns (500 s, ±15 from the 16-turn check) of full ashes, then a 288-turn (24 s) fade, 127 to 91
  in 18 steps of 2; the building ban lasts about 6290 turns (8 min 44 s) per cell.
- Drawn (`set_texture_landscape_main` 0x4BE330, texels 0x4BEC09-0x4BECB1): for each rendered quad (the 4 cells at
  (x,z), (x+2,z), (x+2,z+2), (x,z+2)), each corner samples that ONE cell's own +0xA directly (no averaging across
  neighbours at this step) - +0xA / 4 picks one of the 64 rows of the 128-wide table 0x5D45CC (8 KB, named
  `set_cliff_palette`, probably `data/cliff0-N.dat`, guessed from its size); a non-zero +0xA also adds 0x4B to
  that corner's own altitude colour index (height + 0x4B, max 0x3FE). Both values are then interpolated smoothly
  across the quad like any other vertex colour (the code computes per-corner deltas scaled by 0x1000 for the
  fill) - **this, not any lava-specific effect, is why adjoining hot cells visually read as a soft round blob
  per cell that fuses into a connected glow where two hot cells share an edge**: a single hot cell peaks at its
  own corners and fades toward cold neighbours, while two adjacent hot cells keep their shared edge bright, with
  no dip between them. The SAME mechanism colours every slope/cliff/ash tile; lava is just the fastest-moving,
  highest-contrast case of it. Ashes are row 31, the darkest a normal slope reaches; lava goes up to 0xFF (rows
  32-63, presumably glowing) and cools back to 127. **No animation exists in this draw path or the palette
  table itself** (confirmed: `set_cliff_palette`/0x4BDB50 has only 2 call sites, both one-shot level-asset
  loaders - `load_al0`, `load_bigf0_cliff0_disp0` - never called again per frame or per turn, and nothing in
  `set_texture_landscape_main` reads the turn counter, a PRNG or any oscillator) - **the "brighter, then fading"
  look is the blend byte's own real value doing exactly what "Volcano lava flow" and the ash table above already
  describe** (rising to 0xFF as a cell matures and spreads, falling 8/turn over its 16-turn wind-down, then 2/turn
  as the resulting permanent ash cools from 0xFF back to 127), reflected straight into this same per-cell colour
  lookup every frame - not a separate pulsing/flicker effect layered on top. The row colours themselves were not
  checked. Only other visual: the long damage smoke.
- No elevation-vs-theme override sits anywhere above this mechanism: both lookups (bigfade row, cliff row) are
  keyed by height/blend into whichever table the level's own theme loaded once, never by a global height band
  independent of theme (see terrain-textures.md "bigfade"/"cliff" and TODO.md "Terrain" for the reimplementation
  gap this explains - a hardcoded universal "snow at high elevation" band with no counterpart here).
- Ashes or not:

| Destroyed by | Path | Ashes |
|---|---|---|
| attackers (melee, shots, blasts) emptying the wood | 0x4092A0 → 0x40B230 | yes |
| fire (lightning 0x408CB0, firestorm, lava → state 4) | 0x408AB0: fire timer +0xA7 127, occupants out at 0x77, one −100 wood hit at 0x4F | yes, if that hit empties the wood; else back to state 1 |
| whirlwind pulling the wood out | 0x4980A0 → 0x40B130 → 0x40B230 | yes |
| earthquake shake (turns 24, 56, 88, 20/128 chance per building) | 0x50D9A0 → effect 7/0xE (init 0x50FE60) → 0x4980A0(b, 1): −100 wood dropped as a pile 5/0xB, then a partial explosion | yes, if the wood runs out |
| foundation check (terrain no longer fits): the earthquake's sinking, swamp, flatten, land changes | 0x408080 → state 3 sub 1 | no: explodes |
| volcano | 0x50E5FB → state 3 sub 1 | no (its own lava cells are damaged ground) |
| foundation sub 2 | 0x4082A0 | no |

- State 3 (0x406F40, from the class-2 dispatcher 0x403280): a 2-turn countdown (+0x67); at 1 everyone inside is
  thrown out (0x407490); at 0, sub 1 a partial explosion (0x407860) and a blast 7/1, sub 2 a unit 10/0x13; then the
  building is removed (0x403860, landscape 0x403A00) without calling 0x40B230.
- Other damaged ground, same flag and list: lava squares (0x512B94, kind-2 rectangle at 0x513096), the earthquake
  effect 7/0x1A (0x50D9A0, rectangle at 0x50DFB7), one cell at 0xC4 (0x5134C0); the volcano cone sets the flag
  without a list entry (how it clears is not traced); 0x515AC0 clears a cell outright (caller not traced).

### Firewarrior fire [exe]
A firewarrior attacks from a distance with its own attack-order sub-states (person `+0xA8`, in 0x51A2A0): it
faces the target, throws, then waits for its reload.
```text
range (0x51F990), a square per axis around the firewarrior:
  cells = 11 (person table +0x18 of type 6) × ALT_BAND_<b>_SUPER_INCR / 256,  b = clamp(height / 128, 0, 7)
  + 4 in a drum tower;  cells |= 1;  reach = cells × 256 + 56 units
  then a line of fire, sampled every 384 units (from 0x51FAA2, not read in detail)
  the caller at 0x4E938B passes a flag adding 2 cells after the odd step (0x51FA10); option 0x89D17C bit 0x2:
  19 cells whatever the height
  file (80 % at band 0 .. 150 % at band 7), reach per axis: bands 0-1 9 cells (2360 units), band 2 11 (2872),
  bands 3-4 13 (3384), bands 5-6 15 (3896), band 7 17 (4408); a drum tower adds 4 before the odd step
  (exe: 100 % everywhere, 11 cells)
throw (+0xA8 = 0x2C): anim 7 (the firewarrior throwing fire, 5 frames, 1 turn each), speed 0 (halved instead
  when aboard AND aloft, `+0x10` bit 0x2000000: only in a balloon; in a boat it is 0 - and neither slows the
  vehicle itself, see "Driving: the driver is only a moving/stopped switch"), and at once fire(self, target)
  (0x51FBF0):
    two shots 8/6, one per hand: started 96 units to the left and to the right of the thrower, at its height
      + its own height (+0x1C) + 16; launch sound 0xA1
    only the second (right) one hits; the left one only flies (its arrival does nothing)
    a ghost firewarrior's shots are ghosts too (+0x10 bit 0x800): they do nothing
    reload (+0xB2) = SW_FIRE_RATE (exe 36, file 25), SW_FIRE_RATE_TOWER (36) in a drum tower;
      bloodlusted: >> BLOODLUST_SW_BLAST_X (exe 2, file 3: 25 → 3 turns)
reload (0x4D42A4, every turn for type 6): −1 per turn; its last step only on a turn where class_counter & 3 == 0,
  so 25-28 turns (2.1-2.3 s) between throws with the file values
```
The shot 8/6 (init 0x4BBCF0, per turn 0x4BBF30, in the main loop's own list):
```text
speed 512 units per turn (1 cell), homing: aims at the target's position + its height + 16 every turn (a building:
  its door point at ground height); arrived when within one turn's move (3D), then a last 15/16 step
every turn: a smoke puff 7/3 at its position (a trail); own people standing still in the 3 × 3 cells around it get
  +0x10 bit 0x400000 (cleared each turn by their own update; probably a duck or flinch, unverified)
the hitting shot carries a ground light (`sunlight_update_unit_landscape` 0x4010B0(shot, 2, 4, 0): one of 50
  dynamic lights that brighten the landscape under it)
arrival of the hitting shot: snapped onto the target, sound 0xB2, then hit (0x514410):
  every enemy (not of an allied tribe, 0x416D70) in the impact cell:
    person: 100 (× BLOODLUST_DAMAGE_X when the shot is bloodlusted), killed → credited to the thrower
    vehicle: 100;  tree (scenery flag 4): set burning (+0x65 = 1, +0x61 = its cell)
  the target, if it was in that cell:
    person: + SW_BLAST_DAMAGE (exe 400, file 100; SW_BLAST_DAMAGE_TOWER 400 from a drum tower)
              × SW_BLAST_DAMAGE_<type> % (exe 100 % all, angel 10 %; file: warrior 5 %)
            a shaman inside a building or vehicle: max_life / 2 instead (0x5AA5E8 = 128 / 256)
            a firewarrior target fires back (0x520610), an angel of death reacts (0x4DE570)
    building (its own cell): structural damage SW_BLAST_DAMAGE (0x409200) and set burning (+0x65, +0x61)
  every person hit is thrown: dead, or a type without person-table +0x31 bit 0x2 (brave, spy, firewarrior,
    shaman): 64 units per turn away from the thrower + 110 up (blown, "Person physics"); a living warrior or
    preacher only hops (vertical speed 36); a building or vehicle holding the person is flagged (+0xA0)
```
So with the file values a firewarrior's hit costs a brave 200 (100 in the cell + 100 targeted), a warrior 104
(5 % stored as 12 / 256, so 4), and
anyone else standing in the target's cell 100. The live capture of "Combat" shows those 200-life steps.

Drawn:
- The shot: hfx 1120-1123 (`hfx0-0.dat`, alpha range: a 16 × 16 white-yellow fireball, 4 frames), draw class 29
  (table 0x5A6AF8 row 29); the volcano's small fireball 8/7 uses the same sprite (0x4BC537), the big 8/8 hfx 1248.
  1124-1127 (the same ball shrinking: 14, 11, 9, 5 pixels) follow it, probably its fade (not traced).
- The trail: a smoke puff 7/3 every turn (init 0x50BF60): hfx 314-321 (a 15 × 16 puff dissipating over 8 frames),
  rising 20 units per turn, 4 turns of life, its randomness from a second generator (0x89BC72, not the game's).
- A light on the ground following the hitting shot; no explosion sprite at the impact (none spawned by the hit),
  only sound 0xB2 and the victims thrown.
- The thrower: anim 7 (5 frames, gear drawn in).

### Measured (a level against tribe 1, `fightwatch.py`, about 500 turns) [measured]
- Timings as traced: the opening blow 6 turns, the target flung when the attacker has 2 left; moves 2, 3, 4 last
  6, 7, 7 turns, a hit 7 (4 then the knockback for move 2); a firewarrior's move or hit 14. A pair exchanges
  about every 8 turns (0.67 s). With the attacker already in reach, a pre-fight lasts about 8 turns before the fight.
- The ring radius is 180 (two fighters 179 apart). Fights were always 1 against 1-3, never 2 against 2.
- Moves 2 and 3 cost both fighters health, move 4 only the target, as traced.
- The opening blow's flight: 190-370 units on its first turn, then slowing: 0.7 to 2.5 cells in all (the long ones
  kept sliding for up to 10 turns, probably downhill: "Person physics"). The fight's knockback (sub 7): about 50.
- Damage fits `FIGHT_DAMAGE × life / max_life` only with each person's own maximum (`+0x6C`), which is not always
  `LIFE_<type>`: these braves fitted about 800 (tribe 0) and 970 (tribe 1), and a warrior's blows (270-320 against
  braves) fit about 1450-1620 instead of 1800. Explained since: the maximum is rolled per person in
  [3/4 `LIFE_`, `LIFE_`) ("Starting and maximum life").
- Healing, outside and inside fights, every 8 turns (turns that are multiples of 8): brave and preacher +4,
  warrior and firewarrior +6, as traced ("Health and healing").
- A second capture (4 tribes, about 1700 turns) adds:
  - a shaman target is flung by the pre-fight's opening blow like anyone (about 3 cells, sliding): only the fight's
    knockback spares her, as traced; in the fight she only used moves 4 (5 turns) and the 7-turn hit, and healed
    +32 every 8 turns;
  - the same id was read in 2-3 slots of one fight (#1620 in fight #1134, turns 904-941; #1298, #1292), `n`
    counting them, and that person's move timer then dropped 2 per turn (turns 911-913: 6, 4, 2) as if handled
    once per slot. Doubtful (not seen in the game, the watcher reads memory while the game runs): unverified, to
    check with a raw dump of the fight's `+0x70` slots and the person's `+0x9D`;
  - pre-fight mode 2 seen: both people walking side by side (about 82 units per turn) for up to 100 turns, the
    target stopping at its building's door, then thrown away from it (about 2.8 cells over 10 turns, the speed
    rising to about 185 per turn before slowing, faster than the traced ejection; slope not checked) while the
    attacker runs up (sub 5);
  - people leave a fight or a pre-fight into state 10 (an order), state 2 (drowning), state 14 (both cases were
    preachers, so probably preaching; not traced), kept in the fight's list for 15+ turns, and state 44 (struck by lightning).
- Edge cases seen: the attacker in one pre-fight became the target of another, and the first one stood
  stalled (attacker in sub 4) until a fight took it away; a fighter walked off by an order was pulled into a new
  pre-fight and its fight ended; a person kept running in a pre-fight for 11 turns at negative life (hurt by
  something else) before dying.
- A third capture (`fightwatch.py --fire --no-fights`, turns 2548-2901, 4 tribes) of firewarriors:
  - damage as traced: a brave or preacher target loses 200 per throw, a warrior target 104 and the warriors standing
    in its cell 100 each (up to 6 hit by one throw); throws stack: 2 firewarriors on one brave 400, 3 of them 600
    (the shots arriving the same turn);
  - the bolts fly 3-8 turns, their aim point updated every turn while the target walks (homing);
  - one firewarrior on its own threw every 27-28 turns; between throws it went to state 19 (not traced) for about
    20 turns, then back to its attack order (state 10, sub 10 or 11);
  - throws happened at up to 9.4 cells (per axis) from height 0 and 13 cells from height band 3, within the reach
    above (the target walking away after the check);
  - one firewarrior at height 0 threw 5 times at the same preacher, standing still at height 186 about 5.8 cells
    away: each pair ended within one move of it, at the same spot every time, and it never lost life: probably blocked by a building
    (seen in the game, not traced);
  - the reload byte (`+0xB2`) sometimes read 252-255 on firewarriors that had read 0 a turn or two before, then
    counted down one per turn as usual: five of them stood in their attack order (sub 10, `+0xA8` = reload) next
    to their target for 20+ turns without throwing. The countdown (0x4D42A4) stops at 0 and cannot wrap, and no
    writer of `+0xB2` found sets 255 for a firewarrior (the others are the spy's and other states' flags): open;
  - healing as traced: +6 per 8 turns for firewarriors, on turns that are multiples of 8;
  - wildmen (type 1, tribe 255) going from 32 life to 0 about every 40 turns: they walk into water on their own
    and drown, unrelated to fighting (out of scope here).

Strength per type (exe default / `constant.dat`); it falls with the attacker's health, never under 32:

| Type | `LIFE_` | `FIGHT_DAMAGE_` | Full-health blows to kill a full brave (file, estimate) |
|---|---|---|---|
| brave | 1400 / 1000 | 60 / 60 | about 21 (60 falling to 32 as the attacker weakens) |
| warrior | 1800 / 1800 | 180 / 360 | 3 |
| preacher | 1400 / 1100 | 60 / 60 | about 21 |
| spy | 1400 / 600 | 60 / 60 | about 21 |
| firewarrior | 1200 / 700 | 180 / 60 | about 21, at half the rhythm |
| shaman | 900 / 2000 | 60 / 60 | about 21 |

- The file spells the shaman's constant `FIGHT_DAMAGE_SHAMAN`, the exe table `FIGHT_DAMAGE_SHAMEN`; if
  `read_levels_const` matches names exactly, the file's line is ignored (both are 60: no effect).

## Health and healing [exe, measured]
`unit_processing_class_1_person` (0x4D3B2C) calls the life step 0x4D43A0 every turn for every person, unless its
state has flag 0x1 in the state table 0x5A6F79 (stride 5): states 2 (drowning, set by this step), 3 (dying), 22,
24, 27, 28, 37, 40, 42 and 44 (struck by lightning). The fight (25) and pre-fight (29) states do not have it: people
heal and die normally while fighting.
```text
in the air (+0xC bit 0x80000, blown or flung):  nothing: no healing, and no death until it lands
cheat flag 0x89D17C bit 0x80:                   life = max_life (+0x6C)
life <= 0:                                      state 3 (dying), previous state kept in +0x7D
heals (person table +0x30 bit 0x8) and turn & 7 == 0:
    life < max_life: life += heal (person table +0x1A, a byte; no clamp to the maximum)
    else:            last attacker (+0xB0) = none
low health (+0x14 bit 0x1000, the sparkles) = life <= max_life / 4
+0xC bit 0x8 (set on fire) and not already state 31: state 31 (burning)
```

| Type | Heals | Per 8 turns | Per second | Full from empty (file `LIFE_`) |
|---|---|---|---|---|
| wild | no | | | |
| brave | yes | 4 | 6 | 1000: 167 s |
| warrior | yes | 6 | 9 | 1800: 200 s |
| preacher | yes | 4 | 6 | 1100: 183 s |
| spy | yes | 4 | 6 | 600: 100 s |
| firewarrior | yes | 6 | 9 | 700: 78 s |
| shaman | yes | 32 | 48 | 2000: 42 s |
| angel of death | no | | | |

### Starting and maximum life [exe, measured]
Every new person goes through `init_person` (0x4D5920). `LIFE_<type>` (person table `+0x10`) is the
`constant.dat` value at run time: `read_levels_const` writes the file's `P3CONST_LIFE_*` lines over the exe defaults
before any person exists.
```text
L = LIFE_<type>
type heals (person table +0x30 bit 0x8: every type but the wildman and the angel):
    max_life (+0x6C) = L * 3/4 + rng() % (L / 4)       # integer divisions; one less on level id 12 (0x89C6DD)
    life (+0x6E)     = max_life
else:
    max_life = 0, life = L                               # the life step's caps and the 1/4 sparkles never apply
brave of tribe 0 in tutorial mode (0x89C668 bit 0x4): rolled again, a second rng() draw, on 2 * L:
    max_life = life = 2L * 3/4 + rng() % (2L / 4)        # no "one less" on level 12 here
```

| Type | `LIFE_` exe / file | Starting = maximum life at run time |
|---|---|---|
| wildman | 32 / no line | 32, fixed (no `LIFE_` constant names it: exe table only) |
| brave | 1400 / 1000 | 750-999; 1500-1999 for the player's (tribe 0) braves in the tutorial |
| warrior | 1800 / 1800 | 1350-1799 |
| preacher | 1400 / 1100 | 825-1099 |
| spy | 1400 / 600 | 450-599 |
| firewarrior | 1200 / 700 | 525-699 |
| shaman | 900 / 2000 | 1500-1999 |
| angel of death | 10000 / 10000 | 10000, fixed |

- Matches the fight capture ("Measured"): braves fitted maxima of 800 and 970, warriors 1450-1620, and wildmen
  read 32. The roll uses the one game generator, so it is part of the lockstep stream.
- `0x89C668` bit 0x4 is a special-level flag: set when level id 54 (a save of it) or 79 is loaded and at
  0x4B1E4E, cleared on every other load. Campaign play has it clear. It is the tutorial flag (`setup_tutorial`
  sets it); it also skips the stranded damage, changes Blast's push ("Blast push and flight") and makes every
  preacher conversion roll succeed at the full, unhalved first interval ("Preacher conversion").

- The heal amounts are not named constants (`constant.dat` cannot change them). The live capture of "Combat" shows
  the same +4 (brave, preacher) and +6 (warrior, firewarrior) on the turns that are multiples of 8, inside fights.
- Being thrown delays death: a person at life ≤ 0 keeps moving until it lands (the capture's runner at −144 for 11
  turns was flung by a firewarrior's bolt).

### Drowning [exe]
The life step's very first call, every turn, is a drowning predicate (`0x4EEFF0`), which defaults to "yes,
drowning" and only a handful of specific conditions escape it:
```text
not drowning if: flags +0xC bit 0x2; a per-instance exemption table (0x5A7BA8, bit 0x2 - checked, no person
    type is ever exempt via it); airborne (+0xC bit 0x80000); standing ABOVE the real ground/water height
    (calc_point_height 0x44E940 vs +0x41, e.g. a boat deck); is_land_at (0x44F980) true - solid support; inside
    something (+0x9F != 0)
otherwise, re-derive the FINE per-pixel coastal shape (the same table 0x5AA328 used elsewhere for a cell's
    coast shape, but testing only byte+0 bits 0x3C - no "is this really a shore shape" gate) at the unit's
    EXACT current position:
  shape 0 (pure land) or 1 (pure sea)  → drowning
  any boundary shape (2-15)            → drowning unless flags +0x10 bit 0x1000000 is set
```
**Correction, traced this session**: the sink-and-kill sequence described in "Blast push and flight" for a
person **blown into open water** is not a separate, dedicated mechanic - it is this exact state (person state
2, `pop3-rev-analysis.md`'s person_states.tsv row 2, per-turn body `0x4D5B60`). That handler's own outcome
roll (`0x4EF140`, called with the per-type pair `0x5A706A`/`0x5A706C`) is:
```text
every turn while in this state:
  if is_land_at(pos) (0x44F980 - solid support): pop back to the per-type default state (table 0x5A7064) at once
  else: height (+0x41) -= 16                      # the per-type "sink rate", 0x5A706A
        if height <= -256: life = 0 (forced, not a subtraction); state -> 3 (death)
                                                    # the per-type "kill depth", 0x5A706C
        else: no transition, stays drowning (sinks further next turn)
```
Checked across every person type in the exe's table (wildman through angel): **uniformly -16/turn, -256 kill
depth for all eight** - the table is type-indexed but carries no actual per-type variation. A clean kill after
exactly 16 turns (1.33 s at 12 turns/s) of continuous submersion, counted from the first turn `is_land_at`
reads false - **not a per-tick damage subtraction**, and independent of the unit's current or max health (a
high-HP unit like the shaman drowns in the same 16 turns as anyone else). This matches the three live-observed
blast cases below exactly (same -16/turn, 16-turn count, -256 depth, forced-to-0 life), confirming it is the
SAME code path, reached either by walking into deep water (this predicate) or by a blast-blown landing in
water (which sets flags +0xC bit `0x2` on arrival, almost certainly to self-exempt from re-deriving this
per-turn predicate while already locked into the state - the bit clears again at the moment of death).

This runs **every turn, with no timer**: a unit's exact sub-cell position decides drowning fresh each turn, at a
finer grain than the per-cell coastal-shape class used to pick a destination elsewhere (e.g. "Wildmen"'s shore
search). A "shore-shaped" cell is, by construction, part land and part sea at this fine grain - standing
anywhere in one is not inherently safe, it depends on exactly where in the cell.

### Drowning splash [exe, measured]
Exact provenance (function addresses, jump-table entries, the live log) is in pop3-rev: `docs/functions.tsv`,
`docs/effect_states.csv` (effect state 52), `docs/sound.tsv` (0x11, 0x2C) and `docs/cheat.md` "Drowning splash,
live". The splash is its own short-lived effect unit, spawned **once**, when the person goes under:
```text
person enters the drowning state (person state 2), on that turn only:
  play sound 0x11                                   # the drowning cry
  spawn one effect "splash" (effect type 0x41), owner = the person's tribe, at the person's exact x/z
splash, on creation:
  height = the terrain/water surface under it       # 0 on the sea
  play sound 0x2C                                   # its own splash sound
  drawable = a camera-facing billboard sprite, frames 1304-1319 (16 frames), no velocity, never moves
  life = 16 turns
splash, every turn (effect state 52):
  if it stands on land: removed at once            # (on its scheduling turn only, see below)
  else: life -= 1; removed when life reaches 0      # 16 turns = 1.33 s
```
- It does not repeat while the person sinks: one splash per drowning, however long the person stays in the
  state. Both sounds play on the same turn (the person's cry and the splash's own sound).
- Its lifetime equals the drowning time: a person who stays under dies 16 turns after going in, the same turn
  the splash disappears (measured: splash created the turn the person entered the drowning state, life 16
  counting down to 1, gone 16 turns later, the person's life forced to 0 that same turn).
- The visible splash motion is entirely the sprite animation (frames 1304-1319, which sprites.md listed by eye
  as "a water splash (drowning?)" - now confirmed). Its frames advance on the shared per-drawn-frame animation
  clock, not per turn; the exact rate for this draw class was not traced. Seen live from a normal camera
  distance: orange-lit droplets around the person at impact, then thin vertical streaks on the water.
- The land check only runs on the splash's own scheduling turn (its per-class counter at 0), so in practice it
  only matters for a splash spawned over land by one of the other spawners below; a drowning splash is always
  on water.
- The same splash is spawned by: the death spirit's "climbing" rise when the person died in a drowning spot
  ("Death and the spirit rise", at the water surface), flying building debris landing in water, a landing
  routine that picks a dust puff on land and the splash otherwise, and one more object kind at or below water
  level (not identified). It is not Firestorm's water impact effect (effect type 0x2B, sprites 1152-, sound
  0x55, "Fireball impact"), a different effect.
- While drowning, the person is also turned every turn to face its own tribe's camera (the point 16384 units
  out from that tribe's camera focus, behind its yaw), so the drowning pose is shown front-on to that player.

### Stranded [exe, measured]
Our `Action::Stranded` (units.md) is person state 33 (`pop3-rev/docs/person_states.tsv`). Entered when the generic
movement step finds the next step blocked by the mover's own per-type climb limit (`WALK_ALT_DIFF2`) with no way
round (any type, the shaman included). `STRANDED_DAMAGE` is not a named constant in the exe or `constant.dat`: the
value is a literal in the state's handler (0x4D9650).
```text
entry: timer (+0x70) = 0, idle pose (VSTART 6; 10 when carrying wood), sub-state 0
    option flag 0x89D17C bit 0x2: life = 0 (dies at once)
    else, a unit of the local player blocked within 2 turns of the player's move click: sound 0xE1 (the
    shaman 0xE2) and advisor message 0x25B ("no entry", "Notifications")
every turn with class_counter & 7 == 0 (every 8 turns, at the person's own phase):
    ceiling = 32   if its tribe has flag +0x941 bit 0x40 (no breeding: the wildmen's)
              352  if its tribe is human (+0xC1F == 2)
              864  otherwise (computer)
    timer < ceiling: timer += 7                       # the grace period: no damage
    else, unless global flag 0x89C668 bit 0x4: life -= 56
the life step (0x4D43A0) still runs in state 33: heals as anywhere, on turns that are multiples of 8
then the escape attempts (sub-states 0-3, up to 8 waypoints through the same blocked-step test), and the
    per-type default state on their exits: walking again once the ground allows it
```

| Tribe | Grace (8-turn checks) | Grace | Then | Full person dies after the grace (estimate) |
|---|---|---|---|---|
| human | 51 | 408 turns, 34 s | 56 per 8 turns | brave (≤ 999, +4 heal): about 20 hits, 160 turns, 13 s; shaman (≤ 1999, +32 heal): about 84 hits, 670 turns, 56 s |
| computer | 124 | 992 turns, 83 s | the same | the same |
| wildmen | 5 | 40 turns, 3.3 s | one hit kills (life 32) | 48 turns, 4 s, from stranding |

- Leaving the state and coming back restarts the grace (the entry zeroes the timer).
- `0x89C668` bit 0x4 is clear in campaign play ("Starting and maximum life").

### Death and the spirit rise [exe]
Death (state 3, `0x4D5CF0`, entered when life ≤ 0) does the shaman-specific mana-loss ("Shaman death") inline,
pushes the corpse's own pointer onto a small global one-slot-per-death LIFO (`0x892443`), spawns a 7/0x4D
death-puff effect, and allocates a **new class-10 object** - the "spirit" - which is not a state on the dying
unit itself but a separate controller that only references the corpse for cosmetic lookups.

The spirit's own setup (`0x502910`) pops the corpse off the LIFO and picks one of (at least) two different rise
variants for class-10 state 12 (dispatch `0x5029D0`, by its own sub-state `+0x2D`):
```text
sub-state = 3 ("climbing") if the corpse's type is WILD (1) - unconditionally, regardless of cause of death
sub-state = 3 ("climbing") if any OTHER type, but only when 0x4EEFF0 (the drowning predicate above) is
    currently true for the corpse - i.e. it died while standing in a drowning-eligible spot
sub-state = 0 ("calm") for any other type, otherwise
```
```text
sub-state 0, "calm" (0x5029EF): 4-turn timer; a per-type object id (table 0x5A6EA6) → VSTART 38 for every
    follower type (tint only differs by draw class), 85 for the shaman. No altitude change: a stationary rise.
sub-state 3, "climbing" (0x502BA3): 32-turn timer; a per-type object id (table 0x5A6EB8) → VSTART 31 for a
    wildman (the SAME clip already documented as the "flung in the air" blast-knockback tumble animation), 40
    for a follower, 45 for the shaman. Every turn: altitude += 40 world units (no gravity, no deceleration - a
    real, sustained, roughly 2.5-cell vertical launch over the full 32 turns); when the copied type is
    specifically wild, ALSO spins facing by 91/2048 every turn - a continuous spin found nowhere else.
```
**So a wildman's death always looks like a straight, spinning launch into the sky, reusing the tumble/flung
sprite - never the calm rising-ghost pose everyone else normally gets.** Anyone else only gets that same
launch (without the spin) if they happen to die while standing in a drowning-eligible spot; otherwise they get
the brief, stationary, per-type-tinted "ghost" variant. This directly answers "why does a wildman's death look
different" and is a different claim from the existing art-reference note that spirit rising is "a see-through
copy rising, drawn in post" for everyone alike (true-ish for the calm variant, not for the climbing one, which
is a real sprite object with real upward velocity).

Corrected 2026-12-08: the "calm" sub-state 0 is not a 4-turn rise on its own but the start of a full chain, see
"Shaman reincarnation timing". `DROWN_DAMAGE` (60/turn) is **not**
what the original does - see "Drowning" above, traced this session: a fixed 16-turn/-256-depth forced kill, not
a per-tick damage subtraction. A live check to directly observe timing:
`livemem.py` watch a dying unit's new class-10 object's `+0x2C`/`+0x2D`/`+0x41` (altitude)/`+0x74` (copied type)
for ~40 turns, comparing a wildman dying on dry land (expect climb+spin immediately) against a follower dying on
dry land (expect the brief calm variant) and a follower dying in shallow water (expect climb, no spin).

### Shaman reincarnation timing [exe, measured]
Traced 2026-12-08 (spirit, class-10 state 12), and measured on level 1.
```text
spirit sub-states: 0: 4 turns -> 1: 128 turns on the ground -> 2: 3 turns -> 3: 32 turns climbing (+40 height
    per turn) -> 4: 300 turns, hidden -> 5: end
    starts at 0, or at 3 for a wildman or a person dying in a drowning spot
5 turns before the end of 4: shaman, her tribe still has no shaman and has people -> levelling effect 7/8 at
her reincarnation site ("Levelling") 5: shaman, tribe has no shaman -> a new shaman (type 7) at the site, sound
0x6B for the local tribe; delete
no spirit at all: SET_REINCARNATION OFF (tribe +0x93F bit 0x1), or the multiplayer lives counter reached 0
    (then the site sinks, tribe +0x93D bit 0x10000)
```
- The delay is fixed: **467 turns (39 s)** after death, **332 (28 s)** from a drowning spot. Mana and population do
  not change it. Measured: shaman killed at turn 18 366 (life set to 0), reborn at 18 834, 468 turns (the extra
  turn is the death state itself).
- A dead wood carrier's spirit drops its wood as piles (5/0xB, one per 100 carried, sound 0x0B) once 512 above the
  ground.
- Unverified: for a non-shaman, the end sub-state creates a wildman at a chosen spot when a world-population-below-
  cap test passes (never in the tutorial) - this would be a wildman respawn.
- Level flag 0x20 ("no reincarnation time") has no reader found.

## Vehicles [exe]
Class 4: types 1, 2 boat, 3, 4 balloon (airship). Init `init_unit_class_4` 0x463370 (state entry, jump table
0x46372C), per turn `unit_processing_class_4_vehicle` 0x463780 (jump table 0x463B78 by state `+0x2C`), then the
life step 0x463CB0 every turn in every state. Vehicle table 0x5A7938, stride 0x17 (types 1-2 and 3-4 identical):

| Field | Boat | Balloon | Meaning |
|---|---|---|---|
| +0x0 (u32) | 8000 (file 5000) | 8000 (file 5000) | `VEHICLE_LIFE_BOAT` / `_BALLOON`: life `+0x98` at creation and refill |
| +0x4 | 143 | 144 | object index of the model (`+0x33`, draw class 2) |
| +0x6 | 838 | 839 | not read by the vehicle code (unverified: a text id) |
| +0x8 | 5 | 2 | seats: passenger ids at `+0x7A`, count `+0x9E` |
| +0xA, +0xB | 1, 3 | 2, 4 | the type's parked and moving states |
| +0xD, +0xF | 0, 0 | 560, 200 | hover heights (see "Terrain changes"; parked balloon: ground + 200) |
| +0x13 | 600 (file 400) | 1000 (file 300) | `WOOD_VEHICLE_BOAT1` / `_AIRSHIP_1`, the hut's cost |
| +0x15 | 0 | 1 | flag 1: flies (selects the balloon branch everywhere) |

### Vehicle huts: how the hut itself produces a vehicle [exe]
Resolves TODO.md's "Vehicle huts" crew/work/spawn questions. Traced this session from `unit_processing_class_2_bldg`'s
(`0x403280`) own per-type-flag dispatch for state-2 ("operational") buildings (type-table `0x5A7228`+0x48 bit
`0x40`, set only for building types 13-16): the operational handler is `0x406600` (pop3-rev `functions.tsv`'s
own row has the full trace). Building type maps straight to vehicle type via the SAME per-type table's `+0x31`
field - a clean 1:1, confirmed by reading the exe's own table: type 13 -> vehicle 1 (boat), 14 -> vehicle 2
(boat), 15 -> vehicle 3 (balloon), 16 -> vehicle 4 (balloon).
```text
every turn:
  validate the hut's own +0x84 reference (a transient marker object, see below), clear if stale
  prune/count the crew array (+0x86, 6 word slots - not type-dependent, our CREW=4 guess is likely wrong):
      each slot resolved live; an idle crew member (own +0xA9 clear) is counted separately from a busy one
  if more than half the resolved crew would be idle: pick one idle crew member, mark it (own +0xA8=0x1F,
      +0x76 bit 0x10 set) - reads as "assign one more idle crew member to come help", not confirmed further
  if there is at least one idle crew member, the hut's own +0xA4 (word) is nonzero, and +0x84 is NOT already
      set: spawn a transient class-6/type-7 marker object at a per-type offset point near the hut (door-
      relative, through the same position table `0x59DF3C` "Training buildings"'s own row calls "none
      decoded" - decoded here), store its id in +0x84
  separately, gated on a clearance/pathing check (`0x4B9EF0`) at the spawn point:
      if +0xA4 < vehicle_table[+0x13] (the wood cost above, 600 boat / 1000 balloon): do nothing more this turn
      else: +0xA4 = 0; recompute the (possibly different) per-type spawn point; create the real vehicle
          (class 4, the mapped type, alloc_unit); delete the +0x84 marker if one existed
```
**+0xA4 is the hut's own wood-delivery accumulator for the SAME `WOOD_VEHICLE_*` cost already in the table
above** - not a separate "work in crew-turns" measure, and not the flat 1200 our own guess used: 600 for either
boat hut type, 1000 for either balloon hut type. This reads as the vehicle-hut analogue of the generic wood-
stock/stage primitive `0x4BA2C0` ("Building construction and wear") - a vehicle hut likely gets built normally
through that mechanism first (reaching stage 4, "operational"), then this separate `+0xA4` accumulator tracks
the ADDITIONAL wood spent producing each vehicle once operational - **what actually increments `+0xA4` per turn
was not located this session** (not written anywhere inside `0x406600` itself), so the real-world rate/time to
produce one vehicle is still open; the per-vehicle wood cost itself is now exact, though. The transient `+0x84`
marker's own class-6/type-7 behaviour (visual? a simple delay object?) was not traced either - open-populous's
"door queue" claim for building types 13-16 is a plausible read of the crew array above but not independently
confirmed by this pass.

### Vehicle huts: crew and wood trips [exe]
Traced 2026-12-08 (hut and crew). No per-turn production increment exists: the hut's store
(`+0xA4`) grows only when a crew member brings wood, up to 100 per trip. A boat costs 600 (6 trips), a balloon 1000
(10 trips).
```text
crew capacity = building type +0x20: boat huts 4, balloon huts 6 (entering refused when full; a shaman entering
evicts the first occupant) hut turn: n = crew inside, busy = crew on a trip
    n >= 2 and (n + 1) / 2 > busy: send the first idle one on a trip (one per turn)
    n == 1, idle, waited >= 80 turns: send it
    store >= cost, an idle crew member and a free spawn spot: store = 0; create the vehicle; that member boards
        as pilot; a computer tribe's hut then evicts every occupant (a human's crew stays)
idle crew mill about: walk out, go to a random point at the type's radius, stand 16-47 turns, repeat
trip: find wood near the hut -> walk -> chop / pick up 100 -> walk back -> 8-turn wait -> dump the load
```
- Vehicle huts have no door queue or door pull (building flag 0x20 is clear for types 13-16): crew only arrive
  when ordered in.
- Shaman casting from a vehicle: every spell except Land Bridge (refused, plus advisor message 0x261 in a balloon);
  nothing while she is still climbing aboard (+0x10 bit 0x400, until the seat animation's countdown reaches 3). In
  a vehicle she does not walk to the target, she waits for it to come in range, and skips her own cast pose.

### Drawing
- The model is a 3D object, not a sprite: `0x4EE700(&vehicle+0x33, 2, table+0x4)` sets the object index 143
  (boat) or 144 (balloon) and draw class 2 (`0x5A6AF8` row 2: renderer 3, the object path `0x4708D0`, the same
  as buildings and trees). The object record is `[0x895EC1] + 54 × index` (the `objs` record of objects.md).
- 143 and 144 are the boat and the airship in the layout of object banks 2-7 (objects.md: bank 0's 181 and
  182). In bank 0 they are warrior training huts, so the game's loaded object table follows the banks 2-7 layout
  (which file the game loads for a bank-0 level is still open, objects.md).
- The model is turned by the heading `+0x26` and two tilt angles, `+0x6C` (pitch, `0x47F930`) and `+0x6E`
  (roll, `0x47FA30`), 2048 per turn: the sinking, beaching and spinning below are these angles, not other models.
- Heading at creation (0x463BA0, called by the type inits 0x463220-0x46333D): on a coast cell, away from the shore
  (cell shape direction + 4, × 256).
- A parked balloon floats at ground + 200 (+0xF, 560 over a building or tall scenery); a moving one samples the
  ground ahead (0x4E8F00). Every balloon bobs, parked or not, carrying its passengers: "Balloon height,
  look-ahead and bobbing" below.
- Sounds: moving loop 0x4F (boat) / 0x4E (balloon), started with flag 0x40 (0x48A050) and stopped when it parks
  (0x48A770); destruction 0x4D (boat) / 0x4C (balloon), played on the blast.

### Balloon height, look-ahead and bobbing [exe]
Answers TODO.md "Balloons". The hover update (0x4E8F00) runs at the end of every moving turn (after the
movement pass 0x4E89A0), and in any state on a turn flagged "re-float" (`+0x92` bit 0x8000: set when the ground
moved under it, it was pushed, or the previous update had not arrived yet):
```text
hover_target(balloon):
  if its speed (+0x5F) is 0, or +0x92 bit 0x4 (a hold flag, setter not traced): sample only under itself
  else: sample 3 points straight ahead along its heading (+0x5D), at 2, 4 and 6 × speed
        (at cruise speed 110: 220, 440, 660 ahead) - NOT under itself
  sample(p) = ground at p (interpolated) + (cell flag 0x200 building or 0x2 tall scenery ? 560 : 200)
  target = max(0, highest sample)
climb towards it: at most 22 up / 16 down a turn (movement profile 13 +0xA / +0x12); within that, lands on it
  exactly and stops re-floating; otherwise flags itself to re-float next turn
```
- 560 and 200 are vehicle table `+0xD` / `+0xF`. The "tall scenery" cell flag 0x2 is kept by 0x44FAD0: set while
  the cell holds a scenery object whose type has scenery-table flag 0x80000. That is **trees (types 1-6, fruit
  trees included), totem heads (9), fires (0xA), reincarnation pillars (0xC), portals (0xE), islands and bridges
  (0xF, 0x10) and the level-scenery types (0x12, 0x13)**; not plants (7, 8), wood piles (0xB), rocks (0xD) or the
  stump (0x11). So a balloon hovers 560 over a tree or a totem exactly as over a building, never 450.
- No minimum clearance and no easing: the climb is linear, so a fast approach to a cliff can still be lower than
  200 over the new ground for a few turns.
- Speed (movement profile 13, the same 110 for boats, profile 12): cruise `+0x4` = 110 units/turn; while the
  driver moves, the vehicle's own speed goes up ×56/32 a turn (from at least 10) to 110, a balloon heading 56/2048
  (10°) or more away from the driver's destination aims at 110/4 = 27 instead; when the driver stops, ×22/32 a turn
  down to 1 (0x466A20).
- **Bobbing, every balloon, every turn, in every state** (the common tail of the vehicle turn, 0x463AC6):
  ```text
  t = class_counter (+0x2E) & 15;  tri = t <= 8 ? t : 16 - t                 ; 0..8..0
  d = tri × 128 / 256 (0, 0, 1, 1, 2, 2, 3, 3, 4, 3, 3, 2, 2, 1, 1, 0)      ; negated when +0x2E bit 0x10 is set
  height += d; every passenger's height += d
  ```
  The steps add up to 28 over 16 turns, then −28: a 32-turn (2.7 s) cycle. Parked, nothing pulls the height back,
  so it swings 28 units peak to peak. Moving, the hover update lands it back on its target each turn (d is never
  more than 4, under the climb rate), so it only shows as target + d, a ±4 wobble.

### States
| State | Kind | Per turn |
|---|---|---|
| 1 | boat parked | movement pass, starts moving (state 3) when its driver (0x466760) moves |
| 2 | balloon parked | same, state 4 |
| 3 | boat moving | 0x463F20 |
| 4 | balloon moving | 0x4641D0 |
| 5 | boat destroyed | sinks or explodes (0x4638E6) |
| 6 | balloon destroyed | rises, then explodes (0x4639C8) |
| 7 | empty, drifting to a resting place | 0x464480 |
| 8 | boat stranded on land | keels over (init 0x464710, per turn 0x4648A0) |
| 9 | caught by a whirlwind: spins, then explodes | 0x4649B0 (whirlwind [player]; the setter is not traced) |

### Life, damage and destruction
`+0x98` is both the hull's health and an abandon timer:
```text
life step (0x463CB0), every turn, every state:
  life -= 1
  life <= 0 (and not +0xC bit 0x100000):
      state 8 → +0x92 |= 0x400000
      boat: state 5;  balloon: state 6
  else if speed (+0x5F) != 0 or anyone aboard (+0x9E):
      life = VEHICLE_LIFE (file 5000)              ; full again every turn

damage_vehicle(vehicle, tribe, amount)  0x466F00:
  skipped when global 0x895DA7 bit 4 is set or the vehicle is of that tribe
  life -= amount
  callers: simple blast 7/1 (0x50B8C8): BLAST_DAMAGE_PERSON (exe 50) per turn of the blast, any vehicle in
           its radius; firewarrior bolt (0x514583): 100 to every enemy vehicle in the impact cell
```
- So damage only sinks an empty, stopped vehicle: a manned or moving one is refilled to the full 5000 every turn,
  and would need 5000 damage between two of its turns (100 blast turns, 50 bolts). No spell writes the vehicle
  states directly (only 0x463CB0 sets 5 and 6); whirlwind and blast reach vehicles through the simple blast.
- An abandoned vehicle (empty and still) is destroyed after 5000 turns: 417 s, about 7 minutes (exe 8000: 667 s).
- Destroyed boat (state 5). Entry (0x463532): everyone aboard is put out at its position (0x4659D0, 0x432520,
  0x402E70, person `+0xC` |= 0x10). Then, by the 8 × 8 land mask of its cell (0x44F980):
  - on water: sinks, height −8 and pitch +8 per turn (pitch up to 398, 70°), deleted (0x4EF180) at height
    −192: 24 turns (2 s) from the sea surface, no explosion;
  - on land: at once a partial explosion (0x407860: the model's faces fly off, smoke), a simple blast 7/1
    (0x50B6F0 with 3, 2, 5, 0x62, 0x8C, 1, 0), sound 0x4D, and the boat is deleted.
- Destroyed balloon (state 6): passengers put out the same way (they fall), then it rises 80 per turn and, at
  height 1024 or more, explodes like a boat on land (sound 0x4C). From 300 that is 10 turns (0.8 s).
- State 9 (a whirlwind's victim, as seen in play): speed 0, passengers put out, a countdown `+0x9A` of 10 (boat) or
  2 (balloon) turns; a boat spins (roll +204, pitch +153 per turn) and its countdown ends early when the ground
  reaches its height; at 0 the same explosion.

### Boarding and driving [exe, player]
```text
board(vehicle, person)  0x4657D0:
  no free seat among the type's seats (table +0x8: boat 5, balloon 2)  →  refused (a hard limit)
  the person plays its boarding animation (table 0x5A6DCE by type, 0x5A6D98 when +0x78 is set), its +0x9F =
    the vehicle; in a balloon its +0x10 bit 0x2000000 (aloft) is set
  seat = the person, +0x9E += 1, +0x9A = 7 (the vehicle waits 7 turns before moving off)
  vehicle tribe (+0x2F) and +0xA1 = the person's tribe (a spy: 0x4DE740, probably its disguise)
  a person of the same group (+0x63) as the vehicle's leader (0x4668B0) within 440 units joins its group
```
- Ownership follows whoever boards: an empty enemy or neutral vehicle becomes yours when one of your people gets
  in [player]; the exe rewrites the tribe on every boarding.
- Anyone can drive: there is no driver type; the vehicle moves when its leading passenger (0x466760) is given a
  move [player].

**Driving: the driver is only a moving/stopped switch [exe].** The driver is the passenger in seat 0 (0x466760
moves a passenger with a live order there). Each turn the vehicle reads the driver's own speed `+0x5F`, but only
tests it against 0:
```text
parked (0x463E80): driver speed != 0 and its boarding wait (+0x9A) over  ->  moving state
moving, driver speed == 0  ->  vehicle speed ×22/32 a turn (1 below 6); parks at the next cell centre once <= 1
moving, driver speed != 0  ->  vehicle speed towards ITS OWN profile speed +0x4 (110, boat and balloon alike):
                               ×56/32 a turn from at least 10; a balloon turned 10° or more off the driver's
                               destination (+0x53) aims at 110 / 4 = 27 (0x466A20); steers to that destination
```
So a passenger's speed never scales the vehicle's. A firewarrior throwing from a balloon (its own speed halved,
"Firewarrior fire") changes nothing unless it was already at 0 or 1; in a boat its speed is set to 0, so only when
that thrower is the driver does the boat take it as "driver stopped" and slow down and park (how soon the
driver's speed comes back after the throw is unverified). Entering any state, a firewarrior aboard whose cached
order kind is 0x15 (auto-attack) also gets speed 0 (0x4D30CC).
- Getting on and off [player]: the person walks under the vehicle or within 1-2 cells of it, then jumps on
  (boat) or the balloon lands on it; getting off is the reverse. A passenger stays selected, and a move order
  given to it moves the vehicle instead. The vehicle's tooltip has the unload button; clicking the ground
  several times also unloads (minor).

### Parking and the shore
Map cells (0x8A03E4, 16 bytes): the low nibble of `+0xC` is the cell's coast shape, read through the table
0x5AA328 (14 bytes per shape: +0 class bit, +1 direction 0-7 or none, +6..+13 an 8 × 8 land mask, one byte per
row):

| Shape | Class | Land in the cell |
|---|---|---|
| 0 | 0x01 | all land |
| 1 | 0x02 | none (open sea) |
| 2-5 | 0x04 | a strip along one side (straight coast) |
| 6-9 | 0x08 | a small corner (water cell by a headland) |
| 10-13 | 0x10 | two sides (water cell in a bay corner) |
| 14-15 | 0x20 | two opposite corners |

```text
moving (states 3, 4), each turn: movement pass, then when the driver has stopped, the vehicle's speed <= 1 and
it stands on a cell centre (x and z & 0x1FF == 0x100):
  boat may park (0x4650D0) when its cell has no flag 0x204, holds no other vehicle, and is
      open sea (shape 1), or a coast cell (shapes 2-15) with cell flag 0x1000000 that is not a bay corner (10-13)
  balloon may park when its cell has no flag 0x204, holds no other vehicle, and, when empty, is not open sea
      (shape 1) and has no cell flag 0x2
  parks: speed 0, the moving sound stops, state 1 / 2;  else 0x466FC0(vehicle, 12) and it goes on
```
- Cell flag 0x1000000 ("boat landing", partly traced): set by `level_land_processing_2` (0x44E2CF) when four of
  the cell's neighbouring points are at height 0, cleared when one of its 8 neighbours has flag 0x200 (a
  building stands there, its id at cell +0x8), and cleared on a boat hut's cells by `init_boat_hut` (0x40B7F0).
  Flag 0x4 of the 0x204 test is not identified.
- An empty vehicle not at a resting place (0x465650: boat on a coast cell, shapes 2-15, without cell flags
  0x100004; balloon anywhere but open sea without 0x100204) goes to state 7 at the next 64-turn check: it picks a
  destination (boat 0x464AE0, balloon 0x4651B0) and moves there at speed 8 for up to 128 turns (or, without one,
  towards a random point 4096 away for 64 turns), parking within 80 units of it at a resting place. Abandoned
  boats drift back to a shore.

### Stranded boat (state 8)
```text
check (0x463CB0), boats only, every 16 turns (+0x2E & 15 == 0) or when "ground moved" (+0xC & 0x2004):
  its cell is all land (shape 0), not +0xC bit 0x100000, not already state 8  →  state 8
entry (0x464710): speed 0; everyone aboard is put off on the ground, each at its cell's centre (or by the
  building there, 0x4044B0); life = 160 + rand(128) turns; roll (+0x6E) = 1 or −1 at random (its side)
per turn (0x4648A0): kept on the ground; while the cell is still all land the roll grows 8 per turn up to 512
  (90°, on its side, 64 turns = 5.3 s); when the cell is water again: back to state 1 (parked)
the life step then counts the 160-287 turns down (13-24 s): state 5 on land, the boat explodes
```
- This is what Raise Land, Land Bridge, Earthquake and the like do to a boat whose cell becomes land; boats on
  coast cells (shapes 2-15) are not stranded.

## Notifications (advisor messages & alerts) [exe]
**Reported baseline (player observation, not yet independently confirmed in full against the running game this
session)**: a notification area sits to the right of the side panels. New notifications fall in as a small
square icon and pile up vertically (older ones get dismissed, probably by category/type). Clicking one of two
kinds opens a modal dialog ("information" notices); clicking a "preaching" one (a unit has started listening to
a sermon) or an enemy-spell-cast one (volcano, Angel of Death, etc. - shown with the spell's own icon) moves the
camera to the event's location instead; enemy-spell notices also carry a small vertical bar tinted in the
casting tribe's own colour. A separate "tower alert" (a sound, when an occupied tower/building spots a nearby
enemy) was also described, distinct from the icon stack.

**The advisor-message system, traced this session (`fire_advisor_message_once`, 0x499D90, `fn(debounce_bit,
message_id)`)**: this is very likely the *"information"* bucket of the reported system above (plain tips the
player can dismiss, debounced to once-ever by default).
```text
bail if: landscape-shaping mode (0x89D17C bit 0x20) or 0x98F746 bit 0x10 or Pre-fight's own "no kick" option
  (0x89D17C bit 0x2) or 0x89C664 bits 0x2/0x4 are set, or `debounce_bit` is already set in the
  "already shown" mask (0x89B739)
decode `debounce_bit` (0x499F40): a literal bitmask -> (category 0/3..10, a bool, a "repeatable" bool, a word)
  only 8 distinct bitmasks are recognised (0x8000/0x10000 -> 3/4, 0x20000/0x40000 -> 5/6, 0x80000/0x100000 -> 7/8,
  0x200000 -> 9, 0x8000000 -> 10, 0x4000000 -> a 9th, special "always repeatable" category); any other bitmask
  decodes to category 0 (unrecognised)
category 0 (unrecognised bitmask) and the "repeat" bit (0x89C66D bit 0x8) not overriding it -> bail
else: mark `debounce_bit` as shown (0x89B739) unless the decode said "repeatable"
category 0 (unrecognised)   -> the generic TEXT-BANNER path (0x499E31): allocate/configure a message SLOT -
    a per-slot struct array at 0x683BB3 (stride ~0x48, holds flag bits and, per 0x683BAE, a countdown word set to
    `-duration`) - set its text (0x430E40), optionally an icon/sound (0x430F30), and (OPEN: not traced this
    session) its own on-screen stacking/fall-in animation and dismissal
category 1 (one of the 8 recognised ones) -> a DIFFERENT path (0x499F16): reads a layout constant (0x5CA850)
    and calls 0x44D7F0(category, 0, scaled_value) - a 10-case dispatch (0x44D7F0, read in full this session,
    see below), writing a SHARED notification record (0x68B6A1/0x68C6xx: a position, a dword, a "kind" byte, a
    formatted text string) that whatever draws the reported icon almost certainly reads - the drawing code
    itself (whoever reads this record each frame) was not located
```
`0x44D7F0`'s 10 categories, as far as traced (its own address is reached from `fire_advisor_message_once` for
categories 3-10, but categories 1-2 are reached ONLY from two OTHER callers, both tied to the level-SCRIPT
interpreter - 0x44A030, a tiny wrapper reading a literal 3-byte script data record, and an inlined call at
0x490D05-0x490D28 inside a function that visibly steps its own script instruction pointer `[+0x3104] += 2`):
```text
1 (0x44D861): walks a linked chain of objects (class 5 / type 9, "head" scenery - docs/unit_types) via each
    object's own "next" field until a head is found (else no message); text built from the head's own data -
    a worship/trigger-head event (ai-scripts.md "TRIGGER_THING"/"GET_HEAD_TRIGGER_COUNT") is the best guess,
    NOT confirmed as the reported "preach" alert
2 (0x44D8F6): resolves an object from a packed id; when the caller also flags it and the object has a real
    tribe, additionally pulls a 10-byte PER-TRIBE record (table 0x8A035C) and draws it - **a strong match for
    the reported enemy-spell notice's small vertical tribe-coloured indicator**
3, 5, 6, 7, 8 (one shared handler): bail unless the LOCAL PLAYER's tribe has a living shaman (table 0x89DA65),
    else show one of 4 literal "about your shaman" text ids - none of these 5 is reached by any of the 11 known
    advisor-message call sites, so they may be unused in the shipped levels, or reached from an unfound caller
4, 10 (one shared handler): plain text only, positioned at the map centre - the two known call sites are both
    "you can't go/build there" tips (see the table below), not an enemy-spell notice as first guessed this
    session - correcting that initial hypothesis
9: reads a position-like global and a small counter into the record, then plays sound 0xE1 - matches its one
    known call site (0x4D9580's local-player, recent-event notice, which also plays 0xE1/0xE2 itself first)
```
Reached this way, category 1/2's trigger is most likely a level-script `DO` command (plausibly one of
`CREATE_MSG_INFORMATION`/`CREATE_MSG_INFORMATION_ZOOM`/`CREATE_MSG_NARRATIVE`, ai-scripts.md "Level events"),
not an automatic runtime scan - though the engine could in principle also call `0x44D7F0` directly with
category 1/2 the same way it does for categories 3-10, which would make it a built-in alert too; which literal
opcode maps to which category wasn't confirmed (the script interpreter's own opcode table wasn't read).
11 call sites found this session, each with its own literal `(debounce_bit, message_id)` pair - most fall
through the generic/unrecognised path (plain text tips), only three decode to a recognised category:

| Call site | debounce_bit | message_id | category | Context (not traced beyond what's shown) |
|---|---|---|---|---|
| 0x41AB9C | 0x4000000 | 0x4A3 (1187) | special/repeatable | the already-documented "mana wasted" tip (spells.md) |
| 0x4D963B | 0x200000 | 0x25B (603) | 9 | a person per-turn handler (0x4D9580) that, only for the LOCAL PLAYER's own tribe and within 2 turns of some other counter (0x89BC22), plays sound 0xE1 (or 0xE2 for a shaman) right before this call - 0x44D7F0's own category-9 handler plays 0xE1 again and builds its text from a position-like global, consistent with a death/loss notice, not confirmed by name |
| 0x4C27BB | 0x8000000 | 0x261 (609) | 10 | a destination-cell validity check (0x4C24F0, shared with the plain-tip sibling at 0x4C278B/msg 0x255/cat 4 just above it) against the coastal-shape table (0x5AA328) - reads as "you can't go/build there", NOT an enemy-spell-cast notice as first guessed - **correction of this session's own initial hypothesis**; category 4 and 10 share the same 0x44D7F0 handler (plain text at the map centre) |
| 0x40B259 | 0x4000 | 0x253 (595) | 0 (plain tip) | gated on a unit/building type == 0x13 (19) |
| 0x41A905 | 0x800000 | 0x25D (605) | 0 (plain tip) | gated on the turn counter >= 0x5A0 (1440 turns, 120 s) |
| 0x43F3CF | 0x2000 | 0x252 (594) | 0 (plain tip) | gated on a tribe-index comparison |
| 0x499D2B | 0x10000 | 0x256 (598) | 0 (plain tip) | |
| 0x4AC1C8 | 0x200 | 0x24B (587) | 0 (plain tip) | |
| 0x4C278B | 0x8000 | 0x255 (597) | 0 (plain tip) | the "invalid destination" sibling of 0x4C27BB above |
| 0x4D5EDA | 0x1000 | 0x251 (593) | 0 (plain tip) | gated on global flag 0x89DB07 bit 0x1 |
| 0x4ECDCC | 0x1000000 | 0x24F (591) | 0 (plain tip) | gated on a counter >= 0xC8 (200) |

**`0x89D167`, a strong candidate for a general "you are in combat" alert** (separate from the message system
above): two different writers. `pre_fight_turn` (0x518630) and `fight_turn`'s own creation path set it
unconditionally to 2 every turn a fight/pre-fight involves the local player's own tribe (a continuous "currently
in a fight" signal). `0x51A2A0` ("Starting a melee") instead writes it edge-triggered - only when it is
currently 0 and a brand-new fight/pre-fight is about to involve the local player's own tribe does it get set
(to a different value than 2, not decoded this session) - a one-shot "a new fight involving you just started"
trigger, the shape an alarm/alert-sound trigger would need. One confirmed reader, `0x4ECA2D`: copies the byte
into `+0x8` of a struct pointed to by global `0x895DBB` (gated on that pointer being non-null) - plausibly a HUD
widget's own state field, not traced further.

### Watchtower sentry scan and alarm (0x40BD20) [exe]
Found this session, tracing from the already-known `<TYPE>_DT_RADIUS` constants ("Constant table") through their
only two readers (`0x40B450`, `0x40BD20`) - **the exe-side mechanism behind the reported "Tower alert"**.
```text
fn(building): only for building+0x2b==4 ("tower", docs/unit_types) AND occupied (+0xa6!=0) AND its first valid
  garrisoned occupant (+0x86, via 0x890390) is specifically TYPE 3 (warrior) - a tower manned only by a brave,
  priest etc. never arms this check
radius = DT_RADIUS[occupant type] (person-type table 0x5a7060/stride 0x32 +0x22; defaults 4/7/5/5/8/3 for
  brave/warrior/religious/spy/super_warrior/medicine_man) + a small building-height bonus (+0x41)
  (0x40B450 computes this same radius standalone - read by two unrelated range-display consumers,
  `add_tribe_unit_to_globe`/0x41F16C and `set_landscape_pos_fields_2`/0x502136 - neither is the scan itself)
scan the (radius+1)x(radius+1) cell square (shared cell-walker, same family as the person melee-scan) for ONE
  eligible enemy: different tribe, hostile relationship (both ways), alive, visible (LOS check, not hidden,
  not mid-conversion, not already preaching/attached), and the SAME attacker/candidate type-pairing rule used
  by the melee scan and the Angel of Death's hunting AI - for a plain warrior sentry this means it never
  detects an Angel of Death
found → a SECOND pass over the same cells flags (a bit on +0x14) every OWN unit and OWN building (of a type
  flagged "reacts" in its own type table) in range, then gives each of them (skipping any already busy with an
  excluded order) order KIND 19 ("attack (generic)", `attack_order_handler`/0x51A2A0) via one SHARED command
  group - i.e. a rally-to-defend call, not a direct sound/icon trigger
```
**No sound or notification-record write exists anywhere in this function.** Kind 19's own handler, `0x51A2A0`,
is where the attack is carried out. **Corrected 2026-12-08**: the tower alert itself is a different mechanism, an
enemy standing inside the local player's tower coverage, with its own sound 0x23 - see "Alerts, group numbers and
tower coverage".

**Correction of this session's own first pass**: `0x40BD20` is never reached from an unconditional "for every
tower, every turn" loop - its only call path is through a small per-[tribe][type] worklist walker (`0x40BCE0`),
which in turn has exactly two callers: `process_tribe_cmd` (0x44191C, raw command id 0x7C) and the level-script
interpreter (`interpret_script`, 0x48E2B7, opcode `CALL_TO_ARMS`/1198 per ai-scripts.md). The first draft of this
section called the `process_tribe_cmd` path "a debug/cheat case" and concluded the whole mechanism was
"script/command-triggered per level, not a native always-on engine check" - **that was wrong, caught when the
user pointed out the alarm also happens in multiplayer, where campaign-style level scripting doesn't apply.**
Tracing further: `process_tribe_cmd`'s command id 0x7C is drained every turn for whichever of the 4 tribe slots
has one queued (`process_tribes_cmd`/0x43E890 - runs in every game mode, not campaign-specific), and that command
is queued by an ordinary **player hotkey**: `process_cmd` (the UI command dispatcher, own command id 0xBF) calls
`set_tribe_command` (0x479CF0) with literal opcode 0x7C for the local player's own tribe - almost certainly
shortcuts.md's already-documented "**B** (double tower alarm): nearby followers help the tower", which this
session hadn't cross-checked before writing the first draft. So the real mechanism is a plain player-triggered
command available in any mode, not level-script content; `CALL_TO_ARMS` is a secondary, rarely-used (1 level
total, per ai-scripts.md's own usage count) way to invoke the identical engine primitive for scripted campaign
moments. Still open: that keypress's own two command args are both 0 (no building-type choice made at the
keypress) while `0x40BCE0`/`0x40BD20` read the type to scan from `tribe+0xc22` - where that field gets its "4"
(tower) from was not traced; and the "Space" half of the shortcut ("camera to the tower under attack") wasn't
re-examined this round, though it reads as a plausible consumer of the already-traced `0x89D167`/`0x895DBB+8`
state.

**Correction**: order kind 30 (0x1E), catalogued as "alarm" in `pop3-rev/docs/functions.tsv` from its Ghidra-
adjacent name, turns out on reading its handler (0x43DAA0) to be an ordinary "walk to this building" unit order
(an arrival check against a building, no sound or notification anywhere in it) - the "alarm" label looks like a
guess, not confirmed sentry/tower behaviour; left as-is in the catalog with a note, not renamed outright.

### Guard the shaman (G key) [exe, measured]
**Reported (player observation)**: pressing G with followers selected makes them regroup next to the shaman and
turn to face her; pressing G with nothing selected cancels it.

**First pass of this session's own tracing was wrong, caught by a live memory trace.** A static reading
identified `ui_cmd 0x6D -> tribe_cmd 0x6E` (living-shaman gate, writes a position/mode onto the shaman, sets her
own person state to 38) as a strong-looking candidate for G. A live watch of the running game (`watch_guard2/
3/4.txt`, following the shaman's own fields and every selected unit's command-group slots at 50 Hz) proved this
candidate never fires on an actual G press - a coincidental false lead, not G. State 38 is real, traced code
(left in `person_states.tsv` under a corrected name, trigger unidentified), just not this.

**The real mechanism, confirmed live both ways:**
```text
ui_cmd 0xC1 (process_cmd, Ghidra caseD_c1) -> tribe_cmd 0x82 (process_tribe_cmd, caseD_82, 0x441FA3)
  -> 0x443B40(tribe_idx, bool_arg)
```
`0x443B40` walks the tribe's own person list (not buildings - an earlier pass of this analysis, inherited from
before this session, wrongly called it "rings a tribe's buildings with an alarm order"):
```text
any non-shaman unit currently selected (+0x7A bit 0x80)?
  yes -> give each one order KIND 30 (0x1E) targeting the shaman (the value at her own +0x24 field, plausibly
    her own cached id), sharing one command group, into each follower's SECONDARY group slot (not primary);
    then clear that follower's own selected flag
  no  -> instead scan the whole person list for anyone already in state 10 with +0xA7==0x1E (a "currently
    escorting" marker) and CANCEL that order - "stop guarding"
```
Order kind 30 itself (`0x43DAA0`, also corrected this session - an earlier pass called it an inert one-shot
"walk to a building" order) is a genuine **continuous escort**: every tick it re-reads the reference unit's
*current* live position (not a frozen target), keeps the follower within ~824 units of it on both axes, and
never reports itself done while the reference stays alive. Live-confirmed exactly: a selected follower given
this order continuously circled the stationary shaman at a ~200-unit working radius, matching "regroup next to
the shaman" - the "turn to face her" half (facing/orientation) wasn't separately instrumented but is consistent
with ordinary walk-facing toward a moving destination. The player also confirmed live that G with no selection
cancels an active guard, matching the second branch above exactly.

**The circling, measured** (`watch_guard4.txt`, one follower around a standing shaman; one trace line taken as one
game turn, which the approach phase confirms: ~80 units per line there, a brave's 70-87 walking speed):

| | Value |
|---|---|
| radius | 198-202 units, steady (0.39 cell) |
| angular speed | ~9.8° per turn, 36-37 turns per lap (~3 s at 12 turns/s) |
| speed along the ring | ~35 units per turn, about half the walking speed |
| direction | constant, one way round for the whole trace |

The approach overshoots her (closest ~47 units), then settles straight onto the ring within 3 turns.
The ring is **not coded as an orbit**: the escort order has no angle or radius anywhere. Inside its ±824 box it
just does nothing that turn (no new walk), so the circle is a side effect of the per-turn person steering chasing
a point it never reaches. Two candidates in the person physics step, not yet told apart: the per-type turn limit
(the brave's is 256/2048 = 45° per turn, which alone would give a ~90-unit ring, not 200), or the proportional
turn mode (heading closes `gap / k` of the gap each turn; `k` ≈ 9 gives exactly 10° per turn at 200 units). Why the
speed halves on the ring is also open. So these numbers hold for one follower (type not logged, its walking speed matches a brave) guarding a standing
shaman; the radius
plausibly varies with type and speed, and several guards together were not traced.

Two open items, both low priority given the mechanism itself is now solid: what the shaman's own `+0x24` field
actually is (read as her target id - plausibly a self-reference, not independently confirmed), and whether the
unread `0x433490`/`0x4999D0`-sourced `bool_arg` changes anything in either branch.

**The shaman is NOT protected from attack while guarded - live-tested and disproven.** The player's own
hypothesis ("an attack on the shaman is absorbed by a guard instead of her") was checked by watching the
shaman's and every guard's own person state for entry into fight/pre-fight (25/29) on a live level with several
guards active (`guard1.txt`). She entered state 25 (an ordinary Fight, not merely a pre-fight) at the exact same
moment as two of her own guards, all three going straight to state 25 together while a fourth unit (not on a
guard order at the time) had gone through the normal pre-fight (29) moments earlier - i.e. she joined the SAME
fight ring as her guards, she was not excluded from it. This reads as the already-documented auto-attack/melee-
scan rule applying normally to her too: one nearby unit's scan starts a fight, and other eligible units nearby -
guards and the shaman alike - then match the scan's own "a fight controller to join" result (Reference,
"Auto-attack") and join the same ring (up to 6 participants) rather than her being specially redirected around.
So guards appearing to "take the hit" in practice is better read as "whoever the attacker's scan reaches first
starts the fight, then everyone nearby piles into the same ring" - not a deliberate protection mechanic.

Measured again on level 1 (2026-12-04, pop3-rev `docs/cheat.md` "Level 1 from save \"3\""): G is the only way
to give it from the mouse side. Clicking the shaman with a warrior selected just selects her (no order), and so
does Ctrl + click. Click one warrior then G: it went to state 10 sub 1 at once and walked to her; 8 warriors done
one by one this way, all following her across a Land Bridge afterwards.

### Alerts, group numbers and tower coverage [exe]
Traced 2026-12-08. Every alert below is skipped while a global "alerts off" bit is set (cleared at level setup).

| Kind | Raised by |
|---|---|
| 4, spell cast | creating a spell of another tribe whose record +0x35 is 1 (bolt, whirlwind, swarm, hypnotism, firestorm, erosion, swamp, land bridge, angel of death, earthquake, flatten, volcano); holds the spell, tribe and position; timeout = record word +0x36 (120/360/360/120/360/360/360/360/240/360/120/720 in that order); no distance check |
| 5, battle | a fight or pre-fight starts |
| 8, preaching | a preacher's strike hits one of your people |
| 9, firebolt | a firewarrior's shot hits |
| 6, worship | someone prays at a head and the last counted prayer is not the player's (debounced until nobody prays or the player is last) |
| 3, information | scripts, advisor tips, one text 520 |
| 7, return zoom | no creator found |

Battle alerts (5, 8, 9):
```text
one of the two tribes is the player's
skip if the unit is within 4096 of the camera look point (camera pos + 2048 along the yaw)
skip if a message of the same kind is within 12 half-cells, or a recently deleted alert spot is (16-entry list,
    200 turns, 800 with a slot flag)
zoom target = the unit's cell; return point = the camera; colour = the other tribe
```
Tower alert: every 16 turns per person, an enemy (not allied, alive, not invisible) standing on a cell covered by
one of the player's towers (a disguised spy counts only on a spy-garrisoned tower's cell) is recorded for 96 turns;
sound **0x23** (`fgtalarm`) repeats every 32 turns, at turn % 32 in {0, 20, 24, 28} when the cell is also seen.
Space jumps the camera to the alert cell and clears it.

Tower coverage radius: `R + floor(h * R / 2048)`, `R` = `<TYPE>_DT_RADIUS` of the occupant, `h` = the building's
height (0..1024), so at most 1.5 R (a warrior at h 1024: 10). Spell range does not use it.

Group numbers (replaces the old "dismiss/clear all notifications" reading): holding the key with scan code 0x33
(`,` on QWERTY, `;` on AZERTY; ui_cmd 0xB7 press, 0xB8 release) shows every grouped unit's group number 1-6 over
it; pressing a group key shows that group's numbers for 6 frames. Static only: a live key test in the headless
rig did not register.

Sound 0xCF (`tweets`): every 8 turns a person with life <= max / 4 gets a low-health bit; while it is set the
low-health sparkles (hfx 1489-1498) are drawn and 0xCF loops, stopped when the bit clears. Not a building sound.

Followers page vehicle rows: rebuilt with the tribe's lists every recount; bit 0x100 when the tribe owns at least
one boat, 0x200 for a balloon, occupied or not (the type cells count only occupied ones).

## Messages: icons and the message dialog [exe, measured]
The level's messages (narrative, objectives, information, alerts) are icons in a column right of the side panel;
a message with text opens as a modal dialog ("OK" box near the top of the view). This is the "information"
bucket of "Notifications" above, now traced end to end. Addresses and records: `pop3-rev/docs/messages.md`;
live check on the tutorial (frame-by-frame memory log of the icons, screen bursts).

### Logic
**Messages**: up to 32 at once. Each has a kind, a dialog text (optional), a zoom position (optional), a timeout
in turns (0 = none) and flags. Kinds (tooltip texts 954-960):

| Kind | Timeout (turns) | Max at once | Bounce k (/256) | Default dialog buttons |
|---|---|---|---|---|
| Narrative | none | 1 | 100 | OK |
| Objective | none | 1 | 100 | OK |
| Information | none | - | 100 | OK, Delete |
| Spell Cast Alert | 500 | - | 64 | OK, Delete |
| Battle Alert (3 variants) | 500 (one: 250) | 8 | 64 | OK, Delete |
| Worship Alert | 500 | 8 | 100 | OK, Delete |
| Return Zoom | 100 | - | 32 | - |

Creating one when 32 exist, or the kind's maximum is reached, removes the oldest. Sound 0xE3 on creation.

**From the level scripts** (ai-scripts.md "Messages"): `CREATE_MSG_NARRATIVE` / `_OBJECTIVE` / `_INFORMATION`,
`CREATE_MSG_INFORMATION_ZOOM`, then options on the message just created (table below).

```text
text id = MESSAGE_TEXT[n]          n = the command's operand; the text is language text "text id" (lang00.dat)
CREATE_MSG_NARRATIVE n             message kind Narrative, text MESSAGE_TEXT[n]
CREATE_MSG_OBJECTIVE n             kind Objective, same
CREATE_MSG_INFORMATION n           kind Information, same
CREATE_MSG_INFORMATION_ZOOM n x z angle
                                   kind Information, same text; zoom target = cell (x, z) rounded down to even,
                                   +1, x 256 (the cell's centre, world units), the angle as given; the current
                                   camera position and angle are kept as the return point; timeout 3000 turns
                                   (250 s); flags DELETE_ON_OK, RETURN_ON_OK, OPEN_DLG_ON_RMB_ZOOM and
                                   ZOOM_ON_LMB_OPEN_DLG set
OPEN_DIALOG n                      plain OK dialog (no icon), text MESSAGE_TEXT[n]
all five: skipped (no message, no dialog) while AUTO_MESSAGES is OFF
```

`MESSAGE_TEXT` is a fixed table of 156 entries in the exe (0x5AE310, u16 each; the next table, 0x5AE448, holds
debug labels). It is **not an offset**: e.g. level 1 (`cpscr010`) `CREATE_MSG_INFORMATION 78` is text 611, the
level's opening message (508 + 78 = 586 is a build-failure text).
The shipped scripts use operands 0..150 only. Values, 16 per row (first index of the row on the left):

```text
  0:  686  688  692  694  697  699  701  707  709  713  710  715  702  717  690  646
 16:  719  525  526  527  528  529  530  531  532  533  534  536  537  538  539  540
 32:  541  548  549  550  551  552  553  554  555  556  559  560  561  562  563  564
 48:  565  566  668  669  672  673  675  676  677  679  680  681  684  567  634  635
 64:  636  637  695  638  644  645  651  657  658  659  661  664  665  568  611  612
 80:  613  614  615  616  617  618  619  620  621  622  623  624  625  626  627  628
 96:  629  630  631  632  670  633  641  642  643  648  649  650  666  652  654  655
112:  656  542  543  544  545  546  547  557  569  570  535  558  572  571  711  703
128:  704  705  662  682  573  574  575 1216 1217 1218 1219  639 1220 1221 1222 1223
144: 1224 1225 1226 1227 1228 1229 1231 1299 1300 1301 1302 1303
```

**`AUTO_MESSAGES on_off`** (ai-scripts.md, "no meaning in the wiki"): OFF sets a global "script messages off"
flag, ON clears it; the level setup clears it. While it is set, the five commands above do nothing, and
`DISABLE_USER_INPUTS` / `ENABLE_USER_INPUTS` are skipped too. It is **not** the user-input lock: the message
commands run normally while user input is disabled (level 1 creates its first message before
`ENABLE_USER_INPUTS`). Used twice, in `cpscr058` and `cpscr059`, both right after the level's last message (059:
once its timer reaches zero, information 131 = text 662, then `AUTO_MESSAGES OFF`), so later script messages
stay silent.

Options on the message just created:

| Option | Effect |
|---|---|
| `SET_MSG_TIMEOUT` | removed after N turns |
| `SET_MSG_DELETE_ON_OK` | OK also removes the icon; no Delete button |
| `SET_MSG_AUTO_OPEN_DLG` | the dialog opens by itself when the icon first lands (most story messages) |
| `SET_MSG_OK_SAVE_EXIT_DLG` | buttons OK, Save, Exit |
| `SET_MSG_RETURN_ON_OK`, `_DELETE_ON_RMB_ZOOM`, `_OPEN_DLG_ON_RMB_ZOOM`, `_CREATE_RETURN_MSG_ON_RMB_ZOOM`, `_OPEN_DLG_ON_RMB_DELETE`, `_ZOOM_ON_LMB_OPEN_DLG` | flags for the right/left-click behaviours; unused by the shipped levels, not read in detail |

`OPEN_DIALOG` (unused in the shipped levels) opens a plain OK dialog with no icon. The game's own messages (the
advisor tips, the alerts) use the same system.

**Icons, clicks** (from the tooltips; the click code is not read line by line): left click on a message with
text opens its dialog; right click zooms to its position (objective, information, alerts; Return Zoom brings the
camera back); Shift + right click deletes it.

**The dialog** (`open_message_dialog`, by type):
```text
buttons: OK only (narrative, or DELETE_ON_OK) | OK, Delete (information, alerts) | OK, Save, Exit (the option)
while it is open or opening: the game turn is not run (single-player also pauses), input goes only to the dialog
OK      close, unpause, remove the icon if DELETE_ON_OK
Delete  close, unpause, remove the icon
Save    quick save (single-player), a one-line result message, the dialog stays
Exit    close, then the pause menu (as Esc)
any button: sound 0x6A; a click on the dialog's own icon = OK; Return dismisses it (live)
```

**Icon physics** (per rendered frame; y and speeds in 1/65536 of the screen height, so 1 line at 480 = 136.5):
```text
order: oldest at the bottom of the screen, each newer one rests on the one before (the stack grows upwards)
new icon: y = 0 (top), v = 1092 + random(0..546) downwards
each frame: y += v;  if y >= floor (the top of the icon below, or the screen bottom):
                         y = floor; touched
                         if v > 1365: v = -(v * k >> 8)  (bounce, sound 0xE4); if the icon below is itself
                                      still moving, the speed goes to it instead and this one stops
                         else: rest
            an icon going up into the one above passes its speed up the same way
            v += 1365   (gravity: 10 lines per frame², about 0.02 of the screen height)
the dialog of an auto-open message starts growing at the first touch, while the icon still bounces
removing an icon re-sorts the stack; the ones above fall with the same rule
```
Bounce as a function of the impact speed V (exact, integer maths): if V <= 1365 it rests; else
`U = floor(V*k/256) - 1365` (upward speed), peak `H = n*U - 1365*n(n-1)/2` after `n = floor(U/1365) + 1` frames,
back down after `ceil(2U/1365) + 1` frames at `V' = (ceil(2U/1365)) * 1365 - U`, repeat. Approximately
`V' = (k/256) V - 683`. A new icon hits its floor at 78-98 lines per frame after 8-10 frames.
Measured (tutorial, ~35 fps): 1399 start, +1365 per frame, impact 13684 after 10 frames, bounce -3980, second
touch 4210 -> -279, rest at the bottom: every frame equal to this rule. At 480 lines a narrative icon bounces
about 57 px then 2 px; an alert about 20 px; a Return Zoom icon barely lifts.

### Original look (specific to the original)
- **Icons**: a column at x = 0.156 x screen width (right after the 100 px panel at 640), 32 x 25 px at 640x480,
  tooltips 954-960. Each icon is a small button: the 9-slice small-button frame (hfx 1005-1013 normal, 1014-1022
  pressed; pressed while its dialog is open or opening), with the kind's picture centred on it (`hfx0-0.dat` ids,
  from the kind record; the same id pressed and not):

  | Kind | Picture |
  |---|---|
  | Narrative | sprite 171 |
  | Objective | sprite 175 |
  | Information | sprite 174 |
  | Spell Cast Alert | the cast spell's own panel icon (spell record, normal / pressed) |
  | Battle Alert | sprite 176 (the two variants: 179 and 178) |
  | Worship Alert | sprite 172 |
  | Return Zoom | no sprite: the letter "R" in the panel font, centred |

  A message with a zoom position also gets sprite 177 near its right edge; an alert with a tribe gets that
  tribe's colour drawn on it (shape not read). What each id looks like is from sprites.md, not checked here.
- **Dialog box**: the info-window frame, hfx 1450-1461 (corners 1450-1453, edges 1454-1461, tile size of 1462).
- **Dialog buttons**: the large 9-slice button frame, hfx 821-829 normal, 830-838 hovered, 839-847 pressed (not
  the Build panel's 794/803/812 sets).
- **Dialog layout** (from the dialog font's letter "A", width `aw`, height `ah`): text wrapped, lines left-aligned,
  one `ah` apart; button height `1.375 ah`, width = label + 2 button heights, gap `3 aw`, padding `1.5 aw`; box =
  the wider of the text and the button row plus padding, height = text + button + 5 paddings, both rounded up to
  whole frame tiles; centred horizontally in the 3D view, top at 1/32 of the view's height; buttons `0.75 ah` above
  the bottom, a single one under the text's left edge, two or three spread across the text width.
- **Drawing**: the same see-through info-window frame as the Encyclopaedia, body text in the same pale yellow,
  gold buttons (hover and pressed states) with centred labels. Opening from an icon: the empty frame grows from the
  icon's rect to the box in fps/5 frames (4..16, about 0.2 s); OK/Delete shrink it back into the icon.

## Build panel building buttons [exe, screenshot]
The Build tab (panel 3, page rect x 0, y 204, 100 x 277 in 640x480 units, the same as the Spells page) holds 9
buttons from a fixed exe table: 66-byte widget records at 0x5CC458, ended by a kind-9 record. Each record gives
its own place (+0x19/+0x1B, page-relative; the widget builder 0x44CA80 adds the page origin), its box (+0x21/+0x23,
46 x 52 for all), its building type (+0x37), its tooltip text (+0x2D) and **its idle picture as an absolute
`hfx0-0.dat` sprite id** (+0x25, copied as is into the live widget's +0x4F). Nothing is computed from the
button's row or column:

| Slot | Page x, y | Panel x, y (640x480 units) | Type | Building | Idle sprite (+0x25) | k = sprite - 1028 | Text |
|---|---|---|---|---|---|---|---|
| 0 | 3, 3 | 3, 207 | 1 | hut | 1028 | 0 | 768 |
| 1 | 49, 3 | 49, 207 | 4 | drum tower | 1029 | 1 | 769 |
| 2 | 3, 57 | 3, 261 | 7 | warrior hut | 1030 | 2 | 770 |
| 3 | 49, 57 | 49, 261 | 5 | temple | 1032 | 4 | 771 |
| 4 | 3, 111 | 3, 315 | 6 | spy hut | 1033 | 5 | 772 |
| 5 | 49, 111 | 49, 315 | 8 | firewarrior hut | 1031 | 3 | 773 |
| 6 | 3, 165 | 3, 369 | 13 | boat hut | 1034 | 6 | 774 |
| 7 | 49, 165 | 49, 369 | 15 | airship hut | 1035 | 7 | 775 |
| 8 | 3, 219 | 3, 423 | 17 | camp fire ("guard post" in the keymap section) | 1036 | 8 | 776 |

- Two columns at x 3 and 49 (46 wide, no gap between them), rows 54 apart (52 high plus a 2-unit gap); slot 8 is
  alone on the fifth row and the place right of it (49, 219) has no widget at all. The last row ends at y 475.
- **k is not the slot index.** The sprite ids run in the building cursor's own order (hut, drum tower, warrior,
  firewarrior, temple, spy, boat hut, airship hut, camp fire: the pictures 1028-1036 match `POINT0-0.DAT` 58-66
  one for one), while the panel places temple before firewarrior. So the temple button shows 1032 and the
  firewarrior button 1031. There is no off-by-one: sprite id N is the file's entry N (checked on the frame table:
  794-797 are the TL, TR, BL, BR corners in the file, in the order the exe's 9-slice table names them; 1055 is the
  "?", 350 the sparkle). A reimplementation should key the picture by building type (or store the sprite per
  button, as the exe does), never derive it from the slot.

Each building has three ready-made pictures of the same size (below); no light, saturation or tribe remap is
applied, and they look the same with every level palette:

| Sprite | Look | Drawn when |
|---|---|---|
| 1028 + k | dark brown / purple carved picture, gold outline | available, not pressed (idle or hovered) |
| 1046 + k (idle + 18) | white, pale gold outline | available, a mouse button held down on it |
| 1037 + k (idle + 9) | all gold, with the "?" (1055) centred over it | discoverable |

```text
every turn, per button (0x49DA40):
  visible = 1                       # always: no button is ever hidden, the slots never close up
  enabled = 0; picture = 0; tooltip = 0
  state = availability(type)        # 1-3: the player tribe's three building masks (camp fire, type 17, also
                                    # needs a game flag); else 4 if the type is in the discoverable mask; else 0
  if state in 1..3: enabled = 1, picture = 1, tooltip = the building type record's text id (+0x2)
  if state == 4:    picture = 1, tooltip = text id 900 (the generic not-yet-available one)
draw (0x49D690), in this order:
  frame: 9-slice over the whole 46 x 52 box: 812.. while a button is held on it, else 803.. while the pointer
         is over it (the input loop flags the hovered widget, +0xC, enabled or not), else 794..; when not
         enabled it is drawn with the blend flag (0x5DA074 bit 8) and does not show at all [screenshot]
  picture (if picture): sprite = idle (+18 while held) if enabled, else idle + 9; centred in the box
  state 3: sprite 350 (sparkle) on top, every other pair of frames (frame counter bit 1), its top-left at the
           box's top-left plus half the sparkle's own size, unscaled
  state 4: sprite 1055 ("?") centred in the box, over the gold picture
```
- **Centring.** In screen pixels: `left = (X0 + X1) / 2 - W / 2`, `top = (Y0 + Y1) / 2 - H / 2`, where X0/X1, Y0/Y1
  are the box's edges scaled to the screen (x by width/640, y by height/480) and W, H the sprite's size **both
  scaled by width/640** (integer division, truncated). The sizes differ by building (the idle, gold and white
  pictures of one building share theirs), so the offset from the box's top-left corner at 640x480 does too:

| k | Building | Size | Offset in the box |
|---|---|---|---|
| 0 | hut | 36 x 43 | +5, +5 |
| 1 | drum tower | 35 x 43 | +6, +5 |
| 2 | warrior hut | 38 x 47 | +4, +3 |
| 3 | firewarrior hut | 38 x 43 | +4, +5 |
| 4 | temple | 38 x 44 | +4, +4 |
| 5 | spy hut | 38 x 47 | +4, +3 |
| 6, 7, 8 | boat hut, airship hut, camp fire | 35 x 43 | +6, +5 |
| - | "?" (1055) | 36 x 42 | +5, +5 |

- **The three looks** (a render of the frame tables and pictures matches in-game screenshots of the hovered and
  pressed drum tower button, down to the fill colour):
  - idle: frame 794..802, a mid-gold fill (RGB 231,179,63) with a raised bevel (light top and left edges, dark
    brown bottom and right); the dark carved picture.
  - hovered: frame 803..811, the same raised bevel over a lighter, paler fill (247,215,123); still the dark
    picture.
  - pressed: frame 812..820, the same light fill as hovered with the bevel reversed (dark top and left, light
    bottom and right: the button looks pushed in); the white picture. The info strip shows the button's tooltip.
- **Disabled buttons show no frame** [screenshot]. State 0 (unknown building) and state 4 (discoverable) are not
  enabled, so their frame goes through the blend flag, and on screen nothing of it is left: no bevel, no fill,
  only the page's parchment (every pixel of an empty slot in a screenshot is a parchment colour). State 0 is
  therefore a blank patch of parchment, with no picture, no tooltip and no click; the other buttons keep their
  places. State 4 shows only the gold picture 1037+k and the "?" over it, both opaque (their exact palette
  colours are on screen), straight on the parchment; the gold picture is close to the parchment's own colours,
  so it reads as faint pale traces behind the "?". Neither reacts to a click: a press or a click callback only
  runs on an enabled widget (0x44BF50 and 0x44B130 test it); hovering one still shows its tooltip (state 4: 900).
  How the blend flag hides the frame quads but not the sprites (same flag, white colour 0x5DA0E0) is not traced
  in the renderer.
- **White picture = pressed only.** The white picture and the 812 frame both read the widget's left/right
  "button held" counters (+0x18/+0x1C, counting up while held for auto-repeat), set only by a press on an enabled
  widget. Hovering lightens the frame only; it also records the hovered type (0x5CAE74, used outside the panel)
  and shows the tooltip.
- Clicks: left (0x49D9B0, refused in some game modes) picks the plan and queues tribe_cmd 0x7A; right (0x49DA00)
  is the "look at the next one" of that type.
The small white icons 1075..1083 are not the panel's: they are the building type table's +0xA sprite, read only
by the reward icon floating over a vault ("The reward icon over a vault"). Static trace; the idle and pressed
looks are confirmed on screenshots, the rest not yet compared live.

## Player input: the keymap and HUD clicks [exe]
Every key press and release, and every mouse-button press and release over the 3D view, goes through one table:
the keymap. The exe ships a default keymap (188 bindings, a static table) that a saved keys file can override at
start. The keyboard handler tracks the modifier keys itself, then looks the event up; the mouse handler does the
same for the three buttons, which the keymap treats as three extra keys (left, right, middle).

```text
binding = (key, press_or_release, modifiers, condition, player_command)
  key: a scan code (arrows, F-keys, Enter, Esc, Backspace, Tab, the mouse buttons), or a character
       ('p', ' ', '+', '1'...) turned into the layout's scan code at load
  modifiers: required set and tolerated set over {Shift, Ctrl, Alt} (left or right key alike), or "any"
    matches when (held | tolerated) == (required | tolerated)
  condition: an optional predicate on the game's mode ("a building plan is held", "a flyby is running"...)
on a key event:
  if a chat line is being typed: the key goes to the line editor, never to the keymap
  if a message box is open: only Esc and Space do anything (below)
  if the level status screen is open (below): a press closes it
  else: walk the bindings of that key in table order; the first whose press/release and modifiers match and
        whose condition holds wins, and its command runs (with the cursor's position)
```
- Bindings of one key are tried in table order, so a key has a priority list, not one meaning. **Space** has
  four, tried in this order:
  1. a building plan is held: turn the plan a quarter turn (4 orientations, a click sound);
  2. a level flyby is running: skip it ("Flyby cancel");
  3. the level is won or lost (any modifiers): open the level status screen (below);
  4. otherwise: jump the camera to the current combat alert, if one is pending (nothing happens if none is).
- The level status screen: `S` toggles it during play; after a win or a loss Space opens it (hiding the side
  panel, and pausing outside multiplayer). While it is open the HUD overlays are not drawn and the next key press
  closes it; after a win or a loss only Space does. (That this flag is the status screen is inferred from `S` and
  Space sharing its command, not checked live.)
- While a message box is open: Shift+Esc closes the box, Esc alone opens the in-game menu; Space only acts at the
  end of a level (the status screen above); every other key is ignored.
- The keymap also explains several earlier ambiguities: Esc is bound to seven commands, each under its own
  condition (close a plan, a query, the menu...), which is why one key looked like many commands.

### Chat (multiplayer) [exe]
- `M` opens the chat line (only in a networked game, unverified: the gate is a game flag earlier notes called
  "cheat mode"). While it is open every key edits the line (insert at the cursor, at most 80 characters), Enter
  sends it, and the game's other keys do nothing meanwhile.
- The chat panel holds a 2 x 2 block of recipient toggles, one per other tribe plus "All", each a name box next to
  a tick icon. Clicking one toggles it; turning "All" on ticks the three tribes too; ticking the last unticked
  tribe ticks "All"; unticking one tribe unticks "All"; the last ticked recipient cannot be unticked.
- On send: with nothing ticked or "All" ticked, one broadcast; otherwise one message to each ticked tribe.

### Right-click query [exe]
- Pressing the right button over the world (nothing held, no modifier) queries what is under the cursor: the
  hovered thing first, then the cell's occupant, by a per-class lookup. If something answers, the query shows and
  stays while the button is held; it is refreshed every frame, and closes once the button is up and the cursor has
  left the queried thing. Releasing the button only ends the "held" part. The tab switches are separate keys
  (Insert, Home, PgUp), not these commands.

### Holding a building plan [exe]
Picking a building on the panel puts the game in a "plan held" input mode; the keymap then gives the mouse and
Space plan-specific meanings (each binding's condition is that mode):
```text
left button released, no modifier      -> place the plan, then stop holding it
left button released, Ctrl or Alt      -> place the plan and keep holding it (several plans)
  walls (type 10) stay held even without Ctrl
  guard post (type 17): a free cell queues a guard post; a cell already marked for a guard post removes the
    marks there; anything else is refused
  other types: placed directly, except under one game option (not identified) where an extra site check (not
    fully read) must pass and the click then queues a different command (not identified)
  placed: click sound 0x24; refused: error sound 0x25 and the plan stays held
Space (no modifier)                    -> turn the plan a quarter turn (4 orientations, sound 0x26)
right button released or Esc           -> put the plan away (back to the normal input mode)
Shift + right button released          -> remove the player's plan under the cursor, or a guard post marker
```

### Followers panel icons: click, Ctrl + click, Shift + click [exe]
The followers panel has a shaman icon above a row of five type icons (brave, warrior, firewarrior, preacher, spy)
and an "all" icon at the row's start. The modifier is read on the click itself (Shift tested first, so Shift wins
over Ctrl), and each click queues one player command carrying the type and the camera's cell:
```text
type icon:   click         -> select ONE: the best not-yet-selected follower of that type
             Ctrl + click  -> repeat that pick MULTIPLE_SELECT_NUM times (5): the 5 best
             Shift + click -> select EVERY follower of that type (no count limit)
"all" icon:  click / Ctrl + click -> the same picks over every type except the shaman
             Shift + click -> select every follower except the shaman
shaman icon: click (or Shift + click) -> select the shaman (if the tribe has one); Ctrl does nothing different
"best" pick: among the tribe's selectable, not yet selected people of that type (never the shaman), take
             them by activity group (a 3-bit field of the person, groups tried in the order 0, 2, 4, 3, 1, 5, 6;
             what each group means is not traced), and within the first group that has any, the one nearest
             the camera's cell
```
- The clicks are ignored in a few game and input modes (not identified).
- A picked follower inside a vehicle brings the vehicle's other passengers along (unverified: the call it makes on
  them is not read). After a pick the input mode becomes "followers selected" (orders by click).
- Shift + click uses a looser "can be selected" test than the other two: it accepts a flag the others refuse;
  the shortcut list's "spies included" may be that flag (unverified).
- Whether a click first clears the current selection is not traced (the commands only add the "selected" flag).

## Side panel: layout, spell tiles, followers row, tooltips [exe]
The left panel is a small data-driven GUI drawn from `hfx0-0.dat` pieces, not one image. A rebuild from the exe's
tables matches a screenshot almost pixel for pixel; the grey tile and the counts are static reading only.

**Machinery.** Panels (62-byte records at 0x5CD080) hold a widget list for single player and one for multiplayer,
a rect and background/init/tick callbacks: 1 the root panel (0,0,100,480), 2 Spells, 3 Build, 4 Followers, 6 the
chat recipient bar (7, a 9-slot spells page, is never opened). Widgets (66-byte records) carry a kind (decoration,
plain, minimap, toggle, radio tab), draw/hit rects, left/right/hover/update callbacks, a sprite, a text id, a help
id and flags (single-player only, multiplayer only, disabled, click sound, tooltip format). Rects are kept as
fractions of a 640x480 layout, so the panel scales with the screen, x and y separately: 100/640 of its width.
Each frame: input (update callbacks, hit test, hover, clicks with auto-repeat after 5 frames), then drawing.
Frames are 9-slices (TL, T, TR, L, fill, R, BL, B, BR sprite ids; corners at native size, edges and fill tiled).
A frame picker draws the pressed set while a mouse button is held on the widget, the hovered set while it is
hovered, else the normal set; a disabled widget is drawn translucent.

**Panel size and screen resolution** [exe]. The whole layout is authored in 640x480 units and converted to pixels
on every draw, so the panel follows the current resolution with no rebuild:
```text
on open:  fx = x * 65536 / 640, fy = y * 65536 / 480        # 16.16 fractions, truncated; a widget's fraction
                                                            # is its page's origin fraction plus its own
on draw:  px = (W * fx) >> 16,  py = (H * fy + H / 2) >> 16 # W, H the screen size; H / 2 is a negligible bias
          right / bottom edges: the same of (x + w) and (y + h) fractions
sprites:  s = W * 65536 / 640;  drawn size = (w * s) >> 16 by (h * s) >> 16   # both axes from the WIDTH
frames:   9-slice corners drawn at native size, edges and fill tiled at native size (UV = span / sprite size)
```
- **Width**: always 100/640 of the screen width (15.6 %): 100 px at 640, 125 at 800, 160 at 1024, 200 at 1280,
  250 at 1600. **Height**: the full screen height (0..480 units). x and y scale apart, so on a screen that is not
  4:3 every box changes shape.
- **Pictures keep their own shape**: icons and pictures scale by width/640 on both axes, centred in boxes that
  scale by width/640 and height/480. At 1280x1024 a build button is 92 x 111 px and a 38 x 47 picture 76 x 94.
- **Frames do not scale**: corners, edges and fills keep their native pixel size (the bevels stay 8 px thick, the
  fill pattern its own size) and only the tiled spans stretch to fill the box; the build button's sparkle (350)
  is drawn unscaled too.
- **Truncation**: positions are truncated twice (fraction, then pixels), so an edge can land one pixel short of
  the exact `x * W / 640`. Build buttons at 640x480 land at x 2 / 48, y 206 + 54 x row, 46 x 52 (not 3 / 49,
  207); at 800x600 at x 3 / 61, y 258, 58 x 65 (the right column 57 wide).
- Resolution switches: the minimap frame corners use 86-89 at 512 px wide or less, the "?" query glyph 106
  above 800 px wide (105 otherwise).
- Not traced: whether the 3D view is drawn under the panel (full width) or starts at its right edge.

Layout in 640x480 units (all sprites `hfx0-0.dat`):

| Element | Rect | Sprites |
|---|---|---|
| Minimap ("Minimap and planet view") | 0,0 100x96 | round rock frame 690-697 (86-89 at 512 px wide or less) |
| Tabs Build / Spells / Followers (radio, Spells on at start) | x 0/32/64, y 86, 34x27 | bodies 740 / 749 / 758; icons 676 / 678 / 680, +1 hovered |
| Info and followers backing | y 110 and 149, 100x64 | 701-706, bottom edge 559/562/560 |
| Commandee toggle (below) | 6,122 24x18 | frames 767 / 776 / 785; icon 875-878 |
| Shaman box (live figure) | 33,114 30x35 | frames 713 / 722 |
| "?" query button | 64,114 13x12 | frames 1005 / 1014 / 996; glyph 105 (106 above 800 px wide) |
| Shaman life bar, vertical | 64,126 10x22 | thin frame 1014-1021, palette fill |
| Other tribes' colour buttons | 78, y 114/126/138, 20x11 | blue 879, red 906, yellow 933, green 960 (+9 hovered, +18 pressed) |
| Followers row: all, brave, warrior, firewarrior, preacher, spy | y 153, x step 16, 15x36 | frames 1005 / 1014 / 996; figures 666 / 668 / 670 / 672 / 674 (+1 pressed) |
| Mana bar ("The mana bar (HUD)") | 4,190 92x13 | frame 1014-1021, 1 px stripes every 2 px |
| Page parchment | 0,204 100x277 | 712 tiled, frame 707-711 |
| Spell tiles | 31x43, x 2/34/66, rows 44 apart; single player's top row 2 tiles at x 18/50 | gold 821 / 830 hovered / 839 pressed; grey 510 / 519 / 528 |

An invisible widget (6x287 at 97,194, no callback) only makes the pointer count as over the panel there, so a
click on the page's right edge, 3 px past the panel, never reaches the 3D view. The colour buttons stand for the
other tribes in index order (own skipped), hidden when that tribe is not in play.

**Spell tile state**, asked every frame per slot:
```text
learned = the spell's bit in the player's permanent "learned" mask
charges = low nibble of the spell's charge byte; gifted = high nibble (one-shot charges a totem gives)
state 3  charges > 0 (learned or not)              -> tile with the spell's glyph
state 1  learned, no charge                        -> tile with the faded glyph
state 4  not learned, no charge, discoverable      -> "?" (tooltip 834)
state 0  otherwise                                 -> empty slot
frame set: grey (510/519/528) when the slot holds a spell, is not "?", and is not learned
           (held only through gifted charges); else gold (821/830/839)
glyph: 3 sprites per spell in the spell table: dark 354-371, faded 372-389, bright 390-407
       (Shield 408-410, Bloodlust 411-413)
  bright while a mouse button is held on the tile
  faded when the tile is disabled, or when the spell has no charge and its "blocked" bit is clear
  dark otherwise (a charge, or blocked: plausibly the right-click on/off toggle, unverified)
pips: one 4x6 pip per max charge, i from 0
  i < charges: red 65 if i < gifted, else blue 54
  i >= charges: 55 on a gold tile (68 while pressed), 66 on a grey tile (67 while pressed)
  charging progress and pause do not change the pips; progress is the bar under the tile
```
The 1057-1074 white glyphs are not the panel's: only the discovery cinematic and the reward icons use them.

**Followers row.** Each type cell shows the tribe's count of that type (every person except wildmen and ghost
army, recounted every turn); 0 leaves the cell disabled (translucent frame, no figure, no count, no tooltip), so it
almost vanishes into the parchment. Counts are text, `%02d` under 100 else `%03d`, centred 10 px above the cell
bottom, in a 6x10 digit font (4 px wide digits at 100 and over or below 640x480); the white and gold is in the
font. The "all" cell shows the total of the five and a vertical housing bar, split at population / room (room =
huts x their room + a tribe bonus, at most 200; population = type counts x a per-type weight, + 1), one blinking
colour when full. The shaman box is hidden while the tribe has no shaman to show.

**Commandee toggle** (the small globe icon left of the shaman, text "Commandee Toggle"): while on, the row's
counts (drawn cyan) and the follower-icon picks count only the player's people within 24 cells of the camera
focus (squared distance, wrapping round the map); the followers page has the same pair of grids. It does not
change the minimap. One player command toggles it.

**Hover publishes what is under the pointer**: a hovered spell tile makes the 3D view draw that spell's range
halo round the shaman and the planet view its range circle (an armed spell wins over the hovered one; spells
flagged "no halo" get none); a hovered colour button makes that tribe the target of the armed action (how a spy's
disguise picks a tribe) and lets the click through; a hovered build button makes that type the pointer target.

**Alliances** (multiplayer only): Shift or Alt + left click on a colour button toggles that tribe in the player's
ally mask, one-sided, announced by texts 292 / 293 (both tribes' names).

**Tooltips.** After the pointer rests on one widget for the measured frame rate in frames (about 1 s, at least
12), its text id (language file string N) is drawn at the pointer + (8, 20), formatted as is, with a number, with
a tribe's name (colour buttons) or with population and room (the "all" cell, text 761 with two numbers). Ids:
753 Map, 754-756 Buildings / Spells / Follower panel, 758 Commandee Toggle, 759 Shaman, 761 total, 762-766 the
five types (click, Ctrl + click and Shift + click: select one, 5, all), 952 / 953 tribe icon, 965 help, 966 Spell
Charge Rate (mana bar), 968 the shaman's health, 814-833 the spells (left click selects, right click toggles), 900 the build
buttons. `{}` and `|}` are the left and right mouse buttons. Tooltips are an option (off: none). In query mode (the
"?" button) a click on a widget opens the Encyclopaedia at its help id (1046 The Control Panel by default, 1047
Map, 1049-1056 the toggle, shaman, query button, enemy tribes, total followers, the three pages).

### Followers page [exe]
The third tab's page is a table of the player's followers by task, with the five type columns of the followers
row above it (brave, warrior, firewarrior, preacher, spy) and an icon column on the left. Its tooltip is text 756,
its Encyclopaedia entry 1056.

```text
layout (640x480 units, page at (0,204), cells 15x34, columns x 0/16/32/48/64/80):
  row          y    icon col   cell figure
  Selected     6    639        1084
  Idle         47   641        1085
  Housed       88   643        1086
  Busy         129  645        1087
  Boats        190  653        655
  Balloons     231  647        1088
  (hfx0-0.dat sprites; the icon column's icon is +1 while pressed. Tooltips: texts 777-812, by row and type.
   No header row: the columns sit under the followers row's figures. Frames are the followers row's 1005 / 1014 / 996.)

icon column: row icon, then the row's total over the five types; always enabled; no number when 0
type cell:   figure, then the count; enabled (solid, with its tooltip) only while the player has at least one
             follower of that type at all, else see-through with no tooltip; no number when 0
counts:      rebuilt every turn for the player's tribe only; under the Commandee toggle, only followers within
             24 cells of the camera focus (and the cyan digits), as for the followers row

row of a follower (shaman excluded; the first rule that applies):
  aboard a boat or balloon                   -> vehicle (not in rows 1-4), unless its state's row is "1" below
  carrying out an order (person state 10)    -> Busy, except order kinds 12, 18, 20, 24 -> no row
  inside a building (person state 21, inside flag)
                                             -> by building type: huts, walls, gates -> Housed;
                                                guard post -> no row; every other building -> Busy
  any other state                            -> by state (person states, docs/person_states.tsv):
       Idle:   1, 4, 13, 17, 18, 19, 24, 26, 30, 33, 41
       Busy:   20, 23, 25, 29, 31, 35, 36, 38, 39, 40, 43
       Housed: 21
       "1":    11, 12, 14 (counted in the Selected row, see below)
       no row: 0, 2, 3, 5-9, 15, 16, 22, 27, 28, 32, 34, 37, 42, 44
  then: a preacher outside buildings standing on a conversion-ready order (kinds 17, 31, 32) -> Idle
Selected row count = followers whose row is "1" + every selected follower (a selected follower is counted in
  its own task row as well)

vehicle rows (count vehicles, not people): per occupied boat (balloon) of the player:
  icon column += 1; each type column += 1 if at least one passenger is of that type
  a vehicle row is shown only while a per-tribe flag is set (its setter is not found)

left click, a task row (Idle / Housed / Busy), on a type cell or the icon column (any type):
  click        -> the nearest follower to the camera's cell of that type in that row, not yet selected, joins
  Ctrl + click -> the same pick 5 times (MULTIPLE_SELECT_NUM)
  Shift + click-> every follower of that type (icon column: every type) in that row, joins
  (within 24 cells of the camera focus under the Commandee toggle; a picked follower in a vehicle brings it)
left click, Selected row:
  click        -> the nearest selected follower of that type is deselected
  Shift + click-> every selected follower of that type (icon column: all) is deselected
right click on any cell -> the camera jumps to the next follower of that type and row after the one it showed
  last, wrapping round the tribe's list
vehicle rows: click / Ctrl / Shift select one / five / every occupied vehicle carrying that type (by their
  tooltips; the commands' handlers are not read); right click cycles the camera over them (not read)
```
- The page is the only consumer of the row rule; the followers row's own icons pick from every row (see "Followers
  panel icons"), so its "activity group" order is a different field, not these rows.
- **Unverified:** person states 11, 12 and 14 count in the Selected row even when not selected (a selected one
  twice). That may be intended (if those states only follow a selection) or a quirk; a live check would settle it.

## Minimap and planet view [exe, measured]
Two different views, two different renderers: the flat **minimap** in the panel's round window, and the
full-screen **planet view** globe (Enter, or right click on the minimap). Checked live on level 1 (rotation, north
needle, frame, globe size and drawing, spin, tower disc); the rest is static reading.

### Minimap
```text
base image (one byte per widget pixel, rebuilt only on level load, height change or exploration):
  pixel -> nearest map cell over the whole 128x128 map
  sea point: land colour table row (height + 120), column 64 (flat sea colour)
  land:      row min(height + 140, 0x47F), column = the cell's slope light; no noise, no cliff texture
  fog on and cell unexplored: near-black
each frame:
  copy into a 256x256 work texture wrapped so the camera focus is at its centre, draw the dots, upload
  one quad, UVs = the widget's corners turned by a = 2047 - camera yaw and scaled 5/6:
    u = ((dx cos a + dy sin a) 5/6 + w/2) / T,  v = ((-dx sin a + dy cos a) 5/6 + h/2) / T
  -> centred on the camera focus, turns with the camera (forward is up), about 107 of the 128 cells across,
     no zoom; point filtering; the frame's opaque corners hide what lies outside the circle
```
Dots, placed by cell relative to the camera cell (none on unexplored cells with fog on):

| Thing | Mark |
|---|---|
| Wildman | 1 px, palette 0xBF |
| Person | 2x2 px, tribe colour 1 (a dormant trigger template is skipped; the unit a trigger releases is a new copy and shows) |
| Shaman | disc (hfx 1503, 1502 at low detail) in tribe colour, near-black ring |
| Building | 2x2 px, tribe colour 2 |
| Discovery | 1 px near-black |
| Fight | crossed swords hfx 59, centred, blinking 4 turns on / 4 off |
| Vehicles, trees, scenery, effects | nothing |

Where a mark lands (in the w x h base image, before the 5/6 magnification of the quad):
```text
cx, cz = camera focus cell * 2 (a byte, 2 per cell, 256 = the 128-cell map), tx, tz = the thing's cell * 2
u = (tx - cx + 128) mod 256,  v = (tz - cz + 128 + 6) mod 256
px = u * w / 256,  py = h - v * h / 256                       # integer, truncated
person / building: pixels (px, py), (px+1, py), (px, py+1), (px+1, py+1)   # a 2 x 2 square
wildman / discovery: (px, py) only
shaman: filled disc sprite of diameter 2 size - 1 centred there in the tribe colour, then a ring of the same
        size in near-black; size = 3 at full detail, 2 at medium, 1 at low
fight swords: sprite 59 centred at (px, py), unscaled
```
- So a person or building is a 2 x 2 square of base-image pixels: about 2.4 screen pixels at any resolution
  (the base image has one pixel per widget pixel). Only the shaman's mark and the view marker below are circles.
- The terrain copy has no `+ 6`, and neither has the base image (`0x4206E0`: row r, counted from the bottom,
  samples z = r * 256 / h with no offset). So the marks really sit 3 cells further toward +z than the cell under
  them: on the minimap a building's square is drawn 3 cells "north" of its footprint (static reading; a live look
  at a lone building would confirm it).
- Colours: palette bytes 1 (persons) and 2 (buildings) of the tribe's 5-byte colour record, drawn opaque.

Enemy dots always show in play (two debug-menu items can hide enemies outside the player's tower discs and
settlement). On top, at the centre: a circle of radius w/16 + 2 (about 8 px) in the player's colour and a filled
white triangle (tip at r + 4, base on r, ±0x50 wide) that always points to world +z: a north needle turning with
the map, not the view direction [measured].

Clicks: left inside the circle (radius min(w, h)/2 - 2) moves the camera at once, yaw kept, to camera cell +
2 x (pixel offset x 0.83, turned by the yaw), plays sound 0xDE and puts the pointer back at the centre; held 5
frames it repeats every frame, so holding and moving drags the view. Right click cancels an armed action (spell,
plan) and opens the planet view, or closes it. In the planet view the minimap stays on screen but is not
clickable [measured, user].

### Planet view
```text
disc: centre ((panel width + W) / 2, H / 2), radius R = 0.4 H; no zoom
map -> screen (height ignored): d = offset from the globe centre in cells, wrapped (signed)
  screen = centre + d * 80R / (|d|^2 + 1600), y flipped     (inverse stereographic, 40-cell scale)
  only |d| < 40 is drawn: an 80-cell front hemisphere; map +x right, +z up: always north-up, not the camera yaw
screen -> map (pointer): rho = |p - centre| / 80R; off the sphere when 1 - 6400 rho^2 < 0,
  else |d| = (1 - sqrt(1 - 6400 rho^2)) / (2 rho) along the pointer's direction
mesh: 4-cell grid, checkerboard diagonals, extra subdivision on the rim and near the centre; smooth (no relief)
texture: 8 texels per cell, the terrain's own colours (heights, slope light, noise); with fog: each corner fades
  to about 1/4 brightness when its cell is unexplored, interpolated over the cell
light per vertex, n = (p - centre) / R, y down:
  L = 0.8 sqrt(1.05 - |n|^2) - 0.4 n_y + 0.4 n_x
  shade = clamp(64 (max(0.4 L, -0.2) + max(2 (|n|^2 - 0.9), 0) + 0.2 L^4 + 0.4), 20, 63), 32 neutral
  -> lit from the upper right, a bright atmosphere rim, a small highlight
stars: 1000 fixed points (seed 123456789) in 8 whites/greys/blues, 16 layers scrolling at 1/8..1/2 of the spin
```
Input: the globe centre is written into the camera focus every frame. No auto-rotation. A left drag on the sphere
grabs it (25/R cells per pixel); on release the last frame's move (at most 4 cells a frame) keeps spinning with
no friction until the next press, a plain click stops it [measured: a 60 px flick kept 30 cells/s for 15 s].
Right click on the sphere spins the shortest way to that cell in N frames, then zooms in there. Right click on the
minimap or Enter zooms back in where the globe centre is; Shift or Ctrl + Enter switches at once.

Transition, N = 3/4 of the frame rate, even, 8..32 frames (about 0.75 s): music paused and sounds stopped; the
camera blends to its highest preset and the yaw eases to 0 over N frames; then the flat-to-sphere morph
`p = ((256 - t) sphere + t flat) / 256`, t 256 -> 0 over 6 frames (flat scale 21 px per cell). Out: t 0 -> 256 over
6 frames (N/2 after a jump; 18 px per cell), shading fading to neutral, then the camera and yaw blend back to the
saved ones over N frames, then the music resumes. The game is not paused.

What the globe shows:
```text
people: shapes in tribe shade 0, near-black outline: wildman/brave 5 px disc, warrior diamond, preacher plus,
  spy upward triangle, firewarrior 9x9 square, shaman 7 px disc, Angel of Death 11 px disc;
  the player's ghost army translucent; people inside a building not drawn
buildings: every footprint cell in the owner's shade 2, translucent; a finished one also gets an icon:
  huts 134 / 138 / 143 + occupants (the player's own; enemy huts always the empty icon),
  drum tower 120 empty, else by the last garrison slot: brave 163, warrior 116, preacher 118, spy 119,
  firewarrior 117, shaman 133; temple 166, spy hut 167, warrior hut 164, firewarrior hut 165, boat hut 168,
  airship hut 169, camp fire 1083, vault 121, prison 149, other 1076
vehicles: boats 125 + tribe, balloons 129 + tribe
scenery: trees and wood piles a green triangle over a black one; reincarnation pillar a grey disc with two
  tribe-colour rings; prayer heads 123 (stone or winged-death totem), 124 (stone head), 122 (totem pole)
creatures: a small square (x..x+2, y..y+2) in the creature type's colour
effects, only four kinds (all others are never drawn):
  type 2 "sprite circles": a ring sprite of its current size in its own colour (see "Planet view, dialog and
    panel details" for its shrink)
  types 3 smoke, 4 falling spark, 10 fireball: their own current 3D sprite, bottom-anchored, with their tint
  type 0x1B "fly thingummy": six small black squares, at the effect and at its five satellite points
never: discoveries, shots, spells
size: full within R/sqrt(2) of the centre, then shrinking to half at the rim
fight: the fight controller itself, hfx 59 bottom-centred on the fight's centre person, blinking 4/4 turns,
  one per fight for exactly its life, shown through fog and for every tribe
the player's towers: a filled disc in the tribe's shade 2, alpha about 0.16 [measured; static 48/255], radius =
  the tower's detection radius (the occupant's DT_RADIUS plus the height bonus, 2 cells empty, "Watchtower
  sentry scan and alarm"), plus a solid outline at the slot-0 occupant's attack reach (preacher 2.5 cells,
  firewarrior 11, 15 at a tower door)
enemy towers: a fixed 2-cell disc in their colour, once explored
spell range: a pulsing outline (alpha 64-192) round the shaman for the hovered or armed spell
cells: the plan being placed in the player's colour (blinking light grey where it cannot go); laid-out plans in
  their owner's colour
visibility: the player's own things always; another tribe's (allies too) hidden on unexplored cells with fog
  on, inside that tribe's spy-garrisoned towers' discs, or riding a vehicle that carries a spy
```
The live rig also showed a 1 px orange line from the minimap centre to the right of the frame: a Wine texel
bleed of the frame's bottom-right corner sprite (693), not part of the game; not to reproduce.

### Planet view, dialog and panel details [exe]
Traced 2026-12-08.
- Reincarnation stone on the globe: a light grey 5 × 5 filled disc, then a tribe-coloured 5 × 5 ring, then a
  tribe-coloured 3 × 3 ring: a coloured circle with a plus inside.
- Hut icons (re-read 2026-12-13): the occupant count is not drawn as a number; it picks the sprite.
  ```text
  only a hut in building state 2 (built) with a footprint cell drawn this frame gets an icon
  n = the hut's occupant count (people inside, the same count that gates "room to enter") if the hut is the
      viewer's own, else 0
  sprite = 134 + n (small hut, 3 places: 134..137)
           138 + n (medium hut, 4 places: 138..142)
           143 + n (large hut, 5 places: 143..148)
  no clamp: n never exceeds the hut's places (3 / 4 / 5), so each range is exactly places + 1 sprites
  drawn centred on the hut, at the icon size rule (full inside R / sqrt 2, half at the rim)
  ```
  Each sprite is a little hut drawing with as many rooms as places, n of them shown occupied (sprites.md, read
  by eye). An enemy hut always shows its empty sprite, whatever its occupants.
- Vehicle icons: boats 125-128, balloons 129-132, by tribe, colours baked in (blue, red, yellow, green envelopes).
- A tower's sight mark is a filled translucent disc (alpha 48/255); a solid ring is added only when its first
  garrison slot holds a preacher or a firewarrior; an enemy tower shows a 2-cell disc.
- The tower disc's occupant is whoever is in the building's occupant list: a real tower's garrison, or (in the
  live test where a hut was poked to the tower type) the hut's residents, which share that list. A brave
  resident gives 4 cells plus the height bonus, the measured 4.8; so nothing hut-specific is involved.
- Arrow keys on the globe pan it (no rotation): about 15 cells a second at 20 frames per second or more, Up =
  north, Left = west. The fast modifier is Shift (left or right, while held): four times the speed. The same
  key makes the 3D camera keys fast.
- Globe light: the shade multiplier is 64, not 16 (`shade = clamp(64 S, 20, 63)`); at the centre shade 52.
  Per vertex, with g = 8 shade (16.16 shade >> 13):
  ```text
  diffuse  = opaque grey min(g, 255)                       # below shade 32 it darkens, from 32 up it is white
  specular = 0 when g <= 255
             else grey min((g - 352)^2 / 200, 255) when g > 352, else 0   # integer division, R = G = B
           -> 0 up to shade 44, 18 at shade 50, 41 at 52, 115 at 63 (the maximum, 45 %)
  specular added only when the device supports it (else the globe has no highlight)
  ```
  A neutral white highlight, not the orange of the object faces ("Object face shading").
- Effect type 2 ("sprite circles") is a shrinking ring. Its init sets the 3D drawable to ring draw class 8,
  raises it 64 above the ground and sets: colour = the UI text colour (`0x89C6F4`, the message dialog's pale yellow), life 7, size 16,
  restart size 16, minimum 2, step -2. Each turn (effect state 2): life - 1; size += step, back to the restart
  size if it passes the minimum; it snaps back onto the ground when flagged; deleted on the turn its life was
  already 0. So the ring goes 14, 12, ... 2 and is gone after 8 turns (0.67 s). On the globe it is the ring
  sprite (hfx 1519 + size, diameter 2 size - 1, size clamped 0..18). No code in the exe creates it by its type
  number: it comes only from data (a level's things or a template table read at run time), so it is rare in
  play (unverified which levels have one).
- The four window items the tutorial hides every frame are a leftover with no visible effect.
- Message dialog: font 3 (glyph "A" 10 × 19) at 640 × 480 or more, else font 4 (6 × 10); padding = 1.5 glyph
  widths; columns = ceil((max(text, buttons) + 4 pads) / 16), rows = ceil((text + buttons + 5 pads) / 16), in
  16 × 16 tiles. Top and bottom edges alternate two tiles per column; the side edges do not alternate (they keep
  the parity of the last top tile). OK, Delete and keyboard OK shrink the dialog back into its icon when it grew
  from one; Exit closes it at once. Button texts: 227 OK, 278 Save, 279 Exit, 323 Delete.
- Commandee button: off 875 (876 pressed), on 877 (878 pressed); a click plays 0x6E/0x6F and toggles it.
- Spell tile order: slot 0 is a discovered hidden spell (else empty); then every spell with a non-zero record,
  sorted by cost, ascending. Armageddon (cost 999 999) can only appear in slot 0; with the file costs Volcano
  sorts past the single-player page's last slot (open, needs a live check).
- Tribe colour tooltip: text 952 with the tribe's name: single player "Player", "Dakini", "Chumara", "Matak".
- The planet view draws either the 3D landscape or the globe, never both: at the morph's flat end only the flat
  globe mesh, the stars and the overlay are drawn. The globe mesh starts from a 4-cell grid and splits triangles
  down to 1 cell along 80 rim points and in a 10 × 10-cell patch off the centre.

## Native AI: how a computer-controlled tribe actually decides what to do [exe]
This is the ENGINE's own autonomous behaviour for a computer-controlled tribe - separate from PopScript, the
level-author scripting language `ai-scripts.md` documents. The two interact (a script can set flags the engine
reads, or fire a command the engine also reaches on its own), but they are different systems, and this section
uses its own numbering throughout: a "task id" below is the native per-tribe task-queue's own type number
(0-28ish), which is NOT the same numbering as PopScript's `STATE_*`/`CP_AT_TYPE_*` internal flag numbers
(`ai-scripts.md`, also roughly 0-28) - the two ranges overlap by coincidence, not because they're the same
thing. Always say "task N" or "state flag N" explicitly, never a bare number, the same rule this file already
applies to the state catalogues elsewhere.

**The architecture, confirmed directly from the exe**: a script never bypasses the engine's own continuous
economy/AI loop, and the engine's own loop never duplicates a script's intent - they share one queue. Every
computer tribe gets a fixed, identical 12-entry priority list, tried in the same order every tick until one of
them actually does something: build essential buildings first, then (in between) things like training, defence
and resource-gathering, and only as the very LAST resort, a once-per-batch housekeeping sweep that is not combat
related at all (see below). Whichever category fires enqueues one "task" into a 10-slot round-robin queue; a
separate dispatcher drains that queue, running whichever task is active through its own small state machine over
however many ticks it needs. A PopScript `DO ATTACK` reaches into this exact same queue through the exact same
"enqueue a task" mechanism an autonomous decision would use - it is a second CALLER of one shared function, not a
parallel combat system. This matters for implementation: **the AI should be one task-queue engine that both the
autonomous priority list and the scripting layer feed, not two separate "AI" and "scripting" subsystems that
each need their own copy of "how to build a building" or "how to attack."**

**Timing**: the whole per-tribe priority sweep runs on a slow cadence (about once every 64 turns per tribe, a
little over 5 seconds), not every tick - which is why a computer tribe's reactions read as deliberate and
somewhat laggy rather than instantaneous. `EVERY`'s own timing (a script's periodic block) is a different,
unrelated clock, confirmed directly from the exe: a block fires on turns where `(turn + tribe_num + offset) &
(period - 1) == 0` - a bitwise AND against the stored `period - 1` mask, not a true modulo, though it gives the
same result for the power-of-two periods PopScript actually uses - with a genuine per-tribe-struct phase byte
added in (not simply the tribe's player-slot index, though it tracks it). This settles what used to be an open
question here: the original really does add a per-tribe phase, exactly like the community Lua converter's own
`(turn + tribe + m) % n == 0` guess, not a converter-only correction. See `ai-scripts.md`'s "How a script runs"
for the PopScript-level description this confirms.

**What actually decided the result, not just the mechanism**: of the 12 top-level priority categories, position 0
(tried first, every single time) is "construct essential buildings" - confirming building construction really is
the AI's standing top priority, not one option among equals. Position 11 (tried dead last, only if all 10 others
declined to act) is a housekeeping sweep that has nothing to do with combat or crisis response at all: it finds
any follower freshly created by a preacher conversion (a specific, confirmed flag set only by that mechanism) and
resets them to an ordinary idle state, clearing any stale leftover orders. **This directly answers, and rules
out, the commonly-reported "a tribe about to lose sends everyone to attack" folk theory as an ENGINE behaviour**:
every one of the 12 priority categories and the ~20 lower-level decision functions beneath them was checked this
session for anywhere that enqueues an attack task, and the only caller found anywhere in the whole native AI is
PopScript's own `DO ATTACK` handler. The native AI genuinely never decides to attack on its own, in any
circumstance, from a trained headcount or a losing position - the "attack when desperate" effect, if a level
really does it, is level-script content (`IF (population < N) { DO ATTACK ... } ` as part of the same `EVERY`
loop that already handles everything else), not a hidden engine rule. **For implementation: don't build a
"desperation attack" trigger into the core simulation - if it's wanted, it belongs in whatever drives AI tribes'
scripted behaviour, the same place every other conditional AI action already lives.**

**A single generic person-state is reused as "this follower now has a job," everywhere.** Across every task this
session actually opened (construction, resource gathering, defence posting, training, converted-follower
clean-up, wandering, and more), the engine always pulls a worker out of its default idle behaviour the exact same
way: one shared "committed, not idle" person state, confirmed in well over a dozen unrelated contexts. **This is
a strong signal for our own implementation: model "a follower has been assigned to something" as one generic
state transition the AI subsystem drives, not a different one per job type.** The same pattern repeats for the
mechanics underneath each task: one shared "find N eligible nearby idle workers" search is reused by
construction, resource-gathering and training alike (not three separate searches with three separate rules), and
a shared 3-4-step "I'm done with this target, move on" sequence (clear old markers, notify, refocus) closes out
at least eight different task types the same way. **Treat these as the engine's own reusable AI primitives and
implement them once, shared, rather than duplicating "assign a worker"/"wrap up a task" logic per feature.**

**The 24 confirmed native task types**, at the level of detail actually useful for implementation (full
state-by-state detail, for whoever wants to cross-check the exact exe behaviour, is not duplicated here):

- **Construct a building** (task 0): picks sensible siting parameters for whichever building model is needed,
  searches nearby land for a valid, unobstructed spot (a bounded number of randomized nearby guesses, not a
  flood-fill or real pathfinding search - two specific building models get an extra "must be next to water"
  check, matching them as the boat/airship-building huts), assigns available nearby workers to it, then
  continuously tops up staffing until it's built. Confirmed as a genuinely generic "build building model N" task,
  reused for every building type rather than one task per building.
- **Gather a resource, almost certainly wood** (task 1): finds up to two workers - fresh idle ones first, or
  borrowed from a nearby building that has some to spare - and sends them to fetch it; this is what the
  construction task's own "topping up" step spawns once its material need crosses a threshold, i.e. gathering is
  triggered reactively by what's being built, not run on its own independent schedule.
- **Housekeeping after a preacher conversion** (task 5): the AI's dead-last priority (see above) - resets freshly
  converted followers to idle and clears their stale orders. Confirmed NOT any kind of crisis/desperation
  response.
- **Reactive counter-attack** (task 8) and **a dispatcher that triggers it, or occasionally one of two patrol/
  defence tasks instead, based on activity near the tribe's own base** (task 9): the one place the AI reacts to
  something happening nearby without a script telling it to, though notably this still never reaches the generic
  attack task (20) - it is its own, separate, smaller-scale reactive response.
- **Wander near the tribe's base** (task 11) and **post a spare defender there, gated by a defender quota**
  (task 15): close siblings sharing the same "pick a safe nearby point" search; task 15 only acts if the tribe
  judges itself short of posted defenders.
- **The attack task** (task 20): the only task type EVER enqueued from `DO ATTACK` and the only task type NEVER
  enqueued autonomously - see above.
- **Train people** (task 26) and a closely related training-quota sibling (task 28): computes how many of each
  follower type the tribe wants (as literal percentages of its training capacity), trims the request fairly if
  capacity is short, and assigns workers to the matching training buildings - directly implements the "preferred
  people" attributes PopScript already exposes.
- **Execute a scripted patrol group** (task 24): the native runtime behind a script's own patrol-marker command -
  confirms that command really does drive ordinary units through this same task-queue mechanism, not a separate
  patrol subsystem. This is PopScript's `SET_MARKER_ENTRY`/`MARKER_ENTRIES`/`GUARD_AT_MARKER`/
  `GUARD_BETWEEN_MARKERS` group, traced end to end below ("PopScript's marker/guard commands, confirmed as
  task 24").
- A further dozen tasks (2, 3, 4, 6, 7, 13, 14, 16, 17, 18, 19, 25, 27) cover shaman positioning, a
  synchronisation-only helper (not a behaviour of its own), defending the shaman with an escort of ghosts,
  assembling a themed escort group around a specialist unit, garrison staffing (including actively evicting the
  wrong occupant type), an enemy-spotted alert with no combat order attached, the shaman's own automatic
  spell-casting, filling a drum tower's garrison, recovering a lost unit or vehicle, vehicle positioning/patrol
  (task 27, PopScript's `VEHICLE_PATROL`), and an unconditional mass rally to a nearby point (task 25, PopScript's
  `SEND_ALL_PEOPLE_TO_MARKER`) - each confirmed as a distinct, real behaviour, though a couple of the larger ones
  (vehicle dispatch, garrison coordination) interleave more than one job in a single handler and weren't fully
  picked apart this session.

**Two PopScript-side contradictions, not resolved this session** (`ai-scripts.md`'s own opcode-to-task notes
under "States"): the script interpreter's call sites appear to enqueue task 26 from both the identity above
(`TRAIN_PEOPLE_NOW`) and separately from `PRAY_AT_HEAD`; and task 28 from both the training-quota sibling above
and separately from `DEFEND_SHAMEN`. Both need a future session's tracing to settle which call site is
misidentified, rather than guessed either way here.

**Open for a future session**: the exact selection criteria the shared "find N eligible workers" search uses
(who gets picked when several idle followers qualify); the exact site-search algorithm's own placement rule
beyond "a bounded number of random nearby tries"; finishing the handful of tasks whose handler interleaves
multiple distinct jobs; and the two task-26/28 contradictions above. None of these block a first implementation
of the architecture above - they refine behaviour at the margins, not the overall shape.

### PopScript's marker/guard commands, confirmed as task 24 [exe]
Chasing `ai-scripts.md`'s "Markers, guards and the base" commands inside the task-queue architecture above
(`functions.tsv` rows `0x4cedd0`/`0x48ff60`/`0x490440`/`0x4e6550`/`0x4e6470`/`0x4929c0`/`0x48cff3`/`0x48d00d`/
`0x492090`/`0x4f3720`/`0x48d475`):

- `SET_MARKER_ENTRY` is pure definition, not activation: it only writes into a flat per-tribe table of 4 slots
  (one per `entry`, 0-3), 8 bytes each - `m1`, `m2` (marker indices, `-1`/unused as a byte sentinel) and the 4
  troop-type counts, each silently clamped to 0-100 by the engine (not previously documented). No task starts
  until `MARKER_ENTRIES` activates it.
- `MARKER_ENTRIES e1 e2 e3 e4` is the activation step and spawns exactly **one** task-24 instance, not one per
  activated entry: that instance carries all of `e1..e4`'s records side by side but works through them one at a
  time, in sequence (gather and dispatch the first activated entry's group, then move to the next) -
  `MARKER_ENTRIES 0 1 2 3` puts up one guard group after another, never four simultaneously. Each entry's group
  guards between its own `m1`/`m2`, or circles `m1` alone when `m2` is `-1`.
  - `ONLY_STAND_AT_MARKERS` sets a one-shot flag the very next `MARKER_ENTRIES` call reads once and clears, not a
    persistent toggle: a script must set it again immediately before every activation it wants stand-still rather
    than circling. It has no effect on `GUARD_AT_MARKER`/`GUARD_BETWEEN_MARKERS` below (that path never reads it).
  - `CLEAR_GUARDING_FROM e1 e2 e3 e4` deactivates by position, not by task handle: for each named, non-`-1`
    `SET_MARKER_ENTRY` slot it looks up that slot's own stored marker position(s) and gives a fresh, ordinary move
    order (to their own current spot) to whichever units are currently guarding/patrolling there - which, by the
    engine's general "a new order always replaces the old one" rule, silently drops their guard commitment as a
    side effect rather than calling a dedicated cancel routine. Working by position, it has no reliable way to
    reach an ad-hoc `GUARD_AT_MARKER`/`GUARD_BETWEEN_MARKERS` group below (nothing was ever written to the slot
    table for those) except by marker-position coincidence.
- `GUARD_AT_MARKER`/`GUARD_BETWEEN_MARKERS` are confirmed to be the exact same native mechanism as
  `SET_MARKER_ENTRY`/`MARKER_ENTRIES` above (same task type, same per-tick handler, same record shape), just
  invoked directly with no persistent entry slot - `GUARD_AT_MARKER` is literally `GUARD_BETWEEN_MARKERS` with the
  second marker left absent, not a separate one-off system as this doc previously left open (see
  `guard_control_units` above). The `GUARD_NORMAL`/`GUARD_WITH_GHOSTS` token is parsed but never forwarded into
  the native call that starts the task on this path - no behavioural difference between the two was found this
  session, not independently live-tested.
  - No death/replacement mechanism was found: once a group is dispatched, nothing in the task handler re-gathers
    or tops it up - inferred from the total absence of any code path back into the gathering step for an
    already-dispatched group, not live-confirmed, so implement as the default (no auto-replace) without treating
    it as fully settled.
  - **Resolved 2026-12-08** ("Formations, guard posts and sidestepping"): the orders go out through the AI
    template queue as guard rings. Older note: the actual walk/circle order for a gathered group was not found
    inside the task handler itself (no call shaped like the player's own "patrol points" order-setter, units.md
    "Patrol orders", turned up there) - how the group is actually made to walk a circuit between its markers is
    still unknown. One call, `0x4f2440` in `functions.tsv`, is flagged there as the one unexplained lead.
- `VEHICLE_PATROL` is confirmed this session as its own native task (task 27, distinct from the person-guard task
  above). How its 4 markers are used is still unknown; the examples alternate two of them.

This resolves the `guard_control_units` entry's own open question above about whether `GUARD_AT_MARKER`/
`SET_MARKER_ENTRY` call `0x4BA9B0` (the confirmed "patrol points" movement, units.md "Patrol orders") or an
equivalent: they call into task 24's own handler, a parallel mechanism, not `0x4BA9B0` and not `guard_control_units`
itself. See `ai-scripts.md`'s "Markers, guards and the base" for the PopScript-level command reference this
confirms.

### AI script opcodes: buckets, NAV_CHECK, one-shots, head triggers, flyby end [exe]
Traced 2026-12-08 (opcode table, case = id - 0x404).
- **Attributes from `cpatrNNN.dat` never reach the game**: right after reading each opponent's file, the loader
  zeroes its 48 attribute bytes (verified in the disassembly); only the spell/building masks further on are used.
  So every attribute a script does not set is 0, `PREF_*_PEOPLE` included, except `SPELL_DELAY` 12 and
  `BOAT_HOUSE_BROKEN` (set to 1 at run time). Other defaults: every STATE off, bucket usage off, bucket count 1.
- `SET_BUCKET_USAGE ON|OFF` and `SET_BUCKET_COUNT_FOR_SPELL spell n`: a per-tribe, per-spell "recent casts" bucket.
```text
on a cast (usage on): if fill < SP_1_OFF_MAX (computer): fill += 1; if no timer: timer = n * 64
each turn (usage on): timer -= 1; at 0: fill -= 1 if > 0; if still > 0: timer = n * 64
gate (usage on): the AI may cast the spell only while fill < SP_1_OFF_MAX
```
  Every AI cast path checks the gate (shaman auto-cast, Blast, the spell lists, ATTACK's spells, which also skip
  invisibility and shield).
- `SET_ATTACK_VARIABLE v`: ATTACK writes its result to user variable v (default 0): 0 queued, 1 at the attack cap,
  2 no free task slot, 3 no target.
- `NAV_CHECK team target_type model remember $v`: resolves the target (a building of that model, else a random
  building; the shaman for PERSON; a marker), `$v` = -1 when none or no own unit near the source, 1 if a route
  step towards it succeeds, else 0. With `remember` and `$v == 1`, the next ATTACK uses that target instead of
  choosing (one use).
- `I_HAVE_ONE_SHOT BUILDING_TYPE b $v`: 1 only while a building one-shot (from a "once" discovery, consumed when
  placed) is held.
- `GET_HEAD_TRIGGER_COUNT x z $v`: the trigger's `NumOccurences` left (0 also for an unlimited trigger, negative
  for a disabled one), 0 when no trigger.
- `PARTIAL_BUILDING_COUNT`: the next building-count read (only those) includes partly built buildings, then the
  flag clears; it carries across turns until read.
- `FLYBY_SET_END_TARGET x z angle zoom`: the 4th field is the zoom. Only read when the player skips a flyby
  (allowed by `FLYBY_ALLOW_INTERRUPT`, default on): the position, angle and zoom glide to it over fps x 3 (fps <=
  10) or fps x 2. With no end target the glide goes to zeros (untested).

### Level 1, live: when red trains, and what the bridge really triggers [measured]
Two live runs of the campaign's level 1 (red runs `cpscr010`, ai-scripts.md "Worked example"). Run 1 played the
level the normal way (totem prayers, Land Bridge to the vault island, red brave killed, shaman in the vault,
warrior hut built, 4 warriors trained, head prayers for Lightning, second Land Bridge onto red's island around
turn 22 100, 3 warriors sent into red's village). Run 2 killed red's warriors twice (turn 145 and turn 2485, red
with 3 then 8 braves) to watch the replacement. Every person, red's script variables and red's attribute values
were read every turn (raw logs and method: pop3-rev `docs/cheat.md` "Level 1 AI training, live").

**Red never trains on its own initiative.**
- Start: red has 2 braves, 2 warriors, a shaman, one large hut and a warrior training hut. Run 1, 26 000 turns
  (36 min): red stayed at exactly 2 warriors the whole time. It only grew braves from its hut (one every ~200-250
  turns, up to 10) and banked its mana (426 000 by turn 26 112, never spent on training).
- Red's live attribute values: `PREF_WARRIOR_PEOPLE`, `PREF_FIREWARRIOR_PEOPLE`, `PREF_RELIGIOUS_PEOPLE`,
  `PREF_SPY_PEOPLE` and all four `PREF_*_TRAINS` are **0**. The script never sets the `PREF_*_PEOPLE` ones and
  nothing else does: an attribute the script doesn't set is 0, not a built-in default, so the native "train
  people" task never has a shortfall to fill. The `cpatr010.dat` file's bytes (20 at index 7) are not what the
  game uses.
- Other values read live: `MAX_TRAIN_AT_ONCE` 1, `MAX_BUILDINGS_ON_GO` 1, `HOUSE_PERCENTAGE` 3,
  `ATTACK_PERCENTAGE` 45, `MAX_ATTACKS` 1, `AWAY_WARRIOR` 34, `RETREAT_VALUE` 50, `SHAMEN_BLAST` 128,
  `SPY_DISCOVER_CHANCE` 30, `ENEMY_SPY_MAX_STAND` 255, `EXPANSION` 12, and `SPELL_DELAY` 12 (not set by the
  script). `AWAY_BRAVE` read 67 once blue had 4 warriors: the script's every-128-turns rule (34 / 67 / 100 for
  1-3 / 4-12 / 13+ blue warriors) runs as written.

**The only training is the script's replacement rule** ("every 128 turns: if I have no warrior,
`TRAIN_PEOPLE_NOW 1 WARRIOR`").
- It runs on turns that are multiples of 128, so a warrior killed just after one waits up to 128 turns.
- Each call sends ONE idle brave (out of its hut if needed) to the warrior hut. The call repeats every 128 turns
  for as long as the warrior count is still 0, and that count only rises when a warrior comes out, not when a
  brave is sent. So the number of warriors made = the number of 128-turn ticks spent at 0 warriors that found an
  idle brave.
- `MAX_TRAIN_AT_ONCE` 1: the second brave waits outside until the first has come out, then goes in.
- Measured:

| Kill at | Red braves | Tick → brave sent | Brave at the door | Warrior out | Inside |
|---|---|---|---|---|---|
| 145 | 3 | 256 | 335 | 585 | 250 turns |
| | | 384 | 619 (queued) | 905 | 286 turns |
| | | 512: no idle brave, nothing sent | | | |
| | | 640: 1 warrior, rule stops | | | |
| 2485 | 8 | 2560 | 2635 | 2765 | 130 turns |
| | | 2688 | 2799 | 2929 | 130 turns |
| | | 2816: 1 warrior, rule stops | | | |

  Both times red ended with exactly 2 warriors again, the count it starts with. A third is only possible when the
  first trainee takes more than ~256 turns from its tick to coming out and a third idle brave exists at that tick
  (run 2's first round came close: the 512 tick found no idle brave).
- Why one red warrior took 250-286 turns and later ones 130 is not resolved (red's bank was far above the cost
  both times; the training building's own mana store and fill rate, "Training buildings" above, is the likely
  cause).
- For comparison, blue (human) in run 1: 4 braves sent into a new warrior hut together came out as warriors one at
  a time, exactly 100 turns apart (turns 16 169, 16 269, 16 369, 16 469). One live answer to "Training
  buildings"' open "one at a time vs five together" question: one at a time, at least for a fresh hut.
- Again on 2026-12-04 (blue, 8 braves sent into a fresh warrior hut one by one, `mesurements/train_level1.log`):
  warriors out at turns 11 077, then 12 829, 12 929, 13 029, 13 129, 13 229, 13 329, 13 425 - 100 turns apart
  after the second, but 1 752 turns between the first two (not explained; the hut's own mana store refilling is
  the likely cause, "Training buildings"). Each time the brave's record went and a warrior record appeared on the
  same turn, often under another thing id. Housed braves could not be sent: clicking the house, or the occupant
  icons over it, gives no order.

**The bridge alone triggers nothing offensive.**
- Red's land-connection check (`$50` in ai-scripts.md's worked example) is confirmed: after the first Land Bridge
  (blue's island to the vault island, run 1 turn ~7 100) the first strip's height sum went positive at the next
  32-turn check and kept rising as the land rose; after the second (vault island to red's island) `$50` went 0 →
  132 → 616 on the next two checks. Nothing else in red changed.
- Red's scripted raid needs `$50 > 0` AND more than 2 red warriors AND at least 1 blue warrior AND a blue person
  within 7 cells of marker 3 (the vault island). Red never has more than 2 warriors (above), so the raid never
  fired. The script's other attack, the "last stand", needs `$50 == 1` exactly; the height sum over five cells of
  land reads in the hundreds, so it never fires either.
- What the player sees as "the bridge makes the AI attack" is **base defence**: in run 1, 3 blue warriors walking
  onto red's island were met about 220 turns after the order, when they came within red's defence radius (the
  script's `SET_DEFENCE_RADIUS 7`), by red's free warrior and then 6 braves, all given an order within ~30 turns
  and fighting at once. Result: 6 red braves and 1 red warrior died, then the 3 blue warriors. The red shaman
  did not take part; red's housed warrior came out only after the fight.
- Killing red's shaman ends the level at once: with the script's reincarnation switch off, every red person died
  on the same turn as the shaman (Lightning on a group, turn 26 140; 7 deaths including braves 10 cells away), and
  "Niveau réussi" showed.

## Fog of war [exe]
Level flag 0x01 (levels 9 and 18 in the campaign; also the cheat menu's "Fog of war" item). It is a shroud of
*explored* land, not a line-of-sight fog: nothing is hidden again once seen, and nothing about what units can
see, target or attack depends on it.

**State.** One bit per map cell (map-cell flags `+0x0` bit `0x8`, "explored"), global, written only on behalf of
the local player (`0x89C6F0`): the AI tribes have none and need none. `load_level` zeroes the whole cell table, so
a fog level starts fully unexplored. The level's flag sets `level_flags` (0x895DA8) bit `0x2`; its apply callback
0x443910 then sets bit `0x4`, the "fog active" bit every reader below tests (also `0x96EAD2` bit 0x1). Bit `0x4`
stays clear when `0x89C665` bit `0x200` is set: the level loaders (`load_level2` 0x484A37, `next_level`
0x48597E, `savegame` 0x426F0B) set it while the level being played is one special level (number held at
`0x89A315`, played under the internal number 99, the one with its own `cpscr099.dat`/`cpatr099.dat`; it is
level 54 from `levlspc2.dat`, not the tutorial, see "The tutorial level"); the same bit also skips the per-turn
tribe-loss check (`main_loop_inner` 0x4EC78B).

Fogged units cannot be clicked: hover is found only for drawn sprites (`draw_polygons` tests each drawn
sprite's screen box against the cursor) and things on unexplored cells are never drawn, so no click-select,
right-click query or unit-targeted spell reaches them; a click lands on the ground point, so area spells still hit
them (inferred). Drag-box and group-key selection only ever take the issuing tribe's own people and occupied
vehicles, with no fog or visibility test, so fogged or invisible enemies cannot be selected that way ("Cheat
flags"). Level 54 is a pseudo-level, not a map (see "Level
header tribes, level 54 and level names").

All readers were enumerated (every test of `level_flags` bit 0x4 and of the cell's bit 0x8): rendering, the
minimap, tooltips, the reveal callers, building placement and the player's tree scans. None is in spotting,
targeting, combat, spell casting or the AI.

**Revealing.** `reveal(mode, cell)` (0x450610) marks cells explored; a cell newly marked also registers any tree
or wood pile on it with the player's tribe (below). Its shapes are rings from `data/MWSEARCH.DAT` (loaded at start,
0x49A5F0, iterated by 0x49A2F0/0x49A3F0): ring r = every cell offset whose distance from the centre is in
`[r, r+1)` (ring 0 = 1 cell, 1 = 8, 2 = 16, 3 = 20, 4 = 24, 5 = 40, ...). "Disc r" = rings 0..r, the cells
closer than r + 1 to the centre. Offsets wrap around the map like everything else.
```text
mode 1  explore the whole map  - only on losing in a multiplayer game (game_flags_1 bit 0x8, "Reservoir"); mode 0 unused
mode 2  disc 5 around a cell: 109 cells, 11 cells across (radius about 5.9 cells)
mode 5  disc 14: 697 cells, 29 across, without the per-cell texture refresh (the caller redraws)
mode 3  one cell (mode 4: the same without texture refresh)
```
Callers (fog active only):
```text
player person, each time it enters a new cell (person physics 0x4E6D00):
  look at its own cell and the 4 next cells straight ahead along its heading (+0x5D), 1 cell apart;
  if any of those 5 is unexplored: reveal disc 5 around its own cell
player boat or balloon: same rule (0x4E7FB0, 0x4E89A0)
player Angel of Death: every turn its own cell is unexplored, disc 5 (0x4DDB30)
a person newly converted / hypnotised into the player's tribe: the same look-ahead rule, at once (0x4D7FD0, 0x50EB00)
level start, the player's reincarnation site: disc 14 (RC intro 0x41C140), and disc 7 when the site's ground is
  set up with its "reveal" argument (0x44FF80 from the intro, and from 0x41986F)
Armageddon: every cell within 0x1600 (11 cells) of the arena centre (0x477D50)
effect 81 "reveal fog area" (class 7 type 0x51, init 0x50A4B1 -> effect state 66, 0x50AE80): disc 5 around each
  cell of the 3x3 block centred on it (about a 7-cell radius), then deletes itself the same turn; with fog off it
  only deletes itself
scenery 14 (portal), when created: the same 3x3 block of discs (0x4A67D0, scenery-type flag +0x16 bit 0x2)
```
Every unit has the same sight: no per-type radius (a watchtower's `DT_RADIUS` is the sentry alarm's, "Watchtower
sentry scan and alarm", unrelated to fog). Standing still or sitting in a building reveals nothing more. Since the
trigger only looks under the unit and straight ahead, a unit walking parallel to the edge of explored land
(unexplored cells only to its side) reveals nothing until its path points into them.

**Totems and other level hooks.** No building or scenery type reveals by itself except the portal. The hooks are
level data, effect-81 things. Those no trigger points at are created at level load, so their areas start
explored (level 9 has 20, level 18 has 16). Those a trigger points at are created when it fires, so praying at a
stone head (scenery 9, the totem) can uncover distant areas [files]: level 9 trigger 216, on the head at cell
(60, 68), followers praying 180 turns, reveals 4 areas; level 9 trigger 224, walk-in by 6 people at (123, 75),
reveals one; level 18 trigger 490 (type 2) reveals one. Other levels hold effect-81 things too, inert there.

**Drawing** (the viewer's screen only; the simulation is identical):
```text
terrain: each cell corner gets brightness factor 32 if its cell is explored, 0 if not, interpolated across the
  cell (landscape_texture_32/16 0x4BF860/0x4C0380) -> unexplored land is black, with a one-cell soft edge
objects: draw_units' per-cell object walk (0x46D0F0) skips unexplored cells: people, buildings, trees, effects
  and shots standing or flying over them are not drawn, whoever owns them
minimap / globe: unexplored cells in a flat dark colour, no unit dots on them (0x4207B2, 0x41D8BA, 0x4203D3)
animated sea polygons are not drawn while fog is active (draw_polygons 0x467899)
sky dims with the dark: each frame draw_units counts the explored cells it walks (0x87CA50, reset 0x46E12E);
  0x4A2EE5 then sets k = 16 if that count is over 50, else count * 16 / 50 (integer), and when k changes
  rescales the 16 sky colours (palette 112-127, saved at level start by 0x4A2920) to colour * k / 16 ->
  looking at mostly unexplored land darkens the sky, down to black with no explored cell in view
mouse-over an unexplored cell: lang00 0x349 (841) (0x4F1160)
an enemy unit's icon/health bar: hidden on unexplored cells (can_show_unit_icon 0x4F1280)
```
So an enemy firewarrior in the dark shooting at the player's people in the light is not drawn, and its fireball
appears as soon as it flies over an explored cell: the shroud hides objects by the cell under them, not by
owner. Nothing in spotting, targeting or combat reads the fog bit (no reader in the combat code): both sides
spot, auto-attack and shoot across it as without fog (not checked live for the player's own units attacking into
the dark).

**Gameplay effects** (the only ones found):
```text
building placement: an unexplored footprint cell is invalid for a human tribe (tribe +0xC1F != 1): reason bit
  0x40000000 in tribe +0x93D -> lang00 0x24E (590) (0x44EE50, message lookup 0x49A070)
trees: wood is found through "wood-search zones" (up to 120 records of 24 bytes at 0x93A7A0, created by
  0x4935C0 around a building or worker that needs wood - hut growth 0x4050C0, the fetch-wood work 0x496750 -
  each holding a linked list of the trees within its radius). For a zone of the player's tribe, the scans that
  fill it (0x493F10, 0x493FA0, 0x494360, 0x494490, 0x494D10, 0x495390) skip unexplored cells, and a tree or wood
  pile (scenery 1-6 and 11, scenery-type flag +0x14 bit 0x4) is added to those zones when its cell becomes
  explored (0x494F50): the player's braves do not go for wood they have not discovered; the AI's do
```
A multiplayer game (game_flags_1 bit 0x8, not a cheat flag: "Reservoir") bypasses the tree filter.

## Level header tribes, level 54 and level names [exe]
Traced 2026-12-08.

**Header byte 88 (number of tribes).** `N` makes tribes 0..N-1 active, from blue with no gaps; the local player's
tribe becomes human, the others computer. Only `N - 1` opponent scripts are loaded (`cpscr` number from header
bytes 89.., for tribes 1..N-1), every thing owned by a tribe >= N is left out at load (neutral kept), and the win
check loops over opponents 1..N-1. Level 1 (N = 2): yellow is not in play and its script is never loaded.

**Level 54, the special level.** It is not a map: when the player leaves a finished level (the status screen's
key, or Space in the tutorial), a single-player game queues "load level 54" (tribe_cmd 0x4A), which loads no
header and goes straight back to the star map. While it is current, fog is off, no tribe is processed, the
tribe-loss check is skipped and the side panel has no width. No planet leads to it and no `levl2054` exists. So
"fog off on level 99/54" never applies to a playable map: nothing to implement.

**Level names.** No base + level formula: a switch maps the level id to a language text, shown as
`"%02d : %s"` for the campaign and `"%s"` for multiplayer maps:

| Level | Text | Level | Text | Level | Text |
|---|---|---|---|---|---|
| 1 | 610 | 10 | 678 | 19 | 700 |
| 2 | 640 | 11 | 683 | 20 | 706 |
| 3 | 647 | 12 | 685 | 21 | 708 |
| 4 | 653 | 13 | 687 | 22 | 712 |
| 5 | 660 | 14 | 689 | 23 | 714 |
| 6 | 663 | 15 | 691 | 24 | 716 |
| 7 | 667 | 16 | 693 | 25 | 718 |
| 8 | 671 | 17 | 696 | | |
| 9 | 674 | 18 | 698 | | |

Multiplayer maps: 80 -> 720, 82 -> 721, 83 -> 722, 84 -> 723, 94 -> 724, 100 -> 725, 109 -> 726, 110 -> 728,
111 -> 727, 112 -> 729, 120 -> 730, 127 -> 732, 128 -> 733, 131 -> 731, 133 -> 734. Ids 28-30 -> 1240-1242,
134 -> 1243. Any other id: a name buffer when one exists (not traced), else blank. The texts between two level
names are that level's briefing and hints. The level header holds only "Level N", not the name.

**Shaman omnipresence (header byte 98 bit 0x2, level 25 only).** It sets level flag 0x8000 ("Human Shaman
Omnipresence" in the cheat menu too), which gives every human tribe the "no shaman" mode (`+0x93D` bit 0x80000):
her site is built, then she is removed. Its effects: the cast gate always passes; a cast with no shaman starts at
once (sub-state 0, not 4) and its shout plays as a 2D sound; spell processing continues without a shaman; the
target check accepts any point with no range (but with a living shaman, her range still applies); Land Bridge is
valid on any cell whose terrain class lacks bit 0x2, with no advisor refusals. Nothing else reads it. Not traced:
where a shaman-less spell starts from.

## Low-quality sound bank codec [exe, measured]
`soundd2low.SDT` (loaded instead of `Soundd2.sdt` when the "high quality sound" option, `0x895DA8` bit
`0x4000000`, is off) stores most entries with SDT flag `0x10`. That is EA MicroTalk; the format and its
differences from the public reference decoder ([daddesio/utkencode](https://github.com/daddesio/utkencode),
public domain) are in sound.md "Low bank codec: EA MicroTalk". The exe side:

```text
bank source factory (0x570590), per entry, on the SDT flags byte (+0x1B):
  0x80 -> placeholder source        0x20 -> MPEG source (music)
  0x10 -> MicroTalk source: in memory 0x577960 (vtable 0x5949A0), streamed 0x577C30 (0x2000-byte chunks, 0x578C00)
  else -> plain PCM, WAVEFORMATEX built from the header (0x571150: channels 1 + bit 0, rate +0x18, bits +0x1A)
MicroTalk source:
  open (0x578B10): load the first byte into the LSB-first bit reader;
                   if SDT flag 0x04 is clear: stereo = read 1 bit          <- Populous extension
                   standard header (reduced bandwidth, multipulse threshold, gain table)
                   both channel states get the same header values (0x578AB0)
  pull (0x577B20): every 432 samples per channel, decode one frame per channel (0x5798E0):
                   left frame (state +0x14), then right frame (state +0xD48) from the same bit reader
                   output float -> clamped int16 (0x577AF0), channels interleaved
  end: when the reader passes the end of the entry data (0x577BF0)
```

Tables and constants are the reference decoder's, compared byte for byte: reflection coefficients `0x5EB5E8`
(64 floats), excitation codebooks `0x5EB6E8` (2 x 256 bytes), pulse commands `0x5EB8E8` (29 x 12 bytes), decoder
constants `0x594D20`-`0x594D3C` (8.0, 0.001, 1.04, 0.25, 1/15, interpolation taps 0.018033 / 0.597386 /
0.114592). [measured]: all 414 non-empty `0x10` entries decode with the reference decoder plus the two
differences above; same-recording pairs correlate 0.95-0.99 with `Soundd2` (downsampled), durations match
(median ratio 1.01, frame padding).

The same exe also contains EA-XA ADPCM (`0x57A2D0` -> `0x57D870` mono / `0x57D9F0` stereo), used only by the
`FMV\*.tgq` movies, not by any sound bank.

## Front-end menus [exe, measured]
The original's menus (main menu, options, load/save, the in-level pause menu, the star-map menu, multiplayer) are
one data-driven page system. Two halves below: the navigation logic, which a reimplementation needs whatever it
looks like, and the original's look, which only matters for an "original look" mode. Addresses, record layouts
and the full item list: `pop3-rev/docs/frontend-navigation.md` and `frontend-rendering.md`; live check on the
French install (page ids read from memory on each screen, highlight, shadow and cursor captured).

### Navigation logic
**Pages and widgets.** 22 static pages. A page is a list of widgets plus a "back" action (run by Esc and by the
page's Back button), a remembered keyboard focus and a list-box focus. Widgets are of 13 kinds: page hooks
(on-enter, per-frame layout), static label, computed text, go-to-page button, action button, list box,
multi-column table, value selector (screen resolution, device), text box, cycle (a list of values), toggle
(off/on), number spinner, slider (0..1). A widget is placed by fractions of the screen (x from an anchor: left,
centre or right; y of 480 lines) and carries a text number (`langNN.dat`), a size (small or large font) and its
callbacks. Hidden widgets are skipped by drawing, clicks and focus. Settings apply at once: each control's getter
runs on page entry, its setter on every change; there is no OK/Cancel on the options page.

**The tree** (text numbers in the analysis docs; English names):
```text
start-up: splash page (5 s, or any key/click skips) -> main menu
main menu (rows from y 140, every 30 lines):
  New Game        first run (tutorial never offered): "play the Tutorial?" Yes = Tutorial, No = campaign;
                  otherwise: intro movie (per language) -> star map (solar system)
  Tutorial        loads and plays the tutorial level
  Load Game       -> load page
  Multiplayer     -> choose service -> sessions / address book / IP / modem / serial pages -> lobby
  Options         -> options page
  Rolling Demo    plays a recorded game (attract mode)
  Credits         the credits roll (a separate screen, not a page)
  Coming Soon     plays the trailer movie
  Quit            -> "Quit?" Yes / No
  (bottom left: the version string)
options: tabs Game / Sound / Graphics along the bottom, "Direct3D Options" above them on the Graphics tab only
  Game:      Tooltips (Expanded / Scrolling), Rotation (Cursor / Control Cursor), Flip Rotation, Stay Selected,
             Autocast Spell
  Sound:     Sound on/off + volume slider, Music on/off + volume slider, Sound quality (High/Low)
  Graphics:  Screen Resolution, Sky, Footsteps, Landscape Detail, Quick Defaults (Low/Medium/High),
             + Gamma Correction slider when the device supports it
  Direct3D:  Device Selection, Filtering (Off / Bilinear)
  the active tab's button is replaced by a same-text label; visible controls are re-stacked from y 140, every
  30 lines; never shown in this build: Turns Per Second (5..20, the game's turns_per_sec), Reduce Screen,
  Colour Palette, Sky Detail, Anti-Aliasing
load page: the save list (click selects, double-click loads), Load, Back
save page: the slot list; picking one edits its name (31 characters), Enter saves; OK, Cancel, Back
in-level pause menu (Esc in a level; an overlay, the level is paused in single-player):
  Continue Game, Load Game, Save Game, Options, Restart Level (confirm), Quit Level (confirm), Quit Game
  (confirm); Load, Save, Restart and Quit Level only on campaign levels 1-25 and 28-30 in single-player,
  otherwise only Continue, Options, Quit Game (the tutorial gets the short menu); Esc = Continue
star-map menu (Esc on the solar system): Continue Game, Load Game, Save Game, Quit Game
```
Back actions: most pages go back to the main menu, or to the pause menu / star-map menu when one of those opened
them. Esc on the main menu has no visible effect on a fresh start (live).

**Input.**
```text
keyboard (any time, mouse mode off):
  Up / Down    previous / next focusable widget, wrapping (focusable: buttons, selectors, text boxes, spinners,
               sliders, and cycles/toggles unless disabled; never labels or lists)
  Tab          cycles the focus through the page's list boxes (first, second, ..., none); while a list has it,
               Up / Down move its selection (wrapping, scrolling to keep it visible)
  Enter        activate; Left / Right = step back / forward (cycle, selector, spinner; slider -/+ 1/16)
  Esc          the page's back action (first ends a text edit if one is open)
mouse (only in "mouse mode", entered by any mouse movement, left by any navigation key):
  left click on a hovered widget = activate, right click = step back (a cycle goes backwards)
  list: click a row = select it, double-click = its action (e.g. load); arrows scroll one row
  slider: drag the knob (value = (mouse x - track x - knob/2) / (track - knob)), click the track = 1/16 step
hover never moves the keyboard focus; the highlight follows whichever mode is active
activation by kind: go-to-page switches page; action runs; cycle +1 (Enter, Right, left click) or -1 (Left,
  right click), wrapping; toggle flips on any of them; spinner +/-1 between its min and max, wrapping
attract mode: 3 minutes without mouse input on the main menu or the Quit page starts the Rolling Demo
```
A page keeps its focused item between visits. No sound is played by any of this (only the multiplayer lobby's
"player joined" sound exists in the front end).

### Original look (rendering, specific to the original)
- **Screen**: 640x480, 8-bit palette. Per frame, back to front: the static background image, list and edit boxes
  and slider tracks, the text shadows, the logo's shadow, the cursor glow, the texts, the logo (centred at x, its
  centre at y 60). No animation of the background, no transition between pages (live: the new page is there 250
  ms after the click).
- **Background sets** (`data/fenew`): an image, a palette, a 64-level brightness table (row 32 = unchanged, 0 about
  38 %, 63 about 228 %) and a 50 % blend table. Set 1 for the start-up splash, set 0 for the menus.
- **Fonts**: one sprite file per state and size (33 and 20 lines; WE/EE/RU code pages, system bitmap fonts for
  Chinese/Japanese): idle text dark olive, **highlighted** near white fading to pale khaki, plain labels
  orange-gold, titles flat gold, plus a blurred shadow set; a small 15-line one-colour font for small print. Glyph
  = character - 0x20, no spacing between glyphs. Cycles and toggles read "Label : <Value>" as one text; toggles
  show Yes/No, On/Off or High/Low.
- **Highlight**: the hovered item (mouse mode) or the focused item (keyboard mode) is drawn in the highlighted
  font; nothing else changes (no glow, no pulse). The active options tab is a gold label.
- **Shadows lit by the cursor**: every glyph's shadow is drawn darkening the background at the glyph position
  pushed away from a light point by 1/32 of the distance, per axis:
  `shadow = glyph - ((light - glyph_centre) >> 5)`. The light is the mouse (mouse mode) or the focused item's
  centre (keyboard mode). Live: cursor far left, shadows +7..+10 px; far right, -8..-11 px; 372 px above, +11 px
  down. The hovered item shows no shadow only because the cursor sits on it. The logo's shadow does the same.
- **Cursor**: a gold arrow (hardware pointer) plus a 128x128 spark glow drawn under the text, brightening the
  background, 8 frames of 100 ms; both hidden in keyboard mode. The pause and star-map menus use the game's cursor.
- **Boxes**: 16x16 tiles in a whole-tile 9-slice, see-through (50 % blend). Slider: a 308x19 see-through track and
  a 23x22 knob (highlighted when hovered or focused, 1 px down-right while dragged); in-game sliders opaque.
- **In the pause and star-map menus** the same pages are drawn over the 3D view; their text brightness pulses.
- **Music**: the menu drone (sound.md "Music"); stopped by the movies.

## Encyclopaedia [exe]
The in-level help window (the book button at the bottom of the side panel, F1, and the panel's "?" mode): a small
hypertext browser over the paused level. Details and addresses: `pop3-rev/docs/encyclopedia.md`; the layout
was checked against one screenshot (topic 5), the pause live by the player (single-player only).

### Logic
**Topics are language texts**: topic N is text 983 + N, N = 0..87. Markup inside the texts:
```text
<t>title</t>   <r> line break   <b>emphasis</b>   <a N>link to topic N</a>   <i N> inline picture N (21 icons:
wood, occupants, a 12-step rating bar...)
```
(The Command List text ends with `<a/>` instead of `</a>` in every language: a link that runs to the text's end.)

**Topics**: 0 Main Menu (links to 63 Control Panel, 2 World, 12 Buildings, 22 Spells, 39 Followers, 46
Commands); 1 the welcome page; 2-11 the world (trees, water, reincarnation site, stone head, vault, totem,
wildmen, boats, balloons); 12-21 buildings; 22-38 and 59-62 spells; 39-45 followers; 46-58 commands; 63-73 the
control panel and its parts; 74 the "not discovered yet" page; 75-76 mana and the charge rate; 77-87 the Forge
World panel.

**Discovery gating** (per topic): spells need the spell available to the local player; buildings, the trained
followers, boats/balloons and the vehicle/sabotage commands need the matching building type to be buildable by the
local tribe (warrior page: the warrior hut, sabotage: the spy hut, enter boat: the boat house); the rest is always
open. A locked link is drawn in its own colour and still clickable, but opens topic 74 instead.

**Opening** (toggle; refused while the pause menu is open):
```text
topic = the panel widget under the pointer -> its help page (1046-1056)
     else the thing under the pointer: person -> its type's page, building -> its type's page (building types
          without one fall back to the Hut), boat / balloon, tree -> Trees, obelisk / stone head / totem
     else the cell under the pointer: the reincarnation site's area -> its page, water -> Water
     else the last topic viewed (a new game starts at topic 1)
single-player: the game pauses while it is open (player-confirmed live; not in multiplayer)
```
**Navigation**: a click on a link (the right box first, then the menu box) pushes the current topic on the
history and shows the new one, scrolled to the top. Buttons: Back, Forward, Home (topic 1, not the menu), Close.
History: 64 topics, browser-like (a new link drops the forward part; full, it drops the oldest). Scroll bar:
arrows move 7 px, the thumb drags; thumb length = track x box height / text height. Sound 0x6A on every topic
change.

### Original look (specific to the original)
- **Window**: the screen right of the side panel minus a margin of 1/14 of that width (1/28 when it is 400 px or
  less) on every side, snapped to whole frame tiles, split in half both ways: top-left the main menu (topic 0,
  never scrolls), bottom-left a picture, right (full height) the topic with its scroll bar. Frames: the in-game
  info-window frame, tiled and see-through over the 3D view. The 4 buttons in a column between the boxes.
- **Text**: the in-game body font; hovered links in another font; titles large gold capitals; colours: body pale
  yellow, links green, emphasis yellow, locked links their own colour (four UI palette entries).
- **Picture by topic**: followers: the animated person in the player's colour; buildings, boats, balloons,
  scenery: the 3D model turning one revolution per 64 counts of a game counter (not identified; 5.3 s if it
  counts turns); Trees: one of 6 tree models at random per visit;
  the reincarnation site: its ring of 8 stones; spells and Forge World tools: the spell's panel icon; commands,
  panel topics and menus: nothing.

## Campaign progress and the settings file [exe, checked on saves]
Two kinds of file in `SAVE/`. `CONFIG00.DAT` holds only the options; the campaign's progress (which levels are
won, which one is current) is in the campaign header `SAVGAM00.HDR`. Read from the code, then checked against
nine real headers of a French install (a fresh new game, one with 4 levels won, several with 24 won).

### The settings file (`CONFIG00.DAT`, 177 bytes)
A fixed list of 59 settings, stored back to back in list order with no key or header: each is a 1-, 2- or
4-byte little-endian value (59 values, 177 bytes). A setting that is one bit of a flags word stores the whole
4-byte word; loading keeps only that bit. What it holds: screen resolution index (byte 0), draw mode, camera
zoom preset, mouse-drag sensitivity, sound and music on/off and volumes (defaults 127 and 55), sound quality,
language and font, sunlight values, camera defaults, and the options-page toggles. No level and no campaign field.
```text
start-up: read CONFIG00.VER (68 bytes); only if its first two dwords are 68 and 48 (size, version)
          read CONFIG00.DAT in list order; a short read stops there (the rest keeps its defaults)
          skipped entirely under a start-up flag (probably the -NOCONFIG switch, unverified)
write (callers not traced): both files again, only if a setting differs from its value at load
          (or a force flag is set)
```

### The campaign header (`SAVGAMnn.HDR`, 5016 bytes)
Slot 0 (`SAVGAM00.HDR`) is the running campaign. Slots 1 and up are the named saves: a header plus the level
snapshot `SAVGAMnn.Lxx` (xx = 0-based level).
```text
offset  size      content
0       88        campaign data: 2 dwords copied from the level's start data (role not traced), the save's
                  name as a string at 56
88      30 x 164  one record per level slot (campaign level N = slot N-1)
  +0    8         not decoded
  +8    word      flags: 0x1 WON, 0x2 SAVED (a save was made during the level), 0x4 REACHED, 0x8 set by an
                  in-level event (not traced), 0x200 / 0x400 / 0xE00 not decoded
  +12   3 x 48    per-opponent results (not decoded)
  +156  4         not decoded
  +160  4         one more result value (not decoded)
5008    4         "advisor message already shown" bits (the one-shot hints, see "Notifications")
5012    1         argument of the campaign reset (role not traced)
5013    1         0x6B (constant)
5014    1         current level slot (0-based)
```
Rules:
```text
New Game:            header cleared; record[0].flags |= REACHED; current = 0; written to slot 0
level won:           record[current].flags |= WON, plus the level's results; reaches slot 0 on its next write
                     (at the latest when the next level starts)
save in a level:     record[current].flags |= SAVED | REACHED (WON kept); header + level written to slot n
load a save:         slot n's header read into the campaign header and written over slot 0 at once
start a level:       current = that level's slot; header written to slot 0
star map level strip: level i shown and clickable when record[i].flags has WON or REACHED; its icon is the
                     planet's kind (3 kinds) + 1 when won
```
Checked: a fresh new game has level 1 = 0x4 and nothing else; the "4 won" save has levels 1-4 = 0x209 and
level 5 = 0x6 (reached, saved, not won); the "24 won" saves have WON on levels 1-24 and level 25 = 0x4.
Consequence: **loading any save replaces the campaign progress with that save's** (the header goes to slot 0
on load), so progress follows a loaded save, not the player. To unlock up to level N by editing the file: WON on
slots 0..N-2, REACHED on slot N-1 (from the code, not tried live).

### The tutorial level [exe]
There is **one tutorial, `levels/levl2079`** (level 79; its script is `cpscr057`, red's script number in the header, no `cpscr079` exists), not a series: no other level number is
started as a tutorial and nothing chains it to a next level. Level N's files are `levl2` + N on 3 digits.
```text
Tutorial (main menu) or Yes on the first-run "play the Tutorial?" prompt:
  set the "tutorial already offered" option bit (a CONFIG00 setting, so the prompt never comes back)
  set tutorial mode; level = 79; campaign slot = 0; no campaign record is read (results from the level itself)
  load and play it (mode 2), opening in the planet view (below)
pause menu in the tutorial: the short one (Continue, Options, Quit Game); Restart Level replays it the same way
```
- **It opens in the planet view.** The last step of the setup switches to it the instant way (as Shift or Ctrl +
  Enter, see "Minimap and planet view"): no zoom-out animation, music and sounds stopped, yaw 0, the globe
  centred on the starting camera focus. No other level starts there, and no script command does it: the tutorial
  script only reads it (`IS_PLAYER_IN_WORLD_VIEW`). Its first messages fit: narrative 17 (text 525), then 8 turns
  later information 137 (text 1218, about the planet view and how to zoom in from it). Its next step waits for the player to leave: an every-64-turns check sets a variable
  to whether the view is the planet view, and only once it reads "not" does information 135 (scrolling and
  rotating, text 1216) come, and every later step of that chain (the first tutorial flyby, the shaman selection
  message 61, the obelisk message 150) also waits while the player is back in the planet view. Restart Level
  goes through the same setup, so it opens in the planet view again.
- Tutorial mode is a game-wide flag read in 23 places (no movement-speed or sunlight reader exists; earlier
  text said about 30 and listed both). All are listed in "Campaign progress and the tutorial flag".
- `levels/levlspc2.dat` (924 bytes, loaded at start-up) holds the campaign table: 30 entries of 24 bytes whose
  first byte is the level number of slot i (levels 1-30 in this install), and one more "special" level number,
  54, played under the internal slot 99 (its own `cpscr099`/`cpatr099`, no `levl2054` in this install). It is
  not the tutorial.
- The script ends the tutorial with a win (ai-scripts.md). Space then goes straight back to the main menu (front
  end page 0) without writing the campaign slot ("Campaign progress and the tutorial flag").

### Campaign progress and the tutorial flag [exe]
Traced 2026-12-08.
```text
win: record[level - 1] |= WON
leaving a finished level (Space -> status screen -> "load level 54"; Quit Level marks it lost): L = the level
    won: 1-15: first level in L+1..16 not WON -> REACHED; if that is 16, 16-19 all REACHED; none free: as 16
    16-19: REACHED on 16, 17, ... up to and including the first not WON; all 4 WON: as 20
    20-21: first not WON of 20/21 (20 needs 16 and 17 WON, 21 needs 18 and 19, else as 16); both WON: as 22
    22-24: first not WON in L..25 -> REACHED (none: 25); 24 also plays the outro video
    25: credits
  lost or quit: the "mask" video (unless Quit Level), then the first not WON in 1..25 -> REACHED
  always: 16 and 17 WON -> 20 REACHED; 18 and 19 WON -> 21 REACHED; star-map cursor there; star map
```
- REACHED reaches the save file at the next slot-0 write, when the next level starts.
- Record flag 0x8: set when one of the player's people takes a fight order (melee ring, attack, auto-attack,
  kind 25): "the player fought this level".
- Record flags 0x200/0x400/0x800: the level's three bonus objectives (from the `levlspc2.dat` entry), tested every
  16 turns; a met one sets its bit and grants its reward (a spell, a building or a value).
- The 88-byte header is the player's 56-byte ability block plus the save name; in single player the level header's
  own block overwrites it at load (inferred from call order).
- Saves: F8 / Shift+F8 quick-load slots 9 / 10, F9 and Shift+F9 both quick-save slot 9; blocked in the tutorial.
- `COUNT_BLUE_SHAPES`: the number of tribe 0's building plans whose building does not exist yet (any type, any
  stage).

Tutorial flag readers (23):

| System | Effect in the tutorial |
|---|---|
| build list | the guard post cannot be built |
| mana distribution | no message 605 |
| level setup | preachers scan for targets every turn instead of every 2nd |
| tab buttons | not forced enabled, so the script can grey them |
| keyboard, message box open | Space does not skip the flyby |
| Shift + `-`/`+` | game speed change blocked |
| F8, Shift+F8, F9, Shift+F9 | quick load/save blocked (unless a debug bit) |
| S | status screen blocked |
| Space at the end | no status screen: straight to leaving the level |
| every frame | four in-game window items hidden; red's mana held at 1 000 000 |
| person init | the player's people get doubled life |
| preachee timer | armed at the full `PREACHEE_CONV_FREQ` (not halved) |
| conversion roll | always succeeds |
| stranded | no stranded damage |
| idle helper | a computer tribe's new convert does not walk home |
| wildman respawn check | always false |
| side panel | two display flags off (not identified) |
| simple blast | radius 512, 2 cells, vertical 30, lethal hit |

The tutorial setup also hides Quit Level. A save of the tutorial restores the flag only when its level reads 54
(a leftover id). After a tutorial win, Space goes to the main menu with no slot write.

## Impact on our specs
- spells.md "Lightning" / `game_core` `EffectKind::Lightning` ("Lightning, from cast to corpse"): ours kills the
  target cell's people outright on the effect's first turn. The original sets life 0 and person state 44, the
  companion simple blast (radius 5 cells, push 140, up 98, 3 turns) throws the bodies, and they die 17 turns
  later (state 3) wherever they are, a body still in the air included; state 44 skips the life step, so no
  drowning on a sea landing. Draw: one turn carbonized (VSTART 97), then tumbling (VSTART 19) with a smoke puff
  and a small flame left each turn. Kill cell, fire and blast are at the target point even when the drawn bolt
  falls short. combat.md's "no healing after surviving a lightning hit" has no original counterpart: nobody
  survives state 44.
  The bodies (and the living within 5 cells, thrown as Blast's victims) go straight away from the target point
  and bounce off a building's side (the velocity component across the cell edge reversed, any height). The
  drawn bolt: 3 cells short of the target towards the caster, 1024 over the ground there, unless the cast was
  on a person; the strands slant from it down to the target.
- buildings.md "Blueprint" ("A site needs at least one assigned brave ... none: it just waits"): in the original
  an idle brave (person state 19 for 256 turns, then every 128) joins the first plan of its tribe within 16
  cells (computer: 48) that has fewer workers than its type's maximum and is not yet built; housed people never
  do. In our ticks: 256 / 128 turns = 256 / 128 ticks. Also measured: levelling one jump
  per ~25 turns per brave sets a footprint cell straight to the target height; a delivered load goes straight
  into the stock (stage per the formula); the builders leave 79 turns after completion.
- terrain-textures.md / `terrain_texture::looks_like_sea` (`VISUAL_SEA_HEIGHT` 4) and `game_core::unit::is_sea`
  ("Sea, shore and land"): the original has no height threshold. A point is sea when it and its 8 neighbours are
  all at 0, the cell shape comes from its 4 corners' sea bits, and both the water drawing and the simulation
  (walking, drowning) use that same shape; a shore cell is land only in a 128-unit band along its land corners.
  Ours: a cell is sea when its 4 corners are exactly 0, and the client widens it to 4. Drop `VISUAL_SEA_HEIGHT`
  for the 3 × 3 rule, draw sea points at the ripple height, and make the boat hut pull its footprint's water part
  to 0 whatever its current height (`foundation::pull_target` only pulls cells that are already water), which is
  what turns level 19's height-1 inlet into sea in the original. Also: a height-0 point whose 4 cells are all
  land is raised to 1.
- units.md "Worshipping the shaman" / `units/worship.rs`: ours makes every idle follower within 3 cells per axis
  of an idle or walking shaman pray at once. The original ("Worshipping the shaman"): recruited from the 3 x 3
  cells around her own cell, whatever her state (casting and praying included), at most one per 8 turns at her
  phase (all at once only at her reincarnation site), only people standing still; kept while she stays within
  4.6 cells per axis (checked every 32 turns, facing her every 4); the arms cycle once then hold 4-11 turns.
- spells.md "Flatten" (`game_core::flatten`): the curve matches ours (`h += (T - h) / turns_left`, truncated, 15
  turns, exact on the last). Three differences ("Flatten (effect state 31)"): the target height is the ground
  interpolated at the exact cast point (ours: the nearest height point's own height); the 45 points are taken
  around the cast point's cell corner rounded down (ours: around the nearest height point); and a radius from the
  exact point, 380 units then about +341 per turn, decides when each point starts (ours: all at once), so the
  outer ring starts on turns 3-7 and catches up with larger steps. Heights are clamped to 0..1024.
- architecture.md "The tick" (`GameMap::tick`): the original's order is now known ("Order of work inside a
  turn"). It does not group by kind: one pass runs people, buildings, effects and shots interleaved in creation
  order, so our per-kind steps 1-3 and 6 are an approximation we keep. What does differ: the computer tribes'
  scripts run before any unit, not after buildings (our step 4); fights and challenges run before the units
  (ours: step 5, matches); income and spell charging come last, after the terrain recompute (ours: step 7,
  matches); a player command is applied at the start of a later turn, never mid-turn.
- combat.md / `kind_stats.rs`, units.md: every person's maximum and starting life should be rolled once at birth
  in [3/4, 1) of the kind's life with the game generator (ours: the full value for everyone), and a wildman's life
  is 32, not ours 1000 (a guess). Stranded (`unit::STRANDED_DAMAGE` 20 every `STRANDED_HURT_EVERY` 4 turns from
  the first turn): a grace of 408 turns (human tribe) or 992 (computer), 40 for wildmen, restarted on each entry,
  then 56 every 8 turns at the unit's phase; healing goes on while stranded (ours: none), and the shaman can be
  stranded too (ours: she stays Idle). "Starting and maximum life", "Stranded".
- spells.md / `game_core::spell`: Whirlwind is not implemented (`SpellKind::Whirlwind` casts nothing); its
  implementable spec is now spells.md "Whirlwind (to implement)". The original's rules ("Whirlwind mechanics"): 224
  turns (our ticks are turns), 120 units per turn, the 100-turn homing then drifting steer, the bottom-segment cell
  scan, the spiral and throw, wood piles and branches carried. Its look: 16 segments of hfx 1136-1151 widest at the
  top, re-jittered every turn, a colour climbing one segment per turn, dust puffs (hfx 1152-1159, 8 turns), the
  lift-off at the end. Two values were measured live: segments drawn at the sprite's own height, no visible colour
  change over sea in this build.
- sprites.md: "1136-1151 the whirlwind's base" is the whirlwind's whole funnel (16 segments, one frame each);
  1152-1159 is its dust; 1584-1592 the torn-off branch.
- sound.md: the `0x10` flag was "unknown codec"; it is EA MicroTalk ("Low-quality sound bank codec"), decodable
  with the public utkencode decoder plus the leading mono/stereo bit and per-frame stereo alternation.
  `pop3_format::sound` still leaves those entries undecoded, which stays fine while only `Soundd2` is played.
- `hud/mana.rs`'s strip (`mana_view`, `pool.bank` against `MAX_MANA`) does not match "The mana bar (HUD)": the
  original's bar is full whenever nothing is charging regardless of `bank`, and otherwise shows `last_income`
  against an advisor pacing estimate for the charging spell, not `bank`'s own share of `MAX_MANA`. It is also a
  plain single-colour fill with no fill/track two-tone and no flash.
- huts-and-training.md rule 7 (`MANA_F[kind]` × `HOUSED`/`WORKING`/`TRAINING` %, × `HUT_LEVEL`) is not what the
  income routine does: it uses the busy/idle constants above. The `MANA_F_<PERSON>` and activity % values are read
  somewhere else, not found yet. Brave 15 and specialists 4 happen to equal the busy and idle defaults.
- spells.md "Charges": the charge count is read from `SP_1_OFF_MAX`, so `SpellKind::max_charges()` should read it
  rather than derive it from the cost.
- TODO "Mana", "split between spells and training": training buildings take their part of each income first (up to
  half, `cost / 32` per building and pass), then the spells; training never takes from the bank. A cancelled
  training gives its store back at 100 per turn.
- huts-and-training.md rule 5 ("transformed into the hut's kind, same unit", hut meaning the training building):
  the original deletes the occupant and allocates a new person (new id, full life), carrying only queued orders and
  the ghost flag.
- huts-and-training.md rules 2-3 (unlimited queue, one at a time) [player] vs the exe ("The queue at the door"):
  the queue is unlimited, but the head goes in whenever fewer than 5 are inside and 16 turns have passed since
  the last admission (12 after someone came out), so up to 5 train together for `n × cost` and come out
  together; ours holds one (`BuildingKind::capacity`). The queue hugs the building at 4 spots per cell, moves up
  2 turns per rank, and people already of the output type let the others pass (every 16 turns). Ours has no
  queue yet.
- huts-and-training.md rule 4 (cost / duration per update, paused without mana): the original has no duration;
  the time is the cost filled at `cost / 32` per income (16 turns), 256-512 turns (21-43 s) at best. In our
  ticks (1 tick = 1 turn): a share every 16 ticks.
- combat.md "Sermon" / `game_core::sermon`: `CONV_CHECK` 500, `CONV_FIRST_CHECK` 250 and `CONV_CHANCE` 5 are the
  exe's pre-load defaults; the original plays with constant.dat's 200 (first check 100) and 3, all ± 1/16 - about
  4.5 times faster on average. Our tick is one turn, so the turn counts carry over unchanged. Tutorial (levels 79
  and 54): first check after the full 200 ± 12 and it always converts ("Preacher conversion", Numbers).
- huts-and-training.md "Original values": `CONV_TEMPLE`.. `CONV_SUPER` 4000 are not exe constant names (the exe
  has `CONV_TIME_*`, 32, no reader found), so they are not the training time.
- Training cost: `TRAIN_MANA[kind] × trained × BAND%[specialists of that kind]`, `HUMAN_` for controller type 2,
  `CP_` otherwise.
- The shaman kill reward and mana discoveries (kind 6) go through the delayed reservoir, with a 50-turn wait in
  multiplayer ("Reservoir"); nothing else does.
- Wood, mapped to ours: one load (100) is one piece, a tree's 400 is our size 4, a small hut's 300 is our
  `wood_cost` 3. Our model (one piece moved at the end of the chop) already matches the single transfer.
- units.md `Chopping`: the original is 20 turns per load, 1.67 s; our `CHOP_TICKS` is the same 20 ticks. Picking
  up from a pile is 3 turns (0.25 s); ours is instant on arrival.
- trees.md "Growth": the original regrows 2 wood per 16 turns, one piece in 800 turns (67 s); ours regrow one
  piece every 800 ticks, the same time, in one step.
- Spell durations in turns convert the same way, e.g. `SHIELD_COUNT_X8` 180 is 1440 turns, 120 s.
- spells.md Convert (`game_core::convert`), against "Convert wild": ours now follows it (life, first try on turn
  2, the square, coast wildmen stepping inland, the sparkle ring), except: no "give up and sulk" ending; a coast
  wildman walks to just inside the nearest land cell within 2 cells rather than turning away from the coast in
  4-turn steps; no conversion flash, and the brave keeps the wildman's id.
- Specialists cannot carry wood with the file's values, as in our braves-only rule.
- huts-and-training.md rule 5 (breeding): our `occupants + 1` per update against `2 × SPROG_TIME × band` gives the
  same time as the original if one update is one turn (original: `2 × (inside + 1)` every 4 turns against
  `SPROG_TIME × band`). The differences:
  - the band comes from the weighted head count in steps of 10 people (out of 200), not from the population as a
    % of the cap;
  - at the cap the original resets `breed` to 0, where ours keeps it full and releases a brave as soon as there is
    room;
  - a new hut starts at `target - 54`, nearly full, which is close to our "full".
  - **the cap itself is missing our flat per-tribe base of 6** (`headcount::Housing::room`, `game-core/src/headcount.rs`,
    today `huts.iter().zip(SUPPLY).map(...).sum().min(MAX_POPULATION)` only): the original's `can_breed` cap is
    `min(200, 6 + sum(hut supply))`, ours is `min(200, sum(hut supply))`. With no huts at all the original still
    lets a tribe breed (nowhere to put them, but `can_breed` doesn't check that); with two small huts ours caps at
    6 where the original caps at 12. This under-caps every tribe by exactly 6 and is the mechanism behind the
    level 1 observation that population keeps climbing (6 to 8, and on toward 12) past what "two houses of
    capacity 6" would suggest. `ai.rs`'s build-another-hut decision also reads `housing.room()`, so it inherits
    the same 6-person undercount. Preacher conversion and the Convert spell are a separate exe mechanism (a flat
    `population >= 200` check at tribe+0x89DAE5, not `can_breed`'s hut-based cap - see "Preacher conversion"),
    so `convert.rs`'s and `sermon.rs`'s own flat `MAX_POPULATION` (200) checks already match the original and do
    not need this fix.
- huts-and-training.md rule 6 (growing): the original only grows with people inside (`8 × inside` every 16 turns
  to 2400), not "even when the hut is empty". No population check was seen in the growth code, only a placement
  check. The new site starts with 100 wood (one piece), so 2 more pieces are brought, not 3 with 1 consumed.
  `GROW_STEP` / `GROW_BONUS` can be replaced by these values.
- worship.md "Shared: the prayer gauge":
  - one `PrayTime` unit is 4 turns (1/3 s), not one of our ticks (1/12 s), so our gauges fill 4× too fast;
    `PrayTime` × 4 ticks would match;
  - the original's speed is `C² / (C − n + 1)²`, much harsher than our `n² / C²`: on a totem of 8, 6 praying is
    11 % (ours 56 %) and 4 praying is 3 % (ours 25 %); `game_core::gauge::gain` can use it, still in integers;
  - the linear drain at the full-speed rate matches our guess;
  - the original has one gauge per trigger, driven by the tribe with the most prayers, where ours has one per
    tribe.
- worship.md "Pyramids of knowledge" (the icon at its top, client `vault_icon.rs`): the original draws the panel's
  glyph (hfx 1056-1083, table in "The reward icon over a vault"), not the cursor icons; a fixed billboard at the
  vault's slot-1 point, 1072 above its ground; an animated glow (hfx 1417-1432) 80 below it plus a ground light.
  It goes when the vault fires, not when the reward lands 82 turns (6.8 s) later; only permanent discoveries have
  one. Ours: 160 above the pyramid model's own top (its points reach 1746, so 1072 would be inside it), kept
  until the top starts closing (the player's choice), no ground light.
- objects.md "Records" / client `original_models::object_mesh` (model size, "Model size: the per-object scale"):
  ours draws every model at point / 512 cells and ignores the record's scale, so the original's buildings, huts,
  vehicles and prison are 1.25 × ours and its pyramid 1.17 × ours (1023 high, 4.0 cells, against our 3.41). The
  vault icon's 1072 is in terrain height units (4.19 cells), not model units: in the original it is just over the
  apex, not inside it.
- `hud/original_panel.rs` ("Side panel: layout, spell tiles, followers row, tooltips", resolution): ours places
  boxes the same way (100/640 of the width, x and y apart), but composes each frame at its 640x480 size and
  stretches the whole image, and stretches pictures to their box: the original keeps frame corners, edges and
  fill at native pixel size (only the spans grow) and scales pictures by width/640 on both axes, centred.
- ui-and-editor.md "Build tab" / `hud/build.rs` ("Build panel building buttons"): the pictures are right as they
  are (1028+k / 1046+k untinted, k in the cursor's order): the exe stores each button's sprite id itself, and those
  ids follow the cursor's order, so the temple button shows 1032 and the firewarrior one 1031. Do not "fix" k to
  the slot index. Left to match: ours is a 2 x 5 grid of 58-unit tiles with 44-unit pictures; the original's
  boxes are 46 x 52 at x 3 / 49, y 3 + 54 x row of the page (y 207 + 54 x row on screen), each picture at its
  own size (35-38 x 43-47) centred in the box; the box is the 794 frame (mid gold, raised), the 803 frame
  (lighter, raised) on hover, and while a mouse button is held on it the 812 frame (lighter, sunken) with the
  white picture (ours: the bright picture on hover already); the cell right of
  the camp fire has no box at all; a disabled button (unknown building, or one to discover) has no visible frame:
  an unknown one is bare parchment, a discoverable one the gold 1037+k and the "?" straight on the parchment
  (ours: an empty box for an unknown one; the "?" alone, by choice, for one to discover).
- objects.md "Records" / client `camera.rs` (one `DirectionalLight` plus `GlobalAmbientLight` 60) and
  `original_models` ("Object face shading"): the original lights each model face flat, with no ambient and no
  physical falloff: brightness `shade * 8 / 255` below shade 32 (a face turned from the sun: 28, 88 %), full
  texture colour at 32 and up plus an additive orange specular `(253, 185, 53) * (5*shade - 160) / 256` (36 for
  an up-facing roof: +(20, 14, 4); 42 facing the sun: +(49, 36, 10)), the shade being `ShadeStart + ShadeRange *
  max(0, n . (1,1,1)/√3)` with the level's own `ShadeStart`/`ShadeRange` (28/15), less `(depth + 3328) / 256`
  past 12.4 cells from the camera (13 at the focus: 47 % / 72 % / 91 % there). Ours shades with PBR, so the side
  away from the sun drops to nearly black at any distance. The normal is the face's own (flat) one, turned with the building
  in quarter turns; the sun does not follow the view. objects.md's face byte 0 "palette colour" is wrong: word 0 is
  the run-time normal code (every face's word 0 equals one of its four codes, untextured faces included), so
  `Face::colour` is meaningless; harmless, as untextured faces only exist in morph key frames, never drawn.
- buildings.md "Explosion (drawn)": ours lets every polygon lie where it lands and shrink away, gone after 3 s;
  the original's pieces (one per face, not per polygon pair) vanish on touching the ground with a dust puff and
  sound 0x13, or a splash in water. See "Flying faces (the partial explosion)".
- buildings.md "By stage" (client `construction.rs`): ours draws the model's edges as square beams plus the
  lowest `used / wood_cost` triangles by height. The original draws the same mesh with faces picked by the stage
  and each face's byte 59 (shown / shown as wood, tile 250), the stage from the 0-4 formula; a damaged building
  goes back to this drawing (ours: only through wood count, the same view). See "Drawing a building by stage".
- Discovery feedback (TODO "HUD sparkle/flash when a discovery is granted"): the original plays a cinematic
  for the player's own rewards, building and spell (details in "Discovery cinematic: the reward flies to the
  panel"); ours shows nothing. The reward itself is applied when the animation reaches the panel button, not at
  the grant.

- Reincarnation sites (game-client `sites.rs`, game-core `site.rs`): ours put 8 stones on a round ring of 1.3
  cells, not turned, and flatten radius 3 (blend 4). The original: the octagon above (3 cells, 2.8 on the
  diagonals), on cell centres, each stone turned to face the centre, object 30; the ground levelled to the site
  height over a 5-cell disc, in about 21 turns.
- Reincarnation site **construction**: ours places all 8 stones at once, instantly, with no rise and no
  stagger. The original's shaman walks to the site, settles 12 turns, flattens the ground (~21 turns), then
  fires the 8 pillars one per turn in slot order 7..0, each landing 1-3 turns after it's fired, every single
  stone also rising out of the ground on arrival, from 256 below to exactly ground level, +16 a turn for 16 turns
  (1.33 s; ours: `RISE_DEPTH` 1.2 cells, `RISE_SECS` 2 s, guessed) - see "Build/rebuild ritual" above. The same
  sequence runs again on a relocation (new shaman, new last-death anchor), not just a one-time level-load step.
- Wildmen at the site: ours now converts them during the levelling as its disc reaches their cell
  (`GameMap::convert_in_levelling`, see "Levelling"), any wildman inside the 5-cell disc; no conversion flash
  drawn, and the brave keeps the wildman's id. Sites built from the start (no ritual) still welcome the ring of
  cells around them at load (`ReincarnationSite::welcomes`).
- The levelling's sparkles: a spiral of 32 sparkles widening 160 a turn to 4 cells, each leaving 6-turn small
  sparkles (see "Levelling"); ours draws them (`levelling_ring.rs`) with our own star sprite, height and twinkle,
  and they go with the levelling (the original's last small sparkles live on up to 6 turns).
- The intro flyby can start before the build ends (level 7: flyby from turn 12, last stone up at 68), orbiting
  the site while it builds; ours locks input during the build (`sites::site_build_active`) and runs the flyby
  separately - check the two don't fight over the camera.
- Flyby keyframe times (game-client `flyby.rs`, ours: `start`/`duration` in turns, `now.turns_since`): the
  original reads them as tenths of a second (1.2 turns each, "Flyby timing"), so ours plays every flyby 17 %
  too fast. The original's own speed-up above 24 fps is a frame-rate artefact, not worth copying.
- spells.md, the original spells:
  - every spell flies from the shaman as a shot first (6 turns after the cast starts, 1000 or 1400 units per
    turn) and takes effect on arrival; burn, blast, lightning, whirlwind and insects can be deflected by a
    shielded enemy on the target cell;
  - range scales with the caster's altitude band `z >> 7` (128 height units per band, interpolated), which
    answers the "how heights map to the 8 bands" question of "Original balance";
  - `SPELL_<X>_OPT_S` is not a recharge time: no per-spell cooldown exists, only a 1 s cooldown after any
    human cast;
  - Land bridge: 4 cells wide, minimum height 90 (ours: min 32); Flatten ("Flatten (effect state 31)"): a 45-cell disc of about 3.5 cells,
    15 turns (ours: radius 4, instant); Erosion is a hydraulic-erosion simulation over 63 turns on 8 × 8 cells
    (ours: radius 4 lowered by 120); Swamp, Earthquake and Volcano are now described in enough detail to
    implement (see "Per spell");
  - Teleport moves the caster's own shaman, as our sandbox teleport does; its range is effectively unlimited.

- TODO.md "Angel of Death visuals against the trace" (`game-client` `angel_of_death.rs`, `game_core::angel_of_death`,
  objects.md): ours draws 100 and 107 as two static meshes cross-faded with alpha, labels 100 "diving" and 107
  "cruising", and never descends to grab (it grabs from `CRUISE_HEIGHT` 600). The original draws ONE textured
  base mesh (100 while closing in and carrying, 107 otherwise) whose points are replaced every drawn frame by the
  12-frame key frame cycle of its morph record (101-106 / 108-113 with half-way frames); a pose change walks the
  points through 114-116 over 6 turns (0.5 s), never two meshes at once; and while closing in it descends to the
  victim's height, floor 100 above the bare ground, at a vertical speed timed to arrive with it. Ours ticks 10 per
  second against 12: 6 turns are 5 of our ticks. See "Angel of Death flight pose, wing beat and dive".
- Same item, follow-up: the tilt numbers are constant steps per turn toward the target, not divisors of the gap
  (pitch 1 or 45, scripted 34, bank 56 a turn, snapping the last part; at our 10 ticks multiply by 1.2); the
  victim's `+0x1C` is its standing height on a guard tower's platform (or 70 / 116 at a boat / balloon hut),
  0 in the open, so ours using 0 is right for every victim we have outside towers; the climb-out freeze belongs
  only to the statue set-piece's angel, never a cast one; the carry is a steady 22-a-turn curve to one side with
  a 30° bank (flight mode 4), not a zigzag, and stops dead instead when 5 cells ahead are blocked; the scripted
  approach (fly to 6656 units off the player's camera, show itself, turn away) runs before the first target
  scan unless cheat mode is on.

- spells.md Blast's own "Not yet: angels of death and ghosts (neither modelled at all yet)" and TODO: the Angel
  of Death is now spec'd in full (see "Angel of Death mechanics" above) - a meteor then a flying, never-landing
  person (type 8, 10 000 life) that hunts the nearest enemy anywhere on the map (a rival angel first, shamans
  included), grabs one victim, carries it 28 turns, then releases it to die through the ordinary fall/death
  pipeline (no bespoke kill move); two angels fight each other by health instead of grabbing; it also panics
  bystanders in an 8-cell radius just by being near them, independent of its locked target; it takes only ~10%
  damage from a firewarrior's bolt and is excluded from Whirlwind's lift (both confirmed in the exe); it can
  never be selected, given orders, or enter a building (lore/user-reported, not yet independently re-derived
  from code). Not yet pinned to code: the literal `AOD_KILL_COUNT`/`AOD_DURATION` expiry check, any building-type
  exclusion (prison/pyramid/totem reported immune to attack), and whether it can pull a person out of a vehicle
  the way it can grab one in the open.

- spells.md Blast and units.md "Physics" (`blast::effect`, `Unit::fling`, `physics::step`): ours pushes every
  person within 2.5 cells on each of the blast's 3 ticks. The original ("Who is pushed, how often, and the
  launch") scans growing cell rings (2, 4, 5 cells; tutorial 2, 2, 2), visits the first cell of each ring twice,
  pushes enemies every tick they are found but friendly people (own, allied, wildmen) only on the last tick and
  only for the first 5 friendly pushes, adds each push to the velocity at once, scales the horizontal push by the
  slope, never pushes angels of death or units inside something, and moves a person twice on its push turn: own
  people 1.25 cells or more out only slide, a person on the centre flies a 40-degree curve. Ours has no velocity
  caps, air drag, spin, ground sliding or friction yet (192 / 512
  caps, drag 2, a 26° turn per turn in the air, friction 28 or 72 per turn, downhill slide), no dust below −100 and no fall damage. Our speeds are per
  tick (10 per second) where the original's are per turn (12 per second): the same numbers fly about 17 % slower
  and lower in time. The original does not kill a unit landing in the sea outright (no fall damage on water
  cells; what follows is not traced). Ordinary falls (ground dropping under a person) use the same gravity and
  drag but no fall damage ("Person physics").
- Terrain changes (spells.md, buildings.md, TODO "Destruction of buildings on uneven/flooded ground"): in the
  original a building re-levels its footprint towards its average height and is destroyed when a footprint cell is
  more than 200 away; people ride the ground (no push, no damage); balloons keep a hover height over the highest
  ground ahead. The land bridge raises smoke on its cells every turn; ours has no such dust.
- units.md `Walking`: ours walks at 64 units per tick, 10 ticks per second, 1.25 cells per second for every kind.
  The original brave walks 1.64-2.05 cells per second (`BRAVE_SPEED` 70 per turn, + up to 25 % per walk), and
  each type has its own speed (firewarriors the slowest). About 82-102 of our units per tick would match a brave.
  Our slope factor (uphill and downhill) is our own design; the original's is not traced.
- terrain.md "Planet illusion" and ui-and-editor.md view tuning: the original bend is k = 0.011 per cell² (our
  default `POP3_CURVATURE` 0.008 is too gentle, the earlier 0.012 was close), measured in camera space. The
  original height scale is 1/256 cell per unit (max 1024 = 4 cells), not "about 2 cells"; our 1/384 (2.7 cells)
  is flatter than the original. The original camera pitch is fixed at about 20°, 25 cells behind the focus,
  **but only while the player drives the camera** - during an AI-script flyby it animates independently of
  yaw (measured dipping to about 55° mid-flyby in level 1's opening flyby), see "Camera flyby state
  (tribe_struct)". `game-client/src/flyby.rs`'s `drive_camera` never touches `CameraRig.pitch` during a
  flyby (only `focus.x/y`, `yaw`, `distance`) - confirmed gap, not yet fixable precisely (the raw pitch
  field found live, tribe_struct `+0x28` hi 16 bits, doesn't have a solved scale yet).
- terrain-textures.md "bigfade"/"disp"/"Our bake" ("Terrain land colour"): the original's row is `height + 75
  (+75 again unless perfectly flat), clamp 1022`, no `POP3_ROW_SCALE`-like flat multiplier; `disp` noise is
  signed and scaled by a fixed altitude-dependent curve (320..1024), not centred/offset by a theme constant; the
  brightness column is a precomputed per-cell byte fed by the level's own sunlight block (`ShadeStart`/
  `ShadeRange`/`Inclination`), not a baked Lambert light of the rendered heightmap slope as `terrain_texture.rs`
  currently computes it.
- units.md `statuses` / unit drawing: our drawing has no status marker yet. The original shows low health
  (sparkles, `hfx0-0.dat` 1489-1498), shield (three tribe-coloured rings, 1538-1552), bloodlust (red bubbles,
  1478-1487) and hypnosis (a halo, 1553-1563); invisible and ghost people of the player are drawn translucent,
  invisible enemies not at all; own damaged people can show a health bar; the selection arrow is hfx 53
  ("Status markers over people").
- coordinators.md models 8 and 9 and TODO "Combat": the original's melee is a pre-fight coordinator (one attacker,
  one target: approach within 40 turns, a damage-free kick knocking the target 100-199 units per turn away, a
  second approach) handing over to a fight coordinator (a ring of radius 180 around one centre person, up to 6,
  one side always alone, re-split when both sides have 2). Damage is per exchange, mutual except for move 4, and
  scales with the hitter's health ("Combat").
- TODO "Warriors: about 3-4x a brave's combat strength": with `constant.dat` a warrior hits 6 times as hard
  (360 against 60) with 1.8 times the life (1800 against 1000); the exe defaults give 3 times (180).
- TODO "Firewarriors throw fire": firewarriors never take a melee slot; their attack is a separate ranged path.
- TODO "spies disguise" (none of this exists in `game-core` yet, nothing to compare against): the confirmed shape
  is one packed byte on a spy (apparent tribe + a transition countdown), one function to apply it, and one
  gameplay-side check (reused everywhere a tribe-match decides hostility/targeting) that reads the real tribe
  while the countdown runs and the apparent tribe once it settles - NOT a separate "disguised" unit state or a
  cosmetic-only flag. Arson (set a building on fire) is a confirmed separate order, but every issuer found is the
  native AI - there is no confirmed player command to copy yet, so an implementation would need to either find
  one by further analysis or treat it as a deliberate guess pending that. See "Spy disguise and infiltration" for
  the full mechanism and what is still unconfirmed (the countdown's own real duration, the player command path).
- `slots.rs` (`dispatch`/`free_spots_near`), the group-move spot spreading: the original has no such thing for
  the order itself (every unit in a group gets the identical target). Any spacing is a separate **formation**
  system (class-10 controllers, "Formations") wired to the move order (kind 3) but never the attack order
  (kinds 19/21), gated by a still-untraced global flag (0x895DA6 bit 0x4); our grid-based spot search has no
  equivalent concept and isn't gated by anything. The group **attack** dispatch (`units/selection.rs`, identical
  target for every selected attacker, no spreading) already matches the original as traced.
- `melee.rs` (`join_melees`) and `spotting.rs` (`sight_now`): both already match the traced mechanics reasonably
  well - joining is gated on a unit already ordered to attack a target that's now fighting, within the
  documented 224-unit reach, and `Action::Walking | Action::Attacking => Some(0)` matches the original's
  no-auto-attack-scan bucket for exactly the move (kind 3) and attack (19/21) kinds asked about. The original has
  a third, reduced-but-nonzero scan bucket (radius 1 cell, several other order kinds) that our two-bucket model
  (0 or full `sight_at_work`) doesn't reproduce for those other actions (`Queuing`, `Building`, `Worshipping`,
  ...) - out of scope here, worth a TODO if those are revisited.
- `command.rs`'s `Command::OrderUnit`/`QueueOrder` give each selected unit its own independent order copy; the
  original's shared 10-byte group record is mostly an implementation detail EXCEPT that several units can share
  live, mutable per-order state in the original (the group record can be rewritten under them) in a way our
  per-unit copies cannot express - moot unless a future spec item needs "all N units retarget at once mid-walk".
- `unit.rs`'s `Action::Idle`: a single, unified rest state with no autonomous behaviour at all, matching what was
  found for ordinary followers in the original (state 10, "Idle behaviour": does nothing when no command group
  is assigned - no wandering, no autonomous wood-gathering found).
- `game_core::idle` follows "Bored poses" (the 13/32 shuffle, the 3/64 bored pose drawn by `units::art::bored`,
  one loop, anims 89/91/90, carriers included) but rolls off a per-unit seed on a phase from its id instead of
  the shared generator and `class_counter`, steps an eighth of a cell where the original only turns on the spot
  by ±135° and keeps that facing (no step, "Bored poses"), around the spot it stood on when it went idle (not the remembered `+0x4F`), and ignores the `+0x82` gate on
  the warrior/firewarrior pose. The original never plays the spy's juggling (orphaned animation,
  "Bored poses"); ours rolls it like the others, one whole loop - an `[ours]` addition.
- Wildmen (`game_core::wildman`; "Wildmen"): the original drives them through a confirmed 1 → 8 → (5 → 15, or
  6 → 16) → 8 loop - first search nearby (12 cells) for a tree or plant, walk to it and eat beside it (5 → 15); only
  if none is near, walk to a nearby shore cell instead (states 6/16, explicitly rejecting inland and open-sea
  cells) and idle there with ambient sound. Both destinations are deliberate, keyed off the exe's own
  scenery-type and coastal-shape tables - not a random point. No hunger/thirst/age stat exists even so; nothing
  is actually consumed at either stop, it only decides where the idle animation plays.
  Eating at a tree ("Eating at a tree"): ours follows the 12-cell radius, the 50-99 turn meal, the 128-252 turn
  rest before the next tree search and the eat sound back to back (one tick is one turn; an earlier note here
  gave "42-83 ticks", which was wrong), giving up the walk after 128 turns or once the tree is gone, and the meal
  once the tree is gone (without the state 34 look first).
  `attack.rs`'s `wildmen_never_fight_and_nobody_attacks_its_own` test makes wildmen entirely unattackable; the
  original only confirms the *automatic* proximity scan skips them (tribe 0xFF is never treated as an enemy) -
  whether an explicit player attack order also respects that filter is still open, so our blanket rule may be
  stricter than the original. No periodic wildman spawner exists in the original (a one-shot level-placement
  routine is the only creator) - confirms there should be none in ours either.
- `unit.rs`'s `Action::Drowning`/`DROWN_DAMAGE` ("Drowning"): the entry re-check now matches (a generic,
  type-agnostic, per-turn re-check with no timer), and the original re-tests the unit's EXACT fine-grained
  position every turn (not a coarser "is this tile water" test), which is specifically why idling at a chosen
  "shore" cell (any destination search that only checks the coarse per-cell shape, as ours does too) can drown a
  unit sitting still - worth keeping in mind for any future autonomous-wandering or boat-docking logic that
  targets "shore" cells by the coarse shape alone. The KILL ITSELF does not match though: ours subtracts
  `DROWN_DAMAGE` (60) HP every tick, dying once health reaches 0 - the original instead always takes a fixed
  16 turns (1.33 s) to kill, regardless of current or max health, then forces life to exactly 0. Ours is
  unnoticeable for a low-HP unit (dies in ~1 tick either way) but wrong for the shaman: her much larger health
  pool lets her survive drowning far longer than the original allows (health/60 ticks instead of a flat 16
  turns ≈ 1.3-1.6 of our own 10 Hz ticks). Porting the original rule means replacing the per-tick damage
  subtraction with a fixed countdown (comparable to `Action::Settling`'s own `Countdown` pattern) that forces
  death on expiry independent of health.
- `splash.rs` ("Drowning splash"): ours is invented (foam, 20 droplets, then a new ring every 0.4 s for as
  long as the unit is drowning) and is tied to the drowning unit, so it disappears early if the unit resurfaces.
  The original is one independent effect at the point of entry: a stationary camera-facing sprite animation
  (frames 1304-1319) that lasts exactly 16 turns (16 of our ticks, 1.33 s) whatever the person does next, with
  nothing repeated while sinking, plus two sounds on that turn (the person's drowning cry and the splash's own).
  The same splash also belongs on debris landing in water and on the spirit rise of a drowned person, which ours
  does not draw.
- `unit.rs`'s `Action::Spirit`/`SPIRIT_TICKS` (explicitly commented "a guess"; "Death and the spirit rise"):
  confirmed wrong as a single constant/pose. The original has at least two structurally different variants - a
  brief (4-turn) stationary "calm" rise for an ordinary death, and a 32-turn, continuously-ascending (40 world
  units/turn, no gravity) "climbing" rise for anyone who died in a drowning-eligible spot, reusing the
  already-documented "flung in the air" tumble sprite rather than a translucent copy of the death pose. A
  wildman ALWAYS gets the climbing variant, with an extra continuous spin (91/2048 facing per turn) found
  nowhere else - the visual the user described as "flying into the sky." None of this (the duration split, the
  real upward velocity, or the wildman-specific spin) exists in our single `Action::Spirit` today. Also:
  `unit-art.md`'s "a see-through copy rising, drawn in post (alpha sprite)" note describes the calm variant
  reasonably but not the climbing one, which is a distinct sprite object with real velocity.
- TODO "Vehicles" and assets.md "Vehicles" (none in our code): the original's boat and balloon are 3D objects
  143 / 144 of the banks 2-7 layout (bank 0: `catalog::BOAT`, `AIRSHIP`), turned by a pitch and a
  roll for sinking and keeling over, no sprites. Life `VEHICLE_LIFE_*` = 5000 turns (one tick each), refilled
  every turn while moving or manned; damage 50 per blast turn, 100 per firewarrior bolt (enemies only). Destroyed:
  a boat sinks 8 units per turn on water (gone in 2 s) or explodes on land (blast 7/1); a balloon rises 80 per
  turn and explodes at height 1024. A boat whose cell becomes all land: passengers off, keels over 90° in 64
  turns, explodes after 160-287 turns ("Vehicles").
- units.md `Mobility::Sail` ("open sea only, boats") and `path::nearest_reachable` (boats unloading at a shore):
  the original parks a boat on open sea or on a coast cell with the landing flag (four neighbouring points at
  height 0, no building next to it, not a bay corner); only an all-land cell strands it.
- `volcano.rs` ("Volcano fireballs"): ours lands `FIREBALLS` (28) `panicking_blast`s at random points of the 6x6-cell
  `DESTROY_AREA_CELLS` square, so they never land more than 3 cells out on either axis. The original never picks a
  landing point: each fireball is thrown from near the crater with a random speed and direction and falls until it
  meets the ground, roughly 3 to 10 cells away on flat ground (further over lower ground, shorter onto the cone),
  in a ring rather than a filled square, with a random count each turn (bursts of 0-7 small, or one big).
- `lava.rs`/`volcano.rs` ("Volcano lava flow"): `Lava::turn` deals an instant kill every turn to anyone on a lava
  cell; the original only ever sets the fire flag (state 31) and lets the existing fire/evacuation mechanic run
  its course - the module's own doc comment already says this correctly while the code does the opposite.
  `LAVA_FLOW_TICKS` (half of `LAVA_LIFETIME`, then holding) should instead be: growth for the *entire* 16 s
  (with an early-stop accumulator), a further 1.3 s fade, then conversion to permanent building-ash scorch, not
  an indefinite hold. `RIM_RADIUS_CELLS`/`SLOPE_RADIUS_CELLS` (the crater cone's own shape) don't correspond to
  the lava's real starting/measured radius and shouldn't be reused for it. The growth shape itself (`disc()`, a
  uniform expanding circle) should instead follow a per-cell precomputed downhill-direction field, spreading one
  cell at a time outward from the crater along the real slope, not uniformly. The original's field is frozen at
  the last height edit (recomputed by the general terrain cascade, not by lava, and not every turn - "Volcano
  lava flow"); `game_core::lava::downhill` instead reads the steepest-of-8-neighbours live off the current
  heightmap every turn, so a cell's chosen direction can drift as nearby cells rise or fall while ours would
  hold it fixed - worth checking against the channel-stability symptom (thin radial channels, bare ground
  between them) if it recurs, though the trace doesn't show it changing the broad shape (channels one cell wide,
  not a flood fill, either way). `Lava::effect()` (Earthquake's static fissure) matches "lava square" structurally
  but has the same instant-kill issue and no decay-then-self-destruct-then-ash behaviour.
- Fog of war (fog-of-war.md), implemented since: one grid per human tribe instead of the local player's only (for
  lockstep), checked every turn instead of on entering a cell (same result), the site's disc 7 skipped (inside disc
  14); not yet the special level without fog, the portal's reveal, texts 0x349/0x24E, the sea polygons left out.
  Before it: the flag was parsed but nothing used it, and effect 81 "reveal fog area" did nothing. The original ("Fog of war"): one permanent explored bit per cell for
  the local player, cleared at level load; reveal disc 5 (cells closer than 6) around a player unit (person,
  boat, balloon, angel) whenever it enters a cell with an unexplored cell among its own and the 4 ahead; disc 14
  then 7 at the player's reincarnation site at start; effect 81 and the portal reveal a 3x3 block of disc-5s;
  Armageddon its 11-cell arena. Rendering: unexplored terrain black (soft one-cell edge), objects on unexplored
  cells not drawn, minimap dark, tooltip 0x349, sky dimmed when under 50 explored cells are on screen. Gameplay: no building on unexplored cells (message 0x24E), the
  player's tribe ignores undiscovered trees; no effect on spotting, targeting or combat.
- shortcuts.md / `keymap.rs`: the original resolves a key through an ordered list of (modifiers, condition)
  bindings, first match wins; Space's order is turn the held plan, skip the flyby, the level status screen after a
  win or loss (any modifiers), else camera to the pending combat alert (ours: skip the flyby, or look at the
  shaman in dev mode). Chat (multiplayer only): `M`, an 80-character line, recipient toggles for each other tribe
  plus "All". "Player input: the keymap and HUD clicks", "Chat (multiplayer)".
- trees.md "On screen" (`size_factor`, 40 % at size 1 to full at size 4): the original scales a tree by
  `1/6 + 5/6 × wood / WOOD_VALUE` of its model scale, i.e. 37.5 / 58 / 79 / 100 % at 100 / 200 / 300 / 400 wood,
  removed below 100 ("Tree size on screen"). Ours is within 3 %.
- worship.md "Totems (scenery 9)" / client `totems.rs`: every scenery 9 is drawn as the stone head, nodding by a
  guessed ±6° every 1.6 s. The original picks one of four looks from the trigger on its cell (stone head, stone
  totem, winged-death totem, totem pole) and animates each by its morph record, only while the trigger is active
  (the totem pole only while prayed at); "Scenery looks: plants and prayer heads".
- Scenery 7 and 8 (plants, not drawn by us): hfx 2 and 3, camera-facing sprites like the volcano rock.
- buildings.md "Blueprint" / shortcuts.md: placing a plan with a plain click stops holding it; Ctrl or Alt + click
  places it and keeps it held for another (ours: no Ctrl variant); walls stay held anyway; a refused spot plays the
  error sound and keeps the plan; right click or Esc puts the plan away. Right click on anything queries it: the
  query stays open while the button is held and until the cursor leaves the thing (ours: right click deselects,
  hover shows tooltips). "Holding a building plan", "Right-click query".
- units.md `Action::Building` / `Pose::Hammer` (the axe swing as a stand-in): the original's hammering is anim 11
  itself, one cycle every 16-31 turns facing the site ("The hammering pose"); ours: `BUILD_TICKS` 5 s a piece.
- ui-and-editor.md "Stats tab" / shortcuts.md: the original's follower icons pick by distance to the camera, not
  by unit id: a click adds the best not-yet-selected follower of the type (by activity group, then nearest the
  camera's cell), Ctrl + click the 5 best (`MULTIPLE_SELECT_NUM`), Shift + click all of them; the "all" icon does
  the same over every type but the shaman, and Shift + "all" selects everyone but the shaman (ours: `next_unit`, in
  unit id order within a cell; no Ctrl). "Followers panel icons: click, Ctrl + click, Shift + click".
- ui-and-editor.md "Spells tab" / `hud/spells.rs`: the original's glyphs are the 354-407 groups (dark with a
  charge, faded without, bright while pressed), not the white 1057-1074 drawn dark; the grey tile is the grey
  frame set 510/519/528 for a spell held only through gifted charges (ours: `Provided`, matching); pips 54 blue /
  65 red / 55 or 66 empty. "Side panel: layout, spell tiles, followers row, tooltips".
- ui-and-editor.md "Stats tab" / `hud/stats.rs`, `game_core::headcount`: the original's Followers page has the
  same rows, but: its row label icons are 639/641/643/645 (boat 653, balloon 647), and 1084-1087 / 655 / 1088
  are the faded figures drawn inside every count cell (ours: 1084-1088 / 655 as the labels, no cell figures); the
  row total sits in the icon cell, no "All" column, no header of kind icons, no Huts box; the Selected row counts
  as well the followers in person states 11/12/14 and is clickable (click deselects the nearest, Shift deselects
  all); Idle / Housed / Busy come from the state rule in "Followers page" (ours: `state_of` by action, [ours]),
  e.g. a guard post's guards and order kinds 12/18/20/24 count in no row, walls and gates count as Housed; the
  boat and balloon rows count vehicles carrying a type, not people, and are hidden unless enabled; right click
  cycles the camera through the cell's followers; the Commandee toggle limits counts and picks to 24 cells.
  "Followers page".
- ui-and-editor.md "Left panel": the original's panel is 100/640 of the screen (ours: a fixed 204 px), with
  the minimap on top, a followers row of counts on every page (0 = an almost invisible cell), the Commandee
  toggle (counts and picks limited to 24 cells of the camera), the shaman's vertical life bar, and colour buttons
  for the other tribes; tooltips after about 1 s. Same section.
- ui-and-editor.md "Camera" (Enter: aerial = the same mesh from far away): the original has a minimap in the
  panel (flat, centred on and turning with the camera, dots, swords at fights, click to jump, drag) and a separate
  full-screen planet view (inverse stereographic 80-cell hemisphere, north-up, icons and shapes instead of
  models, tower discs, frictionless drag spin, right click to jump in, 0.75 s transition). Ours has neither.
  "Minimap and planet view". units.md's spy note ("the original's minimap alone shows other tribes its real
  colour") awaits our minimap.
- ui-and-editor.md "Main menu" (`menu.rs`): ours is our own menu (New game, Sandbox, Quit; pause: Resume, Game
  speed, Dev mode, Shortcuts, Main menu). The original's tree, options and pause menu are in "Front-end menus":
  its pause menu has Load, Save, Options, Restart Level, Quit Level and Quit Game, shortened outside campaign
  levels 1-25 and 28-30; the original keeps keyboard focus and mouse hover apart (ours: both move one highlight),
  wraps Up/Down, uses Left/Right and right click to step values back, and runs a demo after 3 idle minutes.
- sound.md "Playback in the client" (`audio_cues.rs`, the menu click `0x6A`): the original's front-end menus play
  no sound at all; 0x6A is the Encyclopaedia's topic change and the message dialog's buttons.
- ui-and-editor.md "Notifications": the information/narrative/objective bucket is now traced end to end
  ("Messages: icons and the message dialog"): slots, kinds, script flags, the dialog, the falling and bouncing
  icons. Ours: none.
- ai-scripts.md "Messages" / `ai_script.rs` (`CREATE_MSG_*`, `SET_MSG_*`, `OPEN_DIALOG` are no-ops today): each
  maps to a slot flag listed in "Messages"; the dialog skips game turns while it is open, so a scripted message
  freezes the level, timers included, until OK.
- shortcuts.md F1 "encyclopedia" and the panel's "?" mode: no Encyclopaedia exists in ours; "Encyclopaedia" has
  the topics, gating, context topic, history and layout. It pauses single-player.
- savegame.md / ui-and-editor.md "Main menu": ours has no campaign (no star map, no won or unlocked levels); our
  settings (`settings.json`) and saves (`.opsave`) are already kept apart, as in the original. A campaign needs a
  progress record per level with at least WON and REACHED ("Campaign progress and the settings file"), kept
  apart from the named saves; the original's load overwriting the progress is a quirk to decide on, not to copy.

## Open questions
- Object face shading ("Object face shading"): `facs` bytes 56..57 (read by no model renderer); what 0x897987
  (grey vs white hover highlight, also a UI text colour switch) is set by; a screenshot to confirm the darkening
  table (a building at the focus vs near the bottom of the screen).
- Side panel resolution ("Side panel: layout, spell tiles, followers row, tooltips"): whether the 3D view is drawn
  under the panel or starts at its right edge.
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
- Fog of war ("Fog of war"): whether the player's own people auto-attack enemies standing in unexplored cells
  (no fog check exists in the code, not tried live); live check that the D3D sky really never dims (the PNG
  skies are rebuilt only at level load). (Level 99/54, clicking and "in view" are answered.)
- Where `MANA_F_<PERSON>`, `MANA_F_HOUSED/WORKING/TRAINING` and `MANA_F_HUT_LEVEL_1..3` are applied. Only the max
  of the three activity percentages is stored, and its readers are not traced.
- What "busy" means (unit+0xE bit 7, unit+0xA7), and the preacher's extra check.
- Mana: a live check that a human tribe's bank stays 0 and that a cast leaves `poured` untouched ("Mana
  distribution and cast cost").
- Messages ("Messages: icons and the message dialog"): the exact click rules behind the unused `SET_MSG_*` RMB/LMB
  flags; the alerts' tribe-colour bar shape; which key maps Return to the dialog's OK.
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
  traced ("Command groups", "Preacher conversion") but what `0x51F030`'s two out-params/mode flag mean is not.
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
- Attacking a building: what sets building +0x9C bit 0x40. Flying faces: the gravity of 0x4E7A80.
- Angel of Death ("Angel of Death mechanics" above): the literal `AOD_KILL_COUNT`/`AOD_DURATION` expiry check
  (not found in its hunting AI, state 28/0x4DB980 - plausibly inside the per-kill self-damage cost charged by
  0x4E0A30, or one of the still-unopened outer `+0x2D` sub-states); any building-type exclusion for its attack
  (prison/pyramid/totem reported immune); whether it can pull a person out of a vehicle the way it grabs one in
  the open; the selection/order-eligibility check that makes it unselectable and unorderable; and whether a
  grabbed victim's carried position is parented to a fixed mouth/claw offset on the angel (confirmed NOT a
  separate pose, but the position-sharing mechanism itself wasn't traced). Resolved: the visible flying body
  is the companion object, a 3D "winged death" mesh whose wings beat by vertex morphing, with a beating and a
  gliding pose and a 3-frame transition - see "Angel of Death flight pose, wing beat and dive", whose own "Not
  traced" lists what is left there (position interpolation between turns, the draw frame rate). The victim's
  `+0x1C` grab-height offset, the climb-out's trigger (the statue set-piece only), the tilt stepper and the
  scripted approach are now traced there. The class-7
  type `0x5b` ("statue to AoD") effect is confirmed NOT part of the cast/spawn sequence (the real "ground
  transforms first" visual is the meteor's own ground-shockwave sub-effect, fully traced as a real terrain
  ripple) and is gated off entirely under cheat mode, but what it looks like and when it is ever spawned (no
  caller found) both remain open.
- Firewarrior fire: the line-of-fire test, whether a building stops the bolts (5 throws at a still preacher did nothing), what sets the reload
  byte to 252-255 (third capture), what the +0x10 bit 0x400000 set on own people under a passing shot does,
  whether hfx 1124-1127 is the shot's fade, and the approach sub-states (10, 11) before the throw.
- Combat: whether a taunt (48-50) plays to its end (0x4D4DA0
  resets a non-idle person to idle the next turn; the per-person `+0x7E` it sets may hold it),
  why pre-fight mode 2 exists as a slower lead-in to the same pull-out-and-throw mode 1 reaches directly (which
  caller passes which mode was not checked), the ground test of a fight's place (0x51E4B0, its own body unread -
  only its usage, "called periodically, false means relocate", is confirmed), the attacker's sub-state 8 when
  its target is already in a pre-fight, and the firewarriors' ranged attack (attack-order sub-states 10, 11).
- Training buildings: whether 5 trainees really go in together in play (the exe says so; live: queue 5 braves
  into a warrior training building and watch +0xA6), the queue spots past one lap, the meaning of
  `+0x9D` bit 0x4 and `+0x7E` set at the end, `+0x14` bit 0x1000 (set when a training building receives 32 or
  less), the reconversion building (type 9), and how long a training really takes (live: watch +0x96/+0x98 of a
  warrior training building per turn).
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
  clock"); still open: the frame rate in practice (so the seconds); which side of the depth peak
  releases a face. (The panel byte set after it is command-replay only, "Vault order, guard-post groups and the
  multiplayer flag".)
- Round 3/4 (2026-12-08): the level-15 prison execution live (a non-local Lightning kills the imprisoned shaman);
  the angel's velocity-limit row (+0x30); whether the native AI ever gives kind 33; the
  guard ring's radius and angular speed live; level 2's
  training timeline live; the human training pass-2 split behind the measured 100 turns.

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
  hit; what a passenger put out over water does (drowns?). Live check of the 5000-turn abandon life.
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
- Tutorial ("The tutorial level"): the screen shown after the tutorial is won; what the remaining tutorial-mode
  tests change (tutorial flag `0x89C665` bit 0x4000000, read as `0x89C668` bit 0x4; life, stranded, Blast push and
  conversion are traced).
- 2026-12-08 batch: which spell sits on the single-player Spells page's last slot (Volcano sorts past it with the
  file costs; live: dump the order array); what sets the fight-controller "joinable" bits that make a fight a
  target for any looker; the normal-launch look with the level's `al0-X` (relaunch with a quoted path or from the
  game folder, then screenshot the funnel and a shielded person); why the measured training admits one trainee
  at a time 100 turns apart; whether anything ever puts a vehicle in state 9.

## Reference

### Executable layout [exe]
Addresses are virtual addresses in that build. `.text` 0x401000 is at file offset 0x400, `.rdata` 0x58F000 at
0x18D800, and `.data` 0x598000 at 0x195E00.

| Address | Function |
|---|---|
| 0x4ECAC0 | `init_tribe_struct`, "tribe_recount_and_mana_income": rebuilds unit lists, income |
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
| 0x51F030 | scan helper used by 0x51E7B0 (two out-params; mode flag; not fully read) |
| 0x4D3D18 | person per-turn state dispatch table (`unit_processing_class_1_person`, keyed by `+0x2C − 1`) |
| 0x4D5CF0 | person state 3: universal DEATH, reached from the life-step (0x4D43A0, life <= 0), NOT preach-specific - spawns a 7/0x4D effect and a 10/0xC spirit controller at its own place, corrects this row's previous "a preachee struck" |
| 0x41A590 | mana distribution: training share, spell split in id order, debt drain, "nowhere to go" flash and message 1187 - "Mana distribution and cast cost" |
| 0x41A850 | `advisor_eta` and message 605 - "The mana bar (HUD)" |
| 0x4C29A0 | `cast_mode`: 0 none, 1 learned without charge, 3 charge or free spells |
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
| 0x422A60 | walkable quarter-cell bitmaps (384 and 210) - "Walkable slope" |
| 0x5178D0 | walk step verdict: 0 ok, 1 building, 2 flag/shore, 3 steep, 4 water |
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
| 0x4E0A30 | angel release/throw: victim loses its life, +400 push, vertical 138 |
| 0x4DB5E0 | angel panic: once per grab, 3 × 3 cells round the target |
| 0x4DDB30 | angel flight physics (acceleration, turn rate, floors) |
| 0x4A9030 | rising/sinking head: 3 × 3 cell damage, final pass ignites scenery - "Worship: ..." |
| 0x479890 | effect 91 "statue to AoD" per turn |
| 0x4815A0 | discovery swirl cinematic (mana and other rewards) |
| 0x4E2770 | person state 42 enter: imprisoned shaman |
| 0x5018C0 | join or create a formation - "Formations, guard posts and sidestepping" |
| 0x501700 | formation slot offsets (grid / wedge) |
| 0x4E9720 | walk sidestep search |
| 0x43ABF0 | sermon scan: strikes every eligible person in the square - "Sermon and wildmen timings" |
| 0x4DA9E0 | wildman respawn cap test - "Wildman respawn and hut-growth wood" |
| 0x5022D0 | random walkable spot for a respawned wildman |
| 0x4050C0 | hut growth: occupants fetch wood, new size's work order |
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
| 0x4FAAF0 | discovery (6/2) init: state 4, icon sprite, position over a vault's slot 1 or ground + 800 |
| 0x471C40 | construction renderer (draw class 0xA, buildings in state 1): stage masks `1 << s` / `0x10 << s` from `+0x78`; face loop at 0x4724C3 tests face byte 59 (shown / wood tile 250) |
| 0x40B170 | a building's mesh `+0x63`: huts a random style (0x6B / 0x77 / 0x83 + size) + tribe × 3, others type table +0x0 |
| 0x498140 | give a building its wood-stock companion (class 9 type 1, stock = full cost); a built one goes back to state 1 |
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
| 0x4A8950 | ground-fire post-burn finish (states 11/12): re-damage pass, "settling ash" sink, then delete/remap |
| 0x408840 | class-2 state-4 (burning) ENTRY: spawns the building's own door-point companion fire object |
| 0x408CB0 | building-ignite entry: fireproof check (same `+0x4A` bit 0x1 flag as the library/prison, read as table 0x5A7272 = per-type base + 0x4A), building state -> 4, attacker's tribe into `+0xAF` |
| 0x50A750 | effect per turn: switch on +0x2C (table 0x50AFD4); effect init by type: table 0x50A59C. Both tables are indexed `state−1`/`type−1` (`dec eax` before the bounds check and `jmp [eax*4+table]` in both dispatchers, confirmed by reading them directly, 2026-10-20) - an off-by-one trap when computing a row's address by hand, see "Insect plague" for a worked example |
| 0x50B630, 0x50B6F0, 0x50B740 | simple blast: default init, init with parameters, per turn (rings 0..r, friendly last tick only, at most 5; "Who is pushed, how often, and the launch") |
| 0x49A3F0 | distance-ring iterator next cell; re-emits each ring's first cell when it moves to the next ring |
| 0x4EBC20, 0x4EBD10 | blown-ground slope push: 3/8 of the triangle's height drop, valley-crease zeroing at ±76 |
| 0x51A2A0, 0x4391A0 | attack order: chase, wait beside a pre-fight (8 turns), rescan; the wait tick - "Pre-fight waits, settling and juggling" |
| 0x51EAB0, 0x51C4C0 | candidate filter: people linked to a fight rejected, fight controllers for joinable lookers |
| 0x4D73E0 | person state 19: wood drop, ceil(wood/100) piles after 10 turns at the spot |
| 0x4B8470, 0x4958F0, 0x497030 | plan controller (7 conditions), gather circle, levelling job - "Flattening jobs, levelling and plans" |
| 0x408840 | burning building: up to 6 fires from the shape's fire points - "Burning, flooding, attacks and moving ground" |
| 0x503550, 0x503E60 | flooded sinking stand-in, tilt step |
| 0x51E300 | building "defended" test (occupants, or people on the plan cells) |
| 0x478C60, 0x478EE0 | moving ground (level 10): save and flatten; destroy, re-create, raise |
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
| 0x4E6D00 | person physics, every turn: follow the ground, falling (0x4E71CD), blown mode with landing and sliding (0x4E7307) |
| 0x4A7D80 | reincarnation pillar init: snap to the cell centre, angle from the site, rise (0x4A7EB0) |
| 0x50C690 | "move rs pillar" (7/7): replace a slot's pillar, fired by the standard shots below |
| 0x419790 | `set_tribe_start_pos`: per-tribe level-load bookkeeping, snaps to the shaman's coarse cell |
| 0x419810 | `clear_tribe_1`: derives the RC anchor from the shaman's position, reserves/flattens its land |
| 0x419880 | `process_tribe_1`: gives the shaman order-kind 18 "(re)build the RC", target = the anchor |
| 0x433A10 | order-kind 18: the shaman's 4-state build/rebuild task (walk, settle, flatten, fire pillars) |
| 0x467130, 0x46CB90 | `draw_land`, `main_landscape_mesh_generation`: the vertex grid |
| 0x46DE00 | per-vertex projection with the planet bend |
| 0x416F50, 0x46E700 | render block defaults (K 46 000), copy into the draw state |
| 0x4D4F40, 0x4D6660 | walk speed: `SPEED + rand % (SPEED / 4)`, doubled when bloodlusted, to unit+0x5F |
| 0x4E6A70 | move a position by length and angle |
| 0x50EE00, 0x50ECC0 | land bridge: per turn, per cell (smoke, height step, refresh, notify) |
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
| 0x5018C0, 0x501AB0, 0x501C00, 0x501E90, 0x501000 | join or find-compatible/create a formation, find a compatible existing one, ring-0-3 leader pick, enlist the other marked candidates same turn, per-turn formation controller - "Formation membership: exact type match, never mixed" |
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
| 0x46C340 | shade to Direct3D vertex colour: below 32 grey `shade*8`, else white plus specular `colour * min(5*shade-160, 256)/256` (inlined the same in `draw_polygons`' type-6 case 0x469947 with colour 0xFDB935) |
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
| 0x479840 | class-7 type 0x5b ("statue to AoD") init: self-deletes if cheat mode is on, else hands off to an unopened state 0x4C |
| 0x4E0760, 0x4E05E0 | person state 40, "grabbed by an Angel of Death" (per turn, ENTER case): hold loop until release, then delete (ghost) or generic death (state 31, shaman-specific pose table); ENTER case evicts a housed victim but sets no carried pose - "Angel of Death mechanics" |
| 0x4E0830 | `aod_vs_aod_damage`: pure health-proportional mutual damage + 800-unit knockback when the angel's locked target is itself an angel, no movement/pose code - "Angel of Death mechanics" |
| 0x4E0A30 | `aod_release_throw`: sets the throw destination (400 units along the VICTIM's own facing), arms release, charges the angel a self-damage cost |
| 0x4E94F0 | computes a point at a given distance/heading - used by the angel's flight physics and the vs-angel knockback |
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

### Front end, Encyclopaedia and messages [exe]
Record layouts and every function: `pop3-rev/docs/frontend-navigation.md`, `frontend-rendering.md`,
`encyclopedia.md`, `messages.md` and `functions.tsv` (feature_area `frontend`). Entry points:

| Address | Function |
|---|---|
| 0x457A60 | `process_fenew`: the front-end mode (mode 7) frame |
| 0x5D9C98 | page table (22 x 32 bytes), current page 0x749CD8 |
| 0x45AE30 / 0x45A500 / 0x45B6E0 | page input (mouse), key handler, page draw |
| 0x458060 | "open_pause_menu" (Esc in a level, page 16) |
| 0x45DB60 / 0x45E730 / 0x45EA00 | Encyclopaedia toggle / frame / click |
| 0x430BD0 / 0x431C40 | "create_message" / "message_icons_physics" |
| 0x4AF440 / 0x4AF780 / 0x525650 | "open_message_dialog" / its click / its draw |
| 0x5AE310 | `MESSAGE_TEXT`: 156 u16 language text ids, indexed by the `CREATE_MSG_*` / `OPEN_DIALOG` operand |
| 0x48EA80 / 0x48EAB0 / 0x48EAE0 | script narrative / objective / information message (create + set text) |
| 0x491040 | `CREATE_MSG_INFORMATION_ZOOM` handler (zoom target, timeout 3000, flags) |
| 0x48E6F1 | `AUTO_MESSAGES` (case 0xC2): OFF sets 0x89C669 bit 0x1000000, ON clears it; read as 0x89C66C bit 0 |
| 0x49F9C0 | "draw_message_icon": small-button frame + the kind's picture (record +0xD mode, +0x11/+0x13 sprite) |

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
| +0xB7D + 2·type | number of huts per hut type (1-3), for the capacity |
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
