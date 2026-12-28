//! Lightning seen (rev/fire.md "Lightning, from cast to corpse" [exe]), two world views (`views::WorldView`):
//! - its shot in flight (`TrailView`): a line of falling sparks laid behind it from the shaman (`trail`);
//! - the strike (`LightningView`): what is left of that line, a flash and a burst of sparks where the bolt starts,
//!   `BOLT_HEIGHT` over the ground, and the bolt from there down to the target, thin white lines between the ends of
//!   `STRANDS` strands.
//!
//! Sparks and flash are the original's sprites with an install, else a star and a glow of ours. Everything is posed from
//! simulation time and seeded by the shot's or the effect's id.

use crate::camera::{CameraRig, CurveParamsRes};
use crate::convert_flash::{birth_frame, original_sprites};
use crate::sim_time::{SimNow, TICK_SECS, seed};
use crate::site_shot::drawn_at;
use crate::sparkles::{mix, star_texture};
use crate::units::{FrameAsset, upload_frames};
use crate::views::{WorldView, sync_views};
use crate::world::{CurrentMap, LevelList};
use bevy::asset::RenderAssetUsages;
use bevy::ecs::system::SystemParamItem;
use bevy::light::NotShadowCaster;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use game_core::effect::{Effect, EffectKind};
use game_core::id::Id;
use game_core::lightning::{BOLT_HEIGHT, STRIKE_TICKS, Strike};
use game_core::map::GameMap;
use game_core::spell::Spell;
use game_core::spell_shot::{STANDARD_SPEED, SpellShot, SpellShotId};
use game_core::time::Tick;
use game_core::unit::torus_delta;
use pop3_format::WORLD_UNITS_PER_CELL;

/// The strands of a bolt, end to end, and the turns they show [exe].
const STRANDS: usize = 8;
const STRANDS_TURNS: f32 = 3.0;
/// How far a joint of two strands strays sideways (cells), another way each turn [guess].
const STRAY: f32 = 0.3;
/// White at alpha 200 [exe], and as thin as still reads (cells).
const BOLT_ALPHA: f32 = 200.0 / 255.0;
const THICKNESS: f32 = 0.05;
/// Over-bright (linear, above 1) so the tone mapping leaves it white rather than grey.
const WHITE: f32 = 4.0;

/// World units between two sparks of the line [exe], and what one does: how long it lasts (turns, the smoke puff's, the
/// same object) and how far it falls meanwhile (world units) [guess].
const SPARK_GAP: f32 = 70.0;
const SPARK_TURNS: f32 = 7.0;
const SPARK_FALL: f32 = 100.0;
/// The burst where the bolt starts: its sparks, and how far they fly out (world units) [guess].
const BURST: usize = 12;
const BURST_REACH: f32 = 500.0;

const ORIGINAL_SPARK: std::ops::RangeInclusive<usize> = 322..=325;
const ORIGINAL_FLASH: std::ops::RangeInclusive<usize> = 1361..=1368;
/// Our own spark's and flash's largest size (cells).
const SPARK_SIZE: f32 = 0.2;
const FLASH_SIZE: f32 = 2.2;
const TEXTURE: usize = 32;

/// A spark: where (world units, unwrapped, and height) and how far through its life (0 to 1).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Spark {
    at: Vec2,
    height: f32,
    progress: f32,
}

impl Spark {
    fn drawn(&self, map: &GameMap, rig: &CameraRig, params: &CurveParamsRes) -> Option<Vec3> {
        let wrap = |v: f32| v.round() as i32 as u16;
        let at = (wrap(self.at.x), wrap(self.at.y));
        drawn_at(map, at, self.height as i32, rig, &params.0)
    }
}

type Place = (u16, u16, i32);

/// The way from `a` to `b`, the shortest round the torus.
fn way(a: Place, b: Place) -> Vec3 {
    Vec3::new(
        torus_delta(a.0, b.0) as f32,
        (b.2 - a.2) as f32,
        torus_delta(a.1, b.1) as f32,
    )
}

/// How many sparks a line from `a` to `b` has.
fn trail_len(a: Place, b: Place) -> usize {
    (way(a, b).length() / SPARK_GAP) as usize + 1
}

