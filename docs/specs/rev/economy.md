# Mana and wood

Part of the original engine analysis ([index](README.md)).

## Mana rules [exe]
A tribe holds:
- `bank`: mana banked, clamped to `0..MAX_MANA`. Only a controller-type-1 tribe ever banks; a human tribe's bank
  stays 0 (written only by the tribe reset and a cheat);
- `incoming`: mana gained this turn, not yet distributed;
- `reservoir`, `delay`, `rate`: delayed mana (gifts, shaman kills);
- `poured[spell]`: per spell, the mana poured toward its next charge so far (it counts **up** from 0 to the cost);
- `poured_total`: the sum of `poured` over the spells;
- `last_income`.

Corrected 2026-12-08: earlier text had `charge[spell]` counting down ("mana still needed") and `needed` as their
sum; the code adds the share to the per-spell total (see "Mana distribution and cast cost").

### Every turn, per tribe
```text
if income turn: incoming += income(tribe)            # see Income
release_reservoir(tribe)                               # see Reservoir
distribute(tribe)                                      # see Distribution
```

### Income
- Only on turns where `turn & mask == 0`, and never when level flag 0x20 is set. The mask is a dword the
  income check reads, which is **not** one of the exe's named constants: `constant.dat`'s
  `P3CONST_MANA_UPDATE_FREQ` (15) never reaches it, and it stays at the exe's 3, so income comes **every 4 turns**
  (3 per second). Measured 2026-12-08 on level 1: live value 3, and the player's poured spell mana grew by exactly
  `last_income` every 4 turns (turns 301, 306, 308, 313, 316: +105 each).
- `sum` over the tribe's people of:

| Person | Busy | Idle | Constants |
|---|---|---|---|
| brave | 15 | 4 | `MANA_BUSY_BRAVES`, `MANA_IDLE_BRAVES` |
| warrior, spy, firewarrior | 5 | 4 | `MANA_BUSY_SPECIALS`, `MANA_IDLE_SPECIALS` |
| preacher | as specialists, with one extra check (maybe "is preaching") | | same |
| shaman | 30 | 30 | `MANA_F_SHAMEN` (file) |
| wild, angel of death | 0 | 0 | |

  The busy/idle values are exe defaults; those constants are not in `constant.dat`. "Busy" is probably "inside a
  building" or "working" (unverified). **Note for whoever chases this next**: busy generates MORE mana than idle
  (15 vs 4 for a brave) - the opposite of "stay idle to generate mana" - so if "busy" does turn out to mean
  "currently running an order/state other than plain idle" (state 10 with no group at all, "Idle behaviour"), the
  economic incentive this creates is "get idle units into SOME task quickly", not "let them sit idle for income";
  not confirmed this session which field/state the income routine actually reads for this flag.
- `gain = sum * adjust >> 8`, `adjust` being `HUMAN_MANA_ADJUST` for a human tribe and `COMPUTER_MANA_ADJUST`
  otherwise, in 8.8 (file: 125 % and 50 %; exe: 200 % and 25 %).
- `incoming += gain`, `last_income = gain`.

Example: 20 busy braves, 4 idle warriors and the shaman make 300 + 16 + 30 = 346, ×1.25 for a human = 432 mana every
4 turns (0.33 s), about 1296 mana per second.

### Reservoir
- `give_mana_delayed(tribe, amount)`: `reservoir += amount`, `delay = 1000` turns, 83 s (50 turns, 4 s, in a
  multiplayer game).
- The flag is `game_flags_1` (0x89C661) bit 0x8, the **multiplayer game** flag [exe]. Its one setter is the
  network lobby's loop (0x40F16D), when the lobby state (0x894CF9) is 5, "start the game": the host sets it once
  every player is ready (0x40F81F), a client on the host's start message (0x413CB0). It is cleared when a game is
  left (`clear_tribe_session`, 0x445430). Campaign games never set it: 1000 turns there.
- Earlier notes read this bit as the BYRNE cheat switch. The cheat keys (Tab+F2 mana, and the rest of that
  cluster) run only when it is **clear**: it switches the cheats off in multiplayer, it does not turn them on.
