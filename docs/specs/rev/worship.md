# Prayer and reincarnation sites

Part of the original engine analysis ([index](README.md)).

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
All triggers are skipped while the "landscape shaping" flag is set. That flag is Forge World, a multiplayer start
phase (rev/ai.md "Global idle and push switches", Forge World): it never comes on in a single-player level.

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
type 3: on the turn it would fire, the countdown +0x9E is set to 51 and the head's "fired" animation starts; the
        countdown drops by 1 that turn and every turn after (the firing tail runs every turn, the counting only
        every 4), and the trigger fires when it reaches 0: 50 turns after the ready turn (0x4FBA15-0x4FBA99)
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

### Smoking ground, and what a script can do about it [exe]
Traced 2026-12-29. Nothing in the engine knows a "smoking hole": it is low ground, some smoke effects a trigger reveals, a
script that watches the ground, and an ordinary Volcano effect (type 15) on another trigger.

**The smoke** (class 7 effects, placed in the level as targets of a trigger, so nothing shows until it fires):

| Effect | Drawn | Life |
|---|---|---|
| 0x4F firestorm smoke | hfx 1369-1380, looping | none set: it stays until deleted |
| 0x4B building smoke, part | hfx 1385-1400, one puff of 16 turns, then hidden; each hidden turn has 3 chances in 16 to puff again | stays until deleted |
| 0x55 swamp mist | hfx 1574-1583, from a random frame | stays until deleted |

They only draw: no harm, no effect on the ground, no link with its height. They go on smoking on ground that was filled.

**`DELETE_SMOKE_STUFF x z radius`** (0x4F1ED0): on the (2 x radius + 1)² cells around the point (x and z count two per cell),
deletes every effect of types 0x42 (smoke cloud), 0x4B, 0x4F and 0x55, whoever placed it: the mist of a real swamp ground
dressing in reach goes too. All vanish at once, except 0x4F, which plays its last 16 turns (hfx 1369-1384) first.

**`GET_HEIGHT_AT_POS marker $v`** (0x492920): the height of one point, the corner of the marker's cell, as it is this turn. No
average, no neighbours, sea reads 0 or less. "Filled" is therefore whatever the script compares it with.

**`TRIGGER_THING marker`**: asks the first trigger on that cell to fire ("Level triggers" above); a Volcano among its
targets starts centred on its own place in the level, the full spell effect with no shot and no shaman
(rev/spell-effects.md "Per spell", 16).

**Level 21** as behaviour: several low places start smoking one after another as the game goes on, not all at the start.
The script remembers the height of each at the start and keeps comparing. Any change at that one point, up or down, by whatever
did it, saves the place for good and its smoke goes. If nothing changed by that place's own deadline, a **Volcano** goes up
there, at one of them with an explosion for show, a message lets the player look at it, and the smoke goes. Each place does this
once at most. Beside the first one stands a stone head that levels the ground when prayed to, and using it up counts as
saved.
- The clocks run from the start of the level, one per place, and are not shown.
- The volcano is the ordinary one: rumbling first, then the cone, the buildings near it destroyed, people of any tribe set on
  fire, lava and fireballs. After it a cone stands where the low ground was, with no smoke.
- The **Earthquake** the player remembers is on this level too, but apart from the smoke: the script sets one off at a fixed place
  again and again, and has Lightning strike here and there in turn, whatever the player does. It also raises volcanoes with no
  smoke before them, on other events.
- Check: on that level, raising the ground slightly at a smoking place before its time stops its smoke within a few seconds and
  no volcano comes there; leaving it alone brings one volcano there, and never a second.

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
a trigger target, this first head rises out of the ground too. The script fires that marker from a periodic block
once its opening steps are done, long past the level's first 2 turns, so the first head rises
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
camera; a spell's glyph flies to the screen centre and on to its panel button. Traced statically, then checked
live 2026-12-15 (the last bullet of this list); addresses in "Reference".
- **Timing is per drawn frame**, not per game turn: every stage length, speed, spin and fade below advances once
  per frame (the driver runs from the draw loop), so the cinematic is faster on a faster machine. While paused it
  stops moving but is still drawn. Frame counts are given as such; seconds depend on the frame rate.
