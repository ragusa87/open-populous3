# TODO

What is left to implement, by priority tier (the same tiers as [docs/roadmap.md](docs/roadmap.md), which has each
area's status). One line per topic; the tasks themselves are in its backlog file under [docs/todo/](docs/todo/),
the facts behind them in [docs/specs/](docs/specs/). `[spec]` items wait on a spec session (reverse engineering
or a live check of the original), not on code. AGENTS.md "Where things go" has the rules.

A tier is a priority ordering, not a gate: later tiers (especially 4 and 6) can and should progress in parallel.
Re-group as priorities shift.

## Priority 1 — core gameplay correctness
What a match plays through today. Bugs and gaps here are the most visible, and the other tiers build on them (the
AI drives units through the same orders and coordinators as a human; the content tier dresses up the same spells
and buildings).

- [Combat](docs/todo/combat.md): joining a fight that is only starting, sermon timing from `constant.dat`, the
  no-shove option, firebolt gaps (line of fire, vehicles, the shaman's half life), hit/death anims, CC0 fight poses.
- [The tick](docs/todo/tick.md): the order model's slots and patrol leftovers, formation guesses, burning-building
  edge cases, fire sound and stats, world views keyed by id.
- [Units](docs/todo/units.md): panic forgetting plans, settling/wildmen/spies leftovers, physics (air spin, ground
  slide), vehicle extras, replanning on route changes only, building selection, unidentified anims, CC0 clips.
- [Spells](docs/todo/spells.md): every spell as a shot (homing, shield deflection), Lightning's struck status,
  thrown units bouncing off buildings, Angel of Death leftovers, Armageddon's client and tuning, Volcano fireballs,
  Swamp's end, Whirlwind leftovers, Flatten/Land Bridge looks.
- [Mana](docs/todo/mana.md): mostly `[spec]`: a cast's cost from incoming mana, odd mana, training stores, the
  advisor byte.
- [Buildings](docs/todo/buildings.md): the traced construction pace and idle braves joining plans, units trapped
  behind a sealed door, per-part generated kit, auto-housing as the original, reincarnation-site leftovers,
  atlantis effects, ashes and debris polish.
- [Wood](docs/todo/wood.md): the chop drain, empty-tree orders, trees as walking obstacles, wood-on-ground hover.
- [Worship](docs/todo/worship.md): prisons, the exhausted totem's sink timings, gift effects not handled yet, the
  vault's ground light, an in-world prayer gauge, discovery cinematic leftovers.

## Priority 2 — computer players (AI) and what it needs
The biggest remaining system, and the one that turns this into a single-player game. After priority 1 on purpose:
scripts invoke spells, buildings and unit actions through the same orders and coordinators, so an interpreter
built against incomplete systems means rework. Tribes and level triggers are its direct prerequisites.

- [Tribes](docs/todo/tribes.md): header byte 88, the tribe colour into the engine, the books folded into `Tribe`.
- [Level triggers](docs/todo/triggers.md): the walk-in, timed and death types, level 5's countdown.
- [Computer players](docs/todo/ai.md): default training preferences, marker guard/patrol groups, shaman orders, the
  drum-tower muster, AI repair, unread script states and commands, flyby timing, the rest of `constant.dat`.

## Priority 3 — remaining fidelity and content
Level and world correctness that is mostly stable already rather than blocking anything above.

- [Terrain](docs/todo/terrain.md): curvature in the vertex shader, shading and cliff leftovers, lava and fade
  stand-ins, the sky, the sea checked against an install.
- [Winning and losing](docs/todo/outcome.md): the local player hardcoded to Blue, the remaining alliance rules.
- [Things and level data](docs/todo/level-data.md): level flags, no-access squares, fog of war details, object face
  shading, level names, translatable texts.

## Priority 4 — presentation and UX polish
Additive and mostly independent of the tiers above: chip away at these alongside anything else.

- [UI and editor](docs/todo/ui.md): the game's own alerts, encyclopaedia, minimap marks, the planet view's globe and enemy towers' discs, original panel
  and keymap leftovers, editor save and smooth brush.
- [Tooltips](docs/todo/tooltips.md): a query for people, an in-game check of two rows.
- [Menu and sandboxes](docs/todo/menu.md): the original menu look, star map, credits, the tutorial's first-run
  prompt and rechecks, saved-game leftovers, more sandboxes.
- [Camp fire](docs/todo/campfire.md): hover and tooltip; its purpose and the guard-post torches are `[spec]`.

## Priority 5 — performance
Nothing else waits on it and it pays off only once there is more to render and simulate at once.

- [Performance](docs/todo/performance.md): unit sprite instancing, per-frame image prep, terrain rebuilt on camera
  moves, marker slots, whole-world respawns, a release-build measurement.

## Priority 6 — `--no-original` asset completeness (copyright safety)
AGENTS.md's bar is that everything shippable works with `--no-original`; [assets.md](docs/specs/assets.md) has
each asset family's status in both modes. Independent of the other tiers, so it can run in parallel.

- [Sound](docs/todo/sound.md): CC0 audio (silent without an install today), the fight bank, unwired events.
- [Art](docs/todo/art.md): building and 6 spell icons, ritual scenery, vehicles, worker clips, the effect sprite
  frame mapping.

## Priority 7 — multiplayer
The lockstep codec already works in tests; multiplayer matters once the single-player game is in better shape.

- [Multiplayer](docs/todo/multiplayer.md): network driver, checksum exchange, host/join lobby, pause and speed as
  commands, chat.

## Tooling
- [Tooling](docs/todo/tooling.md): `[spec]` d7vk for live checks of the original.
