//! What the player keeps under a key (shortcuts.md "Groups and panels", "Camera"): groups of people under 1-6, camera
//! points under Z, X, C and V (not in dev mode, which uses those keys), the selection before this one, the number each
//! grouped person carries while `,` is held (rev/ui.md "Alerts, group numbers and tower coverage"); and Space's last
//! meaning, the tower alert. Client state only: the simulation knows none of it, and a new map forgets it.

use crate::audio::{PlaySound, SoundCue};
use crate::camera::CameraRig;
use crate::keymap::{Shortcuts, SpaceAction, space_action};
use crate::units::selection::{Selection, selectable};
use crate::units::{GameSchedule, PLAYER, UnitView};
use crate::world::CurrentMap;
use bevy::prelude::*;
use game_core::command::Command;
use game_core::map::GameMap;
use game_core::time::Tick;
use game_core::unit::UnitId;

pub const GROUPS: usize = 6;
const GROUP_KEYS: [KeyCode; GROUPS] = [
    KeyCode::Digit1,
    KeyCode::Digit2,
    KeyCode::Digit3,
    KeyCode::Digit4,
    KeyCode::Digit5,
    KeyCode::Digit6,
];
const POINT_KEYS: [KeyCode; 4] = [KeyCode::KeyZ, KeyCode::KeyX, KeyCode::KeyC, KeyCode::KeyV];
const TAB_KEYS: [(KeyCode, &str); 3] = [
    (KeyCode::Insert, "Build"),
    (KeyCode::Home, "Spells"),
    (KeyCode::PageUp, "Stats"),
];
/// Shows the numbers while held (the key's place, whatever the layout prints on it).
const NUMBERS_KEY: KeyCode = KeyCode::Comma;
/// Picking a group shows its people's numbers this many frames.
const PICKED_FRAMES: u8 = 6;
/// The fight alarm's turns in every 32 (rev/ui.md "Tower alert"): the first alone when the enemy's cell is not seen.
const ALARM_PERIOD: u32 = 32;
const ALARM_TURNS: [u32; 4] = [0, 20, 24, 28];

/// The stored groups; a person is in one at most [guess: it carries one number].
#[derive(Resource, Default, Debug, Clone, PartialEq)]
pub struct Groups([Vec<UnitId>; GROUPS]);

impl Groups {
    /// Puts `units` in group `n` in place of who was there, out of any other.
    pub fn store(&mut self, n: usize, units: &[UnitId]) {
        for g in &mut self.0 {
            g.retain(|id| !units.contains(id));
        }
        self.0[n] = units.to_vec();
    }

    pub fn number_of(&self, unit: UnitId) -> Option<usize> {
        self.0.iter().position(|g| g.contains(&unit)).map(|n| n + 1)
    }

    /// Group `n`'s people still there and selectable.
    pub fn members(&self, map: &GameMap, n: usize) -> Vec<UnitId> {
        self.0[n]
            .iter()
            .copied()
            .filter(|&id| map.unit(id).and_then(selectable).is_some())
            .collect()
    }
}

/// A view kept under a key: the focus and the way it looks.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Point {
    focus: Vec2,
    yaw: f32,
}

#[derive(Resource, Default)]
struct Points([Option<Point>; POINT_KEYS.len()]);

/// The last two selections with someone in them, the present one last.
#[derive(Resource, Default)]
struct History {
    before: Vec<UnitId>,
    now: Vec<UnitId>,
}

impl History {
    fn note(&mut self, selected: &[UnitId]) {
        if !selected.is_empty() && self.now != selected {
            self.before = std::mem::replace(&mut self.now, selected.to_vec());
        }
    }

    /// The selection to go back to: the last one after a deselection, else the one before it.
    fn back(&self, selected: &[UnitId]) -> &[UnitId] {
        if selected.is_empty() {
            &self.now
        } else {
            &self.before
        }
    }
}

/// The numbers shown for the group just picked, and for how many more frames.
#[derive(Resource, Default)]
struct Picked(Option<(usize, u8)>);

/// The turn the player answered the tower alert (Space): only a later sighting is news.
#[derive(Resource, Default)]
pub struct Answered(Option<Tick>);

