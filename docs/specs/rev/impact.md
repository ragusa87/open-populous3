# Impact on our specs

Part of the original engine analysis ([index](README.md)).

## Impact on our specs
- **`MARKER_ENTRIES` and `PRAY_AT_HEAD` fill up to a number, ours adds that number** [exe]: people already on guard or
  praying there count, so repeating the command does not pile more on (`ai_guard.rs`, `GameMap::ai_pray_at_head`;
  [ai.md "PopScript's marker/guard commands, confirmed as task 24"](ai.md), [ai.md "PRAY_AT_HEAD (task 26)"](ai.md)).
- **Hover highlight is mostly the reverse of ours** [exe]: the player's own things are highlighted, enemy ones only with
  people selected or a spell aimed; people get corner brackets, wildmen nothing ([camera.md "Object face shading"](camera.md)).
- **Footprints are a trail, not steps** [exe]: one blot a turn at the walker's own position, none for shamans
  ([terrain.md "Terrain shading, footprints, sky and water scroll"](terrain.md)).
- **Lightning's sparks hang still and its bolt forks** [exe]: no fall, no burst, a line to the bolt's start
  ([fire.md "Lightning, from cast to corpse"](fire.md)).
- spells.md "Lightning" / `game_core` `EffectKind::Lightning` ("Lightning, from cast to corpse"): ours kills the
  target cell's people outright on the effect's first turn. The original sets life 0 and person state 44, the
  companion simple blast (radius 5 cells, push 140, up 98, 3 turns) throws the bodies, and they die 17 turns
  later (state 3) wherever they are, a body still in the air included; state 44 skips the life step, so no
  drowning on a sea landing. Draw: one turn carbonized (VSTART 97; the shaman and wildmen are not), then tumbling (VSTART 19) with a smoke puff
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
  the queue is unlimited; the code would admit a head whenever fewer than 5 are inside, but measured
  (2026-12-15, 8 braves on one order) it is one at a time, as ours (`BuildingKind::capacity` 1): the head goes in
  12 turns after the trainee comes out, walks in for ~20 turns, and a person who reaches the door while another
  is inside or entering restarts and queues at the back. The queue hugs the building at 4 spots per cell, moves
  up 2 turns per rank (ours at once), and people already of the output type let the others pass (every 16
  turns); a specialist inside an idle training hut is put out for a brave waiting (ours: neither).
- huts-and-training.md rule 4 (cost / duration per update, paused without mana): the original has no duration;
  the store fills at up to `cost / 32` per pass on every income turn (every 4 turns), two passes for a human
  when no spell charges: 66-68 turns per warrior measured at 3500 and 4375 alike (rule 4's "256-512 turns" is
  too slow). In our ticks (1 tick = 1 turn): a share every 4 ticks.
