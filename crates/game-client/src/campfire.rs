//! Camp fires on the map (`GameMap::campfires`): the original object 0 when allowed (its dark
//! logs from the theme atlas, its flame boards animated by `flame`), else generated logs and
//! crossed boards with the generated flame. Views follow the simulation's fires by id: lit ones
//! appear, burnt-out ones go. Each puffs smoke, thinned as its tribe lights more (`smoke_gap`).

use crate::effects::{Curve, Emit, Puff, Puffs};
use crate::fire_flame::{FIRE_SMOKE_TRACED_PUFF_TICKS, FIRE_SMOKE_TRACED_RISE};
use crate::flame::{self, Flame, FlameFrames};
use crate::grounded::Grounded;
use crate::original_models::{
    MeshData, OriginalObjects, atlas_image, object_mesh, solid_part, to_mesh,
};
use crate::sim_time::{SimNow, TICK_SECS, seed};
use crate::world::{CurrentMap, LevelList};
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use bevy::render::render_resource::Face;
use game_core::campfire::Campfire;
use game_core::tribes::TribeId;
use pop3_format::catalog::CAMP_FIRE;
use pop3_format::{Atlas, Theme, WORLD_UNITS_PER_CELL};

/// Theme whose atlas and alpha table draw camp fires on maps without one.
const DEFAULT_THEME: u8 = 0;
/// Footprint half size (cells): the fire rests on the lowest ground under it.
const HALF: f32 = 0.15;
/// The generated fire: its size (cells, like the original object), logs' thickness and colour. Confirmed
/// against the real `OBJS0` mesh (rev/fire.md "Ground fire, ignited trees, and a burning building's
/// flame", "Flame billboard size"): its `FLAME_TILE` faces give a 160x160-unit = 0.3125-cell box; shared by
/// every other standing flame of the same scenery object (`fire_flame::SIZE`, `ground_fire::SIZE`).
pub const SIZE: f32 = 0.31;
/// Height (cells) a camp fire's tooltip stands at: above the flame.
pub const TOOLTIP_HEIGHT: f32 = 0.5;
const LOG: f32 = 0.05;
const LOG_COLOUR: Color = Color::srgb(0.28, 0.17, 0.09);

/// Smoke puffs a camp fire's view holds, enough for the thickest smoke (`smoke`, a puff every 2 turns).
const SMOKE_PUFFS: usize = 4;
const SMOKE_COLOUR: Color = Color::srgba(0.35, 0.33, 0.3, 0.5);

/// Turns between two smoke puffs of each camp fire when its tribe has `posts` of them, None for no smoke at all
/// (rev/orders.md "Guard posts (the camp fire)": every 2 turns up to 12 posts, 4 up to 21, 8 up to 32, none above).
pub fn smoke_gap(posts: usize) -> Option<u32> {
    match posts {
        0..=12 => Some(2),
        13..=21 => Some(4),
        22..=32 => Some(8),
        _ => None,
    }
}

/// A camp fire's smoke, a puff every `gap` turns: the original's generic trail puff 7/3 (rev/orders.md "Guard posts
/// (the camp fire)"), the same short rising puff as a ground fire's (`fire_flame`), each lasting 7 turns or the gap.
pub fn smoke(gap: u32) -> Puffs {
    let life = FIRE_SMOKE_TRACED_PUFF_TICKS.max(gap as f32);
    Puffs {
        count: ((life / gap as f32).ceil() as usize).clamp(1, SMOKE_PUFFS),
        life: life * TICK_SECS,
        emit: Emit::Run {
            gap: gap as f32 * TICK_SECS,
            until: f32::INFINITY,
        },
        spread: (0.06, 0.06),
        spread_curve: Curve::Linear,
        rise: (0.0, FIRE_SMOKE_TRACED_RISE),
        size: (0.08, 0.18),
        opacity: (0.5, 0.0),
        curve: Curve::Linear,
        shrink: 0.0,
        angle: (0.0, 2.4),
    }
}

/// What every camp fire of the current map is drawn with, for the theme it was made for.
#[derive(Resource)]
struct FireArt {
    theme: u8,
    logs: Handle<Mesh>,
    logs_material: Handle<StandardMaterial>,
    flame: Handle<Mesh>,
    /// A smoke puff's ball.
    puff: Handle<Mesh>,
}

/// The view of the camp fire with this id.
#[derive(Component)]
pub struct FireView(pub u32);

/// One smoke puff of a camp fire's view.
#[derive(Component)]
struct FireSmoke;

pub struct CampfirePlugin;

impl Plugin for CampfirePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (sync_views, pose_smoke).chain());
    }
}