- Kind of reward: building (2) -> the building cinematic, plus the sparkle burst; spell (11) -> the spell
  cinematic, plus the sparkle burst; anything else (mana) -> a swirl of sparkles only (0x4815A0, not traced here).
- **Start point**: the discovery's screen position (the icon over the vault) if it is drawn inside the 3D view;
  otherwise the centre of the minimap [measured].
- **Target**: the centre of the reward's panel button, from the panel layout (fractions of the screen size): a
  building's slot is building table `+0xE` (huts 2, drum tower 3, temple 4, spy 5, warrior 6, firewarrior 7, boat
  hut 8, airship hut 9, guard post 10); a spell's is the panel slot holding that spell. The game switches the side
  panel to that page first (building page, spell page) so the button is on screen.
- **When the flight reaches the button** (stage 4 of either cinematic), the discovery's 82-turn countdown is cut
  to 1: the reward lands the turn after the animation arrives, not 6.8 s after the vault fired. At the end the
  panel's hold counter (0x98F74C) is set to 4, but only recorded-command playback counts it down (0x4B3920), so
  nothing visible follows in play [measured].
- **Checked live 2026-12-15** [measured], level 1, its own dormant discovery triggers fired, the three cinematic
  structs (building 0x986BA0, spell 0x98C5A8, swirl/burst 0x988A88; live byte `+0xE`, stage index `+0xF`,
  frame-in-stage `+0x4`, start/current point `+0/+2`) sampled every millisecond with the turn counter:
  - The stage counters step once per drawn frame, unrelated to the 12-a-second turn: 1.16 frames a turn in one run
    (12 fps), 1.56 in another (18.5 fps); two steps inside one turn and none in another both happen. Building:
    126 frames (stages reached frames 19, 23, 31, then stage 4 counted 1-41, jumped to 91 and ran to 101: the
    "every face flying, end about 10 frames later" exit). Spell: about 40 frames. At 30 fps that is about 4.2 s
    (50 turns) and 1.3 s (16 turns). Nothing in the exe pins a rate; the sparkle burst also took 24 frames.
  - The spell flight's arrival cuts the countdown: granted 31 turns after the clone, not 82. The building run at
    12 fps was slower than 82 turns: the reward was granted at clone + 82, before the flight reached the button
    (about 24 turns later). Whether the building path's cut (0x988AE3) works was not seen in time.
  - Out-of-view start: (100, 96) at 1280 × 960 and (125, 120) at 1600 × 1200, the centre of the minimap widget in
    the top-left corner at those sizes.
  - The hold counter 0x98F74C read 4 from the end of the first cinematic to the end of the session, through the
    next cinematic.
  - Not checked live: sound 0xCE's stop (no audio in the rig), the burst's trails and heading, the mana swirl.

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
sprite = the spell's reward glyph (spell table +0xE, 0x484870): hfx0-0.dat (bank 0x9910E8, the effect sprite
       bank) 1057-1073 for spells 1-17, 1056 for 18, 414 Shield (19), 415 Bloodlust (20), 1074 Teleport (21) -
       not the panel tile's glyph (+0x10: 354-371 and their faded/bright copies, Shield 408, Bloodlust 411);
       drawn as one rotated, scaled quad (0x47E070, flags argument 0), its own pixels in the sprite palette,
       untinted: these indices are outside the alpha ranges (1090-1499, 1538-1592), so no tint table applies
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
| 5 burn cell | 9 | on its first turn (0x50C510) sets every unlit flammable scenery on its cell alight (type flag 0x20: trees, plants, wood piles), then deletes itself whatever it found: it lives one turn (corrected 2026-12-23, not "each turn"); placed on the trees around the totem, so praying burns them |
| 39 explosion 2 | 21 | cosmetic: hfx 1108 at ground height, 12 turns, sound 0xB2, a light; no damage |
| 91 statue to AoD | 5 | claims the look-5 (winged death) head on its cell; spawns a fully initialised angel of the effect's tribe (the **praying** tribe with `CreatePlayerOwned`) 600 above it, facing away; the totem shatters 2-3 faces a turn while the angel sways (sound 0xC5 every 4 turns), then sound 0xB2 and 24 turns of the angel rising; the angel then cruises 18 turns and launches a 5-angel squadron (raw 12) before hunting; no head on the cell: a lone angel at the effect, effect ends; multiplayer: nothing (rev/angel-of-death.md "The statue angel and its squadron (effect 91)") |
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
- "A prison exists" is one global, the prison unit pointer (`0x8922E8`): cleared at level start, set by the
  per-turn recount for a building of type 19 (`0x4ECF9E`), cleared when it goes (`0x42C8FF`). The Lightning check
  (`process_lightning_bolt`, `0x512011`) and `IS_PRISON_ON_LEVEL $v` (`0x499960`: `$v` = 1 while it is set, else
  0) both read it. One prison per level in practice; with two, only the last one counted is seen (unverified).
