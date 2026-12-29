# Spell art and status markers

Part of the original engine analysis ([index](README.md)).

### Poses, invisibility, cursors and spell art [exe]
Traced 2026-12-08.

**Pose picker**: state -> action, then `[action x 9 + type]` -> object -> VSTART:
```text
blown: action 12 (or 2); states 1,3,12,19,25,29,39,44 -> 0 (idle); 11,14 -> 3; 24 (whirlwind) -> 12
states 26,31,40 -> 25; 15 / 16 -> objects 2 / 3; any other state -> 1 (walk), or 0 when not moving
carrying wood: action 0 -> 4, 1 -> 5
```

| Action | Followers | Wildman | Shaman |
|---|---|---|---|
| 0 idle | 6 | 1 | 53 |
| 1 walk | 5 | 0 | 77 |
| 2 | 37 | 31 | 73 |
| 11 | 16 | - | 53 |
| 12 | 19 | 31 | 61 |
| 20 | 40 | 31 | 45 |
| 25 / 26 | 52 | 0 | 77 |

- Stranded: plain idle (VSTART 6), or 10 when carrying wood; not a special arms-up pose.
- Drowning: action 26 = VSTART 52 for followers (the panic run), walk for wildman and shaman; the body lying with
  the spirit rising is the spirit's climbing sub-state (VSTART 40), not the drowning pose.
- Wildman death: the spirit's climbing sub-state, VSTART 31.
- VSTART 16 is the pre-fight kick only; the whirlwind uses action 12 (19 / 31 / 61).

**Invisibility ends** when its timer runs out, and also on spy arson, a preacher's strike, an attack order on a
building, a firewarrior's shot, and **on entering a fight (person state 25)** - for both fighters; pre-fight does
not. **Flicker near the end** (own tribe only), by the timer `t` (one step per 8 turns): `t >= 24` steady
translucent; 14-23 blink with mask 4, 6-13 mask 2, 1-5 mask 1 (`frame_counter & mask` translucent, else opaque).

**Cursors.** While aiming a spell the pointer is the gold arrow, POINT0 30-33 looping one frame per drawn frame,
with the spell badge (spell record +0xC: Burn/Blast 41, Lightning 49, Whirlwind 44, Swarm 46, Invisibility 45,
Hypnotism 47, Firestorm 54, Ghost Army 43, Erosion 50, Swamp 53, Land Bridge 48, Angel 55, Earthquake 52,
Flatten 51, Volcano 56, Convert 42, Armageddon 40, Shield 39, Bloodlust 38, Teleport 57). A cast not allowed draws
hfx 589 (a red "no" circle) over the badge; out of range adds a walking figure (POINT0 80-83) beside it (inferred
"will walk"). Order cursors advance 12 steps a second of real time.

**Panel icons:** Shield hfx 408/409/410 (castable/faded/held), Bloodlust 411/412/413. **Lightning's bolt** has no
sprites: it is screen lines (white, alpha 200) between strand points, plus random forks down from each strand and the
flash hfx 1361 (rev/fire.md "Lightning, from cast to corpse", "The look"). **Tints** (D3D: one vertex colour per table): shield rings blue #333FCB, red #FF2500, yellow
#DB8707, green #2FAB63; low-health sparkles, bloodlust bubbles and the hypnosis halo gold #E7B33F (computed from
the tables, not measured). These values hold for the rig's fallback table only; with the level's `al0-X` see
"Alpha tables and colour classes".

### Effect sprites, animated tiles and the frame clock [exe]
Traced 2026-12-08. Effect sprites (`hfx0-0.dat`) per effect type; the frame advances once per drawn frame and
loops, except the one-shot ones, which end on a blank sprite; life counts in turns:

