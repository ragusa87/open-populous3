# Route-aware replanning

**Status (2026-12-09):** planned, nothing done. Next: step 0 (measure).

Backlog items this closes: "Replanning" in [todo/units.md](../todo/units.md) (Pathfinding) and the walls half of
"Walls: replan only walkers whose route crosses a changed wall" in [todo/buildings.md](../todo/buildings.md).

## Today
- `path::Ground::revision()` is `(terrain revision, walls + blockers revision)`. `Heightmap::set` bumps the terrain
  revision on every cell write, and `Walls::set`/`Blockers::set` bump theirs on any change.
- A unit keeps `planned_on: Option<(u32, u32)>`. `Walking`/`Stranded` (`Unit::tick`), `approach` (attack, guard,
  queue) and `Vehicle::travel` re-run `path::route` (A* + straightening) whenever it differs from the current
  revision. So one land bridge or volcano tick makes every walker on the map replan, every tick it runs.
- The original does not replan on ground changes at all (pop3-rev-analysis.md "Terrain changes: what reacts": a
  person just clears its "ground moved" flag). Our policy is `[ours]`: it only has to be deterministic, and it
  should not make routes noticeably worse than replanning always does.

## Approach
Replan only when a change since `planned_on` could matter to the route. There are two ways it can matter:
1. **The route got worse or blocked:** a changed cell is on the remaining route's corridor (the cells its legs
   cross, as `path::leg_is_clear` walks them, plus a 1-cell margin: a height point is shared by 4 cells, and the
   corner rule looks at side cells), or is the target's cell.
2. **A better route may now exist** (a land bridge cast to reach somewhere): any route costing less than the
   remaining one, C, only goes through cells p with `h(here, p) + h(p, target) < C`, where h is the A* heuristic
   (distance at top downhill speed, admissible). So a change wholly outside that ellipse cannot open a shortcut.
   Test it conservatively per changed rect: the point-to-rect lower bound for each focus, summed. Rounding
   towards replanning is safe; rounding the other way is not.

If neither holds, the walker keeps its route and only moves `planned_on` up to the current revision. A walker in
`Stranded` has no route and no C, so it replans on any change as today (it is waiting for exactly that).

### What it needs
- **A change log** (game-core, deterministic, part of the map state): what changed since a given revision.
  - Terrain: `Heightmap` records the cells it writes. `GameMap::tick` seals them once per tick into merged
    `DirtyRect`s stamped with the revision reached. Keep the last N sealed batches (N to choose in step 0; 8
    ticks?), plus the open, unsealed batch, because units tick between writes of the same tick.
  - Walls and blockers: `Walls::set`/`Blockers::set` already compare old and new. Record the symmetric difference
    of the cell sets into the same log.
  - Query: `changed_since(revision) -> Option<impl Iterator<Item = DirtyRect>>`. `None` when the log no longer
    reaches back that far (a unit idle in a building for a while, a whole-map edit): the caller replans, exactly
    as today.
  - Whole-map writes (the editor, `Heightmap` replaced on load) mark the log as overflowed, so everyone replans
    once.
- **The cost to go** on each route: `timed_cell_path` already has each cell's time. Keep a per-waypoint time
  left alongside `Unit::route`, so C is read at the waypoint the unit is heading for, with no re-sampling.
- **One decision function**, pure and tested on its own: `path::still_good(route, costs, here, target, changes)
  -> bool`. `Unit::tick`, `approach` and `Vehicle::travel` call it before `route_to`.

### Determinism and saves
- The log is simulation state: same inputs give the same log on every client, so the replan decision is the same
  everywhere. It must be built only from writes, never from client-side data (no `TerrainPatches`).
- Routes will differ from today's on some tests (a walker no longer takes an equally fast detour after a far
  change). Fix those tests one by one; a change that breaks a "reaches its target" test is a bug in the
  corridor or ellipse, not a test to relax.
- `Unit`, `Vehicle` and `Heightmap` gain fields (route costs, the log): bump `save::SAVE_VERSION` (no
  compatibility before v1, savegame-compat policy).
- The lockstep checksum (`checksum.rs`) should cover the routes' outcome only (positions), not the log itself.
  Check what it hashes today before adding anything to it.

## Steps
Each step is one commit, with `cargo test --workspace` passing.
- [ ] 0. Measure. An ignored test or `examples/` bench in game-core: 200 and 500 walkers crossing a map while a
  land bridge runs. Record A* calls and time per tick, in the release build, in docs/specs/performance.md. If
  replanning is not a visible cost at 500 walkers, stop here: write the numbers into the spec and move the
  backlog item down instead of doing the rest.
- [ ] 1. Change log on `Heightmap` (cells written, sealed per tick into merged rects, bounded, overflow),
  `changed_since` with tests: writes in two ticks, a query from before the oldest kept batch gives `None`, the
  open batch is included. No behaviour change yet. Bump `SAVE_VERSION`.
- [ ] 2. Walls and blockers feed the same log (the cells that changed). Test: placing a building logs its
  footprint, a no-access change logs its cells.
- [ ] 3. Route costs: `route_to` keeps each waypoint's time left; `path::still_good` with its tests (a change on
  the corridor, one beside it within the margin, one far away, one opening a shortcut inside the ellipse, one
  outside it, the target walled).
- [ ] 4. Walkers use it (`Walking`, `approach`). `Stranded` still replans on any change. Fix route-dependent
  tests. Re-measure with step 0's bench.
- [ ] 5. Vehicles (`Vehicle::travel`) use it too, if step 0 shows they matter; else leave a backlog line.
- [ ] 6. Docs: docs/specs/units.md "Pathfinding" (the rule, tagged `[ours]`), docs/specs/buildings.md "Walking
  around buildings" (walkers whose route crosses a wall change replan: now true), docs/specs/performance.md (the
  numbers). Remove both backlog items, update `TODO.md`'s Performance line and the roadmap row, delete this plan.

## Open questions
- Log granularity: per-cell writes coalesced per tick (proposed), or the `DirtyRect`s effects already return
  from `GameMap::step`? Those are what the client uses, but nothing guarantees every `Heightmap::set` caller
  reports one. A missed write here means a walker walking into the sea, so the log has to sit at `set` itself.
- N, the batches kept: long enough that a walker rarely falls off the end (it replans then, which is only slower).
- The margin around the corridor: 1 cell is the reasoning above. Check it against `leg_is_clear`'s corner rule
  and the slope sampling (every 64 units along a leg) before trusting it.
- Group moves sharing a flow field (the other half of the units.md item) stay out of this plan: a backlog line.
