# High islands

**Stage:** made (2026-12-29), checked by the simulated player only; the user has not played it.
Code: `crates/level-maker/src/campaign/high_islands.rs`, its scripts beside it.

## Story and goal
Plateaus in the snow, too far apart for a bridge. Red comes by balloon. Land on her island and defeat her.

## What it teaches
Balloon workshop (easy), Whirlwind (hard), guarding against people who land.

## Map
Snow. The player's plateau round (30, 82) and a second one at (62, 98) with the workshop's ruins, joined by a narrow back; a low island with Whirlwind at (66, 60); Red's plateau round (98, 32). A beach with a slope on the second plateau (east) and on Red's (south-west).

## Tribes
- Player: 21 people, 6 buildings, firewarriors included.
- Red: 22 people, 6 buildings, three warriors on the low island. By balloon from 8 minutes, 2 people, one more each time up to 8, 3 minutes of rest, always landing on the same field.

## Messages
The texts are in `assets/levels/high-islands/lang/`; this table is what they were when the level was made.

| Number | When | Text |
|---|---|---|
| 1 | at the start | Red comes by balloon, a few at a time. Keep guards on the open field, and do not build everything in one place. The ruins on our second plateau, over the ridge, teach how to fly. |
| 2 | balloons learnt | Balloons: two people each, and they land anywhere. They cost a lot of wood. A firewarrior shoots further from up there. |
| 3 | Whirlwind learnt | Whirlwind. It lifts people, and tears the wood out of buildings. Send it through her village before we land. |
| 4 | her first balloons leave; shows the field | Balloons over the field! They always come down here. Meet them as they land, while they are few. |

## Numbers
- 52 wild people, 44 trees, most on the player's side.
- Simulated medium player (2026-12-30, 10 fighters a landing): 4 games of 6 won at 28 to 45 minutes, by balloon, the others
  not over at 48. It was 15 to 33 minutes with 6 a landing while Red's people still ran after passing balloons.

## Decisions
- Boats are another way, on purpose, for whoever learnt them in 7.

## Tests
None by the user yet.
