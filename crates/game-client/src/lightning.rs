//! Lightning seen (rev/fire.md "Lightning, from cast to corpse", "The look" [exe]), two world views (`views::WorldView`):
//! - its shot in flight (`TrailView`): a line of sparks laid behind it from the shaman, hanging where they are, to where
//!   the bolt will start (`trail`);
//! - the strike (`LightningView`): what is left of that line, a flash where the bolt starts, `BOLT_HEIGHT` over the ground,
//!   and the bolt from there down to the target: `STRANDS` strands (`joints`), forks down from each one's upper end
//!   (`fork`).
//!
//! Sparks and flash are the original's sprites with an install, else a star and a glow of ours. Everything is posed from
//! simulation time and seeded by the shot's or the effect's id, but the forks and the sprites' frames: others each drawn frame.

use crate::camera::{CameraRig, CurveParamsRes};
use crate::convert_flash::{birth_frame, original_sprites};
use crate::sim_time::{SimNow, TICK_SECS, seed};
use crate::site_shot::drawn_at;
use crate::sparkles::{mix, star_texture};
use crate::units::{FrameAsset, PIXEL, upload_frames};
use crate::views::{WorldView, sync_views};
use crate::world::{CurrentMap, LevelList};
use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::NoFrustumCulling;
use bevy::ecs::system::SystemParamItem;
use bevy::light::NotShadowCaster;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use game_core::effect::{Effect, EffectKind};
use game_core::id::Id;
use game_core::lightning::{BOLT_HEIGHT, STRIKE_TICKS, Strike, short_of};
use game_core::map::GameMap;
use game_core::spell::Spell;
use game_core::spell_shot::{STANDARD_SPEED, SpellShot, SpellShotId};
use game_core::time::Tick;
use game_core::unit::torus_delta;
use pop3_format::WORLD_UNITS_PER_CELL;

/// The strands of a bolt, end to end, and the turns they show [exe].
const STRANDS: usize = 8;
const STRANDS_TURNS: f32 = 3.0;
/// World units a strand spans in height, and how far aside the first joint would stray, each next one `STRAY_LESS` less [exe].
const STRAND_HEIGHT: f32 = 128.0;
const STRAY: f32 = 200.0;
const STRAY_LESS: f32 = 25.0;
/// Alpha of the strands and of a fork, and how wide their lines are (pixels) [exe].
const BOLT_ALPHA: f32 = 200.0 / 255.0;
const BOLT_WIDTH: f32 = 8.0;
const FORK_ALPHA: f32 = 128.0 / 255.0;
const FORK_WIDTH: f32 = 4.0;
/// A fork's size, and the pixels down (and at most aside) of each of its lines [exe]. Pixels are the sprites' here
/// (`units::PIXEL`) [ours: the screen's in the original, whatever the zoom].
const FORK_SIZE: u32 = 100;
const FORK_STEP: u32 = 12;
/// Over-bright (linear, above 1) so the tone mapping leaves it white rather than grey.
const WHITE: f32 = 4.0;

/// World units between two sparks of the line, how far aside each may be, and how long one lasts (turns), its first sprites
/// then its last [exe].
const SPARK_GAP: f32 = 70.0;
const SPARK_JITTER: f32 = 8.0;
const SPARK_TURNS: f32 = 7.0;
const SPARK_FIRST_TURNS: f32 = 4.0;
const SPARK_FRAMES: usize = 4;

const ORIGINAL_SPARK: std::ops::RangeInclusive<usize> = 322..=329;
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

/// Where a lightning's shot is on its way: how much of it is behind (0 to 1), and the turns the whole takes.
#[derive(Clone, Copy, Debug)]
struct Flight {
    done: f32,
    turns: f32,
}

impl Flight {
    fn new(from: Place, here: Place, aim: Place) -> Self {
        let (whole, left) = (way(from, aim).length(), way(here, aim).length());
        Self {
            done: 1.0 - left / whole.max(1.0),
            turns: whole / STANDARD_SPEED as f32,
        }
    }
}

