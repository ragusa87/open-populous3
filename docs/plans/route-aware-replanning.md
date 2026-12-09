# Replanning as the original: no reaction to ground changes

**Status (2026-12-09):** replaces the change-log plan (commit 105b328: a log of changed cells, a corridor and
ellipse test per walker), dropped as far costlier than what the original does. Next: implement, in one commit.

## Why
The original keeps no per-walker reaction to moved ground (pop3-rev-analysis.md "Terrain changes: what reacts": a
person only clears its "ground moved" flag). Its only shared cost is the walkability bitmap, rebuilt locally where
the ground changed ("Walkable slope"); ours reads passability straight from the terrain, so it has none. Problems
are met where they happen: a refused step ("Walk-to-cast": sidesteps, a slide, or standing).

Today every walker re-runs A* on any terrain or wall write anywhere (`Unit::planned_on` against
`Ground::revision`): one land bridge or volcano tick replans the whole map, every tick it runs.

## Change
- `Unit::planned_on: Option<(u32, u32)>` becomes `planned: bool` (same for `Vehicle`): whether the current walk
  has its route. A ground change no longer clears it; an order, a retarget, a queue move or a refused step does.
- Walking, attacking, guarding, queuing: keep the route until a step on it is refused (`Step::Blocked`), then
  replan from there, cell by cell (`follow_route`, `approach`: already so).
- Stranded: try again on its own `STRANDED_CHECK` (every 8 ticks, phase by id) instead of on every write.
- Vehicles: same, a refused step clears `planned`.
- Given up, `[ours]`: a walker already under way does not take a shortcut that opens behind it (a land bridge
  cast mid-walk); a new order plans on the new ground. An attacker or guard with no way to its target waits for
  the target to move a cell (`retarget`) instead of retrying on every ground change.
- `Ground::revision` stays (training spots use it).
- Bump `save::SAVE_VERSION` (both types are saved).

## Docs when done
docs/specs/units.md "Pathfinding" (the rule, `[ours]` where untraced), docs/specs/buildings.md "Walking around
buildings" (walls), docs/specs/performance.md (the open pattern goes). Remove the replanning items from
docs/todo/units.md and docs/todo/buildings.md (walls half), add a `[spec]` question: how the original plans a
move order and what it does when a planned route's step is refused (the turn order's "failed-route cache"). Update
the roadmap's Performance row. Delete this plan.
