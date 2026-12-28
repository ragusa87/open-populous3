//! The sky (rev/terrain.md "Sky (D3D)"), drawn over the whole view behind everything by `sky.wesl`: a backdrop fixed on
//! screen and two cloud layers that turn at half the camera's rate, slide as it moves and drift. It fades out to space
//! when zooming out to the planet, and dims over unexplored land (`fog::SkyDim`).

use crate::camera::{CameraRig, GROUND_VIEW, torus_delta};
use crate::units::SimClock;
use crate::world::{CurrentMap, LevelList};
use bevy::asset::{RenderAssetUsages, embedded_asset};
use bevy::camera::visibility::NoFrustumCulling;
use bevy::image::{
    CompressedImageFormats, ImageAddressMode, ImageFilterMode, ImageSampler,
    ImageSamplerDescriptor, ImageType,
};
use bevy::light::NotShadowCaster;
use bevy::mesh::PrimitiveTopology;
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, Extent3d, TextureDimension, TextureFormat};
use bevy::shader::ShaderRef;
use game_core::landscape::Landscape;
use pop3_format::Theme;
use pop3_format::theme::{Sky, SkyPictures};

const MAP: f32 = pop3_format::MAP_SIZE as f32;
/// The clouds' drift along the map's x and z, repeats a second: 2.125 and 1.125 map units a millisecond.
const DRIFT: Vec2 = Vec2::new(2125.0 / 65_536.0, 1125.0 / 65_536.0);
/// The row (of 480) the sky ends on, for a view as low as the original's nearest and as its default one.
const ROWS_LOW: (f32, f32) = (10.5 * std::f32::consts::PI / 180.0, 343.0);
const ROWS_DEFAULT: (f32, f32) = (GROUND_VIEW.0, 195.0);
/// Ours: a steeper view keeps this much, still seen at the sides of a wide window [the original's has none].
const FEWEST_ROWS: f32 = 120.0;
/// Our own sky's colours: the backdrop from the top of the screen to the horizon, and what the clouds' white becomes.
struct SkyColours {
    zenith: [u8; 3],
    haze: [u8; 3],
    clouds: [u8; 3],
}

fn colours(landscape: Landscape) -> SkyColours {
    let (zenith, haze, clouds) = match landscape {
        Landscape::Meadow => ([58, 112, 196], [176, 208, 236], [255, 255, 255]),
        Landscape::Jungle => ([62, 128, 158], [186, 214, 198], [236, 246, 232]),
        Landscape::Desert => ([72, 130, 190], [240, 214, 170], [255, 240, 214]),
        Landscape::Snow => ([112, 146, 184], [220, 230, 240], [240, 246, 255]),
        Landscape::Highland => ([84, 98, 120], [172, 180, 188], [196, 202, 212]),
        Landscape::Lava => ([150, 58, 18], [244, 140, 48], [66, 46, 44]),
    };
    SkyColours {
        zenith,
        haze,
        clouds,
    }
}

/// Our cloud layers (`tools/generate_clouds.py`).
const NEAR_CLOUDS: &[u8] = include_bytes!("../../../assets/sky/clouds_near.png");
const FAR_CLOUDS: &[u8] = include_bytes!("../../../assets/sky/clouds_far.png");

/// Where the clouds are: their turn (radians, positive with the camera turning right) and slide (texture repeats).
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct CloudMotion {
    turn: f32,
    slide: Vec2,
}

/// How the camera went from one frame to the next: over the map (cells), and right (radians).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Moved {
    over: Vec2,
    turned: f32,
}

impl CloudMotion {
    /// The clouds after a frame of `secs`, for a camera whose ground-plane right and forward were `right`, `forward`. One
    /// repeat goes by over the whole map.
    fn after(self, moved: Moved, (right, forward): (Vec2, Vec2), secs: f32) -> Self {
        let past = DRIFT * secs - moved.over / MAP;
        let (u, v) = (past.dot(right), past.dot(forward));
        let (sin, cos) = self.turn.sin_cos();
        CloudMotion {
            turn: (self.turn + moved.turned / 2.0).rem_euclid(std::f32::consts::TAU),
            slide: (self.slide + Vec2::new(u * cos + v * sin, v * cos - u * sin))
                .rem_euclid(Vec2::ONE),
        }
    }
}

/// How far right (radians) a camera turned between two of its ground-plane directions.
fn turned_right(from: (Vec2, Vec2), forward: Vec2) -> f32 {
    forward.dot(from.0).atan2(forward.dot(from.1))
}

