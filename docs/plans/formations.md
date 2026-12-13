# Formations: marching blocks as traced

**Status (2026-12-13):** step 0 done (0b08e7d: one formation per person kind, never mixed). Steps 1-5 done in one
commit (780fa29, they only work together): formations form on the way, march, lead their members and break up as
traced, units.md "Formations" rewritten. Step 6 done: the debug overlay draws them (`formation_marks`), `MARCH=x,z`
sets up a shot. Next: step 7 (coordinators.md row, plan removed).

## Goal
Replace ours (slots held around the destination, a heading jitter, a drop on `Action::Stranded`) with the traced
formation (pop3-rev-analysis.md "Formations, guard posts and sidestepping" and "Formation membership: exact type
match, never mixed"; units.md "Formations"): a block of one person kind that forms on the way, marches straight on
a fixed heading behind its leader, switches between grid and wedge, and breaks up as members near their own targets.

What the player sees change:
- During the walk: a tight block (4 rows of 3, now and then a V for 64 turns) marching straight, stragglers
  catching up at 1.5x their speed. Today: separate walkers each on their own route.
- At the destination: the block breaks up within 568 of each member's own target, every member taking its own
  standing spot (`slots.rs`, as today). Today: same-kind grids standing side by side.
- A mixed selection: one block per kind, side by side along the same heading.
- An obstacle in the way: the member sidesteps, drops out and walks round alone.

## Model
`Formation` (formation.rs, its own typed list on `GameMap`, ticked where `tend_formations` is now):
- `owner`, `kind` (the person kind, seeded once from the leader, the join filter).
- `leader: UnitId` (stored, not recomputed: see "Open questions").
- `at` (the controller point, moving), `heading` (fixed at creation), `speed` (leader kind's SPEED + SPEED/16).
- `shape` (grid/wedge) with its `Countdown` (timer 32 + rand&31; on 0, 1/8 wedge for 64; back to grid at 24 + rand&7).
- `members: Vec<(UnitId, usize)>`, slot fixed while it stays (as today).
- Members keep their own move order and target: the formation only steers them while they are in it.

Per unit: a 24-turn join cooldown and a "walked for N turns" count (>= 24 to join), in `Unit` (saved: bump
`SAVE_VERSION`).

## Steps (one commit each, tests next to each)
1. Leader and moving point: create from 2+ same-kind same-tribe walkers in rings 0-3 heading within 113/2048,
   leader = closest to its own target, all enlisted that turn (replaces `Command::Formation`'s eager creation:
   formation becomes a per-tick join check in game-core, so the command may go; check game-net's codec and saves).
   The point advances along the heading when the leader is within 72 of it.
2. Slots as traced: grid 4 rows x 3 at 288 behind, wedge (units of 128), turned by the heading; max 11 members.
   Drop our `SLOT_COLS`/`SLOT_SPACING` guesses and the jitter.
3. Member movement: at its slot (within 72) the controller's speed if the leader is in place, else wait; away, its
   own SPEED x 1.5, heading snapped to the slot. Hook into `Unit` walking without touching route planning for
   units outside a formation.
4. Drops: within 568 of its own target (both axes), blown/tumbling, sidestepping (ours: whatever stands in for it,
   see below), heading off by > 113, > 2048 from its slot; cooldown 24; dissolve at <= 1. Removes the
   `Action::Stranded` rule. Joining an existing formation later (same kind, |dx|,|dz| < 2104, heading within 113,
   free slot, slot distance check).
5. Shape rhythm: grid/wedge switch with its timers, from `map.rng`.
6. Debug overlay (F4, `debug_overlay.rs`, already draws the point, slots and member lines): mark the leader (bigger
   ring), the heading (arrow from the point), the shape (grid/wedge colour), members away from their slot (hurrying)
   apart from those in place, and a fading ring where a member dropped out during its 24-turn cooldown.
7. Specs: units.md "Formations" rewritten as done, coordinators.md row 1, the tick.md item removed, plan deleted.

## Open questions
- [spec] Leader leaving: the trace picks the leader once at creation; whether the controller stores it or treats a
  slot as the leader, and what happens when it drops out (new leader, stop, dissolve), is not traced. Ours: stored
  id; on its drop, the member closest to its own target leads and takes the tip slot (guess, tagged in units.md).
- Sidestepping (pop3-rev-analysis.md "Formations, guard posts and sidestepping"): ours has no sidestep search; a
  refused step replans. For the drop rule, a member whose step is refused or that replans drops out (guess).
- `Command::Formation` in the codec and saves: whether to keep it as a no-op for old saves or remove it with the
  save version bump.
- A member's own route while in formation: snapped heading straight at its slot, ignoring its route, as traced;
  terrain refusals go through the drop rule above.

## Touches when done
units.md "Formations", coordinators.md (row 1), architecture.md "The tick" if the order changes, docs/todo/tick.md
(Formations item), savegame.md (version bump), debug overlay docs in README/AGENTS if any mention F4's layers.
