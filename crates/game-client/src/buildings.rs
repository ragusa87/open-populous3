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
use bevy::render::render_resource::{Extent3d, Face, TextureDimension, TextureFormat};
use game_core::building::{Building, BuildingId, BuildingKind, Stage};
use game_core::foundation::Collapse;
use game_core::time::{Countdown, Tick, Ticks};
use game_core::tribes::{Owner, TribeId};
use pop3_format::catalog::{self, Building as Object, villager_hut};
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
/// A sinking building's total list by the time it is gone, radians: `[ours]`, a steady keel towards its
/// flooded side rather than the trace's own back-and-forth oscillation (reads better: see buildings.md
/// "Foundation").
const TILT_MAX: f32 = 0.45;
/// A sinking building's total drop by the time it is gone, cells: enough to clearly go under: `[ours]`, the
/// trace's own units ("20 a turn" at full ramp) don't translate cleanly to ours here.
const SINK_DEPTH: f32 = 2.4;
/// A sinking building shrinks to this fraction of its size by the time it is gone, on top of sinking:
/// `[ours]`, reads as it settling into the water rather than just dropping through the ground.
const SINK_SHRINK: f32 = 0.5;
/// A ripple around a sinking building pulses outward on this period, seconds: `[ours]`.
const RIPPLE_PERIOD: f32 = 1.8;
/// A ripple's size, cells, at the peak of its pulse.
const RIPPLE_SIZE: f32 = 3.5;
/// Colour of the generated pyramid's door slab.
const SLAB_STONE: Color = Color::srgb(0.42, 0.4, 0.36);
/// Height of the white mark of a blueprint above the ground (render units).
const MARK_LIFT: f32 = 0.02;
/// Size (cells) of the flame over a generated building's brazier.
const BRAZIER_FLAME: f32 = 0.7;

/// The original object drawing a building of `owner`, a villager hut in its `style` (`Building::style`), None if not
/// identified (neutral buildings take the blue version).
pub fn building_object(kind: BuildingKind, owner: Owner, style: u8) -> Option<usize> {
    let tribe = owner.tribe().unwrap_or(TribeId::Blue).as_u8();
    Some(match kind {
        BuildingKind::Hut { size } => villager_hut(style, tribe, size),
        BuildingKind::DrumTower => Object::DrumTower.object(tribe),
        BuildingKind::Temple => Object::PrayerHut.object(tribe),
        BuildingKind::SpyTraining => Object::SpyHut.object(tribe),
        BuildingKind::WarriorTraining => Object::WarriorTraining.object(tribe),
        BuildingKind::FirewarriorTraining => Object::FirewarriorTraining.object(tribe),
        BuildingKind::BoatHut => Object::BoatHut.object(tribe),
        BuildingKind::AirshipHut => Object::AirshipHut.object(tribe),
        BuildingKind::Vault => catalog::KNOWLEDGE_PYRAMID,
        BuildingKind::Prison => catalog::PRISON,
        BuildingKind::Reconversion
        | BuildingKind::WallPiece
        | BuildingKind::Gate
        | BuildingKind::GuardPost
        | BuildingKind::Other(_) => return None,
    })
}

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

/// A ripple pulsing around a sinking building, at the waterline (`Collapse::Sinking`).
#[derive(Component)]
struct Ripple(BuildingId);

/// The ripple's shared mesh and material, made once.
#[derive(Resource)]
struct RippleAssets {
    quad: Handle<Mesh>,
    material: Handle<StandardMaterial>,
}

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
            .add_systems(Startup, load_ripple_assets)
            .add_systems(
                Update,
                (respawn_buildings.in_set(RespawnBuildings), place_labels).chain(),
            )
            .add_systems(Update, (shake_walls, sink_and_rock, pulse_ripples))
            .add_systems(PostUpdate, draw_site_marks);
    }
}

/// A soft ring, bright at its radius, transparent at the centre and past the edge (RGBA, `size` x `size`).
fn ripple_texture(size: usize) -> Vec<u8> {
    let c = (size as f32 - 1.0) / 2.0;
    (0..size * size)
        .flat_map(|i| {
            let (x, y) = ((i % size) as f32 - c, (i / size) as f32 - c);
            let r = (x * x + y * y).sqrt() / c;
            let band = (1.0 - ((r - 0.75) / 0.25).abs()).clamp(0.0, 1.0);
            [220u8, 230, 240, (band * 200.0) as u8]
        })
        .collect()
}

