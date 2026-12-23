//! The original panel's Followers page (rev/ui.md "Followers page"): six rows (selected, idle, housed,
//! busy, boats, balloons) of a row-total cell with the row's icon, then one cell per type under the followers row's
//! columns, each with the row's faded figure and its count. A click adds the nearest of those followers to the
//! selection (Ctrl + click 5, Shift + click all), on the Selected row takes them out of it, on a vehicle row adds the
//! crews of the nearest vehicles carrying that type; a right click looks at the next one, in turn. A vehicle row is
//! there while the tribe owns such a vehicle. Without the original files `stats.rs` draws ours.

use super::frames::FrameSet;
use super::original_followers::{
    COMMANDEE, COUNT, DISABLED_ALPHA, InView, camera_cell, count_text, counted, follower_counts,
    reach, wrapped_d2,
};
use super::original_panel::{Commandee, Framed, SMALL_BUTTON, rect, sprite, uy};
use super::panel_tooltip::HelpText;
use super::stats::{PICK_MANY, Pick};
use crate::camera::CameraRig;
use crate::tooltip::IconImages;
use crate::ui_button::Interaction;
use crate::units::PLAYER;
use crate::units::selection::{Selection, selectable};
use crate::world::CurrentMap;
use bevy::prelude::*;
use game_core::headcount::{KINDS, State, page_row};
use game_core::map::GameMap;
use game_core::tribes::TribeId;
use game_core::unit::{UnitId, UnitKind};
use game_core::vehicle::VehicleKind;
use std::collections::HashMap;

/// What a row counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Row {
    Selected,
    Task(State),
    Vehicles(VehicleKind),
}

/// A row: what it counts, its y on the page, its icon (+1 pressed) and its cells' faded figure.
struct RowLook {
    row: Row,
    y: f32,
    icon: usize,
    figure: usize,
}

const ROWS: [RowLook; 6] = [
    RowLook {
        row: Row::Selected,
        y: 6.0,
        icon: 639,
        figure: 1084,
    },
    RowLook {
        row: Row::Task(State::Idle),
        y: 47.0,
        icon: 641,
        figure: 1085,
    },
    RowLook {
        row: Row::Task(State::Housed),
        y: 88.0,
        icon: 643,
        figure: 1086,
    },
    RowLook {
        row: Row::Task(State::Working),
        y: 129.0,
        icon: 645,
        figure: 1087,
    },
    RowLook {
        row: Row::Vehicles(VehicleKind::Boat),
        y: 190.0,
        icon: 653,
        figure: 655,
    },
    RowLook {
        row: Row::Vehicles(VehicleKind::Balloon),
        y: 231.0,
        icon: 647,
        figure: 1088,
    },
];

/// Cell size and column step, 640x480 units; the first column's x is the followers row's (a guess there too).
const CELL: (f32, f32) = (15.0, 34.0);
const FIRST_X: f32 = 2.0;
const STEP: f32 = 16.0;
/// The page's top in the layout is 204; our page node starts at 206.
const PAGE_TOP_SHIFT: f32 = -2.0;
/// The first tooltip (Selected row, row total); then six per row: the total's, then the five types'.
const FIRST_HELP: usize = 777;

/// One thing a cell counts: a follower, or a vehicle with its crew; where it is and who a click would take.
#[derive(Clone, Debug, PartialEq)]
pub struct Member {
    pub id: u32,
    pub cell: (i32, i32),
    pub units: Vec<UnitId>,
}

/// Whether `u` makes its vehicle count on a vehicle row: one of `tribe`'s followers, or its shaman (she counts in the
/// row total only, having no column).
fn aboard_counts(u: &game_core::unit::Unit, tribe: TribeId) -> bool {
    counted(u, tribe, None)
        || (u.kind == UnitKind::Shaman && u.owner == tribe && u.is_alive() && !u.statuses.ghost)
}

