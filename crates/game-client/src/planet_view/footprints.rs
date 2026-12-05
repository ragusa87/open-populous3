//! The planet view's building footprints (pop3-rev-analysis.md "Minimap and planet view" "What the globe shows"):
//! every footprint cell of a building, finished or laid out, in its owner's colour, translucent, over the terrain.
//! One mesh on `PLANET_LAYER`, rebuilt each frame while the planet view is on (it follows the camera focus).

use super::PLANET_LAYER;
use crate::camera::{CameraRig, CurveParamsRes};
use crate::grounded::ground_point;
use crate::units::procedural::tribe_rgb;
use crate::units::PLAYER;
use crate::world::CurrentMap;
use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::RenderLayers;
use bevy::light::NotShadowCaster;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use game_core::map::GameMap;
use game_core::tribes::{Owner, TribeId};

/// A footprint cell's opacity [guess: "translucent", the amount not measured].
const ALPHA: f32 = 0.45;
/// Over the ground, cells, so the terrain does not cover it.
const LIFT: f32 = 0.03;

/// Every footprint cell `player` sees and its owner: another tribe's hidden on unexplored cells under fog.
pub fn cells(map: &GameMap, player: TribeId) -> Vec<((i32, i32), Owner)> {
    let size = map.terrain.size() as i32;
    let hidden = |owner: Owner, c: (i32, i32)| owner != Owner::Tribe(player) && map.fog.as_ref().is_some_and(|f| f.hides(player, c));
    map.buildings.iter().flat_map(|b| b.walled_cells(size).into_iter().filter(move |&c| !hidden(b.owner, c)).map(move |c| (c, b.owner))).collect()
}

#[derive(Component)]
struct Footprints;

fn draw(
    rig: Res<CameraRig>,
    map: Res<CurrentMap>,
    params: Res<CurveParamsRes>,
    mut shown: Query<(&Mesh3d, &mut Visibility), With<Footprints>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    mut commands: Commands,
) {
    let cells = if rig.aerial { cells(&map.0, PLAYER) } else { Vec::new() };
    if cells.is_empty() {
        for (_, mut vis) in &mut shown {
            vis.set_if_neq(Visibility::Hidden);
        }
        return;
    }
    let (mut pos, mut colours, mut idx) = (Vec::new(), Vec::new(), Vec::new());
    for ((x, z), owner) in cells {
        let [r, g, b] = owner.tribe().map_or([170, 140, 100], |t| tribe_rgb(t as u8));
        let colour = Color::srgba_u8(r, g, b, 255).with_alpha(ALPHA).to_linear().to_f32_array();
        let base = pos.len() as u32;
        for (dx, dz) in [(0, 0), (1, 0), (1, 1), (0, 1)] {
            let p = ground_point(&map.0.terrain, rig.focus, &params.0, Vec2::new((x + dx) as f32, (z + dz) as f32));
            pos.push((p + Vec3::Y * LIFT).to_array());
            colours.push(colour);
        }
        idx.extend([base, base + 1, base + 2, base, base + 2, base + 3, base, base + 2, base + 1, base, base + 3, base + 2]);
    }
    let mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colours)
        .with_inserted_indices(Indices::U32(idx));
    match shown.single_mut() {
        Ok((handle, mut vis)) => {
            if let Some(mut m) = meshes.get_mut(&handle.0) {
                *m = mesh;
            }
            vis.set_if_neq(Visibility::Inherited);
        }
        Err(_) => {
            let material = mats.add(StandardMaterial { base_color: Color::WHITE, unlit: true, alpha_mode: AlphaMode::Blend, cull_mode: None, ..default() });
            commands.spawn((Footprints, Mesh3d(meshes.add(mesh)), MeshMaterial3d(material), Transform::default(), NotShadowCaster, RenderLayers::layer(PLANET_LAYER)));
        }
    }
}

pub(super) fn plugin(app: &mut App) {
    app.add_systems(PostUpdate, draw.before(bevy::transform::TransformSystems::Propagate));
}

#[cfg(test)]
mod tests {
    use super::*;
    use game_core::building::{Building, BuildingKind};

    #[test]
    fn plans_and_buildings_show_their_cells_unexplored_enemies_do_not() {
        let mut map = GameMap::sandbox_walk();
        map.buildings.clear();
        map.buildings.push(Building::site(BuildingKind::Hut { size: 1 }, TribeId::Blue, 20 * 512, 20 * 512, 0));
        map.buildings.push(Building::new(BuildingKind::Temple, TribeId::Red, 60 * 512, 60 * 512, 0));
        let owners = |map: &GameMap| cells(map, TribeId::Blue).into_iter().map(|(_, o)| o).collect::<std::collections::HashSet<_>>().len();
        assert_eq!(owners(&map), 2);
        assert!(cells(&map, TribeId::Blue).iter().all(|&((x, z), _)| (19..=21).contains(&x) && (19..=21).contains(&z) || (57..=63).contains(&x)));
        map.fog = Some(game_core::fog::Fog::new(128, [TribeId::Blue].into_iter()));
        assert_eq!(owners(&map), 1, "the red temple is on unexplored ground");
    }
}
