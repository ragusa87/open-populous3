//! Our own look of the menus (Bevy UI): it draws what `MenuNav` lists and highlights, nothing more. A dusk sky
//! with a few stars behind the main menu (the pause menu sits over the dimmed game instead), the page in a framed
//! panel, entries as plain text with a gold bar fading out at both ends under the highlighted one, the options'
//! tabs underlined, the level page's levels as cards [ours: free of the original's look].

use super::nav::MenuNav;
use super::pages::{Action, NOTICE, Page, Shown, device_note, label, title};
use super::{AppState, DIM, HIGHLIGHT, ITEM, MenuSystems, TEXT};
use crate::audio::{AudioOut, DeviceMuted};
use crate::audio_mix::Mixer;
use crate::camera::OverlayCamera;
use crate::game_speed::GameSpeed;
use crate::savegame::SaveNameField;
use bevy::prelude::*;
use bevy::ui::{RadialGradientShape, UiPosition};

#[derive(Component)]
pub(super) struct MenuRoot;
#[derive(Component)]
struct MenuTitle;
#[derive(Component)]
struct MenuList;
/// The sky behind the main menu, hidden over a paused game.
#[derive(Component)]
struct MenuSky;
/// The entry at this index of `MenuNav::entries`.
#[derive(Component)]
pub(super) struct MenuItem(pub usize);
/// How an entry is drawn, kept on it for `item_visuals`.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
struct ItemStyle {
    shape: Shape,
    inert: bool,
}
/// An entry's text, with its entry's index.
#[derive(Component)]
struct ItemText(usize);

/// An entry's shape: a line of the list, a tab, a level card.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shape {
    Line,
    Tab,
    Card,
}

/// The highlighted text, brighter than `TEXT`.
const TEXT_LIT: Color = Color::srgb(1.0, 0.96, 0.84);
/// The panel the page sits in.
const PANEL: Color = Color::srgba(0.07, 0.045, 0.03, 0.86);
/// The panel's frame and the cards' at rest.
const FRAME: Color = Color::srgba(0.80, 0.56, 0.20, 0.35);
/// Stars over the main menu, and the seed of where they are.
const STARS: usize = 70;
const STAR_SEED: u32 = 0x5EED_0001;

/// Level page entries per row.
const LEVEL_COLUMNS: i32 = 5;

pub struct BevyMenuView;

impl Plugin for BevyMenuView {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, spawn_menu).add_systems(
            Update,
            (show_sky, rebuild_items, item_visuals)
                .chain()
                .after(super::input::menu_input)
                .in_set(MenuSystems)
                .run_if(in_state(AppState::Menu).or_else(in_state(AppState::Paused)))
                .run_if(super::original_view::ours_draws),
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
            root.spawn((
                MenuSky,
                Node {
                    position_type: PositionType::Absolute,
                    width: percent(100),
                    height: percent(100),
                    ..default()
                },
                BackgroundGradient(vec![sky().into(), horizon_glow().into()]),
            ))
            .with_children(|sky| {
                for star in stars(STARS, STAR_SEED) {
                    sky.spawn((
                        Node {
                            position_type: PositionType::Absolute,
                            left: percent(star.x),
                            top: percent(star.y),
                            width: px(star.size),
                            height: px(star.size),
                            border_radius: BorderRadius::MAX,
                            ..default()
                        },
                        BackgroundColor(Color::srgba(1.0, 0.97, 0.9, star.alpha)),
                    ));
                }
                sky.spawn((
                    Text::new(super::original_draw::VERSION),
                    TextFont {
                        font_size: FontSize::Px(12.0),
                        ..default()
                    },
                    TextColor(TEXT.with_alpha(0.35)),
                    Node {
                        position_type: PositionType::Absolute,
                        right: px(14),
                        bottom: px(10),
                        ..default()
                    },
                ));
            });
            root.spawn((
                Node {
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    padding: UiRect::axes(px(40), px(28)),
                    border: UiRect::all(px(1)),
                    border_radius: BorderRadius::all(px(14)),
                    ..default()
                },
                BackgroundColor(PANEL),
                BorderColor::all(FRAME),
                BoxShadow::new(
                    Color::srgba(0.0, 0.0, 0.0, 0.6),
                    px(0),
                    px(8),
                    px(4),
                    px(28),
                ),
            ))
            .with_children(|panel| {
                panel.spawn((
                    MenuTitle,
                    Text::new(""),
                    TextFont {
                        font_size: FontSize::Px(40.0),
                        ..default()
                    },
                    TextColor(TEXT),
                ));
                panel.spawn((
                    Node {
                        width: px(240),
                        height: px(2),
                        margin: UiRect::vertical(px(10)),
                        ..default()
                    },
                    BackgroundGradient::from(fading_bar(HIGHLIGHT.with_alpha(0.8))),
                ));
                panel.spawn((
                    MenuList,
                    Node {
                        flex_direction: FlexDirection::Column,
                        align_items: AlignItems::Center,
                        row_gap: px(6),
                        margin: UiRect::top(px(8)),
                        ..default()
                    },
                ));
            });
            root.spawn((
                Text::new("Up/Down: move   Enter: select   Left/Right: change   Esc: back"),
                TextFont {
                    font_size: FontSize::Px(13.0),
                    ..default()
                },
                TextColor(TEXT.with_alpha(0.55)),
                Node {
                    margin: UiRect::top(px(14)),
                    ..default()
                },
            ));
        });
}

