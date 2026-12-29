# The pass and the sea

**Stage:** made (2026-12-29), checked by the simulated player only; the user has not played it.
Code: `crates/level-maker/src/campaign/the_pass_and_the_sea.rs`, its scripts beside it.

## Story and goal
Green lives behind a wall of rock with one pass, and eats the player's coast. Yellow keeps to her island. Won when Green has nobody left.

## What it teaches
Boat hut and firewarrior training (easy, then across the sea), Erosion (hard).

## Map
Meadow. Player at (84, 88), Green at (82, 28), the wall from coast to coast at z 45 to 60 with its pass at x 76 to 83. Yellow's island round (22, 84) with the firewarriors' ruins at (18, 76). Boats at (62, 86), Erosion at (79, 66) before the pass.

## Tribes
- Player: 20 people, 6 buildings.
- Green: 21 people, 7 buildings, towers and four warriors in the pass. Attacks from 8 minutes, 6 people, one more each time up to 10, 3 minutes of rest; Erosion's pyramid taken brings her within 40 seconds. She bites the coast from 6 minutes, every 5, in three places in turn.
- Yellow: 9 people, 3 buildings; never attacks.

## Messages
The texts are in `assets/levels/the-pass-and-the-sea/lang/`; this table is what they were when the level was made.

| Number | When | Text |
|---|---|---|
| 1 | at the start | The pass in the north is guarded, and storming it would cost us dearly. Build inland: Green takes the coast. The ruins in the west of our land teach how to build boats. |
| 2 | boats learnt | Boats: five people each. Yellow's island is across the western sea. She will not attack us, but she will not let us in either. |
| 3 | firewarriors learnt | Fire that flies. Our firewarriors hit from afar, and further still from a height. Keep warriors in front of them. |
| 4 | Erosion learnt | Erosion. What Green does to our coast we can do to her wall: wash it down, and the way is wide open. |
| 5 | her first bite of the coast; shows it | She is eating the shore! She will do it again, always along the sea. Do not rebuild there. |
| 6 | Green has nobody left; won 10 seconds later | Green is silent. She has given me something back: this land, whole and green, and the day it was broken. Somebody broke it. |

## Numbers
- 74 wild people, 68 trees.
- Simulated medium player: won at 23 to 29 minutes in three games of four, not over at 40 in one, through the pass, without the island.

## Decisions
- The story is told by Red's script, who is not on the map.
- The foot of a cliff by the sea can be walked (the game's rule, level-format.md "Making a level"): a long, thin way round each end of the wall exists.

## Tests
None by the user yet.
