//! Orbit camera around a wrapping focus point. Pushing the mouse against the window
//! border or the keymap's move keys (`keymap`) move, its rotate keys and middle-drag rotate, the wheel zooms
//! (Ctrl tilts, Shift widens), Enter opens the planet view's globe (`planet_view::globe`) and closes it.
//! The mouse is captured by the in-game cursor (`virtual_cursor`, Esc releases it).

use crate::edge_push::EdgePush;
use crate::game_frame::GamePos;
use crate::keymap::{Shortcut, Shortcuts};
use crate::planet_view::globe::{self, Globe};
use crate::terrain_mesh::CurveParams;
use crate::world::CurrentMap;
use bevy::input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll, MouseScrollUnit};
use bevy::prelude::*;
use game_core::tribes::TribeId;

const MAP: f32 = pop3_format::MAP_SIZE as f32;
/// Default ground view tilt in degrees and distance in cells: the original's fixed pitch (cos 15 357 / 16 384) and
/// its eye 6500 render units (25.4 cells) behind the focus (rev/camera.md "Landscape projection").
pub const GROUND_PITCH_DEG: f32 = 20.4;
pub const GROUND_DISTANCE: f32 = 25.4;
/// (pitch radians, distance) of the default ground view.
pub const GROUND_VIEW: (f32, f32) = (
    GROUND_PITCH_DEG * std::f32::consts::PI / 180.0,
    GROUND_DISTANCE,
);
/// Scroll speeds in camera-distances per second (mouse = at full push).
pub const MOUSE_SPEED: f32 = 2.2;
pub const KEY_SPEED: f32 = 3.0;
/// Tilt in radians/s and zoom as fraction of the pitch range per second.
pub const TILT_SPEED: f32 = 0.6;
pub const ZOOM_SPEED: f32 = 1.2;
/// Vertical field of view: not traced in the original (its screen scale is open); 35° frames at 25.4 cells what a
/// view matched by eye on level 23 framed at 13.8 cells and 60°.
pub const DEFAULT_FOV: f32 = 35.0 * std::f32::consts::PI / 180.0;
pub const FOV_RANGE: (f32, f32) = (0.3, 2.2);
pub const FOV_SPEED: f32 = 0.6;
/// Per wheel notch: zoom (fraction of the pitch range), tilt (radians, Ctrl) and field of view (radians, Shift).
pub const WHEEL_ZOOM: f32 = 0.12;
pub const WHEEL_TILT: f32 = 0.04;
pub const WHEEL_FOV: f32 = 0.05;
/// Confirmed live, manually zooming: the original holds distance constant and instead swings pitch
/// from ~10.5° (zoomed in past idle) to ~88.6° (the whole-planet globe view) - a pitch+bend orbit, not
/// a distance dolly (rev/camera.md "Landscape projection" / "Camera flyby state").
pub const PITCH_RANGE: (f32, f32) = (10.5 * DEG, 88.6 * DEG);
pub const DISTANCE_RANGE: (f32, f32) = (3.0, 220.0);
const DEG: f32 = std::f32::consts::PI / 180.0;
/// Seconds a flight to a place (H, Space) takes.
pub const FLIGHT_SECS: f32 = 0.4;
const SKY: Color = Color::srgb(0.45, 0.65, 0.92);
const SPACE: Color = Color::srgb(0.02, 0.02, 0.06);
/// The ground camera's view (pitch, distance) at the top of its rise to the globe, for a vertical field of view
/// `fov`: the original's globe preset looks straight down (rev/camera.md "Flyby zoom presets (VCONFIG0.DAT)",
/// sub 4: 90 degrees; ours stops at the top of `PITCH_RANGE`), from where the ground at the focus shows the
/// morph's flat end's scale (`projection::FLAT_IN` pixels a cell on 480 lines), so the 3D view and the flat
/// globe meet at the same size [ours: the original's distance there is its own projection's].
pub fn globe_view(fov: f32) -> (f32, f32) {
    use crate::planet_view::projection::{FLAT_IN, ORIGINAL_LINES};
    (
        PITCH_RANGE.1,
        ORIGINAL_LINES / (2.0 * FLAT_IN * (fov / 2.0).tan()),
    )
}

#[derive(Resource, Clone, Debug)]
pub struct CameraRig {
    /// Focus in cell coordinates, always kept in `[0, MAP)`.
    pub focus: Vec2,
    pub yaw: f32,
    pub pitch: f32,
    pub distance: f32,
    /// The planet view, open or on its way (its centre is `focus`).
    pub globe: Option<Globe>,
    /// Vertical field of view in radians (lens width: wider = stronger perspective).
    pub fov: f32,
    /// The ground view (pitch, distance, yaw) restored when leaving the planet view.
    saved: (f32, f32, f32),
    /// A quick flight of the focus to a place under way (`fly_to`).
    flight: Option<Flight>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Flight {
    from: Vec2,
    to: Vec2,
    /// The yaw it turns from and by, for a flight that turns.
    turn: Option<(f32, f32)>,
    elapsed: f32,
}

/// The short way round from yaw `from` to `to`, radians in `[-PI, PI)`.
fn yaw_delta(from: f32, to: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    (to - from + PI).rem_euclid(TAU) - PI
}

/// Focus `t` (0..1) of the way from `from` to `to`, the short way around the torus, easing in and
/// out (smoothstep).
pub fn flight_point(from: Vec2, to: Vec2, t: f32) -> Vec2 {
    let t = t.clamp(0.0, 1.0);
    let eased = t * t * (3.0 - 2.0 * t);
    (from + torus_delta(from, to) * eased).rem_euclid(Vec2::splat(MAP))
}

/// The shortest offset from `from` to `to` (cells) on the wrapping map, each axis in `[-MAP/2, MAP/2)`.
pub fn torus_delta(from: Vec2, to: Vec2) -> Vec2 {
    let wrap = |d: f32| (d + MAP / 2.0).rem_euclid(MAP) - MAP / 2.0;
    Vec2::new(wrap(to.x - from.x), wrap(to.y - from.y))
}

impl Default for CameraRig {
    fn default() -> Self {
        let view = ground_view(env_var);
        CameraRig {
            focus: Vec2::splat(MAP / 2.0),
            yaw: 0.0,
            pitch: view.0,
            distance: view.1,
            globe: None,
            fov: DEFAULT_FOV,
            saved: (view.0, view.1, 0.0),
            flight: None,
        }
    }
}

impl CameraRig {
    /// Ground-plane forward (where "up arrow" goes) for the current yaw, in map cells.
    pub fn forward(&self) -> Vec2 {
        GamePos::from_render(Vec3::new(-self.yaw.sin(), 0.0, -self.yaw.cos())).xz()
    }

