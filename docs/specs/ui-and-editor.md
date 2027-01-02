# Camera, UI and editor

All keys and clicks, original and ours: [shortcuts.md](shortcuts.md). Dev mode (pause menu, `POP3_DEV`) picks our
keymap over the original's and shows the info line and the camera readout; the keys below are dev mode's.
From the original's debug menu (rev/ui.md) only "Computer Player off" is taken, as `AI_OFF=1` (no computer tribe's
script or native AI runs, `GameMap::computer_off`); "Autocast Spell" is not traced, and the rest of that menu, the
Tab + F-key cheats, the F6 / F7 render steppers and the held-key state word are cheat-mode developer tools, not to
implement. The group-number display once read as "notification clear / dismiss all" is cheat-mode only there
(rev/ui.md "Alerts, group numbers and tower coverage").

## Camera (`camera.rs`)
`CameraRig { focus, yaw, pitch, distance, aerial }`. Focus is in cell units, wrapped in `[0,128)`.
The ground view's projection is centred in the window's part the panel leaves (rev/camera.md "Landscape projection"
[exe] for the original's, right of its side panel on the full height; ours above our bar on the full width):
`panel_centred_view`, a Bevy sub camera view of an image larger by the panel, of which the window shows the part beside
it; none in the globe, which places its own disc the same way (`planet_view::projection::Disc::in_map`).
Like the original: scrolling happens only with the cursor pressed against the window border; speed
comes from how hard the mouse keeps pushing outward (raw motion while stuck at the edge, `edge_push.rs`),
slows down while holding still, stops when leaving the edge. The cursor is confined to the window
(Esc toggles). The panel does not block it, Left/Right rotate, Up/Down or WASD move (A/D strafe)
forward/back like the mouse, middle-drag rotates and tilts, Home/End tilt, the wheel or Ctrl+PgUp/PgDn zoom
(`WHEEL_ZOOM` per notch), Ctrl+wheel tilts, Shift+wheel or Shift+PgUp/PgDn change the field of view, Enter toggles
the planet view, the original's north-up globe ("Planet view" below); a right click on the globe turns it there
and zooms in. Leaving it restores the previous ground view (default: the original's fixed
tilt 20.4 deg and eye 25.4 cells behind the focus, rev/camera.md "Landscape projection"; fov 35 deg, not
traced, chosen to frame a view matched by eye on level 23 at 13.8 cells and 60 deg). Clear color fades from sky blue to space when zooming out. Changing level frames the
level's start camera when its header gives one (`GameMap::start_camera`, `.hdr` start cell and angle, only levels 3,
5, 21 and 79 do; the angle, read like the things' angles in the game's frame (`game_frame::GameYaw`), is where the camera
looks: checked on level 3, where from the stone circle the player's hut stands ahead and the totem on its right), else
the player's reincarnation site with angle 0 (looking towards the game's +z), else a low inland cell
(`Heightmap::lowland_cell`). Generated maps and sandboxes look north (`map::OUR_MAPS_CAMERA`, angle 1024), as they are
laid out.
The camera pivots on the sea-level point under the focus, as the original's does (rev/camera.md "Landscape
projection"): the eye stays at `distance · sin(pitch)` above the sea (8.8 cells at the default view, 4.6 fully
zoomed in, above the 4-cell highest ground), so panning across a hill never moves it up or down; the hill rises
towards it and shows above the screen centre.
H flies the camera to the player's reincarnation site (nothing on maps without one), Space (or a click on her
preview) to the shaman: a quick 0.4 s flight (`CameraRig::fly_to`, eased, the short way around the torus) rather
than a jump; pushing the camera by hand cancels it.
Camera readout (`camera_debug.rs`, bottom right, F3 hides it): frames per second and frame time (measured on the wall
clock and smoothed, `camera_debug::FrameRate`, so captures show the real rate too; on screen only), focus, the game angle it looks along (0-2047, as in a
level header's start camera), yaw, tilt, distance, fov, the eye's position (game frame, cells), and the
`FOCUS`/`DISTANCE`/`PITCH`/`YAW` variables that give the same view in `just shot`. The same readout is printed
to stdout on one line once the camera has stayed still 0.4 s after a change (`SettledLog`). G toggles the cell grid on the
ground (`ShowGrid`, on in the sandboxes, kept when changing level; the terrain texture is baked again).

## Panel (`hud/`)
Two looks, chosen once at start (`PanelLook`): with the original files the original's panel on the left ("Original
panel" below), without them (`--no-original`) our bar along the bottom, described first. `PanelArea` (`hud/area.rs`)
says what the panel covers and what is left to the map (`map`, `on_map`, `middle`): the original's 100/480 of the
view's height on the left, or our bar's 152 px at the bottom, from the game camera's viewport so a headless shot's image
counts, not a window. What floats over the map keeps clear of either (`RightOfPanel`, `AbovePanel`).

Ours [ours; after a design by the user] (`hud/panel.rs`, colours and shared pieces in `hud/style.rs`): a slate bar,
bronze and gold trims, cream writing and icons. Under 1200 px wide the whole bar is laid out at that width and shrunk
(`area::fit_bar`, down to 0.6), so nothing is cut or rearranged. From left to right:
- the minimap ("Minimap" below) in a bronze ring standing 34 px out over the bar;
- the shaman (`hud/shaman.rs`): her current sprite, same pose and view as on the map (a left click selects her alone,
  the camera staying; a right click flies the camera to her, the selection staying); beside it what she is doing, e.g.
  "Shaman (Praying)" / "Reincarnating in 2s", her health bar with `HP hp / max`, the mana bar and the population bar
  (below). The disguise buttons float over this part;
- the open tab's page (`TabContent(n)`), its 3 tabs (Spells / Build / Stats, `ActiveTab`; a new selection holding the
  shaman opens Spells, `panel::tab_for_selection`) and the encyclopaedia's "?" standing over the bar. What is hovered
  is described in a dark box over the tabs, there only while there is something to say (`style::InfoBox`).

### Original panel (`hud/original_*.rs`, `hud/frames.rs`, `hud/panel_tooltip.rs`)
Built from `hfx0-0.dat` pieces as rev/ui.md "Side panel: layout, spell tiles, followers row, tooltips"
lays it out, in 640x480 units, both axes scaled by the height (`original_panel::ux`/`uy`, `Val::Vh`): at 4:3 the
original's own placement, on a wider window its boxes keep their 4:3 shapes and the panel is narrower than the
original's 100/640 of the width (150 px at 1280x720, not 200) [ours: the original scales x by the width and y by
the height, so on a screen not 4:3 every box changes shape]. Frames are 9-slices
composed on the CPU at the widget's size on screen, in pixels (`frames::compose`: corners at their native pixel
size, edges and fill tiled at theirs, so only the spans grow with the window, as rev/ui.md "Panel size
and screen resolution"; a set's pieces are TL, TR, BL, BR, T, B, L, R, fill, checked on the sprites), recomposed
when the widget's size changes.
- Minimap window (690-693 rock ring) kept in its 100:96 proportions so it stays round on any window [ours], centred,
  the panel's width left on each side filled with the ring's outer left rock columns, mirror-tiled and stretched
  (mirrored on the right: the ring's right edge has see-through pixels). Inside, the minimap (`minimap.rs`, rev/ui.md "Minimap"), terrain
  only: the flat map, each cell's colour from the land colour table (a sea point row 120 column 64, land row
  height + 140 column its slope light, an unexplored cell near-black under fog), centred on the camera focus and
  turned with its yaw (forward up), 5/6 of the map across. Redrawn when the camera, the terrain or what is
  explored changes. A left click in the circle (radius min(w, h) / 2 - 2) brings the point under the pointer to
  the centre [ours: the original moves 2 x 0.83 cells per pixel and puts the pointer back]; held, the camera
  follows the pointer's moves. A right click in the circle opens the planet view, or closes it once open; while
  the planet view is up or on its way a left click does nothing (`minimap::click`); a left click plays `0xDE`.
  Outside the circle the image is see-through. On top, `minimap_marks` (rev/ui.md "Minimap"), by the
  original's base-image pixel (6/5 of a window unit): buildings 2 x 2 in their tribe's colour made darker
  [guess: the original's second tribe shade is not read], never icons (those are the planet view's; the user's choice), people 2 x 2 in it, wildmen 1 (tan [ours: palette
  0xBF not resolved]), the shaman a 5-pixel disc ringed near-black, the fights' swords (our planet view's,
  `shapes::swords`) blinking 4 turns on, 4 off; nothing on cells the player has not explored under fog, nothing
  for vehicles, trees, scenery or effects. Each mark is on its own cell [ours, the user's choice: the original draws them
  3 cells off toward +z]. At the centre a ring of radius w/16 + 2 in the player's colour and a
  white needle (tip at r + 4, base on r, 0x50 of 2048 each side) pointing to the map's +z, turning with the map.
  Ours leaves out the marks' 3-cell +z offset (a `[spec]` question: whether the base image has it too) and the
  discoveries' 1-pixel dots. Redrawn every tick. Our own panel (`--no-original`) has the same window, 100 x 96,
  larger, in its bronze ring [ours]. The planet view is a separate view ("Planet view" below).
- Behind the tabs, a closed tab's frame (740) fills the gaps their rounded tops and the last tab leave, under the
  backing (its see-through bottom rows hidden); palette colour 150 under the see-through edges between the minimap and
  the backing [ours].
- Tabs Build / Spells / Followers (our Stats page): bodies 740 closed, 758 open, 749 hovered or while a mouse button
  is held on a closed tab; the icons dark (676 / 678 / 680), the open tab's too, +1 only while a mouse button is held
  on the tab.
