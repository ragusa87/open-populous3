# The tick backlog

Open work on the tick, orders and coordinators. Facts and traced behaviour:
[architecture.md "The tick"](../architecture.md#the-tick), [coordinators.md](../specs/coordinators.md),
[units.md](../specs/units.md). Priority tier: 1 (see [TODO.md](../../TODO.md)). Tick/remove an item in the commit
that does it; add what you leave undone.

## Orders
- [ ] Order model: ours is one FIFO `Unit::queue`; the original has one primary slot (autonomous behaviour only,
  outranking without erasing) and 8 secondary slots ([units.md "Order slots"](../specs/units.md#order-slots-in-the-original)).
  Left: whether a model closer to that is needed at all (solo play lines up already).
- [ ] Patrol: the whole patrol group engaging an enemy together once one member spots it (`[ours]` design, not
  done: needs a patrol-point-aware hook in `spotting::spot_enemies`/`first_seen`, [units.md "Patrol
  orders"](../specs/units.md#patrol-orders-done-game_corepatrol-game_corehidden_point)).
- [ ] [spec] Patrol: is there a deliberate "attack this unit" patrol slot, or only reactive engagement along move
  points? Can an attack-type point target a building?
- [ ] How the AI script's `GUARD_AT_MARKER`/`GUARD_BETWEEN_MARKERS`/`SET_MARKER_ENTRY` drive the patrol mechanism
  for computer tribes (ai-scripts.md).
- [ ] Formations, guessed or simplified rather than traced ([units.md "Formations"](../specs/units.md#formations-done-formationrs)):
  the slot table and its 16-unit pitch (ours: `slots.rs`'s standing pitch), the controller's jitter rhythm,
  whether the controller advances across the map, the "≥ 568 units off its slot with a bad heading and an
  unreachable path" drop condition (ours: drops on `Action::Stranded`), joining together or one at a time.

## Burning buildings
- [ ] The fire sound (needs audio) and a stats tab reading `fires_put_out` (nothing surfaces it yet, like
  `melee_wins`/`melee_deaths`).
- [ ] Edge cases left after the timeline matched the original (buildings.md, pop3-rev-analysis.md "Burning
  building"): (1) a kind with no wood cost - the original creates the stock at the type's full table cost on the
  hit turn, so a 0-cost kind goes to -100 and is destroyed by its first burn unless fireproof, where ours keeps it
  standing; check which 0-cost kinds can burn and the gate (500 wood in the original's table, 0 in ours);
  (2) the original lights 4 flames around a big hut's footprint (ours: one), and smoke puffs plus embers stream
  up along the building from the throw-out turn on (`smoke::damage` covers the hit only).

## Panic
- [ ] [spec] Does a panicking unit turn at an obstacle (ours: a quarter turn, `[ours]`) or just halt like an
  ordinary walk? A live check (push a unit toward a wall or cliff) would settle it
  ([units.md](../specs/units.md), the `Panicking` row). The panic scream (unconfirmed to exist; only an ambient
  crackle found) waits for audio.

## World views
- [ ] (architecture.md "Client: world visuals") the landing dust (`units::dust`) as a `WorldView` once touchdowns
  are kept in game-core (a unit's landing tick), so a rejoining client draws it too; the sinking totem's smoke
  once totems have ids; units, building views and the unit glide (`SimClock::prev_ids`) still keyed by index.
