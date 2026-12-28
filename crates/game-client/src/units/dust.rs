//! A puff of dust where a unit touches down after floating (teleport landing) or a throw: the original
//! blended dust cloud (`hfx0-0.dat` 1225-1239, through the alpha table) when allowed, else soft
//! motes moving as `effects::DUST` (spreading around the feet, rising a little, growing, fading),
//! facing the camera. Cosmetic only, on simulation time: born at the tick the touchdown was seen,
//! shown once the units drawn a step behind (`SimNow`) reach it.

use super::art::alpha_picture_frame;
use super::{FrameAsset, PULL_TO_EYE, UnitView, toward_eye, upload_frames};
use crate::camera::{CameraRig, CurveParamsRes, GameCamera};
use crate::grounded::{Grounded, render_pos};
use crate::sim_time::SimNow;
use crate::world::{CurrentMap, LevelList};
use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use game_core::time::Tick;
use game_core::unit::Action;
use pop3_format::blend::AlphaTable;
use pop3_format::catalog::EFFECT_SPRITE_FILE;
use pop3_format::{Picture, SpriteBank, Theme};
use std::path::Path;

use crate::effects::DUST;

/// Seconds a puff lasts.
pub const LIFE: f32 = DUST.life;
/// Colour of the generated motes.
const DUST_COLOUR: [u8; 3] = [222, 206, 172];
const TEXTURE: usize = 32;
/// The original dust cloud, growing then fading (`hfx0-0.dat`, blended).
const ORIGINAL_CLOUD: std::ops::RangeInclusive<usize> = 1225..=1239;

/// Which of `frames` frames of the original cloud shows `age` seconds after touchdown.
pub fn cloud_frame(age: f32, frames: usize) -> usize {
    (((age / LIFE).clamp(0.0, 1.0) * frames as f32) as usize).min(frames.saturating_sub(1))
}

/// Whether a puff `age` seconds old shows: not yet before its touchdown is drawn, None once over.
pub fn shown(age: f32) -> Option<bool> {
    (age <= LIFE).then_some(age >= 0.0)
}

/// The original cloud's frames, around the feet (two thirds down), blended over the background.
fn original_cloud(data_dir: &Path) -> Result<Vec<super::art::Frame>, String> {
    let err = |e: pop3_format::LevelError| e.to_string();
    let bank = SpriteBank::load(data_dir, EFFECT_SPRITE_FILE).map_err(err)?;
    let rgba = AlphaTable::load(data_dir, 0)
        .map_err(err)?
        .rgba(&Theme::load(data_dir, 0).map_err(err)?.palette);
    ORIGINAL_CLOUD
        .map(|i| {
            let sprite = bank
                .sprites
                .get(i)
                .ok_or(format!("no sprite {i} in {EFFECT_SPRITE_FILE}"))?;
            let origin = (sprite.width / 2, sprite.height * 2 / 3);
            Ok(alpha_picture_frame(
                &Picture {
                    sprite: sprite.clone(),
                    origin,
                },
                &rgba,
            ))
        })
        .collect()
}

/// Soft round dot, opaque in the middle and fading to the edge (RGBA, `size` x `size`).
pub fn dust_texture(size: usize) -> Vec<u8> {
    let c = (size as f32 - 1.0) / 2.0;
    (0..size * size)
        .flat_map(|i| {
            let (x, y) = ((i % size) as f32 - c, (i / size) as f32 - c);
            let r = ((x * x + y * y).sqrt() / c).min(1.0);
            [
                DUST_COLOUR[0],
                DUST_COLOUR[1],
                DUST_COLOUR[2],
                ((1.0 - r) * (1.0 - r) * 255.0) as u8,
            ]
        })
        .collect()
}

/// Whether each unit touched down this frame: it was landing and no longer is (alive). None did when units left
/// the map meanwhile (the indices moved).
pub fn touchdowns(was_landing: &[bool], actions: &[Action]) -> Vec<bool> {
    if was_landing.len() > actions.len() {
        return vec![false; actions.len()];
    }
    actions
        .iter()
        .enumerate()
        .map(|(i, a)| {
            was_landing.get(i).copied().unwrap_or(false)
                && !matches!(
                    a,
                    Action::Landing | Action::Dying { .. } | Action::Dead { .. }
                )
        })
        .collect()
}

