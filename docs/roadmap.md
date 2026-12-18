# Roadmap

Status of each feature area, grouped by the same priority tiers as [TODO.md](../TODO.md) (an index into the
per-topic backlogs in [todo/](todo/), which have the full, current task breakdown — this page is the overview).
Last checked against the code: 2026-12-05. `docs/specs/*.md` has the per-area design and
trace notes.

- **Done**: implemented and matching the original as far as traced, or not applicable (e.g. our own UX).
- **Partial**: the core mechanic works; gaps, placeholders or known disparities remain.
- **Todo**: not implemented, or only scaffolding/parsing exists.

## Priority 1 — core gameplay correctness

| Area | Status | Notes |
|---|---|---|
| Combat | Partial | Melee, Challenge, Sermon, blast push/flight and physics traced and implemented. Sermons, firebolts (line of fire, vehicles, trail), the no-shove option and per-kind death art done. Open: fight poses in the CC0 sheets, the shaman's own conversion look (a spec question). See [combat.md](specs/combat.md), [todo/combat.md](todo/combat.md). |
| The tick / coordinators | Partial | Coordinator infrastructure (fights, sermons, formations, patrols) and the traced tick rhythms done. Open: the order model's primary/secondary slots, world views keyed by id rather than index, burning-building edge cases, the formation leader and joining slot (spec). See [coordinators.md](specs/coordinators.md), [architecture.md](architecture.md) "The tick", [todo/tick.md](todo/tick.md). |
| Units | Partial | Every kind has its own behaviour: braves gather and build, warriors fight, preachers convert, firewarriors throw, spies disguise and (computer tribes only, as in the original) set fires; training works. Open: vehicles (hull on slopes, group boarding, boat explosion, shaman in a vehicle), physics spin/slide, building selection, panic dropping plans, wildmen leftovers. See [units.md](specs/units.md), [vehicles.md](specs/vehicles.md), [todo/units.md](todo/units.md). |
| Poses / animations | Partial | With the original files, fight (strike/trade/kick/reel/shoved/taunts), wood carrying, tumbling, hammering and jumping are wired. The CC0 sheets still lack them (fallback idle/fall pose). Open with the original: the stranded and wildman death anims, helmet anims, the shaman's drowning and wand anims. See [unit-art.md](specs/unit-art.md). |
| Spells | Partial | Every spell has its core mechanic (cast, charge, mana, effect). Common gaps: the shot flying from the shaman (only Blast has one), homing and shield deflection, thrown units bouncing off buildings. Per-spell breakdown below. See [spells.md](specs/spells.md), [todo/spells.md](todo/spells.md). |
| Mana | Partial | Pool, per-follower income, even split between charging spells, training stores, HUD bar and the delayed reservoir between tribes (worship gifts, the shaman-death loss) all in. Left is mostly spec questions: whether a cast also takes from incoming mana, where odd mana goes, the advisor byte. See [spells.md](specs/spells.md) "Mana", [todo/mana.md](todo/mana.md). |
| Buildings | Partial | Construction, repair by braves, foundation collapse (uneven/flooded ground), wear, fire, explosion, vehicle and training huts implemented. Open: construction, dismantling and explosion still reveal the model by height rather than per part; the traced construction pace, idle braves joining plans and auto-housing (ours stand in); drum tower's preacher bonus; ashes and debris extras. See [buildings.md](specs/buildings.md), [todo/buildings.md](todo/buildings.md). |
| Wood / trees | Mostly done | Cutting, carrying, regrowth, burning and trees drowned by terrain changes are done. Open: whether cutting drains like burning, a brave sent to an empty tree, wood claimed across sites. See [trees.md](specs/trees.md), [todo/wood.md](todo/wood.md). |
| Praying (worship) | Partial | Pyramids (rewards to the praying tribe), totems and stone heads, contested totems, gifts, the totem's rise and the reward icon work. Open: the exhausted totem's sink timings, the rise's damage pass, an in-world prayer gauge, the generated pyramid capstone. See [worship.md](specs/worship.md), [todo/worship.md](todo/worship.md). |

### Spells, per spell