/// The sparks still falling along the line a shot laid from `from` to `to`, `turns` after it got there: each born as the
/// shot passed. Its `k`th is spark `k`, None once out.
fn trail(from: Place, to: Place, turns: f32) -> impl Iterator<Item = Option<Spark>> {
    let way = way(from, to);
    let length = way.length();
    (0..trail_len(from, to)).map(move |k| {
        let along = k as f32 * SPARK_GAP;
        let progress = ((length - along) / STANDARD_SPEED as f32 + turns) / SPARK_TURNS;
        let at = way * (along / length.max(1.0));
        (0.0..1.0).contains(&progress).then(|| Spark {
            at: Vec2::new(from.0 as f32 + at.x, from.1 as f32 + at.z),
            height: from.2 as f32 + at.y - SPARK_FALL * progress * progress,
            progress,
        })
    })
}

/// The burst of the strike `id` at `top`, `turns` in: sparks flying out every way, falling.
fn burst(id: u32, top: Place, turns: f32) -> impl Iterator<Item = Option<Spark>> {
    let progress = turns / SPARK_TURNS;
    (0..BURST).map(move |k| {
        let roll = |salt: u32| seed(mix(id ^ mix((k as u32) << 8 | salt)));
        let out = Vec2::from_angle((k as f32 + roll(1)) / BURST as f32 * std::f32::consts::TAU)
            * BURST_REACH
            * (0.4 + 0.6 * roll(2))
            * progress;
        (0.0..1.0).contains(&progress).then(|| Spark {
            at: Vec2::new(top.0 as f32, top.1 as f32) + out,
            height: top.2 as f32 + BURST_REACH * (roll(3) * progress - progress * progress),
            progress,
        })
    })
}

/// The joints of a bolt's strands, from its start (`(0, 1)`) to its target (`(0, 0)`), sideways (x, cells) and along it
/// (y), in shape `k` of the strike `id`.
fn joints(id: u32, k: usize) -> Vec<Vec2> {
    (0..=STRANDS)
        .map(|i| {
            let end = i == 0 || i == STRANDS;
            let roll = seed(id.wrapping_mul(31).wrapping_add((k * 64 + i) as u32)) * 2.0 - 1.0;
            Vec2::new(
                if end { 0.0 } else { roll * STRAY },
                1.0 - i as f32 / STRANDS as f32,
            )
        })
        .collect()
}

/// The shape a bolt shows `turns` into its strike, None once gone.
fn shape(turns: f32) -> Option<usize> {
    (0.0..STRANDS_TURNS)
        .contains(&turns)
        .then_some(turns as usize)
}

/// Our flash's size (cells) `turns` into the strike: at once at its largest, then dying down.
fn flash_size(turns: f32) -> f32 {
    FLASH_SIZE * (1.0 - turns / STRIKE_TICKS.get() as f32).clamp(0.0, 1.0)
}

/// Where a strike's bolt starts: `BOLT_HEIGHT` over the ground of `Strike::bolt`, or of the target.
fn top(map: &GameMap, e: &Effect, strike: &Strike) -> Place {
    let (x, z) = strike.bolt.unwrap_or((e.x, e.z));
    (x, z, ground(map, (x, z)) + BOLT_HEIGHT)
}

fn ground(map: &GameMap, (x, z): (u16, u16)) -> i32 {
    map.terrain
        .height_at(x as u32, z as u32, WORLD_UNITS_PER_CELL)
}

/// A flat ribbon along `points` (x sideways, y up, z 0), `thickness` wide, its texture's u going across it (0 on one
/// side, 1 on the other) so `cross_texture` makes it soft-edged.
fn ribbon(points: &[Vec2], thickness: f32) -> Mesh {
    let (mut positions, mut uvs, mut indices) = (Vec::new(), Vec::new(), Vec::new());
    for w in points.windows(2) {
        let side = (w[1] - w[0]).perp().normalize_or_zero() * thickness / 2.0;
        let base = positions.len() as u32;
        for (p, u) in [
            (w[0] - side, 0.0),
            (w[0] + side, 1.0),
            (w[1] + side, 1.0),
            (w[1] - side, 0.0),
        ] {
            positions.push([p.x, p.y, 0.0]);
            uvs.push([u, 0.5]);
        }
        indices.extend([base, base + 1, base + 2, base, base + 2, base + 3]);
    }
    let n = positions.len();
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 0.0, 1.0]; n])
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
    .with_inserted_indices(Indices::U32(indices))
}

