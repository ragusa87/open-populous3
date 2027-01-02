# Trees

## Simulation (done: `game_core::tree`)
- `Tree { x, z, variant, size }` in `GameMap::trees`: world units at a cell centre, a tree type (0-17, see
  below; the client picks the model), a size 0-4 = the pieces of wood it can still give.
- Original levels: their scenery things of models 1-6 (`Thing::tree_type`, type = model - 1), at full size.
  Level 19 has 50 of model 1 and 14 of model 2: cone pines and weeping trees, as in the game.
  Each tree's angle is the scenery `i16@10` (quarter turns in the files, see level-format.md). It is not read
  yet: `Thing::facing` reads byte 8, which is always 0 for scenery.
- Growth, on the original's rhythm (rev/economy.md "Regrowth"): below size 4, a tree regains 2 wood on every
  turn divisible by 16 (the same turns for every tree), one size per 100 wood, so one size takes `GROW_TICKS`
  (800 turns, 67 s). A tree at size 0 stays in place, invisible, and grows back. `Tree::cut` takes one piece
  (size - 1) and keeps the wood regained toward the next size. `TREE<N>_DORMANT_TIME` is ignored.
  How big a tree gets and what it regains are the install's `constant.dat` numbers for its model (`balance::Trees`), these ones
  without it.
- Submersion (`[ours]`, reported, not traced): every tick, a tree whose cell has become open sea (land bridge,
  flatten, erosion, earthquake, a reincarnation site's own re-levelling...) drops to size 0 at once and stops
  regrowing - the same dormant look as a burnt one - resuming its ordinary growth once dry again. A direct
  per-tree check each turn against the live heightmap (`GameMap::tick`, `unit::is_sea`), the same "read the
  ground fresh, react to whatever changed it" shape as a building's own foundation check (`foundation.rs`),
  rather than routing through `WorldEvent::Terrain`.
- Placement (`tree::scatter`, deterministic from a seed): groves around random centres, 3-8 trees within 3 cells,
  only on ground units can walk (no sea, no cliff), never within 7 cells of a reincarnation site, one per cell,
  starting at size 1-4, of any type. Generated maps: 60 groves (seed = map seed); sandboxes: 150 attempts (most
  land in the sea around their small islands).
- Braves cut them one piece at a time (`Order::CutTree`, `Order::FetchWood`, units.md "Wood"): a tree takes as
  many braves as it has wood. `cut()` takes a whole piece at once; the original too moves one load at the
  end of the 20 turns (rev/economy.md "Chopping (a person's gather-wood state)").
- The original's gather-wood state (rev/economy.md "Chopping (a person's gather-wood state)")
  has no tree-depletion check once chopping: when its countdown runs out it moves `WOOD_<PERSON>` from the tree to
  the brave unconditionally; on an empty tree that moves 0 and the 20-turn countdown starts again, forever, with no
  reroute in that state.
- A click on a tree (rev/orders.md "Order validation: invisible enemies, wildmen, empty trees"): on an emptied one
  (no wood: a stump) it is a plain move (`GameMap::cut_orders`); else each brave goes for the clicked tree, or, if
  it has no wood to spare (or loses it on the way), the next tree around the same spot ring by ring out to
  `REFIND_CELLS` (8, ring 0 its own cell, `ring_order`), then a piece on the ground there; nothing left, it
  stops (`GameMap::go_cut`). [ours: rings in world distance along the farther axis.]
- A tree does not grow back while a building (plan included) stands on it, and buildings can only be placed over
  size-0 trees (`placement::blocked_at`, tests `sea_buildings_sites_trees_fires_and_totems_block`,
  `work::tests::trees_under_a_building_do_not_grow_back`).
- Trees do not block walking, as in the original: no walk code reads their cell flag; they only block building and
  camp fire (guard post) placement (rev/orders.md "Guard posts (the camp fire)").

## Burning (`Tree::ignite`, client `burning_trees.rs`)
From rev/fire.md "Ground fire, ignited trees, and a burning building's flame" [exe]:
- A lit tree burns `BURN_TICKS` = 76 turns, the same fixed length as its flame, set by `ignite()` (an earlier 127-turn
  guess was wrong: the tree is not meant to stand full-size and unlit after its flame goes out). It gives no wood
  while burning. It tracks its own wood stock (`burn_stock`, `WOOD_PER_SIZE` units a size, seeded from `size` at
  ignite), drained by `BURN_DRAIN` (4) every turn, the 0-4 `size` recomputed from it continuously; size 0 comes once
  the stock crosses `WOOD_PER_SIZE` (the original's delete floor): well before the 76 turns for anything short of a
  full tree, a turn before for a full one ("disappears while the flame is still burning"). Gone is still `size == 0`,
  regrowing in place (test `a_burning_tree_gives_no_wood_and_its_size_drains_before_the_fire_goes_out`).
- Drawn as one independent companion fire (`fire_flame::CompanionFire`, shared with burning buildings,
  buildings.md "Fire") at the tree's base, fixed size, not scaled by the tree: `burning_trees::VISUAL_TICKS`, 76
  turns. Its size is the camp fire's (`campfire::SIZE`, 0.3125 cell; `fire_flame::SIZE` and `ground_fire::SIZE`
  reuse it): a ground-fire object is drawn with a camp-fire sibling mesh whose flame boards are the same 160 × 160
  units (our earlier 0.35 and 0.45 were wrong). Continuous ground smoke (traced or ours, `fire_flame::smoke_pattern`,
  buildings.md "Fire"), a final ember 4 turns before the end and a settling-ash sink come from the same module. An
  earlier version climbed several billboards up the trunk, scaled by the tree.

