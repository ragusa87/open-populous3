# Level design: the ranges of the original's levels

Numbers of the original's 25 campaign levels, to size ours (docs/plans/campaign.md "Trends of the original's levels").
They guide, they are not rules: ours has 12 levels, so its curve is steeper.

Measured 2026-12-29 on an install's level files and scripts, no game run. Every cell reads **lowest / middle / highest**
(middle: the median). Parts of the campaign: **first** 8 levels, **middle** 9, **last** 8. Only trends are kept here:
no level is singled out, and nothing here says which value belongs to which.

Tags: **[files]** counted in the files. **[model]** the scripts run by our interpreter against a pretend world, see "How the
attack times were found": right about what a script allows, not a recording of a game.

## What stands out
- **The land hardly gets harder, the enemy does.** Steepness, room to build and trees per area stay the same all
  along. What grows is the enemy at the start: a handful of braves, then whole towns with trained armies.
- **The player nearly always starts with next to nothing**, first level to last: the shaman and 0 to 6 braves, seldom a hut.
- **Wild people are the first resource**: about 25 to 40 a tribe, many more than anyone's own people.
- **Early enemies wait for the player.** In 6 of the first 8 levels an attack looks at how strong the player is (people, warriors,
  a warrior hut); later only 3 levels of 9, then 3 of 8. Later enemies attack once they are strong themselves.
- **The turn number almost never starts an attack**: it is a floor ("not before") or a last resort. Only a few late enemies, strong
  from the start, attack at a pace of their own whatever happens.
- **An attack is small**: 3 people in the first levels, 6 to 9 later. The pause between two is about 3 minutes, early or late.
- **Most attacks turn back early**, at a score of 20 to 30: some ten warriors killed.