/// The main menu's sky: night at the top, a warm dusk at the horizon.
fn sky() -> LinearGradient {
    LinearGradient::to_bottom(vec![
        ColorStop::percent(Color::srgb(0.015, 0.02, 0.06), 0),
        ColorStop::percent(Color::srgb(0.06, 0.05, 0.13), 45),
        ColorStop::percent(Color::srgb(0.24, 0.11, 0.09), 80),
        ColorStop::percent(Color::srgb(0.50, 0.25, 0.08), 100),
    ])
}

/// A glow rising from the middle of the horizon, over `sky`.
fn horizon_glow() -> RadialGradient {
    RadialGradient::new(
        UiPosition::BOTTOM,
        RadialGradientShape::Ellipse(percent(70), percent(55)),
        vec![
            ColorStop::percent(Color::srgba(1.0, 0.62, 0.25, 0.35), 0),
            ColorStop::percent(Color::srgba(1.0, 0.62, 0.25, 0.0), 100),
        ],
    )
}

/// A horizontal bar of `colour` fading out at both ends: the title's rule and the highlighted entry's bar.
fn fading_bar(colour: Color) -> LinearGradient {
    LinearGradient::to_right(vec![
        ColorStop::percent(colour.with_alpha(0.0), 0),
        ColorStop::percent(colour, 50),
        ColorStop::percent(colour.with_alpha(0.0), 100),
    ])
}

/// A star of the main menu's sky: where (percent of the window), its size (pixels) and how bright.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Star {
    x: f32,
    y: f32,
    size: f32,
    alpha: f32,
}

/// `n` stars from `seed`, the same each run, over the upper two thirds of the window (fewer and fainter towards
/// the horizon's glow).
fn stars(n: usize, seed: u32) -> Vec<Star> {
    let mut state = seed;
    let mut next = move || {
        state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (state >> 8) as f32 / (1u32 << 24) as f32
    };
    (0..n)
        .map(|_| {
            let (x, depth) = (next() * 100.0, next());
            let y = depth * depth * 66.0;
            let size = if next() < 0.15 { 2.5 } else { 1.5 };
            Star {
                x,
                y,
                size,
                alpha: (0.25 + 0.6 * next()) * (1.0 - depth * 0.6),
            }
        })
        .collect()
}

/// The sky only behind the main menu: over a paused game the menu shows the game, dimmed.
fn show_sky(state: Res<State<AppState>>, mut sky: Query<&mut Visibility, With<MenuSky>>) {
    let want = if *state.get() == AppState::Menu {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    };
    for mut v in &mut sky {
        v.set_if_neq(want);
    }
}

