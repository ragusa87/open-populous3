//! Our own look of the menus (Bevy UI): it draws what `MenuNav` lists and highlights, nothing more.

use super::nav::MenuNav;
use super::pages::{device_note, label, title, Action, Page, Shown};
use super::{AppState, MenuSystems, DIM, HIGHLIGHT, ITEM, TEXT};
use crate::audio::{AudioOut, DeviceMuted};
use crate::audio_mix::Mixer;
use crate::camera::OverlayCamera;
use crate::game_speed::GameSpeed;
use crate::savegame::SaveNameField;
use bevy::prelude::*;

#[derive(Component)]
pub(super) struct MenuRoot;
#[derive(Component)]
struct MenuTitle;
#[derive(Component)]
struct MenuList;
/// The entry at this index of `MenuNav::entries`.
#[derive(Component)]
pub(super) struct MenuItem(pub usize);

/// Level page entries per row.
const LEVEL_COLUMNS: i32 = 5;

pub struct BevyMenuView;

impl Plugin for BevyMenuView {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, spawn_menu).add_systems(
            Update,
            (rebuild_items, item_visuals).chain().after(super::input::menu_input).in_set(MenuSystems).run_if(in_state(AppState::Menu).or_else(in_state(AppState::Paused))),
        );
    }
}

fn spawn_menu(mut commands: Commands, overlay: Single<Entity, With<OverlayCamera>>) {
    commands
        .spawn((
            MenuRoot,
            Node {
                position_type: PositionType::Absolute,
                width: percent(100),
                height: percent(100),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                row_gap: px(14),
                ..default()
            },
            BackgroundColor(DIM),
            GlobalZIndex(i32::MAX - 10),
            UiTargetCamera(*overlay),
            Visibility::Hidden,
        ))
        .with_children(|root| {
            root.spawn((MenuTitle, Text::new(""), TextFont { font_size: FontSize::Px(40.0), ..default() }, TextColor(TEXT)));
            root.spawn((MenuList, Node { flex_direction: FlexDirection::Column, align_items: AlignItems::Center, row_gap: px(8), margin: UiRect::top(px(12)), ..default() }));
            root.spawn((
                Text::new("Up/Down: move   Enter: select   Left/Right: change   Esc: back"),
                TextFont { font_size: FontSize::Px(13.0), ..default() },
                TextColor(TEXT.with_alpha(0.6)),
                Node { margin: UiRect::top(px(20)), ..default() },
            ));
        });
}

/// Respawns the entries when what they show changes.
fn rebuild_items(
    mut commands: Commands,
    nav: Res<MenuNav>,
    dev: Res<crate::keymap::DevMode>,
    speed: Res<GameSpeed>,
    mixer: Res<Mixer>,
    device: Option<Res<AudioOut>>,
    muted_by_flag: Res<DeviceMuted>,
    map: Res<crate::world::CurrentMap>,
    mut last: Local<Option<(Page, Shown, Vec<(String, Action)>, Option<String>)>>,
    lists: Query<Entity, With<MenuList>>,
    mut titles: Query<&mut Text, With<MenuTitle>>,
) {
    let page = nav.page();
    let shown = Shown { dev: dev.0, speed: *speed, mixer: *mixer };
    let entries = nav.entries();
    let now = (page, shown, entries.clone(), nav.note.clone());
    if last.as_ref() == Some(&now) {
        return;
    }
    *last = Some(now);
    for mut t in &mut titles {
        t.0 = match page {
            Page::Shortcuts => format!("{} ({})", title(page), if dev.0 { "dev mode" } else { "original keys" }),
            _ => title(page).to_string(),
        };
    }
    for list in &lists {
        commands.entity(list).despawn_children().with_children(|l| {
            if page == Page::Shortcuts {
                spawn_shortcuts(l, dev.0);
            }
            if let Some(note) = device_note(device.is_some(), muted_by_flag.0).filter(|_| page == Page::OptionsSound) {
                l.spawn((Text::new(note), TextFont { font_size: FontSize::Px(14.0), ..default() }, TextColor(TEXT.with_alpha(0.6))));
            }
            if let Some(note) = &nav.note {
                l.spawn((Text::new(note.clone()), TextFont { font_size: FontSize::Px(16.0), ..default() }, TextColor(HIGHLIGHT)));
            }
            if page == Page::NameSave {
                spawn_name_field(l, &map.0.name);
            }
            spawn_entries(l, page, &entries, &shown);
        });
    }
}

