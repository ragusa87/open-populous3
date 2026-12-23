# UI and editor backlog

Open work on the in-game UI (panel, minimap, notifications, keymap) and the world editor. Facts and traced behaviour:
[ui-and-editor.md](../specs/ui-and-editor.md), [shortcuts.md](../specs/shortcuts.md). Priority tier: 4 (see
[TODO.md](../../TODO.md)). Tick/remove an item in the commit that does it; add what you leave undone.

## Notifications
ui-and-editor.md "Notifications"; the list, falling icons, dialog and script commands are done.
- [ ] An alert's right click jumping back to the view it was made at (rev/people.md).
- [ ] An alert icon's tribe colour as the original's (rev/ui.md "Alerts, group numbers and tower coverage"): a bar
  inset by max(3, w/16) from the sides and the bottom, max(5, h/8) high, filled translucent plus a 1-pixel opaque
  outline in the same colour (ours: a full-width bar on the bottom edge).
- [ ] Deleted alert places as the original (same section): remember only the battle family's (battle, preaching,
  firebolt), on every removal but a timeout (the dialog's Delete and an eviction too), 800 turns after a Shift +
  right click and 200 otherwise, a full list replacing the entry with the least time left (ours: every alert with a
  place, Shift + right click and `in_sight` only, 200 turns, oldest first). The "alerts off" bit has no setter:
  nothing to do.
- [ ] An icon pushing the one above it as the original (it passes speed along the stack; ours clamps).
- [ ] Tower coverage and call to arms as the original (rev/ui.md "Alerts, group numbers and tower coverage", "Call
  to arms: who answers"): covered cells are dx² + dz² < (radius + 1)² (ours: <= radius², a cell short); the call
  takes every own person on a covered cell (the shaman too, but not the tower's warrior) and the people inside huts
  (types 1-3) standing on one, in an idle-like state or on an order other than an attack, preacher approach or
  vault one (ours: outdoors only, never the shaman, any order but fighting, preaching or praying - worshippers do
  answer in the original), with one shared attack order on the tower's door area (ours: each at the nearest enemy).
  A new sighting moving the alert matches ours, but the held unit must not renew its own 96 turns, and the alert
  ends when that unit dies or fights.

## Panel
- [ ] Encyclopaedia leftovers (ui-and-editor.md "Encyclopaedia", rev/menus.md "Encyclopaedia" "Original look"): the
  original's fonts, frames, 4 icon buttons and scroll bar with an install; the picture of a follower (animated), a
  building, vehicle or piece of scenery (the turning model), the site's stones; the bookmark at the welcome page on a new
  level.
- [ ] Encyclopaedia (rev/ui.md "Encyclopaedia: the query button, inline pictures, the site's area"): the inline
  pictures `<i N>` as the install's hfx sprites by the table there (the 12-step bar rises from N 9 to 20; ours
  draws bars and drops the rest); a reincarnation site's area as the original's 77 cells (a 9 x 9 square without
  its corners round the site's cell, cells with a building left out; ours: a 5 x 5 square, `topics::SITE_CELLS`).
  The panel has no book button: F1 and the "?" query are the only ways in, as ours.
- [ ] Original panel leftovers (ui-and-editor.md "Original panel"):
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
- [ ] Original keymap (shortcuts.md, dev mode off): Stop and CastSelf have dev keys only.
- [ ] `\` as the original (rev/ui.md "Follow (`\`)"): pressing it again restarts the follow instead of ending it;
  it ends when the followed unit stands still about 9 drawn frames, dies, or another unit is commanded or picked,
  and on a view drag or camera jump; Shift + `\` follows the player's Angel of Death nearest the view.
- [ ] Stored groups as the original (rev/ui.md "Stored groups"): a person may be in several groups (ours: one); Alt
  + 1-6 also selects the group, the camera going to its first member in the tribe's list; Shift + Backspace adds
  every person ever stored in any group to the selection (ours: the previous selection).

## World editor
ui-and-editor.md "World editor".
- [ ] Save back to the original `.dat`/`.hdr`/`.ver` (level-format.md "Writing levels": things packed from slot 0,
  1-based trigger links, buildings on corners).
- [ ] Smooth brush and the raise/lower levelling step (ui-and-editor.md "Reference: the ALACN world editor").
- [ ] A second placeable object kind (camp fires, already a `Command`), then others.
- [ ] The editor's land bridge (`M`/`B`, `Spell::LandBridge`) still uses the spell's hardcoded radius (32), not the
  brush radius.
- [ ] The 3D view's centre as the original's (rev/camera.md "Landscape projection", resolved there): the projection
  centred in the screen area right of the side panel horizontally and on the full height vertically (at 640 x 480
  the centre is 50 px right of the screen's); check where ours puts it with the panel shown. The zoom side of §16
  is todo/ai.md "Camera zoom from `VCONFIG0.DAT`" (z = 100 is the zoomed-in record exactly, no extrapolation).
- [ ] Game speed as the original's with dev mode off (rev/ui.md "Pause, game speed and cheat-mode keys"): Shift +
  `+` / `-` step x1 to x5 one at a time and do nothing in the tutorial (ours: x1, x2, x4, x8 everywhere). P is the
  same.
- [ ] Dev toggles worth taking from the original's debug menu (same section): "Computer Player off" (no computer
  tribe acts) beside our `FOG=1`; "Autocast Spell" is not traced, the rest of the menu, the Tab + F-key cheats, the
  F6 / F7 render steppers and the held-key state word are cheat-mode developer tools: not to implement. The old
  "notification clear / dismiss all" reading is the group-number display (rev/ui.md "Alerts, group numbers and
  tower coverage"), cheat-mode only in the original.
