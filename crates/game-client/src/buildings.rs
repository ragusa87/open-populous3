//! Buildings on the map: the original 3D objects in their tribe's colours (textured from the
//! level's theme atlas) when the original files are allowed and the building is identified;
//! otherwise the generated building kit (unknown IDs keep a labelled box). Turned by their
//! facing, centred on the ground and leaning with it (`Tilted`).
//! By construction stage (`Building::stage`): a blueprint is a white mark on the ground; under
//! construction or being dismantled, a wooden structure of its shape with the parts already built
//! (`construction`); built, the whole model. An attacked building's walls shake, a hut with people
//! inside smokes from the top of its roof (`chimney`, from the tops kept in `Chimneys`), a built one's torches burn (`flame`). Resting the cursor on a building (or one of the player's
//! plans) for `HOVER_SECS` shows its tooltip: for the player's, braves at work and wood. A built
//! pyramid of knowledge's door and top are posed by `vault`.

use crate::blueprint::{mark_material, mark_mesh, set_mark};
use crate::building_sink;
use crate::camera::{CameraRig, CurveParamsRes, GameCamera};
use crate::construction::{
    BEAM, INNER_GAP, beams, box_frame, built_part, chimney, construction_stage, layered_box, pushed,
};
use crate::explosion::BuildingExploded;
use crate::flame::{self, Flame, FlameFrames};
use crate::game_frame::GameYaw;
use crate::generated_buildings;
use crate::grounded::{Grounded, Tilted, ground_point};
use crate::original_models::{
    MeshData, OriginalObjects, atlas_image, object_mesh, solid_part, staged_object_mesh, to_mesh,
};
use crate::sim_time::{SimNow, seed};
use crate::sites::tribe_color;
use crate::world::{CurrentMap, LevelList};
use bevy::asset::RenderAssetUsages;
use bevy::ecs::system::SystemParam;
use bevy::light::NotShadowCaster;
use bevy::mesh::PrimitiveTopology;
use bevy::prelude::*;
use bevy::render::render_resource::Face;
use game_core::building::{Building, BuildingId, BuildingKind, Stage};
use game_core::foundation::Collapse;
use game_core::time::{Countdown, Tick, Ticks};
use game_core::tribes::{Owner, TribeId};

use pop3_format::{Atlas, Theme, WORLD_UNITS_PER_CELL};
use std::collections::HashMap;

/// Half size (cells) of the square the ground slope under a building is measured over.
pub const FOOTPRINT_HALF: f32 = 1.0;
/// Stand-in box (cells) when there is no model.
const BOX: Vec3 = Vec3::new(1.6, 0.8, 1.6);
/// Theme whose atlas textures buildings on maps without one.
pub(crate) const DEFAULT_THEME: u8 = 0;
/// Colour of the wooden structure.
const WOOD: Color = Color::srgb(0.55, 0.37, 0.2);
/// Attacked: the building tilts about its base by up to this much (radians) at each blow, one
/// blow every `BLOW` seconds, the jolt dying out before the next.
const SHAKE: f32 = 0.012;
const BLOW: f32 = 0.7;
/// Ten blows: the shake's loop in whole ticks (`SimNow::secs_in`).
const BLOWS_LOOP: Ticks = Ticks::secs(7);
/// Colour of the generated pyramid's door slab and petals.
const SLAB_STONE: Color = Color::srgb(0.42, 0.4, 0.36);
/// Height of the white mark of a blueprint above the ground (render units).
const MARK_LIFT: f32 = 0.02;
/// Size (cells) of the flame over a generated building's brazier.
const BRAZIER_FLAME: f32 = 0.7;

pub use game_core::building::building_object;

/// Turn for a facing in eighths of a turn, in the game's frame.
pub fn facing_yaw(facing: u8) -> GameYaw {
    GameYaw(facing as f32 * std::f32::consts::FRAC_PI_4)
}

/// The building a view draws, by id.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct BuildingView(pub BuildingId);

/// Each drawn building's model height (cells), by building id: where a lookout stands.
#[derive(Resource, Default)]
pub struct ModelHeights(pub HashMap<BuildingId, f32>);

/// Where someone inside a building of `kind` stands to be seen: on a tower's lookout platform, as an
/// offset in its own frame (cells, x and z) and a fraction of its model's height. None: out of sight.
pub fn lookout(kind: BuildingKind) -> Option<(Vec2, f32)> {
    match kind {
        // The middle of the platform (the kit's at 1.365 of 2.45 cells), drawn pulled towards the camera
        // (`units::PERCH_PULL`): his head and shoulders over the drum's rim.
        BuildingKind::DrumTower => Some((Vec2::ZERO, 0.56)),
        _ => None,
    }
}

/// Where a unit inside the building `b` (model `height` cells tall) is drawn: map position (cells)
/// and height above the ground (cells); None if it is out of sight.
pub fn perch(b: &Building, height: f32) -> Option<(Vec2, f32)> {
    let (offset, fraction) = lookout(b.kind)?;
    let cell = WORLD_UNITS_PER_CELL as f32;
    let (cx, cz) = b.centre();
    let at =
        Vec2::new(cx as f32, cz as f32) / cell + crate::blueprint::turn_local(offset, b.facing);
    Some((at, height * fraction))
}

/// The white mark of the building at this index of `GameMap::buildings`, a blueprint: redrawn
/// over the ground every frame (it follows the planet's curve as the camera moves).
#[derive(Component)]
struct SiteMark(BuildingId);

