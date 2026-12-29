//! The panel's frame: the original's pieces when its sprites are there (`original_panel`), else our bar along the
//! bottom: the round minimap, the shaman (`shaman.rs`) with her health, the tribe's mana (`mana.rs`) and people
//! (`population.rs`), then a page per tab, its tabs standing over the bar.

use super::area::{BAR_HEIGHT, MINIMAP_ABOVE};
use super::style::{self, BRONZE, CREAM, EDGE, GOLD, SLATE, SLATE_DARK, shade};
use crate::texts::{Translated, t};
use crate::ui_button::Interaction;
use bevy::prelude::*;

pub const TABS: [&str; 3] = ["Spells", "Build", "Stats"];
/// Their labels' texts.
const TAB_TEXTS: [&str; 3] = ["panel-spells", "panel-build", "panel-stats"];

/// Our own icons (`assets/icons`, baked white) over the world.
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

#[derive(Component)]
pub(crate) struct TabButton(pub usize);

/// The box showing the player's shaman.
#[derive(Component)]
pub struct ShamanPreview;

/// What she is doing, over her health (filled by `shaman.rs`).
#[derive(Component)]
pub struct ShamanStatus;

/// The bar showing the tribe's population (filled by `population.rs`).
#[derive(Component)]
pub struct PopulationStrip;

/// The bar showing the tribe's mana (filled by `mana.rs`).
#[derive(Component)]
pub struct ManaStrip;

/// The other tribes' squares over the bar, while a spy is selected (filled by `disguise.rs`).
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
            .add_systems(PreStartup, spawn_panel.after(crate::tooltip::load_sprites))
            .add_systems(
                Update,
                (spells_for_the_shaman, tab_clicks, tab_visuals).chain(),
            )
            .add_systems(
                PostUpdate,
                style::hide_empty.before(bevy::ui::UiSystems::Layout),
            );
    }
}

/// Our minimap's ring, across, and its place from the view's left.
const RING: f32 = BAR_HEIGHT + MINIMAP_ABOVE - 8.0;
const RING_LEFT: f32 = 10.0;
/// The round window in it, in the original's proportions (`minimap::WINDOW`), its circle filling the ring's inside.
const MINIMAP_HEIGHT: f32 = RING - 18.0;
const MINIMAP_WIDTH: f32 =
    MINIMAP_HEIGHT * super::minimap::WINDOW.0 as f32 / super::minimap::WINDOW.1 as f32;
const TAB_HEIGHT: f32 = 32.0;

fn spawn_panel(
    mut commands: Commands,
    mut icons: ResMut<crate::tooltip::IconImages>,
    mut images: ResMut<Assets<Image>>,
    mut look: ResMut<PanelLook>,
    assets: Res<AssetServer>,
) {
    if icons.original() {
        *look = PanelLook::Original;
        super::original_panel::spawn(&mut commands, &mut icons, &mut images);
        return;
    }
    commands
        .spawn((
            super::area::Bar,
            Node {
                position_type: PositionType::Absolute,
                left: px(0),
                bottom: px(0),
                height: px(BAR_HEIGHT),
                padding: UiRect {
                    left: px(RING_LEFT + RING + 10.0),
                    right: px(10),
                    top: px(8),
                    bottom: px(6),
                },
                column_gap: px(12),
                border: UiRect::top(px(3)),
                ..default()
            },
            shade(SLATE, SLATE_DARK),
            style::raised(),
        ))
        .with_children(|bar| {
            spawn_minimap(bar, &mut images);
            spawn_status(bar);
            bar.spawn(Node {
                flex_grow: 1.0,
                flex_basis: px(0),
                min_width: px(0),
                ..default()
            })
            .with_children(|pages| {
                spawn_tabs(pages, &assets);
                for i in 0..TABS.len() {
                    pages.spawn((
                        TabContent(i),
                        Node {
                            width: percent(100),
                            height: percent(100),
                            ..default()
                        },
                    ));
                }
            });
        });
}

/// [ours] The minimap's round window (`minimap`, the same widget the original panel puts in its rock ring) in a
/// bronze ring standing out over the bar.
fn spawn_minimap(bar: &mut ChildSpawnerCommands, images: &mut Assets<Image>) {
    bar.spawn((
        Node {
            position_type: PositionType::Absolute,
            left: px(RING_LEFT),
            bottom: px(4),
            width: px(RING),
            height: px(RING),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            border: UiRect::all(px(2)),
            border_radius: BorderRadius::MAX,
            ..default()
        },
        shade(BRONZE.lighter(0.16), BRONZE.mix(&EDGE, 0.35)),
        BorderColor::all(EDGE),
        BoxShadow::new(Color::BLACK.with_alpha(0.55), px(0), px(2), px(0), px(8)),
    ))
    .with_children(|ring| {
        ring.spawn(Node {
            width: px(MINIMAP_WIDTH),
            height: px(MINIMAP_HEIGHT),
            flex_shrink: 0.0,
            ..default()
        })
        .with_children(|window| {
            window.spawn(super::minimap::spawn(images));
            window.spawn((
                super::minimap::MinimapWindow,
                super::minimap::full(),
                Interaction::default(),
                bevy::ui::RelativeCursorPosition::default(),
            ));
        });
    });
}

