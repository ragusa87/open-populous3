# Sound backlog

Open work on sound and music. Facts, the id table and how the client plays them: [sound.md](../specs/sound.md)
("Playback in the client" lists what is wired), [sound-ids.tsv](../specs/sound-ids.tsv). Priority tier: 6 (see
[TODO.md](../../TODO.md)). Tick/remove an item in the commit that does it; add what you leave undone.

## Assets
- [ ] CC0 (or our own) sounds for `--no-original`: none sourced yet; with `--no-original` the game is silent
  (assets.md "Audio").
- [ ] The battle cries: the attack yells `0x2D`-`0x30` (fight bank, loaded) as an attack group closes on its target
  and in Armageddon's fight (sound.md "Sound id table").

## Triggers not wired (no client-side state for them yet)
- [ ] The Angel of Death's roar and wing flaps (`0xDC`, `0xDB`),
  the reincarnation site's prep and sinking pillars (`0x9E`, `0xC5`), discoveries,
  `noentry`.
- [ ] The panel's clicks left: page turn.

## Questions (docs/plans/sound-gaps.md)
- [ ] [spec] Battle cries `0x2D`-`0x30`: what makes an attack group, whose groups are heard, how often one can cry again.
  Guess: the units given one attack order together, any tribe's, once per order.
- [ ] [spec] Page turn `0x6D`: on which pages ("game mode 2" is not explained). Guess: the encyclopaedia's pages and the
  message dialog.
- [ ] [spec] Site preparation `0x9E`: once at the start, or on each turn of it. Guess: once, as the levelling starts.
- [ ] [spec] Space ambience `0x21` `0x54`: is its special view the planet view? Guess: yes.

## Guesses to replace (tagged in code and sound.md "Playback in the client")
- [ ] Work sounds every `WORK_EVERY` (8) turns instead of on their animation's sync frame: give the sim or the views
  the frame, then play on it (chop and build drop the sound if the animation changes before that frame, eat and
  drink do not).
- [ ] The cast shout as the cast starts, not at the spell's launch.
- [ ] The shield hum within 48 cells of the listener for "drawn near the camera".
- [ ] The lava loop runs to the effect's end (the original stops it once the flow stops growing).
- [ ] The ambience bed's "near the camera" as 12 cells round the look-at point, its shore weight as a share, the
  random one-shots' per-frame odds counted at 30 frames a second.
- [ ] The drums' fight intensity: scaled by the player's people engaged, calm silent (`audio_drums::fight_intensity`,
  `MELEE_ARMY`); replace by the original's attacking/in-a-melee flag, or keep and tune once heard in play.

## Playback
- [ ] The clips' own loop points (`fire`, `warloop`...), reverb (EAX "Plain" outdoors), drum loops chained without a
  frame's gap (sample-exact).
- [ ] Low bank `ambhell2*` (entries 418-423 of `soundd2low.SDT`): decoded they come out ~1.41x longer than the
  `Soundd2` entries and do not match them (sound.md "Low bank codec: EA MicroTalk"). Different recordings, or a
  header rate not the encoded one? Decode at other rates, compare by ear. Only if the low bank is ever supported.
