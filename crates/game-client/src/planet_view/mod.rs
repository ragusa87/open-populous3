//! The planet view's look (ui-and-editor.md "Planet view"; pop3-rev-analysis.md "Minimap and planet view" "What
//! the globe shows"): while it is shown (`CameraRig::in_globe`) the game camera draws none of the 3D world, only
//! the globe (`globe_mesh`, on `GLOBE_LAYER`) over the stars; every thing is drawn as its own flat mark instead.

use crate::camera::{CameraRig, GameCamera};
use bevy::camera::visibility::RenderLayers;
use bevy::prelude::*;

mod draw;
mod footprints;
pub mod globe_mesh;
pub mod stars;
pub mod globe;
pub mod marks;
pub mod projection;
pub mod shapes;

/// The render layer of what the planet view still draws as is. Layer 0 is everything else; 3 is the discovery
/// cinematic's (`discovery_building::DISCOVERY_LAYER`).
pub const PLANET_LAYER: usize = 4;
/// What only the planet view draws: the starfield.
pub const STARS_LAYER: usize = 5;
/// The globe's own mesh.
pub const GLOBE_LAYER: usize = 6;

/// The layers of something drawn in both views: the terrain, the sky, the light.
pub fn both_views() -> RenderLayers {
    RenderLayers::from_layers(&[0, PLANET_LAYER])
}

/// What the game camera sees: everything in the ground view, only the globe and the stars in the planet view.
pub fn camera_layers(planet_view: bool) -> RenderLayers {
    if planet_view {
        RenderLayers::from_layers(&[GLOBE_LAYER, STARS_LAYER])
    } else {
        both_views()
    }
}

fn sync_camera_layers(rig: Res<CameraRig>, mut camera: Query<(Entity, Option<&RenderLayers>), With<GameCamera>>, mut commands: Commands) {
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
        assert!(!camera_layers(true).intersects(&both_views()), "the globe instead of the 3D ground");
        assert!(camera_layers(true).intersects(&RenderLayers::layer(GLOBE_LAYER)));
        assert!(!camera_layers(false).intersects(&RenderLayers::layer(GLOBE_LAYER)));
        assert!(!camera_layers(true).intersects(&RenderLayers::default()), "the 3D things go");
        assert!(camera_layers(false).intersects(&RenderLayers::default()));
        assert!(!camera_layers(false).intersects(&RenderLayers::layer(STARS_LAYER)), "stars only up there");
    }
}
