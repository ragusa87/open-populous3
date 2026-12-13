//! The planet view's starfield (rev/ui.md "Minimap and planet view" "What the globe shows"): 1000 fixed
//! points from seed 123456789 in 8 whites, greys and blues, in 16 layers that scroll at 1/8 to 1/2 of the globe's
//! spin, on black. One mesh of squares one screen pixel each (the original's, rev/ui.md "Planet view, dialog and
//! panel details" live look: so sparser on a bigger screen), a child of the game camera far behind the planet, on
//! `STARS_LAYER` (seen only in the planet view).

use super::STARS_LAYER;
use crate::camera::{CameraRig, GameCamera};
use crate::world::CurrentMap;
use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::RenderLayers;
use bevy::light::NotShadowCaster;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use game_core::map::Lcg;

/// How many stars, their seed, their layers (the original's).
pub const COUNT: usize = 1000;
pub const SEED: u32 = 123_456_789;
pub const LAYERS: u32 = 16;
/// The 8 shades [ours: the original's palette entries are not used, only "whites, greys and blues"].
const SHADES: [[u8; 3]; 8] = [
    [255, 255, 255],
    [235, 235, 235],
    [200, 200, 205],
    [160, 160, 165],
    [120, 120, 128],
    [190, 205, 255],
    [150, 170, 240],
    [110, 130, 210],
];
/// From the eye, in front of the camera's far plane and behind the planet.
const DEPTH: f32 = 800.0;

/// One star: where on the screen (0..1 across and down), its layer and its shade.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Star {
    pub at: (f32, f32),
    pub layer: u32,
    pub rgb: [u8; 3],
}

/// The starfield, always the same.
pub fn field() -> Vec<Star> {
    let mut rng = Lcg(SEED);
    let mut unit = move || (rng.next_u32() & 0xFFFF) as f32 / 65536.0;
    (0..COUNT)
        .map(|_| {
            let at = (unit(), unit());
            let layer = (unit() * LAYERS as f32) as u32;
            let rgb = SHADES[(unit() * SHADES.len() as f32) as usize];
            Star { at, layer, rgb }
        })
        .collect()
}

/// A layer's share of the view's turn: 1/8 for layer 0 up to 1/2 for the last.
pub fn speed(layer: u32) -> f32 {
    0.125 + 0.375 * layer as f32 / (LAYERS - 1) as f32
}

/// Where `star` is on the screen once the view has turned by `turn` (screens across and down), wrapping.
pub fn scrolled(star: &Star, turn: Vec2) -> (f32, f32) {
    let s = speed(star.layer);
    (
        (star.at.0 - turn.x * s).rem_euclid(1.0),
        (star.at.1 - turn.y * s).rem_euclid(1.0),
    )
}

/// Half a star's side at the stars' depth, `height` its view's height there: one pixel of `lines` physical ones.
pub fn half_side(height: f32, lines: f32) -> f32 {
    height / lines.max(1.0) / 2.0
}

/// How far the globe has turned, in screens, the way its surface moves (north-up: the centre going north moves the
/// surface down) [ours: the original's scale is not traced; a whole map's turn is one screen].
pub fn turn(rig: &CameraRig, map_cells: f32) -> Vec2 {
    Vec2::new(rig.focus.x / map_cells, -rig.focus.y / map_cells)
}

#[derive(Component)]
struct Starfield;

