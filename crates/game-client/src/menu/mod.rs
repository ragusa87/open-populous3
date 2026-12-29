//! The menus: the main menu before a game (New game: the campaign's level page; Tutorial; Load game; Sandbox;
//! Options; Quit) and the pause menu over a game (docs/specs/ui-and-editor.md "Main menu"). One navigation
//! (`pages`: what each page lists, `nav`: focus, hover and what an input does, both pure; `input`: keys and mouse
//! to it), drawn by a look (`bevy_view`: ours, over `scene`; `original_view`, from `original_draw`: the original's, with an
//! install). Picking an entry gives an `Outcome`, applied here (`apply`).
//! Gameplay systems are in the `Gameplay` set, which runs while `Playing` or `Ended` (the match keeps running past
//! the win/lose dialog, `game_end.rs` — only input-driven systems need to exclude `Ended` themselves, e.g. via
//! `armageddon::input_locked`). Behind the menu the game camera is off: no world, units or HUD are drawn, the menu
//! has its own overlay camera.
//! `POP3_START=menu|game|sandbox-walk|sandbox-units|sandbox-buildings|sandbox-worship|sandbox-spells|sandbox-vehicles|sandbox-bridge|sandbox-whirlwind` picks where to start (screenshots start in the game).

mod air;
mod bevy_view;
mod input;
pub mod nav;
mod original_draw;
mod original_view;
pub mod pages;
mod scene;
mod scene_motion;
mod slide;

use crate::texts::{t, t_with};
pub use nav::{MenuNav, Outcome};
pub use pages::Page;

use crate::audio_mix::Mixer;
use crate::boot::{BeginGame, GameStep, LoadTarget};
use crate::camera::{GameCamera, OverlayCamera};
use crate::game_speed::GameSpeed;
use crate::savegame::{LoadGameFrom, SaveFile, SaveGameTo, SaveNameField, SaveToLoad};
use crate::user_settings::SaveSettings;
use crate::virtual_cursor::VirtualCursor;
use crate::world::{LevelList, new_game};
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use bevy::tasks::{AsyncComputeTaskPool, Task, block_on, poll_once};
use game_core::map::GameMap;

pub(crate) const BACKDROP: Color = Color::srgb(0.06, 0.04, 0.02);
/// Over the frozen game while paused (the main menu is drawn on `BACKDROP`); reused by `game_end.rs`'s dialog.
pub(crate) const DIM: Color = Color::srgba(0.0, 0.0, 0.0, 0.55);
pub(crate) const TEXT: Color = Color::srgb(0.95, 0.85, 0.6);
pub(crate) const HIGHLIGHT: Color = Color::srgb(0.80, 0.56, 0.20);
pub(crate) const ITEM: Color = Color::srgba(0.30, 0.18, 0.06, 0.9);

#[derive(States, Default, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AppState {
    /// The loading screen (`boot`): at launch, and while a game's map is built.
    #[default]
    Loading,
    Menu,
    Playing,
    Paused,
    /// The Encyclopaedia is open over the frozen game (`encyclopaedia`).
    Reading,
    /// The match ended (`game_core::map::GameMap::outcome`); its dialog shows over the frozen game (`game_end.rs`).
    Ended,
}

/// Systems that only run in the game (input, simulation, HUD actions), not behind the menu.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct Gameplay;

/// A game start's map (or save) put in play, once built.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct GameBuilt;

/// The menu's own input and drawing.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct MenuSystems;

/// What a game starts on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Start {
    NewGame,
    SandboxWalk,
    SandboxUnits,
    SandboxBuildings,
    SandboxWorship,
    SandboxSpells,
    SandboxVehicles,
    SandboxBridge,
    SandboxWhirlwind,
    /// A saved game, from the main menu (`savegame::SaveToLoad`).
    Saved,
}

