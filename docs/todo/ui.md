# UI and editor backlog

Open work on the in-game UI (panel, minimap, notifications, keymap) and the world editor. Facts and traced behaviour:
[ui-and-editor.md](../specs/ui-and-editor.md), [shortcuts.md](../specs/shortcuts.md). Priority tier: 4 (see
[TODO.md](../../TODO.md)). Tick/remove an item in the commit that does it; add what you leave undone.

## Notifications
ui-and-editor.md "Notifications"; the list, falling icons, dialog and script commands are done.
- [ ] Game alerts: nothing in the simulation raises spell-cast, battle, worship or return-zoom messages yet
  (`game_core::message` has the kinds). Then a spell-cast alert's picture (the spell's panel icon), the battle
  variants 179/178, the tribe colour on an alert, and a Return Zoom message on a right-click zoom.
- [ ] [spec] What triggers each alert kind in the original, and the in-world alert record's enemy-spell and
  preaching triggers (pop3-rev-analysis.md "Notifications": open there).
- [ ] Dialog details, untraced or ours: the font metrics (ours: an "A" of 8 x 12 lines, a guess), the box rounded up
  to whole 16-line tiles, the info window's second edge tiles (1455, 1457, 1459, 1461: alternated or not?), the
  shrink back into the icon on OK/Delete, the button labels (ours: English words, no text number found), an icon
  pushing the one above it (the original passes speed up and down the stack; ours clamps).
- [ ] [spec] The tower alert's sound (pop3-rev-analysis.md "Watchtower sentry scan and alarm": what plays it is open),
  and the key of the "dismiss/clear all notifications" command pair ("Dismiss/clear all notifications": not found).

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
  - the Commandee toggle as a player command (tribe flag) and its icons 875-878 checked (ours: 877/878 [guess]);
  - where Armageddon goes on the single-player Spells page (ours: a third top-row tile [guess]);
  - the tribe colour buttons' hover target for an armed action, and Shift/Alt + click alliances (multiplayer);
  - the colour buttons' tooltip with the original's tribe names (ours: "Red"...).
- [ ] Followers page, rows by the original's state rule (pop3-rev-analysis.md "Followers page") instead of
  `headcount::state_of`: an order is Busy except four no-op kinds; inside a hut, wall or gate Housed; inside any
  other building Busy; a guard post's guards and the dying / drowning / wildman-only states in no row; a
  conversion-ready preacher Idle.
- [ ] Followers page vehicle rows: shown only when the original's flag is set (ours: always) — [spec] its setter is
  not found; a vehicle row's click selecting vehicles (ours: their crews; our selection holds people only).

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
- [ ] [spec] The drum tower's height bonus added to its occupant's `<TYPE>_DT_RADIUS` (pop3-rev-analysis.md
  "Watchtower sentry scan and alarm"): its value in cells; ours is 0 (`footprints::HEIGHT_BONUS`).
- [ ] [spec] Planet view: settle the reincarnation stones' mark (the player describes a tribe-coloured circle with a
  cross; pop3-rev-analysis.md "What the globe shows" reads a grey disc with two tribe-colour rings) and the balloon
  icon's colours (ui-and-editor.md "Planet view": ours a tribe-coloured envelope, a guess).
- [ ] [spec] Planet view: settle the towers' sight mark (the player describes a solid ring without fill, ours;
  pop3-rev-analysis.md "What the globe shows" reads a filled disc at about 0.16 opacity).
- [ ] [spec] Planet view globe: what the arrow keys (and the other camera keys) do while it is open; ours turn it,
  north-up ([plan](../plans/planet-globe.md)).
- [ ] [spec] Planet view globe light: pop3-rev-analysis.md "Planet view"'s `shade = clamp(16 (...), 20, 63)`, 32
  neutral, stays under 20 on the whole disc as written (the sum is 0.48..0.99, 13 at the centre): check the
  scale (or the clamp) in the original's globe light (`projection::SHADE_SCALE`).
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