/// The part of a view that shakes (the building with this id is being attacked).
#[derive(Component)]
struct Shaking(BuildingId);

/// The part of a view that sinks and rocks (the building with this id is flooded, `Collapse::Sinking`).
#[derive(Component)]
struct Sinking(BuildingId);

/// The name over a stand-in box, following its building on screen.
#[derive(Component)]
struct BuildingLabel(Entity);

pub struct BuildingsPlugin;

/// Rebuilding the building views: systems that pose their parts run after it.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct RespawnBuildings;

impl Plugin for BuildingsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ModelHeights>()
            .init_resource::<crate::doorway::Doorways>()
            .add_systems(
                Update,
                (respawn_buildings.in_set(RespawnBuildings), place_labels).chain(),
            )
            .add_systems(Update, (shake_walls, sink_and_rock))
            .add_systems(PostUpdate, draw_site_marks);
    }
}

/// The theme atlas as a material, None without original files.
pub(crate) fn original_material(
    levels: &LevelList,
    theme: u8,
    images: &mut Assets<Image>,
    mats: &mut Assets<StandardMaterial>,
) -> Option<Handle<StandardMaterial>> {
    if !levels.original_art {
        return None;
    }
    let load = || -> Result<_, pop3_format::LevelError> {
        Ok((
            Atlas::load(&levels.data_dir, theme)?,
            Theme::load(&levels.data_dir, theme)?,
        ))
    };
    let (atlas, palette) = load()
        .map_err(|e| warn!("building atlas for theme {theme}: {e}"))
        .ok()?;
    Some(mats.add(StandardMaterial {
        base_color_texture: Some(images.add(atlas_image(&atlas, &palette.palette))),
        alpha_mode: AlphaMode::Mask(0.5),
        perceptual_roughness: 0.95,
        cull_mode: Some(Face::Back),
        ..default()
    }))
}

/// The generated kit's shared surface atlas, made once the first generated building is shown.
fn generated_skin(
    images: &mut Assets<Image>,
    mats: &mut Assets<StandardMaterial>,
) -> Handle<StandardMaterial> {
    mats.add(StandardMaterial {
        base_color_texture: Some(images.add(crate::generated_buildings::surface_image())),
        perceptual_roughness: 0.9,
        ..default()
    })
}

/// A building's meshes at its stage: the built part of its model (None when nothing is built yet),
/// that part's inner side while open, the wooden structure while building, its chimney top.
struct Staged {
    shown: Option<Handle<Mesh>>,
    inner: Option<Handle<Mesh>>,
    frame: Option<Handle<Mesh>>,
    top: Vec3,
}

/// `full` as shown with `pieces` (`used`, `of`) built, or whole when None (built), no frame.
fn staged(full: &MeshData, pieces: Option<(u8, u8)>, meshes: &mut Assets<Mesh>) -> Staged {
    let top = chimney(full);
    let Some((used, of)) = pieces else {
        return Staged {
            shown: Some(meshes.add(to_mesh(full.clone()))),
            inner: None,
            frame: None,
            top,
        };
    };
    let part = built_part(full, used, of);
    if part.indices.is_empty() {
        return Staged {
            shown: None,
            inner: None,
            frame: None,
            top,
        };
    }
    let inner = meshes.add(to_mesh(pushed(&part, INNER_GAP)));
    Staged {
        shown: Some(meshes.add(to_mesh(part))),
        inner: Some(inner),
        frame: None,
        top,
    }
}

/// An original building's meshes (`Staged`): built, its whole model; under construction or damaged, the faces its
/// stage shows (`staged_object_mesh`, the frame among them in plain wood) and their inner side, no beams.
fn original_staged(
    solid: &pop3_format::Object,
    tribe: TribeId,
    pieces: Option<(u8, u8)>,
    meshes: &mut Assets<Mesh>,
) -> Staged {
    let full = object_mesh(solid, tribe);
    let Some((used, of)) = pieces else {
        return staged(&full, None, meshes);
    };
    let part = staged_object_mesh(solid, tribe, construction_stage(used, of));
    let top = chimney(&full);
    if part.indices.is_empty() {
        return Staged {
            shown: None,
            inner: None,
            frame: None,
            top,
        };
    }
    let inner = meshes.add(to_mesh(pushed(&part, INNER_GAP)));
    Staged {
        shown: Some(meshes.add(to_mesh(part))),
        inner: Some(inner),
        frame: None,
        top,
    }
}

/// Kit meshes shared by every building of one kind and owner, made the first time one shows:
/// the built model with its chimney top, and the construction frame.
#[derive(Default)]
struct KitMeshes {
    built: HashMap<(BuildingKind, Owner), (Handle<Mesh>, Vec3)>,
    frames: HashMap<(BuildingKind, Owner), Handle<Mesh>>,
}

