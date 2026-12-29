# Tools to shape a level's land

**Status (2026-12-29):** proposed, nothing built. Next: the user agrees to it (stage "ready"), then step 1.

Part of [our own campaign](campaign.md), its step 5b: these tools come before the first level's files. What the land should look like is in
[campaign/README.md](../campaign/README.md) "The land"; this plan is how to make it.

## Why
The user wants land that looks real and familiar, not generated, and helpers used again for every level. `crates/level-maker/src/land.rs` has
round islands, cone hills, round lakes and square level ground, with one size of noise: that is what looks generated.

## Approach
- The large shapes are drawn by hand in each level's code, as curves through a few points; the tools add the small ones.
- Same rules as today: integers only, the same files on every machine, a seed per level, the map wraps at its edges, heights 0 to 1024.
- Each tool is a small function on `Land`, with its unit tests, and does not know about any level.
- No land copied from the original's levels: only the ranges of the statistics ([level-data.md](../todo/level-data.md)) are used, once known.

## The tools
| Tool | Makes |
|---|---|
| `coast` | an island inside a smooth closed curve through a few points, each point with its shore: beach or cliff |
| `ridge`, `valley` | heights raised or lowered along a curve, with a height and a width at each point, the two sides apart |
| `plateau`, `ramp` | high ground with cliffs round it; a slope people can walk up (levels 7 and 8) |
| `village` | ground level enough to build on, eased into the land around it, its edge uneven |
| `roughen` | small unevenness at several sizes, less on village ground and paths |
| `weather` | the whole land worn as by rain, last, so that the shapes join |
| `wood` | trees over an area by height, slope and distance to the sea, unevenly spaced |
| checks | a walk exists between two places, or does not; room for so many huts; sea wider than Land Bridge |
| `picture` | an image from above, heights in bands and steep ground marked, without starting the game; to a scratch folder |

The checks use the game's own rules (`walkable`, `placement`, `cast_range`), not copies of them.

## Steps
- [ ] 1. `picture` first, to judge all the others; Two shores as it is now, to compare.
- [ ] 2. Curves, then `coast`, `ridge` and `valley`.
- [ ] 3. `village`, `plateau` and `ramp`, with the checks for walking and building.
- [ ] 4. `roughen` and `weather`; that they keep village ground and ramps usable is a test.
- [ ] 5. `wood`.
- [ ] 6. Two shores made again with them, same places and rules of play; the user compares before and after, and plays it.
- [ ] 7. How to use them in level-format.md "Making a level" and the skill `make-level`; the old shapes removed if nothing uses them. This plan
  deleted, step 5b ticked in [campaign.md](campaign.md).

## Open questions
- Whether Two shores is made again or a new sample level is added beside it.
- How strong `weather` can be before the land drawn by hand is lost: judged on pictures.
