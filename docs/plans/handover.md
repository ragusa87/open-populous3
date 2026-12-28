# Handover (2026-12-28)

What the last session left open. Delete this page once it is all taken over.

## 1. Original levels with our graphics: needs an install, and the user
[open-graphics.md](open-graphics.md): the code is done (steps 1, 2, 4, 6), step 3 is not.
- **The user**, on their machine: `POP3_START=game just run levl2001.dat --open-graphics`, then a level with vehicles, one with totems and
  stone heads, one with a vault, and the tutorial. What to look for is in step 3. An agent does not shoot, record or
  pilot a run that reads the original files.
- Then a session files what is missing in `docs/todo/art.md` (step 5) and deletes the plan and its row.
- Checked so far, without any original file: a level file made up for the test, under theme numbers 8, 12, 17 and 29. It
  loads, no original art is asked for, and each gets its landscape. Real levels were never tried.
- A guess to judge there: which landscape each theme gets (`Landscape::of_theme`, one `match`).

## 2. Light and sky: needs the user's look
[light-and-sky.md](light-and-sky.md): the code is done. Left: the user's look with an install, `just profile` before and
after (not run), then delete the plan and its row.

## 3. Uncommitted on the user's machine
Ten doc files of a spec session (`light-and-sky.md` here, `docs/specs/objects.md`, six in `docs/specs/rev/`,
two in `docs/todo/`), not in this push. They answer that plan's open questions. To be committed by the user or the spec
session; a coding session stages only its own edits.

## 4. Next plans, all ready, none started
In this order unless the user says otherwise, each at its step 1:
1. [custom-levels.md](custom-levels.md): levels of our own, needed before [campaign.md](campaign.md).
   `LevelList::original_files` now says whether the install is read, which its "In the code" section needs.
2. [sound-gaps.md](sound-gaps.md): 16 sounds to wire, heard only with an install.
3. [our-sounds.md](our-sounds.md): the loader, table and catalogue; the user makes the sounds.

## Small things seen, not done
- Spell tiles: "paused" is cut to "pause" on a tile with four dots (`hud/spells.rs`, the badge). A pause mark beside
  `assets/icons/marks/gift.svg` would fit.
- For the user to decide: the Build tab's tiles in the learnt blue too, or left slate; a generated game's island is always
  the first one (`LevelList::load_current` uses the level index, not the game's seed), only its landscape is random.
