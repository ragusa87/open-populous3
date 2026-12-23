//! The Angel of Death's own cast (`game_core::angel_of_death::Cast`, `EffectKind::AngelOfDeath`): an invisible
//! meteor falls from height 2048, 256 a turn, carrying a rigid globe of 42 glowing sparks (rev/angel-of-death.md
//! "Opening cast: the spark globe" [exe]): 6 rings of latitude of 7 sparks, radius 512 flattened to half in height,
//! turning 64/2048 a turn about the vertical. The turn after it lands (when the ripple starts) the meteor goes and
//! each spark flies off on its own random heading (96-223 a turn) and kick (256-383 up, 32 a turn of gravity), gone
//! once below the ground. The sparks outlive the cast effect, so each is its own entity timed from the cast's
//! start. The meteor itself has no sprite; the ripple is a real terrain change, drawn by the terrain mesh.

use crate::camera::{CameraRig, CurveParamsRes, GameCamera};
use crate::grounded::{Grounded, render_pos};
use crate::sim_time::{SimNow, seed};
use crate::units::toward_eye;
use crate::views::{WorldView, sync_views};
use crate::world::CurrentMap;
use bevy::ecs::system::SystemParamItem;
use bevy::prelude::*;
use game_core::angel_of_death::FALL_TICKS;
use game_core::effect::{Effect, EffectKind};
use game_core::id::Id;
use game_core::map::GameMap;
use game_core::time::{TICKS_PER_SECOND, Tick};
use pop3_format::WORLD_UNITS_PER_CELL;

/// The globe: 6 rings of 7 sparks, ring k (1-6) at elevation 170k - 512, spark j at azimuth 341j (of 2048).
const RINGS: u32 = 6;
const PER_RING: u32 = 7;
const SPARK_COUNT: u32 = RINGS * PER_RING;
const RADIUS: f32 = 512.0;
/// The globe's turn, 2048ths a turn.
const SPIN: f32 = 64.0;
/// How high the meteor falls from and how fast, world units.
const FALL_HEIGHT: f32 = 2048.0;
const FALL_SPEED: f32 = 256.0;
/// A scattering spark's speed along its heading and its first upward speed (each 0-127 more), its gravity a turn.
const FLY_SPEED: f32 = 96.0;
const KICK: f32 = 256.0;
const SPREAD: f32 = 127.0;
const GRAVITY: f32 = 32.0;
/// A spark left after this many turns is dropped whatever (a safety; they land long before).
const MAX_TURNS: f32 = 60.0;
const DOT_SIZE: f32 = 0.16;
const PULL_TO_EYE: f32 = 0.1;
const TEXTURE: usize = 16;
const COLOUR: Color = Color::srgb(1.0, 0.85, 0.45);

fn turn_angle(units: f32) -> f32 {
    units * std::f32::consts::TAU / 2048.0
}

/// The turn the meteor goes and the sparks scatter: the one after it lands.
fn scatter_turn() -> f32 {
    (FALL_TICKS.get() + 1) as f32
}

/// Spark `k`'s place on the globe, world units from the meteor (x, height, z), `t` turns into the fall.
pub fn globe_offset(k: u32, t: f32) -> Vec3 {
    let ring = (k / PER_RING + 1) as f32;
    let e = turn_angle(170.0 * ring - 512.0);
    let a = turn_angle(341.0 * (k % PER_RING) as f32 + SPIN * t);
    let flat = RADIUS * e.cos();
    Vec3::new(a.cos() * flat, RADIUS * e.sin() / 2.0, a.sin() * flat)
}

/// The meteor's height over the ground `t` turns into its fall.
pub fn meteor_height(t: f32) -> f32 {
    (FALL_HEIGHT - FALL_SPEED * t).max(0.0)
}

/// A spark's own roll for its flight: heading (radians), speed and kick, from three seeds in 0..1.
#[derive(Clone, Copy, Debug)]
pub struct Flight {
    pub heading: f32,
    pub speed: f32,
    pub kick: f32,
}

/// Where spark `k` is, world units from the cast point (x, height over the ground, z), `t` turns after the cast;
/// None before it or once it is under the ground after a turn of its flight (it moves before that check).
pub fn spark_at(k: u32, t: f32, flight: Flight) -> Option<Vec3> {
    if t < 0.0 {
        return None;
    }
    let gone = scatter_turn();
    if t < gone {
        return Some(globe_offset(k, t) + Vec3::Y * meteor_height(t));
    }
    let n = t - gone;
    let start = globe_offset(k, gone);
    let height = start.y + n * flight.kick - GRAVITY / 2.0 * n * (n + 1.0);
    if (n >= 1.0 && height < 0.0) || n > MAX_TURNS {
        return None;
    }
    let (sin, cos) = flight.heading.sin_cos();
    Some(Vec3::new(
        start.x + cos * flight.speed * n,
        height,
        start.z + sin * flight.speed * n,
    ))
}

