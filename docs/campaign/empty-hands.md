# Empty hands

**Stage:** made (2026-12-29), checked by the simulated player only; the user has not played it.
Code: `crates/level-maker/src/campaign/empty_hands.rs`, its scripts beside it.

## Story and goal
No spell answers any more, for anybody. Win back what is needed of five, and defeat Red and Green, with Yellow as an ally.

## What it teaches
No new spell: playing without, then choosing which to win back.

## Map
Highland. Player at (32, 66), Red at (62, 24), Green at (102, 62), Yellow at (66, 102); two ranges in the middle with a hollow between. Convert at (32, 77), Blast (46, 52), Swarm (54, 84), Lightning in the hollow (68, 58), Land Bridge on an island (18, 104).

## Tribes
- Player: 20 people, 5 buildings, no spell.
- Red: 32 people, four warriors of them standing at Blast, 10 buildings. From 6 minutes, on the player and Green in turn, 6 people, one more each time up to 12. Blast back at 5 minutes, Lightning at 11, Firestorm at 20.
- Green: 36 people, 11 buildings: three preachers standing at Swarm, two drum towers over the hollow of Lightning with a firewarrior in each. The same against Red, then the player; Blast at 6 minutes, Swarm at 10, Earthquake at 18. Lightning's pyramid taken turns her on the player.
- Yellow: 23 people, 6 buildings, allied both ways in the header. From 10 minutes, 5 to 9 people against Green and Red in turn.

## Messages
The texts are in `assets/levels/empty-hands/lang/`; this table is what they were when the level was made.

| Number | When | Text |
|---|---|---|
| 1 | at the start | My hands are empty, and so are theirs, for now. Yellow stands with us in the south; she told me my name. The ruins next to the village remember the first spell of all. |
| 2 | Convert back | The wild people hear me again. Blast lies in the north-east behind warriors: send preachers. Swarm in the south-east behind preachers: burn them from afar with firewarriors. Lightning in the hollow, under two towers: a spy can set them on fire. And a boat will take me to Land Bridge, on the island. |
| 3 | Lightning back | Lightning is ours again. Green saw us take the hollow, and she will come for it. |
| 4 | Land Bridge back | The land rises again when I ask. With Swarm or Lightning in hand, that is enough to finish this. |
| 5 | Red has Blast again, at the side | Red has found Blast again by herself. Their spells are coming back, one after the other: waiting will not help us. |

## Numbers
- 95 wild people, 51 trees.
- Simulated medium player (2026-12-30): won 5 games of 6 at 20 to 41 minutes, one not over at 48, with four of the five.

## Decisions
- Each guard is what one kind of unit answers best: preachers against the warriors, firewarriors against the preachers, spies against the towers. Nobody replaces them once they fall.
- Green does not man her towers by herself here (`STATE_POPULATE_DRUM_TOWER OFF`): she would move the firewarriors from tower to tower.
- Swarm's preachers stand on its north side: on the south one Yellow's people attack them at once.

## Tests
None by the user yet.
