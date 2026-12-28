//! The minimap in the original panel's round window (rev/ui.md "Minimap and planet view" "Minimap"):
//! the flat map, terrain only, centred on the camera focus and turned with its yaw (forward up), 5/6 of the map
//! across. Not the planet view (a separate full-screen globe, `planet_view`). A click jumps the camera to the cell under
//! the pointer, a drag moves it with the pointer; a right click opens the planet view, or closes it once open. While
//! the planet view is up (on its way too) a left click does nothing. Its marks are `minimap_marks`'.

use crate::camera::CameraRig;
use crate::units::PLAYER;
use crate::world::{CurrentMap, GroundTheme};
use bevy::prelude::*;
use bevy::ui::RelativeCursorPosition;
use game_core::fog::Fog;
use game_core::shading::CellShading;
use game_core::terrain::{Heightmap, SEA_LEVEL};
use pop3_format::theme::{BIGFADE_ROWS, Theme};

/// The image's pixels per layout unit of the window: 2, so a cell is about two pixels wide.
const SUPERSAMPLE: usize = 2;
/// An unexplored cell under fog.
const HIDDEN: [u8; 3] = [6, 6, 8];
/// The bigfade column of the flat sea.
const SEA_COLUMN: u8 = 64;

/// The minimap's image node (`spawn`), filled by `draw`.
#[derive(Component)]
pub struct Minimap;

/// The window over it, `WINDOW` layout units, that takes the clicks.
#[derive(Component)]
pub struct MinimapWindow;

/// The window's size in layout units.
pub const WINDOW: (usize, usize) = (100, 96);

/// Whether `at` (window shares, as `View::point_at`) is inside the round window: radius min(w, h) / 2 - 2 units.
pub fn in_circle(at: Vec2) -> bool {
    let (w, h) = (WINDOW.0 as f32, WINDOW.1 as f32);
    let r = w.min(h) / 2.0 - 2.0;
    (at * Vec2::new(w, h)).length_squared() <= r * r
}

/// `(x, z)`'s colour: a sea point flat sea, land by height and slope light, near-black when `hidden`.
pub fn cell_colour(
    theme: &Theme,
    terrain: &Heightmap,
    shading: &CellShading,
    hidden: bool,
    (x, z): (i32, i32),
) -> [u8; 3] {
    if hidden {
        return HIDDEN;
    }
    match terrain.get(x, z) {
        SEA_LEVEL => theme.shade(120, SEA_COLUMN),
        h => theme.shade(
            (h as usize + 140).min(BIGFADE_ROWS - 1),
            shading.light(x, z),
        ),
    }
}

/// Every cell's colour, row by row (rebuilt when the terrain or what is explored changes).
pub fn base(
    theme: &Theme,
    terrain: &Heightmap,
    shading: &CellShading,
    fog: Option<&Fog>,
) -> Vec<[u8; 3]> {
    let s = terrain.size() as i32;
    (0..s * s)
        .map(|i| (i % s, i / s))
        .map(|c| {
            cell_colour(
                theme,
                terrain,
                shading,
                fog.is_some_and(|f| f.hides(PLAYER, c)),
                c,
            )
        })
        .collect()
}

/// What the window shows: centred on `focus`, `forward` up, `right` right, `cells` across it (x, y).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    pub focus: Vec2,
    pub forward: Vec2,
    pub right: Vec2,
    pub cells: Vec2,
}

impl View {
    /// `size`-cell map seen from `rig`: 5/6 of the map across both ways, as the original.
    pub fn of(rig: &CameraRig, size: usize) -> Self {
        View {
            focus: rig.focus,
            forward: rig.forward(),
            right: rig.right(),
            cells: Vec2::splat(size as f32 * 5.0 / 6.0),
        }
    }

    /// The map point at `at` in the window, (-0.5, -0.5) its top left corner, (0.5, 0.5) its bottom right.
    pub fn point_at(&self, at: Vec2) -> Vec2 {
        let d = at * self.cells;
        self.focus + self.right * d.x - self.forward * d.y
    }

    /// The window share (as `point_at`) of map point `p`, the short way round the torus: `point_at`'s inverse.
    pub fn window_at(&self, p: Vec2) -> Vec2 {
        let d = crate::camera::torus_delta(self.focus, p);
        Vec2::new(
            d.dot(self.right) / self.cells.x,
            -d.dot(self.forward) / self.cells.y,
        )
    }

    /// The camera move, (forward, right) in cells, that brings the point at `at` to the centre.
    pub fn steps(&self, at: Vec2) -> (f32, f32) {
        (-at.y * self.cells.y, at.x * self.cells.x)
    }
}