/// Soft round glowing dot, white so the material's own tint colours it.
pub fn spark_texture(size: usize) -> Vec<u8> {
    let c = (size as f32 - 1.0) / 2.0;
    (0..size * size)
        .flat_map(|i| {
            let (x, y) = ((i % size) as f32 - c, (i / size) as f32 - c);
            let r = ((x * x + y * y).sqrt() / c).min(1.0);
            [255, 255, 255, ((1.0 - r * r) * 255.0) as u8]
        })
        .collect()
}

#[derive(Component, Clone, Copy)]
struct Spark {
    /// The cast's first turn.
    start: Tick,
    /// The cast point, cells.
    at: Vec2,
    k: u32,
    flight: Flight,
}

#[derive(Resource)]
pub struct MeteorAssets {
    quad: Handle<Mesh>,
    texture: Handle<Image>,
}

fn spark_material(
    assets: &MeteorAssets,
    mats: &mut Assets<StandardMaterial>,
) -> Handle<StandardMaterial> {
    mats.add(StandardMaterial {
        base_color_texture: Some(assets.texture.clone()),
        base_color: COLOUR,
        emissive: LinearRgba::from(COLOUR) * 2.0,
        alpha_mode: AlphaMode::Blend,
        unlit: true,
        cull_mode: None,
        ..default()
    })
}

#[derive(Component)]
pub struct AngelMeteorView;

impl WorldView for AngelMeteorView {
    type Model = (Id<Effect>, Effect);
    type Params = (
        Res<'static, CurrentMap>,
        Res<'static, MeteorAssets>,
        ResMut<'static, Assets<StandardMaterial>>,
    );

    fn models(map: &GameMap) -> impl Iterator<Item = &(Id<Effect>, Effect)> {
        map.effects
            .entries()
            .filter(|(_, e)| matches!(e.kind, EffectKind::AngelOfDeath(_)))
    }

    fn id((id, _): &(Id<Effect>, Effect)) -> u32 {
        id.raw()
    }

    fn spawn(
        (id, e): &(Id<Effect>, Effect),
        view: &mut EntityCommands,
        (map, assets, mats): &mut SystemParamItem<Self::Params>,
    ) -> Option<Self> {
        let raw = id.raw();
        let start = Tick::from_wire(map.0.now.to_wire().wrapping_sub(e.left.done().get()));
        let at = Vec2::new(e.x as f32, e.z as f32) / WORLD_UNITS_PER_CELL as f32;
        view.insert((Transform::default(), Visibility::Hidden));
        let material = spark_material(assets, mats);
        let mut commands = view.commands();
        for k in 0..SPARK_COUNT {
            let s = |salt: u32| {
                seed(
                    raw.wrapping_mul(131)
                        .wrapping_add(k.wrapping_mul(197))
                        .wrapping_add(salt),
                )
            };
            let flight = Flight {
                heading: s(2) * std::f32::consts::TAU,
                speed: FLY_SPEED + (s(3) * SPREAD).floor(),
                kick: KICK + (s(4) * SPREAD).floor(),
            };
            commands
                .spawn((
                    Spark {
                        start,
                        at,
                        k,
                        flight,
                    },
                    Grounded { at, half: 0.0 },
                    Transform::default(),
                    Visibility::Hidden,
                    crate::object_scale::Scaled(crate::object_scale::ObjectGroup::Scenery),
                    crate::hover::NoOutline,
                ))
                .with_child((
                    Mesh3d(assets.quad.clone()),
                    MeshMaterial3d(material.clone()),
                    Transform::default(),
                ));
        }
        Some(AngelMeteorView)
    }

    /// `pose_sparks` (`PostUpdate`, after the ground is placed) does the per-frame motion, same reason as
    /// `swarm.rs`'s own no-op `update`: it needs the camera alongside a `Query` on the sparks' own children.
    fn update(
        &self,
        _model: &(Id<Effect>, Effect),
        _now: SimNow,
        _params: &mut SystemParamItem<Self::Params>,
    ) {
    }
}

