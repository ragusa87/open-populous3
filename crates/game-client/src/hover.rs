//! What the mouse is over (`Hovered`) among the views marked `Hoverable` (every unit, wood piles, trees, totems, every
//! building, vehicles; never the reincarnation site), and how it shows (`stands_out`): a 3D model is drawn under a
//! see-through grey, the original's grey (rev/camera.md "The hovered object"); a sprite (units, piles) gets the
//! original's corner brackets (`hover_brackets.rs`). Nothing on land the player has not
//! explored is hovered (fog.rs).

use crate::buildings::BuildingView;
use crate::camera::{CameraRig, CurveParamsRes, GameCamera};
use crate::grounded::{ground_hit, on_disc};
use crate::hud::PanelArea;
use crate::nature::{HoveredTree, TreeView};
use crate::object_light::{FLAT, ObjectMaterial};
use crate::ui_button::Interaction;
use crate::units::selection::{OnScreen, UNIT_HEIGHT, unit_in_sprite};
use crate::units::{PLAYER, UnitInput, UnitView, world_units};
use crate::wood::WoodView;
use crate::world::CurrentMap;
use bevy::mesh::MeshTag;
use bevy::prelude::*;
use game_core::building::{Building, BuildingId, Stage};
use game_core::effect::{Effect, EffectKind};
use game_core::id::Id;
use game_core::map::GameMap;
use game_core::totem::TotemId;
use game_core::tribes::Owner;
use game_core::unit::{UnitId, UnitKind};

/// A click this close to a building's footprint (world units) is on it.
const BUILDING_MARGIN: i32 = 128;

/// The hoverable views of buildings, trees and totems (one query: systems take at most 16 parameters).
type HoverableViews<'w, 's> = Query<
    'w,
    's,
    (
        Option<&'static BuildingView>,
        Option<&'static TreeView>,
        Option<&'static crate::totems::TotemView>,
        &'static GlobalTransform,
        &'static InheritedVisibility,
    ),
    With<Hoverable>,
>;
/// Every tree, building and totem view, with its entity.
type ModelViews<'w, 's> = Query<
    'w,
    's,
    (
        Entity,
        Option<&'static TreeView>,
        Option<&'static BuildingView>,
        Option<&'static crate::totems::TotemView>,
    ),
>;

/// The thing under the mouse: a unit, vehicle, totem, building or swamp by its id, wood or a tree by
/// its index in its `GameMap` list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HoverTarget {
    Unit(UnitId),
    Vehicle(game_core::vehicle::VehicleId),
    Wood(usize),
    Tree(usize),
    Totem(TotemId),
    Building(BuildingId),
    /// Only a tooltip: a swamp has no model.
    Swamp(Id<Effect>),
    /// One of the player's camp fires, by id: only a tooltip.
    Campfire(u32),
    /// A cell in ashes, where nothing can be built yet: only a tooltip.
    Ashes((i32, i32)),
    /// A cell under the fog of war, not explored yet: only a tooltip.
    Unexplored((i32, i32)),
}

#[derive(Resource, Default, Debug, PartialEq)]
pub struct Hovered(pub Option<HoverTarget>);

/// A view the mouse can hover; `health`: a unit also shows its health bar then (the player's
/// own units).
#[derive(Component, Clone, Copy, Debug, Default, PartialEq)]
pub struct Hoverable {
    pub health: bool,
}

/// Meshes never highlighted (a building's smoke puffs).
#[derive(Component)]
pub struct NoOutline;

/// A mesh drawn under a grey layer while its model is hovered.
#[derive(Component)]
struct Highlighted;

/// Picks what is hovered and highlights it: read its result after this.
#[derive(SystemSet, Clone, Debug, PartialEq, Eq, Hash)]
pub struct HoverSystems;

pub struct HoverPlugin;