/// Across a ribbon: opaque on its centre line, clear at its edges (RGBA, `size` x 1).
fn cross_texture(size: usize) -> Vec<u8> {
    (0..size)
        .flat_map(|i| {
            let d = ((i as f32 + 0.5) / size as f32 * 2.0 - 1.0).abs();
            [255, 255, 255, ((1.0 - d).powf(1.5) * 255.0) as u8]
        })
        .collect()
}

/// A soft round glow, white in the middle, clear at the edge (RGBA, `size` x `size`).
pub(crate) fn glow_texture(size: usize) -> Vec<u8> {
    let c = (size as f32 - 1.0) / 2.0;
    (0..size * size)
        .flat_map(|i| {
            let r = (((i % size) as f32 - c).powi(2) + ((i / size) as f32 - c).powi(2)).sqrt() / c;
            [
                255,
                255,
                255,
                ((1.0 - r).clamp(0.0, 1.0).powi(2) * 255.0) as u8,
            ]
        })
        .collect()
}

/// A sprite's frames: the original's, or our single one.
struct Frames {
    all: Vec<FrameAsset>,
    original: bool,
}

#[derive(Resource)]
pub struct LightningAssets {
    spark: Frames,
    flash: Frames,
    bolt: Handle<StandardMaterial>,
}

#[derive(Component)]
pub struct LightningPart;

type Parts = Query<
    'static,
    'static,
    (
        &'static mut Transform,
        &'static mut Visibility,
        &'static mut Mesh3d,
        &'static mut MeshMaterial3d<StandardMaterial>,
    ),
    With<LightningPart>,
>;

type Params = (
    Res<'static, CurrentMap>,
    Res<'static, CameraRig>,
    Res<'static, CurveParamsRes>,
    Res<'static, LightningAssets>,
    ResMut<'static, Assets<Mesh>>,
    Res<'static, bevy::diagnostic::FrameCount>,
    Parts,
);

fn part(
    v: &mut ChildSpawnerCommands,
    mesh: Handle<Mesh>,
    material: Handle<StandardMaterial>,
) -> Entity {
    v.spawn((
        LightningPart,
        Mesh3d(mesh),
        MeshMaterial3d(material),
        Transform::default(),
        Visibility::Hidden,
        NotShadowCaster,
        crate::hover::NoOutline,
    ))
    .id()
}

fn facing(rig: &CameraRig) -> Quat {
    Quat::from_rotation_y(rig.yaw) * Quat::from_rotation_x(-rig.pitch)
}

/// Shows `part` as `frame` at `place`, `size` big, or hides it.
fn show(
    parts: &mut Query<
        (
            &mut Transform,
            &mut Visibility,
            &mut Mesh3d,
            &mut MeshMaterial3d<StandardMaterial>,
        ),
        With<LightningPart>,
    >,
    part: Entity,
    pose: Option<Transform>,
    frame: Option<&FrameAsset>,
) {
    let Ok((mut t, mut vis, mut mesh, mut material)) = parts.get_mut(part) else {
        return;
    };
    let Some(pose) = pose else {
        vis.set_if_neq(Visibility::Hidden);
        return;
    };
    *t = pose;
    if let Some(f) = frame
        && (mesh.0 != f.mesh || material.0 != f.material)
    {
        (mesh.0, material.0) = (f.mesh.clone(), f.material.clone());
    }
    vis.set_if_neq(Visibility::Inherited);
}

