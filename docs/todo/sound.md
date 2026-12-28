# Sound backlog

Open work on sound and music. Facts, the id table and how the client plays them: [sound.md](../specs/sound.md)
("Playback in the client" lists what is wired), [sound-ids.tsv](../specs/sound-ids.tsv). Priority tier: 6 (see
[TODO.md](../../TODO.md)). Tick/remove an item in the commit that does it; add what you leave undone.

## Assets
- [ ] Our own sounds for `--no-original`: none yet, so it is silent; `just sprites` lists the missing ones in
  `target/audio.html` (sound.md "Adding a sound").
- [ ] The drums without an install: none can be added yet (`audio_ours.rs` reads no drum bank).

## Moments not wired
Sounds we have, at moments the original also plays them (sound.md "Sound id table"), found by reading its "Use" column
against our code on 2026-12-28:
- [ ] `0x22`: Armageddon's start sweeping the wildmen and angels off the map.
- [ ] `0x2C`, besides drowning and whirlwinds: a volcano's fireball and lava going into the sea.
- [ ] `0x6A`: a move order given, a building switched on or off, a queued order's target (only the shaman's cast, menus, messages
  and the Encyclopaedia click today).
- [ ] `0x71`, `0x72`: the sparkle swirl of a discovery that is neither a spell nor a building, once it is drawn; `0x70` for
  those too (only spells and buildings leave a `Discovery` behind).
- [ ] `0x9F`: a building or a burnt-out ground fire sinking, every 32 turns.
- [ ] `0xA2`: a tribe eliminated, twice, flat.
- [ ] `0xAF`, `0xB0`: Armageddon starting, its arena taking shape.
- [ ] `0xB2`: a firewarrior's bolt hitting; an Angel of Death appearing, and leaving (flat).
- [ ] `0xC5`: a gone-out tribe's reincarnation pillars sinking.
- [ ] `0xE1`: its advisor message (text 603) with it.
- [ ] The angel's roar puffs smoke from its mouth each turn (`Angel::roar`, `angel_of_death::Mouth`; rev/angel-of-death.md
  "Visuals").
- [ ] Human check with an install: the sounds wired on 2026-12-28 (sound.md "Playback in the client": battle cries, crowds,
  chant, wood, discovery, refused move, site, pages, planet view, the angel's roar and wings).

## Questions
- [ ] [spec] Battle cries `0x2D`-`0x30`: what makes an attack group, whose groups are heard, how often one can cry again.
  Guess: a tribe's people attacking the same target, any tribe's, once until it has been far again. Also the odds of a
  tribe's yell while Armageddon is fought (guess: 1 turn in 16), and which phase its `0x30` cheer is in.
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
