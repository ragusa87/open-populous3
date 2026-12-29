# Things and level data backlog

Open work on reading and applying the original level data (things, header flags, texts, objects). Facts and traced
behaviour: [level-format.md](../specs/level-format.md), [objects.md](../specs/objects.md),
[fog-of-war.md](../specs/fog-of-war.md), [language.md](../specs/language.md). Priority tier: 3 (see
[TODO.md](../../TODO.md)). Tick/remove an item in the commit that does it; add what you leave undone.

## Our own levels
- [ ] Human check: Two shores played from start to end with `just run two-shores --no-original`, then with an install to
  compare (level-format.md "Making a level"); its new land (2026-12-29) as well: natural enough, or `roughen` and `weather` to change?
- [ ] Human check: the campaign's 12 levels played in order with `--no-original`, notes in each page's "Tests" (docs/campaign/). So far only a
  simulated player has: 1 and 3 may be too short, 6, 9 and 11 too long; are the warnings in time, the texts clear, the French natural?
- [ ] A closing text for the campaign's end: the last message goes unread when Yellow falls last, as the level is won at once
  (docs/campaign/the-middle-of-the-world.md).
- [ ] Level 11: a guard at each pyramid that one kind of unit is the best against, as designed (docs/campaign/README.md "Level 11").
- [ ] Level 5: smoke over a pit still open, once triggers.md's question is answered.
- [ ] [spec] Statistics of the original's levels, to size ours [player]: read from the level files and scripts with an install, no game run
  (docs/plans/campaign.md "Trends of the original's levels" has the full list and how). Wanted first:
  - People at the start, the player's and each enemy's, by kind; wildmen; huts and housing places; trees; land area; distance to the nearest
    enemy. Also as ratios, player to enemy, and people to land area.
  - Attacks: the first one's turn, the time between two, their size and kinds, the score they withdraw at (`ATTACK`'s `damage`), the spells
    with them. What starts them: the turn, the tribe's own number of people, or something the player did; how often each is used.
  - Land: the share that is flat enough to build on, that is walkable, and too steep; heights (middle and highest); how ragged the coasts are
    (coast length to area); how wide the valleys and passes between villages are.
  - Growth aimed for: `HOUSE_PERCENTAGE`, `PREF_*_PEOPLE`, `PREF_*_TRAINS`, and the attributes that change most along the campaign.
  - Out: ranges (lowest, middle, highest) for the first, middle and last levels, in a new docs/specs/level-design.md. No table per level, no
    script, name, map or position there: the per-level output stays in a scratch folder.

## Level flags
- [ ] Shaman omni (0x02, level 25; rev/levels.md "Level header tribes, level 54 and level names"): her site
  is built, then the shaman is removed; casts always pass the gate, start at once with a 2D shout, have no range
  (only while she is gone), and Land Bridge is valid on any land cell. Where such a spell starts is untraced.
- [ ] No guest spells (0x10): read by `pop3-format`, unused by the game (level-format.md "Level flags"). No
  reincarnation time (0x20) needs nothing: the original never reads it (rev/people.md "Shaman reincarnation
  timing").

## Fog of war
- [ ] The portal (scenery 14) reveals its 3x3 block of disc 5 when created: no portal scenery yet.
- [ ] The original draws no animated sea polygons while fog is on; our sea ripple stays.
- [ ] Fogged units (rev/fog-of-war.md "Fog of war"): never hovered in the original either (only drawn sprites
  are hit-tested), so no click, query or unit-targeted spell; matches ours. Drag-box selection still untraced.
- [ ] "In view" for the sky dim (rev/terrain.md "Terrain shading, footprints, sky and water scroll"):
  explored cells under the landscape mesh drawn this frame, the camera's view quadrilateral (measured); ours: cells
  within 12 of the camera focus. The D3D sky textures never dim (only palette entries 112-127 do).

## Objects
- [ ] Back-face culling of trees, camp fire logs and site stones (objects.md "Records"): check no new see-through gap
  with `just shot`/`just video` at varied `YAW`/`PITCH`/`AERIAL` over each (needs an install).

## Texts
- [ ] Check with an install, in Polish: the message dialog's letters (language.md "The player's language", a guess).
- [ ] Our interface in the other languages of the setting (German, Spanish, Swedish, Dutch, Polish): language.md "Our own
  texts"; someone who speaks each should read it over, French included (written by an agent).
