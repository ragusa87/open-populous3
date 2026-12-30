# Burning ground

**Stage:** made (2026-12-29), checked by the simulated player only; the user has not played it.
Code: `crates/level-maker/src/campaign/burning_ground.rs`, its scripts beside it.

## Story and goal
Land that shakes from six pits until they are filled. Red watches with her lightning. Defeat her.

## What it teaches
Flatten (easy), Lightning (hard), Magical Shield from totems.

## Map
Lava. Player at (38, 88), Red at (90, 34) beyond a rift. Pits at (50, 80), (30, 74), (56, 98), (52, 64), (74, 82), (80, 52). Flatten at (62, 92), Lightning at (44, 48). Two shield totems; a mana totem rises at (46, 98) once Flatten is learnt.

## Tribes
- Player: 15 people, 5 buildings.
- Red: 17 people, 5 buildings. Attacks from 7 minutes, 5 people, two more each time up to 10, 3 minutes of rest. The first waits until the player has 35 people or 7 warriors, 11 minutes at the latest.
- The pits: one at a time in turn, from 5 minutes, then every 4 minutes 40; told 20 seconds before. A pit whose ground is 70 or higher is filled and stays quiet.

## Messages
The texts are in `assets/levels/burning-ground/lang/`; this table is what they were when the level was made.

| Number | When | Text |
|---|---|---|
| 1 | at the start | Six pits, and the ground trembles around them. The nearest is just north-east of the village. A Land Bridge that ends in a pit fills it. The totems here give a shield that lightning does not pierce. |
| 2 | Flatten learnt; the mana totem rises | Flatten brings the ground to the height of the place aimed at. To fill a pit, aim beside it, never into it. And another totem has just risen south of the village: it gives mana. |
| 3 | Lightning learnt | Lightning. One bolt for a group, a tower or a shaman. Red has no shield. |
| 4 | a pit is about to shake; shows it | The earth is about to shake around this pit. Move away from it, or fill it now: once full, it stays quiet for good. |
| 5 | her first attack leaves | Red comes while we repair. Her lightning strikes slowly: shield a group, and let it walk in front of me. |

## Numbers
- 51 wild people, 48 trees.
- Simulated medium player (2026-12-30): won 5 games of 6 at 7 to 16 minutes, one not over at 48, without filling a pit.

## Decisions
- The pits are after an original mechanic (README.md "Level 5, so far"), ours shaking instead of erupting. Each smokes from the start until its
  ground is filled.
- Flatten levels to the height aimed at, so the text says to aim beside the pit.

## Tests
None by the user yet.
