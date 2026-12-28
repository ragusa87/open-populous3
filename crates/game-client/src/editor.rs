//! World editor (dev mode only): Tab toggles edit mode. Brushes follow the mouse
//! (`grounded::pick_ground`), falling back to the camera focus when the cursor is off the terrain
//! or over the panel so a keyboard-only brush still works: R raise, F lower (Shift: level up or down
//! first), T flatten, Y smooth, M mark, B land bridge from the last mark, as wide as the brush. `[`/`]`
//! shrink/grow the brush radius (shown as a ring on the ground and on the info line); O toggles
//! planting a tree under the mouse (left click plants one, right click or Esc cancels); Ctrl+S saves the
//! level (`editor_save`). See docs/specs/ui-and-editor.md "World editor".

use crate::blueprint::{MarkMesh, ground_under_mouse, mark_material, put_mark};
use crate::boot::LoadTarget;
use crate::camera::{CameraRig, CurveParamsRes, GameCamera};
use crate::grounded::ground_point;
use crate::ui_button::Interaction;
use crate::units::{GameSchedule, PLAYER, world_units};
use crate::world::{CurrentMap, LevelList, TerrainDirty};
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use game_core::command::Command;
use game_core::terrain::Heightmap;
use std::f32::consts::TAU;

/// Default brush radius (cells), matching today's `Raise`/`Erode`/`Flatten` values (3/4/4).
const DEFAULT_RADIUS: i32 = 4;
const MIN_RADIUS: i32 = 1;
const MAX_RADIUS: i32 = 12;
/// `Heightmap::raise`'s amount for the raise/lower brushes, as `Spell::cast` used to hardcode them.
const RAISE_AMOUNT: i32 = 64;
const ERODE_AMOUNT: i32 = -120;
/// How far a smoothed height point moves at most, a press.
const SMOOTH_STEP: i32 = 32;
/// The least height of the editor's land bridge, the spell's.
const BRIDGE_HEIGHT: u16 = 32;
/// Height above the ground (render units) the ring is drawn at, and its colour (pale cyan).
const RING_LIFT: f32 = 0.02;
const RING_COLOUR: [f32; 4] = [0.55, 0.92, 1.0, 0.6];
const RING_SEGMENTS: usize = 48;
/// Half width of the ring line, cells.
const RING_HALF: f32 = 0.06;

#[derive(Resource)]
pub struct EditorState {
    pub active: bool,
    pub mark: Option<(i32, i32)>,
    pub brush_radius: i32,
    pub placing_tree: bool,
    /// What the last save did, for the info line.
    pub saved: Option<String>,
}

impl Default for EditorState {
    fn default() -> Self {
        EditorState {
            active: false,
            mark: None,
            brush_radius: DEFAULT_RADIUS,
            placing_tree: false,
            saved: None,
        }
    }
}

/// Dev only (`EDITOR_BRUSH=x,z:radius` screenshots): the map position used instead of the mouse.
#[derive(Resource, Default)]
pub struct PinnedAt(pub Option<Vec2>);

/// A brush radius clamped to a sane range (cells), pure so it can be tested.
pub fn clamp_radius(r: i32) -> i32 {
    r.clamp(MIN_RADIUS, MAX_RADIUS)
}

#[derive(Component)]
struct BrushRing;

pub struct EditorPlugin;

impl Plugin for EditorPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<EditorState>()
            .init_resource::<PinnedAt>()
            .add_systems(Startup, spawn_ring)
            .add_systems(Update, editor_input.in_set(crate::menu::Gameplay))
            .add_systems(PostUpdate, draw_brush_ring);
    }
}

/// The mark's mesh, made the first time it is drawn (Bevy 0.19 logs "Use-after-free" for one without vertices).
fn spawn_ring(mut commands: Commands, mut mats: ResMut<Assets<StandardMaterial>>) {
    commands.spawn((
        BrushRing,
        MeshMaterial3d(mats.add(mark_material())),
        NotShadowCaster,
        Transform::default(),
        Visibility::Hidden,
    ));
}

