//! The globe's own mesh (rev/ui.md "Minimap and planet view" "Planet view"): the 80 cells around the
//! globe centre drawn on a disc in screen space with the ground material (its colours, fog and the no-original
//! theme), smooth (no relief, no sea ripple), north-up. Its vertices are moved on the CPU every frame through
//! `projection::Disc` (the sphere) and `Disc::flat` (the morph's flat end), then into the game camera's own
//! space, in front of the stars, like the starfield. Each vertex carries its light (`vertex_light`), lit from the
//! upper right with a bright rim, as a vertex colour `ground.wesl` applies.
//!
//! [ours] Rings round the centre rather than the original's 4-cell square grid split finer at the rim and the
//! centre: the rim comes out round and the cells stay small where the projection squeezes them (a ring is never
//! more than `MAX_STEP_CELLS` deep in cells nor `MAX_STEP_SCREEN` of the radius on screen).

use super::GLOBE_LAYER;
use super::globe::Globe;
use super::projection::{Disc, HEMISPHERE, SHADE_NEUTRAL, offset, tint};
use crate::camera::{CameraRig, GameCamera};
use crate::ground_material::GroundMaterial;
use crate::world::{CurrentMap, TerrainMaterial};
use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::RenderLayers;
use bevy::light::NotShadowCaster;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;

/// A ring is at most this many cells deeper than the one inside it.
pub const MAX_STEP_CELLS: f32 = 2.0;
/// ... and at most this share of the disc's radius further out on screen.
pub const MAX_STEP_SCREEN: f32 = 1.0 / 24.0;
/// Points round each ring: about 2 cells apart at the rim.
pub const SEGMENTS: u32 = 128;
/// From the eye, in front of the stars (`stars::DEPTH`, 800).
pub(super) const DEPTH: f32 = 400.0;

/// The distance from the centre (cells) at the screen radius `s` (a share of the disc's radius): `Disc::to_map`
/// along a ray, up to the rim (40 cells at 1).
pub fn cells_at(s: f32) -> f32 {
    if s <= 0.0 {
        return 0.0;
    }
    let s = s.min(1.0);
    HEMISPHERE * (1.0 - (1.0 - s * s).sqrt()) / s
}

/// The screen radius (share of the disc's) of `d` cells from the centre: `cells_at`'s inverse.
pub fn screen_at(d: f32) -> f32 {
    2.0 * HEMISPHERE * d / (d * d + HEMISPHERE * HEMISPHERE)
}

/// The rings' distances from the centre (cells), the centre first and the rim last.
pub fn rings() -> Vec<f32> {
    let mut out = vec![0.0];
    let mut d: f32 = 0.0;
    while d < HEMISPHERE {
        d = (d + MAX_STEP_CELLS)
            .min(cells_at(screen_at(d) + MAX_STEP_SCREEN))
            .min(HEMISPHERE);
        out.push(d);
    }
    out
}

/// The mesh's map offsets (cells from the centre, +y the map's +z) and its triangles: the centre, then each ring's
/// `SEGMENTS` points from east anticlockwise as seen from above.
#[derive(Clone, Debug, PartialEq)]
pub struct Grid {
    pub offsets: Vec<Vec2>,
    pub indices: Vec<u32>,
}

impl Grid {
    pub fn new() -> Self {
        let rings = rings();
        let mut offsets = vec![Vec2::ZERO];
        for &d in &rings[1..] {
            offsets.extend(
                (0..SEGMENTS).map(|i| {
                    Vec2::from_angle(i as f32 * std::f32::consts::TAU / SEGMENTS as f32) * d
                }),
            );
        }
        let at = |ring: usize, i: u32| {
            if ring == 0 {
                0
            } else {
                1 + (ring as u32 - 1) * SEGMENTS + i % SEGMENTS
            }
        };
        let mut indices = Vec::new();
        for ring in 1..rings.len() {
            for i in 0..SEGMENTS {
                let (a, b) = (at(ring, i), at(ring, i + 1));
                if ring == 1 {
                    indices.extend([0, a, b]);
                } else {
                    let (c, e) = (at(ring - 1, i), at(ring - 1, i + 1));
                    indices.extend([c, a, b, c, b, e]);
                }
            }
        }
        Grid { offsets, indices }
    }
}

