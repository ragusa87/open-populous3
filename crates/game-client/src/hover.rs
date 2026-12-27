//! What the mouse is over (`Hovered`) and its halo: a light outline around views marked `Hoverable`
//! (every unit, wood piles, trees, totems, every building, vehicles; never the reincarnation site). Sprites (units, piles) get a
//! quad behind them that draws only the pixels just outside their silhouette (`hover_outline.wesl`);
//! 3D models (trees, buildings) get an inverted hull: their meshes pushed out along the normals, front
//! faces culled, so only a rim shows around them. Nothing on land the player has not explored is hovered (fog.rs).

use crate::buildings::BuildingView;
use crate::camera::{CameraRig, CurveParamsRes, GameCamera};
use crate::grounded::{ground_hit, on_disc};
use crate::hud::PanelArea;
use crate::nature::{HoveredTree, TreeView};
use crate::object_light::ObjectMaterial;
use crate::ui_button::Interaction;
use crate::units::selection::{OnScreen, UNIT_HEIGHT, unit_in_sprite};
use crate::units::sprite_material::UnitSpriteMaterial;
use crate::units::{PLAYER, UnitInput, UnitSprite, UnitView, world_units};
use crate::wood::{WoodBody, WoodView};
use crate::world::CurrentMap;
use bevy::asset::{RenderAssetUsages, embedded_asset};
use bevy::light::NotShadowCaster;
use bevy::mesh::{Indices, MeshVertexBufferLayoutRef, PrimitiveTopology, VertexAttributeValues};
use bevy::pbr::{MaterialPipeline, MaterialPipelineKey};
use bevy::prelude::*;
use bevy::render::render_resource::{
    AsBindGroup, Face, RenderPipelineDescriptor, SpecializedMeshPipelineError,
};
use bevy::shader::ShaderRef;
use game_core::building::{Building, BuildingId, Stage};
use game_core::effect::{Effect, EffectKind};
use game_core::id::Id;
use game_core::map::GameMap;
use game_core::totem::TotemId;
use game_core::unit::UnitId;
use std::collections::HashMap;

/// Halo colour: warm white.
const HALO: Color = Color::srgb(1.0, 0.95, 0.7);
/// Sprite outline width and the room left for it around the frame, in sprite base pixels.
const SPRITE_WIDTH_PX: f32 = 1.5;
const SPRITE_MARGIN_PX: f32 = 2.5;
/// 3D outline width, in cells.
const HULL_WIDTH: f32 = 0.03;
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

/// The thing under the mouse that gets a halo: a unit, vehicle, totem, building or swamp by its id, wood or a tree by
/// its index in its `GameMap` list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HoverTarget {
    Unit(UnitId),
    Vehicle(game_core::vehicle::VehicleId),
    Wood(usize),
    Tree(usize),
    Totem(TotemId),
    Building(BuildingId),
    /// No halo (`draw_halo`'s matches fall through to it): a swamp has no model, only a tooltip.
    Swamp(Id<Effect>),
    /// One of the player's camp fires, by id: no halo either, only a tooltip.
    Campfire(u32),
    /// A cell in ashes, where nothing can be built yet: only a tooltip.
    Ashes((i32, i32)),
}

#[derive(Resource, Default, Debug, PartialEq)]
pub struct Hovered(pub Option<HoverTarget>);

/// A view the mouse can hover (halo); `health`: a unit also shows its health bar then (the player's
/// own units).
#[derive(Component, Clone, Copy, Debug, Default, PartialEq)]
pub struct Hoverable {
    pub health: bool,
}

/// Meshes never outlined (a building's smoke puffs).
#[derive(Component)]
pub struct NoOutline;