#[allow(clippy::too_many_arguments)]
fn editor_input(
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    windows: Query<&Window>,
    ui: Query<&Interaction>,
    cams: Query<(&Camera, &GlobalTransform), With<GameCamera>>,
    shortcuts: crate::keymap::Shortcuts,
    rig: Res<CameraRig>,
    (params, panel): (Res<CurveParamsRes>, Res<crate::hud::PanelArea>),
    mut state: ResMut<EditorState>,
    mut map: ResMut<CurrentMap>,
    mut dirty: ResMut<TerrainDirty>,
    mut schedule: ResMut<GameSchedule>,
    (levels, target): (Res<LevelList>, Option<Res<LoadTarget>>),
) {
    if !shortcuts.dev() && state.active {
        state.active = false;
        state.placing_tree = false;
    }
    if shortcuts.just_pressed(crate::keymap::Shortcut::Editor) {
        state.active = !state.active;
        state.placing_tree &= state.active;
    }
    if !state.active {
        return;
    }
    let picked = ground_under_mouse(&windows, &ui, &cams, &map, &rig, &params, &panel);
    let at_f = picked.unwrap_or(rig.focus);
    let at = (at_f.x.round() as i32, at_f.y.round() as i32);

    if keys.just_pressed(KeyCode::BracketLeft) {
        state.brush_radius = clamp_radius(state.brush_radius - 1);
    }
    if keys.just_pressed(KeyCode::BracketRight) {
        state.brush_radius = clamp_radius(state.brush_radius + 1);
    }
    if keys.just_pressed(KeyCode::KeyO) {
        state.placing_tree = !state.placing_tree;
    }
    if state.placing_tree {
        if mouse.just_pressed(MouseButton::Left)
            && let Some(p) = picked
        {
            schedule.issue(Command::PlaceTree {
                player: PLAYER,
                at: world_units(p),
            });
        }
        if mouse.just_pressed(MouseButton::Right) || keys.just_pressed(KeyCode::Escape) {
            state.placing_tree = false;
        }
        return;
    }

    if keys.any_pressed([KeyCode::ControlLeft, KeyCode::ControlRight]) {
        if keys.just_pressed(KeyCode::KeyS) {
            let start = match target.as_deref() {
                Some(LoadTarget::Game { start, .. }) => Some(*start),
                _ => None,
            };
            let said = crate::editor_save::save(&levels, start, &map.0);
            info!("editor: {said}");
            state.saved = Some(said);
        }
        return;
    }
    if keys.just_pressed(KeyCode::KeyM) {
        state.mark = Some(at);
    }
    let level = keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
    for key in keys.get_just_pressed() {
        if let Some(brush) = brush_for_key(*key, level, state.mark) {
            brush.apply(&mut map.0.terrain, at, state.brush_radius);
            dirty.0 = true;
            state.saved = None;
        }
    }
}

/// What a key does to the ground under the brush.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Brush {
    /// A hill or a hollow by so much at its middle.
    Raise(i32),
    /// `Heightmap::level_step`.
    Level(i32),
    Flatten,
    Smooth,
    /// A land bridge from this mark.
    Bridge((i32, i32)),
}

pub fn brush_for_key(key: KeyCode, level: bool, mark: Option<(i32, i32)>) -> Option<Brush> {
    let raise = if level { Brush::Level } else { Brush::Raise };
    match key {
        KeyCode::KeyR => Some(raise(RAISE_AMOUNT)),
        KeyCode::KeyF => Some(raise(ERODE_AMOUNT)),
        KeyCode::KeyT => Some(Brush::Flatten),
        KeyCode::KeyY => Some(Brush::Smooth),
        KeyCode::KeyB => mark.map(Brush::Bridge),
        _ => None,
    }
}

impl Brush {
    pub fn apply(self, terrain: &mut Heightmap, at: (i32, i32), radius: i32) {
        match self {
            Brush::Raise(amount) => terrain.raise(at, radius, amount),
            Brush::Level(step) => terrain.level_step(at, radius, step),
            Brush::Flatten => terrain.flatten(at, radius),
            Brush::Smooth => terrain.smooth(at, radius, SMOOTH_STEP),
            Brush::Bridge(from) => terrain.wide_bridge(from, at, BRIDGE_HEIGHT, radius),
        };
    }
}

