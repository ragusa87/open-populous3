//! The planet view's building footprints (pop3-rev-analysis.md "Minimap and planet view" "What the globe shows"):
//! every footprint cell of a building, finished or laid out, in its owner's colour, translucent, over the terrain,
//! and each of the player's manned drum towers' sight ring. One mesh drawn over the globe (`globe_mesh`: placed
//! through the same projection, a child of the game camera just in front of the globe, on `GLOBE_LAYER`), rebuilt
//! each frame while the globe is shown; what is past its rim is left out.

use super::globe_mesh::{in_camera, screen_point, DEPTH};
use super::projection::{offset, Disc, HEMISPHERE};
use super::GLOBE_LAYER;
use crate::camera::{CameraRig, GameCamera};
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
/// In front of the globe, from the eye, so the globe does not cover it.
const LIFT: f32 = 1.0;
/// A tower's sight ring: solid, this wide (cells), its inside left clear [from the player's account of the
/// original; pop3-rev-analysis.md "What the globe shows" reads a filled disc at about 0.16 opacity].
const EDGE_WIDTH: f32 = 0.2;
/// A tower's sight radius, cells, from its occupant's `R` and the ground height `h` it stands on (0..1024):
/// `R + floor(h R / 2048)`, so at most 1.5 R (pop3-rev-analysis.md "Tower coverage radius").
pub fn coverage_radius(r: i32, h: i32) -> i32 {
    r + h.clamp(0, 1024) * r / 2048
}
/// A ring's segments, enough for it to follow the globe's curve.
const DISC_SEGMENTS: usize = 48;

/// An enemy drum tower's ring on the globe, cells (pop3-rev-analysis.md "Planet view, dialog and panel details").
pub const ENEMY_TOWER_RADIUS: f32 = 2.0;

/// The sight ring of each finished drum tower the globe shows: its centre (cells), its radius and its tribe.
/// `player`'s own with someone inside: `coverage_radius` of the first occupant's `Detection` radius and the
/// ground height under the tower's centre (empty ones show none). An enemy's (not on `player`'s side), manned or
/// not: `ENEMY_TOWER_RADIUS`, once `player` has explored its cell under fog. An ally's: none.
pub fn tower_discs(map: &GameMap, player: TribeId) -> Vec<((f32, f32), f32, TribeId)> {
    let cell = WORLD_UNITS_PER_CELL as f32;
    map.buildings
        .iter()
        .filter(|b| b.kind == BuildingKind::DrumTower && b.stage() == Stage::Built)
        .filter_map(|b| {
            let owner = b.owner.tribe()?;
            let (x, z) = b.centre();
            let at = (x as f32 / cell, z as f32 / cell);
            if owner != player {
                let seen = !map.fog.as_ref().is_some_and(|f| f.hides(player, (at.0 as i32, at.1 as i32)));
                return (!map.tribes.same_team(owner, player) && seen).then_some((at, ENEMY_TOWER_RADIUS, owner));
            }
            let first = map.units.iter().find(|u| u.inside.as_ref().is_some_and(|i| i.building == b.id))?;
            let h = map.terrain.height_at(x as u32, z as u32, WORLD_UNITS_PER_CELL as u32);
            let radius = coverage_radius(map.balance.detection.radius(first.kind)? as i32, h) as f32;
            Some((at, radius, player))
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

/// Footprint cells and tower rings as triangles: `place` gives a map offset's point (cells from the globe
/// centre), `None` past the rim; a cell or a ring segment with a point past it is left out.
#[allow(clippy::type_complexity)]
pub fn triangles(
    cells: &[((i32, i32), Owner)],
    discs: &[((f32, f32), f32, TribeId)],
    centre: Vec2,
    place: impl Fn(Vec2) -> Option<Vec3>,
) -> (Vec<[f32; 3]>, Vec<[f32; 4]>, Vec<u32>) {
    let (mut pos, mut colours, mut idx) = (Vec::new(), Vec::new(), Vec::new());
    for &((x, z), owner) in cells {
        let [r, g, b] = owner.tribe().map_or([170, 140, 100], |t| tribe_rgb(t as u8));
        let colour = Color::srgba_u8(r, g, b, 255).with_alpha(ALPHA).to_linear().to_f32_array();
        let corner = offset(Vec2::new(x as f32, z as f32), centre);
        let Some(points) = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)].map(|(dx, dz)| place(corner + Vec2::new(dx, dz))).into_iter().collect::<Option<Vec<_>>>() else { continue };
        let base = pos.len() as u32;
        pos.extend(points.iter().map(|p| p.to_array()));
        colours.extend([colour; 4]);
        idx.extend([base, base + 1, base + 2, base, base + 2, base + 3]);
    }
    for &((cx, cz), radius, tribe) in discs {
        let [r, g, b] = tribe_rgb(tribe as u8);
        let edge = Color::srgb_u8(r, g, b).to_linear().to_f32_array();
        let mid = offset(Vec2::new(cx, cz), centre);
        let rim = |d: f32, seg: usize| {
            let a = std::f32::consts::TAU * seg as f32 / DISC_SEGMENTS as f32;
            place(mid + Vec2::new(a.cos(), a.sin()) * d)
        };
        for seg in 0..DISC_SEGMENTS {
            let quad = [rim(radius - EDGE_WIDTH, seg), rim(radius, seg), rim(radius, seg + 1), rim(radius - EDGE_WIDTH, seg + 1)];
            let Some(points) = quad.into_iter().collect::<Option<Vec<_>>>() else { continue };
            let base = pos.len() as u32;
            pos.extend(points.iter().map(|p| p.to_array()));
            colours.extend([edge; 4]);
            idx.extend([base, base + 1, base + 2, base, base + 2, base + 3]);
        }
    }
    (pos, colours, idx)
}

#[allow(clippy::too_many_arguments)]
fn draw(
    rig: Res<CameraRig>,
    map: Res<CurrentMap>,
    panel: Res<crate::hud::PanelWidth>,
    cams: Query<(Entity, &Camera, &Projection), With<GameCamera>>,
    mut shown: Query<(&Mesh3d, &mut Visibility), With<Footprints>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    mut commands: Commands,
) {
    let globe = rig.globe.as_ref().filter(|g| g.shown());
    let cam = cams.iter().next().and_then(|(e, c, p)| match p {
        Projection::Perspective(p) => Some((e, c.logical_viewport_size()?, p.fov)),
        _ => None,
    });
    let (Some(g), Some((cam_e, view, fov))) = (globe, cam) else { return hide(&mut shown) };
    let (cells, discs) = (cells(&map.0, PLAYER), tower_discs(&map.0, PLAYER));
    if cells.is_empty() && discs.is_empty() {
        return hide(&mut shown);
    }
    let disc = Disc::in_window(panel.0, view.x, view.y);
    let (t, flat_px) = (g.flatness(), g.flat_px_per_cell());
    let place = |d: Vec2| (d.length() <= HEMISPHERE).then(|| in_camera(screen_point(&disc, d, t, flat_px), view, fov, DEPTH - LIFT));
    let (pos, colours, idx) = triangles(&cells, &discs, rig.focus, place);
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
            let material = mats.add(StandardMaterial { base_color: Color::WHITE, unlit: true, alpha_mode: AlphaMode::Blend, cull_mode: None, fog_enabled: false, ..default() });
            commands.spawn((Footprints, Mesh3d(meshes.add(mesh)), MeshMaterial3d(material), Transform::default(), NotShadowCaster, RenderLayers::layer(GLOBE_LAYER), ChildOf(cam_e)));
        }
    }
}

