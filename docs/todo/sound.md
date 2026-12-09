# Sound backlog

Open work on sound and music. Facts, the id table and how the client plays them: [sound.md](../specs/sound.md)
("Playback in the client" lists what is wired), [sound-ids.tsv](../specs/sound-ids.tsv). Priority tier: 6 (see
[TODO.md](../../TODO.md)). Tick/remove an item in the commit that does it; add what you leave undone.

## Assets
- [ ] CC0 (or our own) sounds for `--no-original`: none sourced yet; with `--no-original` the game is silent
  (assets.md "Audio").
- [ ] The fight bank `POPfightnew.SDT` (punches, swords, yells, hit grunts): its 9 fight ids of sound-ids.tsv at the
  same entry indices in that bank, required for them (sound.md "Sound ids"); then the melee moves' sounds and battle
  cries.

## Triggers not wired (no client-side state for them yet)
- [ ] A hut's birth (`0x28`, local player), a whirlwind's wood crack and branch snap (`0x12`, `0xD4`), the building
  creak (`0x34`), Firestorm's falling fireballs (`0xB3`), the volcano's rocks (`0xBC`), a fireball into the sea
  (`0x55`), the sermon voices (`0x33`, `0xBD`), the Angel of Death's roar, wing flaps and spawn voice (`0xDC`,
  `0xDB`, `0xD8`), the reincarnation site's prep and sinking pillars (`0x9E`, `0xC5`), the guard post loop (`0xC0`),
  the fight alarm (`0x23`), the soul swirls (`0xD0`, `0xD1`), the shaman's return (`0x6B`), discoveries, `noentry`.
- [ ] The panel's clicks: placement, rotate, wrong, spell/building buttons, page turn, bookmarks, message icons.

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
- [ ] Sound `0xCF` (pop3-rev-analysis.md "Alerts, group numbers and tower coverage"): the person low-health loop,
  not a building sound: plays while a person's life <= max / 4 (checked every 8 turns), with the low-health
  sparkles, stopped when it heals above; fix sound.md "Sound id table".

## Playback
- [ ] The clips' own loop points (`fire`, `warloop`...), reverb (EAX "Plain" outdoors), drum loops chained without a
  frame's gap (sample-exact).
- [ ] Low bank `ambhell2*` (entries 418-423 of `soundd2low.SDT`): decoded they come out ~1.41x longer than the
  `Soundd2` entries and do not match them (sound.md "Low bank codec: EA MicroTalk"). Different recordings, or a
  header rate not the encoded one? Decode at other rates, compare by ear. Only if the low bank is ever supported.