/// What `row` and `kind` (None: every type) count for `tribe`, with `selected` the selection, within `reach` only
/// under the Commandee toggle.
pub fn members(
    map: &GameMap,
    tribe: TribeId,
    row: Row,
    kind: Option<UnitKind>,
    selected: &[UnitId],
    reach: Option<&InView>,
) -> Vec<Member> {
    let of_kind = |k: UnitKind| kind.is_none_or(|x| x == k);
    let followers = map
        .units
        .iter()
        .filter(|u| counted(u, tribe, reach) && of_kind(u.kind));
    let unit = |u: &game_core::unit::Unit| Member {
        id: u.id.raw(),
        cell: u.cell(),
        units: vec![u.id],
    };
    match row {
        Row::Selected => followers
            .filter(|u| selected.contains(&u.id))
            .map(unit)
            .collect(),
        Row::Task(state) => followers
            .filter(|u| page_row(map, u) == Some(state))
            .map(unit)
            .collect(),
        Row::Vehicles(vk) => map
            .vehicles
            .iter()
            .filter(|(id, v)| v.kind == vk && reach.is_none_or(|r| r.vehicles.contains(id)))
            .filter_map(|(id, v)| {
                let crew: Vec<UnitId> = v
                    .passengers
                    .iter()
                    .filter(|&&p| map.unit(p).is_some_and(|u| aboard_counts(u, tribe)))
                    .copied()
                    .collect();
                let carries = crew
                    .iter()
                    .any(|&p| map.unit(p).is_some_and(|u| of_kind(u.kind)));
                carries.then(|| Member {
                    id: id.raw(),
                    cell: v.cell(),
                    units: crew,
                })
            })
            .collect(),
    }
}

/// What a left click on a cell does to the selection: the followers to add, or on the Selected row to take out.
#[derive(Clone, Debug, PartialEq)]
pub enum Change {
    Add(Vec<UnitId>),
    Remove(Vec<UnitId>),
}

/// A left click on `row`'s cell: the nearest of `members` to `camera` first (lowest id on a tie), one, `PICK_MANY` or
/// all of them; on the Selected row one or all (Ctrl counts as a plain click), else only those not selected yet.
pub fn click(
    map: &GameMap,
    row: Row,
    mut members: Vec<Member>,
    selected: &[UnitId],
    how: Pick,
    camera: (i32, i32),
) -> Change {
    let size = map.terrain.size() as i32;
    members.sort_by_key(|m| (wrapped_d2(m.cell, camera, size), m.id));
    let count = |how: Pick| match how {
        Pick::All => usize::MAX,
        Pick::Many => PICK_MANY,
        Pick::One => 1,
    };
    if row == Row::Selected {
        let how = if how == Pick::Many { Pick::One } else { how };
        return Change::Remove(
            members
                .into_iter()
                .take(count(how))
                .flat_map(|m| m.units)
                .collect(),
        );
    }
    let takeable =
        |id: &UnitId| !selected.contains(id) && map.unit(*id).and_then(selectable).is_some();
    let picked = members
        .into_iter()
        .filter(|m| m.units.iter().any(takeable))
        .take(count(how));
    Change::Add(picked.flat_map(|m| m.units).filter(takeable).collect())
}

/// The member a right click looks at: the one after `last` by id, wrapping round; None when there is none.
pub fn next_in_turn(members: &[Member], last: Option<u32>) -> Option<&Member> {
    let mut sorted: Vec<&Member> = members.iter().collect();
    sorted.sort_by_key(|m| m.id);
    let after = last
        .and_then(|l| sorted.iter().position(|m| m.id > l))
        .unwrap_or(0);
    sorted.get(after).copied().or(sorted.first().copied())
}

/// A cell: its row (index into `ROWS`) and type (None: the row total).
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct PageCell {
    row: usize,
    kind: Option<UnitKind>,
}

impl PageCell {
    fn column(self) -> usize {
        self.kind
            .and_then(|k| KINDS.iter().position(|&x| x == k))
            .map_or(0, |i| i + 1)
    }
}

