//! The planet view's building footprints (rev/ui.md "Minimap and planet view" "What the globe shows"):
//! every footprint cell of a building, finished or laid out, in its owner's colour, translucent, over the terrain,
//! and each drum tower's sight disc. One mesh drawn over the globe (`globe_mesh`: placed
//! through the same projection, a child of the game camera just in front of the globe, on `GLOBE_LAYER`), rebuilt
//! each frame while the globe is shown; what is past its rim is left out.

use super::GLOBE_LAYER;
use super::globe_mesh::{DEPTH, in_camera, screen_point};
use super::projection::{Disc, HEMISPHERE, offset};
use crate::blueprint::{Blueprint, PinnedAt, plan_cells};
use crate::camera::{CameraRig, GameCamera};
use crate::hud::spells::SelectedSpell;
use crate::units::PLAYER;
use crate::units::procedural::tribe_rgb;
use crate::world::CurrentMap;
use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::RenderLayers;
use bevy::light::NotShadowCaster;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use game_core::building::{BuildingKind, Stage};
use game_core::map::GameMap;
use game_core::spell_book::SpellKind;
use game_core::tribes::{Owner, TribeId};
use game_core::unit::UnitKind;
use pop3_format::WORLD_UNITS_PER_CELL;

/// A footprint cell's opacity [guess: "translucent", the amount not measured; light, a tint under the white icons].
const ALPHA: f32 = 0.3;
/// In front of the globe, from the eye, so the globe does not cover it.
const LIFT: f32 = 1.0;
/// A tower's sight disc's opacity (rev/ui.md "What the globe shows": static 48/255).
const DISC_ALPHA: f32 = 48.0 / 255.0;
/// A tower's attack-reach outline: solid, this wide (cells) [ours: the original's is a 1 px line].
const EDGE_WIDTH: f32 = 0.2;
/// A preacher's attack reach on the globe, cells (rev/ui.md "What the globe shows").
const PREACHER_REACH: f32 = 2.5;
/// A firewarrior's attack reach from a tower on the globe, cells: 11, + 4 at a tower door
/// (rev/ui.md "What the globe shows"; docs/specs/combat.md "Firebolts").
const FIREWARRIOR_TOWER_REACH: f32 = 15.0;
/// A tower's sight radius, cells, from its occupant's `R` and the ground height `h` it stands on (0..1024):
/// `R + floor(h R / 2048)`, so at most 1.5 R (rev/ui.md "Tower coverage radius").
pub fn coverage_radius(r: i32, h: i32) -> i32 {
    r + h.clamp(0, 1024) * r / 2048
}
/// A disc's segments, enough for it to follow the globe's curve.
const DISC_SEGMENTS: usize = 48;

/// An enemy drum tower's disc on the globe, cells (rev/ui.md "Planet view, dialog and panel details").
pub const ENEMY_TOWER_RADIUS: f32 = 2.0;

/// A drum tower's mark on the globe: a translucent disc, and for some occupants a solid outline.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TowerDisc {
    /// The centre, cells.
    pub at: (f32, f32),
    /// The filled disc's radius, cells.
    pub radius: f32,
    pub tribe: TribeId,
    /// The first occupant's attack reach, cells, outlined: a preacher's or a firewarrior's only.
    pub reach: Option<f32>,
}

/// A tower's first occupant's attack reach outlined on the globe (rev/ui.md "What the globe shows").
pub fn attack_reach(kind: UnitKind) -> Option<f32> {
    match kind {
        UnitKind::Preacher => Some(PREACHER_REACH),
        UnitKind::Firewarrior => Some(FIREWARRIOR_TOWER_REACH),
        _ => None,
    }
}