/// A thin ring on the ground at `radius` (cells) around `centre`: the brush's footprint before it applies.
fn ring_mesh(centre: Vec2, radius: f32, on_ground: impl Fn(Vec2) -> [f32; 3]) -> MarkMesh {
    let mut m = MarkMesh::default();
    for k in 0..=RING_SEGMENTS {
        let dir = Vec2::from_angle(k as f32 / RING_SEGMENTS as f32 * TAU);
        m.positions
            .push(on_ground(centre + dir * (radius - RING_HALF)));
        m.positions
            .push(on_ground(centre + dir * (radius + RING_HALF)));
        m.colours.push(RING_COLOUR);
        m.colours.push(RING_COLOUR);
    }
    for k in 0..RING_SEGMENTS as u32 {
        let (a, b) = (k * 2, k * 2 + 1);
        m.indices.extend([a, b, a + 2, a + 2, b, b + 2]);
    }
    m
}

/// Rebuilds the brush ring under the mouse every frame, while active and not placing an object.
#[allow(clippy::too_many_arguments)]
fn draw_brush_ring(
    state: Res<EditorState>,
    windows: Query<&Window>,
    ui: Query<&Interaction>,
    cams: Query<(&Camera, &GlobalTransform), With<GameCamera>>,
    rig: Res<CameraRig>,
    (params, panel): (Res<CurveParamsRes>, Res<crate::hud::PanelArea>),
    map: Res<CurrentMap>,
    pinned: Res<PinnedAt>,
    mut ring: Query<(Entity, Option<&Mesh3d>, &mut Visibility), With<BrushRing>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut commands: Commands,
) {
    let Ok((entity, mesh, mut vis)) = ring.single_mut() else {
        return;
    };
    let shown = state.active && !state.placing_tree;
    let centre = shown
        .then(|| {
            pinned
                .0
                .or_else(|| ground_under_mouse(&windows, &ui, &cams, &map, &rig, &params, &panel))
        })
        .flatten();
    let Some(centre) = centre else {
        *vis = Visibility::Hidden;
        return;
    };
    let terrain = &map.0.terrain;
    let on_ground = |at: Vec2| {
        <[f32; 3]>::from(ground_point(terrain, rig.focus, &params.0, at) + Vec3::Y * RING_LIFT)
    };
    let mark = ring_mesh(centre, state.brush_radius as f32, on_ground);
    put_mark(&mut commands, entity, mesh, &mut meshes, mark);
    *vis = Visibility::Inherited;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_pick_brushes_and_a_bridge_needs_a_mark() {
        let brush = |key, level| brush_for_key(key, level, None);
        assert_eq!(brush(KeyCode::KeyB, false), None);
        assert_eq!(
            brush_for_key(KeyCode::KeyB, false, Some((1, 2))),
            Some(Brush::Bridge((1, 2)))
        );
        assert_eq!(
            brush(KeyCode::KeyR, false),
            Some(Brush::Raise(RAISE_AMOUNT))
        );
        assert_eq!(brush(KeyCode::KeyF, true), Some(Brush::Level(ERODE_AMOUNT)));
        assert_eq!(brush(KeyCode::KeyY, false), Some(Brush::Smooth));
    }

    #[test]
    fn the_bridge_is_as_wide_as_the_brush() {
        let mut ground = Heightmap::new(128);
        Brush::Bridge((10, 20)).apply(&mut ground, (20, 20), 4);
        let raised = (0..128).filter(|&z| ground.get(15, z) >= BRIDGE_HEIGHT);
        assert_eq!(raised.count(), 8);
    }

    #[test]
    fn radius_is_clamped_to_a_sane_range() {
        assert_eq!(clamp_radius(0), MIN_RADIUS);
        assert_eq!(clamp_radius(4), 4);
        assert_eq!(clamp_radius(100), MAX_RADIUS);
    }

    #[test]
    fn a_ring_has_a_vertex_pair_per_segment_and_closes() {
        let flat = |at: Vec2| [at.x, 0.0, at.y];
        let m = ring_mesh(Vec2::ZERO, 4.0, flat);
        assert_eq!(m.positions.len(), (RING_SEGMENTS + 1) * 2);
        assert_eq!(m.indices.len(), RING_SEGMENTS * 6);
        assert!(m.indices.iter().all(|&i| (i as usize) < m.positions.len()));
        let (first, last) = (m.positions[0], m.positions[m.positions.len() - 2]);
        assert!(
            (first[0] - last[0]).abs() < 1e-5 && (first[2] - last[2]).abs() < 1e-5,
            "closes the loop"
        );
    }
}
