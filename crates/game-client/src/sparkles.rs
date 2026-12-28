//! What shows over the ground a terrain spell is reshaping: a world view (`views::WorldView`) of each effect with
//! height points still moving (`Effect::reshaping`; flatten's shows on level ground too), its quads facing the camera, posed from simulation time
//! (`marks`):
//! - flatten: a ring of sparkles growing with the levelling and going round, each dropping small ones;
//! - land bridge: small opaque smoke sprites on each of its height points, a new one a turn, until it ends
//!   (`bridge_puffs`; rev/spell-effects.md "Land bridge smoke"), the original's or ours (`puff_frame`);
//! - the others: a tiny twinkling star on each such cell, at its own phase, out once its corners are at their heights.

use crate::camera::{CameraRig, CurveParamsRes};
use crate::grounded::{Grounded, render_pos};
use crate::sim_time::SimNow;
use crate::units::art::{Frame, picture_frame};
use crate::units::{FrameAsset, upload_frames};
use crate::views::{WorldView, sync_views};
use crate::world::{CurrentMap, LevelList};
use bevy::asset::RenderAssetUsages;
use bevy::ecs::system::SystemParamItem;
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use game_core::effect::{Effect, EffectKind};
use game_core::flatten::Flatten;
use game_core::id::Id;
use game_core::map::GameMap;
use game_core::spell::Cell;
use game_core::terrain::Heightmap;
use game_core::time::Ticks;
use pop3_format::catalog::{EFFECT_SPRITE_FILE, PUFF_SPRITES};
use pop3_format::{Picture, SpriteBank, Theme};
use std::path::Path;

/// One twinkle: the star grows, rises and shrinks away.
const LOOP: Ticks = Ticks::millis(750);
/// Largest size of a star (cells). `site_shot.rs`'s own, much shorter-lived twinkles (`twinkle_at`) share
/// this same size/rise, just a different tint and a much shorter loop - the original's own in-flight
/// decoration is "visually indistinguishable in style" from these (rev/worship.md "Build/rebuild
/// ritual").
pub(crate) const SIZE: f32 = 0.22;
/// How high a star rises over a twinkle, from `LIFT` over the ground (render units).
const RISE: f32 = 0.35;
pub(crate) const LIFT: f32 = 0.08;
const TEXTURE: usize = 32;
const COLOUR: Color = Color::srgb(1.0, 0.92, 0.6);

/// Flatten's ring (rev/spell-effects.md "Flatten (effect state 31)"): its sparkles, how far round they go a turn
/// (out of 2048), and the turns a dropped one is drawn for [ours: the original's live 48, past the effect].
const RING: u32 = 32;
const RING_TURN: f32 = 91.0;
const RING_TRAIL: u32 = 4;
/// A land bridge smokes from its second turn on; a puff is animated for `PUFF_LIFE` turns, then thins out over
/// `PUFF_FADE` more, `PUFF_FRAMES` frames each (rev/spell-effects.md "Land bridge smoke").
const PUFF_FROM: u32 = 2;
const PUFF_LIFE: u32 = 2;
const PUFF_FADE: u32 = 3;
const PUFF_FRAMES: usize = 4;
/// Our own puff's side, its solid pixels per frame and its greys.
const PUFF_PIXELS: usize = 16;
const PUFF_SOLID: [usize; 2 * PUFF_FRAMES] = [44, 60, 60, 52, 26, 16, 8, 3];
const PUFF_GREYS: [u8; 3] = [150, 185, 215];

#[derive(Resource)]
pub struct SparkleAssets {
    pub(crate) quad: Handle<Mesh>,
    pub(crate) material: Handle<StandardMaterial>,
    puffs: Vec<FrameAsset>,
}

/// The sparkles of the effect `id`; its stars are children of `entity`.
#[derive(Component)]
pub struct SparkleView {
    id: u32,
    entity: Entity,
}

#[derive(Component)]
pub struct Star;

/// A star's pose at a moment: its lift over the ground (render units) and its size (cells).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Twinkle {
    pub rise: f32,
    pub size: f32,
}

/// The two multipliers of MurmurHash3's 32-bit finaliser (`fmix32`): odd numbers its author found by search to
/// spread every input bit over every output bit. Any value is fine as long as it is odd and bit-scrambled.
const MURMUR3_MIX_1: u32 = 0x85EB_CA6B;
const MURMUR3_MIX_2: u32 = 0xC2B2_AE35;