- Only two things give mana through the reservoir: the shaman killer's share ("Shaman death") and a mana
  discovery (kind 6, its amount, when its 82-turn countdown ends, "The reward icon over a vault"). Every other
  gift (scripts, refunds, cheats) goes straight to `incoming` (`add_mana`, 0x41A4F0); no totem path reaches it.
- While `delay` counts down, nothing is released. Then `reservoir` flows into `incoming` at `rate` per turn.
- `rate` is set when the release starts, from the amount left:

| Amount left | Rate per turn |
|---|---|
| below 36 000 | amount / 24, at least 1 |
| 36 000 .. 361 500 | 1500 |
| above 361 500 | amount / 240 |

### Mana distribution and cast cost [exe]
Traced 2026-12-08. Supersedes the older "the rest goes to `bank`" reading.

Positive `incoming`:
```text
training buildings first: up to half of incoming, at most cost/32 each ("Training buildings");
    buildings not training give their store back, 100 per turn
loop:
    restart = false
    n = spells that are learned, allowed by kind, unblocked, charges < max
    if n == 0: go to "nowhere to go" below
    if n >= incoming: stop                       # needs incoming > n
    share = incoming / n                         # integer division; the remainder stays in incoming
    for spell in 1..21 (spell id order, same filters):
        poured[spell] += share; incoming -= share
        while charges < max and poured[spell] >= cost: charges += 1; poured[spell] -= cost
        if it gained a charge and is now full: incoming += poured[spell]; poured[spell] = 0; restart = true
    if restart: loop
incoming = 0                                     # whatever is left is lost
poured_total = sum of poured
```
- The remainder of `incoming / n` is re-split only if some spell filled up in that pass; otherwise it is thrown
  away with the rest at the end of the turn. A spell that gains a charge without filling keeps its leftover in
  `poured`.
- A human (controller type 2) tribe never banks: mana no spell and no training building takes is lost.
  `START_MANA` goes into `incoming` at the tribe reset, so it charges a human's spells like any income.
- Controller type 1: the leftover (or a negative `incoming`) goes into `bank`, clamped at 0.

"Nowhere to go" (n == 0), local tribe only, `incoming > 0`, no training building took mana,
and at least one learned, not-full spell is **blocked**: a global "mana wasted" flag is set (the mana bar's flash,
"The mana bar (HUD)") and, through the advisor gate, the one-shot message text 1187 ("Shaman, you are
wasting Mana that you could use to charge up other spells. Right-click on a spell's icon to begin charging it.",
debounce `level_flags` bit 0x1000000). If every spell is simply full, the mana is dropped silently.

Negative `incoming` (a debt: a cast cost on the AI path, the shaman death loss):
```text
debt = -incoming
training buildings that are training give back first: each (debt * 128 >> 8) / n_training, capped at its store
    loop: n = learned, kind-allowed spells with poured > 0          # blocked and full ones are NOT excluded
    if n == 0 or n >= debt: drop the rest of the debt
    share = debt / n
    for spell with poured > 0: poured -= share; debt -= share
        if poured < 0: debt += -poured; poured = 0; repeat the loop
incoming = 0
```
A debt never takes back a charge, only poured mana.

Cast cost:
```text
human cast: LMB release in spell-aim mode -> ui_cmd 0x6A (Ctrl: 0x6B)
    cast_mode = the cast-mode check(tribe, spell); if cast_mode != 3: message 587 ("not enough Mana"), stop
    queue tribe_cmd 0x51
tribe_cmd 0x4F/0x50/0x51:
    if cmd == 0x51 and human tribe and charges == 0: abort
    cost = 0 if cmd == 0x51 else spell.cost
    create the spell unit; its init does add_mana(tribe, -cost) unless free-spells (+0x93D bit 0x8)
    if cmd == 0x51 and charges > 0: charges -= 1; gifted -= 1 if gifted > 0
AI cast: cost 0 and charges -= 1 when cast_mode == 3, otherwise cost = spell.cost
cast_mode: 0 = not learned, no charge; 1 = learned, no charge; 3 = has a charge or free-spells
the check (0x4C28A0), on a non-free tribe: spell flag +0x1A bit 0 clear -> 0 whatever the mode;
    mode 3 -> 3; mode 1 -> 1 only if cost <= bank, else 0
```
The flag (spell table `0x5A80D0`, stride 0x3E, byte +0x1A, fixed in the exe: no constant or file writes it), read
2026-12-23: bit 0 is set for every spell 2-21 (Blast through Teleport, the hidden Armageddon, Bloodlust and
Teleport included) and clear only for Burn (spell 1, byte 0xBE; the others 0xBF, 0x7F or 0x1F). So any learned
spell but Burn can be paid from a computer's bank when it has no charge, and Burn cannot be cast through this check
at all, not even with a charge (only the free-spells cheat gets past it, being tested first).
So a human cast always pays exactly one charge and no mana; `incoming -= cost` exists but a human cast pushes 0.

