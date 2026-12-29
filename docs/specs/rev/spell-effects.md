# Spell effects

Part of the original engine analysis ([index](README.md)).

### Per spell
| # | Spell (file cost, range, charges) | Mechanism |
|---|---|---|
| 1 | Burn (exe 12 000; not castable) | Standard shot, burn cell, smoke, explosion. No damage to people. |
| 2 | Blast (10 000, 3072, 4) | Fireball shot, then simple blast, burn cell, smoke, explosion. No thrown state: people are pushed (see "Blast push and flight"), and only a hard landing hurts them. |
| 3 | Lightning (80 000, 6144, 4) | Kills up to `LIGHTNING_NUM_KILLS` + 1 (file 7) people in the cell of the target point (stored in the shot, not where the drawn bolt falls), any tribe except the caster's shaman, angels of death and shielded units: own followers and enemy shamans die too (0x511F70, walking the cell's unit list). Not outright: life 0 and person state 44 (carbonized for a turn, thrown by the companion blast), death on its 18th turn whatever happens ("Lightning, from cast to corpse", measured). People inside a building are not in that list (leaving a hut puts a person back into it, 0x4D80E0 → `insert_unit_into_land_tile`), so they are not killed (inferred): the building catches fire and throws them out, panicking, 8 turns later. Plus the lightning component. |
| 4 | Whirlwind (90 000, 4096, 3) | 200 + 24 turns (18.7 s), 120 units per turn: homes on the target with ±40° noise for 100 turns, drifts away from the caster's cast position for 100, then lets go of the ground and shrinks upward for 24. Each active turn acts on every unit of the cell under its bottom segment: people (any tribe, not angels or shielded) spiral up around it for 11-18 turns to the funnel's top (1440), then are thrown (push 192, up 230; the landing costs 700); wood piles and branches torn off trees (50 %, while the tree has 100 wood) are carried the same way; a building loses 100 wood with 25 % chance (dropping a wood pile, debris on a stage loss; library and prison immune); trees lose 100 wood (50 %); plants are deleted; vehicles get a simple blast. Drawn as 16 tinted, jittering sprite segments (hfx 1136-1151, widest at the top) and a trail of 8-turn dust puffs: "Whirlwind mechanics" below. |
| 5 | Insect plague (40 000, 6144, 4) | 60 insects for 200 turns (16.7 s), at most 6 cells from the target. Every 8 turns, enemies in its 3 × 3 cells take `SWARM_PERSON_DAMAGE` (100) and panic; shamans and angels immune; ghosts destroyed. Up to 3 times it raids an enemy building: occupants thrown out, damaged and panicked. |
| 6 | Invisibility (50 000, 4096, 4) | The `INVIS_NUM_PEOPLE` (file 6) nearest own followers (not the shaman), for `INVISIBLE_COUNT_X8` × 8 turns (120 s). Enemy auto-targeting skips them; some actions end it early. |
| 7 | Hypnotism (85 000, 4096, 3) | The `HYPNO_NUM_PEOPLE` (file 6) nearest persons of other tribes (not wildmen, shamans, angels) are recreated in the caster's tribe for `HYPNO_COUNT_X8` × 8 turns (file 440, 36.7 s), then return. If their tribe is gone, they stay. Ghosts are destroyed. Exe code found and traced this session (previously derived from file/constant analysis only): `process_hypnotism` (0x50EA60) fires the scan 5 ticks after cast via the shared nearest-N selector (0x515E30) with predicate 0x50EAB0 (the exclusion list) and action 0x50EB00 (the actual kill-and-recreate-under-new-tribe primitive, preserving type/life/max-life/carried wood); the "then return"/"tribe is gone" half is 0x4D92B0 (a per-person-per-tick hook, countdown `+0xAC`, cancelled via a per-tribe wipeout table at 0x89DB11 keyed by the stored original tribe `+0xAD`). This is also, independently, the mechanism behind 7 live-captured GONE/NEW conversion pairs that an earlier session mistook for "Preacher conversion" - see that section's own resolved contradiction. |
| 8 | Firestorm (400 000, 4096, 2) | `FIRESTORM_DURATION` (file 220 turns, 18.3 s); one fireball every 4 turns (about 55) falling on a random point of a 6 × 6-cell square around the target. Each, on a land cell: a 5-cell simple blast that panics plus a ground-fire scenery object (same as Lightning's); on water: an unnamed splash effect instead, no fire; either way, a building there is set alight (0x408CB0, same as Lightning). No terrain height or blend change ("Fireball impact"). |
| 9 | Ghost army (18 000, 4096, 4) | Copies the best own unit type near the target (shaman > firewarrior > preacher > spy > warrior > brave, ties/nothing found default to brave): 6 brave ghosts, 3 specialists or 1 shaman, scattered up to ±2 cells from the target; at most 60 per tribe (overflow culls an existing ghost per type-bucket through the ordinary death pipeline, not a refusal). Confirmed no expiry exists in the spawn code itself, not just absent by search - genuinely permanent until killed. They attack only enemy ghosts and shamans, their shots do nothing; melee untested. Blast and insects destroy them outright (the engine-wide "ghosts are destroyed, not damaged" rule), and dying this way skips the normal spirit-rise for a short flash+sound instead. Not counted toward headcount/population/mana-income tallies; a ghost shaman is never cached as "the tribe's shaman", so Lightning/lava's own spare-the-caster's-shaman exemption very likely does not extend to it. Full trace, including how the cast resolves tick by tick: "Ghost Army mechanics" below. |
| 10 | Erosion (210 000, 4096, 2) | 63 hydraulic-erosion passes, one per turn (5.25 s), on an 8 × 8-cell window jittered around the target: ground washed downhill. No direct effect on units. |
| 11 | Swamp (100 000, 4096, 3) | No terrain change. Lasts 32 000 turns (44 min). Every 4 turns it kills outright every person on its 3 × 3 cells, any tribe, until `SWAMP_NUM_PEOPLE` (exe 10) are dead. At most 30 per tribe (the oldest goes). Removed when 5 or more of its 3 × 3 cells are bad: open sea (coast shape 1; shores count as good) or lava-heated (blend >= 0x80); checked with the kill sweep, every 4 turns. No slope test. Kills through Magical Shield. |
| 12 | Land bridge (70 000, 5120, 4) | From the caster to the target, 4 cells wide (−1, 0, +1, +2 across the line), heights on a straight slope between both ends (at least 90): each turn `h += clamp(T − h, ±LAND_BRIDGE_MAX_CHANGE) / (64 − turn)` (`LAND_BRIDGE_MAX_CHANGE` 256, 64 being `LAND_BRIDGE_DURATION`), so every cell reaches its height after 62 turns (5.2 s) when the gap is small: the cap makes large gaps fall short (gap 256: 251 reached, 500: 488, 800: 759, 1000: 900); sea cells raised too; a smoke puff on every bridge cell every turn. Buildings left on ground uneven by more than 200 collapse ("Terrain changes: what reacts"). |
| 13 | Angel of death (510 000, 3072, 1) | A falling meteor, then an angel (person type 8, `LIFE_AOD` 10 000, confirmed in the exe's own per-type table) appears already flying and hunts the nearest enemy on the whole map, shamans included; grabs one victim at a time, carries it a fixed 28 turns (2.3 s), then releases it to die through the ordinary death pipeline - the angel has no dedicated kill move of its own. Two angels fight each other by health instead of grabbing. Never lands (code-level: altitude is clamped above terrain every tick), is immune to a firewarrior's bolt beyond ~10% damage and to Whirlwind's lift (both re-confirmed in code); `AOD_KILL_COUNT`/`AOD_DURATION` are documented constants but their enforcement was not located in the angel's own hunting AI this session. Fully traced this session (spawn sequence, grab/carry/release, area panic, vs-angel combat, flight physics) beyond a prior session's opening-scan-only pass - see "Angel of Death mechanics" below for the complete breakdown, including what is still open (building-type exclusions, vehicle-passenger grabbing, the literal kill-count/duration check, and several outer sub-states of its hunting AI). |
| 14 | Earthquake (175 000, 4096, 2) | 120 turns (10 s) of shake. At turns 24, 56 and 88 each building in 16 × 16 cells has a 20/128 chance to be shaken (occupants out, partial explosion). At turn 60, a half-disc of radius 8 cells sinks by up to 600 (`600 × (4096 − d) / 4096`), with a lava fissure of short-lived lava squares and possibly two lava flows. |
| 15 | Flatten (125 000, 4096, 3) | 15 turns (1.25 s): a 45-cell disc (about 3.5 cells radius) converges to the ground height of the target point, `h += (T − h) / turns_left`, levelling from the middle outwards; see "Flatten (effect state 31)". |
| 16 | Volcano (800 000, 3072, 1) | 160 turns (13.3 s): 80 turns of rumbling, then a cone rises over 59 turns (rim 1024 at 2.5 cells, slopes to 5 cells, a plug in the crater). At turn 110 every building in 6 × 6 cells is destroyed and every person there (but the caster's shaman) set on fire; lava flow, 16 s growth + 1.3 s fade ("Volcano lava flow"); a random number of fireballs (about 31 small and 9 big on average) thrown ballistically 3-10 cells out, landing in simple blasts ("Volcano fireballs") and 26 decorative rocks ("Volcano rocks"). |
| 17 | Convert wild (10 000, 8192, 4) | Every 8 turns the nearest wildman on an all-land cell in the 5 × 5 cells around the cast cell (7 × 7 for a computer caster) becomes a brave of the caster (if the tribe is under 200); wildmen on coast cells there step inland instead. Life 18 turns (22 computer), reset to 18 by each conversion. A scatter of gold sparkles on a 2.5-cell-radius circle, 4 a turn, 4-7 turns each. See "Convert wild". |
| 18 | Armageddon (hidden) | Clears the map, turns every building into one person, gathers every tribe on an arena around the target and makes them fight; the weakest shaman is struck by blast or lightning at intervals; anyone more than 9 cells away dies. |
| 19 | Shield (60 000, 4096, 4) | The `SHIELD_NUM_PEOPLE` (file 6) nearest own followers (not shaman, wildmen, angels, ghosts) for 120 s; not one that is shielded already, nor a hypnotised one. What it stops, spell by spell: "What Magical Shield stops". |
| 20 | Bloodlust (hidden) | 6 nearest own followers for `BLOODLUST_COUNT_X8` × 8 turns (file 120 s): melee and firewarrior damage × `BLOODLUST_DAMAGE_X` (3), damage taken >> `BLOODLUST_HEALTH_X` (3, i.e. / 8), firewarrior reload >> `BLOODLUST_SW_BLAST_X`. |
| 21 | Teleport (hidden, 65 536) | Moves the caster's own shaman to the target 8-12 turns after arrival (out of any vehicle or building; boards a friendly or empty vehicle there). |

Friendly fire: lightning, whirlwind, swamp, volcano and lava hurt the caster's own people; blast, firestorm and
insects do not damage allies. Lightning and swamp kill regardless of health.

### What Magical Shield stops [exe, measured]
Traced 2026-12-29 by listing every read of the shield bit (+0x14 bit 0x8000) in the exe. Hypnotism, Whirlwind and
the deflection were then measured live the same day (below); the other rows are static.
Besides drawing, the timer, Armageddon and the computer's own choice of whom to shield, the bit is read in six places:
the arriving shot (0x4C1D10), the simple blast (0x50B340 and 0x50B740), Lightning's strike (0x511F70), the whirlwind's
lift (0x50F490), the person damage function (0x4DA080, unless its caller asks to ignore the shield) and the shield's own
choice of people (0x5156B0). Whatever goes through none of them treats a shielded person like any other.

| Source | Life | Push or lift | Panic | Fire, conversion |
|---|---|---|---|---|
| Blast | kept | not pushed | no | - |
| Lightning | kept, not struck | not thrown by its blast | no | - |
| Insect plague | kept | - | **yes**, also when it raids a building | - |
| Whirlwind | kept | not lifted, wherever the funnel comes from | no | - |
| Firestorm | kept | not pushed | no | its fires light no person, shielded or not |
| Hypnotism | - | - | - | **converted** (below) |
| Earthquake | falls hurt | falls with the ground | no | **set on fire** by its lava |
| Volcano | falls hurt; its fireballs do nothing | falls with the ground | no | **set on fire** by the crater and the lava |
| Swamp | **killed** | - | - | - |
| Erosion, Flatten, Land bridge | falls hurt | falls with the ground | no | - |
| Angel of death | **killed** | **grabbed** | not traced | - |
| Preacher | - | - | - | **converted** as anyone |
| Firewarrior's bolt | kept, the cell's 100 and the target's share | **thrown** as anyone (warriors and preachers hop) | no | - |
| Blow in a fight | **hurt** | thrown | - | - |
| Explosion of a building or vehicle (a simple blast) | kept | not pushed | no | - |

- "Falls hurt": a hard landing's 700 is asked for with the shield ignored. So a shielded person thrown by a bolt loses
  no life to the bolt and may lose some to the landing.
- Burning takes life directly, not through the damage function: once alight, a shielded person burns as anyone.
- **Aimed at or passing by.** The table is for a person reached by the effect. Before that, a shot whose target cell holds
  a shielded person of **another tribe** than the shot's is deflected (rev/spells.md "From cast to effect"): burn, blast,
  lightning, whirlwind and insect plague only, by a flag of the spell's record. The caster's own shielded people deflect
  nothing, but the effect then spares them by the table. Only the target cell is looked at, when the shot arrives: a
  shielded person one cell away deflects nothing. Hypnotism, Firestorm and all the others are never deflected.
- **Hypnotism** picks among people of other tribes with no look at the shield (0x50EAB0: wildmen, shamans, angels and one
  other flag are refused). The person is made anew in the caster's tribe with its type, life, full life and wood, so
  the shield is not carried over, nor given back when the person returns.
- **Shielding again**: a person already shielded is refused by the choice (0x5156B0), so a second cast goes to others
  and never renews a running shield.
- **Measured** on level 25 (`pop3-rev/docs/cheat.md` "Magical Shield, live"), braves and warriors standing in one cell, some
  shielded and some not: Hypnotism took all six, 4 shielded and 2 not, 5 turns after it landed, and none kept the shield;
  a Whirlwind on the cell lifted the 3 unshielded on its first turn and never the 3 shielded, both for the caster's own people and
  for an enemy tribe's. The shield lasts 180 steps of 8 turns (120 s).
- So the player's memory is right on Blast, Lightning, the insects' stings and lava, and wrong on Hypnotism (remembered
  as stopped) and Whirlwind (remembered as not stopped). A Whirlwind aimed AT a shielded enemy is deflected and comes down
  8 cells away, still in play.

### Convert wild [exe, measured]
One effect (7/0x49, effect state 60, `pop3-rev/docs/effect_states.csv`) at the target point, with its own life
counter `+0x6C`. It never moves; conversions and sparkles are both centred on the cast cell, not the exact point.

```text
init (0x5122E0):  life = 22 if the caster's tribe is computer-controlled (tribe+0xC1F == 1), else 18
                  sound 0xB4 ("Conv_bg") once
every turn (0x512350):
  if life > 0: life -= 1
  if tribe population (tribe+0x91D) < 200 and (effect's own turn counter & 7) == 0:     # every 8 turns
      r = 3 if computer-controlled else 2
      scan the (2r+1) x (2r+1) whole cells around the cast cell (5 x 5 human, 7 x 7 computer):
        every wildman (person type 1) there:
          its cell is not all land (coast shape != 0, i.e. shore or sea):
              not a candidate; forced into person state 8 sub-state 3 ("step inland and wait", below)
          else: candidate, keep the nearest to the effect (0x450450)
      nearest candidate found:
          tribe in "give up and sulk" (tribe+0x941 bit 0x40): life = 0           # ends, no conversion
          else: life = 18; replace the wildman by a brave of the caster's tribe (0x4D7FD0)
  if life > 0:
      4 sparkles (7/0x3C), each at a random angle (rand & 2047), 1280 from the centre of the cast cell,
      snapped to the ground there then lowered by 24, life 4 + (rand & 3) = 4..7 turns
  else: delete the effect
```

- Duration: 18 turns (1.5 s) for a human caster, 22 (1.8 s) for a computer one, but every conversion resets it to
  18, so it lasts as long as there is a wildman to convert every 8 turns, then 18 turns more. With nobody in reach
  it gets 2 or 3 tries. The population cap only skips the try (life still runs down).
- Reach: a square, not a circle: 2 whole cells around the cast cell for a human (edges 2.5 cells out on each
  axis, about 3.5 cells at the corners), 3 for the computer. Measured: conversions at (−2.91, +0.11),
  (+2.78, +2.02) and (+2.93, −2.20) cells from a computer's cast.
- The new brave is a new unit (new id) in person state 10 for one turn, then idle (state 19), with the conversion
  flash and chime of 0x4D7FD0 (as in "Levelling"). The wildman's current activity does not matter: one eating at
  a tree (person state 15) was converted.
- Wildmen are not attracted: none walks towards the spell (measured). The only movement it causes is on wildmen
  standing on a coast or sea cell inside the square: they are not converted that try but put into person state 8
  sub-state 3 (0x4D6523): for 64 turns, every 4 turns, while their cell is not all land they turn to the cell's
  coast direction + 180° (0x465580, the shape's direction byte + 4, of 8) and walk; once on land they stop and
  play the idle animation, their tree/shore wander timers held at 16, so they stand still to be converted on a
  later try. Measured: a wildman found in 8/3 was converted 7 turns later on the same spot.

Look: the "ring" is a scatter of short-lived sparkles on one circle of radius 1280 (2.5 cells, diameter 5 cells)
around the cast cell's centre, 4 new ones a turn at random angles, about 22 alive at once (measured 21-24). They
are the same 7/0x3C gold four-point twinkle as the levelling's (hfx 1288-1303, camera-facing billboard,
animation 0x508, one frame per drawn frame, see "Levelling"), but standalone: they do not move, orbit or drop
small sparkles; each twinkles in place for 4-7 turns and vanishes. They follow the ground (24 below the terrain
at their own point; −24 over the sea). For a human caster the circle is the one inscribed in the 5 × 5 cell
square that is actually scanned; the computer's 7 × 7 square reaches beyond it.

Measured on level 17 (three AI casts, `pop3-rev/mesurements/convert_level17.log`, `scripts/watch_convert.py`):
life 22 at birth, conversions on turns where the effect's counter is a multiple of 8 (life back to 18 each time),
deletion exactly 18 turns after the last one; every sparkle born 1279-1281 from the cell centre, living 4-7 turns.

### Whirlwind mechanics [exe, measured]
Re-traced in full: the whirlwind effect (class 7 type 0x14, effect state 21, `process_whirlwind`), its funnel
segments (7/0x29), dust (7/0x2B), torn-off branch (7/0x39), the shared carry step, the person's lift state (person
state 24) and the segments' renderer (a scaled-sprite primitive of `draw_polygons`); addresses and field offsets in
`pop3-rev/docs/functions.tsv` and `effect_states.csv` / `person_states.tsv`. Corrects the previous draft on four
points: the whole cell is scanned, not one occupant; the scanned cell is the one under the funnel's bottom segment,
not under its centre; scenery types 7-8 are plants, not wood piles; wood piles (scenery 0xB) are lifted and
carried, not ignored.

Measured live (2026-11-18, `D3DPOPTB.EXE` in the Docker rig, save "25bis", four casts, one moved onto the sea by
memory; `pop3-rev/scripts/watch_whirlwind.py`, write-up in `pop3-rev/docs/cheat.md` "Whirlwind, live"): every
timing, height, width, frame offset, the steering intervals, the colour lag and the spiral below matched.

The tornado unit itself is invisible (its init sets no drawable): what is seen is a chain of 16 segment units it
owns and moves, plus a dust puff it drops every turn.

```text
spawn (spell arrival, at the target T; the spell unit also copies the caster's position C into it):
    state 21, sub-state 0 (active)
    active = 200
    wander = 100                   # turns spent homing on T
    steer  = rand & 7              # re-aim countdown
    heading = rand & 0x7FF         # 2048 per turn
    speed  = 120                   # world units per turn, constant for the whole life
    home   = T
    16 segments, i = 0 (top) .. 15 (bottom), a linked list from the top one:
        p = T + (0, 0, 1440); for each i: p.x += J(); p.z += J(); p.h -= 90; segment i at p
        width scale  = 512 / (i + 1)             # /256: 512, 256, 170, 128, ... 32: top widest
        sprite       = 1136 + ((frame_counter - i) & 15)   # hfx0-0.dat 1136-1151, staggered by 1 per segment
        colour class = 5 if the target cell is sea, else the segment default 4
    J() = (rand & 0x27) - 20     # one of -20..-13 or 12..19: never 0, mean -0.5

every turn:
    active -= 1; if wander > 0: wander -= 1
    if active == 0 and sub-state != 0: end (below)
    if sub-state == 0: (re)start the wind loop sound 0xA3
    else if active < 12: stop sound 0xA3
    move: pos += 120 along heading (no terrain or water test: it crosses sea); pos.h = ground height under it
    p = pos + (0, 0, 1440) if sub-state == 0 else pos + (0, 0, (active - 8) × 90)   # replaces the 1440
    for each segment, top to bottom:
        p.x += J(); p.z += J(); p.h -= 90; put the segment at p
        segment.colour = colour of the segment below it (one-turn lag per segment)
    bottom segment's colour from the cell under p (the last p):
        sea → 5; else by the cell's blend byte: > 0xD4 → -1, > 0xC8 → 3, > 0x7F → -2, else 4
    if sub-state == 0: act on every unit of the cell under p (below)
    if sub-state != 0: delete the top segment (one per turn)
    spawn a dust puff (7/0x2B) at p, tribe = the tornado's
    steer -= 1; if steer <= 0:
        if wander > 0: steer = rand & 7;  heading = angle(pos → home)   + rand % 455 - 227   # ±40°
        else:          steer = rand & 31; heading = angle(C → pos)      + rand % 853 - 426   # away from C, ±75°
    if active == 0: active = 24; sub-state += 1   # first time: start dissipating; second time: end
```
Times: 200 active turns (16.7 s), of which the first 100 home on the target and the last 100 drift away from the
caster; then 24 dissipating turns (2 s); 224 turns (18.7 s) in all. At 120 units per turn the funnel covers 0.23
cell per turn; homing with ±40° of noise re-aimed every 1-7 turns, it circles around the target cell rather than
stopping on it (measured: it stayed within about one cell of its target for the 100 turns, then left in a nearly
straight line, 2 cells per 16 turns).

**Dissipation, as drawn** (corrected 2026-12-23: an earlier reading added the lift to the 1440 and had the funnel
float 1350 up): while dissipating, the chain's starting height `(active − 8) × 90` replaces the active phase's 1440
instead of adding to it. On the first dissipating turn (`active` 23) it is 1350, with 16 segments still in the
chain, so the top segment is at 1260 and the bottom one at −90; then the top segment is deleted (after the chain is
placed) and the start drops by 90 a turn. The two cancel at the bottom: the lowest segment stays at −90, one
segment step under the ground, for the whole phase, while the column shortens from the top, so the funnel stays on
the ground and shrinks downward into it over 16 turns (1.3 s); the last 7 turns have no segment left, only the
dust (still spawned at the tornado's position) and the dying wind sound. No victim is taken during dissipation,
and a person already lifted is thrown at once (its holder's sub-state is no longer 0).

**The wobble**: each turn every segment is re-placed from the one above it with a fresh random step of 12-20 units
per axis, so the column is a random walk recomputed from scratch every turn: the bottom is typically about 65 units
(1/8 cell) off the tornado's centre, at most 320, and the whole funnel jitters every turn instead of swaying
smoothly. The heights are fixed: segment i is drawn 1350 − 90 i above the ground (top 1350, bottom 0) while active.

**Colour, progressive**: only the bottom segment samples the ground; each other segment takes the colour the one
below it had, so a new colour climbs the funnel one segment per turn (16 turns, 1.3 s, bottom to top) and climbs
back the same way when the tornado leaves the sea (measured: 8 turns after reaching the sea the bottom 8 segments
were class 5, the top 8 still 4; all 16 after 16 turns). Dust puffs take their colour from their own cell at spawn,
with a quirk: over land the 0xD4 and 0xC8 thresholds are written and then overwritten, so dust is only ever -2
(blend > 0x7F) or 4 over land, 5 over sea (and over sea each puff plays the water splash sound 0x2C).

#### What is drawn
| Piece | Unit | Sprites (`hfx0-0.dat`) | Draw class | Life | How |
|---|---|---|---|---|---|
| funnel segment ×16 | 7/0x29, effect state 11 (passive: the tornado moves it) | 1136-1151, one fixed frame per segment | 0x22: renderer kind 0x11 | the tornado's | camera-facing sprite, bottom-centred, scaled by its width scale/256 in width and 1× in height, alpha-blended and tinted by its colour class |
| dust puff (the same unit Firestorm drops on water, "Fireball impact") | 7/0x2B, effect state 40 | 1152-1159 (class byte 1: 8 frames) | 0x20: renderer kind 1 (billboard) | 8 turns, does not move | on the ground (height snapped), one per turn, so a trail of ~8 puffs behind the funnel |
| torn-off branch | 7/0x39, effect state 44 | 1584-1592 (9 frames) | 0x26: renderer kind 1 | until it lands | carried, then thrown like a person (below) |
| lifted person | the person, state 24 | its pose kind 12: anim 19 (followers), 31 (wildman), 61-64 (shaman) | the person's | 11-18 turns per catch | spiral (below), then the ordinary flung/tumbling flight |

Segment renderer (renderer kind 0x11 queues a scaled-sprite primitive): the segment's sprite (no animation: draw
class 0x22 has 0 frames), width = sprite width × width scale / 256, height = sprite height × height scale / 256,
drawn bottom-centred on the screen point of the segment. If the colour class is −15..15 the sprite is drawn
alpha-blended through colour table `c` of `data/alpha.dat` (64 KB, loaded as the base of a run of 4 KB tables, one
per class); in this Direct3D build a table is reduced to one vertex tint: the palette colour the table gives to row
0x2F (tint 2 at full strength) over palette colour 0x82, white for none. Read from the shipped files (every
`pal0-*.dat` gives the same answer): class −2 → palette 139 (#FF2500), −1 → 153 (#DB8707), 3, 4 and 5 → palette 130
(#FFFFFF, no tint); the live palette gives the same colours [measured]. So in this build the funnel keeps the
sprite's own gold (measured on screen: average funnel pixel RGB 210/160/65 over dark land (class 4) and 210/160/65
over sea (class 5): no visible change), and only ground whose blend byte is above 0x7F (classes −2 and −1, not
crossed in the measurement) tints it red-orange (#FF2500) or orange (#DB8707) - expected from the code, not seen.
Any "it changes colour over water" therefore belongs to the software renderer, where the table remaps every pixel
(not measured). Height scale: it reads 256 (1×) on every live segment [measured], although no writer was found
statically (the spawner writes only the width scale): segments are drawn at the sprite's own height, widths 2×, 1×,
0.67×, ... 0.125× from top to bottom.

**The sprites and their blending** [exe, measured]: all three pieces are alpha sprites of `hfx0-0.dat` (no mask, no
shadow: transparent runs of the RLE are simply not drawn, every drawn pixel is `tint << 4 | strength`, sprites.md
"Alpha"). Funnel frames 1136-1151: 80 × 50 each, a soft horizontal elliptical ring (a slice of swirling air), all
tint 2 at strengths 1-15 (thin, mostly faint: 18 % of the pixels at strength 1); the 16 frames are the ring at 16
phases, and a segment keeps the frame it was given at spawn for its whole life (measured: 58 of 61 segments never
changed), so the column does not spin: its life comes from the staggered phases and the per-turn jitter. Dust
1152-1159: 80 × 41, tint 2 at strengths 1-6, a puff that spreads and thins into specks over its 8 frames. Branch
1584-1592: 60 × 40, the darkening tints 8-15 (a dark twig silhouette tumbling over 9 frames). On screen (Direct3D)
tint 2 comes out gold, #E7B33F (`alpha.dat`, palette 155), not the cream of the level's `al0-X` tables: the funnel
and the dust are a translucent gold, opacity strength / 15, multiplied by the segment's colour-class tint (white
for 3/4/5; red-orange for −2, orange for −1). Expected on bright ground (from the code, not seen): gold × #DB8707 ≈
#C65F02, gold × #FF2500 ≈ #E71A00. Corrected 2026-12-08: the gold is the rig's fallback table; with the level's
`al0-X` (the normal case) the funnel and dust are cream, brown over land and cyan-grey over sea ("Alpha tables
and colour classes").

#### What it does to the cell under the bottom segment (active phase only)
Every unit linked in that cell's unit list, by class:
- **Person** (any tribe, own shaman included):
  - skipped: an angel of death (type 8), shielded, already lifted (state 24), or carrying an untraced flag (that
    one only gets marked: not traced what it is);
  - inside a building: pulled out first (the eviction combat uses);
  - then (unless it is in a state transition): old state saved, **state 24**, holder = the tornado; scream: 0x1A
    (own shaman) / 0x89 (another tribe's shaman) / 0xD2 (anyone else).
- **Effect 7/0x1B** (an insect-plague bee) with sub-state < 4: sub-state 4-7 (`(rand & 3) + 4`) and held by the
  tornado - the swarm's bees get caught (the bee's side not traced).
- **Building**, unless its type is exempt (a per-type flag, the library and prison among them): with a 2/8 chance,
  one wood pull: a real, unowned wood pile (scenery 0xB) is dropped at the building and 100 wood leaves its stock,
  the stage drops when the stock crosses a stage; the building is notified (the impact accumulator lightning and
  firestorm use). If it lost its stage or was destroyed, that stage's pieces fly off as mesh debris (the old
  stage's) with the wood-crack sound 0x12. A building at 0 wood is destroyed by the same pull (ashes). Buildings
  never fly; the wood piles they shed do, if the funnel is still over them next turn.
- **Scenery**:
  - trees (types 1-6), 4/8 chance: if the tree still holds 100 wood or more, a **torn-off branch** (7/0x39) is
    spawned at it with the snapping sound 0xD4 and held by the tornado; then the tree loses 100 wood (which shrinks
    it and removes it at 0);
  - plants (types 7-8): deleted outright, no effect;
  - **wood pile** (type 0xB) not already held: held by the tornado and flagged airborne, so its own per-turn
    carries it;
  - anything else: nothing.
- **Vehicle**: a simple blast (7/1) at it with the tornado's tribe, radius 5, push 140 / 98 (the Blast/Lightning
  values). Its own "spin" state 9 is set elsewhere (not found).

#### The spiral: lifted people, branches and wood piles
One step shared by all three, `n` being the carried thing's own counter (its sub-state):
```text
rise   = 19402 n / 256                       # ≈ 75.8 n
height = tornado ground height + rise + rand % 19402 / 256 − 37     # ±37 of noise
radius = 255 × rise / 1440                    # ≈ 0.177 × rise: 13 at n = 1, 241 at n = 18
angle  = 323 n (2048 per turn)                # ≈ 57° more per turn: about 3.3 turns per revolution
pos    = tornado centre + radius × (cos angle, sin angle); height never drops below the previous one
```
The spiral is around the tornado's centre, not around the wobbling segments. A rise of 1440 (the funnel's top) is
reached at n = 19, which is exactly where it ends.
- **Person** (state 24; entering it drops it from any vehicle, stops it, runs an untraced helper and starts n at
  `rand & 7`): each turn n += 1; while n < 19 and the tornado exists and is still active (sub-state 0), one spiral
  step. Otherwise it is **thrown**: velocity zeroed, a 192 push at a random angle (the slope-scaled push helper),
  vertical velocity 230, last attacker = the tornado's tribe, and back to the type's default state: the ordinary
  flight and landing take over (`FALL_OUT_OF_WW_DAMAGE` 700 on a hard landing). Lifted for 18 − start turns (11-18)
  when nothing interrupts, from a first height of 75.8 × (start + 1): a person caught with start 7 appears 600
  units up at once. **Caught again** [measured]: a thrown person still in the cell under the bottom segment next
  turn is caught again with a new `rand & 7` start, and since the spiral never lowers it, it keeps the height the
  throw gave it and circles there; repeated catches ratchet it up (one spy: 1560, 1860, 2058, 2334 above sea level
  over four catches, airborne from turn 0 to turn 107 of the tornado). Measured rises matched the formula (n = 4:
  341 above the ground for 303 ± 37; n = 18: about 1395 for 1364 ± 37).
- **Branch** and **wood pile**: the same spiral with n from 0 while the holder exists (the dissipation does not
  release them); at n = 19, or when the holder is gone (n then restarts at `rand & 7`), the same throw (192, 230);
  measured on two wood piles: n 0 → 19 in 20 turns. A branch is removed on landing; a wood pile lands as a wood
  pile (state 2, unless it lands on a water cell: then not traced) wherever the throw takes it.

So, to the question "what can be lifted": people (not angels, not shielded), wood piles (including the ones it
pulls out of buildings) and branches torn off trees. Trees, plants, buildings and vehicles are hit in place.

### Whirlwind leftovers [exe]
Traced 2026-12-08.
- A person thrown out lands with the ordinary blown landing: 700 damage when falling at 200 or faster, which a
  throw from the funnel always reaches (kills spies and firewarriors with the file values); landing in water
  drowns it anyway.
- Over sea the funnel and dust are tinted cyan-grey (with the level's `al0-X`, "Alpha tables and colour
  classes"), climbing one segment per turn; the rig's all-gold look is the fallback table.
- Its end (corrected 2026-12-23, "Dissipation, as drawn"): it stays on the ground, every remaining segment one step
  (90) lower than while active (segment i at 1260 − 90 i, the bottom at −90), shrinking from the top over 16
  turns; the "splash" seen on water is the
  dust puffs still spawned at ground level during the 24 dissipation turns, each with sound 0x2C.
- Drawn height: segment anchors from the ground to 1350 (the start's 1440 loses 90 before the first segment),
  each an 80 × 50 sprite drawn bottom-centred, so the visible top is 1350 plus 50 sprite pixels.
- A vehicle under the funnel gets a simple blast every active turn (radius 5, push 140, up 98): 50 damage a hit
  to another tribe's vehicle, which is wrecked at 0 life. The vehicle's spin-then-explode state 9 exists but no
  writer was found: it looks unreachable from the whirlwind.
- A bee caught by the funnel spirals with it for 16-19 turns (through the dissipation too), then is released and
  hangs where it was, about 1440 up (inferred: nothing in its handler lowers it).

### Erosion passes [exe]
Per-turn (state 24, per-turn 0x50FF30 - Ghidra's own name `process_erosion` is correct, despite sitting in the
same code area as the shot handlers; init at 0x509DC8, the class-7 type 0x17 case of `init_unit_type_7`'s
dispatch table, pushes state 24 then sets the duration counter +0x6C to a bare 64, not a named constant):
```text
every turn: duration -= 1; duration == 0 -> end (teardown, no pass this tick)
  else: two PRNG draws, each "& 7, - 4": a jitter of -4..+3 half-cells on each axis around the own position
        call 0x4983A0(jittered point, 4) - one hydraulic-erosion pass
```
Decrement happens before the end check, so the effect runs 64 ticks (5.33 s) but only **63 actual passes**
(the 64th tick just ends it) - 5.25 s of visible erosion, matching the per-spell table above.

0x4983A0 scans an 8 x 8-cell window centred on the jittered point (the `4` argument is doubled internally to
the window's full side length) and, per cell, compares its height against each of its 8 neighbours - the 4
diagonals weighted by 0xB505/0x10000 (~=0.707, a genuine distance correction), the 4 orthogonal ones
unweighted - keeping the steepest downhill one and the count of neighbouring cells that flow into it. That
per-cell flow count is normalised against the single largest flow count found anywhere in the window this
pass (divide 1.0 by the max, in 16.16 fixed point), then combined with a per-cell factor and randomised
multiplicative terms (constants 0xC350 = 50000 and 0xFA0 = 4000, plus a `(prng & 0x7FFF) + 0xC000` term, i.e.
roughly a 0.75-1.0x jitter) to get the actual height change applied to that cell, all carried internally in
16.16 fixed point. **The exact closed-form combination of those terms (and so the literal height-per-pass
number) is still open** - this session traced as far as identifying the pieces (next step: finish reading
0x498741-0x498883's fixed-point chain, or measure live - cast Erosion on a sloped area in a test level and
sample several cells' heights every turn with `livemem.py`, which would settle it faster than finishing the
static trace).

Two things are now confirmed that were open before: the write-back **floors each cell at height 0** (`cmp
[cell],0 / jge / else set 0` immediately before the store, 0x4988EA-0x4988EF) - ground never goes negative,
it erodes down to sea level and stops, confirming "it can go down to 0 (water)" literally; and the result is
converted back from 16.16 fixed point (`sar ebx, 0x10`) and written as a plain integer into the live
heightmap, then followed by the same two calls every terrain-changing effect ends a cell change with -
`0x44DDF0(cell, r, 1)` (landscape recompute) and `0x44F2F0(1, cell, r, -1)` ("ground moved" flag, "Terrain
changes: what reacts") - so persons/buildings/vehicles on eroded ground react exactly as they do to any other
terrain change, nothing erosion-specific.

This is a real steepest-descent slope pick, a different algorithm from land bridge/flatten's "converge toward
a target height": erosion looks at local slope only, confirming "ground washed downhill" literally rather
than as a figure of speech.

Impact on our specs: ours applies one instant, flat, radius-4, -120 height drop (spells.md); the original
instead runs 63 of these small, locally-slope-following passes over 64 ticks (5.25 s), each jittered within a
few cells of the target and touching only an 8 x 8-cell window, following the real local slope (diagonal
neighbours weighted ~0.707) rather than a fixed radius and depth, with each cell individually floored at 0 -
a visibly gradual, small-footprint erosion that approaches sea level and stops, never a sudden crater and
never undershoots into negative height. The exact per-pass height delta is still open (see above).

### Swamp: drawing, and the reedy-grass / mist ground dressing [exe]
The Swamp spell's effect (7/18, init 0x511340 → 0x511400 for the kill state, "Per spell" above) sets its own
draw class directly (`mov [unit+0x3A], 0x34`, i.e. 52) without going through the usual drawable setter
`0x4EE700`, so its sprite index `+0x33` stays 0 (the class-7 default, set by the shared init 0x50BCD0 as
`0x4EE700(&unit+0x33, 0, 0)`). It has no in-world ground sprite: its only visible trace is the aerial/overview
map icon `hfx0-0.dat` 81 (a small grey-teal striped shape, read as a headstone; `sprites.md` "swamp (RIP
tombstone)"). This matches "No terrain change" in the per-spell table: casting Swamp does not paint anything
on the ground, it only marks the map and starts killing people in its 3x3 cells (state 19, 0x511400).

The actual marsh/swamp ground look comes from two separate, unrelated class-7 effect types that level
designers place directly (not spawned by casting the spell): 7/84 "reedy grass" and 7/85 "swamp mist"
(level-format.md's effect-model list, "81-90").
- 7/84 "reedy grass" (init 0x513620): a plain opaque billboard, same renderer as the volcano rock (draw class
  0, `0x46895E`): `0x4EE700(&unit+0x33, 0, 0x219 + rand(0x89BC72) % 12)`, i.e. one of 12 `hfx0-0.dat` frames
  537-548 picked at random — olive-green tufts of reed/grass, no flower head (checked by decoding and viewing
  all 12 frames against `pal0-0.dat`).
- 7/85 "swamp mist" (init 0x50C050): an alpha-blended billboard, draw class 0x33 (51):
  `0x4EE700(&unit+0x33, 0x33, 0x626)`, hfx sprite 1574 (within the 1538-1592 alpha range) — a dark muddy-brown
  blotch, not a drifting fog despite the name; it is painted flat, presumably tinting the ground to look wet/
  mired.
- Neither type's sprites (checked: hfx 2-6, 78-85, 537-548, 1574-1576) show anything resembling a flower; no
  "flower" sprite tied to swamp was found. Open: what sprite the user means by "the flower on it" — possibly a
  specific frame not yet checked, or a different system (level editor decoration, generated-map flora) not
  traced here.

### Insect plague ("Swarm"): the cloud itself is invisible, drawn only by its own spawned bee-dots [exe]
Traced this session (2026-10-20) to answer "how are the bees rendered", complementing the already-documented
mechanics in "Per spell" row 5 (60 insects, 200 turns, 6-cell leash). The spell's single effect byte (spell
record, model 5, `base = 0x5A80D0 + model*0x3E`, the per-type effect byte at `+0x28`) is class-7 type 0x15; its
init thunk (table 0x50A59C, index `type−1`) is a one-liner forwarding to a dedicated function, `0x510020`
(the cloud's own setup) — not the generic drawable path every other traced class-7 type above uses:
```text
init 0x510020:
  height = ground(cast point) + 200          # hovers 200 units above the ground, not on it
  speed  = 80                                # SPEED, already cross-confirmed ("Walking speed")
  duration (+0x6C) = 200                     # 16.7 s - matches "Per spell"'s 200 turns exactly
  insects-left (+0x72) = 60                  # matches "Per spell"'s "60 insects" exactly - this is that counter
  home position (+0x75) = the cast point     # its own anchor, read back every turn (below)
  heading (+0x57) = random 0..2047; re-aim timer (+0x70) = random 0..31 turns
  5 target slots (+0x79..+0x89) cleared; a "flying/no-collision"-style flag (+0xC bit 0x80) set
```
**It never calls `0x4EE700`, the usual drawable setter, anywhere in its init or its per-turn code** (checked the
full body of both) - so it keeps whatever the shared class-7 init (`0x50BCD0`, run before every type's own init)
already set: `0x4EE700(&unit+0x33, index=0, class=0)`, the same "class-7 default" the Swamp write-up above
names and confirms draws nothing. The swarm's own wandering point is therefore invisible in the world, same
convention as Swamp's own body - not an oversight unique to this session's trace, a shared pattern for effects
whose role is pure simulation, not a drawn shape.

Per turn (state 0x16/22, not 23 - an easy off-by-one trap in this table, see the Reference row below -
`0x510120`, Ghidra's own name `process_insect_plague` is correct):
```text
every turn: play ambient sound 0xA4 (unconditional unless a flag is set) - the only direct audible trace
sub-state 0 (the first 4-ish turns after cast): just a delay, then falls into the main loop below
main loop, every turn:
  d2 = squared distance from home (+0x75) to current position
  if d2 > 0x900000 (~6 cells, matching "at most 6 cells from the target"):
      heading = angle(current -> home) (0x586074) + a small random jitter (±63)   # steers back toward the cast point
  else, once every re-aim timer expiry (random 0..31 turns): heading = a fresh random angle
  move one step at speed 80 along the current heading (the standard move helper, 0x4E6A70)
  every 64 turns (duration's own low 6 bits == 0): look for a nearby enemy to "raid" (not re-traced this
    session - the kill/panic/building-raid mechanics are already in "Per spell" row 5)
  while insects-left (+0x72) > 0: spawn one class-7 type-0x1B "bee-dot" (below) at a random offset up to about
    ±320 world units (roughly half a cell) from its own current position, on every tick this runs (0x510D40)
```
The visible "bees" are these separately-spawned type-0x1B instances, not the cloud itself - up to 60 of them
over the spell's life, matching "Per spell"'s own count. Type 0x1B's init (table index 0x1A, `0x509E19`) DOES
call the normal drawable setter: `0x4EE700(&unit+0x33, index=0, class=0x1A)` (table `0x5A6AF8` row 26, renderer
byte 0x0D - not one of the already-named renderer bytes 0/1/3 elsewhere in this doc, so its exact visual
(a single hfx sprite id? a special multi-point renderer?) is not identified this session), hovering 50 units
above the ground. Its own per-turn (`0x510CB0`) idles for its first 4 sub-states, then cycles a ~19-step
sub-state loop (wrapping at 23): while it holds a "reference unit" (+0x74, the same per-unit target-tracking
field style as the wildmen's own "idle near a reference unit", "Wildmen") it repositions itself each step
relative to THAT unit's current position (`0x49BCF0`) rather than its own spawn point - i.e. once the cloud has
picked a victim, its bee-dots visibly orbit the victim, not the cloud's own wandering point. Not confirmed this
session: whether the spawner (`0x510D40`) copies the cloud's own current target into each new bee-dot's `+0x74`
at spawn (plausible from the shared field convention, the actual write wasn't single-stepped), and the bee-dot's
own expiry condition (its own duration field wasn't read this session).

**A few bee-dots ARE tribe-coloured, confirmed (2026-10-20, following up a direct question):** right after
`0x510D40` allocates each new bee-dot, one more LCG draw (`& 0xF`) gives a 1-in-16 chance (about 6%); on that
roll it reads the new bee-dot's own tribe (`+0x2F`, inherited from the caster at `alloc_unit` time) into a
per-tribe byte table at `0x5A89CA` (stride 5) and stores the result in the bee-dot's own `+0x8A`; the other
15/16 of spawns instead store one fixed global byte (`0x89C6F5`, not tribe-dependent) there. `0x5A89CA` is the
SAME underlying table "Status markers over people" already names as `0x5A89CB` for the shield rings' own
`tribe_colour[tribe]` (that code reads the record's byte+1; the swarm reads byte+0 - one shared 5-byte-per-tribe
struct, two different fields, not two tables) - **and byte+0, read directly against the shipped `pal0-0.dat`
this session, is each tribe's own flag-coloured palette index**: tribe 0 `0xDA` → RGB (35, 51, 111) dark blue,
tribe 1 `0xF2` → (95, 7, 7) dark red, tribe 2 `0xEC` → (163, 119, 19) mustard/gold, tribe 3 `0xE2` → (23, 103, 63)
dark green - an exact match to the four player colours. `draw_polygons` (`0x46AE3D`) reads a unit's own `+0x8A`
back, multiplies by 4 into a small cached RGB table (`0x87EFF8`, runtime-built, not static exe data - likely a
fast palette-index→RGB cache shared with other flat-colour draws, not bee-specific) and passes the result to a
dedicated flat-coloured-point draw call (`0x4B7F90`), distinct from the ordinary textured hfx billboard path -
strong circumstantial fit (it is reached reading the SAME `+0x3A`/table-`0x5A6AF8`-row fields the bee-dot's own
init sets, right in the same code neighbourhood) but the exact dispatch value that selects this specific branch
over `draw_polygons`'s many other small per-kind cases was not pinned down this session. Net picture: roughly one
spawned bee-dot in sixteen flashes the caster's own tribe colour as a plain coloured point, the rest share one
fixed neutral tint - matching "probably a few are coloured" exactly, not an all-or-nothing effect.
- Impact on our specs: TODO.md "Spells" - Swarm isn't implemented client-side yet; when it is, the original's
  own look is a diffuse, slow-wandering scatter of ~60 small point-sprites hovering above the ground (clustering
  around a current victim once one is picked), not one big cloud sprite or a ground-level mist like Swamp's own
  (deliberately absent) rendering - with roughly 1 in 16 of those points recoloured to the caster's own tribe
  colour (the same four flag colours `0x5A89CA` gives, see above), the rest a fixed neutral tint.

### Flatten (effect state 31) [exe]
The spell's shot spawns one effect at its arrival point `P` (exact world position). Its whole life:
```text
create:   T = ground height interpolated at P (the same bilinear surface units stand on)
          turns_left = 15, spread = 5120, sound 0xAE once
1st turn: r = 380; 32 sparkles (7/0x3C) on a ring around P, linked to the effect
each turn, turns_left = 15, 14, ..., 1:
    for each of the 45 height points around P's cell corner (offsets dx, dz in cells with dx² + dz² < 16,
            i.e. up to (3, 2); the corner is P rounded DOWN to its cell, not the nearest corner):
        if distance²(P, point) <= r²:              # P exact, the point at its cell corner
            h += trunc((T - h) / turns_left)       # integer division towards zero
            h = clamp(h, 0, 1024)
    "ground moved" around P's cell (terrain recompute, people and buildings told, radius 6)
    each sparkle (in order): drops a small sparkle (7/0x3D, 48 turns, its angle copied); is placed at
        P + (sin a, cos a) * ring_radius (x, z); a = (a + 91) & 2047; its own +0x59 += 216 (use not traced)
    step = spread / turns_left; r += step; sparkle ring radius += step; spread -= step
    turns_left -= 1; at 0 the sparkles and the effect are deleted
```
- The curve is linear in time: the gap divided by the turns left gives equal steps (truncation aside), and the
  last turn (`turns_left` 1) closes whatever is left, so every point the radius has reached is exactly at `T`
  after 15 turns (1.25 s). That is our formula.
- The radius grows 380, 721, 1062, 1403, 1744, 2085, 2426, 2767... units from `P` (5120 spread over the 15
  turns). The points next to `P` move from the first turn; the disc's outer points join on turns 3 to 7 depending
  on where `P` lies in its cell, then make bigger steps (their gap over fewer turns). The ground visibly levels
  from the middle outwards; the sparkle ring grows with it, 380 units inside the levelling edge.
- Centring: the 45 candidate points are fixed by `P`'s cell (floor), the radius test and the target height by
  `P` itself. For a point near a cell's far corner the disc is lopsided by up to a cell.
- The sparkles (traced 2026-12-23, per turn `0x512700`): spawned on the first turn at angles 0, 64, ..., 1984
  (32 evenly spaced, effect state 11, so passive: the flatten effect moves them; every 5th, 7 in all, also carries
  a dynamic ground light), ring radius starting at 0 and growing by the same step as `r`. They go round **91/2048
  of a turn every turn** (a full turn in 22.5 turns, 1.9 s; two thirds of a turn over the 15-turn life), all
  together, the ring keeping its shape. Deleted with the effect on its last turn.
- Land bridge is separate code (effect state 25, "Per spell" 12): a step clamped to ±256 then divided by
  `64 - turn`, so large gaps fall short; flatten has no clamp.

### Terrain changes: what reacts
Every terrain-changing effect (land bridge, flatten, erosion, earthquake, volcano...) ends each cell change with the
same two calls:
- `0x44DDF0(cell, r, 1)`: the landscape around the cell is recomputed (radius r);
- `0x44F2F0(1, cell, r, −1)`: every unit and building on the (2r + 1)² cells around gets the "ground moved" flag
  (+0xC bit 2), and building cells the cell flag 0x20000. Mode 2 of the same call is the lava's "set on fire".

Land bridge example (0x50EE00, per cell 0x50ECC0, r = 2 so 5 × 5 cells): a smoke puff on every
bridge point every turn ("Land bridge smoke" below), which is the dust along it (there is no sparkle effect); the
height step; then both calls. Two sounds (0xAB, 0x29) when it starts.

| Unit | Reaction to "ground moved" |
|---|---|
| Person | Nothing beyond clearing the flag at the end of its turn (0x4D3CEA): the person physics follows the ground every turn, lifting people when it rises and letting them fall when it drops ("Person physics"). No push, no damage. |
| Building (0x408080) | Runs this check every 4 turns, or every turn for a "water-sited" type (boat huts 13/14 and any other type sharing the flag). The base becomes the average height of its footprint's fine-grid cells, except a water-sited type, which instead just keeps its base clamped to a minimum of 1 (never recomputes an average). **This is the slow "building flattens the floor back" case**: every footprint cell within 200 of the base (building record +0x46, every type) is pulled back towards it, 2 units/turn (0x44FDE0, rate +0x44), each pull re-notifying "ground moved" for that one cell; no damage, no destruction - a water-sited type's own water footprint cells are pulled towards sea level (0) instead of the base. Separately, **two destroy reasons** (checked before/instead of the pull-back, never together with it for the same cell): **(1) uneven ground, sub-state 1** - the first footprint cell found MORE than 200 away from its target (i.e. outside the range the pull-back above would have handled) destroys the building on the spot instead of being pulled back, and stops the rest of that call's cell checks/pulls - "too steep/uneven", never checked for a water-sited type (no single target height to diverge from). **(2) flooding, sub-state 2**, ordinary (non-water-sited) types only - before the per-cell pass even starts, if more than 5/8 (62.5%) of the footprint's fine-cells are at or below sea level (height <= 0), the building is destroyed right away; this is the "second destroy reason" the TODO previously listed as untraced/guessed-flooding - now confirmed flooding, not steepness, and confirmed exclusive to ordinary buildings (a water-sited type instead keeps sitting there, base clamped to a minimum of 1, immune to this check). The two reasons are also visibly different: sub-state 1 shatters the building's own mesh into flying debris then triggers a "simple blast" explosion on it (0x406F40, Ghidra's own name for it is `alloc_spell_blast_or_sinking`); sub-state 2 instead hands it to the same pending-object slot person-death's spirit controller uses, spawning a dedicated "building sinks and rocks" animation ("Building sinking (flooded destruction)" below). Either reason sets state 3 and fires the destroy/explosion pair (0x4ED6F0/0x4ED640) unless already suppressed (+0xe bit 0x10); no ashes are made by this path either way (0x40B230 is attack/fire-destruction only). |
| Boat (vehicle types 1, 2) | One forced movement pass (0x4E7FB0); no damage or destroy call in it. A boat whose cell becomes all land is stranded at the next 16-turn check (state 8): passengers put off, it keels over, explodes 160-287 turns later ("Vehicles"). |
| Balloon (vehicle types 3, 4) | Never explodes from it. Each turn (0x4E8F00) it samples the ground ahead, takes the highest point plus a hover height of its type (560 over a building or tall scenery, else 200: vehicle table 0x5A7938, stride 0x17, +0xD / +0xF) and climbs or sinks towards it at its profile's vertical rate (22 up, 16 down a turn): a bridge under it lifts it. Details: "Balloon height, look-ahead and bobbing". |

### Land bridge smoke [exe]
Traced 2026-12-25 (static: `0x50EE00`, the walk along the line `0x50F010`, per point `0x50ECC0`; sprites read from
`hfx0-0.dat`). Corrects the earlier "7/3, 2 turns".
```text
every turn from the effect's turn 2 to its end (62-64), for each step along the line, for each of the 4 points
across it (-1, 0, +1, +2):
  one smoke effect 7/3 exactly on the height point (a cell corner), at the ground height there
    before the height test: a point already at its height smokes like the others, until the whole effect ends
  its life is then set to 2 (4 for an ordinary puff)
the puff: hfx 314-317 (animated) for its life, then hfx 318-321 for 3 turns, then gone
  -> a bridge puff lasts 2 + 3 = 5 turns (0.4 s), an ordinary one 4 + 3 = 7
```
- Look: draw class 1, an ordinary opaque sprite: no transparency, no fade, no growth. Each sprite is 15-16 x 16
  pixels and mostly empty: 56-62 solid pixels in 314-317, then 23, 15, 7 and 3 in 318-321. The wisp thins out by
  its own pixels. People use the same sprite scale, so a puff is about half a shaman high (16 against 34 pixels).
- Several puffs of different ages overlap on each point, one new one a turn, so the smoke is steady. It neither
  jumps about nor blinks.
- Not traced: whether the puff drifts in its 5 turns (its physics profile gives it a small starting speed).

### Building sinking (flooded destruction) [exe]
What the flooding destroy reason above (sub-state 2) actually spawns: a class-10, type-0x13 stand-in object (`alloc_spell_blast_or_sinking`'s own sink branch, 0x406F40 -> creation handler 0x500D1B -> per-turn animation 0x503550), copying the dying building's position, facing and a large block of its own instance fields so the stand-in keeps looking and sitting exactly like it did. It lives for a fixed 80 turns (6.7 s) and runs two things at once over most of that time, before a short final flourish:

- **Sinks**: every 8 turns, a ramping counter (0 up to 20, growing by 2 each step) is subtracted from the stand-in's own base height - i.e. it drops lower and lower, accelerating from a slow start up to 20 units/8 turns (2.5 units/turn) at full ramp.
- **Rocks**: every turn, a damped oscillator (amplitude up to 56 units, reflecting - flipping sign - whenever it crosses zero) is added straight into the stand-in's own facing/yaw angle, wrapped to a full circle. This is a genuine orientation change, not a position wobble: **the building's own angle oscillates and decays, like a structure physically tipping back and forth as it founders** - confirming the original does tilt the building while it drowns, not just sink it straight down. The oscillator's target lean is picked from an 8-direction compass histogram of nearby land cells (closest shore wins), recomputed each turn until the rocking settles (both axes of a secondary shake displacement under ~56 units), at which point a short spiral/settle flourish plays (the object nudges itself along a small interpolated path, with something spawned at each point along it - plausibly a splash/bubble, not independently confirmed) before the 80-turn timer runs out and it's removed, same as the blast reason, with no ashes either way.

Not traced further this session: the exact oscillator math (a handful of small trig/angle helpers, 0x586074/0x4E9BA0/0x4E9B70/0x4E6C80 - their role is clear enough from how the result is used above, just not their internal formulas) and the object spawned during the final spiral (0x4EE580, plausibly a splash/bubble particle).

### Ghost Army mechanics [exe]
Cast: no dedicated cast dispatch - spell type 9 goes through exactly the generic pipeline of "From cast to
effect", now confirmed for this type (the spell unit's per-turn dispatch sends types 1-21 to one shared handler
with no per-type branch, and the shared init puts it into the 6-turn wait whenever the tribe has a shaman):

```text
cast + 6 turns:  a standard shot (8/1, row byte +0x27 = 1, 1400 units/turn) flies from the shaman to the target
                 row +0x1B bit 0x40 set: it follows a targeted unit; row +0x2F = 0: never shield-deflected
shot gone:       next spell-unit turn, the row's only effect byte (0x0C) spawns the controller at the target
controller + 5:  the ghosts appear (tick 5 below)
total:           6 + ceil(distance / 1400) + 5 turns, e.g. 4096 away: 6 + 3 + 5 = 14 turns (1.2 s); the ±1 turn
                 from the order the shot and the spell unit are processed in is unverified
```

Its sole component is a class-7 type `0xc` ("ghost army") controller (effect state 13, `process_ghost_army`). The controller runs for
exactly 5 ticks (0.4 s) then unconditionally self-deletes - it is never an ongoing presence. Tick 1 scatters 81
cosmetic smoke puffs around the cast point (a materialising-mist burst, unrelated to the actual spawn). Ticks 2-4
are no-ops. Tick 5 does the real work:

- **Which unit type gets copied**: scans a fixed 3x3-cell grid centred on the cast point for the caster's own
  living units and keeps whichever has the highest priority - shaman > firewarrior > preacher > spy > warrior >
  brave (ties, and no candidate found at all, both fall back to brave). **An existing ghost is just as eligible a
  candidate as a live unit** - Ghost Army can "copy" an already-ghosted unit, nothing excludes it.
- **How many**: brave (or no candidate found) -> 6; warrior/preacher/spy/firewarrior -> 3; shaman -> 1 - exactly
  matching this doc's own "Per spell" row 9.
- **Where**: each new ghost lands independently jittered up to ±256 world units (~±2 cells) on x and z from the
  cast point - a loose scatter, not a tight formation or cluster.
- **The 60-per-tribe cap**: enforced live, not at spawn/despawn time - the tribe's current ghost count is
  recomputed every turn by the same per-tribe recount pass that rebuilds population bookkeeping (below). If the
  new batch would push the tribe over 60, the cast still spawns the full batch, but first force-kills one
  existing ghost per affected type-bucket (brave/shaman/specialist) through the ordinary death pipeline (not a
  silent removal) to make room.
- **No duration of any kind**: confirmed from the spawn code itself, not just by absence of a timer - the newly
  created unit gets the ghost status bit and (if it belongs to the locally-viewed tribe) the translucency draw
  bit, and nothing else. Combined with the engine-wide rule that a ghost is always destroyed outright rather than
  damaged/converted normally (independently confirmed in Hypnotism, Insect Plague, the preacher-conversion roll,
  and generic death handling), a Ghost Army unit has no expiry at all: it lasts until something kills it, or until
  the cap above retires it.
- **Dying looks different**: when a ghost is removed through the ordinary death teardown, it skips the normal
  spirit-rise animation (no calm rising ghost, no wildman sky-tumble) - instead it plays a sound cue and a short
  (0.67 s) generic flash/puff effect at its position (the same reusable timed-sprite effect also used for
  lightning's own bolt-flash), gated purely on the ghost status bit regardless of tribe or cause of death.

**Population/mana/targeting side effects, traced this session (resolving open questions from the implementation
side):**
- **Not counted toward headcount or per-type population, confirmed from the per-tribe recount pass** that rebuilds
  these tallies every turn: it checks the ghost status bit immediately after relinking each person into the
  tribe's own unit list, and a ghost contributes to a dedicated running ghost-count ONLY (the same counter the
  60-cap above reads) - it never reaches the headcount increment, the 200-population-cap check, the per-type
  count, or the "this tribe's shaman" pointer cache that follows. This also means ghosts ARE relinked into the
  tribe's ordinary unit list by this periodic pass (just excluded from the bookkeeping that follows), even though
  Ghost Army's own spawn code never does that linking itself.
- **A ghost shaman is never installed as "the tribe's shaman"**, confirmed by the same recount pass (the
  shaman-pointer cache is skipped for a ghost the same way the headcount is) - whatever damage code spares "the
  caster's own shaman" (Lightning, lava) almost certainly checks against that exact cached pointer, so a ghost
  shaman is very likely NOT exempt and dies like an ordinary victim to those effects (matches a live-play report:
  lightning/lava kill a ghost shaman; neither Lightning's own strike code nor the lava/volcano damage code test the
  ghost bit anywhere in the disassembly, which is consistent with no special-casing either way).
- **A ghost shaman almost certainly contributes no mana income**: not independently confirmed at the income
  computation itself, but strongly implied - the per-type/headcount counters a ghost is excluded from (above) are
  the same population tallies the mana-income mechanic is built on.
- **As an auto-attack target, a ghost is exactly an ordinary person of its type** [exe]: every read of the ghost
  status bit in the exe (48) was enumerated, and none sits on the candidate side of a target scan or attack check
  (the generic melee, preacher and firewarrior auto-scans, the shared square-area candidate scan, the per-attacker
  eligibility dispatcher and its three branches). An enemy's looker finds, accepts and ranks a ghost like a live
  unit; the only difference is what happens on a hit (a ghost is destroyed outright, above). The combat-side reads
  all concern the ghost as the ACTOR: its own restricted scan (only enemy ghosts and shamans), the hand-off of its
  attack to a ghost double on its cell, its preacher strike bailing out, and - new - **a ghost attacking a building
  never damages it**: the attack-order handler skips the building's per-hit damage (and a later follow-up step) for
  a ghost attacker, while the building-alarm calls just before it still run.