| Effect type | Name | Sprites | Frames | Life |
|---|---|---|---|---|
| 0x1D | big fire | 1090-1098 | 9 | 64 |
| 0x26 | explosion 1 | 1099-1107, one-shot | 9 | 9 |
| 0x27 | explosion 2 | 1108-1119, one-shot | 12 | 12 |
| 0x0A | ember trail | 1120-1123 | 4 | |
| 0x29 | whirlwind element | 1136 | | |
| 0x2B | whirlwind dust | 1152-1159 | 8 | 8 |
| 0x33 | site rock debris | 1160-1179 | 20 | |
| 0x3E | explosion 3 | 1180-1193, one-shot | 14 | 14 |
| 0x3F | rock explosion | 1194-1209, one-shot | 16 | 16 |
| 0x43 | smoke cloud, constant | 1210-1223 | 14 | 14 |
| 0x42 | smoke cloud | 1224-1239 | 16 | 16 |
| 0x3A | conversion flash | 1240-1247, one-shot | 8 | 8 |
| 0x44 | fireball 2 | 1248-1263 | 16 | |
| 0x3B, 0x10 | hypnosis flash, hypnotism | 1264-1279, one-shot | 16 | 16 |
| 0x40 | lava gloop | 1280-1287 | 8 | 8 |
| 0x3C | sparkle | 1288-1303 | 16 | 16 |
| 0x3D | small sparkle | 1294-1299 | 6 | 6 |
| 0x46, 0x47 | orbiter, big sparkle | 1288-1291 | 4 | 4 |
| 0x41 | splash | 1304-1319, one-shot | 16 | 16 |
| 0x4A / 0x4B | building smoke full / part | 1329-1344 / 1385-1400 | 16 | forever / 16 |
| 0x4C | building damaged smoke | 1345-1360 | 16 | |
| 0x20 | lightning flash / ghost poof | 1361-1368 / 1401-1416 | 8 / 16 | - / 15 |
| 0x4F | firestorm smoke | 1369-1380, then 1369-1384 for 16 turns | 12, 16 | |
| 0x55 | swamp mist | 1574-1583 | 10 | |
| 0x39 | tumbling branch | 1584-1592 | 9 | |

Smoke puffs (7/3) and building smoke (7/0x37) use 314-317 then 318-321; sparks (7/4) 322-325 then 326-329; swamp reeds
537 + rand % 12. Outside the effects: shots 1433-1440, hut breeding 1441-1448, discovery glow 1417-1430.

**Animated tiles.** `data/anibl0-0.dat` (25 records of 20 bytes: original tile, up to 12 frame tiles, target tile,
frame count, current frame) cycles texture tiles once per drawn frame: tile 92 through 92-95, 100-103, 108 (9
frames), 88 through 88-91, 96-99, 72 through 72-75, 80-83, 232 through 232-239, 84 through 84-87. So the guard
post's camp-fire boards and the vault's torches flicker at the frame rate.

**The frame clock.** Sprite animations and the discovery cinematic advance once per drawn frame, with no frame
cap; game turns run on real time (a turn when its due time has passed). So a cinematic's length in seconds is
its frame count over the achieved frame rate (about 174 frames for a building reward, 178 or so for a spell).
Object positions are extrapolated between turns from the time since the last turn.

**Reveal cursor.** There is none: hovering an enemy spy disguised as one of your own gives the same pointer as any
enemy person, with or without fighters selected.

### Alpha tables and colour classes [exe, measured]
Traced 2026-12-08; the fallback measured live. One 64 KB tint table colours every alpha effect (funnel, dust,
smoke clouds, markers, sparkles): the level's `data/al0-X.dat`. When the game cannot find that file it builds a
fallback (16 tints toward fixed colours: red, orange, yellow, green, blue, white...) and writes it to
`data/alpha.dat`. The lookup takes its base folder from the first word of the command line, so an unquoted path
with spaces makes it fail: that happens in the Wine rig (measured: `alpha.dat` rewritten at each level load), so
every gold tint measured there is rig-only.
```text
pixel of an alpha sprite: tint t, strength s -> table colour of tint t, opacity s * 15ths
drawn as alpha only when the colour class c is in -15..15 (15 counts as 0); otherwise an ordinary sprite
colour = pixel colour x the tint of class c (row c + 2 of the table)
default c = the draw class's own byte; spawners may override it
```
- Default classes: none (ordinary sprite) for most, including smoke puffs and the tumbling branch; 15 for the
  explosion and dust classes; 0 for the funnel, smoke clouds and sparkles; 7 for building damage smoke. Overrides:
  funnel and dust −2/−1/3/4/5 by the ground under them; 7/0x43 green (1); 7/0x41 −2.
