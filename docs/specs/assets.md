# Open asset inventory

Audit: 2026-10-07, starting at `4e1533e`; inventory table rechecked 2026-12-05. This inventories the shippable, original-data-free
path, including artwork blocked by unimplemented gameplay. It is not an inventory of EA's files.
Original textures, sprites, models and installed game data were not used for this work.

The original game's art is copyrighted: never ship it, only read user-owned level data.
When the user's install is present, original 3D objects and their atlas are read at runtime
(`original_models.rs`, see objects.md); every use must keep a generated fallback for `--no-original`.

## Original-data-free entry point

`just run-generated` passes `--no-original`; `POP3_NO_ORIGINAL=1` does the same.
`main.rs::Options` sets `use_original=false`. `world.rs::WorldPlugin` then uses
`LevelList::generated_only()` instead of install discovery: empty paths/list, `original_files` and `original_art` false,
generated map/terrain theme and no `OriginalObjects` bank. Explicit level arguments are ignored.
Buildings, trees, sites, unit sheets, wood and cursors each have independent fallback paths.
Sky uses a plain clear colour without an original theme. Terrain now explicitly checks
`levels.original_art` too, even if a future generated map supplies a theme number.

`--open-graphics` reads the install's levels, texts and sounds but none of its art (`original_art` false): the
`--no-original` column below describes it too, for everything but texts and sound.

Generated maps contain no village; use **Sandbox > Buildings** to see buildings and their stages:

```sh
POP3_START=sandbox-buildings just run-generated
POP3_START=sandbox-buildings FOCUS=64,76 DISTANCE=26 PITCH=45 YAW=180 \
  just shot buildings.png --no-original
```

## Inventory: original vs `--no-original`

