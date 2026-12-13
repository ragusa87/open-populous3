# Level header and campaign progress

Part of the original engine analysis ([index](README.md)).

## Level header tribes, level 54 and level names [exe]
Traced 2026-12-08.

**Header byte 88 (number of tribes).** `N` makes tribes 0..N-1 active, from blue with no gaps; the local player's
tribe becomes human, the others computer. Only `N - 1` opponent scripts are loaded (`cpscr` number from header
bytes 89.., for tribes 1..N-1), every thing owned by a tribe >= N is left out at load (neutral kept), and the win
check loops over opponents 1..N-1. Level 1 (N = 2): yellow is not in play and its script is never loaded.

**Level 54, the special level.** It is not a map: when the player leaves a finished level (the status screen's
key, or Space in the tutorial), a single-player game queues "load level 54" (tribe_cmd 0x4A), which loads no
header and goes straight back to the star map. While it is current, fog is off, no tribe is processed, the
tribe-loss check is skipped and the side panel has no width. No planet leads to it and no `levl2054` exists. So
"fog off on level 99/54" never applies to a playable map: nothing to implement.

**Level names.** No base + level formula: a switch maps the level id to a language text, shown as
`"%02d : %s"` for the campaign and `"%s"` for multiplayer maps:

| Level | Text | Level | Text | Level | Text |
|---|---|---|---|---|---|
| 1 | 610 | 10 | 678 | 19 | 700 |
| 2 | 640 | 11 | 683 | 20 | 706 |
| 3 | 647 | 12 | 685 | 21 | 708 |
| 4 | 653 | 13 | 687 | 22 | 712 |
| 5 | 660 | 14 | 689 | 23 | 714 |
| 6 | 663 | 15 | 691 | 24 | 716 |
| 7 | 667 | 16 | 693 | 25 | 718 |
| 8 | 671 | 17 | 696 | | |
| 9 | 674 | 18 | 698 | | |

Multiplayer maps: 80 -> 720, 82 -> 721, 83 -> 722, 84 -> 723, 94 -> 724, 100 -> 725, 109 -> 726, 110 -> 728,
111 -> 727, 112 -> 729, 120 -> 730, 127 -> 732, 128 -> 733, 131 -> 731, 133 -> 734. Ids 28-30 -> 1240-1242,
134 -> 1243. Any other id: a name buffer when one exists (not traced), else blank. The texts between two level
names are that level's briefing and hints. The level header holds only "Level N", not the name.

**Shaman omnipresence (header byte 98 bit 0x2, level 25 only).** It sets level flag 0x8000 ("Human Shaman
Omnipresence" in the cheat menu too), which gives every human tribe the "no shaman" mode (`+0x93D` bit 0x80000):
her site is built, then she is removed. Its effects: the cast gate always passes; a cast with no shaman starts at
once (sub-state 0, not 4) and its shout plays as a 2D sound; spell processing continues without a shaman; the
target check accepts any point with no range (but with a living shaman, her range still applies); Land Bridge is
valid on any cell whose terrain class lacks bit 0x2, with no advisor refusals. Nothing else reads it. Not traced:
where a shaman-less spell starts from.

## Campaign progress and the settings file [exe, checked on saves]
Two kinds of file in `SAVE/`. `CONFIG00.DAT` holds only the options; the campaign's progress (which levels are
won, which one is current) is in the campaign header `SAVGAM00.HDR`. Read from the code, then checked against
nine real headers of a French install (a fresh new game, one with 4 levels won, several with 24 won).

### The settings file (`CONFIG00.DAT`, 177 bytes)
A fixed list of 59 settings, stored back to back in list order with no key or header: each is a 1-, 2- or
4-byte little-endian value (59 values, 177 bytes). A setting that is one bit of a flags word stores the whole
4-byte word; loading keeps only that bit. What it holds: screen resolution index (byte 0), draw mode, camera
zoom preset, mouse-drag sensitivity, sound and music on/off and volumes (defaults 127 and 55), sound quality,
language and font, sunlight values, camera defaults, and the options-page toggles. No level and no campaign field.
```text
start-up: read CONFIG00.VER (68 bytes); only if its first two dwords are 68 and 48 (size, version)
          read CONFIG00.DAT in list order; a short read stops there (the rest keeps its defaults)
          skipped entirely under a start-up flag (probably the -NOCONFIG switch, unverified)
write (callers not traced): both files again, only if a setting differs from its value at load
          (or a force flag is set)
```

