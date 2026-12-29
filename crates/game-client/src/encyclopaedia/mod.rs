//! The Encyclopaedia (ui-and-editor.md "Encyclopaedia", rev/menus.md "Encyclopaedia"): linked pages about the land, the
//! buildings, the spells... over the paused game. F1 or the panel's "?" opens it on what the pointer is over, else on
//! the page last read. The pages are the original's language texts with its files, our own words (`ours`) without.

mod markup;
mod ours;
pub mod topics;
mod view;

use crate::audio::{PlaySound, SoundCue};
use crate::hud::panel_tooltip::HelpText;
use crate::keymap::{Shortcut, Shortcuts};
use crate::menu::AppState;
use crate::ui_button::Interaction;
use crate::units::PLAYER;
use crate::virtual_cursor::VirtualCursor;
use crate::world::{CurrentMap, LevelList};
use bevy::picking::PickingSystems;
use bevy::prelude::*;
use game_core::map::GameMap;
use pop3_format::language::Language;
use topics::{HOME, History, NOT_DISCOVERED};

pub struct EncyclopaediaPlugin;

impl Plugin for EncyclopaediaPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Pages>()
            .init_resource::<QueryMode>()
            .add_message::<OpenPage>()
            .add_plugins(view::EncyclopaediaViewPlugin)
            .add_systems(Startup, load_texts)
            .add_systems(
                PreUpdate,
                query_click
                    .after(PickingSystems::Last)
                    .after(crate::ui_button::ButtonSystems)
                    .run_if(in_state(AppState::Playing)),
            )
            .add_systems(
                Update,
                (query_button, open_from_env, open)
                    .chain()
                    .in_set(crate::menu::Gameplay)
                    .run_if(in_state(AppState::Playing)),
            )
            .add_systems(
                Update,
                close_keys
                    .before(crate::virtual_cursor::toggle_capture)
                    .run_if(in_state(AppState::Reading)),
            );
    }
}

/// Opens the Encyclopaedia at this topic, or on what the pointer is over.
#[derive(Message, Clone, Copy, Debug)]
pub struct OpenPage(pub Option<usize>);

/// The pages read, and where their words come from.
#[derive(Resource, Default)]
pub struct Pages {
    history: History,
    language: Option<Language>,
}

impl Pages {
    fn text(&self, topic: usize) -> &str {
        self.language
            .as_ref()
            .and_then(|l| l.get(topics::FIRST_TEXT + topic))
            .filter(|t| !t.trim().is_empty())
            .unwrap_or_else(|| ours::text(topic))
    }
}

/// The original panel's "?" was clicked: the next click on a panel widget opens its page instead.
#[derive(Resource, Default)]
pub struct QueryMode(pub bool);

/// The panel's "?" button. `asks`: it waits for a widget to be clicked (`QueryMode`), else it opens at once.
#[derive(Component)]
pub struct QueryButton {
    pub asks: bool,
}

fn load_texts(levels: Res<LevelList>, mut pages: ResMut<Pages>) {
    let Some(install) = levels.data_dir.parent().filter(|_| levels.original_files) else {
        return;
    };
    let dir = pop3_format::install::subdir(install, "language");
    pages.language = Language::load(&dir, 0)
        .map_err(|e| warn!("encyclopaedia texts: {e}"))
        .ok();
}

/// In query mode a click on a widget is a question: the widget and the world never see it. A click elsewhere, or the
/// right button, ends the mode.
fn query_click(
    mut query: ResMut<QueryMode>,
    mut mouse: ResMut<ButtonInput<MouseButton>>,
    mut widgets: Query<(&mut Interaction, Option<&HelpText>)>,
    mut open: MessageWriter<OpenPage>,
) {
    if !query.0 {
        return;
    }
    let right = mouse.just_pressed(MouseButton::Right);
    if !right && !mouse.just_pressed(MouseButton::Left) {
        return;
    }
    query.0 = false;
    let mut page = None;
    for (mut i, help) in &mut widgets {
        if *i == Interaction::Pressed {
            *i = Interaction::Hovered;
            let id = help.and_then(|h| h.0.as_ref()).map(|h| h.0);
            page = page.or(Some(topics::of_widget(id.unwrap_or_default())));
        }
    }
    mouse.reset(MouseButton::Left);
    mouse.reset(MouseButton::Right);
    if let Some(page) = page.filter(|_| !right) {
        open.write(OpenPage(Some(page)));
    }
}

fn query_button(
    buttons: Query<(&Interaction, &QueryButton), Changed<Interaction>>,
    mut query: ResMut<QueryMode>,
    mut open: MessageWriter<OpenPage>,
) {
    for (_, b) in buttons.iter().filter(|(i, _)| **i == Interaction::Pressed) {
        if b.asks {
            query.0 = true;
        } else {
            open.write(OpenPage(None));
        }
    }
}

/// Dev: `READ=n` opens topic `n` as the game starts, for shots.
fn open_from_env(mut done: Local<bool>, mut open: MessageWriter<OpenPage>) {
    if std::mem::replace(&mut *done, true) {
        return;
    }
    if let Some(n) = std::env::var("READ").ok().and_then(|v| v.parse().ok()) {
        open.write(OpenPage(Some(n)));
    }
}

