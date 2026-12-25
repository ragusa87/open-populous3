# Huts and training huts (design, simulation only)

Design for what villager huts (houses) and training huts do in `game-core`. Placing and constructing them is
in buildings.md ("Construction"); drawing occupants, bars and icons is not covered here.

Tags: **[files]** decoded `levels/constant.dat` (constants.md), **[community]** the PopRe wiki
([Hut](https://wiki.popre.net/Hut), [Warrior Training Hut](https://wiki.popre.net/Warrior_Training_Hut)) and the
[poptb.com building guide](https://ts.popre.net/websites/poptb.com/guide/basic-gameplay/building/index.html),
**[exe]** the original executable (rev/README.md), **[ours]** a choice made here, to check in the game.

## Original values [files]
| Constant | Value | Read as |
|---|---|---|
| `MAX_POP_VALUE__HUT_1..3` | 3, 5, 7 | population each hut size adds to the tribe's cap ("supply") |
| `HUT1..3_SPROG_TIME` | 4000, 3000, 2000 | time for a hut to make a brave; comment: "X 0 - 0.5, 1 - 1.0, 2 - 1.5, 3 - 2.0" |
| `SPROG%_POP_BAND_00_04%` .. `_95_99%` | 30, 35, 40, 50, 60, ... 190, 195, 200 | % applied to the sprog time by population band (20 bands of 5 %) |
| `MANA_F_BRAVE`, `_WARR`, `_SPY`, `_PREACH`, `_SWARR`, `_SHAMEN` | 15, 4, 4, 4, 4, 30 | mana per person; only `_SHAMEN` is read by the income [exe] |
| `MANA_F_HOUSED`, `_WORKING`, `_TRAINING` | 100, 100, 50 % | factor by what the person is doing; not read by the income [exe] |
| `MANA_F_HUT_LEVEL_1..3` | 100, 110, 120 % | factor for people in a hut of that size; not read by the income [exe] |
| `MANA_UPDATE_FREQ` | 15 | not read: the original ignores it and adds mana every 4 turns, as ours |
| `HUMAN_MANA_ADJUST`, `COMPUTER_MANA_ADJUST` | 125, 50 % | income factor by player type |
| `HUMAN_TRAIN_MANA_WARR`, `_SPY`, `_PREACH`, `_SWARR` | 3500, 4000, 3500, 4000 | mana to train one (computer players: 1000 each) [exe] |
| `TRAIN_MANA_BAND_00_03` .. `_21+` | 100, 125, 150, 175, 200, 250 % | cost factor by the tribe's number of that specialist (0-3, 4-7, 8-11, 12-15, 16-20, 21+) [exe] |

Not in the file [exe]: the income per person is `MANA_BUSY_BRAVES` 15 / `MANA_IDLE_BRAVES` 4 and
`MANA_BUSY_SPECIALS` 5 / `MANA_IDLE_SPECIALS` 4, exe defaults that `constant.dat` cannot change.
| `CONV_TEMPLE`, `_SPY`, `_WARRIOR`, `_SUPER` | 4000 each | match no exe constant name, probably ignored; not the training time [exe] |
| `WOOD_BRAVE`, `WOOD_HUT_1..3`, `TREE*_WOOD_VALUE` | 100, 300, 400 | a brave carries 1 piece, a hut costs 3, a tree holds 4 (as `wood_cost`, trees.md) |

## Huts [community]
- Capacity (people inside): 3 / 4 / 5 for a small / medium / large hut. Supply (cap): 3 / 5 / 7. The tribe's
  population cap is min(supply of its huts, 200) [player; 199 per the community]; 29 large huts reach it. It is not
  in `constant.dat` (only `MAX_POP_VALUE__HUT_1..3` and the breeding bands): probably one of the "extended"
  constants of the executable (constants.md). We use 200.
- A hut makes braves on its own, empty or not: empty at half speed, faster with more people inside (the
  `SPROG_TIME` comment above). The larger the hut, the faster.
- A newly built hut starts with its breeding bar full: a brave comes out at once.
- A hut grows twice (small, medium, large) with wood brought to its door ("three pieces start the upgrade, only
  two are used"); a brave can also be ordered to drop wood there.
- People inside make mana. The guide says a brave makes the same mana in any hut size, which fits the
  income routine [exe]: it does not read `MANA_F_HUT_LEVEL`.
- Firewarriors in a hut throw fire at enemies nearby, the shaman casts from inside one (later: combat, spells).

### Done
- Going inside (`game_core::enter`, reused for every holder): `Order::Enter { site }` (left click on one of
  the player's built buildings with room, `GameMap::shelter_at` / `enter_orders`, `selection::building_click`;
  a click on a building wins over a tree): followers (not the shaman, not wildmen) walk to the door and in
  (`Unit::enter`), and stay inside, idle, not drawn. `BuildingKind::capacity`: huts 3 / 4 / 5 by size (they
  rest), a drum tower 1 (buildings.md "Towers"); the others stay at the door, idle. Any walk takes them out by
  the door. Builders go in and out the same way (buildings.md "Construction").
- Sending a selection into buildings of a kind (the Build tab's shift click, `game_core::send_in`): only the
  player's own people into their own built buildings of that kind (huts of any size, a tower, a training unit, a
  vehicle hut: braves only) or round their camp fires. Room: a hut's or tower's free room, a vehicle hut's free crew
  places, a training unit and a camp fire everyone (they queue, go round). `send_in::assign`: the units spread
  evenly over the places with room, nearest pairs first, then the rest to the nearest place still with room; those
  that fit nowhere stay.
- Vehicles hold people their own way (`Unit::aboard`, vehicles.md); vehicle huts take braves as a crew that
  fetches wood and builds vehicles (vehicles.md "Vehicle huts").
- Eject (shortcuts.md "Buildings"): Shift + left click on one of the player's buildings (`selection::eject_click`,
  independent of the current selection) sends its own lowest-id occupant out by the door, released
  (`Command::Eject`, `GameMap::eject`, reusing `work::send_out`'s door-walk). `[ours]`: which occupant isn't
  traced, only that exactly one leaves (shortcuts.md's sibling row for a vehicle, "one follower gets out", is
  still open - same mechanism, [backlog](../todo/buildings.md)).
- `Building::inside` is counted each tick from the units inside (`GameMap::count_inside`): a built hut or
  drum tower with people inside smokes from the top of its roof. The one in a drum tower stands on its lookout,
  in view (buildings.md "On screen"). The tooltip shows `Braves: people inside/room` (planned: a people row, tooltips.md).
- Trees under a building (plans included) do not grow back.

### Rules
State on `Building` (huts only): `level` 1-3 (from the kind, `villager_hut` sizes), `occupants` (unit ids, in
entry order), `breed` (green bar) and `grow` (red bar) progress. The hut's tooltip shows both bars (tooltips.md "Bars", blinking while blocked); a large
hut (max size) hides the red bar, it does not show it at 0.

1. **Entering** (`Order::Enter { building }` through `Command::OrderUnit`, `enter::may_enter`): any person of the
   owner, the shaman included (rev/buildings.md: a shaman inside a building or a drum tower), never a wildman
   nor an angel; only braves crew a vehicle hut, and the shaman never goes into a training building [ours: she
   would be trained into its kind]. It walks to the door, then in (buildings.md "Doors"), and becomes
   `Action::Inside`: off the map, no standing slot, not drawn. A full building refuses: the unit stops at the door,
   idle; but a shaman pushes one occupant out (rev/buildings.md, which one not traced: ours the lowest id) and
   goes in. A totem's teleport takes her out of it at once (worship.md "Gifts"). Whether she counts towards a hut's
   breeding as the others do is not traced (ours: she does).
2. **Leaving**: an order to a unit inside (move, pray...) makes it come out by the door first. Shift + left
   click on the building sends its own lowest-id occupant out (`Command::Eject { player, building }`,
   `GameMap::eject`, shortcuts.md "Buildings": "one follower comes out" - corrected, 2026-11-10: this entry
   used to say it empties the whole building, which shortcuts.md's own table never actually said, and
   contradicts its sibling row for a vehicle, "one follower gets out"). A hut that is dismantled or destroyed
   puts everyone out by the door.
3. **Auto-housing** (done - `GameMap::tend_hut_doors`, `tend_auto_housing`, `enter.rs`; the door pull is off for
   every tribe while any script's `SET_AUTO_HOUSE OFF` holds, `GameMap::auto_housing`, ai-scripts.md; a computer
   brave's own search ignores it), as the original (rev/buildings.md
   "Repairs: who rebuilds a damaged building", "the hut's door pull", live-checked "Live check on level 1"):
   - **The door pull, every tribe**: every 16 turns each built hut with room (people inside plus those walking in,
     below its capacity) scans the 3 × 3 cells round the cell one cell out from its door, in the traced order, and
     sends in the first brave of its tribe there that is out in the open and genuinely idle (`Unit::idle_ticks`,
     standing still) more than 16 turns; one per hut per scan. A human tribe's brave is housed only this way: idle by
     a door, in after 17 to 32 idle turns; anywhere else it stays out. "One cell out" is measured from
     `Building::door`, in the same cell as the original's for every hut style and facing [files].
   - **A computer tribe's own search**: on the turns its idle brave looks for a plan (256 idle turns, then every 128)
     and joined none, it walks into the first of its tribe's built huts with room (creation order, not the nearest)
     within 16 cells (squared whole-cell distance).
   Other kinds only enter when ordered (`can_enter`).
   No autonomous wood-gathering by an idle person was found (same section): a person with no command group does
   nothing at all; the one confirmed autonomous assignment that is not the player's (a training building's own
   per-turn code, "Mana flows into the building") looks like occupant/queue positioning, its "doing it" half
   unread. So no idle-brave-fetches-wood behaviour without a live check confirming it.
4. **Population**: every living unit of the tribe except the shaman, inside or out. Cap = sum of the supply of
   its built huts (`headcount::Housing::room`) plus a flat per-tribe base of 6 (`headcount::BASE_POPULATION`
   [exe]: hardcoded for every tribe when the level loads, whatever its huts, not in `constant.dat`;
   rev/buildings.md "Breeding"), at most 200 - `min(200, 6 + sum(hut supply))`. `ai.rs` and the population
   strip (`hud/population.rs`) read the same `room()`. The preacher conversion's and sermon's own `MAX_POPULATION`
   (200) checks are a separate, flat exe check on the tribe's population count, not this hut cap. A hut mid-growth
   (below) counts neither its old nor its new size for the brief window it is a construction site rather than
   `Stage::Built`, `[ours]`, simpler than tracking a shadow "previous size" through that window. Units over the cap (level start, conversions) stay; only breeding stops.
5. **Breeding** (green bar, done - `hut_growth.rs`): every `BREED_EVERY` (4 turns [exe]), each built hut adds
   `BREED_STEP` (2) x (occupants + 1) to `breed` [exe, confirmed - not the half-steps this entry's own earlier
   draft guessed]. At its target (`HUT<n>_SPROG_TIME` x `SPROG%[band]` / 100 - `SPROG_TIME` 4000/3000/2000 by
   level [files]; `band` is `(population + 1) / 10` clamped to 0-19, **flat bands of 10 people, not a % of the
   tribe's cap** as this entry's own earlier draft guessed [exe, confirmed]; `SPROG%` one value per band, 30 at band 0
   to 200 at band 19 [files], `Huts::sprog_pct`) a brave is born at the front
   door and walks off to the nearest free standing spot (`game_core::slots::free_spots_near`, same as a trainee
   leaving its building - "Training" below), so two braves bred close together end up visibly apart rather than
   stacked on the door; `breed` restarts at 0. Without room (population + 1 at or past the cap) breeding does not
   even accumulate: `breed` resets to 0 every such turn instead of holding at its target [exe, confirmed - not
   "stops at 100 %" as this entry's own earlier draft guessed]. A freshly completed hut (construction finishing,
   `work::work_event`'s own `UnitEvent::Built`) starts with a head start, not a cold 0 nor an instantly full bar:
   `target - 54` [exe, confirmed "the first brave comes quickly"] - computed at band 0 (the fastest) as a small,
   documented simplification, since the real population at that exact moment isn't threaded through to there;
   the very next breeding tick recomputes the real target anyway. A hut already standing when a level loads
   (`GameMap::with_warm_huts`) starts the same way [exe, measured]: an empty one sends out its first brave about 108
   turns in (rev/buildings.md "Breeding"). The tooltip shows the green and red bars (`tooltip.rs`). As the
   original (rev/buildings.md "Breeding"), a star shines at the hut's door point, not on the brave, for 16 turns
   (`Unit::bred`, `convert_flash.rs`): `hfx0-0.dat` alpha sprites 1441-1448 looped one frame per drawn frame with an
   install, our small gold star without; sound 0x28 for the local player's tribe (`audio_world::arrival_cue`).
6. **Growing** (red bar, done - `hut_growth.rs`): every `GROW_EVERY` (16 turns [exe]), a small or medium hut (a
   large one has no next size) with nobody inside is left alone (kept, not reset [exe, confirmed]); otherwise
   `grow` gains `GROW_STEP` (8) x occupants [exe, confirmed - not this entry's own earlier "a little faster with
   people inside" guessed formula]. At `GROW_TARGET` (2400, exe-only, no `constant.dat` entry [exe, confirmed]),
   if the next size's footprint fits where the hut already stands (`placement::can_place`, excluding the hut's
   own current footprint) it becomes that size outright:
   1. `kind` changes in place, same id, and its people come out to build it, as the original (rev/buildings.md
      "Who builds the next size", `GameMap::growth_builders`): in slot order [ours: list order] the braves up to
      the first non-brave join its roster (up to `max_braves`: 6 / 8 / 10 by size), everyone else walks out by the
      door; nobody stays inside. The site neither breeds nor grows until built (`tend_huts` runs on built huts
      only). At completion the builders walk out like any (`GameMap::release_builders`) and nothing sends them back
      in: the door pull re-houses them. (Ours used to keep the people inside all through the regrowth; replaced.)
   2. seeded with 1 of its `wood_cost` pieces already in (the trace's own "100 wood" - **not** this entry's
      earlier guess of braves fetching and consuming 3 pieces up front; the real mechanism seeds 1 piece
      directly and lets the ordinary construction system fetch the rest, same as any other building under
      construction);
   3. `grow` back to 0.
   If the footprint does not fit, `grow` stays clamped at `GROW_TARGET` and is retried every future growth tick
   - simpler than the trace's own "retried every 128 turns" detail, `[ours]`, since nothing is lost by checking
   more often. Every hut size shares one footprint today (`BuildingKind::footprint`), so in practice this almost
   never blocks growth - a real per-size footprint is a separate, unimplemented gap (buildings.md).
   (Correction 2026-12-15: the original also retries on every 16-turn step; its 128-turn branch is the
   pre-gathering below, so ours matches here.)

   - Pre-gathering [exe] (done, `hut_growth::pregathers`, `GameMap::pregather`): from three quarters of the target
     (1800), every 128 turns (10.7 s), while the next size would fit, the first occupant brave with nothing in
     hand goes out to cut a load and comes back in. The tree is the first with wood in the hut's search order
     (`hut_growth::wood_search_rank`, rev/buildings.md "Who builds the next size"): rings of whole cells round
     the door's cell, out to ring 16, each walked as `data/MWSEARCH.DAT`'s order: from the side opposite the door
     (straight back towards the hut), turning +z -> +x -> -z -> -x whatever the facing; on explored cells only for a
     tribe with fog. Pieces of wood on the ground count like trees, as in
     the original. With neither the hut is flagged "no wood nearby" (`Building::no_wood_nearby`, cleared at
     each try; its tooltip says so). Very likely the community's "three pieces start the upgrade, only two are
     used". The brave drops its load as wood piles at the
     hut's door before going back in (`GameMap::come_in`: anyone entering a building puts down what it carries at
     the door), and the new site's builders find it like any piece of wood on the ground (rev/buildings.md "Who
     builds the next size").

   Damage while growing [ours, unsure, not traced]: the growing part takes the damage first, like extra health
   on top of the hut; once it is gone, the hut falls back to its size before growing (the growth is lost) and
   then takes damage like any building. Not implemented.

   Wood held by size: uniform, not "+2 per size" as this entry's own earlier draft guessed to check - the
   trace's own "WOOD_HUT_2/_3 300" confirms every size costs the same 3 pieces / 300 wood
   (`BuildingKind::wood_cost`, already 3 for every hut size).
7. **Mana** [exe] (`GameMap::mana_income`, headcount.rs; every 4 turns, as the
   original, whose gate never reads the file's `MANA_UPDATE_FREQ`, rev/economy.md "Income"), per tribe: sum
   over its people of busy or idle mana (brave 15 / 4, warrior, spy, firewarrior and preacher 5 / 4, shaman 30
   always, wildmen and angel 0), then x `HUMAN_` or, for a computer player, `COMPUTER_MANA_ADJUST` (×1.25, ×0.5;
   8.8 fixed point in the original). "Busy" is probably inside a building or working: [ours] inside a hut, working on a
   building or fetching wood (`headcount::State::Housed`/`Working`). The income charges the spells first, the rest
   goes to the tribe's mana, capped at `MAX_MANA` (rev/economy.md "Mana rules"). Praying at a totem is its
   own gauge (worship.md), not mana.
8. **Auto-work** (done - `GameMap::tend_auto_work`, `enter.rs`; off for every tribe while any script's
   `SET_AUTO_BUILD OFF` holds, `GameMap::auto_work`), the original's idle join (rev/buildings.md "Repairs: who rebuilds a damaged building",
   buildings.md "Blueprint"): a brave out in the open, idle 256 turns (then every 128, `enter::joins_now`),
   joins the first site of its tribe in creation order not built yet (a plan, under construction, damaged; ours
   also one being dismantled [ours]) whose roster is below its kind's idle cap (`max_joiners`: 4 / 6 / 8 huts, 12
   warrior hut...) within 16 cells (48 for a computer tribe), assigned as `Order::Build` would. It runs after
   rule 3, so a brave it housed is not pulled out. (Replaced 2026-12-16: ours used to join the nearest site within
   3 cells after 10 s, at most 4 workers, a cap added after a live report of 16 workers contending for 8 flatten
   points, buildings.md "Building it": with the idle caps now at most 14, watch for it again.)

## Training huts
| Building | Trains | Cost (human) | Cost (computer, `CP_TRAIN_MANA_<P>`) |
|---|---|---|---|
| Warrior training | warrior | 3500 | 1000 |
| Firewarrior training | firewarrior | 4000 (`SWARR`, "super warrior") | 1000 |
| Temple | preacher | 3500 | 1000 |
| Spy training | spy | 4000 | 1000 |

A training hut makes no mana [community]. As in the game (checked by someone who knows it):

1. **Assigning**: any follower (not the shaman, not wildmen) ordered onto a built training hut of its tribe
   (`Order::Enter { building }`) joins its queue, in order of arrival, however many there are (200 is fine). A
   unit already of the hut's kind (or the shaman) inside trains nothing (no cost, the store stays empty) and stays
   until someone queued would train: every 16 turns (`training::GIVE_WAY_EVERY`) the hut then puts it out, the
   queue's leading run of its own kind going to the back first (`queue_after_giving_way`); it keeps its order to go in,
   so it queues again behind them and goes back in after the training (rev/buildings.md "The
   queue at the door", "A specialist inside an idle training hut gives way" [exe]; correcting this rule's earlier
   "trained all the same and comes out unchanged").
2. **Queue**: one standing spot per unit (`game_core::slots`), starting at the front door and going on around
   the building; when a ring is full it goes on next to it, folding back like a snake. Queued units stand on the
   map, selectable and orderable as usual. When the head goes in, or a queued unit is given another order and
   leaves, everyone behind it moves up one spot, one after the other.
3. **One at a time**: the head of the queue walks in by the door and is trained for a while. The hut's tooltip
   shows the training progress, and the unit inside can be selected. In the original [exe] the bar is the training
   building's stored mana over its cost, blinking while it is short of mana (rev/buildings.md "The panel's
   training bar"). [player, reaffirmed; measured 2026-12-15]: one at a time, never five together (rev/buildings.md
   "Training buildings", "The queue at the door": 8 braves sent on one order into a fresh warrior hut). The next
   in the queue is admitted 12 turns after the previous one comes out, walks in for about 20 turns, and trains
   66-68 turns (rule 4): a specialist every ~100 turns. Someone who reaches the door while another is inside or
   still walking in restarts its order and joins the back of the queue, so the training order is not the queue
   order. The exe's table holds 5 slots, but the run-time value is 1 for every training kind (measured
   2026-12-23, rev/buildings.md "The queue at the door"), so `capacity` 1 is the original's. (The earlier "1 752 turns between the first two, unexplained"
   was the player's own late order.)