## The land [files]
| | First | Middle | Last |
|---|---|---|---|
| Land, % of the map | 2 / 13 / 59 | 6 / 28 / 62 | 12 / 33 / 39 |
| Open sea, % | 29 / 83 / 97 | 31 / 67 / 92 | 51 / 58 / 84 |
| Shore, % | 1 / 4 / 12 | 2 / 5 / 10 | 4 / 9 / 13 |
| Land cells per tribe in the level | 150 / 1050 / 4800 | 500 / 1550 / 2500 | 500 / 1550 / 2550 |
| Islands of 50 cells or more | 1 / 1.5 / 4 | 1 / 3 / 3 | 1 / 3 / 16 |
| Largest island, % of the land | 50 / 83 / 100 | 52 / 75 / 100 | 39 / 65 / 100 |
| Height of the land, average | 125 / 250 / 380 | 215 / 335 / 425 | 235 / 320 / 505 |
| Height, middle point | 75 / 145 / 285 | 120 / 235 / 490 | 135 / 240 / 500 |
| Height that 9 points of 10 stay under | 345 / 725 / 860 | 615 / 710 / 950 | 545 / 710 / 980 |
| Highest point | 425 / 1024 / 1024 | 895 / 1024 / 1024 | 560 / 1024 / 1024 |
| Walkable, % of the land | 92 / 97 / 100 | 87 / 95 / 100 | 93 / 97 / 100 |
| Gentle (the routes' first choice), % | 82 / 91 / 99 | 74 / 89 / 94 | 79 / 91 / 99 |
| Too steep to walk, % | 0 / 3 / 8 | 0 / 5 / 13 | 0 / 3 / 7 |
| Flat enough to build on, % | 55 / 64 / 71 | 54 / 61 / 78 | 51 / 63 / 80 |
| Roomy: its 8 neighbours flat as well, % | 37 / 52 / 59 | 34 / 44 / 66 | 26 / 45 / 75 |
| Raggedness of the largest island's coast | 1.3 / 2.2 / 5.2 | 1.7 / 2.7 / 4.0 | 1.4 / 3.3 / 4.8 |
| Trees | 19 / 53 / 199 | 45 / 103 / 193 | 44 / 127 / 301 |
| Trees per 100 land cells | 2.0 / 2.3 / 6.2 | 1.1 / 2.8 / 4.5 | 1.4 / 2.2 / 4.9 |

- The middle height is well under the average: mostly low ground, with a few high places. Nearly every level reaches the
  highest height the files use.
- A tree stands alone on its cell nearly always, so trees per 100 cells is also the share of the land they cover.

What is counted:
- **Land**: a cell whose four corners are above 0; **open sea**: all four at 0; **shore**: the others. Heights are those of the points above 0.
- **Walkable, gentle**: quarter-cells with a spread of at most 384, 210, and no no-access flag (rev/people.md "Walkable slope"). Prayer
  heads are not counted as obstacles.
- **Flat enough to build on**: the cell's own spread at most 160 and land all around it (rev/buildings.md, the placement test).
  A computer tribe also wants the cells around flat: that is "roomy".
- **Raggedness**: coast length, in cell sides, over that of a square of the same area. 1 is a square; 3, three times as much coast.

## Tribes and distances [files]
| | First | Middle | Last |
|---|---|---|---|
| Enemy tribes with people or a shaman | 1 / 1 / 2 | 1 / 2 / 3 | 1 / 3 / 3 |
| Nearest enemy shaman, in cells, straight | 34 / 56 / 66 | 13 / 42 / 69 | 28 / 42 / 65 |
| Levels where one can walk to an enemy | 5 of 8 | 7 of 9 | 5 of 8 |
| That walk, in cells | 37 / 65 / 97 | 23 / 43 / 92 | 42 / 79 / 109 |
| Narrowest pass on the widest way, in cells | 1 / 3 / 9 | 1 / 1 / 7 | 3 / 3 / 9 |
| Pyramids of knowledge | 0 / 1 / 2 | 0 / 1 / 3 | 0 / 0 / 1 |
| Prayer heads (totems) | 1 / 2 / 6 | 0 / 2 / 4 | 0 / 2.5 / 4 |
| Spells the player knows (of 19) | 3 / 3 / 6 | 6 / 11 / 15 | 15 / 17 / 18 |
| Kinds of building the player knows (of 8) | 1 / 3.5 / 4 | 5 / 7 / 8 | 0 / 8 / 8 |

- In a third of the levels no enemy can be reached on foot at the start: a bridge, a boat or a balloon is needed.
- The pass is the narrowest place of the way that keeps the most room, the ground within 5 cells of a shaman left out:
  most lands are held together by a neck of 1 to 3 cells, between two much wider places.
- A header may still list a tribe with nothing on the map; it is not counted.
- A level brings 0 or 1 new spell most of the time, 3 at most.

## People and buildings at the start [files]
Shamans apart. "Each enemy" counts every enemy tribe for itself.

| | First | Middle | Last |
|---|---|---|---|
| Wild people | 0 / 49 / 172 | 0 / 104 / 200 | 12 / 124 / 180 |
| Wild people per tribe | 0 / 24 / 57 | 0 / 43 / 52 | 3 / 39 / 90 |
| Player: people | 0 / 2 / 6 | 0 / 6 / 20 | 0 / 3 / 50 |
| Each enemy: people | 4 / 7 / 24 | 6 / 6 / 59 | 4 / 38 / 106 |
| - braves | 0 / 6 / 11 | 0 / 6 / 7 | 0 / 6 / 12 |
| - warriors | 0 / 1 / 13 | 0 / 0 / 28 | 0 / 11 / 40 |
| - preachers | 0 / 0 / 11 | 0 / 0 / 12 | 0 / 6.5 / 20 |
| - firewarriors | 0 / 0 / 0 | 0 / 0 / 12 | 0 / 9.5 / 40 |
| - spies | 0 / 0 / 0 | 0 / 0 / 0 | 0 / 0 / 2 |
| All enemies together: people | 4 / 10 / 24 | 6 / 18 / 59 | 18 / 55 / 181 |
| Enemies to player, shamans included | 0.7 / 6 / 18 | 0.9 / 3 / 24 | 3 / 27 / 121 |
| Everyone, wild included, per 1000 land cells | 14 / 23 / 39 | 16 / 35 / 57 | 23 / 42 / 66 |
| Player: huts | 0 / 0.5 / 2 | 0 / 0 / 5 | 0 / 0 / 18 |
| Player: housing places | 0 / 1.5 / 6 | 0 / 0 / 25 | 0 / 0 / 82 |
| Each enemy: huts | 0 / 0 / 7 | 0 / 1 / 11 | 0 / 10 / 20 |
| Each enemy: housing places | 0 / 0 / 25 | 0 / 5 / 55 | 0 / 50 / 95 |
| Each enemy: drum towers | 0 / 0 / 1 | 0 / 1 / 7 | 0 / 6 / 21 |
| Each enemy: training buildings | 0 / 0 / 2 | 0 / 1 / 4 | 0 / 3.5 / 5 |
| Each enemy: all buildings | 0 / 0 / 10 | 0 / 4 / 22 | 0 / 22 / 47 |

- **Two kinds of start.** Either the enemy begins as the player does, 6 braves and no building, and the level is a race; or it is
  a town already standing, with its towers and its army. The second kind takes over towards the end.
- The player's highest values come from the few levels built the other way: a village to keep, or no shaman.
- Housing places are the huts' own (3, 4 or 5 by size), towers not counted.

## Attacks
Only orders of the scripts (`ATTACK`, ai-scripts.md "Attacks and spells"). The scripts of the enemies in play hold 56 / 143 / 129
attack lines by part. In a few levels the enemy never attacks this way, or only answers something; two of the middle ones
fight by spells cast at a place (`SPELL_ATTACK`) or stay home.

### Size, kinds and aim [files]
| | First | Middle | Last |
|---|---|---|---|
| Usual size (a level's middle line) | 2 / 3 / 8 | 5 / 6 / 20 | 2 / 9 / 24 |
| Largest size in a level | 2 / 5 / 10 | 12 / 16 / 25 | 5 / 12 / 50 |
| Score to withdraw at | 6 / 22 / 99 | 6 / 30 / 100 | 1 / 25 / 121 |
| Lines fighting to the death | 11 % | 32 % | 31 % |
| Lines by boat / by balloon | 0 / 0 % | 24 / 13 % | 40 / 3 % |
| Lines with at least one spell | 71 % | 76 % | 78 % |
| Lines with the shaman alone (size 0) | 4 % | 10 % | 5 % |

- Sizes are those written as a number. Lines whose size is worked out while playing (34 %, 24 %, 19 %) are not in them: it is mostly a
  count of the tribe's own people of a kind or near a place, so they are the ones that grow with the tribe.
- Withdrawal scores of 300 and more count as "to the death": no tribe has that many people to lose.
- **Kinds sent**: warriors first (a share of 65, 40, 40), preachers second (21, 25, 15); firewarriors are as many as the warriors
  from the middle on (0, 34, 45). Braves almost never. Spies go alone, one or two, to burn a building.
- **Aim**: a building in 6 to 7 lines of 10, most often any building, then a drum tower or a training hut; a place on the map in 2 to 3
  of 10; the shaman in 1 of 10.
- **Spells**: Lightning everywhere; Invisibility, Blast and Swarm early; Tornado, Hypnotism and Shield from the middle on; Erosion
  late. Land Bridge opens a way for a force in all parts.

### What starts them [files]
Share of the attack lines whose conditions look at each thing (one line often looks at several):

| The line looks at | First | Middle | Last |
|---|---|---|---|
| its own people | 80 % | 65 % | 67 % |
| its own mana | 57 % | 53 % | 57 % |
| its own boats or balloons | 0 % | 35 % | 35 % |
| how strong the player is: people or buildings | 38 % | 5 % | 4 % |
| the player's people near a place | 23 % | 31 % | 33 % |
| the turn number | 7 % | 4 % | 1 % |
| none of these: the script's own countdown or stage | 0 % | 6 % | 17 % |

- **Its own strength**: a line asks for 3 / 6 / 14 trained people in the first part, 1 / 12 / 19 and 2 / 12 / 92 later, usually
  3 to 7 warriors with about 5 preachers and 5 firewarriors. It asks for a little more than it sends, so some stay home. Where a line looks at the whole tribe, it wants
  21 to 51 people, about 30 in the middle.
- **Its mana**: enough for the spell it takes along, or a round 100 000 to 250 000.
- **The player's strength**, first levels: about 30 people, or 3 warriors.
- **The turn number**: when there is one, 4 000 to 8 000 turns (6 to 11 minutes) as a floor; 35 000 and more (over 45 minutes) as the last resort.
- **The player near a place** starts a quick answer, often the shaman alone with a spell, checked every 256 turns (21 seconds).
- Most scripts move through stages: each attack done opens the next, with its own size, kinds and aim.
- The last row has a few lines in many levels, but three levels run on it, one in the middle part and two late: their enemies attack
  again and again from the first minutes, at a pace the script counts down itself, with the army they start with.

### When [model]
| Minutes | First | Middle | Last |
|---|---|---|---|
| Earliest first attack of a level, if the enemy were strong at once | 0.4 / 1.4 / 2.8 | 0.1 / 1.6 / 2.8 | 0.2 / 2.8 / 5.6 |
| From being strong enough to the first attack | 0.1 / 1 / 3 | 0 / 1.5 / 12 | 0.2 / 1.5 / 3 |
| Between two attacks of one tribe, at the soonest | 0.7 / 2.8 / 2.8 | 1.4 / 2.8 / 10.6 | 2.8 / 3.8 / 6.1 |

- **So peace is not a number in the script**: it is the time the enemy takes to train what its attack asks for. With a start of
  6 braves, that is what protects the player; with a town, nothing but a timer does.
- Most scripts look for a chance to attack every 1024 or 2048 turns (1.4 or 2.8 minutes): hence the pause of 2.8.
- Real pauses are longer: an attack that loses its people waits for new ones.

### How the attack times were found
Each enemy's script was run for an hour of turns by `pop3-ai-script`'s interpreter, nothing else simulated. The pretend world answers
its questions with fixed numbers: the tribe has about 90 people of every kind, plenty of mana, boats and balloons; the player has
some 75 people and a few of each building, and nobody near the places watched. An attack is taken to last 100 seconds, and the tribe's own limit
of attacks at once (`MAX_ATTACKS`) holds. "Being strong enough" is the same world with the tribe at its start, without mana, until 5, 10 or 20 minutes in.
So these are the soonest times a script allows. They leave out losses, walks and training.

## What the enemies aim to become [files]
The attributes at the start, then the highest they are set to within an hour of the pretend world, when it differs. One value per enemy tribe.

| Attribute | First | Middle | Last |
|---|---|---|---|
| `HOUSE_PERCENTAGE` (housing places wanted), start | 0 / 3 / 20 | 9 / 18 / 150 | 0 / 32 / 200 |
| - highest | 0 / 14 / 25 | 12 / 40 / 150 | 0 / 52 / 200 |
| `PREF_WARRIOR_PEOPLE` | 0 / 10 / 40 | 0 / 20 / 30 | 0 / 20 / 33 |
| `PREF_RELIGIOUS_PEOPLE` | 0 / 10 / 20 | 0 / 20 / 40 | 0 / 15 / 20 |
| `PREF_FIREWARRIOR_PEOPLE` | 0 / 0 / 33 | 0 / 20 / 40 | 0 / 30 / 40 |
| `PREF_SPY_PEOPLE` | 0 / 0 / 0 | 0 / 0 / 40 | 0 / 4 / 10 |
| `MAX_BUILDINGS_ON_GO` | 1 / 1 / 4 | 1 / 4 / 5 | 1 / 4 / 5 |
| `MAX_TRAIN_AT_ONCE` | 1 / 1 / 7 | 1 / 4 / 5 | 1 / 4 / 8 |
| `MAX_ATTACKS` | 1 / 1 / 3 | 1 / 3 / 3 | 1 / 2 / 3 |
| `MAX_DEFENSIVE_ACTIONS` | 0 / 1 / 2 | 0 / 2 / 3 | 1 / 3 / 3 |
| `SHAMEN_BLAST` (a period: lower is faster, 0 never) | 0 / 128 / 128 | 32 / 64 / 128 | 0 / 64 / 128 |
| `PEOPLE_PER_BOAT` | 0 / 0 / 0 | 0 / 7 / 8 | 0 / 7 / 8 |
| `RETREAT_VALUE` | 20 / 25 / 50 | 0 / 20 / 50 | 0 / 20 / 35 |

- `PREF_*_TRAINS` is 0 or 1 everywhere, 2 once: **one training building of a kind is enough**, for every enemy. Often 0 at first and set to 1
  later in the level, which holds back that kind of unit.
- **What changes most along the campaign**: the housing wanted (about four times more), the firewarriors (none, then 20, then 30), how
  much is built and trained at once (1, then 4), attacks and defences at once (1, then 2 or 3). Warriors only double.
- An early enemy is weak because it builds and trains one thing at a time, as much as because it aims low.
- `BASE_UNDER_ATTACK_RETREAT` is 1 for nearly all: attacking an enemy's village brings its force home.