/// The entries in a column; the level page's levels in a grid and the options' tabs in a row.
fn spawn_entries(l: &mut ChildSpawnerCommands, page: Page, entries: &[(String, Action)], shown: &Shown) {
    let (width, font) = if page.lists_saves() { (560, 16.0) } else { (260, 20.0) };
    let row = |l: &mut ChildSpawnerCommands, width: i32, items: &[(usize, &(String, Action))], item_width: i32, font: f32| {
        l.spawn(Node { flex_direction: FlexDirection::Row, flex_wrap: FlexWrap::Wrap, justify_content: JustifyContent::Center, width: px(width), row_gap: px(8), column_gap: px(8), ..default() })
            .with_children(|r| {
                for &(i, entry) in items {
                    spawn_entry(r, i, entry, shown, item_width, font);
                }
            });
    };
    let grouped: Vec<(usize, &(String, Action))> = entries.iter().enumerate().filter(|(_, e)| grid_entry(page, e.1)).collect();
    let mut grouped_done = false;
    for (i, entry) in entries.iter().enumerate() {
        if grid_entry(page, entry.1) {
            if !std::mem::replace(&mut grouped_done, true) {
                if page == Page::Levels {
                    row(l, LEVEL_COLUMNS * 150, &grouped, 140, 18.0);
                } else {
                    row(l, width, &grouped, 126, font);
                }
            }
            continue;
        }
        spawn_entry(l, i, entry, shown, width, font);
    }
}

fn grid_entry(page: Page, action: Action) -> bool {
    match page {
        Page::Levels => action != Action::Back,
        _ => action.is_tab(),
    }
}

/// One entry; an inert one (a locked level, "No saved games") dimmed, the active tab drawn as a title.
fn spawn_entry(parent: &mut ChildSpawnerCommands, i: usize, (text, action): &(String, Action), shown: &Shown, width: i32, font: f32) {
    let (background, color) = match action {
        Action::Inert => (ITEM.with_alpha(0.35), TEXT.with_alpha(0.35)),
        Action::Label => (Color::NONE, HIGHLIGHT),
        _ => (ITEM, TEXT),
    };
    parent
        .spawn((
            MenuItem(i),
            crate::ui_button::button(),
            Node { width: px(width), padding: UiRect::axes(px(16), px(8)), justify_content: JustifyContent::Center, border: UiRect::all(px(2)), ..default() },
            BackgroundColor(background),
            BorderColor::all(Color::NONE),
        ))
        .with_child((Text::new(label((text, *action), shown)), TextFont { font_size: FontSize::Px(font), ..default() }, TextColor(color)));
}

/// The new save's name: a text field, focused, holding only what a file name may (`savegame::allowed_char`).
fn spawn_name_field(list: &mut ChildSpawnerCommands, level: &str) {
    list.spawn((
        SaveNameField,
        bevy::ui_widgets::TextInput,
        bevy::text::EditableText { max_characters: Some(crate::savegame::NAME_MAX), allow_newlines: false, ..bevy::text::EditableText::new(crate::savegame::clean_name(level).unwrap_or_default()) },
        bevy::text::EditableTextFilter::new(crate::savegame::allowed_char),
        bevy::input_focus::AutoFocus,
        bevy::text::TextCursorStyle::default(),
        TextLayout::no_wrap(),
        TextFont { font_size: FontSize::Px(20.0), ..default() },
        TextColor(TEXT),
        Node { width: px(420), padding: UiRect::axes(px(12), px(8)), border: UiRect::all(px(2)), margin: UiRect::bottom(px(6)), ..default() },
        BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.5)),
        BorderColor::all(HIGHLIGHT),
    ));
}

/// The shortcuts page's table: what each does and its keys, in two pairs of columns.
fn spawn_shortcuts(list: &mut ChildSpawnerCommands, dev: bool) {
    let font = |size: f32| TextFont { font_size: FontSize::Px(size), ..default() };
    list.spawn((
        Node {
            display: Display::Grid,
            grid_template_columns: vec![RepeatedGridTrack::fr(1, 1.2), RepeatedGridTrack::fr(1, 1.0), RepeatedGridTrack::fr(1, 1.2), RepeatedGridTrack::fr(1, 1.0)],
            width: Val::Vw(90.0),
            max_width: px(1100),
            column_gap: px(14),
            row_gap: px(2),
            padding: UiRect::all(px(12)),
            margin: UiRect::bottom(px(8)),
            ..default()
        },
        BackgroundColor(ITEM),
    ))
    .with_children(|grid| {
        for (what, keys) in crate::keymap::shortcut_lines(dev) {
            grid.spawn((Text::new(what), font(12.0), TextColor(TEXT.with_alpha(0.75))));
            grid.spawn((Text::new(keys), font(12.0), TextColor(TEXT)));
        }
    });
}

fn item_visuals(nav: Res<MenuNav>, mut q: Query<(&MenuItem, &mut BorderColor)>) {
    let lit = nav.highlighted();
    for (item, mut border) in &mut q {
        *border = BorderColor::all(if Some(item.0) == lit { HIGHLIGHT } else { Color::NONE });
    }
}