/// A halo entity, child of what it outlines.
#[derive(Component)]
struct OutlinePart;

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
struct SpriteOutline {
    #[uniform(0)]
    color: LinearRgba,
    #[texture(1)]
    #[sampler(2)]
    sprite: Handle<Image>,
    /// x: outline width in texels.
    #[uniform(3)]
    width: Vec4,
    /// `[u_min, v_min, u_max, v_max]` of this frame's own rect in `sprite`: the whole image for a frame with its
    /// own dedicated texture, a sub-rect when `sprite` is a shared atlas (`upload_frames`) - the margin
    /// `sprite_outline_mesh` extrapolates past this rect must still read as "outside the sprite" to the shader,
    /// not just outside the whole atlas image (`hover_outline.wesl`'s `alpha`).
    #[uniform(4)]
    frame_rect: Vec4,
}

impl Material for SpriteOutline {
    fn fragment_shader() -> ShaderRef {
        "embedded://game_client/hover_outline.wesl".into()
    }

    /// Both sides, like the sprites themselves (some face the camera with their back).
    fn specialize(
        _: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _: &MeshVertexBufferLayoutRef,
        _: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        descriptor.primitive.cull_mode = None;
        Ok(())
    }
}

/// Outline meshes and materials made so far, by the mesh they outline (and hull width).
#[derive(Resource, Default)]
struct OutlineCache {
    sprites: HashMap<AssetId<Mesh>, (Handle<Mesh>, Handle<SpriteOutline>)>,
    /// A unit's halo, by its frame's quad and its kind and tribe's material (the quad is shared by every tribe).
    units: HashMap<
        (AssetId<Mesh>, AssetId<UnitSpriteMaterial>),
        (Handle<Mesh>, Handle<UnitSpriteMaterial>),
    >,
    hulls: HashMap<(AssetId<Mesh>, u32), Option<Handle<Mesh>>>,
    hull_material: Option<Handle<StandardMaterial>>,
}

impl OutlineCache {
    /// Forgets the outlines made from mesh `id`, changed in place (a vault's door and top): the next
    /// halo is made again from its new shape.
    fn forget(&mut self, id: AssetId<Mesh>) {
        self.sprites.remove(&id);
        self.units.retain(|(mesh, _), _| *mesh != id);
        self.hulls.retain(|(mesh, _), _| *mesh != id);
    }
}

fn forget_changed_outlines(
    mut events: MessageReader<AssetEvent<Mesh>>,
    mut cache: ResMut<OutlineCache>,
) {
    for event in events.read() {
        if let AssetEvent::Modified { id } = event {
            cache.forget(*id);
        }
    }
}

/// An outline whose model was despawned before it could follow (a view rebuilt the frame it was made) would stand
/// alone at the world's origin, where the camera's focus is drawn: it goes.
fn drop_orphan_outlines(
    mut commands: Commands,
    orphans: Query<Entity, (With<OutlinePart>, Without<ChildOf>)>,
) {
    for e in &orphans {
        commands.entity(e).despawn();
    }
}

/// Picks what is hovered and outlines it: read its result after this.
#[derive(SystemSet, Clone, Debug, PartialEq, Eq, Hash)]
pub struct HoverSystems;

pub struct HoverPlugin;

impl Plugin for HoverPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "hover_outline.wesl");
        app.add_plugins(MaterialPlugin::<SpriteOutline>::default())
            .init_resource::<Hovered>()
            .init_resource::<OutlineCache>()
            .add_systems(
                Update,
                (
                    forget_changed_outlines,
                    drop_orphan_outlines,
                    detect,
                    draw_halo,
                )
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

/// What gets the halo (or, for a swamp, just a tooltip) when the cursor is on each of these: a unit first, then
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
                (!map.0.ashes.buildable(cell) && seen(ground?)).then_some(HoverTarget::Ashes(cell))
            })
    });
    hovered.set_if_neq(Hovered(target));
}

/// A halo's own look: around a sprite with a texture (wood), around a unit, or a 3D model's hull.
enum Halo {
    Sprite(Handle<SpriteOutline>),
    Unit(Handle<UnitSpriteMaterial>),
    Hull,
}