/// The sight disc of each finished drum tower the globe shows.
/// `player`'s own with someone inside: `coverage_radius` of the first occupant's `Detection` radius and the
/// ground height under the tower's centre, and its `attack_reach` (empty ones show none). An enemy's (not on
/// `player`'s side), manned or not: `ENEMY_TOWER_RADIUS`, no outline, once `player` has explored its cell under
/// fog. An ally's: none.
pub fn tower_discs(map: &GameMap, player: TribeId) -> Vec<TowerDisc> {
    let cell = WORLD_UNITS_PER_CELL as f32;
    map.buildings
        .iter()
        .filter(|b| b.kind == BuildingKind::DrumTower && b.stage() == Stage::Built)
        .filter_map(|b| {
            let owner = b.owner.tribe()?;
            let (x, z) = b.centre();
            let at = (x as f32 / cell, z as f32 / cell);
            if owner != player {
                let seen = !map
                    .fog
                    .as_ref()
                    .is_some_and(|f| f.hides(player, (at.0 as i32, at.1 as i32)));
                return (!map.tribes.same_team(owner, player) && seen).then_some(TowerDisc {
                    at,
                    radius: ENEMY_TOWER_RADIUS,
                    tribe: owner,
                    reach: None,
                });
            }
            let first = map
                .units
                .iter()
                .find(|u| u.inside.as_ref().is_some_and(|i| i.building == b.id))?;
            let h = map
                .terrain
                .height_at(x as u32, z as u32, WORLD_UNITS_PER_CELL);
            let radius =
                coverage_radius(map.balance.detection.radius(first.kind)? as i32, h) as f32;
            Some(TowerDisc {
                at,
                radius,
                tribe: player,
                reach: attack_reach(first.kind),
            })
        })
        .collect()
}

/// Every footprint cell `player` sees and its owner: another tribe's hidden on unexplored cells under fog.
pub fn cells(map: &GameMap, player: TribeId) -> Vec<((i32, i32), Owner)> {
    let size = map.terrain.size() as i32;
    let hidden = |owner: Owner, c: (i32, i32)| {
        owner != Owner::Tribe(player) && map.fog.as_ref().is_some_and(|f| f.hides(player, c))
    };
    map.buildings
        .iter()
        .flat_map(|b| {
            b.walled_cells(size)
                .into_iter()
                .filter(move |&c| !hidden(b.owner, c))
                .map(move |c| (c, b.owner))
        })
        .collect()
}

#[derive(Component)]
struct Footprints;

/// A plan cell where the plan cannot go: light grey [guess: the shade not measured], shown 4 turns in 8 [guess:
/// the blink's rhythm not measured; the fight swords' 4/4 turns].
const REFUSED_GREY: u8 = 200;
const REFUSED_BLINK_TURNS: u32 = 4;
/// The spell range outline's opacity swings between these (rev/ui.md "What the globe shows": 64-192),
/// once every `PULSE_SECS` [guess: the rhythm not measured], white [guess: the colour not given].
const PULSE_ALPHA: (f32, f32) = (64.0 / 255.0, 192.0 / 255.0);
const PULSE_SECS: f32 = 1.0;

/// A footprint cell's colour: its owner's at `ALPHA`, a neutral sand for wild ones.
pub fn owner_colour(owner: Owner) -> [f32; 4] {
    let [r, g, b] = owner
        .tribe()
        .map_or([170, 140, 100], |t| tribe_rgb(t as u8));
    Color::srgba_u8(r, g, b, 255)
        .with_alpha(ALPHA)
        .to_linear()
        .to_f32_array()
}

/// The plan being placed's cells and colours, at turn `turn`: the player's colour where it can go, light grey
/// blinking where it cannot (rev/ui.md "What the globe shows").
pub fn plan_colours(cells: &[((i32, i32), bool)], turn: u32) -> Vec<((i32, i32), [f32; 4])> {
    let grey = Color::srgba_u8(REFUSED_GREY, REFUSED_GREY, REFUSED_GREY, 255)
        .with_alpha(ALPHA)
        .to_linear()
        .to_f32_array();
    let lit = turn % (2 * REFUSED_BLINK_TURNS) < REFUSED_BLINK_TURNS;
    cells
        .iter()
        .filter(|&&(_, fits)| fits || lit)
        .map(|&(c, fits)| {
            (
                c,
                if fits {
                    owner_colour(Owner::Tribe(PLAYER))
                } else {
                    grey
                },
            )
        })
        .collect()
}

