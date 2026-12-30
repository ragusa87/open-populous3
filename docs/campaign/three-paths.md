# Three paths

**Stage:** made (2026-12-29), checked by the simulated player only; the user has not played it.
Code: `crates/level-maker/src/campaign/three_paths.rs`, its scripts beside it.

## Story and goal
A marsh over a drowned village, three paths across. Green closes them in turn with swamps. Defeat her.

## What it teaches
Invisibility (easy), Swamp (hard), choosing one's way.

## Map
Jungle. Player at (60, 94), Green at (66, 26), the paths at (32, 58), (62, 52) and (94, 57), three or four cells wide. Invisibility at (28, 84), Swamp on the island of the middle path (62, 59).

## Tribes
- Player: 25 people, 7 buildings.
- Green: 34 people, 8 buildings, five warriors and a preacher at the end of the east path. A swamp from 4 minutes, every 4, west and middle in turn. Attacks from 7 minutes, 8 people, one more each time up to 12, 3 minutes of rest.

## Messages
The texts are in `assets/levels/three-paths/lang/`; this table is what they were when the level was made.

| Number | When | Text |
|---|---|---|
| 1 | at the start | Three paths: west, middle and east. Green holds the eastern one with warriors and closes the two others in turn. The ruins by the western path teach how not to be seen. |
| 2 | Invisibility learnt | Invisibility hides six people around the place aimed at, never me, and ends as soon as they fight. It is enough to walk past a guard. |
| 3 | Swamp learnt | Swamp. It waits a long time and does not choose its dead. Close her paths before she closes ours, and leave open the one we hold. |
| 4 | her first swamp; shows it | The path is gone: whoever steps in there dies. She closes another one every few minutes. Look before sending anybody. |

## Numbers
- 49 wild people, 60 trees.
- Simulated medium player (2026-12-30): won 5 games of 6 at 11 to 27 minutes, one not over at 48.

## Decisions
- The marsh is shallow sea: a Land Bridge crosses it too, another way to win.

## Tests
None by the user yet.
