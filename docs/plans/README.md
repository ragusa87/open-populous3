# Plans and ideas

Every plan and its stage: **idea → discussed → ready → in progress** (rules: AGENTS.md "Plans"). Only a **ready** plan
is implemented. Small tasks are not here but in the backlog ([TODO.md](../../TODO.md)).

| Plan | Stage | Next, or waiting on |
|---|---|---|
| [Spell tiles coloured by state](spell-tile-colours.md) | ready | step 1 |
| [Original levels with our graphics](open-graphics.md) | ready | step 1, once the user's uncommitted work has landed |
| [Saves that keep loading](savegame-compat.md) | ready | built just before v1 |
| [Custom levels with their own texts](custom-levels.md) | ready | step 1 |
| [Sounds the original plays and ours does not](sound-gaps.md) | ready | step 1 |
| [Our own sounds, and their catalogue](our-sounds.md) | ready | step 1 |
| Asset catalogue: sprites, animations, models | discussed | after the sounds, with the same method |
| [Our own campaign](campaign.md), levels made with AI | ready | custom levels first, then its "Order of work" |
| The original's star map, to pick a level | idea | a spec session (2 `[spec]` items in [menu.md](../todo/menu.md)) |
| [Light as the original, a sky of our own](light-and-sky.md) | ready | step 1 of either part |

## Notes
What is settled for those without a file yet.

- **Asset catalogue**: extend `just sprites` (`tools/sprite_catalog.py`): each original item beside ours, only what our
  code uses to be made (what the original uses and ours does not is a gap in our code, listed apart), done / missing / not needed, both playable in the page. A committed table (numbers, our names and paths
  only) maps one to the other. Order: sounds ([our-sounds.md](our-sounds.md)),
  icons and sprites, unit animations, 3D models.
  The page only reads: it saves nothing. The user makes a sound, a session puts it in the repository and wires it, and the
  next generation of the page shows it as done. The steps for that are written down once (a "how to add a sound"
  section, and a skill pointing to it), with a check that fails when a file, its table row or its credit is missing.
- **Star map** (with an install only; already in [menu.md](../todo/menu.md) "Menus"): the solar system opened by New Game.
  Known (rev/levels.md "Campaign progress", rev/menus.md): which levels show and can be clicked, the 3 kinds of planet icon and
  their "won" variant, the bottom strip's file (`plspanel.spr`), the Esc menu, where the cursor lands after a level.
  Not known: which files the scene uses, where the sun and planets are, how they move and are lit, the camera, what is
  told of the chosen planet, the sounds. Custom levels are not on it: they need another way in.