impl Plugin for HoverPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(crate::hover_brackets::HoverBracketsPlugin)
            .init_resource::<Hovered>()
            .add_systems(
                Update,
                (detect, draw_flat)
                    .chain()
                    .after(UnitInput)
                    .after(crate::units::UnitViews)
                    .after(crate::buildings::RespawnBuildings)
                    .after(crate::views::sync_views::<crate::vehicles::VehicleView>)
                    .in_set(crate::menu::Gameplay)
                    .in_set(HoverSystems),
            );
    }
}

/// What is hovered (for a swamp, just a tooltip) when the cursor is on each of these: a unit first, then
/// a vehicle, a wood pile, a tree, a totem, a building, a swamp last (it is never in the way of anything else).
#[allow(clippy::too_many_arguments)]
pub fn pick(
    unit: Option<UnitId>,
    vehicle: Option<game_core::vehicle::VehicleId>,
    wood: Option<usize>,
    tree: Option<usize>,
    totem: Option<TotemId>,
    building: Option<BuildingId>,
    swamp: Option<Id<Effect>>,
) -> Option<HoverTarget> {
    unit.map(HoverTarget::Unit)
        .or(vehicle.map(HoverTarget::Vehicle))
        .or(wood.map(HoverTarget::Wood))
        .or(tree.map(HoverTarget::Tree))
        .or(totem.map(HoverTarget::Totem))
        .or(building.map(HoverTarget::Building))
        .or(swamp.map(HoverTarget::Swamp))
}

/// The swamp whose cells (`game_core::swamp::cells`) hold world point `at`, its effect id.
fn swamp_at(map: &GameMap, at: (u16, u16)) -> Option<Id<Effect>> {
    let cell = (
        (at.0 as u32 / pop3_format::WORLD_UNITS_PER_CELL) as i32,
        (at.1 as u32 / pop3_format::WORLD_UNITS_PER_CELL) as i32,
    );
    let size = map.terrain.size() as i32;
    map.effects
        .entries()
        .find(|(_, e)| {
            matches!(e.kind, EffectKind::Swamp(_))
                && game_core::swamp::cells((e.x, e.z), size).contains(&cell)
        })
        .map(|&(id, _)| id)
}

/// The id of `player`'s camp fire whose cell holds world point `at`: another tribe's is never seen.
pub fn campfire_at(
    map: &GameMap,
    at: (u16, u16),
    player: game_core::tribes::TribeId,
) -> Option<u32> {
    map.campfire_at(at)
        .filter(|f| f.owner == game_core::tribes::Owner::Tribe(player))
        .map(|f| f.id)
}

/// The totem standing at world point `at` (`GameMap::totem_at`) if `hoverable` accepts it.
pub fn totem_at(
    map: &GameMap,
    at: (u16, u16),
    hoverable: impl Fn(TotemId) -> bool,
) -> Option<TotemId> {
    map.totem_at(at)
        .map(|i| map.totems[i].id)
        .filter(|&id| hoverable(id))
}

/// A building, totem or vehicle as seen on screen: its index, the box around its model (pixels) and how far it
/// is from the eye.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ModelOnScreen {
    pub index: usize,
    pub min: Vec2,
    pub max: Vec2,
    /// Distance from the camera to the model's foot.
    pub depth: f32,
    /// How far its footprint reaches from its foot, at its scale.
    pub reach: f32,
}

/// Margin past a footprint before the ground in front of a model counts as hiding it.
const GROUND_MARGIN: f32 = 1.0;

/// Whether the cursor's ray meets the ground (a hill, the planet's curve) `ground` along it, before
/// a thing standing `depth` from the camera with a footprint `reach` around its foot.
pub fn hidden_by_ground(ground: Option<f32>, depth: f32, reach: f32) -> bool {
    ground.is_some_and(|g| g + reach + GROUND_MARGIN < depth)
}