/// The kit's meshes of a building (see `staged`), None if the kit has no valid model for it.
fn kit_staged(
    cache: &mut KitMeshes,
    kind: BuildingKind,
    owner: Owner,
    pieces: Option<(u8, u8)>,
    meshes: &mut Assets<Mesh>,
) -> Option<Staged> {
    let key = (kind, owner);
    if pieces.is_none() {
        if let std::collections::hash_map::Entry::Vacant(e) = cache.built.entry(key) {
            let full = generated_buildings::body(kind, owner)?;
            let top = generated_buildings::chimney(kind).unwrap_or_else(|| chimney(&full));
            e.insert((meshes.add(to_mesh(full)), top));
        }
        let (mesh, top) = cache.built[&key].clone();
        return Some(Staged {
            shown: Some(mesh),
            inner: None,
            frame: None,
            top,
        });
    }
    let mut staged = staged(&generated_buildings::body(kind, owner)?, pieces, meshes);
    if let Some(top) = generated_buildings::chimney(kind) {
        staged.top = top;
    }
    if let std::collections::hash_map::Entry::Vacant(e) = cache.frames.entry(key) {
        let frame = meshes.add(to_mesh(generated_buildings::scaffold(kind, owner)?));
        e.insert(frame);
    }
    staged.frame = cache.frames.get(&key).cloned();
    Some(staged)
}

/// What every building's parts are drawn with, made once per theme (as `FlameFrames`): with the original's art, a new
/// one reads and decodes the theme's atlas.
struct Skins {
    made_for: (u8, bool),
    /// The original models' textures: whole, and open while under construction (outer and inner side).
    original: Option<Handle<StandardMaterial>>,
    original_open: Option<(Handle<StandardMaterial>, Handle<StandardMaterial>)>,
    /// The generated kit's, whole and open.
    kit: (Handle<StandardMaterial>, Handle<StandardMaterial>),
    /// The stand-in box's in its owner's colour, whole and open, and the inner side of all that is not the original's.
    owned: HashMap<Owner, [Handle<StandardMaterial>; 3]>,
    wood: Handle<StandardMaterial>,
    mark: Handle<StandardMaterial>,
    slab: (Handle<Mesh>, Handle<StandardMaterial>),
    petal: Handle<Mesh>,
}

/// One side of an open building's faces: the outer one drawn as usual, or the inner one.
fn one_side(of: StandardMaterial, inner: bool) -> StandardMaterial {
    StandardMaterial {
        cull_mode: Some(if inner { Face::Front } else { Face::Back }),
        double_sided: inner,
        ..of
    }
}

impl Skins {
    fn new(
        levels: &LevelList,
        theme: u8,
        meshes: &mut Assets<Mesh>,
        images: &mut Assets<Image>,
        mats: &mut Assets<StandardMaterial>,
    ) -> Skins {
        let plain = |base_color, perceptual_roughness| StandardMaterial {
            base_color,
            perceptual_roughness,
            ..default()
        };
        let original = original_material(levels, theme, images, mats);
        let look = original.as_ref().and_then(|m| mats.get(m)).cloned();
        let kit = generated_skin(images, mats);
        let kit_open = mats.get(&kit).cloned().unwrap_or_default();
        Skins {
            made_for: (theme, levels.original_art),
            original,
            original_open: look.map(|m| {
                let outer = mats.add(one_side(m.clone(), false));
                (outer, mats.add(one_side(m, true)))
            }),
            kit: (kit, mats.add(one_side(kit_open, false))),
            owned: HashMap::new(),
            wood: mats.add(plain(WOOD, 0.9)),
            mark: mats.add(mark_material()),
            slab: (
                meshes.add(Cuboid::from_size(crate::vault::SLAB)),
                mats.add(plain(SLAB_STONE, 0.95)),
            ),
            petal: meshes.add(crate::vault::petal_mesh()),
        }
    }

    /// `owner`'s stand-in box, whole and open, and inner side.
    fn owned(
        &mut self,
        owner: Owner,
        mats: &mut Assets<StandardMaterial>,
    ) -> [Handle<StandardMaterial>; 3] {
        let made = self.owned.entry(owner).or_insert_with(|| {
            let whole = StandardMaterial {
                base_color: tribe_color(owner),
                perceptual_roughness: 0.9,
                ..default()
            };
            [
                mats.add(whole.clone()),
                mats.add(one_side(whole.clone(), false)),
                mats.add(one_side(whole, true)),
            ]
        });
        made.clone()
    }
}

