//! Totems on the map (`GameMap::totems`): the original objects of their look, textured from the
//! level theme's atlas and seen from the front only like buildings, their flames animated; otherwise
//! (or with `--no-original`) a plain stone pillar. Animated (docs/specs/worship.md):
//! - the stone totem, once it gave, turns every slab's bottom ring by `TOTAL_TURN` (`twisted`, from
//!   object 1 towards object 3); exhausted, it sinks under the ground and is gone;
//! - the stone head nods at all times (`nod_angle`), its head split from its pedestal (`split_head`).
//!
//! Any totem raises rock dust while it rises or sinks (`ground_dust`). The generated stand-ins do the same with
//! blocks. Redrawn when the totems' layout changes (`totem_layout`), not on every terrain change.

use crate::flame::{self, Flame, FlameFrames};
use crate::game_frame::GameYaw;
use crate::ground_dust::{DustBursts, schedule};
use crate::grounded::Grounded;
use crate::original_models::{OriginalObjects, atlas_image, object_mesh, solid_part, to_mesh};
use crate::sim_time::{SimNow, ticks_f32};
use crate::units::SimClock;
use crate::world::{CurrentMap, LevelList};
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use bevy::render::render_resource::Face;
use game_core::time::Tick;
use game_core::totem::{RISE_PER_TICK, TURN_TICKS, Totem, TotemKind};
use game_core::tribes::TribeId;
use pop3_format::catalog::{
    PRAYER_TOTEM, STONE_HEAD, TOTEM, TOTEM_ANIMATED, TOTEM_POLES, WINGED_DEATH_PERCHED,
    WINGED_DEATH_TOTEM,
};
use pop3_format::{Atlas, Object, Theme, WORLD_UNITS_PER_CELL};
use std::f32::consts::TAU;

/// Theme whose atlas textures totems on maps without one.
const DEFAULT_THEME: u8 = 0;
/// Footprint half size (cells): the totem rests on the lowest ground under it.
pub const HALF: f32 = 0.4;
/// The generated stand-in pillar (cells) and its colour.
const PILLAR: Vec3 = Vec3::new(0.45, 1.3, 0.45);
const PILLAR_STONE: Color = Color::srgb(0.5, 0.48, 0.44);
/// The generated stone totem: blocks stacked from the ground, each this high, narrowing upwards.
const BLOCKS: usize = 5;
const BLOCK_HIGH: f32 = 0.3;
/// How far every slab's bottom ring turns once the stone totem gave: 64° and a full turn.
pub const TOTAL_TURN: f32 = (64.0 + 360.0) * std::f32::consts::PI / 180.0;
/// A point whose angle differs more than this (radians) between objects 1 and 3 is on a ring that turns.
const TURNING: f32 = 0.05;
/// The stone head: its head is every face at or above this height (world units, its pedestal's top),
/// nodding about a horizontal axis there by `NOD_DEG` each way, one nod every `NOD_SECS`.
const NECK: i16 = 324;
const NOD_DEG: f32 = 6.0;
pub const NOD_SECS: f32 = 1.6;
/// Five nods: the nod's loop in whole ticks (`SimNow::secs_in`).
const NODS_LOOP: game_core::time::Ticks = game_core::time::Ticks::secs(8);

/// The view of the totem `id`, and the height of its top (cells).
#[derive(Component)]
pub struct TotemView {
    pub id: game_core::totem::TotemId,
    pub top: f32,
}

/// What sinks of a totem: its meshes.
#[derive(Component)]
struct TotemBody;

/// A totem's outline for its dust (`ground_dust::schedule`: its model's points, world units from its origin), and
/// whether its rise's and its sink's bursts are in its `DustBursts` yet.
#[derive(Component)]
struct TotemDust {
    outline: Vec<[i32; 3]>,
    rise: bool,
    sink: bool,
}

/// The stone totem's rocks, posed from objects 1 and 3 at the turn `shown` (thousandths).
#[derive(Component)]
struct StoneRocks {
    shown: Option<u16>,
}