/// The spell range outline's colour `secs` into the UI clock: white, pulsing.
pub fn pulse_colour(secs: f32) -> [f32; 4] {
    let wave = 0.5 - 0.5 * (std::f32::consts::TAU * secs / PULSE_SECS).cos();
    Color::WHITE
        .with_alpha(PULSE_ALPHA.0 + (PULSE_ALPHA.1 - PULSE_ALPHA.0) * wave)
        .to_linear()
        .to_f32_array()
}

/// The mesh being built: `place` gives a map offset's point (cells from the globe centre), `None` past the rim; a
/// cell, a disc slice or an outline segment with a point past it is left out.
pub struct Tris<P: Fn(Vec2) -> Option<Vec3>> {
    centre: Vec2,
    place: P,
    pub pos: Vec<[f32; 3]>,
    pub colours: Vec<[f32; 4]>,
    pub idx: Vec<u32>,
}

impl<P: Fn(Vec2) -> Option<Vec3>> Tris<P> {
    pub fn new(centre: Vec2, place: P) -> Self {
        Tris {
            centre,
            place,
            pos: Vec::new(),
            colours: Vec::new(),
            idx: Vec::new(),
        }
    }

    fn polygon(&mut self, points: &[Option<Vec3>], colour: [f32; 4]) {
        let Some(points) = points.iter().copied().collect::<Option<Vec<_>>>() else {
            return;
        };
        let base = self.pos.len() as u32;
        self.pos.extend(points.iter().map(|p| p.to_array()));
        self.colours
            .extend(std::iter::repeat_n(colour, points.len()));
        self.idx
            .extend((1..points.len() as u32 - 1).flat_map(|k| [base, base + k, base + k + 1]));
    }

    fn rim(&self, mid: Vec2, radius: f32, seg: usize) -> Option<Vec3> {
        let a = std::f32::consts::TAU * seg as f32 / DISC_SEGMENTS as f32;
        (self.place)(mid + Vec2::new(a.cos(), a.sin()) * radius)
    }

    /// A map cell (its corner, cells).
    pub fn cell(&mut self, (x, z): (i32, i32), colour: [f32; 4]) {
        let corner = offset(Vec2::new(x as f32, z as f32), self.centre);
        let points = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)]
            .map(|(dx, dz)| (self.place)(corner + Vec2::new(dx, dz)));
        self.polygon(&points, colour);
    }

    /// A filled disc round map position `at` (cells).
    pub fn disc(&mut self, at: (f32, f32), radius: f32, colour: [f32; 4]) {
        let mid = offset(Vec2::new(at.0, at.1), self.centre);
        for seg in 0..DISC_SEGMENTS {
            let fan = [
                (self.place)(mid),
                self.rim(mid, radius, seg),
                self.rim(mid, radius, seg + 1),
            ];
            self.polygon(&fan, colour);
        }
    }

    /// An outline `EDGE_WIDTH` wide inside `radius` round map position `at` (cells).
    pub fn ring(&mut self, at: (f32, f32), radius: f32, colour: [f32; 4]) {
        let mid = offset(Vec2::new(at.0, at.1), self.centre);
        for seg in 0..DISC_SEGMENTS {
            let inner = (radius - EDGE_WIDTH).max(0.0);
            let quad = [
                self.rim(mid, inner, seg),
                self.rim(mid, radius, seg),
                self.rim(mid, radius, seg + 1),
                self.rim(mid, inner, seg + 1),
            ];
            self.polygon(&quad, colour);
        }
    }

    /// The towers' discs, with their outlines.
    pub fn towers(&mut self, discs: &[TowerDisc]) {
        for d in discs {
            let [r, g, b] = tribe_rgb(d.tribe as u8);
            self.disc(
                d.at,
                d.radius,
                Color::srgb_u8(r, g, b)
                    .with_alpha(DISC_ALPHA)
                    .to_linear()
                    .to_f32_array(),
            );
            if let Some(reach) = d.reach {
                self.ring(
                    d.at,
                    reach,
                    Color::srgb_u8(r, g, b).to_linear().to_f32_array(),
                );
            }
        }
    }
}

