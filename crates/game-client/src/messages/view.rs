//! The icons and the dialog drawn. Original look (rev/ui.md "Messages: icons and the message dialog",
//! "Original look"): each icon a small-button frame with its kind's picture, the dialog the info-window frame with
//! the large gold buttons, pale yellow text, growing from its icon. Ours: rounded tiles in the kind's colour and our
//! own modal card.

use super::{Choice, Falling, MessageBook};
use crate::hud::frames::FrameSet;
use crate::hud::original_panel::{Framed, Held, SMALL_BUTTON, stretched, ux, uy};
use crate::hud::{PanelLook, RightOfPanel};
use crate::tooltip::IconImages;
use crate::world::CurrentMap;
use bevy::prelude::*;
use game_core::message::{Buttons, Dialog, MessageId, MessageKind};

/// An icon: 32 x 25 at 640 x 480.
const ICON: (f32, f32) = (32.0, 25.0);
/// The sprite drawn near the right edge of an icon with a zoom position.
const ZOOM_MARK: usize = 177;
/// The info-window frame (16 x 16 tiles): corners 1450-1453, edges two tiles each, top 1454, bottom 1456, left 1458,
/// right 1460 (told apart by their opaque sides; the second tile of each not drawn); no fill, see-through.
const BOX_FRAME: FrameSet = FrameSet {
    tl: 1450,
    tr: 1451,
    bl: Some(1452),
    br: Some(1453),
    t: 1454,
    b: Some(1456),
    l: 1458,
    r: 1460,
    fill: None,
};
/// Behind the info-window frame, which has no fill: opaque dark brown under its gold border [ours].
const BOX_FILL: Color = Color::srgb(0.17, 0.09, 0.03);
/// How far in from the frame's edge the fill starts, screen pixels: past the frame tiles' transparent outer rim, under
/// their border (the pieces keep their native pixel size, `frame_pixels`).
const FILL_INSET: f32 = 8.0;
/// The large gold buttons: normal, hovered, pressed.
const BUTTON: [usize; 3] = [821, 830, 839];
/// The dialog font's letter "A", 640x480 units [guess: no font metrics yet].
const A: (f32, f32) = (8.0, 12.0);
/// The body text, as the original's info windows.
const PALE_YELLOW: Color = Color::srgb(1.0, 0.93, 0.62);
/// How long the dialog grows from its icon, seconds (fps / 5 frames).
const GROW_SECS: f32 = 0.2;

#[derive(Component)]
pub(super) struct IconColumn;

#[derive(Component)]
pub(super) struct MessageIcon(pub MessageId);

#[derive(Component)]
pub(super) struct DialogRoot;

#[derive(Component)]
pub(super) struct DialogBox;

#[derive(Component)]
pub(super) struct DialogText;

/// The dialog's font size in 640x480 lines, rescaled to the window.
#[derive(Component)]
pub(super) struct Lines(f32);

/// An icon's picture: an original sprite, or a letter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Picture {
    Sprite(usize),
    Letter(char),
}

/// The original's picture per kind (rev/ui.md "Original look": the kind record).
pub fn original_picture(kind: MessageKind) -> Picture {
    match kind {
        MessageKind::Narrative => Picture::Sprite(171),
        MessageKind::Objective => Picture::Sprite(175),
        MessageKind::Information => Picture::Sprite(174),
        MessageKind::SpellCastAlert | MessageKind::BattleAlert => Picture::Sprite(176),
        MessageKind::WorshipAlert => Picture::Sprite(172),
        MessageKind::ReturnZoom => Picture::Letter('R'),
    }
}

/// Our tile per kind: a letter on the kind's colour.
pub fn our_tile(kind: MessageKind) -> (char, Color) {
    match kind {
        MessageKind::Narrative => ('S', Color::srgb(0.55, 0.36, 0.75)),
        MessageKind::Objective => ('O', Color::srgb(0.85, 0.62, 0.18)),
        MessageKind::Information => ('i', Color::srgb(0.22, 0.5, 0.82)),
        MessageKind::SpellCastAlert => ('*', Color::srgb(0.8, 0.3, 0.6)),
        MessageKind::BattleAlert => ('!', Color::srgb(0.82, 0.24, 0.2)),
        MessageKind::WorshipAlert => ('W', Color::srgb(0.3, 0.68, 0.4)),
        MessageKind::ReturnZoom => ('R', Color::srgb(0.45, 0.48, 0.52)),
    }
}