/// The window's `w` x `h` pixels as RGBA, each the nearest point's colour of `base` (a `size`-cell map); outside
/// the round window see-through (the original's frame covers it; our own panel shows the circle).
pub fn draw_view(base: &[[u8; 3]], size: usize, view: &View, (w, h): (usize, usize)) -> Vec<u8> {
    let s = size as i32;
    let mut px = Vec::with_capacity(w * h * 4);
    for j in 0..h {
        for i in 0..w {
            let at = Vec2::new(
                (i as f32 + 0.5) / w as f32 - 0.5,
                (j as f32 + 0.5) / h as f32 - 0.5,
            );
            let p = (view.point_at(at) + 0.5).floor();
            let [r, g, b] =
                base[((p.y as i32).rem_euclid(s) * s + (p.x as i32).rem_euclid(s)) as usize];
            px.extend_from_slice(&[r, g, b, if in_circle(at) { 255 } else { 0 }]);
        }
    }
    px
}

/// A node filling its parent.
pub fn full() -> Node {
    Node {
        position_type: PositionType::Absolute,
        left: px(0),
        top: px(0),
        width: percent(100),
        height: percent(100),
        ..default()
    }
}

/// The image node for the window, filling its parent (the globe, `WINDOW` in proportion).
pub fn spawn(images: &mut Assets<Image>) -> impl Bundle {
    let (pw, ph) = (WINDOW.0 * SUPERSAMPLE, WINDOW.1 * SUPERSAMPLE);
    let image = images.add(crate::tooltip::pixel_image(pw, ph, vec![0; pw * ph * 4]));
    (
        Minimap,
        super::original_panel::stretched(image),
        full(),
        Pickable::IGNORE,
    )
}

pub struct MinimapPlugin;

impl Plugin for MinimapPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            (
                clicks.in_set(crate::menu::Gameplay),
                draw.after(crate::units::SimStep),
            )
                .chain(),
        );
    }
}

/// What a click on the minimap does (rev/ui.md "Minimap and planet view").
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Click {
    /// The left button: the camera to the point (or following a drag).
    Move,
    /// A right click in the circle: the planet view opens, or closes once open.
    Globe,
    Nothing,
}

/// The minimap's click: `globe` the planet view up or on its way, `left` the left button held, `right` a right
/// press, `in_circle` the pointer over the round window.
pub fn click(globe: bool, left: bool, right: bool, in_circle: bool) -> Click {
    match (right && in_circle, left && !globe) {
        (true, _) => Click::Globe,
        (false, true) => Click::Move,
        _ => Click::Nothing,
    }
}

/// A left click in the circle brings the point under the pointer to the centre; held, the camera follows the
/// pointer's moves. A right click there opens or closes the planet view.
fn clicks(
    q: Query<&RelativeCursorPosition, With<MinimapWindow>>,
    buttons: Res<ButtonInput<MouseButton>>,
    map: Res<CurrentMap>,
    mut rig: ResMut<CameraRig>,
    mut held: Local<Option<Vec2>>,
    mut sound: MessageWriter<crate::audio::PlaySound>,
) {
    let Ok(cursor) = q.single() else { return };
    let at = cursor.normalized;
    let over = cursor.cursor_over && at.is_some_and(in_circle);
    match click(
        rig.globe.is_some(),
        buttons.pressed(MouseButton::Left),
        buttons.just_pressed(MouseButton::Right),
        over,
    ) {
        Click::Globe => {
            *held = None;
            rig.toggle_globe(false);
            return;
        }
        Click::Nothing => {
            *held = None;
            return;
        }
        Click::Move => {}
    }
    if !buttons.pressed(MouseButton::Left) {
        *held = None;
        return;
    }
    let Some(at) = at else { return };
    let view = View::of(&rig, map.0.terrain.size());
    let from = match *held {
        Some(from) => from,
        None if buttons.just_pressed(MouseButton::Left) && cursor.cursor_over && in_circle(at) => {
            sound.write(crate::audio::PlaySound::flat(
                crate::audio::SoundCue::CameraJump,
            ));
            Vec2::ZERO
        }
        None => return,
    };
    let (forward, right) = view.steps(at - from);
    rig.move_by(forward, right);
    *held = Some(at);
}

/// What the cached colours were made from: the terrain's revision, the tick (exploring), the theme.
type BaseKey = (u32, u32, usize);

