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
- [ ] Patrol points (rev/orders.md "Formations, guard posts and sidestepping"): the original's 8-slot queue
  is only for queued building plans (braves) and guard posts (kind 11 ring at a cell, never a building,
  scan 6 x 6);
  engagement is reactive only, and a guard-post order never completes, so units hold the first post. Revisit our
  `units.md` "Patrol orders" (Ctrl+Alt patrol points have no counterpart found).
- [ ] [spec] Formation edge cases, live (rev/orders.md "Formation membership: exact type match, never mixed"; the
  mixed-type rule is confirmed live): (1) wildman: sample every wildman's state and formation flag for minutes on a
  level with wildmen, through a Blast/Swamp push, a failed and a successful Convert and an AI Convert; record any
  turn a wildman is in state 10 (static: no path found); (2) vehicle passenger: statically reachable by the ring
  scan; board 2+ braves into a parked boat, walk 3+ braves of the tribe on one move order past it within 3 cells,
  and record whether a passenger is enlisted (controller member lists), then dropped; repeat with the passengers
  themselves given a move order. Then decide whether ours should let a seated passenger be swept in.

## Burning buildings
- [ ] A stats tab reading `fires_put_out` (nothing surfaces it yet, like
  `melee_wins`/`melee_deaths`).

## World views
- [ ] (architecture.md "Client: world visuals") the landing dust (`units::dust`) as a `WorldView` once touchdowns
  are kept in game-core (a unit's landing tick), so a rejoining client draws it too; the sinking totem's smoke
  once totems have ids.
