//! The flash on a preacher's convert (rev/preach.md "Sermon and wildmen timings": the conversion flash, 7/0x3A,
//! rides on the new person for 8 turns): a world view (`views::WorldView`) of each unit converted less than
//! `sermon::FLASH` turns ago (`Unit::converted`). With the original files, its sprites (`hfx0-0.dat` 1240-1247,
//! blended like the dust cloud [guess: the blend is not traced]), one a turn; else a gold star of ours that flares
//! and fades over the body. The same star, smaller, flares over a brave a hut has just bred (`Unit::bred`). Facing the camera, at the convert's drawn place.

use crate::camera::{CameraRig, CurveParamsRes};
use crate::grounded::{Grounded, render_pos};
use crate::sim_time::SimNow;
use crate::sparkles::SparkleAssets;
use crate::units::{FrameAsset, SimClock, upload_frames};
use crate::views::{WorldView, sync_views};
use crate::world::{CurrentMap, LevelList};
use bevy::ecs::system::SystemParamItem;
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use game_core::map::GameMap;
use game_core::sermon::FLASH;
use game_core::time::Tick;
use game_core::unit::Unit;
use pop3_format::blend::AlphaTable;
use pop3_format::catalog::EFFECT_SPRITE_FILE;
use pop3_format::{Picture, SpriteBank, Theme};
use std::path::Path;

/// The original flash's sprites (`hfx0-0.dat`).
const ORIGINAL_FLASH: std::ops::RangeInclusive<usize> = 1240..=1247;
/// Over the feet, render units: about the middle of the body (ours).
const LIFT: f32 = 0.25;
/// Our star's largest size, cells.
const SIZE: f32 = 0.9;

/// The star over a brave a hut just bred, of that size (ours, its sprites with an install not traced).
const BORN: f32 = 0.6;

/// When `unit`'s flash or star started: converted, else bred.
fn flash_start(unit: &Unit) -> Option<Tick> {
    unit.converted.or(unit.bred)
}

/// How far (0..1) into its flash a unit converted at `at` is at `now`, None outside it.
pub fn progress(at: Tick, now: SimNow) -> Option<f32> {
    let p = (now.tick.since(at) as f32 + now.frac) / FLASH.get() as f32;
    (0.0..1.0).contains(&p).then_some(p)
}

/// Which of `frames` original frames shows at `progress`: one a turn.
pub fn flash_frame(progress: f32, frames: usize) -> usize {
    ((progress * frames as f32) as usize).min(frames.saturating_sub(1))
}

/// Our star's size (cells) at `progress`: flaring up quickly, then fading.
pub fn star_size(progress: f32) -> f32 {
    let p = progress.clamp(0.0, 1.0);
    SIZE * if p < 0.25 { p / 0.25 } else { (1.0 - p) / 0.75 }
}

fn original_flash(data_dir: &Path) -> Result<Vec<crate::units::art::Frame>, String> {
    let err = |e: pop3_format::LevelError| e.to_string();
    let bank = SpriteBank::load(data_dir, EFFECT_SPRITE_FILE).map_err(err)?;
    let rgba = AlphaTable::load(data_dir, 0)
        .map_err(err)?
        .rgba(&Theme::load(data_dir, 0).map_err(err)?.palette);
    ORIGINAL_FLASH
        .map(|i| {
            let sprite = bank
                .sprites
                .get(i)
                .ok_or(format!("no sprite {i} in {EFFECT_SPRITE_FILE}"))?;
            let origin = (sprite.width / 2, sprite.height / 2);
            Ok(crate::units::art::alpha_picture_frame(
                &Picture {
                    sprite: sprite.clone(),
                    origin,
                },
                &rgba,
            ))
        })
        .collect()
}

/// The original flash's frames, when allowed and found.
#[derive(Resource, Default)]
pub struct FlashFrames(Vec<FrameAsset>);

fn load_frames(
    levels: Res<LevelList>,
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut images: ResMut<Assets<Image>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
) {
    let frames = levels
        .original
        .then(|| {
            original_flash(&levels.data_dir)
                .map_err(|e| warn!("original conversion flash: {e}"))
                .ok()
        })
        .flatten()
        .unwrap_or_default();
    commands.insert_resource(FlashFrames(upload_frames(
        &frames,
        &mut images,
        &mut meshes,
        &mut mats,
    )));
}

#[derive(Component)]
pub struct ConvertFlashView {
    sprite: Entity,
}

