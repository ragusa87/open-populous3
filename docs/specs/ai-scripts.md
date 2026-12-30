# AI scripts (original `cpscrNNN.dat` / `cpatrNNN.dat`)

Computer players run a compiled script ("PopScript"). Layout from the ALACN Pop World Editor (PopRe,
`3d02fa3`, no licence: facts only, see the README references), checked on the 58 scripts of the original
`levels/` folder: a decoder built from this spec reads every 12 552-byte file from start to `SCRIPT_END` with no
word left over. Not parsed by `pop3-format` yet.

The language, how it runs and what the commands do come from the community's PopScript Wiki (Megafont, built
2006-04-30, `ts.popre.net/archive/Downloads/Docs/PopScript_Wiki_HTML_Help_File.htm`) and from popscript-upgrader
(TylerTheFox, MIT, `f2bd401`), a converter from the original language to the Lua scripts of the
Populous: Reincarnated patch.

Tags: **[files]** verified on the files, **[editor]** from the editor only, **[wiki]** from the wiki (players'
experiments, not code), **[lua]** from the converter and its dump of the Lua API, **[exe]** confirmed by reading
the executable - the trace itself (addresses, offsets, function names) lives only in rev/README.md, cited
here by section name, **[contradicted]** a source disagrees with the files, the files win.

## What PopScript is
- Each computer tribe (red, yellow, green) runs one compiled script. Blue is the human player and never has one
  (header byte 99 is always 0). The community calls it PopScript or "Script2" (PopRe's v3 level header has a
  `char Script2[10][32]`, see level-format.md; the original header has no such field), and Reincarnated calls
  its Lua successor "Script4" [lua].
- A script does not move units itself. It steers the built-in computer-player AI in three ways:
  - it switches AI behaviours ("states") on and off: build, house, train, defend, preach, attack...
  - it tunes 48 AI attributes (`INT_ATTR_*`): how many of each unit to keep, attack force mix, boats...
  - it gives high-level orders: attack a target, guard between markers, cast a spell at a marker, train now.
- Campaign scripts also act as the level's event script: messages, camera flybys, the tutorial's UI locks and
  flashing buttons, the countdown timer, `TRIGGER_THING`, `TRIGGER_LEVEL_WON/LOST`.
- The source text is compiled offline. The game only reads the compiled `cpscrNNN.dat`, laid out below. The
  community decompiles and recompiles scripts with the PopRe / ALACN world editor.
- Populous: Reincarnated later added Lua scripts with full access to the engine (hooks, things, map, UI), see
  "Lua successor". Classic PopScript is still what every original level uses.

## Files
| File | Count | Size | Notes |
|---|---|---|---|
| `cpscrNNN.dat` | 58 | 12 552 (56 files) | NNN = 3-digit script number, lower case on disk |
| `cpscr081.dat`, `cpscr099.dat` | | 9 480, 8 328 | smaller layouts, see below; the editor refuses them |
| `cpatrNNN.dat` | 58 | 144 | computer-player attributes, same numbers as the scripts |

Numbers present: 010, 012-035, 037-041, 043, 053-055, 057-062, 064-066, 074-078, 080-084, 099, 101, 112, 120, 122.
Which script a tribe runs comes from the level header, see "Which scripts the levels use".

## `cpscr` layout (12 552 bytes, little endian, packed) [files]
| Off | Size | Type | Content |
|---|---|---|---|
| 0 | 8 192 | `u16[4096]` | code words; word 0 = format version, **12** in every file |
| 8 192 | 4 096 | `{u32 type, i32 value}[512]` | operand table ("fields") |
| 12 288 | 256 | `i32[64]` | user variable storage, 0 on disk |
| 12 544 | 8 | 2 x `u32` | runtime pointers, 0 on disk |

Field `type`: 0 constant (`value` = the number), 1 user variable (`value` = 0..63), 2 internal variable
(`value` = index, table below).

Rules seen in every file [files]:
- Fields are a dense prefix (11..237 used), each (type, value) pair once, numbered in order of first use in the
  code. User variables are also numbered by first use (cpscr057 uses all 64).
- **Unused fields are filled with `0x03` bytes**, not zeros (the editor writes zeros) [contradicted].
- Code words after `SCRIPT_END` are 0. Longest script: 2 777 words (cpscr057).
- Constants range from -100 to 600 000.

Smaller layouts (own observation, [files]): cpscr081 has `u16[2560]` code (fields at 5 120) and cpscr099
`u16[2048]` code, 32 user variables (fields at 4 096). Both have version 12 and parse with the same grammar.
cpscr099's internal variable numbers don't match the table below (an older numbering). Neither is used by an
active slot of a shipped level: a reader can accept 12 552 bytes only.

## Source language [wiki]
A computer player as written in the wiki's dialect (the shape every original script has, see below):

```
// line comment, /* block comment */
{
  IF ( INT_GAME_TURN == 0 )
  {
    DO STATE_CONSTRUCT_BUILDING ON
    DO STATE_AUTO_ATTACK ON
    SET INT_ATTR_MAX_ATTACKS 999
    SET $attacks 0
  }
  ELSE
  {
    EVERY 256 12
    {
      IF ( INT_MY_NUM_PEOPLE > 30 && $attacks < 3 )
      {
        DO ATTACK BLUE 10 ATTACK_BUILDING INT_NO_SPECIFIC_BUILDING 500 INT_NO_SPECIFIC_SPELL INT_NO_SPECIFIC_SPELL INT_NO_SPECIFIC_SPELL ATTACK_NORMAL 0 5 -1 -1
        INCREMENT $attacks 1
      }
      ENDIF
    }
  }
  ENDIF
}
SCRIPT_END
```

- The script is a single `{ }` block followed by `SCRIPT_END`. Anything after `SCRIPT_END` is ignored.
- Comments are `//` to the end of the line and `/* */`, which may span lines.
- User variables:
  - Written `$name`: up to 32 characters, no spaces, at most 64 per script.
  - The compiler numbers them in order of first use. The names are not stored in the file.
- Values are constants (negative ones too: markers use `-1` for "none"), `$variables`, or internal variables
  (`INT_*`). Internal variables are either game state or identifiers of a model used as an argument, e.g.
  `INT_TEMPLE`.
- Assignments, each with a user variable or an `INT_ATTR_*` as destination:
  - `SET d v`, `INCREMENT d v` and `DECREMENT d v`.
  - `MULTIPLY d a b` and `DIVIDE d a b` store `d = a * b` and `d = a / b`. Rounding and division by zero are not
    documented.
- `IF ( c ) { } [ELSE { }] ENDIF`:
  - Each condition `c` is a chain of comparisons (`== != > < >= <=`) joined with `&&` or `||`.
  - Brackets inside a condition are not used. The files store at most 3 comparisons and nest left
    (see "Code").
  - `ENDIF` comes after the closing `}` and is mandatory.
- `EVERY period [offset] { }`:
  - The period is a constant power of two from 2 to 8192 game turns.
  - The optional offset staggers blocks that share a period, see "How a script runs".
  - Both operands must be constants.
- `DO COMMAND args...` runs a command, with a fixed parameter list per command (tables below). Query commands
  write their result into a user variable, always their last parameter.
- A second dialect exists, from the converter's parser [lua]:
  - It has a `COMPUTER_PLAYER n` header, `BEGIN`/`END` instead of braces and `USER_x` variables.
  - It agrees with the token names 1003 `BEGIN` and 1024 `COMPUTER_PLAYER`. Those were probably Bullfrog's
    spellings, and the wiki's braces are the editor's.
  - That parser is case-sensitive, knows only `//` comments, cannot parse `||` and has grammar conflicts: do not
    use it as a reference.

## How a script runs
Neither source describes the engine loop. What follows is what both of them and the files agree on.
- **Every game turn, the whole script is evaluated once per computer player.**
  - The original scripts' `IF (INT_GAME_TURN == 0) { setup } ELSE { EVERY ... }` shape only makes sense that
    way.
  - Reincarnated's converter puts the whole body in a per-turn `OnTurn` hook.
  - Turn 0 runs the setup block. Every later turn runs the `ELSE` branch, where the `EVERY` blocks gate the work.
- **`EVERY n m` fires on the turns where `(turn + tribe_num + m) % n == 0`** [exe, confirmed]:
  - The wiki's example: `EVERY 256 12` first fires at turn 244, then every 256 turns (for tribe 0).
  - `EVERY 128 28` first fires at turn 100 (for tribe 0).
  - Offsets larger than the period (21 in the files) are then harmless.
  - The stored operands are `n - 1` (a bit mask) and `m - 1`; the engine tests this as a bitwise AND against the
    stored `n - 1` mask, not a true modulo - same result for the power-of-two periods this command actually uses.
  - The per-tribe phase is real, not a converter-only guess: two tribes sharing the same script body genuinely
    fire their `EVERY` blocks on different turns. Safe to implement exactly as the Reincarnated Lua converter
    already does (rev/ai.md "Native AI", the per-tribe sweep timing).