    /// Ground-plane right (screen right) for the current yaw, in map cells.
    pub fn right(&self) -> Vec2 {
        GamePos::from_render(Vec3::new(self.yaw.cos(), 0.0, -self.yaw.sin())).xz()
    }

    /// Moving by hand cancels a flight under way.
    pub fn move_by(&mut self, forward: f32, right: f32) {
        if forward != 0.0 || right != 0.0 {
            self.flight = None;
        }
        self.focus = (self.focus + self.forward() * forward + self.right() * right)
            .rem_euclid(Vec2::splat(MAP));
    }

    /// The planet view is what is drawn (`Globe::shown`): not on the camera's way up or down.
    pub fn in_globe(&self) -> bool {
        self.globe.as_ref().is_some_and(Globe::shown)
    }

    /// Opens the planet view, at once (`instant`: Shift or Ctrl + Enter, a save, a script) or by the camera's rise.
    pub fn open_globe(&mut self, instant: bool) {
        if self.globe.is_none() {
            self.saved = (self.pitch, self.distance, self.yaw);
            self.flight = None;
            self.globe = Some(if instant {
                Globe::open()
            } else {
                Globe::opening()
            });
            self.follow_globe();
        }
    }

    /// Back to the ground view where the globe centre is, with the saved pitch, distance and yaw.
    pub fn close_globe(&mut self, instant: bool) {
        match self.globe.as_mut() {
            Some(_) if instant => {
                self.globe = None;
                (self.pitch, self.distance, self.yaw) = self.saved;
            }
            Some(g) => g.close(false),
            None => {}
        }
    }

    /// A new map's view: the planet view at yaw 0 (`globe`), else the ground view at `yaw`, leaving a planet view
    /// still open from the game before.
    pub fn frame_start(&mut self, globe: bool, yaw: f32) {
        if globe {
            self.set_ground_yaw(0.0);
            self.open_globe(true);
        } else {
            self.close_globe(true);
            self.set_ground_yaw(yaw);
        }
    }

    /// Enter (`instant`: with Shift or Ctrl): opens the planet view, or closes it once open.
    pub fn toggle_globe(&mut self, instant: bool) {
        if self.globe.is_none() {
            self.open_globe(instant)
        } else {
            self.close_globe(instant)
        }
    }

    /// The ground camera on its way to or from the globe.
    fn follow_globe(&mut self) {
        if let Some(g) = &self.globe {
            (self.pitch, self.distance, self.yaw) =
                globe::camera_between(self.saved, globe_view(self.fov), g.rise());
        }
    }

    /// Moves the planet view `dt` seconds on: its phases, spin and turns move the focus.
    pub fn advance_globe(&mut self, dt: f32) {
        let Some(g) = self.globe.as_mut() else { return };
        let step = g.advance(dt);
        self.focus = (self.focus + step.moved).rem_euclid(Vec2::splat(MAP));
        if step.closed {
            self.close_globe(true);
        } else {
            self.follow_globe();
        }
    }

    /// Turns the globe there (cells) and zooms in, as a right click on the sphere does (rev/ui.md
    /// "Minimap and planet view").
    pub fn zoom_in_at(&mut self, to: Vec2) {
        let from = self.focus;
        if let Some(g) = self.globe.as_mut() {
            g.turn_to(from, to);
        }
    }

    /// The yaw of the ground view: kept for the way back while the planet view is open.
    pub fn set_ground_yaw(&mut self, yaw: f32) {
        if self.globe.is_some() {
            self.saved.2 = yaw
        } else {
            self.yaw = yaw
        }
    }

    /// The ground view (pitch, distance, yaw): the one kept for the way back while the planet view is open.
    pub fn ground_view(&self) -> (f32, f32, f32) {
        if self.globe.is_some() {
            self.saved
        } else {
            (self.pitch, self.distance, self.yaw)
        }
    }

    /// New ground view (leaves the planet view at once): pitch in radians, distance in cells.
    pub fn set_ground_view(&mut self, pitch: f32, distance: f32) {
        self.close_globe(true);
        self.pitch = pitch.clamp(PITCH_RANGE.0, PITCH_RANGE.1);
        self.distance = distance.clamp(DISTANCE_RANGE.0, DISTANCE_RANGE.1);
        self.saved = (self.pitch, self.distance, self.yaw);
    }

    /// Tilt (radians, positive = look more downward) and zoom (positive = closer, fraction of the
    /// pitch range): a pitch+bend orbit at constant distance, not a distance dolly - "closer" shallows
    /// the pitch towards `PITCH_RANGE.0`, "farther" steepens it towards the whole-planet `PITCH_RANGE.1`
    /// (rev/camera.md "Landscape projection").
    pub fn adjust_view(&mut self, tilt: f32, zoom: f32) {
        let span = PITCH_RANGE.1 - PITCH_RANGE.0;
        self.pitch = (self.pitch + tilt - zoom * span).clamp(PITCH_RANGE.0, PITCH_RANGE.1);
    }

    /// Wheel `notches` (positive = away from the user): zoom in, or tilt down with Ctrl, or widen the
    /// field of view with Shift.
    pub fn wheel(&mut self, notches: f32, ctrl: bool, shift: bool) {
        if ctrl {
            self.adjust_view(notches * WHEEL_TILT, 0.0);
        } else if shift {
            self.fov = (self.fov + notches * WHEEL_FOV).clamp(FOV_RANGE.0, FOV_RANGE.1);
        } else {
            self.adjust_view(0.0, notches * WHEEL_ZOOM);
        }
    }