## Wood on the ground (`game_core::wood`, client `wood.rs`)
`GameMap::wood`: `WoodPiece { x, z }` (world units), one piece of wood each, dropped by braves or by a dismantled
building, to be picked up by constructions (see buildings.md). None in original levels (no level has the editor's
"wood pile" scenery, model 11, nor fire 10, pillar 12 or rock 13); Sandbox > Buildings has a few between the site
and the buildings.
Drawn like a unit (views redone whenever the pieces change: dropped by a brave, picked up): a camera-facing
sprite standing on the ground (`Grounded`), pulled 0.3 cell towards the camera:
the original pile of logs (`hfx0-0.dat` 23, see sprites.md, Scale2x-upscaled as unit sprites) when allowed, else the
bundled `assets/sprites/wood_pile.png`: three logs with light cut ends in the same 17 x 11 pixel size, upscaled
the same way. Hovered like a unit (`hover.rs`, `HoverTarget::Wood`), with a "Wood" tooltip (tooltips.md "Per target"). The original may draw a
shadow under them (`hfx0-0.dat` 22, unconfirmed); ours draws none.

## Plants (done: `game_core::plant`, client `plants.rs`)
A level's scenery 7 and 8 (`GameMap::plants`, `plant::plants_from_level`): decoration only, nothing ticks them,
wildmen do not eat by them yet (units.md). Each is one camera-facing sprite of `hfx0-0.dat` (`PLANT_SPRITES`): 2
a tuft of dry reeds, 3 reeds with flower heads, bottom-centred on it like the volcano's rocks, never turning nor
moving (rev/camera.md "Scenery looks: plants and prayer heads" [exe]). Without the original files, a small model of
ours (`plant_kit.rs`): each of the two kinds in 3 variants for each of the 6 landscapes, a tuft, flowers, a fern, a cactus or
stones on open ground, bulrushes (charred stalks on lava) by the water; which one, and its turn, go by its place.

Generated maps have them too [ours] (`plant::scatter`): 160 patches of up to 5 plants within 2 cells, on ground units can walk,
off the trees and 3 cells clear of the sites; bulrushes within 2 cells of the sea, the other kind elsewhere. Our levels have
them in their files, scattered the same way when made (`level_maker::Made::plants`). A plant goes when its cell burns, stones included, or when a building is started on it [ours]: trodden down with
its ground (`GameMap::clear_plants_under`).

## On screen (client, `nature.rs`)
Drawn as 3D models standing on the terrain (`Grounded`, trunk footprint 0.15 cell), turned by a fixed per-tree
angle (`tree_yaw`), scaled with the size (`size_factor`: 40% at size 1 to full at size 4), hidden at size 0.
Read from `Tree::visual_size` (continuous, not `size` itself: a whole-number gameplay unit, the pieces of wood
still to give), so a burning tree shrinks smoothly turn by turn as its wood stock drains (`burn_stock`,
`BURN_DRAIN` a turn) instead of jumping once per whole 100-unit piece lost (it used to snap 20 % of its height every
25 turns; `visual_size_shrinks_every_tick_while_a_whole_tree_s_size_jumps_at_once_then_holds`). `size_factor` and
`tree_scale` take it, in `nature.rs` and `tooltip.rs`.
- With the original files: the original tree objects, picked by the level's object bank
  (`catalog::tree_object_in_bank`, `GameMap::object_bank`, objects.md): bank 0 types 0-5 = scenery models 1-6 =
  objects 13-18; banks 2 and 7 bank 0's 13-15, bank 3/4/5/6 bank 0's 60-62 / 63-65 / 66-68 / 69-71, models 4-6
  copies of 1-3 there; types 6-17 (generated maps) = objects 60-71; 0.9-1.8 cells tall. So level 3 (bank 6) shows
  palms, tall cones and round trees, and level 2127 (bank 2) its model-4 trees as cone pines. Textured from the map's theme atlas (theme 0 on maps without one: generated, sandboxes), drawn at their own size.
- Otherwise: our own, four for each landscape (terrain-textures.md "Our landscapes"; `nature::model_path`, the tree's type
  modulo 4), 1.6 cells tall at full size, made by `tools/generate_trees.py` into `assets/3d/nature/<Landscape>_<1-4>.glb`
  [ours; which trees stand where is a guess: the artwork's Universe A has the first two looks only]: meadow round bushy
  trees; desert flat umbrella trees and dry palms; jungle tall trees on spread roots and green palms; snow conifers under
  snow; highland bare conifers; lava charred trees with a few rusty leaves. Models load through Bevy's asset server from the repository's
  `assets/` (`dev::asset_plugin`).
Resting the cursor on a visible tree for 1.5 s (`HOVER_SECS`), or right-clicking it with nothing selected, shows its tooltip above
it (tooltips.md): its name and a wood row of its current wood, one log per piece (`GameMap::wood_slots`), until the cursor leaves the tree (`HoveredTree`). With a
selection, a right click on a tree deselects, as anywhere. The tree under the cursor is the one whose screen box (trunk base to top,
30% of its height either side) holds it, the nearest one when several overlap (`tree_at`). Not over the panel
(it is hovered while a spell is aimed, but shows no tooltip then). The original capacity of a tree is not known, so the row has no empty places.