fn show_sparks(
    pool: &[Entity],
    sparks: impl Iterator<Item = Option<Spark>>,
    (map, rig, params, assets, _, drawn, parts): &mut SystemParamItem<Params>,
) {
    let mut sparks = sparks;
    for (k, &entity) in pool.iter().enumerate() {
        let spark = sparks.next().flatten();
        let frames = &assets.spark.all;
        let frame = frames.get(birth_frame(drawn.0.wrapping_add(k as u32), frames.len()));
        let pose = spark.and_then(|s| {
            let size = if assets.spark.original {
                1.0
            } else {
                SPARK_SIZE * (1.0 - s.progress)
            };
            Some(Transform {
                translation: s.drawn(&map.0, rig, params)?,
                rotation: facing(rig),
                scale: Vec3::splat(size),
            })
        });
        show(parts, entity, pose, frame);
    }
}

fn spawn_sparks(v: &mut ChildSpawnerCommands, n: usize, assets: &LightningAssets) -> Vec<Entity> {
    let f = &assets.spark.all[0];
    (0..n)
        .map(|_| part(v, f.mesh.clone(), f.material.clone()))
        .collect()
}

/// The line of sparks behind a lightning's shot.
#[derive(Component)]
pub struct TrailView {
    sparks: Vec<Entity>,
}

impl WorldView for TrailView {
    type Model = (SpellShotId, SpellShot);
    type Params = Params;

    fn models(map: &GameMap) -> impl Iterator<Item = &(SpellShotId, SpellShot)> {
        map.spell_shots
            .entries()
            .filter(|(_, s)| matches!(s.spell, Spell::Lightning { .. }))
    }

    fn id((id, _): &(SpellShotId, SpellShot)) -> u32 {
        id.raw()
    }

    fn spawn(
        (_, s): &(SpellShotId, SpellShot),
        view: &mut EntityCommands,
        (_, _, _, assets, ..): &mut SystemParamItem<Params>,
    ) -> Option<Self> {
        view.insert((Transform::default(), Visibility::Visible));
        let mut sparks = Vec::new();
        view.with_children(|v| sparks = spawn_sparks(v, trail_len(s.from, s.aim), assets));
        Some(TrailView { sparks })
    }

    fn update(
        &self,
        (_, s): &(SpellShotId, SpellShot),
        now: SimNow,
        params: &mut SystemParamItem<Params>,
    ) {
        let here = (s.at.0, s.at.1, s.height);
        let turns = now.secs_since(params.0.0.now) / TICK_SECS;
        show_sparks(&self.sparks, trail(s.from, here, turns), params);
    }
}

/// One strike's view.
#[derive(Component)]
pub struct LightningView {
    shapes: Vec<Handle<Mesh>>,
    bolt: Entity,
    flash: Entity,
    burst: Vec<Entity>,
    trail: Vec<Entity>,
}

impl WorldView for LightningView {
    type Model = (Id<Effect>, Effect);
    type Params = Params;

    fn models(map: &GameMap) -> impl Iterator<Item = &(Id<Effect>, Effect)> {
        map.effects
            .entries()
            .filter(|(_, e)| matches!(e.kind, EffectKind::Lightning(_)))
    }

    fn id((id, _): &(Id<Effect>, Effect)) -> u32 {
        id.raw()
    }

    fn spawn(
        (id, e): &(Id<Effect>, Effect),
        view: &mut EntityCommands,
        (map, _, _, assets, meshes, ..): &mut SystemParamItem<Params>,
    ) -> Option<Self> {
        let EffectKind::Lightning(strike) = &e.kind else {
            return None;
        };
        let shapes: Vec<Handle<Mesh>> = (0..STRANDS_TURNS as usize)
            .map(|k| meshes.add(ribbon(&joints(id.raw(), k), THICKNESS)))
            .collect();
        let line = strike.from.map_or(0, |from| {
            trail_len(from, (e.x, e.z, ground(&map.0, (e.x, e.z))))
        });
        view.insert((Transform::default(), Visibility::Visible));
        let mut parts = None;
        view.with_children(|v| {
            let flash = &assets.flash.all[0];
            parts = Some((
                part(v, shapes[0].clone(), assets.bolt.clone()),
                part(v, flash.mesh.clone(), flash.material.clone()),
                spawn_sparks(v, BURST, assets),
                spawn_sparks(v, line, assets),
            ));
        });
        let (bolt, flash, burst, trail) = parts?;
        Some(LightningView {
            shapes,
            bolt,
            flash,
            burst,
            trail,
        })
    }

