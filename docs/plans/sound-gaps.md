# Sounds the original plays and our code never asks for

**Status (2026-12-27):** ready, nothing done yet. Next: step 1.

## Context
Of the original's 229 sound ids, it plays 190 and our cues (`audio_load::cues()`) ask for 169 of those. The other 21 are
gaps: 2 have no sample (nothing to do), 19 do. They are missing with an install too, so closing them is heard at once
there. Making sounds of our own is another plan, [our-sounds.md](our-sounds.md): neither waits for the other.

## The gaps
From sound.md "Sound id table" (its "Use" column is the rule to implement). **No spec session
is needed to start**: 16 are closed here, the 4 questions below only refine guesses.

| Ids | Sound | Known enough? |
|---|---|---|
| `0x0B` | wood dropped, once per 100 wood | yes (also rev/people.md, rev/combat.md) |
| `0x52` | people chanting at a totem or head | yes: whoever prays, not the shaman, when it has no other sound |
| `0x70` | a discovery claimed | yes (rev/worship.md) |
| `0x72` | the swirl arriving: mana discoveries, the shaman's soul | yes, where ours draws that swirl; stopped when it ends |
| `0xE1` `0xE2` | a move refused, the shaman's own line | yes (rev/people.md, state 33: our `Action::Stranded`) |
| `0xDB` | the angel's wing flap, once per wing loop | yes, on our wing loop's rate (itself a guess) |
| `0xDC` | the angel's roar | when: yes (rev/angel-of-death.md); needs the roar itself in game-core first |
| `0x2D`-`0x2F`, `0x30` | battle cries by group of 1, 2, 3, 4 or more | mostly: **question 1** |
| `0x6D` | page turn | mostly: **question 2** |
| `0x9E` | the reincarnation site's ground being prepared | mostly: **question 3** |
| `0x21` `0x54` | space ambience | the rule yes, which view it is no: **question 4** |
| `0x75` `0x8B` | burn's shouts | left out: burn cannot be cast |
| `0xE0` | a player joins the lobby | left out until there is a lobby (multiplayer) |

## Questions for a spec session
Filed as `[spec]` items in docs/todo/sound.md. Each with the guess used until it is answered, tagged as such in the code:
1. Battle cries: what makes an attack group, whose groups are heard, how often it can cry again. Guess: the units
  given one attack order together, any tribe's, once per order.
2. Page turn: which pages, as "game mode 2" is not explained. Guess: the encyclopaedia's pages and the message dialog.
3. Site preparation: once at the start, or on each turn of it. Guess: once, as the levelling starts.
4. The special view: is it the planet view? Guess: yes.

## Steps
One commit per family. Each sound is a `SoundCue`, its line in `cues()`, and what sends it (`audio_world.rs`,
`audio_cues.rs`, `audio_ambience.rs`), with a test beside it. Each commit removes what it closes from docs/todo/sound.md and
updates sound.md "Playback in the client".
- [ ] 1. A test holding the list of gaps, each with its reason: the ids the original plays with a sample and `cues()`
  lacks must be exactly that list, so a gap is never silent. Each step below shortens it.
- [ ] 2. Wood dropped, the prayer chant.
- [ ] 3. Discovery claimed, the swirl's arrival, the refused move.
- [ ] 4. The angel's wing flap; then its roar, whose state in game-core is its own commit.
- [ ] 5. Battle cries: attack groups, then victory and Armageddon's crowd.
- [ ] 6. Page turn, site preparation, space ambience.
- [ ] 7. The moments: a used id can still miss some of the moments the original plays it at, which comparing ids does not
  show. Read the "Use" of the 169 against our code and list what we miss in docs/todo/sound.md. Closing those is
  backlog work, not part of this plan.
- [ ] 8. The user listens to it with an install (none in a cloud session, where `--debug-audio` only logs the requests).
  Then delete this plan and its row in README.md.