/// `POP3_START` value (or capture mode: a screenshot, a video) to the game to start right away; None shows the menu.
pub fn start_from_env(start: Option<&str>, screenshot: bool) -> Option<Start> {
    match start {
        Some("menu") => None,
        Some("game") => Some(Start::NewGame),
        Some("sandbox-walk") => Some(Start::SandboxWalk),
        Some("sandbox-units") => Some(Start::SandboxUnits),
        Some("sandbox-buildings") => Some(Start::SandboxBuildings),
        Some("sandbox-worship") => Some(Start::SandboxWorship),
        Some("sandbox-spells") => Some(Start::SandboxSpells),
        Some("sandbox-vehicles") => Some(Start::SandboxVehicles),
        Some("sandbox-bridge") => Some(Start::SandboxBridge),
        Some("sandbox-whirlwind") => Some(Start::SandboxWhirlwind),
        _ if screenshot => Some(Start::NewGame),
        _ => None,
    }
}

pub struct MenuPlugin {
    /// The main menu opens under its notice (`Page::Notice`).
    pub notice: bool,
}

impl Plugin for MenuPlugin {
    fn build(&self, app: &mut App) {
        let saved = std::env::var_os("POP3_LOAD")
            .filter(|v| !v.is_empty())
            .map(std::path::PathBuf::from);
        let start = if saved.is_some() {
            Some(Start::Saved)
        } else {
            start_from_env(
                std::env::var("POP3_START").ok().as_deref(),
                crate::dev::Capture::from_env(|k| std::env::var(k).ok()).is_some(),
            )
        };
        app.insert_resource(SaveToLoad(saved))
            .insert_state(AppState::Loading)
            .insert_resource(crate::boot::LoadTarget::Boot { then: start })
            .insert_resource(if self.notice {
                MenuNav::with_notice()
            } else {
                MenuNav::default()
            })
            .init_resource::<NewGameBuild>()
            .configure_sets(
                Update,
                MenuSystems.run_if(crate::movie::no_movie.and_then(crate::credits_roll::no_roll)),
            )
            .configure_sets(
                Update,
                Gameplay.run_if(in_state(AppState::Playing).or_else(in_state(AppState::Ended))),
            )
            .add_plugins((
                bevy_view::BevyMenuView,
                scene::ScenePlugin,
                original_view::OriginalMenuView,
                input::MenuInputPlugin,
            ))
            .add_systems(Update, begin_game.after(crate::boot::LoadingSystems))
            .add_systems(
                Update,
                poll_new_game_build
                    .in_set(GameBuilt)
                    .before(crate::boot::LoadingSystems)
                    .run_if(in_state(AppState::Loading)),
            )
            .add_systems(
                Update,
                pause_on_escape
                    .before(crate::virtual_cursor::toggle_capture)
                    .in_set(Gameplay)
                    .run_if(not(in_state(AppState::Ended))),
            )
            .add_systems(
                Update,
                menu_from_env
                    .in_set(Gameplay)
                    .run_if(not(in_state(AppState::Ended))),
            )
            .add_systems(
                Update,
                (refresh_context, refresh_saves)
                    .chain()
                    .before(input::menu_input)
                    .in_set(MenuSystems)
                    .run_if(in_state(AppState::Menu).or_else(in_state(AppState::Paused))),
            )
            .add_systems(Update, save_on_leaving_options)
            .add_systems(Update, show_state.run_if(state_changed::<AppState>));
    }
}

/// What is drawn in a state.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct View {
    /// The game camera renders (world, units, HUD).
    pub game: bool,
    /// Color the overlay camera clears the window with; None draws over the game.
    pub clear: Option<Color>,
    /// Menu shown, over this backdrop.
    pub menu: Option<Color>,
}

pub fn view(state: AppState) -> View {
    match state {
        AppState::Loading => View {
            game: false,
            clear: Some(BACKDROP),
            menu: None,
        },
        AppState::Menu => View {
            game: false,
            clear: Some(BACKDROP),
            menu: Some(Color::NONE),
        },
        AppState::Playing => View {
            game: true,
            clear: None,
            menu: None,
        },
        AppState::Paused => View {
            game: true,
            clear: None,
            menu: Some(DIM),
        },
        AppState::Reading => View {
            game: true,
            clear: None,
            menu: None,
        },
        // No menu overlay here: game_end.rs draws its own root, over the frozen game, like Paused's.
        AppState::Ended => View {
            game: true,
            clear: None,
            menu: None,
        },
    }
}

