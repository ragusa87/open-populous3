# Praying at vaults and totems (done; rewards beyond spells and buildings only logged)

Pyramids of knowledge (vaults, building 18) and totems (scenery 9) give their tribe a reward once prayed at long
enough. What each one gives, and how long, comes from the level's trigger on its cell (level-format.md "Vault of
knowledge and its reward", "What triggers stand on").

Tags: **[files]** decoded from the levels, **[player]** how the game plays, as told by someone who played it,
**[ours]** a choice made here, to check in the game.

## Shared: the prayer gauge
Traced in full, rev/worship.md "The gauge" ([exe]); implemented as described there, `game_core::gauge`.
- One gauge per place and per tribe (the original has one per trigger, driven by whichever tribe has the most
  prayers; our per-tribe choice for contested totems is covered below); it fills while that tribe prays there.
  Full at `PrayTime × TriggerCount²` [exe]; then the reward is granted.
- The gauge only moves every 4 turns, not every turn [exe] (`gauge::RHYTHM`, an `Every::new(4)` at phase 0).
- The gauge fills at full speed (`TriggerCount²` an update) with `TriggerCount` people praying. Fewer pray slower,
  each missing prayer dividing the speed by `(TriggerCount − n + 1)²` with `n = min(praying, TriggerCount)` [exe].
  A totem of 8 (`PrayTime` 64): 8 praying 100 %, 7 25 %, 6 about 11 %, 5 about 6 %, 4 about 3 %, 1 about 1.6 %.
  In integers, the original's own units: the gauge counts `TriggerCount²` steps per `PrayTime` unit and gains
  `TriggerCount² / (TriggerCount − n + 1)²` an update, rounded down (a lone prayer on a totem of 8 or 16 still
  gains 1 step an update; 2 of 5 gain 1 of 25, 4 %). Done: `game_core::gauge` (`unit`, `full`, `gain`, `step`,
  `RHYTHM`), used by both the totems and the vaults (a vault needs one shaman: 1 step per `PrayTime` unit).
- Nobody praying: the gauge drains **linearly**, the same `TriggerCount²` an update it gains at full speed,
  whatever the totem needs or how full it is [exe].

## Sandbox
Sandbox > Worship (`POP3_START=sandbox-worship`, `GameMap::sandbox_worship`): south of the player's site a
neutral pyramid of knowledge teaching the temple, its door facing the shaman; north a row of totems, one of each
look (`TotemKind::ALL`: totem, winged death totem with its bird, prayer totem, stone head, the three totem poles,
the four of them the levels' scenery 9 actually use are the stone head, the stone totem, the winged death totem and
one totem pole, picked by the trigger on the cell: rev/camera.md "Scenery looks: plants and prayer heads"), and 8 of the player's braves in front of them.
Totems (`game_core::totem`, client `totems.rs`): their original objects with animated flames, or stone blocks
without the original files. The stone totem gives once (`occurrences` 1), to show it turning, sinking and gone;
the others give again and again. Each asks for something else: one unit; the shaman with an
Angel of Death (the winged death totem); 6, 8, 2 units; the shaman; 4 units (`map::SANDBOX_TOTEMS`).

## Totems (scenery 9)
Without the original's models each look has one of our own [ours], built in code from flat-shaded solids (`totem_kit.rs`): rings of
stones under a gold cap (the one that turns), a dark bird on a pole, a slab with a niche, a heavy-browed head on a pedestal, three
painted poles. Each is lower than its look starts under the ground when a trigger raises it, so nothing shows before.