/// The buttons in order, with their labels.
pub fn choices(buttons: Buttons) -> &'static [(Choice, &'static str)] {
    match buttons {
        Buttons::Ok => &[(Choice::Ok, "OK")],
        Buttons::OkDelete => &[(Choice::Ok, "OK"), (Choice::Delete, "Delete")],
        Buttons::OkSaveExit => &[
            (Choice::Ok, "OK"),
            (Choice::Save, "Save"),
            (Choice::Exit, "Exit"),
        ],
    }
}

/// How far grown the dialog is, 0..1, `t` seconds after it started.
pub fn grown(t: f32) -> f32 {
    (t / GROW_SECS).clamp(0.0, 1.0)
}

pub(super) fn spawn(mut commands: Commands) {
    commands.spawn((
        IconColumn,
        RightOfPanel(2.0),
        Node {
            position_type: PositionType::Absolute,
            top: px(0),
            height: percent(100),
            width: ux(ICON.0),
            ..default()
        },
        GlobalZIndex(5),
        Pickable::IGNORE,
    ));
    commands.spawn((
        DialogRoot,
        RightOfPanel(0.0),
        Node {
            position_type: PositionType::Absolute,
            top: uy(480.0 / 32.0),
            right: px(0),
            justify_content: JustifyContent::Center,
            ..default()
        },
        GlobalZIndex(i32::MAX - 20),
        Pickable::IGNORE,
        Visibility::Hidden,
    ));
}

