# Keyboard and mouse shortcuts

The original game's shortcuts, from the PopRe wiki page [Keyboard Shortcuts](https://wiki.popre.net/Keyboard_Shortcuts)
(described in our words), next to what our client does with the same input in dev mode. "-" means unbound in ours.

## Two keymaps (`keymap.rs`)
Systems ask for a `Shortcut` (`Shortcuts::pressed` / `just_pressed`), never for a key; `keymap::bindings(dev, ..)`
holds two tables. Dev mode is toggled by the pause menu's "Dev mode" entry (`POP3_DEV=0|1` at start, on by default);
it also shows the info line (level name, and the editor's brushes while it is on; top) and the camera readout (bottom
right, printed to stdout too). The pause menu's Shortcuts page lists the keymap in use, then the mouse
(`keymap::shortcut_lines`: each `Shortcut` it binds with `describe` and its keys, the editor's brushes in dev mode,
`keymap::MOUSE`), so it never drifts from the bindings.
- Dev mode: the "Ours" column below.
- Off: the original's keys, for what we have: Up/Down and numpad 8/2 move, Ctrl+Left/Right and numpad 4/6 scroll
  sideways, Left/Right and numpad 7/9 rotate, `+`/`-` (and the numpad's) zoom, Enter the planet view (the globe), `>` (the character,
  any layout) to the shaman, H to the site, Space skips a flyby in progress or turns a held plan, P pause,
  Shift + `+`/`-` game speed, S the status screen, N releases
  a held patrol. No level switch, grid, editor, view presets, tilt keys, stop or self cast keys; the editor and the
  view presets menu close.
A binding needs exactly its modifiers (Ctrl+Left is not Left), Alt ignored; a character binding ignores Shift.

