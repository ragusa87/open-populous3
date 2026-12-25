//! Left panel frame: shaman preview box (filled by `shaman.rs`), the population strip (`population.rs`), the mana
//! strip (`mana.rs`), the disguise squares (`disguise.rs`), tab buttons, one content node per tab.

use crate::ui_button::Interaction;
use bevy::prelude::*;

/// Our panel's width (`--no-original`), logical pixels.
pub const PANEL_WIDTH: f32 = 204.0;
/// The original panel's width, a share of the view's height (rev/ui.md "Side panel": 100 of 640 wide, which at
/// 4:3 is 100 of 480 high; ours by the height on any window so its boxes keep their shape).
pub const ORIGINAL_SHARE: f32 = 100.0 / 480.0;
pub const TABS: [&str; 3] = ["Spells", "Build", "Stats"];

pub const PARCHMENT: Color = Color::srgb(0.80, 0.56, 0.20);
pub const DARK_BROWN: Color = Color::srgb(0.30, 0.18, 0.06);
pub const INK: Color = Color::srgb(0.18, 0.10, 0.03);
/// Our own icons (`assets/icons`, baked white) on the panel's tiles, and over the world, where black would be lost.
pub const ICON_ON_PANEL: Color = Color::BLACK;
pub const ICON_OVER_WORLD: Color = Color::srgb(1.0, 0.92, 0.70);

#[derive(Resource, Default, Clone, Copy, PartialEq, Eq)]
pub struct ActiveTab(pub usize);

/// Which panel is drawn, decided once at start: the original's pieces when its sprites are there, else ours.
#[derive(Resource, Default, Clone, Copy, Debug, PartialEq, Eq)]
pub enum PanelLook {
    #[default]
    Ours,
    Original,
}

/// The panel's width now, logical pixels: what lies left of it is the panel, right of it the map.
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct PanelWidth(pub f32);

impl Default for PanelWidth {
    fn default() -> Self {
        PanelWidth(PANEL_WIDTH)
    }
}

/// The panel's width for `look` in a view `height` logical pixels high.
pub fn panel_width(look: PanelLook, height: f32) -> f32 {
    match look {
        PanelLook::Ours => PANEL_WIDTH,
        PanelLook::Original => (height * ORIGINAL_SHARE).round(),
    }
}

/// A node kept this many pixels right of the panel (its `left`).
#[derive(Component, Clone, Copy)]
pub struct RightOfPanel(pub f32);

#[derive(Component)]
pub(super) struct TabButton(pub usize);

/// The box at the top of the panel showing the player's shaman.
#[derive(Component)]
pub struct ShamanPreview;

/// The strip under the preview showing the tribe's population (filled by `population.rs`).
#[derive(Component)]
pub struct PopulationStrip;

/// The strip under the population strip showing the tribe's mana (filled by `mana.rs`).
#[derive(Component)]
pub struct ManaStrip;

/// The other tribes' squares under the mana strip, while a spy is selected (filled by `disguise.rs`).
#[derive(Component)]
pub struct DisguiseStrip;

/// Content root of tab `n`; other plugins spawn their widgets inside it.
#[derive(Component)]
pub struct TabContent(pub usize);

pub struct PanelPlugin;

impl Plugin for PanelPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ActiveTab>()
            .init_resource::<PanelLook>()
            .init_resource::<PanelWidth>()
            .add_systems(PreStartup, spawn_panel.after(crate::tooltip::load_sprites))
            .add_systems(PreUpdate, (track_width, place_right_of_panel).chain())
            .add_systems(
                Update,
                (spells_for_the_shaman, tab_clicks, tab_visuals).chain(),
            );
    }
}

/// The original's panel when its sprites are there (`original_panel`), else ours.
/// Our panel's minimap window, layout units: the original's 100 x 96.
const MINIMAP: (f32, f32) = (
    super::minimap::WINDOW.0 as f32,
    super::minimap::WINDOW.1 as f32,
);

