# Things and level data backlog

Open work on reading and applying the original level data (things, header flags, texts, objects). Facts and traced
behaviour: [level-format.md](../specs/level-format.md), [objects.md](../specs/objects.md),
[fog-of-war.md](../specs/fog-of-war.md), [language.md](../specs/language.md). Priority tier: 3 (see
[TODO.md](../../TODO.md)). Tick/remove an item in the commit that does it; add what you leave undone.

## Level flags
- [ ] Shaman omni (0x02, level 25): `GameMap::shaman_omni` makes spells start from the view with no range; the rest
  of the "God mode" behaviour is [spec] still to find.
- [ ] No guest spells (0x10) and no reincarnation time (0x20): read by `pop3-format`, unused by the game
  (level-format.md "Level flags").
- [ ] `NoAccessSquares` (non-zero only in levl2002 and levl2079): look at them on the map; probably cells nobody walks
  on, then feed them to the `path` blocked mask.

## Fog of war
- [ ] [spec] Which level is the fog-exempt "level 99" (fog-of-war.md "Not done").
- [ ] The portal (scenery 14) reveals its 3x3 block of disc 5 when created: no portal scenery yet.
- [ ] Mouse-over an unexplored cell: lang00 text 0x349, and the build refusal's reason, text 0x24E (we only draw the
  footprint red). The client loads `Language` already (`hud/panel_tooltip.rs`), so this is no longer blocked.
- [ ] The original draws no animated sea polygons while fog is on; our sea ripple stays.
- [ ] [spec] Whether hidden (fogged) units can be clicked in the original; ours cannot be hovered.
- [ ] [spec] What the original counts as "in view" for the sky dim; ours: cells within 12 of the camera focus.

## Objects
- [ ] Object shading as the original (objects.md "Shading"): one flat shade per face from its `facs` normal against a
  sun fixed in the world, the level's `ShadeStart`/`ShadeRange`, the orange specular above 32, the distance falloff
  from 12.4 cells; no ambient, PBR or shadows. Ours (`camera.rs` `DirectionalLight` + ambient 60, PBR) leaves the side
  away from the sun almost black. The hovered enemy/neutral thing or vehicle drawn flat grey 200 (or white), unlit.
- [ ] Back-face culling of trees, camp fire logs and site stones (objects.md "Records"): check no new see-through gap
  with `just shot`/`just video` at varied `YAW`/`PITCH`/`AERIAL` over each (needs an install).

## Texts
- [ ] Level names instead of the header's "Level N": find which text number names each level ([spec], language.md
  "Open"), then pick the language (a setting, English by default; the client already finds `language/` next to
  `data/` and loads lang00, `hud/panel_tooltip.rs`).
- [ ] Our own texts in Fluent (`assets/lang/<lang>.ftl`, named keys), a key -> original text number table, lookup from
  `langNN.dat` with the original files and our `.ftl` otherwise (language.md "Our texts and the fallback"); due when
  the game first shows translatable text of its own.