    /// Flies the focus to `to` (cells) in `FLIGHT_SECS`, instead of jumping there.
    pub fn fly_to(&mut self, to: Vec2) {
        self.flight = Some(Flight {
            from: self.focus,
            to: to.rem_euclid(Vec2::splat(MAP)),
            turn: None,
            elapsed: 0.0,
        });
    }

    /// `fly_to`, turning to `yaw` (render radians) on the way.
    pub fn fly_to_view(&mut self, to: Vec2, yaw: f32) {
        self.fly_to(to);
        if let Some(f) = &mut self.flight {
            f.turn = Some((self.yaw, yaw_delta(self.yaw, yaw)));
        }
    }

    /// Where it looks, or will once the flight under way is over.
    pub fn bound_for(&self) -> Vec2 {
        self.flight.map_or(self.focus, |f| f.to)
    }

    /// Moves a flight under way on by `dt` seconds.
    pub fn advance_flight(&mut self, dt: f32) {
        let Some(mut f) = self.flight else { return };
        f.elapsed += dt;
        let t = (f.elapsed / FLIGHT_SECS).clamp(0.0, 1.0);
        self.focus = flight_point(f.from, f.to, t);
        if let Some((from, by)) = f.turn {
            self.yaw = from + by * t * t * (3.0 - 2.0 * t);
        }
        self.flight = (f.elapsed < FLIGHT_SECS).then_some(f);
    }

    pub fn look_at_cell(&mut self, cell: (i32, i32)) {
        self.focus = Vec2::new(cell.0 as f32, cell.1 as f32).rem_euclid(Vec2::splat(MAP));
    }

    /// Eye offset from the focus point in render space.
    pub fn eye_offset(&self) -> Vec3 {
        let horiz = self.pitch.cos() * self.distance;
        Vec3::new(
            self.yaw.sin() * horiz,
            self.pitch.sin() * self.distance,
            self.yaw.cos() * horiz,
        )
    }

    /// The eye's height above the focus: distance alone stays fixed while zooming (`adjust_view`), but
    /// a steeper pitch still lifts the eye higher and reveals more ground, so panning (`camera_input`)
    /// scales by this instead of by the now near-constant `distance`.
    pub fn altitude(&self) -> f32 {
        self.pitch.sin() * self.distance
    }
}

pub struct CameraPlugin;

impl Plugin for CameraPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<CameraRig>()
            .add_systems(PreStartup, spawn_camera)
            .add_systems(
                Update,
                frame_new_map.run_if(resource_changed::<crate::world::LevelList>),
            )
            .add_systems(Update, sync_world_view.in_set(crate::menu::Gameplay))
            .add_systems(Update, centre_on_the_map)
            .add_systems(
                Update,
                zoom_in_at_click
                    .after(crate::units::UnitInput)
                    .run_if(not(crate::input_lock::input_locked))
                    .in_set(crate::menu::Gameplay),
            )
            .add_systems(
                Update,
                (
                    (
                        camera_input.run_if(not(crate::input_lock::input_locked)),
                        fly,
                        crate::flyby::drive_camera,
                    )
                        .in_set(crate::menu::Gameplay),
                    apply_rig,
                    crate::ground_shake::camera_shake,
                    sky_color,
                )
                    .chain(),
            );
    }
}

/// The ground view's projection centred in the window's part right of the side panel, on its full height (rev/camera.md
/// "Landscape projection" [exe]: at 640 x 480 the centre is 50 px right of the screen's): a virtual image `panel.x`
/// wider, of which the window shows the right part. Over our bar, `panel.y` high, the image is moved up by half of it,
/// at the same scale. None without a panel.
pub fn panel_centred_view(panel: UVec2, window: UVec2) -> Option<bevy::camera::SubCameraView> {
    (panel != UVec2::ZERO && window.x > 0 && window.y > 0).then(|| bevy::camera::SubCameraView {
        full_size: UVec2::new(window.x + panel.x, window.y),
        offset: Vec2::new(0.0, panel.y as f32 / 2.0),
        size: window,
    })
}

/// Keeps the ground view centred in what the panel leaves (`panel_centred_view`); the globe keeps its own placement.
fn centre_on_the_map(
    panel: Res<crate::hud::PanelArea>,
    rig: Res<CameraRig>,
    mut cams: Query<&mut Camera, With<GameCamera>>,
) {
    for mut cam in &mut cams {
        let (Some(size), Some(scale)) = (cam.physical_target_size(), cam.target_scaling_factor())
        else {
            continue;
        };
        let wanted = if rig.in_globe() {
            None
        } else {
            panel_centred_view(
                (Vec2::new(panel.left, panel.bottom) * scale)
                    .round()
                    .as_uvec2(),
                size,
            )
        };
        if cam.sub_camera_view != wanted {
            cam.sub_camera_view = wanted;
        }
    }
}

/// Draws the world and the HUD; inactive behind the main menu.
#[derive(Component)]
pub struct GameCamera;

/// Drawn after the game camera, without clearing it: the menus and the cursor. It clears the
/// window itself while the game camera is off.
#[derive(Component)]
pub struct OverlayCamera;

pub(crate) fn spawn_camera(mut commands: Commands) {
    commands.spawn((
        GameCamera,
        Camera3d::default(),
        IsDefaultUiCamera,
        Transform::default(),
    ));
    crate::discovery_building::spawn_camera(&mut commands);
    commands.spawn((
        OverlayCamera,
        Camera2d,
        Camera {
            order: 2,
            clear_color: ClearColorConfig::None,
            ..default()
        },
    ));
    commands.insert_resource(ClearColor(SKY));
}

