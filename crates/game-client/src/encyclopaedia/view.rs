//! The Encyclopaedia's window: the contents, a picture, the page and its scroll bar, in place while it is read.
//! The same look with or without the original files [ours; the original's fonts and frames: docs/todo/ui.md].

use super::markup::{Line, Style, parse};
use super::{Choice, Pages, topics};
use crate::hud::{AbovePanel, RightOfPanel};
use crate::menu::AppState;
use crate::texts::translated;
use crate::ui_button::{Interaction, button};
use crate::units::PLAYER;
use crate::world::CurrentMap;
use bevy::input::mouse::{AccumulatedMouseScroll, MouseScrollUnit};
use bevy::prelude::*;

/// The window's margin, a share of the view right of the panel (the original's 1/14).
const MARGIN: f32 = 100.0 / 14.0;
const BOX: Color = Color::srgba(0.09, 0.06, 0.03, 0.97);
const EDGE: Color = Color::srgb(0.45, 0.30, 0.12);
const TITLE: Color = Color::srgb(1.0, 0.80, 0.42);
const BODY: Color = Color::srgb(0.95, 0.91, 0.82);
const LINK: Color = Color::srgb(0.45, 0.88, 0.42);
const LINK_HOVERED: Color = Color::srgb(1.0, 0.55, 0.35);
const LOCKED: Color = Color::srgb(0.62, 0.58, 0.50);
/// A rating's bar without the original files: its steps' size and gap, pixels, and the colour of those not reached.
const BAR_STEP: Vec2 = Vec2::new(8.0, 12.0);
const BAR_GAP: f32 = 2.0;
const BAR_EMPTY: Color = Color::srgb(0.28, 0.21, 0.13);
const LINE: f32 = 22.0;
/// Pixels a notch of the wheel or an arrow key scrolls.
const STEP: f32 = 3.0 * LINE;

pub struct EncyclopaediaViewPlugin;

impl Plugin for EncyclopaediaViewPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(AppState::Reading), spawn)
            .add_systems(OnExit(AppState::Reading), despawn)
            .add_systems(
                Update,
                (super::clicks, fill, link_colours, button_colours, scroll)
                    .chain()
                    .run_if(in_state(AppState::Reading)),
            );
    }
}

#[derive(Component)]
struct Window;

/// A box that shows a topic: the contents, or the page being read.
#[derive(Component, Clone, Copy, PartialEq, Eq, Debug)]
enum Shows {
    Contents,
    Page,
}

#[derive(Component)]
struct PictureBox;

/// The bar beside the page: its thumb's place follows the scrolling.
#[derive(Component)]
struct Thumb;

/// A run of a link's text; `nth` in its box tells which link.
#[derive(Component, Clone, Copy, Debug)]
pub(super) struct LinkPiece {
    shown_in: Shows,
    nth: usize,
    pub(super) topic: usize,
    locked: bool,
}

fn spawn(mut commands: Commands) {
    let framed = |node: Node| {
        (
            Node {
                border: UiRect::all(px(2)),
                padding: UiRect::all(px(14)),
                border_radius: BorderRadius::all(px(6)),
                ..node
            },
            BackgroundColor(BOX),
            BorderColor::all(EDGE),
        )
    };
    let column = Node {
        flex_direction: FlexDirection::Column,
        ..default()
    };
    commands
        .spawn((
            Window,
            RightOfPanel(0.0),
            AbovePanel::Bottom(0.0),
            Node {
                position_type: PositionType::Absolute,
                top: px(0),
                bottom: px(0),
                right: px(0),
                ..default()
            },
            GlobalZIndex(i32::MAX - 30),
        ))
        .with_children(|root| {
            root.spawn(Node {
                width: percent(100),
                height: percent(100),
                padding: UiRect::all(percent(MARGIN)),
                column_gap: px(10),
                ..default()
            })
            .with_children(|row| {
                row.spawn(Node {
                    width: percent(36),
                    height: percent(100),
                    row_gap: px(10),
                    ..column.clone()
                })
                .with_children(|left| {
                    left.spawn((
                        Shows::Contents,
                        framed(Node {
                            flex_grow: 1.0,
                            flex_basis: px(0),
                            overflow: Overflow::clip(),
                            ..column.clone()
                        }),
                    ));
                    left.spawn((
                        PictureBox,
                        framed(Node {
                            height: percent(40),
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::Center,
                            ..default()
                        }),
                    ));
                    left.spawn(Node {
                        column_gap: px(6),
                        ..default()
                    })
                    .with_children(|buttons| {
                        for (choice, label) in Choice::ALL {
                            buttons
                                .spawn((
                                    choice,
                                    button(),
                                    Node {
                                        flex_grow: 1.0,
                                        flex_basis: px(0),
                                        justify_content: JustifyContent::Center,
                                        padding: UiRect::axes(px(4), px(7)),
                                        border_radius: BorderRadius::all(px(6)),
                                        ..default()
                                    },
                                    BackgroundColor(BOX),
                                ))
                                .with_child((
                                    translated(label),
                                    font(14.0),
                                    TextColor(BODY),
                                    Pickable::IGNORE,
                                ));
                        }
                    });
                });
                row.spawn(framed(Node {
                    flex_grow: 1.0,
                    flex_basis: px(0),
                    height: percent(100),
                    column_gap: px(8),
                    ..default()
                }))
                .with_children(|page| {
                    page.spawn((
                        Shows::Page,
                        ScrollPosition::default(),
                        Node {
                            flex_grow: 1.0,
                            flex_basis: px(0),
                            height: percent(100),
                            overflow: Overflow::scroll_y(),
                            ..column.clone()
                        },
                    ));
                    page.spawn(Node {
                        width: px(8),
                        height: percent(100),
                        ..default()
                    })
                    .with_child((
                        Thumb,
                        button(),
                        Node {
                            position_type: PositionType::Absolute,
                            width: percent(100),
                            border_radius: BorderRadius::all(px(4)),
                            ..default()
                        },
                        BackgroundColor(EDGE),
                    ));
                });
            });
        });
}

