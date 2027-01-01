# AGENTS.md

Guidance for coding agents working on this repo (Rust + Bevy 0.20 Populous-like POC).

## Licence and original data
The project must stay AGPLv3, open-sourcable as a whole. *Populous: The Beginning* belongs to Bullfrog / Electronic
Arts: its files serve only to understand how the game works (formats, rules, numbers) and to be loaded at runtime
from the user's own install.
- Never commit original data or anything reproducing it: models, textures, palettes, sprites, sounds, level
  dumps, renders or screenshots made with the original files, exported viewers. Keep such outputs in a scratch dir.
- Never quote original texts (level names, briefings, messages, UI strings) in code, tests, docs, commits or
  TODO: refer to them by their text number (docs/specs/language.md).
- Memory addresses, struct offsets and function names of the original executable stay in the analysis,
  `docs/specs/rev/` (one file per topic, `README.md` the index), only: elsewhere cite a section by file and name
  (`rev/combat.md "Fight"` [exe]).
- Never look at a screenshot or video of the original game running, for any purpose (not to check art, layout or
  behaviour either), and never ask for or fetch one. Renders of our own engine loading the user's original files
  (`just shot` with an install) are fine to check that they load right; they are never committed.
- Clean room: reverse engineering (disassembly, tracing, live memory reads, running the original) happens only in
  separate spec sessions, whose only output is the analysis (docs/specs/rev/) and its tools. A coding session never
  reads, disassembles or runs the original executable and never traces anything itself: it implements from the docs.
  A fact the docs lack becomes a `[spec]` question in the matching `docs/todo/<slug>.md` backlog file for a spec
  session (`just spec-queue` lists them all), or a guess tagged as such.
- Facts from the community tools (README "References") yes, their code no.
- Everything shippable works with `--no-original` (our own, generated or openly licensed content, our own texts).
- Assets may have any licence that lets them ship in an AGPLv3 project and be modified: CC0, CC BY 4.0, CC BY-SA 4.0, MIT,
  Apache-2.0, LGPL, GPLv3... Not "non-commercial", "no derivatives", "personal use" or no stated licence; in doubt, ask.
  Every asset has its row in `assets/CREDITS.md`, in the commit that adds it: author, licence, and its source (link) or
  how it was made (tool, script, AI, what we changed).
- `docs/specs/assets.md` is the asset inventory: one row per asset family, with its status with the original install
  and with `--no-original` side by side. Update its row in the commit that adds, replaces or removes art, sound or
  texts in either mode (a new original-only visual means a `--no-original` gap: say so in its row and add the
  task to `docs/todo/art.md` or `docs/todo/sound.md`).

## Before starting
Read `README.md`, `TODO.md` (a priority-tiered index — follow its link to the matching `docs/todo/<slug>.md` file
for the task's topic) and `docs/` (`docs/README.md`, `architecture.md`, `roadmap.md`, then the `docs/specs/*`
matching the task).
If `docs/plans/` has a plan for the task, read it too: it is the current approach and task breakdown, ahead of whatever
the matching spec still says. `docs/plans/handover.md`, when present, is the last session's open work: read it first.

## Layout
- `crates/pop3-format`: pure parsers of original game files. No Bevy, no game logic.
- `crates/game-core`: deterministic simulation (terrain, map, spell, unit, command). No Bevy, no floats in state.
- `crates/game-net`: lockstep wire codec over TCP. Depends on game-core only.
- `assets/units`: our units' atlases, made in the artwork repository (docs/specs/unit-art.md "Our units"); `crates/unit-atlas` is their index format. `crates/unit-baker` made the
  first ones from `assets/3d/characters` and is unused now (`just bake-units` writes to `target/baked-units`).
- `crates/level-maker`: our own levels as code, written into `assets/levels` (`just make-levels`; docs/specs/level-format.md "Making a level").
- `crates/game-client`: Bevy app, one plugin per concern (world, camera, hud, editor, dev).
- `docs/`: architecture, roadmap, `docs/specs/*`. Update the matching spec when behaviour changes.
- `docs/specs/rev/`: the analysis of the original executable, written by spec sessions: one file per topic, then
  `takeaways.md`, `impact.md`, `open-questions.md` and `reference.md` across topics; `README.md` lists each file's
  sections. A coding session reads it and cites it, and edits it only to fix a citation.
- `TODO.md`: priority-tiered index (same tiers as `docs/roadmap.md`), one line + link per topic, into the
  per-topic backlog files in `docs/todo/<slug>.md`. See "Where things go" below.