pub fn frame_new_map(
    map: Res<CurrentMap>,
    levels: Res<crate::world::LevelList>,
    mut rig: ResMut<CameraRig>,
) {
    let (cell, yaw) = start_view(&map.0);
    rig.look_at_cell(cell);
    let level = levels.kind(levels.index);
    rig.frame_start(opens_in_world_view(level, map.0.now), yaw);
}

/// The tutorial opens in the planet view, yaw 0, on its start focus, when started or restarted (not loaded from a
/// save): rev/levels.md "The tutorial level". Ours: the aerial view stands in for it.
pub fn opens_in_world_view(
    level: Option<crate::levels::LevelKind>,
    now: game_core::time::Tick,
) -> bool {
    matches!(level, Some(crate::levels::LevelKind::Tutorial(_)))
        && now == game_core::time::Tick::ZERO
}

/// The player's (tribe 0) reincarnation site, else some low inland ground.
pub fn start_cell(map: &game_core::map::GameMap) -> (i32, i32) {
    map.site_of(TribeId::Blue)
        .map_or_else(|| map.terrain.lowland_cell(), |s| s.cell())
}

/// Where a new map's camera looks and its yaw: the level's own start camera where it gives one, else
/// `start_cell` facing yaw 0. Its angle, read like the things' angles (`nature::angle_yaw`), is where the
/// camera looks (checked on level 3: from the stone circle the player's hut ahead, the totem on its right).
pub fn start_view(map: &game_core::map::GameMap) -> ((i32, i32), f32) {
    let camera = map.start_camera;
    let cell = camera
        .and_then(|c| c.cell)
        .unwrap_or_else(|| start_cell(map));
    (
        cell,
        camera.map_or(0.0, |c| crate::nature::angle_yaw(c.angle).render()),
    )
}

fn fly(time: Res<Time>, mut rig: ResMut<CameraRig>) {
    if rig.flight.is_some() {
        rig.advance_flight(time.delta_secs());
    }
    if rig.globe.is_some() {
        rig.advance_globe(time.delta_secs());
    }
}

/// Pixels per wheel notch: Bevy 0.19's `MouseScrollUnit::SCROLL_UNIT_CONVERSION_FACTOR`, gone in 0.20.
const PIXELS_PER_NOTCH: f32 = 100.0;

/// Wheel notches from a scroll delta, whatever its unit.
pub fn wheel_notches(delta_y: f32, unit: MouseScrollUnit) -> f32 {
    match unit {
        MouseScrollUnit::Line => delta_y,
        MouseScrollUnit::Pixel => delta_y / PIXELS_PER_NOTCH,
    }
}

#[allow(clippy::too_many_arguments)]
fn camera_input(
    keys: Shortcuts,
    mouse: Res<ButtonInput<MouseButton>>,
    motion: Res<AccumulatedMouseMotion>,
    scroll: Res<AccumulatedMouseScroll>,
    windows: Query<&Window>,
    cursor: Res<crate::virtual_cursor::VirtualCursor>,
    panel: Res<crate::hud::PanelArea>,
    mut push: Local<EdgePush>,
    time: Res<Time>,
    mut rig: ResMut<CameraRig>,
) {
    let dt = time.delta_secs();
    let instant = keys.just_pressed(Shortcut::AerialNow);
    if keys.just_pressed(Shortcut::Aerial) || instant {
        rig.toggle_globe(instant);
        return;
    }
    if rig.globe.is_some() {
        let window = windows.iter().next();
        let pointer = window.and_then(|w| Some((cursor.effective(w.cursor_position())?, w.size())));
        let disc = pointer.map(|_| crate::planet_view::projection::Disc::in_map(panel.map()));
        let on_sphere = pointer
            .zip(disc)
            .is_some_and(|((p, _), d)| panel.on_map(p) && d.to_map(p).is_some());
        let pressed = (
            mouse.just_pressed(MouseButton::Left),
            mouse.just_released(MouseButton::Left),
        );
        let dir = globe::key_dir(
            Vec2::new(
                (keys.axis(Shortcut::StrafeRight, Shortcut::StrafeLeft)
                    + keys.axis(Shortcut::RotateRight, Shortcut::RotateLeft))
                .clamp(-1.0, 1.0),
                keys.axis(Shortcut::Forward, Shortcut::Back),
            ),
            keys.mods().shift,
        );
        let radius = disc.map_or(1.0, |d| d.radius);
        let moved = globe_input(
            rig.globe.as_mut().expect("checked"),
            on_sphere,
            pressed,
            motion.delta,
            radius,
            dir,
            dt,
        );
        rig.focus = (rig.focus + moved).rem_euclid(Vec2::splat(MAP));
        return;
    }
    rig.yaw += keys.axis(Shortcut::RotateLeft, Shortcut::RotateRight) * 1.8 * dt;
    let tilt = keys.axis(Shortcut::TiltUp, Shortcut::TiltDown);
    let zoom = keys.axis(Shortcut::ZoomIn, Shortcut::ZoomOut);
    rig.adjust_view(tilt * TILT_SPEED * dt, zoom * ZOOM_SPEED * dt);
    let widen = keys.axis(Shortcut::FovWider, Shortcut::FovNarrower);
    rig.fov = (rig.fov + widen * FOV_SPEED * dt).clamp(FOV_RANGE.0, FOV_RANGE.1);

    let edge = windows.iter().next().map_or(Vec2::ZERO, |w| {
        push.update(
            cursor.effective(w.cursor_position()),
            w.size(),
            motion.delta,
            dt,
        )
    });
    let keys_move = key_move(|s| keys.pressed(s)) * KEY_SPEED;
    let speed =
        (edge * MOUSE_SPEED + keys_move).clamp(Vec2::splat(-KEY_SPEED), Vec2::splat(KEY_SPEED));
    let scale = rig.altitude().max(10.0) * dt;
    rig.move_by(speed.x * scale, speed.y * scale);

    if mouse.pressed(MouseButton::Middle) {
        rig.yaw -= motion.delta.x * 0.005;
        rig.pitch = (rig.pitch + motion.delta.y * 0.005).clamp(PITCH_RANGE.0, PITCH_RANGE.1);
    }
    let notches = wheel_notches(scroll.delta.y, scroll.unit);
    if notches != 0.0 {
        let mods = keys.mods();
        rig.wheel(notches, mods.ctrl, mods.shift);
    }
}

