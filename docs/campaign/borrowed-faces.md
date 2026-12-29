# Borrowed faces

**Stage:** made (2026-12-29), checked by the simulated player only; the user has not played it.
Code: `crates/level-maker/src/campaign/borrowed_faces.rs`, its scripts beside it.

## Story and goal
Yellow's spies walk in with the player's colours. Defeat her.

## What it teaches
Spy training (easy), Hypnotism (hard), watching the one way in.

## Map
Jungle. The player's bowl of rock round (36, 86), open to the east; the spies' ruins just outside at (66, 80); Hypnotism at (64, 32) under two of Yellow's towers; her village at (90, 36).

## Tribes
- Player: 18 people, 6 buildings.
- Yellow: 21 people, 7 buildings. Her spies set fires from 6 minutes, never while an attack is on its way. Attacks from 8 minutes, 6 people, two more each time up to 12, 3 minutes of rest; Hypnotism in them.

## Messages
The texts are in `assets/levels/borrowed-faces/lang/`; this table is what they were when the level was made.

| Number | When | Text |
|---|---|---|
| 1 | at the start | There is one way into our bowl, in the east. Keep a few people there, and when somebody you did not send walks in, click them: a spy loses our face at once. The ruins outside the entrance taught those faces. |
| 2 | spies learnt | Spies. Dressed as one of hers, a spy walks past her guards and sets a building on fire. While they run, others can pass. |
| 3 | Hypnotism learnt | Hypnotism. For a short while her people are ours, and then they remember. Use them quickly. |
| 4 | her spies start | Fire in the village! Those were not our people. Look for strangers near the buildings; and when they burn, her warriors are not far. |

## Numbers
- 29 wild people, 67 trees.
- Simulated medium player: won at 27 and 32 minutes, not over at 52 in one game of three.

## Decisions
- One trouble after the other: no spies during an attack.

## Tests
None by the user yet.