/// The model under the cursor: inside its box on screen, the nearest one when several overlap. The
/// whole model counts, not only its footprint on the ground (with a low camera, the cursor on a tower's
/// top points at the ground behind it), unless the ground hides it: `ground` how far the cursor's ray
/// meets the ground.
pub fn model_on_screen(
    cursor: Vec2,
    models: &[ModelOnScreen],
    ground: Option<f32>,
) -> Option<usize> {
    models
        .iter()
        .filter(|b| {
            (b.min.x..=b.max.x).contains(&cursor.x) && (b.min.y..=b.max.y).contains(&cursor.y)
        })
        .filter(|b| !hidden_by_ground(ground, b.depth, b.reach))
        .min_by(|a, b| a.depth.total_cmp(&b.depth))
        .map(|b| b.index)
}

/// The box on screen around a model standing at `gt`: its footprint (`half` cells either side along
/// its own axes) from the ground up to `height` cells, both at the model's scale.
pub fn screen_box(
    cam: (&Camera, &GlobalTransform),
    gt: &GlobalTransform,
    half: Vec2,
    height: f32,
) -> Option<(Vec2, Vec2)> {
    let s = gt.scale();
    let (o, right, back, up) = (
        gt.translation(),
        gt.right() * half.x * s.x,
        gt.back() * half.y * s.z,
        gt.up() * height * s.y,
    );
    let mut points = Vec::with_capacity(8);
    for corner in [right + back, right - back, -right + back, -right - back] {
        for lift in [Vec3::ZERO, up] {
            points.push(cam.0.world_to_viewport(cam.1, o + corner + lift).ok()?);
        }
    }
    let min = points.iter().fold(Vec2::MAX, |a, p| a.min(*p));
    let max = points.iter().fold(Vec2::MIN, |a, p| a.max(*p));
    Some((min, max))
}

/// The first building whose footprint holds world point `at` and that `hoverable` accepts.
pub fn building_at(
    map: &GameMap,
    at: (u16, u16),
    hoverable: impl Fn(&Building) -> bool,
) -> Option<BuildingId> {
    map.buildings
        .iter()
        .find(|b| b.covers(at, BUILDING_MARGIN) && hoverable(b))
        .map(|b| b.id)
}

/// Dev: `HOVER=unit:3` (a unit's id; or `building`, `totem`, `vehicle` and an id; or `wood`, `tree` and an index in
/// its `GameMap` list) puts the halo there instead of under the mouse, for screenshots.
pub fn parse_target(v: &str) -> Option<HoverTarget> {
    let (kind, index) = v.split_once(':')?;
    let i = index.trim().parse().ok()?;
    Some(match kind.trim() {
        "unit" => HoverTarget::Unit(Id::from_raw(i as u32)),
        "wood" => HoverTarget::Wood(i),
        "tree" => HoverTarget::Tree(i),
        "building" => HoverTarget::Building(Id::from_raw(i as u32)),
        "totem" => HoverTarget::Totem(Id::from_raw(i as u32)),
        "vehicle" => HoverTarget::Vehicle(game_core::id::Id::from_raw(i as u32)),
        "swamp" => HoverTarget::Swamp(Id::from_raw(i as u32)),
        "campfire" => HoverTarget::Campfire(i as u32),
        _ => return None,
    })
}

/// Index in `GameMap::wood` of the pile at world point `at` (`GameMap::wood_at`).
fn wood_index(map: &GameMap, at: (u16, u16)) -> Option<usize> {
    let pile = map.wood_at(at)?;
    map.wood.iter().position(|w| (w.x, w.z) == pile)
}