/// The row the sky ends on at `pitch`: the original's two traced presets, and the line through them.
fn sky_rows(pitch: f32) -> f32 {
    let slope = (ROWS_DEFAULT.1 - ROWS_LOW.1) / (ROWS_DEFAULT.0 - ROWS_LOW.0);
    (ROWS_LOW.1 + (pitch - ROWS_LOW.0) * slope).clamp(FEWEST_ROWS, ROWS_LOW.1)
}

#[derive(Asset, TypePath, AsBindGroup, Clone)]
struct SkyMaterial {
    #[uniform(0)]
    motion: Vec4,
    #[uniform(1)]
    look: Vec4,
    #[uniform(2)]
    space: Vec4,
    #[texture(3)]
    #[sampler(4)]
    backdrop: Handle<Image>,
    #[texture(5)]
    near: Handle<Image>,
    #[texture(6)]
    #[sampler(7)]
    far: Handle<Image>,
}

impl Material for SkyMaterial {
    fn vertex_shader() -> ShaderRef {
        "embedded://game_client/sky.wesl".into()
    }

    fn fragment_shader() -> ShaderRef {
        "embedded://game_client/sky.wesl".into()
    }
}

#[derive(Component)]
struct SkyView;

pub struct SkyPlugin;

impl Plugin for SkyPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "sky.wesl");
        app.add_plugins(MaterialPlugin::<SkyMaterial>::default())
            .init_resource::<CloudMotion>()
            .add_systems(Update, respawn_sky)
            .add_systems(PostUpdate, (move_clouds, show_sky).chain());
    }
}

fn sampler(address: ImageAddressMode) -> ImageSampler {
    ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: address,
        address_mode_v: address,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        ..default()
    })
}

/// RGBA pixels as a picture whose colours the shader reads as they are.
fn picture(width: u32, height: u32, rgba: Vec<u8>, address: ImageAddressMode) -> Image {
    let mut image = Image::new(
        Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        rgba,
        TextureFormat::Rgba8Unorm,
        RenderAssetUsages::default(),
    );
    image.sampler = sampler(address);
    image
}

fn decoded(png: &[u8], address: ImageAddressMode) -> Option<Image> {
    Image::from_buffer(
        png,
        ImageType::Extension("png"),
        CompressedImageFormats::NONE,
        false,
        sampler(address),
        RenderAssetUsages::default(),
    )
    .map_err(|e| warn!("sky picture: {e}"))
    .ok()
}

/// What the sky is drawn from; `single`: the near layer alone, opaque.
struct Pictures {
    backdrop: Image,
    near: Image,
    far: Image,
    single: bool,
}

fn no_clouds() -> Image {
    picture(1, 1, vec![0; 4], ImageAddressMode::Repeat)
}

/// Our own backdrop, from the zenith's colour to the haze at the horizon.
fn own_backdrop(sky: &SkyColours) -> Image {
    const ROWS: u32 = 128;
    let rgba = (0..ROWS)
        .flat_map(|row| {
            let t = (row as f32 / (ROWS - 1) as f32).powf(1.4);
            let (from, to) = (sky.zenith.map(f32::from), sky.haze.map(f32::from));
            let c = |k: usize| (from[k] + (to[k] - from[k]) * t).round() as u8;
            [c(0), c(1), c(2), 255]
        })
        .collect();
    picture(1, ROWS, rgba, ImageAddressMode::ClampToEdge)
}

/// RGBA pixels with their white turned to `white`, their transparency kept.
fn tint(rgba: &mut [u8], white: [u8; 3]) {
    for pixel in rgba.as_chunks_mut::<4>().0 {
        for (c, w) in pixel.iter_mut().zip(white) {
            *c = (*c as u16 * w as u16 / 255) as u8;
        }
    }
}

fn own_pictures(landscape: Landscape) -> Pictures {
    let sky = colours(landscape);
    let clouds = |png| {
        let mut image = decoded(png, ImageAddressMode::Repeat).unwrap_or_else(no_clouds);
        if let Some(data) = &mut image.data {
            tint(data, sky.clouds);
        }
        image
    };
    Pictures {
        backdrop: own_backdrop(&sky),
        near: clouds(NEAR_CLOUDS),
        far: clouds(FAR_CLOUDS),
        single: false,
    }
}

/// The install's three pictures for `theme`, else its older single layer.
fn original_pictures(levels: &LevelList, theme: u8) -> Option<Pictures> {
    if let Some(files) = SkyPictures::load(&levels.data_dir, theme) {
        return Some(Pictures {
            backdrop: decoded(&files.backdrop, ImageAddressMode::ClampToEdge)?,
            near: decoded(&files.near, ImageAddressMode::Repeat)?,
            far: decoded(&files.far, ImageAddressMode::Repeat)?,
            single: false,
        });
    }
    let palette = Theme::load(&levels.data_dir, theme)
        .map_err(|e| warn!("sky theme {theme}: {e}"))
        .ok()?
        .palette;
    let sky = Sky::load(&levels.data_dir, theme, &palette)
        .map_err(|e| warn!("sky {theme}: {e}"))
        .ok()?;
    Some(Pictures {
        backdrop: own_backdrop(&colours(Landscape::default())),
        near: picture(
            sky.width as u32,
            sky.height as u32,
            sky_pixels(&sky),
            ImageAddressMode::Repeat,
        ),
        far: no_clouds(),
        single: true,
    })
}