/// A block of the generated stone totem, `0` the base (it never turns).
#[derive(Component)]
struct RockBlock(usize);

/// The stone head's head, turning about its neck.
#[derive(Component)]
struct NodPivot;

/// The queries of the parts `animate_totems` moves, kept apart (Bevy needs them disjoint).
type Bodies<'w, 's> = Query<
    'w,
    's,
    (&'static mut Transform, &'static mut Visibility),
    (With<TotemBody>, Without<NodPivot>, Without<RockBlock>),
>;
type Blocks<'w, 's> = Query<
    'w,
    's,
    (&'static RockBlock, &'static mut Transform),
    (Without<TotemBody>, Without<NodPivot>),
>;
type Pivots<'w, 's> = Query<'w, 's, &'static mut Transform, (With<NodPivot>, Without<TotemBody>)>;

pub struct TotemsPlugin;

impl Plugin for TotemsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            (respawn_totems, animate_totems, schedule_dust).chain(),
        );
    }
}

/// The original objects drawing a totem of `kind`, at the same origin.
pub fn totem_objects(kind: TotemKind) -> Vec<usize> {
    match kind {
        TotemKind::Totem => vec![TOTEM],
        TotemKind::WingedDeath => vec![WINGED_DEATH_TOTEM, WINGED_DEATH_PERCHED],
        TotemKind::Prayer => vec![PRAYER_TOTEM],
        TotemKind::StoneHead => vec![STONE_HEAD],
        TotemKind::Pole(k) => vec![TOTEM_POLES[k as usize % TOTEM_POLES.len()]],
    }
}

fn ease(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    0.5 - 0.5 * (std::f32::consts::PI * x).cos()
}

/// How far the stone totem's rings have turned (0 to 1), `alpha` into the current tick: eased over `TURN_TICKS`
/// from its gauge filling (a delayed one, `Totem::firing`) or its gift (the others). A gift that leaves it in use
/// re-arms it: it snaps back to its fresh pose one turn after the gift for a delayed one (rev/worship.md "Worship:
/// totem re-arm, head damage, gift effects, cinematic, prison" [exe]), once turned for the others [ours]; its last
/// gift, or a negative `NumOccurences`, leaves it turned for good.
pub fn turn_fraction(t: &Totem, alpha: f32) -> f32 {
    if let Some(f) = t.firing {
        return ease((f.left.done().get() as f32 + alpha) / ticks_f32(TURN_TICKS));
    }
    if t.given == 0 {
        return 0.0;
    }
    let turned = t.is_exhausted();
    if t.delayed {
        return if turned || t.since_given < 1 {
            1.0
        } else {
            0.0
        };
    }
    let into = t.since_given as f32 + alpha;
    if !turned && into >= ticks_f32(TURN_TICKS) {
        return 0.0;
    }
    ease(into / ticks_f32(TURN_TICKS))
}

/// How deep (cells) an exhausted totem has sunk, `alpha` into the current tick: `RISE_PER_TICK` a tick from its
/// last gift down to its look's depth (`Totem::sunk_depth`), smoothed between ticks.
pub fn sink_depth(t: &Totem, alpha: f32) -> f32 {
    let Some(m) = t.ticks_sunk() else { return 0.0 };
    let full = game_core::totem::Rise::of(t.kind).from as f32;
    let shown = if m < t.sink_ticks() {
        (RISE_PER_TICK as f32 * (m as f32 + alpha)).min(full)
    } else {
        full
    };
    shown / WORLD_UNITS_PER_CELL as f32
}

/// The depths of a totem sinking to `to` world units, a tick each from 0 (`Totem::sunk_depth`).
pub fn sink_depths(to: u16) -> impl Iterator<Item = i32> {
    (0..)
        .map(|m| RISE_PER_TICK as i32 * m)
        .take_while(move |&d| d < to as i32)
        .chain(std::iter::once(to as i32))
}

