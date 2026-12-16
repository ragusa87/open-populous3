//! The original panel's followers row (rev/ui.md "Side panel": followers row, Commandee toggle;
//! "Followers panel icons"): the "all" cell, then a cell per type with its figure and the tribe's count of that type
//! (every follower but wildmen and the Ghost Army). A type with none is a translucent empty cell. The "all" cell shows
//! the total and the housing bar. A click adds the follower of that type nearest the camera to the selection, Ctrl +
//! click 5, Shift + click all of them; with the Commandee toggle on, counts and picks keep to the player's people
//! in the 3D view (`InView`).

use super::frames::FrameSet;
use super::original_panel::{Commandee, Framed, SMALL_BUTTON, rect, stretched, uy};
use super::panel_tooltip::{HelpArg, HelpText};
use super::stats::{PICK_MANY, Pick};
use crate::camera::CameraRig;
use crate::grounded::{Grounded, render_pos};
use crate::tooltip::IconImages;
use crate::ui_button::Interaction;
use crate::units::PLAYER;
use crate::units::selection::{Selection, selectable};
use crate::world::CurrentMap;
use bevy::prelude::*;
use game_core::headcount::KINDS;
use game_core::map::GameMap;
use game_core::tribes::TribeId;
use game_core::unit::{Unit, UnitId, UnitKind};
use game_core::vehicle::VehicleId;
use pop3_format::WORLD_UNITS_PER_CELL;
use std::collections::BTreeSet;

/// The row's place and a cell's size and step, in 640x480 units; the first cell's x is a guess.
const ROW_Y: f32 = 153.0;
const FIRST_X: f32 = 2.0;
const STEP: f32 = 16.0;
const CELL: (f32, f32) = (15.0, 36.0);
/// The type cells' figures (brave, warrior, firewarrior, preacher, spy in `KINDS` order), +1 pressed.
const FIGURES: [usize; 5] = [666, 668, 670, 672, 674];
/// The counts' colours: the font's white and gold, cyan under the Commandee toggle.
pub const COUNT: Color = Color::srgb(1.0, 0.93, 0.62);
pub const COMMANDEE: Color = Color::srgb(0.45, 0.95, 1.0);
/// A disabled widget (a cell with nobody, a spell to discover): drawn a third over what is under it (rev/ui.md
/// "Side panel: layout, spell tiles, followers row, tooltips", the message dialog's blend).
pub const DISABLED_ALPHA: f32 = 85.0 / 255.0;
/// The housing bar's colours: room left, full (blinking).
const ROOM_LEFT: Color = Color::srgb(0.27, 0.59, 0.24);
const NO_ROOM: Color = Color::srgb(0.78, 0.24, 0.12);

/// The squared distance in cells between `a` and `b` on a torus of `size` cells.
pub fn wrapped_d2(a: (i32, i32), b: (i32, i32), size: i32) -> i64 {
    let d = |a: i32, b: i32| {
        let d = (a - b).rem_euclid(size);
        d.min(size - d) as i64
    };
    d(a.0, b.0).pow(2) + d(a.1, b.1).pow(2)
}

/// The Commandee toggle's reach [ours: the original keeps to 24 cells round the camera focus, far past what our
/// closer camera shows]: the player's people and vehicles standing in the 3D view, this frame.
#[derive(Resource, Default, Clone, Debug, PartialEq)]
pub struct InView {
    pub units: BTreeSet<UnitId>,
    pub vehicles: BTreeSet<VehicleId>,
}

/// The ids of `things` (an id and where it stands, in cells) whose ground `project` puts inside `view` (screen
/// pixels); `project` None: behind the camera or off the drawn world.
pub fn shown<K: Ord>(
    things: impl IntoIterator<Item = (K, Vec2)>,
    project: impl Fn(Vec2) -> Option<Vec2>,
    view: Rect,
) -> BTreeSet<K> {
    things
        .into_iter()
        .filter(|&(_, at)| project(at).is_some_and(|p| view.contains(p)))
        .map(|(k, _)| k)
        .collect()
}

/// Where `(x, z)` (world units) stands, in cells.
fn in_cells(x: impl Into<f32>, z: impl Into<f32>) -> Vec2 {
    Vec2::new(x.into(), z.into()) / WORLD_UNITS_PER_CELL as f32
}

/// Whether `u` is one of `tribe`'s followers the row counts (`KINDS`, alive, not a Ghost Army copy), and within
/// `reach` when the Commandee toggle asks for it.
pub fn counted(u: &Unit, tribe: TribeId, reach: Option<&InView>) -> bool {
    u.owner == tribe
        && u.is_alive()
        && !u.statuses.ghost
        && KINDS.contains(&u.kind)
        && reach.is_none_or(|r| r.units.contains(&u.id))
}