/// RGBA8 pixels of a sky, opaque.
pub fn sky_pixels(sky: &Sky) -> Vec<u8> {
    sky.rgb
        .iter()
        .flat_map(|&[r, g, b]| [r, g, b, 255])
        .collect()
}

fn respawn_sky(
    mut commands: Commands,
    map: Res<CurrentMap>,
    levels: Res<LevelList>,
    existing: Query<Entity, With<SkyView>>,
    mut images: ResMut<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<SkyMaterial>>,
    mut drawn: Local<Option<(Option<u8>, Landscape, bool)>>,
) {
    let key = (map.0.theme, map.0.landscape, levels.original_art);
    if *drawn == Some(key) {
        return;
    }
    *drawn = Some(key);
    for e in &existing {
        commands.entity(e).despawn();
    }
    let p = map
        .0
        .theme
        .filter(|_| levels.original_art)
        .and_then(|t| original_pictures(&levels, t))
        .unwrap_or_else(|| own_pictures(map.0.landscape));
    // One triangle over the whole view, already where it shows.
    let screen = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(
        Mesh::ATTRIBUTE_POSITION,
        vec![[-1.0, -1.0, 0.0], [3.0, -1.0, 0.0], [-1.0, 3.0, 0.0]],
    );
    commands.spawn((
        SkyView,
        Mesh3d(meshes.add(screen)),
        MeshMaterial3d(mats.add(SkyMaterial {
            motion: Vec4::ZERO,
            look: Vec4::new(ROWS_DEFAULT.1, 0.0, 1.0, p.single as u8 as f32),
            space: Vec4::ZERO,
            backdrop: images.add(p.backdrop),
            near: images.add(p.near),
            far: images.add(p.far),
        })),
        NoFrustumCulling,
        NotShadowCaster,
        Transform::default(),
    ));
}

/// The camera of the last frame.
#[derive(Clone, Copy)]
struct Before {
    focus: Vec2,
    axes: (Vec2, Vec2),
    game: u32,
}

/// Adds up the camera's moves, as the original does: where the clouds are depends on the way taken, not only on where the
/// camera is. The drift follows the real clock, also as the original: it goes on while paused.
fn move_clouds(
    rig: Res<CameraRig>,
    time: Res<Time>,
    clock: Res<SimClock>,
    mut clouds: ResMut<CloudMotion>,
    mut before: Local<Option<Before>>,
) {
    let axes = (rig.right(), rig.forward());
    let this = Before {
        focus: rig.focus,
        axes,
        game: clock.game,
    };
    let Some(was) = before.replace(this).filter(|b| b.game == clock.game) else {
        return;
    };
    let moved = Moved {
        over: torus_delta(was.focus, rig.focus),
        turned: turned_right(was.axes, axes.1),
    };
    let next = clouds.after(moved, was.axes, time.delta_secs());
    clouds.set_if_neq(next);
}