    fn update(
        &self,
        (id, e): &(Id<Effect>, Effect),
        now: SimNow,
        params: &mut SystemParamItem<Params>,
    ) {
        let EffectKind::Lightning(strike) = &e.kind else {
            return;
        };
        let start = Tick::from_wire(params.0.0.now.to_wire().wrapping_sub(e.left.done().get()));
        let turns = now.secs_since(start) / TICK_SECS;
        let foot = (e.x, e.z, ground(&params.0.0, (e.x, e.z)));
        let top = top(&params.0.0, e, strike);
        show_sparks(&self.burst, burst(id.raw(), top, turns), params);
        if let Some(from) = strike.from {
            show_sparks(&self.trail, trail(from, foot, turns), params);
        }

        let (map, rig, curve, assets, _, drawn, parts) = params;
        let place = |p: Place| drawn_at(&map.0, (p.0, p.1), p.2, rig, &curve.0);
        let (from, to) = (place(top), place(foot));
        let bolt = shape(turns).zip(from.zip(to));
        if let Some((k, _)) = bolt
            && let Ok((_, _, mut mesh, _)) = parts.get_mut(self.bolt)
            && mesh.0 != self.shapes[k]
        {
            mesh.0 = self.shapes[k].clone();
        }
        let pose = bolt.map(|(_, (from, to))| Transform {
            translation: to,
            rotation: Quat::from_rotation_arc(Vec3::Y, (from - to).normalize_or(Vec3::Y))
                * Quat::from_rotation_y(rig.yaw),
            scale: Vec3::new(1.0, (from - to).length(), 1.0),
        });
        show(parts, self.bolt, pose, None);

        let flash = &assets.flash;
        let size = if flash.original {
            1.0
        } else {
            flash_size(turns)
        };
        let lit = (0.0..STRIKE_TICKS.get() as f32).contains(&turns);
        show(
            parts,
            self.flash,
            from.filter(|_| lit).map(|translation| Transform {
                translation,
                rotation: facing(rig),
                scale: Vec3::splat(size),
            }),
            flash.all.get(birth_frame(drawn.0, flash.all.len())),
        );
    }
}

pub struct LightningPlugin;

