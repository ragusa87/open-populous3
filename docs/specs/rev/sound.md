# Sound bank codec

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
