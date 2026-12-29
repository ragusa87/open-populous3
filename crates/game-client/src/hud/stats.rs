//! Stats tab (docs/specs/ui-and-editor.md "Stats tab", "Population"): the tribe's huts by size (ours only), then its
//! units as a matrix of rows (selected, idle, housed, working, in a boat, in a balloon) by kind, read
//! from `game_core::headcount` each frame. A click on a number adds one more of those units to the
//! selection (`GameMap::next_unit`), Shift + click all of them; a click on a row's total does the same
//! across its kinds.

use super::panel::TabContent;
use super::style::{self, BRONZE, CREAM, EDGE, GOLD, SLATE, SLATE_DARK, text};
use crate::texts::{Translated, t, t_name, t_with};
use crate::tooltip::{Icon, IconImages};
use crate::ui_button::Interaction;
use crate::units::PLAYER;
use crate::units::selection::Selection;
use crate::world::CurrentMap;
use bevy::prelude::*;
use game_core::headcount::{Counts, Headcount, Housing, KINDS, SUPPLY, State, kinds_of};
use game_core::map::GameMap;
use game_core::tribes::TribeId;
use game_core::unit::{UnitId, UnitKind};

pub const TAB: usize = 2;
const TILE: Color = SLATE_DARK;
const SELECTED_TILE: Color = Color::srgb(0.20, 0.38, 0.50);
const SELECTED_TOTAL: Color = Color::srgb(0.13, 0.27, 0.38);
/// Column widths in pixels: the row's label and its total.
const LABEL_W: f32 = 68.0;
const TOTAL_W: f32 = 32.0;
const HUTS_W: f32 = 116.0;
const GAP: f32 = 3.0;

/// A row of the matrix: the selection, or the tribe's units doing a `State`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Row {
    Selected,
    Doing(State),
}

/// The rows in order, in the matrix's two halves, side by side on our bar.
pub const ROWS: [[Row; 3]; 2] = [
    [
        Row::Selected,
        Row::Doing(State::Idle),
        Row::Doing(State::Housed),
    ],
    [
        Row::Doing(State::Working),
        Row::Doing(State::InBoat),
        Row::Doing(State::InBalloon),
    ],
];

impl Row {
    pub fn label(self) -> &'static str {
        t(self.key())
    }

    fn key(self) -> &'static str {
        match self {
            Row::Selected => "row-selected",
            Row::Doing(State::Idle) => "row-idle",
            Row::Doing(State::Housed) => "row-housed",
            Row::Doing(State::Working) => "row-working",
            Row::Doing(State::InBoat) => "row-in-boat",
            Row::Doing(State::InBalloon) => "row-in-balloon",
        }
    }

    fn counts<'a>(self, count: &'a Headcount, selected: &'a Counts) -> &'a Counts {
        match self {
            Row::Selected => selected,
            Row::Doing(state) => count.row(state),
        }
    }
}

/// A number of the matrix: `kind`'s in `row`, or the row's total when None.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cell {
    pub row: Row,
    pub kind: Option<UnitKind>,
}

impl Cell {
    pub fn value(self, count: &Headcount, selected: &Counts) -> u16 {
        let counts = self.row.counts(count, selected);
        self.kind.map_or(counts.total(), |k| counts.get(k))
    }

    /// The units a click adds (rev/ui.md "Followers panel icons" [exe]): the one not selected yet nearest
    /// the camera's cell `near`, `PICK_MANY` of them with Ctrl, every one of them with Shift (never the shaman).
    pub fn pick(
        self,
        map: &GameMap,
        tribe: TribeId,
        selected: &[UnitId],
        how: Pick,
        near: (i32, i32),
    ) -> Vec<UnitId> {
        let Row::Doing(state) = self.row else {
            return Vec::new();
        };
        let count = match how {
            Pick::All => usize::MAX,
            Pick::Many => PICK_MANY,
            Pick::One => 1,
        };
        let mut taken = selected.to_vec();
        let mut picked = Vec::new();
        while picked.len() < count
            && let Some(id) = map.next_unit(tribe, state, self.kind, &taken, near)
        {
            taken.push(id);
            picked.push(id);
        }
        picked
    }

    /// What hovering it says.
    pub fn describe(self, map: &GameMap, tribe: TribeId, selected: &[UnitId]) -> String {
        let what = self.kind.map_or(t("units"), kind_plural);
        let Row::Doing(state) = self.row else {
            return t_with("cell-selected", [("what", what.into())]);
        };
        let units: Vec<UnitId> = map
            .units_in(tribe, state, self.kind)
            .map(|u| u.id)
            .collect();
        let picked = units.iter().filter(|id| selected.contains(id)).count();
        let row = self.row.label().to_lowercase();
        t_with(
            "cell-people",
            [
                ("row", row.into()),
                ("n", units.len().into()),
                ("what", what.into()),
                ("picked", picked.into()),
            ],
        )
    }
}

