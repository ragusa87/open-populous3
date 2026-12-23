# UI and editor backlog

Open work on the in-game UI (panel, minimap, notifications, keymap) and the world editor. Facts and traced behaviour:
[ui-and-editor.md](../specs/ui-and-editor.md), [shortcuts.md](../specs/shortcuts.md). Priority tier: 4 (see
[TODO.md](../../TODO.md)). Tick/remove an item in the commit that does it; add what you leave undone.

## Notifications
ui-and-editor.md "Notifications"; the list, falling icons, dialog and script commands are done.
- [ ] A Return Zoom message on a right-click zoom; an alert's right click jumping back to the view it was made at
  (rev/people.md).
- [ ] [spec] The shape of the tribe colour drawn on an alert's icon (ours: a bar along the bottom edge [guess]); what
  sets the 800-turn flag on a deleted alert's place, and the global "alerts off" bit.
- [ ] Dialog details (rev/ui.md "Planet view, dialog and panel details"): OK/Delete/keyboard OK shrink back into
  the icon when the dialog grew from one, Exit does not; an icon pushing the one above it (the original passes
  speed along the stack; ours clamps).
- [ ] Message dialog (rev/ui.md "Dialog layout"): wrap the text at the 3D view's width × 5/8 (view width minus
  12/32 of it), block centred in the box, top one button height below the box top. The fill repeated, as ours.
- [ ] [spec] Tower coverage and call to arms (rev/ui.md "Watchtower sentry scan and alarm"): the covered cells' shape
  (ours: a disc), which orders the call leaves alone, which buildings "react" to it, and whether a new sighting moves
  an alert still up (ours: yes).

## Panel
- [ ] Encyclopaedia leftovers (ui-and-editor.md "Encyclopaedia", rev/menus.md "Encyclopaedia" "Original look"): the
  original's fonts, frames, 4 icon buttons and scroll bar with an install; the picture of a follower (animated), a
  building, vehicle or piece of scenery (the turning model), the site's stones; the bookmark at the welcome page on a new
  level.
- [ ] [spec] Encyclopaedia: the sprites of the 21 inline pictures (`<i N>`; known: 0 wood, 5 occupants, 9-20 a 12-step
  rating, taken as rising [guess]), how far the reincarnation site's area reaches (ours: 2 cells), and where the book
  button is on the panel.
- [ ] Original panel leftovers (ui-and-editor.md "Original panel"):
  - an option to turn the tooltips off;
  - pictures across resolutions as the original (scaled by width / 640 on both axes and centred,
    rev/ui.md "Panel size and screen resolution"): done on the Build page only, the other pages stretch
    them to their box;
  - the Build page's sparkle (350) of availability 3;
  - the counts' digit font (6 x 10, sprites unidentified; ours: Bevy text);
  - the Commandee toggle as a player command (tribe flag), rev/ui.md "Planet view, dialog and panel details";
  - Armageddon on the single-player Spells page: only in slot 0 (bottom-left), where a discovered hidden spell
    goes; tiles are ordered by cost (same section; ours: a third top-row tile);
  - the tribe colour buttons' hover target for an armed action, and Shift/Alt + click alliances (multiplayer);
  - the colour buttons' tooltip with the original's tribe names: text 952 with "Player", "Dakini", "Chumara",
    "Matak" in single player (ours: "Red"...).
- [ ] [spec] Followers page: which of our actions are the original's order kinds in no row (12, 18, 20, 24; 18 not
  traced), and the fidget states counted in the Selected row (`headcount::page_row` leaves both out).
- [ ] Followers page: a vehicle row's click selecting the vehicles (ours: their crews; our selection holds people).
- [ ] The original panel's colours from the level's palette (ui-and-editor.md "Original panel"): `IconImages`
  draws the panel's sprites, UI colour entries and the mana bar's raw indices through theme 0's palette.
## Minimap and planet view
- [ ] Minimap marks leftovers (ui-and-editor.md "Panel", rev/ui.md "Minimap"): the tribes' second
  shade for buildings and palette 0xBF for wildmen (ours: a darker tribe colour, a tan), the discoveries' 1-pixel
  near-black dots, the swords as sprite 59 with an install, the shaman's smaller disc at lower detail.
- [ ] Minimap marks' 3-cell +z offset (rev/ui.md "Minimap"): the base image's rows have none, so the
  original draws every dot 3 cells toward +z of its cell (ours: no offset); copy it or keep ours as a fix.
- [ ] Minimap input as the original: the click's measured 2 x 0.83 cells per pixel scale and the pointer put back
  at the centre, repeating every frame once held 5 (ours: the point under the pointer, then a drag); the
  original's per-pixel base image (ours: one colour per cell).
- [ ] Planet view effects left (ui-and-editor.md "Planet view", rev/ui.md "What the globe shows"): type 2's
  shrinking ring (size 16 down by 2 a turn, gone after 8 turns, UI text colour; "Planet view, dialog and panel
  details"), once level effect things are read; smoke puffs (type 3) and falling sparks (type 4) as their own
  sprites, once they are game-core objects (client-side today).

## Keymap and tools
- [ ] Original keymap (shortcuts.md, dev mode off): `\` follow the follower commanded
  last; Stop and CastSelf have dev keys only.
- [ ] [spec] Stored groups (shortcuts.md "Groups and panels"): whether a person can be in two, where Alt + 1-6 looks,
  what Shift + Backspace goes back to.

## World editor
ui-and-editor.md "World editor".
- [ ] Save back to the original `.dat`/`.hdr`/`.ver` (level-format.md "Writing levels": things packed from slot 0,
  1-based trigger links, buildings on corners).
- [ ] Smooth brush and the raise/lower levelling step (ui-and-editor.md "Reference: the ALACN world editor").
- [ ] A second placeable object kind (camp fires, already a `Command`), then others.
- [ ] The editor's land bridge (`M`/`B`, `Spell::LandBridge`) still uses the spell's hardcoded radius (32), not the
  brush radius.
- [ ] [spec] Camera (`pop3-rev` docs/for-open-populous.md §16, §17): the zoom-preset index (3 reachable sub-presets
  per resolution row, which may settle `KNOTS`' 80-100 extrapolation, ai-scripts.md) and the screen origin's X/Y
  asymmetry (rev/camera.md's unresolved ~50 px `origin_x` offset); port into rev/camera.md.
- [ ] [spec] Pause, game speed and the hidden cheat console (`pop3-rev` §1): port, then decide whether "Computer
  Player off", "Fog of war" and "Autocast spell" are worth dev toggles (the console itself: skip).
- [ ] [spec] `pop3-rev` Tier E (archived-plans/pop3-rev-port.md): notification clear/dismiss-all, the UI-state debug
  bitmask, the camera zoom-stepper commands, the rest of the cheat cluster: confirm each as not implemented, or
  port the one or two that turn out real.