- **Turn rate**: the wiki says "about 8 game turns per second"; the executable runs 12, a fixed 83 ms step [exe,
  measured] (rev/turn.md "Turns and timing"), and one of our ticks is one turn (units.md,
  `game_core::time`'s `TICKS_PER_SECOND = 12`): no rescaling. Message timeouts are also in turns, but
  `SET_TIMER_GOING` takes seconds. **Correction**: flyby keyframe times are not turns but tenths of a second
  (rev/camera.md "Flyby timing"; "Level events" below).
- **User variables keep their values between turns.** Counters such as `INCREMENT $n 1` depend on it. They start
  at 0, the on-disk storage area.
- Internal variables read the live game state when evaluated.
  - Only `INT_ATTR_*` can be written. They are the computer player's attribute bytes: attribute `i` is internal
    `1000 + i`, `READ/WRITE_CP_ATTRIB(pn, i)` in Lua.
  - `M_` means this script's tribe. `INT_*_KILLED_BY_HUMAN` means killed by blue.
- A command takes effect immediately, within the same pass. The wiki's timer tutorial needs `REMOVE_TIMER` in a
  later `EVERY` block, because in the same block it wipes the timer before the message shows.
- States, attributes, marker entries and spell entries are persistent AI settings. The setup block sets them,
  and the periodic blocks adjust them and fire one-off orders.
- Debugging: there is none in the original. The community shows a value through `SET_TIMER_GOING v` plus a
  message that stops the timer [wiki].
- Some commands "don't work in the initialisation section" [wiki], meaning the turn-0 block. Which ones is not
  listed.

## Code
A word `< 1000` is an operand (a field index, in practice < 512); a word `>= 1000` is a token. Tokens used in
the files: 1000..1223.

Grammar (prefix encoding) [files]:

```
script := 12 block SCRIPT_END(1019) 0*
block  := BEGIN(1003) stmt* END(1004)
stmt   := DO(1006) command params                  -- parameter list fixed per command
        | EVERY(1005) F [F] block                  -- second F present iff the next word is not BEGIN
        | (SET(1007) | INCREMENT(1008) | DECREMENT(1009)) Fdest F
        | (MULTIPLY(1025) | DIVIDE(1026)) Fdest F F
        | IF(1000) cond block [ELSE(1001) block] ENDIF(1002)
cond   := (AND(1020) | OR(1021)) cond cond
        | CMP F F                                  -- CMP 1012..1017, operator first: a > b = 1012 a b
F      := operand word
```

- `ELSE` and `ENDIF` come after the closing `END` of the previous block.
- Destinations (`Fdest`) are always a user variable or an `INT_ATTR_*` (internal 1000..1047) [files].
  INCREMENT/DECREMENT add/subtract; MULTIPLY/DIVIDE are `dest = a op b` [editor] [wiki].
- **EVERY stores period - 1**: periods are powers of two 2..8192, so the stored value is a mask `2^k - 1`. The
  optional second operand, the offset, is also stored minus 1 by the editor. 21 of the 331 are larger than the
  period, which is harmless under the modulo test (see "How a script runs").
- Conditions with more than one AND/OR are **left-nested** in the files (cpscr057: `OR AND c1 c2 c3` =
  `(c1 && c2) || c3`). The editor writes them right-nested and prints them flat, so it does not round-trip
  [contradicted]. Every other AND/OR (845) joins two comparisons. At most 3 comparisons per IF, blocks nest up
  to 13 deep.
- Never seen: 1010/1011 (expression brackets), 1018 (unassigned), 1024 (`COMPUTER_PLAYER`), 1027 (comment).

Every real script has the same shape: `IF (INT_GAME_TURN == 0) { setup: state toggles, SET INT_ATTR_*, SET $v }
ELSE { EVERY n { ... } ... } ENDIF`. Stubs (080, 082-084, 101, 112, 120, 122, used by the multiplayer levels) are
34 words: `SET $v0 0` ... `SET $v9 0`.

Example, start of cpscr010: `12, 1003, 1000 1014 0 1` = `{ IF (F0 == F1)` with F0 = (2, 0) `INT_GAME_TURN` and
F1 = (0, 0) the constant 0; then `1003, 1006 1164 1023` = `{ DO SET_REINCARNATION OFF`, `1006 1109` =
`DO DELAY_MAIN_DRUM_TOWER`, `1007 2 1` = `SET $v0 0` (F2 = (1, 0)).

### DO parameter kinds [files]
| Kind | Encoding |
|---|---|
| field | one operand |
| var_field | one operand, always a user variable (output) |
| on_off | token ON 1022 / OFF 1023 |
| team | token BLUE 1118 / RED 1119 / YELLOW 1120 / GREEN 1121, or an operand |
| team_wild | a team, or COUNT_WILD 1058 |
| target_type | ATTACK_MARKER 1070 / ATTACK_BUILDING 1071 / ATTACK_PERSON 1072 |
| attack_type | ATTACK_NORMAL 1078 / ATTACK_BY_BOAT 1079 / ATTACK_BY_BALLOON 1080 |
| guard_type | GUARD_NORMAL 1087 / GUARD_WITH_GHOSTS 1088 |
| one_shot_type | SPELL_TYPE 1099 / BUILDING_TYPE 1100 |
| vehicle_type | BOAT_TYPE 1104 / BALLOON_TYPE 1105 |

Every keyword parameter in the files is one of the allowed tokens for its slot. `ATTACK` takes 13 parameters:
team, people count, target type, target model, damage, spells 1-3, attack type, bring the vehicles back, markers
1-3 (meanings [editor]). Marker parameters are indices into the level header's `Markers[256]`
(see level-format.md).

## Token tables
Names are the editor's script spellings. Uses = total occurrences / files, over the 58 scripts.

### Control tokens and operators
| Value | Text | Uses (total / files) |
|---|---|---|
| 1000 | `IF` | 2248 / 50 |
| 1001 | `ELSE` | 806 / 50 |
| 1002 | `ENDIF` | 2248 / 50 |
| 1003 | `{` | 3582 / 58 |
| 1004 | `}` | 3582 / 58 |
| 1005 | `EVERY` | 470 / 50 |
| 1006 | `DO` | 5239 / 50 |
| 1007 | `SET` | 5756 / 58 |
| 1008 | `INCREMENT` | 377 / 46 |
| 1009 | `DECREMENT` | 64 / 23 |
| 1010 | `(none)` | 0 / 0 |
| 1011 | `(none)` | 0 / 0 |
| 1012 | `>` | 1782 / 50 |
| 1013 | `<` | 403 / 50 |
| 1014 | `==` | 862 / 50 |
| 1015 | `!=` | 44 / 15 |
| 1016 | `>=` | 1 / 1 |
| 1017 | `<=` | 3 / 3 |
| 1019 | `SCRIPT_END` | 58 / 58 |
| 1020 | `&&` | 845 / 49 |
| 1021 | `\|\|` | 2 / 2 |
| 1022 | `ON` | 890 / 50 |
| 1023 | `OFF` | 113 / 36 |
| 1024 | `COMPUTER_PLAYER` | 0 / 0 |
| 1025 | `MULTIPLY` | 20 / 12 |
| 1026 | `DIVIDE` | 16 / 11 |

### DO commands
1028-1048 and 1050-1051 are the computer player's "states", switched ON/OFF. Token `1028 + i` is internal state
`i` [editor], confirmed by Reincarnated's `CP_AT_TYPE_*` numbering [lua]. Meanings: "What the commands do".

| Value | Command | Parameters | Uses |
|---|---|---|---|
| 1028 | `STATE_CONSTRUCT_BUILDING` | on_off | 51 / 50 |
| 1029 | `STATE_FETCH_WOOD` | on_off | 39 / 39 |
| 1030 | `STATE_SHAMAN_GET_WILDS` | on_off | 92 / 50 |
| 1031 | `STATE_HOUSE_A_PERSON` | on_off | 51 / 50 |
| 1032 | `STATE_SEND_GHOSTS` | on_off | 4 / 4 |
| 1033 | `STATE_STATE_BRING_NEW_PEOPLE_BACK` | on_off | 50 / 50 |
| 1034 | `STATE_TRAIN_PEOPLE` | on_off | 53 / 50 |
| 1035 | `STATE_POPULATE_DRUM_TOWER` | on_off | 49 / 49 |
| 1036 | `STATE_DEFEND` | on_off | 50 / 50 |
| 1037 | `STATE_DEFEND_BASE` | on_off | 50 / 50 |
| 1038 | `STATE_SPELL_DEFENCE` | field, field, on_off | 47 / 40 |
| 1039 | `STATE_PREACH` | on_off | 47 / 45 |
| 1040 | `STATE_BUILD_WALLS` | on_off | 0 / 0 |
| 1041 | `STATE_SABOTAGE` | on_off | 1 / 1 (ours: sends idle spies to burn enemy buildings, units.md "Spies") |
| 1042 | `STATE_SPELL_OFFENSIVE` | on_off | 0 / 0 |
| 1043 | `STATE_FIREWARRIOR_DEFEND` | on_off | 40 / 38 |
| 1044 | `STATE_BUILD_VEHICLE` | on_off | 35 / 35 |
| 1045 | `STATE_FETCH_LOST_PEOPLE` | on_off | 41 / 41 |
| 1046 | `STATE_FETCH_LOST_VEHICLE` | on_off | 31 / 31 |
| 1047 | `STATE_FETCH_FAR_VEHICLE` | on_off | 41 / 41 |
| 1048 | `STATE_AUTO_ATTACK` | on_off | 50 / 50 |
| 1050 | `STATE_FLATTEN_BASE` | on_off | 2 / 1 |
| 1051 | `STATE_BUILD_OUTER_DEFENCES` | on_off | 2 / 1 |
| 1059 | `ATTACK` | team, field, target_type, field, field, field, field, field, attack_type, field, field, field, field | 334 / 44 |
| 1064 | `SPELL_ATTACK` | field, field, field | 19 / 14 |
| 1065 | `RESET_BASE_MARKER` | - | 0 / 0 |
| 1066 | `SET_BASE_MARKER` | field | 7 / 6 |
| 1067 | `SET_BASE_RADIUS` | field | 5 / 5 |
| 1068 | `COUNT_PEOPLE_IN_MARKER` | team_wild, field, field, var_field | 144 / 40 |
| 1069 | `SET_DRUM_TOWER_POS` | field, field | 42 / 40 |
| 1073 | `CONVERT_AT_MARKER` | field | 12 / 6 |
| 1074 | `PREACH_AT_MARKER` | field | 47 / 12 |
| 1075 | `SEND_GHOST_PEOPLE` | field | 0 / 0 |
| 1076 | `GET_SPELLS_CAST` | team, field, var_field | 21 / 15 |
| 1077 | `GET_NUM_ONE_OFF_SPELLS` | team, field, var_field | 13 / 10 |
| 1081 | `SET_ATTACK_VARIABLE` | var_field | 62 / 50 |
| 1082 | `BUILD_DRUM_TOWER` | field, field | 73 / 20 |
| 1083 | `GUARD_AT_MARKER` | field, field, field, field, field, guard_type | 0 / 0 |
| 1084 | `GUARD_BETWEEN_MARKERS` | field, field, field, field, field, field, guard_type | 6 / 3 |
| 1085 | `GET_HEIGHT_AT_POS` | field, var_field | 55 / 16 |
| 1086 | `SEND_ALL_PEOPLE_TO_MARKER` | field | 15 / 15 |
| 1089 | `RESET_CONVERT_MARKER` | - | 0 / 0 |
| 1090 | `SET_CONVERT_MARKER` | field | 0 / 0 |
| 1091 | `SET_MARKER_ENTRY` | field, field, field, field, field, field, field | 212 / 32 |
| 1092 | `MARKER_ENTRIES` | field, field, field, field | 115 / 32 |
| 1093 | `CLEAR_GUARDING_FROM` | field, field, field, field | 7 / 3 |
| 1094 | `SET_BUILDING_DIRECTION` | field | 1 / 1 |
| 1095 | `TRAIN_PEOPLE_NOW` | field, field | 56 / 23 |
| 1096 | `PRAY_AT_HEAD` | field, field | 29 / 15 |
| 1097 | `PUT_PERSON_IN_DT` | field, field, field | 147 / 30 |
| 1098 | `I_HAVE_ONE_SHOT` | one_shot_type, field, var_field | 11 / 9 |
| 1101 | `VEHICLE_PATROL` | field, field, field, field, field, vehicle_type | 20 / 7 |
| 1102 | `DEFEND_SHAMEN` | field | 36 / 21 |
| 1103 | `SEND_SHAMEN_DEFENDERS_HOME` | - | 22 / 18 |
| 1106 | `IS_BUILDING_NEAR` | field, field, field, team, field, var_field | 4 / 4 |
| 1107 | `BUILD_AT` | field, field, field, field | 0 / 0 |
| 1108 | `SET_SPELL_ENTRY` | field, field, field, field, field, field | 108 / 35 |
| 1109 | `DELAY_MAIN_DRUM_TOWER` | - | 7 / 7 |
| 1110 | `BUILD_MAIN_DRUM_TOWER` | - | 3 / 3 |
| 1111 | `ZOOM_TO` | field, field, field | 9 / 3 |
| 1112 | `DISABLE_USER_INPUTS` | - | 6 / 5 |
| 1113 | `ENABLE_USER_INPUTS` | - | 4 / 4 |
| 1114 | `OPEN_DIALOG` | field | 0 / 0 |
| 1115 | `GIVE_ONE_SHOT` | field, team | 57 / 15 |
| 1116 | `CLEAR_STANDING_PEOPLE` | - | 0 / 0 |
| 1117 | `ONLY_STAND_AT_MARKERS` | - | 3 / 3 |
| 1122 | `NAV_CHECK` | team, target_type, field, field, var_field | 92 / 11 |
| 1123 | `TARGET_FIREWARRIORS` | - | 10 / 10 |
| 1124 | `DONT_TARGET_FIREWARRIORS` | - | 0 / 0 |
| 1125 | `TARGET_BLUE_SHAMAN` | - | 10 / 10 |
| 1126 | `DONT_TARGET_BLUE_SHAMAN` | - | 0 / 0 |
| 1127 | `TARGET_BLUE_DRUM_TOWERS` | - | 7 / 7 |
| 1128 | `DONT_TARGET_BLUE_DRUM_TOWERS` | - | 0 / 0 |
| 1129 | `HAS_BLUE_KILLED_A_GHOST` | var_field | 0 / 0 |
| 1130 | `COUNT_GUARD_FIRES` | field, field, field, var_field | 0 / 0 |
| 1131 | `GET_HEAD_TRIGGER_COUNT` | field, field, var_field | 59 / 19 |
| 1132 | `MOVE_SHAMAN_TO_MARKER` | field | 2 / 1 |
| 1133 | `TRACK_SHAMAN_TO_ANGLE` | field | 0 / 0 |
| 1134 | `TRACK_SHAMAN_EXTRA_BOLLOCKS` | field | 0 / 0 |
| 1135 | `IS_SHAMAN_AVAILABLE_FOR_ATTACK` | var_field | 2 / 2 |
| 1136 | `PARTIAL_BUILDING_COUNT` | - | 16 / 6 |
| 1137 | `SEND_BLUE_PEOPLE_TO_MARKER` | field | 0 / 0 |
| 1138 | `GIVE_MANA_TO_PLAYER` | team, field | 14 / 11 |
| 1139 | `IS_PLAYER_IN_WORLD_VIEW` | var_field | 1 / 1 |
| 1140 | `SET_AUTO_BUILD` | on_off | 2 / 1 |
| 1141 | `DESELECT_ALL_BLUE_PEOPLE` | - | 5 / 1 |
| 1142 | `FLASH_BUTTON` | field, on_off | 5 / 1 |
| 1143 | `TURN_PANEL_ON` | field | 6 / 1 |
| 1144 | `GIVE_PLAYER_SPELL` | team, field | 4 / 1 |
| 1145 | `HAS_PLAYER_BEEN_IN_ENCYC` | var_field | 0 / 0 |
| 1146 | `IS_BLUE_SHAMAN_SELECTED` | var_field | 0 / 0 |
| 1147 | `CLEAR_SHAMAN_LEFT_CLICK` | - | 0 / 0 |
| 1148 | `CLEAR_SHAMAN_RIGHT_CLICK` | - | 0 / 0 |
| 1149 | `IS_SHAMAN_ICON_LEFT_CLICKED` | var_field | 0 / 0 |
| 1150 | `IS_SHAMAN_ICON_RIGHT_CLICKED` | var_field | 0 / 0 |
| 1151 | `TRIGGER_THING` | field | 42 / 8 |
| 1152 | `TRACK_TO_MARKER` | field | 0 / 0 |
| 1153 | `CAMERA_ROTATION` | field | 0 / 0 |
| 1154 | `STOP_CAMERA_ROTATION` | - | 0 / 0 |
| 1155 | `COUNT_BLUE_SHAPES` | var_field | 1 / 1 |
| 1156 | `COUNT_BLUE_IN_HOUSES` | var_field | 1 / 1 |
| 1157 | `HAS_HOUSE_INFO_BEEN_SHOWN` | var_field | 0 / 0 |
| 1158 | `CLEAR_HOUSE_INFO_FLAG` | - | 0 / 0 |
| 1159 | `SET_AUTO_HOUSE` | on_off | 1 / 1 |
| 1160 | `COUNT_BLUE_WITH_BUILD_COMMAND` | var_field | 1 / 1 |
| 1161 | `DONT_HOUSE_SPECIALISTS` | on_off | 0 / 0 |
| 1162 | `TARGET_PLAYER_DT_AND_S` | team | 0 / 0 |
| 1163 | `REMOVE_PLAYER_THING` | team, field | 4 / 1 |
| 1164 | `SET_REINCARNATION` | on_off | 5 / 5 |
| 1165 | `EXTRA_WOOD_COLLECTION` | on_off | 1 / 1 |
| 1166 | `SET_WOOD_COLLECTION_RADII` | field, field, field, field | 1 / 1 |
| 1167 | `GET_NUM_PEOPLE_CONVERTED` | team, var_field | 0 / 0 |
| 1168 | `GET_NUM_PEOPLE_BEING_PREACHED` | team, var_field | 1 / 1 |
| 1169 | `TRIGGER_LEVEL_LOST` | - | 4 / 3 |
| 1170 | `TRIGGER_LEVEL_WON` | - | 3 / 3 |
| 1171 | `REMOVE_HEAD_AT_POS` | field, field | 4 / 3 |
| 1172 | `SET_BUCKET_USAGE` | on_off | 94 / 47 |
| 1173 | `SET_BUCKET_COUNT_FOR_SPELL` | field, field | 1502 / 47 |
| 1174 | `CREATE_MSG_NARRATIVE` | field | 25 / 25 |
| 1175 | `CREATE_MSG_OBJECTIVE` | field | 0 / 0 |
| 1176 | `CREATE_MSG_INFORMATION` | field | 67 / 12 |
| 1177 | `CREATE_MSG_INFORMATION_ZOOM` | field, field, field, field | 17 / 8 |
| 1178 | `SET_MSG_ZOOM` | field, field, field | 0 / 0 |
| 1179 | `SET_MSG_TIMEOUT` | field | 18 / 8 |
| 1180 | `SET_MSG_DELETE_ON_OK` | - | 46 / 14 |
| 1181 | `SET_MSG_RETURN_ON_OK` | - | 0 / 0 |
| 1182 | `SET_MSG_DELETE_ON_RMB_ZOOM` | - | 0 / 0 |
| 1183 | `SET_MSG_OPEN_DLG_ON_RMB_ZOOM` | - | 0 / 0 |
| 1184 | `SET_MSG_CREATE_RETURN_MSG_ON_RMB_ZOOM` | - | 0 / 0 |
| 1185 | `SET_MSG_OPEN_DLG_ON_RMB_DELETE` | - | 0 / 0 |
| 1186 | `SET_MSG_ZOOM_ON_LMB_OPEN_DLG` | - | 0 / 0 |
| 1187 | `SET_MSG_AUTO_OPEN_DLG` | - | 68 / 26 |
| 1188 | `SET_SPECIAL_NO_BLDG_PANEL` | on_off | 0 / 0 |
| 1189 | `SET_MSG_OK_SAVE_EXIT_DLG` | - | 0 / 0 |
| 1190 | `FIX_WILD_IN_AREA` | field, field, field | 2 / 2 |
| 1191 | `CHECK_IF_PERSON_PREACHED_TO` | var_field, var_field, var_field | 0 / 0 |
| 1192 | `COUNT_ANGELS` | team, var_field | 3 / 1 |
| 1193 | `SET_NO_BLUE_REINC` | - | 4 / 4 |
| 1194 | `IS_SHAMAN_IN_AREA` | team, field, field, var_field | 0 / 0 |
| 1195 | `FORCE_TOOLTIP` | field, field, field, field | 0 / 0 |
| 1196 | `SET_DEFENCE_RADIUS` | field | 24 / 24 |
| 1197 | `MARVELLOUS_HOUSE_DEATH` | - | 1 / 1 |
| 1198 | `CALL_TO_ARMS` | - | 1 / 1 |
| 1199 | `DELETE_SMOKE_STUFF` | field, field, field | 6 / 1 |
| 1200 | `SET_TIMER_GOING` | field | 3 / 3 |
| 1201 | `REMOVE_TIMER` | - | 3 / 3 |
| 1202 | `HAS_TIMER_REACHED_ZERO` | var_field | 3 / 3 |
| 1203 | `START_REINC_NOW` | - | 0 / 0 |
| 1204 | `TURN_PUSH` | on_off | 1 / 1 |
| 1205 | `FLYBY_CREATE_NEW` | - | 30 / 14 |
| 1206 | `FLYBY_START` | - | 33 / 17 |
| 1207 | `FLYBY_STOP` | - | 0 / 0 |
| 1208 | `FLYBY_ALLOW_INTERRUPT` | on_off | 22 / 17 |
| 1209 | `FLYBY_SET_EVENT_POS` | field, field, field, field | 105 / 17 |
| 1210 | `FLYBY_SET_EVENT_ANGLE` | field, field, field | 119 / 17 |
| 1211 | `FLYBY_SET_EVENT_ZOOM` | field, field, field | 110 / 17 |
| 1212 | `FLYBY_SET_EVENT_INT_POINT` | field, field, field, field | 0 / 0 |
| 1213 | `FLYBY_SET_EVENT_TOOLTIP` | field, field, field, field, field | 15 / 5 |
| 1214 | `FLYBY_SET_END_TARGET` | field, field, field, field | 21 / 17 |
| 1215 | `FLYBY_SET_MESSAGE` | field, field | 0 / 0 |
| 1216 | `KILL_TEAM_IN_AREA` | field, field, field | 1 / 1 |
| 1217 | `CLEAR_ALL_MSG` | - | 6 / 1 |
| 1218 | `SET_MSG_ID` | field | 0 / 0 |
| 1219 | `GET_MSG_ID` | var_field | 0 / 0 |
| 1220 | `KILL_ALL_MSG_ID` | field | 0 / 0 |
| 1221 | `GIVE_UP_AND_SULK` | on_off | 44 / 44 |
| 1222 | `AUTO_MESSAGES` | on_off | 2 / 2 |
| 1223 | `IS_PRISON_ON_LEVEL` | var_field | 1 / 1 |

### Parameter keywords
| Value | Text | Uses |
|---|---|---|
| 1058 | `COUNT_WILD` | 9 / 5 |
| 1070 | `ATTACK_MARKER` | 105 / 28 |
| 1071 | `ATTACK_BUILDING` | 289 / 42 |
| 1072 | `ATTACK_PERSON` | 32 / 14 |
| 1078 | `ATTACK_NORMAL` | 225 / 43 |
| 1079 | `ATTACK_BY_BOAT` | 87 / 22 |
| 1080 | `ATTACK_BY_BALLOON` | 22 / 7 |
| 1087 | `GUARD_NORMAL` | 6 / 3 |
| 1088 | `GUARD_WITH_GHOSTS` | 0 / 0 |
| 1099 | `SPELL_TYPE` | 11 / 9 |
| 1100 | `BUILDING_TYPE` | 0 / 0 |
| 1104 | `BOAT_TYPE` | 20 / 7 |
| 1105 | `BALLOON_TYPE` | 0 / 0 |
| 1118 | `BLUE` | 448 / 47 |
| 1119 | `RED` | 73 / 25 |
| 1120 | `YELLOW` | 54 / 19 |
| 1121 | `GREEN` | 45 / 16 |

### Defined, never used (and refused by the editor's compiler)
| Value | Text |
|---|---|
| 1049 | `STATE_SHAMAN_DEFEND` |
| 1052 | `SPARE5` |
| 1053 | `SPARE6` |
| 1054 | `SPARE7` |
| 1055 | `SPARE8` |
| 1056 | `SPARE9` |
| 1057 | `SPARE10` |
| 1060 | `ATTACK_BLUE` |
| 1061 | `ATTACK_RED` |
| 1062 | `ATTACK_YELLOW` |
| 1063 | `ATTACK_GREEN` |

## What the commands do [wiki]
Shared conventions:
- Positions are `x z` half cells (0..255 on the 128-cell map: 256 world units each, as flybys and message zooms
  read them; the tutorial names the same spot in `ZOOM_TO` and `PUT_PERSON_IN_DT`). Radii are in cells [guess].
- Directions: the wiki gives 0 north, 500 east, 1000 south, 1500 west. Those look like approximate quarters of
  the engine's 2048 per turn (level-format.md), but the scale is unverified.
- Markers are indices into the level header's `Markers[256]`, and `-1` means none.
- A team is a keyword or a number with blue 0, red 1, yellow 2, green 3. "Blue" always means the human player.
- Text arguments are string indices into `language/lang00.dat`.
- `?` marks what the wiki lists as unknown ("Incomplete Knowledge").

### States (`DO STATE_x ON|OFF`)
Internal names are Reincarnated's `CP_AT_TYPE_*` [lua]. States marked "-" have no description in the wiki, so
their meaning only comes from their name.

**Implementation status** (`crate::ai::state::bit_for`, `ai_script.rs`): every token in this table is parsed and
stored as a per-tribe bit (`NativeAi`'s own bitset, `ai_set_state`). Read by the native engine: `CONSTRUCT_BUILDING`,
`FETCH_WOOD`, `SHAMAN_GET_WILDS`, `HOUSE_A_PERSON`, `BRING_NEW_PEOPLE_BACK`, `TRAIN_PEOPLE`, `POPULATE_DRUM_TOWER`,
`DEFEND`, `DEFEND_BASE`, `PREACH`, `SUPER_DEFEND` (`FIREWARRIOR_DEFEND`), `BUILD_VEHICLE`, `FETCH_LOST_VEHICLE`,
`FETCH_FAR_VEHICLE` and `AUTO_ATTACK`; `FETCH_LOST_PEOPLE` and `SABOTAGE` are not implemented.

**The goal sweep** (`tend_native_ai`, `ai_sweep.rs`; rev/ai.md "The goal sweep's order" [exe]): every 64 turns a
tribe, the base watch's spare defence first (`ai_spare_defence`), then construction, then ten goals in a rotating
order (get wildmen, train, build vehicle, house a person, fetch lost people, fetch lost vehicle, fetch far vehicle,
sabotage, populate drum tower, fetch wood at first), up to the first that acts; bringing new people back only when
none did. Every goal asked counts one call; after each sweep one bubble pass moves a goal ahead of the one before
it when asked strictly less often, so the least asked drift first. Not modelled: the 10 task slots (ours run
whatever is asked).

| Token | Internal | Effect when ON |
|---|---|---|
| 1028 | 0 `CONSTRUCT_BUILDING` | - (build the base: huts up to `INT_ATTR_HOUSE_PERCENTAGE` places, at most `MAX_BUILDINGS_ON_GO` at once) |
| 1029 | 1 `FETCH_WOOD` | [exe] native task 1: up to 2 braves cut wood at the nearest tree on a spiral and drop it as piles at a place; queued by a build site whose stage has not moved for about 200 turns (delivered to the site), and on the slow sweep while `EXTRA_WOOD_COLLECTION` is ON (delivered to the AI home point, trees within `SET_WOOD_COLLECTION_RADII`); at most 2 at once (rev/ai.md "Wood, housing, converts and spare defenders (tasks 1, 3, 5, 15)"). Ours (`ai_wood.rs`): the same, 40 spiral cells a turn; the sweep's caller after housing, a stalled site's watched every turn (any stage change resets it, 200 turns); the party cuts a tree with wood or picks up a piece there, then walks to the destination and puts the load down there as idle braves do (`Order::CutTree`/`PickUp`, then a queued move) [ours: the original's drop order] |
| 1030 | 2 `MED_MAN_GET_WILD_PEEPS` | shaman converts wildmen within `SET_BASE_RADIUS` of `SET_BASE_MARKER` (default: the reincarnation site, "we think"). [exe] It enables the native get-wildmen task (task 2), queued while a wildman exists on the map: the shaman, if at rest, walks to a target (`CONVERT_AT_MARKER`'s cell once, else a search round home, not traced), drifts to the densest wildmen and casts Convert in range (rev/ai.md "Rally, preach and convert at a marker (tasks 25, 11, 2)") |
| 1031 | 3 `HOUSE_A_PERSON` | [exe] native task 3: on the slow sweep, the first homeless person at rest (not the shaman) is sent into the nearest small or medium hut within 10 cells, one with a single place left first (else a large or far hut); with none homeless, a lone occupant of a small or medium hut, or one in a large hut, is moved the same way (rev/ai.md "Wood, housing, converts and spare defenders (tasks 1, 3, 5, 15)"). Ours (`ai_house.rs`, `ai_house_a_person`): the same on the native sweep after training, one person a sweep, sent in by `Order::Enter` (housed ones brought out first); not the braves-only global flag; independent of `tend_auto_housing`, the brave's own idle search; ours passes over whoever has no way to it on foot (another island), who would only stand stranded [ours: not traced] |
| 1032 | 4 `SEND_GHOSTS` | - |
| 1033 | 5 `BRING_NEW_PEOPLE_BACK` | [exe] native task 5, the sweep's last resort: every freshly converted person (Convert spell or sermon) walks to the AI home point (rev/ai.md "Wood, housing, converts and spare defenders (tasks 1, 3, 5, 15)"). Ours (`ai_converts.rs`): new converts carry `Unit::fresh`; the native sweep sends them home after construction, training and housing, clearing it; without the state, and for the player, `tend_converts` clears it after 256 idle turns, the person walking to its tribe's nearest drum tower door, or its site, when 16 or more cells away |
| 1034 | 6 `TRAIN_PEOPLE` | - (train up to the `INT_ATTR_PREF_*_PEOPLE` counts, replacing losses) |
| 1035 | 7 `POPULATE_DRUM_TOWER` | [exe] native task 7: on the slow goal sweep, the first own drum tower that is empty, or (while the tribe has firewarriors) held by a non-firewarrior, gets the nearest firewarrior or preacher; a brave, warrior or spy inside is put out first; a tower held by a preacher or the shaman is left as it is; one tower at a time (rev/ai.md "Rally details, the wildmen task's start check, the drum tower garrison, the flyby tooltip"). Ours (`ai_garrison.rs`, `ai_man_tower`): the same, as a goal of the native sweep (rev/ai.md "The goal sweep's order"), the nearest by the computer's worker pick (`ai_pick_one`, housed ones too, not from a training hut); ours passes over whoever has no way to it on foot (another island), who would only stand stranded [ours: not traced] |
| 1036 | 8 `DEFEND` | every follower not at a marker or in a hut defends the shaman |
| 1037 | 9 `DEFEND_BASE` | 8 warriors and firewarriors circle the reincarnation site, losses not replaced; needs 1043 ON and `INT_ATTR_USE_PREACHER_FOR_DEFENCE` != 0 |
| 1038 | 10 `SPELL_DEFENCE` | `x z ON`: where the shaman is stationed (rev/buildings.md "Training speed and shaman stationing"). Ours (`ai_station.rs`): each turn one of 9 cells round the point (its own, then the square round it, our order) is searched for an own finished drum tower she can reach; she goes in, the first occupant out if it is full; with none after the 9th, she walks to the first reachable of them. Only while she is free (`ai_free_shaman`) and no get-wildmen task runs; the search restarts every 256 turns |
| 1039 | 11 `PREACH` | needed by `PREACH_AT_MARKER`, and lets the AI send idle preachers to preach at random spots near home when `INT_ATTR_USE_PREACHER_FOR_DEFENCE` != 0 [exe] (native task 11, rev/ai.md "Rally, preach and convert at a marker (tasks 25, 11, 2)"). Ours (`GameMap::ai_preacher_patrol`): on the native sweep, the other half of the spare defender's roll (task 15, `ai_spare_defence`), the preacher task 11 would take (first within 9 cells, else nearest) walks to a random plain-land cell within twice its farthest building's distance of home (24 cells with none; 23 tries), never while an intruder is in its base watch |
| 1040-1042 | 12-14 `BUILD_WALLS`, `SABOTAGE`, `SPELL_OFFENSIVE` | unused or one use |
| 1043 | 15 `SUPER_DEFEND` | spelled `FIREWARRIOR_DEFEND` in scripts. [exe] native task 15: on a quiet base-watch pass (task 9, so `DEFEND_BASE` must be ON) with `INT_ATTR_USE_PREACHER_FOR_DEFENCE` != 0, half the time (the other half is the preacher of 1039), one warrior or firewarrior is posted on a guard ring at a random point near home inside the settlement area, while fewer than half of them stand on one (rev/ai.md "Wood, housing, converts and spare defenders (tasks 1, 3, 5, 15)"). Ours (`ai_spare_defence`, `ai_post_defender`): the same gates and roll on the native sweep [guess: every 64 turns, ours has no separate base-watch pass]; the point is home plus a random offset of up to (settlement radius - `DEFENSE_RAD_INCR`) cells per axis (3 when that is 0), then the first of 23 spiral cells on plain walkable land inside the settlement area; the nearest free warrior or firewarrior (`ai_pick_one`, none from a building) stands guard there on a ring (`GameMap::guard_cells`) |
| 1044 | 16 `BUILD_VEHICLE` | [exe] native task 16: on the slow goal sweep, a random vehicle kind among those whose hut the tribe has and may build, with `PEOPLE_PER_BOAT`/`_BALLOON` non-zero and at most population / that value of its vehicles owned; its first empty finished hut is filled with the nearest braves, who go in; the hut then makes one vehicle and puts its crew out (rev/vehicles.md "Building vehicles: STATE_BUILD_VEHICLE (task 16)"). Ours (`ai_vehicles.rs`, `tend_ai_vehicle_huts`): the same, as a goal of the native sweep (rev/ai.md "The goal sweep's order"), the braves by the computer's worker pick (`ai_pick`), going in with `Order::Enter` as a player's crew; a hut whose kind is no longer wanted puts its crew out [ours] |
| 1045-1047 | 17-19 `FETCH_LOST_PEOPLE`, `FETCH_LOST_VEHICLE`, `FETCH_FAR_VEHICLE` | [exe] switch native tasks 17, 18, 19 (rev/vehicles.md "The STATE_* bits are the native tasks' own switches"); 18 puts the person nearest home aboard an empty vehicle left away from home, 19 drives a crewed vehicle idle away from home back to the base, and both empty or prefer vehicles by `INT_ATTR_PREF_BOAT_DRIVERS`/`_BALLOON_DRIVERS` (rev/vehicles.md "FETCH_LOST_VEHICLE (task 18, 0x4CA320)", "FETCH_FAR_VEHICLE (task 19, 0x4CAAC0)"). Ours (`ai_fetch.rs`): 17 not implemented. 18 (`tend_ai_fetch_lost`): a run starts as a goal of the native sweep (`ai_fetch_lost_vehicle`, rev/ai.md "The goal sweep's order") and takes the lost vehicles one after another (empty, resting, its own or an unallied tribe's, not parked by home: none of the 8 cells round it in the settlement area; of a class short of `PREF_*_DRIVERS` crews or not brought home by 19), each tried once a run: the person nearest home (`ai_pick_one`, any kind, housed too) boards it when he can walk straight to ring 2 of the spiral round it (a cell-by-cell step test, not a route; the ground only [guess]), else he boards a ferry: the first vehicle carrying someone of the tribe, at rest, free, with a seat left (none: it is skipped); aboard he drives it towards the lost vehicle and hops across within 568 on both axes (`GameMap::hop`), its crew staying aboard and it stopping there (rev/vehicles.md "The ferry trip" [exe]); he gives up if the ferry moves 10 half cells before he reaches it. Done once he is aboard the lost vehicle, at rest ashore, gone or after 600 turns (then stopped). 19 (`tend_ai_fetch_far`): every 16 turns ((tribe x 2 + turn + 3) & 15 == 0) the first vehicle at rest away from home with a driver of the tribe, not brought home or passed on, is driven back: a boat to 3 to 5 cells out of its boat hut's door side (the home point with no hut or more crewed boats than `PREF_BOAT_DRIVERS`, by `move_vehicle`'s own route [ours: the original's route waypoint not traced]) and marked brought home; a balloon to the first free cell of the 3 x 3 round the home point, emptied there (riders walk home) with more crewed balloons than `PREF_BALLOON_DRIVERS`; one within 10 cells of it is passed on (emptied at once in that case) |
| 1048 | 20 `AUTO_ATTACK` | `ATTACK` does nothing while this is OFF |
| 1049 | 21 `MED_MAN_DEFEND` | spelled `STATE_SHAMAN_DEFEND`, refused by the compiler |
| 1050, 1051 | 22 `FLATTEN_BASE`, 23 `BUILD_OUTER_DEFENCES` | - |

Internal states 24-28 (`GUARD_AT_MARKER`, `SEND_ALL_TO_MARKER`, `PRAY_AT_HEAD`, `BOAT_PATROL`, `DEFEND_SHAMEN`)
have no token [exe: for 0-20 the internal number IS the native task the bit switches, rev/vehicles.md "The
STATE_* bits are the native tasks' own switches"]: these are NOT extra bits of the `STATE_*` flags word above (that word only ever covers bits 0-23,
one per `DO STATE_x ON|OFF` token) but a completely separate numbering space, the native AI's own internal
task-queue type ids, which merely happen to share digits 24-28 [exe] (rev/ai.md "Native AI"). Each has
its own dedicated `DO` command that enqueues that exact task type directly, with no `STATE_*` flags-word write at
all - exactly like `DO ATTACK` already enqueues its own task type (20) directly:
`GUARD_AT_MARKER`/`GUARD_BETWEEN_MARKERS` -> task 24 (shared with `SET_MARKER_ENTRY`/`MARKER_ENTRIES`, see
"Markers, guards and the base"), `SEND_ALL_PEOPLE_TO_MARKER` -> task 25, `VEHICLE_PATROL` -> task 27,
`DEFEND_SHAMEN` -> task 28 (confirmed 2026-12-13: its "training quotas" were the `AWAY_*` shares) and
`PRAY_AT_HEAD` -> task 26 (settled 2026-12-29: nothing else queues it; rev/ai.md "PRAY_AT_HEAD (task 26)").

Other ON/OFF switches:
- `SET_REINCARNATION`: this AI gets a reincarnation site at the start. `SET_NO_BLUE_REINC` is the human
  equivalent, so the shaman's death ends the game.
- `GIVE_UP_AND_SULK`: not literally "everyone guards the shaman" [exe] - **the wiki's claim is debunked**. ON sets
  a generic per-tribe "force success" switch - the same flag the engine checks elsewhere to force a
  preacher-conversion roll to succeed, and to force level-script-dictated outcomes, not a dedicated surrender flag
  - and calls one more function (`0x41CA10`, `fn(tribe)`), since traced to completion; OFF just clears the switch.
  `0x41CA10` contains **no order reassignment, movement command, group formation or retreat of any kind** - instead
  it's a one-shot per-tribe cleanup/punishment sweep: forcibly disembarks every non-shaman follower from any
  vehicle (boat/balloon) they're riding **(implemented: `GameMap::ai_force_off_vehicles`, `vehicle.rs`)**; rerolls
  the life of the tribe's own Angels of Death down to a random 32-95 (out of a base 10 000), crippling rather than
  removing them **(implemented: `GameMap::ai_cripple_angels_of_death`, `angel_of_death.rs`)**; re-times (replaces
  wholesale with `8 + rand(0..63)`, uniform in `[8, 71]` steps, confirmed - rev/README.md) the
  hypnotism-revert countdown of any unit this tribe currently holds hypnotised **(implemented:
  `GameMap::ai_shorten_hypnotism`, `hypnotism.rs`, `status::GIVEUP_HYPNO_BASIS`/`_RANGE_MIN`/`_RANGE_MAX`)**;
  deletes the tribe's own ghost units outright; reveals/reverts any of the tribe's own currently-disguised spies;
  and force-tears-down the tribe's own in-progress "soul convert 2" conversion-coordinator instances. **Implemented,
  all six effects** (`GameMap::ai_set_give_up_and_sulk`'s own `ai_give_up_sweep`, `ai.rs`; the spies'
  disguises dropped: units.md "Spies"; the conversion abort frees everyone listening to one of the tribe's
  preachers, `ai_abort_conversions`, as a sermon ending does), plus the
  force-success switch itself: `ai::NativeAi::give_up_and_sulk` (`ai_script.rs`'s `do_call`), read by
  `sermon::tend_sermons` to bypass the `MAX_POPULATION` cap on a successful conversion roll.
  - 44/58 base scripts turn this on as a last-resort "losing badly" branch (58/58 counting the Undiscovered
    Worlds expansion's own `cpscr` files gives 61 call sites total across all `.dat` files checked). **Every
    single one of those 61 calls is gated by the same two reused condition templates**
    (`pop3-rev` session, checked programmatically against the real `cpscrNNN.dat` files via
    `pop3-ai-script`'s own parser): `INT_MY_NUM_PEOPLE < 8 AND INT_MY_NUM_KILLED_BY_HUMAN > 10` (human-player
    levels) or `INT_MY_NUM_PEOPLE < 8 AND INT_MY_NUM_KILLED_BY_BLUE > 5` (AI-vs-AI levels), each inside an
    `EVERY 64 ...`-ish periodic block - i.e. this is boilerplate the level-script authors/compiler reused
    virtually everywhere, not a bespoke per-level condition. **No script anywhere in that set ever places a `DO
    ATTACK` in the same conditional block as its `GIVE_UP_AND_SULK` call** - the "desperate last-stand attack
    when badly outnumbered" pattern seen in `cpscr010` (level 1's `EVERY 256 175` block, see "Worked example"
    above) is a wholly separate, unrelated piece of script logic (that script doesn't call `GIVE_UP_AND_SULK` at
    all) using its own independent threshold (`INT_BLUE_PEOPLE > 2 * INT_MY_NUM_PEOPLE`, not `NUM_PEOPLE < 8`).
    So the two "give up" behaviours players may have observed - a population/kill-count-triggered engine cleanup
    sweep, and a separate, level-authored all-in suicide charge - are never the same trigger or the same code
    path, and nothing here produces a retreat-to-shaman order either way. **Implemented**: both condition
    templates now evaluate correctly - `GameMap::kills[killer][victim]`, a per-tribe-pair running total kept
    current by `GameMap::apply_event`'s `WorldEvent::Damage` handling (every kill, not just melee), backs the
    whole `INT_*_KILLED_BY_*` family (`ScriptEnv::kill_count`, `ai_script.rs`) - `INT_MY_NUM_KILLED_BY_HUMAN`
    reads the same cell as `INT_MY_NUM_KILLED_BY_BLUE` (blue is always human), so the two templates above are
    confirmed to be the same underlying check either way. The per-colour headcounts (`INT_BLUE_PEOPLE` etc.,
    used by `cpscr010`'s own threshold below) are backed too (`ScriptEnv::color_headcount`).
- `FLYBY_ALLOW_INTERRUPT`: the player can skip flybys.
- No meaning in the wiki: `SET_BUCKET_USAGE`, `SET_AUTO_BUILD`, `SET_AUTO_HOUSE`, `EXTRA_WOOD_COLLECTION` and
  `TURN_PUSH`. `SET_AUTO_BUILD`, `SET_AUTO_HOUSE` and `TURN_PUSH` are now traced (rev/ai.md "Global idle and push
  switches"): each sets (OFF) or clears (ON) one bit of a single game-wide flag word, for every tribe at once,
  computer tribes included. `EXTRA_WOOD_COLLECTION` [exe] is per tribe instead (ON sets `tribe+0x596` bit
  0x20000, OFF clears it): it lets the native sweep send wood parties to the AI home point (task 1, needs
  `STATE_FETCH_WOOD` too; rev/ai.md "Wood, housing, converts and spare defenders (tasks 1, 3, 5, 15)"); ours:
  `ai_wood::Wood::extra`.
  `TURN_PUSH OFF` stops all pushing in fights (`GameMap::no_push`, combat.md "Challenge"), as ours does.
  `SET_AUTO_BUILD OFF` stops every idle brave of every tribe joining a plan on its own (huts-and-training.md
  rule 8); `SET_AUTO_HOUSE OFF` stops every hut's door pull (rule 3). Neither touches a computer tribe's own
  search for a house. Ours does the same (`GameMap::auto_work`/`auto_housing`, one game-wide flag each). The
  tutorial turns both off at its start and auto-build back on once the player's hut plan has stood a while with
  nobody working on it.
- `AUTO_MESSAGES OFF` turns the script's messages off (traced in the exe): every later `CREATE_MSG_*`,
  `OPEN_DIALOG`, `DISABLE_USER_INPUTS` and `ENABLE_USER_INPUTS` does nothing until `AUTO_MESSAGES ON` or the next
  level. cpscr058 and cpscr059 use it right after their last message. rev/ui.md "Messages: icons and the
  message dialog".

### Attacks and spells
- `ATTACK team num target_type model damage spell1 spell2 spell3 attack_type bring_back m1 m2 m3`. Requires
  `STATE_AUTO_ATTACK ON` and `INT_ATTR_MAX_ATTACKS` > 0 (0 ignores every attack; the tutorial uses 999).
  - Who goes: up to `num` idle or housed followers (never guards or patrols), weighted by the
    `INT_ATTR_AWAY_*` shares. The shaman joins only if `INT_ATTR_AWAY_SHAMAN` > 0. `num` 0 sends the shaman
    alone.
  - Sequence: the force gathers at the reincarnation site, or at the main drum tower if
    `SET_DRUM_TOWER_POS` was used, unless `INT_ATTR_DONT_GROUP_AT_DT` is set. It leaves, regroups at `m1`
    because units walk at different speeds, then attacks. [exe] The task recruits, one type per tick, each type's
    share of `num`, the nearest people first, then any type for the rest, and sets off as soon as anyone was
    recruited, not once the full number is met (a smaller force attacks sooner); no test of
    `INT_ATTR_DONT_GROUP_AT_DT` was found in the gathering. The group then moves together, the stragglers are
    re-ordered until it has regrouped, and only then do the attack orders go out (rev/ai.md "ATTACK,
    PUT_PERSON_IN_DT and the vehicle tasks").
  - `target_type`:
    - `ATTACK_MARKER`: `model` is a marker index, and the force fights whatever is there. **Implemented**
      (`ai::AttackGoal::Marker`, `GameMap::ai_attack_target`): our own reading of "whatever is there" is the
      target tribe's own unit nearest the marker's cell, not traced against the exe beyond that.
    - `ATTACK_BUILDING`: `model` is a building, or `INT_NO_SPECIFIC_BUILDING` for the nearest one. The force
      fights the occupants, then dismantles the building.
    - `ATTACK_PERSON`: in practice always the enemy shaman (`INT_TARGET_SHAMAN`).
  - `damage` is 0..999: how much damage to deal before withdrawing. 999 means to the death. [exe] It is a kill
    score, not hit points: each person killed by a member of the force (melee or firewarrior shot) adds
    its type's value (brave 1, warrior, preacher and spy 2, firewarrior 3, shaman 5, wildman 0), and the force
    retreats home (result 52) once the score reaches `damage`; spell kills and building damage do not count
    (rev/vehicles.md "The attack's damage budget (task record +0x3A)"). Ours the same (`GameMap::ai_credit_kill`,
    `ai::kill_value`: a kill by a blow or a bolt, `WorldEvent::Damage::by`, credits the sortie that took the
    killer).
  - Spells: `spell1` is cast at `m1` toward `m2` when both are set, otherwise at the target. `spell2` and
    `spell3` are cast at the target, each once. Use `INT_NO_SPECIFIC_SPELL` when the shaman is not involved.
    Without charged spells she turns back at `m1`.
  - `attack_type` is `ATTACK_NORMAL`, `ATTACK_BY_BOAT` or `ATTACK_BY_BALLOON` (check that the vehicles exist
    first). [exe] The attack needs `ceil(force / seats)` ready vehicles of that kind when it starts; with fewer it
    is dropped (result 6), it does not wait for more or ask for any. Empty ones get the nearest brave aboard, the
    fleet moves as a group, and on arrival the riders get the same attack orders as on land (rev/ai.md "ATTACK,
    PUT_PERSON_IN_DT and the vehicle tasks"). `bring_back` (0/1) returns the vehicles. `m3` is skipped by the
    original's parser and never read [exe]. Ours (`ai_vehicles.rs`
    `Voyage`, `ai_embark`): with fewer parked vehicles of that kind than ceil(`num` / seats) (a seat fewer each
    with `bring_back`) the attack is dropped, code 6, nobody going; else all of them are claimed, riders already
    aboard put off but one kept as pilot with `bring_back`, an empty one's pilot the brave nearest home
    (`ai_pick_one`), picked before the force; nobody to send, code 4. The force (at most the seats claimed)
    boards, the first vehicle filled first, riders and pilots boarding again when a vehicle drifted out of reach;
    once all are aboard or after 30 s [guess] the sortie is recorded with every rider, those ashore attack on foot,
    and the vehicles carrying riders go to `m1`'s free cells (`WAYPOINT_WAIT`, 1800 turns, to stop there; balloons
    empty there with `EMPTY_AT_WAYPOINT`); then every rider gets its attack order, those aboard staying aboard
    (rev/vehicles.md "Vehicle passengers given an order", measured on level 18): the vehicle takes them towards the
    target, a balloon's riders getting off within 1040 of it, a boat's once it stops by the shore, then attacking on
    foot (vehicles.md, `tend_riders`); a firewarrior fights from the vehicle. The pilots stay aboard;
    only the retreat (code 52) drives them home (`ai_pilots_home`). Riders still aboard after another 30 s go home
    with their vehicle [ours]. Not done: the boat hut's water check.
    [exe] (rev/vehicles.md "ATTACK_BY_BOAT / ATTACK_BY_BALLOON (task 20's vehicle part, 0x4CCEB0)"): only the
    type-1 boat or type-3 balloon; too few owned of it drops the attack (code 6). `bring_back` keeps one seat per
    vehicle for a pilot (a brave), who boards first and stays out of the fight; only a retreat (code 52: `damage`
    reached, `RETREAT_VALUE`, or base under attack with `BASE_UNDER_ATTACK_RETREAT`) sends everyone, pilots
    included, home. The force boards the claimed vehicles (one per free seat), the drivers go to the free cells
    round `m1` when set, then the force gets its attack orders while aboard: each rider gets off as its order
    starts, where the vehicle offers a way out. A balloon empties at `m1` only with `EMPTY_AT_WAYPOINT`, which
    (like `DONT_USE_BOATS` and `DONT_GROUP_AT_DT`) `ATTACK` reads once and resets to 0.
  - In Lua, `ATTACK` returns a value [lua]. In scripts, `SET_ATTACK_VARIABLE $v` names the user variable `ATTACK`
    writes its result to (0 until set, per script): 0 queued, 1 at the attack cap, 2 no free task slot, 3 no target
    (rev/ai.md "AI script opcodes: buckets, NAV_CHECK, one-shots, head triggers, flyby end"). [exe] The setting
    stays until the next `SET_ATTACK_VARIABLE`, and the attack overwrites the 0 later, as it runs: 6 not enough
    vehicles, 4 nobody to send by vehicle, 51 nobody left able to attack (dropped), 52 retreated home (`damage`
    reached, 32 re-targets, `RETREAT_VALUE` or base under attack), 5 ended, only over a 0 still there (rev/ai.md "ATTACK,
    PUT_PERSON_IN_DT and the vehicle tasks"). Ours
    (`Interpreter::attack_var`, `ai::AttackResult`; later `ai::attack_code`, `GameMap::ai_report`, each attack
    keeping the variable set when it started): 1 also when `STATE_AUTO_ATTACK` is off [guess]; never 2; 52 only on the
    kill score, 51 when its force is gone, 5 when its target is.
- `NAV_CHECK team target_type model remember $v`: 1 if attackers can reach the target. The tutorial recommends
  calling it before `ATTACK`. [exe] It resolves the target (a building of that model, else a random building of the
  team; the shaman for `ATTACK_PERSON`; a marker); `$v` is -1 with no target or no own unit near the source, 1 if a
  route step towards it succeeds, else 0; with `remember` (0 in the examples) and 1, the next `ATTACK` takes that
  target instead of choosing, once (rev/ai.md "AI script opcodes: buckets, NAV_CHECK, one-shots, head triggers,
  flyby end"). **Implemented** (`ai_nav::GameMap::ai_nav_check`): the source is the attack's gathering point, else
  the home point; the own person nearest it within 16 cells [guess] walks there if any route reaches the target's
  cell or one next to it (ours checks the whole walk, not one step [guess]); the fallback building is the nearest,
  not a random one [ours]; a marker's remembered target is the unit an `ATTACK` there would take; a remembered
  target dead by the `ATTACK` is dropped.
- `SPELL_ATTACK spell marker direction`: queues one errand for the tribe's shaman: she walks to the marker, casts
  the spell there once it is in range, then walks home. Dropped when the tribe already has one under way, when
  the spell is neither charged (a charge, a one-shot, free spells) nor affordable from the tribe's mana, or when
  all its task slots are busy. `direction` has no effect (stored, never read). Level 10's computer erodes the
  player's start island this way (rev/ai.md "SPELL_ATTACK and GET_SPELLS_CAST: scripted casts at a marker
  (level 10's erosion)"). **Implemented** (`GameMap::ai_spell_attack`, `tend_ai_spell_attacks`): the errand is
  dropped the same way (ours has no task slots to fill; "affordable" is a charge, as ours always pays spells in
  charges); `Command::Cast` aimed at the marker (`Spell::aimed`, from her position) walks her into range; she is
  sent again if her walk stops short while the spell is still charged (not while she is in a fight: she fights it
  out first [ours]), the errand given up once it is not, or
  with her death; once the cast is counted (`GET_SPELLS_CAST`'s count) and her cast is over she walks to the
  home point (`ai_home`, "SET_BASE_MARKER" below). While it is under way her `SET_SPELL_ENTRY` casts wait [ours]. Out of range she first waits 8 turns (3 then 5 in the original). Not modelled: the camera notice at
  the marker, and that the original walks her onto the marker's cell itself, where ours stops once in range.
- `SET_SPELL_ENTRY entry spell mana frequency min_people base`: slot `entry` (from 0) of the shaman's
  automatic spells.
  - `mana` is normally `INT_M_SPELL_x_COST`.
  - She casts when at least `min_people` enemies, shaman included, are in range.
  - `base` 1 means only inside the base, 0 only outside. Lua names it `base_spell`.
  - `frequency` is unknown (?).
- `SET_BUCKET_COUNT_FOR_SPELL spell n` (1502 uses) and `SET_BUCKET_USAGE ON|OFF`: a per-spell "recent casts"
  bucket (rev/ai.md "AI script opcodes: buckets, NAV_CHECK, one-shots, head triggers, flyby end"). With usage on,
  each cast of the spell fills one, up to its most charges (`SP_1_OFF_MAX`); one drains every `n * 64` turns
  (`n` 1 by default); while it is full the AI may not cast the spell. Off by default. cpscr021 (level 7's
  red/yellow) rescales all 16 non-hidden spells' counts by population band every 90 turns. **Implemented**
  (`ai_bucket::Buckets` on `NativeAi`, filled by every cast the tribe releases, drained by `tend_ai_buckets` at
  the start of the computer tribes' turn): checked by the `SET_SPELL_ENTRY` casts, the targeted casts and the
  counter-attack's Blast (`ai_cast_at`) and `SPELL_ATTACK`.
- `IS_SHAMAN_AVAILABLE_FOR_ATTACK $v`: 1 if the shaman can cast.
- `I_HAVE_ONE_SHOT SPELL_TYPE spell $v`: 1 if she holds a one-shot charge of the spell. `BUILDING_TYPE b`: 1 only
  while a building one-shot is held, from a "once" discovery, used up when placed (rev/ai.md "AI script opcodes:
  buckets, NAV_CHECK, one-shots, head triggers, flyby end"). **Implemented**: a totem's "once" building discovery
  is `Reward::OneShotBuilding`, held in `BuildBook::give_once` (the kind available until placed, then back to what it
  was, `BuildBook::placed` from `place_building`).
- `GET_SPELLS_CAST team spell $v` and `GET_NUM_ONE_OFF_SPELLS team spell $v`: casts so far, and one-shot
  charges held. **Implemented**: `GET_NUM_ONE_OFF_SPELLS` (`ai_script.rs` `one_shots_held`, the tutorial's Blast
  and Lightning lessons) and `GET_SPELLS_CAST` (`GameMap::casts`, a `CastCount` per tribe): every cast of that
  spell by that tribe since the level started, the player's own included, AI or not, worship rewards too; a byte
  each, wrapping after 255 (same rev/ai.md section).
- `DEFEND_SHAMEN n` sends `n` followers to guard the shaman, like the player's G key: split by type with the
  `AWAY_*` shares (n x share / 100, then any type to make up n), one request at a time.
  `SEND_SHAMEN_DEFENDERS_HOME` sends every one of the tribe's guards home (the first AI building site, else the
  start point). **Implemented** (`GameMap::ai_defend_shaman`, `ai_send_shaman_defenders_home`): the shares filled in
  the order brave, warrior, preacher, spy, firewarrior, each the nearest the shaman first (`ai_recruit`, the
  computer's worker pick); nothing when fewer than `n` are free [guess]; sent at once with `Order::Guard` (no held wait, so no second request to drop); home is `ai_home`.
- The six `[DONT_]TARGET_*` commands switch on or off targeted casts by the computer's own shaman, every
  4 x `SHAMEN_BLAST` turns: `TARGET_BLUE_SHAMAN` Lightning at the target tribe's shaman in range,
  `TARGET_BLUE_DRUM_TOWERS` Lightning at its first drum tower garrisoned by a firewarrior or preacher,
  `TARGET_FIREWARRIORS` a Blast near her after a firewarrior shot hit her (needs mana > Blast cost + 50 000).
  `TARGET_PLAYER_DT_AND_S team` changes the target tribe (blue by default). With `SHAMEN_BLAST` 0, the default,
  nothing happens, hence "no effect in testing" (rev/ai.md "Shaman targeting, guards and the base marker").
  **Implemented** (`GameMap::ai_shaman_targeting`, every turn before the `SET_SPELL_ENTRY` slots, and
  `ai_blast_intruder` in the counter-attack), with the fight Blast on her own cell every period: a firewarrior's
  shot sets the hit flag (`firebolt::bolt_hit`, the computer tribes' shamans only); "charged or affordable" is a
  charge, as ours pays spells in charges; "in a fight" is our `Action::Fighting`; a tower's "first garrison
  slot" is the first unit found inside. Each checks the recent-casts bucket (`SET_BUCKET_USAGE` above).

### Markers, guards and the base [exe]
Confirmed against the exe; the full trace is in rev/ai.md ("PopScript's marker/guard commands,
confirmed as task 24").

- `SET_MARKER_ENTRY entry m1 m2 braves warriors firewarriors preachers` is pure definition, not activation: it
  only writes into a flat per-tribe table of 4 slots (one per `entry`, 0-3), 8 bytes each - `m1`, `m2` (marker
  indices, `-1`/unused as a byte sentinel) and the 4 troop-type counts, each silently clamped to 0-100 by the
  engine. No task or behaviour starts until `MARKER_ENTRIES` activates it.
- `MARKER_ENTRIES e1 e2 e3 e4` is the activation step, and spawns exactly one native guard/patrol task, not one
  per activated entry: that task instance carries all of `e1..e4`'s (marker-pair, troop-count) records side by
  side, but works through them one at a time, in sequence - gather and dispatch the first activated entry's
  group, then move to the next. `MARKER_ENTRIES 0 1 2 3` does not put up 4 simultaneous guard groups, it puts up
  one group after another. Each entry's group guards between its own `m1`/`m2`, or circles `m1` alone when `m2`
  is `-1`.
  - `ONLY_STAND_AT_MARKERS` sets a one-shot flag that the very next `MARKER_ENTRIES` call reads once and clears,
    not a persistent/global toggle. A script must call it again immediately before every `MARKER_ENTRIES`
    activation it wants to be stand-still rather than circling. Those who stand are claimed for good: never
    housed nor put to work (rev/ai.md "A standing guard stays claimed"). Ours: `Unit::post`, ended by any direct
    order and by `CLEAR_GUARDING_FROM` on its marker [guess: what ends it is not traced]. It has no effect on
    `GUARD_AT_MARKER`/`GUARD_BETWEEN_MARKERS` below (that path never reads this flag).
  - `CLEAR_GUARDING_FROM e1 e2 e3 e4` deactivates by position, not by task handle: for each named, non-`-1`
    `SET_MARKER_ENTRY` slot, it looks up that slot's own stored marker position(s) and gives a fresh, ordinary
    move order (to their own current spot) to whichever units are currently found guarding/patrolling there -
    which, by the engine's general "a new order always replaces the old one" rule, silently drops their
    guard/patrol commitment as a side effect, rather than calling a dedicated "cancel" routine. Because it works
    by position, it has no reliable way to reach an ad-hoc `GUARD_AT_MARKER`/`GUARD_BETWEEN_MARKERS` group below
    (nothing was ever written to the slot table for those) except by marker-position coincidence.
  - The wiki calls the `SET_MARKER_ENTRY`/`MARKER_ENTRIES` pair Bullfrog's preferred method.
- `GUARD_AT_MARKER m b w f p GUARD_NORMAL` and `GUARD_BETWEEN_MARKERS m1 m2 b w f p GUARD_NORMAL` are the exact
  same native mechanism as `SET_MARKER_ENTRY`/`MARKER_ENTRIES` above (same task type, same per-tick handler, same
  record shape), just invoked directly with no persistent entry slot - `GUARD_AT_MARKER` is literally
  `GUARD_BETWEEN_MARKERS` with the second marker left absent, not a separate "one-off" system. The
  last token picks who is recruited [exe]: `GUARD_NORMAL` the nearest free people of each kind, `GUARD_WITH_GHOSTS`
  the tribe's ghosts of any kind, up to the sum of the four counts (no shipped script uses it). Ours the same.
  - A group is topped up, not doubled [exe] (rev/ai.md "PopScript's marker/guard commands, confirmed as task 24"): those already
    on guard at the entry's markers are taken off its counts, and a group that is whole is skipped. Nothing replaces
    a loss until the script activates the entry again. With nobody free the entry is skipped, it does not wait. Ours
    the same.
  - The orders (rev/orders.md "Formations, guard posts and sidestepping"): with two markers a guard ring at
    each, which never reports done, so the group holds the first; with one, preachers move there, then a guard
    ring for all; with the stand flag, into the building on the marker's cell, else a move there.
  - **Implemented** (`ai_guard.rs`, `GameMap::tend_ai_guards`): the slots, the one-shot flag and one queue of
    waiting groups per tribe, the front one sent each turn, less those holding a guard ring at its markers already; `GUARD_AT_MARKER`/`GUARD_BETWEEN_MARKERS` join the
    same queue [ours: the original runs each call's task alongside the others; ours sends them one after
    another, a turn each]. The troops are the free people of each kind nearest the first marker (not working,
    aboard, guarding or attacking), as many as there are up to each count, or with `GUARD_WITH_GHOSTS` the tribe's ghosts of any kind; with nobody free the
    group is dropped, as in the original. The guard ring (`campfire::GuardRing`, `GameMap::guard_cells`) is a
    camp fire's own (buildings.md "Camp fire") with no fire shown, one for each tribe and marker cell, held as a
    patrol point (`PatrolAction::Ring`): its guards go back to it after a fight, and take the second marker's only
    once the first one's cell can no longer be guarded (a building or plan on it, steep, wet). The preachers go
    straight to the ring with the others [ours]. `CLEAR_GUARDING_FROM` gives a move to where it stands to every person of the tribe on guard at
    one of the slots' marker cells (a second marker included, so it also releases another group holding that
    marker).
- `VEHICLE_PATROL num m1 m2 m3 m4 BOAT_TYPE|BALLOON_TYPE`: a patrol in vehicles, confirmed as its own native task
  (distinct from the person-guard task above). [exe] Each call queues one errand (a free task slot is the only
  check): when the tribe has enough ready vehicles of the type for `num` riders, it puts off the riders of those
  parked safely, recruits the nearest firewarriors (firewarriors only) up to the number still wanted, then gives
  everyone it holds one move to each marker not -1, `m1` first, in order, once (rev/ai.md "ATTACK, PUT_PERSON_IN_DT
  and the vehicle tasks"). The orders go to the drivers, so the route is driven once, `m1` to `m4`; `num` counts
  firewarriors, in ceil(`num` / seats) vehicles; with too few vehicles the errand never ends and keeps its task
  slot (rev/vehicles.md "VEHICLE_PATROL (task 27, 0x4CF970)"). The examples alternate two of them. Ours (`ai_vehicles.rs` `VehiclePatrol`): as the
  original, ceil(num / seats) of the tribe's free empty parked vehicles of the type (none: nothing, ours not keeping
  a stuck slot) take the `num` firewarriors nearest home (`ai_pick`), who board; then each vehicle drives the
  markers given (a negative one left out) once, in order, and the errand ends.
- `SET_BASE_MARKER m` sets the centre of the base, and `SET_BASE_RADIUS r` its radius, as the computer watches
  its base for intruders (the counter-attack and guard posts); without them the centre is its home point and the
  radius 7 cells, then its settlement's radius (half the farthest building's distance plus `DEFENSE_RAD_INCR`).
  They do not move the home point. Bullfrog always calls `RESET_BASE_MARKER` (?) just before `SET_BASE_MARKER`.
  **Implemented** (`GameMap::ai_base_watch`, `ai_home`): the home point is where the tribe placed its first
  building, else its reincarnation site's point; the settlement radius uses straight-line distances rounded down
  to cells [guess]; `RESET_BASE_MARKER` drops the marker [guess: not traced]. It is the area the counter-attack
  watches and the auto-cast `base` flag tests; the scripted spell's walk back goes to the home point.
  Routes from the home point start at that building's door once it stands: its middle is behind walls.
  `SET_DEFENCE_RADIUS r` (done: `ai::settlement_radius`) sets the size of the tribe's settlement area, a disc around each of its buildings: r = 5, 7,
  9 give radius 4, 6, 8 cells, anything else (and the default) 10 (rev/orders.md "What un-disguises a spy";
  it bounds the spy-discovery check and the computer's random destinations).
- `COUNT_PEOPLE_IN_MARKER team|COUNT_WILD marker radius $v` (144 uses) and `IS_SHAMAN_IN_AREA team marker
  radius $v`. **Implemented** (`ai_script.rs`'s `do_call`), over `GameMap::units` within `radius` cells of the
  marker's own cell; `COUNT_WILD` matches by `UnitKind::Wildman`, not by owner (`attack.rs`'s own wildman
  handling).
- `GET_HEIGHT_AT_POS marker $v` gives the ground height. It is used to notice that the water at a marker has
  been land-bridged. **Implemented** (`ai_script.rs`'s `do_call`), reading `GameMap::terrain` at the marker's
  own cell; an out-of-range marker index or a headerless map (no `Markers[256]` table at all) reads as 0 - our
  own guessed safe default, not traced.

### People, buildings and orders
- `TRAIN_PEOPLE_NOW n model` sends `n` braves to train, e.g. `5 INT_RELIGIOUS`.
- `PRAY_AT_HEAD n marker`: brings the tribe's people praying at the stone head by the marker up to `n` [exe]
  (rev/ai.md "PRAY_AT_HEAD (task 26)"): those already there count, each kind by its `AWAY_*` share, then anyone. The level needs a
  head, a trigger linked to the effect, and a marker on the same spot. Ours (`ai_pray.rs`): the same, an errand
  tried each turn until enough have been sent, at most 10 waiting a tribe (the original's task slots, which its other tasks
  share); at a shaman-only head the shaman goes whatever `AWAY_SHAMAN` says [guess].
- `PREACH_AT_MARKER m`, `CONVERT_AT_MARKER m` and `SEND_ALL_PEOPLE_TO_MARKER m` [exe] (rev/ai.md "Rally, preach
  and convert at a marker (tasks 25, 11, 2)"). None gives an order at once: each hands the job to the native task
  queue, and in none of them does anyone come home afterwards.
  - `CONVERT_AT_MARKER`: not a `SPELL_ATTACK` errand. It only sets a one-shot target for the get-wildmen task
    (`STATE_MED_MAN_GET_WILD_PEEPS`), which runs only while that state is on and a wildman exists on the map. When
    the task next starts, the shaman, if at rest (else the task and the request are dropped), walks to the
    marker; the target then drifts toward the densest wildmen, and she casts the Convert spell once it is in
    range, if mana and the recent-casts bucket allow (or early on the way, if more than 4 wildmen surround her
    and few are at the target). She stops where she is. A later call before the task starts overwrites the cell.
  - `PREACH_AT_MARKER`: needs `STATE_PREACH`, no other preach task running in the tribe, at least one preacher,
    and more than 4 of the 10 task slots free; nothing happens when one of the tribe's people already preaches on
    the marker cell (or a preacher is already ordered there). The nearest eligible preacher (resting ones, hut
    occupants included; tower garrisons, ghosts and occupants of a staffed building excluded) walks there on an
    attack-a-place order, then holds a sermon there that repeats indefinitely, until something else re-tasks it.
  - `SEND_ALL_PEOPLE_TO_MARKER`: no state gate and no "already running" check. Every person of the tribe except
    the dying (drowning, carbonised), the shaman, busy, fighting, housed and boarded people included, gets one move
    to a single point: the first walkable land cell (no building, not coast or sea) of a square spiral round the
    marker, snapped to the 2x2-cell grid (no such cell in 23 tries: nobody moves). Ghosts get no order. What a
    housed or boarded person then does is unverified. Nobody returns.

  Ours (`ai_marker.rs`): `CONVERT_AT_MARKER` as the original (`GameMap::ai_convert_at`: the one-shot target), its
  task as `WildHunt` (`tend_ai_wild_hunts`, every turn): started with `STATE_SHAMAN_GET_WILDS` on, a wildman on
  the map and the shaman idle in the open; the target the marker's, else amid the wildmen of the 16 x 16-cell block with
  the most of them within `INT_ATTR_EXPANSION` half cells of home, nearest on a tie (`wild_block`), snapped
  to walkable land (`rally_point`); she walks there, a tribe with no vehicle only where a route leads from her
  (rev/ai.md "Rally details, the wildmen task's start check, the drum tower garrison, the flyby tooltip"); each turn the target takes whichever of itself and its four
  neighbours 3 cells off (x first) has the most wildmen in a 7x7-cell square; she
  casts Convert through the AI's cast path (charged, bucket, `ai_cast_at`) once it is in range after arriving, or on
  the way at more than 4 wildmen round her with at most 3 at the target; she stops with none left or after 600 turns
  [ours: one a turn, the original counts busy task slots]. The station search waits while it runs. Not modelled:
  the vehicle and reachability check before starting.
  `PREACH_AT_MARKER` as task 11 (`ai_marker.rs`, `GameMap::ai_preach_at`): `STATE_PREACH`, nobody of the
  tribe preaching on the marker cell or a preacher walking there; the eligible preacher (idle in the open, resting
  in a hut, or preaching; not in a tower or another building, not a ghost) first within 9 cells on both axes in
  list order, else the nearest by the computer's worker pick (`ai_pick_one`), comes out of its hut and walks there; its own scan starts each sermon
  (`start_sermons`), as many as come, until re-tasked. Not modelled: the task-slot gate (ours has no slots), the
  attack-a-place walk and the sermon-at-a-place order (a plain walk, the scan does the rest);
  `SEND_ALL_PEOPLE_TO_MARKER` as the original (`ai_marker.rs`, `GameMap::ai_send_all_to`): every person of the
  tribe but the drowning and ghosts, one point (`GameMap::rally_point`: the first of 23 cells along the original's
  square spiral round the marker cell, ring 1 from (-1, +1) then ring 2, never the marker's own (`ai_site::spiral`),
  with no corner at sea level, a gentle quarter, no wall and no blocker; its
  centre, the 2x2 snap read as a cell centre [guess]), then a player's right click to it (`move_orders`: each to
  its own standing spot round it). Those inside a building come out at its door first [guess]. Those aboard
  stay aboard, their vehicle driven to the point (rev/vehicles.md "Vehicle passengers given an order", corrected
  and measured [exe, live]: a move keeps its rider aboard to the end).
- `SET_DRUM_TOWER_POS x z` sets the main drum tower, which is also the attack gathering point. If the spot is
  unreachable, the nearest reachable one is used. The tower is built automatically unless
  `DELAY_MAIN_DRUM_TOWER` was called (lifted by `BUILD_MAIN_DRUM_TOWER`). [measured] Live on level 25, red builds
  its tower there, the shaman goes in and the followers gather round; no rule traced. Ours (`ai_rally.rs`)
  [guess]: once a finished drum tower stands within 5 cells of the spot, every 64 turns (half a sweep after the
  native one) the tribe's idle trained followers (not braves) in the open inside its base watch, farther than 5
  cells from it and not standing on one of its guard slots' markers, walk back there.
- `BUILD_DRUM_TOWER x z` places a tower plan. `BUILD_AT x z model ?` places any plan; the last parameter may be
  the facing.
- `PUT_PERSON_IN_DT model x z` puts a follower of that model in the tower at x z. [exe] It finds this tribe's
  own finished drum tower nearest the point (a small search, about 2 cells round it); nothing when there is none,
  when all task slots are busy, or when the tower already holds one of that model or the shaman. Otherwise it puts
  out any occupant neither of that model nor the shaman, and sends the nearest follower of that model in; no
  result reaches the script (rev/ai.md "ATTACK, PUT_PERSON_IN_DT and the vehicle tasks"). **Implemented**
  (`GameMap::put_person_in_tower`, `ai_man_tower`): as the original, the tower its built drum tower within 2 cells
  of the point [guess], the follower picked by the computer's worker pick (`ai_pick_one`). The tutorial calls it every 16 turns for red's
  preacher.
- `SET_BUILDING_DIRECTION d` does not set the facing [exe]: it keeps the computer's own building sites on one
  side of its home point, 0 any, 1-4 a half (one sign of z or x), 5-8 a diagonal half, other values none at all
  (rev/ai.md "Worker selection and building sites"). The facing is random, one draw per search. **Implemented**
  (`ai_site.rs`): the site is the first cell on a fixed square spiral out from the home point (its rotation random
  only with `INT_ATTR_RANDOM_BUILD_SIDE`) on the allowed side where the plan fits and a route leads from home, up to
  2000 cells (3500 for a boat hut, trying the four facings), 40 cells (10) and 5 route tests a call [ours: a boat
  hut's 100-water-cell launch test is left to `placement::can_plan`; a way must lead to the plan's very door too, not
  only its middle, or a door on a cliff's edge keeps its builders stranded].
- Whoever cannot walk to the task is passed over [ours: whether the original checks is not traced]: builders and
  those sent into a hut or tower need a way to its door, preachers and spare defenders one to the point drawn for
  them (which must have one from home), an attack's recruits (on foot or by vehicle) one to the home
  point or, on foot, to the target (`walk_leads_in`, `ai_attack_recruits`).
- `IS_BUILDING_NEAR model x z team radius $v` (**implemented**) and `IS_PRISON_ON_LEVEL $v` (1 while a prison
  exists, else 0 [exe]; **implemented**: any prison building on the map, `ai_script.rs`; its argument is the
  variable written, a `var_field`, as `$v` says, not a plain field).
- `PARTIAL_BUILDING_COUNT`: the next `INT_x_BUILDING_*` count read (those only) includes unfinished and damaged
  buildings, then the flag clears; it carries across turns until read [exe] (`TribeScript::partial`). The counts
  (`INT_<c>_BUILDING_*`, 1066 + 16 x block + type, and `INT_<c>_PERSON_*`, 1146 + 6 x block + type; block 0 this
  player, then blue, red, yellow, green) read the map (`ai_script.rs` `building_count`, `person_count`): built
  ones only otherwise, living people.
- `KILL_TEAM_IN_AREA x z radius`: every follower and shaman in the area vanishes, with no death animation. It
  answers nothing (no `var_field`). The tutorial uses it to clear its conversion lesson's area after a failed try
  (red warriors left, no blue preacher), before a `TRIGGER_THING` sets the lesson up again. **Implemented**
  (`ai_script.rs` `people_in_area`): any tribe's followers and shamans out in the open, the followers removed at the
  end of the turn, a shaman sent straight to her wait for reincarnation [guess: the original's shaman case].
  `FIX_WILD_IN_AREA`, `CLEAR_STANDING_PEOPLE` and `MARVELLOUS_HOUSE_DEATH` are unknown (?).
- `DELETE_SMOKE_STUFF x z radius` [exe]: deletes the smoke clouds, building and firestorm smoke and swamp mist on the
  (2 × radius + 1)² cells around the point, `x` and `z` counting two per cell (rev/worship.md "Smoking ground, and what a
  script can do about it"). `GameMap::delete_ground_smoke`.
- `SET_WOOD_COLLECTION_RADII inner outer x z` [exe]: where the `EXTRA_WOOD_COLLECTION` wood parties look for
  trees: rings `inner` to `outer` of the spiral round (x, z), the AI home point when (x, z) is (0, 0); never
  given, the whole map nearest first (rev/ai.md "Wood, housing, converts and spare defenders (tasks 1, 3, 5, 15)").
  Ours: `ai_wood::Wood::radii`, (x, z) read as other script points (`script_point`).

### Level events (campaign scripts)
- Gifts:
  - `GIVE_MANA_TO_PLAYER team n`.
  - `GIVE_ONE_SHOT spell team` (spell first).
  - `GIVE_PLAYER_SPELL team spell`.
  - `REMOVE_PLAYER_THING team spell|building`.
  - Bloodlust, teleport and armageddon are only granted if the level can obtain them some other way.
- `TRIGGER_THING marker` fires the trigger thing on the marker and everything linked to it (see objects.md).
  Ours (`trigger::LevelTrigger`, every trigger thing of the level kept on `GameMap::triggers`): the first trigger on
  the marker's cell not exhausted gives its targets as a totem gives them (`totem::gift`: heads rise, people,
  buildings and effects appear) to the trigger's owner (the script's tribe for a wild one [ours]), at most
  `NumOccurences` times (0: no limit, the tutorial's warriors brought back after each wrong try). [files] Each of the
  tutorial's 13 fired markers holds exactly one trigger thing on its cell.
  `GET_HEAD_TRIGGER_COUNT x z $v` gives the activations left at the trigger on that point's cell (a totem's
  `NumOccurences` less those given, a vault's 1 until it granted, another trigger thing's `NumOccurences` less its
  firings; 0 once gone, for an unlimited one or with no trigger; negative for a disabled one [exe], ours -1 [guess:
  which number is not traced], for a trigger thing standing alone only, a totem or vault keeping its own state), and `REMOVE_HEAD_AT_POS x z` sinks
  it. Points as for messages: the centre of the cell, `((x & ~1) + 1) x 256` world units. "Left", not "given"
  [ours, read from the scripts]: the 11 points cpscr057 (the tutorial), cpscr010 (level 1) and cpscr021 (level 7)
  query each land on a totem's or vault's trigger, and every test reads as "this head is done" (`== 0` or
  `< NumOccurences`) followed by what comes after its reward - the tutorial's last head on `== 0` wins the level,
  level 1's vault on `< 1` tells of the warrior hut it gave, level 1's 4-gift totem on `< 4` comes after its first
  gift. Ours: `GameMap::head_triggers_left`, and `GameMap::remove_head` for `REMOVE_HEAD_AT_POS`: the totem on the
  point's cell turns done (`Totem::removed`, 0 left), sends its prayers away and sinks at once, as an exhausted one
  does after its turn and hold [guess: whether it turns first is not traced].
- `TRIGGER_LEVEL_WON` and `TRIGGER_LEVEL_LOST` end the level.
- Timer:
  - `SET_TIMER_GOING seconds` shows a countdown at the top right, starting one second short. Ours: the client's
    `script_timer.rs` draws `GameMap::script_timer_left` as `m:ss` (900 s shows 14:59).
  - `HAS_TIMER_REACHED_ZERO $v` and `REMOVE_TIMER`.
- Messages:
  - The tags are icons in a column just right of the side panel, stacking upwards from the bottom of the screen
    (oldest at the bottom), falling in from the top with a bounce. `CREATE_MSG_INFORMATION idx` (the "i" tag),
    `CREATE_MSG_NARRATIVE idx` (the book tag) and `CREATE_MSG_OBJECTIVE idx` add one; at most 32, one narrative
    and one objective at a time (a new one replaces the old). Rules, kinds and the dialog: rev/ui.md
    "Messages: icons and the message dialog".
  - `idx` is not a text number: it indexes a fixed table of 156 text numbers in the original (cpscr010's
    `CREATE_MSG_INFORMATION 78` is text 611). The table:
    rev/ui.md "Messages: icons and the message dialog". The shipped levels use 0..150.
  - `CREATE_MSG_INFORMATION_ZOOM idx x z angle` also zooms the camera while the message is open.
  - `OPEN_DIALOG idx` shows a message without queueing it.
  - The `SET_MSG_*` commands change the last message queued: `AUTO_OPEN_DLG` opens it and pauses,
    `DELETE_ON_OK` deletes it when closed (and drops the dialog's Delete button), `TIMEOUT turns` sets its expiry,
    `OK_SAVE_EXIT_DLG` gives the dialog OK / Save / Exit buttons; the `RMB`/`LMB` variants change what clicks on
    the icon do (unused by the shipped levels). `CLEAR_ALL_MSG` empties the queue. While a dialog is open the
    game turn does not run (the level and its timers stop until OK).
  - Ours: `game_core::message::Messages` on `GameMap`, filled by `ai_script.rs`; the text through
    `pop3_format::language::script_message_text` (the client's `MessageBook`); an open dialog holds the turn
    (`Messages::holds_turn`, the client runs no tick and applies only `Command::CloseMessage`). Not yet:
    `SET_MSG_DELETE_ON_RMB_ZOOM`, `_CREATE_RETURN_MSG_ON_RMB_ZOOM`, `_OPEN_DLG_ON_RMB_DELETE`, `SET_MSG_ID`.
- Camera:
  - `ZOOM_TO x z angle`, `TRACK_TO_MARKER m`, `TRACK_SHAMAN_TO_ANGLE a`.
  - `CAMERA_ROTATION speed` rotates until `STOP_CAMERA_ROTATION`.
- Flybys:
  - `FLYBY_CREATE_NEW` starts one, then events timed in tenths of a second from the start (not turns; rev/camera.md
    "Flyby timing"):
    - `FLYBY_SET_EVENT_POS x z start duration`
    - `FLYBY_SET_EVENT_ANGLE angle start duration` (shortest way)
    - `FLYBY_SET_EVENT_ZOOM z start duration`, with z from -100 (out) to 100 (in)
    - `FLYBY_SET_EVENT_TOOLTIP x z idx start duration`: the tooltip of what stands on the point's own cell, no
      search round it: index 0 a stone head, 1 the building, any tribe's; an empty cell shows nothing (rev/ai.md
      "Rally details, the wildmen task's start check, the drum tower garrison, the flyby tooltip"; ours
      `flyby::tooltip_at`).
  - `FLYBY_SET_END_TARGET x z angle zoom`: read only when the player skips the flyby (allowed by
    `FLYBY_ALLOW_INTERRUPT`, on by default): position, angle and zoom glide to it over 2-3 s (rev/ai.md "AI script
    opcodes: buckets, NAV_CHECK, one-shots, head triggers, flyby end"). In the one occurrence decoded below its
    `x z angle` are those of the flyby's last keyframes. Ours (`game_core::ai_script`/
    `crates/game-client/src/flyby.rs`): finishing on its own holds the camera at its last keyframe; cancelling eases
    the camera, over `FLYBY_CANCEL_GRACE_TICKS`, from wherever it was to `end_target` (its zoom included) if the
    script set one, else each channel's own last keyframe. With no end target the original glides to zeros
    (untested); ours to the last keyframes.
  - `FLYBY_START` and `FLYBY_STOP`.
- Tutorial UI:
  - `DISABLE_USER_INPUTS` and `ENABLE_USER_INPUTS`. **Implemented**: `ai_script.rs`'s `do_call` sets/clears
    `GameMap::user_inputs_disabled` (a script's own "player can't act yet" intent - the worked example above:
    locked from turn 0 until its one-time flyby latch), read by `game-client`'s `input_lock::input_locked`
    (`crates/game-client/src/input_lock.rs`), the one run condition every manual-input system (camera,
    selection/orders, spell-casting) gates itself on - composing this flag with the two other cases that
    already played the same role, `flyby::flyby_active` (a flyby playing) and `sites::site_build_active`
    (the shaman mid reincarnation-site build/rebuild ritual, the "RC" animation), plus Armageddon's own lock
    (`armageddon::input_locked`), instead of each call site chaining its own `.run_if(not(...))` per case.
  - `TURN_PANEL_ON` 0 followers, 1 spells, 2 buildings.
  - **Implemented** (`game_core::script_ui`, `GameMap::script_ui`): `ZOOM_TO` (its point read like a message
    zoom's, the camera flies there and turns to its angle, the short way round; an information message's zoom too, turned back
    on OK) [guess: read like a flyby's angle], `TURN_PANEL_ON` (opens that tab), `FLASH_BUTTON`
    (a blinking outline, `hud/script_flash.rs`, both panel looks; the spells as 16 + model [guess]: the range 18-35
    fits models 2-19) and `DESELECT_ALL_BLUE_PEOPLE` (the player's selection dropped). A one-off request carries
    the tick it was made, and the client (`script_ui.rs`) acts on it once.
  - `FLASH_BUTTON idx ON|OFF` highlights a panel button. One button at a time: a new ON replaces the old one, and
    OFF clears it whatever `idx` it names. Clicking the button does not stop it; only the script does, or a new level
    [exe]. The tutorial turns the hut button on when it asks for huts and off once blue owns 3.
    - buildings 0-8: hut, tower, temple, spy, warrior, firewarrior, boat, balloon, guard post
    - 13-16: the spells, buildings and followers tabs, then the shaman
    - 18-35: the spells
    - 38: the map
  - The `BLUE`-named queries (`COUNT_BLUE_SHAPES`, `COUNT_BLUE_IN_HOUSES`, `IS_BLUE_SHAMAN_SELECTED`...) watch
    what the human does. **Implemented** (`ai_script.rs`'s `do_call`): `COUNT_BLUE_IN_HOUSES` counts blue's
    followers resting in a built hut (the Stats tab's housed row), `COUNT_BLUE_WITH_BUILD_COMMAND` blue's people
    assigned to a building not built yet or being taken apart (not a vehicle hut's crew) [guess: what the
    original counts is not traced]. `IS_PLAYER_IN_WORLD_VIEW` reads `GameMap::world_view` for blue, set by
    `Command::SetWorldView` whenever the player's camera enters or leaves the planet view (ours: while the globe is shown,
    `camera::sync_world_view`). `COUNT_BLUE_SHAPES` counts blue's plans whose building does not exist yet
    (rev/levels.md "Campaign progress and the tutorial flag" [exe]); the tutorial waits on it after
    asking for a hut. `MOVE_SHAMAN_TO_MARKER`, `SEND_BLUE_PEOPLE_TO_MARKER` and `DESELECT_ALL_BLUE_PEOPLE`
    act on the human's units. `MOVE_SHAMAN_TO_MARKER` is implemented: blue's shaman gets a plain move order to the
    centre of the marker's cell. Traced: the original always passes tribe 0 (blue), never the script's own tribe,
    so whichever tribe's script runs it, the human's shaman walks; no-op if blue has no shaman, or while the
    debug menu's "Messages Off" option is on: that option mutes every script command that talks to or drives
    the human (messages, dialogs, user input lock, marker entries, this one). The tutorial (red's script) uses it to
    walk her to two markers next to the red people left in the Blast lesson's line of targets.

### Worked example: level 1's opening flyby (red's script) [files]
Read from the compiled script with a decoder to stdout, not transcribed (clean-room note in pop3-rev's
`AGENTS.md`). What it shows about the engine and the level, as behaviour:
- At turn 0 red's script turns its own reincarnation site off and locks the human's input, before any state is
  turned on: red starts with no reincarnation site and the player cannot give orders. `SET_REINCARNATION` is a
  runtime switch, independent of whether a shaman or site thing exists in the level (level 1 places a shaman for
  red like any other tribe).
- A few seconds in, a once-only `EVERY` block gated on the game turn shows an intro message (auto-opened, deleted on
  OK), unlocks input, and builds and starts the opening flyby: `FLYBY_CREATE_NEW`, `FLYBY_ALLOW_INTERRUPT ON`,
  then timed position, angle, zoom and tooltip events, an end target, and `FLYBY_START`.
- Reading order is build-then-start: every `FLYBY_SET_EVENT_*` after `FLYBY_CREATE_NEW` queues one timed keyframe
  (own `start`/`duration` pair, in tenths of a second, see "Turn rate"; each channel independent), and nothing
  animates until `FLYBY_START`. `FLYBY_ALLOW_INTERRUPT ON` is what lets Space cancel it (shortcuts.md); the engine
  likely owns the "press space to skip" prompt, since no script command writes such text.
- The message is queued before input is unlocked and the flyby built, so the player first dismisses a dialog, then
  the camera tour runs (or is skipped) with input enabled.
- Red's raid is gated on a land connection, not on a timer or on provocation alone. Its script turns on auto
  attack (one scripted raid at most), base defence, and confines its people to a few markers. A periodic block sums
  `GET_HEIGHT_AT_POS` over short runs of cells near the map's edge into a user variable, which stays 0 while that
  strip is under water; the raid and a separate all-in "last stand" read that variable as their go/no-go flag,
  along with warrior counts. **Confirmed live** (rev/ai.md "Level 1, live: when red trains, and what the bridge
  really triggers"): a Land Bridge across the strip makes the sum positive at the next check, but neither attack
  fires in practice, since red never has enough warriors (its `PREF_*_PEOPLE` are all 0 and its script only
  refills warriors from none) and the last stand's exact condition is never met. What reacts when the human crosses
  is red's base defence (`STATE_DEFEND_BASE`).

### Flyby camera: the traced channels and our client [exe, measured]
Traced in rev/camera.md "Camera flyby state (tribe_struct)", "The AI-script POS and ANGLE channels", "The
AI-script zoom channel", "Flyby timing", "Flyby cancel" and "Landscape projection". Ours: `game-client`'s `flyby.rs`
over `GameMap::active_flyby`.
- **Timing**: keyframe `start`/`duration` are tenths of a second (1.2 turns each); the original turns them into drawn
  frames at a measured fps clamped to 8..24 (its speed-up above 24 fps is a frame-rate artefact: keep only the 0.1 s
  intent). Ours: `flyby.rs` plays them in tenths of a second of simulation time, and `GameMap::tend_flyby` ends
  the flyby after its last keyframe's tenths at 12 turns a second.
- **POS**: drives the camera position directly, with explicit map wraparound on the delta. The raw x/z bytes are
  half cells (cell = raw / 2), like every script position: all 11 x/z values in level 1's script (`POS`,
  `TOOLTIP`, `END_TARGET`) are even, and `FLYBY_SET_END_TARGET 20 216` halved is cell (10, 108), 1.5 cells from the
  level's site at (8.5, 107.5), where the raw byte read as a cell lands 20+ cells off over the sea. `flyby.rs`'s
  `half_cell` applies it to `POS` keyframes and `final_pose`'s end target/last-keyframe fallback, before the
  `rem_euclid(MAP_SIZE)` wrap; `TOOLTIP` keyframes need the same once drawn.
- **ANGLE**: drives the same yaw the mouse-drag rotate does. The "shortest way" rule is real but has a per-event
  override flag. `yaw = -raw * 360/2048` (mod 360), a pure sign flip with no offset, within 0.5-4° on 4 keyframes in
  two captures: exactly what `render_yaw` (`nature::angle_yaw(raw).render()`, the left-/right-handed mirror) already
  computed. Pinned by `render_yaw_is_calibrated_against_real_flyby_traces` (within 5° of (0, 0°), (681, 240.29°),
  (744, 229.22°), (1438, 107.23°)).
- **ZOOM** does not move the camera distance: it blends two named camera presets' render parameters (bend/K, the
  screen scale, pitch). The distance stays `GROUND_DISTANCE` (25.4 cells), confirmed three ways (a live manual-zoom
  round trip, the static zoom-chain trace, and ruling out the other camera commands: `ZOOM_TO`, `TRACK_TO_MARKER`,
  the zooming information message appear nowhere in cpscr010). Manual zoom is the same pitch+bend orbit at constant
  distance, out to the whole-planet globe; that is what reaches `PITCH_RANGE` (10.5°-88.6°), not the script's
  bounded -100..100.
  - Pitch: script zoom 0 is the idle pitch (about 20.4°, `camera::GROUND_PITCH_DEG`), not the middle of
    `PITCH_RANGE`. Measured (zoom, pitch below the horizon), tight across two captures: (-100, 55.37°), (10, 19.51°),
    (80, 12.70°), (0, 20.56°). `zoom_to_pitch` is piecewise linear through them (`KNOTS`; no script goes past 80,
    and z = 100 is the zoomed-in preset exactly, 10.55° at 640 × 480), pinned within 6° by `zoom_is_calibrated_against_real_flyby_pitch_traces`. The old linear
    span over `PITCH_RANGE` was 5.6-33.2° off on every point, and the older `zoom_to_distance` drove the distance out
    to 220 cells with pitch frozen (the "almost sky view"). `camera::adjust_view` (the player's zoom) also drives
    pitch at constant distance now, and the sky/space fade (`camera::space_fade`) keys off pitch.
  - Field of view: the screen scale is `focal_px = Q · 2^(S-16)`, isotropic, and `Q` is one of the blended fields
    (about 40 786 idle to 71 207 at level 1's zoomed-in extreme): zoom narrows the FOV too, a real telephoto.
    `zoom_to_fov` (sharing `piecewise_deg` with `zoom_to_pitch`), `FOV_KNOTS` (-100, 21.6°), (0, 21.3°), (80, 12.3°),
    (100, 10.05°, extrapolated) as vertical FOV; tests `zoom_is_calibrated_against_real_flyby_fov_traces` (within 1°)
    and `zooming_in_narrows_the_fov_not_widens_it`. The old `DEFAULT_FOV` 35° was matched by eye, never traced. The
    preset table is a data file (`data/VCONFIG0.DAT`); nothing advances a preset during a zoom: the script zoom
    blends the normal preset with the zoomed-out or zoomed-in one of the resolution's row, so z = 100 is the
    zoomed-in sub-record 3 (rev/camera.md "Flyby zoom presets (VCONFIG0.DAT)").
  - The bend/K blend is not applied: `terrain_mesh::CurveParams::curvature` stays fixed (the preset fields are not
    identified well enough, and it would rebuild the terrain mesh far more often).
  - The screen origin is traced: Y matches live, X has an unexplained constant offset of about 50 px (nothing of ours
    needs it). Not checked: whether manual zoom moves `Q` like the flyby does.
- **INT_POINT** (a look-at-a-point yaw channel, unused by level 1) and **TOOLTIP** were traced too: `TOOLTIP` goes
  to the generic advisor-notification system, and its `idx` 0 case walks to a head/monument scenery object (likely
  the "a building is presented" moment). None of the 5 channels, nor the notification pipeline, writes the camera
  field a live capture shows moving smoothly during a flyby (the "closer/farther" impression); its motion matches
  level 1's `TOOLTIP` span (turns 132-325) far better than `ZOOM`'s, cause unknown. Ruled out: a zoom while a popup
  is open; the manual drag pan/rotate code (separate from zoom).
- **Start**: level 1's `FLYBY_START` is turn 72, read from the compiled cpscr010 (`cargo run -p pop3-ai-script
  --example ai_script_info -- <path>`): the latch block of the worked example above.
- **Cancel**: two captures of level 1's flyby, one interrupted and one left to finish, settle on the identical
  orientation: cancelling skips to the flyby's end, it does not revert. The ease is about 3 s
  (`FLYBY_CANCEL_GRACE_TICKS = Ticks::secs(3)`, one interrupt point measured).
- Ours, not traced: the keyframe easing and overlap.

### Attributes (`INT_ATTR_*`)
| Attribute | Meaning, usual values |
|---|---|
| `EXPANSION` | ? |
| `PREF_{SPY,RELIGIOUS,WARRIOR,FIREWARRIOR}_TRAINS` | number of each training building to have (`ai_next_building`): after the drum tower and before the vehicle huts and huts, the first kind the tribe may build with fewer buildings (plans included) than its value, in the order warrior, spy, temple, firewarrior [exe]; all 0, none is built (level 1's red). cpscr021 (level 7) steers its building this way |
| `PREF_{SPY,RELIGIOUS,WARRIOR,FIREWARRIOR}_PEOPLE` | number of each unit to keep, trained and replaced |
| `MAX_BUILDINGS_ON_GO` | buildings under construction at once; 0, none is planned. Ours counts every unfinished building of the tribe, a script's or a damaged one too [guess] |
| `HOUSE_PERCENTAGE` | housing places (huts 3 / 4 / 5, drum tower 1, plans included) below which the base gets another small hut; not a percentage (rev/ai.md "What the computer builds next, and when it wants a hut") |
| `AWAY_{BRAVE,WARRIOR,RELIGIOUS,SPY,FIREWARRIOR}` | 0..100 relative share of the type in an attack force (>100 can exceed `num`) |
| `AWAY_SHAMAN` | > 0: the shaman joins attacks |
| `MAX_ATTACKS` | attack cap; 0 ignores `ATTACK` |
| `DEFENSE_RAD_INCR`, `MAX_DEFENSIVE_ACTIONS`, `RETREAT_VALUE` | ? (0..15 for the first) |
| `BASE_UNDER_ATTACK_RETREAT`, `DONT_USE_BOATS`, `RANDOM_BUILD_SIDE` | 0/1 |
| `PEOPLE_PER_BOAT`, `PEOPLE_PER_BALLOON`, `PREF_BOAT_HUTS`, `PREF_BALLOON_HUTS`, `PREF_BOAT_DRIVERS`, `PREF_BALLOON_DRIVERS` | vehicle use |
| `EMPTY_AT_WAYPOINT` | balloon attackers get out at the waypoint and walk |
| `SHAMEN_BLAST` | not a damage value [exe]: 0 (the default) disables, else the period (4 x value turns) of the shaman's fight Blast and `TARGET_*` Lightning, and enables the counter-attack Blast; 0, 32, 64, 128 seen |
| `USE_PREACHER_FOR_DEFENCE` | != 0 needed by `STATE_DEFEND_BASE` |
| `DONT_GROUP_AT_DT` | > 0: no gathering before an attack |
| `ENEMY_SPY_MAX_STAND`, `SPY_CHECK_FREQUENCY`, `SPY_DISCOVER_CHANCE`, `MAX_SPY_ATTACKS` | spy handling (128 or 255 for the first). Read by `ai_spy.rs` (units.md "Spies"): idle turns before a spy passing as the tribe is caught for sure, catch percent per check (also the post-arson notice roll against a human's spy), sabotage raids (one spy each) at once; `SPY_CHECK_FREQUENCY` F: spies marching with an attack re-disguise as the attacked tribe every 4F runs of the attack task, 0 = never (rev/orders.md "Arson", traced) |
| `FIGHT_STOP_DISTANCE`, `GROUP_OPTION`, `COUNT_PREACH_DAMAGE`, `MAX_TRAIN_AT_ONCE` | ? (0/24/26, 0/2/3, 0/1, ?) |
| `SPELL_DELAY`, `DONT_DELETE_USELESS_BOAT_HOUSE`, `BOAT_HOUSE_BROKEN`, `DONT_AUTO_TRAIN_PREACHERS`, `SPARE` | unused or rare |

Other internal variables worth noting:
- `INT_RANDOM_100` is a random 0..99. Here it must come from `map::Lcg`; Reincarnated separates a synced
  `G_RANDOM` from a local `L_RANDOM` [lua].
- `INT_CP_FREE_ENTRIES` (`FREE_ENTRIES(pn)` in Lua): the computer player's free task slots, out of 10 [guess, from the
  name]. Ours has no slots: its raids, gatherings, prayers, vehicle patrols and the shaman's errands count as one each
  (`GameMap::ai_free_entries`).
- `INT_MY_MANA` is the tribe's banked mana as the previous turn left it, unscaled: 0 on turn 0, no charges, poured or
  stored mana in it. `INT_BLUE_MANA`..`INT_GREEN_MANA` are the same by colour (0 for a human tribe), and
  `INT_M_SPELL_x_COST` is the spell's cost in mana, unscaled [exe] (rev/ai.md "INT_MY_MANA and the spell costs in a
  script"). Only `INT_ATTR_*` can be set, each a byte.
- **Implemented** (`ai_script.rs` `stock`): those mana and cost variables (the tribe's own spell book; burn, in no book, 1.2 of a Blast), `INT_<c>_VEHICLE_BOAT`/`_AIRSHIP` (vehicles owned),
  `INT_WILD_PEOPLE`. Not `INT_CAMERA_*` (no shipped level reads them).
- `INT_NUM_SHAMEN_DEFENDERS` counts the shaman's guards. `INT_CAMERA_*` is the human's camera.
- Name pairs between the scripts and the engine [lua]:
  - `SMALL_HUT` is `TEPEE`.
  - `SHAMAN` is `MEDICINE_MAN`.
  - firewarrior is `S_WARRIOR` (the `firewarriors` parameter of `SET_MARKER_ENTRY` is `s_warriors`).
  - `WRATH_OF_GOD` is armageddon.

## Internal variables
Field type 2 values: 0..14 and 1000..1246. 1000..1047 are the 48 computer-player attributes (`INT_ATTR_*`), the
only writable ones. Prefixes: `M_` this computer player, `B_ / R_ / Y_ / G_` blue / red / yellow / green. Every
internal index used by the 12 552-byte files (140 distinct) is in this table, and the names fit how they are used
(e.g. `DO SET_SPELL_ENTRY 0 INT_BLAST INT_M_SPELL_BLAST_COST 512 6 0`). Editor quirks: index 1107 is named
`INT_M_BUILDING_WALL_PIECE` but is the red one, and its decompiler prints 1176 with 1177's name.

| Index | Name | Fields using it |
|---|---|---|
| 0 | `INT_GAME_TURN` | 50 |
| 1 | `INT_MY_NUM_PEOPLE` | 49 |
| 2 | `INT_BLUE_PEOPLE` | 29 |
| 3 | `INT_RED_PEOPLE` | 11 |
| 4 | `INT_YELLOW_PEOPLE` | 15 |
| 5 | `INT_GREEN_PEOPLE` | 14 |
| 6 | `INT_MY_NUM_KILLED_BY_HUMAN` | 25 |
| 7 | `INT_RED_KILLED_BY_HUMAN` | 0 |
| 8 | `INT_YELLOW_KILLED_BY_HUMAN` | 0 |
| 9 | `INT_GREEN_KILLED_BY_HUMAN` | 0 |
| 10 | `INT_WILD_PEOPLE` | 0 |
| 11 | `INT_BLUE_MANA` | 0 |
| 12 | `INT_RED_MANA` | 0 |
| 13 | `INT_YELLOW_MANA` | 0 |
| 14 | `INT_GREEN_MANA` | 0 |
| 1000 | `INT_ATTR_EXPANSION` | 50 |
| 1001 | `INT_ATTR_PREF_SPY_TRAINS` | 50 |
| 1002 | `INT_ATTR_PREF_RELIGIOUS_TRAINS` | 50 |
| 1003 | `INT_ATTR_PREF_WARRIOR_TRAINS` | 50 |
| 1004 | `INT_ATTR_PREF_FIREWARRIOR_TRAINS` | 50 |
| 1005 | `INT_ATTR_PREF_SPY_PEOPLE` | 41 |
| 1006 | `INT_ATTR_PREF_RELIGIOUS_PEOPLE` | 46 |
| 1007 | `INT_ATTR_PREF_WARRIOR_PEOPLE` | 46 |
| 1008 | `INT_ATTR_PREF_FIREWARRIOR_PEOPLE` | 46 |
| 1009 | `INT_ATTR_MAX_BUILDINGS_ON_GO` | 50 |
| 1010 | `INT_ATTR_HOUSE_PERCENTAGE` | 50 |
| 1011 | `INT_ATTR_AWAY_BRAVE` | 50 |
| 1012 | `INT_ATTR_AWAY_WARRIOR` | 50 |
| 1013 | `INT_ATTR_AWAY_RELIGIOUS` | 50 |
| 1014 | `INT_ATTR_DEFENSE_RAD_INCR` | 49 |
| 1015 | `INT_ATTR_MAX_DEFENSIVE_ACTIONS` | 50 |
| 1016 | `INT_ATTR_AWAY_SPY` | 50 |
| 1017 | `INT_ATTR_AWAY_FIREWARRIOR` | 50 |
| 1018 | `INT_ATTR_ATTACK_PERCENTAGE` | 49 |
| 1019 | `INT_ATTR_AWAY_SHAMAN` | 50 |
| 1020 | `INT_ATTR_PEOPLE_PER_BOAT` | 28 |
| 1021 | `INT_ATTR_PEOPLE_PER_BALLOON` | 10 |
| 1022 | `INT_ATTR_DONT_USE_BOATS` | 3 |
| 1023 | `INT_ATTR_MAX_SPY_ATTACKS` | 3 |
| 1024 | `INT_ATTR_ENEMY_SPY_MAX_STAND` | 42 |
| 1025 | `INT_ATTR_MAX_ATTACKS` | 50 |
| 1026 | `INT_ATTR_EMPTY_AT_WAYPOINT` | 1 |
| 1027 | `INT_ATTR_SPY_CHECK_FREQUENCY` | 36 |
| 1028 | `INT_ATTR_RETREAT_VALUE` | 49 |
| 1029 | `INT_ATTR_BASE_UNDER_ATTACK_RETREAT` | 48 |
| 1030 | `INT_ATTR_RANDOM_BUILD_SIDE` | 44 |
| 1031 | `INT_ATTR_USE_PREACHER_FOR_DEFENCE` | 45 |
| 1032 | `INT_ATTR_SHAMEN_BLAST` | 49 |
| 1033 | `INT_ATTR_MAX_TRAIN_AT_ONCE` | 49 |
| 1034 | `INT_ATTR_GROUP_OPTION` | 49 |
| 1035 | `INT_ATTR_PREF_BOAT_HUTS` | 50 |
| 1036 | `INT_ATTR_PREF_BALLOON_HUTS` | 50 |
| 1037 | `INT_ATTR_PREF_BOAT_DRIVERS` | 32 |
| 1038 | `INT_ATTR_PREF_BALLOON_DRIVERS` | 10 |
| 1039 | `INT_ATTR_FIGHT_STOP_DISTANCE` | 8 |
| 1040 | `INT_ATTR_SPY_DISCOVER_CHANCE` | 42 |
| 1041 | `INT_ATTR_COUNT_PREACH_DAMAGE` | 27 |
| 1042 | `INT_ATTR_DONT_GROUP_AT_DT` | 4 |
| 1043 | `INT_ATTR_SPELL_DELAY` | 0 |
| 1044 | `INT_ATTR_DONT_DELETE_USELESS_BOAT_HOUSE` | 0 |
| 1045 | `INT_ATTR_BOAT_HOUSE_BROKEN` | 0 |
| 1046 | `INT_ATTR_DONT_AUTO_TRAIN_PREACHERS` | 2 |
| 1047 | `INT_ATTR_SPARE` | 0 |
| 1048 | `INT_MY_MANA` | 37 |
| 1049 | `INT_M_SPELL_BURN_COST` | 0 |
| 1050 | `INT_M_SPELL_BLAST_COST` | 14 |
| 1051 | `INT_M_SPELL_LIGHTNING_COST` | 27 |
| 1052 | `INT_M_SPELL_TORNADO_COST` | 23 |
| 1053 | `INT_M_SPELL_SWARM_COST` | 20 |
| 1054 | `INT_M_SPELL_INVISIBILITY_COST` | 22 |
| 1055 | `INT_M_SPELL_HYPNOTISM_COST` | 17 |
| 1056 | `INT_M_SPELL_FIRESTORM_COST` | 13 |
| 1057 | `INT_M_SPELL_GHOST_ARMY_COST` | 0 |
| 1058 | `INT_M_SPELL_EROSION_COST` | 6 |
| 1059 | `INT_M_SPELL_SWAMP_COST` | 2 |
| 1060 | `INT_M_SPELL_LAND_BRIDGE_COST` | 21 |
| 1061 | `INT_M_SPELL_ANGEL_OF_DEATH_COST` | 4 |
| 1062 | `INT_M_SPELL_EARTHQUAKE_COST` | 15 |
| 1063 | `INT_M_SPELL_FLATTEN_COST` | 2 |
| 1064 | `INT_M_SPELL_VOLCANO_COST` | 9 |
| 1065 | `INT_M_SPELL_WRATH_OF_GOD_COST` | 0 |
| 1066 | `INT_M_BUILDING_SMALL_HUT` | 42 |
| 1067 | `INT_M_BUILDING_MEDIUM_HUT` | 42 |
| 1068 | `INT_M_BUILDING_LARGE_HUT` | 42 |
| 1069 | `INT_M_BUILDING_DRUM_TOWER` | 1 |
| 1070 | `INT_M_BUILDING_TEMPLE` | 14 |
| 1071 | `INT_M_BUILDING_SPY_TRAIN` | 3 |
| 1072 | `INT_M_BUILDING_WARRIOR_TRAIN` | 15 |
| 1073 | `INT_M_BUILDING_FIREWARRIOR_TRAIN` | 13 |
| 1074 | `INT_M_BUILDING_RECONVERSION` | 0 |
| 1075 | `INT_M_BUILDING_WALL_PIECE` | 0 |
| 1076 | `INT_M_BUILDING_GATE` | 0 |
| 1077 | `INT_M_BUILDING_CURR_OE_SLOT` | 0 |
| 1078 | `INT_M_BUILDING_BOAT_HUT` | 5 |
| 1079 | `INT_M_BUILDING_BOAT_HUT_2` | 0 |
| 1080 | `INT_M_BUILDING_AIRSHIP_HUT` | 2 |
| 1081 | `INT_M_BUILDING_AIRSHIP_HUT_2` | 0 |
| 1082 | `INT_B_BUILDING_SMALL_HUT` | 4 |
| 1083 | `INT_B_BUILDING_MEDIUM_HUT` | 4 |
| 1084 | `INT_B_BUILDING_LARGE_HUT` | 4 |
| 1085 | `INT_B_BUILDING_DRUM_TOWER` | 1 |
| 1086 | `INT_B_BUILDING_TEMPLE` | 11 |
| 1087 | `INT_B_BUILDING_SPY_TRAIN` | 1 |
| 1088 | `INT_B_BUILDING_WARRIOR_TRAIN` | 7 |
| 1089 | `INT_B_BUILDING_FIREWARRIOR_TRAIN` | 0 |
| 1090 | `INT_B_BUILDING_RECONVERSION` | 0 |
| 1091 | `INT_B_BUILDING_WALL_PIECE` | 0 |
| 1092 | `INT_B_BUILDING_GATE` | 0 |
| 1093 | `INT_B_BUILDING_CURR_OE_SLOT` | 0 |
| 1094 | `INT_B_BUILDING_BOAT_HUT` | 0 |
| 1095 | `INT_B_BUILDING_BOAT_HUT_2` | 0 |
| 1096 | `INT_B_BUILDING_AIRSHIP_HUT` | 0 |
| 1097 | `INT_B_BUILDING_AIRSHIP_HUT_2` | 0 |
| 1098 | `INT_R_BUILDING_SMALL_HUT` | 0 |
| 1099 | `INT_R_BUILDING_MEDIUM_HUT` | 0 |
| 1100 | `INT_R_BUILDING_LARGE_HUT` | 0 |
| 1101 | `INT_R_BUILDING_DRUM_TOWER` | 0 |
| 1102 | `INT_R_BUILDING_TEMPLE` | 0 |
| 1103 | `INT_R_BUILDING_SPY_TRAIN` | 0 |
| 1104 | `INT_R_BUILDING_WARRIOR_TRAIN` | 0 |
| 1105 | `INT_R_BUILDING_FIREWARRIOR_TRAIN` | 0 |
| 1106 | `INT_R_BUILDING_RECONVERSION` | 0 |
| 1107 | `INT_M_BUILDING_WALL_PIECE` | 0 |
| 1108 | `INT_R_BUILDING_GATE` | 0 |
| 1109 | `INT_R_BUILDING_CURR_OE_SLOT` | 0 |
| 1110 | `INT_R_BUILDING_BOAT_HUT` | 0 |
| 1111 | `INT_R_BUILDING_BOAT_HUT_2` | 0 |
| 1112 | `INT_R_BUILDING_AIRSHIP_HUT` | 0 |
| 1113 | `INT_R_BUILDING_AIRSHIP_HUT_2` | 0 |
| 1114 | `INT_Y_BUILDING_SMALL_HUT` | 0 |
| 1115 | `INT_Y_BUILDING_MEDIUM_HUT` | 0 |
| 1116 | `INT_Y_BUILDING_LARGE_HUT` | 1 |
| 1117 | `INT_Y_BUILDING_DRUM_TOWER` | 0 |
| 1118 | `INT_Y_BUILDING_TEMPLE` | 0 |
| 1119 | `INT_Y_BUILDING_SPY_TRAIN` | 0 |
| 1120 | `INT_Y_BUILDING_WARRIOR_TRAIN` | 0 |
| 1121 | `INT_Y_BUILDING_FIREWARRIOR_TRAIN` | 1 |
| 1122 | `INT_Y_BUILDING_RECONVERSION` | 0 |
| 1123 | `INT_Y_BUILDING_WALL_PIECE` | 0 |
| 1124 | `INT_Y_BUILDING_GATE` | 0 |
| 1125 | `INT_Y_BUILDING_CURR_OE_SLOT` | 0 |
| 1126 | `INT_Y_BUILDING_BOAT_HUT` | 0 |
| 1127 | `INT_Y_BUILDING_BOAT_HUT_2` | 0 |
| 1128 | `INT_Y_BUILDING_AIRSHIP_HUT` | 0 |
| 1129 | `INT_Y_BUILDING_AIRSHIP_HUT_2` | 0 |
| 1130 | `INT_G_BUILDING_SMALL_HUT` | 0 |
| 1131 | `INT_G_BUILDING_MEDIUM_HUT` | 0 |
| 1132 | `INT_G_BUILDING_LARGE_HUT` | 0 |
| 1133 | `INT_G_BUILDING_DRUM_TOWER` | 0 |
| 1134 | `INT_G_BUILDING_TEMPLE` | 0 |
| 1135 | `INT_G_BUILDING_SPY_TRAIN` | 0 |
| 1136 | `INT_G_BUILDING_WARRIOR_TRAIN` | 0 |
| 1137 | `INT_G_BUILDING_FIREWARRIOR_TRAIN` | 0 |
| 1138 | `INT_G_BUILDING_RECONVERSION` | 0 |
| 1139 | `INT_G_BUILDING_WALL_PIECE` | 0 |
| 1140 | `INT_G_BUILDING_GATE` | 0 |
| 1141 | `INT_G_BUILDING_CURR_OE_SLOT` | 0 |
| 1142 | `INT_G_BUILDING_BOAT_HUT` | 0 |
| 1143 | `INT_G_BUILDING_BOAT_HUT_2` | 0 |
| 1144 | `INT_G_BUILDING_AIRSHIP_HUT` | 0 |
| 1145 | `INT_G_BUILDING_AIRSHIP_HUT_2` | 0 |
| 1146 | `INT_M_PERSON_BRAVE` | 3 |
| 1147 | `INT_M_PERSON_WARRIOR` | 35 |
| 1148 | `INT_M_PERSON_RELIGIOUS` | 30 |
| 1149 | `INT_M_PERSON_SPY` | 11 |
| 1150 | `INT_M_PERSON_FIREWARRIOR` | 27 |
| 1151 | `INT_M_PERSON_SHAMAN` | 3 |
| 1152 | `INT_B_PERSON_BRAVE` | 1 |
| 1153 | `INT_B_PERSON_WARRIOR` | 5 |
| 1154 | `INT_B_PERSON_RELIGIOUS` | 4 |
| 1155 | `INT_B_PERSON_SPY` | 0 |
| 1156 | `INT_B_PERSON_FIREWARRIOR` | 0 |
| 1157 | `INT_B_PERSON_SHAMAN` | 2 |
| 1158 | `INT_R_PERSON_BRAVE` | 0 |
| 1159 | `INT_R_PERSON_WARRIOR` | 0 |
| 1160 | `INT_R_PERSON_RELIGIOUS` | 0 |
| 1161 | `INT_R_PERSON_SPY` | 0 |
| 1162 | `INT_R_PERSON_FIREWARRIOR` | 0 |
| 1163 | `INT_R_PERSON_SHAMAN` | 0 |
| 1164 | `INT_Y_PERSON_BRAVE` | 0 |
| 1165 | `INT_Y_PERSON_WARRIOR` | 0 |
| 1166 | `INT_Y_PERSON_RELIGIOUS` | 0 |
| 1167 | `INT_Y_PERSON_SPY` | 0 |
| 1168 | `INT_Y_PERSON_FIREWARRIOR` | 1 |
| 1169 | `INT_Y_PERSON_SHAMAN` | 0 |
| 1170 | `INT_G_PERSON_BRAVE` | 0 |
| 1171 | `INT_G_PERSON_WARRIOR` | 0 |
| 1172 | `INT_G_PERSON_RELIGIOUS` | 0 |
| 1173 | `INT_G_PERSON_SPY` | 0 |
| 1174 | `INT_G_PERSON_FIREWARRIOR` | 1 |
| 1175 | `INT_G_PERSON_SHAMAN` | 0 |
| 1176 | `INT_BLUE_KILLED_BY_ME` | 1 |
| 1177 | `INT_RED_KILLED_BY_ME` | 0 |
| 1178 | `INT_YELLOW_KILLED_BY_ME` | 1 |
| 1179 | `INT_GREEN_KILLED_BY_ME` | 0 |
| 1180 | `INT_MY_NUM_KILLED_BY_BLUE` | 24 |
| 1181 | `INT_MY_NUM_KILLED_BY_RED` | 0 |
| 1182 | `INT_MY_NUM_KILLED_BY_YELLOW` | 0 |
| 1183 | `INT_MY_NUM_KILLED_BY_GREEN` | 0 |
| 1184 | `INT_BURN` | 0 |
| 1185 | `INT_BLAST` | 48 |
| 1186 | `INT_LIGHTNING` | 48 |
| 1187 | `INT_TORNADO` | 47 |
| 1188 | `INT_SWARM` | 47 |
| 1189 | `INT_INVISIBILITY` | 47 |
| 1190 | `INT_HYPNOTISM` | 47 |
| 1191 | `INT_FIRESTORM` | 47 |
| 1192 | `INT_GHOST_ARMY` | 0 |
| 1193 | `INT_EROSION` | 48 |
| 1194 | `INT_SWAMP` | 47 |
| 1195 | `INT_LAND_BRIDGE` | 47 |
| 1196 | `INT_ANGEL_OF_DEATH` | 47 |
| 1197 | `INT_EARTHQUAKE` | 47 |
| 1198 | `INT_FLATTEN` | 47 |
| 1199 | `INT_VOLCANO` | 47 |
| 1200 | `INT_WRATH_OF_GOD` | 5 |
| 1201 | `INT_BRAVE` | 0 |
| 1202 | `INT_WARRIOR` | 20 |
| 1203 | `INT_RELIGIOUS` | 26 |
| 1204 | `INT_SPY` | 1 |
| 1205 | `INT_FIREWARRIOR` | 23 |
| 1206 | `INT_SHAMAN` | 2 |
| 1207 | `INT_SMALL_HUT` | 0 |
| 1208 | `INT_MEDIUM_HUT` | 0 |
| 1209 | `INT_LARGE_HUT` | 5 |
| 1210 | `INT_DRUM_TOWER` | 20 |
| 1211 | `INT_TEMPLE` | 7 |
| 1212 | `INT_SPY_TRAIN` | 1 |
| 1213 | `INT_WARRIOR_TRAIN` | 13 |
| 1214 | `INT_FIREWARRIOR_TRAIN` | 7 |
| 1215 | `INT_RECONVERSION` | 0 |
| 1216 | `INT_WALL_PIECE` | 0 |
| 1217 | `INT_GATE` | 0 |
| 1218 | `INT_BOAT_HUT` | 3 |
| 1219 | `INT_BOAT_HUT_2` | 0 |
| 1220 | `INT_AIRSHIP_HUT` | 0 |
| 1221 | `INT_AIRSHIP_HUT_2` | 0 |
| 1222 | `INT_NO_SPECIFIC_PERSON` | 0 |
| 1223 | `INT_NO_SPECIFIC_BUILDING` | 37 |
| 1224 | `INT_NO_SPECIFIC_SPELL` | 29 |
| 1225 | `INT_TARGET_SHAMAN` | 12 |
| 1226 | `INT_M_VEHICLE_BOAT` | 22 |
| 1227 | `INT_M_VEHICLE_AIRSHIP` | 7 |
| 1228 | `INT_B_VEHICLE_BOAT` | 0 |
| 1229 | `INT_B_VEHICLE_AIRSHIP` | 0 |
| 1230 | `INT_R_VEHICLE_BOAT` | 0 |
| 1231 | `INT_R_VEHICLE_AIRSHIP` | 0 |
| 1232 | `INT_Y_VEHICLE_BOAT` | 1 |
| 1233 | `INT_Y_VEHICLE_AIRSHIP` | 0 |
| 1234 | `INT_G_VEHICLE_BOAT` | 1 |
| 1235 | `INT_G_VEHICLE_AIRSHIP` | 0 |
| 1236 | `INT_CP_FREE_ENTRIES` | 26 |
| 1237 | `INT_RANDOM_100` | 0 |
| 1238 | `INT_NUM_SHAMEN_DEFENDERS` | 0 |
| 1239 | `INT_CAMERA_ANGLE` | 0 |
| 1240 | `INT_CAMERA_X` | 0 |
| 1241 | `INT_CAMERA_Z` | 0 |
| 1242 | `INT_M_SPELL_SHIELD_COST` | 15 |
| 1243 | `INT_SHIELD` | 47 |
| 1244 | `INT_CONVERT` | 47 |
| 1245 | `INT_TELEPORT` | 1 |
| 1246 | `INT_BLOODLUST` | 1 |

## `cpatr` layout (144 bytes)
| Off | Size | Type | Content | Status |
|---|---|---|---|---|
| 0 | 48 | `u8[48]` | attributes; bytes 33-47 always 0 | [files] |
| 48 | 32 | `char[32]` | name, NUL-padded, e.g. "Doc 010" (19 files say "Doc 047") | [files] |
| 80 | 4 | `u32` | starting spells, bit N = spell model N (e.g. 0x20404 = blast, erode, convert) | [editor] bits |
| 84 | 4 | `u32` | starting buildings, bit N = building model N (e.g. 146 = small hut, tower, warrior training) | [editor] bits |
| 88..131 | | | BuildingsAvailableLevel/Once, SpellsNotCharging, SpellsAvailableOnce[32]: all 0 | [files] |
| 132 | 2 | `u16` | vehicles, bit N = vehicle model N (0, 2, 6, 10, 16, 30 seen) | [files] |
| 134 | 2 | `u8, u8` | TrainingManaOff, Flags: 0 | [files] |
| 136 | 4 | `u32` | Spare1: the file number in 49 files (10 in the stubs, 99 in cpatr081) | [files] |
| 140 | 4 | `u32` | Spare2: 0 | [files] |

Bytes 80-135 have the same layout as the level header's first 56 bytes (`PLAYERTHINGS`).
The editor names attribute byte i after internal `1000 + i` (`INT_ATTR_EXPANSION`, ...), but the values fit poorly
(byte 0 is 36 in every file, byte 10 always 64, byte 21 always 182): **unverified**. Every real script sets its
attributes in its turn-0 block anyway. Bytes 80-135 are read (single player): they are the computer tribe's own
starting spell record, its learned-spell mask and its charges (bytes 100-131, 0 in every shipped file), rev/economy.md
"Start".

## Which scripts the levels use [files]
Level header bytes 89, 90, 91 = script number for red, yellow, green, byte 99 = blue (always 0); 0 = none
(see level-format.md). Slots beyond NumPlayers (byte 88) hold junk (4, 5, 64, 99).
- The campaign (2001-2025, 2079) uses 10-78. All scripts it references in active slots exist.
- Multiplayer levels use the stubs (80, 82-84, 101, 112, 120, 122).
- **Missing scripts in active slots**: levl2100 (100), levl2110 (85), levl2131 (130).
- cpscr081 is never referenced; cpscr099 only by an inactive slot of levl2112.
- **Every campaign level is scripted, with AI and level events mixed in the same script.** Decompiling the
  scripts of 2001-2025 and 2079 shows:
  - all 26 queue messages: `CREATE_MSG_NARRATIVE` in all but 2001, `CREATE_MSG_INFORMATION` in 12;
  - 23 switch on `GIVE_UP_AND_SULK` (all but 2001, 2002 and 2079);
  - 17 play a flyby;
  - 16 watch stone heads (`GET_HEAD_TRIGGER_COUNT`), and 7 fire `TRIGGER_THING`;
  - 4 end the level themselves: 2005 and 2079 are won, 2010 and 2015 are lost (2019 does both), the others end
    by the normal victory rules;
  - the tutorial 2079 (1 069 lines) drives the UI: flashing buttons, panels, the human's shaman.
  When several tribes share a script, its level events run once per tribe. Level 2002, for instance, runs
  cpscr074 for all three tribes: whether the messages repeat or the game only runs events for one tribe is
  unknown.
- The other files in `levels/` hold no scripts:
  - `levlNNNN.inf` (26 B) is a designer note, e.g. "island 1 Access Level".
  - `constant.dat` (11 712 B) is obfuscated.
  - `objectiv.dat` (768 B, 16-byte records) and `levlspc2.dat` (924 B) are small binary tables. Their meaning is
    unknown.
- The wiki's level list gives the same numbers: 2100 uses 100, 2110 uses 085 and 2131 uses 130. It also
  shows the Undiscovered Worlds levels (`levluw/`) using 001, 002, 079, 085, 087, 098, 119, 124, 130 and 138. So
  the missing scripts probably ship with that add-on (no `levluw/` here to check). Unused slots of 2- and
  3-tribe campaign levels often hold 004/005 [wiki].

## Writing scripts the way the originals look
Fields in first-use order, unique; user variables in first-use order; zero words after `SCRIPT_END`; unused fields
filled with `0x03`; user variables and pointers 0; AND/OR chains left-nested; EVERY operands stored minus 1.

## Lua successor (Populous: Reincarnated "Script4") [lua]
The Reincarnated patch runs Lua scripts against the engine. popscript-upgrader turns a classic script into
one. Its output, simplified, shows how the two models line up:

```lua
MY_TRIBE = TRIBE_RED                       -- the converter's --tribe; the script number is dropped
SC2_USR_FLAG = 0                           -- user variables become globals, saved in OnSave/OnLoad
computer_init_player(getPlayer(MY_TRIBE))
function OnTurn()
    if getTurn() == 0 then                 -- IF (INT_GAME_TURN == 0)
        STATE_SET(MY_TRIBE, CP_AT_TYPE_TRAIN_PEOPLE, ON)
        WRITE_CP_ATTRIB(MY_TRIBE, ATTR_EXPANSION, 24)
    end
    if ((getTurn() + MY_TRIBE + 7) % 256 == 0) then   -- EVERY 256 7
        if MANA(MY_TRIBE) >= PLAYERS_SPELL_COST(MY_TRIBE, M_SPELL_BLAST) then
            ATTK_RST = ATTACK(MY_TRIBE, TRIBE_BLUE, 10, ATTACK_BUILDING, M_BUILDING_HUT, 0,
                              M_SPELL_BLAST, M_SPELL_NONE, M_SPELL_NONE, ATTACK_NORMAL, 0, -1, -1, -1)
        end
        SC2_USR_CNT = COUNT_PEOPLE_IN_MARKER(TRIBE_BLUE, 3, 4)   -- query output becomes a return value
    end
end
```

- The `Script4_Popscript` module exposes every classic command as a function taking the player first:
  `ATTACK`, `SET_SPELL_ENTRY`, `SET_MARKER_ENTRY`, `MARKER_ENTRIES`, `STATE_SET`, `READ_CP_ATTRIB` and
  `WRITE_CP_ATTRIB`, the message and flyby functions...
  - Queries return their value instead of writing a variable.
  - Its enums give the runtime values of the keywords: `ATTACK_MARKER/BUILDING/PERSON` = 0/1/2,
    `ATTACK_NORMAL/BY_BOAT/BY_BALLOON` = 0/1/2, `GUARD_NORMAL/WITH_GHOSTS` = 0/1, tribes blue..green = 0..3.
  - They also give the internal-variable numbers, which match the "Internal variables" table one for one
    (`INT_GAME_TURN` 0 ... `INT_BLOODLUST` 1246, attributes 0..47).
- Game state is read straight from the engine structures: `_gsi.Players[t].NumPeople`, `NumPeopleOfType[model]`,
  `PLAYERS_BUILDING_OF_TYPE(t, model)`, `MANA(t)`, `getTurn()`.
- Beyond PopScript, the API has about 30 modules (things, persons, map cells, spells, flybys, drawing, ImGui,
  network, save data). It also has engine hooks: `OnTurn`, `OnCreateThing`, `OnDeleteThing`, `OnTrigger`,
  `OnSpellCast`, `OnPlayerDeath`, `OnLevelInit`, `OnSave`/`OnLoad`, `OnKeyDown`, `OnChat`...
  - The community uses those hooks for level logic that PopScript could not express.
  - Lockstep safety is left to the script author: synced `G_RANDOM` versus local `L_RANDOM`.
- The converter is best effort; trust the original scripts, not its output:
  - Several argument orders differ from its own API dump: `STATE_SET`, `PLAYERS_SPELL_COST`, and spell versus
    building in `GIVE_PLAYER_SPELL`.
  - It does not handle `||` or arithmetic expressions.
  - Its single-file mode is broken.

## What this means here
- `source.rs` compiles the source language above into a `cpscr` file laid out as the shipped ones, for our own levels
  (level-format.md "Making a level"): one dialect, braces; `ENDIF` and `SCRIPT_END` mandatory; `&&` after `||` in a condition is
  refused, as the left-nested files would read it `(a || b) && c`. `source::print` is the way back (`$v0`... for the variables, whose
  names are not in the file): `just level-info` prints a level's scripts with it, `ai_script_info <file> --source` one.
- `crates/pop3-ai-script` parses `cpscr` into the statement tree above (`ast.rs`), folds a recognized
  `FLYBY_CREATE_NEW..=FLYBY_START` run into one `Stmt::Flyby` (`flyby.rs`), and runs the tree's control flow
  (`IF`/`EVERY`/`SET`/`INCREMENT`/`DECREMENT`/`MULTIPLY`/`DIVIDE`) through `interp::Interpreter`, which resolves
  a `Flyby`'s keyframe fields (`Const`/`UserVar`/`Internal`) into a plain-number `interp::ResolvedFlyby` before
  calling `Env::on_flyby` (the only way to read a user variable is through the interpreter, so `Env` never sees
  a raw `Field`), and hands every `DO` command to an `interp::Env` trait undecided.
  - Use integers only. `INT_RANDOM_100` comes from `map::Lcg`.
  - Effects go through `Command`, so lockstep replays match.
- `game_core::ai_script` is the real `Env`, once per computer tribe: `load_tribe_scripts` reads a tribe's
  `cpscrNNN.dat` (`LevelHeader::ai_scripts`) in `GameMap::load_original`, runs its turn-0 setup block once right
  there, then `GameMap::tend_ai_scripts` runs it again every later `tick()` (the `ELSE { EVERY ... }` branch) —
  the same function either way, no special-casing for turn 0. Real so far:
  - `DO SET_REINCARNATION ON/OFF` (`GameMap::remove_reincarnation`/`restore_reincarnation`,
    `WorldEvent::RemoveSite`/`RestoreSite`, site.rs's `ReincarnationSite::enabled`).
  - A flyby (`ScriptEnv::on_flyby` -> `WorldEvent::StartFlyby` -> `GameMap::active_flyby`,
    `GameMap::tend_flyby` clearing it once finished or past its cancel grace period): the client
    (`crates/game-client/src/flyby.rs`) poses `CameraRig` from its keyframes each frame, shows a
    "Flyby"/"Cancelled flyby" banner, and sends `Command::CancelFlyby` for Space when
    `FLYBY_ALLOW_INTERRUPT` is on — camera only, matching the worked example's own
    `ENABLE_USER_INPUTS` before `FLYBY_CREATE_NEW` (nothing else locks). `FLYBY_SET_EVENT_TOOLTIP`
    holds up the tooltip of the head (index 0) or building (index 1) on its point's own cell for its duration
    (`flyby::tooltip_now`; ours searches 6 cells, the original only that cell: rev/ai.md "Rally details, the
    wildmen task's start check, the drum tower garrison, the flyby tooltip").
  - Other real `DO` commands (`ai_script.rs`'s module doc keeps the exact list): `CALL_TO_ARMS` (buildings.md "Towers"), `SET_NO_BLUE_REINC` (always owner
    0, whichever tribe's script calls it), every `STATE_*` toggle (`crate::ai::state::bit_for` -> `NativeAi`'s
    bitset), `SET_DRUM_TOWER_POS`/`BUILD_DRUM_TOWER` (a drum tower plan placed or topped up at once,
    `GameMap::ai_build_at`), `DELAY_MAIN_DRUM_TOWER`/`BUILD_MAIN_DRUM_TOWER` (gate the engine's own),
    `TRAIN_PEOPLE_NOW` (`GameMap::ai_train_now`), `ATTACK` (`GameMap::ai_attack`, `ai::AttackGoal`: person,
    building, marker; `damage` too), `SET_SPELL_ENTRY` (`GameMap::ai_set_spell_entry`), the gifts
    (`GIVE_MANA_TO_PLAYER` -> `ManaPool::add`; `GIVE_ONE_SHOT` -> `worship::one_more_shot`, as a totem's one-shot
    reward; `GIVE_PLAYER_SPELL` -> `SpellBook::set(.., Known)`; `REMOVE_PLAYER_THING` hides a spell or a buildable
    kind, whichever `model` resolves to), `TRIGGER_LEVEL_WON`/`LOST` (`GameMap::declare_outcome`, `Reason::Scripted`:
    blue wins, or the script's own tribe; our reading of "ends the level", not traced), the timer trio
    (`NativeAi::timer_end`; no countdown drawn yet), `GIVE_UP_AND_SULK`, messages and `OPEN_DIALOG`, the input lock,
    `PUT_PERSON_IN_DT`, `KILL_TEAM_IN_AREA`, `TRIGGER_THING`, the tutorial UI commands, `MOVE_SHAMAN_TO_MARKER`,
    `CONVERT_AT_MARKER`, `PREACH_AT_MARKER`, `SEND_ALL_PEOPLE_TO_MARKER`, the buckets and `VEHICLE_PATROL` (sections above). Queries answering for real: `I_HAVE_ONE_SHOT`, `NAV_CHECK`, `IS_SHAMAN_AVAILABLE_FOR_ATTACK`,
    `COUNT_ANGELS`, `IS_BUILDING_NEAR`, `GET_NUM_ONE_OFF_SPELLS`, `GET_HEAD_TRIGGER_COUNT`, the marker queries
    (`COUNT_PEOPLE_IN_MARKER`, `GET_HEIGHT_AT_POS`, `IS_SHAMAN_IN_AREA`) and the `BLUE` watchers listed above. Every
    other command reaches `ScriptEnv::do_call` and does nothing ([todo/ai.md](../todo/ai.md)). Every command the tutorial
    (cpscr057) uses is in.
  - `int_var` backs `INT_GAME_TURN`, `INT_MY_NUM_PEOPLE`, the per-colour headcounts (`ScriptEnv::color_headcount`),
    the `INT_*_KILLED_BY_*` family (`GameMap::kills[killer][victim]`), the `INT_<c>_BUILDING_*`/`INT_<c>_PERSON_*`
    counts, the mana, costs and vehicle counts (`stock`) and every `INT_ATTR_*` (round-tripped through `NativeAi`). Any other internal variable reads back as its
    own numeric token id, not 0: a safe default for the many identifier-like ones (`INT_WARRIOR`,
    `INT_NO_SPECIFIC_BUILDING`...), which is how `do_call` recovers which model or kind a resolved `Field::Const`
    named.
  - `Interpreter::resolve_call` resolves every `Field` of a `DO` call (one nested in a `Team`/`TeamWild` argument
    included) to a plain `Field::Const` before `do_call` sees it, since an `Env` does not own the interpreter's user
    variables. A query's `var_field` output goes back the same way: `Env::do_call` returns `Option<i32>`, and
    `Interpreter::exec_stmt` writes a `Some` into the call's last `var_field` argument.
- The native engine (`game_core::ai`, rev/ai.md "Native AI"), one `NativeAi` per computer tribe:
  - `GameMap::tend_native_ai` runs a priority sweep every 64 ticks (`SWEEP_EVERY`, phased by owner; a different
    clock from the script's `EVERY` phase): repair an own building that lost wood once its repair delay is over and
    nobody works on it [guess: the original's repair choice is not traced], else construct an essential building
    while fewer than `MAX_BUILDINGS_ON_GO` are going on (drum tower first, then the training buildings and vehicle huts
    its `PREF_*` ask for, then a small hut while its housing places are fewer than `HOUSE_PERCENTAGE`, rev/ai.md "What
    the computer builds next, and when it wants a hut"; the sites going on get their builders meanwhile), train people towards the
    `INT_ATTR_PREF_*_PEOPLE` shares, post a spare defender up to a quota; the first that can act, acts ("position 0
    is always construct buildings"). Every decision goes through `GameMap`'s public order/builder helpers
    (`place_building`, `build_orders`, `send_into`, `set_patrol`, `apply`), like a human's input: a different engine
    only has to make the same calls.
  - Its starting attributes (`ai::default_attrs`) are the original's: the `cpatr` file's attributes are wiped at
    load, so every attribute a script does not set is 0 (`PREF_*_PEOPLE`, `MAX_DEFENSIVE_ACTIONS`, the spy
    attributes included), except `SPELL_DELAY` 12 and `BOAT_HOUSE_BROKEN` 1 (rev/ai.md "AI script opcodes:
    buckets, NAV_CHECK, one-shots, head triggers, flyby end"). Live, red on level 1 never trains on its own
    (rev/ai.md "Level 1, live"). `MAX_TRAIN_AT_ONCE` 1 makes a second trainee wait outside: ours gets that from the
    training hut itself (room for one, the rest queue at the door, huts-and-training.md "Training huts"); the
    attribute is not read. `TRAIN_PEOPLE_NOW`'s every-128-turns refill on level 1 gives 2 warriors because the
    script's warrior count (`INT_M_PERSON_WARRIOR`) rises only when a warrior comes out, which ours does too.
  - `DO ATTACK` is the one task the sweep never enqueues itself (the native AI never decides to attack). The fighters
    are each type's `AWAY_*` share of `num`, the nearest the home point first, then any type for the rest
    (`ai_recruit`; free followers, not the shaman), and set off with however many there are. They first gather (`ai_muster.rs`) at the `SET_DRUM_TOWER_POS` spot, else the reincarnation site, unless
    `INT_ATTR_DONT_GROUP_AT_DT` > 0; they set off once all are within `GATHERED_CELLS` (3) of it or after `MUSTER_WAIT`
    (20 s), both guesses. With an `m1` marker the force then gathers again at its cell centre the same way
    (`Muster::then`), and only then attacks; without a first gathering point it gathers at `m1` only. Whoever was sent into a hut or a tower
    meanwhile comes out when the force sets off. `damage` tracks a `Sortie` per force, its kill score (`GameMap::ai_credit_kill`,
    `tend_ai_sorties` calling survivors home with an `Order::MoveTo` once reached or the target is dead).
  - Auto-cast: `SET_SPELL_ENTRY` slots are checked every `REACTIVE_EVERY` (8 ticks, a guess) by
    `tend_ai_spellcasting`/`ai_cast_if_ready`: she casts the first slot with `min_people` enemies within the spell's
    `cast_range` whose `base` flag matches whether she is within the base watch (`ai_base_watch`:
    `SET_BASE_MARKER`/`SET_BASE_RADIUS`, else the home point and settlement), through the same `Command::Cast` as a human click (`Spell::at_point`).
    `mana` is read and dropped: the book's cost and charges already gate casting.
  - Counter-attack (`STATE_DEFEND`/`STATE_DEFEND_BASE`, `ai_defend_base`/`tend_ai_defense`): on the same rhythm, one
    idle fighter from anywhere in the tribe goes for the nearest intruder within the base watch: whoever is out
    already first, else someone at home in a hut, who comes out for it (tower garrisons and trainees stay).
    An intruder none of them can get at is left for the next nearest [ours]: no walk leads there, or it is in a
    vehicle and none of them throws (they stood stranded on the shore under every passing balloon) - distinct
    from `spotting.rs`'s per-unit auto-engage, which only looks a few cells round an idle unit.
  - Garrisons (`ai_garrison.rs`), vehicle building and attacks by vehicle (`ai_vehicles.rs`) are guesses (the
    `POPULATE_DRUM_TOWER` and `BUILD_VEHICLE` rows, `ATTACK`'s `attack_type`, `VEHICLE_PATROL`). Not modelled: the
    original's worker search and site search (rev/ai.md "Worker selection and building sites": the nearest by
    availability tier, and a fixed spiral out from home; ours: a bounded random site search, idle braves in id
    order).
  - `GameMap::markers` holds the header's `Markers[256]` (`marker_cell`/`marker_pos`). With it, level 1's two
    scripted raids wait on their `GET_HEIGHT_AT_POS` land-connection check as in the original (regression test
    `a_level_1_shaped_script_withholds_its_raid_until_its_marker_cluster_is_land_bridged`).
- Lockstep: two peers resolving different `SpellStats` would diverge, so `SpellBook::constants_hash` (every spell's
  `cost`/`max_charges`, the two fields that feed the simulation) and `game_net::Message::Handshake
  { constants_hash }` (tag 3, `constants_match`; multiplayer.md "Wire format") exist. `game-net` had no precondition
  check of any kind before. Nothing calls it yet (no host/join flow).
- Keep the AI behaviours (states, attributes, marker and spell entries, attacks) as plain simulation data that
  the script sets. A future native or Lua-like scripting layer can then drive the same data, the way Script4
  wraps the original functions.
- Open before implementing the rest of the actual AI (giving every other `DO` command real behaviour):
  - a decompiled-listing pretty-printer ([todo/ai.md](../todo/ai.md))
  - what `SET_ATTACK_VARIABLE` receives
  - the unknown states and commands marked "-" or "?" above

  **Resolved**: the `EVERY` off-by-one and its per-tribe phase are both confirmed against the exe
  ("How a script runs" above) and implemented (`pop3_ai_script::interp::every_fires`/`run_turn`, now
  threading the script's own tribe number through from `GameMap::tend_ai_scripts`).
