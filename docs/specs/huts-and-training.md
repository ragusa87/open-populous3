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
| `MANA_UPDATE_FREQ` | 15 | ours: mana every 16 turns; the original ignores it and adds mana every 4 turns |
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
3. **Auto-housing** (done - `GameMap::tend_auto_housing`, `enter.rs`; off for a tribe whose `GameMap::auto_housing`
   a script's `SET_AUTO_HOUSE OFF` cleared, ai-scripts.md) [ours]: a brave genuinely idle - nothing
   chained, no patrol, no task (`Unit::busy`) - for `HOUSE_DELAY` (10 s, `Unit::idle_ticks`) walks into the
   nearest of its own tribe's built huts with room, within `HOUSE_SEARCH_RADIUS_CELLS` (8); none close enough
   with room, and it just keeps waiting, checked again next tick. Other kinds only enter when ordered
   (`can_enter`).
   The original differs (rev/people.md "Idle behaviour"): a human tribe's brave never searches. Each hut
   with room checks every 16 turns (1.3 s) the 3 × 3 cells just outside its door, one cell out along its facing,
   and takes in the first brave of its tribe there that stands still, at rest, idle more than 16 turns, one per
   scan. Only computer tribes search (first own hut with room in list order within 16 cells, after 256 idle turns,
   retried every 128). Ours houses far too many, too fast by comparison (reported in play). Our delay and radius
   are guesses (flagged in `enter.rs`).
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
   (`buildings_from_level`, through the plain `Building::new`) starts at `breed` 0, with no head start at all
   [ours, not checked against the original]. The tooltip shows the green and red bars (`tooltip.rs`). Later: a
   small star animation where the brave appears (client).
6. **Growing** (red bar, done - `hut_growth.rs`): every `GROW_EVERY` (16 turns [exe]), a small or medium hut (a
   large one has no next size) with nobody inside is left alone (kept, not reset [exe, confirmed]); otherwise
   `grow` gains `GROW_STEP` (8) x occupants [exe, confirmed - not this entry's own earlier "a little faster with
   people inside" guessed formula]. At `GROW_TARGET` (2400, exe-only, no `constant.dat` entry [exe, confirmed]),
   if the next size's footprint fits where the hut already stands (`placement::can_place`, excluding the hut's
   own current footprint) it becomes that size outright:
   1. `kind` changes in place, same id - whoever is inside just stays "inside" that same id, so "move the people
      inside into it" falls out for free, matching the original's own "the hut stays usable all along (people
      inside, breeding)" - **bug fixed**: that only held for the growth transition itself, since the next one
      (`work::work_event`'s own completion handler, shared with every other construction) used to walk every
      occupant out the door the moment the rebuild finished, same as a fresh building's own workers; it now only
      releases whoever was actually assigned to the rebuild (`GameMap::release_builders`), so the hut's own people
      really do stay all the way through, not just during the regrowth itself;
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

   **The original differs on who stays inside** [exe] (rev/buildings.md "Who builds the next size"): the old hut
   is replaced by a construction site of the next size, and the people who were inside come out as its workers
   (braves only, in slot order; a non-brave occupant stops the dispatch of anyone after it [unverified in play]),
   each joining its roster (cap 6 / 8 / 10 by size); nobody is left inside. The site neither breeds nor grows
   until it is built, idle braves nearby may join it and the player can add braves by clicking it. At completion
   the workers leave like any builders and nobody sends them back in (the door pull or the computer's housing
   search re-houses them later). So step 1's "the hut's own people stay all the way through" is ours, not the
   original's ([todo/buildings.md](../todo/buildings.md)).
   - Pre-gathering [exe]: from three quarters of the target (1800), every 128 turns (10.7 s), one occupant brave
     goes out to cut a load at a tree in the hut's wood zone and comes back in; with no tree reachable the hut is
     flagged "no wood nearby". Very likely the community's "three pieces start the upgrade, only two are used".
     Where that wood ends up is not traced.

   Damage while growing [ours, unsure, not traced]: the growing part takes the damage first, like extra health
   on top of the hut; once it is gone, the hut falls back to its size before growing (the growth is lost) and
   then takes damage like any building. Not implemented.

   Wood held by size: uniform, not "+2 per size" as this entry's own earlier draft guessed to check - the
   trace's own "WOOD_HUT_2/_3 300" confirms every size costs the same 3 pieces / 300 wood
   (`BuildingKind::wood_cost`, already 3 for every hut size).
7. **Mana** [exe] (`GameMap::mana_income`, headcount.rs; every `MANA_UPDATE_FREQ` + 1 = 16 turns; the original
   adds it every 4 turns, its gate never reads the file's value, rev/economy.md "Income"), per tribe: sum
   over its people of busy or idle mana (brave 15 / 4, warrior, spy, firewarrior and preacher 5 / 4, shaman 30
   always, wildmen and angel 0), then x `HUMAN_` or, for a computer player, `COMPUTER_MANA_ADJUST` (×1.25, ×0.5;
   8.8 fixed point in the original). "Busy" is probably inside a building or working: [ours] inside a hut, working on a
   building or fetching wood (`headcount::State::Housed`/`Working`). The income charges the spells first, the rest
   goes to the tribe's mana, capped at `MAX_MANA` (rev/economy.md "Mana rules"). Praying at a totem is its
   own gauge (worship.md), not mana.
8. **Auto-work** (done - `GameMap::tend_auto_work`, `enter.rs`; off while `SET_AUTO_BUILD OFF`,
   `GameMap::auto_work`) [ours]: the same genuinely-idle, `HOUSE_DELAY`
   brave as rule 3 (Auto-housing), if that one didn't claim it this tick and it is out in the open (never one
   resting in a building or aboard a vehicle), also looks to help build or
   dismantle - the nearest of its own tribe's sites not yet `Stage::Built` (a fresh plan, under construction,
   or being dismantled) within `SITE_SEARCH_RADIUS_CELLS` (3, tighter than rule 3's 8: a site is usually
   staffed by braves already standing right next to it) that doesn't already have `MAX_AUTO_WORKERS` (4) hands
   on it, assigned exactly as `Order::Build` would (`GameMap::assign`). **Open question, left for a spec
   session**: rev/people.md "Idle behaviour" reads the exe's own closest match for this (`0x4D9B50`, "an
   idle unit periodically relocates to any work site with free capacity") as gated to AI-controlled tribes
   only (`tribe_struct+0xC1F == 1`), never running for the player's own tribe - a player's own recollection of
   a human-controlled idle brave autonomously joining a construction site contradicts that reading, and is
   what this item implements instead (for the player's own tribe); a coding session cannot itself recheck the
   gate against the exe (clean-room), so this stays flagged rather than resolved. The `MAX_AUTO_WORKERS` cap
   exists because a crowded site churns through its few height/wood-delivery points fast enough that extra
   idle bystanders just end up contending over the last one (found live: at 16 workers sharing 8 flatten
   points, the one standing right on the very last point kept losing it to a wood-fetch errand - `work_on`'s
   own fetch-before-flatten order - every time it went free for even a tick, a separate, pre-existing bug this
   surfaced rather than caused, buildings.md "Building it", [backlog](../todo/buildings.md)).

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
   unit already of the hut's kind is trained all the same and comes out unchanged.
2. **Queue**: one standing spot per unit (`game_core::slots`), starting at the front door and going on around
   the building; when a ring is full it goes on next to it, folding back like a snake. Queued units stand on the
   map, selectable and orderable as usual. When the head goes in, or a queued unit is given another order and
   leaves, everyone behind it moves up one spot.
3. **One at a time**: the head of the queue walks in by the door and is trained for a while. The hut's tooltip
   shows the training progress, and the unit inside can be selected. In the original [exe] the bar is the training
   building's stored mana over its cost, blinking while it is short of mana (rev/buildings.md "The panel's
   training bar"). [player, reaffirmed; measured 2026-12-15]: one at a time, never five together (rev/buildings.md
   "Training buildings", "The queue at the door": 8 braves sent on one order into a fresh warrior hut). The next
   in the queue is admitted 12 turns after the previous one comes out, walks in for about 20 turns, and trains
   66-68 turns (rule 4): a specialist every ~100 turns. Someone who reaches the door while another is inside or
   still walking in restarts its order and joins the back of the queue, so the training order is not the queue
   order. The code reads 5 slots and a joint conversion, but that never shows in play; which test enforces one at
   a time is not identified, so keep `capacity` 1. (The earlier "1 752 turns between the first two, unexplained"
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
unit (`Order::Enter`), a follower walks to its door; coming within `QUEUE_REACH` (2.6 cells per axis) of it, it goes
straight in when nobody queues, nobody else is let in and walking (`Building::admitted`) and there is room, else
joins the end of the queue (`Building::queue`) as `Action::Queuing`: the queue builds up in the order people arrive,
chained from the door. Each rank has its spot (`queue_spot`): a quarter cell apart (`QUEUE_STEP`) along the
walls at the door's distance, from beside the door (the doorway stays free) round the building; a full lap goes on
a row further out, turning the other way [ours: past one lap is not traced]. A spot on ground nobody can walk on
(another building, the sea) or already given gives way to the nearest free one within 2 cells, failing that one near
the door [user's account of the game]; someone with no way to its spot is stranded (arms up, losing health). The
spots are kept on the building (`queue_spots`, `spots_on`): extended as the queue grows, found again when the
ground changes. At its spot each one faces the one ahead (the head
faces the door) [ours]. Anyone given another order leaves the
queue and those behind move up at once [ours: the original ripples, 2 turns per rank]. The head goes in when there
is room and the admission gate is open: `ADMIT_GAP` (16) turns after one went in, `LEFT_GAP` (12) after one came
out [exe]. Queued people count as working (`headcount`). Not yet: queued orders carried over, those already of the
building's kind letting others pass (and a specialist inside an idle training hut put out for a brave waiting),
late arrivals at the door sent to the back of the queue, the computer players' cost, damage sending the trainee
out. One inside at a time is right (measured 2026-12-15), not the exe's count of five.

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
  the shaman counts towards breeding; where a growing hut's pre-gathered wood goes. Answered since: the population
  band (flat bands of 10 people, rule 5), the red bar (rule 6), the wood per size (uniform), idle braves housing
  themselves (rule 3), the training time (none fixed, rule 4; 66-68 turns for a human warrior with enough income),
  one trainee at a time (rule 3), who builds when a hut grows (its occupant braves, sent automatically, rule 6) or
  is repaired (nobody is sent: idle braves after 256 idle turns, or the player's braves; rev/buildings.md
  "Repairs: who rebuilds a damaged building").