- Markers: low-health sparkles, bloodlust bubbles and the hypnosis halo use class 0; shield rings use the
  tribe's own colour table.

| Effect | Rig (fallback table) | Normal (level `al0-X`, theme 0) |
|---|---|---|
| tint 2 sprites | gold #E7B33F | cream #E5DCD6 |
| funnel / dust over land | #E7B33F | brown #845F42 |
| funnel / dust over sea | #E7B33F | cyan-grey #8BBCB4 |
| sparkles | #D17D0F | #CDBDB3 |
| bloodlust bubbles | #E71900 | #E54012 |
| shield ring, blue tribe | near-black #2E2C32 | blue #2D36AA |

### Status markers over people [exe]
All drawn with the person's sprite in `draw_polygons` (0x468B3F-0x4694F2), straight from the status flags: no
effect unit. Sprites are `hfx0-0.dat` (table `[0x59DF14]`); `h` is the height of the person's current frame (VFRA
record byte +3), offsets go up the screen from the sprite's anchor; `n` is `frame_counter` (u32 0x897981).
```text
translucent = person[+0x36] & 0x40                  # whole person sprite alpha-blended (draw flag 0x5DA074 bit 3)
if own_tribe and life < max_life and not low_health and not ghost and health_bars_on:   # 0x468E1C
    health_bar(x, y - 0.75 h)                        # 0x525450, lines, not a sprite
if low_health:                                        # +0x14 bit 0x1000 (0x468EF5)
    draw hfx[1489 + n % 10] at y - 1.11 h, alpha, colour table 0x87F000; start sound 0xCF (0x48A050, mode 2)
elif person[+0x10] & 0x10: stop sound 0xCF (0x48A770)
if shielded and (timer +0xA5 >= 16 or class_counter & 2 == 0):           # +0x14 bit 0x8000 (0x469021)
    colour table = 0x87D000 + tribe_colour[tribe] << 12 (byte table 0x5A89CB, stride 5)
    for ring k in 0, 1, 2:                            # three rings, each one step behind the previous
        i = ((person[+0x24] + n) & 15 - k) & 15
        (s, f) = SHIELD_PATH[i]                       # table 0x59D9D8, 16 × (i16 sprite, i16 height × 256)
        draw hfx[s + 5k] at y - h / 8 - f × 7h / 8, alpha
if bloodlust and (timer +0xB1 >= 16 or class_counter & 2 == 0):         # +0x14 bit 0x80000 (0x4691F4)
    draw hfx[1478 + n % 10] at y - 1.11 h, alpha, colour table 0x87F000
if hypnotised:                                        # +0x10 bit 0x4000 (0x46930B)
    draw hfx[1553 + n % 11] at y - 1.25 h, alpha, colour table 0x87F000
if own_tribe and class == 1 and person[+0x7A] & 0x80:                    # selected (0x469415)
    draw hfx[53] at y - h, opaque
```
All markers are centred horizontally on the person. When zoomed (`[esp+0x3C]` set) they are scaled (0x476090,
drawn by 0x516430), otherwise drawn 1:1 (0x5162E0).

| Status | Flag | Marker | Sprites (`hfx0-0.dat`) | Above the feet | Blinks |
|---|---|---|---|---|---|
| Low health | +0x14 bit 0x1000 | white sparkles circling, plus the looping sound 0xCF | 1489-1498 (10 frames, 41 x 29) | 1.11 h | no |
| Shield | +0x14 bit 0x8000 | three rings in the tribe's colour sliding up and down the body | 1538-1552 (3 rings x 5 sizes, 32 x 16) | h/8 to h | last 15 steps (10 s) |
| Bloodlust | +0x14 bit 0x80000 | red bubbles | 1478-1487 (10 frames, 30 x 25) | 1.11 h | last 15 steps (10 s) |
| Hypnotised | +0x10 bit 0x4000 | a yellow ring turning, a halo | 1553-1563 (11 frames, 27 x 19) | 1.25 h | no |
| Invisible | +0x10 bit 0x1000 | no marker: own people drawn translucent, enemies not drawn | - | - | own, last 23 timer steps |
| Ghost | +0x10 bit 0x800 | no marker: own ghosts drawn translucent, enemy ones look normal | - | - | no |
| Selected | +0x7A bit 0x80 | yellow down arrow, own people only | 53 (9 x 7, opaque) | 1.0 h | no |