/// The planet view's input for a frame: a left press on the sphere grabs it, a drag turns it, the release lets it
/// spin; the arrows (`dir`, x east, y north) turn it too. The centre's move, cells.
pub fn globe_input(
    g: &mut Globe,
    on_sphere: bool,
    (press, release): (bool, bool),
    px: Vec2,
    radius: f32,
    dir: Vec2,
    dt: f32,
) -> Vec2 {
    if press && on_sphere {
        g.grab();
    }
    let moved = g.drag(px, radius, dt) + g.keys(dir, dt);
    if release {
        g.release();
    }
    moved
}

/// A right click on the globe turns it there and zooms in, unless it cancels an armed spell or plan.
#[allow(clippy::too_many_arguments)]
fn zoom_in_at_click(
    mouse: Res<ButtonInput<MouseButton>>,
    windows: Query<&Window>,
    ui: Query<&crate::ui_button::Interaction>,
    panel: Res<crate::hud::PanelArea>,
    (spell, blueprint): (
        Res<crate::hud::spells::SelectedSpell>,
        Res<crate::blueprint::Blueprint>,
    ),
    map: Res<CurrentMap>,
    mut rig: ResMut<CameraRig>,
) {
    if !rig.in_globe()
        || !mouse.just_pressed(MouseButton::Right)
        || spell.0.is_some()
        || blueprint.is_active()
    {
        return;
    }
    let Some(c) = windows
        .iter()
        .next()
        .and_then(Window::cursor_position)
        .filter(|c| panel.on_map(*c))
    else {
        return;
    };
    if ui.iter().any(|i| *i != crate::ui_button::Interaction::None) {
        return;
    }
    let disc = crate::planet_view::projection::Disc::in_map(panel.map());
    if let Some(cell) =
        crate::planet_view::globe_mesh::cell_under(&disc, c, rig.focus, map.0.terrain.size() as f32)
    {
        rig.zoom_in_at(cell);
    }
}

/// The world view to tell the simulation (`Command::SetWorldView`), if any: when the camera's `aerial` differs
/// from the one `applied` and was not already sent (`sent`, forgotten once both agree).
pub fn world_view_to_send(aerial: bool, applied: bool, sent: &mut Option<bool>) -> Option<bool> {
    if aerial == applied {
        *sent = None;
        return None;
    }
    (*sent != Some(aerial)).then(|| {
        *sent = Some(aerial);
        aerial
    })
}

/// The planet view the scripts ask about (`IS_PLAYER_IN_WORLD_VIEW`).
fn sync_world_view(
    rig: Res<CameraRig>,
    map: Res<CurrentMap>,
    mut schedule: ResMut<crate::units::GameSchedule>,
    mut sent: Local<Option<bool>>,
) {
    let applied = map.0.world_view[crate::units::PLAYER as usize];
    if let Some(on) = world_view_to_send(rig.in_globe(), applied, &mut sent) {
        schedule.0.issue(game_core::command::Command::SetWorldView {
            player: crate::units::PLAYER,
            on,
        });
    }
}

/// Keyboard scroll as (forward, right) in -1..1.
pub fn key_move(pressed: impl Fn(Shortcut) -> bool) -> Vec2 {
    let axis = |plus, minus| pressed(plus) as i32 as f32 - pressed(minus) as i32 as f32;
    Vec2::new(
        axis(Shortcut::Forward, Shortcut::Back),
        axis(Shortcut::StrafeRight, Shortcut::StrafeLeft),
    )
}

/// The camera pivots on the sea-level point under the focus (the render origin), not on the ground there, so
/// panning over a hill never moves it up or down (rev/camera.md "Landscape projection").
fn apply_rig(
    rig: Res<CameraRig>,
    mut cam: Query<(&mut Transform, &mut Projection), With<GameCamera>>,
) {
    for (mut t, mut projection) in &mut cam {
        if let Projection::Perspective(p) = projection.as_mut()
            && p.fov != rig.fov
        {
            p.fov = rig.fov;
        }
        let wanted = Transform::from_translation(rig.eye_offset()).looking_at(Vec3::ZERO, Vec3::Y);
        *t = Transform {
            translation: t.translation.lerp(wanted.translation, 0.25),
            rotation: t.rotation.slerp(wanted.rotation, 0.25),
            ..wanted
        };
    }
}

/// How far the view has gone from the sky to space (0 at the idle ground pitch, 1 at the whole-planet
/// globe view): zooming out steepens `pitch` at an almost-constant distance (`adjust_view`), so the
/// fade keys off pitch now, not distance.
pub fn space_fade(pitch: f32) -> f32 {
    ((pitch - GROUND_VIEW.0) / (PITCH_RANGE.1 - GROUND_VIEW.0)).clamp(0.0, 1.0)
}

/// Blue sky near the ground, black space when zoomed out to the planet.
pub fn sky_for_pitch(pitch: f32) -> Color {
    SKY.mix(&SPACE, space_fade(pitch))
}

fn sky_color(rig: Res<CameraRig>, dim: Res<crate::fog::SkyDim>, mut clear: ResMut<ClearColor>) {
    // The planet view's sky is black, with its stars (`planet_view::stars`).
    clear.0 = if rig.in_globe() {
        Color::BLACK
    } else {
        dim.apply(sky_for_pitch(rig.pitch))
    };
}

#[derive(Resource)]
pub struct CurveParamsRes(pub CurveParams);

impl Default for CurveParamsRes {
    fn default() -> Self {
        CurveParamsRes(curve_overrides(CurveParams::default(), env_var))
    }
}

fn env_var(key: &str) -> Option<String> {
    std::env::var(key).ok()
}