/// A well-mixed hash of `x` (MurmurHash3's `fmix32`): nearby inputs give unrelated outputs. Shared with
/// `site_shot.rs`'s own key-mixing for `twinkle_at`.
pub(crate) fn mix(mut x: u32) -> u32 {
    x ^= x >> 16;
    x = x.wrapping_mul(MURMUR3_MIX_1);
    x ^= x >> 13;
    x = x.wrapping_mul(MURMUR3_MIX_2);
    x ^ (x >> 16)
}

/// The cells (wrapped on a map of `size` points, sorted) having one of `points` (height points, unwrapped) at a
/// corner: cell `(x, z)` spans the points `x..=x + 1`, `z..=z + 1`.
pub fn cells_of(points: &[Cell], size: usize) -> Vec<Cell> {
    let n = size as i32;
    let cells: std::collections::BTreeSet<Cell> = points
        .iter()
        .flat_map(|&(x, z)| [(x - 1, z - 1), (x, z - 1), (x - 1, z), (x, z)])
        .map(|(x, z)| (x.rem_euclid(n), z.rem_euclid(n)))
        .collect();
    cells.into_iter().collect()
}

/// The star of the effect `id` on cell `cell` at `now`, at its own phase.
pub fn twinkle(id: u32, cell: Cell, now: SimNow) -> Twinkle {
    let key = mix(id ^ mix(cell.0 as u32 ^ mix(cell.1 as u32)));
    twinkle_at(key, LOOP, now)
}

/// A twinkle's own pose at `now`, already keyed (`mix`'d) and on a loop of `period` instead of this effect's
/// own fixed `LOOP` - grows then shrinks on a sine arc over the loop, rising at a steady rate throughout.
/// Generalised out of `twinkle` for `site_shot.rs`'s own much shorter-lived twinkles, whose "a moment" is a
/// whole shot's flight, not this effect's many-tick reshaping.
pub(crate) fn twinkle_at(key: u32, period: Ticks, now: SimNow) -> Twinkle {
    let period = period.get();
    let t = now.tick.to_wire().wrapping_add(key % period);
    let p = ((t % period) as f32 + now.frac) / period as f32;
    let glow = (std::f32::consts::PI * p).sin();
    Twinkle {
        rise: LIFT + RISE * p,
        size: SIZE * glow * glow,
    }
}

/// Where flatten's sparkles are (cells, unwrapped) with their sizes, `frac` into its present turn: the ring, then
/// the small ones it dropped, shrinking.
pub fn flatten_ring(flatten: &Flatten, frac: f32) -> Vec<(Vec2, Twinkle)> {
    let centre = Vec2::new(flatten.at.0 as f32, flatten.at.1 as f32) / 512.0;
    let turn = flatten.turns_done() as f32;
    let ring = |radius: f32, turn: f32, size: f32| {
        (0..RING).map(move |k| {
            let angle =
                (k as f32 / RING as f32 + turn * RING_TURN / 2048.0) * std::f32::consts::TAU;
            let at = centre + Vec2::from_angle(angle) * radius / 512.0;
            (at, Twinkle { rise: LIFT, size })
        })
    };
    let radius = |ago: u32| flatten.sparkle_ring(ago).map(|r| r as f32);
    let now = radius(0).unwrap_or(0.0);
    // Drawn on its way from the turn before, as the ground is.
    let at = radius(1).map_or(now, |was| was + (now - was) * frac);
    let mut out: Vec<_> = ring(at, turn - 1.0 + frac, SIZE).collect();
    for ago in 1..=RING_TRAIL {
        if let Some(r) = radius(ago) {
            let left = 1.0 - (ago as f32 - 1.0 + frac) / RING_TRAIL as f32;
            out.extend(ring(r, turn - ago as f32, SIZE * 0.6 * left));
        }
    }
    out
}

/// The frame of a puff `age` turns old.
pub fn puff_frame_at(age: f32) -> usize {
    let (life, fade) = (PUFF_LIFE as f32, PUFF_FADE as f32);
    let k = if age < life {
        age / life
    } else {
        1.0 + (age - life) / fade
    };
    ((k * PUFF_FRAMES as f32) as usize).min(2 * PUFF_FRAMES - 1)
}

/// The frames of the puffs over one point of a bridge `turn` turns old, `frac` into its present turn.
pub fn bridge_puffs(turn: u32, frac: f32) -> impl Iterator<Item = usize> {
    let oldest = turn
        .saturating_sub(PUFF_LIFE + PUFF_FADE - 1)
        .max(PUFF_FROM);
    (oldest..=turn).map(move |born| puff_frame_at((turn - born) as f32 + frac))
}