fn draw(
    rig: Res<CameraRig>,
    map: Res<CurrentMap>,
    cams: Query<(Entity, &Camera, &Projection), With<GameCamera>>,
    shown: Query<&Mesh3d, With<Starfield>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    mut field_cache: Local<Vec<Star>>,
    mut commands: Commands,
) {
    if !rig.in_globe() {
        return;
    }
    let Some((cam_e, cam, Projection::Perspective(p))) = cams.iter().next() else {
        return;
    };
    let (Some(view), Some(lines)) = (
        cam.logical_viewport_size(),
        cam.physical_viewport_size().map(|s| s.y as f32),
    ) else {
        return;
    };
    if field_cache.is_empty() {
        *field_cache = field();
    }
    let h = 2.0 * DEPTH * (p.fov / 2.0).tan();
    let w = h * view.x / view.y;
    let half = half_side(h, lines);
    let turn = turn(&rig, map.0.terrain.size() as f32);
    let (mut pos, mut colours, mut idx) = (
        Vec::with_capacity(COUNT * 4),
        Vec::with_capacity(COUNT * 4),
        Vec::with_capacity(COUNT * 6),
    );
    for s in field_cache.iter() {
        let (u, v) = scrolled(s, turn);
        let (x, y) = ((u - 0.5) * w, (0.5 - v) * h);
        let c = Color::srgb_u8(s.rgb[0], s.rgb[1], s.rgb[2])
            .to_linear()
            .to_f32_array();
        let base = pos.len() as u32;
        for (dx, dy) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            pos.push([x + dx * half, y + dy * half, -DEPTH]);
            colours.push(c);
        }
        idx.extend([base, base + 1, base + 2, base, base + 2, base + 3]);
    }
    let mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colours)
    .with_inserted_indices(Indices::U32(idx));
    match shown.single() {
        Ok(handle) => {
            if let Some(mut m) = meshes.get_mut(&handle.0) {
                *m = mesh;
            }
        }
        Err(_) => {
            let material = mats.add(StandardMaterial {
                base_color: Color::WHITE,
                unlit: true,
                fog_enabled: false,
                cull_mode: None,
                ..default()
            });
            commands.spawn((
                Starfield,
                Mesh3d(meshes.add(mesh)),
                MeshMaterial3d(material),
                Transform::default(),
                NotShadowCaster,
                RenderLayers::layer(STARS_LAYER),
                ChildOf(cam_e),
            ));
        }
    }
}

pub(super) fn plugin(app: &mut App) {
    app.add_systems(
        PostUpdate,
        draw.before(bevy::transform::TransformSystems::Propagate),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_star_is_one_screen_pixel_whatever_the_resolution() {
        assert_eq!(half_side(480.0, 480.0), 0.5);
        assert_eq!(half_side(480.0, 1200.0), 0.2);
    }

    #[test]
    fn the_field_is_fixed_and_fills_the_screen() {
        let a = field();
        assert_eq!(a, field());
        assert_eq!(a.len(), COUNT);
        assert!(a.iter().all(|s| (0.0..1.0).contains(&s.at.0)
            && (0.0..1.0).contains(&s.at.1)
            && s.layer < LAYERS));
        let left = a.iter().filter(|s| s.at.0 < 0.5).count();
        assert!((400..600).contains(&left), "spread: {left}");
        assert!((0..LAYERS).all(|l| a.iter().any(|s| s.layer == l)));
    }

    #[test]
    fn the_stars_drift_with_the_globe_s_surface() {
        let star = Star {
            at: (0.5, 0.5),
            layer: 0,
            rgb: [0; 3],
        };
        let rig = |focus| {
            let mut r = CameraRig::default();
            r.focus = focus;
            r
        };
        let base = turn(&rig(Vec2::new(64.0, 64.0)), 128.0);
        let east = turn(&rig(Vec2::new(65.0, 64.0)), 128.0);
        let north = turn(&rig(Vec2::new(64.0, 65.0)), 128.0);
        assert!(
            scrolled(&star, east).0 < scrolled(&star, base).0,
            "going east, the surface and stars move left"
        );
        assert!(
            scrolled(&star, north).1 > scrolled(&star, base).1,
            "going north, they move down"
        );
    }

    #[test]
    fn far_layers_scroll_slower_and_wrap() {
        assert_eq!(speed(0), 0.125);
        assert_eq!(speed(LAYERS - 1), 0.5);
        let star = |layer| Star {
            at: (0.1, 0.5),
            layer,
            rgb: [0; 3],
        };
        let t = Vec2::new(0.4, 0.0);
        assert!((scrolled(&star(0), t).0 - 0.05).abs() < 1e-6);
        assert!(
            (scrolled(&star(LAYERS - 1), t).0 - 0.9).abs() < 1e-6,
            "wraps"
        );
    }
}