/// How many a click picks: one, Ctrl's `PICK_MANY`, or Shift's all (Shift wins over Ctrl).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pick {
    One,
    Many,
    All,
}

/// Ctrl + click's count (`MULTIPLE_SELECT_NUM`, 5 [exe]).
pub const PICK_MANY: usize = 5;

fn kind_plural(kind: UnitKind) -> &'static str {
    match kind {
        UnitKind::Brave => t("braves"),
        UnitKind::Warrior => t("warriors"),
        UnitKind::Firewarrior => t("firewarriors"),
        UnitKind::Preacher => t("preachers"),
        UnitKind::Spy => t("spies"),
        UnitKind::Shaman => t("shamans"),
        UnitKind::Wildman => t("wildmen"),
        // Never shown: not among the trainable `KINDS` this UI lists (docs/todo/spells.md "Angel of Death").
        UnitKind::AngelOfDeath => t("angels-of-death"),
    }
}

/// The huts box's tiles: name, built huts of that size, the room they give.
pub fn hut_tiles(h: &Housing) -> [(&'static str, u16, u16); 3] {
    let names = ["hut-small", "hut-medium", "hut-large"].map(t);
    std::array::from_fn(|i| (names[i], h.huts[i], h.huts[i] * SUPPLY[i]))
}

#[derive(Component)]
struct CellText(Cell);
#[derive(Component)]
struct KindHeader(UnitKind);
#[derive(Component)]
struct HutText(usize);
#[derive(Component)]
struct StatsInfo;

pub struct StatsPlugin;

impl Plugin for StatsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(PostStartup, spawn_tab).add_systems(
            Update,
            (cell_clicks.in_set(crate::menu::Gameplay), update_tab).chain(),
        );
    }
}

fn spawn_tab(
    mut commands: Commands,
    tabs: Query<(Entity, &TabContent)>,
    look: Res<super::PanelLook>,
    mut icons: ResMut<IconImages>,
    mut images: ResMut<Assets<Image>>,
) {
    let Some((entity, _)) = tabs.iter().find(|(_, t)| t.0 == TAB) else {
        return;
    };
    commands.entity(entity).with_children(|c| {
        if *look == super::PanelLook::Original {
            return super::original_followers_page::spawn(c, &mut icons, &mut images);
        }
        c.spawn(Node {
            width: percent(100),
            column_gap: px(14),
            ..default()
        })
        .with_children(|page| {
            spawn_huts(page);
            for rows in ROWS {
                spawn_matrix(page, &rows, &mut icons, &mut images);
            }
        });
        c.spawn((StatsInfo, style::info_box()));
    });
}

/// The huts' box: a line per size.
fn spawn_huts(page: &mut ChildSpawnerCommands) {
    page.spawn((
        Node {
            flex_direction: FlexDirection::Column,
            justify_content: JustifyContent::SpaceBetween,
            width: px(HUTS_W),
            flex_shrink: 0.0,
            padding: UiRect::axes(px(8), px(6)),
            border: UiRect::all(px(1)),
            border_radius: BorderRadius::all(px(4)),
            ..default()
        },
        BackgroundColor(TILE),
        BorderColor::all(BRONZE),
    ))
    .with_children(|b| {
        b.spawn((text(t("huts"), 13.0, GOLD), Translated("huts")));
        for i in 0..3 {
            b.spawn((HutText(i), text("", 11.0, CREAM)));
        }
    });
}