/// The terrain, then the marks (`minimap_marks`), redrawn when the view, the terrain or the tick changes.
fn draw(
    map: Res<CurrentMap>,
    rig: Res<CameraRig>,
    theme: Res<GroundTheme>,
    mut cache: Local<Option<(BaseKey, Vec<[u8; 3]>)>>,
    mut last: Local<Option<(BaseKey, u32, View)>>,
    q: Query<&ImageNode, With<Minimap>>,
    mut images: ResMut<Assets<Image>>,
) {
    let Some(t) = theme.0.as_ref() else { return };
    let Ok(node) = q.single() else { return };
    let m = &map.0;
    let tick = if m.fog.is_some() { m.now.to_wire() } else { 0 };
    let key = (m.terrain.revision(), tick, std::ptr::from_ref(t) as usize);
    let fresh = theme.is_changed() || cache.as_ref().is_none_or(|(k, _)| *k != key);
    if fresh {
        *cache = Some((key, base(t, &m.terrain, &m.shading, m.fog.as_ref())));
    }
    let view = View::of(&rig, m.terrain.size());
    let turn = m.now.to_wire();
    if !fresh && *last == Some((key, turn, view)) {
        return;
    }
    *last = Some((key, turn, view));
    let Some((w, h)) = images
        .get(&node.image)
        .map(|i| (i.width() as usize, i.height() as usize))
    else {
        return;
    };
    let mut px = draw_view(&cache.as_ref().unwrap().1, m.terrain.size(), &view, (w, h));
    let dots = super::minimap_marks::dots(m, PLAYER, turn);
    let mut canvas = super::minimap_marks::Canvas {
        px: &mut px,
        w,
        h,
        k: w as f32 / WINDOW.0 as f32,
    };
    super::minimap_marks::paint(&mut canvas, &view, &dots, PLAYER);
    // Sent to the GPU again only when it looks different: nobody may have moved this turn.
    let same = |i: &Image| i.data.as_ref() == Some(&px);
    if !images.get(&node.image).is_some_and(same)
        && let Some(mut image) = images.get_mut(&node.image)
    {
        image.data = Some(px);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_globe_takes_right_clicks_and_ignores_left_ones() {
        assert_eq!(click(false, true, false, true), Click::Move);
        assert_eq!(
            click(true, true, false, true),
            Click::Nothing,
            "not clickable while the planet view is open"
        );
        assert_eq!(
            click(false, false, true, true),
            Click::Globe,
            "a right click opens it"
        );
        assert_eq!(
            click(true, false, true, true),
            Click::Globe,
            "and closes it"
        );
        assert_eq!(
            click(false, false, true, false),
            Click::Nothing,
            "outside the circle"
        );
        assert_eq!(click(false, false, false, false), Click::Nothing);
    }

    fn view(yaw_quarter: bool) -> View {
        let (forward, right) = if yaw_quarter {
            (Vec2::X, Vec2::Y)
        } else {
            (Vec2::Y, -Vec2::X)
        };
        View {
            focus: Vec2::new(10.0, 20.0),
            forward,
            right,
            cells: Vec2::splat(100.0),
        }
    }

    #[test]
    fn the_centre_is_the_focus_and_up_is_forward() {
        let v = view(false);
        assert_eq!(v.point_at(Vec2::ZERO), v.focus);
        assert_eq!(
            v.point_at(Vec2::new(0.0, -0.5)),
            v.focus + Vec2::Y * 50.0,
            "top: 50 cells ahead"
        );
        assert_eq!(
            v.point_at(Vec2::new(0.5, 0.0)),
            v.focus - Vec2::X * 50.0,
            "right: the camera's right"
        );
        assert_eq!(
            view(true).point_at(Vec2::new(0.0, -0.5)),
            Vec2::new(60.0, 20.0),
            "turned: still forward"
        );
    }

    #[test]
    fn a_click_brings_the_point_under_it_to_the_centre() {
        let v = view(true);
        let at = Vec2::new(0.1, -0.2);
        let (forward, right) = v.steps(at);
        assert_eq!(
            v.focus + v.forward * forward + v.right * right,
            v.point_at(at)
        );
    }

    #[test]
    fn only_the_round_window_takes_clicks() {
        assert!(in_circle(Vec2::ZERO) && in_circle(Vec2::new(0.45, 0.0)));
        assert!(!in_circle(Vec2::new(0.45, 0.45)), "a corner of the rock");
    }

    #[test]
    fn five_sixths_of_the_map_across() {
        let rig = CameraRig::default();
        assert!((View::of(&rig, 128).cells.x - 106.666).abs() < 0.01);
    }

    #[test]
    fn pixels_wrap_round_the_map() {
        let size = 4;
        let base: Vec<[u8; 3]> = (0..16).map(|i| [i as u8, 0, 0]).collect();
        let v = View {
            focus: Vec2::ZERO,
            forward: -Vec2::Y,
            right: Vec2::X,
            cells: Vec2::splat(4.0),
        };
        let px = draw_view(&base, size, &v, (4, 4));
        let reds: Vec<u8> = px.chunks(4).map(|p| p[0]).collect();
        assert_eq!(
            &reds[..4],
            &[15, 12, 13, 14],
            "top row: z -1.5 -> -1 (3), x -1.5.. -> 3, 0, 1, 2"
        );
    }

    #[test]
    fn sea_land_and_hidden_cells() {
        let theme = crate::procedural_theme::generate(1, Default::default());
        let mut terrain = Heightmap::new(4);
        terrain.set(1, 0, 300);
        let shading = CellShading::new(4, Default::default());
        assert_eq!(
            cell_colour(&theme, &terrain, &shading, false, (0, 0)),
            theme.shade(120, SEA_COLUMN)
        );
        assert_eq!(
            cell_colour(&theme, &terrain, &shading, false, (1, 0)),
            theme.shade(440, shading.light(1, 0))
        );
        assert_eq!(
            cell_colour(&theme, &terrain, &shading, true, (1, 0)),
            HIDDEN
        );
    }
}
