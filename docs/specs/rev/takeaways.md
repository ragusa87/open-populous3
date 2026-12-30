# Takeaways for the implementation

Part of the original engine analysis ([index](README.md)).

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
- **Training buildings train one at a time** [measured, corrects "up to 5 at once" from the code]: the queue head
  goes in 12 turns after the trainee comes out, so ~100 turns per specialist for a human (12 + ~20 walking in +
  66-68 filling the store); late arrivals at the door go to the back. The code's 5 slots and joint conversion
  never show; the blocking test is not identified. See "The queue at the door".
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
- **The Angel of Death's victim hangs from its mouth and is thrown like a blast victim** [exe]: held 46 below the
  angel's mouth point, in its own unchanged pose; at release a 400 kick along the angel's heading and 138 up make it
  an ordinary blown person (192 cap per axis). The angel roams at 160. See "Angel of Death mechanics".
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
- **A model face is lit flat, from a world-fixed sun: 88 % to 100 % up close, darker with
  distance (about 47 % to 91 % at the focus point)** [exe]: `facs` bytes 48..55 are the face's normal as a 10-bit (pitch, yaw) code for each of the 4 heading
  quarters; the code indexes a 1024-entry table `ShadeStart + ShadeRange * max(0, n . sun)` (28..42 with the
  shipped 28/15 and the fixed sun (1, 1, 1)/√3), and a shade below 32 is grey `shade * 8`, 32 and up full white
  (its orange specular is computed but never drawn); from 12 cells in front of the camera the shade drops one step per cell. Face word 0 is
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
- **The shaman returns 468 turns (39 s) after death, 333 after drowning, whatever the mana or population; never
  when she was her tribe's last person** [exe, measured]. See "Shaman reincarnation timing".
- **Reincarnation off kills no one: the tribe plays on without a shaman until its last person dies; tribes go out
  only on a 16-turn check** [exe]. See "Tribe-out check: every 16 turns".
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
- **The winged death totem's gift is a squadron of five Angels of Death for the praying tribe, rising out of the
  shattering totem** [exe]. See "The statue angel and its squadron (effect 91)".
- **Formations are 11-unit grid/wedge blocks that march straight; the "patrol points" are placement queues** [exe].
  See "Formations, guard posts and sidestepping".
- **A formation is always exactly one person type - brave, warrior, preacher, ... - never mixed; a "mixed" one is
  several same-type formations marching to the same spot at once** [exe, measured]. See "Formation membership:
  exact type match, never mixed".
- **A formation's leader is just slot 0: slots are given by index, and a drop closes each column up, the block
  keeping its first leader's course** [exe]. See "Formations, guard posts and sidestepping".
- **Routes are planned once per order by a greedy wall-following walker (gentle ground first), shared, at most 23
  waypoints; a refused step side-steps and never replans; failed searches are cached 16 turns** [exe]. See "Route
  planning and following".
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
- **`SPELL_ATTACK` is a queued shaman errand, not an instant cast**: one at a time per tribe, the shaman walks to
  the marker and casts in range; level 10's computer erodes the player's start island with a chain of them
  ([ai.md "SPELL_ATTACK and GET_SPELLS_CAST: scripted casts at a marker (level 10's erosion)"](ai.md)).
- **The `TARGET_*` commands aim the AI shaman's own casts, not attacks**, and `SHAMEN_BLAST` is their period (4 x
  its value turns; 0, the default, switches them off), not a damage value; `DEFEND_SHAMEN` is task 28, a G-key guard
  order for n followers split by the `AWAY_*` shares ([ai.md "Shaman targeting, guards and the base marker"](ai.md)).
- **`SEND_ALL_PEOPLE_TO_MARKER` takes literally everyone, `PREACH_AT_MARKER` is a repeating sermon, and
  `CONVERT_AT_MARKER` is only a target for the get-wildmen task** [exe]: nobody comes home in any of them
  ([ai.md "Rally, preach and convert at a marker (tasks 25, 11, 2)"](ai.md)).
- **A growing hut's occupants come out and build the next size; a repair dispatches nobody** [exe]: idle braves
  join after 256 idle turns or the player sends them ([buildings.md "Who builds the next size"](buildings.md),
  ["Repairs: who rebuilds a damaged building"](buildings.md)).
- **The shaman never melee-scans: on an attack order she only switches to a free enemy priest** [exe], and the
  per-order look radius table was re-read: walking and attacking keep the sight-at-work square, not no look
  ([combat.md "Auto-attack"](combat.md)).
- **A building's attacker walks in to its middle, never becomes an occupant, and pulls its people out one per 32
  turns of the building's own clock** [exe]; empty, it hacks round the middle at a per-type distance; a preacher
  never attacks a building ([combat.md "Attacking a building"](combat.md)).
- **Guards keep their full sight round themselves and fight any enemy, then resume guarding** [exe]
  ([ui.md "Guard the shaman"](ui.md)).
- **A spell cast on a building targets the building, not its door; Lightning burns any non-fireproof building it
  strikes** [exe] ([spells.md "Range"](spells.md)).
- **Housed people keep their own enemy look (full sight, round where they went in) and walk out to fight**
  [exe, measured]: attackers at an occupied hut meet its occupants outside before any pull-out
  ([combat.md "Occupants defending their building"](combat.md)).
- **AI recruits pick the nearest person (Manhattan, wrapped), ties by availability tier then list order; never id
  order** [exe] ([ai.md "Worker selection and building sites"](ai.md)).