/// Four logs in a cross, leaning in a little: the generated fire's wood.
fn generated_logs() -> MeshData {
    let (r, top) = (SIZE / 2.0, LOG);
    let ends = [Vec3::X, Vec3::Z, -Vec3::X, -Vec3::Z]
        .map(|d| (d * r + Vec3::Y * LOG / 2.0, d * r * 0.1 + Vec3::Y * top));
    crate::construction::beams(&ends, LOG)
}

/// The original fire for `theme`: object 0's logs and flame mesh, and its atlas. None without the
/// original files.
fn original_art(
    levels: &LevelList,
    objects: &OriginalObjects,
    theme: u8,
    meshes: &mut Assets<Mesh>,
    images: &mut Assets<Image>,
    mats: &mut Assets<StandardMaterial>,
) -> Option<FireArt> {
    if !levels.original_art {
        return None;
    }
    let obj = objects.0.as_ref()?.get(CAMP_FIRE)?;
    let load = || -> Result<_, pop3_format::LevelError> {
        Ok((
            Atlas::load(&levels.data_dir, theme)?,
            Theme::load(&levels.data_dir, theme)?,
        ))
    };
    let (atlas, palette) = load()
        .map_err(|e| warn!("camp fire art for theme {theme}: {e}"))
        .ok()?;
    let logs_material = mats.add(StandardMaterial {
        base_color_texture: Some(images.add(atlas_image(&atlas, &palette.palette))),
        perceptual_roughness: 0.95,
        cull_mode: Some(Face::Back),
        ..default()
    });
    Some(FireArt {
        theme,
        logs: meshes.add(to_mesh(object_mesh(&solid_part(obj), TribeId::Blue))),
        logs_material,
        flame: meshes.add(to_mesh(flame::flame_mesh(obj))),
        puff: meshes.add(Sphere::new(0.5).mesh().ico(1).unwrap()),
    })
}

fn generated_art(
    theme: u8,
    meshes: &mut Assets<Mesh>,
    mats: &mut Assets<StandardMaterial>,
) -> FireArt {
    FireArt {
        theme,
        logs: meshes.add(to_mesh(generated_logs())),
        logs_material: mats.add(StandardMaterial {
            base_color: LOG_COLOUR,
            perceptual_roughness: 0.95,
            ..default()
        }),
        flame: meshes.add(to_mesh(flame::crossed_boards(SIZE))),
        puff: meshes.add(Sphere::new(0.5).mesh().ico(1).unwrap()),
    }
}

/// Which of `player`'s fires need a view and which views have no fire left, by id. Another tribe's fires are never
/// shown: the original creates a guard post's marker for the local player only (rev/orders.md "Guard posts (the
/// camp fire)").
pub fn view_changes(fires: &[Campfire], shown: &[u32], player: TribeId) -> (Vec<usize>, Vec<u32>) {
    let new = fires
        .iter()
        .enumerate()
        .filter(|(_, f)| {
            f.owner == game_core::tribes::Owner::Tribe(player) && !shown.contains(&f.id)
        })
        .map(|(i, _)| i)
        .collect();
    let gone = shown
        .iter()
        .copied()
        .filter(|id| {
            !fires
                .iter()
                .any(|f| f.id == *id && f.owner == game_core::tribes::Owner::Tribe(player))
        })
        .collect();
    (new, gone)
}

/// Every camp fire's smoke, from simulation time (offset by its id), as thick as the number of its tribe's fires
/// allows.
fn pose_smoke(
    map: Res<CurrentMap>,
    now: Res<SimNow>,
    views: Query<(&FireView, &Children)>,
    mut puffs: Query<&mut Puff, With<FireSmoke>>,
) {
    for (view, children) in &views {
        let Some(fire) = map.0.campfires.iter().find(|f| f.id == view.0) else {
            continue;
        };
        let posts = map
            .0
            .campfires
            .iter()
            .filter(|f| f.owner == fire.owner)
            .count();
        let pattern = smoke_gap(posts).map(smoke);
        let secs = now.secs_since(game_core::time::Tick::ZERO) + seed(fire.id) * 2.0;
        for &child in children {
            let Ok(mut puff) = puffs.get_mut(child) else {
                continue;
            };
            match pattern {
                Some(p) => {
                    let k = puff.k;
                    (puff.pattern, puff.secs, puff.on) = (p, secs, k < p.count);
                }
                None => puff.on = false,
            }
        }
    }
}

