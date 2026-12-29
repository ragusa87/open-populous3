# Handover (2026-12-29)

What the last session left open. Delete this page once it is all taken over. Every plan is as far as it goes without the
user (stages: [README.md](README.md)); what an agent can still do alone is in the backlog ([TODO.md](../../TODO.md)).

## 1. With an install: the user's look
An agent does not shoot, record or pilot a run that reads the original files.
- [open-graphics.md](open-graphics.md) step 3: `POP3_START=game just run levl2001.dat --open-graphics`, then a level with
  vehicles, one with totems and stone heads, one with a vault, and the tutorial. Then a session files what is missing in
  `docs/todo/art.md` (step 5) and deletes the plan. To judge there, a guess: which landscape each theme gets
  (`Landscape::of_theme`).
- [light-and-sky.md](light-and-sky.md): the look, then delete the plan and its row.
- [campaign.md](campaign.md) step 3: the trends of the original's levels, then the brainstorm of the story (step 4).
- The sounds wired from the original's files were never heard by the session that wired them.

## 2. Without an install
- [custom-levels.md](custom-levels.md) step 7: play Two shores from start to end (`just run two-shores --no-original`).
- [our-sounds.md](our-sounds.md) step 6: a first sound put in by the instructions alone.
- Our new art, never seen by the user: totems, stones, vehicles, petals, the angel, plants, footprints, a breaking winged
  totem and flying boat, the main menu's Continue, the encyclopaedia's bars and icons.
- Seen by tests only, not in play: the guard's hop, a wreck's debris, the turn of a script's zoom, message icons pushing
  each other.

## 3. For the user to decide
- "Lighter character sprites" ([README.md](README.md) "Notes"): the style.
- The Build tab's tiles in the learnt blue too, or left slate.
- "Random island" is always the same island (`LevelList::load_current` uses the level index, not the game's seed), only its
  landscape is random.
- Whether the minimap shows buildings as icons.
