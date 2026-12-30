# Between two fires

**Stage:** made (2026-12-29), checked by the simulated player only; the user has not played it.
Code: `crates/level-maker/src/campaign/between_two_fires.rs`, its scripts beside it.

## Story and goal
Red and Green at war over the old battlefield, the player's village at its south gate. Defeat both.

## What it teaches
Firestorm and Earthquake (both hard), using two enemies against each other, Bloodlust from totems.

## Map
Desert, one land. Player at (64, 98), Red at (26, 36), Green at (102, 36), the field round (64, 57) with three totems. Firestorm at (30, 60), Earthquake at (98, 60). Shoulders of rock leave each village its gate to the field.

## Tribes
- Player: 27 people, 7 buildings.
- Red: 35 people, 11 buildings, four of them drum towers. From 5 minutes, first on Green, then on the player, in turn; 8 people, one more each time up to 12, 3 minutes of rest.
- Green: the same, from 8 minutes, first on Red; 3 minutes 30 of rest. Taking Earthquake turns her next attack on the player.
- Both leave a player with under 12 people alone.

## Messages
The texts are in `assets/levels/between-two-fires/lang/`; this table is what they were when the level was made.

| Number | When | Text |
|---|---|---|
| 1 | at the start | They fight each other more than they fight us. The three totems on the battlefield give rage: six warriors who hit three times harder for a while. Neither of them prays there. |
| 2 | Firestorm learnt | Firestorm, Red's own. It rains on friend and enemy alike. Green's village would burn well. |
| 3 | Earthquake learnt | Earthquake, Green's own. It opens the ground and swallows buildings. Red's stand close together. |
| 4 | Red's first attack; shows the field | It has begun: Red marches on Green across the old field. One of them will come for us next. |
| 5 | Green has nobody left, at the side | Green is gone. Red has only us left to fight. |
| 6 | Red has nobody left, at the side | Red is gone. Green has only us left to fight. |

## Numbers
- 74 wild people, 60 trees. Three charges in each totem, 5 people to pray.
- Simulated medium player (2026-12-30): won 5 games of 6 at 19 to 37 minutes, one not over at 48.

## Decisions
- Neither enemy ever prays at a totem.

## Tests
None by the user yet.