pub(super) fn hide_outside_game(
    state: Res<State<crate::menu::AppState>>,
    mut column: Query<&mut Visibility, With<IconColumn>>,
) {
    let shown = matches!(
        state.get(),
        crate::menu::AppState::Playing
            | crate::menu::AppState::Paused
            | crate::menu::AppState::Ended
    );
    for mut v in &mut column {
        v.set_if_neq(if shown {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
}

/// One icon per message, at its place in the fall.
#[allow(clippy::too_many_arguments)]
pub(super) fn icons(
    mut commands: Commands,
    map: Res<CurrentMap>,
    falling: Res<Falling>,
    look: Res<PanelLook>,
    mut images: ResMut<Assets<Image>>,
    mut sprites: ResMut<IconImages>,
    column: Single<Entity, With<IconColumn>>,
    mut shown: Query<(Entity, &MessageIcon, &mut Node, Option<&mut Held>)>,
) {
    let open = map.0.messages.dialog();
    let mut have = Vec::new();
    for (e, icon, mut node, held) in &mut shown {
        let Some(at) = falling.stack.get(icon.0) else {
            commands.entity(e).despawn();
            continue;
        };
        have.push(icon.0);
        node.top = percent(at.y as f32 * 100.0 / super::stack::SCREEN as f32);
        if let Some(mut held) = held {
            held.set_if_neq(Held(open == Some(Dialog::Message(icon.0))));
        }
    }
    let original = *look == PanelLook::Original && sprites.original();
    for m in map
        .0
        .messages
        .list()
        .iter()
        .filter(|m| !have.contains(&m.id))
    {
        let Some(at) = falling.stack.get(m.id) else {
            continue;
        };
        let node = Node {
            position_type: PositionType::Absolute,
            top: percent(at.y as f32 * 100.0 / super::stack::SCREEN as f32),
            width: ux(ICON.0),
            height: uy(ICON.1),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            ..default()
        };
        let help = crate::hud::panel_tooltip::HelpText::of(m.kind.tooltip_text());
        let mut icon = commands.spawn((
            MessageIcon(m.id),
            crate::ui_button::button(),
            node,
            help,
            ChildOf(*column),
        ));
        if original {
            let small = FrameSet::nine(SMALL_BUTTON[0]);
            let pressed = FrameSet::nine(SMALL_BUTTON[1]);
            icon.insert((
                Framed::new(ICON.0 as usize, ICON.1 as usize, small, small, pressed),
                Held(false),
                stretched(Handle::default()),
            ));
            match original_picture(m.kind) {
                Picture::Sprite(i) => {
                    if let Some((image, size)) = sprites.sprite(i, &mut images) {
                        icon.with_child((
                            stretched(image),
                            Node {
                                width: ux(size.x),
                                height: uy(size.y),
                                ..default()
                            },
                            Pickable::IGNORE,
                        ));
                    }
                }
                Picture::Letter(c) => {
                    icon.with_child((
                        Text::new(c.to_string()),
                        TextFont {
                            font_size: FontSize::Px(14.0),
                            ..default()
                        },
                        TextColor(PALE_YELLOW),
                        Pickable::IGNORE,
                    ));
                }
            }
            if m.zoom.is_some()
                && let Some((image, size)) = sprites.sprite(ZOOM_MARK, &mut images)
            {
                icon.with_child((
                    stretched(image),
                    Node {
                        position_type: PositionType::Absolute,
                        right: ux(2.0),
                        width: ux(size.x),
                        height: uy(size.y),
                        ..default()
                    },
                    Pickable::IGNORE,
                ));
            }
        } else {
            let (letter, colour) = our_tile(m.kind);
            icon.insert((
                BackgroundColor(colour.with_alpha(0.92)),
                BorderColor::all(Color::WHITE.with_alpha(0.7)),
                Node {
                    border: UiRect::all(px(1)),
                    border_radius: BorderRadius::all(px(6)),
                    margin: UiRect::left(px(2)),
                    ..icon_node(at.y)
                },
            ));
            icon.with_child((
                Text::new(letter.to_string()),
                TextFont {
                    font_size: FontSize::Px(15.0),
                    ..default()
                },
                TextColor(Color::WHITE),
                Pickable::IGNORE,
            ));
            if m.zoom.is_some() {
                icon.with_child((
                    Node {
                        position_type: PositionType::Absolute,
                        right: px(2),
                        top: px(2),
                        width: px(5),
                        height: px(5),
                        border_radius: BorderRadius::MAX,
                        ..default()
                    },
                    BackgroundColor(Color::WHITE),
                    Pickable::IGNORE,
                ));
            }
        }
    }
}

fn icon_node(y: i32) -> Node {
    Node {
        position_type: PositionType::Absolute,
        top: percent(y as f32 * 100.0 / super::stack::SCREEN as f32),
        width: ux(ICON.0 - 2.0),
        height: uy(ICON.1 - 1.0),
        align_items: AlignItems::Center,
        justify_content: JustifyContent::Center,
        ..default()
    }
}

/// The open dialog built once its icon landed, gone when it closes.
#[allow(clippy::too_many_arguments)]
pub(super) fn dialog(
    mut commands: Commands,
    map: Res<CurrentMap>,
    falling: Res<Falling>,
    look: Res<PanelLook>,
    book: Res<MessageBook>,
    sprites: Res<IconImages>,
    root: Single<(Entity, &mut Visibility, Option<&Children>), With<DialogRoot>>,
    mut built: Local<Option<Dialog>>,
) {
    let (root, mut vis, children) = root.into_inner();
    let want = falling.growing.map(|(d, _)| d);
    if want == *built {
        return;
    }
    for c in children.into_iter().flatten() {
        commands.entity(*c).despawn();
    }
    *built = want;
    let Some(dialog) = want else {
        *vis = Visibility::Hidden;
        return;
    };
    *vis = Visibility::Inherited;
    let messages = &map.0.messages;
    let (text, buttons, kind) = match dialog {
        Dialog::Message(id) => {
            let Some(m) = messages.get(id) else { return };
            (
                m.text.map(|t| book.get_message(t)).unwrap_or_default(),
                m.buttons(),
                Some(m.kind),
            )
        }
        Dialog::Plain(t) => (book.get_message(t), Buttons::Ok, None),
    };
    if *look == PanelLook::Original && sprites.original() {
        spawn_original(&mut commands, root, text, buttons);
    } else {
        spawn_ours(&mut commands, root, text, buttons, kind, &book);
    }
}

fn spawn_original(commands: &mut Commands, root: Entity, text: String, buttons: Buttons) {
    let (aw, ah) = A;
    let pad = 1.5 * aw;
    let frame = Framed::new(320, 120, BOX_FRAME, BOX_FRAME, BOX_FRAME);
    let inner = Node {
        flex_direction: FlexDirection::Column,
        padding: UiRect::all(ux(pad)),
        row_gap: uy(2.0 * pad),
        ..default()
    };
    commands.entity(root).with_children(|r| {
        r.spawn((
            DialogBox,
            Node {
                max_width: ux(400.0),
                min_width: ux(160.0),
                ..default()
            },
            UiTransform::default(),
        ))
        .with_children(|d| {
            let inset = px(FILL_INSET);
            d.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: inset,
                    right: inset,
                    top: inset,
                    bottom: inset,
                    ..default()
                },
                BackgroundColor(BOX_FILL),
                Pickable::IGNORE,
            ));
            d.spawn((
                Node {
                    flex_grow: 1.0,
                    ..default()
                },
                frame,
                stretched(Handle::default()),
            ))
            .with_children(|b| {
                b.spawn(inner).with_children(|b| {
                    b.spawn((
                        DialogText,
                        Lines(ah),
                        Text::new(text),
                        TextFont {
                            font_size: FontSize::Px(ah),
                            ..default()
                        },
                        TextColor(PALE_YELLOW),
                        Pickable::IGNORE,
                    ));
                    let spread = if choices(buttons).len() > 1 {
                        JustifyContent::SpaceBetween
                    } else {
                        JustifyContent::FlexStart
                    };
                    b.spawn(Node {
                        justify_content: spread,
                        column_gap: ux(3.0 * aw),
                        ..default()
                    })
                    .with_children(|row| {
                        for (choice, label) in choices(buttons) {
                            let bh = 1.375 * ah;
                            let set = |i: usize| FrameSet::nine(BUTTON[i]);
                            row.spawn((
                                *choice,
                                crate::ui_button::button(),
                                Framed::new(48, bh as usize, set(0), set(1), set(2)),
                                stretched(Handle::default()),
                                Node {
                                    height: uy(bh),
                                    ..default()
                                },
                            ))
                            .with_children(|button| {
                                button
                                    .spawn((
                                        Node {
                                            padding: UiRect::horizontal(uy(bh)),
                                            align_items: AlignItems::Center,
                                            ..default()
                                        },
                                        Pickable::IGNORE,
                                    ))
                                    .with_child((
                                        Lines(ah),
                                        Text::new(*label),
                                        TextFont {
                                            font_size: FontSize::Px(ah),
                                            ..default()
                                        },
                                        TextColor(Color::srgb(0.25, 0.13, 0.03)),
                                        Pickable::IGNORE,
                                    ));
                            });
                        }
                    });
                });
            });
        });
    });
}

