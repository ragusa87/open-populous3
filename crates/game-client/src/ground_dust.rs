//! Rock dust where something moves through the ground (rev/worship.md "A totem a trigger creates rises out of
//! the ground", "Dust while rising and sinking"; the original's effect 7/0x33): a 20-turn burst standing where a
//! moving model's outline crosses the ground line, for a totem rising or sinking and a reincarnation pillar coming
//! up. The bursts are worked out from the motion itself (`schedule`), not accumulated per frame: a source carries
//! `DustBursts`, each burst its tick and place, and `draw_dust` shows the live ones from a pool of camera-facing
//! sprites. With the original files, its alpha sprites (`catalog::GROUND_DUST_SPRITES`, 20 frames over its 20
//! turns); without them, our own soft brown cloud growing and fading (`[ours]`).

use crate::camera::{CameraRig, CurveParamsRes, GameCamera};
use crate::grounded::{Grounded, render_pos};
use crate::sim_time::{SimNow, TICK_SECS};
use crate::units::art::{Frame, alpha_picture_frame};
use crate::units::{FrameAsset, PULL_TO_EYE, toward_eye, upload_frames};
use crate::world::{CurrentMap, LevelList};
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use game_core::time::{Tick, Ticks};
use pop3_format::blend::AlphaTable;
use pop3_format::catalog::{EFFECT_SPRITE_FILE, GROUND_DUST_SPRITES};
use pop3_format::{Picture, SpriteBank, Theme, WORLD_UNITS_PER_CELL};
use std::path::Path;

/// A burst's life [exe: 7/0x33's 20 turns].
pub const LIFE: Ticks = Ticks::new(20);
/// A model point raises dust while within this far under the ground line, world units [exe].
const UNDER: i32 = 300;
/// At most one burst stands in a square this wide, world units [exe].
const SQUARE: i32 = 128;
/// New bursts a tick at most [exe: 2 a drawn frame; ours a tick, the same density by eye].
const PER_TICK: usize = 2;
/// How far under the ground a burst is drawn, world units [exe: ground − 112].
const BELOW: f32 = 112.0;
/// The map's size in world units, for the squares to wrap.
const MAP_UNITS: i32 = 128 * WORLD_UNITS_PER_CELL as i32;

/// One burst: the motion tick it comes at (from the motion's start) and its place, world units.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Burst {
    pub tick: u32,
    pub x: i32,
    pub z: i32,
}

impl Burst {
    fn square(&self) -> (i32, i32) {
        (
            self.x.rem_euclid(MAP_UNITS) / SQUARE,
            self.z.rem_euclid(MAP_UNITS) / SQUARE,
        )
    }
}

/// The bursts a model standing at `origin` (world units) raises while it moves through the ground, buried
/// `depths[m]` world units at motion tick `m` (its `points` are world units from its origin, y up): each tick, of
/// every second point (odd or even in turn), those within `UNDER` under the ground line, up to `PER_TICK`, none in a
/// square where a burst still stands (rev/worship.md "Dust while rising and sinking").
pub fn schedule(
    origin: (i32, i32),
    points: &[[i32; 3]],
    depths: impl IntoIterator<Item = i32>,
) -> Vec<Burst> {
    let mut bursts: Vec<Burst> = Vec::new();
    for (m, depth) in depths.into_iter().enumerate() {
        let m = m as u32;
        let mut new = 0;
        for p in points.iter().skip(m as usize % 2).step_by(2) {
            if new == PER_TICK {
                break;
            }
            if !(depth - UNDER < p[1] && p[1] <= depth) {
                continue;
            }
            let b = Burst {
                tick: m,
                x: (origin.0 + p[0]).rem_euclid(MAP_UNITS),
                z: (origin.1 + p[2]).rem_euclid(MAP_UNITS),
            };
            if bursts
                .iter()
                .rev()
                .take_while(|o| m - o.tick < LIFE.get())
                .any(|o| o.square() == b.square())
            {
                continue;
            }
            bursts.push(b);
            new += 1;
        }
    }
    bursts
}