/// Resources `respawn_buildings` needs besides its many queries and assets, bundled into one system
/// parameter (Bevy caps how many a system function takes).
#[derive(SystemParam)]
struct BuildingExtras<'w> {
    heights: ResMut<'w, ModelHeights>,
    doorways: ResMut<'w, crate::doorway::Doorways>,
    chimneys: ResMut<'w, crate::chimney::Chimneys>,
    flame_frames: ResMut<'w, FlameFrames>,
    clock: Res<'w, crate::units::SimClock>,
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn respawn_buildings(
    mut commands: Commands,
    map: Res<CurrentMap>,
    levels: Res<LevelList>,
    objects: Res<OriginalObjects>,
    existing: Query<
        (
            Entity,
            Option<&BuildingView>,
            Option<&SiteMark>,
            Option<&BuildingLabel>,
        ),
        Or<(With<BuildingView>, With<BuildingLabel>, With<SiteMark>)>,
    >,
    mut meshes: ResMut<Assets<Mesh>>,
    mut images: ResMut<Assets<Image>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    mut skins: Local<Option<Skins>>,
    mut kit: Local<KitMeshes>,
    mut drawn: Local<(Vec<Building>, u32)>,
    mut extras: BuildingExtras,
    now: Res<SimNow>,
    mut exploded: MessageWriter<BuildingExploded>,
) {
    // A new game: ids start again, nothing drawn carries over.
    let (drawn, game) = &mut *drawn;
    if *game != extras.clock.game {
        *game = extras.clock.game;
        drawn.clear();
        extras.heights.0.clear();
        extras.doorways.0.clear();
        extras.chimneys.0.clear();
        existing
            .iter()
            .for_each(|(e, ..)| commands.entity(e).despawn());
    }
    let (gone, fresh) = redraw(drawn, &map.0.buildings);
    if gone.is_empty() && fresh.is_empty() {
        return;
    }
    // A building just marked `Shattering` (this tick, not last): its view still exists below, so the
    // explosion can still copy its mesh before `respawn_buildings` despawns it.
    for b in map
        .0
        .buildings
        .iter()
        .filter(|b| b.collapse == Some(Collapse::Shattering))
    {
        if !drawn
            .iter()
            .any(|d| d.id == b.id && d.collapse == Some(Collapse::Shattering))
        {
            exploded.write(BuildingExploded {
                building: b.id,
                start: now.tick,
            });
        }
    }
    drawn.clone_from(&map.0.buildings);
    let views: Vec<Entity> = existing
        .iter()
        .filter(|(_, v, ..)| v.is_some_and(|v| gone.contains(&v.0)))
        .map(|(e, ..)| e)
        .collect();
    for (e, view, mark, label) in &existing {
        let of = view.map(|v| v.0).or(mark.map(|m| m.0));
        if of.is_some_and(|id| gone.contains(&id)) || label.is_some_and(|l| views.contains(&l.0)) {
            commands.entity(e).despawn();
        }
    }
    for id in &gone {
        extras.heights.0.remove(id);
        extras.doorways.0.remove(id);
        extras.chimneys.0.remove(id);
    }
    if fresh.is_empty() {
        return;
    }
    let theme = map.0.theme.unwrap_or(DEFAULT_THEME);
    if skins
        .as_ref()
        .is_none_or(|s| s.made_for != (theme, levels.original_art))
    {
        *skins = Some(Skins::new(
            &levels,
            theme,
            &mut meshes,
            &mut images,
            &mut mats,
        ));
    }
    let Some(skins) = skins.as_mut() else {
        return;
    };
    let bank = objects.0.as_ref().filter(|_| skins.original.is_some());
    let cell = WORLD_UNITS_PER_CELL as f32;
    let posable_vaults = bank.is_some() && crate::vault::Frames::from_bank(&objects).is_some();
    for b in fresh.iter().map(|&i| &map.0.buildings[i]) {
        let Building {
            kind,
            owner,
            facing,
            ..
        } = *b;
        let stage = b.stage();
        if stage == Stage::Blueprint {
            let empty = Mesh::new(
                PrimitiveTopology::TriangleList,
                RenderAssetUsages::default(),
            );
            commands.spawn((
                SiteMark(b.id),
                Mesh3d(meshes.add(empty)),
                MeshMaterial3d(skins.mark.clone()),
                NotShadowCaster,
                Transform::default(),
            ));
            continue;
        }
        let (x, z) = b.centre();
        let at = Vec2::new(x as f32 / cell, z as f32 / cell);
        let yaw = facing_yaw(facing);
        let tribe = owner.tribe().unwrap_or(TribeId::Blue);
        let original = bank.and_then(|bank| bank.get(building_object(kind, owner, b.style)?));
        let layers = b.cost.max(1);
        let pieces = match stage {
            Stage::UnderConstruction { used, of } | Stage::Dismantling { used, of } => {
                Some((used, of))
            }
            _ => None,
        };
        let generated = original
            .is_none()
            .then(|| kit_staged(&mut kit, kind, owner, pieces, &mut meshes))
            .flatten();
        let stand_in = original.is_none() && generated.is_none();
        if generated.is_some()
            && let Some(door) = generated_buildings::doorway(kind)
        {
            extras.doorways.0.insert(b.id, door);
        }
        let built_vault = (stage == Stage::Built).then_some(b.vault).flatten();
        let vault_model = built_vault
            .filter(|_| original.is_some() && posable_vaults)
            .is_some();
        let vault_slab = built_vault
            .filter(|_| generated.is_some())
            .map(|v| v.door_and_top());
        // Open while under construction: its faces' outer side as usual, their inner side in the
        // tribe colour, so the inside of the building is not seen through the structure; an original
        // model's inner side in its own textures instead, its frame being see-through beams.
        let open = stage != Stage::Built;
        let [box_whole, box_open, owner_inner] = skins.owned(owner, &mut mats);
        let pick = |whole: &Handle<StandardMaterial>, opened: &Handle<StandardMaterial>| {
            if open { opened } else { whole }.clone()
        };
        let (look, skin, inner_skin, frame_skin, flames) = match (original, generated) {
            (Some(obj), _) => {
                let look = original_staged(&solid_part(obj), tribe, pieces, &mut meshes);
                let whole = skins.original.clone().unwrap_or_default();
                let (outer, inner) = skins
                    .original_open
                    .clone()
                    .unwrap_or_else(|| (whole.clone(), owner_inner));
                let skin = pick(&whole, &outer);
                (
                    look,
                    skin,
                    inner,
                    skins.wood.clone(),
                    flame::flame_mesh(obj),
                )
            }
            (_, Some(look)) => {
                let bases = generated_buildings::flame_bases(kind);
                let flames = flame::crossed_boards_at(&bases, BRAZIER_FLAME);
                let (whole, opened) = &skins.kit;
                (
                    look,
                    pick(whole, opened),
                    owner_inner,
                    whole.clone(),
                    flames,
                )
            }
            _ => {
                let mut look = staged(&layered_box(BOX, layers), pieces, &mut meshes);
                look.frame =
                    pieces.map(|_| meshes.add(to_mesh(beams(&box_frame(BOX, layers), BEAM))));
                let skin = pick(&box_whole, &box_open);
                (
                    look,
                    skin,
                    owner_inner,
                    skins.wood.clone(),
                    MeshData::default(),
                )
            }
        };
        let flames = (stage == Stage::Built && !flames.indices.is_empty()).then(|| {
            let offset = (b.x as usize + b.z as usize) * 3 % flame::FRAMES;
            let frame = extras
                .flame_frames
                .get(&levels, theme, &mut images, &mut mats)[offset]
                .clone();
            (
                Flame { offset },
                Mesh3d(meshes.add(to_mesh(flames))),
                MeshMaterial3d(frame),
                NotShadowCaster,
                crate::hover::NoOutline,
            )
        });
        let mut view = commands.spawn((
            BuildingView(b.id),
            crate::object_scale::Scaled(crate::object_scale::ObjectGroup::Buildings),
            Grounded { at, half: 0.0 },
            Tilted {
                half: FOOTPRINT_HALF,
                yaw,
            },
            Transform::from_rotation(yaw.into()),
            Visibility::Hidden,
        ));
        view.insert(crate::hover::Hoverable::default());
        let id = view.id();
        if let Some(frame) = look.frame {
            view.with_child((Mesh3d(frame), MeshMaterial3d(frame_skin)));
        }
        let inner = look.inner.map(|mesh| (mesh, inner_skin));
        let top = look.top;
        extras.heights.0.insert(b.id, top.y);
        if stage == Stage::Built && kind.capacity() > 0 {
            extras.chimneys.0.insert(b.id, top);
        }
        view.with_children(|v| {
            let mut body = v.spawn((Transform::default(), Visibility::Inherited));
            body.with_children(|parts| {
                let flame = flames.map(|f| parts.spawn(f).id());
                if let Some(shown) = look.shown {
                    let mut model = parts.spawn((Mesh3d(shown), MeshMaterial3d(skin)));
                    if vault_model {
                        model.insert(crate::vault::VaultModel {
                            building: b.id,
                            tribe,
                            flame,
                            shown: None,
                        });
                    }
                    if let Some((mesh, inner)) = inner {
                        parts.spawn((Mesh3d(mesh), MeshMaterial3d(inner)));
                    }
                }
                if let Some((door, top)) = vault_slab {
                    for side in 0..4 {
                        parts.spawn((
                            crate::vault::VaultPetal {
                                building: b.id,
                                side,
                            },
                            Mesh3d(skins.petal.clone()),
                            MeshMaterial3d(skins.slab.1.clone()),
                            crate::vault::petal_at(side, top),
                        ));
                    }
                    parts.spawn((
                        crate::vault::VaultSlab(b.id),
                        Mesh3d(skins.slab.0.clone()),
                        MeshMaterial3d(skins.slab.1.clone()),
                        Transform::from_translation(crate::vault::slab_at(door)),
                    ));
                }
            });
            if b.shaking > 0 {
                body.insert(Shaking(b.id));
            }
            if matches!(b.collapse, Some(Collapse::Sinking { .. })) {
                body.insert(Sinking(b.id));
            }
        });
        if stand_in {
            commands.spawn((
                BuildingLabel(id),
                Text::new(crate::texts::t_name(&kind.name())),
                TextFont {
                    font_size: FontSize::Px(12.0),
                    ..default()
                },
                TextColor(Color::WHITE),
                TextShadow::default(),
                Node {
                    position_type: PositionType::Absolute,
                    ..default()
                },
                Pickable::IGNORE,
                Visibility::Hidden,
            ));
        }
    }
}

