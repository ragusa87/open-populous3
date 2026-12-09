# Unit views keyed by id

**Status (2026-12-09):** planned, nothing done. Next: step 1 (the glide by id).

Scratch (AGENTS.md "Plans"). Task: docs/todo/tick.md "World views" (units, building views and the unit glide still
keyed by index). Background: architecture.md "Client: world visuals" (views keyed by stable id, `views::plan`).

## Today
- `units::respawn_views` and `shadow::respawn_shadows` despawn and rebuild every unit view and shadow whenever
  `CurrentMap` changes (any levelled cell) or the unit count changes (a death shifts every index). Each view carries
  its list position: `UnitView(usize)`, `UnitSprite(usize)`, `HealthFill { unit: usize }`, `UnitShadow(usize)`.
- `SimClock` keeps `prev_ids`/`prev`/`prev_heights` by position; `cell_pos`, `lift` and `held_lift` take the index and
  check `prev_ids[i] == unit.id` to avoid gliding from another unit's spot.
- `hover::HoverTarget::Unit(usize)` is a position too: read by `selection.rs` (aim point, attack/patrol clicks),
  `spy.rs`, `hover.rs` (outline sprite lookup) and the health bar's hover check.
- `buildings::BuildingView(usize)`, read by `burning_buildings.rs` and `sites.rs`, same pattern.
- `map.units` is sorted by id (`GameMap::unit_index` binary-searches it), so id lookups are cheap and a sorted
  zip with another id-sorted list is possible.

## Steps (one commit each, `cargo test --workspace` green)
1. **Glide by id.** `SimClock` keeps one id-sorted `Vec<(UnitId, (u16, u16), Option<i32>)>`; `cell_pos(&Unit)`,
   `lift(&Unit, ..)`, `held_lift(&Unit, ..)` look the unit up by id (no index argument, no `same`). Callers in
   `units/mod.rs`, `shadow.rs`, `dust.rs`, `player_shaman_cell` lose their index. Tests: a unit removed before
   another still glides from its own previous spot; a new unit is drawn where it is.
2. **Hover by id.** `HoverTarget::Unit(UnitId)`; readers use `map.unit(id)`. Tests in `selection.rs`/`spy.rs` move
   from indices to ids (`hovered_aim_point` on a gone id stays None).
3. **Unit views by id, synced not respawned.** `UnitView(UnitId)`, `UnitSprite(UnitId)`, `HealthFill { unit:
   UnitId }` plus a `views::ViewOf` on the root; `respawn_views` becomes a sync through `views::plan`: spawn the new
   ids, despawn the gone ones (and every view on a new game, `SimClock::game`), keep the rest. No more rebuild on
   `map.is_changed()`. Audit what is decided at spawn from the unit, now kept for its whole life:
   `Hoverable { health: owner == PLAYER }` (wrong after Convert: compute per frame or update in `animate_views`),
   `BodyHeight`, `HealthFill::shown`, markers' slots. Check with a `just shot` (units drawn, health bar on hover)
   and a `CONVERT=` shot (the converted wildman's bar).
4. **Shadows by id**, the same sync in `shadow.rs`.
5. **Building views by id** (`BuildingView(BuildingId)`, `burning_buildings.rs`, `sites.rs`), same sync; check
   that `map.buildings` stays id-sorted or use `GameMap::building(id)`.

Not in scope: making units a full `WorldView` (their drawing is spread over `animate_views`, markers, health bars,
hover outlines; the sync is what matters), dust as a `WorldView` (its own tick.md item).

## When done
- architecture.md "Client: world visuals": drop "older visuals still index their models by position (units,
  building views ...)".
- tick.md "World views": remove the units/buildings/glide part (totem smoke and dust stay).
- performance.md backlog "Whole-world respawn": unit views, shadows and building views no longer rebuild on terrain
  changes; narrow the item to what is left (trees, sites, totems).
- Delete this plan.
