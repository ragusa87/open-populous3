//! Our own look of the menus (Bevy UI): it draws what `MenuNav` lists and highlights, nothing more. Behind the main
//! menu a painted scene (`scene`), its entries as cards on the left, the other pages in a panel at the same place;
//! the pause menu's panel sits over the dimmed game instead. Sizes are in pixels of the mock-up (`scene_motion::SIZE`),
//! scaled to the window (`Scale`) [ours: free of the original's look].

use super::nav::MenuNav;
use super::pages::{Action, Page, Shown, device_note, label, title};
use super::scene::{self, MenuScene, SceneClock, SceneMaterial};
use super::scene_motion::{SIZE, approach, breathe};
use super::slide::{SlideIn, slide};
use super::{AppState, DIM, MenuSystems};
use crate::audio::{AudioOut, DeviceMuted};
use crate::audio_mix::Mixer;
use crate::camera::OverlayCamera;
use crate::game_speed::GameSpeed;
use crate::savegame::SaveNameField;
use crate::texts::t;
use bevy::prelude::*;
use bevy::ui::UiTransform;

#[derive(Component)]
pub(super) struct MenuRoot;
/// Everything over the scene, rebuilt when what it shows changes.
#[derive(Component)]
struct MenuPage;
/// The entry at this index of `MenuNav::entries`.
#[derive(Component)]
pub(super) struct MenuItem(pub usize);
/// How an entry is drawn, kept on it for `item_visuals`.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
struct ItemStyle {
    shape: Shape,
    inert: bool,
}
/// How lit an entry is, 0 to 1, following the highlight.
#[derive(Component)]
struct Glow(f32);
/// An entry's text or icon, with its entry's index.
#[derive(Component)]
struct ItemText(usize);
#[derive(Component)]
struct ItemIcon(usize);
/// The level page's briefing of the focused level.
#[derive(Component)]
struct Briefing;

/// An entry's shape: a card, a tab, a line to read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shape {
    Card,
    Tab,
    Note,
}

const ACCENT: Color = Color::srgb(0.941, 0.659, 0.235);
const TEXT: Color = Color::srgb(0.984, 0.875, 0.651);
const TEXT_LIT: Color = Color::srgb(1.0, 0.953, 0.851);
const TEXT_SOFT: Color = Color::srgb(0.906, 0.8, 0.612);
const PANEL: Color = Color::srgba(0.094, 0.078, 0.09, 0.9);
const FRAME: Color = Color::srgba(0.984, 0.875, 0.651, 0.14);
const KEY_CAP: Color = Color::srgba(0.47, 0.37, 0.31, 0.55);
/// The lit entry's two ends.
const LIT: [Color; 2] = [
    Color::srgb(0.612, 0.404, 0.141),
    Color::srgb(0.459, 0.286, 0.098),
];

/// Where the main menu's entries and the other pages start, and how wide the entries are.
const LEFT: f32 = 64.0;
const TOP: f32 = 167.0;
const MENU_WIDTH: f32 = 398.0;
/// The height a page's entries share, and the least and most one takes.
const LINES_HEIGHT: f32 = 500.0;
const LINE_HEIGHT: (f32, f32) = (32.0, 54.0);
const LINE_GAP: f32 = 7.0;
/// The room kept under the level page's entries for a briefing: about five lines.
const BRIEFING_HEIGHT: f32 = 104.0;
/// Level page entries per row.
const LEVEL_COLUMNS: f32 = 5.0;

/// The menu's resolution: window pixels per mock-up pixel.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Scale(f32);

impl Scale {
    /// The whole mock-up fits in the window, but texts stay readable in a tiny one.
    fn of(window: Vec2) -> Self {
        Scale((window / SIZE).min_element().max(0.65))
    }

    fn px(self, v: f32) -> Val {
        px(v * self.0)
    }

    fn font(self, size: f32) -> TextFont {
        TextFont {
            font_size: FontSize::Px((size * self.0).max(10.0)),
            ..default()
        }
    }
}

/// The pictures of the interface.
#[derive(Resource)]
struct MenuIcons {
    logo: Handle<Image>,
    icons: Vec<(&'static str, Handle<Image>)>,
}

impl MenuIcons {
    const NAMES: [&'static str; 8] = [
        "continue",
        "new-game",
        "tutorial",
        "load-game",
        "sandbox",
        "options",
        "credits",
        "quit",
    ];

    fn load(server: &AssetServer) -> Self {
        MenuIcons {
            logo: server.load("menu/logo.png"),
            icons: Self::NAMES
                .map(|n| (n, server.load(format!("menu/icons/{n}.png"))))
                .into(),
        }
    }