- Praying (done: `game_core::worship`): a click on a totem sends the selected units that may pray there
  (`GameMap::totem_orders`: the shaman only for a shaman-only totem, else the followers and the shaman; none
  at an exhausted one). Each walks to a free spot around it and prays (`Action::Worshipping` with the totem's
  centre, the prayer pose). `Totem::queue` keeps them in the order they started; each tribe's first
  `prayers` count. Each tick (`GameMap::tend_totems`) each tribe's gauge (`Totem::gauges`) fills on the soft
  curve with its counted prayers and drains linearly without any (`gauge::step`). Full, the tribe gets the
  totem's gifts (`Totem::gifts`, logged in `GameMap::granted`), its gauge starts again; once it gave
  `occurrences` times (0: no limit) its prayers are sent away (stop) and it takes no more. A negative
  `NumOccurences` gives once and leaves it standing, disabled (`Totem::disabled_after`); the first gift of one
  still in use adds `InactiveTime / 4` to its `PrayTime`; a shaman's trigger (type 3) gives 50 turns after its
  gauge fills (`Totem::firing`); `PrayTime` 0 is a walk-in, set off by presence alone (`Totem::walk_in`)
  (level-format.md "Triggers in the game", rev/worship.md "Level triggers: walk-in, timed, tribe gone, firing and
  re-arming").
- Contested totems: one gauge per tribe (ours; the original has one per trigger, driven by the tribe with the most
  prayers), but the gifts are shared: `NumOccurences` counts across all tribes, so a one-gift totem rewards only
  the first tribe to fill its gauge. Once reached by any tribe, the totem sinks for everyone and every tribe's
  prayers are sent away (`Totem::given`/`is_exhausted`; test
  `two_tribes_contest_a_totem_the_first_to_fill_wins_the_gift_and_both_are_swept_once_exhausted`).
- Each totem carries a stable id (`TotemId`, `GameMap::add_totem`, the same `new_id_of` convention as
  buildings and units), and `Order::Worship`/`Action::Worshipping` address it (or a vault, by its stored
  corner) through a `WorshipAt` payload rather than a bare world point: `GameMap::go_worship` resolves the
  exact totem an order named by that id, never by re-deriving "which totem" from a shared position. This is
  what makes the level 23 same-cell case below actually resolve to the totem an order was sent to, not just
  whichever totem happens to live at that point first (`worship.rs`'s
  `two_totems_sharing_one_point_are_each_reachable_by_their_own_id`). `game-net` encodes `WorshipAt` with a tag
  byte (0 vault corner, 1 totem id). The client's `TotemView` still keys by the `Vec` index, not the id (not a
  bug: rebuilt on any map change).