/// The depths of a totem rising from `from` world units, a tick each (`game_core::totem::Rise`), till it is up.
pub fn rise_depths(from: u16) -> impl Iterator<Item = i32> {
    (0..)
        .map(move |m| from as i32 - RISE_PER_TICK as i32 * m)
        .take_while(|&d| d > 0)
}

/// The generated stand-in's outline for its dust: a ring round its footprint, every 32 world units up its height.
fn stand_in_outline(top: f32) -> Vec<[i32; 3]> {
    let (r, top) = (
        HALF * 0.75 * WORLD_UNITS_PER_CELL as f32,
        (top * WORLD_UNITS_PER_CELL as f32) as i32,
    );
    (0..=top / 32)
        .flat_map(|h| {
            (0..8).map(move |k| {
                let a = (k as f32 + 0.5 * (h % 2) as f32) * TAU / 8.0;
                [(r * a.cos()) as i32, h * 32, (r * a.sin()) as i32]
            })
        })
        .collect()
}

/// How far under the ground a totem a trigger created still is, cells, `alpha` of the way into the next tick
/// (`game_core::totem::Rise`: world units, as the model's own).
pub fn rise_depth(t: &Totem, alpha: f32) -> f32 {
    let Some(r) = t.rising else { return 0.0 };
    let shown = if r.moving() {
        (r.depth as f32 - RISE_PER_TICK as f32 * alpha).max(0.0)
    } else {
        r.depth as f32
    };
    shown / pop3_format::WORLD_UNITS_PER_CELL as f32
}

/// The stone totem with its rings turned `fraction` of the way: each point on a ring that turns
/// between object 1 (`stored`) and object 3 (`turned`) goes round the centre axis by `TOTAL_TURN`
/// times `fraction` (the way object 3 turns it), its radius towards object 3's.
pub fn twisted(stored: &Object, turned: &Object, fraction: f32) -> Object {
    let points = stored
        .points
        .iter()
        .zip(&turned.points)
        .map(|(p, q)| {
            let (a0, a1) = (
                (p[2] as f32).atan2(p[0] as f32),
                (q[2] as f32).atan2(q[0] as f32),
            );
            let delta = (a1 - a0 + std::f32::consts::PI).rem_euclid(TAU) - std::f32::consts::PI;
            if delta.abs() <= TURNING {
                return *p;
            }
            let (r0, r1) = (
                (p[0] as f32).hypot(p[2] as f32),
                (q[0] as f32).hypot(q[2] as f32),
            );
            let (r, a) = (
                r0 + (r1 - r0) * fraction.clamp(0.0, 1.0),
                a0 + delta.signum() * TOTAL_TURN * fraction,
            );
            [
                (r * a.cos()).round() as i16,
                p[1],
                (r * a.sin()).round() as i16,
            ]
        })
        .collect();
    Object {
        points,
        faces: stored.faces.clone(),
        scale: stored.scale,
    }
}

/// The stone head split at its neck: its pedestal, and its head (every face with all its points at
/// `NECK` or above) moved so the neck is its origin.
pub fn split_head(obj: &Object) -> (Object, Object) {
    let (head, pedestal): (Vec<_>, Vec<_>) = obj
        .faces
        .iter()
        .cloned()
        .partition(|f| f.points.iter().all(|&i| obj.points[i as usize][1] >= NECK));
    let lowered = obj
        .points
        .iter()
        .map(|p| [p[0], p[1] - NECK, p[2]])
        .collect();
    (
        Object {
            points: obj.points.clone(),
            faces: pedestal,
            scale: obj.scale,
        },
        Object {
            points: lowered,
            faces: head,
            scale: obj.scale,
        },
    )
}

/// Whether a stone head nods: only while its trigger is active, still able to give (rev/camera.md "Scenery
/// looks: plants and prayer heads": held on its first frame once inactive).
pub fn nods(t: &game_core::totem::Totem) -> bool {
    t.is_up() && !t.is_exhausted()
}

/// The stone head's nod (radians) at `secs`: `NOD_DEG` each way, one nod every `NOD_SECS`.
pub fn nod_angle(secs: f32) -> f32 {
    NOD_DEG.to_radians() * (TAU * secs / NOD_SECS).sin()
}