/// Keeps one halo on the hovered thing and none elsewhere.
#[allow(clippy::too_many_arguments)]
fn draw_halo(
    mut commands: Commands,
    hovered: Res<Hovered>,
    mut cache: ResMut<OutlineCache>,
    mut meshes: ResMut<Assets<Mesh>>,
    (mut sprite_mats, mut unit_mats): (
        ResMut<Assets<SpriteOutline>>,
        ResMut<Assets<UnitSpriteMaterial>>,
    ),
    mut mats: ResMut<Assets<StandardMaterial>>,
    images: Res<Assets<Image>>,
    unit_sprites: Query<(Entity, &UnitSprite)>,
    wood_views: Query<(&WoodView, &Children)>,
    wood_bodies: Query<Entity, With<WoodBody>>,
    models: ModelViews,
    children: Query<&Children>,
    vehicles: Query<(Entity, &crate::views::ViewOf), With<crate::vehicles::VehicleView>>,
    shapes: Query<
        (
            &Mesh3d,
            Option<&MeshMaterial3d<StandardMaterial>>,
            &GlobalTransform,
        ),
        (
            Or<(
                With<MeshMaterial3d<StandardMaterial>>,
                With<MeshMaterial3d<ObjectMaterial>>,
            )>,
            Without<OutlinePart>,
            Without<NoOutline>,
        ),
    >,
    unit_shapes: Query<(&Mesh3d, &MeshMaterial3d<UnitSpriteMaterial>), Without<OutlinePart>>,
    mut parts: Query<
        (
            Entity,
            &ChildOf,
            &mut Mesh3d,
            Option<&mut MeshMaterial3d<SpriteOutline>>,
            Option<&mut MeshMaterial3d<UnitSpriteMaterial>>,
        ),
        With<OutlinePart>,
    >,
) {
    let sprite = match hovered.0 {
        Some(HoverTarget::Unit(id)) => unit_sprites.iter().find(|(_, s)| s.0 == id).map(|(e, _)| e),
        Some(HoverTarget::Wood(i)) => wood_views
            .iter()
            .find(|(v, _)| v.0 == i)
            .and_then(|(_, c)| c.iter().find(|&e| wood_bodies.contains(e))),
        _ => None,
    };
    let model = match hovered.0 {
        Some(HoverTarget::Tree(i)) => models
            .iter()
            .find(|(_, t, _, _)| t.is_some_and(|t| t.0 == i))
            .map(|(e, ..)| e),
        Some(HoverTarget::Building(id)) => models
            .iter()
            .find(|(_, _, b, _)| b.is_some_and(|b| b.0 == id))
            .map(|(e, ..)| e),
        Some(HoverTarget::Totem(id)) => models
            .iter()
            .find(|(_, _, _, t)| t.is_some_and(|t| t.id == id))
            .map(|(e, ..)| e),
        Some(HoverTarget::Vehicle(id)) => vehicles
            .iter()
            .find(|(_, of)| of.id == id.raw())
            .map(|(e, _)| e),
        _ => None,
    };
    let mut wanted: Vec<(Entity, Handle<Mesh>, Halo)> = Vec::new();
    if let Some(e) = sprite
        && let Ok((mesh, mat)) = unit_shapes.get(e)
    {
        let key = (mesh.0.id(), mat.0.id());
        let made = cache.units.get(&key).cloned().or_else(|| {
            let look = unit_mats.get(&mat.0)?;
            let atlas_texels = images.get(look.index())?.width() as f32;
            let (outline, width, frame_rect) =
                sprite_outline_mesh(meshes.get(&mesh.0)?, atlas_texels)?;
            let halo = look.outline(HALO, width, frame_rect);
            let made = (meshes.add(outline), unit_mats.add(halo));
            cache.units.insert(key, made.clone());
            Some(made)
        });
        if let Some((m, s)) = made {
            wanted.push((e, m, Halo::Unit(s)));
        }
    } else if let Some(e) = sprite
        && let Ok((mesh, Some(mat), _)) = shapes.get(e)
    {
        let made = cache.sprites.get(&mesh.0.id()).cloned().or_else(|| {
            let texture = mats.get(&mat.0)?.base_color_texture.clone()?;
            let atlas_texels = images.get(&texture)?.width() as f32;
            let (outline, width, frame_rect) =
                sprite_outline_mesh(meshes.get(&mesh.0)?, atlas_texels)?;
            let made = (
                meshes.add(outline),
                sprite_mats.add(SpriteOutline {
                    color: HALO.into(),
                    sprite: texture,
                    width: Vec4::new(width, 0.0, 0.0, 0.0),
                    frame_rect,
                }),
            );
            cache.sprites.insert(mesh.0.id(), made.clone());
            Some(made)
        });
        if let Some((m, s)) = made {
            wanted.push((e, m, Halo::Sprite(s)));
        }
    }
    if let Some(root) = model {
        cache.hull_material.get_or_insert_with(|| {
            mats.add(StandardMaterial {
                base_color: HALO,
                unlit: true,
                cull_mode: Some(Face::Front),
                ..default()
            })
        });
        for e in std::iter::once(root).chain(children.iter_descendants(root)) {
            let Ok((mesh, _, gt)) = shapes.get(e) else {
                continue;
            };
            let scale = gt.compute_transform().scale;
            let width = HULL_WIDTH / ((scale.x + scale.y + scale.z) / 3.0).max(1e-4);
            let key = (mesh.0.id(), (width * 10_000.0) as u32);
            let hull = match cache.hulls.get(&key) {
                Some(h) => h.clone(),
                None => {
                    let h = meshes
                        .get(&mesh.0)
                        .and_then(|m| hull(m, width))
                        .map(|m| meshes.add(m));
                    cache.hulls.insert(key, h.clone());
                    h
                }
            };
            if let Some(h) = hull {
                wanted.push((e, h, Halo::Hull));
            }
        }
    }
    let mut kept = Vec::new();
    for (part, parent, mut mesh, sprite_mat, unit_mat) in &mut parts {
        let same_kind = |halo: &Halo| match halo {
            Halo::Sprite(_) => sprite_mat.is_some(),
            Halo::Unit(_) => unit_mat.is_some(),
            Halo::Hull => sprite_mat.is_none() && unit_mat.is_none(),
        };
        match wanted.iter().find(|(e, ..)| *e == parent.parent()) {
            Some((e, m, halo)) if !kept.contains(e) && same_kind(halo) => {
                if mesh.0 != *m {
                    mesh.0 = m.clone();
                }
                match (halo, sprite_mat, unit_mat) {
                    (Halo::Sprite(s), Some(mut mat), _) if mat.0 != *s => mat.0 = s.clone(),
                    (Halo::Unit(s), _, Some(mut mat)) if mat.0 != *s => mat.0 = s.clone(),
                    _ => {}
                }
                kept.push(*e);
            }
            _ => commands.entity(part).despawn(),
        }
    }
    for (e, mesh, halo) in wanted.into_iter().filter(|(e, ..)| !kept.contains(e)) {
        let mut part = commands.spawn((
            OutlinePart,
            NotShadowCaster,
            Mesh3d(mesh),
            Transform::default(),
            ChildOf(e),
        ));
        match halo {
            Halo::Sprite(s) => part.insert(MeshMaterial3d(s)),
            Halo::Unit(s) => part.insert(MeshMaterial3d(s)),
            Halo::Hull => part.insert(MeshMaterial3d(
                cache.hull_material.clone().unwrap_or_default(),
            )),
        };
    }
}