/// A vertex's window point (pixels, y down): on the sphere at `flatness` 0, on the flat end at 1.
pub fn screen_point(disc: &Disc, d: Vec2, flatness: f32, flat_px: f32) -> Vec2 {
    let sphere = disc.centre
        + Vec2::new(d.x, -d.y)
            * (screen_at(d.length()) * disc.radius / d.length().max(f32::EPSILON));
    super::projection::morph(sphere, disc.flat(d, flat_px), flatness)
}

/// A window point (pixels, y down) in the camera's own space, `depth` in front of it, for a perspective camera of
/// vertical field of view `fov` over a viewport of `view` pixels.
pub fn in_camera(p: Vec2, view: Vec2, fov: f32, depth: f32) -> Vec3 {
    let h = 2.0 * depth * (fov / 2.0).tan();
    let w = h * view.x / view.y;
    Vec3::new((p.x / view.x - 0.5) * w, (0.5 - p.y / view.y) * h, -depth)
}

/// The ground material as the globe draws it: the terrain's, without the sea's vertex ripple and the dev grid.
pub fn globe_material(terrain: &GroundMaterial) -> GroundMaterial {
    let mut m = terrain.clone();
    crate::ground_material::set_height_scale(&mut m, 0.0);
    m.params.y = 0.0;
    m.highlight = Vec4::ZERO;
    m
}

#[derive(Component)]
struct GlobeMesh;

#[derive(Resource)]
struct GlobeMaterial(Handle<GroundMaterial>);

/// Keeps the globe's material a copy of the terrain's (a new level, the fog, the sea's turn).
fn sync_material(
    terrain: Res<TerrainMaterial>,
    globe: Option<Res<GlobeMaterial>>,
    mut events: MessageReader<AssetEvent<GroundMaterial>>,
    mut mats: ResMut<Assets<GroundMaterial>>,
    mut commands: Commands,
) {
    let changed = events
        .read()
        .any(|e| e.is_added(&terrain.0) || e.is_modified(&terrain.0));
    let Some(source) = mats.get(&terrain.0).map(globe_material) else {
        return;
    };
    match globe {
        None => commands.insert_resource(GlobeMaterial(mats.add(source))),
        Some(g) if changed => {
            if let Some(mut m) = mats.get_mut(&g.0) {
                *m = source;
            }
        }
        Some(_) => {}
    }
}

#[allow(clippy::too_many_arguments)]
fn draw(
    rig: Res<CameraRig>,
    map: Res<CurrentMap>,
    panel: Res<crate::hud::PanelWidth>,
    material: Option<Res<GlobeMaterial>>,
    cams: Query<(Entity, &Camera, &Projection), With<GameCamera>>,
    mut shown: Query<(&Mesh3d, &mut Visibility), With<GlobeMesh>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut grid: Local<Option<Grid>>,
    mut commands: Commands,
) {
    let globe = rig.globe.as_ref().filter(|g| g.shown());
    let (Some(g), Some(material)) = (globe, material) else {
        for (_, mut vis) in &mut shown {
            vis.set_if_neq(Visibility::Hidden);
        }
        return;
    };
    let Some((cam_e, cam, Projection::Perspective(p))) = cams.iter().next() else {
        return;
    };
    let Some(view) = cam.logical_viewport_size() else {
        return;
    };
    let grid = grid.get_or_insert_with(Grid::new);
    let mesh = mesh(
        grid,
        g,
        &Disc::in_window(panel.0, view.x, view.y),
        rig.focus,
        map.0.terrain.size() as f32,
        |q| in_camera(q, view, p.fov, DEPTH),
    );
    match shown.single_mut() {
        Ok((handle, mut vis)) => {
            if let Some(mut m) = meshes.get_mut(&handle.0) {
                *m = mesh;
            }
            vis.set_if_neq(Visibility::Inherited);
        }
        Err(_) => {
            commands.spawn((
                GlobeMesh,
                Mesh3d(meshes.add(mesh)),
                MeshMaterial3d(material.0.clone()),
                Transform::default(),
                NotShadowCaster,
                RenderLayers::layer(GLOBE_LAYER),
                ChildOf(cam_e),
            ));
        }
    }
}

