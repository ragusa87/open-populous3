# The campaign's 12 levels, made

**Status (2026-12-29):** started on the user's word ("do all campaign levels in one commit, a plan first"). Step 6 of [campaign.md](campaign.md).
The story, order and rules are in [campaign/README.md](../campaign/README.md); this plan is how the levels are made and tuned.

## Asked by the user
- All levels in one commit. The care goes into the computer tribes' scripts.
- Realistic timing and triggers: an attack comes for a reason the player can see, not only at a fixed minute.
- Difficulty rises from level to level but stays within reach of a medium player.

## The tools first
- [ ] Named places: `Made::place(name, cell)` gives a marker; a script says `@NAME` (the marker), `@NAME.xz` (its point) or `@FILE` (a shared part).
- [ ] Pyramids, totems and events (triggers) in one call each.
- [ ] A simulator, `examples/playtest.rs`: a level played without the game's window, by an idle player and by a medium one, printing each tribe's
  people, buildings, attacks and the end. The medium player is a script for blue, plus the shaman walking to the pyramids.
- [ ] Tests over every level: ways that must exist and must not, everything on dry land, nothing lost by itself.

## How the scripts are written
12 turns a second. Every tribe's script has the same parts, so that one can be read after another:
1. **Setup** (turn 0): shared states, then what the village wants: houses, trained people, towers, guards at places.
2. **Village**: grows in steps, by the clock and by what the player has: she asks for more warriors once the player has some.
3. **Attacks**, a small state machine. An attack leaves when all hold:
   - the peace is over: a first quiet time, or an event cut it short (the player took the pyramid, came near, or grew past a number);
   - she has rested since the last one, longer when it was lost (`SET_ATTACK_VARIABLE` 51), shorter when it did its damage (52);
   - she has the people for it, with some left at home; after a long wait she goes with fewer, so that a level never stays still;
   - `NAV_CHECK` finds a way.
   Each is a little larger, up to the level's most. Each has a score at which it goes home.
4. **Spells**: automatic ones near home and in attacks (`SET_SPELL_ENTRY`), the level's new spell at chosen moments (`SPELL_ATTACK`, or a
   trigger where she must not walk), with a rhythm a player can count on.
5. **Story**: opening, first use of the spell, pyramids found, last warning, end. Few messages, short.
6. **Giving up**: under 8 people with many killed, no more attacks; the end of a level is not a hunt.

## Difficulty, first guesses to check with the simulator
Turns are minutes here. "Most" is an attack's most people.

| Level | First attack | Between two | Most | A medium player wins in |
|---|---|---|---|---|
| 1 | none | - | - | 10 |
| 2 | 6 | 4 | 6 | 15-20 |
| 3 | 7 | 4 | 10 | 15-25 |
| 4 | 7 | 4 | 10 | 20-25 |
| 5 | 7 | 4 | 12 | 20-30 |
| 6 | 7 | 4 | 12 | 20-30 |
| 7 | 8 | 4 | 14 | 25-35 |
| 8 | 8 | 4 | 8, by air | 25-35 |
| 9 | 7 | 4 | 14 | 25-35 |
| 10 | 8 | 4, shared | 16 | 30-40 |
| 11 | 6 | 4, shared | 14 | 30-40 |
| 12 | 7 | 3 to 4, shared | 18 | 35-45 |

Checked: an idle player is not wiped out in the first ten minutes of any level; the medium player wins each of them; the enemies' growth does
not run away from the player's.

## Guesses standing for an open question
- The statistics of the original's levels are not there: the numbers above are ours.
- Level 5's holes ([triggers.md](../todo/triggers.md)): pits that go off once unless filled, told by a message; no smoke is shown.
- What the shield protects from ([spells.md](../todo/spells.md)): as the game does today.

## Steps
- [ ] 1. The tools above.
- [ ] 2. Each level: page, land, script, texts (English and French), then its simulation.
- [ ] 3. The numbers settled over all of them; pictures and the start of each looked at.
- [ ] 4. `campaign.txt`, credits, assets, roadmap; the facts moved to level-format.md; this plan archived or deleted.
