# Unit artwork (open-source sprites)

Brief for drawing or generating free unit sprites to replace the generated figures (`units/procedural.rs`)
and to ship instead of the original art (copyrighted, never shipped). Loaded today: our seven units, atlases made
from 3D models (see "Our units"). The sections before it are the brief for drawing sheets by hand, kept for whoever
wants to; nothing loads such sheets.

## Style
- Pixel art, hard edges: every pixel is fully opaque or fully transparent (the engine cuts alpha at 50%:
  no soft or anti-aliased edges against the background). Soft shading inside the figure is fine.
- A 1 px dark outline all around (current figures use `#1E120A`), light from the top left.
- Small and readable: a standing unit is ~34 px tall and shows ~35-60 screen pixels tall at the default
  zoom (the engine upscales x4 with Scale2x, then filters). Favour a clear silhouette over detail.
- Seen from slightly above (about a 3/4 view, 20-30 deg down), like the original game. Sprites always face
  the camera (billboards); the view direction is chosen from the unit's heading.
- Original work only: do not trace, recolour or redraw Populous: The Beginning sprites.

## Size and anchor
- One frame = a 64 x 64 px cell. The feet (the point on the ground) are at pixel x = 32, y = 58, the same in
  every frame; the 5 rows below are for feet, dust and ripples. Things may stick out of the figure (staff,
  horns, flames) but must stay inside the cell.
- Scale: 1 px = 1/88 map cell. A standing adult is 32-36 px from feet to top of the head (about half a
  reincarnation stone); headgear and held items may go above. Braves may be a little shorter, warriors a
  little broader.

## Directions
Draw 5 directions; the engine mirrors the 3 left-hand ones (5 = mirrored 3, 6 = mirrored 2, 7 = mirrored 1):

| Row | Direction | Seen as |
|---|---|---|
| 0 | facing the viewer | front |
| 1 | facing down-right | front three-quarter |
| 2 | facing right | profile, walking to screen right |
| 3 | facing up-right | back three-quarter |
| 4 | facing away | back |

Held items switch hands when mirrored: that is expected.

## Poses
Frame counts are what the engine plays today (other counts work for looping poses).

| Pose | Frames | Playback | What it shows |
|---|---|---|---|
| idle | 4-6 | loop, 6 fps | standing, breathing; also used while landing after a teleport |
| walk | 8 | loop, 10 fps | one full stride (left and right foot), in place: the engine moves the unit |
| pray | 1-4 | loop, 4 fps | kneeling on one knee, head bowed, arms raised a little |
| cast | 12 | once, over 1.2 s | shaman only: crouch, jump (up to ~12 px), spell in raised hands, land |
| fall | 8 | once over 0.8 s, then holds frame 7 | hit and falling backwards; frame 7 (index 6) lies flat and stays shown while dead; frame 8 can repeat it |
| drown | 4 | loop, 8 fps | in deep water: only the upper body, arms flailing, ripples at the water line (y = 58) |
| stranded | 2-4 | loop, 4 fps | all kinds but the shaman: standing, both arms up, calling for help (cannot reach its target) |

Coming later (nice to have now): strike (4 frames, melee hit), hit (2, flinch), celebrate (4), and per kind:
build/chop for braves, preach for preachers, throw fire for firewarriors.

## Kinds
Each kind must be recognisable from its silhouette alone, at the size above and in every tribe colour.

| Kind | Role | Current look (keep or improve) |
|---|---|---|
| shaman | the player's leader, casts spells | feather headdress, long robe, tall staff |
| brave | worker, the most numerous | bare chest, loincloth, hair tuft, empty hands |
| warrior | melee fighter, the toughest | horned helmet, broad, club |
| preacher | converts enemies | pointed hood, long robe down to the ankles, book |
| spy | sneaks in disguise | dark cloak and cowl, small dagger |
| firewarrior | throws fireballs | red cone hat, flame in hand |

## Tribe colours
Four tribes share the art: blue `#2659F2`, red `#E62619`, yellow `#F2D926`, green `#33BF33`. Draw the
tribe-coloured parts (robe, loincloth, belt, hood...) with this 4-step key ramp only, which the engine swaps
for the tribe's own ramp when loading:

| Key | Meaning |
|---|---|
| `#FF80FF` | tribe colour, highlight |
| `#FF00FF` | tribe colour, base |
| `#B000B0` | tribe colour, shade |
| `#600060` | tribe colour, deep shade |

Use no other magenta anywhere in the art. Skin, hair, wood, metal and the spy's cloak keep their own colours.

## Delivery
- PNG, RGBA, 8 bits per channel, transparent background, no colour profile tricks.
- One sheet per kind and pose: `assets/units/<kind>/<pose>.png`, kinds and poses as named above (lower case).
  Rows = the 5 directions in the order above, columns = frames in play order, every cell 64 x 64.
  Example: `assets/units/warrior/walk.png` is 512 x 320 (8 frames x 5 directions).