- huts-and-training.md rule 6 ("kind changes in place, whoever is inside just stays inside"): the original
  replaces the hut with a construction site and sends its occupant braves out as the site's workers (slot order,
  stopping at the first non-brave); the site neither breeds nor grows until built, and nobody is sent back in.
  From 1800 of 2400, one occupant brave fetches a load every 128 turns (rev/buildings.md "Who builds the next
  size").
- Repairs (huts-and-training.md, buildings.md): a damaged building returns to state 1 (no breeding, growth,
  door pull or training until repaired), keeps its occupants and dispatches nobody; idle braves join after 256
  idle turns (cap type +0x16), the player sends braves by clicking it (cap +0x14) (rev/buildings.md "Repairs: who
  rebuilds a damaged building").
- ai-scripts.md "People, buildings and orders" (`ai_send_all_to`, `ai_preach_at`, `CONVERT_AT_MARKER` through
  `ai_spell_attack`): the original's task 25 takes every person but the dying, housed and busy included, to one
  2x2-snapped walkable spiral point; task 11 needs `STATE_PREACH`, more than 4 free task slots and no other
  preach task, walks the nearest eligible preacher there on an attack order and starts a sermon that repeats;
  `CONVERT_AT_MARKER` only sets a one-shot target for the get-wildmen task 2 (rev/ai.md "Rally, preach and
  convert at a marker (tasks 25, 11, 2)").
- combat.md "Spotting" (`spotting.rs`): the shaman looks only on an attack order (cell or person), for a free
  enemy preacher or shaman, and retargets with a self-issued attack round her cell (rev/combat.md "Auto-attack");
  ours has her never look.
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
  texture colour at 32 and up (36 for an up-facing roof, 42 facing the sun; no specular), the shade being `ShadeStart + ShadeRange *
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
- level-format.md "Level 5's winged death totem" and spells.md "Angel of Death" (ours: effect 91 is
  `Reward::Unhandled`): the gift claims the winged death head on its cell, spawns a fully initialised angel of the
  praying tribe 600 above it, shatters the totem while the angel sways, raises it 24 turns, and after an 18-turn
  cruise the angel launches a 5-angel squadron (wingmen copied from their parent, so they share its remaining
  duration and kills) that hunts; nothing in multiplayer. Turn counts at 12 a second: × 10/12 for our ticks. See
  "The statue angel and its squadron (effect 91)".

- `game_core::angel_of_death` (`SPEED` 150, `THROW_SPEED` 40, the victim kept at the angel's x/z): the original
  roams at 160 (closing-in speed too); the throw adds 400 a turn to the victim's velocity along the angel's
  heading, 138 up, then the blown-person physics clips it to 192 per axis (×1.2 per our tick: 230), gravity 32
  and drag 2 a turn (×1.44 / ×1.2 per our tick); the held victim sits at the angel's mouth point 46 lower, never
  below the ground. See "Angel of Death mechanics" (state 40, "Release") and the flight constants table.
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
  ground ahead. The land bridge raises smoke on its points every turn: ours
  is drawn far too large and soft (last bullets here).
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
  ...) - out of scope here, worth a TODO if those are revisited. **Corrected 2026-12-15** (rev/combat.md
  "Auto-attack", byte table re-read twice from the exe): the move (3) and the attacks on a place or person (19,
  28) are in the sight-at-work bucket, not the no-scan one, so `Action::Walking | Action::Attacking => Some(0)`
  does not match: a person on those orders checks its sight-at-work square (its own cell for braves and warriors),
  or its full sight when the group flag 0x20 is set (self-issued attacks, kind 21; a player order's flag is not
  traced). Only kinds 0-2 and 36-39 never scan.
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
- ui-and-editor.md "Panel": the original's panel is 100/640 of the screen (ours: a fixed 204 px), with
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
- archived-plans/main-menu.md "Later slices" (`pop3_format::fenew`, written since): every front-end file reads with
  parsers we have: `SpriteBank::parse` for all 57 `.spr`, the theme palette layout (1024 bytes RGBx, 8-bit) for
  `fepalN`, a 64 × 256 fade table like `Theme::with_fade`, `GhostTable::parse` for `feghostN` (but a symmetric 50 %
  mix, not `ghost::MIX` 0.66), and the background as 307 200 raw indices; lookups ignore case. The original places
  every main-menu and options item centred on x 320 with its text's top at 139 + 30k, the options tabs at 170 /
  320 / 470 (top 420), Direct3D Options at 390, Back at 454. See "Files and widget placement".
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
- ai-scripts.md / `game_core::ai_script`: `SPELL_ATTACK` is a no-op in ours and `GET_SPELLS_CAST` answers
  nothing; the original queues one shaman errand per tribe (walk to the marker, cast in range, walk home) and
  counts every cast per tribe and spell from level start ([ai.md "SPELL_ATTACK and GET_SPELLS_CAST: scripted
  casts at a marker (level 10's erosion)"](ai.md)). Without both, level 10's computer never erodes the player's
  start island.
- ai-scripts.md / `game_core::ai_script`: `[DONT_]TARGET_*`, `TARGET_PLAYER_DT_AND_S`, `DEFEND_SHAMEN`,
  `SEND_SHAMEN_DEFENDERS_HOME` are no-ops in ours, and `SET_BASE_MARKER`/`SET_BASE_RADIUS` are stood in for by
  `AI_BASE_RADIUS_GUESS`; ai-scripts.md calls `SHAMEN_BLAST` a damage value, the original uses it as the period of
  the shaman's fight Blast and targeted Lightning (4 x value turns, our ticks x 10/12) ([ai.md "Shaman
  targeting, guards and the base marker"](ai.md)).
- units.md "Formations" (`formation.rs`): ours gives a joiner the free slot nearest to it and keeps the leader as a
  unit id re-picked closest to its target; the original gives the lowest free slot index, joins only when that slot
  is no farther from the target than the walker (squared distances, 64 slack), and its leader is whoever holds
  slot 0: a drop closes each column up and fills slot 0 from slot 1 then 2, the point waiting (within 72) for the
  new leader ("Formations, guard posts and sidestepping", "Joining and the leader").
- units.md "Pathfinding" (`game_core::path`): ours runs A* and replans from a refused step; the original plans once
  per order with a greedy wall-following walker over gentle ground (210) first, at most 23 shared waypoints, a
  224-per-axis waypoint box, side-steps without replanning, replans only from its last stored waypoint or a failed
  boat leg, caches failed (from cell, to cell) searches for 16 turns, and never plans for attack or guard-post
  orders ("Route planning and following").
- outcome.md "Automatic elimination" (`check_elimination`): matches now (ours used to kill a tribe whose
  reincarnation is off with its shaman and check every tick): the original kills no one (the tribe plays on until
  its last person dies) and checks every 16 turns, counting persons only, housed and vehicle passengers included
  ("Tribe-out check: every 16 turns"). Still differs: a tribe going out sinks its pillars and puts its buildings
  on the fast decay clock (docs/todo/ai.md).
- units.md `Dead` (`unit::REINCARNATION` 467, `REINCARNATION_DROWNED` 332): the original's rebirth comes on the
  468th turn after the death turn on land and the 333rd after a drowning, both measured ("Shaman reincarnation
  timing").
- combat.md "Attacking a building" (`crate::wreck`): the original's attacker walks in to the building's middle
  before pulling anyone out (ours pulls from the door); empty, it hacks round the middle at the type's distance
  (256 huts, 32 tower/wall, 512 temple and training huts; ours `WANDER` 360 for all); a preacher never attacks a
  building (ours hacks) ("Attacking a building").
- units.md "Guard the shaman" (`spotting::sight_now` 0 while guarding): the original's guard keeps its full sight
  (brave, warrior 5 cells square) and resumes guarding after the fight ("Guard the shaman").
- spells.md (spell target on a building): the original aims at the building's own position, not its door point;
  ours misses it with Lightning ("Range").
- combat.md "Attacking a building" / spotting (`spotting::sight_now`: inside a building, no look): the original's
  occupants keep their full sight round the spot they went in at (brave, warrior 5 cells square) and walk out on
  their own attack, one per 4-turn phase; attackers meet them outside before any pull-out ("Occupants defending
  their building").
- ai-scripts.md / `game_core::ai` worker picks: ours in id order (and 18 cells for the preacher); the original the
  nearest by availability tiers, with a 9-cell shortcut ("Worker selection and building sites").
- ai-scripts.md / `ai_place_building`: ours 48 random cells within 8, facing 0; the original a spiral of up to 2000
  / 3500 tries, a direction gate, a route test, a water check for boat huts, a random facing, and the 2 nearest
  braves as builders (ours up to the crew) (same section).
- ai-scripts.md SET_BUILDING_DIRECTION: was "facing (?)", is the site-side gate (same section).
- ai-scripts.md VEHICLE_PATROL (`VehiclePatrol`): ours loops the route with any parked vehicles; the original
  recruits firewarriors and drives the route once ("ATTACK, PUT_PERSON_IN_DT and the vehicle tasks",
  rev/vehicles.md "VEHICLE_PATROL (task 27, 0x4CF970)").
- `ai_garrison.rs`: the original takes firewarriors or preachers only (nearest of either), one tower per sweep,
  putting out a brave, warrior or spy inside; ours firewarriors, then warriors, then preachers, every tower with
  room (rev/ai.md "Rally details, the wildmen task's start check, the drum tower garrison, the flyby tooltip").
- `ai_vehicles.rs` build: the original caps at population / PEOPLE_PER_* (0 = never); ours 2 per hut
  (rev/vehicles.md "Building vehicles: STATE_BUILD_VEHICLE (task 16)").
- `Voyage`: too few vehicles drops the attack (code 6) in the original, ours walks the rest; ours reads bring_back
  as "vehicles return", the original brings anyone home only on a retreat; EMPTY_AT_WAYPOINT, DONT_USE_BOATS,
  DONT_GROUP_AT_DT are read once per ATTACK then reset to 0 (rev/vehicles.md "ATTACK_BY_BOAT / ATTACK_BY_BALLOON
  (task 20's vehicle part, 0x4CCEB0)").
- `flyby::tooltip_at`: ours searches 6 cells; the original reads only the exact cell (rev/ai.md "Rally details, the
  wildmen task's start check, the drum tower garrison, the flyby tooltip").
- `WildHunt`: ours has no route check; the original, with no owned vehicles, needs a route from the shaman (same
  section).
- terrain shading (`shading::general_slope_blend`): ours gives flat cells 0; the original gives flat land 1,
  lifting its bigfade row by 75 ("Terrain land colour: the bigfade row and brightness").
- units.md side-steps (`steer::SIDESTEP_HOLD` / panic `DETOUR` 4 turns): the original holds `(count+1)*(k/2+1)/2`
  turns, up to 147, and a block after 64 clear walk turns replans (rev/orders.md "Formations, guard posts and
  sidestepping").
- buildings.md "Camp fire" (`campfire::RING` 400 with 16 points): the original 608, n evenly spaced rotating slots;
  `campfire::SCATTER` 768: the original runs 12 turns at walk speed on a random heading ("Guard posts (the camp
  fire)").
- `work::CREW_AROUND` 384 outside the walls: the original 128 round a point 512 / 1280 off the hut ("Vehicle huts:
  crew and wood trips").
- `Unit::ride_to_cast` waits aboard; the original's shaman drives the vehicle to the target (same section).
- spells.md "Angel of Death": the original's 42 sparks on a turning globe (rev/angel-of-death.md "Opening cast: the
  spark globe"); ours 36 sparks born one by one.
- spells.md "Fire lengths": the original's ground fire 24 turns (Lightning) / 22 (Firestorm), a burn cell lights no
  bare-ground fire; ours 9 turns (rev/fire.md).
- spells.md Earthquake: the original sinks a half-disc tied to the fissure roll; ours the full disc (rev/fire.md).
- spells.md Flatten: sparkles turn 91/2048 a turn in the original, ours 64/2048 (rev/spell-effects.md).
- spells.md Whirlwind: while dissipating the original's segments sit 90 lower (rev/spell-effects.md "Whirlwind
  mechanics").
- spells.md "Spell book": computer tribes start full in ours; the original at 0 charges with the `cpatr` mask
  (rev/economy.md "Start").
- Spell target: ours a person within a quarter cell of the click; the original the hovered sprite's id
  (rev/spells.md "Range").
- buildings.md (`unit::JUMP_TICKS` 3 + 10): the original's jump is 3 wait + 4 jump + 1 pull = 8 turns (about 7 of
  our ticks) (rev/buildings.md).
- `Building::fire_points` guessed: the original reads shapes.dat +0x1A, 6 x (x, mult, z) in 32-unit steps from the
  grid corner, fires of 135 turns, not 127 (rev/fire.md "A burning building's fire points").
- `Unit::bred` star: the original at the hut's door, hfx 1441-1448, 16 turns; ours 8 turns on the brave
  (rev/buildings.md).
- `hut_growth` pre-gather: the original drops the load at the door, ours keeps it in hand; `wood_search_rank` ring
  order: MWSEARCH from the side opposite the door (rev/buildings.md "Who builds the next size").
- `GameMap::sweep_levelling`: the original sets the flags per spawner (ours both always) and burns trees, plants
  and wood piles with no wood test (rev/worship.md "Levelling").
- Client `discovery.rs` glyph: the original untinted, not `INK`; Shield 414, Bloodlust 415 (rev/worship.md).
- `placement::refusal`: the original shows it only after a refused click, cleared when the pointer changes cell
  (rev/buildings.md "Building placement: spacing, facing, footprints, styles, add-ons").
- buildings.md "Towers": the coverage shape, who answers and the moved alert are now [exe]; coverage is the disc
  dx^2+dz^2 < (R+1)^2, ours one cell short (docs/todo/ui.md) (rev/ui.md "Call to arms: who answers").
- ai-scripts.md / `GameMap::ai_record_sortie_damage`: the original counts kills x the victim type's value (brave 1;
  warrior, preacher, spy 2; firewarrior 3; shaman 5), not hit points or building wear (rev/vehicles.md "The
  attack's damage budget (task record +0x3A)").
- `spell_book.rs`: in a star-map campaign the player's spells, buildings and vehicles come from the campaign's
  carried block, not the level header (rev/levels.md "Campaign bonus objectives").
- Native tasks 18/19 (`FETCH_LOST_VEHICLE`, `FETCH_FAR_VEHICLE`): not implemented in ours (rev/vehicles.md
  "FETCH_LOST_VEHICLE (task 18, 0x4CA320)", "FETCH_FAR_VEHICLE (task 19, 0x4CAAC0)").
- outcome.md / `Tribes::teams`: ours groups allies through a third tribe and counts an alliance declared by one side; the
  original needs every pair of survivors allied both ways to win together (rev/multiplayer.md "During the match").
- multiplayer.md / `Schedule::ready`: ours runs a tick only once every player's turn is there, so one slow peer stops all;
  the original's host never waits (rev/multiplayer.md "Turn exchange").
- multiplayer.md / `GameMap::checksum`: a mismatch has no follow-up in ours; the original reloads the last agreed
  checkpoint (every 256 turns). Our hash covers the whole state, theirs one byte of the random generator
  (rev/multiplayer.md "Sync check and recovery").
- `ai_guard.rs` / `GameMap::ai_send_guards`: a group that only stands is given a plain move and is then a free idle
  brave. On level 1 `ai_house_a_person` sends red's guard by the pyramid to a hut across the water at turn 255; it
  is stranded and dies. The original keeps such a guard claimed for good (rev/ai.md "A standing guard stays claimed").
- `ai.rs` / `ai_next_building`: ours wants a hut when `population + 2 >= room`; the original when its housing
  places are fewer than `HOUSE_PERCENTAGE`, whatever the population, and after the training and vehicle huts, not before.
  On level 1 ours looks for a hut site from about turn 1700, the original never. The training order also differs:
  warrior, spy, temple, firewarrior (ours: warrior, temple, firewarrior, spy). rev/ai.md "What the computer builds
  next, and when it wants a hut".
- `sparkles.rs` / `bridge_puff`: ours is one soft, see-through disc per cell, growing from 0.55 to 1.1 cells, at a
  random place, replaced every 2 turns, only on cells still moving. The original: one small opaque sprite (16
  pixels, 0.18 cell at our `units::PIXEL`) per height point per turn, 5 turns long, on the point itself, until the
  effect ends. rev/spell-effects.md "Land bridge smoke".
- `ai_script.rs` / `ScriptEnv::int_var`: `INT_MY_MANA`, `INT_<colour>_MANA` and `INT_M_SPELL_x_COST` fall to the
  "own token id" default: the mana is always 1048 and Lightning's cost 1051, so a test of enough mana for a spell
  always fails. The original: the tribe's bank and the spell's cost. Fix both together: with the mana alone, nearly
  every such test would pass. rev/ai.md "INT_MY_MANA and the spell costs in a script".
- `mana.rs` / `ManaPool::distribute`, computer branch: the whole `debt` comes out of `bank`. The original first takes
  up to half of it back from the buildings that are training, as ours does for a human (`production::take_back`).
  rev/economy.md "Mana distribution and cast cost".