- Commandee toggle (rev/ui.md "Side panel: layout, spell tiles, followers row, tooltips"): frame 767 off, 785 on,
  776 hovered or held while off; icon 875 off (the large square), 877 on (the
  small one), +1 while a mouse button is held on it. The followers row's counts (cyan) and picks keep to the
  player's people (and the Followers page's vehicles) standing in the 3D view, right of the panel, their ground
  projected by the game camera (`original_followers::InView`) [ours: the original's 24 cells round the camera focus
  reach far past what our closer camera shows]. Client state only, not a command yet.
- Shaman box (her live figure at the layout's scale, `shaman::CompactPreview`) over a fill inside its frame (inset 2
  left/top, 3 right/bottom): the palette's entry nearest (12, 12, 12), the one nearest white while a mouse button is
  held on it, the one nearest (125, 4, 4) blinking 4 frames on, 4 off while she is in a fight and has lost at most
  225 life (`panel_fills::fight_blinks`, rev/ui.md "Box and bar fills"). "?" button (drawn only: no query mode yet), the shaman's vertical life bar
  (`panel_fills::life_share`: the white entry from the bottom up to life / max over the black one, all white above
  max, all black without her), the other tribes' colour buttons (in play only, in index order; a click disguises
  the selected spies as that tribe). These UI colour entries and the mana bar's indices are looked up in the
  palette the panel's sprites are drawn with, theme 0's [ours: the original's is the level's].
