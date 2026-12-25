# Art backlog

Open work on art for the `--no-original` path and on using the original sprites. Facts: [assets.md](../specs/assets.md)
(the open asset inventory), [sprites.md](../specs/sprites.md), [unit-art.md](../specs/unit-art.md). Priority tier: 6
(see [TODO.md](../../TODO.md)). Tick/remove an item in the commit that does it; add what you leave undone.

## Art (assets.md)
CC0 trees and unit sheets, the generated building kit and 14 of 20 spell icons already ship.
- [ ] Building icons for our own panel (`hud/build.rs`: 8 named tiles today); the original panel draws the install's
  pictures (1028-1054), so only the CC0/generated set is missing. Also needed by the tooltips and the minimap.
- [ ] The 6 missing spell icons (Convert, Volcano, Armageddon, Magical Shield, Teleport, Bloodlust; assets.md
  "Spell UI / cursors").
- [ ] Ritual scenery (totems, stone heads, discovery marker) and the reincarnation stones (8 tinted cuboids today).
- [ ] Vehicles: model/sprite sets for boat and balloon (generated hull and balloon today).
- [ ] The encyclopaedia's inline pictures (`encyclopaedia/markup.rs` `picture_sprite`: figures, wood piles, the
  12-step bar) without the original files: text bars and nothing today.
- [ ] Worker action clips for the units (chop, carry, build, pray...; unit-art.md).
- [ ] The rest of the inventory's P1/P2 rows (assets.md "Inventory and remaining deliverables").

## Original sprites and blending (sprites.md)
- [ ] Spell effects from the alpha sprites (`hfx0-0.dat` 1090-1600, decoded by `blend::AlphaTable`, blended on the
  GPU): map each remaining effect to its frames: the per-effect sprite ranges are now traced
  (rev/spell-art.md "Effect sprites, animated tiles and the frame clock"), one frame per drawn frame, one-shot
  ones ending on a blank sprite; also cycle the animated texture tiles of `data/anibl0-0.dat` (tile 92, the flame
  boards, through 9 tiles).
