# UI and editor backlog

Open work on the in-game UI (panel, minimap, notifications, keymap) and the world editor. Facts and traced behaviour:
[ui-and-editor.md](../specs/ui-and-editor.md), [shortcuts.md](../specs/shortcuts.md). Priority tier: 4 (see
[TODO.md](../../TODO.md)). Tick/remove an item in the commit that does it; add what you leave undone.

## Notifications
ui-and-editor.md "Notifications"; the list, falling icons, dialog and script commands are done.
- [ ] Game alerts: nothing in the simulation raises spell-cast, battle, worship or return-zoom messages yet
  (`game_core::message` has the kinds). Then a spell-cast alert's picture (the spell's panel icon), the battle
  variants 179/178, the tribe colour on an alert, and a Return Zoom message on a right-click zoom.
- [ ] Alert kinds (pop3-rev-analysis.md "Alerts, group numbers and tower coverage"): spell cast (another tribe's
  attack-type spell, per-spell timeout), battle (fight start), preaching (a preacher's strike on your people),
  firebolt hit, worship (someone else prays at a head); battle kinds skip a unit near the camera look point and
  duplicates within 12 half-cells or a recently dismissed spot. Kind 7's creator is not found.
- [ ] Dialog details (pop3-rev-analysis.md "Planet view, dialog and panel details"): font 3 ("A" 10 x 19) at
  640 x 480 or more, else font 4 (6 x 10); padding 1.5 glyph widths, width with 4 pads and height with 5, rounded
  up to 16-pixel tiles; top/bottom edge tiles alternate per column, the side edges do not; OK/Delete/keyboard OK
  shrink back into the icon when the dialog grew from one, Exit does not; button texts 227 OK, 278 Save, 279
  Exit, 323 Delete; an icon pushing the one above it (the original passes speed along the stack; ours clamps).
- [ ] Tower alert (same section): an enemy standing in the player's tower coverage, recorded 96 turns, sound 0x23
  repeating every 32 turns; Space jumps to it. The "dismiss/clear all notifications" pair is really the
  group-number display: hold `,` (scan code 0x33) to show grouped units' numbers 1-6.

## Panel
- [ ] Encyclopaedia (ui-and-editor.md "Encyclopaedia", pop3-rev-analysis.md "Encyclopaedia"): nothing exists. F1,
  the book button, the panel's "?" mode; topics, markup, locks, history, picture box as the spec lists; pauses
  single-player. With `--no-original` it needs our own texts (language.md "Our texts").
- [ ] Original panel leftovers (ui-and-editor.md "Original panel"):
  - the "?" query mode (opens the Encyclopaedia at the widget's help id, 1046-1056); the button is drawn only;
  - an option to turn the tooltips off;
  - pictures across resolutions as the original (scaled by width / 640 on both axes and centred,
    pop3-rev-analysis.md "Panel size and screen resolution"): done on the Build page only, the other pages stretch
    them to their box;
  - the Build page's sparkle (350) of availability 3;
  - the counts' digit font (6 x 10, sprites unidentified; ours: Bevy text);
  - the mana bar's 1 px stripes;
  - the Commandee toggle as a player command (tribe flag): icons off 875 (876 pressed), on 877 (878 pressed),
    pop3-rev-analysis.md "Planet view, dialog and panel details";
  - Armageddon on the single-player Spells page: only in slot 0 (bottom-left), where a discovered hidden spell
    goes; tiles are ordered by cost (same section; ours: a third top-row tile);
  - the tribe colour buttons' hover target for an armed action, and Shift/Alt + click alliances (multiplayer);
  - the colour buttons' tooltip with the original's tribe names: text 952 with "Player", "Dakini", "Chumara",
    "Matak" in single player (ours: "Red"...).
- [ ] Followers page, rows by the original's state rule (pop3-rev-analysis.md "Followers page") instead of
  `headcount::state_of`: an order is Busy except four no-op kinds; inside a hut, wall or gate Housed; inside any
  other building Busy; a guard post's guards and the dying / drowning / wildman-only states in no row; a
  conversion-ready preacher Idle.
- [ ] Followers page vehicle rows: shown while the tribe owns at least one boat (balloon) at all, occupied or not
  (pop3-rev-analysis.md "Alerts, group numbers and tower coverage"; ours: always); a vehicle row's click selecting
  vehicles (ours: their crews; our selection holds people only).

## Minimap and planet view
- [ ] Minimap marks (`hud/minimap.rs`, terrain only today; placement and sizes in pop3-rev-analysis.md "Minimap and
  planet view"): persons 2 x 2 and buildings 2 x 2 in tribe colours, wildmen 1 px, the shaman a ringed disc,
  blinking crossed swords (hfx 59) at each fight, nothing for vehicles, trees or effects; a player-colour circle and
  a white north needle at the centre. Then units.md's spy note (real colour until the disguise settles).
- [ ] Minimap input and look as the original: the click's measured 2 x 0.83 cells per pixel scale and pointer put
  back (ours: the point under the pointer), its sound 0xDE, right click opens the planet view, not clickable while
  the planet view is open; the original's per-pixel base image (ours: one colour per cell); a minimap window on our
  own (`--no-original`) panel.
- [ ] Planet view leftovers over the marks (ui-and-editor.md "Planet view", pop3-rev-analysis.md "Minimap and planet
  view" "What the globe shows"): the slot-0 occupant's attack reach outlined round the player's towers' discs, and
  enemy towers' 2-cell disc once explored; another tribe's things hidden inside its spy-garrisoned towers' discs and in a vehicle
  carrying a spy; the pulsing spell range round the shaman; the plan being placed (blinking grey where it cannot go);
  effects' rings; a disguised spy's colour; the drum tower's icon by its real last garrison slot.
- [ ] Drum tower coverage radius (same section): `R + floor(h * R / 2048)` with `h` the tower's height (0..1024);
  ours adds 0 (`footprints::HEIGHT_BONUS`).
- [ ] Planet view marks (pop3-rev-analysis.md "Planet view, dialog and panel details"): the reincarnation stone is
  a
  grey 5 x 5 disc under a tribe-coloured 5 x 5 ring and 3 x 3 ring (a coloured circle with a plus: both readings
  agree); boat and balloon icons have their tribe colours baked in (ours a tribe-coloured envelope: right).
- [ ] Towers' sight mark (same section): a filled translucent disc (alpha 48/255); a solid ring only when the
  first garrison slot holds a preacher or a firewarrior (ours: a ring without fill).
- [ ] Planet view globe keys (same section): the arrows pan the north-up globe, no rotation: about 15 cells a
  second
  (four times with the fast modifier), Up north, Left west (ours turn it; [plan](../plans/planet-globe.md)).
- [ ] Planet view globe light: the scale is 64, not 16 (`shade = clamp(64 (...), 20, 63)`, 52 at the centre),
  grey = min(8 shade, 255) plus a specular above shade 44 (pop3-rev-analysis.md "Planet view, dialog and panel
  details"; `projection::SHADE_SCALE`).
- [ ] Planet view globe ([plan](../plans/planet-globe.md)): the north-up stereographic globe, spin and its stop (the stars scrolling with it), the 0.75 s transition and
  Shift/Ctrl + Enter's instant switch, the minimap not clickable while it is open.

## Keymap and tools
- [ ] Original keymap (shortcuts.md, dev mode off): F1, S (level status), groups 1-6 (Shift / Alt), camera points
  Z/X/C/V (Shift stores), `\` follow, Shift+Enter, `L` commandee; Stop and CastSelf have dev keys only. Space's
  last two meanings (level status once won or lost, camera to the pending combat alert) wait for those features.
- [ ] Debug overlay (`F4`, `debug_overlay.rs`): reported "invisible overlay across the globe", cause not found. An
  audit of `draw()` itself found nothing (every unit-to-cell conversion and `torus_delta_cells` use checks out);
  next suspects: `grounded::ground_point()`, `CurrentMap`/map-loading staleness, a `rig.focus`/`CurveParamsRes`
  mesh-to-cell scale mismatch. Fix before adding the patrol-points visualization (Units, "Order model"), which
  reuses `draw()`'s helpers.

## World editor
ui-and-editor.md "World editor".
- [ ] Save back to the original `.dat`/`.hdr`/`.ver` (level-format.md "Writing levels": things packed from slot 0,
  1-based trigger links, buildings on corners).
- [ ] Smooth brush and the raise/lower levelling step (ui-and-editor.md "Reference: the ALACN world editor").
- [ ] A second placeable object kind (camp fires, already a `Command`), then others.
- [ ] The editor's land bridge (`M`/`B`, `Spell::LandBridge`) still uses the spell's hardcoded radius (32), not the
  brush radius.