fn font(size: f32) -> TextFont {
    TextFont {
        font_size: FontSize::Px(size),
        ..default()
    }
}

fn despawn(mut commands: Commands, windows: Query<Entity, With<Window>>) {
    for w in &windows {
        commands.entity(w).despawn();
    }
}

/// Writes the boxes when the window opens and when the page changes; a new page starts at its top.
fn fill(
    mut commands: Commands,
    pages: Res<Pages>,
    map: Res<CurrentMap>,
    mut boxes: Query<(Entity, Ref<Shows>, Option<&mut ScrollPosition>)>,
    mut picture: Query<(Entity, &mut Node), With<PictureBox>>,
    mut glyphs: crate::hud::spells::FlyingGlyphs,
    server: Res<AssetServer>,
) {
    let mut opened = false;
    for (entity, shows, scroll) in &mut boxes {
        opened |= shows.is_added();
        if !shows.is_added() && (*shows == Shows::Contents || !pages.is_changed()) {
            continue;
        }
        let topic = match *shows {
            Shows::Contents => topics::MENU,
            Shows::Page => pages.history.topic(),
        };
        if let Some(mut s) = scroll {
            s.0 = Vec2::ZERO;
        }
        let lines = parse(pages.text(topic));
        let mut pictures = std::collections::BTreeMap::new();
        for piece in lines.iter().flatten().flatten() {
            if let Style::Picture(n) = piece.style
                && let Some(sprite) = super::markup::picture_sprite(n)
                && let Some(image) = glyphs.sprite(sprite)
            {
                pictures.insert(n, image);
            }
        }
        commands
            .entity(entity)
            .despawn_children()
            .with_children(|b| {
                for line in &lines {
                    write_line(b, *shows, line, &pictures, |n| {
                        !topics::open_to(&map.0, PLAYER, n)
                    });
                }
            });
    }
    if !opened && !pages.is_changed() {
        return;
    }
    let topic = pages.history.topic();
    // Our building icons are for a game without the original's art, as on the panel.
    let icon = topics::plan(topic)
        .filter(|_| !glyphs.original())
        .and_then(crate::hud::build::generated_picture_asset);
    let glyph = (topics::spell(topic)
        .and_then(|k| glyphs.glyph(k))
        .map(|g| g.0))
    .or_else(|| icon.map(|path| server.load(path)));
    for (entity, mut node) in &mut picture {
        commands.entity(entity).despawn_children();
        node.display = if glyph.is_some() {
            Display::Flex
        } else {
            Display::None
        };
        if let Some(image) = &glyph {
            commands.entity(entity).with_child((
                ImageNode::new(image.clone()).with_color(TITLE),
                Node {
                    height: percent(90),
                    ..default()
                },
                Pickable::IGNORE,
            ));
        }
    }
}