/// The Commandee toggle's reach when it is on, else None (everywhere).
pub fn reach<'a>(commandee: &Commandee, in_view: &'a InView) -> Option<&'a InView> {
    commandee.0.then_some(in_view)
}

/// The row's counts in `KINDS` order.
pub fn follower_counts(map: &GameMap, tribe: TribeId, reach: Option<&InView>) -> [u16; 5] {
    let mut counts = [0u16; 5];
    for u in map.units.iter().filter(|u| counted(u, tribe, reach)) {
        if let Some(k) = KINDS.iter().position(|&k| k == u.kind) {
            counts[k] += 1;
        }
    }
    counts
}

/// The followers a click on `kind`'s cell (None: the "all" cell) adds to `selected`: the selectable ones not selected
/// yet, nearest the camera's cell `camera` first (lowest id on a tie), one, `PICK_MANY` or all; only those within
/// `reach` when given.
pub fn pick_followers(
    map: &GameMap,
    kind: Option<UnitKind>,
    selected: &[UnitId],
    how: Pick,
    camera: (i32, i32),
    reach: Option<&InView>,
) -> Vec<UnitId> {
    let size = map.terrain.size() as i32;
    let mut units: Vec<&Unit> = map
        .units
        .iter()
        .filter(|u| {
            counted(u, PLAYER, reach)
                && kind.is_none_or(|k| u.kind == k)
                && !selected.contains(&u.id)
                && selectable(u).is_some()
        })
        .collect();
    units.sort_by_key(|u| (wrapped_d2(u.cell(), camera, size), u.id));
    let count = match how {
        Pick::All => usize::MAX,
        Pick::Many => PICK_MANY,
        Pick::One => 1,
    };
    units.into_iter().take(count).map(|u| u.id).collect()
}

/// A cell's tooltip (language text): the "all" cell's 761 with the population and room, a type's 762-766.
fn help_of(kind: Option<UnitKind>, population: u16, room: u16) -> (usize, Vec<HelpArg>) {
    match kind.and_then(|k| KINDS.iter().position(|&x| x == k)) {
        Some(i) => (762 + i, Vec::new()),
        None => (
            761,
            vec![
                HelpArg::Number(population.into()),
                HelpArg::Number(room.into()),
            ],
        ),
    }
}

/// A count as the original prints it: two digits under 100, else three.
pub fn count_text(n: u16) -> String {
    if n < 100 {
        format!("{n:02}")
    } else {
        format!("{n:03}")
    }
}

/// A cell of the row: a type, or None for "all".
#[derive(Component, Clone, Copy)]
struct FollowerCell(Option<UnitKind>);
#[derive(Component)]
struct CellFigure(usize);
#[derive(Component)]
struct CellCount(Option<UnitKind>);
#[derive(Component)]
struct HousingFill;

pub struct OriginalFollowersPlugin;

impl Plugin for OriginalFollowersPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<InView>().add_systems(
            Update,
            (
                track_in_view,
                (
                    cell_clicks.in_set(crate::menu::Gameplay),
                    update_row.before(super::original_panel::DrawFrames),
                ),
            )
                .chain(),
        );
    }
}