- **AI building sites follow a fixed square spiral out from home; SET_BUILDING_DIRECTION limits the side, not the
  facing** [exe] ([ai.md "Worker selection and building sites"](ai.md)).
- **SET_ATTACK_VARIABLE's variable is overwritten later by the running attack (4/5/6/51/52)** [exe] ([ai.md
  "ATTACK, PUT_PERSON_IN_DT and the vehicle tasks"](ai.md)).
- **Each `STATE_*` bit N (internal states 0-20) is the on/off switch of native task N** [exe] (gate 0x4627F0 tests
  tribe+0x59A bit 1<<task): POPULATE_DRUM_TOWER = task 7, BUILD_VEHICLE = 16, FETCH_LOST_PEOPLE / _LOST_VEHICLE /
  _FAR_VEHICLE = 17 / 18 / 19 ([vehicles.md "The STATE_* bits are the native tasks' own switches"](vehicles.md)).
- **`bring_back` gives each vehicle a brave pilot who stays out of the fight; only a retreat (code 52) sends him
  home** [exe] ([vehicles.md "ATTACK_BY_BOAT / ATTACK_BY_BALLOON (task 20's vehicle part,
  0x4CCEB0)"](vehicles.md)).
- **A rider given an order does not get off: he becomes the vehicle's driver and it goes where his order goes**
  [exe] (corrected 2026-12-23, measured: a move keeps him aboard to the end; any other order puts him off near
  its destination, a firewarrior excepted; [vehicles.md "Vehicle passengers given an order"](vehicles.md)).
- **The guard post's ring is a rotating, pulsing 608-unit ring of evenly spaced slots, not an emergent crowd**
  [exe] ([orders.md "Guard posts (the camp fire)"](orders.md)).
- **A shaman aboard casting out of range drives her vehicle to the target** [exe] ([vehicles.md "Vehicle huts: crew
  and wood trips"](vehicles.md)).
- **Flat land has blend 1, so its bigfade row is height + 150; only sea points get blend 0** [exe] ([terrain.md
  "Terrain land colour: the bigfade row and brightness"](terrain.md)).
- **Spell targets are picked on screen, not by distance: the frontmost person sprite under the cursor** [exe]
  ([spells.md "Range"](spells.md)).
- **Every tribe starts with 0 charges; a computer's spells come from its `cpatr` file** [exe] ([economy.md
  "Start"](economy.md)).
- **A whirlwind dissipates on the ground, shrinking from the top** [exe] ([spell-effects.md "Whirlwind
  mechanics"](spell-effects.md)).
- **A refused building plan's message shows only after the refused click, by the pointer, until the pointer leaves
  that cell** [exe] ([buildings.md "Building placement: spacing, facing, footprints, styles,
  add-ons"](buildings.md)).
- **A burning building's fires come from 6 points per shape in objects/shapes.dat and outlive its burn by 8 turns**
  [exe] ([fire.md "A burning building's fire points"](fire.md)).
- **The levelling never both converts and hurts: the site build converts wildmen, the levelling before a shaman's
  rebirth hurts enemies** [exe] ([worship.md "Levelling"](worship.md)).
- **Keymap flag 0x2 = cheat mode only** [exe]: the `,` group numbers, `t`, F6/F7, `a`-held and the Tab+F-keys are
  dead in a normal game ([ui.md "Pause, game speed and cheat-mode keys"](ui.md)).
- **Campaign bonus objectives** [exe]: levlspc2 slot bytes 0-11 hold 3 objectives (objectiv.dat row, reward kind,
  bit); 8 kinds; no on-screen notice ([levels.md "Campaign bonus objectives"](levels.md)).
- **ATTACK's `damage` is a kill score** [exe]: each kill by the force adds 1/2/3/5 by victim type, the force
  retreats when it reaches `damage` ([vehicles.md "The attack's damage budget (task record +0x3A)"](vehicles.md)).
- **Campaign masks carry over from the star map** [exe]: a won level's rewards and discoveries carry into the next
  star-map level; only direct loads take the level header's masks ([levels.md "Campaign bonus objectives"](levels.md)).
- **Multiplayer: the host never waits, and a desync repairs itself** [exe, measured]: late commands land in a later turn;
  every machine keeps a checkpoint every 256 turns and all reload the last agreed one on a mismatch
  ([multiplayer.md "Sync check and recovery"](multiplayer.md)).
- **A computer's standing guard is claimed for good** [exe, measured]: never housed, never put to work, so it stays
  at its marker; housing itself never tests for a route ([ai.md "A standing guard stays claimed"](ai.md)).
- **`HOUSE_PERCENTAGE` counts housing places** [exe]: a computer builds a hut only while its huts, towers and plans
  offer fewer places than that; its population is not looked at ([ai.md "What the computer builds next, and when it
  wants a hut"](ai.md)).
- **Land bridge smoke is small, opaque and steady** [exe]: a 16-pixel sprite per height point per turn, 5 turns
  each ([spell-effects.md "Land bridge smoke"](spell-effects.md)).
- **The hover highlight means "yours, or free"** [exe]: own and neutral models by default, everything once people are
  selected or a spell is aimed; people get corner brackets. See camera.md "Object face shading".
- **`INT_MY_MANA` is the computer's bank as last turn left it** [exe, measured]: unscaled, 0 on turn 0, read-only;
  `INT_M_SPELL_x_COST` is the raw cost, so comparing the two is the engine's own "can pay" test ([ai.md "INT_MY_MANA
  and the spell costs in a script"](ai.md)).
