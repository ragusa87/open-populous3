# Balance constants (original `levels/constant.dat`)

The game's balance values (mana, spell costs, unit life and speed, wood, training, hut breeding, spell ranges...)
live in one obfuscated text file. Decoded here [files]; names and the plain-text form are confirmed by the
community: PopRe wiki page "Constant" and Brandan Lasley's `New_Constants.dat` (2012), whose 231 integer
values all match ours. Parsed by `pop3_format::constants::Constants` (`Constants::parse`/`load`, reusing
`LevelError`) — read today by `game_core::spell_book`'s `SpellStats::from_constants`/
`SpellBook::apply_constants` (the whole spell-balance group) and `game_core::balance::Balance::apply_constants`
(units' own `life` sub-group, its exact `LIFE_<P>` suffixes `[ours]`, a guess - [ai backlog](../todo/ai.md)
"`constant.dat`" - with `LIFE_AOD`, plus `SPY_DISGUISE_DELAY`, `AOD_DURATION` and `AOD_KILL_COUNT`), both from `GameMap::load_original`; every other group below (units' own speed/damage, wood, training,
huts) is parsed into the same map but nothing reads it yet ([ai backlog](../todo/ai.md) "`constant.dat`").

## Encoding [files]
- `levels/constant.dat`, 11 712 bytes in the install checked here (French release, 1998).
- Byte `i` is XORed with `!(1 << ((i + 5) % 8))`: the key cycles `DF BF 7F FE FD FB F7 EF`. The same formula
  decodes and encodes, over the whole file, from byte 0.
- After decoding, bytes 0-1 are `9F C1`, then plain text to the end of the file. The rest of the text has no
  byte outside printable ASCII, tab and CR/LF. Those two bytes are probably a marker or checksum: they are not
  the byte sum, a CRC-32's low half or the length. Unverified.
- The community edits a plain-text `constant.dat` that the game also accepts (wiki), so the loader probably
  tests the marker and decodes only when it is present. Unverified here.
- `Constants::parse` follows that same guess, `[ours]`, since the real loader's own test is unconfirmed: XOR
  decode first; if the result starts `9F C1`, strip it and read the rest as text; otherwise, if the *raw*
  bytes already look like plain text (nothing but printable ASCII/tab/CR/LF), read those directly; otherwise
  it's neither, an error. A line that isn't `NAME = integer` (or whose name lacks `P3CONST_`) is skipped, not
  fatal — lenient, matching the format's own community-editable intent.

## Text format [files]
```
##########################
#	POP3 BALANCE FILE
##########################

P3CONST_START_MANA		=	30000		# Players mana at start of level
P3CONST_SPROG%_POP_BAND_00_04%	=	30
P3CONST_TRAIN_MANA_BAND_21+	=	250	# % of mana cost used for this number of specialists
```
- Lines end in CRLF, and the last line has no line ending.
- `#` starts a comment, both on its own line and after a value.
- A line is `NAME = integer`, separated by tabs or spaces. Every value is a non-negative decimal.
- Names start with `P3CONST_` and may contain `%` and `+`.
- There are 255 assignments. `P3CONST_CONV_SPY` appears twice: first in the unit group (1), then in the
  building group (4000), so the game probably reads them in order, by position rather than by name. Unverified.

## Contents
Units:
- Speeds are in engine units, and life in hit points.
- Spell ranges (`SP_W_RANGE_*`) are world units, 1 cell = 512.
- `*_COUNT_X8` durations are in turns / 8.