4. **Mana** [exe]: no duration: the training building stores mana taken from each income before the spells (at
   most `cost / 32` per pass), never from the bank, and trains when the store reaches the cost. Income comes every
   4 turns; a human gets two passes when no spell is charging, so with enough income a warrior takes 66-68 turns
   (measured, the same at 3500 and 4375: the per-pass cap scales with the cost); pass 1 alone about 132. (Corrects
   this rule's earlier "at best 256-512 turns", which assumed income every 16 turns.) No fixed duration. Cancelled, the store goes back to the tribe at 100 per turn (rev/buildings.md
   "Training buildings"). A computer player (`Tribes::controller`, rev/buildings.md "Training speed and shaman
   stationing") pays its own `CP_` cost from the first share only (half its income, split between its training
   huts), banks the rest, and gets the store back in its bank when the specialist comes out: training costs it
   time only (about 130-290 turns a warrior on level 1). Its spells still charge from the rest here [ours: its
   mana-paid casts are not modelled, [todo/mana.md](../todo/mana.md)].
5. **Done** [exe]: the trainee is deleted and a new person of the hut's kind made at the door (new id, full life),
   keeping only its queued orders and the ghost flag. A small room by the door lets it come out while the next in
   the queue goes in. Out of the door it walks to the nearest free standing spot (never one taken by another
   unit, `GameMap::taken_spots`).
