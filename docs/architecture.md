# Architecture

```
crates/
  pop3-format   pure parsers for original files (no engine). Reusable by tools/editor.
  pop3-ai-script parser, compiler, statement tree and interpreter abstraction for the original computer-player
                scripts (PopScript, docs/specs/ai-scripts.md). No Bevy, no game logic: `Env::do_call`
                hands every `DO` command to its caller, every `Field` argument already resolved to a
                plain number. A real dependency of game-core now (`game-core/src/ai_script.rs`'s
                `ScriptEnv`): `SET_REINCARNATION`, flybys (`FLYBY_CREATE_NEW..=FLYBY_START`,
                `Env::on_flyby`), every `STATE_*` toggle, `SET_DRUM_TOWER_POS`/`BUILD_DRUM_TOWER`,
                `TRAIN_PEOPLE_NOW` and `ATTACK` are wired to real behaviour (`game-core/src/ai.rs`'s
                native engine, below); most other `DO` commands (markers/guard groups, spell entries,
                vehicles, level events) are still a no-op.
  level-maker   our own levels as code, written in the original's formats into assets/levels (just make-levels).
  game-core     deterministic simulation: terrain (Heightmap), map, spell, effect, blast, unit, vehicle, physics, command, vault; query layers
                over the map (occupancy: who fills a building; headcount: units by state and kind, housing);
                `ai.rs`: a first native engine for computer-controlled tribes (construct buildings, train
                people, post defenders, `DO ATTACK`), fed by the same per-tribe state `ai_script.rs` tunes.
                Integers only in state. No Bevy.
  game-net      lockstep wire protocol (length-prefixed, hand-written binary) over std TCP.
  unit-atlas    text index of baked unit frames (rectangle and feet per pose, direction, frame).
  unit-baker    Bevy tool: rendered the first, CC0 units (just bake-units, into target/baked-units); unused now.
  game-client   Bevy app. One plugin per concern:
                  world.rs        CurrentMap, LevelList (`original_files`: the install may be read; `original_art`: draw
                                  with its art, off with --open-graphics), terrain entity rebuild
                  terrain_mesh.rs the flat grid and the heights the shader raises it by, unit-tested
                  grounded.rs     parts set on the curved terrain under them (sites, buildings...)
                  game_frame.rs   the game's left-handed frame and its mirror into Bevy (GamePos, GameYaw)
                  original_models.rs original 3D objects -> meshes + theme atlas (optional)
                  generated_buildings.rs embedded generated GLBs -> cell-space coloured meshes + construction frames
                  sim_time.rs     SimNow (the drawn moment, from the map's tick), seeds from ids
                  views.rs        WorldView: one view object per model, keyed by stable id (sync_views)
                  buildings.rs    model choice, construction stages, shaking
                  chimney.rs      a busy hut's smoke, the first WorldView
                  vault.rs        pyramid of knowledge door and top, posed from its phase
                  tooltip.rs      rendered tooltips above buildings: slot rows of generated icons
                  effects.rs      puffs of smoke and dust: one pattern each (chimney, landing dust, sinking totem)
                  sites.rs        reincarnation site markers on the curved surface
                  flyby.rs        a script's flyby: poses the camera from `GameMap::active_flyby`'s
                                   keyframes, the "Flyby"/"Cancelled flyby" banner, Space to cancel
                  units/          sim clock, unit sprites (original or generated art), health bars, orders
                  virtual_cursor.rs in-game cursor (system cursor locked), drives edge scroll + UI picking
                  camera.rs       CameraRig (focus wraps on the torus), input, aerial toggle
                  hud/            info text, shaman preview, control tabs (Spells/Build/Stats), view menu
                  editor.rs       edit mode: spells as brushes at camera focus
                  dev.rs          HEADLESS / SCREENSHOT / AERIAL env helpers
```

