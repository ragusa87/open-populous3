//! The flash on a preacher's convert (rev/preach.md "Sermon and wildmen timings": the conversion flash, 7/0x3A,
//! rides on the new person for 8 turns): a world view (`views::WorldView`) of each unit converted less than
//! `sermon::FLASH` turns ago (`Unit::converted`). With the original files, its sprites (`hfx0-0.dat` 1240-1247,
//! blended like the dust cloud [guess: the blend is not traced]), one a turn; else a gold star of ours that flares
//! and fades over the body. Facing the camera, at the convert's drawn place.
//! A brave a hut has just bred (`Unit::bred`) has the birth star instead (rev/buildings.md "Breeding" [exe]): at the
//! hut's door point, not on the brave, `BIRTH_TICKS` turns, the original's sprites 1441-1448 looped one a drawn
//! frame; else our star, smaller.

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

/// The original flash's sprites (`hfx0-0.dat`), and the birth star's.
const ORIGINAL_FLASH: std::ops::RangeInclusive<usize> = 1240..=1247;
const ORIGINAL_BIRTH: std::ops::RangeInclusive<usize> = 1441..=1448;
/// How long the birth star shines (rev/buildings.md "Breeding" [exe]).
pub const BIRTH_TICKS: u32 = 16;
/// Over the feet, render units: about the middle of the body (ours).
const LIFT: f32 = 0.25;
/// Our star's largest size, cells.
const SIZE: f32 = 0.9;

/// Our birth star's size, of the flash's.
const BORN: f32 = 0.6;

/// What `unit` shows: a conversion's flash on it from that turn, or a birth star at its hut's door.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Shine {
    Flash(Tick),
    Birth(Tick, (u16, u16)),
}

impl Shine {
    fn of(unit: &Unit) -> Option<Shine> {
        unit.converted
            .map(Shine::Flash)
            .or(unit.bred.map(|(at, door)| Shine::Birth(at, door)))
    }

    fn start(self) -> Tick {
        match self {
            Shine::Flash(at) | Shine::Birth(at, _) => at,
        }
    }

    fn turns(self) -> u32 {
        match self {
            Shine::Flash(_) => FLASH.get(),
            Shine::Birth(..) => BIRTH_TICKS,
        }
    }
}