impl Answered {
    /// The cell of the tower alert waiting for the player.
    pub fn pending(&self, map: &GameMap) -> Option<(i32, i32)> {
        map.tower_alert()
            .filter(|a| self.0.is_none_or(|t| a.at.since(t) > 0))
            .map(|a| a.cell)
    }
}

/// Whether the alarm sounds on `turn`, the enemy's cell being `seen` or not.
pub fn alarm_sounds(turn: u32, seen: bool) -> bool {
    let t = turn % ALARM_PERIOD;
    if seen {
        ALARM_TURNS.contains(&t)
    } else {
        t == 0
    }
}

pub struct StoredPlugin;

impl Plugin for StoredPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Groups>()
            .init_resource::<Points>()
            .init_resource::<History>()
            .init_resource::<Picked>()
            .init_resource::<Answered>()
            .init_resource::<Followed>()
            .add_systems(
                Update,
                (
                    forget_the_old_map,
                    (
                        group_keys, point_keys, alert_key, arms_key, panel_keys, follow_key,
                    ),
                    (show_numbers, alarm),
                )
                    .chain()
                    .in_set(crate::menu::Gameplay),
            );
    }
}

/// A turn earlier than the last seen is another game: nothing kept is about it.
fn forget_the_old_map(
    map: Res<CurrentMap>,
    mut last: Local<Tick>,
    mut groups: ResMut<Groups>,
    mut points: ResMut<Points>,
    mut history: ResMut<History>,
    mut answered: ResMut<Answered>,
    mut followed: ResMut<Followed>,
) {
    if map.0.now.since(*last) < 0 {
        *followed = default();
        *groups = default();
        *points = default();
        *history = default();
        *answered = default();
    }
    *last = map.0.now;
}

/// Shift + 1-6 stores the selection, 1-6 selects it back, Alt + 1-6 goes and sees it; Shift + Backspace the selection
/// before this one.
fn group_keys(
    keys: Res<ButtonInput<KeyCode>>,
    shortcuts: Shortcuts,
    map: Res<CurrentMap>,
    mut rig: ResMut<CameraRig>,
    mut selection: ResMut<Selection>,
    mut groups: ResMut<Groups>,
    mut picked: ResMut<Picked>,
    mut history: ResMut<History>,
) {
    history.note(&selection.units);
    let mods = shortcuts.mods();
    if mods.shift && keys.just_pressed(KeyCode::Backspace) {
        let back: Vec<UnitId> = history
            .back(&selection.units)
            .iter()
            .copied()
            .filter(|&id| map.0.unit(id).and_then(selectable).is_some())
            .collect();
        if !back.is_empty() {
            selection.units = back;
        }
    }
    let Some(n) = GROUP_KEYS.iter().position(|&k| keys.just_pressed(k)) else {
        return;
    };
    if mods.shift {
        if !selection.units.is_empty() {
            groups.store(n, &selection.units);
            picked.0 = Some((n, PICKED_FRAMES));
        }
        return;
    }
    let members = groups.members(&map.0, n);
    let Some(first) = members.first().and_then(|&id| map.0.unit(id)) else {
        return;
    };
    if mods.alt {
        rig.fly_to(crate::audio_world::cells(first.x, first.z));
    } else {
        selection.units = members;
        picked.0 = Some((n, PICKED_FRAMES));
    }
}

/// Shift + Z, X, C or V keeps the view, the key alone goes back to it.
fn point_keys(
    keys: Res<ButtonInput<KeyCode>>,
    shortcuts: Shortcuts,
    mut rig: ResMut<CameraRig>,
    mut points: ResMut<Points>,
    mut sounds: MessageWriter<PlaySound>,
) {
    let mods = shortcuts.mods();
    if shortcuts.dev() || mods.ctrl {
        return;
    }
    let Some(k) = POINT_KEYS.iter().position(|&k| keys.just_pressed(k)) else {
        return;
    };
    if mods.shift {
        points.0[k] = Some(Point {
            focus: rig.focus,
            yaw: rig.yaw,
        });
        sounds.write(PlaySound::flat(SoundCue::BookmarkSet));
    } else if let Some(p) = points.0[k] {
        rig.yaw = p.yaw;
        rig.fly_to(p.focus);
        sounds.write(PlaySound::flat(SoundCue::CameraJump));
    }
}