/// Respawns the entries when what they show changes.
fn rebuild_items(
    mut commands: Commands,
    nav: Res<MenuNav>,
    dev: Res<crate::keymap::DevMode>,
    (health_bars, tooltips_off, autosave): (
        Res<crate::units::HealthBars>,
        Res<crate::tooltip::TooltipsOff>,
        Res<crate::savegame::Autosave>,
    ),
    speed: Res<GameSpeed>,
    mixer: Res<Mixer>,
    device: Option<Res<AudioOut>>,
    muted_by_flag: Res<DeviceMuted>,
    map: Res<crate::world::CurrentMap>,
    mut last: Local<Option<(Page, Shown, Vec<(String, Action)>, Option<String>)>>,
    lists: Query<Entity, With<MenuList>>,
    mut titles: Query<(&mut Text, &mut TextFont), With<MenuTitle>>,
) {
    let page = nav.page();
    let shown = Shown {
        dev: dev.0,
        health_bars: health_bars.0,
        tooltips: !tooltips_off.0,
        autosave: autosave.0,
        speed: *speed,
        mixer: *mixer,
    };
    let entries = nav.entries();
    let now = (page, shown, entries.clone(), nav.note.clone());
    if last.as_ref() == Some(&now) {
        return;
    }
    *last = Some(now);
    for (mut t, mut font) in &mut titles {
        font.font_size = FontSize::Px(if page == Page::Main { 52.0 } else { 34.0 });
        t.0 = match page {
            Page::Shortcuts => format!(
                "{} ({})",
                title(page),
                if dev.0 { "dev mode" } else { "original keys" }
            ),
            _ => title(page).to_string(),
        };
    }
    for list in &lists {
        commands.entity(list).despawn_children().with_children(|l| {
            if page == Page::Shortcuts {
                spawn_shortcuts(l, dev.0);
            }
            if let Some(note) = device_note(device.is_some(), muted_by_flag.0)
                .filter(|_| page == Page::OptionsSound)
            {
                l.spawn((
                    Text::new(note),
                    TextFont {
                        font_size: FontSize::Px(14.0),
                        ..default()
                    },
                    TextColor(TEXT.with_alpha(0.6)),
                ));
            }
            if let Some(note) = &nav.note {
                l.spawn((
                    Text::new(note.clone()),
                    TextFont {
                        font_size: FontSize::Px(16.0),
                        ..default()
                    },
                    TextColor(HIGHLIGHT),
                ));
            }
            if page == Page::Notice {
                spawn_notice(l);
            }
            if page == Page::NameSave {
                spawn_name_field(l, &map.0.name);
            }
            spawn_entries(l, page, &entries, &shown);
        });
    }
}

/// The entries in a column; the level page's levels in a grid and the options' tabs in a row.
fn spawn_entries(
    l: &mut ChildSpawnerCommands,
    page: Page,
    entries: &[(String, Action)],
    shown: &Shown,
) {
    let (width, font) = if page.lists_saves() || page == Page::Notice {
        (560, if page == Page::Notice { 20.0 } else { 16.0 })
    } else {
        (260, 20.0)
    };
    let row = |l: &mut ChildSpawnerCommands,
               width: i32,
               items: &[(usize, &(String, Action))],
               item_width: i32,
               font: f32,
               shape: Shape| {
        l.spawn(Node {
            flex_direction: FlexDirection::Row,
            flex_wrap: FlexWrap::Wrap,
            justify_content: JustifyContent::Center,
            width: px(width),
            row_gap: px(10),
            column_gap: px(10),
            margin: UiRect::vertical(px(6)),
            ..default()
        })
        .with_children(|r| {
            for &(i, entry) in items {
                spawn_entry(r, i, entry, shown, item_width, font, shape);
            }
        });
    };
    let grouped: Vec<(usize, &(String, Action))> = entries
        .iter()
        .enumerate()
        .filter(|(_, e)| grid_entry(page, e.1))
        .collect();
    let mut grouped_done = false;
    for (i, entry) in entries.iter().enumerate() {
        if grid_entry(page, entry.1) {
            if !std::mem::replace(&mut grouped_done, true) {
                if page == Page::Levels {
                    row(l, LEVEL_COLUMNS * 150, &grouped, 140, 18.0, Shape::Card);
                } else {
                    row(l, width, &grouped, (width - 10) / 2, font, Shape::Tab);
                }
            }
            continue;
        }
        spawn_entry(l, i, entry, shown, width, font, Shape::Line);
    }
}