/// Spawns the row in the panel `p`.
pub fn spawn(p: &mut ChildSpawnerCommands, icons: &mut IconImages, images: &mut Assets<Image>) {
    let framed = Framed::new(
        CELL.0 as usize,
        CELL.1 as usize,
        FrameSet::nine(SMALL_BUTTON[0]),
        FrameSet::nine(SMALL_BUTTON[1]),
        FrameSet::nine(SMALL_BUTTON[2]),
    );
    let kinds = std::iter::once(None).chain(KINDS.map(Some));
    for (n, kind) in kinds.enumerate() {
        let x = FIRST_X + STEP * n as f32;
        p.spawn((
            FollowerCell(kind),
            crate::ui_button::button(),
            HelpText::default(),
            framed,
            stretched(Handle::default()),
            rect(x, ROW_Y, CELL.0, CELL.1),
        ))
        .with_children(|c| {
            match kind {
                Some(k) => {
                    let figure = FIGURES[KINDS.iter().position(|&x| x == k).unwrap_or(0)];
                    c.spawn((
                        CellFigure(figure),
                        super::original_panel::sprite(
                            icons,
                            images,
                            figure,
                            (1.0, 2.0, 13.0, 23.0),
                        ),
                    ));
                }
                None => {
                    c.spawn((
                        rect(10.0, 3.0, 3.0, 22.0),
                        BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.45)),
                        Pickable::IGNORE,
                    ))
                    .with_child((
                        HousingFill,
                        Node {
                            position_type: PositionType::Absolute,
                            left: px(0),
                            right: px(0),
                            bottom: px(0),
                            height: percent(0),
                            ..default()
                        },
                        BackgroundColor(ROOM_LEFT),
                    ));
                }
            }
            c.spawn((
                CellCount(kind),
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

pub fn camera_cell(rig: &CameraRig) -> (i32, i32) {
    (rig.focus.x.floor() as i32, rig.focus.y.floor() as i32)
}

/// `InView` for this frame while the Commandee toggle is on: the player's people's and vehicles' cells projected by
/// the game camera, kept when right of the panel and on screen.
fn track_in_view(
    commandee: Res<Commandee>,
    map: Res<CurrentMap>,
    rig: Res<CameraRig>,
    params: Res<crate::camera::CurveParamsRes>,
    panel: Res<super::panel::PanelWidth>,
    cams: Query<(&Camera, &GlobalTransform), With<crate::camera::GameCamera>>,
    mut in_view: ResMut<InView>,
) {
    let Some((cam, at)) = cams.iter().next().filter(|_| commandee.0) else {
        if *in_view != InView::default() {
            *in_view = InView::default();
        }
        return;
    };
    let Some(size) = cam.logical_viewport_size() else {
        return;
    };
    let map = &map.0;
    let project = |c: Vec2| {
        cam.world_to_viewport(
            at,
            render_pos(
                &map.terrain,
                &Grounded { at: c, half: 0.0 },
                rig.focus,
                &params.0,
            )?,
        )
        .ok()
    };
    let view = Rect::new(panel.0, 0.0, size.x, size.y);
    let people = map
        .units
        .iter()
        .filter(|u| counted(u, PLAYER, None))
        .map(|u| (u.id, in_cells(u.x, u.z)));
    let vehicles = map.vehicles.iter().map(|(id, v)| (id, in_cells(v.x, v.z)));
    let now = InView {
        units: shown(people, project, view),
        vehicles: shown(vehicles, project, view),
    };
    if *in_view != now {
        *in_view = now;
    }
}

fn cell_clicks(
    q: Query<(&Interaction, &FollowerCell), Changed<Interaction>>,
    keys: Res<ButtonInput<KeyCode>>,
    map: Res<CurrentMap>,
    rig: Res<CameraRig>,
    commandee: Res<Commandee>,
    in_view: Res<InView>,
    mut selection: ResMut<Selection>,
) {
    let how = if keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]) {
        Pick::All
    } else if keys.any_pressed([KeyCode::ControlLeft, KeyCode::ControlRight]) {
        Pick::Many
    } else {
        Pick::One
    };
    for (interaction, cell) in &q {
        if *interaction == Interaction::Pressed {
            for id in pick_followers(
                &map.0,
                cell.0,
                &selection.units,
                how,
                camera_cell(&rig),
                reach(&commandee, &in_view),
            ) {
                selection.add(id);
            }
        }
    }
}

#[allow(clippy::type_complexity)]
fn update_row(
    time: Res<Time>,
    map: Res<CurrentMap>,
    commandee: Res<Commandee>,
    in_view: Res<InView>,
    mut cells: Query<
        (
            &FollowerCell,
            &Interaction,
            &mut ImageNode,
            &Children,
            &mut HelpText,
        ),
        Without<CellFigure>,
    >,
    mut figures: Query<(&CellFigure, &mut ImageNode, &mut Visibility), Without<FollowerCell>>,
    mut counts: Query<
        (&CellCount, &mut Text, &mut TextColor, &mut Visibility),
        Without<CellFigure>,
    >,
    mut fill: Query<(&mut Node, &mut BackgroundColor), With<HousingFill>>,
    (mut icons, mut images): (ResMut<IconImages>, ResMut<Assets<Image>>),
) {
    let row = follower_counts(&map.0, PLAYER, reach(&commandee, &in_view));
    let of = |kind: Option<UnitKind>| {
        kind.map_or(row.iter().sum(), |k| {
            KINDS.iter().position(|&x| x == k).map_or(0, |i| row[i])
        })
    };
    let housing = map.0.housing(PLAYER);
    for (cell, interaction, mut image, children, mut help) in &mut cells {
        let n = of(cell.0);
        help.set_if_neq(HelpText(
            (n > 0).then(|| help_of(cell.0, housing.population, housing.room())),
        ));
        let alpha = if n == 0 { DISABLED_ALPHA } else { 1.0 };
        if image.color.alpha() != alpha {
            image.color = Color::WHITE.with_alpha(alpha);
        }
        for &child in children {
            if let Ok((figure, mut node, mut vis)) = figures.get_mut(child) {
                vis.set_if_neq(if n == 0 {
                    Visibility::Hidden
                } else {
                    Visibility::Inherited
                });
                let index = figure.0 + usize::from(*interaction == Interaction::Pressed);
                if let Some((h, _)) = icons
                    .sprite(index, &mut images)
                    .filter(|(h, _)| node.image != *h)
                {
                    node.image = h;
                }
            }
        }
    }
    let colour = if commandee.0 { COMMANDEE } else { COUNT };
    for (count, mut text, mut tint, mut vis) in &mut counts {
        let n = of(count.0);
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
    let view = super::population::strip_view(&housing);
    let lit = !view.full || time.elapsed_secs().fract() < 0.5;
    for (mut node, mut bg) in &mut fill {
        node.height = percent(view.share);
        bg.set_if_neq(BackgroundColor(match (view.full, lit) {
            (false, _) => ROOM_LEFT,
            (true, true) => NO_ROOM,
            (true, false) => NO_ROOM.with_alpha(0.45),
        }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use game_core::id::Id;

    fn map_with(people: &[(UnitKind, (u16, u16))]) -> GameMap {
        let mut map = GameMap::sandbox_units();
        map.units.clear();
        for (n, &(kind, (x, z))) in people.iter().enumerate() {
            map.units.push(Unit::new(
                Id::from_raw(n as u32 + 1),
                PLAYER,
                kind,
                (x * 512 + 256, z * 512 + 256),
            ));
        }
        map
    }

    fn reach_of(units: &[u32]) -> InView {
        InView {
            units: units.iter().map(|&n| Id::from_raw(n)).collect(),
            ..default()
        }
    }

    #[test]
    fn counts_go_by_type_and_the_commandee_keeps_to_its_reach() {
        let map = map_with(&[
            (UnitKind::Brave, (10, 10)),
            (UnitKind::Brave, (100, 100)),
            (UnitKind::Spy, (12, 10)),
            (UnitKind::Shaman, (10, 10)),
        ]);
        assert_eq!(follower_counts(&map, PLAYER, None), [2, 0, 0, 0, 1]);
        assert_eq!(
            follower_counts(&map, PLAYER, Some(&reach_of(&[1, 3, 4]))),
            [1, 0, 0, 0, 1]
        );
        assert_eq!(
            follower_counts(&map, PLAYER, Some(&reach_of(&[2]))),
            [1, 0, 0, 0, 0]
        );
    }

    #[test]
    fn in_view_keeps_what_is_projected_inside_the_view() {
        let project = |at: Vec2| (at.x >= 0.0).then_some(at * 10.0);
        let things = [
            (1, Vec2::new(5.0, 5.0)),
            (2, Vec2::new(30.0, 5.0)),
            (3, Vec2::new(-1.0, 5.0)),
            (4, Vec2::new(25.5, 5.0)),
            (5, Vec2::new(3.9, 5.0)),
        ];
        let ids = shown(things, project, Rect::new(40.0, 0.0, 260.0, 100.0));
        assert_eq!(
            ids,
            [1, 4].into(),
            "left of the panel's edge, past the right and unprojected: out"
        );
        let view = reach_of(&[1]);
        assert_eq!(reach(&Commandee(false), &view), None);
        assert_eq!(reach(&Commandee(true), &view), Some(&view));
    }

    #[test]
    fn a_click_adds_the_nearest_ctrl_five_shift_all_never_the_shaman() {
        let map = map_with(&[
            (UnitKind::Brave, (30, 30)),
            (UnitKind::Brave, (11, 10)),
            (UnitKind::Warrior, (10, 10)),
            (UnitKind::Shaman, (10, 10)),
        ]);
        assert_eq!(
            pick_followers(&map, Some(UnitKind::Brave), &[], Pick::One, (10, 10), None),
            [Id::from_raw(2)]
        );
        assert_eq!(
            pick_followers(
                &map,
                Some(UnitKind::Brave),
                &[Id::from_raw(2)],
                Pick::One,
                (10, 10),
                None
            ),
            [Id::from_raw(1)]
        );
        assert_eq!(
            pick_followers(&map, None, &[], Pick::All, (10, 10), None),
            [3, 2, 1].map(Id::from_raw)
        );
        let shown = reach_of(&[2, 3]);
        assert_eq!(
            pick_followers(&map, None, &[], Pick::All, (10, 10), Some(&shown)),
            [3, 2].map(Id::from_raw),
            "the brave out of view"
        );
    }

    #[test]
    fn counts_print_two_digits_or_three() {
        assert_eq!(
            (
                count_text(0),
                count_text(7),
                count_text(99),
                count_text(120)
            ),
            ("00".into(), "07".into(), "99".into(), "120".into())
        );
    }
}