    fn get(&self, name: &str) -> Option<Handle<Image>> {
        let found = self.icons.iter().find(|(n, _)| *n == name);
        found.map(|(_, image)| image.clone())
    }
}

/// A main menu entry's icon, and for the ways into a game a line about it (`last`: about the last save).
type Card = (&'static str, Option<String>);

fn main_card(action: Action, last: Option<&str>) -> Option<Card> {
    let hint = |text: &str| Some(text.to_string());
    Some(match action {
        Action::Load(_) => ("continue", last.map(str::to_string)),
        Action::NewGame => ("new-game", hint(t("new-game-hint"))),
        Action::Tutorial => ("tutorial", hint(t("tutorial-hint"))),
        Action::Open(Page::LoadGame) => ("load-game", hint(t("load-game-hint"))),
        Action::Open(Page::Sandbox) => ("sandbox", hint(t("sandbox-hint"))),
        Action::Open(Page::OptionsSound) => ("options", None),
        Action::Open(Page::Credits) => ("credits", None),
        Action::Open(Page::ConfirmQuit) => ("quit", None),
        _ => return None,
    })
}

/// How tall the main menu's tall and short cards are, `n` entries of them: with all eight they leave the keys their room.
fn card_heights(n: usize) -> (f32, f32) {
    if n > 7 { (69.0, 53.0) } else { (82.0, 61.0) }
}

pub struct BevyMenuView;

impl Plugin for BevyMenuView {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, spawn_menu).add_systems(
            Update,
            (show_scene, rebuild_page, show_briefing, item_visuals, slide)
                .chain()
                .after(super::input::menu_input)
                .in_set(MenuSystems)
                .run_if(in_state(AppState::Menu).or_else(in_state(AppState::Paused)))
                .run_if(super::original_view::ours_draws),
        );
    }
}

fn spawn_menu(
    mut commands: Commands,
    overlay: Single<Entity, With<OverlayCamera>>,
    server: Res<AssetServer>,
    mut materials: ResMut<Assets<SceneMaterial>>,
    mut tracked: ResMut<crate::boot::TrackedAssets>,
    mut clock: ResMut<SceneClock>,
) {
    let icons = MenuIcons::load(&server);
    tracked.0.push(icons.logo.clone().untyped());
    tracked
        .0
        .extend(icons.icons.iter().map(|(_, h)| h.clone().untyped()));
    commands.insert_resource(icons);
    let full = || Node {
        position_type: PositionType::Absolute,
        width: percent(100),
        height: percent(100),
        ..default()
    };
    commands
        .spawn((
            MenuRoot,
            full(),
            BackgroundColor(DIM),
            GlobalZIndex(i32::MAX - 10),
            UiTargetCamera(*overlay),
            Visibility::Hidden,
        ))
        .with_children(|root| {
            scene::spawn(root, &server, &mut materials, &mut tracked, &mut clock.0);
            root.spawn((MenuPage, full()));
        });
}

/// The scene only behind the main menu: over a paused game the menu shows the game, dimmed.
fn show_scene(state: Res<State<AppState>>, mut scene: Query<&mut Visibility, With<MenuScene>>) {
    let want = if *state.get() == AppState::Menu {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    };
    for mut v in &mut scene {
        v.set_if_neq(want);
    }
}

/// How a page comes in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Entrance {
    /// The main menu for the first time: title, entries one by one, then the foot.
    Intro,
    /// Another page: its panel or its entries only.
    Page,
    /// The same page redrawn, or a still capture.
    None,
}

fn entrance(before: Option<Page>, page: Page, still: bool) -> Entrance {
    match before {
        _ if still => Entrance::None,
        Some(b) if b == page || (b.is_options() && page.is_options()) => Entrance::None,
        None | Some(Page::Notice) if page == Page::Main => Entrance::Intro,
        _ => Entrance::Page,
    }
}

/// What the page drawn shows: it is rebuilt when this changes.
#[derive(Clone, PartialEq)]
struct Drawn {
    page: Page,
    shown: Shown,
    entries: Vec<(String, Action)>,
    note: Option<String>,
    /// About the save the main menu continues.
    last_save: Option<String>,
    /// Room for a level's briefing.
    briefings: bool,
    paused: bool,
    scale: Scale,
}

impl Drawn {
    /// A new window size alone does not redraw the name field, which would lose what is typed.
    fn stands_for(&self, now: &Drawn) -> bool {
        let same_size = Drawn {
            scale: now.scale,
            ..self.clone()
        };
        self == now || (now.page == Page::NameSave && same_size == *now)
    }
}