## Game and view
| Input | Original | Ours |
|---|---|---|
| Esc | in-game menu | pause menu (`menu/`) |
| P | pause | same (the simulation only, `game_speed.rs`) |
| Shift + `+` / `-` | game speed up / down: x1 to x5 one step a key, not in the tutorial ([exe] rev/ui.md "Pause, game speed and cheat-mode keys") | same; in dev mode x1, x2, x4, x8 |
| `+` / `-` | zoom in / out | - (wheel, Ctrl+PgUp/PgDn) |
| F1 | encyclopedia (a toggle; the panel has no book button, its "?" is the other way in, [exe] rev/ui.md "Encyclopaedia: the query button, inline pictures, the site's area") | same, on what the pointer is over (`encyclopaedia/`) |
| Enter | world view / normal view | toggles the planet view (the globe), through the camera's rise, the morph and back (`planet_view::globe`); on it the arrows turn the globe north-up [ours], a left drag spins it, a right click turns it there and zooms in; a right click on the minimap does the same as Enter |
| Shift+Enter | quick toggle world / normal view | same, Ctrl+Enter too (`AerialNow`) |
| Space | in order: turn the held plan, skip the level fly-by, level status once won or lost, camera to the combat alert ([exe] rev/ui.md "Player input: the keymap and HUD clicks") | same, as ordered bindings (`keymap::space_action`: turn the held plan, else skip the fly-by if one is playing and interruptible; then the end dialog once the match is over, `game_end::end_step`; then the camera to a tower's alert, `stored.rs`); looks at the shaman otherwise, in dev mode |
| S | level status | camera back (WASD); Shift+S the status screen (S with dev mode off; ui-and-editor.md "Status screen") |
| L | toggle the commanded unit ("commandee") | same with dev mode off |
| `>` | camera to the shaman | - (Space) |
| H | camera to the reincarnation site | same |
| F8 / F9 | quick load / quick save; F9 resynchronises in multiplayer | same, one slot ([savegame.md](savegame.md)); no multiplayer |
| M | in-game chat (multiplayer): an 80-character line and a toggle per other tribe plus "All" for its recipients | editor: marks the land bridge start |
| Alt+C | screenshot | - |
| Scroll Lock | redraws a corrupted palette | - |

## Camera
| Input | Original | Ours |
|---|---|---|
| Up / Down | scroll forward / back | same (also W / S) |
| Left / Right | rotate | same |
| Ctrl + Left / Right | scroll sideways | - (A / D) |
| Numpad 4 / 6 | scroll sideways | - |
| Numpad 7 / 9 (diagonals) | rotate | - |
| Mouse at the screen edge | scroll that way | same (`edge_push.rs`) |
| Shift + Z, X, C, V | store a camera point | same with dev mode off (`stored.rs`: the focus and the angle) |
| Z, X, C, V | go to that camera point | same with dev mode off; in dev mode X: stop order, C: casts a self spell |
| `\` | follow the unit commanded or picked last, until it stands still about 9 frames, dies, another unit is commanded or the view is dragged; pressing again restarts it ([exe] rev/ui.md "Follow (`\`)") | same (`stored::Followed`, the camera snapped to it each frame rather than glided) |
| Shift + `\` | follow the player's Angel of Death nearest the view ([exe] same section) | same |

## Groups and panels
| Input | Original | Ours |
|---|---|---|
| Shift + 1-6 | put the selection in group 1-6; a person can be in several groups ([exe] rev/ui.md "Stored groups") | same (`stored.rs`, `Groups`) |
| 1-6 | select group (none in it: nothing changes); Ctrl + 1-6 adds it to the selection (an unverified reading) | same |
| Alt + 1-6 | select the group and put the camera on its first member in the tribe's list ([exe]) | same |
| Shift+Backspace | add everyone ever put in any group to the selection ([exe] "group 0", same section) | same [ours: "ever" lasts the game; the original clears a person's mark on entering certain buildings and at death] |
| `,` held | each grouped person's number over their head, in cheat mode only ([exe] rev/ui.md "Alerts, group numbers and tower coverage"); picking a group shows its numbers 6 frames (always) | the numbers, always (ours has no cheat mode) |
| Insert / Home / PgUp | buildings / spells / followers panel | same with dev mode off; else - / camera tilt / zoom (Ctrl) and next level |
| Right click on anything | query it (stays open while held, until the cursor leaves the thing) | with a selection: deselects; with none: its query, the tooltip at once (tooltips.md) |

## Followers
| Input | Original | Ours |
|---|---|---|
| Left click on a follower | select | same (drag for a box) |
| Ctrl + left click on a follower | add to the selection, even after orders | same |
| Left click (with followers) | order to a place or action | same |
| Right click (with followers) | deselect | same |
| Ctrl + left click (with followers) | queue orders, up to 8 | chained orders (units.md) |
| Shift + left click (with followers) | force the order | - |
| Alt + left click (with followers) | toggle auto-select for this order | - |
| Ctrl+Alt + left click (with followers) | patrol points, up to 8 | same (units.md) |
| Ctrl + left click after patrol points | hold the orders | - |
| N | release the held followers | same |
| G (with followers) / G | guard the shaman / stop guarding | same, Shift+G (G alone is the cell grid toggle in dev mode) |
| Ctrl + left click on a follower icon | select 5 of that type (the 5 nearest the camera not yet selected; [exe] rev/ui.md "Followers panel icons") | - |
| Shift + left click on a follower icon | select all of that type, spies included | - |
| Left click on an enemy tribe icon (spy selected) | the spy disguises as that tribe | - |
| Left click on a vehicle (with followers) | board it | - |
| Shift + left click on a vehicle | one follower gets out | same (the player's own vehicle, its lowest-id passenger, if there is ground within reach; `Command::GetOffOne`) |

## Buildings
| Input | Original | Ours |
|---|---|---|
| Left click (plan held) | place the plan | same |
| Ctrl + left click (plan held) | place several plans (Alt too; a plain click stops holding the plan, walls excepted) | same, built in turn (buildings.md "Blueprint") |
| Space (plan held) | rotate the plan | same |
| Shift + right click on a plan, guard post or swamp | remove it | plan not flat yet, camp fire |
| Shift + left click on a building | one follower comes out | same (the player's own building, its lowest-id occupant, regardless of the current selection; `Command::Eject`) |
| Shift + left click on a building icon (followers selected) | send them to the nearest building of that type | - |
| Space (tower alarm) | camera to the enemy in a tower's coverage | same (`stored::Answered`) |
| B (double tower alarm) | nearby followers help the tower | same (`Command::CallToArms`, buildings.md "Towers"), Shift+B in dev mode (B: the editor's land bridge) |

## Spells
| Input | Original | Ours |
|---|---|---|
| Left click (spell held) | cast | same |
| Right click (spell held) | put the spell away | same |
| Ctrl + left click (spell held) | cast several times | - |
| Alt + left click (spell held) | toggle auto-cast for this order | - |
| Right click on a spell icon | toggle its charging | same (`Command::PauseSpell`) |
| Ctrl + right click on a spell icon | toggle every other spell's charging | - |
| Shift + right click on a spell icon | toggle every spell's charging | - |

## Other
| Input | Original | Ours |
|---|---|---|
| Shift + left click on a tribe icon | toggle the alliance (multiplayer) | - |
| Left click on a message icon | read it and go to its target | - |
| Shift + right click on a message icon | delete it | - |

## Ours only (development)
F2 view presets, F3 camera readout, F11 fullscreen, Tab world editor (R/F/T/B/M brushes, ui-and-editor.md),
Home/End tilt, PgUp/PgDn next level, G cell grid, W/A/S/D move, C casts the selected self spell.

## Conflicts
Only in dev mode, where they stay: Space (the shaman), S, A, D (camera), X, C (orders), G (grid), Home, PgUp/PgDn
and M, B (editor) take keys the original uses. P and Shift + `+` / `-` (pause, speed) are the same in both keymaps.