/// A line of words, wrapped; a blank one is half a line of space.
fn write_line(
    parent: &mut ChildSpawnerCommands,
    shown_in: Shows,
    line: &Line,
    pictures: &std::collections::BTreeMap<usize, (Handle<Image>, Vec2)>,
    locked: impl Fn(usize) -> bool,
) {
    if line.is_empty() {
        parent.spawn(Node {
            height: px(LINE / 2.0),
            flex_shrink: 0.0,
            ..default()
        });
        return;
    }
    parent
        .spawn(Node {
            flex_wrap: FlexWrap::Wrap,
            flex_shrink: 0.0,
            column_gap: px(5),
            ..default()
        })
        .with_children(|row| {
            for word in line {
                row.spawn(Node::default()).with_children(|w| {
                    for piece in word {
                        if let Style::Picture(n) = piece.style
                            && let Some((image, size)) = pictures.get(&n)
                        {
                            w.spawn((
                                ImageNode::new(image.clone()),
                                Node {
                                    width: px(size.x),
                                    height: px(size.y),
                                    ..default()
                                },
                                Pickable::IGNORE,
                            ));
                            continue;
                        }
                        if let Style::Picture(n) = piece.style {
                            if let Some(full) = super::markup::rating(n) {
                                spawn_bar(w, full);
                            }
                            continue;
                        }
                        if piece.text.is_empty() {
                            continue;
                        }
                        let (size, colour) = match piece.style {
                            Style::Title => (26.0, TITLE),
                            Style::Bold => (17.0, TITLE),
                            Style::Body | Style::Picture(_) => (17.0, BODY),
                            Style::Link { topic, .. } => (17.0, link_colour(false, locked(topic))),
                        };
                        let mut text =
                            w.spawn((Text::new(piece.text.clone()), font(size), TextColor(colour)));
                        if let Style::Link { topic, nth } = piece.style {
                            text.insert((
                                button(),
                                LinkPiece {
                                    shown_in,
                                    nth,
                                    topic,
                                    locked: locked(topic),
                                },
                            ));
                        }
                    }
                });
            }
        });
}

/// A rating's 12 steps, `full` of them lit.
fn spawn_bar(parent: &mut ChildSpawnerCommands, full: usize) {
    parent
        .spawn(Node {
            column_gap: px(BAR_GAP),
            align_items: AlignItems::Center,
            margin: UiRect::right(px(6)),
            ..default()
        })
        .with_children(|bar| {
            for step in 0..12 {
                bar.spawn((
                    Node {
                        width: px(BAR_STEP.x),
                        height: px(BAR_STEP.y),
                        ..default()
                    },
                    BackgroundColor(if step < full { TITLE } else { BAR_EMPTY }),
                    Pickable::IGNORE,
                ));
            }
        });
}

fn link_colour(hovered: bool, locked: bool) -> Color {
    match (hovered, locked) {
        (true, _) => LINK_HOVERED,
        (false, true) => LOCKED,
        (false, false) => LINK,
    }
}

/// The whole link lights up under the pointer, every word of it.
fn link_colours(mut links: Query<(&LinkPiece, &Interaction, &mut TextColor)>) {
    let under = links
        .iter()
        .find(|(_, i, _)| **i != Interaction::None)
        .map(|(l, ..)| (l.shown_in, l.nth));
    for (l, _, mut colour) in &mut links {
        let want = TextColor(link_colour(under == Some((l.shown_in, l.nth)), l.locked));
        if *colour != want {
            *colour = want;
        }
    }
}

fn button_colours(
    mut buttons: Query<(&Interaction, &mut BackgroundColor), (With<Choice>, Changed<Interaction>)>,
) {
    for (i, mut bg) in &mut buttons {
        bg.0 = if *i == Interaction::None { BOX } else { EDGE };
    }
}

/// The page follows the wheel, the arrow keys and its thumb; the thumb is as long as the share of the page shown.
fn scroll(
    wheel: Res<AccumulatedMouseScroll>,
    keys: Res<ButtonInput<KeyCode>>,
    window: Option<Single<&bevy::window::Window>>,
    mut page: Query<(&Shows, &ComputedNode, &mut ScrollPosition)>,
    mut thumb: Query<(&Interaction, &mut Node, &mut Visibility), With<Thumb>>,
    mut held_at: Local<Option<f32>>,
) {
    let Some((_, computed, mut at)) = page.iter_mut().find(|p| *p.0 == Shows::Page) else {
        return;
    };
    let scale = computed.inverse_scale_factor();
    let (shown, whole) = (computed.size().y * scale, computed.content_size().y * scale);
    let most = (whole - shown).max(0.0);
    let notches = match wheel.unit {
        MouseScrollUnit::Line => wheel.delta.y * STEP,
        MouseScrollUnit::Pixel => wheel.delta.y,
    };
    let arrows = i32::from(keys.just_pressed(KeyCode::ArrowDown))
        - i32::from(keys.just_pressed(KeyCode::ArrowUp));
    let mut y = at.0.y - notches + arrows as f32 * STEP;
    let pointer = window.and_then(|w| w.cursor_position()).map(|p| p.y);
    for (i, mut node, mut vis) in &mut thumb {
        if *i == Interaction::Pressed {
            if let (Some(was), Some(now)) = (*held_at, pointer) {
                y += (now - was) * whole / shown.max(1.0);
            }
            *held_at = pointer;
        } else {
            *held_at = None;
        }
        let y = y.clamp(0.0, most);
        let share = |v: f32| percent(100.0 * v / whole.max(1.0));
        let want = (share(y), share(shown.min(whole)));
        if (node.top, node.height) != want {
            (node.top, node.height) = want;
        }
        vis.set_if_neq(if most > 0.0 {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
    let y = y.clamp(0.0, most);
    if at.0.y != y {
        at.0.y = y;
    }
}