/// Who the camera follows (`\\`, rev/ui.md "Follow (`\\`)"): the unit commanded or picked last, the camera on it
/// from `\\` until it stands still `STILL_FRAMES`, is gone, another is commanded or picked, or the view is moved.
#[derive(Resource, Default, Debug)]
struct Followed {
    target: Option<UnitId>,
    on: bool,
    /// Where it put the camera last frame: the camera anywhere else was moved by the player.
    focus: Vec2,
    last: Option<Vec2>,
    still: u8,
}

/// The followed unit standing still more than this many drawn frames ends the follow.
const STILL_FRAMES: u8 = 8;

impl Followed {
    /// `unit` commanded or picked: a different one switches following off.
    fn pick(&mut self, unit: UnitId) {
        if self.target != Some(unit) {
            (self.target, self.on) = (Some(unit), false);
        }
    }

    /// `\\`: following on again (not a toggle), from the camera at `focus`.
    fn start(&mut self, focus: Vec2) {
        (self.on, self.focus, self.last, self.still) = (self.target.is_some(), focus, None, 0);
    }

    /// One drawn frame: the camera point to show the target at `at` (None: it is gone), the camera now at `focus`,
    /// `counts` false while it may stand (paused, housed). None when following is or goes off.
    fn frame(&mut self, at: Option<Vec2>, focus: Vec2, counts: bool) -> Option<Vec2> {
        if !self.on {
            return None;
        }
        let Some(at) = at.filter(|_| focus == self.focus) else {
            self.on = false;
            return None;
        };
        self.still = if counts && self.last == Some(at) {
            self.still + 1
        } else {
            0
        };
        if self.still > STILL_FRAMES {
            self.on = false;
            return None;
        }
        (self.last, self.focus) = (Some(at), at);
        Some(at)
    }
}

/// The player's Angel of Death nearest `focus` (cells), for Shift + `\\`.
fn nearest_angel(map: &GameMap, focus: Vec2) -> Option<UnitId> {
    map.units
        .iter()
        .filter(|u| {
            u.owner == PLAYER && u.kind == game_core::unit::UnitKind::AngelOfDeath && u.is_alive()
        })
        .min_by_key(|u| {
            let d = Vec2::new(u.x as f32, u.z as f32) / 512.0 - focus;
            (d.length_squared() * 16.0) as u32
        })
        .map(|u| u.id)
}

fn follow_key(
    shortcuts: Shortcuts,
    map: Res<CurrentMap>,
    clock: Res<crate::units::SimClock>,
    speed: Res<crate::game_speed::GameSpeed>,
    selection: Res<Selection>,
    mut orders: MessageReader<crate::audio_cues::Ordered>,
    mut rig: ResMut<CameraRig>,
    mut followed: ResMut<Followed>,
) {
    if (orders.read().count() > 0 || selection.is_changed())
        && let Some(&u) = selection.units.first()
    {
        followed.pick(u);
    }
    if shortcuts.just_pressed(crate::keymap::Shortcut::FollowAngel)
        && let Some(angel) = nearest_angel(&map.0, rig.focus)
    {
        followed.pick(angel);
        followed.start(rig.focus);
    } else if shortcuts.just_pressed(crate::keymap::Shortcut::Follow) {
        followed.start(rig.focus);
    }
    let unit = followed
        .target
        .and_then(|id| map.0.unit(id))
        .filter(|u| u.is_alive() && u.owner.tribe().is_some());
    let at = unit.map(|u| {
        clock
            .cell_pos(u)
            .rem_euclid(Vec2::splat(pop3_format::MAP_SIZE as f32))
    });
    let counts = !speed.paused && unit.is_some_and(|u| u.inside.is_none());
    if let Some(at) = followed.frame(at, rig.focus, counts) {
        rig.focus = at;
    }
}

#[cfg(test)]
mod follow_tests {
    use super::*;

    #[test]
    fn it_follows_until_the_unit_stands_still_nine_frames() {
        let mut f = Followed::default();
        f.pick(game_core::id::Id::from_raw(4));
        f.start(Vec2::ZERO);
        let mut at = Vec2::new(1.0, 1.0);
        let mut focus = Vec2::ZERO;
        for _ in 0..20 {
            at.x += 0.1;
            focus = f.frame(Some(at), focus, true).expect("moving");
        }
        let stood = (0..20)
            .take_while(|_| f.frame(Some(at), focus, true).is_some())
            .count();
        assert_eq!(stood, STILL_FRAMES as usize);
        assert!(!f.on);
    }