#[allow(clippy::too_many_arguments)]
fn detect(
    windows: Query<&Window>,
    ui: Query<&Interaction>,
    blueprint: Res<crate::blueprint::Blueprint>,
    cams: Query<(&Camera, &GlobalTransform), With<GameCamera>>,
    units: Query<(&UnitView, &GlobalTransform, &Visibility), With<Hoverable>>,
    woods: Query<&WoodView, With<Hoverable>>,
    views: HoverableViews,
    map: Res<CurrentMap>,
    rig: Res<CameraRig>,
    params: Res<CurveParamsRes>,
    tree: Res<HoveredTree>,
    selection: Res<crate::units::selection::Selection>,
    heights: Res<crate::buildings::ModelHeights>,
    vehicles: Query<
        (&crate::views::ViewOf, &GlobalTransform),
        (With<crate::vehicles::VehicleView>, With<Hoverable>),
    >,
    mut hovered: ResMut<Hovered>,
    (mut forced, panel): (Local<Option<Option<HoverTarget>>>, Res<PanelArea>),
) {
    if let Some(target) =
        *forced.get_or_insert_with(|| std::env::var("HOVER").ok().and_then(|v| parse_target(&v)))
    {
        hovered.set_if_neq(Hovered(Some(target)));
        return;
    }
    let cursor = windows.iter().next().and_then(Window::cursor_position);
    let over_ui = ui.iter().any(|i| *i != Interaction::None);
    // Nothing is hovered on the globe: its marks are flat pictures, the 3D world under them is not drawn.
    let on_map = cursor
        .filter(|c| panel.on_map(*c) && !over_ui && !blueprint.is_active() && !rig.in_globe());
    // A model not drawn (not placed yet, kept out of sight by a script) is not hovered either.
    let shown: Vec<_> = views
        .iter()
        .filter(|(.., vis)| vis.get())
        .map(|(b, t, totem, gt, _)| (b, t, totem, gt))
        .collect();
    let target = on_map.zip(cams.iter().next()).and_then(|(c, cam)| {
        let ray = cam.0.viewport_to_world(cam.1, c).ok();
        let ground_t = ray
            .and_then(|r| ground_hit(&map.0.terrain, rig.focus, &params.0, r.origin, *r.direction));
        let people: Vec<OnScreen> = units
            .iter()
            .filter(|(_, _, vis)| **vis != Visibility::Hidden)
            .filter_map(|(v, gt, _)| {
                let u = map
                    .0
                    .unit(v.0)
                    .filter(|u| {
                        u.is_alive()
                            && u.inside.is_none()
                            && !selection.contains(u.id)
                            && !crate::units::unseen(&map.0, u)
                    })?
                    .pickable()?;
                let depth = cam.1.translation().distance(gt.translation());
                if hidden_by_ground(ground_t, depth, 0.0) {
                    return None;
                }
                let feet = cam.0.world_to_viewport(cam.1, gt.translation()).ok()?;
                let head = cam
                    .0
                    .world_to_viewport(cam.1, gt.translation() + gt.up() * UNIT_HEIGHT)
                    .ok()?;
                Some(OnScreen::new(u, feet, head).at_depth(depth))
            })
            .collect();
        let unit = unit_in_sprite(c, &people).map(|p| p.id());
        let ground = ray
            .zip(ground_t)
            .and_then(|(r, t)| on_disc(&map.0.terrain, rig.focus, &params.0, r.get_point(t)))
            .map(world_units);
        let wood = ground
            .and_then(|at| wood_index(&map.0, at))
            .filter(|&i| woods.iter().any(|w| w.0 == i));
        // Plans have no view to outline but are hovered for their tooltip.
        let plan = |b: &Building| b.owner == PLAYER && b.stage() == Stage::Blueprint;
        let standing: Vec<ModelOnScreen> = shown
            .iter()
            .copied()
            .filter_map(|(b, _, _, gt)| {
                let i = map.0.building_index(b?.0)?;
                let building = &map.0.buildings[i];
                let f = building.kind.footprint();
                let half = Vec2::new(f.half.0 as f32, f.half.1 as f32) / 512.0;
                let height = heights.0.get(&building.id).copied().unwrap_or(1.0);
                let (min, max) = screen_box(cam, gt, half, height)?;
                Some(ModelOnScreen {
                    index: i,
                    min,
                    max,
                    depth: cam.1.translation().distance(gt.translation()),
                    reach: half.length() * gt.scale().max_element(),
                })
            })
            .collect();
        let building = model_on_screen(c, &standing, ground_t)
            .map(|i| map.0.buildings[i].id)
            .or_else(|| ground.and_then(|at| building_at(&map.0, at, plan)));
        let tree = tree
            .tree
            .filter(|&i| shown.iter().any(|(_, t, _, _)| t.is_some_and(|t| t.0 == i)));
        let totems: Vec<ModelOnScreen> = shown
            .iter()
            .copied()
            .filter_map(|(_, _, t, gt)| {
                let t = t?;
                let i = map
                    .0
                    .totem_index(t.id)
                    .filter(|&i| !map.0.totems[i].is_gone())?;
                let half = Vec2::splat(crate::totems::HALF);
                let (min, max) = screen_box(cam, gt, half, t.top)?;
                Some(ModelOnScreen {
                    index: i,
                    min,
                    max,
                    depth: cam.1.translation().distance(gt.translation()),
                    reach: half.length() * gt.scale().max_element(),
                })
            })
            .collect();
        let totem = model_on_screen(c, &totems, ground_t)
            .map(|i| map.0.totems[i].id)
            .or_else(|| {
                ground.and_then(|at| {
                    totem_at(&map.0, at, |id| {
                        shown
                            .iter()
                            .any(|(_, _, t, _)| t.is_some_and(|t| t.id == id))
                    })
                })
            });
        let ids: Vec<game_core::vehicle::VehicleId> = vehicles
            .iter()
            .map(|(of, _)| game_core::id::Id::from_raw(of.id))
            .collect();
        let afloat: Vec<ModelOnScreen> = vehicles
            .iter()
            .enumerate()
            .filter_map(|(index, (_, gt))| {
                let v = map.0.vehicle(ids[index])?;
                let (min, max) = screen_box(
                    cam,
                    gt,
                    Vec2::splat(crate::vehicles::HALF),
                    crate::vehicles::top(&map.0, v, params.0.height_scale),
                )?;
                Some(ModelOnScreen {
                    index,
                    min,
                    max,
                    depth: cam.1.translation().distance(gt.translation()),
                    reach: crate::vehicles::HALF
                        * std::f32::consts::SQRT_2
                        * gt.scale().max_element(),
                })
            })
            .collect();
        let vehicle = model_on_screen(c, &afloat, ground_t).map(|i| ids[i]);
        let swamp = ground.and_then(|at| swamp_at(&map.0, at));
        let seen = |at: (u16, u16)| !crate::fog::hidden_world(&map.0, at);
        let wood = wood.filter(|&i| map.0.wood.get(i).is_some_and(|w| seen((w.x, w.z))));
        let tree = tree.filter(|&i| map.0.trees.get(i).is_some_and(|t| seen((t.x, t.z))));
        let totem = totem.filter(|&id| map.0.totem(id).is_some_and(|t| seen((t.x, t.z))));
        let building = building.filter(|&id| map.0.building(id).is_some_and(|b| seen(b.centre())));
        let vehicle = vehicle.filter(|&id| map.0.vehicle(id).is_some_and(|v| seen((v.x, v.z))));
        let swamp = swamp.filter(|_| ground.is_some_and(seen));
        let campfire = ground.and_then(|at| campfire_at(&map.0, at, crate::units::PLAYER));
        pick(unit, vehicle, wood, tree, totem, building, None)
            .or(campfire.map(HoverTarget::Campfire))
            .or(swamp.map(HoverTarget::Swamp))
            .or_else(|| {
                let cell = game_core::slots::spot_cell(game_core::slots::spot_of(ground?));
                if !seen(ground?) {
                    return Some(HoverTarget::Unexplored(cell));
                }
                (!map.0.ashes.buildable(cell)).then_some(HoverTarget::Ashes(cell))
            })
    });
    hovered.set_if_neq(Hovered(target));
}