### The campaign header (`SAVGAMnn.HDR`, 5016 bytes)
Slot 0 (`SAVGAM00.HDR`) is the running campaign. Slots 1 and up are the named saves: a header plus the level
snapshot `SAVGAMnn.Lxx` (xx = 0-based level).
```text
offset  size      content
0       88        campaign data: 2 dwords copied from the level's start data (role not traced), the save's
                  name as a string at 56
88      30 x 164  one record per level slot (campaign level N = slot N-1)
  +0    8         not decoded
  +8    word      flags: 0x1 WON, 0x2 SAVED (a save was made during the level), 0x4 REACHED, 0x8 set by an
                  in-level event (not traced), 0x200 / 0x400 / 0xE00 not decoded
  +12   3 x 48    per-opponent results (not decoded)
  +156  4         not decoded
  +160  4         one more result value (not decoded)
5008    4         "advisor message already shown" bits (the one-shot hints, see "Notifications")
5012    1         argument of the campaign reset (role not traced)
5013    1         0x6B (constant)
5014    1         current level slot (0-based)
```
Rules:
```text
New Game:            header cleared; record[0].flags |= REACHED; current = 0; written to slot 0
level won:           record[current].flags |= WON, plus the level's results; reaches slot 0 on its next write
                     (at the latest when the next level starts)
save in a level:     record[current].flags |= SAVED | REACHED (WON kept); header + level written to slot n
load a save:         slot n's header read into the campaign header and written over slot 0 at once
start a level:       current = that level's slot; header written to slot 0
star map level strip: level i shown and clickable when record[i].flags has WON or REACHED; its icon is the
                     planet's kind (3 kinds) + 1 when won
```
Checked: a fresh new game has level 1 = 0x4 and nothing else; the "4 won" save has levels 1-4 = 0x209 and
level 5 = 0x6 (reached, saved, not won); the "24 won" saves have WON on levels 1-24 and level 25 = 0x4.
Consequence: **loading any save replaces the campaign progress with that save's** (the header goes to slot 0
on load), so progress follows a loaded save, not the player. To unlock up to level N by editing the file: WON on
slots 0..N-2, REACHED on slot N-1 (from the code, not tried live).