/// Half of the units matrix: the kinds' figures over its `rows`.
fn spawn_matrix(
    c: &mut ChildSpawnerCommands,
    rows: &[Row],
    icons: &mut IconImages,
    images: &mut Assets<Image>,
) {
    let line = |height: f32| Node {
        column_gap: px(GAP),
        height: px(height),
        align_items: AlignItems::Stretch,
        ..default()
    };
    let fixed = |width: f32| Node {
        width: px(width),
        flex_shrink: 0.0,
        align_items: AlignItems::Center,
        ..default()
    };
    let shared = || Node {
        flex_grow: 1.0,
        flex_basis: px(0),
        min_width: px(0),
        justify_content: JustifyContent::Center,
        align_items: AlignItems::Center,
        ..default()
    };
    c.spawn(Node {
        flex_direction: FlexDirection::Column,
        justify_content: JustifyContent::SpaceBetween,
        flex_grow: 1.0,
        flex_basis: px(0),
        min_width: px(0),
        max_width: px(360),
        ..default()
    })
    .with_children(|m| {
        m.spawn(line(28.0)).with_children(|r| {
            r.spawn(fixed(LABEL_W));
            r.spawn(Node {
                justify_content: JustifyContent::Center,
                align_items: AlignItems::End,
                ..fixed(TOTAL_W)
            })
            .with_child((text(t("all"), 11.0, CREAM), Translated("all")));
            for kind in KINDS {
                let icon = icons.get(
                    Icon::Unit {
                        kind,
                        tribe: PLAYER.into(),
                    },
                    images,
                );
                r.spawn((KindHeader(kind), Interaction::default(), shared()))
                    .with_child((
                        ImageNode::new(icon),
                        Node {
                            width: px(20.0),
                            height: px(27.0),
                            flex_shrink: 0.0,
                            ..default()
                        },
                    ));
            }
        });
        for &row in rows {
            m.spawn(line(31.0)).with_children(|r| {
                r.spawn(fixed(LABEL_W)).with_child((
                    text(row.label(), 11.0, CREAM),
                    Translated(row.key()),
                    TextLayout::default().with_no_wrap(),
                ));
                for kind in std::iter::once(None).chain(KINDS.map(Some)) {
                    let cell = Cell { row, kind };
                    let node = match kind {
                        None => Node {
                            justify_content: JustifyContent::Center,
                            ..fixed(TOTAL_W)
                        },
                        Some(_) => shared(),
                    };
                    r.spawn((
                        cell,
                        crate::ui_button::button(),
                        Node {
                            border: UiRect::all(px(1)),
                            border_radius: BorderRadius::all(px(3)),
                            ..node
                        },
                        BackgroundColor(TILE),
                        BorderColor::all(EDGE),
                    ))
                    .with_child((CellText(cell), text("", 13.0, CREAM)));
                }
            });
        }
    });
}