#[derive(Resource)]
struct DustAssets {
    quad: Handle<Mesh>,
    texture: Handle<Image>,
    /// The original cloud's frames, when allowed and found.
    cloud: Vec<FrameAsset>,
}

/// Something else touched the ground at `at` (cells): a puff there.
#[derive(Message, Clone, Copy, Debug)]
pub struct DustAt {
    pub at: Vec2,
    pub born: Tick,
    pub look: Look,
}

/// What a puff is made of.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Look {
    #[default]
    Dust,
    /// Pale mist: a Ghost Army appearing, a ghost dying (our motes; the original cloud keeps its colours).
    Mist,
}

impl Look {
    /// What our motes' brown is lit by.
    fn tint(self) -> LinearRgba {
        match self {
            Look::Dust => LinearRgba::WHITE,
            Look::Mist => LinearRgba::rgb(1.0, 1.3, 2.2),
        }
    }
}

#[derive(Component)]
struct Puff {
    born: Tick,
    look: Look,
}

#[derive(Component)]
struct Mote(usize);

/// The original cloud sprite of a puff.
#[derive(Component)]
struct Cloud;

pub struct DustPlugin;

impl Plugin for DustPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<DustAt>()
            .add_systems(Startup, load_assets)
            .add_systems(
                Update,
                (ghost_puffs, spawn_puffs)
                    .chain()
                    .after(super::run_ticks)
                    .in_set(crate::menu::Gameplay),
            )
            .add_systems(
                PostUpdate,
                animate_puffs.before(TransformSystems::Propagate),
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
    let frames = levels
        .original_art
        .then(|| {
            original_cloud(&levels.data_dir)
                .map_err(|e| warn!("original dust cloud: {e}"))
                .ok()
        })
        .flatten()
        .unwrap_or_default();
    let cloud = upload_frames(&frames, &mut images, &mut meshes, &mut mats);
    let texture = Image::new(
        Extent3d {
            width: TEXTURE as u32,
            height: TEXTURE as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        dust_texture(TEXTURE),
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    );
    commands.insert_resource(DustAssets {
        quad: meshes.add(Rectangle::new(1.0, 1.0)),
        texture: images.add(texture),
        cloud,
    });
}

/// The puffs of a Ghost Army's cast [ours: fewer than the original's 81], and how far round the point (cells).
const MIST_PUFFS: u32 = 20;
const MIST_REACH: f32 = 1.5;

/// Where the mist of the cast `id` puffs up, cells from its point: spread evenly over a disc.
fn mist_spots(id: u32) -> impl Iterator<Item = Vec2> {
    (0..MIST_PUFFS).map(move |k| {
        let out = MIST_REACH * ((k as f32 + 0.5) / MIST_PUFFS as f32).sqrt();
        Vec2::from_angle(id as f32 + k as f32 * 2.399_963) * out
    })
}

/// Mist where a Ghost Army is cast, and where a ghost is gone (rev/spell-effects.md "Ghost Army mechanics").
fn ghost_puffs(
    map: Res<CurrentMap>,
    clock: Res<super::SimClock>,
    mut game: Local<u32>,
    mut casts: Local<Vec<u32>>,
    mut ghosts: Local<Vec<(game_core::unit::UnitId, Vec2)>>,
    mut puffs: MessageWriter<DustAt>,
) {
    let map = &map.0;
    let new_game = std::mem::replace(&mut *game, clock.game) != clock.game;
    let mut mist = |at: Vec2| {
        puffs.write(DustAt {
            at,
            born: map.now,
            look: Look::Mist,
        });
    };
    let now: Vec<(u32, Vec2)> = map
        .effects
        .entries()
        .filter(|(_, e)| matches!(e.kind, game_core::effect::EffectKind::GhostArmy(_)))
        .map(|(id, e)| {
            let at = Vec2::new(e.x as f32, e.z as f32) / pop3_format::WORLD_UNITS_PER_CELL as f32;
            (id.raw(), at)
        })
        .collect();
    let there: Vec<_> = map
        .units
        .iter()
        .filter(|u| u.statuses.ghost && u.is_alive())
        .map(|u| (u.id, clock.cell_pos(u)))
        .collect();
    if !new_game {
        for (id, at) in now.iter().filter(|(id, _)| !casts.contains(id)) {
            mist_spots(*id).for_each(|spot| mist(*at + spot));
        }
        // An Armageddon wipes them all at once, unseen under its flash.
        for (_, at) in ghosts
            .iter()
            .filter(|(id, _)| map.armageddon().is_none() && !there.iter().any(|t| t.0 == *id))
        {
            mist(*at);
        }
    }
    *casts = now.into_iter().map(|(id, _)| id).collect();
    *ghosts = there;
}

/// A puff at each unit that touched down since the last frame, and where asked (`DustAt`).
fn spawn_puffs(
    mut commands: Commands,
    map: Res<CurrentMap>,
    clock: Res<super::SimClock>,
    assets: Res<DustAssets>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    mut was_landing: Local<Vec<bool>>,
    mut asked: MessageReader<DustAt>,
) {
    let actions: Vec<Action> = map.0.units.iter().map(|u| u.action).collect();
    let thrown = |i: usize| actions[i] == Action::Tumbling && map.0.units[i].motion.airborne();
    let mut puffs: Vec<DustAt> = asked.read().copied().collect();
    for (i, down) in touchdowns(&was_landing, &actions).into_iter().enumerate() {
        if down && !thrown(i) {
            puffs.push(DustAt {
                at: clock.cell_pos(&map.0.units[i]),
                born: map.0.now,
                look: Look::Dust,
            });
        }
    }
    for DustAt { at, born, look } in puffs {
        let puff = (
            Puff { born, look },
            Grounded { at, half: 0.0 },
            Transform::default(),
            Visibility::Hidden,
        );
        if let Some(first) = assets.cloud.first() {
            commands.spawn(puff).with_child((
                Cloud,
                Mesh3d(first.mesh.clone()),
                MeshMaterial3d(first.material.clone()),
                Transform::default(),
            ));
            continue;
        }
        let material = mats.add(StandardMaterial {
            base_color_texture: Some(assets.texture.clone()),
            alpha_mode: AlphaMode::Blend,
            unlit: true,
            cull_mode: None,
            ..default()
        });
        commands.spawn(puff).with_children(|p| {
            for k in 0..DUST.count {
                p.spawn((
                    Mote(k),
                    Mesh3d(assets.quad.clone()),
                    MeshMaterial3d(material.clone()),
                    Transform::default(),
                ));
            }
        });
    }
    *was_landing = actions
        .iter()
        .enumerate()
        .map(|(i, a)| matches!(a, Action::Landing) || thrown(i))
        .collect();
}

/// Moves, grows and fades the motes, facing the camera and pulled towards it like the units
/// (`toward_eye`); a puff is removed once faded.
#[allow(clippy::too_many_arguments)]
fn animate_puffs(
    mut commands: Commands,
    now: Res<SimNow>,
    map: Res<CurrentMap>,
    rig: Res<CameraRig>,
    params: Res<CurveParamsRes>,
    eye: Query<
        &Transform,
        (
            With<GameCamera>,
            Without<Puff>,
            Without<Mote>,
            Without<Cloud>,
        ),
    >,
    mut puffs: Query<
        (Entity, &Puff, &Grounded, &mut Transform, &Children),
        (Without<Mote>, Without<Cloud>, Without<UnitView>),
    >,
    mut motes: Query<
        (&Mote, &mut Transform, &MeshMaterial3d<StandardMaterial>),
        (Without<Puff>, Without<Cloud>),
    >,
    mut clouds: Query<
        (
            &mut Transform,
            &mut Mesh3d,
            &mut MeshMaterial3d<StandardMaterial>,
        ),
        (With<Cloud>, Without<Puff>),
    >,
    assets: Res<DustAssets>,
    mut mats: ResMut<Assets<StandardMaterial>>,
) {
    let Ok(eye) = eye.single() else { return };
    let facing = Quat::from_rotation_y(rig.yaw) * Quat::from_rotation_x(-rig.pitch);
    for (entity, puff, ground, mut t, children) in &mut puffs {
        let age = now.secs_since(puff.born);
        match shown(age) {
            None => {
                commands.entity(entity).despawn();
                continue;
            }
            Some(false) => {
                t.scale = Vec3::ZERO;
                continue;
            }
            Some(true) => t.scale = Vec3::ONE,
        }
        t.rotation = facing;
        let Some(feet) = render_pos(&map.0.terrain, ground, rig.focus, &params.0) else {
            continue;
        };
        let (pull, scale) = toward_eye(feet, eye.translation, PULL_TO_EYE);
        for &child in children {
            if let Ok((mut ct, mut mesh, mut material)) = clouds.get_mut(child) {
                let f = &assets.cloud[cloud_frame(age, assets.cloud.len())];
                mesh.0 = f.mesh.clone();
                material.0 = f.material.clone();
                ct.translation = facing.inverse() * pull;
                ct.scale = Vec3::splat(scale);
                continue;
            }
            let Ok((m, mut mt, material)) = motes.get_mut(child) else {
                continue;
            };
            let Some(pose) = DUST.pose(m.0, age) else {
                continue;
            };
            mt.translation = facing.inverse() * (pull + pose.offset * scale);
            mt.scale = Vec3::splat(pose.size * scale);
            if let Some(mut mat) = mats.get_mut(&material.0) {
                mat.base_color = puff.look.tint().with_alpha(pose.opacity).into();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cloud_plays_once_over_the_puff() {
        assert_eq!(cloud_frame(0.0, 15), 0);
        assert_eq!(cloud_frame(LIFE / 2.0, 15), 7);
        assert_eq!(cloud_frame(LIFE, 15), 14);
        assert_eq!(cloud_frame(LIFE * 2.0, 15), 14);
        assert_eq!(cloud_frame(0.3, 0), 0);
    }

    #[test]
    fn the_mist_covers_a_disc_round_the_cast() {
        let spots: Vec<Vec2> = mist_spots(7).collect();
        assert_eq!(spots.len(), MIST_PUFFS as usize);
        assert!(spots.iter().all(|s| s.length() <= MIST_REACH));
        let middle = spots.iter().sum::<Vec2>() / spots.len() as f32;
        assert!(middle.length() < 0.3, "all round: {middle}");
    }

    #[test]
    fn a_puff_waits_for_the_drawn_touchdown_then_ends() {
        assert_eq!(shown(-0.05), Some(false));
        assert_eq!(shown(0.0), Some(true));
        assert_eq!(shown(LIFE), Some(true));
        assert_eq!(shown(LIFE + 0.01), None);
    }

    #[test]
    fn dust_dot_is_soft() {
        let tex = dust_texture(32);
        let alpha = |x: usize, y: usize| tex[(y * 32 + x) * 4 + 3];
        assert!(
            alpha(16, 16) > 200
                && alpha(0, 0) == 0
                && alpha(16, 16) > alpha(24, 16)
                && alpha(24, 16) > 0
        );
    }

    #[test]
    fn puffs_where_landing_ends() {
        let landing = Action::Landing;
        let was = [true, true, false, true];
        let now = [
            Action::Idle,
            landing,
            Action::Idle,
            Action::Dying {
                left: game_core::time::Countdown::new(game_core::time::Ticks::new(8)),
                fell: false,
            },
        ];
        assert_eq!(touchdowns(&was, &now), vec![true, false, false, false]);
        assert_eq!(touchdowns(&[], &[Action::Idle]), vec![false], "new units");
        assert_eq!(
            touchdowns(&[false, true], &[Action::Idle]),
            vec![false],
            "a unit gone: indices moved"
        );
    }
}
