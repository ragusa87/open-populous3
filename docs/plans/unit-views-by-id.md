# Unit views keyed by id

**Status (2026-12-09):** steps 1-4 and 5a done (glide, hover, unit views, shadows, building identity by id). Next: 5b (rebuild only
the buildings whose look changed).

Scratch (AGENTS.md "Plans"). Task: docs/todo/tick.md "World views" (units, building views and the unit glide still
keyed by index). Background: architecture.md "Client: world visuals" (views keyed by stable id, `views::plan`).

## Today
- Unit views and shadows are synced by id (`views::despawn_gone`, used by `units::sync_unit_views` and
  `shadow::sync_shadows`), the pattern to copy.
- `buildings::respawn_buildings` still despawns and rebuilds every building view, site mark and label when any
  building's look changes (`same_look` over the whole list) or the map is marked changed (any levelled cell).
- `map.units` is sorted by id (`GameMap::unit_index` binary-searches it), so id lookups are cheap and a sorted
  zip with another id-sorted list is possible.

## Steps (one commit each, `cargo test --workspace` green)
1. [x] **Glide by id.** `SimClock` keeps one id-sorted `Vec<(UnitId, (u16, u16), Option<i32>)>`; `cell_pos(&Unit)`,
   `lift(&Unit, ..)`, `held_lift(&Unit, ..)` look the unit up by id (no index argument, no `same`). Callers in
   `units/mod.rs`, `shadow.rs`, `dust.rs`, `player_shaman_cell` lose their index. Tests: a unit removed before
   another still glides from its own previous spot; a new unit is drawn where it is.
2. [x] **Hover by id.** `HoverTarget::Unit(UnitId)`; readers use `map.unit(id)`. Tests in `selection.rs`/`spy.rs` move
   from indices to ids (`hovered_aim_point` on a gone id stays None).
3. [x] **Unit views by id, synced not respawned.** `UnitView(UnitId)`, `UnitSprite(UnitId)`, `HealthFill { unit:
   UnitId }` plus a `views::ViewOf` on the root; `respawn_views` becomes a sync through `views::plan`: spawn the new
   ids, despawn the gone ones (and every view on a new game, `SimClock::game`), keep the rest. No more rebuild on
   `map.is_changed()`. Audit what is decided at spawn from the unit, now kept for its whole life:
   `Hoverable { health: owner == PLAYER }` (wrong after Convert: compute per frame or update in `animate_views`),
   `BodyHeight`, `HealthFill::shown`, markers' slots. Check with a `just shot` (units drawn, health bar on hover)
   and a `CONVERT=` shot (the converted wildman's bar).
4. [x] **Shadows by id**, the same sync in `shadow.rs`.
5. a. [x] **Building identity by id**: `BuildingView(BuildingId)` (`DrawnBuilding` folded into it), `SiteMark`,
      `VaultModel`, `VaultSlab`, `HoverTarget::Building`, `tooltip::Target::Building`, `hover::building_at`.
   b. **Rebuild only what changed**: per building id, despawn and respawn the view (and its mark, label, height
      and chimney entries) only when that building's look changed (`same_look` per building) or it left; keep
      the rest. The loop body of `respawn_buildings` becomes a function spawning one building.

Not in scope: making units a full `WorldView` (their drawing is spread over `animate_views`, markers, health bars,
hover outlines; the sync is what matters), dust as a `WorldView` (its own tick.md item).

## When done
- architecture.md "Client: world visuals": drop "older visuals still index their models by position (units,
  building views ...)".
- tick.md "World views": remove the units/buildings/glide part (totem smoke and dust stay).
- performance.md backlog "Whole-world respawn": building views (unit views and shadows done) no longer rebuild on terrain
  changes; narrow the item to what is left (trees, sites, totems).
- Delete this plan.
