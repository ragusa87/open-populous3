# Tribes backlog

Open work on tribes (`TribeId`/`Owner`, `game_core::tribes::Tribes`). Facts and traced behaviour:
[level-format.md](../specs/level-format.md) "`.hdr`" and "Tribes in play", [outcome.md](../specs/outcome.md) "Tribes
and alliances". Priority tier: 2 (see [TODO.md](../../TODO.md)). Tick/remove an item in the commit that does it; add
what you leave undone.

- [ ] [spec] Header byte 88 (number of tribes: 1v1, 1v1v1, 2v1...): which owner slots it selects, and which tribes
  the original instantiates from it. Today `site::sites_from_level` and the `Tribes` roster take every owner with a
  shaman thing, whatever byte 88 says (level 1 reads 2 but has 3 non-zero AI scripts); then apply it in
  `GameMap::load_original` ([level-format.md](../specs/level-format.md) "Tribes in play").
- [ ] Tribe colour into the engine: it still lives in the client (`sites::tribe_color`, taking `impl Into<Owner>`);
  `procedural::tribe_rgb` and the sprite-recolouring helpers (shapes/frames/original_anim/sheets) still take a
  plain `u8` index. Low value until something feeds them an `Owner`/`TribeId`.
- [ ] Fold `GameMap::mana`/`spell_books`/`build_books` (separate `[T; TRIBES]` arrays) into a `Tribe` struct
  alongside `computer`/allies.