/// The theme atlas as a front-faced material, None without original files.
fn original_material(
    levels: &LevelList,
    theme: u8,
    images: &mut Assets<Image>,
    mats: &mut Assets<StandardMaterial>,
) -> Option<Handle<StandardMaterial>> {
    if !levels.original_art {
        return None;
    }
    let load = || -> Result<_, pop3_format::LevelError> {
        Ok((
            Atlas::load(&levels.data_dir, theme)?,
            Theme::load(&levels.data_dir, theme)?,
        ))
    };
    let (atlas, palette) = load()
        .map_err(|e| warn!("totem atlas for theme {theme}: {e}"))
        .ok()?;
    Some(mats.add(StandardMaterial {
        base_color_texture: Some(images.add(atlas_image(&atlas, &palette.palette))),
        alpha_mode: AlphaMode::Mask(0.5),
        perceptual_roughness: 0.95,
        cull_mode: Some(Face::Back),
        ..default()
    }))
}

/// What the totem views are drawn from, besides the map's theme: each totem's id, kind and place (its rise, turn,
/// nod and sink are `animate_totems`'s).
pub fn totem_layout(
    map: &game_core::map::GameMap,
) -> Vec<(game_core::totem::TotemId, TotemKind, u16, u16)> {
    map.totems
        .iter()
        .map(|t| (t.id, t.kind, t.x, t.z))
        .collect()
}

type TotemsDrawn = (
    u32,
    bool,
    Option<u8>,
    Vec<(game_core::totem::TotemId, TotemKind, u16, u16)>,
);