/// The sparks still hanging along the line from `from` to `to`, `turns` after the shot was where `flight` says: each
/// born as it passed. Its `k`th is spark `k`, None before its birth and once out.
fn trail(
    from: Place,
    to: Place,
    flight: Flight,
    turns: f32,
) -> impl Iterator<Item = Option<Spark>> {
    let way = way(from, to);
    let length = way.length().max(1.0);
    let id = mix(from.0 as u32 | (from.1 as u32) << 16);
    (0..trail_len(from, to)).map(move |k| {
        let along = k as f32 * SPARK_GAP / length;
        let progress = ((flight.done - along) * flight.turns + turns) / SPARK_TURNS;
        let aside =
            |salt: u32| (seed(mix(id ^ mix((k as u32) << 8 | salt))) * 2.0 - 1.0) * SPARK_JITTER;
        (0.0..1.0).contains(&progress).then(|| Spark {
            at: Vec2::new(
                from.0 as f32 + way.x * along + aside(1),
                from.1 as f32 + way.z * along + aside(2),
            ),
            height: from.2 as f32 + way.y * along,
            progress,
        })
    })
}

/// The sprite of a spark `progress` through its life, at `step` of its loop, of `frames`.
fn spark_frame(progress: f32, step: u32, frames: usize) -> usize {
    let last = progress * SPARK_TURNS >= SPARK_FIRST_TURNS;
    (last as usize * SPARK_FRAMES + birth_frame(step, SPARK_FRAMES)) % frames.max(1)
}

