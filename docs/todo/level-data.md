# Things and level data backlog

Open work on reading and applying the original level data (things, header flags, texts, objects). Facts and traced
behaviour: [level-format.md](../specs/level-format.md), [objects.md](../specs/objects.md),
[fog-of-war.md](../specs/fog-of-war.md), [language.md](../specs/language.md). Priority tier: 3 (see
[TODO.md](../../TODO.md)). Tick/remove an item in the commit that does it; add what you leave undone.

## Our own levels
- [ ] Human check: Two shores played from start to end with `just run two-shores --no-original`, then with an install to
  compare (level-format.md "Making a level"); its new land (2026-12-29) as well: natural enough, or `roughen` and `weather` to change?
- [ ] Human check: the campaign's 12 levels played in order with `--no-original`, notes in each page's "Tests" (docs/campaign/). So far only a
  simulated player has: 1 to 3 may be too short, 6 too long; are the warnings in time, the texts clear, the ending too, the French natural?

## Undiscovered Worlds (the original's add-on, 12 levels in `levluw/`)
The GOG version already includes it (the user, 2026-12-31); a 1998 retail install does not. Nothing in ours knows it yet.
Read from the player's own install, as the base game; nothing with `--no-original`.
- [ ] With a GOG install: run its `levluw/` folder with `just run` and note what loads and what does not (its scripts,
  some missing from `levels/`: [ai-scripts.md](../specs/ai-scripts.md); its texts; its `constant.dat`).
- [ ] Find it in the install already found (`pop3_format::install`; no `levluw/`, no second campaign) and list it as a second campaign in the main menu, its progress
  and its saves kept apart from the base game's, and never written into the base game's `SAVGAM00.HDR`.
- [ ] [spec] What its executable does differently. Leads from the code comments of
  [Populous Ascension](https://github.com/Josh-Ascension/Populous_3_Ascension) (GPLv3: confirm, copy nothing): the same
  rules, balance table and script commands; its own save files (`MDSGAM`); the full pause menu on every level; nobody
  indoors gets back on a balloon by themselves. Also its level order and its texts' numbers.

## Level flags
- [ ] Shaman omni (0x02, level 25), what is left (level-format.md "Level flags"): a cast's shot
  falling from the sky behind the viewer (rev/spells.md "Shaman-less cast"). Human check: level 25 plays through.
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
- [ ] Our texts (interface, Encyclopaedia, levels) in the other languages of the setting (German, Spanish, Swedish, Dutch, Polish):
  language.md "Our own texts"; one only when someone who speaks it can read it over (the user's decision).
- [ ] Human check: someone who speaks French reads over the French texts (written by an agent).
- [ ] High islands is harder since Red's people meet each landing instead of running after balloons: play it, then ease
  Red or keep it (docs/campaign/high-islands.md "Numbers").