fn hide(shown: &mut Query<(&Mesh3d, &mut Visibility), With<Footprints>>) {
    for (_, mut vis) in shown {
        vis.set_if_neq(Visibility::Hidden);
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
        assert!(tower_discs(&map, TribeId::Blue).iter().all(|d| d.2 != TribeId::Blue), "the player's empty towers: none");
        for &(id, owner) in [ids[0], ids[2]].iter() {
            let u = map.spawn(owner, UnitKind::Warrior, (30 * 512, 30 * 512)).id;
            map.units.iter_mut().find(|x| x.id == u).unwrap().inside = Some(Inside { building: id, door: (0, 0) });
        }
        let discs: Vec<_> = tower_discs(&map, TribeId::Blue).into_iter().filter(|d| d.2 == TribeId::Blue).collect();
        assert_eq!(discs.len(), 1, "the player's manned one only");
        let h = map.terrain.height_at(30 * 512, 30 * 512, 512);
        assert_eq!(discs[0].1, coverage_radius(7, h) as f32, "a warrior's radius at the tower's height");
    }

    #[test]
    fn an_enemy_tower_shows_a_small_ring_once_explored_an_ally_s_none() {
        let mut map = GameMap::sandbox_walk();
        map.buildings.clear();
        map.units.clear();
        let mut red = Building::new(BuildingKind::DrumTower, TribeId::Red, 60 * 512, 60 * 512, 0);
        red.id = map.new_id_of();
        map.buildings.push(red);
        let reds = |map: &GameMap| tower_discs(map, TribeId::Blue).into_iter().filter(|d| d.2 == TribeId::Red).collect::<Vec<_>>();
        let shown = reds(&map);
        assert_eq!(shown.len(), 1, "empty, but an enemy's");
        assert_eq!(shown[0].1, ENEMY_TOWER_RADIUS);
        map.fog = Some(game_core::fog::Fog::new(128, [TribeId::Blue].into_iter()));
        assert!(reds(&map).is_empty(), "unexplored");
        map.fog = None;
        map.tribes = map.tribes.clone().with_allies({
            let mut a = [0u8; TribeId::ALL.len()];
            a[TribeId::Blue.as_usize()] = 1 << TribeId::Red.as_u8();
            a
        });
        assert!(reds(&map).is_empty(), "an ally's");
    }

    #[test]
    fn higher_towers_see_further_up_to_half_again() {
        assert_eq!(coverage_radius(7, 0), 7);
        assert_eq!(coverage_radius(7, 1024), 10, "the spec's example");
        assert_eq!(coverage_radius(4, 600), 5);
        assert_eq!(coverage_radius(8, 4000), 12, "heights past 1024 count as 1024");
    }

    #[test]
    fn cells_and_ring_segments_past_the_rim_are_left_out() {
        let place = |d: Vec2| (d.length() <= HEMISPHERE).then(|| d.extend(0.0));
        let centre = Vec2::new(126.0, 10.0);
        let near = ((2, 10), Owner::Tribe(TribeId::Blue));
        let far = ((60, 10), Owner::Tribe(TribeId::Red));
        let (pos, colours, idx) = triangles(&[near, far], &[], centre, place);
        assert_eq!((pos.len(), colours.len(), idx.len()), (4, 4, 6), "only the near cell");
        assert_eq!(pos[0], [4.0, 0.0, 0.0], "across the map's edge, the short way");
        let ring = ((126.0 - 36.0, 10.0), 7.0, TribeId::Blue);
        let (pos, _, _) = triangles(&[], &[ring], centre, place);
        assert!(!pos.is_empty() && pos.len() < 4 * DISC_SEGMENTS, "the ring is cut at the rim: {}", pos.len());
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