/// A click on a number adds the nearest of those units to the camera to the selection, Ctrl + click 5, Shift + click
/// all of them.
fn cell_clicks(
    q: Query<(&Interaction, &Cell), Changed<Interaction>>,
    keys: Res<ButtonInput<KeyCode>>,
    map: Res<CurrentMap>,
    rig: Res<crate::camera::CameraRig>,
    mut selection: ResMut<Selection>,
) {
    let how = if keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]) {
        Pick::All
    } else if keys.any_pressed([KeyCode::ControlLeft, KeyCode::ControlRight]) {
        Pick::Many
    } else {
        Pick::One
    };
    let near = (rig.focus.x.floor() as i32, rig.focus.y.floor() as i32);
    for (interaction, cell) in &q {
        if *interaction == Interaction::Pressed {
            for id in cell.pick(&map.0, PLAYER, &selection.units, how, near) {
                selection.add(id);
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn update_tab(
    active: Res<super::ActiveTab>,
    map: Res<CurrentMap>,
    selection: Res<Selection>,
    mut cells: Query<(&Cell, &Interaction, &mut BackgroundColor, &mut BorderColor)>,
    mut texts: Query<
        (&CellText, &mut Text, &mut TextColor),
        (Without<HutText>, Without<StatsInfo>),
    >,
    headers: Query<(&KindHeader, &Interaction)>,
    mut huts: Query<(&HutText, &mut Text), (Without<CellText>, Without<StatsInfo>)>,
    mut info: Query<&mut Text, (With<StatsInfo>, Without<CellText>, Without<HutText>)>,
) {
    if active.0 != TAB {
        return;
    }
    let count = map.0.headcount(PLAYER);
    let selected = kinds_of(&map.0, &selection.units);
    let housing = map.0.housing(PLAYER);
    for (cell, interaction, mut bg, mut border) in &mut cells {
        let n = cell.value(&count, &selected);
        let fill = match (cell.row, cell.kind) {
            (Row::Selected, None) => SELECTED_TOTAL,
            (Row::Selected, Some(_)) => SELECTED_TILE,
            (_, None) => SLATE,
            _ => TILE,
        };
        bg.set_if_neq(BackgroundColor(fill));
        let hot = cell.row != Row::Selected && n > 0 && *interaction != Interaction::None;
        border.set_if_neq(BorderColor::all(if hot { GOLD } else { EDGE }));
    }
    for (CellText(cell), mut t, mut color) in &mut texts {
        let n = cell.value(&count, &selected);
        let s = n.to_string();
        if t.0 != s {
            t.0 = s;
        }
        color.set_if_neq(TextColor(if n == 0 {
            CREAM.with_alpha(0.35)
        } else {
            CREAM
        }));
    }
    let tiles = hut_tiles(&housing);
    for (HutText(i), mut t) in &mut huts {
        let (name, n, room) = tiles[*i];
        let s = format!("{name:<7}{n:>2} +{room}");
        if t.0 != s {
            t.0 = s;
        }
    }
    let hovered_cell = cells
        .iter()
        .find(|(c, i, _, _)| **i != Interaction::None && c.row != Row::Selected)
        .map(|(c, ..)| *c);
    let hovered_kind = headers
        .iter()
        .find(|(_, i)| **i != Interaction::None)
        .map(|(k, _)| k.0);
    let s = match (hovered_cell, hovered_kind) {
        (Some(cell), _) => cell.describe(&map.0, PLAYER, &selection.units),
        (None, Some(kind)) => t_name(kind.name()),
        (None, None) => String::new(),
    };
    for mut t in &mut info {
        if t.0 != s {
            t.0.clone_from(&s);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use game_core::id::Id;
    use game_core::unit::{Action, Unit};

    fn map_with(units: &[(UnitKind, Action)]) -> GameMap {
        let mut map = GameMap::sandbox_units();
        map.units.clear();
        for (i, (kind, action)) in units.iter().enumerate() {
            let mut u = Unit::new(
                Id::from_raw(i as u32 + 1),
                PLAYER,
                *kind,
                (64 * 512, 64 * 512),
            );
            u.action = *action;
            map.units.push(u);
        }
        map
    }

    #[test]
    fn every_row_is_shown_once_with_a_label() {
        let rows: Vec<Row> = ROWS.concat();
        assert_eq!(rows.len(), 6);
        assert!(rows.iter().all(|r| !r.label().is_empty()));
    }

    #[test]
    fn cells_read_their_row_and_the_selection() {
        let map = map_with(&[
            (UnitKind::Brave, Action::Idle),
            (UnitKind::Brave, Action::Idle),
            (UnitKind::Spy, Action::Hammering),
        ]);
        let count = map.headcount(PLAYER);
        let selected = kinds_of(&map, &[Id::from_raw(2)]);
        let idle_braves = Cell {
            row: Row::Doing(State::Idle),
            kind: Some(UnitKind::Brave),
        };
        assert_eq!(idle_braves.value(&count, &selected), 2);
        assert_eq!(
            Cell {
                row: Row::Doing(State::Working),
                kind: None
            }
            .value(&count, &selected),
            1
        );
        assert_eq!(
            Cell {
                row: Row::Selected,
                kind: Some(UnitKind::Brave)
            }
            .value(&count, &selected),
            1
        );
        assert!(
            idle_braves
                .describe(&map, PLAYER, &[Id::from_raw(2)])
                .starts_with("idle: 2 braves, 1 selected.")
        );
    }

    #[test]
    fn a_click_adds_the_next_unit_shift_all_and_the_selected_row_none() {
        let map = map_with(&[
            (UnitKind::Warrior, Action::Idle),
            (UnitKind::Brave, Action::Idle),
            (UnitKind::Brave, Action::Idle),
        ]);
        let total = Cell {
            row: Row::Doing(State::Idle),
            kind: None,
        };
        let near = (0, 0);
        assert_eq!(total.pick(&map, PLAYER, &[], Pick::One, near).len(), 1);
        assert_eq!(
            total.pick(&map, PLAYER, &[2, 3].map(Id::from_raw), Pick::One, near),
            [Id::from_raw(1)]
        );
        assert_eq!(
            total.pick(&map, PLAYER, &[], Pick::Many, near).len(),
            3,
            "up to 5, all 3 here"
        );
        let mut all = total.pick(&map, PLAYER, &[Id::from_raw(2)], Pick::All, near);
        all.sort();
        assert_eq!(all, [1, 3].map(Id::from_raw));
        assert!(
            Cell {
                row: Row::Selected,
                kind: None
            }
            .pick(&map, PLAYER, &[], Pick::All, near)
            .is_empty()
        );
    }

    #[test]
    fn hut_tiles_give_the_room_per_size() {
        let tiles = hut_tiles(&Housing {
            huts: [3, 2, 1],
            population: 0,
        });
        assert_eq!(tiles, [("Small", 3, 9), ("Medium", 2, 10), ("Large", 1, 7)]);
    }
}
