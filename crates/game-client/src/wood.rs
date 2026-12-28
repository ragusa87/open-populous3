//! Pieces of wood lying on the ground (`GameMap::wood`), drawn like units as a camera-facing sprite
//! standing on the terrain: the original pile of logs (`hfx0-0.dat`, see docs/specs/sprites.md) when
//! allowed, else the bundled one (`assets/sprites/wood_pile.png`, same pixel-art size). Wood piled by
//! a building's door (`Building::stock`) is drawn the same way.

use crate::camera::{CameraRig, CurveParamsRes, GameCamera};
use crate::grounded::{Grounded, render_pos};
use crate::units::art::{Frame, picture_frame};
use crate::units::sheets::decode;
use crate::units::{FrameAsset, toward_eye, upload_frame};
use crate::world::{CurrentMap, LevelList};
use bevy::prelude::*;
use pop3_format::catalog::{EFFECT_SPRITE_FILE, WOOD_PILE_SPRITE};
use pop3_format::{Picture, SpriteBank, Theme, WORLD_UNITS_PER_CELL};
use std::path::Path;

/// Open-source pile of logs (see assets/CREDITS.md), pixel art in the original sprite's size.
const BUNDLED: &[u8] = include_bytes!("../../../assets/sprites/wood_pile.png");
/// Footprint half size (cells): the pile rests on the lowest ground under it.
const HALF: f32 = 0.1;
/// How far (cells) the sprite is pulled towards the camera so nearby ground does not cut it.
const PULL_TO_EYE: f32 = 0.3;
/// Height (cells) above a piece its tooltip stands at.
pub const TOOLTIP_HEIGHT: f32 = 0.25;

#[derive(Resource)]
struct WoodSprite(FrameAsset);

/// A piece's view: its index in `GameMap::wood`.
#[derive(Component)]
pub struct WoodView(pub usize);

/// The ground's pieces and the piles' as last drawn.
type Drawn = (Vec<game_core::wood::WoodPiece>, Vec<(u16, u16)>);

type Shown = Or<(With<WoodView>, With<PileView>)>;

/// A piece on a building's pile (not picked up from the ground).
#[derive(Component)]
pub struct PileView;

#[derive(Component)]
pub struct WoodBody;

/// Where the pieces piled by the buildings' doors lie.
pub fn pile_pieces(map: &game_core::map::GameMap) -> Vec<(u16, u16)> {
    map.buildings
        .iter()
        .flat_map(|b| (0..b.stock).map(|k| b.pile_point(k)))
        .collect()
}

pub struct WoodPlugin;

impl Plugin for WoodPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, load_sprite)
            .add_systems(Update, (respawn_views, face_camera).chain())
            .add_systems(PostUpdate, pull_to_eye.before(TransformSystems::Propagate));
    }
}

/// The original pile of logs, feet at its bottom centre.
fn original_frame(data_dir: &Path) -> Result<Frame, String> {
    let err = |e: pop3_format::LevelError| e.to_string();
    let bank = SpriteBank::load(data_dir, EFFECT_SPRITE_FILE).map_err(err)?;
    let sprite = bank.sprites.get(WOOD_PILE_SPRITE).ok_or(format!(
        "no sprite {WOOD_PILE_SPRITE} in {EFFECT_SPRITE_FILE}"
    ))?;
    let palette = Theme::load(data_dir, 0).map_err(err)?.palette;
    let origin = (sprite.width / 2, sprite.height.saturating_sub(1));
    Ok(picture_frame(
        &Picture {
            sprite: sprite.clone(),
            origin,
        },
        &palette,
    ))
}

/// The bundled pile, feet at its bottom centre; None if the PNG does not decode.
pub fn bundled_frame() -> Option<Frame> {
    let (width, height, rgba) = decode(BUNDLED)?;
    Some(Frame {
        width,
        height,
        origin: (width / 2, height.saturating_sub(1)),
        rgba,
        scale: 1,
    })
}

/// A piece of wood's picture: the original pile when allowed, else the bundled one.
pub fn wood_frame(levels: &LevelList) -> Option<Frame> {
    let original = levels
        .original_art
        .then(|| {
            original_frame(&levels.data_dir)
                .map_err(|e| warn!("original wood sprite: {e}"))
                .ok()
        })
        .flatten();
    original.or_else(bundled_frame)
}