/// One view per totem, by its id, drawn again only when the totems' layout changes (`totem_layout`, a new map).
#[allow(clippy::too_many_arguments)]
fn respawn_totems(
    mut commands: Commands,
    map: Res<CurrentMap>,
    levels: Res<LevelList>,
    objects: Res<OriginalObjects>,
    existing: Query<Entity, With<TotemView>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut images: ResMut<Assets<Image>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    mut flame_frames: ResMut<FlameFrames>,
    clock: Res<SimClock>,
    mut drawn: Local<Option<TotemsDrawn>>,
) {
    if !map.is_changed() {
        return;
    }
    let key = (
        clock.game,
        levels.original_art,
        map.0.theme,
        totem_layout(&map.0),
    );
    if !crate::views::layout_changed(&mut drawn, key) {
        return;
    }
    for e in &existing {
        commands.entity(e).despawn();
    }
    if map.0.totems.is_empty() {
        return;
    }
    let theme = map.0.theme.unwrap_or(DEFAULT_THEME);
    let material = original_material(&levels, theme, &mut images, &mut mats);
    let bank = objects.0.as_ref().filter(|_| material.is_some());
    let stone = mats.add(StandardMaterial {
        base_color: PILLAR_STONE,
        perceptual_roughness: 0.95,
        ..default()
    });
    let cell = WORLD_UNITS_PER_CELL as f32;
    for t in &map.0.totems {
        let at = Vec2::new(t.x as f32, t.z as f32) / cell;
        let parts: Vec<_> = bank
            .map(|bank| {
                totem_objects(t.kind)
                    .into_iter()
                    .filter_map(|i| bank.get(i))
                    .collect()
            })
            .unwrap_or_default();
        let top = parts
            .iter()
            .flat_map(|o| o.points.iter().map(|p| p[1] as f32 * o.cells_per_unit()))
            .reduce(f32::max)
            .unwrap_or(PILLAR.y);
        let units = |o: &&Object, p: &[i16; 3]| {
            p.map(|c| (c as f32 * o.cells_per_unit() * cell).round() as i32)
        };
        let outline = if parts.is_empty() {
            stand_in_outline(top)
        } else {
            parts
                .iter()
                .flat_map(|o| o.points.iter().map(move |p| units(o, p)))
                .collect()
        };
        let dust = (
            TotemDust {
                outline,
                rise: false,
                sink: false,
            },
            DustBursts::default(),
        );
        let mut view = commands.spawn((
            TotemView { id: t.id, top },
            dust,
            crate::object_scale::Scaled(crate::object_scale::ObjectGroup::Scenery),
            crate::hover::Hoverable::default(),
            Grounded { at, half: HALF },
            Transform::default(),
            Visibility::Hidden,
        ));
        let mut body = Vec::new();
        let (Some(mat), false) = (material.clone(), parts.is_empty()) else {
            view.with_children(|v| {
                let mut b = v.spawn((TotemBody, Transform::default(), Visibility::Inherited));
                match t.kind {
                    TotemKind::Totem => {
                        for k in 0..BLOCKS {
                            let side = PILLAR.x * 1.6 * (1.0 - 0.15 * k as f32);
                            b.with_child((
                                RockBlock(k),
                                Mesh3d(meshes.add(Cuboid::new(side, BLOCK_HIGH, side))),
                                MeshMaterial3d(stone.clone()),
                                Transform::from_xyz(0.0, BLOCK_HIGH * (k as f32 + 0.5), 0.0),
                            ));
                        }
                    }
                    TotemKind::StoneHead => {
                        let neck = NECK as f32 / cell;
                        b.with_child((
                            Mesh3d(meshes.add(Cuboid::new(PILLAR.x * 1.3, neck, PILLAR.x * 1.3))),
                            MeshMaterial3d(stone.clone()),
                            Transform::from_xyz(0.0, neck / 2.0, 0.0),
                        ));
                        b.with_children(|p| {
                            p.spawn((
                                NodPivot,
                                Transform::from_xyz(0.0, neck, 0.0),
                                Visibility::Inherited,
                            ))
                            .with_child((
                                Mesh3d(meshes.add(Cuboid::new(
                                    PILLAR.x * 1.1,
                                    PILLAR.y - neck,
                                    PILLAR.x,
                                ))),
                                MeshMaterial3d(stone.clone()),
                                Transform::from_xyz(0.0, (PILLAR.y - neck) / 2.0, 0.0),
                            ));
                        });
                    }
                    _ => {
                        b.with_child((
                            Mesh3d(meshes.add(Cuboid::from_size(PILLAR))),
                            MeshMaterial3d(stone.clone()),
                            Transform::from_xyz(0.0, PILLAR.y / 2.0, 0.0),
                        ));
                    }
                }
            });
            continue;
        };
        let offset = (t.x as usize + t.z as usize) * 3 % flame::FRAMES;
        for obj in parts {
            let solid = solid_part(obj);
            match t.kind {
                TotemKind::Totem => body.push((
                    Mesh3d(meshes.add(to_mesh(object_mesh(&solid, TribeId::Blue)))),
                    Some(StoneRocks { shown: None }),
                    None,
                )),
                TotemKind::StoneHead => {
                    let (pedestal, head) = split_head(&solid);
                    body.push((
                        Mesh3d(meshes.add(to_mesh(object_mesh(&pedestal, TribeId::Blue)))),
                        None,
                        None,
                    ));
                    body.push((
                        Mesh3d(meshes.add(to_mesh(object_mesh(&head, TribeId::Blue)))),
                        None,
                        Some(NECK as f32 * obj.cells_per_unit()),
                    ));
                }
                _ => body.push((
                    Mesh3d(meshes.add(to_mesh(object_mesh(&solid, TribeId::Blue)))),
                    None,
                    None,
                )),
            }
            let flames = flame::flame_mesh(obj);
            if !flames.indices.is_empty() {
                let frame =
                    flame_frames.get(&levels, theme, &mut images, &mut mats)[offset].clone();
                view.with_child((
                    Flame { offset },
                    Mesh3d(meshes.add(to_mesh(flames))),
                    MeshMaterial3d(frame),
                    NotShadowCaster,
                    crate::hover::NoOutline,
                ));
            }
        }
        view.with_children(|v| {
            v.spawn((TotemBody, Transform::default(), Visibility::Inherited))
                .with_children(|b| {
                    for (mesh, rocks, neck) in body {
                        match (rocks, neck) {
                            (Some(rocks), _) => {
                                b.spawn((rocks, mesh, MeshMaterial3d(mat.clone())));
                            }
                            (_, Some(neck)) => {
                                b.spawn((
                                    NodPivot,
                                    Transform::from_xyz(0.0, neck, 0.0),
                                    Visibility::Inherited,
                                ))
                                .with_child((mesh, MeshMaterial3d(mat.clone())));
                            }
                            _ => {
                                b.spawn((mesh, MeshMaterial3d(mat.clone())));
                            }
                        }
                    }
                });
        });
    }
}