fn load_ripple_assets(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut images: ResMut<Assets<Image>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
) {
    const TEXTURE: usize = 32;
    let texture = Image::new(
        Extent3d {
            width: TEXTURE as u32,
            height: TEXTURE as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        ripple_texture(TEXTURE),
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    );
    let material = mats.add(StandardMaterial {
        base_color_texture: Some(images.add(texture)),
        alpha_mode: AlphaMode::Blend,
        unlit: true,
        cull_mode: None,
        ..default()
    });
    commands.insert_resource(RippleAssets {
        quad: meshes.add(Rectangle::new(1.0, 1.0)),
        material,
    });
}

/// The theme atlas as a material, None without original files.
pub(crate) fn original_material(
    levels: &LevelList,
    theme: u8,
    images: &mut Assets<Image>,
    mats: &mut Assets<StandardMaterial>,
) -> Option<Handle<StandardMaterial>> {
    if !levels.original {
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
            let top = chimney(&full);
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
    if let std::collections::hash_map::Entry::Vacant(e) = cache.frames.entry(key) {
        let frame = meshes.add(to_mesh(generated_buildings::scaffold(kind, owner)?));
        e.insert(frame);
    }
    staged.frame = cache.frames.get(&key).cloned();
    Some(staged)
}

/// Resources `respawn_buildings` needs besides its many queries and assets, bundled into one system
/// parameter (Bevy caps how many a system function takes).
#[derive(SystemParam)]
struct BuildingExtras<'w> {
    heights: ResMut<'w, ModelHeights>,
    chimneys: ResMut<'w, crate::chimney::Chimneys>,
    flame_frames: ResMut<'w, FlameFrames>,
    ripple: Res<'w, RippleAssets>,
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
    mut kit_skin: Local<Option<Handle<StandardMaterial>>>,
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
        extras.chimneys.0.remove(id);
    }
    if fresh.is_empty() {
        return;
    }
    let theme = map.0.theme.unwrap_or(DEFAULT_THEME);
    let material = original_material(&levels, theme, &mut images, &mut mats);
    let bank = objects.0.as_ref().filter(|_| material.is_some());
    let wood = mats.add(StandardMaterial {
        base_color: WOOD,
        perceptual_roughness: 0.9,
        ..default()
    });
    let mark = mats.add(mark_material());
    let cell = WORLD_UNITS_PER_CELL as f32;
    let posable_vaults = bank.is_some() && crate::vault::Frames::from_bank(&objects).is_some();
    let slab = (
        meshes.add(Cuboid::from_size(crate::vault::SLAB)),
        mats.add(StandardMaterial {
            base_color: SLAB_STONE,
            perceptual_roughness: 0.95,
            ..default()
        }),
    );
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
                MeshMaterial3d(mark.clone()),
                NotShadowCaster,
                Transform::default(),
            ));
            continue;
        }
        let (x, z) = b.centre();
        let at = Vec2::new(x as f32 / cell, z as f32 / cell);
        let yaw = facing_yaw(facing);
        let tribe = owner.tribe().unwrap_or(TribeId::Blue);
        let original = bank.zip(material.as_ref()).and_then(|(bank, mat)| {
            Some((
                bank.get(building_object(kind, owner, b.style)?)?,
                mat.clone(),
            ))
        });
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
        let built_vault = (stage == Stage::Built).then_some(b.vault).flatten();
        let vault_model = built_vault
            .filter(|_| original.is_some() && posable_vaults)
            .is_some();
        let vault_slab = built_vault
            .filter(|_| generated.is_some())
            .map(|v| crate::vault::slab_at(v.door_and_top().0));
        let is_original = original.is_some();
        let (look, skin, frame_skin, flames) = match (original, generated) {
            (Some((obj, mat)), _) => {
                let solid = solid_part(obj);
                let look = original_staged(&solid, tribe, pieces, &mut meshes);
                (look, mat, wood.clone(), flame::flame_mesh(obj))
            }
            (_, Some(look)) => {
                let skin = kit_skin
                    .get_or_insert_with(|| generated_skin(&mut images, &mut mats))
                    .clone();
                (
                    look,
                    skin.clone(),
                    skin,
                    flame::crossed_boards_at(
                        &generated_buildings::flame_bases(kind),
                        BRAZIER_FLAME,
                    ),
                )
            }
            _ => {
                let mut look = staged(&layered_box(BOX, layers), pieces, &mut meshes);
                look.frame =
                    pieces.map(|_| meshes.add(to_mesh(beams(&box_frame(BOX, layers), BEAM))));
                (
                    look,
                    mats.add(StandardMaterial {
                        base_color: tribe_color(owner),
                        perceptual_roughness: 0.9,
                        ..default()
                    }),
                    wood.clone(),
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
        // Open while under construction: its faces' outer side as usual, their inner side in the
        // tribe colour, so the inside of the building is not seen through the structure; an original
        // model's inner side in its own textures instead, its frame being see-through beams.
        let open = !matches!(stage, Stage::Built);
        let skin = match mats.get(&skin).filter(|_| open).cloned() {
            Some(m) => mats.add(StandardMaterial {
                cull_mode: Some(Face::Back),
                double_sided: false,
                ..m
            }),
            None => skin,
        };
        let inner_skin = match mats.get(&skin).filter(|_| is_original).cloned() {
            Some(m) => mats.add(StandardMaterial {
                cull_mode: Some(Face::Front),
                double_sided: true,
                ..m
            }),
            None => mats.add(StandardMaterial {
                base_color: tribe_color(owner),
                perceptual_roughness: 0.9,
                cull_mode: Some(Face::Front),
                double_sided: true,
                ..default()
            }),
        };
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
                if let Some(at) = vault_slab {
                    parts.spawn((
                        crate::vault::VaultSlab(b.id),
                        Mesh3d(slab.0.clone()),
                        MeshMaterial3d(slab.1.clone()),
                        Transform::from_translation(at),
                    ));
                }
            });
            if b.shaking > 0 {
                body.insert(Shaking(b.id));
            }
            if matches!(b.collapse, Some(Collapse::Sinking { .. })) {
                body.insert(Sinking(b.id));
                v.spawn((
                    Ripple(b.id),
                    Mesh3d(extras.ripple.quad.clone()),
                    MeshMaterial3d(extras.ripple.material.clone()),
                    Transform::from_rotation(Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2)),
                    NotShadowCaster,
                ));
            }
        });
        if stand_in {
            commands.spawn((
                BuildingLabel(id),
                Text::new(kind.name()),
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

/// A flooded building sinks for as long as it has left (`Collapse::Sinking`, rev/spell-effects.md "Building
/// sinking (flooded destruction)"): dropping and shrinking, keeling steadily towards its flooded side (`[ours]`:
/// a steady list reads better than the trace's own back-and-forth oscillation, buildings.md "Foundation").
fn sink_and_rock(map: Res<CurrentMap>, mut bodies: Query<(&Sinking, &mut Transform)>) {
    for (sinking, mut tf) in &mut bodies {
        let Some(b) = map.0.building(sinking.0) else {
            continue;
        };
        let Some(Collapse::Sinking { left }) = b.collapse else {
            continue;
        };
        let p = (left.done().get() as f32 / game_core::foundation::SINK_TICKS.get() as f32)
            .clamp(0.0, 1.0);
        tf.translation.y = -SINK_DEPTH * p * p;
        tf.scale = Vec3::splat(1.0 - SINK_SHRINK * p);
        tf.rotation = sink_tilt(lean_direction(b, &map.0.terrain), p);
    }
}

/// The direction (its own local frame, x/z) its footprint leans towards: weighted towards whichever of its
/// height points sit lowest under its base, `[ours]`, standing in for the original's own compass-histogram
/// lean target (rev/spell-effects.md "Building sinking (flooded destruction)").
fn lean_direction(b: &Building, terrain: &game_core::terrain::Heightmap) -> Vec2 {
    let (cx, cz) = b.centre();
    let (cx, cz) = (
        cx as f32 / WORLD_UNITS_PER_CELL as f32,
        cz as f32 / WORLD_UNITS_PER_CELL as f32,
    );
    let mut dir = Vec2::ZERO;
    for (x, z) in b.ground_points() {
        let below = (b.level as f32 - terrain.get(x, z) as f32).max(0.0);
        dir += Vec2::new(x as f32 - cx, z as f32 - cz) * below;
    }
    to_local_dir(dir, b.facing / 2).normalize_or_zero()
}

/// A world-frame direction (x, z) turned into a building's own local frame, `BuildingKind::footprint`'s
/// convention (`game_core::terrain::to_local`, generalised to a plain direction).
fn to_local_dir(dir: Vec2, quarter_turns: u8) -> Vec2 {
    match quarter_turns % 4 {
        0 => dir,
        1 => Vec2::new(-dir.y, dir.x),
        2 => Vec2::new(-dir.x, -dir.y),
        _ => Vec2::new(dir.y, -dir.x),
    }
}

/// Its keel towards `lean` (its own local frame, x/z; the game's z mirrors into render z): grows steadily to
/// `TILT_MAX` by `p` (0..1) of the way through its sinking, no lean once its footprint sits flat.
fn sink_tilt(lean: Vec2, p: f32) -> Quat {
    if lean == Vec2::ZERO {
        return Quat::IDENTITY;
    }
    let axis = Vec3::new(lean.y, 0.0, -lean.x).normalize();
    Quat::from_axis_angle(axis, TILT_MAX * p)
}

/// A ripple around each sinking building, pulsing outward and fading: looping on `RIPPLE_PERIOD` seconds of
/// game time, each building its own phase.
fn pulse_ripples(
    now: Res<SimNow>,
    mut ripples: Query<(&Ripple, &mut Transform, &MeshMaterial3d<StandardMaterial>)>,
    mut mats: ResMut<Assets<StandardMaterial>>,
) {
    for (ripple, mut tf, material) in &mut ripples {
        let p = (now.secs_since(Tick::ZERO) / RIPPLE_PERIOD + seed(ripple.0.raw())).fract();
        tf.scale = Vec3::splat(RIPPLE_SIZE * p);
        if let Some(mut mat) = mats.get_mut(&material.0) {
            mat.base_color = Color::srgba(1.0, 1.0, 1.0, (1.0 - p) * 0.8);
        }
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
/// nor the people inside (`chimney` smokes), nor a blow shaking it (only whether), nor its wear and repair
/// delay, nor a training unit's mana, nor a hut's breeding or growing progress (no view of its own yet), nor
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
        burning: None,
        ignited_by: None,
        collapse: b.collapse.map(collapse),
        breed: 0,
        grow: 0,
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
    fn sinks_lower_on_an_accelerating_curve() {
        let depth = |p: f32| SINK_DEPTH * p * p;
        assert_eq!(depth(0.0), 0.0);
        assert!(
            depth(0.5) > 0.0 && depth(1.0) > 2.0 * depth(0.5),
            "accelerating, not linear"
        );
        assert_eq!(depth(1.0), SINK_DEPTH, "fully under by the end");
    }

    #[test]
    fn no_lean_keeps_it_upright_a_lean_grows_steadily_towards_tilt_max() {
        assert_eq!(
            sink_tilt(Vec2::ZERO, 1.0),
            Quat::IDENTITY,
            "a flat footprint never keels"
        );
        assert_eq!(
            sink_tilt(Vec2::X, 0.0),
            Quat::IDENTITY,
            "just started: no keel yet"
        );
        let half = sink_tilt(Vec2::X, 0.5).to_axis_angle().1;
        let full = sink_tilt(Vec2::X, 1.0).to_axis_angle().1;
        assert!(
            (half - TILT_MAX / 2.0).abs() < 1e-5 && (full - TILT_MAX).abs() < 1e-5,
            "steady, not oscillating"
        );
    }

    #[test]
    fn leans_towards_the_footprints_lowest_points() {
        let mut m = game_core::map::GameMap::sandbox_walk();
        let mut hut = Building::new(
            BuildingKind::Hut { size: 1 },
            TribeId::Blue,
            40 * 512,
            40 * 512,
            0,
        );
        hut.level = 100;
        for &(x, z) in &hut.ground_points() {
            m.terrain.set(x, z, 100);
        }
        // The +x side of its footprint is flooded: it should lean that way, not the opposite.
        for &(x, z) in hut
            .ground_points()
            .iter()
            .filter(|&&(x, _)| x as f32 > hut.centre().0 as f32 / WORLD_UNITS_PER_CELL as f32)
        {
            m.terrain.set(x, z, 0);
        }
        let lean = lean_direction(&hut, &m.terrain);
        assert!(lean.x > 0.0, "leans towards +x, its flooded side: {lean:?}");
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
            Some(villager_hut(0, 1, 3))
        );
        assert_eq!(
            building_object(BuildingKind::Hut { size: 3 }, Owner::Tribe(TribeId::Red), 2),
            Some(villager_hut(2, 1, 3)),
            "in its style"
        );
        assert_eq!(
            building_object(BuildingKind::Vault, Owner::Wild, 0),
            Some(catalog::KNOWLEDGE_PYRAMID),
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