/// What the pages are drawn with.
struct Look<'a> {
    scale: Scale,
    icons: &'a MenuIcons,
    lit: Option<usize>,
    entrance: Entrance,
}

impl Look<'_> {
    /// Sliding in from the left, `order` places after the first.
    fn slide(&self, order: usize) -> SlideIn {
        let from = Vec2::new(-(LEFT + MENU_WIDTH) * 1.2 * self.scale.0, 0.0);
        match self.entrance {
            Entrance::Intro => SlideIn::new(from, 0.2 + 0.07 * order as f32, 0.6),
            Entrance::Page => SlideIn::new(from * 0.15, 0.0, 0.3),
            Entrance::None => SlideIn::new(Vec2::ZERO, 0.0, 0.1),
        }
    }

    /// Sliding in from above or below, the intro only.
    fn rise(&self, by: f32, delay: f32) -> SlideIn {
        let from = if self.entrance == Entrance::Intro {
            Vec2::new(0.0, by * self.scale.0)
        } else {
            Vec2::ZERO
        };
        SlideIn::new(from, delay, 0.8)
    }

    fn text(&self, text: &str, size: f32, colour: Color) -> impl Bundle + use<> {
        (
            Text::new(text),
            self.scale.font(size),
            TextColor(colour),
            TextLayout::no_wrap(),
        )
    }

    fn rule(&self, below: f32) -> impl Bundle + use<> {
        (
            Node {
                width: percent(100),
                height: px(1),
                flex_shrink: 0.0,
                margin: UiRect::bottom(self.scale.px(below)),
                ..default()
            },
            BackgroundGradient::from(LinearGradient::to_right(vec![
                ColorStop::percent(FRAME.with_alpha(0.0), 0),
                ColorStop::percent(FRAME.with_alpha(0.45), 50),
                ColorStop::percent(FRAME.with_alpha(0.0), 100),
            ])),
        )
    }
}

fn rebuild_page(
    mut commands: Commands,
    nav: Res<MenuNav>,
    dev: Res<crate::keymap::DevMode>,
    (health_bars, tooltips_off, autosave, language): (
        Res<crate::units::HealthBars>,
        Res<crate::tooltip::TooltipsOff>,
        Res<crate::savegame::Autosave>,
        Res<crate::language::PlayerLanguage>,
    ),
    speed: Res<GameSpeed>,
    mixer: Res<Mixer>,
    (device, muted_by_flag): (Option<Res<AudioOut>>, Res<DeviceMuted>),
    map: Res<crate::world::CurrentMap>,
    state: Res<State<AppState>>,
    icons: Res<MenuIcons>,
    camera: Single<&Camera, With<OverlayCamera>>,
    holder: Single<Entity, With<MenuPage>>,
    mut last: Local<Option<Drawn>>,
    mut still: Local<Option<bool>>,
) {
    let now = Drawn {
        page: nav.page(),
        shown: Shown {
            dev: dev.0,
            health_bars: health_bars.0,
            tooltips: !tooltips_off.0,
            autosave: autosave.0,
            language: language.now,
            speed: *speed,
            mixer: *mixer,
        },
        entries: nav.entries(),
        note: nav.note.clone(),
        last_save: nav.ctx.last_save().and_then(|s| s.level_and_time()),
        briefings: nav.page() == Page::Levels
            && nav
                .entries()
                .iter()
                .any(|e| nav.ctx.briefing(e.1).is_some()),
        paused: *state.get() == AppState::Paused,
        scale: Scale::of(camera.logical_viewport_size().unwrap_or(SIZE)),
    };
    if last.as_ref().is_some_and(|l| l.stands_for(&now)) {
        return;
    }
    let still = *still.get_or_insert_with(|| {
        let capture = crate::dev::Capture::from_env(|k| std::env::var(k).ok());
        matches!(capture, Some(crate::dev::Capture::Shot(_)))
    });
    let before = last.as_ref().filter(|l| l.paused == now.paused);
    let look = Look {
        scale: now.scale,
        icons: &icons,
        lit: nav.highlighted(),
        entrance: entrance(before.map(|l| l.page), now.page, still),
    };
    commands
        .entity(*holder)
        .despawn_children()
        .with_children(|root| {
            let whole = fills_the_window(now.page);
            if !now.paused && !whole {
                spawn_brand(root, &look);
            }
            if now.page == Page::Main {
                spawn_main(root, &look, &now);
            } else {
                spawn_panel(root, &look, &now, |list| {
                    let device = device_note(device.is_some(), muted_by_flag.0)
                        .filter(|_| now.page == Page::OptionsSound);
                    if let Some(note) = device {
                        list.spawn(look.text(note, 17.0, TEXT_SOFT));
                    }
                    if let Some(note) = &now.note {
                        list.spawn(look.text(note, 20.0, ACCENT));
                    }
                    match now.page {
                        Page::Shortcuts => spawn_shortcuts(list, &look, dev.0),
                        Page::Notice => spawn_notice(list, &look),
                        Page::NameSave => spawn_name_field(list, &look, &map.0.name),
                        _ => {}
                    }
                });
            }
            if !whole {
                spawn_foot(root, &look, now.paused);
            }
        });
    *last = Some(now);
}