/// Each frame: the stone totems' rings turn and their bodies sink (hidden once gone), the stone heads nod.
#[allow(clippy::too_many_arguments)]
fn animate_totems(
    now: Res<SimNow>,
    clock: Res<SimClock>,
    map: Res<CurrentMap>,
    objects: Res<OriginalObjects>,
    views: Query<(&TotemView, &Children)>,
    children: Query<&Children>,
    mut bodies: Bodies,
    mut rocks: Query<(&mut StoneRocks, &Mesh3d)>,
    mut blocks: Blocks,
    mut pivots: Pivots,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    let alpha = clock.alpha();
    let nod = nod_angle(now.secs_in(game_core::time::Tick::ZERO, NODS_LOOP));
    let frames = objects
        .0
        .as_ref()
        .and_then(|b| b.get(TOTEM).zip(b.get(TOTEM_ANIMATED)));
    for (view, kids) in &views {
        let Some(t) = map.0.totem(view.id) else {
            continue;
        };
        let (turn, sink) = (turn_fraction(t, alpha), sink_depth(t, alpha));
        for e in std::iter::once(kids.iter().collect::<Vec<_>>())
            .flatten()
            .flat_map(|c| std::iter::once(c).chain(children.iter_descendants(c)))
        {
            if let Ok((mut tf, mut vis)) = bodies.get_mut(e) {
                tf.translation.y = -sink - rise_depth(t, alpha);
                vis.set_if_neq(if t.is_gone() {
                    Visibility::Hidden
                } else {
                    Visibility::Inherited
                });
            }
            if let (Ok((mut r, mesh)), Some((stored, turned))) = (rocks.get_mut(e), frames) {
                let shown = (turn * 1000.0) as u16;
                if r.shown != Some(shown) {
                    r.shown = Some(shown);
                    meshes
                        .insert(
                            &mesh.0,
                            to_mesh(object_mesh(
                                &twisted(&solid_part(stored), &solid_part(turned), turn),
                                TribeId::Blue,
                            )),
                        )
                        .ok();
                }
            }
            if let Ok((block, mut tf)) = blocks.get_mut(e) {
                tf.rotation = GameYaw(if block.0 == 0 { 0.0 } else { TOTAL_TURN * turn }).into();
            }
            if let Ok(mut tf) = pivots.get_mut(e) {
                tf.rotation = Quat::from_rotation_x(if nods(t) { nod } else { 0.0 });
            }
        }
    }
}

