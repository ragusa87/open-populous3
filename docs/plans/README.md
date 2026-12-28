# Plans and ideas

Every plan and its stage: **idea → discussed → ready → in progress** (rules: AGENTS.md "Plans"). Only a **ready** plan
is implemented. Small tasks are not here but in the backlog ([TODO.md](../../TODO.md)).

| Plan | Stage | Next, or waiting on |
|---|---|---|
| [Original levels with our graphics](open-graphics.md) | in progress | the user's look at it with an install (step 3) |
| [Saves that keep loading](savegame-compat.md) | ready | built just before v1 |
| [Custom levels with their own texts](custom-levels.md) | in progress | the user playing Two shores from start to end (step 7) |
| [Our own sounds, and their catalogue](our-sounds.md) | in progress | the user's first sound, put in by the instructions alone (step 6) |
| Asset catalogue: sprites, animations, models | discussed | after the sounds, with the same method |
| [Our own campaign](campaign.md), levels made with AI | in progress | the trends of the original's levels, on the user's machine, and the brainstorm of the story (steps 3, 4) |
| The original's star map, to pick a level | idea | a spec session (2 `[spec]` items in [menu.md](../todo/menu.md)) |
| [Light as the original, a sky of our own](light-and-sky.md) | in progress | the user's look at it with an install |
| Lighter character sprites | idea | the user's choice of style (note below) |
| Community map packs | idea | custom levels, then a talk with the user |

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
- **Lighter character sprites** (`--no-original`): the characters are sprites already (`just bake-units` renders the 3D models
  into `assets/units`, built into the program; no character model is read by the game). Two things left: (1) the release
  copies all of `assets/`, so `3d/characters` (12 MB, only the baker reads it) and `units` (14 MB, a second copy) could stay out;
  (2) a look nearer to classic sprites: baked smaller than 4 x, fewer colours, an outline. The baker stays in this
  repository: its atlases, their index format and the code that reads them change together.
- **Community map packs**: play the packs made for the original, mostly multiplayer maps. Format [community], from the
  [Populous: Reincarnated forum](https://www.popre.net/forum/map-making-and-ai-scripting-f25/read-this-if-you-re-planning-on-submitting-a-map-p-t8026.html):
  a zip with each map's `.dat` and `.hdr` and a `mappack.txt`: `PACKNAME`, `PACKVERSION`, `PACKCREATOR`; per map `LEVEL` (its
  place, hexadecimal from 0), `NAME`, `DAT`, `HDR`, `CREATOR`; then pairs of `EXTRASRC` (a file of the pack, a sky for example)
  and `EXTRADST` (where it goes in the original's folder). Their matchmaker reads it, installs the pack and starts the game.
  - No licence is stated and the maps belong to their authors: the project does not distribute them. Never committed, shipped
    or put on a server of ours, and the game downloads nothing from a website.
  - Decided with the user: (1) a player downloads a pack themselves and drops it in a folder of ours; its maps appear in the
    level list. (2) In the lobby, the host's game sends the pack straight to a player who lacks it, once that player
    agrees ([multiplayer.md](../todo/multiplayer.md) "Send a missing level").
  - Untrusted files: known file types only, sizes capped, `EXTRADST` never used as a path, nothing written in the install.
  - Packs reuse the campaign's file names (`levl2001.dat`): a map is known by its pack, as custom levels by their folder.
  - Open: what a map without scripts is worth alone; whether our multiplayer needs a matchmaker of its own (theirs starts
    the original game, which ours cannot play with).