/// Changed in place: the page is not rebuilt as the focus moves.
fn show_briefing(nav: Res<MenuNav>, mut texts: Query<&mut Text, With<Briefing>>) {
    let briefing = nav.briefing().unwrap_or_default();
    for mut text in &mut texts {
        if text.0 != briefing {
            text.0 = briefing.to_string();
        }
    }
}

fn spawn_brand(root: &mut ChildSpawnerCommands, look: &Look) {
    let s = look.scale;
    root.spawn((
        Node {
            position_type: PositionType::Absolute,
            left: s.px(70.0),
            top: s.px(50.0),
            align_items: AlignItems::Center,
            column_gap: s.px(24.0),
            ..default()
        },
        look.rise(-140.0, 0.0),
    ))
    .with_children(|brand| {
        brand.spawn((
            Node {
                height: s.px(66.0),
                ..default()
            },
            ImageNode::new(look.icons.logo.clone()).with_color(TEXT),
        ));
        brand.spawn(look.text(title(Page::Main), 43.5, TEXT));
    });
}

/// The main menu: the ways into a game as tall cards, the rest under a rule.
fn spawn_main(root: &mut ChildSpawnerCommands, look: &Look, now: &Drawn) {
    let s = look.scale;
    root.spawn(Node {
        position_type: PositionType::Absolute,
        left: s.px(LEFT),
        top: s.px(TOP),
        width: s.px(MENU_WIDTH),
        flex_direction: FlexDirection::Column,
        row_gap: s.px(9.0),
        ..default()
    })
    .with_children(|menu| {
        menu.spawn((look.rule(17.0), look.slide(0)));
        if let Some(note) = &now.note {
            menu.spawn(look.text(note, 18.0, ACCENT));
        }
        let heights = card_heights(now.entries.len());
        let mut tall_before = true;
        for (i, entry) in now.entries.iter().enumerate() {
            let card = main_card(entry.1, now.last_save.as_deref());
            let tall = card.as_ref().is_some_and(|(_, hint)| hint.is_some());
            if tall_before && !tall {
                menu.spawn((look.rule(12.0), look.slide(i)));
            }
            tall_before = tall;
            let size = CardSize {
                width: percent(100),
                height: if tall { heights.0 } else { heights.1 },
                font: if tall { 26.0 } else { 23.0 },
                pad: 26.0,
            };
            menu.spawn((
                Node {
                    width: percent(100),
                    ..default()
                },
                look.slide(i + 1),
            ))
            .with_children(|place| {
                spawn_entry(place, look, i, entry, &now.shown, size, Shape::Card, card);
            });
        }
    });
}

/// A page too tall to leave room for the title and the keys.
fn fills_the_window(page: Page) -> bool {
    page == Page::Shortcuts
}

/// How wide a page's panel is.
fn panel_width(page: Page) -> f32 {
    match page {
        Page::Shortcuts => 1560.0,
        Page::Levels => 940.0,
        Page::LoadGame | Page::SaveGame | Page::DeleteSave | Page::Notice => 780.0,
        Page::Credits => 760.0,
        _ => 520.0,
    }
}

/// How tall each of `n` entries of a page is: they shrink rather than leave the window.
fn line_height(n: usize) -> f32 {
    let share = LINES_HEIGHT / n.max(1) as f32 - LINE_GAP;
    share.clamp(LINE_HEIGHT.0, LINE_HEIGHT.1)
}