const CARD: Color = Color::srgba(0.09, 0.11, 0.15, 0.96);
const CARD_TEXT: Color = Color::srgb(0.92, 0.93, 0.95);
const CARD_BUTTON: Color = Color::srgb(0.2, 0.24, 0.32);

fn spawn_ours(
    commands: &mut Commands,
    root: Entity,
    text: String,
    buttons: Buttons,
    kind: Option<MessageKind>,
    book: &MessageBook,
) {
    let (_, accent) = kind.map_or(('i', Color::srgb(0.45, 0.48, 0.52)), our_tile);
    let title = kind.map_or_else(|| "Message".to_string(), |k| book.tooltip(k));
    let card = Node {
        flex_direction: FlexDirection::Column,
        padding: UiRect::all(px(18)),
        row_gap: px(14),
        max_width: px(520),
        min_width: px(260),
        border: UiRect::top(px(4)),
        border_radius: BorderRadius::all(px(10)),
        ..default()
    };
    commands.entity(root).with_children(|r| {
        r.spawn((
            DialogBox,
            card,
            BackgroundColor(CARD),
            BorderColor::all(accent),
            BoxShadow::default(),
            UiTransform::default(),
        ))
        .with_children(|b| {
            b.spawn((
                Text::new(title),
                TextFont {
                    font_size: FontSize::Px(13.0),
                    ..default()
                },
                TextColor(accent),
                Pickable::IGNORE,
            ));
            b.spawn((
                DialogText,
                Text::new(text),
                TextFont {
                    font_size: FontSize::Px(17.0),
                    ..default()
                },
                TextColor(CARD_TEXT),
                Pickable::IGNORE,
            ));
            b.spawn(Node {
                justify_content: JustifyContent::FlexEnd,
                column_gap: px(10),
                ..default()
            })
            .with_children(|row| {
                for (i, (choice, label)) in choices(buttons).iter().enumerate() {
                    let fill = if i == 0 { accent } else { CARD_BUTTON };
                    row.spawn((
                        *choice,
                        crate::ui_button::button(),
                        Node {
                            padding: UiRect::axes(px(16), px(7)),
                            border_radius: BorderRadius::all(px(6)),
                            ..default()
                        },
                        BackgroundColor(fill),
                    ))
                    .with_child((
                        Text::new(*label),
                        TextFont {
                            font_size: FontSize::Px(15.0),
                            ..default()
                        },
                        TextColor(Color::WHITE),
                        Pickable::IGNORE,
                    ));
                }
            });
        });
    });
}