fn parsed(get: &impl Fn(&str) -> Option<String>, key: &str) -> Option<f32> {
    get(key).and_then(|v| v.parse().ok())
}

/// Dev tuning: `POP3_RELIEF` sets the relief (x original height ratio), `POP3_CURVATURE` the bend.
pub fn curve_overrides(mut p: CurveParams, get: impl Fn(&str) -> Option<String>) -> CurveParams {
    if let Some(relief) = parsed(&get, "POP3_RELIEF") {
        p = p.with_relief(relief);
    }
    p.curvature = parsed(&get, "POP3_CURVATURE").unwrap_or(p.curvature);
    p
}

/// Ground view (pitch rad, distance cells), `POP3_VIEW_PITCH` (degrees) / `POP3_VIEW_DISTANCE` override.
pub fn ground_view(get: impl Fn(&str) -> Option<String>) -> (f32, f32) {
    (
        parsed(&get, "POP3_VIEW_PITCH").map_or(GROUND_VIEW.0, f32::to_radians),
        parsed(&get, "POP3_VIEW_DISTANCE").unwrap_or(GROUND_VIEW.1),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn set_ground_view_leaves_the_planet_view() {
        let mut rig = CameraRig::default();
        rig.open_globe(true);
        rig.set_ground_view(0.2, 10.0);
        assert!(rig.globe.is_none());
        assert_eq!((rig.pitch, rig.distance), (0.2, 10.0));
        rig.toggle_globe(true);
        rig.toggle_globe(true);
        assert_eq!(
            (rig.pitch, rig.distance),
            (0.2, 10.0),
            "a round trip restores it"
        );
    }

    #[test]
    fn view_tuning_overrides() {
        let get = |k: &str| match k {
            "POP3_RELIEF" => Some("3".to_string()),
            "POP3_VIEW_PITCH" => Some("90".to_string()),
            "POP3_CURVATURE" => Some("oops".to_string()),
            _ => None,
        };
        let base = CurveParams::default();
        let p = curve_overrides(base, get);
        assert_eq!(
            (p.relief(), p.curvature),
            (3.0, base.curvature),
            "relief from the env, bad curvature ignored"
        );
        let (pitch, distance) = ground_view(get);
        assert!((pitch - std::f32::consts::FRAC_PI_2).abs() < 1e-6);
        assert_eq!(distance, GROUND_VIEW.1);
        assert_eq!(ground_view(|_| None), GROUND_VIEW);
    }

    #[test]
    fn flights_ease_the_short_way_and_land_on_time() {
        let (from, to) = (Vec2::new(120.0, 10.0), Vec2::new(4.0, 10.0));
        assert_eq!(flight_point(from, to, 0.0), from);
        assert_eq!(flight_point(from, to, 1.0), to);
        assert_eq!(
            flight_point(from, to, 0.5),
            Vec2::new(126.0, 10.0),
            "12 cells across the map edge, not back across the map"
        );
        assert!(
            flight_point(from, to, 0.1).x - from.x < 0.1 * 12.0,
            "starts slow"
        );
        let mut rig = CameraRig::default();
        rig.fly_to(Vec2::new(20.0, 30.0));
        rig.advance_flight(FLIGHT_SECS / 2.0);
        assert!(
            rig.focus != Vec2::new(20.0, 30.0) && rig.flight.is_some(),
            "on the way"
        );
        rig.advance_flight(FLIGHT_SECS);
        assert_eq!(
            (rig.focus, rig.flight),
            (Vec2::new(20.0, 30.0), None),
            "landed"
        );
        rig.fly_to(Vec2::new(50.0, 50.0));
        rig.move_by(1.0, 0.0);
        assert_eq!(rig.flight, None, "pushing the camera cancels the flight");
    }

    #[test]
    fn a_flight_to_a_view_turns_the_short_way_round() {
        use std::f32::consts::{PI, TAU};
        assert!((yaw_delta(0.1, TAU - 0.1) + 0.2).abs() < 1e-5);
        assert!((yaw_delta(-PI + 0.1, PI - 0.1) + 0.2).abs() < 1e-5);
        let mut rig = CameraRig::default();
        rig.yaw = 0.1;
        rig.fly_to_view(Vec2::new(20.0, 30.0), TAU - 0.1);
        rig.advance_flight(FLIGHT_SECS / 2.0);
        assert!(rig.yaw.abs() < 1e-5, "half way");
        rig.advance_flight(FLIGHT_SECS);
        assert!((rig.yaw + 0.1).abs() < 1e-5);
        rig.fly_to(Vec2::new(50.0, 50.0));
        rig.advance_flight(FLIGHT_SECS);
        assert!((rig.yaw + 0.1).abs() < 1e-5, "a plain flight keeps the yaw");
    }

    #[test]
    fn the_eye_sits_at_a_fixed_height_above_the_sea_clear_of_the_highest_ground() {
        let mut rig = CameraRig::default();
        rig.set_ground_view(GROUND_VIEW.0, GROUND_VIEW.1);
        assert!((rig.eye_offset().y - 8.85).abs() < 0.05, "idle: 8.8 cells");
        let highest = 1024.0 * crate::terrain_mesh::BASE_HEIGHT_SCALE;
        rig.set_ground_view(PITCH_RANGE.0, GROUND_DISTANCE);
        assert!(
            rig.eye_offset().y > highest + 0.5,
            "fully zoomed in: 4.6 cells, above the 4-cell top"
        );
    }

    #[test]
    fn a_zoom_in_turns_the_globe_there_then_leaves_it() {
        let mut rig = CameraRig {
            focus: Vec2::new(30.0, 30.0),
            yaw: 0.5,
            ..default()
        };
        let ground = (rig.pitch, rig.distance, rig.yaw);
        rig.zoom_in_at(Vec2::new(10.0, 20.0));
        assert_eq!(
            (rig.focus, rig.globe.is_none()),
            (Vec2::new(30.0, 30.0), true),
            "already on the ground: nothing"
        );
        rig.open_globe(true);
        rig.zoom_in_at(Vec2::new(10.0, 20.0));
        for _ in 0..200 {
            rig.advance_globe(0.01);
        }
        assert!(
            rig.globe.is_none() && (rig.pitch, rig.distance, rig.yaw) == ground,
            "the saved view back"
        );
        assert!(
            (rig.focus - Vec2::new(10.0, 20.0)).length() < 1e-3,
            "{}",
            rig.focus
        );
    }

    #[test]
    fn the_globe_opens_and_closes_through_the_camera_rise() {
        let mut rig = CameraRig {
            yaw: 1.0,
            distance: 30.0,
            ..default()
        };
        rig.open_globe(false);
        assert!(!rig.in_globe(), "rising first");
        for _ in 0..100 {
            rig.advance_globe(0.01);
        }
        assert!(
            rig.in_globe()
                && (rig.pitch, rig.distance, rig.yaw)
                    == (globe_view(rig.fov).0, globe_view(rig.fov).1, 0.0)
        );
        rig.set_ground_yaw(0.3);
        assert_eq!(rig.yaw, 0.0, "kept for the way back");
        rig.toggle_globe(false);
        for _ in 0..100 {
            rig.advance_globe(0.01);
        }
        assert!(rig.globe.is_none());
        assert_eq!((rig.distance, rig.yaw), (30.0, 0.3));
    }

    #[test]
    fn on_the_globe_a_drag_turns_it_and_a_press_off_the_sphere_does_not() {
        let mut g = Globe::open();
        let moved = globe_input(
            &mut g,
            true,
            (true, false),
            Vec2::new(-10.0, 0.0),
            100.0,
            Vec2::ZERO,
            0.02,
        );
        assert_eq!(
            moved,
            Vec2::new(2.5, 0.0),
            "pulled west: the centre goes east"
        );
        let moved = globe_input(
            &mut g,
            true,
            (false, true),
            Vec2::new(-10.0, 0.0),
            100.0,
            Vec2::ZERO,
            0.02,
        );
        assert_eq!(moved, Vec2::new(2.5, 0.0));
        assert!(g.spin.x > 0.0, "let go moving: it spins on");
        let mut g = Globe::open();
        assert_eq!(
            globe_input(
                &mut g,
                false,
                (true, false),
                Vec2::X * 10.0,
                100.0,
                Vec2::Y,
                0.1
            ),
            Vec2::Y * globe::KEY_TURN * 0.1
        );
        assert!(!g.grabbed());
    }

    #[test]
    fn a_new_map_outside_the_tutorial_leaves_the_planet_view() {
        let mut rig = CameraRig::default();
        rig.frame_start(true, 1.0);
        assert!(rig.globe.is_some());
        assert_eq!(rig.ground_view().2, 0.0);
        rig.frame_start(false, 1.0);
        assert!(rig.globe.is_none(), "the tutorial's globe left open");
        assert_eq!(rig.yaw, 1.0);
    }

    #[test]
    fn only_the_tutorial_just_started_opens_in_the_world_view() {
        use crate::levels::LevelKind;
        use game_core::time::Tick;
        assert!(opens_in_world_view(
            Some(LevelKind::Tutorial(1)),
            Tick::ZERO
        ));
        assert!(
            !opens_in_world_view(Some(LevelKind::Tutorial(1)), Tick::from_wire(5)),
            "a save of it"
        );
        assert!(!opens_in_world_view(
            Some(LevelKind::Campaign(1)),
            Tick::ZERO
        ));
        assert!(!opens_in_world_view(None, Tick::ZERO));
    }

    #[test]
    fn starts_on_player_site() {
        let mut map = game_core::map::GameMap::generate(3);
        map.sites = vec![game_core::site::ReincarnationSite::at_cell(
            TribeId::Blue,
            (9, 99),
            0,
        )];
        assert_eq!(start_cell(&map), (9, 99));
        map.sites.clear();
        assert_eq!(start_cell(&map), map.terrain.lowland_cell());
    }
    #[test]
    fn a_level_starts_its_camera_where_and_as_its_header_says() {
        let mut map = game_core::map::GameMap::sandbox_walk();
        let site = start_cell(&map);
        let (cell, yaw) = start_view(&map);
        assert_eq!(cell, site);
        assert!(
            (yaw.abs() - std::f32::consts::PI).abs() < 1e-6,
            "our maps: looking north, the eye on their south side"
        );
        map.start_camera = None;
        assert_eq!(start_view(&map), (site, 0.0));
        map.start_camera = Some(game_core::map::StartCamera {
            cell: Some((21, 83)),
            angle: 512,
        });
        let (cell, yaw) = start_view(&map);
        assert_eq!(cell, (21, 83));
        assert!(
            (yaw + std::f32::consts::FRAC_PI_2).abs() < 1e-6,
            "a quarter turn, the other way once mirrored"
        );
        map.start_camera = Some(game_core::map::StartCamera {
            cell: None,
            angle: 1024,
        });
        assert_eq!(start_view(&map).0, site, "an angle only: still the site");
    }

    #[test]
    fn move_keys_go_forward_and_strafe() {
        use Shortcut::*;
        let only = |ss: &'static [Shortcut]| move |s| ss.contains(&s);
        assert_eq!(key_move(only(&[Forward])), Vec2::new(1.0, 0.0));
        assert_eq!(key_move(only(&[Back, StrafeLeft])), Vec2::new(-1.0, -1.0));
        assert_eq!(key_move(only(&[StrafeRight])), Vec2::new(0.0, 1.0));
        assert_eq!(key_move(only(&[Forward, Back])), Vec2::ZERO);
    }

    #[test]
    fn focus_wraps_around_the_torus() {
        let mut rig = CameraRig {
            focus: Vec2::new(1.0, 127.5),
            ..default()
        };
        rig.move_by(2.0, 0.0);
        assert!(
            (rig.focus.y - 1.5).abs() < 1e-4,
            "yaw 0 looks along the game's +z"
        );
        rig.move_by(-5.0, 0.0);
        assert!((rig.focus.y - 124.5).abs() < 1e-4);
    }

    #[test]
    fn forward_and_right_go_where_the_screen_shows() {
        for yaw in [0.0, 0.7, 2.0, -1.2] {
            let rig = CameraRig { yaw, ..default() };
            let ahead = Vec3::from(GamePos::ground(rig.forward().x, 0.0, rig.forward().y));
            let side = Vec3::from(GamePos::ground(rig.right().x, 0.0, rig.right().y));
            let eye = rig.eye_offset();
            assert!(
                ahead.dot(Vec3::new(eye.x, 0.0, eye.z)) < 0.0,
                "away from the eye"
            );
            assert!(
                ahead.cross(side).y < 0.0,
                "right of forward, seen from above"
            );
        }
    }

    #[test]
    fn adjust_view_tilts_zooms_pitch_and_leaves_distance_be() {
        let mut rig = CameraRig::default();
        let span = PITCH_RANGE.1 - PITCH_RANGE.0;
        rig.adjust_view(0.1, 0.1);
        assert!(
            (rig.pitch - (GROUND_VIEW.0 + 0.1 - 0.1 * span)).abs() < 1e-6,
            "tilt and zoom both move pitch"
        );
        assert_eq!(rig.distance, GROUND_VIEW.1, "zoom never touches distance");
        rig.adjust_view(0.0, -10.0);
        assert_eq!(
            (rig.pitch, rig.distance),
            (PITCH_RANGE.1, GROUND_VIEW.1),
            "clamped to the globe-view pitch"
        );
        rig.adjust_view(0.0, 10.0);
        assert_eq!(rig.pitch, PITCH_RANGE.0, "clamped to the zoomed-in pitch");
    }

    #[test]
    fn wheel_zooms_tilts_or_widens() {
        let base = CameraRig::default();
        let mut rig = base.clone();
        rig.wheel(1.0, false, false);
        assert!(
            rig.pitch < base.pitch && rig.distance == base.distance && rig.fov == base.fov,
            "away: closer, shallower pitch, same distance"
        );
        let mut rig = base.clone();
        rig.wheel(-1.0, true, false);
        assert!(
            rig.pitch < base.pitch && rig.distance == base.distance,
            "Ctrl: tilt"
        );
        let mut rig = base.clone();
        rig.wheel(2.0, false, true);
        assert!(
            (rig.fov - (base.fov + 2.0 * WHEEL_FOV)).abs() < 1e-6 && rig.distance == base.distance,
            "Shift: fov"
        );
        assert_eq!(wheel_notches(-3.0, MouseScrollUnit::Line), -3.0);
        assert_eq!(wheel_notches(200.0, MouseScrollUnit::Pixel), 2.0);
    }

    #[test]
    fn sky_fades_to_space() {
        assert_eq!(sky_for_pitch(GROUND_VIEW.0), SKY);
        assert_eq!(sky_for_pitch(PITCH_RANGE.1), SPACE);
    }

    #[test]
    fn world_view_is_sent_once_per_change_until_applied() {
        let mut sent = None;
        assert_eq!(world_view_to_send(false, false, &mut sent), None);
        assert_eq!(world_view_to_send(true, false, &mut sent), Some(true));
        assert_eq!(
            world_view_to_send(true, false, &mut sent),
            None,
            "not applied yet: not sent again"
        );
        assert_eq!(
            world_view_to_send(false, false, &mut sent),
            None,
            "back before it applied"
        );
        assert_eq!(
            world_view_to_send(false, true, &mut sent),
            Some(false),
            "the late one applied: undone"
        );
        assert_eq!(world_view_to_send(true, false, &mut sent), Some(true));
        assert_eq!(world_view_to_send(true, true, &mut sent), None);
        assert_eq!(
            world_view_to_send(true, false, &mut sent),
            Some(true),
            "a new map starts out of it: sent again"
        );
    }

    #[test]
    fn the_rise_ends_looking_down_at_the_flat_end_s_scale() {
        let fov = 35f32.to_radians();
        let (pitch, distance) = globe_view(fov);
        assert_eq!(pitch, PITCH_RANGE.1);
        let px_per_cell =
            crate::planet_view::projection::ORIGINAL_LINES / (2.0 * distance * (fov / 2.0).tan());
        assert!((px_per_cell - crate::planet_view::projection::FLAT_IN).abs() < 1e-3);
        assert!(
            globe_view(fov * 1.2).1 < distance,
            "a wider lens comes closer"
        );
    }

    #[test]
    fn the_planet_view_at_once_restores_the_ground_view() {
        let mut rig = CameraRig {
            distance: 42.0,
            yaw: 2.0,
            ..default()
        };
        rig.toggle_globe(true);
        assert!(rig.in_globe() && rig.distance == globe_view(rig.fov).1 && rig.yaw == 0.0);
        rig.toggle_globe(true);
        assert_eq!((rig.distance, rig.yaw), (42.0, 2.0));
    }

    #[test]
    fn the_ground_view_is_centred_right_of_the_panel() {
        let v = panel_centred_view(UVec2::new(100, 0), UVec2::new(640, 480)).unwrap();
        let centre_in_window = v.full_size.x as f32 / 2.0 - v.offset.x;
        assert_eq!(
            centre_in_window, 370.0,
            "(100 + 640) / 2: 50 px right of the window's"
        );
        assert_eq!(v.size, UVec2::new(640, 480));
        assert_eq!(v.full_size.y, 480, "the full height");
        assert_eq!(v.offset.y, 0.0);
        let v = panel_centred_view(UVec2::new(0, 120), UVec2::new(640, 480)).unwrap();
        assert_eq!(v.full_size, UVec2::new(640, 480), "the same scale");
        assert_eq!(
            v.full_size.y as f32 / 2.0 - v.offset.y,
            180.0,
            "over a bar 120 high: the middle of the 360 left"
        );
        assert!(panel_centred_view(UVec2::ZERO, UVec2::new(640, 480)).is_none());
    }
}