fn show_state(
    state: Res<State<AppState>>,
    mut game: Query<&mut Camera, (With<GameCamera>, Without<OverlayCamera>)>,
    mut overlay: Query<&mut Camera, (With<OverlayCamera>, Without<GameCamera>)>,
    mut menu: Query<(&mut Visibility, &mut BackgroundColor), With<bevy_view::MenuRoot>>,
) {
    let v = view(*state.get());
    for mut cam in &mut game {
        cam.is_active = v.game;
    }
    for mut cam in &mut overlay {
        cam.clear_color = v
            .clear
            .map_or(ClearColorConfig::None, ClearColorConfig::Custom);
    }
    for (mut vis, mut bg) in &mut menu {
        *vis = if v.menu.is_some() {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        bg.0 = v.menu.unwrap_or(Color::NONE);
    }
}

/// A game's map, building on a worker thread (`spawn_game_build`/`poll_new_game_build`): started once
/// `begin_game` sees a `BeginGame` message, taken once done. `GameMap::load_original`/`generate` and the
/// `sandbox_*` constructors are plain, deterministic, `Send` computation (`game-core` has no Bevy, no ECS
/// access), so - unlike `BootJob`'s GPU-touching `install` half - a game start's whole build fits on one
/// worker-thread task with nothing left to chunk into frame-sized pieces (docs/specs/performance.md "Loading screen freezes").
#[derive(Resource, Default)]
struct NewGameBuild(Option<Task<Result<Built, String>>>);

/// A game start's result: a new map, or a whole saved game.
enum Built {
    Map(Box<GameMap>),
    Saved(Box<SaveFile>),
}

/// Starts building the map of a game the loading pass wants (`boot::BeginGame`), on a worker thread so the
/// loading screen keeps rendering frames while it runs (`poll_new_game_build` picks up the result).
fn begin_game(
    mut begins: MessageReader<BeginGame>,
    mut build: ResMut<NewGameBuild>,
    levels: Res<LevelList>,
    saved: Res<SaveToLoad>,
    progress: Res<crate::levels::Progress>,
    mut cursor: ResMut<VirtualCursor>,
) {
    for BeginGame(start) in begins.read() {
        let abilities = crate::levels::start_abilities(&levels, &progress);
        build.0 = Some(spawn_game_build(
            *start,
            levels.clone(),
            saved.0.clone(),
            abilities,
        ));
        cursor.request = Some(true);
    }
}

/// The actual per-`Start` map construction (`GameSetup::begin`'s old match arm), off the main thread.
fn spawn_game_build(
    start: Start,
    levels: LevelList,
    saved: Option<std::path::PathBuf>,
    abilities: Option<game_core::campaign::Abilities>,
) -> Task<Result<Built, String>> {
    AsyncComputeTaskPool::get().spawn(async move {
        let map = match start {
            Start::Saved => {
                let path = saved.ok_or_else(|| t("no-save-picked").to_string())?;
                return crate::savegame::read(&path).map(|file| Built::Saved(Box::new(file)));
            }
            Start::NewGame => {
                let mut map = levels.load_current();
                if let Some(a) = abilities {
                    map.start_with(a);
                }
                map
            }
            Start::SandboxWalk => new_game(GameMap::sandbox_walk()),
            Start::SandboxUnits => new_game(GameMap::sandbox_units_with_spies()),
            Start::SandboxBuildings => new_game(GameMap::sandbox_buildings()),
            Start::SandboxWorship => new_game(GameMap::sandbox_worship()),
            Start::SandboxSpells => new_game(GameMap::sandbox_spells()),
            Start::SandboxVehicles => new_game(GameMap::sandbox_vehicles()),
            Start::SandboxBridge => new_game(GameMap::sandbox_bridge()),
            Start::SandboxWhirlwind => new_game(GameMap::sandbox_whirlwind()),
        };
        Ok(Built::Map(Box::new(map)))
    })
}

/// Once `NewGameBuild`'s task finishes, installs the map and moves `GameStep::Building` on to `Built` (`boot::next`
/// cannot do this transition itself: it is a pure function with no way to poll a `Task`).
fn poll_new_game_build(
    mut build: ResMut<NewGameBuild>,
    mut game: GameSetup,
    mut loaded: ResMut<crate::savegame::PendingSave>,
    mut nav: ResMut<MenuNav>,
    mut state: ResMut<NextState<AppState>>,
) {
    let Some(mut task) = build.0.take() else {
        return;
    };
    let Some(built) = block_on(poll_once(&mut task)) else {
        build.0 = Some(task);
        return;
    };
    let LoadTarget::Game {
        start,
        step: GameStep::Building,
    } = *game.target
    else {
        return;
    };
    match built {
        Ok(Built::Map(map)) => game.finish_begin(start, *map),
        Ok(Built::Saved(file)) => loaded.0 = Some(file),
        Err(why) => {
            warn!("load: {why}");
            *nav = MenuNav::default();
            nav.note = Some(why);
            *game.target = LoadTarget::Boot { then: None };
            state.set(AppState::Menu);
            return;
        }
    }
    *game.target = LoadTarget::Game {
        start,
        step: GameStep::Built,
    };
}

/// What starting, pausing and leaving a game touch.
#[derive(SystemParam)]
pub(crate) struct GameSetup<'w> {
    levels: ResMut<'w, LevelList>,
    install: crate::world::MapInstall<'w>,
    cursor: ResMut<'w, VirtualCursor>,
    grid: ResMut<'w, crate::world::ShowGrid>,
    dev: ResMut<'w, crate::keymap::DevMode>,
    speed: ResMut<'w, GameSpeed>,
    target: ResMut<'w, crate::boot::LoadTarget>,
    mixer: ResMut<'w, Mixer>,
    health_bars: ResMut<'w, crate::units::HealthBars>,
    tooltips_off: ResMut<'w, crate::tooltip::TooltipsOff>,
    autosave: ResMut<'w, crate::savegame::Autosave>,
    language: ResMut<'w, crate::language::PlayerLanguage>,
}

