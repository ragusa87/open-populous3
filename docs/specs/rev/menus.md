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
             + Gamma Correction slider when the device supports it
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

### Original look (rendering, specific to the original)
- **Screen**: 640x480, 8-bit palette. Per frame, back to front: the static background image, list and edit boxes
  and slider tracks, the text shadows, the logo's shadow, the cursor glow, the texts, the logo (centred at x, its
  centre at y 60). No animation of the background, no transition between pages (live: the new page is there 250
  ms after the click).
- **Background sets** (`data/fenew`): an image, a palette, a 64-level brightness table (row 32 = unchanged, 0 about
  38 %, 63 about 228 %) and a 50 % blend table. Set 1 for the start-up splash, set 0 for the menus.
- **Fonts**: one sprite file per state and size (33 and 20 lines; WE/EE/RU code pages, system bitmap fonts for
  Chinese/Japanese): idle text dark olive, **highlighted** near white fading to pale khaki, plain labels
  orange-gold, titles flat gold, plus a blurred shadow set; a small 15-line one-colour font for small print. Glyph
  = character - 0x20, no spacing between glyphs. Cycles and toggles read "Label : <Value>" as one text; toggles
  show Yes/No, On/Off or High/Low.
- **Highlight**: the hovered item (mouse mode) or the focused item (keyboard mode) is drawn in the highlighted
  font; nothing else changes (no glow, no pulse). The active options tab is a gold label.
- **Shadows lit by the cursor**: every glyph's shadow is drawn darkening the background at the glyph position
  pushed away from a light point by 1/32 of the distance, per axis:
  `shadow = glyph - ((light - glyph_centre) >> 5)`. The light is the mouse (mouse mode) or the focused item's
  centre (keyboard mode). Live: cursor far left, shadows +7..+10 px; far right, -8..-11 px; 372 px above, +11 px
  down. The hovered item shows no shadow only because the cursor sits on it. The logo's shadow does the same.
- **Cursor**: a gold arrow (hardware pointer) plus a 128x128 spark glow drawn under the text, brightening the
  background, 8 frames of 100 ms; both hidden in keyboard mode. The pause and star-map menus use the game's cursor.
- **Boxes**: 16x16 tiles in a whole-tile 9-slice, see-through (50 % blend). Slider: a 308x19 see-through track and
  a 23x22 knob (highlighted when hovered or focused, 1 px down-right while dragged); in-game sliders opaque.
- **In the pause and star-map menus** the same pages are drawn over the 3D view; their text brightness pulses.
- **Music**: the menu drone (sound.md "Music"); stopped by the movies.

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
- **Text**: the in-game body font; hovered links in another font; titles large gold capitals; colours: body pale
  yellow, links green, emphasis yellow, locked links their own colour (four UI palette entries).
- **Picture by topic**: followers: the animated person in the player's colour; buildings, boats, balloons,
  scenery: the 3D model turning one revolution per 64 counts of a game counter (not identified; 5.3 s if it
  counts turns); Trees: one of 6 tree models at random per visit;
  the reincarnation site: its ring of 8 stones; spells and Forge World tools: the spell's panel icon; commands,
  panel topics and menus: nothing.