| Spell | Status | Notes |
|---|---|---|
| Blast | Partial | Push, damage, tumble physics, building damage and the fireball flying from the shaman all match the trace. Missing: the grey smoke puff. |
| Lightning | Partial | Kill, building fire, tree burn and the carbonized victim implemented; the strike does not panic survivors (settled). Missing: the 17-turn struck status, victims thrown, the shaman's own shot. |
| Whirlwind (tornado) | Partial | Funnel, steering, lifting and throwing people (hard landing), wood torn off buildings and trees, carried debris, its look (original sprites or ours). Missing: bees caught, its sounds. |
| Swarm (insect plague) | Partial | Wandering cloud, stinging, raiding and vehicle eviction implemented. Open: the 30-per-tribe/oldest-first cap, a planet view icon. |
| Invisibility | Partial | Targeting exclusion, early end on attack, own units drawn translucent and its sounds implemented. Missing: enemy invisible units hidden entirely, flicker. |
| Hypnotism | Partial | Capture, recast priority, revert-on-timeout and the "stays permanent if the original tribe is wiped out" rule are all implemented and fairly settled. |
| Firestorm | Partial | Fireball scheduling, ground-fire/building-fire impacts and the water landing (no fire on sea) implemented. |
| Ghost Army | Partial | Implemented: ghost copies of the caster's followers that fight but deal no damage and vanish, with their sounds. |
| Erode | Partial | Falloff-pass approximation implemented and judged good enough, not a full per-cell hydraulic simulation. |
| Swamp | Partial | Kill tick, contested-cell (newest wins) and the 30-per-tribe oldest-first cap implemented. Open: ending when its cells turn to sea or lava, a remove command, a planet view icon. |
| Land Bridge | Partial | Full build-over-time raise/lower effect implemented with sparkles. Missing: re-levelling or collapsing buildings caught on it. |
| Angel of Death | Partial | Implemented: the meteor fall, the flying creature hunting rivals, its 3D view. Open: the scripted approach, a few guessed heights, a map-wide rival scan, its roar. |
| Earthquake | Partial | Shake, the lava fissure and the building-shake/occupant checks implemented. Open: whether the original makes two lava flows. |
| Flatten | Partial | Disc-levelling implemented. Open: the original's real per-turn curve (ours is a guess), buildings on it not re-levelled. |
| Volcano | Partial | Extensively implemented (rumble, rising crater, building destruction, lava flow, fireballs, decorative rocks); several numbers and the rocks' launch physics are our own invented stand-ins, not traced. |
| Convert | Done | Wildman-to-brave conversion, single-shot discoveries implemented. |
| Armageddon | Partial | The arrival, arena, gathering and fight phases implemented. Open: the client presentation (flash, tint, survivor bars) and tuning its `[ours]` timings. |
| Magical Shield | Partial | Targeting/recast priority and blocking blast, lightning and firewarrior bolts all implemented; close to complete. |
| Bloodlust | Partial | Damage/defence multipliers implemented (hidden spell). Open: which levels actually grant it. |
| Teleport | Todo — sandbox only | Exists only as a dev/sandbox command for the shaman; not wired up as a real panel spell, and which original spells (including this one) we expose is undecided. |

Burn (model 1) and Raise (the editor's own terrain brush) are internal mechanics, not player-cast panel spells, and aren't tracked above.

## Priority 2 — computer players (AI) and what it needs

| Area | Status | Notes |
|---|---|---|
| Tribes | Partial | `TribeId`/`Owner` replace bare-byte owners everywhere (game-core, game-client, game-net); `Tribes` (`GameMap::tribes`) holds each present tribe's allies and computer flag, the latter loaded from the level header's `ai_scripts`. Still ad hoc on `GameMap`: colour (client-side only), mana/spell/build books (separate arrays, not folded into a `Tribe`), and the header's own "tribes playing" byte. See [todo/tribes.md](todo/tribes.md). |
| Level scripting (triggers) | Partial | Prayer triggers (types 0/3/5 with pray time, occurrence count, angel flag), library vaults, trigger targets (discoveries, effects, risen heads, teleports) and script-fired triggers work. Walk-in, timed and player-death types, inactive time, negative occurrences and type 3's delay too. Open: effect 91's leftovers, the landscape-shaping flag (spec). See [todo/triggers.md](todo/triggers.md). |
| Computer players (AI) | Partial — a first opponent plays | `game-core/src/ai.rs`'s native engine runs a priority sweep for each computer tribe (construct essential buildings, train people, post defenders), a reactive base defence pulls idle fighters at an intruder, and `DO ATTACK` sends fighters at a target with its own damage-then-withdraw threshold (shaman targets only); the shaman auto-casts her own `SET_SPELL_ENTRY` spells. `ai_script.rs` wires `STATE_*`/`INT_ATTR_*`, `SET_DRUM_TOWER_POS`/`BUILD_DRUM_TOWER`, `TRAIN_PEOPLE_NOW`, `ATTACK`, `SET_SPELL_ENTRY`, the level-event gifts/outcome/timer commands and a handful of queries to it. Flybys, reincarnation on/off, level messages, dialogs, the input lock, the marker queries, the marker guard groups (`ai_guard.rs`) and the preach, convert and send-all marker commands are wired too. Its shaman is stationed by `STATE_SPELL_DEFENCE` (`ai_station.rs`). An attack force gathers at the drum tower or site first (`ai_muster.rs`). Still missing: garrison/vehicle tasks, the idle stand at the drum tower. See [ai-scripts.md](specs/ai-scripts.md), [todo/ai.md](todo/ai.md). |

## Priority 3 — remaining fidelity and content

| Area | Status | Notes |
|---|---|---|
| Terrain / world engine | Partial | Original levels parse and render: wrapping heightmap, curved "planet" mesh, theme-accurate ground textures, dirty-rect re-bakes. Known disparities still to address: projection, cell/selection highlighting, beatbox and flyleaf effects. Fog of war implemented ([fog-of-war.md](specs/fog-of-war.md)). See [terrain.md](specs/terrain.md), [terrain-textures.md](specs/terrain-textures.md), [todo/terrain.md](todo/terrain.md). |
| Winning and losing | Done (core) | Automatic elimination/outcome detection, script-triggered win/lose and timers, victory/defeat screen, end-of-match freeze and winner's shield all implemented. Open: the local player is hardcoded to Blue. |
| Things and level data | Partial | Things, triggers, markers, the start camera and fog of war are in; the original's texts load for tooltips and messages. Open: level names from the texts, our own translatable texts, object face shading, the no-access squares, the guest-spell and reincarnation-time flags. See [level-format.md](specs/level-format.md), [objects.md](specs/objects.md), [todo/level-data.md](todo/level-data.md). |

## Priority 4 — presentation and UX polish

| Area | Status | Notes |
|---|---|---|
| UI and editor | Partial | HUD tabs and UX flows (build/spell panels, editor brushes) are implemented. The original panel (with an install) and our own look both exist; level messages (icons and dialog, both looks) and the Build tab's "?" are in; the planet view draws its marks (person shapes, icons, footprints, towers' discs, fight swords) on the original's globe (its projection, light, spin and transition) over a starfield. Open: the game's own alerts (nothing raises them yet), the encyclopaedia, CC0 building icons, several original shortcuts. See [ui-and-editor.md](specs/ui-and-editor.md). |
| Tooltips | Partial | Core hover tooltips exist; coverage against the original is incomplete. See [tooltips.md](specs/tooltips.md). |
| Menu and sandboxes | Partial | Main menu in the original look with an install (ours without), the campaign level page, the tutorial (its own entry, first-run prompt, pause menu and traced rules), save/load and per-feature sandboxes (walk/units/buildings/worship/spells/vehicles/bridge/whirlwind). A Credits page and the traced campaign branches. Open: the in-game slider set, the star map, the campaign bonus flags, autosave/delete. See [todo/menu.md](todo/menu.md). |
| Camp fire | Partial | The original's guard post: placing it (its rule, the scatter), guards standing on its ring, Ctrl-chained posts, its age, cap, smoke, sound, tooltip, and only its tribe seeing it. Open: the hover cursor, the vault's torches, its ring radius and scatter distance (spec questions). See [buildings.md](specs/buildings.md) "Camp fire", [todo/campfire.md](todo/campfire.md). |