### The tutorial level [exe]
There is **one tutorial, `levels/levl2079`** (level 79; its script is `cpscr057`, red's script number in the header, no `cpscr079` exists), not a series: no other level number is
started as a tutorial and nothing chains it to a next level. Level N's files are `levl2` + N on 3 digits.
```text
Tutorial (main menu) or Yes on the first-run "play the Tutorial?" prompt:
  set the "tutorial already offered" option bit (a CONFIG00 setting, so the prompt never comes back)
  set tutorial mode; level = 79; campaign slot = 0; no campaign record is read (results from the level itself)
  load and play it (mode 2), opening in the planet view (below)
pause menu in the tutorial: the short one (Continue, Options, Quit Game); Restart Level replays it the same way
```
- **It opens in the planet view.** The last step of the setup switches to it the instant way (as Shift or Ctrl +
  Enter, see "Minimap and planet view"): no zoom-out animation, music and sounds stopped, yaw 0, the globe
  centred on the starting camera focus. No other level starts there, and no script command does it: the tutorial
  script only reads it (`IS_PLAYER_IN_WORLD_VIEW`). Its first messages fit: narrative 17 (text 525), then 8 turns
  later information 137 (text 1218, about the planet view and how to zoom in from it). Its next step waits for the player to leave: an every-64-turns check sets a variable
  to whether the view is the planet view, and only once it reads "not" does information 135 (scrolling and
  rotating, text 1216) come, and every later step of that chain (the first tutorial flyby, the shaman selection
  message 61, the obelisk message 150) also waits while the player is back in the planet view. Restart Level
  goes through the same setup, so it opens in the planet view again.
- Tutorial mode is a game-wide flag read in 23 places (no movement-speed or sunlight reader exists; earlier
  text said about 30 and listed both). All are listed in "Campaign progress and the tutorial flag".
- `levels/levlspc2.dat` (924 bytes, loaded at start-up) holds the campaign table: 30 entries of 24 bytes whose
  first byte is the level number of slot i (levels 1-30 in this install), and one more "special" level number,
  54, played under the internal slot 99 (its own `cpscr099`/`cpatr099`, no `levl2054` in this install). It is
  not the tutorial.
- The script ends the tutorial with a win (ai-scripts.md). Space then goes straight back to the main menu (front
  end page 0) without writing the campaign slot ("Campaign progress and the tutorial flag").

### Campaign progress and the tutorial flag [exe]
Traced 2026-12-08.
```text
win: record[level - 1] |= WON
leaving a finished level (Space -> status screen -> "load level 54"; Quit Level marks it lost): L = the level
    won: 1-15: first level in L+1..16 not WON -> REACHED; if that is 16, 16-19 all REACHED; none free: as 16
    16-19: REACHED on 16, 17, ... up to and including the first not WON; all 4 WON: as 20
    20-21: first not WON of 20/21 (20 needs 16 and 17 WON, 21 needs 18 and 19, else as 16); both WON: as 22
    22-24: first not WON in L..25 -> REACHED (none: 25); 24 also plays the outro video
    25: credits
  lost or quit: the "mask" video (unless Quit Level), then the first not WON in 1..25 -> REACHED
  always: 16 and 17 WON -> 20 REACHED; 18 and 19 WON -> 21 REACHED; star-map cursor there; star map
```
- REACHED reaches the save file at the next slot-0 write, when the next level starts.
- Record flag 0x8: set when one of the player's people takes a fight order (melee ring, attack, auto-attack,
  kind 25): "the player fought this level".
- Record flags 0x200/0x400/0x800: the level's three bonus objectives (from the `levlspc2.dat` entry), tested every
  16 turns; a met one sets its bit and grants its reward (a spell, a building or a value).
- The 88-byte header is the player's 56-byte ability block plus the save name; in single player the level header's
  own block overwrites it at load (inferred from call order).
- Saves: F8 / Shift+F8 quick-load slots 9 / 10, F9 and Shift+F9 both quick-save slot 9; blocked in the tutorial.
- `COUNT_BLUE_SHAPES`: the number of tribe 0's building plans whose building does not exist yet (any type, any
  stage).

Tutorial flag readers (23):

| System | Effect in the tutorial |
|---|---|
| build list | the guard post cannot be built |
| mana distribution | no message 605 |
| level setup | preachers scan for targets every turn instead of every 2nd |
| tab buttons | not forced enabled, so the script can grey them |
| keyboard, message box open | Space does not skip the flyby |
| Shift + `-`/`+` | game speed change blocked |
| F8, Shift+F8, F9, Shift+F9 | quick load/save blocked (unless a debug bit) |
| S | status screen blocked |
| Space at the end | no status screen: straight to leaving the level |
| every frame | four in-game window items hidden; red's mana held at 1 000 000 |
| person init | the player's people get doubled life |
| preachee timer | armed at the full `PREACHEE_CONV_FREQ` (not halved) |
| conversion roll | always succeeds |
| stranded | no stranded damage |
| idle helper | a computer tribe's new convert does not walk home |
| wildman respawn check | always false |
| side panel | two display flags off (not identified) |
| simple blast | radius 512, 2 cells, vertical 30, lethal hit |

The tutorial setup also hides Quit Level. A save of the tutorial restores the flag only when its level reads 54
(a leftover id). After a tutorial win, Space goes to the main menu with no slot write.