    #[test]
    fn pressing_again_restarts_and_moving_the_view_or_picking_another_ends_it() {
        let mut f = Followed::default();
        f.pick(game_core::id::Id::from_raw(4));
        f.start(Vec2::ZERO);
        let at = Vec2::new(3.0, 3.0);
        assert_eq!(f.frame(Some(at), Vec2::ZERO, true), Some(at));
        f.start(at);
        assert!(f.on, "not a toggle");
        assert_eq!(
            f.frame(Some(at), Vec2::new(9.0, 9.0), true),
            None,
            "the view moved"
        );
        f.start(Vec2::ZERO);
        f.pick(game_core::id::Id::from_raw(5));
        assert!(!f.on, "another one picked");
        f.start(Vec2::ZERO);
        assert_eq!(f.frame(None, Vec2::ZERO, true), None, "gone");
        f.start(at);
        for _ in 0..30 {
            assert!(
                f.frame(Some(at), at, false).is_some(),
                "paused or housed: no count"
            );
        }
    }
}

/// Space, when nothing before it applies: the camera to the enemy a tower saw.
fn alert_key(
    keys: Res<ButtonInput<KeyCode>>,
    map: Res<CurrentMap>,
    blueprint: Res<crate::blueprint::Blueprint>,
    mut rig: ResMut<CameraRig>,
    mut answered: ResMut<Answered>,
) {
    let other = space_action(blueprint.is_active(), crate::flyby::space_skips(&map.0))
        == SpaceAction::Other;
    if keys.just_pressed(KeyCode::Space)
        && other
        && map.0.outcome.is_none()
        && let Some((x, z)) = answered.pending(&map.0)
    {
        rig.fly_to(Vec2::new(x as f32 + 0.5, z as f32 + 0.5));
        answered.0 = Some(map.0.now);
    }
}

/// The panel's keys, dev mode off: Insert the buildings, Home the spells, PgUp the followers, `L` the Commandee
/// toggle.
fn panel_keys(
    keys: Res<ButtonInput<KeyCode>>,
    shortcuts: Shortcuts,
    mut tab: ResMut<crate::hud::ActiveTab>,
    commandee: Option<ResMut<crate::hud::original_panel::Commandee>>,
) {
    if shortcuts.dev() {
        return;
    }
    let to = TAB_KEYS
        .iter()
        .find(|(k, _)| keys.just_pressed(*k))
        .and_then(|(_, name)| crate::hud::TABS.iter().position(|t| t == name));
    if let Some(to) = to {
        tab.set_if_neq(crate::hud::ActiveTab(to));
    }
    if keys.just_pressed(KeyCode::KeyL)
        && let Some(mut on) = commandee
    {
        on.0 = !on.0;
    }
}

fn arms_key(shortcuts: Shortcuts, mut schedule: ResMut<GameSchedule>) {
    if shortcuts.just_pressed(crate::keymap::Shortcut::CallToArms) {
        schedule.issue(Command::CallToArms { player: PLAYER });
    }
}

/// The alarm while a tower's alert waits, once a turn at most.
fn alarm(
    map: Res<CurrentMap>,
    answered: Res<Answered>,
    mut last: Local<Tick>,
    mut sounds: MessageWriter<PlaySound>,
) {
    let now = map.0.now;
    if std::mem::replace(&mut *last, now) == now {
        return;
    }
    let Some(cell) = answered.pending(&map.0) else {
        return;
    };
    let seen = !map.0.fog.as_ref().is_some_and(|f| f.hides(PLAYER, cell));
    if alarm_sounds(now.to_wire(), seen) {
        sounds.write(PlaySound::flat(SoundCue::FightAlarm));
    }
}

#[derive(Component)]
struct GroupNumber;

