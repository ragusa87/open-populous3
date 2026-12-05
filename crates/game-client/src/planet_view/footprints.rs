//! The planet view's building footprints (pop3-rev-analysis.md "Minimap and planet view" "What the globe shows"):
//! every footprint cell of a building, finished or laid out, in its owner's colour, translucent, over the terrain,
//! and each of the player's manned drum towers' detection disc. One mesh on `PLANET_LAYER`, rebuilt each frame
//! while the planet view is on (it follows the camera focus).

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
use game_core::building::{BuildingKind, Stage};
use game_core::map::GameMap;
use pop3_format::WORLD_UNITS_PER_CELL;
use game_core::tribes::{Owner, TribeId};

/// A footprint cell's opacity [guess: "translucent", the amount not measured; light, a tint under the white icons].
const ALPHA: f32 = 0.3;
/// Over the ground, cells, so the terrain does not cover it.
const LIFT: f32 = 0.03;
/// A tower disc's opacity (pop3-rev-analysis.md "What the globe shows": about 0.16, a static 48/255).
const DISC_ALPHA: f32 = 48.0 / 255.0;
/// The disc's edge, so the sight's reach reads at a glance over the faint fill: its opacity and width (cells)
/// [ours: the original's outline is at the occupant's attack reach, not traced for the sight's edge].
const EDGE_ALPHA: f32 = 0.7;
const EDGE_WIDTH: f32 = 0.2;
/// A tower's height bonus over its occupant's radius, cells [guess: the original adds a small one from the
/// building's height, its value not traced].
const HEIGHT_BONUS: f32 = 0.0;
/// A disc's rings and segments, enough for it to lie on the curved ground.
const DISC_RINGS: usize = 6;
const DISC_SEGMENTS: usize = 48;

/// The detection disc of each of `player`'s finished drum towers with someone inside: its centre (cells), its
/// radius (cells: the first occupant's `Detection` radius plus the height bonus) and its tribe. Empty towers
/// show none.
pub fn tower_discs(map: &GameMap, player: TribeId) -> Vec<((f32, f32), f32, TribeId)> {
    let cell = WORLD_UNITS_PER_CELL as f32;
    map.buildings
        .iter()
        .filter(|b| b.kind == BuildingKind::DrumTower && b.stage() == Stage::Built && b.owner == Owner::Tribe(player))
        .filter_map(|b| {
            let first = map.units.iter().find(|u| u.inside.as_ref().is_some_and(|i| i.building == b.id))?;
            let radius = map.balance.detection.radius(first.kind)? as f32 + HEIGHT_BONUS;
            let (x, z) = b.centre();
            Some(((x as f32 / cell, z as f32 / cell), radius, player))
        })
        .collect()
}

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
    let (cells, discs) = if rig.aerial { (cells(&map.0, PLAYER), tower_discs(&map.0, PLAYER)) } else { (Vec::new(), Vec::new()) };
    if cells.is_empty() && discs.is_empty() {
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
    for ((cx, cz), radius, tribe) in discs {
        let [r, g, b] = tribe_rgb(tribe as u8);
        let colour = Color::srgba_u8(r, g, b, 255).with_alpha(DISC_ALPHA).to_linear().to_f32_array();
        let at = |ring: usize, seg: usize| {
            let (d, a) = (radius * ring as f32 / DISC_RINGS as f32, std::f32::consts::TAU * seg as f32 / DISC_SEGMENTS as f32);
            (ground_point(&map.0.terrain, rig.focus, &params.0, Vec2::new(cx + d * a.cos(), cz + d * a.sin())) + Vec3::Y * LIFT * 2.0).to_array()
        };
        let centre = pos.len() as u32;
        pos.push(at(0, 0));
        colours.push(colour);
        for ring in 1..=DISC_RINGS {
            for seg in 0..DISC_SEGMENTS {
                pos.push(at(ring, seg));
                colours.push(colour);
            }
        }
        let v = |ring: usize, seg: usize| centre + 1 + ((ring - 1) * DISC_SEGMENTS + seg % DISC_SEGMENTS) as u32;
        for seg in 0..DISC_SEGMENTS {
            idx.extend([centre, v(1, seg), v(1, seg + 1)]);
            for ring in 1..DISC_RINGS {
                let (a, b, c, d) = (v(ring, seg), v(ring, seg + 1), v(ring + 1, seg + 1), v(ring + 1, seg));
                idx.extend([a, d, c, a, c, b]);
            }
        }
        let edge = Color::srgba_u8(r, g, b, 255).with_alpha(EDGE_ALPHA).to_linear().to_f32_array();
        let rim = |d: f32, seg: usize| {
            let a = std::f32::consts::TAU * seg as f32 / DISC_SEGMENTS as f32;
            (ground_point(&map.0.terrain, rig.focus, &params.0, Vec2::new(cx + d * a.cos(), cz + d * a.sin())) + Vec3::Y * LIFT * 3.0).to_array()
        };
        let first = pos.len() as u32;
        for seg in 0..DISC_SEGMENTS {
            pos.extend([rim(radius - EDGE_WIDTH, seg), rim(radius, seg)]);
            colours.extend([edge, edge]);
        }
        let e = |seg: usize, outer: u32| first + 2 * (seg % DISC_SEGMENTS) as u32 + outer;
        for seg in 0..DISC_SEGMENTS {
            idx.extend([e(seg, 0), e(seg, 1), e(seg + 1, 1), e(seg, 0), e(seg + 1, 1), e(seg + 1, 0)]);
        }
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
    use game_core::building::Building;
    use game_core::unit::{Inside, UnitKind};

    #[test]
    fn a_manned_tower_of_the_player_has_its_occupant_s_disc() {
        let mut map = GameMap::sandbox_walk();
        map.buildings.clear();
        map.units.clear();
        let mut ids = Vec::new();
        for owner in [TribeId::Blue, TribeId::Blue, TribeId::Red] {
            let mut t = Building::new(BuildingKind::DrumTower, owner, 30 * 512, 30 * 512, 0);
            t.id = map.new_id_of();
            ids.push((t.id, owner));
            map.buildings.push(t);
        }
        assert!(tower_discs(&map, TribeId::Blue).is_empty(), "empty towers: none");
        for &(id, owner) in [ids[0], ids[2]].iter() {
            let u = map.spawn(owner, UnitKind::Warrior, (30 * 512, 30 * 512)).id;
            map.units.iter_mut().find(|x| x.id == u).unwrap().inside = Some(Inside { building: id, door: (0, 0) });
        }
        let discs = tower_discs(&map, TribeId::Blue);
        assert_eq!(discs.len(), 1, "the player's manned one only");
        assert_eq!(discs[0].1, 7.0 + HEIGHT_BONUS, "a warrior's radius");
    }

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