/// A sprite quad (`units::sprite_quad`/`sprite_quad_uv`) grown by `SPRITE_MARGIN_PX` on every side, its UVs
/// extrapolated past the frame's own rect (read from its baked `ATTRIBUTE_UV_0`, not assumed to be 0..1: a
/// shared atlas, `upload_frames`, bakes a sub-rect instead) so the frame keeps its place, the outline
/// width in texels for a texture `atlas_texels` wide (the frame's own pixel width when it has a dedicated
/// texture, the whole shared atlas's otherwise - only `(u1 - u0) * atlas_texels`, this frame's own share of it,
/// sets the texel density right), and that same frame rect (`[u_min, v_min, u_max, v_max]`) for the shader to
/// clamp against. None if the mesh is not such a quad.
pub fn sprite_outline_mesh(quad: &Mesh, atlas_texels: f32) -> Option<(Mesh, f32, Vec4)> {
    let Some(VertexAttributeValues::Float32x3(p)) = quad.attribute(Mesh::ATTRIBUTE_POSITION) else {
        return None;
    };
    let Some(VertexAttributeValues::Float32x2(uv0)) = quad.attribute(Mesh::ATTRIBUTE_UV_0) else {
        return None;
    };
    let (l, r) = p
        .iter()
        .fold((f32::MAX, f32::MIN), |(a, b), v| (a.min(v[0]), b.max(v[0])));
    let (b, t) = p
        .iter()
        .fold((f32::MAX, f32::MIN), |(a, c), v| (a.min(v[1]), c.max(v[1])));
    let (w, h) = (r - l, t - b);
    if w <= 0.0 || h <= 0.0 {
        return None;
    }
    let (u0, v0) = uv0.iter().fold((f32::MAX, f32::MAX), |(au, av), uv| {
        (au.min(uv[0]), av.min(uv[1]))
    });
    let (u1, v1) = uv0.iter().fold((f32::MIN, f32::MIN), |(au, av), uv| {
        (au.max(uv[0]), av.max(uv[1]))
    });
    let frame_texels = atlas_texels * (u1 - u0);
    let m = SPRITE_MARGIN_PX * crate::units::PIXEL;
    let (l2, r2, t2, b2) = (l - m, r + m, t + m, b - m);
    let uv = |x: f32, y: f32| [u0 + (x - l) / w * (u1 - u0), v0 + (t - y) / h * (v1 - v0)];
    let mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(
        Mesh::ATTRIBUTE_POSITION,
        vec![[l2, t2, 0.0], [r2, t2, 0.0], [r2, b2, 0.0], [l2, b2, 0.0]],
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 0.0, 1.0]; 4])
    .with_inserted_attribute(
        Mesh::ATTRIBUTE_UV_0,
        vec![uv(l2, t2), uv(r2, t2), uv(r2, b2), uv(l2, b2)],
    )
    .with_inserted_indices(Indices::U32(vec![0, 2, 1, 0, 3, 2]));
    Some((
        mesh,
        SPRITE_WIDTH_PX * crate::units::PIXEL * frame_texels / w,
        Vec4::new(u0, v0, u1, v1),
    ))
}