/// Each frame: the dust of a totem that started rising or sinking, worked out once for its whole motion from the
/// tick it started.
fn schedule_dust(
    map: Res<CurrentMap>,
    mut views: Query<(&TotemView, &mut TotemDust, &mut DustBursts)>,
) {
    let now = map.0.now.to_wire();
    let ago = |ticks: i64| Tick::from_wire((now as i64 - ticks) as u32);
    for (view, mut dust, mut bursts) in &mut views {
        let Some(t) = map.0.totem(view.id) else {
            continue;
        };
        let origin = (t.x as i32, t.z as i32);
        if let Some(r) = t.rising.filter(|r| r.moving() && !dust.rise) {
            dust.rise = true;
            bursts.add(
                ago(r.ticks_risen() as i64),
                &schedule(origin, &dust.outline, rise_depths(r.from)),
            );
        }
        if let Some(m) = t.ticks_sunk().filter(|_| !dust.sink) {
            dust.sink = true;
            let to = game_core::totem::Rise::of(t.kind).from;
            bursts.add(
                ago(m as i64),
                &schedule(origin, &dust.outline, sink_depths(to)),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pop3_format::Face;

    #[test]
    fn levelling_the_ground_keeps_the_totem_layout() {
        let mut map = game_core::map::GameMap::sandbox_worship();
        let before = totem_layout(&map);
        assert!(!before.is_empty());
        let (x, z) = (
            (map.totems[0].x / 512) as i32,
            (map.totems[0].z / 512) as i32,
        );
        map.terrain.set(x, z, map.terrain.get(x, z) + 50);
        map.totems[0].given += 1;
        assert_eq!(totem_layout(&map), before);
        map.add_totem(Totem::new(TotemKind::StoneHead, (10, 10)));
        assert_ne!(totem_layout(&map), before, "a totem added");
    }

    #[test]
    fn every_totem_look_has_its_objects() {
        for kind in TotemKind::ALL {
            assert!(!totem_objects(kind).is_empty(), "{kind:?}");
        }
        assert_eq!(
            totem_objects(TotemKind::WingedDeath),
            vec![WINGED_DEATH_TOTEM, WINGED_DEATH_PERCHED],
            "with its bird"
        );
        assert_eq!(totem_objects(TotemKind::Pole(2)), vec![TOTEM_POLES[2]]);
    }

    fn gave(given: u8, since: u16, occurrences: u8) -> Totem {
        Totem {
            given,
            since_given: since,
            occurrences,
            ..Totem::new(TotemKind::Totem, (0, 0))
        }
    }

    #[test]
    fn a_rising_totem_is_drawn_its_depth_under_the_ground_and_does_not_nod() {
        let mut t = Totem::new(TotemKind::StoneHead, (0, 0));
        assert_eq!(rise_depth(&t, 0.5), 0.0);
        t.rising = Some(game_core::totem::Rise::of(TotemKind::StoneHead));
        assert_eq!(rise_depth(&t, 0.0), 600.0 / 512.0);
        assert_eq!(rise_depth(&t, 0.5), 598.5 / 512.0, "between ticks");
        assert!(!nods(&t));
        let winged = Totem {
            rising: Some(game_core::totem::Rise::of(TotemKind::WingedDeath)),
            ..Totem::new(TotemKind::WingedDeath, (0, 0))
        };
        assert_eq!(rise_depth(&winged, 0.5), 550.0 / 512.0, "still waiting");
    }

    #[test]
    fn a_rising_totem_goes_up_three_a_tick_and_a_sinking_one_down_to_its_height() {
        assert_eq!(rise_depths(9).collect::<Vec<_>>(), vec![9, 6, 3]);
        assert_eq!(rise_depths(600).count(), 200);
        assert_eq!(sink_depths(9).collect::<Vec<_>>(), vec![0, 3, 6, 9]);
        assert_eq!(sink_depths(700).last(), Some(700));
        assert_eq!(sink_depths(700).count(), 235);
        let ring = stand_in_outline(0.5);
        assert_eq!(ring.len(), 9 * 8, "8 points every 32 up to 256");
        assert!(ring.iter().all(|p| p[1] <= 256));
    }

    #[test]
    fn it_turns_after_its_first_gift_and_sinks_once_exhausted() {
        assert_eq!(turn_fraction(&gave(0, 0, 0), 0.0), 0.0, "not yet");
        assert!(
            (turn_fraction(&gave(1, TURN_TICKS.get() as u16 / 2, 0), 0.0) - 0.5).abs() < 1e-6,
            "half way, eased"
        );
        assert_eq!(
            turn_fraction(&gave(1, TURN_TICKS.get() as u16, 1), 0.0),
            1.0,
            "its last: turned for good"
        );
        assert_eq!(
            turn_fraction(&gave(3, TURN_TICKS.get() as u16, 0), 0.0),
            0.0,
            "still in use: back to its fresh pose"
        );
        let delayed = |given, since, occurrences| Totem {
            delayed: true,
            ..gave(given, since, occurrences)
        };
        assert_eq!(
            turn_fraction(&delayed(1, 0, 0), 0.0),
            1.0,
            "the gift's turn"
        );
        assert_eq!(
            turn_fraction(&delayed(1, 1, 0), 0.0),
            0.0,
            "re-armed a turn later"
        );
        assert_eq!(
            turn_fraction(&delayed(1, 9, 1), 0.0),
            1.0,
            "used up: twisted"
        );
        assert_eq!(
            sink_depth(&gave(5, 999, 0), 0.0),
            0.0,
            "no limit: never sinks"
        );
        assert_eq!(
            sink_depth(&gave(1, 0, 1), 0.5),
            1.5 / 512.0,
            "from its last gift, during its turn"
        );
        assert_eq!(sink_depth(&gave(1, 100, 1), 0.0), 300.0 / 512.0);
        assert_eq!(
            sink_depth(&gave(1, 999, 1), 0.0),
            700.0 / 512.0,
            "down for good"
        );
    }

    fn ring(y: i16, angle: f32, r: f32) -> [i16; 3] {
        [
            (r * angle.cos()).round() as i16,
            y,
            (r * angle.sin()).round() as i16,
        ]
    }

    #[test]
    fn only_the_turning_rings_go_round_by_the_whole_turn() {
        let still = ring(160, 0.3, 212.0);
        let (from, to) = (ring(160, 0.0, 196.0), ring(160, 0.34, 214.0));
        let stored = Object {
            points: vec![still, from],
            faces: Vec::new(),
            scale: 0,
        };
        let turned = Object {
            points: vec![still, to],
            faces: Vec::new(),
            scale: 0,
        };
        assert_eq!(
            twisted(&stored, &turned, 0.0).points,
            stored.points,
            "as stored"
        );
        let end = twisted(&stored, &turned, 1.0);
        assert_eq!(end.points[0], still, "a ring object 3 leaves alone");
        let p = end.points[1];
        assert!(
            ((p[2] as f32).atan2(p[0] as f32).rem_euclid(TAU) - TOTAL_TURN.rem_euclid(TAU)).abs()
                < 0.02,
            "64° and a turn: {p:?}"
        );
        assert!(
            ((p[0] as f32).hypot(p[2] as f32) - 214.0).abs() < 1.5,
            "object 3's radius"
        );
    }

    #[test]
    fn the_stone_head_splits_at_its_neck_and_nods() {
        let quad = |a: u16, b: u16, c: u16, d: u16| Face {
            tile: Some(1),
            colour: 0,
            points: vec![a, b, c, d],
            uv: vec![(0, 0); 4],
            flags: 6,
            stages: 0,
        };
        let points = vec![
            [0, 0, 0],
            [10, 0, 0],
            [10, NECK, 0],
            [0, NECK, 0],
            [10, 900, 0],
            [0, 900, 0],
        ];
        let (pedestal, head) = split_head(&Object {
            points,
            faces: vec![quad(0, 1, 2, 3), quad(3, 2, 4, 5)],
            scale: 0,
        });
        assert_eq!((pedestal.faces.len(), head.faces.len()), (1, 1));
        assert_eq!(head.points[3], [0, 0, 0], "the neck is the head's origin");
        assert_eq!(nod_angle(0.0), 0.0);
        assert!(
            (nod_angle(NOD_SECS / 4.0) - NOD_DEG.to_radians()).abs() < 1e-5,
            "6° at most"
        );
        assert!(
            (nod_angle(NOD_SECS) - nod_angle(0.0)).abs() < 1e-5,
            "one nod every 1.6 s"
        );
        assert!(
            (nod_angle(NODS_LOOP.get() as f32 * crate::sim_time::TICK_SECS)).abs() < 1e-4,
            "the loop holds whole nods"
        );
    }
}