/// The ends of a bolt's strands from `top` to the target `foot`, x and z (world units, unwrapped) and height between, in
/// shape `k` of the strike `id`: all but the first and the last stray, less and less downwards.
fn joints(id: u32, k: usize, top: Place, foot: Place) -> Vec<Vec3> {
    let way = way(top, foot);
    (0..=STRANDS)
        .map(|i| {
            let down = i as f32 / STRANDS as f32;
            let stray = if i == 0 {
                0.0
            } else {
                STRAY - STRAY_LESS * i as f32
            };
            let angle = seed(mix(id ^ mix((k * 64 + i) as u32))) * std::f32::consts::TAU;
            let aside = Vec2::from_angle(angle) * stray;
            Vec3::new(
                top.0 as f32 + way.x * down + aside.x,
                top.2 as f32 - STRAND_HEIGHT * i as f32,
                top.1 as f32 + way.z * down + aside.y,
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

/// A line of a fork, pixels right and up of where the first starts.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Twig {
    from: Vec2,
    to: Vec2,
    alpha: f32,
}

/// Adds to `out` a fork of `size` from `at`, going down to one side, and those starting along it; `roll` draws a number.
fn fork(roll: &mut impl FnMut() -> u32, size: u32, alpha: f32, at: Vec2, out: &mut Vec<Twig>) {
    if size <= 4 {
        return;
    }
    let (half, alpha) = (size / 2, alpha * 7.0 / 8.0);
    let length = half + roll() % half;
    let side = if roll().is_multiple_of(2) { 1.0 } else { -1.0 };
    let mut from = at;
    for _ in 0..length.div_ceil(FORK_STEP) {
        let to = from + Vec2::new(side * (roll() % FORK_STEP) as f32, -(FORK_STEP as f32));
        out.push(Twig { from, to, alpha });
        if roll().is_multiple_of(4) {
            fork(roll, half, alpha, to, out);
        }
        from = to;
    }
}

/// Our flash's size (cells) `turns` into the strike: at once at its largest, then dying down.
fn flash_size(turns: f32) -> f32 {
    FLASH_SIZE * (1.0 - turns / STRIKE_TICKS.get() as f32).clamp(0.0, 1.0)
}

/// Where a strike's bolt starts: `BOLT_HEIGHT` over the ground of `Strike::bolt`, or of the target.
fn top(map: &GameMap, e: &Effect, strike: &Strike) -> Place {
    over(map, strike.bolt.unwrap_or((e.x, e.z)))
}

/// Where the bolt of a shot in flight will start.
fn coming_top(map: &GameMap, s: &SpellShot) -> Place {
    let aim = (s.aim.0, s.aim.1);
    over(
        map,
        if s.follows.is_some() {
            aim
        } else {
            short_of(aim, (s.from.0, s.from.1))
        },
    )
}

fn over(map: &GameMap, (x, z): (u16, u16)) -> Place {
    (x, z, ground(map, (x, z)) + BOLT_HEIGHT)
}

fn ground(map: &GameMap, (x, z): (u16, u16)) -> i32 {
    map.terrain
        .height_at(x as u32, z as u32, WORLD_UNITS_PER_CELL)
}

/// A line to draw: its ends, how wide (cells) and how opaque.
#[derive(Clone, Copy, Debug)]
struct Line {
    from: Vec3,
    to: Vec3,
    width: f32,
    alpha: f32,
}

/// The lines of a bolt through `joints` (as drawn, None out of sight), and of a fork from each strand's upper end, on the
/// plane of the screen `right` and `up` span.
fn bolt_lines(
    joints: &[Option<Vec3>],
    (right, up): (Vec3, Vec3),
    roll: &mut impl FnMut() -> u32,
) -> Vec<Line> {
    let mut lines = Vec::new();
    for w in joints.windows(2) {
        let (Some(from), Some(to)) = (w[0], w[1]) else {
            continue;
        };
        lines.push(Line {
            from,
            to,
            width: BOLT_WIDTH * PIXEL,
            alpha: BOLT_ALPHA,
        });
        let mut twigs = Vec::new();
        fork(roll, FORK_SIZE, FORK_ALPHA, Vec2::ZERO, &mut twigs);
        let place = |p: Vec2| from + (right * p.x + up * p.y) * PIXEL;
        lines.extend(twigs.iter().map(|t| Line {
            from: place(t.from),
            to: place(t.to),
            width: FORK_WIDTH * PIXEL,
            alpha: t.alpha,
        }));
    }
    lines
}

/// Sets `mesh` to `lines`, each a flat ribbon turned to an eye looking along `ahead`, its texture's u going across it so
/// `cross_texture` makes it soft-edged.
fn draw_lines(mesh: &mut Mesh, lines: &[Line], ahead: Vec3) {
    let (mut positions, mut uvs, mut colours, mut indices) =
        (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for l in lines {
        let side = (l.to - l.from).cross(ahead).normalize_or_zero() * l.width / 2.0;
        let base = positions.len() as u32;
        for (p, u) in [
            (l.from - side, 0.0),
            (l.from + side, 1.0),
            (l.to + side, 1.0),
            (l.to - side, 0.0),
        ] {
            positions.push(p.to_array());
            uvs.push([u, 0.5]);
            colours.push([1.0, 1.0, 1.0, l.alpha]);
        }
        indices.extend([base, base + 1, base + 2, base, base + 2, base + 3]);
    }
    mesh.insert_attribute(
        Mesh::ATTRIBUTE_NORMAL,
        vec![[0.0, 0.0, 1.0]; positions.len()],
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colours);
    mesh.insert_indices(Indices::U32(indices));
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
        let frame = spark.and_then(|s| {
            let step = drawn.0.wrapping_add(mix(k as u32));
            frames.get(spark_frame(s.progress, step, frames.len()))
        });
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
        (map, _, _, assets, ..): &mut SystemParamItem<Params>,
    ) -> Option<Self> {
        view.insert((Transform::default(), Visibility::Visible));
        let mut sparks = Vec::new();
        let line = trail_len(s.from, coming_top(&map.0, s));
        view.with_children(|v| sparks = spawn_sparks(v, line, assets));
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
        let flight = Flight::new(s.from, here, s.aim);
        let top = coming_top(&params.0.0, s);
        show_sparks(&self.sparks, trail(s.from, top, flight, turns), params);
    }
}

/// One strike's view.
#[derive(Component)]
pub struct LightningView {
    lines: Handle<Mesh>,
    bolt: Entity,
    flash: Entity,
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
        (_, e): &(Id<Effect>, Effect),
        view: &mut EntityCommands,
        (map, _, _, assets, meshes, ..): &mut SystemParamItem<Params>,
    ) -> Option<Self> {
        let EffectKind::Lightning(strike) = &e.kind else {
            return None;
        };
        let mut mesh = Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        );
        let nowhere = Line {
            from: Vec3::ZERO,
            to: Vec3::Y,
            width: 0.0,
            alpha: 0.0,
        };
        draw_lines(&mut mesh, &[nowhere], Vec3::Z);
        let lines = meshes.add(mesh);
        let line = strike
            .from
            .map_or(0, |from| trail_len(from, top(&map.0, e, strike)));
        view.insert((Transform::default(), Visibility::Visible));
        let mut parts = None;
        view.with_children(|v| {
            let flash = &assets.flash.all[0];
            parts = Some((
                part(v, lines.clone(), assets.bolt.clone()),
                part(v, flash.mesh.clone(), flash.material.clone()),
                spawn_sparks(v, line, assets),
            ));
        });
        let (bolt, flash, trail) = parts?;
        view.commands().entity(bolt).insert(NoFrustumCulling);
        Some(LightningView {
            lines,
            bolt,
            flash,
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
        if let Some(from) = strike.from {
            let flight = Flight::new(from, foot, foot);
            show_sparks(&self.trail, trail(from, top, flight, turns), params);
        }

        let (map, rig, curve, assets, meshes, drawn, parts) = params;
        let from = drawn_at(&map.0, (top.0, top.1), top.2, rig, &curve.0);
        let bolt = from.zip(shape(turns)).and_then(|(from, k)| {
            let wrap = |v: f32| v.round() as i32 as u16;
            let ends: Vec<Option<Vec3>> = joints(id.raw(), k, top, foot)
                .iter()
                .map(|j| {
                    let at = (wrap(j.x), wrap(j.z));
                    drawn_at(&map.0, at, j.y as i32, rig, &curve.0).map(|p| p - from)
                })
                .collect();
            let mut n = mix(drawn.0 ^ mix(id.raw()));
            let mut roll = || {
                n = mix(n.wrapping_add(1));
                n >> 8
            };
            let eye = facing(rig);
            let lines = bolt_lines(&ends, (eye * Vec3::X, eye * Vec3::Y), &mut roll);
            let mut mesh = meshes.get_mut(&self.lines).filter(|_| !lines.is_empty())?;
            draw_lines(&mut mesh, &lines, eye * Vec3::Z);
            Some(Transform::from_translation(from))
        });
        show(parts, self.bolt, bolt, None);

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
        bolt: mats.add(white(1.0, across, AlphaMode::Blend)),
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shot_lays_20_sparks_a_turn_each_hanging_there_for_7() {
        let (from, turn) = ((64000u16, 512, 100), STANDARD_SPEED as u16);
        let after = |turns: u16| (from.0.wrapping_add(turns * turn), 512, 100);
        assert_eq!(
            trail_len(from, after(1)),
            21,
            "both ends, across the map's edge"
        );
        let there = Flight::new(from, after(2), after(2));
        assert_eq!((there.done, there.turns), (1.0, 2.0));
        let line: Vec<_> = trail(from, after(2), there, 0.0).collect();
        let first = line[0].unwrap();
        assert!((first.at - Vec2::new(64000.0, 512.0)).abs().max_element() <= SPARK_JITTER);
        assert!(
            (first.progress - 2.0 / SPARK_TURNS).abs() < 1e-5,
            "2 turns old"
        );
        let later = trail(from, after(2), there, 3.0).next().flatten().unwrap();
        assert_eq!((later.at, later.height), (first.at, 100.0), "hanging");
        let last = line.last().unwrap().unwrap();
        assert!(last.progress < 1e-3 && (last.at.x - 66800.0).abs() <= SPARK_JITTER + 1.0);
        let left = |turns| trail(from, after(2), there, turns).flatten().count();
        assert!(left(5.5) < left(0.0) && left(5.5) > 0, "the oldest are out");
        assert_eq!(left(SPARK_TURNS), 0);
        assert_eq!(left(-1.0), 21, "drawn a turn late: half the line laid");
        assert_eq!(
            trail(from, from, Flight::new(from, from, from), 0.0).count(),
            1
        );
    }

    #[test]
    fn a_shot_halfway_to_its_target_has_laid_half_the_line_to_the_bolts_start() {
        let (from, here, aim) = ((0, 0, 0), (2100, 0, 0), (4200, 0, 0));
        let top = (2664, 0, 1024);
        let laid = trail(from, top, Flight::new(from, here, aim), 0.0).flatten();
        let whole = trail_len(from, top);
        assert!(laid.count().abs_diff(whole / 2) <= 1);
    }

    #[test]
    fn a_spark_shows_its_first_4_sprites_for_4_turns_then_the_last_4() {
        let at = |turns: f32, step| spark_frame(turns / SPARK_TURNS, step, 8);
        assert_eq!([0, 1, 5].map(|s| at(0.0, s)), [0, 1, 1]);
        assert_eq!([0, 3].map(|s| at(4.1, s)), [4, 7]);
        assert_eq!(spark_frame(0.9, 3, 1), 0, "ours has one");
    }

    #[test]
    fn a_bolt_is_8_strands_straying_less_and_less_downwards_for_3_turns() {
        let (top, foot) = ((65000u16, 1000u16, 1500), (1000u16, 1000u16, 476));
        let j = joints(7, 1, top, foot);
        assert_eq!(j.len(), STRANDS + 1);
        assert_eq!(j[0], Vec3::new(65000.0, 1500.0, 1000.0));
        assert_eq!(
            j[STRANDS],
            Vec3::new(66536.0, 476.0, 1000.0),
            "across the edge"
        );
        for (i, p) in j.iter().enumerate().skip(1) {
            let line = Vec2::new(65000.0 + 192.0 * i as f32, 1000.0);
            let off = Vec2::new(p.x, p.z).distance(line);
            assert!((off - (200.0 - 25.0 * i as f32)).abs() < 0.1, "{i}: {off}");
        }
        assert_ne!(joints(7, 2, top, foot), j, "another shape each turn");
        assert_ne!(joints(8, 1, top, foot), j, "and each strike");
        assert_eq!(
            [-0.1, 0.0, 1.5, 2.9, 3.0].map(shape),
            [None, Some(0), Some(1), Some(2), None]
        );
    }

    #[test]
    fn a_fork_goes_down_to_one_side_with_smaller_ones_along_it() {
        let run = |mut n: u32| {
            let mut out = Vec::new();
            let mut roll = || {
                n = mix(n.wrapping_add(1));
                n >> 8
            };
            fork(&mut roll, FORK_SIZE, FORK_ALPHA, Vec2::ZERO, &mut out);
            out
        };
        let all: Vec<_> = (0..200).map(run).collect();
        assert!(all.iter().flatten().all(|t| t.from.y - t.to.y == 12.0));
        assert!(
            all.iter()
                .flatten()
                .all(|t| (t.to.x - t.from.x).abs() < 12.0)
        );
        let own = |f: &Vec<Twig>| f.iter().filter(|t| t.alpha == f[0].alpha).count();
        assert!(
            all.iter().all(|f| (5..=9).contains(&own(f))),
            "50 to 99 long"
        );
        assert!(all.iter().any(|f| f.len() > own(f)) && all.iter().all(|f| f.len() < 200));
        assert_ne!(all[0], all[1]);
    }

    #[test]
    fn a_strand_out_of_sight_is_left_out_with_its_fork() {
        let mut roll = || 1;
        let plane = (Vec3::X, Vec3::Y);
        let ends = [Some(Vec3::Y), Some(Vec3::ZERO), None, None];
        let lines = bolt_lines(&ends, plane, &mut roll);
        assert_eq!(lines.len(), 1 + 5, "a strand, and a fork 51 long");
        assert!(bolt_lines(&[None; 9], plane, &mut roll).is_empty());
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