/// Our own puff, frame `k`: a clump of solid pixels, the inner ones first, scattered as it thins out.
pub fn puff_frame(k: usize) -> Frame {
    let c = (PUFF_PIXELS as f32 - 1.0) / 2.0;
    let spread = if k < PUFF_FRAMES { 2.0 } else { 6.0 };
    let mut order: Vec<(u32, usize)> = (0..PUFF_PIXELS * PUFF_PIXELS)
        .map(|i| {
            let (x, y) = ((i % PUFF_PIXELS) as f32 - c, (i / PUFF_PIXELS) as f32 - c);
            let noise = (mix(i as u32 ^ ((k as u32) << 16)) & 255) as f32 / 255.0;
            (((x.hypot(y) + noise * spread) * 100.0) as u32, i)
        })
        .collect();
    order.sort_unstable();
    let mut rgba = vec![0; PUFF_PIXELS * PUFF_PIXELS * 4];
    for &(_, i) in &order[..PUFF_SOLID[k]] {
        let grey = PUFF_GREYS[mix(i as u32 + k as u32) as usize % PUFF_GREYS.len()];
        rgba[i * 4..i * 4 + 4].copy_from_slice(&[grey, grey, grey, 255]);
    }
    Frame {
        width: PUFF_PIXELS,
        height: PUFF_PIXELS,
        origin: (PUFF_PIXELS / 2, PUFF_PIXELS),
        rgba,
        scale: 1,
    }
}

/// The original's puff, standing on its point as people do [guess: where the sprite is held is not traced].
fn original_puffs(data_dir: &Path) -> Result<Vec<Frame>, String> {
    let err = |e: pop3_format::LevelError| e.to_string();
    let bank = SpriteBank::load(data_dir, EFFECT_SPRITE_FILE).map_err(err)?;
    let palette = Theme::load(data_dir, 0).map_err(err)?.palette;
    PUFF_SPRITES
        .map(|i| {
            let sprite = bank
                .sprites
                .get(i)
                .ok_or(format!("no sprite {i} in {EFFECT_SPRITE_FILE}"))?;
            Ok(picture_frame(
                &Picture {
                    sprite: sprite.clone(),
                    origin: (sprite.width / 2, sprite.height),
                },
                &palette,
            ))
        })
        .collect()
}

/// A quad shown: where (cells), its pose, and the smoke frame it shows instead of a star.
type Mark = (Vec2, Twinkle, Option<usize>);

/// What the effect `id` shows at `now`.
fn marks(id: u32, effect: &Effect, terrain: &Heightmap, now: SimNow) -> Vec<Mark> {
    match &effect.kind {
        EffectKind::Flatten(flatten) => flatten_ring(flatten, now.frac)
            .into_iter()
            .map(|(at, tw)| (at, tw, None))
            .collect(),
        EffectKind::LandBridge(bridge) => {
            let still = Twinkle {
                rise: 0.0,
                size: 1.0,
            };
            let frames: Vec<usize> = bridge_puffs(effect.left.done().get(), now.frac).collect();
            bridge
                .points(terrain.size())
                .into_iter()
                .map(|(x, z)| Vec2::new(x as f32, z as f32))
                .flat_map(|at| frames.iter().map(move |&f| (at, still, Some(f))))
                .collect()
        }
        _ => cells_of(&effect.reshaping(terrain), terrain.size())
            .into_iter()
            .map(|c| {
                let middle = Vec2::new(c.0 as f32 + 0.5, c.1 as f32 + 0.5);
                (middle, twinkle(id, c, now), None)
            })
            .collect(),
    }
}

/// A four-pointed glint, white and opaque in the middle, fading along its arms (RGBA, `size` x `size`).
pub fn star_texture(size: usize) -> Vec<u8> {
    let c = (size as f32 - 1.0) / 2.0;
    (0..size * size)
        .flat_map(|i| {
            let (x, y) = (
                ((i % size) as f32 - c).abs() / c,
                ((i / size) as f32 - c).abs() / c,
            );
            let core = (1.0 - (x * x + y * y).sqrt() * 2.5).max(0.0);
            let arms = (1.0 - x).max(0.0) * (1.0 - y * 8.0).max(0.0)
                + (1.0 - y).max(0.0) * (1.0 - x * 8.0).max(0.0);
            let a = (core + arms).min(1.0);
            [255, 255, 255, (a * 255.0) as u8]
        })
        .collect()
}