#[derive(Component)]
struct RowIcon(usize);
#[derive(Component)]
struct PageCount(PageCell);

pub struct OriginalFollowersPagePlugin;

impl Plugin for OriginalFollowersPagePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            (
                (left_clicks, right_clicks).in_set(crate::menu::Gameplay),
                update_page.before(super::original_panel::DrawFrames),
            ),
        );
    }
}

/// Spawns the page's cells in the Followers page node `c`.
pub fn spawn(c: &mut ChildSpawnerCommands, icons: &mut IconImages, images: &mut Assets<Image>) {
    let framed = Framed::new(
        CELL.0 as usize,
        CELL.1 as usize,
        FrameSet::nine(SMALL_BUTTON[0]),
        FrameSet::nine(SMALL_BUTTON[1]),
        FrameSet::nine(SMALL_BUTTON[2]),
    );
    for (r, look) in ROWS.iter().enumerate() {
        for kind in std::iter::once(None).chain(KINDS.map(Some)) {
            let cell = PageCell { row: r, kind };
            let x = FIRST_X + STEP * cell.column() as f32;
            let help = HelpText::of(FIRST_HELP + 6 * r + cell.column());
            c.spawn((
                cell,
                crate::ui_button::button(),
                help,
                framed,
                super::original_panel::stretched(Handle::default()),
                rect(x, look.y + PAGE_TOP_SHIFT, CELL.0, CELL.1),
            ))
            .with_children(|c| {
                let figure = if kind.is_none() {
                    look.icon
                } else {
                    look.figure
                };
                let size = icons
                    .sprite(figure, images)
                    .map_or(Vec2::new(13.0, 20.0), |s| s.1);
                let at = ((CELL.0 - size.x) / 2.0, 2.0, size.x, size.y);
                let mut f = c.spawn(sprite(icons, images, figure, at));
                if kind.is_none() {
                    f.insert(RowIcon(figure));
                }
                c.spawn((
                    PageCount(cell),
                    Text::new(""),
                    TextFont {
                        font_size: FontSize::Vh(10.0 * 100.0 / 480.0),
                        ..default()
                    },
                    TextColor(COUNT),
                    TextLayout::justify(Justify::Center),
                    Node {
                        position_type: PositionType::Absolute,
                        left: px(0),
                        right: px(0),
                        bottom: uy(1.0),
                        justify_content: JustifyContent::Center,
                        ..default()
                    },
                    Pickable::IGNORE,
                ));
            });
        }
    }
}

/// Whether `row` is on the page: a vehicle row only while `tribe` owns at least one, occupied or not.
fn shown(map: &GameMap, tribe: TribeId, row: Row) -> bool {
    match row {
        Row::Vehicles(kind) => map
            .vehicles
            .iter()
            .any(|(_, v)| v.kind == kind && v.owner == tribe),
        _ => true,
    }
}

/// Whether the player has any follower of the cell's type at all (the row totals always do).
fn enabled(present: &[u16; 5], cell: PageCell) -> bool {
    cell.kind.is_none() || present[cell.column() - 1] > 0
}

fn active(active: &super::ActiveTab) -> bool {
    active.0 == super::stats::TAB
}

fn left_clicks(
    q: Query<(&Interaction, &PageCell), Changed<Interaction>>,
    tab: Res<super::ActiveTab>,
    keys: Res<ButtonInput<KeyCode>>,
    map: Res<CurrentMap>,
    rig: Res<CameraRig>,
    commandee: Res<Commandee>,
    in_view: Res<InView>,
    mut selection: ResMut<Selection>,
) {
    if !active(&tab) {
        return;
    }
    let how = if keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]) {
        Pick::All
    } else if keys.any_pressed([KeyCode::ControlLeft, KeyCode::ControlRight]) {
        Pick::Many
    } else {
        Pick::One
    };
    let present = follower_counts(&map.0, PLAYER, None);
    for (_, &cell) in q
        .iter()
        .filter(|(i, c)| **i == Interaction::Pressed && enabled(&present, **c))
    {
        let row = ROWS[cell.row].row;
        let found = members(
            &map.0,
            PLAYER,
            row,
            cell.kind,
            &selection.units,
            reach(&commandee, &in_view),
        );
        match click(&map.0, row, found, &selection.units, how, camera_cell(&rig)) {
            Change::Add(ids) => ids.into_iter().for_each(|id| selection.add(id)),
            Change::Remove(ids) => selection.units.retain(|id| !ids.contains(id)),
        }
    }
}

