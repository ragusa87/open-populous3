//! The icons and the dialog drawn. Original look (rev/ui.md "Messages: icons and the message dialog",
//! "Original look"): each icon a small-button frame with its kind's picture, the dialog composed from the install by
//! `dialog_art` (frame and fill see-through, the dialog font's glyphs) with the large gold buttons, growing from its
//! icon. Ours: rounded tiles in the kind's colour and our own modal card.

use super::{Choice, Falling, MessageBook, dialog_art};
use crate::hud::frames::FrameSet;
use crate::hud::original_panel::{Framed, Held, SMALL_BUTTON, stretched, ux, uy};
use crate::hud::{AbovePanel, PanelLook, RightOfPanel};
use crate::texts::t;
use crate::tooltip::IconImages;
use crate::world::CurrentMap;
use bevy::prelude::*;
use game_core::message::{Buttons, Dialog, MessageId, MessageKind};

/// An icon: 32 x 25 at 640 x 480.
pub(super) const ICON: (f32, f32) = (32.0, 25.0);
/// The sprite drawn near the right edge of an icon with a zoom position.
const ZOOM_MARK: usize = 177;
/// The large gold buttons: normal, hovered, pressed.
const BUTTON: [usize; 3] = [821, 830, 839];
/// The letter on the Return Zoom icon [ours].
const PALE_YELLOW: Color = Color::srgb(1.0, 0.93, 0.62);
/// How long the dialog grows from its icon, seconds (fps / 5 frames).
pub(super) const GROW_SECS: f32 = 0.2;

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
        MessageKind::PreachAlert => Picture::Sprite(179),
        MessageKind::FireboltAlert => Picture::Sprite(178),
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
        MessageKind::PreachAlert => ('+', Color::srgb(0.82, 0.24, 0.2)),
        MessageKind::FireboltAlert => ('~', Color::srgb(0.82, 0.24, 0.2)),
        MessageKind::WorshipAlert => ('W', Color::srgb(0.3, 0.68, 0.4)),
        MessageKind::ReturnZoom => ('R', Color::srgb(0.45, 0.48, 0.52)),
    }
}

/// The buttons in order, with their labels.
pub fn choices(buttons: Buttons) -> &'static [(Choice, &'static str)] {
    match buttons {
        Buttons::Ok => &[(Choice::Ok, "ok")],
        Buttons::OkDelete => &[(Choice::Ok, "ok"), (Choice::Delete, "delete")],
        Buttons::OkSaveExit => &[
            (Choice::Ok, "ok"),
            (Choice::Save, "save"),
            (Choice::Exit, "exit"),
        ],
    }
}

/// A button's text number in the language file.
pub fn label_text(choice: Choice) -> u32 {
    match choice {
        Choice::Ok => 227,
        Choice::Save => 278,
        Choice::Exit => 279,
        Choice::Delete => 323,
    }
}

/// Whether a screen of `w` x `h` takes the big dialog font: 640 x 480 pixels or more in all, whatever its shape
/// (rev/ui.md "Message dialog assets and colours").
pub fn big_font(w: f32, h: f32) -> bool {
    w * h >= 640.0 * 480.0
}

/// Where the dialog's lines wrap, in 480ths of the window's height: 20/32 of the width of the 3D view, `view_w` x
/// `h` pixels (rev/ui.md "Dialog layout").
pub fn wrap_width(view_w: f32, h: f32) -> i32 {
    (view_w * 20.0 / 32.0 * 480.0 / h.max(1.0)) as i32
}

/// How far grown the dialog is, 0..1, `t` seconds after it started.
pub fn grown(t: f32) -> f32 {
    (t / GROW_SECS).clamp(0.0, 1.0)
}

