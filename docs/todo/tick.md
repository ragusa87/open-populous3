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
- [ ] Patrol points (pop3-rev-analysis.md "Formations, guard posts and sidestepping"): the original's 8-slot queue
  is only for queued building plans (braves) and guard posts (kind 11 ring at a cell, never a building,
  scan 6 x 6);
  engagement is reactive only, and a guard-post order never completes, so units hold the first post. Revisit our
  `units.md` "Patrol orders" (Ctrl+Alt patrol points have no counterpart found).
- [ ] AI marker guards (same section): guard rings at each marker given through the AI template queue to the
  selected recruits; with two markers the group holds the first (the ring never completes); one marker: preachers
  move there, then a ring for all; "only stand at markers": enter the marker's building or move there.
- [ ] [spec] Formation joining (pop3-rev-analysis.md "Formations, guard posts and sidestepping"): what the "slot
  distance check (<= 64 difference)" compares when a walker joins an existing formation, and which slot a newcomer
  takes (ours: the free one nearest to it, units.md "Formations").
- [ ] [spec] Formation leader (pop3-rev-analysis.md "Formations, guard posts and sidestepping"): the leader is picked
  once at creation (closest to its own target); is it stored on the controller or a slot (the tip), and when it drops
  out is a new one picked (how), does the block stop, or dissolve? Ours guesses: stored, re-picked the same way
  ([units.md "Formations"](../specs/units.md#formations-done-formationrs)).
- [ ] [spec] Formation membership live check (pop3-rev-analysis.md "Formation membership: exact type match, never
  mixed"): this session's read of the disassembly is solid but untested live (no Wine/display available) - select
  braves and warriors together, give one move order over open ground, and record which formation controllers each
  person joins (controller ids and member lists), to confirm the exact-type-only membership rule and settle two
  inferred-not-traced points: whether a wildman can ever be in state 10 long enough to be a candidate at all, and
  whether an embarked vehicle passenger is ever reachable by the ring scan.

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
- [ ] Panic at an obstacle (pop3-rev-analysis.md "Formations, guard posts and sidestepping"): it sidesteps like any
  walker (headings ±170 .. ±1020/2048 alternating, then back to its heading), never halts; ours turns a quarter.
  The scream exists: sound 0x51 (`v_onfire`) every turn of the panic run.

## World views
- [ ] (architecture.md "Client: world visuals") the landing dust (`units::dust`) as a `WorldView` once touchdowns
  are kept in game-core (a unit's landing tick), so a rejoining client draws it too; the sinking totem's smoke
  once totems have ids.