/// Redraws each blueprint's white mark draped over the ground as drawn around the camera.
fn draw_site_marks(
    map: Res<CurrentMap>,
    params: Res<CurveParamsRes>,
    rig: Res<CameraRig>,
    marks: Query<(&SiteMark, &Mesh3d)>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    let terrain = &map.0.terrain;
    let cell = WORLD_UNITS_PER_CELL as f32;
    for (mark, mesh) in &marks {
        let Some(b) = map.0.building(mark.0) else {
            continue;
        };
        let (cx, cz) = b.centre();
        let vertex = |at: Vec2| {
            (
                (ground_point(terrain, rig.focus, &params.0, at) + Vec3::Y * MARK_LIFT).into(),
                [1.0, 1.0, 1.0, 0.55],
            )
        };
        if let Some(mut m) = meshes.get_mut(&mesh.0) {
            set_mark(
                &mut m,
                mark_mesh(
                    b.kind,
                    b.facing,
                    Vec2::new(cx as f32, cz as f32) / cell,
                    vertex,
                ),
            );
        }
    }
}

/// An attacked building rocks about its base (the walls move, the base stays): one blow every
/// `BLOW` seconds of game time, each building its own rhythm.
fn shake_walls(now: Res<SimNow>, mut bodies: Query<(&Shaking, &mut Transform)>) {
    for (shaking, mut tf) in &mut bodies {
        tf.rotation = shake_at(*now, shaking.0.raw());
    }
}