fn load_sprite(
    levels: Res<LevelList>,
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
) {
    let Some(frame) = wood_frame(&levels) else {
        warn!("bundled wood sprite does not decode: no wood drawn");
        return;
    };
    commands.insert_resource(WoodSprite(upload_frame(
        &frame,
        &mut images,
        &mut meshes,
        &mut mats,
    )));
}

/// One view per piece, redone when a map loads or the pieces change (dropped, picked up: ticks change
/// them without marking the map changed).
fn respawn_views(
    mut commands: Commands,
    map: Res<CurrentMap>,
    sprite: Option<Res<WoodSprite>>,
    existing: Query<Entity, Shown>,
    mut drawn: Local<Drawn>,
) {
    let Some(sprite) = sprite else { return };
    let piles = pile_pieces(&map.0);
    if !map.is_changed() && !sprite.is_added() && drawn.0 == map.0.wood && drawn.1 == piles {
        return;
    }
    *drawn = (map.0.wood.clone(), piles.clone());
    for e in &existing {
        commands.entity(e).despawn();
    }
    let cell = WORLD_UNITS_PER_CELL as f32;
    for (i, piece) in map.0.wood.iter().enumerate() {
        let at = Vec2::new(piece.x as f32, piece.z as f32) / cell;
        commands
            .spawn((
                WoodView(i),
                crate::object_scale::Scaled(crate::object_scale::ObjectGroup::Scenery),
                crate::hover::Hoverable::default(),
                Grounded { at, half: HALF },
                Transform::default(),
                Visibility::Hidden,
            ))
            .with_child((
                WoodBody,
                Mesh3d(sprite.0.mesh.clone()),
                MeshMaterial3d(sprite.0.material.clone()),
                Transform::default(),
            ));
    }
    for (x, z) in piles {
        let at = Vec2::new(x as f32, z as f32) / cell;
        commands
            .spawn((
                PileView,
                crate::object_scale::Scaled(crate::object_scale::ObjectGroup::Scenery),
                Grounded { at, half: HALF },
                Transform::default(),
                Visibility::Hidden,
            ))
            .with_child((
                WoodBody,
                Mesh3d(sprite.0.mesh.clone()),
                MeshMaterial3d(sprite.0.material.clone()),
                Transform::default(),
            ));
    }
}

fn face_camera(rig: Res<CameraRig>, mut views: Query<&mut Transform, Shown>) {
    let facing = Quat::from_rotation_y(rig.yaw) * Quat::from_rotation_x(-rig.pitch);
    for mut t in &mut views {
        t.rotation = facing;
    }
}

/// Pulls each sprite towards the camera, keeping its picture (`units::toward_eye`).
#[allow(clippy::type_complexity)]
fn pull_to_eye(
    map: Res<CurrentMap>,
    rig: Res<CameraRig>,
    params: Res<CurveParamsRes>,
    eye: Query<
        &Transform,
        (
            With<GameCamera>,
            Without<WoodView>,
            Without<PileView>,
            Without<WoodBody>,
        ),
    >,
    views: Query<(&Grounded, &Transform, &Children), Shown>,
    mut bodies: Query<&mut Transform, (With<WoodBody>, Without<WoodView>, Without<PileView>)>,
) {
    let Ok(eye) = eye.single() else { return };
    for (ground, view, children) in &views {
        let Some(feet) = render_pos(&map.0.terrain, ground, rig.focus, &params.0) else {
            continue;
        };
        let (offset, scale) = toward_eye(feet, eye.translation, PULL_TO_EYE);
        for &child in children {
            if let Ok(mut t) = bodies.get_mut(child) {
                t.translation = view.rotation.inverse() * offset;
                t.scale = Vec3::splat(scale);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundled_pile_stands_on_its_bottom_centre() {
        let f = bundled_frame().expect("assets/sprites/wood_pile.png decodes");
        assert_eq!(
            (f.width, f.height, f.scale),
            (17, 11, 1),
            "the original sprite's size"
        );
        assert_eq!(f.origin, (8, 10));
        let opaque = |x: usize, y: usize| f.rgba[(y * f.width + x) * 4 + 3] == 255;
        assert!(
            (0..f.width).any(|x| opaque(x, f.height - 1)),
            "touches the ground"
        );
        assert!(
            (0..f.width).all(|x| !opaque(x, 0)),
            "room above the top log"
        );
    }
}