/// Leaves the current game for the main menu (the pause menu's "Main menu", and `game_end.rs`'s dismiss): resets
/// navigation, clears the selection, switches state. The one implementation both share.
pub(crate) fn leave_to_menu(
    game: &mut GameSetup,
    nav: &mut MenuNav,
    state: &mut NextState<AppState>,
) {
    *nav = MenuNav::default();
    game.install.clear_selection();
    state.set(AppState::Menu);
}

impl GameSetup<'_> {
    /// Installs a game's already-built `map` (`spawn_game_build`/`poll_new_game_build`); the camera frames it
    /// (`LevelList` change).
    fn finish_begin(&mut self, start: Start, map: GameMap) {
        self.install.install(map);
        self.grid.0 = start != Start::NewGame;
        self.levels.set_changed();
    }
}

/// Esc in the game (not taken by an open HUD menu): pause and free the mouse.
pub(crate) fn pause_on_escape(
    blueprint: Res<crate::blueprint::Blueprint>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut nav: ResMut<MenuNav>,
    mut cursor: ResMut<VirtualCursor>,
    mut state: ResMut<NextState<AppState>>,
) {
    if blueprint.is_active() || blueprint.is_changed() {
        return;
    }
    if keys.clear_just_pressed(KeyCode::Escape) {
        *nav = MenuNav::at(Page::Paused);
        cursor.request = Some(false);
        state.set(AppState::Paused);
    }
}

/// Dev: `MENU=shortcuts|options|audio|save|load|delete|name|quickload` pauses the game on that page once it runs, `MENU=levels`
/// opens the main menu's level page, for shots.
fn menu_from_env(
    mut done: Local<bool>,
    mut nav: ResMut<MenuNav>,
    mut state: ResMut<NextState<AppState>>,
) {
    if std::mem::replace(&mut *done, true) {
        return;
    }
    let Some((stack, paused)) = std::env::var("MENU").ok().as_deref().and_then(env_stack) else {
        return;
    };
    let levels = stack.last() == Some(&Page::Levels);
    let mut fresh = MenuNav::with_stack(stack[..stack.len() - usize::from(levels)].to_vec());
    fresh.ctx = nav.ctx.clone();
    *nav = fresh;
    if levels {
        nav.open_levels();
    }
    state.set(if paused {
        AppState::Paused
    } else {
        AppState::Menu
    });
}

