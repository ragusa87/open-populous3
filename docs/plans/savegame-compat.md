# Saves that keep loading across releases

**Status (2026-12-19):** planned, built just before v1 (nothing done yet). Next: step 1 below.

## Context
Saves are `OPSV` + `SAVE_VERSION` + postcard (`crates/game-core/src/save.rs`, `game-client/src/savegame.rs`).
Postcard is positional and unnamed: adding, removing or reordering one field anywhere in `GameMap` shifts
every later byte, so any release that touches a saved type breaks every save (version 23 now, ~one bump a week).
Policy agreed (memory, 2026-12-05; confirmed now): no compatibility before v1, required from v1. So the work
is planned now and built just before v1; v0.x saves are never read by v1.

Decision (user): a tolerant, self-describing format **plus** migration steps for breaking changes, guarded by
a test that loads a kept save from each release.

## At v1: the design
### Format
- `OPSV`, then a new format marker (`SAVE_FORMAT = 2`, u32: "self-describing") so v1 tells a v0 postcard save
  ("saved by a development version") from a damaged one.
- Body: CBOR (`ciborium`, maps with field names, enums by variant name), zstd- or deflate-compressed
  (names inflate the size; the terrain and big arrays go as byte strings via `serde_bytes` where they are
  `Vec<u8>`/arrays of u8).
- `schema: u32` inside the header, the save's migration level (replaces `SAVE_VERSION` as "what to migrate
  from"), bumped by any breaking change to a saved type.
- Header stays first and small: the listing (`decode_first`) decodes the header map alone (CBOR is a map:
  read `header` then stop, or write the header as its own CBOR item before the compressed body: simpler,
  keeps listing cheap without decompressing).

### Tolerance rules (what needs no migration)
- New field: `#[serde(default)]` (or a `default = "fn"` giving the old behaviour). A unit test per saved
  struct could enforce it later; start with the convention in AGENTS.md.
- Removed field: ignored (no `deny_unknown_fields`).
- New enum variant: fine. Field order changes: fine.
- Derived caches (`#[serde(skip)]` already for some): anything rebuildable moves to skip + `after_load`, so
  fewer saved types exist to break. Exact replay vs the old release does not matter across versions (a loaded
  old save plays on under the new rules); within one release the determinism test stays as is.

### Migrations (what does)
Rename, retype, split/merge, removed enum variant, a value whose meaning changed:
- `save::migrate(value: &mut ciborium::Value, from: u32)`: an ordered list `MIGRATIONS: &[(u32, fn(&mut Value))]`,
  each step edits the raw tree from schema n to n+1 (rename a key, convert a number, drop a variant), then the
  tree is deserialised into today's types.
- Small helpers on `Value` (`at_path`, `rename_key`, `map_each`) in `save/migrate.rs`, unit-tested.
- A semantic fix-up needing game logic goes in `GameMap::after_load` keyed on the save's schema.
- A save from a newer schema than this build: refused ("saved by a newer version").

### The guard
- `crates/game-core/tests/saves/<release>.opsave`: a save of a generated map (`GameMap::generate(seed)`, a few
  hundred ticks of scripted commands; never original data, AGENTS.md) written by each release, committed.
- Test `every_release_save_loads`: each file decodes, migrates, `after_load`s, and plays 300 ticks without
  panic; its header's level and tick match.
- Release checklist line (README or docs/releasing): add that release's fixture (`just save-fixture vX`).
- CI fails when a change breaks an old fixture without a migration: the contributor adds the step.

### Steps at v1 (each its own commit)
1. Format: CBOR + compression + header item + `SAVE_FORMAT`/`schema`, old postcard path removed; v0 saves
   refused with their own message. Tests: round trip and `continues_the_same` unchanged (save.rs tests).
2. Audit saved types: `#[serde(default)]` everywhere a later addition would land; caches to skip/rebuild.
3. Migration framework (`migrate`, helpers, tests with a hand-built old `Value`).
4. Fixture tool + first fixture (v1.0) + `every_release_save_loads`.
5. Docs: savegame.md "Versions" rewritten (format, schema, rules, migrations, fixtures); AGENTS.md rule
   "new saved field -> `#[serde(default)]`; breaking change -> bump schema + migration step + keep fixtures".

## Files
- `crates/game-core/src/save.rs` (encode/decode, `SaveError`), new `save/migrate.rs`
- `crates/game-client/src/savegame.rs` (`SaveFile`, `Header`, listing, error lines)
- `crates/game-core/Cargo.toml` (`ciborium`, compression crate; drop `postcard`)
- `docs/specs/savegame.md`, AGENTS.md, `docs/todo/menu.md` (drop its item), this plan (archive it when done)

## Verification
- At v1: `cargo test --workspace` (round trip, determinism, migration unit tests, fixture loads); a manual
  check: save in vX, build vX+1 with an added field and a renamed one + migration, F8 loads it.
- Size check: the generated-map save before/after (CBOR+compression should be close to postcard's).