/// Whether the pointer is about to act on what it is over: people selected or a spell aimed (the original's pointer modes
/// 12 and 13).
#[derive(bevy::ecs::system::SystemParam)]
pub struct Pointing<'w> {
    selection: Res<'w, crate::units::selection::Selection>,
    spell: Res<'w, crate::hud::spells::SelectedSpell>,
}

impl Pointing<'_> {
    pub fn active(&self) -> bool {
        !self.selection.units.is_empty() || self.spell.0.is_some()
    }
}

/// Whether the thing under the mouse shows it (rev/camera.md "The hovered object", "The hovered person" [exe]): the
/// player's own, what is neutral, vehicles and any tribe's spies always; another tribe's people and buildings while
/// `active` (`Pointing`); a wildman and the player's own angel of death never.
pub fn stands_out(map: &GameMap, target: HoverTarget, active: bool) -> bool {
    let own = Owner::Tribe(PLAYER);
    match target {
        HoverTarget::Unit(id) => map.unit(id).is_some_and(|u| match u.kind {
            UnitKind::AngelOfDeath => u.owner != own,
            _ if u.owner == Owner::Wild => false,
            UnitKind::Spy => true,
            _ => active || u.owner == own,
        }),
        HoverTarget::Building(id) => map
            .building(id)
            .is_some_and(|b| active || b.owner == own || b.owner == Owner::Wild),
        _ => true,
    }
}