- All marker sprites are alpha sprites (`hfx0-0.dat` 1090..1499 and 1538..1592), except the arrow. Sparkles and
  rings are cream/white, bubbles red, the halo yellow at about half strength. What the colour tables do to an alpha
  sprite is open; for the shield it is the only thing that makes the rings tribe-coloured.
- `SHIELD_PATH` (index: sprite offset, height): 0: 0, 0; 1: 1, 1/8; 2: 2, 2/8; 3: 3, 3/8; 4: 4, 4/8; 5: 3, 5/8;
  6: 2, 6/8; 7: 1, 7/8; 8: 0, 1; then back down, 9: 1, 7/8 ... 15: 1, 1/8. A ring rises from the feet to the head
  over 8 frames and comes back, largest (offset 4) at mid-height; rings 0, 1, 2 are bright, medium and faint. The
  phase is offset per person by `+0x24` (probably its index), so shielded people do not move in step.
- Blinking (shield, bloodlust): the timer (+0xA5 / +0xB1, a byte) starts at `SHIELD_COUNT_X8` / `BLOODLUST_COUNT_X8`
  (0x5156F0 / 0x515690; file 180 each, exe 180 / 90) and loses 1 on the turns where `class_counter & 7 == 0`
  (0x4D3C74), the flag being cleared when it reaches 0. While it is 15..1 the marker is drawn only when
  `class_counter & 2 == 0`. `class_counter` +0x2E goes up once per turn for every active unit, just before its
  handler (`main_loop_inner` 0x4EC8B3 → 0x4ED700), so:
  - full duration 1433-1440 turns (179 steps of 8, the first one 1-8 turns after the cast): 119.4-120 s;
  - blinking for the last 15 steps, exactly 120 turns = 10 s;
  - 2 turns on, 2 off (167 ms each), 3 blinks per second, 30 blinks, in phase with the timer steps (each step is
    two full blinks) and phased per person by its `class_counter`.
- Low health (0x4D43A0, every 8 turns, person types with flag 8 at person table +0x30): life +0x6E regains the
  type's byte +0x1A while below the maximum +0x6C (when full, the last attacker +0xB0 is reset to 0xFF); the flag
  is set when `max_life / 4 >= life` (a quarter or less), cleared otherwise. Buildings use the same bit for
  something else (set in the mana distribution 0x41A7CA and hut growth 0x4055BA).
- Health bar (0x525450): a 7 x 26 px box (lines in palette 0x9A, 0x9D, 0x96) filled from the bottom with
  `24 × life / max_life` px in colour `[0x89C6F4]`, at 1:1 whatever the zoom. Only the player's damaged people,
  only while display flag 0x87CA1C bit 3 is on: player commands 100 (on) and 101 (off) in `process_cmd`
  (0x4AB4EA, 0x4AB4F6); which key sends them is not traced.
- Translucency (+0x36 bit 0x40, decided when the sprite is chosen, 0x4D41F2): a ghost of the player's tribe; an
  invisible person of the player's tribe, or any invisible person when the player's tribe has flag 0x8 at
  +0x93D (meaning not traced); other invisible people get +0x35 bit 0x10 and are not drawn. Near the end of
  invisibility the player's people flicker (0x4D3BA4): timer 14-23 toggles every 4 turns, 6-13 every 2, 0-5 every
  turn (`turn & mask`). Ghost army sets the same bit on its ghosts (0x50D84F).
- `frame_counter` is incremented once per pass of the loop at 0x4A4710 (`main_3`), not by the game turn: if that
  loop runs per rendered frame, the markers animate at the frame rate (unverified).
- The hypnotised halo lasts as long as the flag: 0x4D92B0 counts the timer +0xAC down every 8 turns, then
  recreates the person in its original tribe +0xAD; the flag is cleared at once if that tribe is gone.