- The stone totem (object 1, "Totem rocks" in objects.md) [player]: its rock layers are out of line on purpose
  (each turned about 20° from the one under it). Once completed, every slab's bottom ring turns about the
  centre axis (the way object 3 turns it) until it is turned **64°** from object 1 [player, picked with a slider;
  object 3 is at 19.6°, straight], its radius going to object 3's; then, once it has given every time it can (`occurrences` > 0 and all given), it
  sinks slowly under the ground, giving off smoke, and disappears: removed from the map once sunk, its cell
  free again [ours]. After a completion that is not its last (or with no limit) it snaps back to its fresh pose
  at once, no reverse turn and no smoke: a shaman's trigger (type 3, turning while it waits out `FIRE_DELAY`) one
  turn after its gifts [exe, rev/worship.md "Worship: totem re-arm, head damage, gift effects, cinematic, prison"],
  any other once turned [ours]; a negative `NumOccurences` leaves it turned (`totems::turn_fraction`). Our own model (rings of stones) does the same.
  - The turn, chosen for now from side-by-side tests (local HTML previews of the original model, not kept):
    every slab's bottom ring turns together, smoothly (eased in and out), by 64° plus one full turn (424°) over
    2 s [ours]; only the bottom rings move, so the slabs twist through themselves while turning.
  - The sink, as the original [exe] (rev/worship.md "A totem a trigger creates rises out of the ground", "Going
    underground"), for every look: from the turn the last gift is given (the used-up trigger deletes itself, which
    removes its head), during the stone totem's turn, no hold, 3 units a turn down to 700 / 600 / 550 deep by look
    (234 / 200 / 184 turns, 19.5 / 16.7 / 15.3 s; `Totem::ticks_sunk`, `sunk_depth`, `sink_ticks`), the winged
    death totem after 128 turns, the rock-rise sound 0x9F as it starts and every 32 turns (`audio_cues::rise_beats`),
    shaking the buildings round it (`Totem::moving`); with dust bursts (7/0x33, the reincarnation pillars' dust)
    where the model meets the ground, as while a woken totem rises. A script's `REMOVE_HEAD_AT_POS` starts the same
    sink at once.
  - Dust (same section, "Dust while rising and sinking"; client `ground_dust`, one shared effect: 7/0x33's
    20-turn burst, hfx 1160-1179, a soft cloud of ours without the original files): at the model points just under
    the ground line, up to 2 new bursts a tick, one per 128-unit square, worked out for the whole motion from its
    start tick (`ground_dust::schedule`); for every look's rise and sink (in place of the smoke puffs), and one
    burst per reincarnation pillar the tick it is built. The original draws the burst at ground − 112; the sprite's
    anchor is ours (its centre).
  - Other ways tried or worth trying, to revisit against the game: the slabs turning one after another, bottom
    up or top down; the whole slabs spinning as blocks (1-3 turns) while their rings ease to 64°; more full turns
    of the rings (2 or 3, over a longer time); spinning fast and slowing down into place; overshooting 64° and
    springing back; a ratchet of short clicks (4 × 16°) with pauses; a rumble (the totem shaking) while it sinks.
  Done: the timeline is in the simulation (`Totem::since_given`; `TURN_TICKS` 2 s for the turn, the sink above;
  `Totem::is_gone`: sunk for good. It stays in `GameMap::totems`, so the indices views, hover and tooltips
  hold stay put, but nothing finds it any more: `totem_at`, orders, placement, vehicles, tooltips and the stone
  heads' nod all skip it. Dropping it from the list instead made a sunk head reappear: its view then posed
  another totem, or a stale one); the client poses the rings from objects 1
  and 3 (`totems::twisted`, `turn_fraction`, eased and smoothed between ticks), lowers the body by its depth
  (`totems::sink_depth`, smoothed between ticks) with its dust and hides it once gone. The generated stack of blocks turns its
  blocks above the base by the same amount.
- While it turns and sinks (its slots all used: exhausted) no unit can be sent to it [player]: done, an
  exhausted totem takes no order (`GameMap::totem_orders` gives none, `Order::Worship` there does nothing) and
  sends away those still praying.
- The stone head (object 82) [player]: its head nods while its trigger is still active (not exhausted,
  `totems::nods`; the original holds it on its first frame once inactive [exe]): it tips forward and back
  about a horizontal axis through its neck. Chosen from a side-by-side test of four nods ("A, gentle"): the head
  is every face above the pedestal (all its points at height 324 or more); it turns about the horizontal axis
  across the face's direction, through the top of the pedestal (height 324, centre axis), by `6° * sin(2π t / 1.6 s)`
  (±6°, one nod every 1.6 s, smooth both ways). Done: `totems::split_head`, `nod_angle`; our own model
  (`totem_kit.rs`) nods the same way.
- The other looks do not move. The original [exe]: the stone head morphs between two tilted key frames (objects 83,
  84, 16 drawn frames a nod; ours turns the head instead); the totem pole swings one part (188/189) only while its
  trigger is active and prayed at (not done); the winged death totem is static. Also not done: the head's sound
  0xC1 per nod, and the original scales (150 for the head, 160 for the others).
- Gifts (`totem::gift`, from the trigger's targets; a thing a trigger targets is created when it fires, not at
  level load, rev/fog-of-war.md "Fog of war" "Totems and other level hooks"): a spell (`Reward::Spell`, a "once"
  discovery `Reward::OneShot`: one more cast, `worship::one_more_shot`), a building discovery (a "once" one
  `Reward::OneShotBuilding`: placeable until one is placed, `BuildBook::give_once`), mana
  (`Reward::Mana`), a fog area (`Reward::RevealFog`, effect 81); an effect a spell makes too (`Reward::Cast`:
  `GameMap::release` for the tribe, no shaman, mana or range needed, at the effect's place - 12 ghost army, 13
  invisibility, 15 volcano, 16 hypnotism, 17 lightning bolt at its stored target, 18 swamp, 19 angel of death, 20
  whirlwind, 21 insect plague, 22 firestorm, 23 erosion and 31 flatten on the nearest height point, 24 land bridge
  from its cell to its stored target cell, 26 earthquake, 30 lightning, 73 convert wild, 86 armageddon); effect 5
  burn cell (`Reward::BurnCell`: what burns on its cell catches fire, once as it is released, as the original's,
  which lights its cell's trees, plants and wood piles on its first turn and is gone [exe]; level 9 puts them on
  the trees round a totem); effect 39
  explosion 2 (`Reward::Explosion`: cosmetic, a 12-turn burst, no damage); effect 92 (`Reward::FillSpells`: every
  spell the tribe knows at full charges, a computer tribe's bank at `MAX_MANA`, rev/worship.md "Worship: totem
  re-arm, head damage, gift effects, cinematic, prison"); effect 88
  teleport (`Reward::Teleport`, `GameMap::teleport_shaman`: the tribe's shaman leaves any vehicle and is there at once, dropping in from a cell up, whatever she was doing - no cast jump an order could cancel; the puff is not drawn yet; in the original it is the shaman of the effect thing's owner, with a 9 × 9 puff spray where she stood, and she leaves any vehicle first [exe]. The tutorial's shaman-only stone heads use it); a stone head or a trigger (`Reward::WakeTotem`:
  the totem on that cell starts `dormant` - hidden, not hoverable, nobody may pray at it - and rises: the
  tutorial, levels 10, 20 and 23 chain their heads so; in the original it rises out of the ground at 3 units a
  turn from 700 (stone totem), 600 (stone head) or 550 (other looks) deep, 15-20 s, the winged death totem after a
  128-turn wait, the rock-rise sound 0x9F every 32 turns of the rise, rev/worship.md "A totem a trigger
  creates rises out of the ground"; ours too, `totem::Rise` (depth by look, 3 a tick, the winged death totem's
  wait, none in the level's first 2 ticks), drawn under the ground (`totems::rise_depth`), the sound every 32
  ticks; it may be prayed at (its gauge filling) as soon as it starts rising [ours], but nods only once up [guess]. The whole model rises as one: a stone head's
  nodding head (`totems.rs` `NodPivot`) goes up with its pedestal. Seen in the tutorial: the first head (115, 20)
  rises when the script's marker trigger creates it, and praying at it raises the other three. The
  damage pass on the buildings round it too (`GameMap::head_shake`/`head_risen`), rev/worship.md
  "Worship: totem re-arm, head damage, gift effects, cinematic, prison": while a head rises or sinks, every 32 turns
  each building cell of its 3 x 3 takes a quarter of the building's wear limit (a building on several cells once per
  cell); its rise done, a full limit per cell, the plans there deleted, what burns there set alight, ground fires
  there put out); a person, a
  finished building or a vehicle (`Reward::Person`, `PlaceBuilding`,
  `Vehicle`: not placed at load; the thing's owner, or the tribe the gift goes to with `CreatePlayerOwned`; a
  building placed without levelling its ground, ours). Effects 0x4F, 0x4B and 0x55
  are a smoke that stays there until a script's `DELETE_SMOKE_STUFF` (`Reward::Smoke`, `ground_smoke.rs`, client
  `ground_smoke.rs`; rev/worship.md "Smoking ground, and what a script can do about it"), drawn as our own puffs in both
  modes: a column that ends with its puffs over 16 turns, one puff at a time, a low pale mist. A real swamp's own mist is
  not touched by the command [ours]. Anything else is `Reward::Unhandled { kind, model }`,
  only logged: effect 83 (its meaning not in the docs, todo/buildings.md). Effect 91 is the winged death totem's angel
  (`Reward::StatueAngel`, level 5's type 5 trigger; spells.md "Angel of Death"). Effect 90 raises a sunken island
  (`Reward::RaiseIsland`, buildings.md "The sunken island").
  The Worship sandbox's totems give one cast of a spell, mana, or (the winged death
  totem) its angel (`map::sandbox_gift`). Dev: `BRAVES=totem:N`.