## The tick
`GameMap::tick` is the one main loop: one call is one turn of the original (12 per second, `time.rs`), and it ticks
each kind of object in a fixed, written order. The original runs every unit of every kind in ONE interleaved pass
(creation order, newest first), after the commands, the computer AI and the fights, and before the tribe recount,
income, terrain recompute and spell charging (rev/turn.md "Order of work inside a turn"). Ours keeps one
list per kind, in this order (nothing in the original orders people before effects or the reverse: the per-kind
grouping stays an approximation):
0. the computer tribes, as the original's commands and native AI run ahead of its turn: a script's flyby playing or
   cancelled, cleared once it's over (`tend_flyby`, `ai_script.rs`), each computer tribe's own script
   (`tend_ai_scripts`, docs/specs/ai-scripts.md), then its native AI (`tend_native_ai`, spells, defence, sorties,
   spies). A player's commands are applied before the tick that follows their click (`GameMap::step`,
   multiplayer.md "Schedule"), never inside the turn being run, as the original's;
1. walls (`update_walls`), then trees (`Tree::tick`);
2. firewarriors' reloads and their bolts in flight (`tend_reloads`, `tend_bolts`, combat.md "Firebolts"), the
   spells flying from the shaman (`tend_spell_shots`, spells.md "Casting"), then effects (`tend_effects`): before
   anything they act on, so units react the same turn;
3. fires, buildings' wear (`tend_building_wear`), ashes (`Ashes::tick`), camp fires, vaults, discoveries landing (`tend_discoveries`), totems, training,
   vehicle huts (`tend_vehicle_huts`), huts' own breeding and growth (`tend_huts`, huts-and-training.md "Huts");
4. spies meeting (`tend_spy_meetings`), spotting (`spot_enemies`), attacks followed (`tend_attacks`), buildings hacked (`tend_wrecking`) (combat.md),
   and idle wildmen sent off to eat or drink (`tend_wildmen`, rev/people.md "Wildmen");
5. coordinators (docs/specs/coordinators.md): scans that start them (challenges, melees joined), their turns, the
   finished ones removed, their events, then the units whose coordinator is gone released, so a coordinator ending
   now is gone when its units tick;
6. vehicles (`tend_vehicles`, docs/specs/vehicles.md: their passengers carried along), followers kneeling to their
   shaman (`tend_kneeling`), stranded units' checks (`tend_stranded`), healing on its rhythm (`HEAL_EVERY`), units (`Unit::tick`), then their events (wood, work, doors) in unit order;
7. chained orders, building work, wood put down, people counted inside, mana (`ManaPool::tick`, each player's with
   its spell book), the land the human tribes uncovered (`tend_fog`, fog-of-war.md), the gone units removed.

Rules for every object that ticks:
- **One typed list per kind** on `GameMap` (`trees`, `units`, `effects`...), no trait objects. Each kind has its own
  `tick(&mut self, now, ...)`.
- **Each object owns its rhythm.** Periodic work runs on the original's global turn masks: a `time::Every` constant
  checked with phase 0 (`GROW_EVERY.fires(now, 0)` is the original's `turn & 15 == 0`), so it fires on the same
  turns as in the original, for every object at once. A length is a `time::Countdown` held by the object. Each
  constant cites the original's constant name or its `rev/<file>.md` section, or says it is our guess.
  Audited: mana income (`MANA_EVERY`), every status timer (`status::STEP`), huts' breeding and growth
  (`hut_growth.rs`) follow it; the stranded checks run every 8 turns at each unit's own phase, on purpose (units.md,
  the `Stranded` row).
- **An object changes only itself.** What it does to others comes out as events, and the map applies them in order,
  after the loop over that kind. The map's handlers are the only code that touches two objects at once. A change to
  the world (damage, a push, terrain, a new effect...) is a `event::WorldEvent`, shared by every kind that makes it,
  each variant with one rule (`GameMap::apply_event`); they run in emission order, and the events applying one
  causes run after the whole batch, never in its middle (`event::run_in_order`). `UnitEvent` stays for what only
  a unit's own outcome means (wood, work, doors, death).