/// This frame's globe: its grid round `centre` (cells), placed by `place` from window pixels.
fn mesh(
    grid: &Grid,
    g: &Globe,
    disc: &Disc,
    centre: Vec2,
    map_cells: f32,
    place: impl Fn(Vec2) -> Vec3,
) -> Mesh {
    let (t, flat_px) = (g.flatness(), g.flat_px_per_cell());
    let positions: Vec<[f32; 3]> = grid
        .offsets
        .iter()
        .map(|&d| place(screen_point(disc, d, t, flat_px)).to_array())
        .collect();
    let uvs: Vec<[f32; 2]> = grid
        .offsets
        .iter()
        .map(|&d| ((centre + d) / map_cells).to_array())
        .collect();
    let colours: Vec<[f32; 4]> = grid
        .offsets
        .iter()
        .map(|&d| vertex_light(disc, d, t))
        .collect();
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colours)
    .with_inserted_attribute(
        Mesh::ATTRIBUTE_NORMAL,
        vec![[0.0, 0.0, 1.0]; grid.offsets.len()],
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
    .with_inserted_indices(Indices::U32(grid.indices.clone()))
}

/// A vertex's light as `ground.wesl` reads it (r multiply, g add: `projection::tint`), from where it is on the
/// sphere, fading to neutral towards the morph's flat end (`flatness` 1).
pub fn vertex_light(disc: &Disc, d: Vec2, flatness: f32) -> [f32; 4] {
    let on_sphere = disc.shade_at(screen_point(disc, d, 0.0, 0.0));
    let (mul, add) = tint(on_sphere + (SHADE_NEUTRAL - on_sphere) * flatness);
    [mul, add, 0.0, 1.0]
}

/// The map cell (absolute, wrapped) under window point `p`, if it is on the sphere.
pub fn cell_under(disc: &Disc, p: Vec2, centre: Vec2, map_cells: f32) -> Option<Vec2> {
    disc.to_map(p)
        .map(|d| (centre + d).rem_euclid(Vec2::splat(map_cells)))
}

/// Where a map cell lands on the globe (`flatness` and `flat_px` as `screen_point`), if on the near side.
pub fn screen_of(
    disc: &Disc,
    cell: Vec2,
    centre: Vec2,
    flatness: f32,
    flat_px: f32,
) -> Option<Vec2> {
    let d = offset(cell, centre);
    disc.to_screen(d)
        .map(|sphere| super::projection::morph(sphere, disc.flat(d, flat_px), flatness))
}