### Charges
- On a reset (two callers, see Reference), each available spell's `poured` is cleared and its charge count
  set to `SP_1_OFF_MAX` (the second count with level flag 0x20).
- A tribe of controller type 1 gets `bank = MAX_MANA` instead (probably a "full mana" mode, unverified).

### Spending and other sources
- Casting: a human cast costs one charge and no mana; only the AI's mana-paid cast puts `-cost` into `incoming`
  (see "Mana distribution and cast cost"). The free-spells flag (`tribe+0x93D` bit 0x8, set by tribe_cmd 0x41, a
  cheat) skips the cost and makes every spell castable. Costs are `SPELL_<X>` (spells.md "Original balance").
- A tribe command adds a signed amount, and a PopScript opcode adds a script expression (ai-scripts.md).
- Training buildings hold the mana they collect (+0x98, see "Training buildings"); 0x41AE60 sums it over the
  tribe's training buildings (used by the shaman death loss), and a controller type 1 tribe gets it back when a
  training ends.
- The bank (+0x94D) is written in the distribution only on the controller type 1 path; other tribes'
  surplus is lost (see "Mana distribution and cast cost").

### Shaman death
- `base = bank`; for a human tribe (controller type 2), `base = poured_total + stored building mana`. The loss
  goes through `add_mana(-loss)`, so it is drained by the negative-`incoming` path above.
- The tribe loses `base * SHAMEN_DEAD_MANA_%_LOST`.
- If `SHAMEN_DEAD_MANA_%_GAIN` is non-zero and the shaman's last attacker is another tribe, that tribe gets
  `base * %_GAIN` through `give_mana_delayed`, so after a 1000-turn delay.
- File: 25 % and 25 %. Exe: 25 % and 0 %.

### Start
- `bank = START_MANA` (file 30 000, exe 42 000).
- Starting charges [exe]: the level load copies the level's per-tribe spell record into the live one and then
  zeroes the player's (tribe 0's) per-spell charge bytes (`0x485EE7`, inside `level_copy_1`); the other tribes keep
  their own CPATR file's bytes, 0 too (next bullet). So the player starts every spell at 0 charges, learned or not,
  and the first charges come from `START_MANA` poured as income ("Mana distribution and cast cost"): `charges =
  poured / cost`, capped at the max. With the shipped `constant.dat` (30 000, Blast 10 000, max 4) a Blast charged
  alone starts with 3 charges, not 4; spells charging together split it. The charge reset (`0x41AEB0`, "Charges")
  that sets every learned spell to its max is not on this path. Measured on level 1 (pop3-rev
  `mesurements/level1_start_charges.log`): Blast 0 charges at turn 0, 3 at turn 1 with the 30 000 poured, and the
  fourth only from income, at turn 428.
