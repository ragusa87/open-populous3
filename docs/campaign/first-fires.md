# First fires

**Stage:** made (2026-12-29), checked by the simulated player; first feedback from the user under "Tests".
Code: `crates/level-maker/src/campaign/first_fires.rs`, its scripts beside it.

## Story and goal
She wakes alone in a circle of stones, remembering nothing. Won at 30 people; lost if nobody is left.

## What it teaches
Convert, from the pyramid; building only near the circle or near another building of one's own; wood; people born in huts.

## Map
Meadow, one long island. The circle at (38, 66) has flat ground for two or three huts; a valley opens to the east between two ranges, with the wood and more wild people. The pyramid stands on a spur of the north range (57, 49), a ramp up to it.

## Tribes
- Player: the shaman, alone, no spell, no building.
- Nobody else. The messages are sent by the script of Red, who is not on the map (level-format.md "Making a level").

## Messages
The texts are in `assets/levels/first-fires/lang/`; this table is what they were when the level was made.

| Number | When | Text |
|---|---|---|
| 1 | 5 seconds in | I am awake. I remember nothing, not even who I was. There are ruins on the hill to the north-east: something in them calls me. Select me, then click the ruins. |
| 2 | two people or more, after 35 seconds | They follow me. A village starts at the circle: huts can only stand near it, or near another building of ours. There is wood all around. |
| 3 | the first hut stands | Our first hut. The next one can stand near this one, a little further down the valley. That is how we reach the wide ground in the east. |
| 4 | after two minutes, the pyramid unused; shows it | The ruins on the hill are still waiting. Only I can pray at their door. |
| 5 | the pyramid used | I knew this once: the wild people hear me. Pick Convert, then aim at a group of them. The more they are together, the better. |
| 6 | 18 people, at the side | Eighteen of us. People are born in the huts, the fuller the hut the faster. Keep building down the valley. |
| 7 | 30 people; won 8 seconds later | Thirty. We are a people again. And I know now that I was not the only one to wake. |

## Numbers
- 23 wild people, 45 trees.
- Simulated medium player: won at 5 minutes; about 10 is expected of a person.

## Decisions
- The only level that starts with nothing: its lesson is the first hut.

## Tests
- 2027-01-02, the user: the goal of 30 people was not said in the game. Messages 2 and 6 now say it.