/// Any page but the main menu, in a panel: its title, `extra`, its entries.
fn spawn_panel(
    root: &mut ChildSpawnerCommands,
    look: &Look,
    now: &Drawn,
    extra: impl FnOnce(&mut ChildSpawnerCommands),
) {
    let s = look.scale;
    let place = if now.paused || fills_the_window(now.page) {
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            ..default()
        }
    } else {
        Node {
            position_type: PositionType::Absolute,
            left: s.px(LEFT),
            top: s.px(TOP - 12.0),
            ..default()
        }
    };
    root.spawn((place, look.slide(0))).with_children(|place| {
        place
            .spawn((
                Node {
                    width: s.px(panel_width(now.page)),
                    max_width: vw(92),
                    flex_direction: FlexDirection::Column,
                    row_gap: s.px(LINE_GAP),
                    padding: UiRect::axes(s.px(34.0), s.px(26.0)),
                    border: UiRect::all(px(1)),
                    border_radius: BorderRadius::all(s.px(14.0)),
                    ..default()
                },
                BackgroundColor(PANEL),
                BorderColor::all(FRAME),
                BoxShadow::new(
                    Color::BLACK.with_alpha(0.5),
                    px(0),
                    s.px(8.0),
                    px(0),
                    s.px(30.0),
                ),
            ))
            .with_children(|list| {
                let heading = match now.page {
                    Page::Shortcuts if now.shown.dev => t("shortcuts-dev"),
                    Page::Shortcuts => t("shortcuts-original"),
                    page => title(page),
                };
                let mut heading = list.spawn(look.text(heading, 32.0, TEXT));
                heading.insert(TextLayout::default());
                list.spawn(look.rule(8.0));
                extra(list);
                spawn_entries(list, look, now);
                if now.briefings {
                    list.spawn((
                        Briefing,
                        Text::default(),
                        s.font(17.0),
                        TextColor(TEXT_SOFT),
                        Node {
                            min_height: s.px(BRIEFING_HEIGHT),
                            margin: UiRect::top(s.px(8.0)),
                            ..default()
                        },
                    ));
                }
            });
    });
}

/// A page's entries in a column; the level page's levels in a grid and the options' tabs in a row.
fn spawn_entries(list: &mut ChildSpawnerCommands, look: &Look, now: &Drawn) {
    let s = look.scale;
    let height = line_height(now.entries.len());
    let line = CardSize {
        width: percent(100),
        height,
        font: (height * 0.42).clamp(16.0, 21.0),
        pad: 20.0,
    };
    let grouped = |e: &(String, Action)| match now.page {
        Page::Levels => matches!(e.1, Action::PlayLevel(_) | Action::Inert),
        _ => e.1.is_tab(),
    };
    let mut group_done = false;
    for (i, entry) in now.entries.iter().enumerate() {
        if !grouped(entry) {
            let shape = if now.page == Page::Credits && entry.1 == Action::Inert {
                Shape::Note
            } else {
                Shape::Card
            };
            spawn_entry(list, look, i, entry, &now.shown, line, shape, None);
            continue;
        }
        if std::mem::replace(&mut group_done, true) {
            continue;
        }
        let (size, shape) = if now.page == Page::Levels {
            let width = percent(100.0 / LEVEL_COLUMNS - 1.2);
            let size = CardSize {
                width,
                height: 62.0,
                font: 17.0,
                pad: 10.0,
            };
            (size, Shape::Card)
        } else {
            let width = percent(49);
            (CardSize { width, ..line }, Shape::Tab)
        };
        list.spawn(Node {
            flex_wrap: FlexWrap::Wrap,
            justify_content: JustifyContent::SpaceBetween,
            row_gap: s.px(10.0),
            margin: UiRect::vertical(s.px(6.0)),
            ..default()
        })
        .with_children(|row| {
            for (i, entry) in now.entries.iter().enumerate().filter(|(_, e)| grouped(e)) {
                spawn_entry(row, look, i, entry, &now.shown, size, shape, None);
            }
        });
    }
}

/// An entry's size and its text's, in mock-up pixels.
#[derive(Clone, Copy)]
struct CardSize {
    width: Val,
    height: f32,
    font: f32,
    pad: f32,
}

/// A setting's label ("Name: value") as its name and its value, to the two ends of its card.
fn name_and_value(label: &str, action: Action) -> (String, Option<String>) {
    let setting = matches!(
        action,
        Action::ToggleDev
            | Action::ToggleHealthBars
            | Action::ToggleTooltips
            | Action::ToggleAutosave
            | Action::Language
            | Action::ToggleMuteAll
            | Action::Filter
            | Action::Speed
            | Action::Volume(_)
    );
    match label.rsplit_once(": ").filter(|_| setting) {
        Some((name, value)) => (name.to_string(), Some(value.to_string())),
        None => (label.to_string(), None),
    }
}