fn grid_entry(page: Page, action: Action) -> bool {
    match page {
        Page::Levels => action != Action::Back,
        _ => action.is_tab(),
    }
}

/// One entry; an inert one (a locked level, "No saved games") dimmed, the active tab drawn as a title.
fn spawn_entry(
    parent: &mut ChildSpawnerCommands,
    i: usize,
    (text, action): &(String, Action),
    shown: &Shown,
    width: i32,
    font: f32,
    shape: Shape,
) {
    let style = ItemStyle {
        shape,
        inert: *action == Action::Inert,
    };
    let look = look(style, *action == Action::Label, false);
    let padding = if shape == Shape::Card {
        UiRect::axes(px(12), px(14))
    } else {
        UiRect::axes(px(16), px(7))
    };
    parent
        .spawn((
            MenuItem(i),
            style,
            crate::ui_button::button(),
            Node {
                width: px(width),
                padding,
                justify_content: JustifyContent::Center,
                border: if shape == Shape::Line {
                    UiRect::ZERO
                } else {
                    UiRect::all(px(1))
                },
                border_radius: BorderRadius::all(px(if shape == Shape::Card { 10 } else { 6 })),
                ..default()
            },
            BackgroundColor(look.fill),
            BackgroundGradient::default(),
            BorderColor::all(look.frame),
        ))
        .with_children(|b| {
            let mut text = b.spawn((
                ItemText(i),
                Text::new(label((text, *action), shown)),
                TextFont {
                    font_size: FontSize::Px(font),
                    ..default()
                },
                TextColor(look.text),
            ));
            if *action == Action::OpenShop {
                text.insert(Underline);
            }
        });
}

/// How an entry looks: its text, fill, frame and whether a gold bar lies under it.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Look {
    text: Color,
    fill: Color,
    frame: Color,
    bar: bool,
}

/// An entry's look by its shape, whether it is the active tab (`Action::Label`) and whether it is highlighted.
fn look(style: ItemStyle, active_tab: bool, lit: bool) -> Look {
    let text = if style.inert {
        TEXT.with_alpha(0.3)
    } else if active_tab || lit {
        TEXT_LIT
    } else {
        TEXT.with_alpha(0.85)
    };
    let (fill, frame) = match style.shape {
        Shape::Line => (Color::NONE, Color::NONE),
        Shape::Tab if active_tab => (ITEM.with_alpha(0.55), HIGHLIGHT),
        Shape::Tab => (
            Color::NONE,
            if lit {
                HIGHLIGHT
            } else {
                FRAME.with_alpha(0.2)
            },
        ),
        Shape::Card if style.inert => (ITEM.with_alpha(0.15), FRAME.with_alpha(0.12)),
        Shape::Card => (
            ITEM.with_alpha(if lit { 0.9 } else { 0.5 }),
            if lit { HIGHLIGHT } else { FRAME },
        ),
    };
    Look {
        text,
        fill,
        frame,
        bar: lit && style.shape == Shape::Line,
    }
}

/// The new save's name: a text field, focused, holding only what a file name may (`savegame::allowed_char`).
fn spawn_name_field(list: &mut ChildSpawnerCommands, level: &str) {
    list.spawn((
        SaveNameField,
        bevy::ui_widgets::TextInput,
        bevy::text::EditableText {
            max_characters: Some(crate::savegame::NAME_MAX),
            allow_newlines: false,
            ..bevy::text::EditableText::new(crate::savegame::clean_name(level).unwrap_or_default())
        },
        bevy::text::EditableTextFilter::new(crate::savegame::allowed_char),
        bevy::input_focus::AutoFocus,
        bevy::text::TextCursorStyle::default(),
        TextLayout::no_wrap(),
        TextFont {
            font_size: FontSize::Px(20.0),
            ..default()
        },
        TextColor(TEXT),
        Node {
            width: px(420),
            padding: UiRect::axes(px(12), px(8)),
            border: UiRect::all(px(2)),
            margin: UiRect::bottom(px(6)),
            ..default()
        },
        BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.5)),
        BorderColor::all(HIGHLIGHT),
    ));
}

