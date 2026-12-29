//! Our panel's look (`--no-original`): slate stone, bronze and gold trims, cream writing and icons.

use bevy::prelude::*;

pub const SLATE: Color = Color::srgb(0.235, 0.270, 0.305);
pub const SLATE_DARK: Color = Color::srgb(0.115, 0.140, 0.165);
pub const EDGE: Color = Color::srgb(0.070, 0.085, 0.105);
pub const EDGE_LIGHT: Color = Color::srgb(0.420, 0.465, 0.505);
pub const BRONZE: Color = Color::srgb(0.560, 0.380, 0.210);
pub const GOLD: Color = Color::srgb(1.0, 0.790, 0.330);
pub const CREAM: Color = Color::srgb(0.960, 0.915, 0.800);
/// Behind what floats over the map: the hovered tile's description.
const VEIL: Color = Color::srgba(0.070, 0.085, 0.105, 0.90);

/// A vertical gradient, `top` to `bottom`.
pub fn shade(top: Color, bottom: Color) -> BackgroundGradient {
    BackgroundGradient::from(LinearGradient::to_bottom(vec![
        ColorStop::new(top, percent(0)),
        ColorStop::new(bottom, percent(100)),
    ]))
}

/// How far a dimmed tile's fill and edge go to the dark.
const DIMMED: f32 = 0.62;

/// The fill and edge of a spell's or building's tile: the same for all, `dimmed` when it cannot be used now.
pub fn tile_colors(dimmed: bool, hovered: bool) -> (BackgroundGradient, Color) {
    let lit = if hovered { 0.08 } else { 0.0 };
    let dim = |c: Color| if dimmed { c.mix(&EDGE, DIMMED) } else { c };
    let fill = shade(
        dim(SLATE.lighter(0.08)).lighter(lit),
        dim(SLATE.darker(0.03)).lighter(lit),
    );
    (fill, dim(EDGE_LIGHT))
}

/// A raised edge: lit from the top left.
pub fn raised() -> BorderColor {
    BorderColor {
        top: EDGE_LIGHT,
        left: EDGE_LIGHT.with_alpha(0.7),
        right: EDGE,
        bottom: EDGE,
    }
}

/// A sunken edge.
pub fn sunken() -> BorderColor {
    BorderColor {
        top: EDGE,
        left: EDGE,
        right: EDGE_LIGHT.with_alpha(0.5),
        bottom: EDGE_LIGHT.with_alpha(0.7),
    }
}

pub fn text(s: impl Into<String>, size: f32, color: Color) -> impl Bundle {
    (
        Text::new(s),
        TextFont {
            font_size: FontSize::Px(size),
            ..default()
        },
        TextColor(color),
        Pickable::IGNORE,
    )
}

/// A status bar's hollow, `BAR` high: its fill (`fill`) then its writing (`writing`) go inside.
pub const BAR: f32 = 24.0;

pub fn bar_track() -> impl Bundle {
    (
        Node {
            height: px(BAR),
            border: UiRect::all(px(2)),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            overflow: Overflow::clip(),
            ..default()
        },
        BackgroundColor(SLATE_DARK),
        sunken(),
    )
}

/// A bar's fill, its `width` and colour the caller's to keep.
pub fn bar_fill(color: Color) -> impl Bundle {
    (
        Node {
            position_type: PositionType::Absolute,
            left: px(0),
            top: px(0),
            bottom: px(0),
            width: percent(0),
            ..default()
        },
        BackgroundColor(color),
        shade(Color::BLACK.with_alpha(0.18), Color::BLACK.with_alpha(0.52)),
    )
}

/// What is written over a bar.
pub fn bar_text() -> impl Bundle {
    (
        text("", 13.0, CREAM),
        TextShadow {
            offset: Vec2::splat(1.5),
            color: Color::BLACK,
        },
        TextLayout::default().with_no_wrap(),
    )
}

/// The description of what is hovered, floating over the tabs; hidden while empty (`hide_empty`).
#[derive(Component)]
pub struct InfoBox;

pub fn info_box() -> impl Bundle {
    (
        InfoBox,
        text("", 13.0, CREAM),
        Node {
            position_type: PositionType::Absolute,
            left: px(0),
            bottom: percent(100),
            margin: UiRect::bottom(px(44)),
            max_width: px(440),
            padding: UiRect::axes(px(10), px(7)),
            border: UiRect::all(px(1)),
            border_radius: BorderRadius::all(px(4)),
            display: Display::None,
            ..default()
        },
        BackgroundColor(VEIL),
        BorderColor::all(BRONZE),
        GlobalZIndex(1),
    )
}

pub fn hide_empty(mut boxes: Query<(&Text, &mut Node), (With<InfoBox>, Changed<Text>)>) {
    for (text, mut node) in &mut boxes {
        node.display = if text.0.is_empty() {
            Display::None
        } else {
            Display::Flex
        };
    }
}