/// A flooded building goes down for as long as it has left (`building_sink`).
fn sink_and_rock(
    map: Res<CurrentMap>,
    clock: Res<crate::units::SimClock>,
    mut bodies: Query<(&Sinking, &mut Transform)>,
) {
    for (sinking, mut tf) in &mut bodies {
        let Some(b) = map.0.building(sinking.0) else {
            continue;
        };
        let Some(Collapse::Sinking { left }) = b.collapse else {
            continue;
        };
        let lean = building_sink::lean(b, &map.0.terrain);
        let quarter = b.facing / 2;
        let at = |turns| {
            let heading = quarter as u32 * game_core::angle::TURN / 4;
            building_sink::drawn(building_sink::sunk(lean, heading, turns), quarter)
        };
        let turns = left.done().get();
        let (from, to, k) = (at(turns.saturating_sub(1)), at(turns), clock.alpha());
        tf.translation = from.translation.lerp(to.translation, k);
        tf.rotation = from.rotation.slerp(to.rotation, k);
    }
}

/// The walls' tilt of building `id` at `now`.
fn shake_at(now: SimNow, id: u32) -> Quat {
    let (rx, rz) = blow_tilt(now.secs_in(Tick::ZERO, BLOWS_LOOP) / BLOW + seed(id));
    Quat::from_rotation_x(rx * SHAKE) * Quat::from_rotation_z(rz * SHAKE)
}

/// Tilt (-1..1 on two axes) at `t` blows: a quick wobble right after each blow, dying out before
/// the next, its direction changing from blow to blow.
pub fn blow_tilt(t: f32) -> (f32, f32) {
    let p = t.fract();
    let fade = (1.0 - p).powi(3);
    let wobble = (p * std::f32::consts::TAU * 4.0).sin() * fade;
    let dir = t.floor() * 2.4;
    (wobble * dir.cos(), wobble * dir.sin())
}

/// Each stand-in's name centred over its box on screen, hidden when the box is, and in the planet view (the 3D
/// world is not drawn there).
fn place_labels(
    rig: Res<crate::camera::CameraRig>,
    cams: Query<(&Camera, &GlobalTransform), With<GameCamera>>,
    views: Query<(&GlobalTransform, &InheritedVisibility), With<BuildingView>>,
    mut labels: Query<(&BuildingLabel, &mut Node, &ComputedNode, &mut Visibility)>,
) {
    let Some((cam, cam_t)) = cams.iter().next() else {
        return;
    };
    let globe = rig.in_globe();
    for (label, mut node, size, mut vis) in &mut labels {
        let spot = views
            .get(label.0)
            .ok()
            .filter(|(_, shown)| shown.get() && !globe)
            .and_then(|(gt, _)| {
                cam.world_to_viewport(cam_t, gt.translation() + Vec3::Y * (BOX.y + 0.3))
                    .ok()
            });
        match spot {
            Some(p) => {
                let half = size.size() * size.inverse_scale_factor() / 2.0;
                (node.left, node.top) = (px(p.x - half.x), px(p.y - half.y));
                vis.set_if_neq(Visibility::Inherited);
            }
            None => {
                vis.set_if_neq(Visibility::Hidden);
            }
        }
    }
}

/// Whether a view of `drawn` still shows `now`: a vault's phase does not count (`vault` poses it),
/// nor the people inside (`chimney` smokes), nor a blow shaking it (only whether), nor its wear, repair
/// delay and last one pulled out, nor a vehicle hut's crew's wait, nor a training unit's mana, nor a hut's breeding or growing progress (no view of its own yet), nor
/// its fire (`burning_buildings`'s own companion fire view follows that on its own).
pub fn same_look(drawn: &Building, now: &Building) -> bool {
    let collapse = |c: Collapse| match c {
        Collapse::Shattering => c,
        Collapse::Sinking { left } => Collapse::Sinking {
            left: Countdown::new(left.total()),
        },
    };
    let look = |b: &Building| Building {
        vault: None,
        inside: 0,
        production: None,
        shaking: (b.shaking > 0) as u16,
        wear: 0,
        repair_delay: None,
        pulled: None,
        crew_wait: 0,
        queue: Vec::new(),
        queue_ranks: Vec::new(),
        queue_spots: Vec::new(),
        spots_on: None,
        admitted: Vec::new(),
        admit_gate: 0,
        burning: None,
        ignited_by: None,
        collapse: b.collapse.map(collapse),
        breed: 0,
        grow: 0,
        no_wood_nearby: false,
        unattended: 0,
        ..b.clone()
    };
    look(drawn) == look(now)
}