/// One entry, with its icon and hint on the main menu (`main_card`).
fn spawn_entry(
    parent: &mut ChildSpawnerCommands,
    look: &Look,
    i: usize,
    (text, action): &(String, Action),
    shown: &Shown,
    size: CardSize,
    shape: Shape,
    card: Option<Card>,
) {
    let s = look.scale;
    let style = ItemStyle {
        shape,
        inert: *action == Action::Inert,
    };
    let lit = f32::from(look.lit == Some(i));
    let paint = paint(style, *action == Action::Label, lit);
    let (name, value) = name_and_value(&label((text, *action), shown), *action);
    parent
        .spawn((
            MenuItem(i),
            style,
            Glow(lit),
            crate::ui_button::button(),
            Node {
                width: size.width,
                min_height: s.px(size.height),
                padding: UiRect::axes(s.px(size.pad), s.px(3.0)),
                align_items: AlignItems::Center,
                justify_content: match (shape, &value) {
                    (Shape::Tab, _) => JustifyContent::Center,
                    (_, Some(_)) => JustifyContent::SpaceBetween,
                    _ => JustifyContent::Start,
                },
                column_gap: s.px(28.0),
                border: UiRect::all(px(1)),
                border_radius: BorderRadius::all(s.px(if card.is_some() { 14.0 } else { 10.0 })),
                ..default()
            },
            UiTransform::IDENTITY,
            BackgroundColor(paint.fill),
            lit_gradient(lit),
            BorderColor::all(paint.frame),
            lit_shadow(s, 0.0, 0.0),
        ))
        .with_children(|b| {
            if let Some((icon, hint)) = &card {
                let side = if hint.is_some() { 43.0 } else { 34.0 };
                b.spawn((
                    ItemIcon(i),
                    Node {
                        width: s.px(side),
                        height: s.px(side),
                        margin: UiRect::horizontal(s.px((43.0 - side) / 2.0)),
                        flex_shrink: 0.0,
                        ..default()
                    },
                    UiTransform::IDENTITY,
                    ImageNode {
                        color: TEXT,
                        image: look.icons.get(icon).unwrap_or_default(),
                        ..default()
                    },
                ));
            }
            b.spawn(Node {
                flex_direction: FlexDirection::Column,
                ..default()
            })
            .with_children(|texts| {
                let mut text = texts.spawn((
                    ItemText(i),
                    Text::new(name),
                    s.font(size.font),
                    TextColor(paint.text),
                ));
                if *action == Action::OpenShop {
                    text.insert(Underline);
                }
                if let Some((_, Some(hint))) = card {
                    texts.spawn((
                        look.text(&hint, 14.0, TEXT_SOFT),
                        bevy::text::LetterSpacing::Px(-0.7 * s.0),
                    ));
                }
            });
            if let Some(value) = value {
                b.spawn((ItemText(i), look.text(&value, size.font, paint.text)));
            }
        });
}

/// The keys at the bottom left (under a pause menu: in the middle), and who we are and are not at the bottom right.
fn spawn_foot(root: &mut ChildSpawnerCommands, look: &Look, paused: bool) {
    let s = look.scale;
    root.spawn((
        Node {
            position_type: PositionType::Absolute,
            left: px(0),
            right: px(0),
            bottom: s.px(13.0),
            padding: UiRect::axes(s.px(52.0), px(0)),
            align_items: AlignItems::Center,
            justify_content: if paused {
                JustifyContent::Center
            } else {
                JustifyContent::SpaceBetween
            },
            ..default()
        },
        look.rise(60.0, 0.9),
    ))
    .with_children(|foot| {
        foot.spawn(Node {
            align_items: AlignItems::Center,
            column_gap: s.px(10.0),
            ..default()
        })
        .with_children(|keys| {
            for (key, what) in [
                (t("key-up-down"), t("key-navigate")),
                (t("key-left-right"), t("key-change")),
                (t("key-enter"), t("key-select")),
                (t("key-esc"), t("back")),
            ] {
                keys.spawn((
                    Node {
                        padding: UiRect::axes(s.px(8.0), s.px(2.0)),
                        border_radius: BorderRadius::all(s.px(4.0)),
                        ..default()
                    },
                    BackgroundColor(KEY_CAP),
                ))
                .with_child(look.text(key, 15.0, TEXT));
                keys.spawn((
                    look.text(what, 15.0, TEXT),
                    Node {
                        margin: UiRect::right(s.px(18.0)),
                        ..default()
                    },
                ));
            }
        });
        if !paused {
            foot.spawn(look.text(&super::original_draw::version(), 12.5, TEXT_SOFT));
        }
    });
}

/// How an entry looks but for the lit card's own gradient and glow.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Paint {
    text: Color,
    fill: Color,
    frame: Color,
}