- **Stable ids.** Units, buildings and effects get an id from `GameMap::new_id` (via `spawn`, `add_building`,
  `add_effect`), never given twice, so each list stays sorted by id and lookups (`unit`, `building`) are binary
  searches. New kinds use typed ids (`id::Id<T>`, from `GameMap::new_id_of`, the same counter): an `Id<Effect>` does
  not fit where another kind's id is expected. They are kept in an `id::Registry<T>` (sorted by id, iterated in id
  order); effects, coordinators and firebolts are. Units and buildings hold typed ids too (`UnitId`, `BuildingId`)
  in plain sorted `Vec`s. Whoever holds an id finds None once that object is gone: it has ended. Indices are only valid inside
  one turn.
- **Coordinators** (docs/specs/coordinators.md): an object that coordinates several units (a challenge, a melee) is a
  coordinator, linked one way by the units' actions and ticked before them. A sermon (state on its two units) and a
  formation (its own typed list, `formation.rs`) are not, matching the original.
- **Randomness** is `GameMap::rng` (`Lcg`), handed to the objects that draw, in the loop's order. It is seeded
  per game (`GameMap::seeded`), never by game-core itself: the client draws a seed for each new game
  (`world::new_game`, from the clock, or `GAME_SEED`), and in multiplayer the host sends it to every peer
  (multiplayer.md `Start`).
- **No visuals in game-core.** Timing the client needs (a phase, a countdown) is read-only state on the object;
  smoke, rocks and shakes are drawn by the client from it.

### Spell effects
A spell is a recipe of components (rev/spells.md "From cast to effect"): later a shot flies, then on arrival
effects are added. An `Effect` (`effect.rs`, kept in `GameMap::effects`, a `Registry<Effect>` that holds its id) has the caster's tribe, a position, `left` (a `Countdown`) and
an `EffectKind` variant carrying only its own data (`SimpleBlast`). `tend_effects` takes the list out of the map
(`std::mem::take`), so each `Effect::tick(now, &map, &mut rng)` reads the whole map without cloning it and returns
`WorldEvent`s; finished effects are dropped (order kept), the list is put back, then the events apply in order:
- `Damage` (with the attacker's tribe, `from`) goes through `GameMap::damage`, the one place for immunities (shield,
  the caster's tribe, later angels and friendly-fire rules per `DamageKind`), which calls `Unit::take_damage`;
- `Push` flings the unit (`Unit::fling`) unless it is shielded;
- `SpawnEffect` adds a new effect, which first ticks on the next turn;
- `Terrain` raises or flattens ground; `Panic` makes the unit run off (`Unit::panic`); `SetFire` burns a building; `BurnCell` the trees of a cell;
  `Raid` (`GameMap::throw_out`) empties a building, its occupants out and panicked.
An effect never holds another object's state: a unit it affects keeps its own countdown (panic, on fire) and
finishes it alone, even after the effect has ended.

To add a spell: add an `EffectKind` variant (or reuse one) whose `tick` follows the original's component (its
rhythm as an `Every`, its length as `left`), returning events; add a `DamageKind` if it hurts differently; add the
effect where the spell lands (`GameMap::apply`, later on a shot's arrival); test it on a small map (`effect.rs`
tests show how).

## Client: boot jobs
Heavy loading never holds the first frames: it is a `boot::BootJob` (`boot/mod.rs`), whose `run` does the CPU work on
a worker thread (`AsyncComputeTaskPool`) from an `Input` copied out of the world, reporting `Progress` steps, and
whose `install` puts the `Output` in the world on the main thread (GPU uploads, resources). `BootJobPlugin::<J>`
registers one: started on entering `AppState::Loading`, its task held in its own typed slot, installed when done;
`BootStatus` is what the loading screen shows. A job's CPU half takes plain data: for the unit sprites,
`units::prepare_kind` turns a kind's art into index atlases and colour tables (`PreparedKind`), and
`units::upload_kind` only registers them as assets.
Assets Bevy loads itself (glTF scenes) are pushed to `boot::TrackedAssets` and waited for too.