pub(super) fn plugin(app: &mut App) {
    app.add_systems(
        PostUpdate,
        (sync_material, draw)
            .chain()
            .before(bevy::transform::TransformSystems::Propagate),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    const DISC: Disc = Disc {
        centre: Vec2::new(740.0, 360.0),
        radius: 288.0,
    };

    #[test]
    fn rings_run_from_the_centre_to_the_rim_in_small_steps() {
        let r = rings();
        assert_eq!((r[0], *r.last().unwrap()), (0.0, HEMISPHERE));
        for w in r.windows(2) {
            assert!(w[1] > w[0]);
            assert!(w[1] - w[0] <= MAX_STEP_CELLS + 1e-4, "{w:?}");
            assert!(
                screen_at(w[1]) - screen_at(w[0]) <= MAX_STEP_SCREEN + 1e-4,
                "{w:?}"
            );
        }
        assert!(r.len() < 60, "{} rings", r.len());
    }

    #[test]
    fn cells_and_screen_radius_are_inverse() {
        for d in [0.5, 10.0, 25.0, 39.0, 40.0] {
            assert!((cells_at(screen_at(d)) - d).abs() < 1e-3, "{d}");
        }
        assert_eq!(screen_at(HEMISPHERE), 1.0);
    }

    #[test]
    fn the_grid_closes_every_ring() {
        let g = Grid::new();
        assert_eq!(
            g.offsets.len() as u32,
            1 + (rings().len() as u32 - 1) * SEGMENTS
        );
        assert!(g.indices.iter().all(|&i| (i as usize) < g.offsets.len()));
        assert_eq!(
            g.indices.len() as u32,
            3 * SEGMENTS * (2 * (rings().len() as u32 - 1) - 1)
        );
        let rim = g.offsets.last().unwrap().length();
        assert!((rim - HEMISPHERE).abs() < 1e-3);
    }

    #[test]
    fn the_sphere_end_matches_the_projection_and_reaches_the_rim() {
        let d = Vec2::new(12.0, -7.0);
        assert!((screen_point(&DISC, d, 0.0, 21.0) - DISC.to_screen(d).unwrap()).length() < 1e-3);
        let rim = screen_point(&DISC, Vec2::new(0.0, HEMISPHERE), 0.0, 21.0);
        assert!(
            (rim - (DISC.centre - Vec2::new(0.0, DISC.radius))).length() < 1e-3,
            "north on top: {rim}"
        );
        assert_eq!(screen_point(&DISC, Vec2::ZERO, 0.0, 21.0), DISC.centre);
        assert_eq!(screen_point(&DISC, d, 1.0, 21.0), DISC.flat(d, 21.0));
    }

    #[test]
    fn window_points_land_in_front_of_the_camera_where_the_lens_sees_them() {
        let (view, fov) = (Vec2::new(1280.0, 720.0), 0.8);
        assert_eq!(
            in_camera(view / 2.0, view, fov, 400.0),
            Vec3::new(0.0, 0.0, -400.0)
        );
        let top_right = in_camera(Vec2::new(1280.0, 0.0), view, fov, 400.0);
        assert!((top_right.y / 400.0 - (fov / 2.0).tan()).abs() < 1e-5);
        assert!((top_right.x / top_right.y - 1280.0 / 720.0).abs() < 1e-4);
    }

    #[test]
    fn the_light_is_on_the_sphere_and_fades_out_flat() {
        let [mul, add, ..] = vertex_light(&DISC, Vec2::ZERO, 0.0);
        assert_eq!(mul, 1.0);
        assert!(add > 0.0, "the centre's shade 52 has a highlight");
        let dark = vertex_light(&DISC, Vec2::new(-30.0, -30.0) / 1.5, 0.0);
        assert!(dark[0] < 1.0, "lower left in the shadow: {dark:?}");
        assert_eq!(
            vertex_light(&DISC, Vec2::new(-20.0, -20.0), 1.0),
            [tint(SHADE_NEUTRAL).0, 0.0, 0.0, 1.0]
        );
    }

    #[test]
    fn a_click_finds_its_cell_wrapped() {
        let east = DISC.to_screen(Vec2::new(10.0, 0.0)).unwrap();
        let cell = cell_under(&DISC, east, Vec2::new(250.0, 5.0), 256.0).unwrap();
        assert!((cell - Vec2::new(4.0, 5.0)).length() < 1e-3, "{cell}");
        assert_eq!(
            cell_under(
                &DISC,
                DISC.centre + Vec2::new(DISC.radius + 2.0, 0.0),
                Vec2::ZERO,
                256.0
            ),
            None
        );
        assert!(
            (screen_of(&DISC, Vec2::new(4.0, 5.0), Vec2::new(250.0, 5.0), 0.0, 21.0).unwrap()
                - east)
                .length()
                < 1e-3
        );
        assert_eq!(
            screen_of(
                &DISC,
                Vec2::new(50.0, 5.0),
                Vec2::new(250.0, 5.0),
                0.0,
                21.0
            ),
            None,
            "the far side"
        );
    }

    #[test]
    fn the_globe_material_drops_the_ripple_grid_and_highlight() {
        let mut images = Assets::<Image>::default();
        let mut terrain = crate::ground_material::placeholder(&mut images);
        terrain.params = Vec4::new(256.0, 1.0, 8.0, 17.0);
        terrain.highlight = Vec4::new(3.0, 4.0, 1.0, 0.0);
        let m = globe_material(&terrain);
        assert_eq!(
            (m.params, m.highlight, m.water_params.x),
            (Vec4::new(256.0, 0.0, 8.0, 17.0), Vec4::ZERO, 0.0)
        );
        assert_eq!(m.channels, terrain.channels);
    }
}