impl WorldView for SparkleView {
    type Model = (Id<Effect>, Effect);
    type Params = (
        Commands<'static, 'static>,
        Res<'static, CurrentMap>,
        Res<'static, CameraRig>,
        Res<'static, CurveParamsRes>,
        Res<'static, SparkleAssets>,
        Query<'static, 'static, &'static Children>,
        Query<'static, 'static, (&'static mut Transform, &'static mut Mesh3d), With<Star>>,
    );

    fn models(map: &GameMap) -> impl Iterator<Item = &(Id<Effect>, Effect)> {
        map.effects.entries().filter(|(_, e)| {
            matches!(e.kind, EffectKind::Flatten(_) | EffectKind::LandBridge(_))
                || !e.reshaping(&map.terrain).is_empty()
        })
    }

    fn id((id, _): &(Id<Effect>, Effect)) -> u32 {
        id.raw()
    }

    fn spawn(
        (id, _): &(Id<Effect>, Effect),
        view: &mut EntityCommands,
        _: &mut SystemParamItem<Self::Params>,
    ) -> Option<Self> {
        view.insert((Transform::default(), Visibility::Visible));
        Some(SparkleView {
            id: id.raw(),
            entity: view.id(),
        })
    }

    fn update(
        &self,
        (_, effect): &(Id<Effect>, Effect),
        now: SimNow,
        (commands, map, rig, params, assets, children, stars): &mut SystemParamItem<Self::Params>,
    ) {
        let terrain = &map.0.terrain;
        let marks = marks(self.id, effect, terrain, now);
        let facing = Quat::from_rotation_y(rig.yaw) * Quat::from_rotation_x(-rig.pitch);
        let have = children
            .get(self.entity)
            .map(|c| c.to_vec())
            .unwrap_or_default();
        for (k, &star) in have.iter().enumerate() {
            let Ok((mut t, mut mesh)) = stars.get_mut(star) else {
                continue;
            };
            if let Some(f) = marks
                .get(k)
                .and_then(|m| assets.puffs.get(m.2?))
                .filter(|f| f.mesh != mesh.0)
            {
                mesh.0 = f.mesh.clone();
            }
            let pose = marks.get(k).and_then(|&(at, tw, _)| {
                render_pos(terrain, &Grounded { at, half: 0.0 }, rig.focus, &params.0)
                    .map(|ground| (ground + Vec3::Y * tw.rise, tw.size))
            });
            *t = match pose {
                Some((at, size)) => Transform {
                    translation: at,
                    rotation: facing,
                    scale: Vec3::splat(size),
                },
                None => Transform::from_scale(Vec3::ZERO),
            };
        }
        for mark in marks.iter().skip(have.len()) {
            let (mesh, material) = match mark.2.and_then(|f| assets.puffs.get(f)) {
                Some(f) => (&f.mesh, &f.material),
                None => (&assets.quad, &assets.material),
            };
            commands.spawn((
                Star,
                Mesh3d(mesh.clone()),
                MeshMaterial3d(material.clone()),
                Transform::from_scale(Vec3::ZERO),
                NotShadowCaster,
                crate::hover::NoOutline,
                ChildOf(self.entity),
            ));
        }
    }
}

pub struct SparklesPlugin;

impl Plugin for SparklesPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, load_assets).add_systems(
            Update,
            sync_views::<SparkleView>.after(crate::units::run_ticks),
        );
    }
}

