# The tick backlog

Open work on the tick, orders and coordinators. Facts and traced behaviour:
[architecture.md "The tick"](../architecture.md#the-tick), [coordinators.md](../specs/coordinators.md),
[units.md](../specs/units.md). Priority tier: 1 (see [TODO.md](../../TODO.md)). Tick/remove an item in the commit
that does it; add what you leave undone.

## Orders
- [ ] Order model: ours is one FIFO `Unit::queue`; the original has one primary slot (autonomous behaviour only,
  outranking without erasing) and 8 secondary slots ([units.md "Order slots"](../specs/units.md#order-slots-in-the-original)).
  Left: whether a model closer to that is needed at all (solo play lines up already).
- [ ] [spec] Patrol points (rev/orders.md "Formations, guard posts and sidestepping", units.md "Patrol orders"): players
  use Ctrl+Alt + click for a cycle of up to 8 points and a double-click to jog on one spot, which the analysis does not
  explain (guard-post orders found never done, so units would hold the first). Find: what a Ctrl+Alt click on open
  ground sends; what moves a unit on to its next point (arrival, a number of turns, a lap of the ring?); whether one
  point is circled; what the double-click does; whether a point may be a person or a building.
- [ ] Then follow it: one point circled rather than stood on, jogging on a double-clicked one.
- [ ] [spec] Formation edge cases, live (rev/orders.md "Formation membership: exact type match, never mixed"; the
  mixed-type rule is confirmed live): (1) wildman: sample every wildman's state and formation flag for minutes on a
  level with wildmen, through a Blast/Swamp push, a failed and a successful Convert and an AI Convert; record any
  turn a wildman is in state 10 (static: no path found); (2) vehicle passenger: statically reachable by the ring
  scan; board 2+ braves into a parked boat, walk 3+ braves of the tribe on one move order past it within 3 cells,
  and record whether a passenger is enlisted (controller member lists), then dropped; repeat with the passengers
  themselves given a move order. Then decide whether ours should let a seated passenger be swept in.
- [ ] [spec] Formations and routes (units.md "Formations", our guess): what keeps walkers whose route goes round a bay
  or a cliff from being led straight at their target, back into it: is the heading compared the walker's current one,
  the one to its next route point or to its target; does a member dropped by a refused step join again?

## World views
- [ ] (architecture.md "Client: world visuals") the landing dust (`units::dust`) as a `WorldView` once touchdowns
  are kept in game-core (a unit's landing tick), so a rejoining client draws it too; the sinking totem's smoke
  once totems have ids.