- **Where each tribe's starting spell record comes from** (traced 2026-12-23). The live record is 56 bytes per
  tribe (`0x96070A` + 0x38 × tribe, same layout as the level header's first 56 bytes, level-format.md `.hdr`):
  +0 learned-spells mask, +4 buildings mask, +0x14 one byte per spell id (low nibble = its charges, read `& 0xF`
  by the cast-mode check), +0x34 vehicles mask. Filled at level load by one of three paths:
  ```text
  single player (load_level_hdr 0x485660, then level_copy_1 0x485E60 or level_copy_4 0x486160):
      levels\LEVL2nnn.HDR -> 0x89B741
      for each opponent i in 1..tribes-1: levels\CPATRnnn.DAT (nnn = header script byte 89 + i - 1, 144 bytes)
          -> 0x89B9A9 + 0x90 (i-1), its 48 attribute bytes zeroed (rev/ai.md)
      tribe 0: the campaign record (0x89A3A9) with its charge bytes zeroed, or the header's first 56 bytes
          (direct level loads copy the header over it after level_copy_1); charges 0 either way in the
          shipped levels
      tribe i >= 1: bytes 80..135 of its own CPATR file (its learned spells, buildings, charges, vehicles)
  multiplayer (process_tribe_cmd, Ghidra `caseD_1b` of `switchD_0043e922`, 0x43ED56:
      load_level_hdr_2 0x4854C0 then 0x486240):
      every tribe's record cleared, then its spell and building masks set from the game's setup (0x89BC2A/2E,
      the block that also holds the lobby's lives option; inferred multiplayer); no charge byte is copied
  ```
  So in single player a computer tribe starts with the charges of its CPATR file's bytes 100..131 (byte 100 +
  spell id), which are 0 in all 58 shipped files: **every tribe starts at 0 charges**, the computer's like the
  player's. A computer's `START_MANA` charges nothing: after its training units' share the distribution goes
  straight to the bank for controller type 1 (`0x41A80B`), as with any income (corrected 2026-12-29). Its learned spells are the CPATR file's mask (bytes 80..83), not the level
  header's. In multiplayer every tribe, human or computer, starts at 0 charges with the setup's masks; tribe 0 is
  not singled out.
- `CONVERT_MANA` (exe 6000) and `SOUL_GRAB` (exe 30 000) exist, but no reader is found yet.

### The mana bar (HUD)
The spell tab's one HUD mana bar (`draw_mana_bar` 0x49E8B0), between the population strip and the spell list,
always for the local player's own tribe. It is not `bank` against `MAX_MANA`: it shows how well last turn's
income kept pace with an "advisor" estimate of what the currently-charging spell needs.
```text
advisor_eta = tribe.advisor_eta                   # +0x961; kept from an earlier turn when nothing is picked
if advisor_eta <= 0:
    value, scale = 256, 256                       # => always full
else:
    scale = advisor_eta * 456 / 256                # advisor_eta x ~1.78
    value = min(last_income, scale)
fraction = value / scale
```
- `advisor_eta` (inside the distribution turn) is recomputed on each turn with `incoming > 0`, not for a
  controller-type-1 tribe:
  ```text
  (n, best) = spell picker(tribe) # best = the costliest spell still charging; ties keep the lowest id
  periods = turns_per_sec * best.OPT_S / (MANA_UPDATE_FREQ + 1) # exe default 3, so /4
  eta = best.cost * n / periods + T  # T = (incoming * 128 >> 8) / n_training if a training building trains, else 0
  ```
  `turns_per_sec` is a global byte (game speed: `1000 / it` is the main-loop step, the script timer
  multiplies seconds by it); it copies the option byte, except one site that forces 14. When
  `n == 0`, no spell is picked or `OPT_S == 0`, `advisor_eta` is **not rewritten** and keeps its old value (the
  earlier "0 when nothing is picked" was wrong). It is the only reader of `SPELL_<X>_OPT_S`.
- So with `advisor_eta <= 0` the bar is full by construction. With a spell charging, a full bar means last turn's
  income kept pace with the estimate; a short bar means it fell behind.
- Message 605 ("Your Spell Charge Rate is too low, Shaman..."): local tribe, not in the tutorial,
  `(eta * 38) >> 8 >= last_income`, turn `>= 1440`; once (debounce bit 0x800000).
- Colours (corrected, `0x49E8B0`): no tribe colour. A black background, then 1 px vertical lines every 2 px,
  filled or empty by the fill point, in fixed level-palette indices from the table at 0x5CD2A8 (0x82 / 0xAF on
  the first 200/256 of the width, 0xE7 / 0xE1 beyond); exact rule in rev/ui.md "Side panel: layout, spell tiles,
  followers row, tooltips" ("Box and bar fills").
- Flash: when the "mana wasted" flag is set and the blink byte is 0, the whole bar is drawn in one colour
  instead of the fill: every line in the UI colour entry nearest (255, 0, 0) (rev/menus.md "Encyclopaedia"), not a
  tribe colour. The flag is set by the "nowhere to go" case of the distribution (see
  "Mana distribution and cast cost") and cleared at the start of every distribution call for the local tribe, so
  it shows for about one turn per wasted-income turn (inferred). Seven blink bytes are written
  every frame as `(frame_counter / k) & 1` for k = 1..7: the mana bar's is `(counter / 6) & 1`, the
  training bar's `(counter / 4) & 1`. Suppressed in the "landscape shaping" mode.