/// `MENU=` to the pages open, and whether over a paused game.
fn env_stack(value: &str) -> Option<(Vec<Page>, bool)> {
    use Page::*;
    Some(match value {
        "pause" => (vec![Paused], true),
        "shortcuts" => (vec![Paused, OptionsGame, Shortcuts], true),
        "options" | "audio" => (vec![Paused, OptionsSound], true),
        "options-game" => (vec![Paused, OptionsGame], true),
        "save" => (vec![Paused, SaveGame], true),
        "load" => (vec![Paused, LoadGame], true),
        "delete" => (vec![Paused, LoadGame, DeleteSave], true),
        "quickload" => (vec![ConfirmQuickLoad], true),
        "name" => (vec![Paused, SaveGame, NameSave], true),
        "levels" => (vec![Main, Levels], false),
        "credits" => (vec![Main, Credits], false),
        "notice" => (vec![Main, Notice], false),
        "tutorial" => (vec![Main, ConfirmTutorial], false),
        _ => return None,
    })
}

/// Leaving the options (whichever way) keeps their settings.
fn save_on_leaving_options(
    nav: Res<MenuNav>,
    mut was_open: Local<bool>,
    mut save: MessageWriter<SaveSettings>,
) {
    let open = nav.page().is_options() || nav.page() == Page::Shortcuts;
    if std::mem::replace(&mut *was_open, open) && !open {
        save.write(SaveSettings);
    }
}

/// What picking an entry sends out of the menu, and the typed save name.
#[derive(SystemParam)]
pub(crate) struct MenuOut<'w, 's> {
    exit: MessageWriter<'w, AppExit>,
    save: MessageWriter<'w, SaveGameTo>,
    load: MessageWriter<'w, LoadGameFrom>,
    to_load: ResMut<'w, SaveToLoad>,
    movie: MessageWriter<'w, crate::movie::PlayMovie>,
    offered: ResMut<'w, crate::levels::TutorialOffered>,
    filter: ResMut<'w, crate::levels::LevelFilter>,
    settings: MessageWriter<'w, SaveSettings>,
    name: Query<'w, 's, &'static bevy::text::EditableText, With<SaveNameField>>,
}