- A missing sheet falls back to the generated figure for that kind and pose, so art can arrive one pose at a time.
- Licence: any that AGENTS.md "Licence and original data" accepts. List author, licence and source of every sheet in
  `assets/CREDITS.md`; for generated art, the tool and model too.

## Our units (loaded today)
The seven units of the artwork repository ([populous-artwork](https://github.com/ragusa87/populous-artwork), its
Universe A), used for every kind whenever the original files are not (`--no-original`, no install): shaman, brave,
warrior, preacher, spy, firewarrior, wildman. What each pose means to the owner and when the game plays it: that
repository's `specifications/unit-poses.md`.

Always true of them, and tested (`units/sheets.rs`, `only_the_right_unit_has_each_trade`): the shaman alone has a staff
and casts; only braves chop, carry and build; only the preacher, a woman with a book, preaches; only the firewarrior
throws; only the spy sets fire, with empty hands; a wildman wears no tribe's colour and never fights. Never show
another combination, not even in a test picture.

**Made there, not here**: `tools/pose-theatre/bake/game.py <folder> --later` in that repository writes, per unit,
`<kind>.png` and `<kind>.txt`; both are copied to `assets/units/` unchanged (not its `_check.png`). Needs Python with
NumPy and Pillow, Node with Playwright, `three@0.147`; about a minute a unit. `--later` adds `victory`, `unreachable`,
`pedal_back` and `shoved_fall`. A wrong picture is corrected there, never by hand here.

Format, per kind:
- `assets/units/<kind>.png`: every frame cropped around its pixels and packed in an atlas 2048 px wide, 4 pixels per
  base pixel, 8 directions (no mirroring), hard alpha, a dark outline, the tribe's parts in magenta; under 256 colours.
- `assets/units/<kind>.txt`: the index (`crates/unit-atlas`, whose writer it must match letter for letter). A first
  line `unit-atlas 1`, then one line per frame (lines starting with `#` are comments):

      pose dir frame x y width height feet_x feet_y
      idle 0 0 1914 2630 54 139 27 138

  The rectangle's top-left corner and size in the atlas, then the feet in pixels from that corner. Frames of a
  pose and direction come in play order, from 0. A pose name the game does not know refuses the whole file.

The game embeds both with `include_bytes!` / `include_str!` (`units/sheets.rs`): a missing one is a compile error.
At startup it cuts each frame out by its index entry and swaps the magenta hue for each tribe's. Which poses a kind has
is read off its index (`sheets::plays`); for one it has not, `Pose::fallback` stands in, as wanted: a shaman never
sits down to listen, a wildman never fights. Missing though wanted: `hack` for the preacher, the spy and the
firewarrior, who stand still at a wall ([todo/units.md](../todo/units.md)).

### What the game plays differently with them
The original's poses and timings stay as they are with its files. Ours have poses it lacks, and movements that must
start at their first picture (`units/ours.rs`, asked only for a kind drawn from our sheets, `UnitSprites::ours`) [ours]:
- **Won** (outcome.md): `victory`, a cheer that jumps, each unit at its own moment; the code's hop (`victory_bounce`)
  is for the other arts only. The shaman cheers too, where the original's casts.
- **Stranded** (`Action::Stranded`): `unreachable`, an arm stretched up towards the place. The `stranded` pictures are
  a shorter cheer, unused now but as a fallback.
- **Balloon**: pedalled backwards (`pedal_back`), a boat forwards (`pedal`).
- **Shoved** in a challenge, or carried out of a building: `shoved_fall`, ten pictures, one a turn, once, then held
  [guess: the length]. From the moment the shove is first drawn (`SimClock::thrown`, not saved: a game loaded during a
  shove plays it from its start).
- **From the first picture**: a swing of the axe a piece of wood, a blow at a wall, a jump into or out of a vehicle
  (spread over the action's own turns), a taunt (once over its 12 turns).
- **A spy setting fire** seen by another tribe, who see a brave otherwise: the spy's own crouch, a brave having none
  (units.md "Spies") [guess: the original plays that movement too there, without the outfit; ours shows the outfit].
- **A camp fire's dance**: the jump is in the pictures, the code no longer adds a hop.
- **A spirit** out of its body: the pale standing figure drawn see-through (`SPIRIT_ALPHA` 0.55 [guess, by eye]).

### The first sheets (replaced)
Until 2026-12 the sheets were baked by `crates/unit-baker` from CC0 Quaternius characters (`assets/3d/characters`), six
poses a kind, the wildman in the brave's clothes. Both are kept until the owner decides to remove them; the baker now
writes to `target/baked-units`, so that it cannot overwrite our units.

## Generating with an image model
Models do not keep a fixed grid or anchor reliably: generate one direction or pose at a time, larger, then
clean up by hand. Downscale with nearest neighbour to the target size, redraw the outline, snap the
tribe-coloured parts to the key ramp, align the feet on (32, 58) in every cell, and check the loop in motion.
A prompt to start from: "pixel art game sprite, tiny tribal <kind> (<look>), full body, <direction>, <pose>,
3/4 top-down view, 1 px dark outline, flat shading, robe in pure magenta, transparent background".