/// How far (0..1) into its `turns` a shine started at `at` is at `now`, None outside it.
pub fn progress(at: Tick, turns: u32, now: SimNow) -> Option<f32> {
    let p = (now.tick.since(at) as f32 + now.frac) / turns as f32;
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

/// Sprites `range` of `EFFECT_SPRITE_FILE`, blended, each about its middle.
pub(crate) fn original_sprites(
    data_dir: &Path,
    range: std::ops::RangeInclusive<usize>,
) -> Result<Vec<crate::units::art::Frame>, String> {
    let err = |e: pop3_format::LevelError| e.to_string();
    let bank = SpriteBank::load(data_dir, EFFECT_SPRITE_FILE).map_err(err)?;
    let rgba = AlphaTable::load(data_dir, 0)
        .map_err(err)?
        .rgba(&Theme::load(data_dir, 0).map_err(err)?.palette);
    range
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

/// The original flash's frames and the birth star's, when allowed and found.
#[derive(Resource, Default)]
pub struct FlashFrames {
    flash: Vec<FrameAsset>,
    birth: Vec<FrameAsset>,
}

fn load_frames(
    levels: Res<LevelList>,
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut images: ResMut<Assets<Image>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
) {
    let mut load = |range, what| {
        let frames = levels
            .original_art
            .then(|| {
                original_sprites(&levels.data_dir, range)
                    .map_err(|e| warn!("original {what}: {e}"))
                    .ok()
            })
            .flatten()
            .unwrap_or_default();
        upload_frames(&frames, &mut images, &mut meshes, &mut mats)
    };
    let flash = load(ORIGINAL_FLASH, "conversion flash");
    let birth = load(ORIGINAL_BIRTH, "birth star");
    commands.insert_resource(FlashFrames { flash, birth });
}

/// Which of the birth star's `frames` shows on drawn frame `frame`: one a drawn frame, looped.
pub fn birth_frame(frame: u32, frames: usize) -> usize {
    frame as usize % frames.max(1)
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
        Res<'static, bevy::diagnostic::FrameCount>,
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
            Shine::of(u).is_some_and(|s| (0..=s.turns() as i32).contains(&now.since(s.start())))
        })
    }

    fn id(unit: &Unit) -> u32 {
        unit.id.raw()
    }

    fn spawn(
        unit: &Unit,
        view: &mut EntityCommands,
        (commands, _, _, _, _, star, frames, _, _): &mut SystemParamItem<Self::Params>,
    ) -> Option<Self> {
        view.insert((Transform::default(), Visibility::Visible));
        let own = match Shine::of(unit) {
            Some(Shine::Birth(..)) => &frames.birth,
            _ => &frames.flash,
        };
        let (mesh, material) = match own.first() {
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
        (_, map, clock, rig, params, _, frames, drawn, sprites): &mut SystemParamItem<Self::Params>,
    ) {
        let Ok((mut t, mut mesh, mut material)) = sprites.get_mut(self.sprite) else {
            return;
        };
        let shown = Shine::of(unit).and_then(|s| {
            let p = progress(s.start(), s.turns(), now)?;
            let place = match s {
                Shine::Flash(_) => clock.cell_pos(unit),
                Shine::Birth(_, door) => Vec2::new(door.0 as f32, door.1 as f32) / 512.0,
            };
            let feet = render_pos(
                &map.0.terrain,
                &Grounded {
                    at: place,
                    half: 0.0,
                },
                rig.focus,
                &params.0,
            )?;
            Some((s, p, feet + Vec3::Y * LIFT))
        });
        let Some((shine, p, at)) = shown else {
            *t = Transform::from_scale(Vec3::ZERO);
            return;
        };
        let rotation = Quat::from_rotation_y(rig.yaw) * Quat::from_rotation_x(-rig.pitch);
        let frame = match shine {
            Shine::Flash(_) => frames.flash.get(flash_frame(p, frames.flash.len())),
            Shine::Birth(..) => frames.birth.get(birth_frame(drawn.0, frames.birth.len())),
        };
        let scale = match (frame, shine) {
            (Some(f), _) => {
                (mesh.0, material.0) = (f.mesh.clone(), f.material.clone());
                1.0
            }
            (None, Shine::Flash(_)) => star_size(p),
            (None, Shine::Birth(..)) => star_size(p) * BORN,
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
        assert_eq!(progress(born, 8, at(99, 0.5)), None, "not before");
        assert_eq!(progress(born, 8, at(100, 0.0)), Some(0.0));
        assert_eq!(progress(born, 8, at(108, 0.0)), None, "8 turns");
        let frame = |tick| flash_frame(progress(born, 8, at(tick, 0.0)).unwrap(), 8);
        assert_eq!(
            (0..8).map(|n| frame(100 + n)).collect::<Vec<_>>(),
            (0..8).collect::<Vec<_>>()
        );
    }

    #[test]
    fn the_birth_star_shines_16_turns_at_the_door_looping_a_frame_a_drawn_frame() {
        let mut unit = Unit::new(
            game_core::id::Id::from_raw(1),
            game_core::tribes::TribeId::Blue,
            game_core::unit::UnitKind::Brave,
            (100, 100),
        );
        unit.bred = Some((Tick::from_wire(10), (5000, 6000)));
        let shine = Shine::of(&unit).unwrap();
        assert_eq!(shine, Shine::Birth(Tick::from_wire(10), (5000, 6000)));
        assert!(progress(shine.start(), shine.turns(), at(25, 0.5)).is_some());
        assert_eq!(progress(shine.start(), shine.turns(), at(26, 0.0)), None);
        assert_eq!(
            (0..10).map(|f| birth_frame(f, 8)).collect::<Vec<_>>(),
            [0, 1, 2, 3, 4, 5, 6, 7, 0, 1]
        );
    }

    #[test]
    fn our_star_flares_then_fades() {
        assert_eq!(star_size(0.0), 0.0);
        assert!((star_size(0.25) - SIZE).abs() < 1e-5);
        assert!(star_size(0.9) < star_size(0.5) && star_size(0.99) < 0.05);
    }
}
