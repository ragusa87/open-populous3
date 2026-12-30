# The shelf

**Stage:** made (2026-12-29), checked by the simulated player only; the user has not played it.
Code: `crates/level-maker/src/campaign/the_shelf.rs`, its scripts beside it.

## Story and goal
Red woke on a narrow shelf under the northern cliffs. Take her village.

## What it teaches
Warrior training (easy pyramid), Blast (hard one), fighting by numbers and away from edges.

## Map
Highland. A wide valley round (58, 92) for the player, with groves, wild people and a stream; Red on a step of rock round (62, 33), one ramp up to it. Warrior training at (78, 90) by the village, Blast at (56, 63) between the two.

## Tribes
- Player: 7 people, one hut. Knows Convert.
- Red: 10 people, two buildings. Attacks from 6 minutes at the soonest, 3 people, one more each time up to 6, 4 minutes of rest; 3 minutes once the player has over 35 people. The first waits until the player has 30 people or 3 warriors, 10 minutes at the latest. She throws one Blast into the fields in the first attack. If the player takes the Blast pyramid first, she comes 40 seconds later.

## Messages
The texts are in `assets/levels/the-shelf/lang/`; this table is what they were when the level was made.

| Number | When | Text |
|---|---|---|
| 1 | at the start | Red is watching us from her shelf. She will come early, while we are few. The ruins east of the village are safe: warriors were trained there once. |
| 2 | warrior training learnt | Now we can build a warrior hut. Send braves into it: five warriors will hold the fields. |
| 3 | Blast learnt | Blast. I felt it before I knew it. Red has seen the light over the ruins: she will not wait much longer. |
| 4 | her first attack leaves | Here she comes, with Blast. Fight her in the valley, away from the edges, and stay many: she only has a few people. |
| 5 | she has lost too many to attack again, at the side | Red has lost too many people to go on. Her shelf is ours to take. |

## Numbers
- Room for more than twice as many huts in the valley as on the shelf (its test).
- Simulated medium player (2026-12-30): won 6 games of 6 at 7 to 12 minutes.

## Decisions
- The player's advantage is room and wood; Red's housing is held low by her script (`HOUSE_PERCENTAGE`).

## Tests
None by the user yet.
