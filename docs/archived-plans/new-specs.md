# Plan: the 2026-12-23 spec drop (52 backlog items)

> **Archived 2026-12-23**: done, read as history, not current state. Every item was implemented in its own commit
> (from `c0fc45ba` to `92d16558`, after the spec commit `2cd0d1b8`) or left in its backlog file with its note: the
> burning building's fire points (needs a `shapes.dat` parser), the shaman aboard casting and the guard post ring
> (live checks first), natives tasks 1, 3, 5 and 15 (a `[spec]` question), the bonus objectives' human check with an
> install. The behaviour is in the specs each commit names (ai-scripts.md, savegame.md, spells.md,
> ui-and-editor.md, shortcuts.md, ...).

**Status (2026-12-23):** done; the open boxes below were left in their backlog files.

The spec commit `2cd0d1b8` added 52 implementation items to `docs/todo/*.md`. Each item's own text in its backlog
file is the task (with its `rev/` section); this plan only orders them. One commit per item: code, tests, the
matching `docs/specs/*.md`, the backlog line removed, and the tick here. Items that turn out larger than a sitting or
need a live check stay in the backlog with a note, and are ticked here as "left".

## A. Contained rules and numbers
- [x] combat.md: the shaman's priest look while hacking: she now also looks between hacking spots.
- [x] spells.md: Flatten's sparkle ring turn 91/2048 (`sparkles::RING_TURN`).
- [x] spells.md: a whirlwind's dissipating segments drawn 90 lower.
- [x] spells.md: ground fire lengths and sources (24 Lightning, 22 Firestorm, none on a bare burn cell).
- [x] terrain.md: flat land's blend (1 above sea level, not 0).
- [x] campfire.md: guard post scatter.
- [x] ui.md: game speed steps x1..x5 with dev mode off, none in the tutorial.
- [x] ui.md: tower coverage radius and who answers a call to arms.
- [x] buildings.md: levelling jump timing.
- [x] tick.md: side-step timing.
- [x] ui.md: `\` follow.
- [x] ui.md: an alert icon's tribe colour bar.
- [x] ui.md: deleted alert places.

## B. Buildings, huts and vehicles
- [x] buildings.md: a refused plan's message only after a refused click.
- [x] buildings.md: the bred brave's star at the door.
- [x] buildings.md: hut pre-gathering (wood dropped at the door, search order).
- [x] buildings.md: the levelling's two flags.
- [ ] buildings.md: burning building's fires from the shape file. Left for now: needs a `shapes.dat` parser, the
  building model's shape base from `objs0` (+0x2C) and both loaded into the simulation (`GameMap::load_original`).
- [x] units.md: vehicle huts' idle crew point.
- [ ] units.md: a shaman aboard casting out of range. Left: its backlog item asks for a live check first (the
  boat's stop at the shore).
- [ ] campfire.md: guard post ring controller. Left: its backlog item asks for a live check of the radius first.

## C. Computer player
- [x] ai.md: worker picks (nearest by wrapped Manhattan, availability tiers).
- [x] ai.md: builders, 2 nearest per site, topped up.
- [x] buildings.md: a computer tribe's building spot (spiral from home).
- [x] ai.md: the four `STATE_*` switches of native tasks 1, 3, 5, 15: turned into a `[spec]` question (the tasks
  are not traced, ours runs none).
- [x] ai.md: `SEND_ALL_PEOPLE_TO_MARKER`'s spiral.
- [x] ai.md: get-wildmen start check.
- [x] ai.md: drum tower garrison.
- [x] ai.md: `PUT_PERSON_IN_DT`.
- [x] ai.md: `ATTACK`'s gathering.
- [x] ai.md: `ATTACK`'s `damage` as a kill score.
- [x] ai.md: `SET_ATTACK_VARIABLE`'s later codes.
- [x] ai.md: `ATTACK_BY_BOAT`/`_BALLOON` (two items).
- [x] ai.md: `STATE_BUILD_VEHICLE`.
- [x] ai.md: `VEHICLE_PATROL` (two items).
- [x] ai.md: `STATE_FETCH_LOST_VEHICLE` (the ferry by a crewed vehicle not done: its passenger orders are an open question).
- [x] ai.md: `STATE_FETCH_FAR_VEHICLE`.
- [x] ai.md: `flyby::tooltip_at`.

## D. Spells
- [x] spells.md: a spell's target person carried in the cast command.
- [x] spells.md: Earthquake's sink, half the disc.
- [x] spells.md: Angel of Death's spark globe.
- [x] worship.md: a discovery's flying glyph untinted, Shield and Bloodlust glyphs.

## E. Economy and campaign
- [x] mana.md: starting charges and spells per tribe.
- [x] menu.md: campaign ability carry-over.
- [x] menu.md: campaign bonus objectives.
- [ ] menu.md: human check with an install (the user's, not ours). Left in the backlog.

## F. Interface
- [x] ui.md: stored groups.
- [x] ui.md: the 3D view's centre.
- [x] ui.md: encyclopaedia pictures and the site's area.
- [x] ui.md: dev toggle "Computer Player off".

## Notes
- Original data: anything read from `hfx0-0.dat`, `objectiv.dat`, `levlspc2.dat`, `cpatr` or the shape file is
  read at runtime from the install, with a `--no-original` fallback, and its row in `docs/specs/assets.md` updated.