/// The bursts of a source, each at its own tick.
#[derive(Component, Default, Clone, Debug, PartialEq)]
pub struct DustBursts(pub Vec<(Tick, i32, i32)>);

impl DustBursts {
    /// Adds `bursts`, their motion started at `start`.
    pub fn add(&mut self, start: Tick, bursts: &[Burst]) {
        self.0.extend(bursts.iter().map(|b| {
            (
                Tick::from_wire(start.to_wire().wrapping_add(b.tick)),
                b.x,
                b.z,
            )
        }));
    }
}

/// How far into its life (0 to 1) a burst born at `born` is at `now`; None before it or once over.
pub fn age(born: Tick, now: SimNow) -> Option<f32> {
    let t = now.secs_since(born) / (LIFE.get() as f32 * TICK_SECS);
    (0.0..1.0).contains(&t).then_some(t)
}

/// Which of `frames` frames shows `age` into a burst's life.
pub fn frame(age: f32, frames: usize) -> usize {
    ((age.clamp(0.0, 1.0) * frames as f32) as usize).min(frames.saturating_sub(1))
}

/// Our own cloud `age` into its life: size (cells) and opacity.
pub fn our_cloud(age: f32) -> (f32, f32) {
    (0.35 + 0.5 * age.sqrt(), 0.95 * (1.0 - age))
}

const OUR_COLOUR: Color = Color::srgb(0.85, 0.78, 0.66);
const TEXTURE: usize = 32;

#[derive(Resource)]
struct DustAssets {
    /// The original's frames; empty without the original files, then ours is drawn.
    original: Vec<FrameAsset>,
    quad: Handle<Mesh>,
    texture: Handle<Image>,
}

/// One sprite of the pool, reused by whichever burst needs it.
#[derive(Component)]
struct DustSprite(Handle<StandardMaterial>);

#[derive(Resource, Default)]
struct Pool(Vec<Entity>);

pub struct GroundDustPlugin;

impl Plugin for GroundDustPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Pool>()
            .add_systems(Startup, load_assets)
            .add_systems(PostUpdate, draw_dust.before(TransformSystems::Propagate));
    }
}

fn original_frames(data_dir: &Path) -> Result<Vec<Frame>, String> {
    let err = |e: pop3_format::LevelError| e.to_string();
    let bank = SpriteBank::load(data_dir, EFFECT_SPRITE_FILE).map_err(err)?;
    let rgba = AlphaTable::load(data_dir, 0)
        .map_err(err)?
        .rgba(&Theme::load(data_dir, 0).map_err(err)?.palette);
    GROUND_DUST_SPRITES
        .map(|i| {
            let sprite = bank
                .sprites
                .get(i)
                .ok_or(format!("no sprite {i} in {EFFECT_SPRITE_FILE}"))?;
            Ok(alpha_picture_frame(
                &Picture {
                    sprite: sprite.clone(),
                    origin: (sprite.width / 2, sprite.height / 2),
                },
                &rgba,
            ))
        })
        .collect()
}

fn load_assets(
    levels: Res<LevelList>,
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut images: ResMut<Assets<Image>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
) {
    let frames = levels
        .original_art
        .then(|| {
            original_frames(&levels.data_dir)
                .map_err(|e| warn!("original ground dust: {e}"))
                .ok()
        })
        .flatten()
        .unwrap_or_default();
    let original = upload_frames(&frames, &mut images, &mut meshes, &mut mats);
    let texture = Image::new(
        bevy::render::render_resource::Extent3d {
            width: TEXTURE as u32,
            height: TEXTURE as u32,
            depth_or_array_layers: 1,
        },
        bevy::render::render_resource::TextureDimension::D2,
        crate::units::dust::dust_texture(TEXTURE),
        bevy::render::render_resource::TextureFormat::Rgba8UnormSrgb,
        bevy::asset::RenderAssetUsages::default(),
    );
    commands.insert_resource(DustAssets {
        original,
        quad: meshes.add(Rectangle::new(1.0, 1.0)),
        texture: images.add(texture),
    });
}