fn spawn_panel(
    mut commands: Commands,
    mut icons: ResMut<crate::tooltip::IconImages>,
    mut images: ResMut<Assets<Image>>,
    mut look: ResMut<PanelLook>,
) {
    if icons.original() {
        *look = PanelLook::Original;
        super::original_panel::spawn(&mut commands, &mut icons, &mut images);
        return;
    }
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: px(0),
                top: px(0),
                bottom: px(0),
                width: px(PANEL_WIDTH),
                flex_direction: FlexDirection::Column,
                padding: UiRect::all(px(6)),
                row_gap: px(6),
                border: UiRect::right(px(3)),
                ..default()
            },
            BackgroundColor(PARCHMENT),
            BorderColor::all(DARK_BROWN),
        ))
        .with_children(|panel| {
            // [ours] The minimap's round window (`minimap`, the same widget the original panel puts in its rock ring)
            // beside the shaman's preview, both `MINIMAP` tall.
            panel
                .spawn(Node {
                    column_gap: px(6),
                    height: px(MINIMAP.1),
                    ..default()
                })
                .with_children(|row| {
                    row.spawn(Node {
                        width: px(MINIMAP.0),
                        height: px(MINIMAP.1),
                        flex_shrink: 0.0,
                        ..default()
                    })
                    .with_children(|window| {
                        window.spawn(super::minimap::spawn(&mut images));
                        window.spawn((
                            super::minimap::MinimapWindow,
                            super::minimap::full(),
                            Interaction::default(),
                            bevy::ui::RelativeCursorPosition::default(),
                        ));
                    });
                    row.spawn((
                        ShamanPreview,
                        crate::ui_button::button(),
                        Node {
                            flex_grow: 1.0,
                            border: UiRect::all(px(2)),
                            overflow: Overflow::clip(),
                            ..default()
                        },
                        BackgroundColor(Color::srgb(0.08, 0.16, 0.30)),
                        BorderColor::all(DARK_BROWN),
                    ));
                });
            panel.spawn((
                PopulationStrip,
                Node {
                    column_gap: px(6),
                    align_items: AlignItems::Center,
                    height: px(18),
                    ..default()
                },
            ));
            panel.spawn((
                ManaStrip,
                Node {
                    column_gap: px(6),
                    align_items: AlignItems::Center,
                    height: px(18),
                    ..default()
                },
            ));
            panel.spawn((
                DisguiseStrip,
                Node {
                    column_gap: px(6),
                    align_items: AlignItems::Center,
                    height: px(18),
                    display: Display::None,
                    ..default()
                },
            ));
            panel
                .spawn(Node {
                    column_gap: px(4),
                    ..default()
                })
                .with_children(|row| {
                    for (i, label) in TABS.iter().enumerate() {
                        row.spawn((
                            TabButton(i),
                            crate::ui_button::button(),
                            Node {
                                flex_grow: 1.0,
                                height: px(28),
                                justify_content: JustifyContent::Center,
                                align_items: AlignItems::Center,
                                border: UiRect::all(px(2)),
                                ..default()
                            },
                            BackgroundColor(PARCHMENT),
                            BorderColor::all(DARK_BROWN),
                        ))
                        .with_child((
                            Text::new(*label),
                            TextFont {
                                font_size: FontSize::Px(13.0),
                                ..default()
                            },
                            TextColor(INK),
                        ));
                    }
                    row.spawn((
                        crate::encyclopaedia::QueryButton { asks: false },
                        crate::ui_button::button(),
                        Node {
                            width: px(24),
                            height: px(28),
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::Center,
                            border: UiRect::all(px(2)),
                            ..default()
                        },
                        BackgroundColor(PARCHMENT),
                        BorderColor::all(DARK_BROWN),
                    ))
                    .with_child((
                        Text::new("?"),
                        TextFont {
                            font_size: FontSize::Px(13.0),
                            ..default()
                        },
                        TextColor(INK),
                    ));
                });
            for i in 0..TABS.len() {
                panel.spawn((
                    TabContent(i),
                    Node {
                        flex_direction: FlexDirection::Column,
                        row_gap: px(6),
                        ..default()
                    },
                ));
            }
        });
}

