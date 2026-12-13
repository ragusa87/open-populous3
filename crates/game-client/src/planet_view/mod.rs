//! The planet view's look (ui-and-editor.md "Planet view"; rev/ui.md "Minimap and planet view" "What
//! the globe shows"): while it is shown (`CameraRig::in_globe`) the game camera draws none of the 3D world, only
//! the globe (`globe_mesh`, on `GLOBE_LAYER`) over the stars; every thing is drawn as its own flat mark instead.

use crate::camera::{CameraRig, GameCamera};
use bevy::camera::visibility::RenderLayers;
use bevy::prelude::*;

mod draw;
mod footprints;
pub mod globe;
pub mod globe_mesh;
pub mod marks;
pub mod projection;
pub mod shapes;
pub mod stars;

/// What only the planet view draws: the starfield. Layer 0 is the ground view's world; 3 is the discovery
/// cinematic's (`discovery_building::DISCOVERY_LAYER`).
pub const STARS_LAYER: usize = 5;
/// The globe's own mesh.
pub const GLOBE_LAYER: usize = 6;
/// Gizmos (the debug overlay): the game camera's in the ground view only. Not layer 0, which the 2D overlay
/// camera also sees: it drew every line again, flattened around the middle of the screen, over the globe too.
pub const GIZMO_LAYER: usize = 7;

/// What the game camera sees: the 3D world and its gizmos in the ground view, only the globe and the stars in the
/// planet view.
pub fn camera_layers(planet_view: bool) -> RenderLayers {
    if planet_view {
        RenderLayers::from_layers(&[GLOBE_LAYER, STARS_LAYER])
    } else {
        RenderLayers::from_layers(&[0, GIZMO_LAYER])
    }
}

fn sync_camera_layers(
    rig: Res<CameraRig>,
    mut camera: Query<(Entity, Option<&RenderLayers>), With<GameCamera>>,
    mut commands: Commands,
) {
    let want = camera_layers(rig.in_globe());
    for (e, layers) in &mut camera {
        if layers != Some(&want) {
            commands.entity(e).insert(want.clone());
        }
    }
}

pub struct PlanetViewPlugin;

impl Plugin for PlanetViewPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, sync_camera_layers);
        draw::plugin(app);
        footprints::plugin(app);
        globe_mesh::plugin(app);
        stars::plugin(app);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_planet_view_sees_only_its_layer() {
        assert!(camera_layers(true).intersects(&RenderLayers::layer(GLOBE_LAYER)));
        assert!(!camera_layers(false).intersects(&RenderLayers::layer(GLOBE_LAYER)));
        assert!(
            !camera_layers(true).intersects(&RenderLayers::default()),
            "the 3D things go"
        );
        assert!(camera_layers(false).intersects(&RenderLayers::default()));
        assert!(
            !camera_layers(false).intersects(&RenderLayers::layer(STARS_LAYER)),
            "stars only up there"
        );
        assert!(
            camera_layers(false).intersects(&RenderLayers::layer(GIZMO_LAYER)),
            "the debug overlay in the ground view"
        );
        assert!(
            !camera_layers(true).intersects(&RenderLayers::layer(GIZMO_LAYER)),
            "not over the globe"
        );
        assert!(
            !RenderLayers::default().intersects(&RenderLayers::layer(GIZMO_LAYER)),
            "nor seen by the 2D overlay camera"
        );
    }
}