/// The spell whose range the globe outlines: the one under the pointer on the panel, else the armed one.
fn spell_shown(
    map: &GameMap,
    tiles: &Query<(&crate::hud::spells::Tile, &crate::ui_button::Interaction)>,
    selected: Option<SpellKind>,
) -> Option<SpellKind> {
    let book = crate::hud::spells::player_book(map);
    let hovered = tiles
        .iter()
        .find(|(_, i)| **i == crate::ui_button::Interaction::Hovered)
        .and_then(|(t, _)| book.slots.get(t.0))
        .map(|s| s.kind);
    hovered.or(selected)
}

/// What the globe's overlay reads besides the map: the held plan and the pointer, the panel's spells.
#[derive(bevy::ecs::system::SystemParam)]
struct Held<'w, 's> {
    blueprint: Res<'w, Blueprint>,
    pinned: Res<'w, PinnedAt>,
    selected: Res<'w, SelectedSpell>,
    tiles: Query<
        'w,
        's,
        (
            &'static crate::hud::spells::Tile,
            &'static crate::ui_button::Interaction,
        ),
    >,
    windows: Query<'w, 's, &'static Window>,
    ui: Query<'w, 's, &'static crate::ui_button::Interaction>,
    time: Res<'w, Time>,
}

#[allow(clippy::too_many_arguments)]
fn draw(
    rig: Res<CameraRig>,
    map: Res<CurrentMap>,
    panel: Res<crate::hud::PanelWidth>,
    held: Held,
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
    let (Some(g), Some((cam_e, view, fov))) = (globe, cam) else {
        return hide(&mut shown);
    };
    let map = &map.0;
    let disc = Disc::in_window(panel.0, view.x, view.y);
    let size = map.terrain.size() as f32;
    let pointer = || {
        let c = crate::blueprint::cursor_on_map(&held.windows, &held.ui, panel.0)
            .filter(|_| g.listens())?;
        super::globe_mesh::cell_under(&disc, c, rig.focus, size)
    };
    let plan = held.blueprint.plan.and_then(|plan| {
        Some(plan_cells(
            map,
            plan,
            held.blueprint.facing,
            held.pinned.0.or_else(pointer)?,
        ))
    });
    let plan = plan.map_or_else(Vec::new, |cells| plan_colours(&cells, map.now.to_wire()));
    let range = spell_shown(map, &held.tiles, held.selected.0)
        .and_then(|k| map.cast_range(PLAYER, k))
        .zip(map.shaman_of(PLAYER));
    let (t, flat_px) = (g.flatness(), g.flat_px_per_cell());
    let place = |d: Vec2| {
        (d.length() <= HEMISPHERE)
            .then(|| in_camera(screen_point(&disc, d, t, flat_px), view, fov, DEPTH - LIFT))
    };
    let mut tris = Tris::new(rig.focus, place);
    for (c, owner) in cells(map, PLAYER) {
        tris.cell(c, owner_colour(owner));
    }
    for (c, colour) in plan {
        tris.cell(c, colour);
    }
    tris.towers(&tower_discs(map, PLAYER));
    if let Some((range, shaman)) = range {
        let cell = WORLD_UNITS_PER_CELL as f32;
        tris.ring(
            (shaman.x as f32 / cell, shaman.z as f32 / cell),
            range as f32 / cell,
            pulse_colour(held.time.elapsed_secs()),
        );
    }
    if tris.idx.is_empty() {
        return hide(&mut shown);
    }
    let mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, tris.pos)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, tris.colours)
    .with_inserted_indices(Indices::U32(tris.idx));
    match shown.single_mut() {
        Ok((handle, mut vis)) => {
            if let Some(mut m) = meshes.get_mut(&handle.0) {
                *m = mesh;
            }
            vis.set_if_neq(Visibility::Inherited);
        }
        Err(_) => {
            let material = mats.add(StandardMaterial {
                base_color: Color::WHITE,
                unlit: true,
                alpha_mode: AlphaMode::Blend,
                cull_mode: None,
                fog_enabled: false,
                ..default()
            });
            commands.spawn((
                Footprints,
                Mesh3d(meshes.add(mesh)),
                MeshMaterial3d(material),
                Transform::default(),
                NotShadowCaster,
                RenderLayers::layer(GLOBE_LAYER),
                ChildOf(cam_e),
            ));
        }
    }
}