/// From the game camera's view, not the window: a headless shot has none, only its image.
fn track_width(
    look: Res<PanelLook>,
    cams: Query<&Camera, With<crate::camera::GameCamera>>,
    mut width: ResMut<PanelWidth>,
) {
    if let Some(view) = cams.iter().next().and_then(Camera::logical_viewport_size) {
        width.set_if_neq(PanelWidth(panel_width(*look, view.y)));
    }
}

fn place_right_of_panel(width: Res<PanelWidth>, mut nodes: Query<(&RightOfPanel, &mut Node)>) {
    for (offset, mut node) in &mut nodes {
        let left = px(width.0 + offset.0);
        if node.left != left {
            node.left = left;
        }
    }
}

/// The Spells tab, by its place in `TABS`.
pub const SPELLS_TAB: usize = 0;

/// The tab to open when the selection goes from `before` to `now`: the Spells tab when it changed and the player's
/// `shaman` is in it; None otherwise (the tab stays as the player left it).
pub fn tab_for_selection(
    before: &[game_core::unit::UnitId],
    now: &[game_core::unit::UnitId],
    shaman: Option<game_core::unit::UnitId>,
) -> Option<usize> {
    (before != now && shaman.is_some_and(|s| now.contains(&s))).then_some(SPELLS_TAB)
}

/// A new selection holding the shaman opens the Spells tab.
fn spells_for_the_shaman(
    selection: Res<crate::units::selection::Selection>,
    map: Res<crate::world::CurrentMap>,
    mut before: Local<Vec<game_core::unit::UnitId>>,
    mut active: ResMut<ActiveTab>,
) {
    if *before == selection.units {
        return;
    }
    let shaman = map.0.shaman_of(crate::units::PLAYER).map(|u| u.id);
    if let Some(tab) = tab_for_selection(&before, &selection.units, shaman) {
        active.set_if_neq(ActiveTab(tab));
    }
    before.clone_from(&selection.units);
}

fn tab_clicks(
    q: Query<(&Interaction, &TabButton), Changed<Interaction>>,
    mut active: ResMut<ActiveTab>,
) {
    for (i, tab) in &q {
        if *i == Interaction::Pressed {
            active.0 = tab.0;
        }
    }
}

fn tab_visuals(
    active: Res<ActiveTab>,
    mut buttons: Query<(&TabButton, &mut BackgroundColor), Without<super::original_panel::Framed>>,
    mut contents: Query<(&TabContent, &mut Node)>,
) {
    for (tab, mut bg) in &mut buttons {
        bg.0 = if tab.0 == active.0 {
            Color::srgb(1.0, 0.82, 0.40)
        } else {
            Color::srgb(0.62, 0.42, 0.14)
        };
    }
    for (content, mut node) in &mut contents {
        node.display = if content.0 == active.0 {
            Display::Flex
        } else {
            Display::None
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use game_core::id::Id;

    #[test]
    fn the_original_panel_is_a_share_of_the_view_s_height() {
        assert_eq!(panel_width(PanelLook::Ours, 1080.0), PANEL_WIDTH);
        assert_eq!(
            panel_width(PanelLook::Original, 480.0),
            100.0,
            "640x480: the original's"
        );
        assert_eq!(
            panel_width(PanelLook::Original, 720.0),
            150.0,
            "1280x720: not stretched to 200"
        );
        assert_eq!(panel_width(PanelLook::Original, 1024.0), 213.0);
    }

    #[test]
    fn a_selection_with_the_shaman_opens_the_spells_tab() {
        let (shaman, brave) = (Id::from_raw(1), Id::from_raw(2));
        assert_eq!(
            tab_for_selection(&[], &[shaman], Some(shaman)),
            Some(SPELLS_TAB),
            "she is selected"
        );
        assert_eq!(
            tab_for_selection(&[shaman], &[shaman, brave], Some(shaman)),
            Some(SPELLS_TAB),
            "a brave added to her"
        );
        assert_eq!(
            tab_for_selection(&[shaman], &[shaman], Some(shaman)),
            None,
            "unchanged: the tab stays as left"
        );
        assert_eq!(
            tab_for_selection(&[], &[brave], Some(shaman)),
            None,
            "without her"
        );
        assert_eq!(tab_for_selection(&[], &[brave], None), None, "no shaman");
    }
}