impl Plugin for LightningPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, load_assets).add_systems(
            Update,
            (sync_views::<TrailView>, sync_views::<LightningView>).after(crate::units::run_ticks),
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
    let white = |alpha, texture: Handle<Image>, alpha_mode| StandardMaterial {
        base_color: Color::linear_rgba(WHITE, WHITE, WHITE, alpha),
        base_color_texture: Some(texture),
        alpha_mode,
        unlit: true,
        cull_mode: None,
        ..default()
    };
    let picture = |width: usize, height: usize, pixels| {
        Image::new(
            Extent3d {
                width: width as u32,
                height: height as u32,
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            pixels,
            TextureFormat::Rgba8UnormSrgb,
            RenderAssetUsages::default(),
        )
    };
    let quad = meshes.add(Rectangle::new(1.0, 1.0));
    let mut frames = |range, what, ours: Vec<u8>| {
        let originals = levels
            .original_art
            .then(|| {
                original_sprites(&levels.data_dir, range)
                    .map_err(|e| warn!("original {what}: {e}"))
                    .ok()
            })
            .flatten()
            .unwrap_or_default();
        if !originals.is_empty() {
            return Frames {
                all: upload_frames(&originals, &mut images, &mut meshes, &mut mats),
                original: true,
            };
        }
        let texture = images.add(picture(TEXTURE, TEXTURE, ours));
        Frames {
            all: vec![FrameAsset {
                mesh: quad.clone(),
                material: mats.add(white(1.0, texture, AlphaMode::Add)),
            }],
            original: false,
        }
    };
    let spark = frames(ORIGINAL_SPARK, "sparks", star_texture(TEXTURE));
    let flash = frames(ORIGINAL_FLASH, "lightning flash", glow_texture(TEXTURE));
    let across = images.add(picture(TEXTURE, 1, cross_texture(TEXTURE)));
    commands.insert_resource(LightningAssets {
        spark,
        flash,
        bolt: mats.add(white(BOLT_ALPHA, across, AlphaMode::Blend)),
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shot_lays_20_sparks_a_turn_each_going_out_after_its_own_life() {
        let (from, turn) = ((64000u16, 512, 100), STANDARD_SPEED as u16);
        let after = |turns: u16| (from.0.wrapping_add(turns * turn), 512, 100);
        assert_eq!(
            trail_len(from, after(1)),
            21,
            "both ends, across the map's edge"
        );
        let line: Vec<_> = trail(from, after(2), 0.0).collect();
        let first = line[0].unwrap();
        assert_eq!(first.at, Vec2::new(64000.0, 512.0));
        assert!(
            (first.progress - 2.0 / SPARK_TURNS).abs() < 1e-5,
            "2 turns old"
        );
        assert!(first.height < 100.0, "falling");
        let last = line.last().unwrap().unwrap();
        assert!(last.progress < 1e-3 && (last.at.x - 66800.0).abs() < 1.0);
        let left = |turns| trail(from, after(2), turns).flatten().count();
        assert!(left(5.5) < left(0.0) && left(5.5) > 0, "the oldest are out");
        assert_eq!(left(SPARK_TURNS), 0);
        assert_eq!(left(-1.0), 21, "drawn a turn late: half the line laid");
        assert_eq!(trail(from, from, 0.0).flatten().count(), 1, "no way at all");
    }

    #[test]
    fn a_burst_flies_out_and_falls() {
        let top = (1000, 1000, 1200);
        let at = |turns| burst(3, top, turns).flatten().collect::<Vec<_>>();
        assert_eq!(at(0.0).len(), BURST);
        assert!(at(0.0).iter().all(|s| s.at == Vec2::splat(1000.0)));
        let late = at(6.0);
        assert!(
            late.iter()
                .all(|s| s.at != Vec2::splat(1000.0) && s.height < 1200.0)
        );
        assert_eq!(at(6.0), late, "the same strike looks the same");
        assert!(at(-0.1).is_empty() && at(SPARK_TURNS).is_empty());
    }

    #[test]
    fn a_bolt_is_8_strands_between_its_ends_for_3_turns() {
        let j = joints(7, 1);
        assert_eq!(
            (j.len(), j[0], j[STRANDS]),
            (STRANDS + 1, Vec2::Y, Vec2::ZERO)
        );
        assert!(j.iter().all(|p| p.x.abs() <= STRAY) && j.windows(2).all(|w| w[1].y < w[0].y));
        assert_ne!(joints(7, 2), j, "another shape each turn");
        assert_ne!(joints(8, 1), j, "and each strike");
        assert_eq!(
            [-0.1, 0.0, 1.5, 2.9, 3.0].map(shape),
            [None, Some(0), Some(1), Some(2), None]
        );
    }

    #[test]
    fn a_strikes_bolt_starts_over_its_own_point_or_straight_over_a_person() {
        let map = GameMap::sandbox_units();
        let (at, from) = ((20000, 20000), Some((10000, 20000, 0)));
        let start = |person| {
            let e = game_core::lightning::effect_from(
                game_core::tribes::TribeId::Blue,
                at,
                from,
                person,
            );
            let EffectKind::Lightning(strike) = e.kind.clone() else {
                unreachable!()
            };
            top(&map, &e, &strike)
        };
        let over = |x, z| (x, z, ground(&map, (x, z)) + BOLT_HEIGHT);
        assert_eq!(start(false), over(20000 - 1536, 20000));
        assert_eq!(start(true), over(20000, 20000));
    }

    #[test]
    fn our_flash_dies_down() {
        assert_eq!(flash_size(0.0), FLASH_SIZE);
        assert_eq!(flash_size(STRIKE_TICKS.get() as f32), 0.0);
    }

    #[test]
    fn a_ribbon_is_soft_across_and_opaque_on_its_line() {
        let t = cross_texture(32);
        let alpha = |i: usize| t[i * 4 + 3];
        assert!(alpha(15) > 230 && alpha(0) < 10 && alpha(31) < 10);
    }
}