fn hide(shown: &mut Query<(&Mesh3d, &mut Visibility), With<Footprints>>) {
    for (_, mut vis) in shown {
        vis.set_if_neq(Visibility::Hidden);
    }
}

pub(super) fn plugin(app: &mut App) {
    app.add_systems(
        PostUpdate,
        draw.before(bevy::transform::TransformSystems::Propagate),
    );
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
        assert!(
            tower_discs(&map, TribeId::Blue)
                .iter()
                .all(|d| d.tribe != TribeId::Blue),
            "the player's empty towers: none"
        );
        for &(id, owner) in [ids[0], ids[2]].iter() {
            let u = map.spawn(owner, UnitKind::Warrior, (30 * 512, 30 * 512)).id;
            map.units.iter_mut().find(|x| x.id == u).unwrap().inside = Some(Inside {
                building: id,
                door: (0, 0),
            });
        }
        let discs: Vec<_> = tower_discs(&map, TribeId::Blue)
            .into_iter()
            .filter(|d| d.tribe == TribeId::Blue)
            .collect();
        assert_eq!(discs.len(), 1, "the player's manned one only");
        let h = map.terrain.height_at(30 * 512, 30 * 512, 512);
        assert_eq!(
            discs[0].radius,
            coverage_radius(7, h) as f32,
            "a warrior's radius at the tower's height"
        );
        assert_eq!(discs[0].reach, None, "a warrior's reach is not outlined");
    }

    #[test]
    fn an_enemy_tower_shows_a_small_disc_once_explored_an_ally_s_none() {
        let mut map = GameMap::sandbox_walk();
        map.buildings.clear();
        map.units.clear();
        let mut red = Building::new(BuildingKind::DrumTower, TribeId::Red, 60 * 512, 60 * 512, 0);
        red.id = map.new_id_of();
        map.buildings.push(red);
        let reds = |map: &GameMap| {
            tower_discs(map, TribeId::Blue)
                .into_iter()
                .filter(|d| d.tribe == TribeId::Red)
                .collect::<Vec<_>>()
        };
        let shown = reds(&map);
        assert_eq!(shown.len(), 1, "empty, but an enemy's");
        assert_eq!(
            (shown[0].radius, shown[0].reach),
            (ENEMY_TOWER_RADIUS, None)
        );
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
        assert_eq!(
            coverage_radius(8, 4000),
            12,
            "heights past 1024 count as 1024"
        );
    }

    #[test]
    fn only_preachers_and_firewarriors_reach_is_outlined() {
        assert_eq!(attack_reach(UnitKind::Preacher), Some(2.5));
        assert_eq!(attack_reach(UnitKind::Firewarrior), Some(15.0));
        for kind in [
            UnitKind::Brave,
            UnitKind::Warrior,
            UnitKind::Spy,
            UnitKind::Shaman,
        ] {
            assert_eq!(attack_reach(kind), None);
        }
    }

    #[test]
    fn a_disc_is_a_translucent_fan_its_outline_solid() {
        let tower = |reach| {
            let mut tris = Tris::new(Vec2::new(10.0, 10.0), |d: Vec2| Some(d.extend(0.0)));
            tris.towers(&[TowerDisc {
                at: (10.0, 10.0),
                radius: 5.0,
                tribe: TribeId::Blue,
                reach,
            }]);
            tris
        };
        let t = tower(None);
        assert_eq!(
            (t.pos.len(), t.idx.len()),
            (3 * DISC_SEGMENTS, 3 * DISC_SEGMENTS),
            "a fan, no outline"
        );
        assert!(t.colours.iter().all(|c| (c[3] - DISC_ALPHA).abs() < 1e-6));
        let t = tower(Some(2.5));
        assert_eq!(t.pos.len(), 7 * DISC_SEGMENTS, "and the outline's quads");
        assert_eq!(t.colours.last().unwrap()[3], 1.0, "solid");
    }

    #[test]
    fn cells_and_disc_segments_past_the_rim_are_left_out() {
        let place = |d: Vec2| (d.length() <= HEMISPHERE).then(|| d.extend(0.0));
        let centre = Vec2::new(126.0, 10.0);
        let mut tris = Tris::new(centre, place);
        tris.cell((2, 10), owner_colour(Owner::Tribe(TribeId::Blue)));
        tris.cell((60, 10), owner_colour(Owner::Tribe(TribeId::Red)));
        assert_eq!(
            (tris.pos.len(), tris.colours.len(), tris.idx.len()),
            (4, 4, 6),
            "only the near cell"
        );
        assert_eq!(
            tris.pos[0],
            [4.0, 0.0, 0.0],
            "across the map's edge, the short way"
        );
        let mut tris = Tris::new(centre, place);
        tris.ring((126.0 - 36.0, 10.0), 7.0, [1.0; 4]);
        assert!(
            !tris.pos.is_empty() && tris.pos.len() < 4 * DISC_SEGMENTS,
            "the ring is cut at the rim: {}",
            tris.pos.len()
        );
    }

    #[test]
    fn a_refused_plan_cell_blinks_grey_a_good_one_stays() {
        let cells = [((1, 1), true), ((2, 1), false)];
        let on = plan_colours(&cells, 0);
        assert_eq!(on.len(), 2);
        assert_eq!(
            on[0].1,
            owner_colour(Owner::Tribe(PLAYER)),
            "the player's colour"
        );
        assert!(
            on[1].1[0] == on[1].1[1] && on[1].1[1] == on[1].1[2] && on[1].1[0] > 0.5,
            "light grey"
        );
        assert_eq!(
            (0..8)
                .map(|t| plan_colours(&cells, t).len())
                .collect::<Vec<_>>(),
            [2, 2, 2, 2, 1, 1, 1, 1]
        );
    }

    #[test]
    fn the_spell_range_pulses_between_64_and_192() {
        let alpha = |s| pulse_colour(s)[3];
        assert!((alpha(0.0) - 64.0 / 255.0).abs() < 1e-4);
        assert!((alpha(PULSE_SECS / 2.0) - 192.0 / 255.0).abs() < 1e-4);
        assert!(
            (alpha(PULSE_SECS) - alpha(0.0)).abs() < 1e-4,
            "once a second"
        );
    }

    #[test]
    fn plans_and_buildings_show_their_cells_unexplored_enemies_do_not() {
        let mut map = GameMap::sandbox_walk();
        map.buildings.clear();
        map.buildings.push(Building::site(
            BuildingKind::Hut { size: 1 },
            TribeId::Blue,
            20 * 512,
            20 * 512,
            0,
        ));
        map.buildings.push(Building::new(
            BuildingKind::Temple,
            TribeId::Red,
            60 * 512,
            60 * 512,
            0,
        ));
        let owners = |map: &GameMap| {
            cells(map, TribeId::Blue)
                .into_iter()
                .map(|(_, o)| o)
                .collect::<std::collections::HashSet<_>>()
                .len()
        };
        assert_eq!(owners(&map), 2);
        assert!(
            cells(&map, TribeId::Blue)
                .iter()
                .all(
                    |&((x, z), _)| (19..=21).contains(&x) && (19..=21).contains(&z)
                        || (57..=63).contains(&x)
                )
        );
        map.fog = Some(game_core::fog::Fog::new(128, [TribeId::Blue].into_iter()));
        assert_eq!(owners(&map), 1, "the red temple is on unexplored ground");
    }
}