| Group | Constants | Example values |
|---|---|---|
| Mana | `START_MANA`, `MAX_MANA`, `MANA_F_{BRAVE,WARR,...}` per person, `MANA_F_{TRAINING,HOUSED,WORKING}` %, `MANA_F_HUT_LEVEL_1..3` %, `MANA_UPDATE_FREQ` (2^n - 1), `HUMAN/COMPUTER_MANA_ADJUST` %, `SHAMEN_DEAD_MANA_%_LOST/GAIN` | 30 000, 1 000 000; brave 15, specialists 4, shaman 30; update every 15 + 1 turns; human 125 %, computer 50 % |
| Spell costs | `SPELL_<X>` | blast 10 000 ... volcano 800 000 |
| Spell charges | `SP_1_OFF_MAX_<X>` (max one-shots), `SPELL_<X>_OPT_S` (recharge time, seconds) | blast 4 and 30 s, volcano 1 and 300 s |
| Spell ranges | `SP_W_RANGE_<X>`, `ALT_BAND_0..7_SPELL_INCR` / `_SUPER_INCR` (% of the range per altitude band, 80..150) | blast 3072, convert 8192, teleport 65 536 |
| Spell effects | `HYPNO/INVISIBLE/SHIELD/BLOODLUST_COUNT_X8`, `*_NUM_PEOPLE`, `LIGHTNING_NUM_KILLS`, `SWARM_PERSON_DAMAGE`, `FIRESTORM_DURATION`, `LAND_BRIDGE_*`, `AOD_*`, `BLOODLUST_*_X` multipliers, `LSME_DURATION_SECS` | shield 180 x 8 turns, 6 people |
| Units | `LIFE_<P>`, `FIGHT_DAMAGE_<P>`, `WOOD_<P>` (wood carried) with `<P>` `BRAVE`, `WARR`, `SPY`, `PREACH`, `SWARR`, and `SHAMEN` for life, `SHAMAN` for the other two (`LIFE_AOD` the Angel of Death's); `<TYPE>_SPEED`, `<TYPE>_DT_RADIUS` (detection radius in a tower) with `<TYPE>` `BRAVE`, `WARRIOR`, `RELIGIOUS`, `SPY`, `SUPER_WARRIOR`, `MEDICINE_MAN` [files] | brave life 1000 speed 70, warrior life 1800 damage 360 |
| Firewarrior | `SW_BLAST_DAMAGE`, `SW_FIRE_RATE`, `SW_*_TOWER`, `SW_BLDG_DAMAGE_DELAY` | 100, 25 |
| Conversion | `CONV_<P>` (preacher), `CONV_<BUILDING>` (training time?), `PREACHEE_CONV_FREQ/CHANCE` (read: `Balance::sermons`, 200 / 3 by default) | |
| Training | `HUMAN/CP_TRAIN_MANA_<P>`, `TRAIN_MANA_BAND_00_03`, `_04_07`, `_08_11`, `_12_15`, `_16_20`, `_21+` (% of the cost by specialist count) [files] | human warrior 3500, computer 1000 |
| Wood | `TREE1..6_WOOD_VALUE` and `_GROW` (added every 16 frames), `WOOD_<P>` (carried), `WOOD_<BUILDING>` with `HUT_1..3`, `DRUM_TOWER`, `TEMPLE`, `SPY_HUT`, `WARRIOR`, `SUPER`, `RECONV`, `BOAT_1`, `AIR_1`; `WOOD_VEHICLE_BOAT1`, `_AIRSHIP_1` [files] | tree 400, grow 2, hut 300, temple 800 |
| Huts | `HUT1..3_SPROG_TIME`, `SPROG%_POP_BAND_*` (breeding speed by population %, 30..200), `MAX_POP_VALUE__HUT_1..3`, `NEAR_BLDG_CELLS` | 4000 / 3000 / 2000, 3 / 5 / 7 |
| Terrain | `WALK_ALT_DIFF2`, `BUILD_ALT_DIFF2` (max height step to walk on or build) | 384, 160 |
| Misc | `MULTIPLE_SELECT_NUM`, `DME_RESTORE_TIME`, `TRIGGER_REACTIVATE_TIME`, `SPY_DISGUISE_DELAY` (read: `Balance::spies`, 63 by default), `HUMAN_REINC_START_DELAY`, `VEHICLE_LIFE_*` | |

## Community findings (not from the files)
- The "extended" or "forbidden" constants are about 100 more values (builders per building, the tree models...).
  Xandra and Brandan found them in the executable's memory in 2012, and they are not in `constant.dat`.
- Value Studio 2012 is a constant editor. The wiki recommends raising `WALK_ALT_DIFF2` to 600-900 and
  `BUILD_ALT_DIFF2` to 200-300 to fix pathfinding and placement on bumpy ground.

## Use here
- Read it from the original install when one is present, and never ship it. Generated mode needs its own
  defaults, written by us, not copied. Done for the spell group, units' own `life` and `FIGHT_DAMAGE_<P>` (`Balance::fight_damage`, read by melee blows), the walking speeds (`<TYPE>_SPEED`, `Balance::speeds`, copied onto each person as it is made, `Unit::speed`, like its life), the wood of buildings and vehicles (`WOOD_<BUILDING>`, `WOOD_VEHICLE_*` in pieces of 100, `Balance::wood`, copied onto each building as it is added or grows, `Building::cost`; a kind our defaults make of no wood stays so) and of trees (`TREE<N>_WOOD_VALUE`, `_GROW`, `Balance::trees`, by scenery model), the huts' breeding times and bands, the training costs and bands, and the income's rhythm, human adjustment and shaman rate, the towers' detection radii (`<TYPE>_DT_RADIUS`, the type names of `<TYPE>_SPEED`), the sermons' `PREACHEE_CONV_FREQ`/`_CHANCE` (`Balance::apply_constants`): `GameMap::load_original`
  loads the sibling `constant.dat` next to the level's own `.dat` (`Constants::load`, silently falling back to
  our own defaults on any failure, same as the `.hdr`'s own `.ok()` right beside it) and resolves a `Balance`
  from it (`Balance::apply_constants`) *before* calling `from_level` — every person it places
  (`with_shamans`/`with_people`, `GameMap::spawn`) already spawns through that corrected `balance`, not just
  units made afterward. `from_level` itself takes the `Balance` to use as a parameter now (so a caller that
  never resolved one, same as every `bare`/`sandbox_*` constructor, just passes `Balance::ours()`) — the
  `--no-original` contract is unchanged, only `load_original`'s own caller can ever hand it anything else.
- Our spell and unit placeholders (spells.md, units.md, buildings.md) can then be checked against the real
  values. The per-spell table (cost, charges, range, altitude bands, effects) is in spells.md "Original balance".
- The spell costs here are the same numbers the AI scripts read through `INT_M_SPELL_*_COST` (ai-scripts.md).
  Whether those are adjusted, e.g. by `COMPUTER_MANA_ADJUST`, is unknown.
- Lockstep note, not solved here: two peers with different installs (or one with, one without) would resolve
  different `SpellStats` (or, now, a different `Balance::units`) for the same spell/kind and silently diverge
  — the same class of problem as any other install-dependent content, just newly able to affect the
  simulation (spell costs, unit life) rather than only
  cosmetics. `game-net` doesn't check for this yet ([multiplayer backlog](../todo/multiplayer.md)).
