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
- [ ] AI marker guards (same section): guard rings at each marker given through the AI template queue to the
  selected recruits; with two markers the group holds the first (the ring never completes); one marker: preachers
  move there, then a ring for all; "only stand at markers": enter the marker's building or move there.
- [ ] Formation slots by index ([units.md "Formations"](../specs/units.md#formations-done-formationrs),
  rev/orders.md "Formations, guard posts and sidestepping"): a joiner takes the lowest free slot, and only if that
  slot is no farther from the formation's target than the joiner is from its own (ours: the free one nearest to
  it, no such test); at creation slots follow the ring-scan order after the leader in slot 0; slot 11 never used.
- [ ] Formation leader = slot 0 (same sections): drop the stored leader id and the closest-to-target re-pick;
  after a drop close each column up front to back, fill an empty slot 0 from slot 1, else 2; keep the first
  leader's point, heading and speed; the point waits for the new leader (within 72).
- [ ] [spec] Formation edge cases, live (rev/orders.md "Formation membership: exact type match, never mixed"; the
  mixed-type rule is confirmed live): (1) wildman: sample every wildman's state and formation flag for minutes on a
  level with wildmen, through a Blast/Swamp push, a failed and a successful Convert and an AI Convert; record any
  turn a wildman is in state 10 (static: no path found); (2) vehicle passenger: statically reachable by the ring
  scan; board 2+ braves into a parked boat, walk 3+ braves of the tribe on one move order past it within 3 cells,
  and record whether a passenger is enlisted (controller member lists), then dropped; repeat with the passengers
  themselves given a move order. Then decide whether ours should let a seated passenger be swept in.

## Burning buildings
- [ ] The fire sound (needs audio) and a stats tab reading `fires_put_out` (nothing surfaces it yet, like
  `melee_wins`/`melee_deaths`).
- [ ] Edge cases left after the timeline matched the original (buildings.md, rev/fire.md "Burning
  building"): (1) a kind with no wood cost - the original creates the stock at the type's full table cost on the
  hit turn, so a 0-cost kind goes to -100 and is destroyed by its first burn unless fireproof, where ours keeps it
  standing; check which 0-cost kinds can burn and the gate (500 wood in the original's table, 0 in ours);
  (2) the original lights 4 flames around a big hut's footprint (ours: one), and smoke puffs plus embers stream
  up along the building from the throw-out turn on (`smoke::damage` covers the hit only).

## Panic
- [ ] Panic at an obstacle (rev/orders.md "Formations, guard posts and sidestepping"): it sidesteps like any
  walker (headings ±170 .. ±1020/2048 alternating, then back to its heading), never halts; ours turns a quarter.
  The scream exists: sound 0x51 (`v_onfire`) every turn of the panic run.

## World views
- [ ] (architecture.md "Client: world visuals") the landing dust (`units::dust`) as a `WorldView` once touchdowns
  are kept in game-core (a unit's landing tick), so a rejoining client draws it too; the sinking totem's smoke
  once totems have ids.