One row per asset family, its status in each mode side by side. Checked against the code 2026-12-05. Paths are
relative to `crates/game-client/src/` unless prefixed with `assets/`. Keep this table current (AGENTS.md "Licence
and original data"): a change to art, sound or texts in either mode updates its row in the same commit. The tasks
themselves live in [todo/art.md](../todo/art.md) and [todo/sound.md](../todo/sound.md).

Status: **Done** (complete for what the game uses today), **Partial**, **Placeholder** (a stand-in that works but
is not the intended art), **Missing**, **Ours** (our own design in both modes, by choice).

| Family | With the original install | `--no-original` | Left to do | Priority |
|---|---|---|---|---|
| Buildings (models) | **Done**: object-bank models in tribe colours, theme-atlas textured (`buildings.rs`); unidentified ids fall back to the kit | **Done**: our three huts, from the artwork repository's Universe A, and a generated kit for every other named kind (`generated_buildings.rs`, `assets/3d/buildings/`); unknown ids a labelled box | Both: per-part assembly, damage/rubble. No-original: style variants, add-ons | P1 |
| Construction / scaffold | **Done**: timber frame of the model's edges, built parts rising in bands (`construction.rs`) | **Done**: the kit's own scaffold mesh plus the staged body (`generated_buildings::scaffold`) | Both: part-by-part order instead of height bands, production looks | P1 |
| Build panel icons | **Done**: panel pictures in gold frames, with the "?" state (`hud/original_build.rs`) | **Done**: our own icons (`assets/icons/buildings`, `hud/build.rs`), the "?" as text | — | — |
| Followers | **Done**: the original person animations for every kind, outfit layers (`units/art.rs`) | **Done**: our own six, from the artwork repository's Universe A, with every pose but one (`units/sheets.rs`, `units/ours.rs`, `assets/units/`, [unit-art.md](unit-art.md) "Our units") | No-original: hitting a wall for three kinds, smoother fights ([todo/units.md](../todo/units.md)); the licence, before a release ([todo/art.md](../todo/art.md)) | P1 |
| Wildmen | **Done**: their own poses (`units/art.rs`) | **Done**: our own, in no tribe's colour, eating and drinking (`assets/units/wildman.*`) | — | P2 |
| Vehicles | **Done**: original boat and balloon objects (`vehicles.rs`) | **Ours**: a plank boat with the tribe's shields and figurehead, a balloon in its colour over a wicker basket, built in code (`vehicle_kit.rs`) | No-original: paddling, launch/landing, destruction | P1 |
| Reincarnation site | **Done**: the original stones in tribe colour (`sites.rs`) | **Ours**: a stone with a band and a mark in the tribe's colour, built in code (`totem_kit.rs`) | No-original: dormant/active/rebirth looks | P1 |
| Ritual scenery (totems, stone heads, vault) | **Done**: totems, the nodding stone head, the vault's 3-frame morph, the reward icon and glow (`totems.rs`, `vault.rs`, `vault_icon.rs`) | **Ours**: a model of each totem look built in code (`totem_kit.rs`); the kit pyramid with a sliding door and four folding petals, our icon of the spell or building it teaches (`assets/icons`) over a halo drawn in code | Both: the reward's ground light | P1 |
| Trees | **Done**: the original tree objects (`nature.rs`) | **Done**: 24 of our own, four for each landscape, scaled for 4 wood sizes (`assets/3d/nature/`, made by `tools/generate_trees.py`) | No-original: stump, falling/burning states | P2 |
| Wood piles | **Done**: original sprite (`wood.rs`) | **Done**: CC0 log-pile sprite (`assets/sprites/wood_pile.png`) | Both: shadow. No-original: carried log, chips | P2 |
| Other scenery (plants, rocks) | **Done**: plant sprites (`plants.rs`) | **Ours**: tufts, flowers, ferns, cacti, stones and bulrushes for each landscape, built in code (`plant_kit.rs`), scattered on generated maps and our own levels | — | P2 |
| Terrain / water | **Done**: the level's theme palette, fades, displacement and water (`terrain_texture.rs`, `ground_material.rs`) | **Done**: `procedural_theme.rs` generates the same data shapes (its detail pattern a generated cratered surface, its sea texture turbulent warped gradient noise: reference copy and prompt in `assets/sea/`), in 6 landscapes, one drawn per generated map (terrain-textures.md "Our landscapes") | No-original: lava/swamp surfaces, coast foam | P2 |
| Sky | **Done**: the theme's backdrop and two cloud layers (`sky.rs`) | **Done**: a gradient and two flat-shaded cloud layers (`assets/sky/`), coloured by the landscape | | P2 |
| Spell and combat VFX | **Partial**: original alpha sprites for splash, whirlwind, dust, sparkles, volcano rocks, flames, the Angel of Death morph, the conversion flash, a hut's birth star (1441-1448; our gold star without an install), a land bridge's smoke puffs (314-321; our pixel puffs without an install), lightning's sparks and flash (322-329, 1361-1368; our star and glow without an install, its bolt is lines in both); our own meshes/particles for the blast fireball, firebolts (ball, smoke trail, ground glow), firestorm, swarm, swamp, lava, smoke (a level's smoking ground included) | **Done** as far as the original goes: the Angel of Death a hooded, feather-winged figure built in code (`angel_kit.rs`), each sprite-based effect has its own stand-in (`splash.rs`, `whirlwind.rs`, `volcano_rocks.rs`, `units/dust.rs`, `fire_flame.rs`, `convert_flash.rs`), the rest shared | Original: identify the blast sprites, the full per-effect frame mapping ([sprites.md](sprites.md)). Both: the effects still missing in [todo/spells.md](../todo/spells.md) | P1 |
| Planet view marks | **Done** for what is drawn: building, vehicle, prayer-head and camp fire icons and the fight swords from the original panel sprites, ground fires as their effect sprites (1120-1123); huts by places and people inside (sprites 134-148); person shapes, trees, reincarnation stones (a tribe-coloured circle with a cross), swarm bees and the starfield ours, as the original draws shapes; the globe in the ground's colours (`planet_view/`) | **Done** for what is drawn: the same shapes; huts as a white house with a ring per place, as a die's pips; our own stand-ins for the icons (`planet_view::shapes::stand_in`: white front views with a sign per building kind and tower garrison, a white boat with a tribe-coloured sail, a balloon, flame, crossed swords, three totem looks; a small flame for a ground fire); the globe in our ground theme's colours | - | P2 |
| Unit feedback | **Done**: the original arrow over the selected, low-health sparkles, status sprites (`units/markers.rs`); generated shadow sized as the original's | **Partial**: a health bar instead of the arrow, generated status markers, low-health sparkles included (`units/markers.rs`) | both: hit/death effects | P2 |
| Spell icons and cursors | **Done**: panel glyphs and the animated gold arrow (`hud/original_spells.rs`, `virtual_cursor.rs`) | **Partial**: our own icon for all 20 spells (`assets/icons/spells`) and a gift mark (`assets/icons/marks`); generated arrow, spell ring and spy badge | No-original: distinct cursors | P1 |
| In-game HUD | **Partial**: the original side panel, followers row/page and message look (`hud/original_panel.rs`, `messages/view.rs`), the encyclopaedia's inline pictures (`encyclopaedia/markup.rs`); mana strip labelled with text | **Done** (ours): a slate bar along the bottom, its tabs, message tiles and the objective's star, drawn by code (`messages/goal.rs`; `hud/panel.rs`, `hud/style.rs`); the encyclopaedia's rating bar as text, its other pictures left out | Original: the mana strip's icon. No-original: the encyclopaedia's pictures. Both: alerts, encyclopaedia ([todo/ui.md](../todo/ui.md)) | P2 |
| Menus | **Done**: the original look from `data/fenew` (`menu/original_view.rs`: background, fonts, logo, shadows, cursor glow, list box; ui-and-editor.md "Main menu"), ours on the save name and shortcuts pages | **Ours**: our Bevy main and pause menus (`menu/bevy_view.rs`), the main one over a painted, animated scene (`menu/scene.rs`, `assets/menu/`) | Original: the pause menu's pulse, the save name and shortcuts pages; No-original: the scene's right side is a soft repaint; both: star map (credits: our own page, `pages::CREDITS`) ([todo/menu.md](../todo/menu.md)) | P2 |
| Order icons (a right click on one of the player's people) | **Done**: `hfx0-0.dat` 25-39 (rev/ui.md "Right-click query") | **Done**: our own, drawn by code (`tooltip::errand_shape`) | | |
| Fonts and texts | **Partial**: the language file feeds panel tooltips and script messages (`hud/panel_tooltip.rs`, `messages/book.rs`); in the player's language; Fira Mono everywhere else | **Partial**: our own texts in English and French (`texts.rs`, `assets/lang`); the original panel's tooltips absent | Original: the original font glyphs, level names. No-original: tooltips ([todo/level-data.md](../todo/level-data.md)) | P2 |
| Audio | **Partial**: music, drum banks and sound effects and the fight bank load and play (`audio_load.rs`); some moments not wired | **Partial**: the effects, the drums and the music, made by code (`tools/make_sounds.py`, `tools/make_music.py`, sound.md "Sounds made by code"), not yet judged by ear; no human voices | Original: the remaining moments. No-original: a listen to the effects, drums and music, voices ([todo/sound.md](../todo/sound.md)) | P1 |
| Levels / campaign | **Done**: the original levels, campaign and tutorial lists, progress shared with the original's save (`levels.rs`), the bonus objectives (`levlspc2.dat`, `objectiv.dat`) | **Partial**: our own levels (`assets/levels`: a campaign of 12, and Two shores), generated islands (PgUp/PgDn for another seed) and the sandboxes; no tutorial | No-original: a tutorial (docs/plans/campaign.md), our own tutorial | P2 |
| Movies | **Partial**: the intro at New Game, decoded by `ffmpeg` (`movie/`, ui-and-editor.md "Movies"); not the lost-level, outro and trailer movies | **None**: no movie, New Game opens the level page | Original: the other movies. No-original: none planned | P2 |
| Loading screen | **Ours**: the same Bevy screen in both modes (`boot/screen.rs`) | **Ours**: the same | — | — |

P1 = next gameplay readability work; P2 = world/presentation breadth.
Do not treat an asset as missing just because it is generated: procedural terrain and trees already ship.
Do not mark gameplay implemented merely because its art exists.

## Building kit design and delivery (implemented)

The first pass replaced the tribe-coloured placeholder boxes: **16 generated GLBs shipped** (13 now: on 2027-01-01 the
three huts became the artwork repository's, and the pictures below still show the generated ones),
covering every named `BuildingKind`, with separate scaffolds and runtime tribe recolouring.
Unknown IDs retain diagnostic boxes. Remaining building work is animation, coherent assembly
chunks, damage/rubble, style variants and add-ons. Construction gameplay is still planned.

[Blender contact sheet](../images/building-kit.png) ·
[Textured in-engine close-up](../images/building-textures.png) ·
[In-engine construction stages](../images/building-stages.png)

Original stylised timber, clay, thatch and stone architecture; no traced game silhouettes or textures.
Use a limited warm palette, dark door recesses, substantial eaves and saturated tribe banners/bands.
Distinct function cues: domestic round huts; tall lookout with drum; stepped ceremonial temple;
compact dark spy lodge; crossed training poles; fire braziers; open boat shed with rear jetty;
wide balloon workshop with gantry; stone vault; barred prison. Reconversion/wall/gate/guard-post
designs are project interpretations of known enum names, not claims about unused original content.

A reproducible, procedurally textured glTF kit lives under `assets/3d/buildings/`, generated from
`tools/generate_buildings.py` and `tools/building_textures.py` (Python standard library). A shared 512 x 512
grayscale atlas adds timber grain, straw, clay, masonry and woven cloth; pigment/tribe colours stay separate.
Every GLB links the atlas next to it (`surfaces.png`); UVs and texture apply to construction frames/parts too.
glTF imports into Blender for hand editing;
Blender is useful for reviewing silhouettes but is not required for regeneration or runtime.
One cell = one model unit, Y up, origin on ground at the engine's building centre, entry local -Z,
boat jetty +Z. A door off the middle is named `Door` ([buildings.md](buildings.md) "Doors"). Respect `BuildingKind::footprint` dimensions/offsets. Neutral materials retain
their colour; only the material named `Tribe` is recoloured. Include a separate timber scaffold.
Models must keep the existing blueprint, construction/dismantling, shaking and smoke paths.

Acceptance: every named kind has a distinct nonempty model; finite outward-wound geometry;
footprint alignment; all 4 tribes plus neutral; empty/partial/full construction; reproducible
generation; headless screenshots in generated mode; workspace tests with install discovery
redirected to an empty directory. Add provenance to `assets/CREDITS.md`.

### Verification of this first pass

- `python3 tools/generate_buildings.py --check` (part of `just test`): atlas pixels and all the generated GLBs
  reproducible. GLBs are compared by content, floats within 1e-5, since another platform's `math`
  library may round them differently (`tools/test_generate_buildings.py`).
- `POP3_INSTALL=<empty dir> cargo test --workspace`: workspace tests,
  including geometry/footprint checks, tribe/neutral recolouring, every construction wood count,
  non-collapsed UVs inside the correct atlas gutters, GLBs linking the shared atlas and mip data.
  The optional installed-level test takes its no-install path; no original game files are required.
- Blender 5.2.2: imported all 16 GLBs and rendered the contact sheet; optional review `.blend` saved.
- Bevy headless `--no-original`: inspected the complete-kind gallery and construction rows,
  including blueprint, bare scaffold, partial/full, dismantling, attacked and occupied states.
  Stages screenshot: `FOCUS=66,40 DISTANCE=44 PITCH=65 YAW=180 POP3_START=sandbox-buildings`.
  Texture close-up: `FOCUS=63,71 DISTANCE=13 PITCH=40 YAW=180 POP3_START=sandbox-buildings`.
- The `Use-after-free: attempted to copy element data for an unallocated key` error logged at startup was
  not the GLBs nor the GPU: Bevy 0.19.1's mesh allocator skips meshes without vertices but still copies
  their data (`bevy_render` `mesh/allocator.rs`, `allocate_meshes`), and the Build tab's blueprint mark
  started as an empty mesh. The mark now gets its mesh when first drawn (`blueprint::put_mark`).

## Text-only research

Consulted 2026-10-07 for building *roles*, not visual copying (no linked images downloaded):
- [Community building overview](https://ts.popre.net/websites/poptb.com/guide/getting-started/buildings-structures/index.html):
  eight major constructible types, wooden construction, three domestic hut sizes, training/transport roles.
- [Community building guide](https://ts.popre.net/websites/poptb.com/guide/basic-gameplay/building/index.html):
  visible plans, flattening, wood delivery, upgrading and repair motivate readable stages/doors.
- [Warrior hut](https://wiki.popre.net/Warrior_Training_Hut) and
  [boat hut](https://wiki.popre.net/Boat_Hut): training and shoreline production roles.

These descriptions inform the brief only; simulation constants continue to come from existing specs.
Existing CC0 Quaternius models remain credited in `assets/CREDITS.md`. Possible future sourcing:
[Kenney](https://kenney.nl/assets), [Quaternius](https://quaternius.com/); check each pack's licence.