- `docs/todo/<slug>.md`, `docs/plans/`, `docs/archived-plans/`: backlog, plans in progress, finished plans (tracked).

## Where things go
Four kinds of document, each with one job. Don't mix them: a fact in a backlog or a plan gets lost when the item or
plan is removed.
- **Specs** (`docs/specs/*.md`, `docs/architecture.md`): *how it works*, lasting. How the original behaves (traced
  numbers and rules, citing `rev/<file>.md "Section"`), how ours does and why (`[ours]` choices, guesses tagged
  as such), resolved investigations, dead ends not worth retrying, corrections (appended, not silently rewritten).
- **Backlog** (`docs/todo/<slug>.md`, indexed by `TODO.md`): *what is left*, nothing else. One `- [ ]` line per task,
  short (what to do, where, a link to the spec section with the background). `- [ ] [spec] ...` marks a question
  waiting on a spec session (reverse engineering or a live check of the original), not on code; `just spec-queue`
  prints them all in full, the spec session's starting list. Remove the item in
  the commit that does it (moving any new fact to the spec first); no `[x]` items, no "fixed on <date>" stories.
  A backlog file starts with its topic, its spec link and its tier. When a topic's status changes (an area becomes
  done, a tier shifts), update its line in `TODO.md` and its row in `docs/roadmap.md` in the same commit.
- **Plans** (`docs/plans/<topic>.md`): *how we're doing it now*, see "Plans" below. Tracked, work in progress.
- **Archived plans** (`docs/archived-plans/<topic>.md`): finished plans worth reading again as history.

Our campaign's design (`docs/campaign/`: the story, the order, one page per level) is a fifth: what was decided for each level and why, from
which its files are made (skill `make-level`).

## Plans
A plan (`docs/plans/<topic>.md`) is the approach and step breakdown for a task too large for one sitting, so the next
session (any clone, any agent) picks up where the last one left off. It is tracked in git, but it is still working
material, not documentation: it can be terse, provisional and wrong, and it is removed when its task is done.
- `docs/plans/README.md` lists every plan and every idea for one, with its stage. The stage is written there only:
  - **idea**: a few lines in that page, no file yet. Anyone may add one.
  - **discussed**: being settled with the user; its decisions and open questions noted in that page or in a plan file.
  - **ready**: the plan file is written and the user agreed to it. Only the user moves a plan to this stage.
  - **in progress**: a session is implementing it.
  Implement a plan only once it is **ready**. Change its stage in the commit that causes it, and remove its row when
  the plan is deleted or archived. A small task needs no plan: it stays a line in `docs/todo/<slug>.md`.
- Start one before a multi-commit feature or refactor: what changes, in what order, open questions, which
  `docs/specs/*.md` and `docs/todo/<slug>.md` entries it will touch when done. Put a `**Status (date):**` line at
  the top saying what is done and what is next.
- Update it in the same commit as the step it describes (tick the step, revise the approach when reality disagrees)
  instead of letting it drift stale. A plan that no longer matches what you're doing is worse than none.
- Facts that will outlive the task (final behaviour, formats, numbers) belong in the matching `docs/specs/*.md`, not
  in the plan: move them over as each piece lands. Tasks you give up on or leave for later go to the matching
  `docs/todo/<slug>.md`, not left in the plan.