/// Each grouped person's number over their head, while the key is held or their group was just picked.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn show_numbers(
    mut commands: Commands,
    keys: Res<ButtonInput<KeyCode>>,
    groups: Res<Groups>,
    mut picked: ResMut<Picked>,
    map: Res<CurrentMap>,
    camera: Single<(&Camera, &GlobalTransform), With<crate::camera::GameCamera>>,
    overlay: Single<Entity, With<crate::camera::OverlayCamera>>,
    views: Query<(&UnitView, &GlobalTransform, &Visibility)>,
    mut labels: Query<
        (&mut Text, &mut Node, &mut Visibility),
        (With<GroupNumber>, Without<UnitView>),
    >,
) {
    let held = keys.pressed(NUMBERS_KEY);
    let only = picked.0.map(|(n, _)| n);
    if let Some((_, left)) = &mut picked.0 {
        *left -= 1;
        if *left == 0 {
            picked.0 = None;
        }
    }
    let mut shown = Vec::new();
    if held || only.is_some() {
        for u in crate::units::selection::on_screen(&map.0, &views, *camera) {
            if let Some(n) = groups.number_of(u.unit())
                && (held || only == Some(n - 1))
            {
                shown.push((n, u.head()));
            }
        }
    }
    let mut rest = shown.iter();
    for (mut text, mut node, mut vis) in &mut labels {
        let Some(&(n, at)) = rest.next() else {
            vis.set_if_neq(Visibility::Hidden);
            continue;
        };
        text.0 = n.to_string();
        (node.left, node.top) = (px(at.x - 4.0), px(at.y - 18.0));
        vis.set_if_neq(Visibility::Inherited);
    }
    for &(n, at) in rest {
        commands.spawn((
            GroupNumber,
            Text::new(n.to_string()),
            TextFont {
                font_size: FontSize::Px(14.0),
                ..default()
            },
            TextColor(Color::WHITE),
            TextShadow::default(),
            Node {
                position_type: PositionType::Absolute,
                left: px(at.x - 4.0),
                top: px(at.y - 18.0),
                ..default()
            },
            UiTargetCamera(*overlay),
            Pickable::IGNORE,
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use game_core::id::Id;

    fn ids(raw: &[u32]) -> Vec<UnitId> {
        raw.iter().map(|&i| Id::from_raw(i)).collect()
    }

    #[test]
    fn a_person_is_in_one_group_and_storing_replaces_the_old_one() {
        let mut g = Groups::default();
        g.store(0, &ids(&[1, 2]));
        g.store(3, &ids(&[2, 3]));
        let number = |g: &Groups, i| g.number_of(Id::from_raw(i));
        assert_eq!(
            [1, 2, 3, 4].map(|i| number(&g, i)),
            [Some(1), Some(4), Some(4), None]
        );
        g.store(0, &ids(&[4]));
        assert_eq!((number(&g, 1), number(&g, 4)), (None, Some(1)));
    }

    #[test]
    fn each_tab_key_opens_a_tab_the_panel_has() {
        assert!(
            TAB_KEYS
                .iter()
                .all(|(_, name)| crate::hud::TABS.contains(name))
        );
    }

    #[test]
    fn a_group_gives_back_only_those_still_there() {
        let map = GameMap::sandbox_units();
        let mine: Vec<UnitId> = map
            .units
            .iter()
            .filter(|u| u.owner == PLAYER)
            .map(|u| u.id)
            .take(2)
            .collect();
        let mut g = Groups::default();
        g.store(1, &[mine[0], Id::from_raw(9_999), mine[1]]);
        assert_eq!(g.members(&map, 1), mine);
        assert!(g.members(&map, 0).is_empty());
    }

    #[test]
    fn going_back_gives_the_selection_before_or_the_one_just_dropped() {
        let mut h = History::default();
        for s in [&[1][..], &[1], &[2, 3], &[]] {
            h.note(&ids(s));
        }
        assert_eq!(h.back(&[]), ids(&[2, 3]));
        assert_eq!(h.back(&ids(&[2, 3])), ids(&[1]));
    }

    #[test]
    fn the_alarm_pulses_when_the_place_is_seen_and_sounds_once_when_not() {
        let turns = |seen| {
            (0..64)
                .filter(|&t| alarm_sounds(t, seen))
                .collect::<Vec<_>>()
        };
        assert_eq!(turns(true), [0, 20, 24, 28, 32, 52, 56, 60]);
        assert_eq!(turns(false), [0, 32]);
    }
}