pub(super) fn spawn(mut commands: Commands) {
    commands.spawn((
        IconColumn,
        RightOfPanel(2.0),
        AbovePanel::Column,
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

/// The open dialog stays out of the pause menu's way: shown only while the game runs (or has ended).
pub fn dialog_shown(state: crate::menu::AppState, open: bool) -> bool {
    open && matches!(
        state,
        crate::menu::AppState::Playing | crate::menu::AppState::Ended
    )
}

pub(super) fn hide_outside_game(
    state: Res<State<crate::menu::AppState>>,
    falling: Res<super::Falling>,
    mut column: Query<&mut Visibility, (With<IconColumn>, Without<DialogRoot>)>,
    mut dialog: Query<&mut Visibility, With<DialogRoot>>,
) {
    let shown = matches!(
        state.get(),
        crate::menu::AppState::Playing
            | crate::menu::AppState::Paused
            | crate::menu::AppState::Ended
    );
    let visibility = |on: bool| {
        if on {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        }
    };
    for mut v in &mut column {
        v.set_if_neq(visibility(shown));
    }
    let open = falling.drawn().is_some();
    for mut v in &mut dialog {
        v.set_if_neq(visibility(dialog_shown(*state.get(), open)));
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
            let spell = m
                .about
                .and_then(|a| a.spell)
                .and_then(crate::hud::spells::panel_glyph);
            match spell.map_or(original_picture(m.kind), Picture::Sprite) {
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
            if let Some(about) = m.about {
                icon.with_child(tribe_bar(about.tribe));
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
            if let Some(about) = m.about {
                icon.with_child(tribe_bar(about.tribe));
            }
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

/// An alert's tribe bar in an icon `w` x `h` (layout pixels): its inset from the sides and the bottom, and its height
/// (rev/ui.md "Alerts, group numbers and tower coverage" [exe]).
fn bar_rect(w: f32, h: f32) -> (f32, f32) {
    ((w / 16.0).floor().max(3.0), (h / 8.0).floor().max(5.0))
}

/// The other tribe's colour near an alert's bottom edge: filled translucent, with a 1-pixel opaque outline.
fn tribe_bar(tribe: game_core::tribes::TribeId) -> impl Bundle {
    let (inset, height) = bar_rect(ICON.0, ICON.1);
    let colour = crate::sites::tribe_color(tribe);
    (
        Node {
            position_type: PositionType::Absolute,
            left: ux(inset),
            right: ux(inset),
            bottom: uy(inset),
            height: uy(height),
            border: UiRect::all(ux(1.0)),
            ..default()
        },
        BackgroundColor(colour.with_alpha(0.5)),
        BorderColor::all(colour),
        Pickable::IGNORE,
    )
}

pub(super) fn icon_node(y: i32) -> Node {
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
    assets: Res<DialogAssets>,
    (window, panel): (Option<Single<&Window>>, Res<crate::hud::PanelArea>),
    mut images: ResMut<Assets<Image>>,
) {
    let (root, mut vis, children) = root.into_inner();
    let want = falling.drawn();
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
    let (w, h) = window.map_or((640.0, 480.0), |w| (w.width(), w.height()));
    let small = !big_font(w, h);
    if let (PanelLook::Original, Some(art), true) = (*look, assets.art.as_ref(), sprites.original())
    {
        spawn_original(
            &mut commands,
            root,
            text,
            buttons,
            art,
            small,
            wrap_width(w - panel.left, h),
            &book,
            &mut images,
        );
    } else {
        spawn_ours(&mut commands, root, text, buttons, kind, &book);
    }
}

/// The dialog's files from the install for the level's theme (`dialog_art`): the effect sprites, the two dialog
/// fonts and the level's palette; None without them.
#[derive(Resource, Default)]
pub struct DialogAssets {
    theme: Option<Option<u8>>,
    art: Option<Art>,
}

struct Art {
    hfx: pop3_format::SpriteBank,
    big: pop3_format::SpriteBank,
    small: pop3_format::SpriteBank,
    palette: Vec<[u8; 3]>,
}

pub(super) fn load_dialog_assets(
    levels: Res<crate::world::LevelList>,
    map: Res<CurrentMap>,
    mut assets: ResMut<DialogAssets>,
) {
    let theme = map.0.theme;
    if assets.theme == Some(theme) {
        return;
    }
    assets.theme = Some(theme);
    if !levels.original_art {
        assets.art = None;
        return;
    }
    let dir = &levels.data_dir;
    let load = || -> Result<Art, pop3_format::LevelError> {
        use pop3_format::SpriteBank;
        Ok(Art {
            hfx: SpriteBank::load(dir, pop3_format::catalog::EFFECT_SPRITE_FILE)?,
            big: SpriteBank::load(dir, dialog_art::FONT_BIG)?,
            small: SpriteBank::load(dir, dialog_art::FONT_SMALL)?,
            palette: pop3_format::Theme::load(dir, theme.unwrap_or(0))?.palette,
        })
    };
    assets.art = load().map_err(|e| warn!("message dialog: {e}")).ok();
}

fn image(images: &mut Assets<Image>, pic: dialog_art::Picture) -> Handle<Image> {
    images.add(crate::tooltip::pixel_image(pic.w, pic.h, pic.rgba))
}

/// The original dialog (rev/ui.md "Dialog layout", "Message dialog assets and colours"): the box at 33 % over the
/// scene, the text's block in its middle one button height down, the buttons `0.75 ah` above the bottom, one under the
/// text's left edge, several spread across the text's width; their labels in the same font. Lines wrap at `wrap_at`
/// (`wrap_width`).
#[allow(clippy::too_many_arguments)]
fn spawn_original(
    commands: &mut Commands,
    root: Entity,
    text: String,
    buttons: Buttons,
    art: &Art,
    small: bool,
    wrap_at: i32,
    book: &MessageBook,
    images: &mut Assets<Image>,
) {
    use dialog_art::*;
    let font = if small { &art.small } else { &art.big };
    let (aw, ah) = letter_a(font);
    let tile = art
        .hfx
        .sprites
        .get(FILL)
        .map_or((16, 16), |s| (s.width as i32, s.height as i32));
    let lines = wrap(font, &text, wrap_at);
    let text_pic = render_text(font, &art.palette, &lines);
    let labels: Vec<(Choice, Picture)> = choices(buttons)
        .iter()
        .map(|(c, l)| {
            (
                *c,
                render_text(font, &art.palette, &[book.label(label_text(*c), t(l))]),
            )
        })
        .collect();
    let widths: Vec<i32> = labels.iter().map(|(_, p)| p.w as i32).collect();
    let m = measure(
        (aw, ah),
        (text_pic.w as i32, text_pic.h as i32),
        &widths,
        tile,
    );
    let (bw, bh) = ((m.tiles.0 * tile.0) as f32, (m.tiles.1 * tile.1) as f32);
    let (tw, th) = (text_pic.w as f32, text_pic.h as f32);
    let box_image = image(images, render_box(&art.hfx, &art.palette, m.tiles, tile));
    let text_image = image(images, text_pic);
    let left = (bw - tw.max(m.row())) / 2.0;
    let row: f32 = m.button_w.iter().sum();
    let spread = if labels.len() > 1 {
        ((tw.max(row) - row) / (labels.len() - 1) as f32).max(m.gap)
    } else {
        0.0
    };
    let button_top = bh - 0.75 * ah as f32 - m.button_h;
    let mut x = left;
    let placed: Vec<(Choice, f32, f32, Handle<Image>, (f32, f32))> = labels
        .into_iter()
        .zip(&m.button_w)
        .map(|((c, pic), &w)| {
            let at = x;
            x += w + spread;
            let size = (pic.w as f32, pic.h as f32);
            (c, at, w, image(images, pic), size)
        })
        .collect();
    let absolute = |l: f32, t: f32, w: f32, h: f32| Node {
        position_type: PositionType::Absolute,
        left: ux(l),
        top: uy(t),
        width: ux(w),
        height: uy(h),
        ..default()
    };
    commands.entity(root).with_children(|r| {
        r.spawn((
            DialogBox,
            Node {
                width: ux(bw),
                height: uy(bh),
                ..default()
            },
            UiTransform::default(),
        ))
        .with_children(|d| {
            d.spawn((
                stretched(box_image),
                absolute(0.0, 0.0, bw, bh),
                Pickable::IGNORE,
            ));
            d.spawn((
                DialogText,
                stretched(text_image),
                absolute((bw - tw) / 2.0, m.button_h, tw, th),
                Pickable::IGNORE,
            ));
            for (choice, at, w, label, (lw, lh)) in placed {
                let set = |i: usize| FrameSet::nine(BUTTON[i]);
                d.spawn((
                    choice,
                    crate::ui_button::button(),
                    Framed::new(w as usize, m.button_h as usize, set(0), set(1), set(2)),
                    stretched(Handle::default()),
                    absolute(at, button_top, w, m.button_h),
                ))
                .with_child((
                    stretched(label),
                    absolute((w - lw) / 2.0, (m.button_h - lh) / 2.0, lw, lh),
                    Pickable::IGNORE,
                ));
            }
        });
    });
}

/// Our dialog card's fill, the end dialog's too (`game_end.rs`).
pub(crate) const CARD: Color = Color::srgba(0.09, 0.11, 0.15, 0.96);
pub(crate) const CARD_TEXT: Color = Color::srgb(0.92, 0.93, 0.95);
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
    let title = kind.map_or_else(|| t("message").to_string(), |k| book.tooltip(k));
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
                        Text::new(t(label)),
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

/// The dialog grows out of its icon over `GROW_SECS`, and shrinks back into where it is, or last was, once closed.
pub(super) fn grow(
    time: Res<Time>,
    falling: Res<Falling>,
    mut boxes: Query<(&mut UiTransform, &UiGlobalTransform, &ComputedNode), With<DialogBox>>,
    icons: Query<(&MessageIcon, &UiGlobalTransform)>,
    mut last: Local<Option<(Dialog, Vec2)>>,
) {
    let secs = |since: f32| time.elapsed_secs() - since;
    let (dialog, t) = match (falling.growing, falling.shrinking) {
        (Some((d, since)), _) => (d, grown(secs(since))),
        (None, Some((d, since))) => (d, 1.0 - grown(secs(since))),
        (None, None) => return,
    };
    for (mut tf, global, computed) in &mut boxes {
        let to_logical = computed.inverse_scale_factor();
        let shifted = Vec2::new(logical_px(tf.translation.x), logical_px(tf.translation.y));
        let centre = global.translation * to_logical - shifted;
        let icon = match dialog {
            Dialog::Message(id) => icons
                .iter()
                .find(|(i, _)| i.0 == id)
                .map(|(_, g)| g.translation * to_logical)
                .or_else(|| last.filter(|(d, _)| *d == dialog).map(|(_, at)| at)),
            Dialog::Plain(_) => None,
        };
        *last = icon.map(|at| (dialog, at));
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
    fn the_tribe_bar_is_inset_three_and_five_high_on_an_alert_icon() {
        assert_eq!(bar_rect(32.0, 25.0), (3.0, 5.0));
        assert_eq!(bar_rect(96.0, 64.0), (6.0, 8.0));
    }

    #[test]
    fn an_open_dialog_hides_under_the_pause_menu() {
        use crate::menu::AppState;
        assert!(dialog_shown(AppState::Playing, true));
        assert!(!dialog_shown(AppState::Paused, true));
        assert!(!dialog_shown(AppState::Playing, false));
        assert!(!dialog_shown(AppState::Menu, true));
    }

    #[test]
    fn the_big_font_goes_by_the_screens_area() {
        assert!(big_font(640.0, 480.0));
        assert!(big_font(800.0, 384.0), "wide and low");
        assert!(!big_font(600.0, 480.0));
        assert_eq!(label_text(Choice::Delete), 323);
    }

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
    fn lines_wrap_at_five_eighths_of_the_view() {
        assert_eq!(wrap_width(540.0, 480.0), 337);
        assert_eq!(wrap_width(1080.0, 960.0), 337, "whatever the resolution");
    }

    #[test]
    fn it_grows_in_a_fifth_of_a_second() {
        assert_eq!(grown(0.0), 0.0);
        assert_eq!(grown(0.1), 0.5);
        assert_eq!(grown(1.0), 1.0);
    }
}