6. **Cancelling**: ordering the unit inside (move...) makes it come out by the door, its kind unchanged, then
   carry out the order; its training is cancelled and the queue goes on.
7. **Damage**: when the hut is damaged, the whole queue is cancelled (its units idle where they stand) and the
   unit inside comes out unchanged. Later, with combat and spells: in a fight the unit inside comes out to fight,
   hit by a spell it is handled like any unit.
8. While inside, a unit counts as busy for mana (rule 7) [ours]. In the people counts (headcount, ui-and-editor.md)
   the trainee and every queued unit are Working, never Idle [player].

### Done
`game_core::training`, `GameMap::tend_training` after the totems: a training unit holds one person
(`BuildingKind::capacity`); while someone is inside its cost is `train_cost(kind, count)` (`HUMAN_` costs for
every tribe, the band from the tribe's people of that kind), recomputed every 16 turns (`RECOST_EVERY`), and 0
with nobody inside (the store then given back). The mana distribution fills the store (`crate::production`); at
the cost the trainee is replaced (rule 5, ghost flag kept): the new person appears inside where the trainee was and
walks out by the door to a free spot, so the one going in and the one coming out are seen apart.

The queue (`training::tend_queues`, before `tend_training`; "The queue at the door" [exe]): sent into a training
unit (`Order::Enter`), a follower walks to its door; coming within `QUEUE_REACH` (2.6 cells per axis) of it, it joins
the end of the queue (`Building::queue`) as `Action::Queuing` when someone queues, is inside or is walking in from
the door; else it goes on to the door, where the first one there goes in. Someone who gets there while another is
inside or walking in goes to the back of the queue (`GameMap::come_in`) [exe, measured]. The queue builds up in the
order people arrive, chained from the door. Each rank has its spot (`queue_spot`): a quarter cell apart (`QUEUE_STEP`) along the
walls at the door's distance, from beside the door (the doorway stays free) round the building; a full lap goes on
a row further out, turning the other way [ours: past one lap is not traced]. A spot on ground nobody can walk on
(another building, the sea) or already given gives way to the nearest free one within 2 cells, failing that one near
the door [user's account of the game]; someone with no way to its spot is stranded (arms up, losing health). The
spots are kept on the building (`queue_spots`, `spots_on`): extended as the queue grows, found again when the
ground changes. At its spot each one faces the one ahead (the head
faces the door) [ours]. Anyone given another order leaves the
queue; the ranks behind a gap move up as a ripple, each `RIPPLE` (2) turns after the one ahead (`Building::queue_ranks`,
`move_up`) [exe], and every 16 turns someone at its spot who is already of the hut's kind swaps places with the one
behind who is not (`let_pass`) [exe]. The head, standing at its spot, is let
in (`Building::admitted`) when nobody is inside and the admission gate is open, even while someone else is still
walking in (one of the two then goes to the back) [exe]: `ADMIT_GAP` (16) turns after one went in, `LEFT_GAP` (12) after one came
out [exe]. A trainee's chained orders wait and go to the specialist made of it (`Unit::take_chain_of`) [exe]. A hut that is
damaged ends its queue where it stands and sends its trainee out unchanged (`cancel_training`), its repairers excepted.
Queued people count as working (`headcount`). Not yet: a head let in while someone else still walks in sent to the back
of the queue. One inside at a time is right (measured 2026-12-15), not the exe's count of five.

## Balance and game turns
The original counts in game turns, 12 per second (rev/turn.md "Turns and timing"); one of our ticks is one
turn. Done: most of these rules' numbers live in one place, `game_core::balance`:
- `Turns(u32)`: a duration in original game turns, as `constant.dat` stores it. `Balance::ticks(Turns) -> u32` is
  the identity today (one of our ticks is one original turn, confirmed [exe]) - a seam for a correction, not a
  guessed ratio, if a session that actually dumps `constant.dat` finds its own encoding does not match ticks one
  for one [ours, corrects this entry's own earlier draft, which guessed an unmeasured `turns_per_second` ratio
  that would not even have been the identity it was meant to describe].
- `Balance`: plain integer fields grouped by topic - `Huts` (rules 5-6: `breed_every`/`step`, `grow_every`/`step`/
  `target`, the `SPROG_TIME`/`SPROG%` table, the fresh-hut head start), `Training` (the cost bands and per-kind
  mana, `recost_every`, `admit_gap`/`left_gap` as `Turns`) and `Income` (rule 7: the update rhythm, the
  busy/idle rates per kind, `HUMAN_MANA_ADJUST` as a fraction) - read by `hut_growth.rs`, `training.rs`,
  `headcount::mana_income` and `mana::ManaPool::tick` instead of their own scattered constants. `Balance::ours()`
  is our own defaults (the original values, to tune); `Balance::from_constants` is to fill one from `constant.dat`
  when an install is present (`pop3_format::constants` exists now, `SpellStats::from_constants` the precedent; not
  built yet). Not yet moved in: the wood topic
  (`BuildingKind::wood_cost`, trees' own regrowth) - those live on enum methods and free functions called from
  many places, not a `GameMap` tick, and are left as plain constants for now.
- Stored in `GameMap::balance` and read by the rules, never a global: tests build their own with `Balance::ours()`.
  Lockstep peers must run with the same `Balance` (part of the game setup); not yet in the desync checksum.

With the default balance, a small hut with 1 brave inside at 0-4 % population breeds every 4000 x 30 % = 1200 ticks
(2 min); 3 inside (gain 2.0), 1 min. To measure in the game: time between two braves of a small hut with 1 inside,
time to train one warrior and its mana, how fast the red bar fills.

## Simulation (to build)
- `Building::id` (stable, given in load order then creation order): units point at it; the view needs it too
  ([buildings backlog](../todo/buildings.md) "Site visuals").
- Mana per player is done (`game_core::mana::ManaPool` in `GameMap::tribe_state[owner].mana`, spells.md "Mana"); `mana_income(people)`
  replaces its fixed `INCOME`. Later a tribe model holds it with `human` ([tribes backlog](../todo/tribes.md)).
- Pure functions with tests: `breed_gain(occupants)`, `breed_threshold(level, population, cap)`,
  `population_band(population, cap)`, `train_cost(kind, specialists, human)`, `train_share(cost, duration)`,
  `mana_income(people)`, `queue_spots(building, count)` (the snake around the footprint).
- `GameMap::tick`: huts and training huts in id order, then mana (income on update turns, then spell charges,
  then the bank); no `HashMap`, no randomness.
- `Order::Enter { building }`, `Command::Eject { player, building }`; wire codec kinds in multiplayer.md.

## Open questions
- Huts: what exactly counts as busy (idle people make 4 [exe]); what damage really does to a growing hut; whether
  the shaman counts towards breeding. Answered since: where a growing hut's pre-gathered wood goes (a pile at its
  door, rule 6), the population
  band (flat bands of 10 people, rule 5), the red bar (rule 6), the wood per size (uniform), idle braves housing
  themselves (rule 3), the training time (none fixed, rule 4; 66-68 turns for a human warrior with enough income),
  one trainee at a time (rule 3), who builds when a hut grows (its occupant braves, sent automatically, rule 6) or
  is repaired (nobody is sent: idle braves after 256 idle turns, or the player's braves; rev/buildings.md
  "Repairs: who rebuilds a damaged building").