fn show_sky(
    rig: Res<CameraRig>,
    clouds: Res<CloudMotion>,
    dim: Res<crate::fog::SkyDim>,
    clear: Res<ClearColor>,
    mut views: Query<(&mut Visibility, &MeshMaterial3d<SkyMaterial>), With<SkyView>>,
    mut mats: ResMut<Assets<SkyMaterial>>,
) {
    let left = if rig.in_globe() {
        0.0
    } else {
        1.0 - crate::camera::space_fade(rig.pitch)
    };
    let (sin, cos) = clouds.turn.sin_cos();
    let motion = Vec4::new(cos, sin, clouds.slide.x, clouds.slide.y);
    for (mut vis, material) in &mut views {
        vis.set_if_neq(if left > 0.0 {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
        let Some(m) = mats.get(&material.0) else {
            continue;
        };
        let look = Vec4::new(sky_rows(rig.pitch), left, dim.0 as f32 / 16.0, m.look.w);
        let space = clear.0.to_srgba().to_vec4();
        if (m.motion, m.look, m.space) != (motion, look, space)
            && let Some(mut m) = mats.get_mut(&material.0)
        {
            (m.motion, m.look, m.space) = (motion, look, space);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::{FRAC_PI_2, PI};

    const NORTH: (Vec2, Vec2) = (Vec2::X, Vec2::NEG_Y);
    const STILL: Moved = Moved {
        over: Vec2::ZERO,
        turned: 0.0,
    };

    fn close(a: Vec2, b: Vec2) {
        let d = (a - b + Vec2::splat(0.5)).rem_euclid(Vec2::ONE) - Vec2::splat(0.5);
        assert!(d.length() < 1e-4, "{a} is not {b}");
    }

    #[test]
    fn they_turn_half_as_much_as_the_camera() {
        let turned = Moved {
            turned: FRAC_PI_2,
            ..STILL
        };
        let clouds = CloudMotion::default().after(turned, NORTH, 0.0);
        assert!((clouds.turn - FRAC_PI_2 / 2.0).abs() < 1e-6);
        assert!(
            (turned_right(NORTH, Vec2::X) - FRAC_PI_2).abs() < 1e-6,
            "right"
        );
        assert!(
            (turned_right(NORTH, Vec2::NEG_X) + FRAC_PI_2).abs() < 1e-6,
            "left"
        );
    }

    #[test]
    fn one_repeat_goes_by_over_the_whole_map() {
        let quarter = Moved {
            over: NORTH.1 * MAP / 4.0,
            ..STILL
        };
        let clouds = CloudMotion::default().after(quarter, NORTH, 0.0);
        close(clouds.slide, Vec2::new(0.0, -0.25));
        close(
            (0..3)
                .fold(clouds, |c, _| c.after(quarter, NORTH, 0.0))
                .slide,
            Vec2::ZERO,
        );
    }

    /// `u` grows to the left of the screen: what is over the camera's right comes closer to it going right.
    #[test]
    fn going_right_slides_them_left() {
        let right = Moved {
            over: NORTH.0 * MAP / 8.0,
            ..STILL
        };
        let clouds = CloudMotion::default().after(right, NORTH, 0.0);
        close(clouds.slide, Vec2::new(-0.125, 0.0));
    }

    #[test]
    fn a_turned_sky_slides_along_its_own_axes() {
        let half = CloudMotion {
            turn: PI,
            slide: Vec2::ZERO,
        };
        let ahead = Moved {
            over: NORTH.1 * MAP / 8.0,
            ..STILL
        };
        close(half.after(ahead, NORTH, 0.0).slide, Vec2::new(0.0, 0.125));
    }

    #[test]
    fn they_drift_with_a_still_camera() {
        let start = CloudMotion::default();
        close(
            start.after(STILL, NORTH, 1.0).slide,
            Vec2::new(DRIFT.x, -DRIFT.y),
        );
        let along_x = start.after(STILL, NORTH, 65_536.0 / 2125.0).slide.x;
        close(Vec2::new(along_x, 0.0), Vec2::ZERO);
    }

    #[test]
    fn the_sky_ends_where_the_original_s_does() {
        assert!((sky_rows(GROUND_VIEW.0) - 195.0).abs() < 0.01);
        assert!((sky_rows(ROWS_LOW.0) - 343.0).abs() < 0.01);
        assert_eq!(sky_rows(1.5), FEWEST_ROWS);
    }

    /// Across the edges the pixels differ no more than between two neighbouring lines inside.
    #[test]
    fn our_clouds_tile_on_all_four_sides() {
        for png in [NEAR_CLOUDS, FAR_CLOUDS] {
            let image = decoded(png, ImageAddressMode::Repeat).unwrap();
            let (n, data) = (image.width() as usize, image.data.unwrap());
            assert_eq!(data.len(), n * n * 4, "square, RGBA");
            let alpha = |x: usize, y: usize| data[(y % n * n + x % n) * 4 + 3] as i64;
            let step = |k: usize, down: bool| -> i64 {
                (0..n)
                    .map(|i| match down {
                        true => alpha(i, k) - alpha(i, k + 1),
                        false => alpha(k, i) - alpha(k + 1, i),
                    })
                    .map(i64::abs)
                    .sum()
            };
            for down in [true, false] {
                let inside = (0..n - 1).map(|k| step(k, down)).max().unwrap();
                assert!(step(n - 1, down) <= inside, "a seam, down: {down}");
            }
        }
    }

    #[test]
    fn a_tint_colours_the_clouds_and_keeps_their_edges() {
        let mut px = vec![255, 255, 255, 40, 100, 100, 100, 255];
        tint(&mut px, [255, 128, 0]);
        assert_eq!(px, vec![255, 128, 0, 40, 100, 50, 0, 255]);
    }

    #[test]
    fn sky_pixels_are_opaque_rgba() {
        let sky = Sky {
            width: 2,
            height: 1,
            rgb: vec![[1, 2, 3], [4, 5, 6]],
        };
        assert_eq!(sky_pixels(&sky), vec![1, 2, 3, 255, 4, 5, 6, 255]);
    }
}