- In level 15 the prison belongs to a computer tribe and the player's shaman starts on it, so the player frees
  her by wearing down an enemy building as usual. The computer's script (behaviour only, per AGENTS.md): it
  guards marker groups and shields its guards from time to time; while the prison stands a countdown runs, and
  when it ends with her still inside, it takes the player's controls and sends its own shaman to cast Lightning
  (`SPELL_ATTACK`), the execution above; her death loses the level. Breaking the prison first stops the countdown
  and releases its guards; so does casting Volcano (counted with `GET_SPELLS_CAST`), which also fires a trigger.
  Engine pieces this needs: the imprisoned state and the Lightning rule above, `IS_PRISON_ON_LEVEL`,
  `SPELL_ATTACK`/`GET_SPELLS_CAST` (rev/ai.md "SPELL_ATTACK and GET_SPELLS_CAST: scripted casts at a marker
  (level 10's erosion)"), the marker guards and `CLEAR_GUARDING_FROM` (rev/ai.md "PopScript's marker/guard
  commands, confirmed as task 24").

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
               scenery whose type flags (0x5A79C4) have 0x20 but not 0x200, not already lit (+0x90 bit 0x4):
                                                           a burn cell (7/0x05) of the effect's tribe
               effect 7/0x12:                              deleted
             each sparkle steps 91/2048 of a turn round the site (16°) and 160 outward (ring radius
             capped at 2048, 4 cells), and drops one "small sparkle" (7/0x3D) where it stands
after 20 ring steps: clear the busy bit (tribe+0x93D bit 0); the effect and its 32 sparkles go
```

**The two flags** (effect `+0x76`, read 2026-12-23): bit 0x1 (convert wildmen) is set by 0x50C820, bit 0x2 (hurt
enemies) by 0x50C830, each right after the effect is created, by its spawner:

| Spawner | Flags | So |
|---|---|---|
| the shaman's build/rebuild order (order kind 18, its state 2, 0x433D58) | 1 | wildmen converted, enemies untouched |
| the level-start site rebuild at the shamans (0x41C58D, "landscape-shaping mode start and end") | 1 | the same |
| the RC intro's ground phase (0x41C2DA) | none | neither (and a no-op when the tribe's busy bit is already set) |
| a dead shaman's spirit, 5 turns before its 300-turn hidden wait ends (0x502D51), when the tribe has no living shaman (`+0x89D` 0) and still has people (`+0x91D` != 0) | 2 | enemies on the site panic and lose half their `LIFE`, no wildman converted |

So no levelling does both: the site build converts, the levelling that comes just before a shaman's rebirth hurts.

**Which scenery burns** (type flags at 0x5A79C4, 24 bytes a type, exe table): 0x20 is set for trees 1-6, plants
7-8, the fire 10 and the wood pile 11; the fire is excluded by its 0x200. So every tree and plant on a levelled
cell, and every wood pile, gets a burn cell, with no test of its wood, unless already burning.
The burn cell lights them on its first turn and is gone (gift effects, "Worship: ... gift effects").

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