- When the task is fully done, in its last commit (or a small one right after) either:
  - **delete** the plan: the default, for a routine task whose plan was just bookkeeping; or
  - **archive** it to `docs/archived-plans/<topic>.md` when the task took real time or iteration (a multi-session
    investigation, several false starts, a bug hunt worth remembering how it was found). Before moving it:
    - Add a short header noting it's archived (resolved, read as history not current state) and pointing at the
      final outcome (commits, the spec/todo entries it fed) so a reader doesn't stop at a stale "not yet decided".
    - Make it standalone: correct (don't silently rewrite) anything it said that later turned out wrong, the same
      way the analysis (`docs/specs/rev/`) appends corrections rather than editing history away.
    - Update every tracked file that pointed at `docs/plans/<topic>.md` (`grep -rl` for the path) to the new
      location, or drop the reference, so nothing points at a path that no longer exists.
- Never leave a finished plan in `docs/plans/`: everything there is assumed to be live work.

## Build setup
Install these before the first build; a fresh container (cloud session, minimal base image, no GPU) has none of them.
- Rust stable through `rustup`, at least the `rust-version` Bevy 0.20 declares (1.97.1): `rustup update stable`.
  An older toolchain stops at once on that rust-version requirement.
- `just` (optional: every recipe in `justfile` is a plain `cargo` command you can run directly).
- Linux, to build `game-client` (winit, audio and input backends; the link fails on wayland/X11/alsa/udev without them):
  `apt-get install -y pkg-config libwayland-dev libasound2-dev libudev-dev libx11-dev libxkbcommon-dev libxcursor-dev
  libxi-dev libxrandr-dev`.
- Without a real GPU, for headless `shot`/`video`/`profile`/`run` (else "Unable to find a GPU"/no Vulkan adapter):
  `apt-get install -y mesa-vulkan-drivers` (lavapipe, a software Vulkan driver; slow but enough for shots).
- `ffmpeg` on `PATH` for `just video`/`just profile` (`apt-get install -y ffmpeg`).
- `game-core`, `game-net` and `pop3-format` need only Rust: `cargo test -p game-core` works without the rest.
None of this persists across cloud sessions: put it in the environment's setup script to stop paying for it.

## Commands
- `just test` (or `cargo test --workspace`): must pass before committing.
- `cargo fmt --all`: run before committing; CI (`.github/workflows/ci.yml`) fails on unformatted code.
- Releasing: the version lives only in the root `Cargo.toml` (`[workspace.package] version`). Bump it, run
  `cargo update --workspace` (the release builds `--locked`), `just keep-saves <version>` and commit them, merge to main, then run the Release workflow by hand
  (`gh workflow run release.yml --ref main`): it tags `v<version>` and publishes. No tag is pushed by hand.
- `cargo run -p game-core --example soak -- [seeds] [ticks] [level.dat...]`: random commands on every sandbox, two
  generated maps and the levels given; checks for panics, replays that differ and saves that do not go on the same. Run it
  after a change to the simulation (12 seeds of 6000 ticks: about a minute).
- `just spec-queue`: every open `[spec]` backlog item in full, grouped by file (`tools/spec_queue.py`).
- `just run [levl.dat|dir]`: windowed game. Avoid it as an agent: it opens a window and steals focus.
- `just pilot [level]`: the windowed game inside a headless mutter (no window on the desktop, always focused), driven
  like a player: `tools/pilot.py 127.0.0.1:7777 script.txt` sends mouse motion, pointer moves, clicks, keys, waits,
  `shot file.png` and `state` (`crates/game-client/src/control.rs`). The game listens only when started with
  `--control[=ip:port]` (the recipe passes it) in dev mode; the address is a loopback IP and a TCP port, not a socket
  file, so it works on every platform. Use it for
  what a headless shot cannot show: the cursor, hover, tooltips, menus by mouse. Only with `--no-original` (the
  recipe passes it): never pilot or capture a run reading the original files, `shot` refuses it.
- `just shot out.png [level]` / `AERIAL=1 just shot out.png`: headless offscreen render, then exits. Use this to check visuals.
  `FOCUS=x,z` (cells), `DISTANCE`, `PITCH`, `YAW` (degrees), `SHOT_FRAME` (frames after loading, 10 by default; `SHOT_BOOT=1`: from launch, to shoot the loading screen), `SHAMAN=walk|teleport|worship|...`, `BRAVES=cut|carry|totem:N`, `HOVER=unit:N|wood:N|tree:N|totem:N|building:N|campfire:N` (a unit's, totem's, building's or camp fire's id, an index for wood and trees; `QUERY=1`: right-clicked too), `VAULT=progress:N|granted:T|spent`, `TAB=spells|build|stats`, `BLUEPRINT=temple@64,70`, `AIM=blast` (a spell selected as if picked: shows its range ring), `BUILD=hut@90,62 BUILD_TICKS=150` (plan built by all the player's braves), `DROWN=n` (n of the player's people, its shaman last, set down in the sea nearest her, to drown), `TUMBLE=air|ground` (the player's units tumble; add `GAME_SPEED=0` to hold them in the air), `BLAST=x,z BLAST_TICKS=N` (another tribe's blast, N ticks run; with `GAME_SPEED=0`), `BLASTS=x,z;x,z... BLAST_EVERY=N BLAST_CROWD=1` (another tribe's Blast fireballs landing on each point in turn, N ticks apart, 24 by default; with the crowd: the player's braves on disc 2 around each point, 3 of the caster's on it; for `just video`, with `DEBUG_OVERLAY=1` to see the pushes), `BRIDGE=x,z BRIDGE_TICKS=N` (the player's land bridge from the shaman, N ticks run; with `GAME_SPEED=0`: its sparkles), `FLATTEN=x,z FLATTEN_TICKS=N` (a flatten on that height point), `ERODE=x,z ERODE_TICKS=N` (an erosion centred on that height point, N ticks run), `LIGHTNING=x,z LIGHTNING_TICKS=N` (another tribe's lightning there), `SMOKE=x,z SMOKE_TICKS=N` (the three smokes of a smoking ground side by side from there), `SWAMP=x,z SWAMP_TICKS=N` (another tribe's swamp there, N ticks run), `CONVERT=x,z CONVERT_TICKS=N` (the player's Convert effect there, with a wildman placed next to it), `HYPNOTISM=x,z HYPNOTISM_TICKS=N` (the player's Hypnotism effect there, with an enemy placed next to it), `INVISIBLE=1` (a brave next to the player's shaman cast Invisible, to check its translucency), `SPY=disguise:<tribe>[:ticks]` (a spy of the player disguised as that tribe and another tribe's spy disguised as the player next to the shaman, `ticks` run: under 63 still settling), `ARSON=building:N ARSON_TICKS=N` (a spy disguised as building N's owner sets it on fire, N ticks run), `VOLCANO=x,z VOLCANO_TICKS=N` (the player's volcano there), `RISE=totem:N RISE_TICKS=N` (totem N of `GameMap::totems` rises out of the ground, N ticks run: its rock dust), `AOD=x,z AOD_TICKS=N` (another tribe's Angel of Death cast there, N ticks run: its meteor fall with trailing sparks, ground ripple, spawn blast, then the flying creature itself), `STATUE_TICKS=N` (the first winged death totem's angel released for the player, N ticks run: the totem breaking up under it; in the worship sandbox), `FIRESTORM=x,z FIRESTORM_TICKS=N` (another tribe's firestorm there), `EARTHQUAKE=x,z EARTHQUAKE_TICKS=N` (another tribe's earthquake there), `SWARM=x,z SWARM_TICKS=N` (another tribe's swarm there, N ticks run), `WHIRLWIND=x,z WHIRLWIND_TICKS=N` (another tribe's whirlwind there, cast from 8 cells west, N ticks run: its funnel, dust and whoever it lifted; with `GAME_SPEED=0`), `EXPLODE=building:N EXPLODE_TICKS=N` (building N blows up, as if N ticks ago; with `GAME_SPEED=0`), `DISCOVER=spell:<name>[:ticks]|building:<name>[:ticks]` (the player's discovery from the first pyramid, its cinematic N ticks in; with `GAME_SPEED=0`), `TRAIN=stored/cost[:short]` (a brave of the player inside each of their training units, making something with that much mana stored), `SELECT=own` (all the player's people selected), `MESSAGE=narrative,information:78,open` (level messages of those kinds, script text n, the last one's dialog open), `CREW=building:N CREW_TICKS=N` (the player's braves on foot sent into building N, N ticks run), `VEHICLE=boat@x,z[:n]` (or `balloon`, `;` between several: the player's vehicle there with n braves aboard; `VEHICLE_TO=x,z VEHICLE_TICKS=N` sends them there and runs N ticks), `ATTACK=nearest` (the player's fighters attack the nearest enemy; `ATTACK_TICKS=N` runs N ticks after, with `GAME_SPEED=0` to hold the firebolts in flight), `MARCH=x,z MARCH_TICKS=N` (all the player's people sent there, N ticks run: their formations on the way; with `DEBUG_OVERLAY=1` and `GAME_SPEED=0`), `MOVIE=intro` (with `POP3_START=menu`: the intro movie over the main menu, from an install), `MENU=pause|options|shortcuts|save|load|name|quickload` (paused on the pause menu, the options' Sound tab, the Shortcuts, Save game, Load game page, the save name field or F8's question; `MENU=levels|credits|tutorial|notice`: the main menu's level page, credits, tutorial question or ownership notice), `CREDITS_AT=secs` (with `POP3_START=menu`: the campaign's end credits, that far in), `STATUS=1` (the status screen open), `EDITOR_BRUSH=x,z:radius` (the world editor on, its brush ring pinned there at that radius), `SHOT_RESOLUTION=WxH` (overrides the default 1280x720),
  `FOG=1` (fog of war on any map, as on a level with the flag), `DEBUG_OVERLAY=1` (dev overlay: fight reaches on the ground; F4 in dev mode), `COMMANDEE=1` (the original panel's Commandee toggle on), `TURN=30`, `PAN=8` (for `just video`: the camera turns that many degrees, or moves that many cells, a second), `GLOBE_TOUR=1` (for `just video`: Enter half a second in, the globe spun 2 s, Enter back to the ground view) set up the shot.
  `[level]` is a level file, the levels folder, or the name of one of ours (`two-shores`), which works with `--no-original` too.
  Level paths with spaces or quotes break `just shot`: run `HEADLESS=1 SCREENSHOT=out.png cargo run -p game-client -- "<level>"`.
- `just video [level]`: the same headless setup recorded as a video, `VIDEO=secs` (5 by default) from `SHOT_FRAME`,
  always to `target/video.mp4` (git-ignored; frames piped raw into `ffmpeg`, which must be installed). Use it for animations.
- `just profile [level]`: the same headless run built with Bevy's `trace_chrome` (cargo feature `profile`, off in normal
  builds), `VIDEO=secs` (2 by default): `target/trace.json` (ui.perfetto.dev) and its most expensive spans printed
  (`tools/trace_top.py target/trace.json 40 game_client` for our systems only). Slow: minutes, and a large file.
- `POP3_START=menu|game|sandbox-walk|sandbox-units|sandbox-buildings|sandbox-worship|sandbox-spells|sandbox-vehicles|sandbox-bridge|sandbox-whirlwind`: skip the main menu or open it (`just shot` starts in the game by default).
- `TUTORIAL_AT=blast` (with the tutorial, `levl2079.dat`, from an install): starts it at its Blast lesson
  (`GameMap::skip_tutorial_to_blast`): the land bridge and the red braves there, Blast given, the shaman by the vault.
- `GAME_SPEED=0|1|2|4|8`: start paused or sped up (P and Shift +/- in the game).
- `GAME_SEED=N`: the game's random seed (drawn per game otherwise), to replay a game the same way.
- `LANDSCAPE=meadow|jungle|desert|snow|highland|lava`: the look of a generated map (drawn from the game's seed otherwise) or
  a sandbox (meadow otherwise). Set it, or `GAME_SEED`, to compare two shots.
- `AI_OFF=1`: no computer tribe acts, neither its script nor its native AI (`GameMap::computer_off`; the original
  debug menu's "Computer Player off").
- `POP3_SPRITE_UPSCALE=1|2|4` (build time, 4 by default): unit sprites drawn plain (1) or rounded by Scale2x once (2)
  or twice (4) in the shader; changing it rebuilds `game-client`.
- `POP3_DEV=0`: start with dev mode off (original keymap, no info line or camera readout); on by default.
- `just run-generated` / `--no-original`: no original files read at all (use for anything shippable). The main menu then
  opens on a notice to own the game: `--skip-notice` leaves it out (`just pilot` passes it; never shown headless).
- `--open-graphics`: the original's levels, texts, balance and sounds with our own graphics, to judge our art on real
  levels. It reads the original files, so the rules on captures of such runs apply; nothing with `--no-original`.
- `just make-levels`: writes our levels again from `crates/level-maker` (a test fails when the committed files differ).
  `cargo run --release -p level-maker --example playtest -- --seeds 3 --quiet [level...]`: played by a simulated medium player (same section).
  `just level-pictures <scratch folder>`: each drawn from above, heights in bands, unwalkable ground in red (level-format.md "Making a level").
- `just level-info file.dat`: dump parsed level, its computer tribes' scripts as source.
- `just sprites`: `target/sprites.html` (every original sprite, needs an install) and `target/audio.html` (each sound our
  code asks for, those we have none of our own for first; docs/specs/sound.md "Adding a sound"). Never commit them.
- `--language=en|fr|de|es|sv|nl|pl`: the language of the texts for the run, over the setting (docs/specs/language.md).
- `--mute` (`=on`): no audio device opened for the run (not saved; the Audio page's Mute all is the saved
  setting). `--debug-audio`: one log line per sound/music request (channel, cue/variant, clip, position, gain or
  why skipped). Settings are JSON in the platform config dir (`~/.config/open-populous/settings.json` on Linux);
  `POP3_CONFIG_DIR=dir` reads `dir/settings.json` instead. `MENU=options` (or `audio`) opens the options' Sound tab for `just shot`, `options-game` the Game tab.
- Saved games (docs/specs/savegame.md): `<name>.opsave` in `<data dir>/open-populous/saves/` (`POP3_SAVE_DIR=dir`
  instead), never mixed with the original game's saves; F9/F8 quick save/load, Save/Load game in the menus.
  `POP3_LOAD=file` starts on a save, `SAVE_AT=n` quick-saves `n` frames in, `MENU=save|load|name` opens those pages
  (headless; `MENU=levels`: the main menu's level page). Saves must keep
  loading in later versions (see Rules).
- Original files: `$POP3_INSTALL`, else auto-detected (Wine prefixes, `C:\Program Files*\Bullfrog\*`) by `pop3_format::install`; `--no-original` skips it. Read-only, never modify or ship them, with one exception: the campaign's progress is written into an existing `save/SAVGAM00.HDR` in place (its 30 level flag words and the current level byte only, `levels::write_original`; never created, never by a headless run).

## Rules
- Keep logic in small pure functions with unit tests next to them; Bevy systems stay thin.
- Simulation must stay deterministic: integers, `map::Lcg` for randomness, no time/HashMap-order dependence.
  State changes go through `Command` so lockstep replays match.
- The tick (docs/architecture.md "The tick"): a new ticking object is a typed list on `GameMap` with its own
  `tick(&mut self, now, ...)`, its rhythm an `Every` checked with phase 0 and its lengths `Countdown`s (each constant
  cites the original's constant name or its `rev/<file>.md` section, or says it is a guess), events out for
  anything it does to others, and one line in `GameMap::tick` at its place in the order. Removable objects get ids from `GameMap::new_id` (new kinds:
  typed `Id<T>` in a `Registry<T>`, `GameMap::new_id_of`).
- An object coordinating several units (a fight, a sermon, a formation) is a coordinator (docs/specs/coordinators.md):
  units link to it one way, it ticks before them and is removed when its situation ends.
- A new spell is a recipe of effects: an `EffectKind` variant reading the map and returning `WorldEvent`s; units
  are hurt only through `GameMap::damage`.
- A game-balance number that exists in `levels/constant.dat` (docs/specs/constants.md) is read through
  `pop3_format::constants::Constants` (loaded from the player's own install, e.g. `GameMap::load_original`;
  never shipped), not hardcoded a second time as a new placeholder. Keep a code-level default for
  generated/no-original mode (written by us, not copied from the real numbers, constants.md "Use here") —
  except where the value has no "our own economy" to protect (ranges, charge counts, timings: just facts),
  in which case the default can be the real number outright. `game_core::spell_book::SpellStats` is the
  precedent to follow for a new group (units life/speed/damage, training costs, wood, hut breeding, ...:
  TODO.md still has these on their own hardcoded numbers).
- World visuals follow simulation time (`sim_time::SimNow`), computed from a start tick and never accumulated per
  frame, seeded by stable ids; UI, camera and mouse feedback, and the clouds' drift, stay on `Res<Time>`. A new kind of visual for a
  game-core object is a `views::WorldView` with its own plugin (docs/architecture.md "Client: world visuals").
- A `Mesh` without vertices reaching the renderer, even hidden, makes Bevy (seen on 0.19) log "Use-after-free ... unallocated key": make the mesh when there is data, or fill it the frame it is added (terrain, site marks).
- Saved types (all of `GameMap`, the client's `SaveFile`): a new field gets `#[serde(default)]`; a field or variant renamed,
  retyped or given another meaning gets a migration step and a `SCHEMA` bump (docs/specs/savegame.md "Versions"). Never
  regenerate a kept save (`crates/game-client/tests/saves`) to get its test to pass.
- All grid access wraps (`rem_euclid`): the map is a torus.
- Bevy APIs change between versions: check `~/.cargo/registry/src/*/bevy_*-0.20.*` before guessing.
- A text the player reads goes in `assets/lang/en.ftl` and every other file there, asked for by its key (`texts::t`), never written in
  the code (docs/specs/language.md "Our own texts"); dev-mode and log texts stay in the code.
- Shaders are WESL (`.wesl`, Bevy 0.20): `import bevy_pbr::render::forward_io::VertexOutput;`, `@group(constants::MATERIAL_BIND_GROUP)`, `@if(DEF)`; a `ShaderDefVal::UInt`/`Int` def is read as `constants::NAME`.
- Never `rm` paths built from shell variables that may be empty. Write temp files to a scratch dir and overwrite.
- Commits: one logical step per commit, short message, no body, no co-author footer. Do not push.