fn load_assets(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    use bevy::asset::RenderAssetUsages;
    use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
    let image = Image::new(
        Extent3d {
            width: TEXTURE as u32,
            height: TEXTURE as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        spark_texture(TEXTURE),
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    );
    commands.insert_resource(MeteorAssets {
        quad: meshes.add(Rectangle::new(DOT_SIZE, DOT_SIZE)),
        texture: images.add(image),
    });
}

/// Every spark on its globe or in its flight, facing the camera; despawned once it is back under the ground.
#[allow(clippy::too_many_arguments)]
fn pose_sparks(
    mut commands: Commands,
    map: Res<CurrentMap>,
    now: Res<SimNow>,
    rig: Res<CameraRig>,
    params: Res<CurveParamsRes>,
    eye: Query<&Transform, (With<GameCamera>, Without<Spark>)>,
    mut sparks: Query<(
        Entity,
        &Spark,
        &mut Grounded,
        &mut Transform,
        &mut Visibility,
        &Children,
    )>,
    mut bodies: Query<&mut Transform, (Without<Spark>, Without<GameCamera>)>,
) {
    let Ok(eye) = eye.single() else { return };
    let facing = Quat::from_rotation_y(rig.yaw) * Quat::from_rotation_x(-rig.pitch);
    let cell = WORLD_UNITS_PER_CELL as f32;
    for (entity, spark, mut grounded, mut root, mut vis, children) in &mut sparks {
        let t = now.secs_since(spark.start) * TICKS_PER_SECOND as f32;
        let Some(p) = spark_at(spark.k, t, spark.flight) else {
            if t < 0.0 {
                *vis = Visibility::Hidden;
            } else {
                commands.entity(entity).despawn();
            }
            continue;
        };
        grounded.at = spark.at + Vec2::new(p.x, p.z) / cell;
        let Some(feet) = render_pos(&map.0.terrain, &grounded, rig.focus, &params.0) else {
            *vis = Visibility::Hidden;
            continue;
        };
        *vis = Visibility::Visible;
        root.translation = feet;
        let (pull, scale) = toward_eye(feet + Vec3::Y * p.y / cell, eye.translation, PULL_TO_EYE);
        for &child in children {
            if let Ok(mut t) = bodies.get_mut(child) {
                t.translation = facing.inverse() * pull;
                t.rotation = facing;
                t.scale = Vec3::splat(scale);
            }
        }
    }
}

pub struct AngelMeteorPlugin;

impl Plugin for AngelMeteorPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, load_assets)
            .add_systems(
                Update,
                sync_views::<AngelMeteorView>.after(crate::units::run_ticks),
            )
            .add_systems(
                PostUpdate,
                pose_sparks
                    .after(crate::grounded::place_grounded)
                    .before(TransformSystems::Propagate),
            );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flight() -> Flight {
        Flight {
            heading: 0.0,
            speed: FLY_SPEED,
            kick: KICK,
        }
    }

    #[test]
    fn forty_two_sparks_on_a_flattened_globe_of_radius_512_turning_64_a_turn() {
        assert_eq!(SPARK_COUNT, 42);
        for k in 0..SPARK_COUNT {
            let p = globe_offset(k, 0.0);
            let r = (p.x * p.x + p.z * p.z + (2.0 * p.y).powi(2)).sqrt();
            assert!((r - RADIUS).abs() < 0.5, "{k}: {r}");
        }
        let (a, b) = (globe_offset(0, 0.0), globe_offset(0, 8.0));
        let turned = b.z.atan2(b.x) - a.z.atan2(a.x);
        assert!((turned - turn_angle(512.0)).abs() < 1e-3, "{turned}");
        assert!(
            globe_offset(35, 0.0).y > globe_offset(0, 0.0).y,
            "the rings go up"
        );
    }

    #[test]
    fn the_globe_falls_with_the_meteor_then_each_spark_arcs_off_and_lands() {
        let f = flight();
        let high = spark_at(0, 0.0, f).unwrap();
        let low = spark_at(0, 4.0, f).unwrap();
        assert!((high.y - low.y - 4.0 * FALL_SPEED).abs() < 600.0);
        assert!(spark_at(0, -0.5, f).is_none(), "not before the cast");
        let gone = scatter_turn();
        let up = spark_at(20, gone + 3.0, f).unwrap();
        assert!(up.y > spark_at(20, gone, f).unwrap().y, "kicked up first");
        assert!(up.x > spark_at(20, gone, f).unwrap().x, "along its heading");
        let landed = (0..100)
            .map(|n| gone + n as f32)
            .find(|&t| spark_at(20, t, f).is_none());
        assert!(landed.is_some_and(|t| t < gone + 30.0), "{landed:?}");
    }

    #[test]
    fn soft_glow_dot() {
        let tex = spark_texture(16);
        let alpha = |x: usize, y: usize| tex[(y * 16 + x) * 4 + 3];
        assert!(alpha(8, 8) > 200 && alpha(0, 0) == 0);
    }
}