/// Our buttons lighten under the pointer.
pub(super) fn dialog_frame(
    look: Res<PanelLook>,
    mut buttons: Query<
        (
            &crate::ui_button::Interaction,
            &mut BackgroundColor,
            Option<&Framed>,
        ),
        (With<Choice>, Changed<crate::ui_button::Interaction>),
    >,
) {
    if *look == PanelLook::Original {
        return;
    }
    for (i, mut bg, framed) in &mut buttons {
        if framed.is_some() {
            continue;
        }
        let base = bg.0.with_alpha(1.0);
        bg.0 = match i {
            crate::ui_button::Interaction::Hovered => base.mix(&Color::WHITE, 0.18),
            crate::ui_button::Interaction::Pressed => base.mix(&Color::BLACK, 0.2),
            crate::ui_button::Interaction::None => base,
        };
    }
}

/// The dialog grows out of its icon over `GROW_SECS`.
pub(super) fn grow(
    time: Res<Time>,
    falling: Res<Falling>,
    mut boxes: Query<(&mut UiTransform, &UiGlobalTransform, &ComputedNode), With<DialogBox>>,
    icons: Query<(&MessageIcon, &UiGlobalTransform)>,
) {
    let Some((dialog, since)) = falling.growing else {
        return;
    };
    let t = grown(time.elapsed_secs() - since);
    for (mut tf, global, computed) in &mut boxes {
        let to_logical = computed.inverse_scale_factor();
        let shifted = Vec2::new(logical_px(tf.translation.x), logical_px(tf.translation.y));
        let centre = global.translation * to_logical - shifted;
        let icon = match dialog {
            Dialog::Message(id) => icons
                .iter()
                .find(|(i, _)| i.0 == id)
                .map(|(_, g)| g.translation * to_logical),
            Dialog::Plain(_) => None,
        };
        let offset = icon.map_or(Vec2::ZERO, |i| (i - centre) * (1.0 - t));
        let want = UiTransform {
            translation: Val2::px(offset.x, offset.y),
            scale: Vec2::splat(0.08 + 0.92 * t),
            ..default()
        };
        if *tf != want {
            *tf = want;
        }
    }
}

fn logical_px(v: Val) -> f32 {
    if let Val::Px(p) = v { p } else { 0.0 }
}

/// The original-look texts keep their size in 640x480 lines whatever the window.
pub(super) fn scale_text(windows: Query<&Window>, mut texts: Query<(&Lines, &mut TextFont)>) {
    let Some(h) = windows.iter().next().map(|w| w.height()) else {
        return;
    };
    for (lines, mut font) in &mut texts {
        let want = FontSize::Px(lines.0 * h / 480.0);
        if font.font_size != want {
            font.font_size = want;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_kind_has_a_picture_return_zoom_a_letter() {
        assert_eq!(
            original_picture(MessageKind::ReturnZoom),
            Picture::Letter('R')
        );
        assert_eq!(
            original_picture(MessageKind::Information),
            Picture::Sprite(174)
        );
        for k in MessageKind::ALL {
            let _ = original_picture(k);
            let _ = our_tile(k);
        }
    }

    #[test]
    fn buttons_by_kind() {
        assert_eq!(
            choices(Buttons::Ok).iter().map(|c| c.0).collect::<Vec<_>>(),
            [Choice::Ok]
        );
        assert_eq!(
            choices(Buttons::OkDelete)
                .iter()
                .map(|c| c.0)
                .collect::<Vec<_>>(),
            [Choice::Ok, Choice::Delete]
        );
        assert_eq!(choices(Buttons::OkSaveExit).len(), 3);
    }

    #[test]
    fn it_grows_in_a_fifth_of_a_second() {
        assert_eq!(grown(0.0), 0.0);
        assert_eq!(grown(0.1), 0.5);
        assert_eq!(grown(1.0), 1.0);
    }
}