/// An entry's paint by its shape, whether it is the active tab (`Action::Label`) and how lit it is (0 to 1).
fn paint(style: ItemStyle, active_tab: bool, lit: f32) -> Paint {
    if style.shape == Shape::Note {
        return Paint {
            text: TEXT_SOFT,
            fill: Color::NONE,
            frame: Color::NONE,
        };
    }
    if style.inert {
        return Paint {
            text: TEXT.with_alpha(0.35),
            fill: Color::NONE,
            frame: FRAME.with_alpha(0.08),
        };
    }
    if active_tab {
        return Paint {
            text: TEXT_LIT,
            fill: ACCENT.with_alpha(0.12),
            frame: ACCENT.with_alpha(0.7),
        };
    }
    Paint {
        text: TEXT.mix(&TEXT_LIT, lit),
        fill: PANEL,
        frame: FRAME.mix(&ACCENT, lit),
    }
}

fn lit_gradient(lit: f32) -> BackgroundGradient {
    let stop = |i: usize, at| ColorStop::percent(LIT[i].with_alpha(lit), at);
    BackgroundGradient::from(LinearGradient::to_right(vec![stop(0, 0), stop(1, 100)]))
}

/// The glow round a lit card, `breath` 0 to 1.
fn lit_shadow(scale: Scale, lit: f32, breath: f32) -> BoxShadow {
    BoxShadow::new(
        ACCENT.with_alpha(lit * (0.3 + 0.2 * breath)),
        px(0),
        px(0),
        px(0),
        scale.px(16.0 + 10.0 * breath),
    )
}

fn item_visuals(
    time: Res<Time>,
    nav: Res<MenuNav>,
    camera: Single<&Camera, With<OverlayCamera>>,
    mut items: Query<(
        &MenuItem,
        &ItemStyle,
        &mut Glow,
        &mut UiTransform,
        &mut BackgroundColor,
        &mut BackgroundGradient,
        &mut BorderColor,
        &mut BoxShadow,
    )>,
    mut texts: Query<(&ItemText, &mut TextColor)>,
    mut icons: Query<(&ItemIcon, &mut UiTransform, &mut ImageNode), Without<MenuItem>>,
) {
    let scale = Scale::of(camera.logical_viewport_size().unwrap_or(SIZE));
    let highlighted = nav.highlighted();
    let entries = nav.entries();
    let breath = breathe(time.elapsed_secs_wrapped(), 3.2);
    let mut painted = Vec::new();
    for (item, &style, mut glow, mut place, mut fill, mut gradient, mut frame, mut shadow) in
        &mut items
    {
        let want = f32::from(highlighted == Some(item.0) && !style.inert);
        let lit = approach(glow.0, want, time.delta_secs(), 14.0);
        glow.0 = if (lit - want).abs() < 0.01 { want } else { lit };
        let lit = glow.0;
        let active_tab = entries.get(item.0).is_some_and(|e| e.1 == Action::Label);
        let p = paint(style, active_tab, lit);
        fill.set_if_neq(BackgroundColor(p.fill));
        frame.set_if_neq(BorderColor::all(p.frame));
        gradient.set_if_neq(lit_gradient(lit));
        shadow.set_if_neq(lit_shadow(scale, lit, breath));
        place.set_if_neq(UiTransform::from_translation(Val2::px(
            6.0 * scale.0 * lit,
            0.0,
        )));
        painted.push((item.0, p.text, lit));
    }
    let of = |i: usize| painted.iter().find(|p| p.0 == i);
    for (text, mut colour) in &mut texts {
        if let Some(&(_, paint, _)) = of(text.0) {
            colour.set_if_neq(TextColor(paint));
        }
    }
    for (icon, mut place, mut image) in &mut icons {
        if let Some(&(_, paint, lit)) = of(icon.0) {
            place.set_if_neq(UiTransform::from_scale(Vec2::splat(1.0 + 0.1 * lit)));
            if image.color != paint {
                image.color = paint;
            }
        }
    }
}

/// The new save's name: a text field, focused, holding only what a file name may (`savegame::allowed_char`).
fn spawn_name_field(list: &mut ChildSpawnerCommands, look: &Look, level: &str) {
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
        look.scale.font(22.0),
        TextColor(TEXT),
        Node {
            width: percent(100),
            padding: UiRect::axes(px(12), px(8)),
            border: UiRect::all(px(1)),
            margin: UiRect::bottom(px(6)),
            ..default()
        },
        BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.5)),
        BorderColor::all(ACCENT),
    ));
}

fn spawn_notice(list: &mut ChildSpawnerCommands, look: &Look) {
    for text in ["notice-own", "notice-fan", "notice-shop"].map(t) {
        list.spawn((
            Text::new(text),
            look.scale.font(20.0),
            TextColor(TEXT),
            Node {
                margin: UiRect::bottom(look.scale.px(10.0)),
                ..default()
            },
        ));
    }
}