## Priority 5 — performance and engine infrastructure

| Area | Status | Notes |
|---|---|---|
| Effects (VFX) | Partial, mostly de-prioritized | Construction, vehicle and status visuals exist. Most spell and combat effects have a view (lightning, whirlwind, explosions, smoke, firebolts, fireballs, sparkles, dust), many drawn with the original's alpha sprites; the full per-effect frame mapping is still open. See [sprites.md](specs/sprites.md). |
| Performance (60 fps) | Partial, ongoing | Dirty-rect terrain rebakes, a shared unit sprite atlas, change-only transform writes and incremental loading landed. Open: unit sprite batching, a release-build measurement. See [todo/performance.md](todo/performance.md). |

## Priority 6 — `--no-original` asset completeness (copyright safety)

De-prioritized: lower priority than the gameplay/content/UX tiers above, since `--no-original` mode already
runs, just with some original-only art/audio left.

| Area | Status | Notes |
|---|---|---|
| Sound | Partial | With an install: the original music, drums and sound effects load and play (mixer channels, positional falloff, Audio page, saved settings), many game events wired. Missing: the fight sound bank, the remaining events, and any CC0 sound for `--no-original` (silent today). See [sound.md](specs/sound.md), [todo/sound.md](todo/sound.md). |
| Non-original (CC0) assets | Partial, de-prioritized | Generated building kit, textures, and CC0 trees/unit sheets ship. Without an install: no sound, placeholder sky, wildmen, vehicles, reincarnation site and ritual scenery, no building icons, 6 spell icons missing, no plants. See [assets.md](specs/assets.md) (each family in both modes), [todo/art.md](todo/art.md). |
| Original sprites / blending | Partial | Alpha sprite table and the ghost (see-through) table decoded and blended on GPU; the per-effect frame mapping is still open. See [sprites.md](specs/sprites.md). |

## Priority 7 — multiplayer

Lowest priority: the lockstep codec already works in tests with no UI or dependents yet, and multiplayer
only matters once the single-player game above it is in better shape.

| Area | Status | Notes |
|---|---|---|
| Multiplayer | Todo — skeleton only | Lockstep wire codec and a TCP round-trip test exist, single-player only. A game-state checksum and its wire message exist but are never exchanged. No network driver, lobby/reconnect UI, synced pause/speed or chat yet. See [todo/multiplayer.md](todo/multiplayer.md). See [multiplayer.md](specs/multiplayer.md). |

## Next

See [TODO.md](../TODO.md) and the backlogs in [todo/](todo/) for the detailed, line-by-line task list this page summarises.