- Followers row (`original_followers.rs`): "all" (total, housing bar `GameMap::housing`, blinking when full) and
  the five types (figure, count `%02d`/`%03d` in Bevy text standing in for the original's digit font); a type with
  none is a see-through empty cell. Click / Ctrl / Shift + click as the Stats tab's numbers, any state, nearest the
  camera (the original's activity-group order is not modelled).
- Mana bar (`panel_fills::mana_row`): `ManaPool::advisor_fraction` as 1 px vertical lines every 2 screen px over
  the black entry, filled left of the fill point, raw palette indices 0x82 filled / 0xAF empty on the first 200/256
  of the width, 0xE7 / 0xE1 beyond; no tribe colour. While `ManaPool::wasted` is set, every line is the entry
  nearest (255, 0, 0) on the frames where `(frame / 6) & 1` is 0 (`panel_fills::mana_flashes`, Bevy's frame
  count). It and the life bar fill 2 units inside their thin frame.
- Spells page (`original_spells.rs`, `tile_shows`): the exe's tile states; gold frame 821/830/839, grey 510/519/528
  for a `Provided` spell; glyphs dark 354-371 / faded 372-389 / bright 390-407 (Shield 408-410, Bloodlust 411-413);
  a spell to discover a disabled tile: its gold frame (no hover look) and the "?" 1056, centred, a third over the
  parchment (`original_followers::DISABLED_ALPHA`, as an empty followers cell), tooltip 834 still shown; pips 54 blue, 65 red (a `Provided` spell's shots), 55/68 or 66/67 room
  left; a paused spell keeps the dark glyph (the spec's "blocked" bit, read as the toggle); the selected spell's tile
  drawn pressed [ours]. Tiles 31x43 at x 2/34/66, rows 44 apart from y 208 [guess]; the top row two tiles at 18/50,
  or three at 2/34/66 when Armageddon (else Teleport) is given [guess: their place is untraced; with both, as in
  a sandbox, Teleport has no tile]. No info line: the tooltips say what a tile is.
- Build page (`original_build.rs`, rev/ui.md "Build panel building buttons"): `build.rs`'s tiles as nine
  46 x 52 boxes at x 3 / 49, y 207 + 54 x row (none right of the camp fire), frame 794, 803 while an available one
  is hovered, 812 and the white picture 1046+k while a mouse button is held on it (no mark for the picked plan); the
  dark picture 1028+k at its own size scaled by the smaller of the window's width / 640 and height / 480, centred,
  so it keeps its shape and its margin in the box [ours: the original scales by the width only, which overflows the
  flatter boxes of a wider-than-4:3 window]. Tooltips 768 + place.
  A disabled button shows no frame, only the parchment: a building to discover the "?" (1055) over the faint gold
  1037+k, no tooltip, no click of any kind [ours: the original's tooltip 900]; an unknown one nothing at all.
  Not yet: the sparkle of availability 3.
- Followers page (`original_followers_page.rs`, rev/ui.md "Followers page"): rows Selected, Idle,
  Housed, Busy (`headcount::page_row`: someone walking on an order is Busy, a camp fire's guards in no row), Boats, Balloons at y 6/47/88/129/190/231 from the page's top (204), cells 15x34 in the
  followers row's frames and columns (x 2 + 16 n [guess, as that row]); first the row total with the row's icon
  (639/641/643/645, boat 653, balloon 647, +1 pressed), then a cell per type with the row's faded figure
  (1084-1087, 655, 1088). Counts as the followers row's (no number at 0, cyan and in the 3D view under the
  Commandee toggle). A type the player has none of at all: its column see-through, no tooltip, not clickable.
  A vehicle row is there while the tribe owns such a vehicle, occupied or not. Tooltips 777 + 6 x row + column (the total's first). Left click: as the Stats tab's numbers (nearest the camera,
  Ctrl 5, Shift all); on the Selected row the nearest selected follower of that type leaves the selection (Shift:
  all, Ctrl as a plain click); on a vehicle row the crews of the nearest occupied vehicles carrying that type join
  [ours: our selection holds people, not vehicles]. Right click: the camera jumps to the next one of that cell by
  id, in turn. Vehicle rows count occupied vehicles (the total also those carrying only the shaman, who joins a click's crew
  [player]), and per type those carrying one; always shown [ours: the
  original's flag that shows them has no known setter]. The rows are our `headcount::state_of`, not the original's
  state rule ([../todo/ui.md](../todo/ui.md) "Panel").
- Tooltips (`panel_tooltip.rs`): after 1 s on a widget, the install's text by its number, in the player's language, at the pointer
  + (8, 20) units, `%d`/`%s` filled, the mouse-button marks written "(L)"/"(R)" [ours].

### Population (`hud/population.rs`, the huts box in `hud/stats.rs`)
The tribe's population against the room its huts give (huts-and-training.md rule 4: every living follower but the
shaman, over the supply of its built huts, 3 / 5 / 7 by size, at most 200) [ours; picked from local HTML mockups]:
- a bar under the mana's, on every tab: "People population / room" written over it, filling with it; at the room or over
  it the bar turns red and blinks (like a hut's blocked growth bar);
- on the Stats tab, a "Huts" box left of the unit matrix (the bar's count and room not repeated): three lines, small /
  medium / large, each with how many built huts of that size the tribe has and the
  room they give (e.g. 3 small, +9).
- Both read `GameMap::housing(tribe)` (`game_core::headcount::Housing`: built huts per size, population, `room()`,
  `full()`), which the computer players read too.

### Mana (`hud/mana.rs`) [ours]
A bar under the shaman's health, on every tab: the advisor bar (`ManaPool::advisor_fraction`, spells.md "Mana"), and
written over it "Mana" and what the player holds (`GameMap::mana_held`: poured toward its spells and stored in its
training buildings, a human never banks) grouped by thousands. It blinks red only while mana is wasted.

### Spells tab (`hud/spells.rs`)
Draws the player's `game_core::spell_book::SpellBook` from the map (`player_book` = `GameMap::tribe_state[PLAYER].spells`),
no copy of its own. An original level brings its own loadout: the header's spells known and full, its spell
discoveries as "?" (spells.md). Generated maps get the demo loadout (`SpellBook::demo`, every tile state); the
sandboxes add Teleport, unlimited (`SpellBook::sandbox`). One tile per `SpellKind`, Hidden ones as empty slots,
in two rows of ten (`OUR_ROWS`), about from the first learnt to the mightiest: Blast, Convert, Swarm, Invisibility,
Magical Shield, Land Bridge, Lightning, Hypnotism, Whirlwind, Ghost Army; Swamp, Flatten, Erosion, Earthquake,
Firestorm, Angel of Death, Volcano, Bloodlust, Armageddon, Teleport. Every spell has its own place, so nothing moves when
a level gives a rare one (on the original's panel, `ROWS`, Bloodlust takes Ghost Army's: `STAND_INS`).
A tile: on top a dot per charge the spell holds (`max_charges`: blast 4, volcano 1), amber gifted (first: used first), blue loaded, a
hollow (a dark pit) for room left, and the badge or the gift mark; our own icon ("Our icons" below; "?" for a spell to discover) with the
spell's short name under it; at the bottom the charge on its way, the training unit's bar (`progress_bar`: yellow,
the mana given over the cost; blue, the finer layer). The fill only says whether the spell can be used: one
slate for all (`style::tile_colors`, the Build tab's too), dimmed for "not now"; no colour per kind of spell, a gift has its mark. A dimmed tile is still clicked and hovered, and its bar stays bright. Pure view model `tile_view(slot) -> TileView` (unit-tested):

| Availability | Tile |
|---|---|
| Hidden | empty faint slot (keeps the grid stable) |
| Discoverable | dark tile with "?", cannot be selected for casting until discovered |
| Provided { shots } | lit tile with the gift mark (a gift found on the map), an amber dot per use left, no recharge, no pause; an empty slot once used up, never back to "?" |
| Known | lit tile, a dot per charge, hollows for the rest, the bar while a charge is on its way; without a charge: dimmed, its icon and name too |
| Unlimited | lit tile, every dot blue, badge `free` |

Hover shows the tile's description, click selects (near-white border and a glow; hovered: cream). Right click on a known spell pauses its recharge
(`Command::PauseSpell`, like the original's "toggle on/off"): it takes no mana, keeps its charges and can still
be cast; a pause mark in its corner, its bar blinking, frozen. Right click again resumes. Spells cast on a spot (`ground_spell`: Teleport,
Blast, Land Bridge, Flatten) are aimed with the mouse while selected: over the map the cursor becomes the animated gold arrow with the spell's icon on its right, the icon grayed out
where it cannot apply (`GameMap::can_cast`: Teleport only onto walkable ground, a land bridge onto land). Out of
range (`GameMap::in_cast_range`) the click still casts: the shaman walks towards the target and casts once in range
(spells.md). Meanwhile a range ring stands round the shaman at the spell's range (`range_ring`, our own
look, isolated in that file to be redone: a gold curtain growing in with an overshoot in 0.75 s and shrinking back
when the spell is put away, a glowing line at its foot; when she starts casting a white line contracts into her and
the curtain jumps up; none for spells without a range nor on god levels), left click casts it there and puts
the spell away (arrow cursor, clicks go back to the units' selection), right click puts it away without casting; meanwhile clicks do not select or move units. The others: `C`
casts the selected spell (`Command::CastSelf`: the engine uses a charge and the shaman does her cast jump). Every
cast goes through a command; the engine uses the charge and recharges the spells from the player's mana (spells.md
"Mana"), shown in its own bar ("Mana" above).
Next: casting on the terrain, mana from followers, tooltips

**Our icons** (without the original files only): flat one-colour shapes, `assets/icons/{spells,buildings,marks}/<name>.svg`
(black on transparent) and the PNG the game loads (`spells::generated_glyph_asset`, `build::generated_picture_asset`),
baked white so that it is tinted: cream on the panel (`style::CREAM`), light yellow over the world
(`ICON_OVER_WORLD`: a vault's reward, a discovery's flight). Source and baking: `assets/icons/README.md`.

### Build tab (`hud/build.rs`)
Draws the player's `game_core::build_book::BuildBook` from the map (`player_builds` = `GameMap::tribe_state[PLAYER].buildings`:
the level's own; generated maps and sandboxes: every kind). The original panel's 2 x 5 grid (`LAYOUT`), its columns laid as our two rows: hut,
drum tower; warrior hut, temple (preachers); spy hut, firewarrior hut; boat hut, airship hut; camp fire, an empty
cell. A tile is our own icon in cream with the building's name under it, lighter while hovered; "?" alone for plans to
discover, inert (no hover light, no description, no click); an empty slot for hidden ones; hover
describes it. With the original files, the original panel's own page instead ("Original panel"). Right click on a tile flies the camera to the player's
next built building of that kind (or camp fire), one after the other at each click (`own_places`, `next_step`).
Shift + left click with people selected sends them in (`GameMap::send_into`, huts-and-training.md): into the
player's buildings of that kind with room, spread evenly and nearest first (a training unit takes everyone, they
queue; braves only into vehicle huts), or round their camp fires.
A click on an available tile picks its blueprint (gold border, `blueprint.rs`): it follows the mouse on the map,
red where it cannot stand, Space turns it, right click puts it away; left click places it and sends the selected
braves to build it. Details in buildings.md "Blueprint" and "Construction".

### Stats tab (`hud/stats.rs`)
The player's units at a glance, as a matrix in two halves side by side, and a quick way to select them
[player; picked from local HTML mockups, not kept].
- Columns: the row's label; its total (the sum of the kind columns after it, headed "All": the panel font has no Σ); then one per kind in
  this order: brave, warrior, firewarrior, preacher, spy (not the shaman, not wildmen), headed by the tooltip's
  unit icons (`tooltip::IconImages`: the teal figures with the original files, else the generated ones in the
  player's colour; hovering one names the kind).
- Rows, the first three in the left half, the others in the right one:
  1. Selected: the player's units selected now.
  2. Idle, Housed (inside a hut), Working (on any task: building, fetching or carrying wood, cutting, training or
     queueing at a training hut, praying at a totem or vault...) [ours: what counts as working].
  3. In boat, In balloon: aboard a vehicle (once vehicles exist).
  The original draws those as the faded figures inside its count cells; its row icons are 639 / 641 / 643 / 645,
  boat 653, balloon 647 (rev/ui.md "Followers page").
- Look: each number on a dark tile, the totals on lighter slate ones, the Selected row on blue ones; zeros dimmed.
  Labels never wrap.
- Clicks (the Selected row is display only), as the original's follower icons (rev/ui.md "Followers
  panel icons: click, Ctrl + click, Shift + click" [exe]; `GameMap::next_unit`, `stats::Cell::pick`):
  - a number: the unit of that kind and row not selected yet nearest the camera's cell joins the selection, so
    three clicks on a 3 select all three; Ctrl + click: the 5 nearest (`MULTIPLE_SELECT_NUM`); Shift + click: all
    of them at once (Shift wins over Ctrl);
  - a row's total: the same over every kind of that row, never the shaman.
  The original's Followers page has the same rows, from its own state rule (`headcount::page_row`), with the Selected row clickable
  (deselect) and vehicles counted, not people (rev/ui.md "Followers page"; [../todo/ui.md](../todo/ui.md)).
  The tiles do not show what is
  picked; the Selected row does. Hovering a tile or a total outlines it.
- Counts read from the simulation each frame: `game_core::headcount` (`GameMap::headcount`, `state_of`, `kinds_of`
  for the Selected row), shared with the computer players; which unit a click adds is `GameMap::next_unit`, in unit
  id order within a cell [ours]. Working: an action on a task (cutting, holding wood, flattening, building, entering,
  hammering, praying, round a camp fire), or `Unit::busy` (a building to work on, wood carried, on the way to a tree,
  wood, a door, a place to pray or a fire), or inside a building that is not a built hut. A unit walking on a plain
  move, or out of a hut, is idle.

## Notifications
The level's messages (rev/ui.md "Messages: icons and the message dialog" and "Notifications").
- **The list** (`game_core::message`, `GameMap::messages`): at most 32, oldest first; kinds narrative, objective,
  information, spell-cast / battle (three) / worship alerts, return zoom, each with its timeout (500 turns for alerts, 100
  for return zoom), cap (1 narrative, 1 objective, 8 of each battle and worship alert) and bounce. Filled by the
  level scripts (ai-scripts.md "Messages") and by the game's own alerts (below).
- **Alerts** (`game_core::alerts`, rev/ui.md "Alerts, group numbers and tower coverage" [exe]), for the local player
  (Blue), none in the tutorial [ours]; no text, a zoom to the place, the other tribe's colour as a bar near the
  icon's bottom edge, as the original's: inset max(3, w/16) from the sides and the bottom, max(5, h/8) high,
  translucent with a 1-pixel opaque outline (`messages::view::tribe_bar`, rev/ui.md "Alerts, group numbers and tower
  coverage"):
  - battle (a challenge or a melee starts), preaching (a preacher makes one of the player's sit down) and firebolt (a
    shot hits, 250 turns), each with its picture (176, 179, 178), between the player and another tribe. None within 12
    half-cells of one of the same kind still up, or of a place where one was removed lately (`Messages::forget`, as
    the original: the battle family only, on every removal but a timeout, 800 turns after a Shift + right click, 200
    after an eviction, 16 places, a full list replacing the one with the least time left); one within 8 cells of the
    camera's look point is deleted by the client before its icon falls (`messages::in_sight`, the original never
    makes it), its place not remembered;
  - spell cast: another tribe's attack spell, when it leaves the shaman, wherever it is; its icon the spell's own
    panel icon, up for 120-720 turns by spell (`alerts::spell_timeout`);
  - worship: the last person to come and pray at a head is another tribe's, once until nobody prays there or the last
    is the player's.
- **Icons** (`messages/`): a column right of the panel, the oldest at the bottom of the screen, each newer one on
  the one before, dropped from the top under the original's per-frame gravity and bounce, an icon handing its speed on to a moving one it meets (`stack.rs`, stepped 35
  times a second, the frame rate it was measured at), sounds 0xE3 on a new icon and 0xE4 on a bounce. Left click
  opens its text (OK if it is the open one), or looks at the place of one with no text (an alert) [ours], right
  click looks at its place. A second click on a battle, preaching or firebolt alert goes back to the view of when it was made
  and deletes it (`messages::BattleViews`; rev/people.md, the "return zoom" flag [exe]); on another alert, its place in view
  (8 cells), back to the view before (`messages::alert_view`) [ours]. Shift + right click deletes it (`messages::icon_action`); tooltips 954-960 with the
  original files (their "R" read as the right mouse button [guess]), ours name the clicks.
- **Dialog**: OK (narrative, or delete-on-OK), OK + Delete, or OK + Save + Exit; Return is OK, every button plays
  0x6A. While it is open no game turn runs and input goes only to it (`Messages::holds_turn`: the client's
  `run_ticks` applies only `Command::CloseMessage`, in single player; scripts never run in multiplayer). An
  auto-open message opens at once in the simulation (the original: when its icon first lands) [ours]; the box
  grows out of its icon in 0.2 s once the icon has landed, and shrinks back into it on OK or Delete. Save quick-saves and stays, Exit closes and opens the
  pause menu. A zoom message's OK takes the camera back where it was. An open dialog is hidden while the pause
  menu is up and back on Resume [ours] (`messages::view::dialog_shown`).
- **Texts** (`MessageBook::get_message`): a script's message number through the original's table into the
  player's language file; without the original files, our own words ("Message n" for a script's).
- **Original look**: each icon the small-button frame (1005, pressed 1014 while its dialog is open) with its kind's
  picture (171, 175, 174, 176, 172, the letter "R"), sprite 177 near the right edge of one with a zoom; the dialog
  the info-window frame (1450-1461: corners, then top 1454, bottom 1456, left 1458, right 1460, told apart by their
  opaque sides [ours]) and the large buttons (821, 830 hovered, 839 pressed), centred in the 3D view, its top at
  1/32 of its height. The box is composed from the install (`messages/dialog_art.rs`, rev/ui.md "Message dialog
  assets and colours", "Dialog layout" [exe]), every pixel through the level's palette: corners 1450-1453, top and
  bottom edges alternating (1454/1455, 1456/1457), the sides one tile each (1459/1461 when the column count is
  even or at most 2, else 1458/1460) and the fill 1462 over the inner tiles [guess: repeated, not stretched], all
  at 85/255 over the scene; the text and button labels in the `f00t3` glyphs (`f00t4` on a screen under 640x480
  pixels in all), opaque in their own colours, the labels the language file's texts 227, 278, 279 and 323. From
  the font's "A" (`aw`, `ah`): padding `1.5 aw`, buttons `1.375 ah` high and their label plus two heights wide,
  `3 aw` apart, `0.75 ah` above the bottom; the box the wider of the text and the button row plus 4 paddings, the
  text, a button and 5 paddings high, in whole tiles. The text's block is centred, its top one button height down,
  its lines wrapped at 5/8 of the 3D view's width (`wrap_width`). Ours [guess]: the button frames in the panel's
  palette.
- **Ours**: rounded tiles in each kind's colour with a letter, a dot for a zoom; the dialog a dark card with the
  kind's colour as its top edge and title, its first button in that colour.
- **The objective** [ours] (`messages/goal.rs`): with our look, on a level whose texts have an `objective` (ours), a star
  stands at the foot of the column for the whole level and the messages rest on it. Pointed at, it shows the objective beside it;
  a click keeps it shown until the next. It is the client's only, no message of the simulation: it does not hold the turn and
  cannot be deleted. Never with the original's panel.
- `MESSAGE=kind[:n],...[,open]` sets messages up for `just shot` (kinds narrative, objective, information, spell,
  battle, preach, firebolt, worship, return; `open`: the last one's dialog open).
- **Alerts in the world**: a separate, already traced record draws a floating label at an event's position
  ("Notifications"); the enemy-spell and preaching triggers are still open there.
- A separate **tower alert** (`game_core::tower`, rev/ui.md "Alerts, group numbers and tower coverage"): no icon. An
  enemy in the coverage of one of the player's manned drum towers (buildings.md "Towers"): sound 0x23 on turns 0, 20,
  24 and 28 of every 32 (0 only when fog hides the place; `stored::alarm`), Space takes the camera there and the
  alarm stops until it is seen again. Not in the tutorial.

## Encyclopaedia
The in-level help (`encyclopaedia/`; rev/menus.md "Encyclopaedia"): linked pages in a window over the frozen game
(`AppState::Reading`, everything in `menu::Gameplay` stopped as when paused). The rules are the original's, the look
ours.
- **Pages** (`topics.rs`): topic N is language text 983 + N with the original files, our own words without them
  (`ours.rs`, same numbers, same markup) or where a text is empty. The markup (`markup.rs`): title, line break,
  emphasis, link, inline picture `<i N>`: the install's `hfx0-0.dat` sprite by the original's table
  (`markup::picture_sprite`: 0-8 figures and wood piles, 9-20 the 12-step bar rising, 16 repeating 15's; rev/ui.md
  "Encyclopaedia: the query button, inline pictures, the site's area" [exe]), drawn at its own size; without the
  original files the bar is drawn as 12 steps and the other pictures left out. Our own follower pages end with such
  bars: life, blows and speed in 12ths of the best follower's (a test keeps them to `Balance::ours`) [ours].
- **Locks** (`topics::open_to`): a spell's page once the player has the spell, a building's (the people it trains, the
  vehicles it makes, sabotage) once he can build it, the others always. A locked link is grey and opens topic 74.
- **Opening** (`encyclopaedia::open`): F1, on the panel widget under the pointer (by its tooltip's text,
  `topics::of_widget`; on our panel, a spell's or building's tile opens its own page [ours]), else the thing (`of_thing`), else a reincarnation site's ground (its area, `in_site_area`: a
  9 x 9 square without its corners round the site's cell, 77 cells, those with a building left out [exe]) or water
  (`of_ground`), else the
  page last read (the welcome page at first; the history outlives a level [ours: the original starts each at the
  welcome page]). The original panel's "?" waits for a click on a widget and opens its page, the click doing nothing else
  (`QueryMode`; a click elsewhere or a right click ends it); our panel has a "?" that opens the page last read [ours]. Not
  under an open message dialog.
- **Reading**: the contents (topic 0) top left, the spell's glyph below on a spell's page (without the
  original files, our icon on a building's), the page on the right with its
  scroll bar (wheel, Up / Down, the thumb). A click on a link reads on; Back, Forward, Home (the welcome page) over a
  history of 64 pages; Close, Esc or F1 goes back to the game. Sound 0x6A on a page change.
- Dev: `READ=n` opens topic n as the game starts, for shots.

## Planet view (marks over the globe)
Names: the **planet view** is the in-level view of the whole world (Enter; the original's "world view", what the
scripts' `IS_PLAYER_IN_WORLD_VIEW` reads). The **star map** is something else: the between-level level picker
("Main menu"). Ours (`planet_view/`): Enter raises the camera (`CameraRig::globe`, `planet_view::globe`), then shows the globe
(`AERIAL=1` for `just shot`), and draws every thing as its mark instead of its 3D model:
- The globe (`planet_view::globe_mesh`): the original's projection (`projection::Disc`, 40 cells to the rim, radius
  0.4 of the window's height, centred right of the panel, north-up) on a mesh of rings round the centre, each at
  most 2 cells and 1/24 of the radius deeper, 128 points round [ours: the original splits a 4-cell square grid
  finer at the rim and the centre]. Its vertices are placed on the CPU each frame, between the sphere and the
  morph's flat end (`Globe::flatness`; 21 pixels a cell opening, 18 closing, on 480 lines: scaled to the window
  as the radius is), then into the game camera's own
  space 400 in front of it, a child of it like the stars. It is drawn with a copy of the terrain's ground material
  (`globe_material`: the same colours, fog and theme, without the sea's vertex ripple, the dev grid or the hover
  highlight). Each vertex carries its light (`globe_mesh::vertex_light`) as a vertex colour `ground.wesl` applies
  on the palette's scale: the original's `shade` (`projection::shade`, the scale 64: 52 at the centre, 20..63,
  lit from the upper right with a bright rim), darkening below 32 (grey `min(8 shade, 255)`) and adding a grey
  specular above 44 (the original's `(8 shade - 352)^2 / 200` out of 255: 20 at the centre, 115 at 63), fading to neutral towards the
  morph's flat end. A right click picks its cell through
  `Disc::to_map` (`globe_mesh::cell_under`).
- While the globe is shown the game camera sees only `GLOBE_LAYER` (6: the globe, its footprints) and `STARS_LAYER`
  (5); all the 3D world stays on layer 0 and disappears (`planet_view::camera_layers`), with no change to each view.
  Gizmos (the debug overlay, `F4`) are on `GIZMO_LAYER` (7), which the game camera sees in the ground view only.
  They were on layer 0 until 2026-12-11. The 2D overlay camera also sees that layer, so it drew every overlay line
  again, flattened in render units around the middle of the screen, over the ground view and the globe alike (the
  "invisible overlay across the globe" report).
- `planet_view::marks::marks` lists the marks (pure, tested), `planet_view::draw` puts each on the overlay camera as
  an image node where its cell lands on the globe (`globe_mesh::screen_of`, following the morph; none past the
  rim), at the original's pixel size scaled from 480 lines [ours: the original keeps its marks at their pixel size
  whatever the resolution, tiny next to the disc at 1200 lines; ours grow with the window as the disc and the panel
  do], shrinking from R/sqrt(2) to half at the rim
  (`Disc::mark_scale`, a straight line [guess]; full size on the morph's flat end):
  person shapes by kind in tribe colour with a near-black outline, the size the whole mark's, outline included
  (`shapes::person`: a brave 5 x 5, a 3 x 3 colour inside; the shaman a 7 px disc; the firewarrior 9 x 9; the
  original's outline shows only top and left, the colour shifted down-right, not copied [ours: its cause is not
  traced, possibly its Direct3D path under Wine]; the player's ghosts half
  transparent; people inside a building not drawn), finished buildings' icons (a drum tower by its last garrison slot: ours holds one person), huts (see below), camp fires, boats and
  balloons, trees and wood piles as a green triangle over a black one, each standing stone of a reincarnation site as a small
  circle of its tribe's colour with a cross in it (`shapes::pillar`) [from the player's account of the original;
  agreeing with rev/ui.md "Planet view, dialog and panel details": a grey 5 x 5 disc under a tribe-colour 5 x 5
  ring and 3 x 3 ring, which reads as such],
  prayer heads, and each fight's swords bottom-centred on its middle person, blinking 4 turns on, 4 off, through
  fog. Of the effects, a swarm is six 2 x 2 black squares round its wandering point (`shapes::bees`: the original's
  bee-dot and its five satellites; ours draws one per swarm, not one per bee, their layout turning a little each
  turn [ours]) and a ground fire its effect sprite (type 0x0A, 1120-1123, one frame a turn [ours: the original's
  frame clock is the drawn frame]), bottom-anchored (`shapes::fire` without an install), a swamp its headstone
  (`hfx0-0.dat` 81; ours a small grey one); our smoke puffs, falling
  sparks and the type 2 ring have no game-core object to draw (rev/ui.md "What the globe shows"). Another tribe's
  spy is a brave, in its real colour until its disguise settles, then the disguise's (`Unit::map_owner`, the
  minimap's rule [guess for the globe]); the player's own spy its triangle. Another tribe's things (allies too) hide on cells the player has not explored when the fog is on. Another
  tribe's people also hide inside the discs of its own drum towers with a spy inside (`marks::spy_cover`: the spy's
  sight radius raised by the ground's height, as the player's towers' discs [guess: any garrison slot counts]),
  and its vehicles carrying a spy hide with whoever rides them; its buildings stay [guess: the original's rule
  names things "inside" the discs, read here as people] (rev/ui.md "What the globe shows").
- The icons are the original panel sprites with an install (`IconImages::sprite`, the numbers in
  `planet_view::marks`); ours otherwise (`shapes::stand_in`). Icons and trees are drawn
  front-on, as if the game were 2D seen from the side, not from above; buildings are white whatever their tribe,
  only their footprint cells carry its colour (a light tint), and people carry it [from the player's account of
  the original]. Ours: a building as a white front view, outlined (`shapes::building`): a house with a pointed roof,
  a crenellated tower for a drum tower, a stepped pyramid for the vault; on the wall a dark sign of what it is for
  (`marks::look`): the shape of the person it trains (temple, spy, warrior and firewarrior training) or a drum
  tower's last occupant's (none when empty), a boat (boat hut), a balloon (airship hut), bars (prison), none for
  any other house. A boat seen from the side, a white hull and mast with a sail of its owner's colour [from the
  player's account]; a balloon, its envelope of its owner's colour over a white basket [guess, by analogy]
  (`shapes::vehicle`); a flame, crossed swords; the prayer heads by
  the icon they use: a stone totem, a stone head with a face, a wooden pole). The shapes, tree and pillar are ours
  in both modes, as the original draws shapes.
- A hut (`MarkKind::Hut`) shows its places (`BuildingKind::capacity`: 3 / 4 / 5) and the people inside, all
  empty on another tribe's. With an install, the original's panel sprite for that count: 134 / 138 / 143 plus the
  people inside (`marks::hut_icon`, rev/ui.md "Minimap and planet view" "Hut icons"). Without (`shapes::hut`, ours):
  a white house seen from the front, like the other buildings' stand-ins but wider, its places on the wall as a
  die's pips on a 3 x 3 grid (`shapes::pips`: 3 a diagonal, 4 the corners, 5 the corners and the middle), a dark
  ring each, filled with the owner's colour for each person inside.
- `planet_view::stars`: the sky is black with the original's starfield, 1000 fixed points from seed 123456789 in 8
  shades of white, grey and blue [ours: the shades], 16 layers scrolling at 1/8 to 1/2 of the globe's spin, the way its surface moves (a whole map's
  turn is one screen [ours: the original's scale is not traced]). A mesh of squares one screen pixel across (`stars::half_side`, physical pixels: as the original's, so sparser on
  a bigger screen), a child of the game camera, on `STARS_LAYER` (5),
  which only the planet view's camera sees.
- `planet_view::footprints`: every footprint cell of a building or a laid-out plan, in its owner's colour at alpha
  0.3 [guess: a light tint under the white icons], one mesh over the globe (`footprints::triangles`: placed through the same projection and morph, 1 in front of
  the globe, on `GLOBE_LAYER`; a cell, a disc slice or an outline segment with a point past the rim left out); in the same mesh, each of the player's finished drum
  towers with someone inside gets a filled disc of its tribe's colour at alpha 48/255
  (`footprints::tower_discs`), its radius the first occupant's detection radius (`Balance::detection`,
  `<TYPE>_DT_RADIUS`: brave 4, warrior 7, preacher 5, spy 5, firewarrior 8, shaman 3 cells) raised by the ground
  height `h` (0..1024) under the tower's centre, `R + floor(h R / 2048)`, at most 1.5 R (`footprints::coverage_radius`,
  rev/ui.md "Tower coverage radius"), plus a solid outline, 0.2 cells wide [ours: the original's a
  line], at the first occupant's attack reach when that is a preacher (2.5 cells) or a firewarrior (15: 11, + 4
  from a tower) (`footprints::attack_reach`, rev/ui.md "What the globe shows"). An empty tower has no disc.
  Another tribe's finished drum tower (not on the player's side), manned or not, gets the same disc, no outline, in its own
  colour at 2 cells (`ENEMY_TOWER_RADIUS`) once the player has explored its cell; an ally's none.
  The plan being placed (Build tab or camp fire) follows the pointer on the globe (`blueprint::ground_under_mouse`
  reads the globe's cell under it, `globe_mesh::cell_under`, once open) and is placed there by a left click as on
  the ground: its cells (`blueprint::plan_cells`, the ground mark's rules) in the player's colour, light grey
  blinking 4 turns in 8 where it cannot go [guess: the grey and the rhythm not measured]
  (`footprints::plan_colours`). The spell under the pointer on the panel, else the armed one, has its range
  (`GameMap::cast_range`) outlined round the player's shaman, white [guess: the colour not given], its opacity
  pulsing 64-192 of 255 once a second on the UI clock [guess: the rhythm] (`footprints::pulse_colour`).
- Nothing is hovered on the globe (`hover::detect`), and the `--no-original` building stand-ins' name labels are
  hidden there (`buildings::place_labels`): both would point into the 3D world, which is not drawn.
- The transition (`Globe::phase`, UI time): opening, the camera rises over 0.75 s, the yaw easing to 0, to look
  straight down (the top of `PITCH_RANGE`, the original's globe preset being 90 degrees) from where the ground at
  the focus shows 21 pixels a cell on 480 lines (`camera::globe_view`, from the field of view) [ours: so the 3D
  view hands over to the morph's flat end at the same size]; then the morph to the sphere over 0.2 s (6 frames at
  30 [guess]). Closing, the morph back over 0.2 s (0.375 s, N/2, after a right click's turn), then the camera
  back to the saved view over 0.75 s. The 3D world is drawn only while the camera moves, the globe only from the
  morph on. Music is paused and sounds fade out while it runs (`audio::hush`, `Globe::in_transition`); Shift or
  Ctrl + Enter switches at once, with no transition. The flat end is centred on the disc's centre, right of the
  panel, as the original's, while the ground view's focus is the window's centre: the picture moves sideways by
  half the panel's width during the morph.
- The arrows turn the globe about 15 cells a second (`globe::KEY_TURN`), four times while Shift is held
  (`globe::key_dir`), Up north; a left drag spins it (`camera::globe_input`).
- Not yet (docs/todo/ui.md): effects (type 2's shrinking ring, three effects' own sprites, type 0x1B's squares), a
  disguised spy's colour.

The original (rev/ui.md "Minimap and planet view"): Enter or a right click on the minimap opens a full-screen globe, radius 0.4 x screen height, an 80-cell
hemisphere by inverse stereographic projection, always north-up, smooth, lit from the upper right, over a fixed
starfield. Nothing is drawn as its 3D model: every thing is a dedicated mark, person shapes by type, building icons by kind and tower garrison
(sprites.md, hfx 115-150), translucent footprints, boats and balloons by tribe, trees as triangles, fight swords; the
player's towers as translucent discs (alpha about 0.16) at their detection radius; enemy units hidden on unexplored
cells and inside enemy spy towers' discs. A drag spins it with no friction, a click stops it, a right click on the
sphere jumps in there; the minimap is not clickable while it is open. The transition takes about 0.75 s (camera to
the top view and yaw to 0, then a 6-frame flat-to-sphere morph); Shift or Ctrl + Enter switches at once. The
tutorial opens in it ("Tutorial" below).

## Loading screen (`boot/`)
`AppState::Loading` is where the client starts, and where it goes when a game or sandbox starts: a title, a bar and
the current step (`boot::screen::screen_text`), on the menu's backdrop with the game camera off. At launch the boot
jobs run (`boot::BootJob`: today the unit sprites, read and upscaled on a worker thread, uploaded on the main thread;
"Unit sprites 7/15"), then the models Bevy loads in the background are waited for (`boot::TrackedAssets`: "Models
1/2"; a failed one counts as done). Starting a game draws "Preparing the map" for `boot::SHOW_FRAMES` frames, then
builds the map (`menu::begin_game` on `boot::BeginGame`), then plays. The end of a loading pass sends `boot::Loaded`
and enters a `ready` span: captures (`dev`) and `tools/trace_top.py` count from there.

## Main menu (`menu/`)
The original's menus (the page tree, options, the in-level pause menu, keyboard/mouse rules, and their look) are
in rev/menus.md "Front-end menus". Ours keeps its page tree, trimmed to what we have (no multiplayer, demo or
trailer), and its input rules; the main menu's Credits page is ours (`pages::CREDITS`: our credits and the CC0
assets' authors and licences, assets/CREDITS.md in full; a list page in the original look, its lines wrapped to
the box, which grows down towards Back to show them all; `MENU=credits` for a shot); the look is our own. One navigation, pure (`menu::pages`: what each
page lists; `menu::nav`: focus, hover, what an input does), read by the look that draws it (`menu::bevy_view`).
**The original look** (`menu/original_view.rs`, composed by `menu/original_draw.rs` from `pop3_format::fenew`):
with an install the menus are drawn as the original's (rev/menus.md "Original look (rendering, specific to the
original)", "Files and widget placement"): one 640x480 picture a frame, scaled to the largest 4:3 the window holds,
black around it (over a paused game: the game dimmed around and under it). Back to front: background set 0, the
list box (whole-tile 9-slice through the blend table), every glyph's shadow through the fade table pushed away from
the light by 1/32 of the distance (the pointer while it is on the frame, else the selected entry's centre; the
original: the pointer in mouse mode only), the logo's shadow, the cursor glow (8 frames, 100 ms, under the pointer;
the original hides it in keyboard mode), the texts, the logo and its mark (centred, its centre at y 60),
then in the main menus (not over a paused game, which keeps the game's arrow) the front end's own pointer
(`fepointe.spr`, hotspot at its top-left) in place of ours while our cursor is captured. A volume takes two rows:
its name, then a slider (`feslider.spr`: the 308x19 track centred, through the blend table, opaque over a paused
game [ours: the original's in-game slider set is not loaded]; the 23x22 knob at `(308 - 23) × value` along it,
the highlighted knob when its entry is lit). The left button held on a track sets the volume where the pointer is
(the knob centred on it, `original_draw::percent_at`); the arrows still step it by 10 %.
Fonts by state: the highlighted entry in the highlighted font, the active tab, locked or inert entries in the label
font, titles in the title font, the rest idle; big (33) fonts for rows, small (20) for list rows. Placement: rows
centred on x 320 from top 139 every 30; the tabs at 420 (Game centred on 170, Sound on 320, the original's own
places); Back at 454; a Yes/No page's title at 160, its answers below; a list page (levels, saves) its title at
130 and a 30x12-tile box at (80, 160) with 9 rows of 20 px, scrolled to keep the focus in view [ours: the original's
New Game is the star map]. Invisible boxes over the drawn entries feed the same input as our look; no click sound.
Ours draws instead: with `--no-original`, when the files do not load (a warning), for the languages without a
decoded font (9-11, `fenew::code_page`), and on the save name and shortcuts pages [ours]. Over a paused game, no
logo, and the texts fade in once each time the pause menu opens (`original_draw::fade_in`: a sine's first quarter,
full after 0.512 s, then held; idle entries at two thirds of it, titles a third, the rest all of it; rev/menus.md
"Front-end menus" [exe]). Idle texts there take the label font [ours: the original draws its pause menus with the
game's own font banks, which one not traced].
With `--no-original` (not when an install is merely not found) the main menu opens under a notice [ours]
(`Page::Notice`, `pages::NOTICE`): own the original, a link to buy it (`pages::SHOP_URL`, opened in the browser by
`open_url`), who owns Populous. Continue, selected at first, or Esc closes it; it is back at the next launch. Not shown
headless nor with `--skip-notice`; `MENU=notice` for a shot.
Our look [ours], from the artwork repository's menu prototype (`concept/ui/menu/prototype`): behind the main menu a
painted scene (`menu/scene.rs`), a god's hand over a valley, in six layers (sky, light, valley, hand, ledge, tree;
`assets/menu/`) mixed in one pass by `scene.wesl`, in sRGB as the mock-up was. `menu/scene_motion.rs` places them
(pure, tested; in pixels of the 1730 x 909 mock-up): they slide against the pointer, nearer ones more, each scaled
just enough never to show an edge; clouds, river and waterfall flow as two copies half a cycle apart, the water
under a fixed mask; the hand floats and dips when a page opens; the tree sways; lightning strikes about 8 times a
minute; five rays breathe. Over it 45 motes and 6 falling leaves, as UI nodes (`menu/air.rs`).
The interface (`menu/bevy_view.rs`) is in the same pixels, scaled so that the mock-up fits the window (0.65 at
least). The title and the entries are on the left: Continue (only with a save this version can load: the newest one, its level
and time as its hint, `Context::last_save`; not in the original look, whose menu has no such entry), New game, Tutorial, Load game and Sandbox as tall cards with an icon and a hint,
the others as short ones under a rule, all a little lower when the eight of them are there. The highlighted card fills with orange, moves 6 pixels right and glows, its
glow breathing. The other pages are a panel at the same place, their entries thinner when there are many
(`line_height`), a setting's value at the right end of its card, the options' tabs side by side, the levels in a
grid, the locked ones faint; the shortcuts fill the window. Keys at the bottom left, the version line at the bottom
right (`original_draw::VERSION`: the version, AGPL-3.0 and that we are not affiliated with Bullfrog or EA; the
original look draws it bottom left, where the original's version string sits). The pause menu is the same panel in
the middle of the dimmed game. The title and entries slide in one by one when the menu first opens, a page's panel
quickly (`menu/slide.rs`); a still shot (`just shot`) skips this.
Shown before the game over the first map: New game (with original files: the level page, the campaign's levels 1-25
and 28-30, `levlNNNN.dat` with NNNN = 2000 + N, 5 a row, each under its name from the player's language file (`LevelEntry::title`), those not reached locked and dimmed, opened on the first
reached and not won, savegame.md "Campaign progress"; Left/Right move along a row too), Tutorial (only when the install has `levl2079`, the one tutorial: starts it), Load game,
Sandbox > Walk, Units, Buildings, Worship, Spells, Vehicles, Bridge, Whirlwind (the ground of every sandbox shows a grid along the cell borders, `world::ShowGrid`,
`terrain_texture::draw_grid`; levels do not) (`GameMap::sandbox_walk`: small flat island, gentle ramp east, steep hill north, lake west, mesa ringed by cliffs south-east, each a few cells past the spawn; `GameMap::sandbox_worship`: a pyramid of knowledge south of the site, door
facing the shaman, and north one totem of each look with 8 braves, worship.md; `GameMap::sandbox_spells`: every spell
unlimited, Teleport too, not Bloodlust (`SpellBook::unlimited`: it would hide Ghost Army's tile), plus Armageddon
for the player (casting it ends the game, so the sandbox too, once the match is settled), on
islands a few cells of sea apart: the player's in the middle with 3 of each follower kind of the player south and of
tribe 1 north, kind by kind 5 cells apart, a red
village east with people in its huts, a hill north with a few people of tribe 2, an empty islet south-west within
Land Bridge's own cast range of the home shore (`SPELL_ISLANDS`: at (-20, 16), ~6.6 cells of sea under the ~8.5-cell
range at that island height; test `sandbox_spells_land_bridge_reaches_the_south_west_islet`). `SpellBook::unlimited`
leaves Armageddon out as well: its instant resolution sets `GameMap::outcome`, a one-shot latch that rejects every
further `Command`, so it is given to the player alone (and `dev::armageddon_demo` grants itself its shot); an
all-`Unlimited` book keeps the mana bar full, nothing charging;
`GameMap::sandbox_vehicles`: a boat hut and an airship hut on the south coast with 8 braves and wood to crew them,
boats on the water by the shore (one manned), one adrift at sea, a balloon by the site for the shaman, hills to fly
over (a tall one west, a lower one east, a mound on the south island), and an empty boat of tribe 1 by an island
south across a strait, vehicles.md; `GameMap::sandbox_bridge`: two large islands a realistic stretch of open sea
apart, the player's shaman alone near the home shore, a target cell at the far shore within Land Bridge's cast
range but with margin, for `BRIDGE=`/`BRIDGE_TICKS` screenshots and videos; `GameMap::sandbox_whirlwind`: an island
with a grove, a red village, braves of two tribes, a wood pile and a red boat at sea, a whirlwind of tribe 2 already
cast on each of them at the start, once: restart it to watch again), Options, Quit > "Quit?" Yes / No.
The level page also lists our own levels (level-format.md "Making a level") after the campaign's, with a "custom"
tag: first those of our own campaign in its order, each open once the one before is won (`levels::custom_open`), then the others by name, never locked; "won" once won (`levels::CustomWon`, kept in the settings by folder name; `Progress` and the
original's save are never touched). With an install its first entry is a filter, All / Original / Custom
(`levels::LevelFilter`, kept in the settings), turned by Enter, a click or Left/Right. Without one New game opens the
page too: our levels, then "Random island", the generated map. The selected level's briefing shows under the list. Any
level started from the page and won leads back to it, the last of a campaign to the credits ("Credits roll").
Options: two tabs, Sound (Master, Music, Fx volumes, Mute all; a note when there is no audio device) and Game (Game
speed, Dev mode, Language: language.md, Autosave: savegame.md, Health bars: over the player's damaged people, units.md, Tooltips: the world's and the panel's, `tooltip::TooltipsOff`, Shortcuts > the keys and mouse of the keymap in use, shortcuts.md); the active tab is a label, the
other switches in place, Back leaves both; settings apply at once and are kept on leaving (`user_settings`).
Every level file of the install (`world::sort_levels`: level-number order, any file name case), campaign or not,
is reachable from the command line and, in dev mode only, with PgUp/PgDn in the game (`keymap.rs`: no binding with
dev mode off). A campaign level won (the end dialog's Victory) opens the next one, and dismissing the dialog goes
to the level page instead of the main menu; `MENU=levels` opens the level page for shots.
Input, as the original's: Up/Down (W/S) move the keyboard focus over the entries that take it (not a locked level,
an unloadable save or the active tab), wrapping; Enter/Space pick; Left/Right (A/D) step a value back/on (volume
10 %, game speed, a toggle flips; on the level page, the focus along the row); Esc goes back a page (Backspace too,
below the root). One selection for mouse and keys, always lit [ours: the original keeps a mouse mode apart from
the keyboard focus, rev/menus.md "Input"]: the mouse moved over an entry selects it (an entry that takes no focus
stays as it is), Up/Down move the selection on from there while the mouse stays still, Enter picks the selection as
a left click picks the entry under the pointer, a right click steps it back. It holds on every page, the Yes/No
questions and Back included. "The mouse moved" is any move of the pointer the menu shows, whoever moves it: the
system pointer while the mouse is free (pause menu, a lock not granted yet) and our captured cursor
(`VirtualCursor`, main menus) alike; with either, the entry under the pointer is the lit one within a frame of
the move. Each page remembers its selection between visits, except the Yes/No ones: they always open on Yes, on No
for deleting a save [ours; the user's choice].
Esc in the game (once an open view-presets menu is closed) pauses: the mouse is released (`VirtualCursor::request`)
and the pause menu shows over the frozen, dimmed game: Resume (or Esc), Restart > "Restart this game?" (not on a
loaded save: a new game or sandbox built afresh), Save game, Load game (not in the tutorial: the original's short
menu), Options, Main menu > "Leave this game?" Yes / No. `MENU=options|shortcuts|save|load|name` opens those pages
paused, for shots.
Resuming or starting a game captures the mouse again.
`AppState::Loading | Menu | Playing | Paused`: gameplay systems (input, simulation, HUD actions) are in the `Gameplay` set and only run
while playing. Behind the menu the game camera is off (no terrain, units or HUD drawn); the menu and the cursor
are on an overlay camera (`OverlayCamera`, order 1) that clears the window in the menu and draws over the game otherwise. `POP3_START=menu|game|sandbox-walk|sandbox-units|sandbox-buildings|sandbox-worship|sandbox-spells|sandbox-vehicles|sandbox-bridge|sandbox-whirlwind` picks the start; screenshots start in the game by default.


## Movies (`movie/`)
The original plays its movies (`Fmv/*.tgq` in the install) at New Game (the intro, per language, then the star map;
not on the first run's tutorial prompt), after a lost level (`pop3mask`), after level 24 (`outro`) and from Coming
Soon (`trailer`) (rev/menus.md "Front-end menus", rev/levels.md "Campaign progress and the tutorial flag"); the menu
music stops while one plays.
Ours plays the intro only, with an install only (no movie with `--no-original`): New Game opens the level page and
the intro plays over it (`Outcome::Intro`, `movie::PlayMovie`), as the original places it (rev/menus.md "Intro
movie", picture placement): 640x352 (each frame pixel twice as wide as tall) centred in a 640x480 screen, that
screen scaled to the largest 4:3 the window holds, black around (`movie::movie_size`); any key or click skips it, the menu ignores input meanwhile
(`movie::no_movie`), the menu music stops and starts again after. Its sound plays at the Music channel's volume
[ours]: the original has no volume setting for movies (its music volume argument is unread, rev/menus.md "Intro
movie").
Decoding [ours]: `ffmpeg`/`ffprobe` on `PATH`, as child processes (`movie::decode`): RGBA frames streamed, the
sound decoded whole first (the picture starts with it, or alone after 2 s). Without them the movie is skipped with
a warning. No decoder of our own yet.
The files, as `ffprobe` reports them (French release): EA TGQ video (`tqi`), 320x352 at 25 fps, with EA ADPCM
sound, stereo 22 050 Hz; a file's soundtracks are its audio packets in turn (four per video frame in `p3intro1`
and `p3intro2`). The intro by language is the original's table (rev/menus.md "Intro movie", `movie::intro_file`),
in the player's language,
falling back to `p3intro1`'s first soundtrack when the file is missing.
`MOVIE=intro` plays it over the main menu at start (with `POP3_START=menu`, for shots).

## Credits roll (`credits_roll.rs`)
Winning the level a campaign ends with leads from the end dialog to the credits, not to the level page: the original's
level 25 (rev/levels.md "Campaign progress and the tutorial flag"), or the last level `assets/levels/campaign.txt` lists, once all
of them are won (`ends_campaign`). Every such win rolls them again. The look is ours: `pages::CREDITS`, what and who on
two lines, rises over the main menu at 9% of the window's height a second, the menu music playing on; any key or
click ends it, the menu ignores input meanwhile (`no_roll`). `CREDITS_AT=<secs>` opens it that far in (with
`POP3_START=menu`, for shots).

## Tutorial
The main menu's Tutorial starts `levl2079`, the original's only tutorial, when the install has it (rev/levels.md
"The tutorial level"); `TUTORIAL_AT=blast` starts it at its Blast lesson. A tutorial win changes no campaign progress
and goes back to the main menu [ours: the original's screen after it is not traced]. Its pause menu is the short one
(no Save/Load game). New game asks first whether to play the tutorial (`Page::ConfirmTutorial`, our own wording,
`MENU=tutorial` for a shot; Yes plays it, No goes on to the campaign) until the tutorial was started once, from
there or the main menu: then `tutorial_offered` is kept in the settings (`levels::TutorialOffered`), as the
original keeps the same bit in its options (rev/levels.md "The tutorial level", rev/menus.md "Front-end menus").
No goes on as New game otherwise would (the intro movie, then the level page).
Its rules (rev/levels.md "Campaign progress and the tutorial flag", the 23 readers; `game_core::tutorial`,
`GameMap::tutorial_rules` at load, `GameMap::hold_tutorial_mana` each tick): the player's (blue's) people spawn
with doubled life (`Health::doubled`, at load and every spawn: the original rolls a new brave's life again on
twice its `LIFE_`, rev/people.md "Starting and maximum life"; ours doubles the first roll, the same range), blue cannot light a camp fire, the original's
guard post (its tile left empty, `hud::build::player_tiles`; `GameMap::place_campfire` refuses it), red's mana is held at 1 000 000, no stranded damage, preachers look for targets every turn,
the preachee timer starts full and every conversion roll succeeds (sermon.md), Blast's blast is the short lethal one
(spells.md "Blast"); Shift +/- (game speed: pause still works) and F8/F9 (quick load/save) do nothing
(`game_speed::speed_keys`, `savegame::quick_keys`), S (the status screen, below) does nothing, and Space does not skip
a flyby while a message box is open (`flyby::space_skips`). Not yet ([todo](../todo/menu.md) "Tutorial"): the tab buttons, the side-panel flags; the wildman respawn and a computer convert's
walk home have nothing to switch off in ours. It opens in the planet view (the globe, "Planet view"
above), yaw 0, on the start focus, when started or restarted, not when loaded from a save (`camera::frame_new_map`,
`camera::opens_in_world_view`), as the original, which switches to it instantly.

Its script (`cpscr057`, red's) drives the lessons through the `BLUE` queries (ai-scripts.md): the hut lesson waits for
`COUNT_BLUE_SHAPES` (a plan placed -> message 34; blue's plans whose building does not exist yet [exe]), `COUNT_BLUE_WITH_BUILD_COMMAND` (nobody ordered to build -> message 35 and
auto-build on), `COUNT_BLUE_IN_HOUSES` (more than 4 housed -> message 119); after the plan, 2 huts -> message 40,
fewer than 3 counting unfinished -> 36, more than 2 built -> 37. Its second step waits for the player to leave the
planet view (`IS_PLAYER_IN_WORLD_VIEW`, read from `GameMap::world_view`, which `Command::SetWorldView` sets whenever
the globe is shown or left). These queries were once no-ops (the `ai_script.rs` catch-all), which
stalled the hut lesson after the plan; test `count_blue_shapes_counts_blues_plans_not_built_yet`.
Praying with the shaman at the first stone head, woken by the totem next to it, teleports her (its trigger's
model-88 target, `Reward::Teleport`, worship.md "Gifts"): `GameMap::teleport_shaman` takes the tribe's shaman out of
any vehicle and puts her there at once, with no cast jump an order could cancel (test
`a_teleport_gift_is_not_undone_by_an_order_given_right_after`), as the original moves the effect owner's shaman and
pulls her out of a vehicle first (worship.md "Gifts").

## Status screen (`status_screen.rs`)
The original's level status screen (rev/ui.md "Player input: the keymap and HUD clicks"): `S` toggles it during play,
pausing outside multiplayer, the HUD overlays not drawn while it is open, the next key press closing it; after a win
or a loss Space opens it, and only Space closes it then; blocked in the tutorial (rev/levels.md "Campaign progress
and the tutorial flag"). Ours: `Shortcut::Status` (S with dev mode off, Shift+S in dev mode, where S is the camera)
opens it while playing and not over (`map.outcome` unset) and not in the tutorial; it pauses the game
(`GameSpeed::paused`, put back as it was on closing) and any key press closes it. It shows our own contents [ours:
the original's are not traced]: the time played and the player's own tribe's people, built buildings, mana, kills (`GameMap::kills`), fights won (`melee_wins`) and buildings its fires burnt down (`fires_put_out`)
(`status_screen::status_rows`, `visible_rows`): nothing about the other tribes while the game goes on. `STATUS=1` opens it for `just shot`. At the end of a level Space opens
the end dialog instead, which shows every tribe (outcome.md). Not yet: hiding the panel and HUD overlays under it
(ours dims them).

## Game speed (`game_speed.rs`)
P pauses the simulation only: the camera, hovering, selecting and the HUD keep working, units and their
animations stand still (the drawn moment `SimNow` stops, the glide between ticks holds). Shift + `+` / `-` (or the
numpad's) step the speed through x1 to x5 one at a time and resume, as the original, not in the tutorial (x1, x2, x4,
x8 in dev mode, `game_speed::speeds`); the pause menu's Game speed entry cycles it; `GAME_SPEED=0..8` sets the
start. A label at the top of the view says "Paused" or "Speed xN" when not x1. The original also steps x33 in its
cheat mode, and in a networked game only in cheat mode (rev/ui.md "Pause, game speed and cheat-mode keys").
The clock (`SimClock::steps_due`) runs whole tick times (1/12 s), each running the speed's number of ticks, at
most 4 tick times a frame (a slow frame drops the rest rather than catching up); units glide from where they were
before the frame's ticks. Everything in the world (flames, smoke, dust, nods, shakes) follows simulation time and
stops too; UI and mouse feedback (blinking, tooltips, a hovered tree's sway, the cursor) keep real time
(architecture.md "Client: world visuals").

## Selection and orders
Left click on a vault of knowledge with the shaman selected sends her to pray at it (worship.md). Left click a unit to select it (Ctrl adds/removes), left drag for a whitish box selection (ours: a box under 64 px that catches nobody is taken as the click it wobbled from - the cursor follows sped-up raw mouse motion and quick clicks drift - and a larger one catching nobody changes nothing), right click to deselect (Shift + right click puts out the player's camp fire under the cursor, or cancels the player's plan not flat yet);
the shaman is selected like any unit on the map, clicking her panel preview selects her alone. Left click on the ground sends the selection there (on a tree: braves cut it; on a wood pile: braves with empty hands take a piece, units.md "Wood"; on one of the player's buildings still to build: braves work on it, buildings.md "Construction"; on a totem: the units that may pray there go and pray, worship.md), X stop (with Ctrl held, these orders are chained after
the units' current ones, see units.md "Chained orders"), Space
looks at the shaman. Selected units show a health bar; the cursor shows the count when more than one (see units.md).

## Hover halo (`hover.rs`)
The thing under the mouse is highlighted (`Hovered`, picked each frame: a unit first, then a wood pile,
a tree, a totem, a building; a totem when the ground under the cursor is within `TOTEM_MARGIN` of its centre; a
building anywhere in the box its model covers on screen, footprint up to its model's height, the nearest when several
overlap (`building_on_screen`): with the low camera the ground under a tower's top lies behind it; a plan by the
ground under the cursor). A left click on a building uses the hovered one the same way (`building_click`). What can be hovered is a `Hoverable { health }` component put on the views when they are
spawned, not a rule in the picking: every living unit not already selected (`health`: the player's own also show their health bar),
wood pieces, trees, totems and every building, any tribe or neutral (the player's plans are hovered too, for their tooltip,
but not highlighted). The reincarnation site gets
none. Not over the panel, nor while a blueprint is out. While a spell is aimed the highlight shows what it would
land on, and the spell is cast on a hovered building or totem's centre, like a click (`hovered_site`).
- What is highlighted (`stands_out`) [exe] (rev/camera.md "The hovered object", "The hovered person"): the player's own
  people and buildings, what is neutral (trees, wood, totems), any vehicle and any tribe's spy always; another tribe's
  people and buildings only with people selected or a spell aimed (`hover::Pointing`); wildmen never. Not done: an alerted enemy
  building always is, and the angel of death ([backlog](../todo/units.md)).
- 3D models (trees, buildings, totems, vehicles): covered 35 % by a flat grey 200 (`FLAT_COVER`), by a mesh tag the
  object shader reads (`object_light::FLAT`). The grey is the original's, which covers the model whole [exe]; seeing through it is ours. Smoke puffs are left out (`NoOutline`).
- Sprites (units, wood pieces): four corner brackets round the frame as drawn on screen (`hover_brackets.rs`) [exe]:
  6 px of a 480-line screen along each side, two boxes 1 px apart, in tint 2's cream, their opacity pulsing from 15/16 down
  to 9/16 and back over 12 frames, at 12 a second [guess: the original's draw rate is not measured].
- Dev: `HOVER=unit:3` (a unit's id, or `building` and an id; or `wood`, `tree`, `totem` and an index in its `GameMap`
  list) forces it for a shot.
The hovered unit also shows its health bar (units.md). A building rested on for `HOVER_SECS` shows its tooltip
(buildings.md "Tooltip"). Every tooltip, done and planned, is in [tooltips.md](tooltips.md).

## World editor (`editor.rs`)
Tab toggles edit mode. Brushes follow the mouse (`grounded::pick_ground`, the same curved-surface ray pick
`blueprint.rs` uses for buildings/campfires), falling back to the camera focus when the cursor is off the
terrain or over the panel, so a keyboard-only brush still works: R raise, F lower, T flatten, Y smooth, M mark
+ B land bridge from mark. A gold ring on the ground shows the brush's footprint (size `EditorState.brush_radius`,
default 4); `[`/`]` shrink/grow it (1..=12), and the info line also shows the current radius. Each key is a `Brush`
applied to the `Heightmap` directly, at that radius, not a spell:
- R/F alone make a hill or a hollow, 64 up and 120 down at its middle; with Shift they level (`Heightmap::level_step`, the ALACN
  tool's raise and lower, "Reference" below): while the ground is uneven only what is under its highest point rises, up to it (or
  goes down to its lowest), then all of it moves.
- Y (`Heightmap::smooth`): each height point moves by at most 32 towards the mean of itself and its 8 neighbours; points at 7 or
  under count as sea, neither moved nor counted.
- B: the bridge is twice the brush's radius wide (`Heightmap::wide_bridge`), at height 32 at least.

Ctrl+S saves the level (`editor_save.rs`, `game_core::level_edit::edited`): the file it was played from, with the ground's heights
and the living trees as they stand now (so what play did to them too), everything else as the file had it. Things stay packed
from slot 0 and the triggers' targets follow them. Never over the file played: one of our levels goes to
`<data dir>/open-populous/levels/<folder>-edited/` with its texts and scripts (`POP3_EDITED_DIR` instead of
`<data dir>/open-populous`), is listed after ours as "(edited)" from the next start and saves in place from there; an original's
goes, with its `.hdr` and `.ver`, to `original-levels/` beside it, which nothing lists (`--no-original` must not read it): copy
it into a levels folder to play it. A generated map or a sandbox has no file and is not saved. The info line tells where it went.

Object placement: O toggles planting a tree under the mouse (left click plants one via `Command::PlaceTree` -
`GameMap::place_tree`, which skips a cell already holding a living tree; right click or Esc cancels). Scoped to
trees for v1, since `GameMap::trees` is the only registry-backed scenery kind with no owner to decide; a second
kind (e.g. camp fires, already a `Command`) is a follow-up, not built here. `EDITOR_BRUSH=x,z:radius` (dev var,
mirroring `BLUEPRINT`) pins the ring for a headless `just shot`.

### Reference: the ALACN world editor (PopRe), tools worth copying
Behaviour of the community editor (no licence, behaviour only, not checked against the game):
- **Brush**: a square of `size + 1` vertices per side, centred on the picked cell. Size 0-128 on the mouse wheel,
  speed 0-8. The height step is the elapsed time divided by a per-speed divisor (30000 down to 1000), so it is
  frame-rate independent.
- **Raise** (left button): when the area is uneven, only the vertices below its highest point rise, up to it.
  Once flat, everything rises, capped at 1792 (the files never exceed 1024). **Lower** (right button) mirrors it
  down to 0. A modifier skips the levelling step.
- **Flatten**: every vertex moves by at most one step towards the height under the cursor.
- **Smooth**: every vertex moves by at most one step towards the mean of itself and its 8 neighbours, counting
  only neighbours above height 7, so sea and shore don't drag coasts under.
- **Objects**: pick along the mouse ray, drag snaps to cells, the wheel rotates (buildings by quarter turns,
  scenery by eighths), Del deletes, N duplicates. Land bridges have a second handle for their target. Triggers
  link up to 10 things by clicking.
- **Markers**: 256 slots, Ctrl+click puts the first free one (free = at cell 0,0), drag moves, Del frees.
- **View**: 60 x 60 cells around the camera, curved by `-0.01 * d^2` (cells, only when the camera is low).
  Heights are drawn exaggerated (1024 = 5 cells).
- **Header dialogs**: name, players 1-4, AI script per tribe, allies matrix, flags (fog, god mode, no guest spells,
  no reincarnation time), spell / building / vehicle availability, spells not charging, object bank (with a tree
  preview), landscape type 0-35.

## Window
Windowed 1280x720 for dev, F11 toggles borderless fullscreen, `FULLSCREEN=1` starts fullscreen.
`HEADLESS=1 SCREENSHOT=out.png [AERIAL=1]` renders offscreen and exits (UI text not captured yet).


Cursor confinement debugging: `POP3_CURSOR_DEBUG=1 just run` logs the display backend, focus,
enter/leave and edge contact. On COSMIC, pushing the system cursor against the screen edge made the
compositor take focus (auto-hide panel), which drops any pointer constraint. Hence the in-game cursor
(`virtual_cursor.rs`): the system cursor is locked and hidden, ours moves from raw motion and stops at
the window border, is re-sent as `CursorMoved` (picking) and written to `Window::set_cursor_position` (bevy_ui
`Interaction` reads it; on Wayland it is also the unlock position hint). Esc releases it (Esc again recaptures); the window gaining focus always recaptures;
`POP3_CURSOR_SPEED` scales it (default 1.5; raw motion is unaccelerated).
Pointer image: original arrow (`POINT0-0.DAT` sprite 14, see sprites.md, drawn x2, click point at its tip)
when original files are allowed, else a generated black-and-white arrow. `CursorLook` picks it each frame: while
a spell is aimed, its gold icon (`spell_sprite`, sprites 39-57, sprites.md; while a blueprint is out, the arrow with its building's teal icon at the
same scale on its right, `building_sprite`, 58-65, grey when it cannot stand there), click
point at the centre, or a generated gold ring; grayed and see-through (`dimmed`) where the spell cannot apply. Over one of the player's camp fires with people selected,
the arrow carries the camp fire's icon (sprite 66, or our own drawing) [ours]: a click sends them round it (`hover_cursor.rs`).

View presets: F2 opens a menu (`hud/view_menu.rs`) of camera/terrain presets applied live (distance, tilt,
relief, curvature; the terrain is rebuilt); the chosen values are logged. Esc closes it when open (and is
consumed), otherwise Esc releases/captures the mouse. View tuning (dev, read at start): `POP3_RELIEF` (relief vs the original height ratio, 1024 = 4 cells, default 1; F2 preset x2 dramatic), `POP3_CURVATURE`
(planet bend, default the original's 0.011), `POP3_VIEW_DISTANCE` (cells, default 25.4), `POP3_VIEW_PITCH` (degrees,
default 20.4). The previous defaults (tilt 6, distance 14; relief x1.33, curvature 0.012, distance 20, tilt 3) are menu
presets. Units are drawn 1.5 times their sprites' size (`object_scale::UNITS_SCALE`, `POP3_SCALE_UNITS`).
Under the presets, "Tuning" rows step values live with - / + (0.1 a click, logged): the relief (0.5-4, the terrain
is rebuilt) and how big objects are drawn against the cells (`object_scale.rs`, `ObjectScale`, 0.25-4, 1 = the
original model size): trees, units (with their shadows), buildings, scenery (sites, totems, wood, camp fires), or
all objects at once. Each object's grounded root carries `Scaled(group)` and scales about the point it stands on,
so buildings above 1 overflow their footprint cells. Start values: `POP3_SCALE_TREES`, `_UNITS`, `_BUILDINGS`,
`_SCENERY`.
