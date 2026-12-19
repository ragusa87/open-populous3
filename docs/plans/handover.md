# Handover: cursor, hover and auto-housing session

**Status (2026-12-18):** branch `claude/cursor-after-menu` (off `main` after PR #18), not pushed. All of it is
committed and `cargo test --workspace` passes. What is left is below; delete this file once it is done or moved to
the backlog.

## Done on the branch
- Cursor hidden in the game after the main menu: `PointerDrawnByMenu` cleared on leaving the menu
  (`menu/original_view.rs`).
- `just cursor-debug` also logs the pointer lock check's switches and each hover change.
- `just pilot` + `tools/pilot.py` + `crates/game-client/src/control.rs`: the windowed game in a headless mutter,
  driven with a player's inputs over local TCP (`--control`). `--no-original` only: `shot` refuses a run reading the original
  files (AGENTS.md "Commands").
- Hover: a model whose view is hidden, or that the ground (a hill, the planet's curve) hides from the cursor, is
  not hovered (`hover.rs`, `grounded::ground_hit`).
- An open message dialog is hidden under the pause menu, back on Resume (`messages/view.rs::dialog_shown`).
- Auto-housing as the original (huts-and-training.md rule 3): the hut's door pull for every tribe
  (`GameMap::tend_hut_doors`), the brave's own search for computer tribes only (`tend_auto_housing`).

## Left
- [ ] User report not reproduced: on level 1 the building and totem tooltips were gone. Every pilot run showed them.
  Possibly the opening flyby moving the camera away under a still pointer. Ask the user to retry on this branch, and
  if it happens, to send `just cursor-debug`'s output.
- [ ] One capture right after zooming in from the globe showed no cursor; 14 later ones did. Unreproduced: watch for it.
- [ ] Door pull acceptance check (docs/specs/huts-and-training.md rule 3): on level 1 with no input, the six braves at
  the reincarnation site stay out, and a brave standing still by a hut's door goes in after 17 to 32 idle turns.
  Original level: the user checks it (no captures of original runs). The same can be checked on a generated map
  with `just pilot` (no input, a brave by a hut's door).
- [ ] Confirmations (Yes/No pages) remember the last answer by design (`menu/nav.rs` test
  `quitting_leaving_and_restarting_are_confirmed`). The user may prefer them to always open on Yes: ask before
  changing.
- [ ] Push the branch and open a PR when the user asks.