fn right_clicks(
    q: Query<(&Interaction, &PageCell)>,
    tab: Res<super::ActiveTab>,
    buttons: Res<ButtonInput<MouseButton>>,
    map: Res<CurrentMap>,
    selection: Res<Selection>,
    commandee: Res<Commandee>,
    in_view: Res<InView>,
    mut rig: ResMut<CameraRig>,
    mut last: Local<HashMap<PageCell, u32>>,
) {
    if !active(&tab) || !buttons.just_pressed(MouseButton::Right) {
        return;
    }
    let present = follower_counts(&map.0, PLAYER, None);
    let Some((_, &cell)) = q
        .iter()
        .find(|(i, c)| **i == Interaction::Hovered && enabled(&present, **c))
    else {
        return;
    };
    let found = members(
        &map.0,
        PLAYER,
        ROWS[cell.row].row,
        cell.kind,
        &selection.units,
        reach(&commandee, &in_view),
    );
    if let Some(m) = next_in_turn(&found, last.get(&cell).copied()) {
        last.insert(cell, m.id);
        rig.look_at_cell(m.cell);
    }
}

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn update_page(
    tab: Res<super::ActiveTab>,
    map: Res<CurrentMap>,
    commandee: Res<Commandee>,
    in_view: Res<InView>,
    selection: Res<Selection>,
    mut cells: Query<
        (
            &PageCell,
            &Interaction,
            &mut ImageNode,
            &Children,
            &mut HelpText,
            &mut Visibility,
        ),
        (Without<RowIcon>, Without<PageCount>),
    >,
    mut icons_q: Query<(&RowIcon, &mut ImageNode), Without<PageCell>>,
    mut counts: Query<(&PageCount, &mut Text, &mut TextColor, &mut Visibility)>,
    (mut icons, mut images): (ResMut<IconImages>, ResMut<Assets<Image>>),
) {
    if !active(&tab) {
        return;
    }
    let reach = reach(&commandee, &in_view);
    let present = follower_counts(&map.0, PLAYER, None);
    let mut totals: HashMap<PageCell, u16> = HashMap::new();
    for (r, look) in ROWS.iter().enumerate() {
        for kind in std::iter::once(None).chain(KINDS.map(Some)) {
            totals.insert(
                PageCell { row: r, kind },
                members(&map.0, PLAYER, look.row, kind, &selection.units, reach).len() as u16,
            );
        }
    }
    for (&cell, interaction, mut image, children, mut help, mut vis) in &mut cells {
        vis.set_if_neq(if shown(&map.0, PLAYER, ROWS[cell.row].row) {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
        let on = enabled(&present, cell);
        help.set_if_neq(HelpText(
            on.then(|| (FIRST_HELP + 6 * cell.row + cell.column(), Vec::new())),
        ));
        let alpha = if on { 1.0 } else { DISABLED_ALPHA };
        if image.color.alpha() != alpha {
            image.color = Color::WHITE.with_alpha(alpha);
        }
        for &child in children {
            if let Ok((icon, mut node)) = icons_q.get_mut(child)
                && let Some((h, _)) = icons
                    .sprite(
                        icon.0 + usize::from(*interaction == Interaction::Pressed),
                        &mut images,
                    )
                    .filter(|(h, _)| node.image != *h)
            {
                node.image = h;
            }
        }
    }
    let colour = if commandee.0 { COMMANDEE } else { COUNT };
    for (count, mut text, mut tint, mut vis) in &mut counts {
        let n = totals.get(&count.0).copied().unwrap_or(0);
        vis.set_if_neq(if n == 0 {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        });
        let s = count_text(n);
        if text.0 != s {
            text.0 = s;
        }
        tint.set_if_neq(TextColor(colour));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use game_core::angle::Angle;
    use game_core::id::Id;
    use game_core::unit::{Action, Unit};
    use game_core::vehicle::Vehicle;

    fn map_with(people: &[(UnitKind, (u16, u16), Action)]) -> GameMap {
        let mut map = GameMap::sandbox_units();
        map.units.clear();
        map.vehicles = Default::default();
        for (n, &(kind, (x, z), action)) in people.iter().enumerate() {
            let mut u = Unit::new(
                Id::from_raw(n as u32 + 1),
                PLAYER,
                kind,
                (x * 512 + 256, z * 512 + 256),
            );
            u.action = action;
            map.units.push(u);
        }
        map
    }

    fn ids(change: Change) -> Vec<u32> {
        match change {
            Change::Add(v) | Change::Remove(v) => v.into_iter().map(|i| i.raw()).collect(),
        }
    }

    #[test]
    fn task_rows_count_by_state_and_the_selected_row_the_selection() {
        let map = map_with(&[
            (UnitKind::Brave, (10, 10), Action::Idle),
            (UnitKind::Brave, (12, 10), Action::Hammering),
            (UnitKind::Spy, (11, 10), Action::Idle),
        ]);
        let idle = members(&map, PLAYER, Row::Task(State::Idle), None, &[], None);
        assert_eq!(idle.iter().map(|m| m.id).collect::<Vec<_>>(), [1, 3]);
        assert_eq!(
            members(
                &map,
                PLAYER,
                Row::Task(State::Idle),
                Some(UnitKind::Spy),
                &[],
                None
            )
            .len(),
            1
        );
        assert_eq!(
            members(&map, PLAYER, Row::Task(State::Working), None, &[], None).len(),
            1
        );
        assert_eq!(
            members(
                &map,
                PLAYER,
                Row::Selected,
                Some(UnitKind::Brave),
                &[Id::from_raw(2), Id::from_raw(3)],
                None
            )
            .len(),
            1
        );
    }

    #[test]
    fn vehicle_rows_count_vehicles_carrying_the_type() {
        let mut map = map_with(&[
            (UnitKind::Brave, (10, 10), Action::Idle),
            (UnitKind::Warrior, (10, 10), Action::Idle),
        ]);
        let mut boat = Vehicle::new(VehicleKind::Boat, PLAYER, (10 * 512, 10 * 512), Angle::ZERO);
        boat.passengers = vec![Id::from_raw(1), Id::from_raw(2)];
        map.add_vehicle(boat);
        map.add_vehicle(Vehicle::new(
            VehicleKind::Boat,
            PLAYER,
            (20 * 512, 10 * 512),
            Angle::ZERO,
        ));
        let boats = |k| members(&map, PLAYER, Row::Vehicles(VehicleKind::Boat), k, &[], None);
        assert_eq!(boats(None).len(), 1, "occupied boats only");
        assert_eq!(
            boats(Some(UnitKind::Warrior))[0].units.len(),
            2,
            "the whole crew"
        );
        assert!(boats(Some(UnitKind::Spy)).is_empty());
        assert!(
            members(
                &map,
                PLAYER,
                Row::Vehicles(VehicleKind::Balloon),
                None,
                &[],
                None
            )
            .is_empty()
        );
    }

    #[test]
    fn a_vehicle_row_shows_while_the_tribe_owns_one_even_empty() {
        let mut map = map_with(&[]);
        let boats = Row::Vehicles(VehicleKind::Boat);
        let boat =
            |owner| Vehicle::new(VehicleKind::Boat, owner, (10 * 512, 10 * 512), Angle::ZERO);
        map.add_vehicle(boat(PLAYER.next()));
        assert!(!shown(&map, PLAYER, boats) && shown(&map, PLAYER, Row::Selected));
        map.add_vehicle(boat(PLAYER));
        assert!(shown(&map, PLAYER, boats));
        assert!(!shown(&map, PLAYER, Row::Vehicles(VehicleKind::Balloon)));
    }

    #[test]
    fn a_vehicle_carrying_only_the_shaman_counts_in_the_row_total() {
        let mut map = map_with(&[(UnitKind::Shaman, (10, 10), Action::Idle)]);
        let mut balloon = Vehicle::new(
            VehicleKind::Balloon,
            PLAYER,
            (10 * 512, 10 * 512),
            Angle::ZERO,
        );
        balloon.passengers = vec![Id::from_raw(1)];
        map.add_vehicle(balloon);
        let balloons = |k| {
            members(
                &map,
                PLAYER,
                Row::Vehicles(VehicleKind::Balloon),
                k,
                &[],
                None,
            )
        };
        assert_eq!(balloons(None).len(), 1);
        assert_eq!(balloons(None)[0].units, [Id::from_raw(1)]);
        assert!(KINDS.iter().all(|&k| balloons(Some(k)).is_empty()));
    }

    #[test]
    fn a_click_adds_the_nearest_not_selected_and_on_the_selected_row_takes_out() {
        let map = map_with(&[
            (UnitKind::Brave, (30, 30), Action::Idle),
            (UnitKind::Brave, (11, 10), Action::Idle),
            (UnitKind::Brave, (12, 10), Action::Idle),
        ]);
        let idle = |sel: &[UnitId]| members(&map, PLAYER, Row::Task(State::Idle), None, sel, None);
        let sel = [Id::from_raw(2)];
        assert_eq!(
            ids(click(
                &map,
                Row::Task(State::Idle),
                idle(&sel),
                &sel,
                Pick::One,
                (10, 10)
            )),
            [3]
        );
        assert_eq!(
            ids(click(
                &map,
                Row::Task(State::Idle),
                idle(&[]),
                &[],
                Pick::All,
                (10, 10)
            )),
            [2, 3, 1]
        );
        let all = [1, 2, 3].map(Id::from_raw);
        let chosen = members(&map, PLAYER, Row::Selected, None, &all, None);
        assert_eq!(
            click(
                &map,
                Row::Selected,
                chosen.clone(),
                &all,
                Pick::Many,
                (10, 10)
            ),
            Change::Remove(vec![Id::from_raw(2)]),
            "Ctrl: one"
        );
        assert_eq!(
            ids(click(
                &map,
                Row::Selected,
                chosen,
                &all,
                Pick::All,
                (10, 10)
            ))
            .len(),
            3
        );
    }

    #[test]
    fn right_clicks_go_round_in_id_order() {
        let m = |id| Member {
            id,
            cell: (0, 0),
            units: Vec::new(),
        };
        let list = [m(5), m(2), m(9)];
        assert_eq!(next_in_turn(&list, None).map(|m| m.id), Some(2));
        assert_eq!(next_in_turn(&list, Some(2)).map(|m| m.id), Some(5));
        assert_eq!(next_in_turn(&list, Some(9)).map(|m| m.id), Some(2), "wraps");
        assert!(next_in_turn(&[], None).is_none());
    }

    #[test]
    fn tooltips_run_six_per_row_total_first() {
        let cell = PageCell {
            row: 3,
            kind: Some(UnitKind::Warrior),
        };
        assert_eq!(FIRST_HELP + 6 * cell.row + cell.column(), 797);
        assert_eq!(
            FIRST_HELP
                + 6 * 5
                + PageCell {
                    row: 5,
                    kind: Some(UnitKind::Spy)
                }
                .column(),
            812
        );
    }
}