/// The mesh pushed out by `width` (its own units) along normals averaged over vertices sharing a
/// position (so hard edges do not open), same triangles: drawn with front faces culled, its inside
/// shows as a rim around the model. None without positions and normals.
pub fn hull(mesh: &Mesh, width: f32) -> Option<Mesh> {
    let Some(VertexAttributeValues::Float32x3(p)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION) else {
        return None;
    };
    let Some(VertexAttributeValues::Float32x3(n)) = mesh.attribute(Mesh::ATTRIBUTE_NORMAL) else {
        return None;
    };
    let key = |v: &[f32; 3]| v.map(|c| (c * 4096.0).round() as i32);
    let mut sums: HashMap<[i32; 3], Vec3> = HashMap::new();
    for (v, normal) in p.iter().zip(n) {
        *sums.entry(key(v)).or_default() += Vec3::from(*normal);
    }
    let pushed: Vec<[f32; 3]> = p
        .iter()
        .map(|v| (Vec3::from(*v) + sums[&key(v)].normalize_or_zero() * width).to_array())
        .collect();
    let normals: Vec<[f32; 3]> = p
        .iter()
        .map(|v| sums[&key(v)].normalize_or_zero().to_array())
        .collect();
    let mut out = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pushed)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
    if let Some(indices) = mesh.indices() {
        out.insert_indices(indices.clone());
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mesh_changed_in_place_loses_its_outlines() {
        let (changed, other) = (
            Handle::<Mesh>::default().id(),
            AssetId::<Mesh>::Uuid {
                uuid: bevy::asset::uuid::Uuid::from_u128(1),
            },
        );
        let mut cache = OutlineCache::default();
        cache.hulls.insert((changed, 300), None);
        cache.hulls.insert((changed, 150), None);
        cache.hulls.insert((other, 300), None);
        cache.forget(changed);
        assert_eq!(cache.hulls.keys().collect::<Vec<_>>(), vec![&(other, 300)]);
    }
    use crate::units::{PLAYER, sprite_quad};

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
    fn the_sprite_outline_quad_keeps_the_frame_in_place() {
        let quad = sprite_quad(Vec2::new(20.0, 40.0), Vec2::new(10.0, 36.0));
        let (outline, width, frame_rect) = sprite_outline_mesh(&quad, 80.0).unwrap();
        let Some(VertexAttributeValues::Float32x2(uv)) = outline.attribute(Mesh::ATTRIBUTE_UV_0)
        else {
            panic!()
        };
        let m = SPRITE_MARGIN_PX / 20.0;
        assert!(
            (uv[0][0] + m).abs() < 1e-5 && (uv[1][0] - 1.0 - m).abs() < 1e-5,
            "{uv:?}"
        );
        assert!(
            (width - SPRITE_WIDTH_PX * 4.0).abs() < 1e-4,
            "80 texels over 20 px: 4 per px, {width}"
        );
        assert_eq!(
            frame_rect,
            Vec4::new(0.0, 0.0, 1.0, 1.0),
            "a dedicated (non-atlas) texture: the frame is the whole image"
        );
    }

    #[test]
    fn a_shared_atlas_frame_keeps_its_own_sub_rect_for_the_margin_and_the_shader() {
        // A frame packed at [0.25, 0.5]x[0.6, 0.8] of a shared atlas (`upload_frames`), not the whole image.
        let quad = crate::units::sprite_quad_uv(
            Vec2::new(20.0, 40.0),
            Vec2::new(10.0, 36.0),
            [0.25, 0.6, 0.5, 0.8],
        );
        let (outline, width, frame_rect) = sprite_outline_mesh(&quad, 80.0).unwrap();
        assert_eq!(
            frame_rect,
            Vec4::new(0.25, 0.6, 0.5, 0.8),
            "read from the quad's own baked uv, not assumed to be 0..1"
        );
        assert!(
            (width - SPRITE_WIDTH_PX * 1.0).abs() < 1e-4,
            "texel density from this frame's own 20-texel share of the 80-texel atlas (a quarter of it) over 20 px: 1 per px, not 4 per px from the whole atlas, {width}"
        );
        let Some(VertexAttributeValues::Float32x2(uv)) = outline.attribute(Mesh::ATTRIBUTE_UV_0)
        else {
            panic!()
        };
        let m = SPRITE_MARGIN_PX / 20.0 * (0.5 - 0.25);
        assert!(
            (uv[0][0] - (0.25 - m)).abs() < 1e-5 && (uv[1][0] - (0.5 + m)).abs() < 1e-5,
            "margin extrapolated within the frame's own rect, not the atlas's: {uv:?}"
        );
    }

    #[test]
    fn the_hull_grows_along_shared_normals() {
        let cube = Mesh::from(Cuboid::new(1.0, 1.0, 1.0));
        let h = hull(&cube, 0.1).unwrap();
        let Some(VertexAttributeValues::Float32x3(p)) = h.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            panic!()
        };
        let corner = 0.5 + 0.1 / 3f32.sqrt();
        assert!(
            p.iter()
                .all(|v| v.iter().all(|c| (c.abs() - corner).abs() < 1e-4)),
            "corners pushed out diagonally, faces stay closed: {p:?}"
        );
        assert_eq!(
            h.indices().map(|i| i.len()),
            cube.indices().map(|i| i.len())
        );
    }
}
