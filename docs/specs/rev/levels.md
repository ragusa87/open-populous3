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
- `levels/levlspc2.dat` (924 bytes, loaded at start-up) holds the campaign table: 30 records of 24 bytes whose
  byte 12 is the level number of slot i (levels 1-30 in this install; bytes 0-11 are the slot's bonus objectives,
  "Campaign bonus objectives"), and one more "special" level number,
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
  16 turns; a met one sets its bit and grants its reward (a spell, a building or a value). Layout and tests:
  "Campaign bonus objectives".
- The 88-byte header is the player's 56-byte ability block plus the save name. A star-map start keeps it (the
  campaign's block carries over); only direct loads take the level header's own block (corrected 2026-12-23,
  "Campaign bonus objectives").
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

### Campaign bonus objectives [exe]
Traced 2026-12-23 (`load_levlspc2` 0x486350, `load_objective_dat` 0x486450, the test 0x4E4F40 / 0x4E5030).
```text
levels/levlspc2.dat (924 bytes, at 0x89A00D): a 64-byte head (its dwords 0 and 1 and the word at 0x34 are
    copied into a new campaign header), then one 24-byte record per campaign slot s at file offset 64 + 24 s:
  +0  3 objective slots of 4 bytes: (objective row, reward kind, reward bit, 0); reward kind 0 = slot unused
  +12 the slot's level number (the table 0x89A059 read by get_level_number)
  +13..+23 not used by the objective code (not decoded)
  the special level number (54) is the byte at file offset 0x308
levels/objectiv.dat (768 bytes, at 0x89917B): 48 objective rows of 16 bytes: kind dword, then parameters
    a, b, c (dwords at +4, +8, +12)
at level start: the slot's 12 objective bytes are copied to 0x9606FE (level_copy_1 0x485E60)
every 16 turns (turn & 15 == 0, turn > 16; not in a networked game, not with 0x89C666 bit 0x2, not in
    landscape-shaping mode), from main_loop_inner after the tribe-out check:
  for objective slot i = 0..2 with a reward kind, whose result flag 0x200 << i is not set yet:
    test row r = byte 0 of the slot; met -> result flag (0x200 << i) set, "reward due" bit 14 + i of 0x89C665
  then for each slot whose reward-due bit is set: grant, clear the bit
    reward kind 1: spell bit (1 << reward bit) into tribe 0's live learned-spells mask (0x96070A)
    reward kind 2: building bit into tribe 0's live buildings mask (0x96070E)
    reward kind 3: vehicle bit into tribe 0's live vehicles mask (0x96073E, a word)
objective kinds (row's kind dword; "the player" = the local tribe, "opponents" = tribes 1 .. count-1):
  1  tribe a - 1 has no people (tribe +0x91D == 0)
  2  every opponent has no people
  3  the player's kills of opponents' people (per victim tribe, counted by 0x4A3960 when the local tribe is
     the killer) add up to at least a
  4  among the player's built buildings (state 2) within c cells of the cell a (x in byte 0, z in byte 1,
     half-cell units rounded to a cell, wrapping) there is a drum tower, and their places (type +0x20 slots)
     add up to at least b; the sum and the tower test are also left in 0x89C691 / 0x89CF13 (no reader found)
  5  every opponent has no people and no wildman is left (0x89BC76, the wildmen count: +1 for each wildman
     linked into `wild_units` by the recount in init_tribe_struct 0x4ECED0, -1 at a wildman's death 0x4D4CF4;
     the respawn cap test 0x4DA9E0 reads it too)
  6  the player has at least a people (tribe +0x91D)
  7  every opponent has no people and the level record has no flag 0x8 (none of the player's people took a
     fight order this level, "Campaign progress and the tutorial flag")
  8  the player has at least b built buildings (state 2) of type a
on a win (tribe-out check 0x41904E; also 0x4D5F02 in person death, not traced), record copy 0x9608AA |= WON, then 0x4860C0: tribe 0's live
    block -> the campaign header's block (0x89A3A9), the record copy (flags at +8) -> the campaign record
```
- Nothing on screen marks a met objective: neither the test nor the grant creates a message, plays a sound or
  touches the panel (the 0x89C691 / 0x89CF13 values have no reader in this build).
- 0x96070A is the live per-tribe 56-byte block array (rev/economy.md "Start": +0 spells, +4 buildings, +0x34
  vehicles; level-format.md `.hdr` bytes 0-55), tribe 0 first, the one the spell and building checks read. So a
  reward works at once, in the level where it is met: the spell, building or vehicle becomes available for the
  rest of that level, as if discovered (no charge is added: charges come from mana as for any learned spell).
- It carries into later levels when the level is won and the next one is started from the star map:
  ```text
  star map start (next_level 0x4858F0): level_copy_1 0x485E60 only: tribe 0's block = the campaign header's block
      with +8, +0xC and the charge bytes +0x14..+0x33 cleared (+0 spells, +4 buildings, +0x10, +0x34 vehicles
      kept); the level header's block is not used for tribe 0
  direct loads (load_level_4 0x410D00, from 0x4C47D6; load_level_upper 0x42C790, from init_all): level_copy_1,
      then the level header's 56 bytes (0x89B741) copied over tribe 0's block: no campaign carry-over
  new campaign (0x426B6D): the campaign header's +0, +4 and +0x34 come from levlspc2.dat's head
  ```
  A lost or quit level writes nothing back, so a reward met there is gone; a save in the level copies the live
  block into the saved header too (write_savegame calls 0x4860C0), so it survives in that save. Not measured live.
- This corrects "Campaign progress and the tutorial flag" ("the level header's own block overwrites it at load"):
  only on the direct loads, not from the star map.
- Which levels have objectives, and what they ask, is level content: read from the user's own files at run time.