/// What the building views need redone, from the buildings `drawn` to those of `now` (both sorted by id, as
/// `GameMap::buildings`): the ids whose view goes (gone, or changed look), and the indices into `now` of the
/// buildings to draw anew (new, or changed look). The others keep their views.
pub fn redraw(drawn: &[Building], now: &[Building]) -> (Vec<BuildingId>, Vec<usize>) {
    fn by_id(list: &[Building], id: BuildingId) -> Option<&Building> {
        list.binary_search_by_key(&id, |b| b.id)
            .ok()
            .map(|k| &list[k])
    }
    let gone = drawn
        .iter()
        .filter(|d| !by_id(now, d.id).is_some_and(|b| same_look(d, b)))
        .map(|d| d.id)
        .collect();
    let fresh = (0..now.len())
        .filter(|&i| !by_id(drawn, now[i].id).is_some_and(|d| same_look(d, &now[i])))
        .collect();
    (gone, fresh)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tribes_skins_are_made_once_and_open_ones_show_one_side_each() {
        let (mut meshes, mut images, mut mats) =
            <(Assets<Mesh>, Assets<Image>, Assets<_>)>::default();
        let levels = LevelList::default();
        let mut skins = Skins::new(&levels, 0, &mut meshes, &mut images, &mut mats);
        assert!(skins.original.is_none() && skins.original_open.is_none());
        let blue = skins.owned(TribeId::Blue.into(), &mut mats);
        let made = mats.len();
        assert_eq!(skins.owned(TribeId::Blue.into(), &mut mats), blue);
        assert_eq!(mats.len(), made);
        assert_ne!(skins.owned(TribeId::Red.into(), &mut mats), blue);
        let side =
            |h: &Handle<StandardMaterial>| mats.get(h).map(|m| (m.cull_mode, m.double_sided));
        assert_eq!(side(&blue[1]), Some((Some(Face::Back), false)));
        assert_eq!(side(&blue[2]), Some((Some(Face::Front), true)));
        assert_eq!(side(&skins.kit.1), Some((Some(Face::Back), false)));
    }

    #[test]
    fn a_fire_starting_burning_on_or_going_out_never_rebuilds_the_views() {
        let hut = Building::new(BuildingKind::Hut { size: 1 }, TribeId::Blue, 0, 0, 0);
        let mut burning = hut.clone();
        burning.ignite(TribeId::Blue);
        let mut later = burning.clone();
        later.burn();
        assert!(
            same_look(&burning, &later),
            "its own companion fire view follows this instead"
        );
        assert!(
            same_look(&hut, &burning),
            "starting to burn does not change the building's own look either"
        );
    }

    #[test]
    fn a_sinking_countdown_ticking_down_does_not_rebuild_the_views_either() {
        let hut = Building {
            collapse: Some(Collapse::Sinking {
                left: Countdown::new(game_core::foundation::SINK_TICKS),
            }),
            ..Building::new(BuildingKind::Hut { size: 1 }, TribeId::Blue, 0, 0, 0)
        };
        let mut later = hut.clone();
        let Some(Collapse::Sinking { left }) = &mut later.collapse else {
            unreachable!()
        };
        left.tick();
        assert!(same_look(&hut, &later));
        assert!(
            !same_look(
                &Building {
                    collapse: None,
                    ..hut.clone()
                },
                &hut
            ),
            "starting to sink does rebuild"
        );
    }

    #[test]
    fn breeding_and_growing_progress_does_not_rebuild_the_views() {
        let hut = Building::new(BuildingKind::Hut { size: 1 }, TribeId::Blue, 0, 0, 0);
        let later = Building {
            breed: 40,
            grow: 900,
            ..hut.clone()
        };
        assert!(same_look(&hut, &later));
    }

    #[test]
    fn only_the_buildings_gone_new_or_changed_are_redrawn() {
        let map = game_core::map::GameMap::sandbox_buildings();
        let drawn = map.buildings.clone();
        assert_eq!(
            redraw(&drawn, &map.buildings),
            (vec![], vec![]),
            "nothing changed"
        );
        let mut now = drawn.clone();
        let gone = now.remove(1).id;
        now[2].owner = game_core::tribes::Owner::Tribe(TribeId::Red);
        let changed = now[2].id;
        let (despawn, spawn) = redraw(&drawn, &now);
        assert_eq!(despawn, vec![gone, changed]);
        assert_eq!(spawn, vec![2]);
        assert_eq!(
            redraw(&[], &now).1.len(),
            now.len(),
            "a first draw: all of them"
        );
    }

    #[test]
    fn a_vaults_phase_does_not_rebuild_the_views() {
        let vault = Building::new(BuildingKind::Vault, Owner::Wild, 0, 0, 0);
        let mut praying = vault.clone();
        praying.vault.as_mut().unwrap().phase =
            game_core::vault::VaultPhase::Praying { progress: 40 };
        assert!(same_look(&vault, &praying));
        let hut = Building::new(BuildingKind::Hut { size: 1 }, TribeId::Blue, 0, 0, 0);
        assert!(
            same_look(
                &hut,
                &Building {
                    inside: 2,
                    ..hut.clone()
                }
            ),
            "people going in"
        );
        let training = Building {
            production: Some(game_core::production::Production {
                stored: 109,
                cost: 3500,
                short: false,
            }),
            ..hut.clone()
        };
        assert!(same_look(&hut, &training), "mana stored");
        let hit = Building {
            shaking: 40,
            wear: 3,
            ..hut.clone()
        };
        assert!(
            same_look(
                &hit,
                &Building {
                    shaking: 39,
                    wear: 2,
                    ..hut.clone()
                }
            ),
            "a shake running on"
        );
        assert!(!same_look(&hut, &hit), "starting to shake");
        let hut = Building::new(BuildingKind::Hut { size: 1 }, TribeId::Blue, 0, 0, 0);
        assert!(!same_look(&vault, &hut));
        assert_eq!(
            redraw(std::slice::from_ref(&vault), &[]).0,
            vec![vault.id],
            "gone"
        );
    }

    #[test]
    fn a_tower_lookout_is_on_its_platform() {
        let tower = |facing| {
            Building::new(
                BuildingKind::DrumTower,
                TribeId::Blue,
                20 * 512,
                20 * 512,
                facing,
            )
        };
        let (at, lift) = perch(&tower(0), 2.45).unwrap();
        assert!((at - Vec2::new(20.5, 20.5)).length() < 1e-5 && (lift - 1.372).abs() < 1e-3);
        assert!(
            perch(
                &Building::new(BuildingKind::Hut { size: 1 }, TribeId::Blue, 0, 0, 0),
                2.0
            )
            .is_none(),
            "huts hide their people"
        );
    }

    #[test]
    fn identified_buildings_have_their_tribes_object() {
        assert_eq!(
            building_object(BuildingKind::DrumTower, Owner::Tribe(TribeId::Yellow), 0),
            Some(119)
        );
        assert_eq!(
            building_object(BuildingKind::Hut { size: 3 }, Owner::Tribe(TribeId::Red), 0),
            Some(pop3_format::catalog::villager_hut(0, 1, 3))
        );
        assert_eq!(
            building_object(BuildingKind::Hut { size: 3 }, Owner::Tribe(TribeId::Red), 2),
            Some(pop3_format::catalog::villager_hut(2, 1, 3)),
            "in its style"
        );
        assert_eq!(
            building_object(BuildingKind::Vault, Owner::Wild, 0),
            Some(pop3_format::catalog::KNOWLEDGE_PYRAMID),
            "neutral"
        );
        assert_eq!(
            building_object(BuildingKind::BoatHut, Owner::Wild, 0),
            Some(121),
            "neutral: the blue one"
        );
        assert_eq!(
            building_object(BuildingKind::GuardPost, Owner::Tribe(TribeId::Blue), 0),
            None,
            "not identified: stand-in box"
        );
    }

    #[test]
    fn kit_meshes_are_shared_per_kind_and_owner_and_made_when_shown() {
        let (mut cache, mut meshes) = (KitMeshes::default(), Assets::<Mesh>::default());
        let temple = BuildingKind::Temple;
        let built = kit_staged(
            &mut cache,
            temple,
            Owner::Tribe(TribeId::Red),
            None,
            &mut meshes,
        )
        .unwrap();
        assert!(
            built.frame.is_none() && built.inner.is_none() && cache.frames.is_empty(),
            "no frame painted for a built one"
        );
        assert_eq!(
            kit_staged(
                &mut cache,
                temple,
                Owner::Tribe(TribeId::Red),
                None,
                &mut meshes
            )
            .unwrap()
            .shown,
            built.shown
        );
        assert_ne!(
            kit_staged(
                &mut cache,
                temple,
                Owner::Tribe(TribeId::Yellow),
                None,
                &mut meshes
            )
            .unwrap()
            .shown,
            built.shown,
            "owners differ"
        );
        let a = kit_staged(
            &mut cache,
            temple,
            Owner::Tribe(TribeId::Red),
            Some((1, 3)),
            &mut meshes,
        )
        .unwrap();
        let b = kit_staged(
            &mut cache,
            temple,
            Owner::Tribe(TribeId::Red),
            Some((2, 3)),
            &mut meshes,
        )
        .unwrap();
        assert!(
            a.frame.is_some() && a.frame == b.frame,
            "one frame per kind and owner"
        );
        assert!(
            a.inner.is_some() && a.shown != b.shown,
            "built parts follow the pieces"
        );
        assert!(
            kit_staged(
                &mut cache,
                temple,
                Owner::Tribe(TribeId::Red),
                Some((0, 3)),
                &mut meshes
            )
            .unwrap()
            .shown
            .is_none()
        );
        assert_eq!(meshes.len(), 7);
        assert!(
            kit_staged(
                &mut cache,
                BuildingKind::Other(12),
                Owner::Tribe(TribeId::Red),
                None,
                &mut meshes
            )
            .is_none()
        );
    }

    #[test]
    fn a_blow_wobbles_then_dies_out() {
        for k in 0..200 {
            let (x, z) = blow_tilt(k as f32 * 0.037);
            assert!(x.abs() <= 1.0 && z.abs() <= 1.0);
        }
        let size = |t: f32| {
            let (x, z) = blow_tilt(t);
            (x * x + z * z).sqrt()
        };
        assert!(size(3.06) > 0.5, "right after a blow");
        assert!(size(3.95) < 0.01, "still before the next");
        assert_ne!(
            blow_tilt(3.06),
            blow_tilt(4.06),
            "another direction each blow"
        );
    }

    #[test]
    fn the_shake_follows_game_time_each_building_its_own() {
        let at = |tick: u32, frac: f32| SimNow {
            tick: Tick::from_wire(tick),
            frac,
        };
        assert_eq!(
            shake_at(at(40, 0.25), 3),
            shake_at(at(40, 0.25), 3),
            "the same moment, the same tilt (paused)"
        );
        assert_eq!(
            shake_at(at(40, 0.25), 3),
            shake_at(at(40 + BLOWS_LOOP.get() * 1000, 0.25), 3),
            "a whole loop later"
        );
        assert_ne!(
            shake_at(at(40, 0.25), 3),
            shake_at(at(41, 0.25), 3),
            "moves"
        );
        assert_ne!(
            shake_at(at(40, 0.25), 3),
            shake_at(at(40, 0.25), 4),
            "its own rhythm"
        );
    }

    #[test]
    fn facing_in_quarter_turns() {
        assert_eq!(facing_yaw(0), GameYaw(0.0));
        assert!((facing_yaw(2).0 - std::f32::consts::FRAC_PI_2).abs() < 1e-6);
    }
}