fn load_assets(
    levels: Res<LevelList>,
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut images: ResMut<Assets<Image>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
) {
    let texture = Image::new(
        Extent3d {
            width: TEXTURE as u32,
            height: TEXTURE as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        star_texture(TEXTURE),
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    );
    let material = mats.add(StandardMaterial {
        base_color: COLOUR,
        base_color_texture: Some(images.add(texture)),
        alpha_mode: AlphaMode::Add,
        unlit: true,
        cull_mode: None,
        ..default()
    });
    let puffs = levels
        .original_art
        .then(|| {
            original_puffs(&levels.data_dir)
                .map_err(|e| warn!("original smoke puffs: {e}"))
                .ok()
        })
        .flatten()
        .unwrap_or_else(|| (0..PUFF_SOLID.len()).map(puff_frame).collect());
    let puffs = upload_frames(&puffs, &mut images, &mut meshes, &mut mats);
    commands.insert_resource(SparkleAssets {
        quad: meshes.add(Rectangle::new(1.0, 1.0)),
        material,
        puffs,
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use game_core::time::Tick;

    #[test]
    fn a_star_twinkles_at_its_own_phase() {
        let at = |tick: u32| SimNow {
            tick: Tick::from_wire(tick),
            frac: 0.5,
        };
        let poses: Vec<Twinkle> = (0..LOOP.get()).map(|t| twinkle(7, (3, 4), at(t))).collect();
        assert!(poses.iter().all(|t| t.size <= SIZE && t.rise >= LIFT));
        assert!(
            poses.iter().any(|t| t.size > SIZE * 0.8) && poses.iter().any(|t| t.size < SIZE * 0.2),
            "twinkles"
        );
        assert_eq!(
            twinkle(7, (3, 4), at(20)),
            twinkle(7, (3, 4), at(20 + LOOP.get())),
            "loops"
        );
        assert_ne!(
            twinkle(7, (3, 4), at(20)),
            twinkle(7, (3, 5), at(20)),
            "each cell its own phase"
        );
    }

    #[test]
    fn flattens_ring_grows_with_its_edge_dropping_small_ones() {
        let terrain = Heightmap::new(32);
        let mut e = game_core::flatten::effect(
            game_core::tribes::TribeId::Blue,
            (10 * 512, 10 * 512),
            &terrain,
        );
        let EffectKind::Flatten(flatten) = &mut e.kind else {
            unreachable!()
        };
        let widest = |f: &Flatten| {
            let ring = flatten_ring(f, 1.0);
            let far = |(at, _): &(Vec2, Twinkle)| at.distance(Vec2::splat(10.0)) * 512.0;
            (
                ring.len(),
                far(&ring[0]).round(),
                far(&ring[32.min(ring.len() - 1)]).round(),
            )
        };
        assert_eq!(widest(flatten).0, 32, "no trail yet");
        flatten.turn();
        assert_eq!(widest(flatten), (64, 341.0, 0.0));
        flatten.turn();
        assert_eq!(widest(flatten), (96, 682.0, 341.0), "380 inside 721, 1062");
    }

    #[test]
    fn a_bridge_point_smokes_with_one_puff_of_each_age() {
        let at = |turn| bridge_puffs(turn, 0.0).collect::<Vec<_>>();
        assert!(at(1).is_empty(), "not yet");
        assert_eq!(at(2), [0]);
        assert_eq!(at(3), [2, 0]);
        assert_eq!(at(6), [6, 5, 4, 2, 0], "5 turns each");
        assert_eq!(at(60), at(6), "steady");
        assert_eq!(puff_frame_at(4.99), 7);
    }

    #[test]
    fn our_puff_is_opaque_and_thins_out() {
        let solid = |k: usize| {
            let f = puff_frame(k);
            assert_eq!(f.rgba.len(), f.width * f.height * 4);
            let alphas: Vec<u8> = f.rgba.chunks(4).map(|p| p[3]).collect();
            assert!(alphas.iter().all(|&a| a == 0 || a == 255));
            alphas.iter().filter(|&&a| a == 255).count()
        };
        assert_eq!(std::array::from_fn(solid), PUFF_SOLID);
    }

    #[test]
    fn one_star_per_cell_touching_a_moving_point() {
        assert_eq!(cells_of(&[(5, 5)], 128), [(4, 4), (4, 5), (5, 4), (5, 5)]);
        assert_eq!(
            cells_of(&[(5, 5), (6, 5)], 128).len(),
            6,
            "shared cells once"
        );
        assert_eq!(
            cells_of(&[(0, 128)], 128),
            [(0, 127), (0, 0), (127, 127), (127, 0)]
                .iter()
                .copied()
                .collect::<std::collections::BTreeSet<_>>()
                .into_iter()
                .collect::<Vec<_>>(),
            "wrapped"
        );
    }

    #[test]
    fn the_star_is_bright_in_the_middle_along_its_arms_and_clear_in_the_corners() {
        let px = star_texture(TEXTURE);
        let alpha = |x: usize, y: usize| px[(y * TEXTURE + x) * 4 + 3];
        let mid = TEXTURE / 2;
        assert!(alpha(mid, mid) > 200 && alpha(mid, 3) > 0 && alpha(3, mid) > 0);
        assert_eq!((alpha(0, 0), alpha(3, 3)), (0, 0));
    }
}