- Loaded (done: `totem::totems_from_level`): every scenery 9 of a level becomes a `Totem` with `prayers`
  (`TriggerCount`), `shaman_only` (types 3 and 5), `summons_angel` (type 5) and `pray_time` from the prayer trigger on
  its cell (`totem::triggers_on_cell`, shared with the vaults), and its look (`totem::look_of`, as the original,
  rev/camera.md "Scenery looks: plants and prayer heads" [exe]): a stone totem for the shaman's own trigger
  (type 3), the winged death totem for type 5, a stone head for a trigger giving a "once" discovery, a totem pole
  (object 187) for any other; without a trigger, the stone head.
- Who may pray and how many are needed come from the level, per totem, from the trigger on its cell [player,
  files]: type 0 takes any of the tribe's units, followers and the shaman alike, each counting towards
  `TriggerCount`; type 3 takes only the shaman [player]. Type 5 takes only the shaman too, and when it fires an
  Angel of Death appears [player] (one in level 5, cell 83, 65; its targets are effects 91 and 88 [files], one of
  them probably the Angel of Death).
- In the levels [files]: 96 of the 98 totems have exactly one trigger on their cell; level 23 has two totems and
  two triggers on one cell (30, 84), paired in slot order [ours]. Type 0 needs 1-8 units (6 for 41 totems, 1 for
  17); the 21 type 3 totems need 1. The two totems sharing that one cell are two distinct `Totem`s, each with its
  own id: an order sent to either one resolves to that exact totem (`WorshipAt::Totem { id }` above), not
  whichever of the two a position-only lookup would have hit first.
