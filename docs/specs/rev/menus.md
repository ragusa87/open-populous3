# Front-end menus and Encyclopaedia

Part of the original engine analysis ([index](README.md)).

## Front-end menus [exe, measured]
The original's menus (main menu, options, load/save, the in-level pause menu, the star-map menu, multiplayer) are
one data-driven page system. Two halves below: the navigation logic, which a reimplementation needs whatever it
looks like, and the original's look, which only matters for an "original look" mode. Addresses, record layouts
and the full item list: `pop3-rev/docs/frontend-navigation.md` and `frontend-rendering.md`; live check on the
French install (page ids read from memory on each screen, highlight, shadow and cursor captured).

### Navigation logic
**Pages and widgets.** 22 static pages. A page is a list of widgets plus a "back" action (run by Esc and by the
page's Back button), a remembered keyboard focus and a list-box focus. Widgets are of 13 kinds: page hooks
(on-enter, per-frame layout), static label, computed text, go-to-page button, action button, list box,
multi-column table, value selector (screen resolution, device), text box, cycle (a list of values), toggle
(off/on), number spinner, slider (0..1). A widget is placed by fractions of the screen (x from an anchor: left,
centre or right; y of 480 lines) and carries a text number (`langNN.dat`), a size (small or large font) and its
callbacks. Hidden widgets are skipped by drawing, clicks and focus. Settings apply at once: each control's getter
runs on page entry, its setter on every change; there is no OK/Cancel on the options page.

**The tree** (text numbers in the analysis docs; English names):
```text
start-up: splash page (5 s, or any key/click skips) -> main menu
main menu (rows from y 140, every 30 lines):
  New Game        first run (tutorial never offered): "play the Tutorial?" Yes = Tutorial, No = campaign;
                  otherwise: intro movie (per language) -> star map (solar system)
  Tutorial        loads and plays the tutorial level
  Load Game       -> load page
  Multiplayer     -> choose service -> sessions / address book / IP / modem / serial pages -> lobby
  Options         -> options page
  Rolling Demo    plays a recorded game (attract mode)
  Credits         the credits roll (a separate screen, not a page)
  Coming Soon     plays the trailer movie
  Quit            -> "Quit?" Yes / No
  (bottom left: the version string)
options: tabs Game / Sound / Graphics along the bottom, "Direct3D Options" above them on the Graphics tab only
  Game:      Tooltips (Expanded / Scrolling), Rotation (Cursor / Control Cursor), Flip Rotation, Stay Selected,
             Autocast Spell
  Sound:     Sound on/off + volume slider, Music on/off + volume slider, Sound quality (High/Low)
  Graphics:  Screen Resolution, Sky, Footsteps, Landscape Detail, Quick Defaults (Low/Medium/High),
             + Gamma Correction slider when the device supports it ("Gamma" below)
  Direct3D:  Device Selection, Filtering (Off / Bilinear)
  the active tab's button is replaced by a same-text label; visible controls are re-stacked from y 140, every
  30 lines; never shown in this build: Turns Per Second (5..20, the game's turns_per_sec), Reduce Screen,
  Colour Palette, Sky Detail, Anti-Aliasing
load page: the save list (click selects, double-click loads), Load, Back
save page: the slot list; picking one edits its name (31 characters), Enter saves; OK, Cancel, Back
in-level pause menu (Esc in a level; an overlay, the level is paused in single-player):
  Continue Game, Load Game, Save Game, Options, Restart Level (confirm), Quit Level (confirm), Quit Game
  (confirm); Load, Save, Restart and Quit Level only on campaign levels 1-25 and 28-30 in single-player,
  otherwise only Continue, Options, Quit Game (the tutorial gets the short menu); Esc = Continue
star-map menu (Esc on the solar system): Continue Game, Load Game, Save Game, Quit Game
```
Back actions: most pages go back to the main menu, or to the pause menu / star-map menu when one of those opened
them. Esc on the main menu has no visible effect on a fresh start (live).

**Input.**
```text
keyboard (any time, mouse mode off):
  Up / Down    previous / next focusable widget, wrapping (focusable: buttons, selectors, text boxes, spinners,
               sliders, and cycles/toggles unless disabled; never labels or lists)
  Tab          cycles the focus through the page's list boxes (first, second, ..., none); while a list has it,
               Up / Down move its selection (wrapping, scrolling to keep it visible)
  Enter        activate; Left / Right = step back / forward (cycle, selector, spinner; slider -/+ 1/16)
  Esc          the page's back action (first ends a text edit if one is open)
mouse (only in "mouse mode", entered by any mouse movement, left by any navigation key):
  left click on a hovered widget = activate, right click = step back (a cycle goes backwards)
  list: click a row = select it, double-click = its action (e.g. load); arrows scroll one row
  slider: drag the knob (value = (mouse x - track x - knob/2) / (track - knob)), click the track = 1/16 step
hover never moves the keyboard focus; the highlight follows whichever mode is active
activation by kind: go-to-page switches page; action runs; cycle +1 (Enter, Right, left click) or -1 (Left,
  right click), wrapping; toggle flips on any of them; spinner +/-1 between its min and max, wrapping
attract mode: 3 minutes without mouse input on the main menu or the Quit page starts the Rolling Demo
```
A page keeps its focused item between visits. No sound is played by any of this (only the multiplayer lobby's
"player joined" sound exists in the front end).

### Intro movie [exe, files]
New Game past the tutorial prompt (`start_campaign` 0x4C3340) picks the intro by the language number (0x89BC6A,
the `langNN.dat` number, language.md) through a switch over 1..11 (jump table 0x4C34EC; 0, 10 and any other
value take the default case), plays it with `play_fmv(file, 1, 0, soundtrack, music volume)` (0x49CC80), then
opens the star map:

| Language | File (`FMV\`) | Soundtrack |
|---|---|---|
| 0 English, 10, any other value | `p3intro1.tgq` | 1 |
| 2 German | `p3intro1.tgq` | 2 |
| 1 French | `p3intro1.tgq` | 3 |
| 6 Dutch | `p3intro1.tgq` | 4 |
| 8 (Russian code page, "Files and widget placement" fonts) | `p3intro2.tgq` | 1 |
| 7 Polish | `p3intro2.tgq` | 2 |
| 5 Swedish | `p3intro2.tgq` | 3 |
| 4 Spanish | `p3intro2.tgq` | 4 |
| 3 (no text in the release checked) | `p3intro3.tgq` | 1 |
| 9 (`tc` logo) | `p3introc.tgq` | 1 |
| 11 Japanese | `p3introj.tgq` | 1 |

```text
soundtrack, 1-based: the exe passes 0, 2, 3 or 4 (never 1); a non-zero value sets player flag 0x4000 and is
  stored at 0x98D3CC; the player (0x579A40) plays soundtrack 1 unless the flag is set and
  1 <= value <= the file's soundtrack count, so 0 = the first soundtrack
```
- Files (French release): `p3intro1` and `p3intro2` hold four soundtracks each, `p3intro3` one; `p3introc` and
  `p3introj` are absent. The three files decode to the same picture (identical video stream, 3 201 frames): only
  the sound differs. So `p3intro1` holds English, German, French, Dutch in that order and `p3intro2` language 8,
  Polish, Swedish, Spanish (from the exe's table, not by listening).
- Volume: the fifth argument (music volume 0x895DB5) is never read by `play_fmv`, and no volume field of the
  player's parameter block is set (the player's default, unverified). The gamma setting (0x89D16F, 0..0x200,
  0x100 neutral) is passed in as `gamma * 100 / 256` (0x98D3C8).
- **Gamma** (the options slider, 2026-12-27, from the code): a plain multiplier on the display's own colour ramp, not a power
  curve, over the whole screen, panel and menus included: `out = min(full, ramp[c] * gamma / 256)`. 256 (neutral) by
  default, saved with the settings; the slider covers 76..512 (0.30 to 2 times), left to right, and applies while
  dragged. Hidden when the display has no gamma control or is factory-calibrated (a fixed ramp then).
- Picture placement, every movie (all through `play_fmv`): the screen is set to 640x480, 16-bit, for the movie
  (0x4B2310), and the player computes the destination rectangle (0x57C750) as:
  ```text
  w, h = the frame's own size (320 x 352 for the intro, pop3mask, outro and blogo; 320 x 240 for the trailer)
  w *= 2                     flag 0x40, set by play_fmv's 2nd argument (1 at every call)
  h *= 2                     flag 0x10 (3rd argument 1: only Coming Soon's trailer) or 0x20
  x = (screen_w - w) / 2     flag 0x4, always set
  y = (screen_h - h) / 2     flag 0x8, always set
  ```
  So the intro (and pop3mask, outro, blogo) is drawn 640 x 352 at (0, 64) of the 640x480 screen: each frame pixel
  two screen pixels wide, a 20:11 picture with a band of 64 lines above and below. The trailer fills the screen,
  640 x 480. The width doubling is one stretched DirectDraw Blt; with 0x10 the doubled height is each source line
  blitted to two screen lines (0x57B185). The player never draws outside that rectangle: its colour fills
  (0x57C090, 0x57D1D0, 0x57D4A0) only clear its own overlay surfaces. So the bands keep what the screen held
  after `play_fmv`'s mode change to 640x480x16. The only full-screen clear found is in `create_display_surfaces`
  0x4B1C00 (front 0x98EA28 and back 0x98F13C filled with 0, black). Whether the movie's mode change reaches it is
  not confirmed: the mode-change path goes through DirectDraw callbacks. Black bands is the likely reading
  (unverified).

### Original look (rendering, specific to the original)
- **Screen**: 640x480, 8-bit palette. Per frame, back to front: the static background image, list and edit boxes
  and slider tracks, the text shadows, the logo's shadow, the cursor glow, the texts, the logo (centred at x, its
  centre at y 60). No animation of the background, no transition between pages.
- **Background sets** (`data/fenew`): an image, a palette, a 64-level brightness table (row 32 = unchanged, 0 about
  38 %, 63 about 228 %) and a 50 % blend table. Set 1 for the start-up splash, set 0 for the menus. Formats, fonts,
  logo, cursor, boxes, slider and every widget's position: "Files and widget placement" below.
- **Fonts**: one sprite file per state and size (33 and 20 lines; WE/EE/RU code pages, system bitmap fonts for
  Chinese/Japanese): idle, **highlighted**, label (lo) and title, plus a blurred shadow set; a small 15-line
  one-value font for small print. Every colour of the 33 and 20 line sets, including each glyph's vertical
  gradient, is the font sprite's own palette indices looked up in the background set's palette (`fepalN.dat`, set 0
  in the menus); the exe computes or tints none of them. The exception is the 15-line font, a one-value mask:
  each queued text carries a colour byte, and font 0 with a byte other than 0xFF goes through the coloured glyph
  driver (0x591698) in that palette index; 0xFF draws the mask's own index. Plain texts (0x4FE4B0) queue 0xFF;
  list box rows (0x4FE350 from 0x45B6E0) queue the row record's byte +0x20C. The save list's fill writes the slot
  number there (0-9, near-black entries of `fepal0`), which does not fit readable rows: the row colour is open
  (font table in "Files and widget placement"). Glyph
  = character - 0x20, no spacing between glyphs. Cycles and toggles read "Label : <Value>" as one text; toggles
  show Yes/No, On/Off or High/Low.
- **Highlight**: the hovered item (mouse mode) or the focused item (keyboard mode) is drawn in the highlighted
  font; nothing else changes. The active options tab is a label drawn in the label (lo)
  font, not the title font ("Files and widget placement").
- **Shadows lit by the cursor**: every glyph's shadow is drawn darkening the background at the glyph position
  pushed away from a light point by 1/32 of the distance, per axis:
  `shadow = glyph - ((light - glyph_centre) >> 5)`. The light is the mouse (mouse mode) or the focused item's
  centre (keyboard mode): a text 320 px from the light gets a 10 px shadow. The hovered item shows no shadow only
  because the cursor sits on it. The logo's shadow does the same.
- **Cursor**: the `fepointe.spr` arrow (palette sprite, hardware pointer) plus the `fecursor.spr` 128x128 glow
  (light levels through the fade table) drawn under the text, brightening the
  background, 8 frames of 100 ms; both hidden in keyboard mode. The pause and star-map menus use the game's cursor.
- **Boxes**: 16x16 tiles in a whole-tile 9-slice, see-through (50 % blend). Slider: a 308x19 see-through track and
  a 23x22 knob (highlighted when hovered or focused, 1 px down-right while dragged); in-game sliders opaque.
- **In the pause and star-map menus** the same pages are drawn over the 3D view, and the text fades in once (no
  pulse). Main text pass 0x4FDBC0, in-game branch (`0x89C66C` bit 0x80):
  ```text
  on opening the pause menu (open_pause_menu tail -> 0x4FDBB0): phase = 0
  every drawn frame:
      a     = sin_table[phase & 0x7FF] * 255 >> 16     # 2048 per turn, 16.16: a goes 0 -> 255
      phase = min(phase + 1000 / max(fps, 1), 512)     # 1000 per second: a quarter turn in 0.512 s
      per text, by font index: 1, 6 (idle) -> a * 2 / 3; 4, 9 (title) -> a / 3; others -> a
      drawn with the text sprites' draw flag 0x8: vertex colour = (alpha << 24) | 0xFFFFFF
  after the pass: alpha = 0x55
  ```
  So each page's text eases in from transparent over half a second, then holds. The text sprites are the game's own
  banks, not the front-end fonts; which bank the alpha path takes (`0x5D5708 == 0x974560`, else draw flag 0x12)
  and the per-index factor's reading as opacity are inferred from the draw call (unverified live).
- **Music**: the menu drone (sound.md "Music"); stopped by the movies.

### Files and widget placement [exe, files]
Traced 2026-12-15 from the exe and the French install's `data/fenew` (every file read with a script; nothing
transcribed). The CJK bitmap fonts (`*.fon`, `*.bit`) are not decoded.

**File lookup.** Every file is under `data/fenew/`. The exe asks for lowercase names (`data\fenew\feft20we.spr`),
the install's files are mixed case, so lookups ignore case. Little-endian throughout. Screen 640 × 480 (W × H
below), one 256-colour palette.

**Two file families**, both layouts our parsers already read:

| Family | Files | Layout |
|---|---|---|
| PSFB sprite bank | every `*.spr` | `PSFB`, u32 count, count × (u16 w, u16 h, u32 absolute offset), RLE rows (0 = end of row, n > 0 = n literal bytes, n < 0 = skip -n); all 57 shipped `.spr` files parse as such |
| raw tables | `febackgN.dat`, `fepalN.dat`, `fefadeN.dat`, `feghostN.dat` | headerless, fixed sizes below; same layouts as the theme `pal0-X.dat`, `fade0-X.dat`, `ghost0-X.dat` |

A sprite's pixel is, by file, a **palette index** (drawn opaque), a **light level** (a row of the fade table:
drawn "through fade", `out = fade[src * 256 + dest]`, 0x459D60) or a palette index **blended** with the screen
(`out = ghost[src * 256 + dest]`, 0x459E70). Both blits sign-extend the source byte, so only values 0-127 work;
every shipped blend sprite stays under 128 (light levels 0-63, box tiles 12-97, slider 0-124).

**Background sets** (`load_fe` 0x459940, table 0x5D71F0): 12 slots of `{febackgN.dat, fepalN.dat, fefadeN.dat,
feghostN.dat}`, N = `0`-`9`, `a`, `b`; only 0 and 1 ship. Set 1 = the start-up splash (page 20), set 0 = every menu
page. Buffers 0x749D28 / 0x749D18 / 0x749D1C / 0x749D20.

| File | Size | Layout |
|---|---|---|
| `febackgN.dat` | 307 200 | 640 × 480 raw 8-bit palette indices, row-major, top row first, no header, no compression; copied to the screen as-is each frame (0x459100). Set 0 uses indices 11-115, set 1 0-239 |
| `fepalN.dat` | 1024 | 256 × `{R, G, B, 0}`, **8-bit** components (not 6-bit VGA), pad always 0 |
| `fefadeN.dat` | 16 384 | 64 × 256 brightness table, `out = fade[level * 256 + dest]`; row 32 identity, row 0 about 0.38 ×, 16 0.71 ×, 48 1.37 ×, 63 2.2 × (median ratios over the palette) |
| `feghostN.dat` | 65 536 | 256 × 256 blend table, `out = ghost[src * 256 + dest]`; fully **symmetric**, best fit a 0.5 mix (mean RGB error 17 against 42-64 for 0.33 / 0.66): unlike the theme ghost table (0.66), operand order does not matter |

Under Windows the exe replaces set 0's entries 0-9 and 246-255 with the system palette; no menu pixel uses them
(background 11-115, every front-end sprite 0 or 11-236), so the file palette is used as-is.

**Fonts** (`init_font_array` 0x4FD7C0, table 0x5D5B08, 12 records of 48 bytes: six file names `+00..+14`, one per
code-page column WE, EE, RU, then three CJK columns; `+18` = 1 for a shadow font, drawn through fade; `+1C` = the
font's shadow font, -1 none):

| Index | Role | WE / EE / RU file | CJK | Glyph cells (WE) | Pixels |
|---|---|---|---|---|---|
| 0 | small text (style 0) | `feft15we/ee/ru.spr` | `font12j.fon` | 3-13 × 15 | one value (0): a mask, recoloured per text |
| 1 | idle, 20 set | `feft20*.spr` | `font16j.fon`, `gbfnt16.bit` × 2 | 4-19 × 18-20 | palette (12-88) |
| 2 | highlighted, 20 | `fehi20*.spr` | same | as 1 | palette (24-124) |
| 3 | label (lo), 20 | `felo20*.spr` | same | as 1 | palette (0-124) |
| 4 | title, 20 | `feti20*.spr` | same | 4-19 × 18-21 | palette (31-96) |
| 5 | shadow, 20 | `fesd20*.spr` | same | as 1 for 213 of 224 glyphs | light levels 0-31 |
| 6 | idle, 33 set | `feft33*.spr` | `font24j.fon` | 6-29 × 27-30 | palette (12-88) |
| 7 | highlighted, 33 | `fehi33*.spr` | same | as 6 | palette (24-124) |
| 8 | label (lo), 33 | `felo33*.spr` | same | as 6 | palette |
| 9 | title, 33 | `feti33*.spr` | same | as 6 | palette (37-96) |
| 10 | shadow, 33 | `fesd33*.spr` | same | as 6 for 223 of 224 glyphs | light levels 0-31 |
| 11 | tiny (no widget uses it) | `fettwe/ee/ru.spr` | `font12j.fon` | 2-13 × 10 | palette |

Fonts 1-4 and 6-9 take shadow font 5 / 10, fonts 0 and 11 none.
- Each `.spr` font is a 224-sprite PSFB bank, glyph = character code - 0x20 (codes 0x20-0xFF).
- Glyphs are **full cells, top-aligned**: a set's glyphs share nearly one height, so a glyph is drawn with its
  top-left at the pen, which then advances by the glyph's width (no extra spacing). Text height = the tallest glyph.
- A shadow glyph has the main glyph's cell size, its ink blurred over a wider area, and is drawn at the main
  glyph's top-left plus the light offset ("Original look (rendering, specific to the original)", shadows).
- **Style** (the widget's style field) picks a row of 0x5D5D78 (idle, highlighted, lo, title, shadow, mask flag):
  style 0 = font 0 for every state (mask flag 1), style 1 = fonts 1-5, style 2 = fonts 6-10. Every main-menu and
  options item is style 2; the load/save list rows and the version string are style 1.
- **State font** (`fe_queue_text` 0x4FE4B0, first match): flag 0x02 highlighted, 0x04 title, 0x08 lo; else
  highlighted when hovered (mouse mode, flag 0x10) or focused (keyboard mode, flag 0x20); else idle. A label's
  colour field (`+18`): 0 or 2 lo, 1 highlighted, 3 title (0x45B741). So the active options tab (colour 2) is drawn
  in the **lo** font.
- Code-page column: WE by default, EE for language 7, RU for 8. The CJK columns name `font12j/16j/24j.fon`
  (shipped) and `gbfnt16.bit` (not in this install; the exe also names `gbfnt24.bit`, `b5fnt16/24.bit` and `.idx`
  files, loaded elsewhere): formats not decoded (headers start with the cell size 12 / 16).
- Not traced: the exact recolour of the style-0 mask font (no main-menu or options widget uses it).

**Logo** (0x459B70, table 0x5D72C0, 6 pairs `{felgsp<l>.spr, felgsd<l>.spr}`): the language (0x89BC6A) picks the
suffix (byte map 0x459CCC over languages 1-11): 1 `fr`, 4 `sp`, 9 `tc`, 10 `ch`, 11 `ja`, every other `en`.
`felgsp<l>.spr` holds 2 palette sprites: 0 the logo (its size varies by language, about 150-320 × 77-105), 1 an
11 × 6 mark; `felgsd<l>.spr` one light-level sprite (0-30), its shadow. Logo and shadow each have top-left
`(W/2 - w/2, 60 - h/2)` with their own size. Each frame: the shadow through fade at
`base - ((light - (base + size/2)) >> 5)` per axis, the logo opaque at its base, then (not for language 11) the
mark at `(logo_x + logo_w, logo_y)`. `Felgsp1.spr`/`Felgsd1.spr` and `Feglowsp.spr` are never loaded.

**Cursor** (names 0x59D29C..0x59D2FC, loaded by `ui_sprites_init` 0x458790): `fepointe.spr`, one 26 × 27 palette
sprite, the hardware pointer, hotspot (0, 0). `fecursor.spr`: 8 sprites of 128 × 128 light levels 32-63 (it only
brightens); frame = a counter stepped every 100 ms (0x459100, wrapping), drawn through fade with its top-left at
`(mouse_x - 64, mouse_y - 64)`, mouse mode only.

**Boxes** (`feboxes.spr`, 28 sprites): tiles 0-10 are 16 × 16 palette indices 12-97 drawn **through the ghost
table**. Whole-tile 9-slice (size 0x459420, draw 0x459580): top row tile 1, then 3 / 2 alternating (even column 3,
odd 2), last 4; middle rows 10, fill 0, last 5; bottom row 6, 8 / 7 alternating, last 9. Tiles 11-18 (16 × 12) and
19-27 (4 × 4) are not used by the traced code; `Feboxsp.spr` is never loaded. Inner padding 6 px (0x749DC0). A
list box's size is in tiles (record `+30` columns, `+34` rows), row pitch = `(rows × 16 - 2 × 6) / visible rows`
(`+38`): load page 30 × 12 tiles (480 × 192 px), 9 rows of 20 px; save page 30 × 11, 8 rows of 20 px.

**Slider** (`feslider.spr`, 3 sprites): 0 the 308 × 19 track, through the ghost table; 1 the 23 × 22 knob, 2 the
highlighted knob (both opaque). Knob top-left = `(track_x + ((308 - 23) × value) >> 16, track_y)`, value
0..0x10000 clamped; the knob hangs 3 px below the track. Sprite 2 when hovered (mouse mode) or focused; while
dragged sprite 2 at +1, +1. `igmslidr.spr` (same sizes, game-palette indices 130-247) replaces it in the pause and
star-map menus.

**Placement** (`fe_place_text` 0x4FE730, label case 0x45B741, list 0x45BA3B, slider 0x45D498):
```text
px = (x_frac * W) >> 16, then + 0 / + W/2 / + W - 1 for anchor left / centre / right; py the same with H
the item's box (text extent, or the sprite / box size) is justified on that point: left 0, centre - width/2,
  right - width; vertically likewise (0 = the box's top at py)
```

| Widget types | x / y fraction (i32 16.16) | anchor x, y (i16) | justify x, y (i16) | style |
|---|---|---|---|---|
| 4, 5, 8-12 (buttons, selector, text box, cycle, toggle, spinner) | `+10` / `+14` | `+18` / `+1A` | `+1C` / `+1E` | `+20`, text `+24` |
| 2 label, 3 computed text | `+04` / `+08` | `+0C` / `+0E` | `+10` / `+12` | `+14`; label colour `+18`, text `+1C`, wrap width `+20` (640), line step `+24` (30) |
| 6, 7 list box, table | `+04` / `+08` | `+0C` / `+0E` | `+10` / `+12` | `+14`; row alignment `+18`; size in tiles `+30` / `+34`; visible rows `+38` |
| 13 slider | `+1C` / `+20` | `+24` / `+26` | `+28` / `+2A` | none |

(Corrects `pop3-rev/docs/frontend-navigation.md`'s header table, which reads `+18`/`+1C` as the x/y anchors and the
list box's `+30`/`+34` as row height and visible rows.)

Every main-menu and options widget: x fraction 0, x anchor centre, x justify centre (centred on x 320), y anchor
top, y justify top (y = the text's top row), style 2. Positions:

| Widget | x fraction | y fraction | px (x, top) |
|---|---|---|---|
| Main menu: the 9 entries, in the tree's order | 0 | set by the page's on-enter hook (0x4C3290, which also clears every widget's hidden bit): `0x4AAA + k × 0x1000`, k = 0..8 (the static `0x4555 + k × 0x1000` is overwritten) | centred on 320, top 139 + 30k |
| Main menu: version string (computed text, style 1, lo colour plus shadow, left / top) | `0x400` | `0xF555` | left 10, top 460 |
| Options: each shown control of the active tab (spinner, cycles, toggles, selectors, sliders, the gamma label) | 0 | each frame (0x4C4840): `(y << 16) / 480`, y = 140, + 30 per shown control in list order | centred on 320, top 139 + 30k (truncation turns 140 into 139) |
| Options tabs Game / Sound / Graphics, button or the label replacing the active one | `-0x3C00`, `0`, `+0x3C00` (-150, 0, +150 px) | `0xE000` | centred on 170 / 320 / 470, top 420 |
| Options: Direct3D Options (button or label) | 0 | `0xD000` | centred on 320, top 390 |
| Back (every page that has one) | 0 | `0xF2AA` | centred on 320, top 454 |

In the options restack (type map 0x4C4C04) only labels, action buttons, selectors, cycles, toggles, spinners and
sliders take a 30 px row; go-to buttons, computed texts, text boxes and lists keep their place. A slider row holds
only the track (centred, top at the row); its name is the toggle in the row above (Sound / Music). Other pages:
pages 1 and 2 title label at `0x5555` (160), their Yes / No at 190 / 220; load page title `0x4555` (130), list top
160, Load button `0xC000` (360).

Not traced: the in-game slider track's flag (0x5DA074 |= 0x10, probably the game renderer's see-through mode; the
rendering notes say opaque).

## Encyclopaedia [exe]
The in-level help window (the book button at the bottom of the side panel, F1, and the panel's "?" mode): a small
hypertext browser over the paused level. Details and addresses: `pop3-rev/docs/encyclopedia.md`; the layout
was checked against one screenshot (topic 5), the pause live by the player (single-player only).

### Logic
**Topics are language texts**: topic N is text 983 + N, N = 0..87. Markup inside the texts:
```text
<t>title</t>   <r> line break   <b>emphasis</b>   <a N>link to topic N</a>   <i N> inline picture N (21 icons:
wood, occupants, a 12-step rating bar...)
```
(The Command List text ends with `<a/>` instead of `</a>` in every language: a link that runs to the text's end.)

**Topics**: 0 Main Menu (links to 63 Control Panel, 2 World, 12 Buildings, 22 Spells, 39 Followers, 46
Commands); 1 the welcome page; 2-11 the world (trees, water, reincarnation site, stone head, vault, totem,
wildmen, boats, balloons); 12-21 buildings; 22-38 and 59-62 spells; 39-45 followers; 46-58 commands; 63-73 the
control panel and its parts; 74 the "not discovered yet" page; 75-76 mana and the charge rate; 77-87 the Forge
World panel.

**Discovery gating** (per topic): spells need the spell available to the local player; buildings, the trained
followers, boats/balloons and the vehicle/sabotage commands need the matching building type to be buildable by the
local tribe (warrior page: the warrior hut, sabotage: the spy hut, enter boat: the boat house); the rest is always
open. A locked link is drawn in its own colour and still clickable, but opens topic 74 instead.

**Opening** (toggle; refused while the pause menu is open):
```text
topic = the panel widget under the pointer -> its help page (1046-1056)
     else the thing under the pointer: person -> its type's page, building -> its type's page (building types
          without one fall back to the Hut), boat / balloon, tree -> Trees, obelisk / stone head / totem
     else the cell under the pointer: the reincarnation site's area -> its page, water -> Water
     else the last topic viewed (a new game starts at topic 1)
single-player: the game pauses while it is open (player-confirmed live; not in multiplayer)
```
**Navigation**: a click on a link (the right box first, then the menu box) pushes the current topic on the
history and shows the new one, scrolled to the top. Buttons: Back, Forward, Home (topic 1, not the menu), Close.
History: 64 topics, browser-like (a new link drops the forward part; full, it drops the oldest). Scroll bar:
arrows move 7 px, the thumb drags; thumb length = track x box height / text height. Sound 0x6A on every topic
change.

### Original look (specific to the original)
- **Window**: the screen right of the side panel minus a margin of 1/14 of that width (1/28 when it is 400 px or
  less) on every side, snapped to whole frame tiles, split in half both ways: top-left the main menu (topic 0,
  never scrolls), bottom-left a picture, right (full height) the topic with its scroll bar. Frames: the in-game
  info-window frame, tiled and see-through over the 3D view. The 4 buttons in a column between the boxes.
- **Text**: the in-game body font; hovered links in another font; titles in the large font. With the sprite
  fonts (every language but the system-font ones), the text's colours are the font sprites' own palette indices:
  `ency_draw_text` 0x426340 draws through the plain glyph driver (0x591688 -> 0x527A00, no colour argument).
  So the title is the large font's colours, body and bold the body font's (`<b>` and `</b>` only reset the font
  to the body font: bold looks like body text), a link the link font's, and a locked link keeps the body font
  (it looks like body text; clicking it opens topic 74).
- **UI colour entries**: the draw passes a colour per segment anyway: body 0x89C6F4, link 0x89C6F7, hovered
  link 0x89C6F6, locked link 0x89C6F5. Each is the entry of the current game palette nearest (squared RGB
  distance) to a fixed colour, recomputed whenever the palette is set (`reset_palette` 0x42ADC0, table 0x89C6F4,
  lookup 0x526660): (255, 255, 255), (0, 255, 0), (255, 0, 0), (12, 12, 12). The same table also holds
  (0, 0, 255), (255, 255, 0), (255, 0, 255), (0, 255, 255), (0, 0, 194), (170, 170, 170), (117, 117, 117),
  (85, 40, 72) and twice (125, 4, 4) for other UI uses. They show in two places only: the system-font path
  (`0x493210` true, text drawn by 0x451BA0 in that colour) and a 1 px outline round a linked inline picture
  (0x516860 with draw flag 0x4: link, hovered link when the mouse is inside, locked link).
- **Picture by topic**: followers: the animated person in the player's colour; buildings, boats, balloons,
  scenery: the 3D model turning one revolution per 64 counts of a game counter (not identified; 5.3 s if it
  counts turns); Trees: one of 6 tree models at random per visit;
  the reincarnation site: its ring of 8 stones; spells and Forge World tools: the spell's panel icon; commands,
  panel topics and menus: nothing.