## Client: world visuals
Two clocks (`sim_time.rs`):
- **Simulation time** for everything drawn in the world: units, smoke, dust, flames, nods, shakes, later spell
  effects. The client draws the world at `SimNow`, set each frame by `units::run_ticks` from the map's tick counter
  (`GameMap::now`), the ticks per step of the last step and `SimClock::alpha` (one step behind the map, like the unit
  glides). So it stops while paused, scales with the game speed, jumps when several ticks run in one frame, and
  a client that resyncs, rejoins or replays draws the same picture from the simulation state alone. No visual
  state goes over the network.
- **Real time** (`Res<Time>`) for UI, camera and mouse feedback, and debug: blinking (population, tooltip bars),
  tooltip timing, the virtual cursor, camera flights and movement, a hovered tree's reaction, the debug logs; and the
  clouds' drift, as the original's. They work while paused. `SimClock::steps_due` also reads it: it is what runs the simulation.

Rules for a world visual:
- **Computed, never accumulated.** A pose is a pure function of when it started and the drawn moment
  (`SimNow::secs_since`), never `x += v * dt`, which drifts on pause and cannot be rebuilt after a jump. Ages are
  whole ticks first, then a fraction; loops are taken modulo on whole ticks (`SimNow::secs_in`, a period of whole
  ticks holding whole loops), so long games keep their precision.
- **Seeded by stable ids.** A visual's randomness or phase comes from its model's id (`sim_time::seed`), never from
  an entity index or a list position, so the same game always looks the same.