/// The shortcuts page's table: what each does and its keys, in two pairs of columns.
fn spawn_shortcuts(list: &mut ChildSpawnerCommands, look: &Look, dev: bool) {
    list.spawn(Node {
        display: Display::Grid,
        grid_template_columns: vec![
            RepeatedGridTrack::fr(1, 1.2),
            RepeatedGridTrack::fr(1, 1.0),
            RepeatedGridTrack::fr(1, 1.2),
            RepeatedGridTrack::fr(1, 1.0),
        ],
        column_gap: look.scale.px(18.0),
        row_gap: px(2),
        margin: UiRect::bottom(look.scale.px(8.0)),
        ..default()
    })
    .with_children(|grid| {
        for (what, keys) in crate::keymap::shortcut_lines(dev) {
            let font = || look.scale.font(15.0);
            grid.spawn((Text::new(what), font(), TextColor(TEXT_SOFT)));
            grid.spawn((Text::new(keys), font(), TextColor(TEXT)));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::super::pages::{Context, entries};
    use super::*;

    const CARD: ItemStyle = ItemStyle {
        shape: Shape::Card,
        inert: false,
    };

    #[test]
    fn every_main_menu_entry_has_a_card_and_a_picture() {
        let save = crate::savegame::Listed {
            name: "mine".into(),
            path: "mine.opsave".into(),
            header: Ok(crate::savegame::Header {
                level: "Level".into(),
                level_file: None,
                tick: 0,
                saved_at_secs: 0,
                checksum: 0,
                progress: default(),
            }),
        };
        let ctx = Context {
            tutorial: Some(0),
            continues: true,
            saves: vec![save],
            ..Context::default()
        };
        let assets = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/menu");
        let mut used: Vec<_> = entries(Page::Main, &ctx)
            .iter()
            .map(|e| {
                main_card(e.1, None)
                    .unwrap_or_else(|| panic!("{} has no card", e.0))
                    .0
            })
            .collect();
        for name in &used {
            assert!(assets.join(format!("icons/{name}.png")).is_file(), "{name}");
        }
        let mut loaded = MenuIcons::NAMES.to_vec();
        used.sort();
        loaded.sort();
        assert_eq!(used, loaded);
    }

    #[test]
    fn the_highlight_shows_by_its_frame_and_text() {
        assert_eq!(paint(CARD, false, 1.0).frame, FRAME.mix(&ACCENT, 1.0));
        assert_ne!(paint(CARD, false, 1.0).text, paint(CARD, false, 0.0).text);
    }

    #[test]
    fn inert_entries_stay_dim_and_the_active_tab_reads_lit() {
        let locked = ItemStyle {
            inert: true,
            ..CARD
        };
        assert_eq!(paint(locked, false, 1.0), paint(locked, false, 0.0));
        assert!(paint(locked, false, 0.0).text.alpha() < 0.5);
        let tab = ItemStyle {
            shape: Shape::Tab,
            inert: false,
        };
        assert_eq!(paint(tab, true, 0.0).text, TEXT_LIT);
        assert_ne!(paint(tab, false, 0.0), paint(tab, true, 0.0));
    }

    #[test]
    fn the_menu_comes_in_once_and_a_redraw_stays_still() {
        let main = Page::Main;
        assert_eq!(entrance(None, main, false), Entrance::Intro);
        assert_eq!(entrance(Some(Page::Notice), main, false), Entrance::Intro);
        assert_eq!(entrance(Some(Page::Sandbox), main, false), Entrance::Page);
        assert_eq!(entrance(Some(main), main, false), Entrance::None);
        assert_eq!(
            entrance(Some(Page::OptionsSound), Page::OptionsGame, false),
            Entrance::None,
            "a tab"
        );
        assert_eq!(entrance(None, main, true), Entrance::None, "a still shot");
    }

    #[test]
    fn long_pages_get_thinner_lines() {
        assert_eq!(line_height(2), LINE_HEIGHT.1);
        assert_eq!(line_height(40), LINE_HEIGHT.0);
        assert!(line_height(9) > line_height(12));
    }

    #[test]
    fn settings_split_in_name_and_value_and_other_texts_do_not() {
        assert_eq!(
            name_and_value("Dev mode: on", Action::ToggleDev),
            ("Dev mode".into(), Some("on".into()))
        );
        assert_eq!(
            name_and_value("Code: AGPL", Action::Inert),
            ("Code: AGPL".into(), None)
        );
    }

    #[test]
    fn the_mock_up_fits_the_window() {
        assert_eq!(Scale::of(SIZE), Scale(1.0));
        assert_eq!(Scale::of(SIZE * Vec2::new(4.0, 2.0)), Scale(2.0));
        assert_eq!(Scale::of(Vec2::splat(10.0)), Scale(0.65));
    }
}