fn apply(
    outcome: Option<Outcome>,
    game: &mut GameSetup,
    nav: &mut MenuNav,
    state: &mut NextState<AppState>,
    out: &mut MenuOut,
) {
    let saves_dir = crate::savegame::saves_dir;
    match outcome {
        Some(Outcome::Load(i)) => {
            let Some(path) = nav.ctx.saves.get(i).map(|s| s.path.clone()) else {
                return;
            };
            if nav.root() == Page::Main {
                out.to_load.0 = Some(path);
                *game.target = crate::boot::LoadTarget::game(Start::Saved);
                state.set(AppState::Loading);
            } else {
                out.load.write(LoadGameFrom(path));
            }
        }
        Some(Outcome::QuickLoad) => match crate::savegame::quick_path() {
            Some(path) => {
                out.load.write(LoadGameFrom(path));
            }
            None => nav.note = Some(t("no-save").to_string()),
        },
        Some(Outcome::Overwrite(i)) => {
            if let Some(path) = nav.ctx.saves.get(i).map(|s| s.path.clone()) {
                out.save.write(SaveGameTo(path));
                nav.back_to_root();
            }
        }
        Some(Outcome::Delete(i)) => {
            nav.back();
            if let Some(path) = nav.ctx.saves.get(i).map(|s| s.path.clone())
                && let Err(e) = std::fs::remove_file(&path)
            {
                nav.note = Some(t_with("cannot-delete", [("why", e.to_string().into())]));
            }
        }
        Some(Outcome::SaveTyped) => {
            let typed = out
                .name
                .iter()
                .next()
                .map(|t| t.value().to_string())
                .unwrap_or_default();
            match (crate::savegame::clean_name(&typed), saves_dir()) {
                (Some(name), Some(dir)) => {
                    let path = crate::savegame::file_in(&dir, &name);
                    match nav.ctx.saves.iter().position(|s| s.path == path) {
                        Some(i) => nav.open(Page::ConfirmOverwrite(i)),
                        None => {
                            out.save.write(SaveGameTo(path));
                            nav.back_to_root();
                        }
                    }
                }
                (None, _) => nav.note = Some(t("type-a-name").to_string()),
                (_, None) => nav.note = Some(t("no-place-to-save").to_string()),
            }
        }
        Some(Outcome::Intro) => {
            out.movie.write(crate::movie::PlayMovie::Intro);
        }
        Some(Outcome::Start(s)) => {
            *game.target = crate::boot::LoadTarget::game(s);
            state.set(AppState::Loading);
        }
        Some(Outcome::PlayLevel(i)) => {
            if Some(i) == nav.ctx.tutorial && !out.offered.0 {
                out.offered.0 = true;
                out.settings.write(SaveSettings);
            }
            game.levels.index = i;
            *game.target = crate::boot::LoadTarget::game(Start::NewGame);
            state.set(AppState::Loading);
        }
        Some(Outcome::Restart) => {
            if let LoadTarget::Game { start, .. } = *game.target {
                *game.target = crate::boot::LoadTarget::game(start);
                state.set(AppState::Loading);
            }
        }
        Some(Outcome::Resume) => {
            game.cursor.request = Some(true);
            state.set(AppState::Playing);
        }
        Some(Outcome::ToggleDev) => {
            game.dev.0 = !game.dev.0;
        }
        Some(Outcome::ToggleHealthBars) => {
            game.health_bars.0 = !game.health_bars.0;
        }
        Some(Outcome::ToggleTooltips) => {
            game.tooltips_off.0 = !game.tooltips_off.0;
        }
        Some(Outcome::ToggleAutosave) => {
            game.autosave.0 = !game.autosave.0;
        }
        Some(Outcome::CycleLanguage { back }) => game.language.cycle(back),
        Some(Outcome::CycleSpeed { back }) => {
            game.speed.cycle(back, game.dev.0);
        }
        Some(Outcome::CycleVolume(slot)) => {
            let level = game.mixer.level_mut(slot);
            *level = level.cycle_up();
        }
        Some(Outcome::StepVolume(slot, delta)) => {
            let level = game.mixer.level_mut(slot);
            *level = level.step(delta);
        }
        Some(Outcome::ToggleMuteAll) => {
            game.mixer.mute_all = !game.mixer.mute_all;
        }
        Some(Outcome::CycleFilter { back }) => {
            *out.filter = out.filter.step(back);
            out.settings.write(SaveSettings);
        }
        Some(Outcome::Leave) => leave_to_menu(game, nav, state),
        Some(Outcome::Quit) => {
            out.exit.write(AppExit::Success);
        }
        Some(Outcome::OpenShop) => {
            if let Err(e) = crate::open_url::open(pages::SHOP_URL) {
                nav.note = Some(t_with("no-browser", [("why", e.to_string().into())]));
            }
        }
        None => {}
    }
}

/// Opening a page showing saves, or the menu on one, lists them again; any other page change clears the note.
fn refresh_saves(
    mut nav: ResMut<MenuNav>,
    look: Res<original_view::OriginalLook>,
    state: Res<State<AppState>>,
    mut last: Local<Option<Page>>,
) {
    let continues = !look.draws(Page::Main);
    if nav.ctx.continues != continues {
        nav.ctx.continues = continues;
    }
    let page = nav.page();
    let before = last.replace(page);
    if before == Some(page) && !state.is_changed() {
        return;
    }
    if page.lists_saves() {
        nav.ctx.saves = crate::savegame::saves_dir()
            .map(|d| crate::savegame::list(&d))
            .unwrap_or_default();
        let page = pages::SAVES_SHOWN;
        let last = nav.ctx.saves.len().saturating_sub(1) / page * page;
        nav.ctx.saves_from = nav.ctx.saves_from.min(last);
    }
    if before.is_some_and(|b| b != page) && page != Page::NameSave && page != Page::DeleteSave {
        nav.note = None;
    }
}