/// A tile or tab of our own panel, which has no numbered tooltip.
type OurTile = (
    Option<&'static crate::hud::spells::Tile>,
    Option<&'static crate::hud::build::BuildTile>,
    Option<&'static crate::hud::TabButton>,
);

/// The page of a tile or tab of our panel: a spell's, a building's, a tab's.
fn of_our_tile(
    map: &GameMap,
    (spell, build, tab): bevy::ecs::query::ROQueryItem<'_, '_, OurTile>,
) -> Option<usize> {
    let spell = spell
        .and_then(|t| crate::hud::spells::player_book(map).slots.get(t.0))
        .and_then(|s| topics::of_spell(s.kind));
    let build = || crate::hud::build::plan_at(build?.0).and_then(topics::of_plan);
    let tab = || topics::OUR_TABS.get(tab?.0).copied();
    spell.or_else(build).or_else(tab)
}

fn open(
    keys: Shortcuts,
    mut asked: MessageReader<OpenPage>,
    widgets: Query<(&Interaction, &HelpText)>,
    ours: Query<(&Interaction, OurTile), Without<HelpText>>,
    hovered: Res<crate::hover::Hovered>,
    cell: Res<crate::cell_debug::HoveredCell>,
    map: Res<CurrentMap>,
    mut pages: ResMut<Pages>,
    mut query: ResMut<QueryMode>,
    mut cursor: ResMut<VirtualCursor>,
    mut state: ResMut<NextState<AppState>>,
    mut sounds: MessageWriter<PlaySound>,
) {
    let asked = asked.read().last().copied();
    let key = keys.just_pressed(Shortcut::Encyclopaedia);
    if asked.is_none() && !key || map.0.messages.holds_turn() {
        return;
    }
    let widget = || {
        widgets
            .iter()
            .find(|(i, h)| **i != Interaction::None && h.0.is_some())
            .and_then(|(_, h)| h.0.as_ref())
            .map(|h| topics::of_widget(h.0))
    };
    let tile = || {
        ours.iter()
            .filter(|(i, _)| **i != Interaction::None)
            .find_map(|(_, t)| of_our_tile(&map.0, t))
    };
    let world = || {
        hovered
            .0
            .and_then(|t| topics::of_thing(&map.0, t))
            .or_else(|| topics::of_ground(&map.0, cell.0?))
    };
    let page = asked
        .and_then(|a| a.0)
        .or_else(widget)
        .or_else(tile)
        .or_else(world);
    if let Some(page) = page {
        pages.history.open(allowed(&map, page));
    }
    query.0 = false;
    cursor.request = Some(false);
    state.set(AppState::Reading);
    sounds.write(PlaySound::flat(SoundCue::PageTurn));
}

/// Topic `n`, or the page saying it is not discovered yet.
fn allowed(map: &CurrentMap, n: usize) -> usize {
    if topics::open_to(&map.0, PLAYER, n) {
        n
    } else {
        NOT_DISCOVERED
    }
}

/// Esc and F1 close it.
fn close_keys(
    mut raw: ResMut<ButtonInput<KeyCode>>,
    mut cursor: ResMut<VirtualCursor>,
    mut state: ResMut<NextState<AppState>>,
) {
    let esc = raw.clear_just_pressed(KeyCode::Escape);
    if raw.clear_just_pressed(KeyCode::F1) || esc {
        close(&mut cursor, &mut state);
    }
}

fn close(cursor: &mut VirtualCursor, state: &mut NextState<AppState>) {
    cursor.request = Some(true);
    state.set(AppState::Playing);
}

/// What a click in the window does.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
enum Choice {
    Back,
    Forward,
    Home,
    Close,
}

impl Choice {
    const ALL: [(Choice, &'static str); 4] = [
        (Choice::Back, "Back"),
        (Choice::Forward, "Forward"),
        (Choice::Home, "Home"),
        (Choice::Close, "Close"),
    ];
}

/// Buttons and links, on the press; a sound when the page changes.
fn clicks(
    choices: Query<(&Choice, &Interaction), Changed<Interaction>>,
    links: Query<(&view::LinkPiece, &Interaction), Changed<Interaction>>,
    map: Res<CurrentMap>,
    mut pages: ResMut<Pages>,
    mut cursor: ResMut<VirtualCursor>,
    mut state: ResMut<NextState<AppState>>,
    mut sounds: MessageWriter<PlaySound>,
) {
    let link = links
        .iter()
        .find(|(_, i)| **i == Interaction::Pressed)
        .map(|(l, _)| l.topic);
    let choice = choices
        .iter()
        .find(|(_, i)| **i == Interaction::Pressed)
        .map(|(c, _)| *c);
    if choice == Some(Choice::Close) {
        return close(&mut cursor, &mut state);
    }
    if link.is_none() && choice.is_none() {
        return;
    }
    let read = &mut pages.bypass_change_detection().history;
    let turned = match (link, choice) {
        (Some(n), _) => read.open(allowed(&map, n)),
        (_, Some(Choice::Back)) => read.back(),
        (_, Some(Choice::Forward)) => read.forward(),
        _ => read.open(HOME),
    };
    if turned {
        pages.set_changed();
        sounds.write(PlaySound::flat(SoundCue::Click));
        sounds.write(PlaySound::flat(SoundCue::PageTurn));
    }
}