impl WorldView for ConvertFlashView {
    type Model = Unit;
    type Params = (
        Commands<'static, 'static>,
        Res<'static, CurrentMap>,
        Res<'static, SimClock>,
        Res<'static, CameraRig>,
        Res<'static, CurveParamsRes>,
        Res<'static, SparkleAssets>,
        Res<'static, FlashFrames>,
        Query<
            'static,
            'static,
            (
                &'static mut Transform,
                &'static mut Mesh3d,
                &'static mut MeshMaterial3d<StandardMaterial>,
            ),
        >,
    );

    fn models(map: &GameMap) -> impl Iterator<Item = &Unit> {
        let now = map.now;
        map.units.iter().filter(move |u| {
            flash_start(u).is_some_and(|at| (0..=FLASH.get() as i32).contains(&now.since(at)))
        })
    }

    fn id(unit: &Unit) -> u32 {
        unit.id.raw()
    }

    fn spawn(
        unit: &Unit,
        view: &mut EntityCommands,
        (commands, _, _, _, _, star, frames, _): &mut SystemParamItem<Self::Params>,
    ) -> Option<Self> {
        view.insert((Transform::default(), Visibility::Visible));
        let (mesh, material) = match frames.0.first().filter(|_| unit.converted.is_some()) {
            Some(f) => (f.mesh.clone(), f.material.clone()),
            None => (star.quad.clone(), star.material.clone()),
        };
        let sprite = commands
            .spawn((
                Mesh3d(mesh),
                MeshMaterial3d(material),
                Transform::from_scale(Vec3::ZERO),
                NotShadowCaster,
                crate::hover::NoOutline,
                ChildOf(view.id()),
            ))
            .id();
        Some(ConvertFlashView { sprite })
    }

    fn update(
        &self,
        unit: &Unit,
        now: SimNow,
        (_, map, clock, rig, params, _, frames, sprites): &mut SystemParamItem<Self::Params>,
    ) {
        let Ok((mut t, mut mesh, mut material)) = sprites.get_mut(self.sprite) else {
            return;
        };
        let shown = flash_start(unit)
            .and_then(|at| progress(at, now))
            .and_then(|p| {
                let feet = render_pos(
                    &map.0.terrain,
                    &Grounded {
                        at: clock.cell_pos(unit),
                        half: 0.0,
                    },
                    rig.focus,
                    &params.0,
                )?;
                Some((p, feet + Vec3::Y * LIFT))
            });
        let Some((p, at)) = shown else {
            *t = Transform::from_scale(Vec3::ZERO);
            return;
        };
        let rotation = Quat::from_rotation_y(rig.yaw) * Quat::from_rotation_x(-rig.pitch);
        let conversion = unit.converted.is_some();
        let scale = match frames
            .0
            .get(flash_frame(p, frames.0.len()))
            .filter(|_| conversion)
        {
            Some(f) => {
                (mesh.0, material.0) = (f.mesh.clone(), f.material.clone());
                1.0
            }
            None if conversion => star_size(p),
            None => star_size(p) * BORN,
        };
        *t = Transform {
            translation: at,
            rotation,
            scale: Vec3::splat(scale),
        };
    }
}

pub struct ConvertFlashPlugin;

impl Plugin for ConvertFlashPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<FlashFrames>()
            .add_systems(Startup, load_frames)
            .add_systems(
                Update,
                sync_views::<ConvertFlashView>.after(crate::units::run_ticks),
            );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(tick: u32, frac: f32) -> SimNow {
        SimNow {
            tick: Tick::from_wire(tick),
            frac,
        }
    }

    #[test]
    fn the_flash_lasts_8_turns_one_frame_a_turn() {
        let born = Tick::from_wire(100);
        assert_eq!(progress(born, at(99, 0.5)), None, "not before");
        assert_eq!(progress(born, at(100, 0.0)), Some(0.0));
        assert_eq!(progress(born, at(108, 0.0)), None, "8 turns");
        let frame = |tick| flash_frame(progress(born, at(tick, 0.0)).unwrap(), 8);
        assert_eq!(
            (0..8).map(|n| frame(100 + n)).collect::<Vec<_>>(),
            (0..8).collect::<Vec<_>>()
        );
    }

    #[test]
    fn our_star_flares_then_fades() {
        assert_eq!(star_size(0.0), 0.0);
        assert!((star_size(0.25) - SIZE).abs() < 1e-5);
        assert!(star_size(0.9) < star_size(0.5) && star_size(0.99) < 0.05);
    }
}
