# Blown slide on slopes, move arrival, walk-to-cast steering

**Status (2026-12-08):** steps 1-2 done (`physics::blown_ground_turn`; `unit::arrived_near`, direct move orders only: internal walks go all the way, ours); next: step 3. Spec: pop3-rev-analysis.md "Blown on the ground: slope push and friction",
"Walk-to-cast (person state 38) and move arrival" (in "Range"). Measuring tool: `cargo run -p game-core --example
cast_log -- <levl2079.dat> <out.log>` (tutorial Blast lesson).

## Steps
1. Blown on the ground (`unit.rs`, `physics.rs`): every turn a blown person starts on the ground, the slope push
   (3/8 of the cell's height drop along x and z, zero across a valley crease), friction only where it stands on a
   walkable spot, caps, move, then it settles only on a walkable spot and slow enough. Walkable here: the cell's
   corners within `WALK_ALT_DIFF2` 384 of each other (the original tests the quarter's own triangle, a guess until
   the walkable-quarter rule replaces `MAX_CLIMB`, units backlog "Steep ground"). Slope from `height_at` 32 units
   either side (ours is bilinear, the original's a triangle).
2. Plain move arrival (`unit.rs`): a walk with nothing to do at its end counts as arrived on an every-4th-turn check
   within 216 per axis for a shaman, 440 for other people.
3. Walk-to-cast on foot (`unit.rs`, `map.rs`): no route; speed = walk speed + rand % (speed / 4); aimed once, re-aimed
   every 4 turns turning at most 45° a turn; a blocked step: no move while turning, else the sidestep search (11
   headings ±170..±1020 in 2048ths, at speed then twice it, held a few turns), else stand; never gives up. The cast
   check every 4th turn, one arrival turn, then the spell at the target cell's centre. No charge: 8 more turns.

## Touches when done
docs/specs/units.md "Physics" and the walking section, docs/specs/spells.md (Blast row: walk-to-cast),
docs/todo/units.md (physics item: slope), docs/todo/spells.md (Tutorial Blast lesson item).
