# Sound

Part of the original engine analysis ([index](README.md)).

## Low-quality sound bank codec [exe, measured]
`soundd2low.SDT` (loaded instead of `Soundd2.sdt` when the "high quality sound" option, `0x895DA8` bit
`0x4000000`, is off) stores most entries with SDT flag `0x10`. That is EA MicroTalk; the format and its
differences from the public reference decoder ([daddesio/utkencode](https://github.com/daddesio/utkencode),
public domain) are in sound.md "Low bank codec: EA MicroTalk". The exe side:

```text
bank source factory (0x570590), per entry, on the SDT flags byte (+0x1B):
  0x80 -> placeholder source        0x20 -> MPEG source (music)
  0x10 -> MicroTalk source: in memory 0x577960 (vtable 0x5949A0), streamed 0x577C30 (0x2000-byte chunks, 0x578C00)
  else -> plain PCM, WAVEFORMATEX built from the header (0x571150: channels 1 + bit 0, rate +0x18, bits +0x1A)
MicroTalk source:
  open (0x578B10): load the first byte into the LSB-first bit reader;
                   if SDT flag 0x04 is clear: stereo = read 1 bit          <- Populous extension
                   standard header (reduced bandwidth, multipulse threshold, gain table)
                   both channel states get the same header values (0x578AB0)
  pull (0x577B20): every 432 samples per channel, decode one frame per channel (0x5798E0):
                   left frame (state +0x14), then right frame (state +0xD48) from the same bit reader
                   output float -> clamped int16 (0x577AF0), channels interleaved
  end: when the reader passes the end of the entry data (0x577BF0)
```

Tables and constants are the reference decoder's, compared byte for byte: reflection coefficients `0x5EB5E8`
(64 floats), excitation codebooks `0x5EB6E8` (2 x 256 bytes), pulse commands `0x5EB8E8` (29 x 12 bytes), decoder
constants `0x594D20`-`0x594D3C` (8.0, 0.001, 1.04, 0.25, 1/15, interpolation taps 0.018033 / 0.597386 /
0.114592). [measured]: all 414 non-empty `0x10` entries decode with the reference decoder plus the two
differences above; same-recording pairs correlate 0.95-0.99 with `Soundd2` (downsampled), durations match
(median ratio 1.01, frame padding).

The same exe also contains EA-XA ADPCM (`0x57A2D0` -> `0x57D870` mono / `0x57D9F0` stereo), used only by the
`FMV\*.tgq` movies, not by any sound bank.

## When a few sounds play [exe]
Traced 2026-12-29, static only.

**Battle cries (`0x2D`-`0x30`)**
```text
each turn, a person on an attack order still walking up to its target (not a firewarrior):
    d = distance to the target
    entry of that target in the queue (8 at most, shared by every tribe)?
        yes: latch == 0 -> entry.count += 1
             entry.nearest = min(entry.nearest, d);  latch = 16
        no, d > 0xA00 and room: entry {count 1, this person, target, d};  latch = 16
latch: a per-person counter, -1 a turn
each frame: an entry with nearest < 0x600 -> cry by count (1, 2, 3, 4 or more), from the person that
    made the entry; the entry is removed
```
- The group is whoever attacks the same target, tribes not told apart; any tribe's is heard, by distance as usual.
- No waiting time: another cry needs one attacker still beyond `0xA00` after the first. It then counts afresh, and
  those counted in the last 16 turns are not counted again.
- A group that never gets near keeps its place in the queue.

**Armageddon's crowds**
- Muster (people being brought in, then 100 turns): each tribe yells by `n`, its people already waiting at the arena
  (under 6 `0x2D`, under 18 `0x2E`, else `0x2F`; none at 0), 1 turn in `max(2, (its people - n) / 4)`: rarely at
  first, every other turn once all are there.
- Fight: 38 turns of silence, then the order to march in, with one cheer `0x30` per tribe; for the next 128 turns
  each tribe left cheers half the turns; then nothing.

**Others**
- `0x6D` page turn: a page of the side panel (or another panel of the play screen, the chat line) opened with the
  mouse during a level. A tab changed by keyboard is silent. The Encyclopaedia and the message dialog play `0x6A`.
- `0x9E` site preparation: once, as the reincarnation site's levelling effect is created.
- `0x9F` "scenery 11/12": a stone head or totem rising out of the ground or sinking into it, every 32 of its turns
  (rev/worship.md "A totem a trigger creates rises out of the ground"). Never a ground fire.
- `0x21` and `0x54`, space: the planet view, the passage into and out of it, and the star map.
