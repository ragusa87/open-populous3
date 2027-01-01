# Art backlog

Open work on art for the `--no-original` path and on using the original sprites. Facts: [assets.md](../specs/assets.md)
(the open asset inventory), [sprites.md](../specs/sprites.md), [unit-art.md](../specs/unit-art.md). Priority tier: 6
(see [TODO.md](../../TODO.md)). Tick/remove an item in the commit that does it; add what you leave undone.

## Art (assets.md)
Our units, trees, the three huts, the generated building kit and the spell and building icons already ship.
- [ ] **Before a release, for the owner: the licence of our units and of the three huts.** They were made with Tripo3D on
  the Pro plan (the artwork repository's `specifications/generation-pipeline.md`): read its terms in full, fill in the
  tool and plan of the medium and large huts' pictures in their notes there, say under which licence they all ship, and correct their rows in `assets/CREDITS.md`.
- [ ] For the owner: the units are 27 MB of pictures inside the program (14 MB before). Is that fine?
- [ ] For the owner: remove `assets/3d/characters`, `crates/unit-baker` and `just bake-units`, which nothing uses any more?
- [ ] The user's other building models in place of the kit's, as the three huts (contract in
  `assets/3d/buildings/README.md`; each ready file comes from the artwork repository, whose
  `specifications/open-populous3-buildings.md` says how). The boat hut is next, waiting for its 3D model. A vault whose door is off the middle also needs its sliding slab moved (`vault::slab_at`).
- [ ] The user's own tree models, if any come: today's are made by a script (`tools/generate_trees.py`), which tree stands in
  which landscape a guess ([trees.md](../specs/trees.md)).
- [ ] The rest of the inventory's P1/P2 rows (assets.md "Inventory and remaining deliverables").

- [ ] Human check with an install: our art on real levels, `POP3_START=game just run levl2001.dat --open-graphics`, then a
  level with vehicles, one with totems and stone heads, one with a vault, and the tutorial. Look for anything missing or
  drawn twice, original messages in our tiles, the camera and pointer clear of our bottom bar, and which landscape
  each theme gets (`Landscape::of_theme`, a guess). Then file here what is missing, most visible first.
- [ ] Human check, with and without an install: the light on objects, the shade under them and the moving sky
  (objects.md "Shading", terrain-textures.md "Sky").
- [ ] Idea, not decided: a dev key switching between the original's art and ours during a game (`LevelList::original_art`).
- [ ] Idea, not decided: a few skies of our own (clear, sunset, stormy, night), picked by the level's theme.

## Original sprites and blending (sprites.md)
- [ ] Spell effects from the alpha sprites (`hfx0-0.dat` 1090-1600, decoded by `blend::AlphaTable`, blended on the
  GPU): map each remaining effect to its frames: the per-effect sprite ranges are now traced
  (rev/spell-art.md "Effect sprites, animated tiles and the frame clock"), one frame per drawn frame, one-shot
  ones ending on a blank sprite; also cycle the animated texture tiles of `data/anibl0-0.dat` (tile 92, the flame
  boards, through 9 tiles).
