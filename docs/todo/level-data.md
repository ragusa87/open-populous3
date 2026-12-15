# Things and level data backlog

Open work on reading and applying the original level data (things, header flags, texts, objects). Facts and traced
behaviour: [level-format.md](../specs/level-format.md), [objects.md](../specs/objects.md),
[fog-of-war.md](../specs/fog-of-war.md), [language.md](../specs/language.md). Priority tier: 3 (see
[TODO.md](../../TODO.md)). Tick/remove an item in the commit that does it; add what you leave undone.

## Level flags
- [ ] Shaman omni (0x02, level 25; rev/levels.md "Level header tribes, level 54 and level names"): her site
  is built, then the shaman is removed; casts always pass the gate, start at once with a 2D shout, have no range
  (only while she is gone), and Land Bridge is valid on any land cell. Where such a spell starts is untraced.
- [ ] No guest spells (0x10): read by `pop3-format`, unused by the game (level-format.md "Level flags"). No
  reincarnation time (0x20) needs nothing: the original never reads it (rev/people.md "Shaman reincarnation
  timing").
- [ ] `NoAccessSquares` (levl2002: 40 cells, levl2079: 174 cells, rev/people.md "Walkable slope"): the
  original's "no access" cell flag: feed them to the `path` blocked mask (all four quarters unwalkable, walk steps
  refused) and refuse building and guard-post placement there.

## Fog of war
- [ ] Fog-exempt "level 99" (same section): it is level 54, a pseudo-level the game loads to return to the star
  map, never a map; nothing to implement: drop it from fog-of-war.md "Not done".
- [ ] The portal (scenery 14) reveals its 3x3 block of disc 5 when created: no portal scenery yet.
- [ ] Mouse-over an unexplored cell: lang00 text 0x349, and the build refusal's reason, text 0x24E (we only draw the
  footprint red). The client loads `Language` already (`hud/panel_tooltip.rs`), so this is no longer blocked.
- [ ] The original draws no animated sea polygons while fog is on; our sea ripple stays.
- [ ] Fogged units (rev/fog-of-war.md "Fog of war"): never hovered in the original either (only drawn sprites
  are hit-tested), so no click, query or unit-targeted spell; matches ours. Drag-box selection still untraced.
- [ ] "In view" for the sky dim (rev/terrain.md "Terrain shading, footprints, sky and water scroll"):
  explored cells under the landscape mesh drawn this frame, the camera's view quadrilateral (measured); ours: cells
  within 12 of the camera focus. The D3D sky textures never dim (only palette entries 112-127 do).

## Objects
- [ ] Object shading as the original (objects.md "Shading"): one flat shade per face from its `facs` normal against a
  sun fixed in the world, the level's `ShadeStart`/`ShadeRange`, the orange specular above 32, the distance falloff
  from 12.4 cells; no ambient, PBR or shadows. Ours (`camera.rs` `DirectionalLight` + ambient 60, PBR) leaves the side
  away from the sun almost black. The hovered enemy/neutral thing or vehicle drawn flat grey 200 (or white), unlit.
- [ ] Back-face culling of trees, camp fire logs and site stones (objects.md "Records"): check no new see-through gap
  with `just shot`/`just video` at varied `YAW`/`PITCH`/`AERIAL` over each (needs an install).

## Texts
- [ ] Level names instead of the header's "Level N": the text numbers come from a switch, not a formula (table in
  rev/levels.md "Level header tribes, level 54 and level names": level 1 = 610 ... 25 = 718, shown as
  "%02d : %s"; multiplayer maps 720-734); then pick the language (a setting, English by default; the client already
  finds `language/` next to `data/` and loads lang00, `hud/panel_tooltip.rs`).
- [ ] Our own texts in Fluent (`assets/lang/<lang>.ftl`, named keys), a key -> original text number table, lookup from
  `langNN.dat` with the original files and our `.ftl` otherwise (language.md "Our texts and the fallback"); due when
  the game first shows translatable text of its own.