/// The live bursts of every source and of the reincarnation pillars rising (one each, the tick it was built [exe]).
fn live_bursts<'a>(
    sources: impl Iterator<Item = &'a DustBursts>,
    map: &game_core::map::GameMap,
    now: SimNow,
) -> Vec<(Vec2, f32)> {
    let cell = WORLD_UNITS_PER_CELL as f32;
    let pillars = map
        .sites
        .iter()
        .filter(|s| s.enabled && s.animated)
        .flat_map(|s| {
            (0..game_core::site::SLOTS.len() as u8)
                .filter_map(move |slot| s.pillar_built(slot).map(|t| (t, s.slot_target(slot))))
        });
    let pillars = pillars.map(|(t, (x, z))| (t, x as i32, z as i32));
    sources
        .flat_map(|s| s.0.iter().copied())
        .chain(pillars)
        .filter_map(|(born, x, z)| {
            age(born, now).map(|a| (Vec2::new(x as f32, z as f32) / cell, a))
        })
        .collect()
}

#[allow(clippy::too_many_arguments)]
fn draw_dust(
    mut commands: Commands,
    map: Res<CurrentMap>,
    now: Res<SimNow>,
    rig: Res<CameraRig>,
    params: Res<CurveParamsRes>,
    assets: Res<DustAssets>,
    sources: Query<&DustBursts>,
    eye: Query<&Transform, (With<GameCamera>, Without<DustSprite>)>,
    mut pool: ResMut<Pool>,
    mut sprites: Query<(
        &DustSprite,
        &mut Transform,
        &mut Visibility,
        &mut Mesh3d,
        &mut MeshMaterial3d<StandardMaterial>,
    )>,
    mut mats: ResMut<Assets<StandardMaterial>>,
) {
    let live = live_bursts(sources.iter(), &map.0, *now);
    while pool.0.len() < live.len() {
        let material = mats.add(StandardMaterial {
            base_color_texture: Some(assets.texture.clone()),
            alpha_mode: AlphaMode::Blend,
            unlit: true,
            cull_mode: None,
            ..default()
        });
        let e = commands.spawn((
            DustSprite(material.clone()),
            Mesh3d(assets.quad.clone()),
            MeshMaterial3d(material),
            NotShadowCaster,
            crate::hover::NoOutline,
            Transform::default(),
            Visibility::Hidden,
        ));
        pool.0.push(e.id());
    }
    let facing = Quat::from_rotation_y(rig.yaw) * Quat::from_rotation_x(-rig.pitch);
    let eye = eye.single().ok().map(|e| e.translation);
    for (k, &e) in pool.0.iter().enumerate() {
        let Ok((sprite, mut t, mut vis, mut mesh, mut material)) = sprites.get_mut(e) else {
            continue;
        };
        let feet = live.get(k).and_then(|&(at, age)| {
            Some((
                render_pos(
                    &map.0.terrain,
                    &Grounded { at, half: 0.0 },
                    rig.focus,
                    &params.0,
                )?,
                age,
            ))
        });
        let Some((feet, age)) = feet else {
            vis.set_if_neq(Visibility::Hidden);
            continue;
        };
        let pulled = eye.map_or((Vec3::ZERO, 1.0), |eye| toward_eye(feet, eye, PULL_TO_EYE));
        let size = if assets.original.is_empty() {
            let (size, opacity) = our_cloud(age);
            (mesh.0, material.0) = (assets.quad.clone(), sprite.0.clone());
            if let Some(mut m) = mats.get_mut(&sprite.0) {
                m.base_color = OUR_COLOUR.with_alpha(opacity);
            }
            size
        } else {
            let f = &assets.original[frame(age, assets.original.len())];
            (mesh.0, material.0) = (f.mesh.clone(), f.material.clone());
            1.0
        };
        t.rotation = facing;
        t.scale = Vec3::splat(size * pulled.1);
        t.translation = feet + Vec3::NEG_Y * BELOW / WORLD_UNITS_PER_CELL as f32 + pulled.0;
        vis.set_if_neq(Visibility::Visible);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_points_just_under_the_ground_line_raise_dust() {
        let points = [[0, 100, 0], [0, 100, 0], [1000, 500, 0], [1000, 500, 0]];
        let b = schedule((0, 0), &points, [200]);
        assert_eq!(
            b,
            vec![Burst {
                tick: 0,
                x: 0,
                z: 0
            }],
            "100 is 100 under a 200-deep ground line; 500 is still above it"
        );
        assert!(
            schedule((0, 0), &points, [450]).is_empty(),
            "100 is 350 under: too deep; 500 still above"
        );
        assert_eq!(schedule((0, 0), &points, [500])[0].x, 1000);
    }

    #[test]
    fn one_burst_a_square_while_it_stands_and_at_most_two_a_tick() {
        let points: Vec<[i32; 3]> = (0..10).map(|k| [k * 300, 0, 0]).collect();
        let b = schedule((0, 0), &points, [0; 25]);
        assert_eq!(b.iter().filter(|b| b.tick == 0).count(), 2);
        let mut squares: Vec<_> = b
            .iter()
            .filter(|b| b.tick < LIFE.get())
            .map(|b| b.square())
            .collect();
        let n = squares.len();
        squares.dedup();
        assert_eq!(
            squares.len(),
            n,
            "no square twice while a burst stands there"
        );
        assert_eq!(n, 10, "every point's square once");
        assert!(
            b.iter().any(|b| b.tick == LIFE.get()),
            "a square frees once its burst is over"
        );
    }

    #[test]
    fn every_second_point_in_turn() {
        let points = [[0, 0, 0], [512, 0, 0]];
        let b = schedule((0, 0), &points, [0, 0]);
        assert_eq!(
            b,
            vec![
                Burst {
                    tick: 0,
                    x: 0,
                    z: 0
                },
                Burst {
                    tick: 1,
                    x: 512,
                    z: 0
                }
            ]
        );
    }

    #[test]
    fn places_wrap_round_the_map() {
        let b = schedule((MAP_UNITS - 10, 5), &[[20, 0, -10]], [0]);
        assert_eq!((b[0].x, b[0].z), (10, MAP_UNITS - 5));
    }

    #[test]
    fn a_burst_plays_its_frames_over_its_life() {
        let mut d = DustBursts::default();
        d.add(
            Tick::from_wire(100),
            &[Burst {
                tick: 5,
                x: 1,
                z: 2,
            }],
        );
        assert_eq!(d.0, vec![(Tick::from_wire(105), 1, 2)]);
        let at = |tick: u32, frac: f32| SimNow {
            tick: Tick::from_wire(tick),
            frac,
        };
        assert_eq!(age(Tick::from_wire(105), at(104, 0.5)), None, "not yet");
        assert_eq!(age(Tick::from_wire(105), at(115, 0.0)), Some(0.5));
        assert_eq!(age(Tick::from_wire(105), at(125, 0.0)), None, "over");
        assert_eq!(frame(0.0, 20), 0);
        assert_eq!(frame(0.5, 20), 10);
        assert_eq!(frame(0.999, 20), 19);
        assert_eq!(frame(0.5, 0), 0);
    }

    #[test]
    fn our_cloud_grows_and_fades() {
        let (s0, a0) = our_cloud(0.0);
        let (s1, a1) = our_cloud(0.9);
        assert!(s1 > s0 && a1 < a0 && a1 > 0.0);
    }
}