/// The shaman's box, and beside it her health and the tribe's mana and people.
fn spawn_status(bar: &mut ChildSpawnerCommands) {
    bar.spawn(Node {
        width: px(290),
        min_width: px(230),
        column_gap: px(8),
        ..default()
    })
    .with_children(|status| {
        status.spawn((
            ShamanPreview,
            crate::ui_button::button(),
            Node {
                width: px(88),
                height: percent(100),
                flex_shrink: 0.0,
                border: UiRect::all(px(2)),
                overflow: Overflow::clip(),
                ..default()
            },
            shade(Color::srgb(0.16, 0.27, 0.36), SLATE_DARK),
            style::sunken(),
        ));
        status
            .spawn(Node {
                flex_direction: FlexDirection::Column,
                flex_grow: 1.0,
                flex_basis: px(0),
                min_width: px(0),
                justify_content: JustifyContent::SpaceBetween,
                ..default()
            })
            .with_children(|column| {
                column.spawn((
                    ShamanStatus,
                    Node {
                        flex_direction: FlexDirection::Column,
                        row_gap: px(8),
                        ..default()
                    },
                ));
                column.spawn((ManaStrip, style::bar_track()));
                column.spawn((PopulationStrip, style::bar_track()));
            });
        status.spawn((
            DisguiseStrip,
            Node {
                position_type: PositionType::Absolute,
                left: px(0),
                bottom: percent(100),
                margin: UiRect::bottom(px(16)),
                column_gap: px(6),
                display: Display::None,
                ..default()
            },
        ));
    });
}

/// The tabs, and the encyclopaedia's "?", standing over the pages.
fn spawn_tabs(pages: &mut ChildSpawnerCommands, assets: &AssetServer) {
    let button = |width: f32| {
        (
            crate::ui_button::button(),
            Node {
                width: px(width),
                height: px(TAB_HEIGHT),
                column_gap: px(7),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                border: UiRect::all(px(2)),
                border_radius: BorderRadius::all(px(5)),
                ..default()
            },
            shade(SLATE, SLATE_DARK),
            BorderColor::all(BRONZE),
        )
    };
    pages
        .spawn(Node {
            position_type: PositionType::Absolute,
            left: px(0),
            bottom: percent(100),
            margin: UiRect::bottom(px(4)),
            column_gap: px(6),
            ..default()
        })
        .with_children(|row| {
            for (i, label) in TAB_TEXTS.into_iter().enumerate() {
                row.spawn((TabButton(i), button(104.0)))
                    .with_children(|tab| {
                        spawn_tab_icon(tab, i, assets);
                        tab.spawn((style::text(t(label), 14.0, CREAM), Translated(label)));
                    });
            }
            row.spawn((
                crate::encyclopaedia::QueryButton { asks: false },
                button(TAB_HEIGHT),
            ))
            .with_child(style::text("?", 14.0, CREAM));
        });
}

/// A spell's icon, a building's, and a small chart.
fn spawn_tab_icon(tab: &mut ChildSpawnerCommands, i: usize, assets: &AssetServer) {
    let icon = match i {
        SPELLS_TAB => "icons/spells/blast.png",
        super::build::BUILD_TAB => "icons/buildings/hut.png",
        _ => {
            tab.spawn(Node {
                align_items: AlignItems::End,
                column_gap: px(2),
                ..default()
            })
            .with_children(|chart| {
                for height in [6, 14, 10] {
                    chart.spawn((
                        Node {
                            width: px(4),
                            height: px(height),
                            ..default()
                        },
                        BackgroundColor(CREAM),
                    ));
                }
            });
            return;
        }
    };
    tab.spawn((
        ImageNode::new(assets.load(icon)).with_color(CREAM),
        Node {
            width: px(18),
            height: px(18),
            ..default()
        },
        Pickable::IGNORE,
    ));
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
    mut sounds: MessageWriter<crate::audio::PlaySound>,
) {
    for (i, tab) in &q {
        if *i == Interaction::Pressed && active.set_if_neq(ActiveTab(tab.0)) {
            sounds.write(crate::audio::PlaySound::flat(
                crate::audio::SoundCue::PageTurn,
            ));
        }
    }
}

/// The open tab blue with a gold trim, the hovered one lighter; the open page shown.
#[allow(clippy::type_complexity)]
fn tab_visuals(
    active: Res<ActiveTab>,
    mut buttons: Query<
        (
            &TabButton,
            &Interaction,
            &mut BackgroundGradient,
            &mut BorderColor,
        ),
        Without<super::original_panel::Framed>,
    >,
    mut contents: Query<(&TabContent, &mut Node)>,
) {
    for (tab, interaction, mut fill, mut trim) in &mut buttons {
        let open = tab.0 == active.0;
        let hot = *interaction != Interaction::None;
        fill.set_if_neq(match (open, hot) {
            (true, _) => shade(Color::srgb(0.27, 0.52, 0.66), Color::srgb(0.12, 0.29, 0.42)),
            (_, true) => shade(SLATE.lighter(0.08), SLATE),
            _ => shade(SLATE, SLATE_DARK),
        });
        trim.set_if_neq(BorderColor::all(if open { GOLD } else { BRONZE }));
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