/// Draws the hovered model in one flat grey (`object_light::FLAT`), and no other.
fn draw_flat(
    mut commands: Commands,
    hovered: Res<Hovered>,
    pointing: Pointing,
    map: Res<CurrentMap>,
    models: ModelViews,
    (vehicles, angels): (
        Query<(Entity, &crate::views::ViewOf), With<crate::vehicles::VehicleView>>,
        Query<(Entity, &crate::views::ViewOf), With<crate::angel_of_death::AngelOfDeathView>>,
    ),
    children: Query<&Children>,
    plain: Query<
        (),
        (
            With<MeshMaterial3d<ObjectMaterial>>,
            Without<NoOutline>,
            Without<Highlighted>,
        ),
    >,
    flat: Query<Entity, With<Highlighted>>,
) {
    let target = hovered
        .0
        .filter(|&t| stands_out(&map.0, t, pointing.active()));
    let model = target.and_then(|target| match target {
        HoverTarget::Vehicle(id) => vehicles
            .iter()
            .find(|(_, of)| of.id == id.raw())
            .map(|(e, _)| e),
        HoverTarget::Unit(id) => angels
            .iter()
            .find(|(_, of)| of.id == id.raw())
            .map(|(e, _)| e),
        _ => models
            .iter()
            .find(|(_, tree, building, totem)| match target {
                HoverTarget::Tree(i) => tree.is_some_and(|t| t.0 == i),
                HoverTarget::Building(id) => building.is_some_and(|b| b.0 == id),
                HoverTarget::Totem(id) => totem.is_some_and(|t| t.id == id),
                _ => false,
            })
            .map(|(e, ..)| e),
    });
    let parts: Vec<Entity> = model
        .into_iter()
        .flat_map(|root| std::iter::once(root).chain(children.iter_descendants(root)))
        .collect();
    for &e in parts.iter().filter(|&&e| plain.contains(e)) {
        commands.entity(e).insert((Highlighted, FLAT));
    }
    for e in flat.iter().filter(|e| !parts.contains(e)) {
        commands.entity(e).remove::<(Highlighted, MeshTag)>();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_building_is_under_the_cursor_anywhere_on_its_model_the_nearest_first() {
        let tower = ModelOnScreen {
            index: 1,
            min: Vec2::new(100.0, 50.0),
            max: Vec2::new(140.0, 200.0),
            depth: 20.0,
            reach: 1.0,
        };
        let hut = ModelOnScreen {
            index: 2,
            min: Vec2::new(90.0, 150.0),
            max: Vec2::new(180.0, 210.0),
            depth: 12.0,
            reach: 1.0,
        };
        assert_eq!(
            model_on_screen(Vec2::new(120.0, 60.0), &[tower, hut], None),
            Some(1),
            "the tower's top"
        );
        assert_eq!(
            model_on_screen(Vec2::new(120.0, 180.0), &[tower, hut], None),
            Some(2),
            "the hut in front of it"
        );
        assert_eq!(
            model_on_screen(Vec2::new(120.0, 40.0), &[tower, hut], None),
            None,
            "above them"
        );
        assert_eq!(
            model_on_screen(Vec2::new(120.0, 60.0), &[tower, hut], Some(25.0)),
            Some(1),
            "the ground meets the ray behind the tower"
        );
    }

    #[test]
    fn the_ground_in_front_hides_a_model_but_not_its_own_footprint() {
        assert!(
            hidden_by_ground(Some(30.0), 60.0, 2.0),
            "behind the planet's curve"
        );
        assert!(!hidden_by_ground(Some(58.0), 60.0, 2.0), "its foot");
        assert!(!hidden_by_ground(None, 60.0, 2.0), "the ray in the sky");
        let far = ModelOnScreen {
            index: 3,
            min: Vec2::ZERO,
            max: Vec2::splat(50.0),
            depth: 60.0,
            reach: 2.0,
        };
        assert_eq!(model_on_screen(Vec2::splat(10.0), &[far], Some(30.0)), None);
    }

    #[test]
    fn a_unit_wins_over_wood_trees_buildings_and_a_swamp_last_of_all() {
        let boat = Some(game_core::id::Id::from_raw(9));
        let swamp = Some(game_core::id::Id::from_raw(4));
        assert_eq!(
            pick(
                Some(Id::from_raw(3)),
                boat,
                Some(1),
                Some(2),
                Some(Id::from_raw(5)),
                Some(Id::from_raw(6)),
                swamp
            ),
            Some(HoverTarget::Unit(Id::from_raw(3)))
        );
        assert_eq!(
            pick(
                None,
                boat,
                Some(1),
                Some(2),
                Some(Id::from_raw(5)),
                Some(Id::from_raw(6)),
                swamp
            ),
            Some(HoverTarget::Vehicle(game_core::id::Id::from_raw(9)))
        );
        assert_eq!(
            pick(
                None,
                None,
                Some(1),
                Some(2),
                Some(Id::from_raw(5)),
                Some(Id::from_raw(6)),
                swamp
            ),
            Some(HoverTarget::Wood(1))
        );
        assert_eq!(
            pick(
                None,
                None,
                None,
                Some(2),
                Some(Id::from_raw(5)),
                Some(Id::from_raw(6)),
                swamp
            ),
            Some(HoverTarget::Tree(2))
        );
        assert_eq!(
            pick(
                None,
                None,
                None,
                None,
                Some(Id::from_raw(5)),
                Some(Id::from_raw(6)),
                swamp
            ),
            Some(HoverTarget::Totem(Id::from_raw(5)))
        );
        assert_eq!(
            pick(None, None, None, None, None, Some(Id::from_raw(6)), swamp),
            Some(HoverTarget::Building(Id::from_raw(6)))
        );
        assert_eq!(
            pick(None, None, None, None, None, None, swamp),
            Some(HoverTarget::Swamp(game_core::id::Id::from_raw(4)))
        );
        assert_eq!(pick(None, None, None, None, None, None, None), None);
    }

    #[test]
    fn a_totem_is_under_the_cursor_near_its_centre_across_the_seam() {
        use game_core::totem::{Totem, TotemKind};
        let mut map = GameMap::sandbox_worship();
        map.totems.clear();
        let head = map.add_totem(Totem::new(TotemKind::StoneHead, (100, 30000)));
        let other = map.add_totem(Totem::new(TotemKind::Totem, (40000, 40000)));
        assert_eq!(
            totem_at(
                &map,
                (100 + game_core::worship::TOTEM_MARGIN as u16, 30000),
                |_| true
            ),
            Some(head)
        );
        assert_eq!(
            totem_at(&map, (65500, 30100), |_| true),
            Some(head),
            "across the map's seam"
        );
        assert_eq!(
            totem_at(
                &map,
                (100 + game_core::worship::TOTEM_MARGIN as u16 + 1, 30000),
                |_| true
            ),
            None
        );
        assert_eq!(
            totem_at(&map, (40000, 40000), |id| id != other),
            None,
            "no view to hover"
        );
    }

    #[test]
    fn dev_target_by_kind_and_index() {
        assert_eq!(parse_target("tree:4"), Some(HoverTarget::Tree(4)));
        assert_eq!(
            parse_target("building: 2"),
            Some(HoverTarget::Building(Id::from_raw(2)))
        );
        assert_eq!(
            parse_target("vehicle:40"),
            Some(HoverTarget::Vehicle(game_core::id::Id::from_raw(40)))
        );
        assert_eq!(parse_target("campfire:3"), Some(HoverTarget::Campfire(3)));
        assert_eq!(parse_target("rock:1"), None);
        assert_eq!(parse_target("unit"), None);
    }

    #[test]
    fn only_hoverable_standing_buildings_are_hovered() {
        let map = GameMap::sandbox_buildings();
        let mine = map
            .buildings
            .iter()
            .find(|b| b.owner == PLAYER && b.stage() == Stage::Built)
            .unwrap();
        let theirs = map.buildings.iter().find(|b| b.owner != PLAYER).unwrap();
        let plan = map
            .buildings
            .iter()
            .find(|b| b.owner == PLAYER && b.stage() == Stage::Blueprint)
            .unwrap();
        let players = |b: &Building| b.owner == PLAYER;
        assert_eq!(building_at(&map, mine.centre(), players), Some(mine.id));
        assert_eq!(
            building_at(&map, theirs.centre(), players),
            None,
            "not hoverable"
        );
        assert_eq!(
            building_at(&map, theirs.centre(), |_| true),
            Some(theirs.id)
        );
        assert_eq!(
            building_at(&map, plan.centre(), |_| true),
            Some(plan.id),
            "a plan, for its tooltip"
        );
    }

    #[test]
    fn what_is_theirs_neutral_or_a_spy_stands_out_enemies_only_while_pointing() {
        use game_core::tribes::TribeId;
        let mut map = GameMap::sandbox_units();
        let red = Owner::Tribe(TribeId::Red);
        let mut add = |owner, kind| HoverTarget::Unit(map.spawn(owner, kind, (0, 0)).id);
        let own = add(Owner::Tribe(PLAYER), UnitKind::Brave);
        let enemy = add(red, UnitKind::Brave);
        let spy = add(red, UnitKind::Spy);
        let wild = add(Owner::Wild, UnitKind::Wildman);
        let own_angel = add(Owner::Tribe(PLAYER), UnitKind::AngelOfDeath);
        let shows = |t, active| stands_out(&map, t, active);
        for t in [own, spy, HoverTarget::Tree(0), HoverTarget::Wood(0)] {
            assert!(shows(t, false) && shows(t, true), "{t:?}");
        }
        assert!(!shows(enemy, false) && shows(enemy, true));
        for t in [wild, own_angel] {
            assert!(!shows(t, false) && !shows(t, true), "{t:?}");
        }
    }

    #[test]
    fn a_model_is_flat_while_hovered_only() {
        let mut map = GameMap::sandbox_worship();
        map.totems.clear();
        let mut app = App::new();
        app.insert_resource(CurrentMap(map))
            .insert_resource(Hovered(Some(HoverTarget::Tree(3))))
            .init_resource::<crate::units::selection::Selection>()
            .init_resource::<crate::hud::spells::SelectedSpell>()
            .add_systems(Update, draw_flat);
        let part = || MeshMaterial3d(Handle::<ObjectMaterial>::default());
        let world = app.world_mut();
        let trunk = world.spawn(part()).id();
        let smoke = world.spawn((part(), NoOutline)).id();
        world.spawn(TreeView(3)).add_children(&[trunk, smoke]);
        let other = world.spawn((TreeView(4), part())).id();
        let flat = |app: &App, e| app.world().get::<MeshTag>(e) == Some(&FLAT);
        app.update();
        assert!(flat(&app, trunk) && !flat(&app, smoke) && !flat(&app, other));
        app.world_mut().resource_mut::<Hovered>().0 = None;
        app.update();
        assert!(!flat(&app, trunk));
    }
}
