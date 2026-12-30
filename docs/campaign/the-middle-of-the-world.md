# The middle of the world

**Stage:** made (2026-12-29), checked by the simulated player only; the user has not played it.
Code: `crates/level-maker/src/campaign/the_middle_of_the_world.rs`, its scripts beside it.

## Story and goal
Four villages round one mountain. Defeat the three others; each leaves a totem in her circle.

## What it teaches
Volcano (hard), fighting one enemy at a time.

## Map
Lava. A table of rock in the middle with Volcano's pyramid (64, 63), a ramp to each village: player (64, 104), Red (22, 62), Yellow (64, 22), Green (106, 62). Ponds between the ramps.

## Tribes
- Player: 32 people, 9 buildings. Every spell but Volcano, every building.
- Red: 31 people, 10 buildings. From 7 minutes, on the player and Green in turn, 8 people, one more each time up to 12, 4 minutes of rest. At 14 minutes she raises a volcano north-west of the player's village, told 30 seconds before.
- Green: 26 people, 10 buildings. From 8 minutes, on Red then the player, as Red. Volcano's pyramid taken: a swamp on the way to her.
- Yellow: 30 people, 10 buildings. From 14 minutes, up to 12 people, 5 minutes of rest.
- Totems once a tribe is gone, one prayer of 6 people each: Red's an Angel of Death on Yellow, Green's a Volcano on Yellow, Yellow's a Ghost Army.

## Messages
The texts are in `assets/levels/the-middle-of-the-world/lang/`; this table is what they were when the level was made.

| Number | When | Text |
|---|---|---|
| 1 | at the start | Red in the west, Green in the east, Yellow behind the mountain. The ruins on top hold the last spell. Each side has one ramp: hold ours, and fight one of them at a time. |
| 2 | Volcano learnt | The Volcano. The fire under the world does what I say. I remember now who used it last. |
| 3 | 30 seconds before her volcano; shows the place | The ground is getting hot in the north-west of our village! Red is calling the fire up. Get everybody away from there, quickly. |
| 4 | Red has nobody left | Red is defeated, and a totem stands in her circle. She left it to us. Pray there, and the angel of the last war will fall on Yellow. |
| 5 | Green has nobody left | Green is defeated, and a totem stands in her circle. Pray there, and the ground will open under Yellow. |
| 6 | Yellow has nobody left | Yellow is defeated, and a totem stands in her circle. The dead she loved will rise there for whoever prays. I know what I did, that day. I will not do it again. |

On the end screen (`ending`): Three times today a shaman fell, and three times she gave me back something of my own. I had come to take the rest by force. But it was one of us, long ago, who burned the world and then chose to forget it, and we were four pieces of her. So I asked them back, all three, and we told each other what we knew. It is a heavy thing to remember. Four can carry it.

## Numbers
- 84 wild people, 68 trees.
- Simulated medium player (2026-12-30): won 5 games of 6 at 26 to 33 minutes, one not over at 48.

## Decisions
- The end of the story is told on the end screen of the level won (`ending`), whichever tribe falls last: message 6 goes unread when that is Yellow, as the level is won at once. It says what the README's story ends with: the four share their memories.

## Tests
None by the user yet.