fn spawn_notice(list: &mut ChildSpawnerCommands) {
    for text in NOTICE {
        list.spawn((
            Text::new(text),
            TextLayout::justify(Justify::Center),
            TextFont {
                font_size: FontSize::Px(18.0),
                ..default()
            },
            TextColor(TEXT),
            Node {
                max_width: px(620),
                margin: UiRect::bottom(px(12)),
                ..default()
            },
        ));
    }
}

/// The shortcuts page's table: what each does and its keys, in two pairs of columns.
fn spawn_shortcuts(list: &mut ChildSpawnerCommands, dev: bool) {
    let font = |size: f32| TextFont {
        font_size: FontSize::Px(size),
        ..default()
    };
    list.spawn((
        Node {
            display: Display::Grid,
            grid_template_columns: vec![
                RepeatedGridTrack::fr(1, 1.2),
                RepeatedGridTrack::fr(1, 1.0),
                RepeatedGridTrack::fr(1, 1.2),
                RepeatedGridTrack::fr(1, 1.0),
            ],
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
            grid.spawn((
                Text::new(what),
                font(12.0),
                TextColor(TEXT.with_alpha(0.75)),
            ));
            grid.spawn((Text::new(keys), font(12.0), TextColor(TEXT)));
        }
    });
}

fn item_visuals(
    nav: Res<MenuNav>,
    mut items: Query<(
        &MenuItem,
        &ItemStyle,
        &mut BackgroundColor,
        &mut BackgroundGradient,
        &mut BorderColor,
    )>,
    mut texts: Query<(&ItemText, &mut TextColor)>,
) {
    let lit = nav.highlighted();
    let entries = nav.entries();
    let look_of = |i: usize, style: ItemStyle| {
        look(
            style,
            entries.get(i).is_some_and(|e| e.1 == Action::Label),
            Some(i) == lit,
        )
    };
    let mut styles = Vec::new();
    for (item, &style, mut fill, mut gradient, mut frame) in &mut items {
        let l = look_of(item.0, style);
        fill.set_if_neq(BackgroundColor(l.fill));
        frame.set_if_neq(BorderColor::all(l.frame));
        let want = if l.bar {
            BackgroundGradient::from(fading_bar(HIGHLIGHT.with_alpha(0.45)))
        } else {
            BackgroundGradient::default()
        };
        gradient.set_if_neq(want);
        styles.push((item.0, style));
    }
    for (text, mut colour) in &mut texts {
        if let Some(&(_, style)) = styles.iter().find(|(i, _)| *i == text.0) {
            colour.set_if_neq(TextColor(look_of(text.0, style).text));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_stars_are_the_same_each_run_and_stay_in_the_sky() {
        let s = stars(STARS, STAR_SEED);
        assert_eq!(s, stars(STARS, STAR_SEED));
        assert_eq!(s.len(), STARS);
        assert!(s.iter().all(|s| (0.0..100.0).contains(&s.x)
            && (0.0..=66.0).contains(&s.y)
            && s.alpha > 0.0
            && s.alpha <= 1.0));
        assert_ne!(s, stars(STARS, STAR_SEED + 1));
    }

    #[test]
    fn only_a_highlighted_line_gets_the_bar() {
        let line = ItemStyle {
            shape: Shape::Line,
            inert: false,
        };
        assert!(look(line, false, true).bar);
        assert!(!look(line, false, false).bar);
        assert!(
            !look(
                ItemStyle {
                    shape: Shape::Card,
                    inert: false
                },
                false,
                true
            )
            .bar,
            "a card shows it by its frame"
        );
        assert_eq!(
            look(
                ItemStyle {
                    shape: Shape::Card,
                    inert: false
                },
                false,
                true
            )
            .frame,
            HIGHLIGHT
        );
    }

    #[test]
    fn inert_entries_stay_dim_and_the_active_tab_reads_lit() {
        let locked = ItemStyle {
            shape: Shape::Card,
            inert: true,
        };
        assert_eq!(look(locked, false, false).text, TEXT.with_alpha(0.3));
        let tab = ItemStyle {
            shape: Shape::Tab,
            inert: false,
        };
        assert_eq!(look(tab, true, false).text, TEXT_LIT);
        assert_eq!(look(tab, true, false).frame, HIGHLIGHT);
        assert_ne!(look(tab, false, false).text, TEXT_LIT);
    }
}