- More may be assigned than `TriggerCount`: e.g. 12 on a totem of 8. Only `TriggerCount` count; the gauge goes
  no faster with more [player].
- Every assigned unit takes the prayer pose, counted or not; none of them is idle [player].
- A unit given another order stops praying and leaves; an assigned unit not counted yet takes its place, so the
  count stays at `TriggerCount` while enough are assigned (12 assigned, one moved away: 11 praying, still 8
  counted) [player].
- Its reward is not drawn: the player does not know what it gives before it is granted [player].
- Over the totem or pyramid itself, without the original's art only (`prayer_bar.rs`) [ours]: while someone of the player prays there or
  their gauge is not empty, that gauge as a bar facing the camera, and under it a pip per prayer counted, lit for those there.
- Someone praying, or on the way there, sees a square of 3 x 3 cells and comes back once the fight is over (combat.md "Spotting").
- Tooltip (tooltips.md): its name, a people row of `TriggerCount`
  places, brave shapes or the shaman's for shaman-only totems, filled by the counted prayers (the others assigned
  do not show), and the prayer bar. It never names the reward: what a totem gives is a surprise until granted
  [player]; only a pyramid's tooltip names it. Same rule as the icon: the original gives a floating reward icon
  only to permanent discoveries, i.e. the pyramids' (rev/worship.md "The reward icon over a vault") [exe];
  whether the tooltip reads that same marker is not traced. What totems can give: spells for one use, mana,
  effects, a vehicle, revealed scenery and triggers (level-format.md) [files].
- `NumOccurences` is how many times it can give: 0 unlimited, below 0 once and then disabled for good
  (rev/worship.md "Level triggers: walk-in, timed, tribe gone, firing and re-arming") [exe].

