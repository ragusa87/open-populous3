# Four shores

**Stage:** made (2026-12-29), checked by the simulated player only; the user has not played it.
Code: `crates/level-maker/src/campaign/four_shores.rs`, its scripts beside it.

## Story and goal
Green raises a bridge to the player's island and attacks over it. Her pyramid teaches the same spell, which leads to an island only a bridge reaches: praying at its totem sends an Angel of Death on her village and wins.

## What it teaches
Drum tower (easy), Land Bridge (hard), holding a narrow place, protecting a prayer.

## Map
Jungle. The player's island round (28, 72); Green's outpost with the pyramid at (68, 66), joined by a neck to her village at (96, 32); the totem's island at (72, 98). Her bridge comes from (58, 68) to (46, 70).

## Tribes
- Player: 10 people, 3 buildings. Knows Convert and Blast.
- Green: 13 people, 3 buildings, three warriors on guard at the outpost. Her bridge at 5 minutes 30, first attack at 7, 3 people, two more each time up to 8, 3 minutes 30 of rest. The first waits until the player has 30 people or 4 warriors, 11 minutes at the latest. Three of the player's people at the totem bring her last attack at once, 10 to 12, to the death.

## Messages
The texts are in `assets/levels/four-shores/lang/`; this table is what they were when the level was made.

| Number | When | Text |
|---|---|---|
| 1 | at the start | There is sea on every side of us, and Green on the other shore. The ruins in the south teach how to build drum towers. Let us be ready before she finds a way. |
| 2 | her bridge rises; shows its end | The land rises from the sea! Her bridge will stay, and so will her warriors. Its end is narrow: that is where to hold her. It is also our way to the ruins on her side. |
| 3 | Land Bridge learnt; shows the totem | Land Bridge. Now the sea is a road. The totem on the southern island was out of everyone's reach: take people there and pray. |
| 4 | three people at the totem, at the side | Green has understood what we are doing. Everything she has is coming. Hold until the prayer ends. |

## Numbers
- 48 wild people, 50 trees.
- Simulated medium player: won at 11 minutes, a little fast.

## Decisions
- The angel is seen at work for 30 seconds before the level ends.
- Defeating her village outright wins as well.

## Tests
None by the user yet.