- **One view object per model** (`views.rs`). A model in game-core is drawn by one view type implementing
  `WorldView`: which models it draws (`models`), their stable id (`id`), building the view (`spawn`) and posing it
  at the drawn moment (`update`). Everything about drawing that kind lives in its view's file. The generic
  `sync_views::<V>` spawns a view when a model appears, updates it every frame, and despawns it once its id is
  gone (or the game changed, `SimClock::game`: ids restart on a new map). Views are keyed by id, never by list
  index. Each view type has its own plugin, so adding or removing a kind of visual is one line in `main.rs`. First
  view: `chimney::ChimneyView` (a busy hut's smoke); `sparkles::SparkleView` draws the effects reshaping the ground. Units, their shadows and
  building views are keyed by id too without being `WorldView`s (their drawing is spread over several systems):
  `views::despawn_gone` spawns and despawns them as units come and go (`units::sync_unit_views`), and a building's
  view is rebuilt only when its own look changes (`buildings::redraw`). Trees, reincarnation stones and totems are
  still drawn as a whole, indexed by position, and redrawn only when their list's layout changes
  (`views::layout_changed`), never for a ground change alone.

For later, spell effects: each will be a game-core `Effect` with its id, each kind drawn by its own view
(`VolcanoView`, `SwarmView`...) through the same trait and `sync_views`. Timing rules stay in game-core, read by
the views, never hard-coded in the client: e.g. a future `Effect::volcano_phase()` (rumbling, rising, erupting,
flowing) that `VolcanoView` reads to start the camera shake and the rock spray.

## Client: audio
Sound is client-only: the simulation never knows about it, so lockstep is untouched:
- `audio_mix.rs`: the `Mixer` resource, a `Level` (0-100 %) for Master, Music and Fx, and Mute all.
  `Mixer::gain(channel)` = (master x channel)^2, 0 while muted.
- `audio_space.rs`: how a sound on the map is heard (sound.md "Playback in the client"): the listener ahead of the
  camera's look-at point (`Listener`, from `CameraRig`), the distance the short way round the torus, the falloff
  and cut-off, the balance from the bearing and its equal-power gains. Pure, in cells.
- `audio_source.rs`: `PannedSound`, our own Bevy audio source: a clip decoded as usual, played in stereo with
  left/right `Gains` the game sets every frame (atomics read by the audio thread). Bevy's spatial sink is not
  used: its `1/d²` has no cut-off, does not wrap, and its balance never goes fully to one side.
- `audio.rs` (`SoundPlugin`): systems write `PlaySound` (one-shot: `flat`, `at`, `owned_by` a unit),
  `PlayLoop { key, sound, kind, at, volume }` (sent again to move or re-weigh it) / `StopLoop(key)`, `PlayMusic`
  and `SetIntensity` (drums). A `Sound` is a `SoundCue` family with `Pick::Any` or an exact `Pick::Variant(n)`.
  The `SoundLibrary` maps cues (with their volume, priority and while-paused flag), tracks and drum banks to
  clips. `resolve_sound`/`resolve_music` decide what plays or why not (`Skip`), then the pause/menu rules
  (`moment`, `waits`), the owner, the 250 ms repeat guard and the 10-effect limit (`make_room`). Each playing
  sound is a `Voice` (an effect, the track or a drum loop); every frame `apply_voices` sets its gains, fades
  out what was stopped (`Fading`), fades out what left the reach (a loop restarts once back in reach), and
  holds effects while the game is not running. `audio_drums.rs` picks each next drum loop.
- `audio_cues.rs`, `audio_world.rs` and `audio_moments.rs`: what asks for sounds. The first, interface moments (selection, orders,
  flyby, site stones); the second, the map's events, each system comparing what it sees with last frame's (a
  person's phase, effects and buildings appearing or gone, vehicles under way, fights and shields in reach).
  The third the rest: wood dropped, discoveries, refused moves, battle cries, crowds, the message dialog.
  `audio_ambience.rs`: the ambience bed and its random calls, from the ground around the camera.
  `audio_load.rs` fills the library from an install, each cue from its sound id's entries (`audio_ids.rs`, the id table);
  without one `audio_ours.rs` does from `assets/sounds` (sound.md "Our own sounds").
- `savegame.rs`: quick save and load (docs/specs/savegame.md), the map's `game_core::save::Snapshot` plus the camera,
  speed, selection and tab, put in play through `world::MapInstall` (the one path a new game and a level switch take).
- `user_settings.rs`: the volumes and Mute all, as JSON in the platform config dir
  (`dirs::config_dir()/open-populous/settings.json`, `POP3_CONFIG_DIR` overrides), read at launch, saved on
  leaving the Audio page (main and pause menus), never by a headless run.

`--mute` (`=on`) leaves Bevy's `AudioPlugin` out for the run: no device opened, no warning where there is none.
Headless runs always leave it out. Without it, `SoundPlugin` still resolves requests (and logs them), but spawns
nothing; players Bevy never gives a sink are dropped after a while. `--debug-audio` logs one line per request:
channel, loop key, cue and variant asked and played, clip reference, position, distance, balance, left/right
gains, or why it was skipped.

## Handedness
The original renders with Direct3D (pop3-rev reverses `D3DPopTB.exe`): its world is left-handed, x right, y up,
z away from the viewer (the game's `XPos`/`ZPos` on the ground, `YPos` height). The files, `game-core` and the
original 3D objects keep that frame; Bevy is right-handed (z towards the viewer), and drawing the same numbers
there gives the mirror image (on level 3 the totem stood left of the hut seen from the site instead of right).
The client mirrors z at the boundary only, in `game_frame.rs`: a `GamePos` (position or offset in the game's frame)
becomes a render `Vec3` with z negated, a `GameYaw` (a turn in the game's sense) a `Quat` turning the other way, and
mirrored meshes (original objects, flames, our building kit, authored in the game's frame) reverse their triangles
(`mirrored`) to keep their fronts. The simulation never sees it. Camera yaw, eye and billboards are render-space.

Rules:
- `pop3-format` and `game-core` never depend on Bevy: they must run in tests, servers and tools.
- Rendering reads simulation state, never the opposite.
- Simulation changes only through `Command`s, so the same inputs replay identically on every peer.
- Logic lives in pure functions (`terrain_mesh::grid`, `spell_for_key`, `CameraRig::move_by`) with tests;
  Bevy systems stay thin.
