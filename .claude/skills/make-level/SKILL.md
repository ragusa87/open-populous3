---
name: make-level
description: Brainstorm, make, check or change a level of the game's own campaign (assets/levels, docs/campaign). Use when the user wants a new level, gives feedback after playing one, or hands back a save showing a change.
---
The design comes first: `docs/campaign/README.md` (story, order, stages) and one page per level, from
`docs/campaign/template.md`. The files of a level are made from its page. Background: docs/specs/level-format.md "Making a level".

1. **Brainstorm** with the user, one level or the whole story. Write the outcome in the design pages, no level file yet.
   Never take a map, a scenario or a text from the original's levels.
2. **Make**, once the user agrees to the page (stage "designed"):
   - one function in `crates/level-maker/src/campaign/<level>.rs`, listed in `LEVELS`, like the others there: the land with `land.rs`
     (level-format.md "Shaping the land"; what it should look like: docs/campaign/README.md "The land"), people, buildings, trees, the header's spells and buildings;
   - a computer tribe's script in a file beside it (docs/specs/ai-scripts.md "Source language", "DO commands"), given to
     `Made::script`;
   - its texts by hand in `assets/levels/<level>/lang/en.ftl` (`name`, `objective`, `briefing`, `message-<n>`), its row in
     `assets/CREDITS.md`, its line in `assets/levels/campaign.txt` when it has a place in the order;
   - a test beside the level asking `Checks` what its page needs: ways that exist, ways that must not, room to build;
   - `just make-levels`.
3. **Check** before handing over: `just test`; `just level-pictures <scratch>`, the quickest while shaping the land; then in the game, from above and at the start, looked at,
   `HEADLESS=1 AERIAL=1 SCREENSHOT=<scratch>/above.png cargo run -p game-client -- --no-original <level>`, then without `AERIAL=1`. Check that the goal
   can be reached: the land needed is there, the spells and the wood too. Then the simulated player, before and after a change to a script or
   its numbers: `cargo run --release -p level-maker --example playtest -- --seeds 3 --quiet <level>` (level-format.md "Making a level"), and `--idle`.
4. **Hand over**: the user plays it (`POP3_START=game just run <level> --no-original`) and says what to change. Note it in the page's "Tests",
   change the design first, then the code, then make and check again.
5. Repeat until the user calls it done. A change touching the story or another level also goes in the README.

**A change shown rather than said.** The user opens the level paused (`GAME_SPEED=0`), edits it with the world editor (Tab in
dev mode) and saves (F9). Compare the level and the save (`POP3_LOAD=<file>`) from above and close; for slight
heights, read both with throwaway code. Say what you understood, ask if unsure, then write it in the design and in the code's own terms
(a point of the coast moved, a crest's height), never as a list of cells. Show both from above.

**Where**: in dev mode with the grid on (G) the game writes the cell under the mouse at the bottom left; the user gives those numbers.