/// What the pages list follows the level list, the campaign's progress and the game in play.
pub(crate) fn refresh_context(
    mut nav: ResMut<MenuNav>,
    levels: Res<LevelList>,
    progress: Res<crate::levels::Progress>,
    target: Res<LoadTarget>,
    offered: Res<crate::levels::TutorialOffered>,
    (custom_won, filter): (
        Res<crate::levels::CustomWon>,
        Res<crate::levels::LevelFilter>,
    ),
    book: Res<crate::messages::MessageBook>,
) {
    let tutorial = crate::levels::tutorial(levels.originals());
    let offer = tutorial.is_some() && !offered.0;
    if nav.ctx.offer_tutorial != offer {
        nav.ctx.offer_tutorial = offer;
    }
    let start = match *target {
        LoadTarget::Game { start, .. } => Some(start),
        LoadTarget::Boot { .. } => None,
    };
    let in_tutorial =
        start == Some(Start::NewGame) && tutorial.is_some() && tutorial == Some(levels.index);
    let pause = pages::pause_kind(start, in_tutorial);
    if nav.ctx.tutorial != tutorial || nav.ctx.pause != pause {
        nav.ctx.tutorial = tutorial;
        nav.ctx.pause = pause;
    }
    let generated = levels.originals().is_empty().then_some(levels.files.len());
    if (nav.ctx.filter, nav.ctx.generated) != (*filter, generated) {
        (nav.ctx.filter, nav.ctx.generated) = (*filter, generated);
    }
    let entries =
        crate::levels::level_entries(&levels, &progress, &custom_won, |t| book.label(t, ""));
    if nav.ctx.levels != entries {
        nav.ctx.levels = entries;
        if nav.page() == Page::Levels {
            let focus = nav.ctx.level_focus();
            nav.set_focus(focus);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menu_draws_no_game_pause_draws_over_it() {
        assert_eq!(
            view(AppState::Menu),
            View {
                game: false,
                clear: Some(BACKDROP),
                menu: Some(Color::NONE)
            }
        );
        assert_eq!(
            view(AppState::Playing),
            View {
                game: true,
                clear: None,
                menu: None
            },
            "the overlay does not clear the game"
        );
        assert_eq!(
            view(AppState::Paused),
            View {
                game: true,
                clear: None,
                menu: Some(DIM)
            },
            "frozen game under a dimmed menu"
        );
    }

    #[test]
    fn menu_env_opens_pages_for_shots() {
        assert_eq!(
            env_stack("shortcuts"),
            Some((vec![Page::Paused, Page::OptionsGame, Page::Shortcuts], true))
        );
        assert_eq!(env_stack("audio"), env_stack("options"));
        assert_eq!(
            env_stack("levels"),
            Some((vec![Page::Main, Page::Levels], false))
        );
        assert_eq!(env_stack("nope"), None);
    }

    #[test]
    fn start_picked_from_env() {
        assert_eq!(start_from_env(None, false), None);
        assert_eq!(
            start_from_env(None, true),
            Some(Start::NewGame),
            "screenshots skip the menu"
        );
        assert_eq!(start_from_env(Some("menu"), true), None);
        assert_eq!(
            start_from_env(Some("sandbox-walk"), false),
            Some(Start::SandboxWalk)
        );
        assert_eq!(
            start_from_env(Some("sandbox-units"), false),
            Some(Start::SandboxUnits)
        );
        assert_eq!(
            start_from_env(Some("sandbox-buildings"), false),
            Some(Start::SandboxBuildings)
        );
        assert_eq!(
            start_from_env(Some("sandbox-worship"), false),
            Some(Start::SandboxWorship)
        );
        assert_eq!(
            start_from_env(Some("sandbox-spells"), false),
            Some(Start::SandboxSpells)
        );
        assert_eq!(
            start_from_env(Some("sandbox-vehicles"), false),
            Some(Start::SandboxVehicles)
        );
        assert_eq!(
            start_from_env(Some("sandbox-bridge"), false),
            Some(Start::SandboxBridge)
        );
        assert_eq!(
            start_from_env(Some("sandbox-whirlwind"), false),
            Some(Start::SandboxWhirlwind)
        );
    }
}