## Pyramids of knowledge (vaults)
- Holds one unit, and only the shaman: she is ordered in like followers into a hut (`game_core::enter`) [player].
- Once placed, the door is closed: object 192 [player, objects.md "Pyramid of knowledge frames"].
- She prays (sits) at the door until its gauge is full [player]. Until the reward, the gauge behaves exactly like a
  totem's: it builds up while she prays, stops when she is attacked or leaves, and goes down while nobody prays
  [player]. **Confirmed live** (rev/worship.md "The vault (`TriggerType` 4, 'library')"): it is literally the
  same shared gauge engine as a totem's, just with `TriggerCount` fixed at 1 (her own slot) - full speed is the
  totem formula's degenerate `n = C = 1` case, measured filling at exactly +1/4 turns with zero gaps. There is a
  real ~3 s travel/approach delay between the order being given and the gauge actually starting to move - the
  gauge only starts once she is genuinely praying at the door, not from the order.
- The door then opens, sliding up (points 192 -> 191), for a short time; she walks in; reaching the middle grants
  the reward (permanent spell or building) [player]. She walks out, the door closes. A spell comes with
  one charge, below its cap; one already known gains one (`SpellBook::learn`, rev/spells.md "Spell grants: vaults,
  Bloodlust, hidden spells").
- The top (petals) stays open the whole time, through the door opening for her [player].
- Once she has the reward and is out, the door closes and the top folds at the same time, one animation
  (191 -> 193: door down and petals folded together) [player]. The vault stays like that: spent, nobody can go in
  any more (its capacity becomes 0) [player].
- So: fresh 192 (door closed, top open); door opening 192 -> 191; spent 193 (door closed, top folded).
- Before the reward, the door follows the gauge [player]: if she dies or leaves while the door is open (gauge
  full, not yet at the middle), the gauge goes down and the door slides back down with it. The door's opening is
  a function of the gauge, not a timer of its own: closed below the top band of the gauge, opening through it,
  fully open when full [ours: the band's size].
- The reward is granted the moment she reaches the middle, and kept whatever happens to her next (attacked,
  killed) [player].
- From the reward on, the vault's sequence (her walk out, the door closing with the top folding, spent) plays
  the same whether she is alive or not [player]: it runs on the vault's own clock from the reward, not on her
  progress [ours]. If she is killed inside, the door still closes on time [ours, to check].
- State (done: `game_core::vault`): `Building::vault` holds the reward, the gauge length (`pray_time`) and a
  phase that only goes forward: `Praying { progress }` -> `Granted { ticks }` -> `Spent`. The reward is given once,
  on entering Granted (`Vault::grant`); Granted counts ticks on its own (`OPEN_TICKS` 20 open, then `CLOSE_TICKS`
  10 closing) whatever happens to the shaman, then Spent. The progress is not reused to close the door [ours].
  `Vault::door_and_top` gives the door and top positions in thousandths: Praying, the door opens over the last
  tenth of the gauge and the top is open; Granted, open, then both close together; Spent, both closed.
- Praying (done: `game_core::worship`): a click on the vault with the shaman selected sends her
  (`Order::Worship`, `GameMap::worship_orders`; other units ignore it); she walks to its door and prays
  (`Action::Worshipping`, the prayer pose). Each tick (`GameMap::tend_vaults`) its gauge fills while she prays at the
  door or is inside (one prayer out of the one it needs: full speed), and drains linearly otherwise: another
  order, death. Full, she walks in to its middle
  (`Unit::enter`); there the reward is granted (`Vault::grant`): logged in `GameMap::granted` with her tribe,
  given to her tribe's books (or mana), which the panels read.
  Then she walks out by the door (well within `OPEN_TICKS`). From going in until she is out she is locked: no
  order of the player reaches her (units.md "Locked units"). A spent vault does not take her. Dev:
  `SHAMAN=worship` sends her to the map's first vault.
- Drawn (done: client `vault.rs`): the original pyramid's frames blended point by point, the door's points from
  192 towards 191, the top's from 192 towards 193 (points moving over 10 units between frames; the others are
  export noise). The generated pyramid slides a stone slab up its doorway, and four stone petals round its
  plinth lean out while the top is open and close to a point as it folds. Its phase
  does not rebuild the building views (`buildings::same_look`). Dev: `VAULT=progress:N|granted:T|spent`.
- Tooltip (tooltips.md): the name of its reward, a people row of one shaman slot, and the prayer bar of the
  player's tribe.
- What it gives is drawn: an icon at its top [player], with a glow (rev/worship.md "The reward icon over a
  vault"): the panel's glyph of the reward (`hfx0-0.dat` 1056-1083, not the cursor icons), a fixed billboard 1072
  above the vault's ground, an animated glow 80 below it (`hfx0-0.dat` 1417-1432) and a ground light [exe,
  measured]. They go when the vault fires, as she reaches the middle, not 82 turns later when the reward lands
  [exe]. Only permanent rewards have one, so totems show none [exe]. Drawn (client `vault_icon.rs`): the glyph
  and the looping glow at the original's 1072 terrain units (4.19 cells), just over the apex of the pyramid drawn
  at its own scale (rev/camera.md "Model size"), over the middle of its head; kept until the top starts
  closing over the given reward (the player's choice, not on firing); no ground light. Without the original files [ours]: our own icon of
  the spell or building (`generated_icon`, a hut for a building without one), 700 terrain units up as our pyramid is
  lower, over a soft gold halo breathing every 2.4 s. The Buildings sandbox's pyramid teaches Swarm and the Worship
  sandbox's the temple, to show both.
- Granted to the player: a cinematic carries the reward from the vault to its panel button, a building's model in
  pieces or a spell's glyph, and the reward only counts once it arrives (rev/worship.md "Discovery cinematic: the
  reward flies to the panel") [exe]. Ours (game-core `discovery.rs`): a human tribe's building or spell (a vault's,
  or a totem's discovery gift) waits as a `Discovery`, its cinematic starting `HIDE` (6 turns [exe]) after the
  grant and lasting `BUILDING_FLIGHT` (50 turns) or `SPELL_FLIGHT` (15) [exe: drawn frames, no fixed rate -
  confirmed live; ours plays them at 30 a second], then lands (`granted`, the books). A computer tribe's, and any
  other reward, lands at once (the original waits 82 turns for everyone but the player; for the player too when the
  flight is slower than that, the 82 turns being a cap the arrival cuts short, so ours landing at the flight's end
  is right while flight + 6 stays under 82 turns, rev/worship.md "Discovery cinematic: the reward flies to the
  panel" [exe, live]). The same turns for every peer, so lockstep holds; the client draws the cinematic from
  `Discovery::started` (client `discovery.rs`), its drawn frames spread over the flight's turns on simulation time:
  it stops while paused and arrives on the landing turn. A spell: its reward glyph (`hud::spells::reward_glyph`,
  `hfx0-0.dat` 1057-1073 for models 1-17, the small "?" 1056 for Armageddon, 414 Shield, 415 Bloodlust, 1074
  Teleport), untinted in the sprite's own colours (rev/worship.md "Discovery cinematic: the reward flies to the
  panel" [exe]; without an install, the generated panel icon, none for the six without one)
  from over the vault (when the
  vault is out of view the original starts from the minimap's centre [exe, live], ours from the middle of the side
  panel) to the middle of the view, growing to 8× and turning (the exe's frames: 1 aim, 13 to the middle, 4 still),
  then onto its tile in 18 frames, speeding up ×1.5 a frame to a cap and spread over the distance (ours: the exe's
  runs until it gets there); the Spells tab shown from then; sound 0x71 at the start. A building (client
  `discovery_building.rs`, drawn by its own orthographic camera over the game and the panel, unlit and two-sided):
  the player's model of it (the original's, in raw model units, else the generated kit's in groups of triangles, at
  most 200), one piece per face, bursts out over the vault and flies to the middle growing (8 → 40), tilting from
  above to nearly side on, its pieces tumbling out 700 units (19 frames); they fly back into place (23); the whole
  building turns fast, slows and turns back (31); then the Build tab shows and its faces peel off in the order the
  turn carries them past the front, each shrinking onto its tile in 10 frames (ours: 50 frames in all, the peeling
  spread evenly from frame 12 to 40). Sounds 0xCC, 0xCB and 0xCE at the start (0xCE not stopped), 0xCD as it leaves
  for the panel. Both (client `discovery_sparkles.rs`, on the cinematic's frames): a burst of 200 sparks where the
  reward starts (hfx 1294-1299, one in 16 hfx 1288-1293, each tinted a random tribe's colour, 14-43 pixels a frame
  within 45° of a heading, 10 gone a frame; the heading is ours: towards the middle of the view; no trails), and
  the twinkle (hfx 1288-1293) on the tile from 4 (spell) or 16 (building) frames into the flight to the panel, 100
  frames long, past the landing; without the original files a star of ours for both. Dev:
  `DISCOVER=spell:<name>:<ticks>`, `DISCOVER=building:<name>:<ticks>`. Not done from the trace: stopping 0xCE 24
  frames into the flight to the panel (needs a stoppable one-shot), the burst's trails (sprites 318-321, bank not
  identified), the out-of-view start at the minimap's centre; mana and other rewards' own swirl cinematic is
  untraced (they land at once).

## Open
- `PrayTime`'s unit for a **vault** is confirmed (rev/worship.md "The vault"): the same 4-turn tick as a
  totem's gauge, cap = `PrayTime` directly (since a vault's `TriggerCount` is always 1). A vault's drain with
  nobody praying is answered from the shared gauge code (rev/worship.md "The gauge": `C²` every 4-turn step,
  the vault running through it with no math of its own), no live trial needed. Still open: whether a totem's own
  soft curve (`n < TriggerCount`) matches the game (only the vault's trivial `n = C = 1` case has been checked live
  so far).
- Prisons (done: `GameMap::imprisoned`, `free_prisoners`, `lightning_executes`; rev/worship.md "Worship: totem
  re-arm, head damage, gift effects, cinematic, prison"): levels where the shaman starts imprisoned (level 15 has
  one, the only one seen so far).
  - A shaman whose start point lies on a prison is its occupant from the start (`with_shamans`): no site ritual,
    her site disabled, and none is built once she is freed either (known from play: the level is easy from then
    on), locked (units.md "Locked units"). The client keeps her in sight, pacing the prison (`Action::Imprisoned`, `GameMap::tend_prisoners`): a wait of 16-47 turns
    (`worship::PACE_WAIT`), then a straight stroll to a point within `PACE_REACH` (280 [guess]) of its middle, at
    her walking speed [guess].
  - She stays in until the prison goes: the prison's hits do not throw her out, attackers do not pull her out,
    whirlwinds do not lift her [guess: the original's state 42 holds her; only the removal is traced].
  - Nothing protects her: while a prison stands, a Lightning cast by any tribe but hers kills every imprisoned
    shaman, wherever it lands [ours: the original kills the local player's, and ours has no local player in the
    simulation]. Level 15's computer does it with `SPELL_ATTACK` once its countdown (`SET_TIMER_GOING`) ends.
  - No end rule of the engine's own for her death: the level ends by the usual rules (outcome.md "Automatic
    elimination") or by its script, as level 15's does (`TRIGGER_LEVEL_LOST`, ai-scripts.md: 2015 is one of the
    four scripts that end their level themselves); known from play.
  - The prison is an enemy building worn down as usual (22 000, `wreck::wear_limit`; fireproof, so it never burns
    and whirlwinds skip it). When it goes (`remove_building`), she walks out to its door, locked (`Action::Freed`),
    and stands there `worship::FREED` (32 turns) while every idle follower of her tribe in the
    3 × 3 cells round her kneels (units.md "Worshipping the shaman"), then is free. Its attackers stop with it,
    as on any building's removal.