/// A new map drops every view (and the art when its theme changed); then views are added for new
/// fires and removed for those gone out.
#[allow(clippy::too_many_arguments)]
fn sync_views(
    mut commands: Commands,
    map: Res<CurrentMap>,
    levels: Res<LevelList>,
    objects: Res<OriginalObjects>,
    art: Option<Res<FireArt>>,
    views: Query<(Entity, &FireView)>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut images: ResMut<Assets<Image>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    mut flames: ResMut<FlameFrames>,
) {
    let theme = map.0.theme.unwrap_or(DEFAULT_THEME);
    let art = art.filter(|a| a.theme == theme);
    let mut shown: Vec<u32> = Vec::new();
    for (e, view) in &views {
        if map.is_changed() || art.is_none() {
            commands.entity(e).despawn();
        } else {
            shown.push(view.0);
        }
    }
    let Some(art) = art else {
        if !map.0.campfires.is_empty() {
            let made = original_art(
                &levels,
                &objects,
                theme,
                &mut meshes,
                &mut images,
                &mut mats,
            )
            .unwrap_or_else(|| generated_art(theme, &mut meshes, &mut mats));
            commands.insert_resource(made);
        }
        return;
    };
    let (new, gone) = view_changes(&map.0.campfires, &shown, crate::units::PLAYER);
    for (e, view) in &views {
        if gone.contains(&view.0) {
            commands.entity(e).despawn();
        }
    }
    let frames = if new.is_empty() {
        &[][..]
    } else {
        flames.get(&levels, theme, &mut images, &mut mats)
    };
    let cell = WORLD_UNITS_PER_CELL as f32;
    for i in new {
        let fire = &map.0.campfires[i];
        let at = Vec2::new(fire.x as f32, fire.z as f32) / cell;
        commands
            .spawn((
                FireView(fire.id),
                crate::object_scale::Scaled(crate::object_scale::ObjectGroup::Scenery),
                Grounded { at, half: HALF },
                Transform::default(),
                Visibility::Hidden,
            ))
            .with_children(|v| {
                v.spawn((
                    Mesh3d(art.logs.clone()),
                    MeshMaterial3d(art.logs_material.clone()),
                ));
                let offset = fire.id as usize * 3 % flame::FRAMES;
                v.spawn((
                    Flame { offset },
                    Mesh3d(art.flame.clone()),
                    MeshMaterial3d(frames[offset].clone()),
                    NotShadowCaster,
                ));
                for k in 0..SMOKE_PUFFS {
                    v.spawn((
                        FireSmoke,
                        Puff::new(smoke(2), k, Vec3::ZERO),
                        Mesh3d(art.puff.clone()),
                        MeshMaterial3d(mats.add(StandardMaterial {
                            base_color: SMOKE_COLOUR,
                            alpha_mode: AlphaMode::Blend,
                            unlit: true,
                            ..default()
                        })),
                        NotShadowCaster,
                        Transform::default(),
                        Visibility::Hidden,
                    ));
                }
            });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn views_follow_the_fires_by_id() {
        let fires = [
            Campfire::new(1, TribeId::Blue, (1, 1)),
            Campfire::new(4, TribeId::Blue, (2, 2)),
        ];
        assert_eq!(
            view_changes(&fires, &[], TribeId::Blue),
            (vec![0, 1], vec![])
        );
        assert_eq!(
            view_changes(&fires, &[1, 4], TribeId::Blue),
            (vec![], vec![])
        );
        assert_eq!(
            view_changes(&fires[1..], &[1, 4], TribeId::Blue),
            (vec![], vec![1]),
            "fire 1 went out"
        );
        assert_eq!(view_changes(&fires, &[4], TribeId::Blue), (vec![0], vec![]));
        let red = [Campfire::new(7, TribeId::Red, (3, 3))];
        assert_eq!(
            view_changes(&red, &[], TribeId::Blue),
            (vec![], vec![]),
            "another tribe's fire is never shown"
        );
        assert_eq!(view_changes(&red, &[], TribeId::Red), (vec![0], vec![]));
    }

    #[test]
    fn smoke_thins_out_with_more_fires_and_stops_past_32() {
        assert_eq!(smoke_gap(1), Some(2));
        assert_eq!(smoke_gap(12), Some(2));
        assert_eq!(smoke_gap(13), Some(4));
        assert_eq!(smoke_gap(21), Some(4));
        assert_eq!(smoke_gap(22), Some(8));
        assert_eq!(smoke_gap(32), Some(8));
        assert_eq!(smoke_gap(33), None);
        let (thick, thin) = (smoke(2), smoke(8));
        assert_eq!((thick.count, thin.count), (4, 1));
        assert!(thick.count <= SMOKE_PUFFS);
        // A new puff every gap: puff 1 starts `gap` after puff 0.
        assert_eq!(thick.age(1, 2.0 * TICK_SECS - 1e-4), None);
        assert!(thick.age(1, 2.0 * TICK_SECS + 1e-4).is_some());
        assert!(thick.age(0, 1.0e5).is_some(), "forever");
    }

    #[test]
    fn generated_logs_lie_within_the_fire() {
        let m = generated_logs();
        assert!(!m.indices.is_empty());
        assert!(m.positions.iter().all(|p| p[0].abs() <= SIZE / 2.0 + LOG
            && p[2].abs() <= SIZE / 2.0 + LOG
            && p[1] >= -LOG
            && p[1] <= 2.0 * LOG));
    }
}
