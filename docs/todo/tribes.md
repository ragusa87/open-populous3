# Tribes backlog

Open work on tribes (`TribeId`/`Owner`, `game_core::tribes::Tribes`). Facts and traced behaviour:
[level-format.md](../specs/level-format.md) "`.hdr`" and "Tribes in play", [outcome.md](../specs/outcome.md) "Tribes
and alliances". Priority tier: 2 (see [TODO.md](../../TODO.md)). Tick/remove an item in the commit that does it; add
what you leave undone.

- [ ] Header byte 88 (pop3-rev-analysis.md "Level header tribes, level 54 and level names"): N makes tribes 0..N-1
  active (no gaps), loads N-1 opponent scripts and drops every thing owned by a tribe >= N at load; the win check
  covers 1..N-1. Level 1: yellow is not in play. Apply in `site::sites_from_level`, the `Tribes` roster and
  `GameMap::load_original`.
- [ ] Tribe colour into the engine: it still lives in the client (`sites::tribe_color`, taking `impl Into<Owner>`);
  `procedural::tribe_rgb` and the sprite-recolouring helpers (shapes/frames/original_anim/sheets) still take a
  plain `u8` index. Low value until something feeds them an `Owner`/`TribeId`.
- [ ] Fold `GameMap::mana`/`spell_books`/`build_books` (separate `[T; TRIBES]` arrays) into a `Tribe` struct
  alongside `computer`/allies.