- The same "nowhere to go" case fires message 1187 once (wasting mana, blocked spells); text in the section
  above.

## Wood rules [exe]
Wood is an amount, in units of 100 per load (one of our pieces). Four kinds of units hold it:

| Holder | Field | Cap |
|---|---|---|
| person | `carried` | `WOOD_<PERSON>` |
| tree (scenery) | `left` | `TREE<N>_WOOD_VALUE` |
| shape (building plan) | `received` | the planned building's `WOOD_<BUILDING>` |
| building | `stored` | a per-type cap, only for building types with a flag set (others take none) |

### Transfer
`transfer_wood(src, dst, max)` moves `min(src wood, max, dst cap - dst wood)` in one step. A tree source goes
through a separate routine that removes its wood, with the cutter's tribe.

### Chopping (a person's gather-wood state)
```text
on arrival:   play the chop animation; timer = CHOP_TIME (20 at a tree, 3 at a wood pile)
every call:   if not within 0x70 world units of the tree on both axes: walk to it again
              else timer -= 1; if timer == 0 and carried < WOOD_<PERSON>:
                  transfer_wood(tree, person, WOOD_<PERSON>)
```
- A full load moves at once, at the end of the countdown. Wood does not trickle in during it.
- Measured live on 5 braves: the timer reads 19, 18, ..., 1 on consecutive turns (it is set to 20 and decremented
  in the same turn), and `carried` jumps from 0 to 100 on the next turn. That is 20 turns per load with no
  every-8th-turn gate.
- A person already full skips the transfer.
- `CHOP_TIME` is exe-only (not in the constant table): 20 for all six person types that can carry wood, 3 from a
  wood pile (scenery type 0x0B), so picking up is about 7× faster than cutting.
- Only braves carry wood with the file's values (`WOOD_<SPECIALIST>` is 0).

### Regrowth
A tree regains `TREE<N>_WOOD_GROW` every 16 turns, up to `TREE<N>_WOOD_VALUE`. `TREE<N>_DORMANT_TIME` is read
next to them; what it does is open.

### Tree size on screen [exe]
A tree (scenery 1-6) is drawn at a per-instance scale that follows its wood, recomputed on every wood change
(0x4A79F0, the same call that adds or removes the wood), and used instead of the model's own scale
("Model size: the per-object scale"):
```text
scale = s / 6 + (s - s / 6) * wood / TREE<N>_WOOD_VALUE      # s = the model's scale, 160 for every bank-2 tree
```
- Below 100 wood the tree is removed (replaced first by a dormant tree, scenery 0x11, when its type has one), so
  the visible range is 100 to `TREE<N>_WOOD_VALUE`. With the file's 400: 37.5 % at 100 wood, 58 % at 200, 79 % at
  300, full at 400. It is continuous: a burning tree (-4 wood a turn) shrinks every turn.
- A placed tree starts full: creation adds `TREE<N>_WOOD_VALUE` to its empty stock. The level record has no size.
- Plants (7, 8) get a wood stock of 100 the same way, but they are sprites (below), drawn at the sprite's size.

### Values

| Value | Exe | File |
|---|---|---|
| `CHOP_TIME` (tree / wood pile) | 20 / 3 | - |
| `WOOD_BRAVE` (one load) | 100 | 100 |
| `WOOD_WARR`, `_PREACH`, `_SPY`, `_SWARR`, `_SHAMAN` | 100 | 0 |
| `WOOD_HUT_1` | | 300 |
| `TREE1..6_WOOD_VALUE` (full tree) | 200 | 400 |
| `TREE1..6_WOOD_GROW` (per 16 turns) | 6 | 2 |
| `TREE1..6_DORMANT_TIME` | 855 968 .. 1 183 648 | - |

Example with the file's values, at 12 turns per second:
- one load is 20 turns of chopping, 1.67 s (measured); a wood pickup is 3 turns, 0.25 s;
- a full tree is 4 loads, 80 turns (6.7 s) of chopping plus the walks; a small hut is 3 loads;
- an emptied tree regrows one load in 800 turns (67 s), and is full again after 3200 turns (4 min 27 s).
