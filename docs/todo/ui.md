# UI and editor backlog

Open work on the in-game UI (panel, minimap, notifications, keymap) and the world editor. Facts and traced behaviour:
[ui-and-editor.md](../specs/ui-and-editor.md), [shortcuts.md](../specs/shortcuts.md). Priority tier: 4 (see
[TODO.md](../../TODO.md)). Tick/remove an item in the commit that does it; add what you leave undone.

## Notifications
ui-and-editor.md "Notifications"; the list, falling icons, dialog and script commands are done.
- [ ] Game alerts: nothing in the simulation raises spell-cast, battle, worship or return-zoom messages yet
  (`game_core::message` has the kinds). Then a spell-cast alert's picture (the spell's panel icon), the battle
  variants 179/178, the tribe colour on an alert, and a Return Zoom message on a right-click zoom.
- [ ] Alert kinds (rev/ui.md "Alerts, group numbers and tower coverage"): spell cast (another tribe's
  attack-type spell, per-spell timeout), battle (fight start), preaching (a preacher's strike on your people),
  firebolt hit, worship (someone else prays at a head); battle kinds skip a unit near the camera look point and
  duplicates within 12 half-cells or a recently dismissed spot. Kind 7's creator is not found.
- [ ] Dialog details (rev/ui.md "Planet view, dialog and panel details"): OK/Delete/keyboard OK shrink back into
  the icon when the dialog grew from one, Exit does not; an icon pushing the one above it (the original passes
  speed along the stack; ours clamps).
- [ ] [spec] Message dialog (rev/ui.md "Message dialog assets and colours"): whether the fill 1462 is repeated or
  stretched over the inner tiles (ours: repeated), the text's place in the box and the wrap width.
- [ ] Tower alert (same section): an enemy standing in the player's tower coverage, recorded 96 turns, sound 0x23
  repeating every 32 turns; Space jumps to it. The "dismiss/clear all notifications" pair is really the
  group-number display: hold `,` (scan code 0x33) to show grouped units' numbers 1-6.

## Panel
- [ ] Encyclopaedia (ui-and-editor.md "Encyclopaedia", rev/menus.md "Encyclopaedia"): nothing exists. F1,
  the book button, the panel's "?" mode; topics, markup, locks, history, picture box as the spec lists; pauses
  single-player. With `--no-original` it needs our own texts (language.md "Our texts").
- [ ] Original panel leftovers (ui-and-editor.md "Original panel"):
  - the "?" query mode (opens the Encyclopaedia at the widget's help id, 1046-1056); the button is drawn only;
  - an option to turn the tooltips off;
  - pictures across resolutions as the original (scaled by width / 640 on both axes and centred,
    rev/ui.md "Panel size and screen resolution"): done on the Build page only, the other pages stretch
    them to their box;
  - the Build page's sparkle (350) of availability 3;
  - the counts' digit font (6 x 10, sprites unidentified; ours: Bevy text);
  - the Commandee toggle as a player command (tribe flag): icons off 875 (876 pressed), on 877 (878 pressed),
    rev/ui.md "Planet view, dialog and panel details";
  - Armageddon on the single-player Spells page: only in slot 0 (bottom-left), where a discovered hidden spell
    goes; tiles are ordered by cost (same section; ours: a third top-row tile);
  - the tribe colour buttons' hover target for an armed action, and Shift/Alt + click alliances (multiplayer);
  - the colour buttons' tooltip with the original's tribe names: text 952 with "Player", "Dakini", "Chumara",
    "Matak" in single player (ours: "Red"...).
- [ ] Original panel look, from the exe's draw code (rev/ui.md "Side panel: layout, spell tiles, followers row,
  tooltips", its layout table and "Box and bar fills"):
  - Commandee toggle icons inverted: off is hfx 875 (the globe in the large square, 876 while held), on 877 (the
    small square, 878 while held); ours draws 877 off / 878 on (`TOGGLE_ICONS`, a guess). Its frames: 767 off,
    785 on, 776 hovered or held;
  - tab icons: the open tab keeps the plain icon (676 / 678 / 680, the dark one); +1 (the light one) only while a
    mouse button is held on a tab, not for the open tab or on hover (ours lights the open tab's icon). Bodies
    for every tab: 740 closed, 758 open, 749 hovered or held;
  - shaman box: filled with UI colour F5 (the level palette's entry nearest (12, 12, 12)) inside its frame (inset
    2 left/top, 3 right/bottom) before the figure; F4 (nearest white) while a mouse button is held on it; the
    (125, 4, 4) entry while she fights (person state 25/29, under a game flag still unidentified);
  - shaman life bar: F5 background inside the thin frame (inset 2), F4 from the bottom up to life / max; not a
    health colour (ours: `health_color`);
  - mana bar: F5 background inside the thin frame (inset 2), 1 px vertical lines every 2 px, each filled or empty
    by the fill point, in the raw level-palette indices of the exe table at 0x5CD2A8: 0x82 filled / 0xAF empty on
    the first 200/256 of the width, 0xE7 / 0xE1 beyond; the flash draws every line in the (255, 0, 0) entry. No
    tribe colour (ours: `mana_view`'s `fill_color`, plain);
  - a discoverable spell's tile ("?", state 4) stays a disabled widget: its gold frame and the "?" 1056 both drawn
    translucent (1/3 over the parchment, the same blend as the message dialog's frame), tooltip 834 still shown
    (ours: an opaque tile).
- [ ] Followers page, rows by the original's state rule (rev/ui.md "Followers page") instead of
  `headcount::state_of`: an order is Busy except four no-op kinds; inside a hut, wall or gate Housed; inside any
  other building Busy; a guard post's guards and the dying / drowning / wildman-only states in no row; a
  conversion-ready preacher Idle.
- [ ] Followers page vehicle rows: shown while the tribe owns at least one boat (balloon) at all, occupied or not
  (rev/ui.md "Alerts, group numbers and tower coverage"; ours: always); a vehicle row's click selecting
  vehicles (ours: their crews; our selection holds people only).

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
- [ ] Original keymap (shortcuts.md, dev mode off): F1, S (level status), groups 1-6 (Shift / Alt), camera points
  Z/X/C/V (Shift stores), `\` follow, Shift+Enter, `L` commandee; Stop and CastSelf have dev keys only. Space's
  last two meanings (level status once won or lost, camera to the pending combat alert) wait for those features.

## World editor
ui-and-editor.md "World editor".
- [ ] Save back to the original `.dat`/`.hdr`/`.ver` (level-format.md "Writing levels": things packed from slot 0,
  1-based trigger links, buildings on corners).
- [ ] Smooth brush and the raise/lower levelling step (ui-and-editor.md "Reference: the ALACN world editor").
- [ ] A second placeable object kind (camp fires, already a `Command`), then others.
- [ ] The editor's land bridge (`M`/`B`, `Spell::LandBridge`) still uses the spell's hardcoded radius (32), not the
  brush radius.
