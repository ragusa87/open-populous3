//! The light on 3D objects (objects.md "Shading"): no lamp, one grey a face from the level's `FaceLight`, drawn by
//! `object_light.wesl`. Everything spawned with a `StandardMaterial` that is not `unlit`, models loaded from files
//! included, is given an `ObjectMaterial` made from it instead (`shade_objects`).

use crate::camera::{CameraRig, GROUND_DISTANCE};
use crate::world::CurrentMap;
use bevy::asset::embedded_asset;
use bevy::mesh::MeshTag;
use bevy::pbr::{ExtendedMaterial, MaterialExtension};
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use bevy::render::render_resource::AsBindGroup;
use bevy::shader::ShaderRef;
use game_core::shading::FaceLight;

pub type ObjectMaterial = ExtendedMaterial<StandardMaterial, ObjectLight>;

/// How far in front of the original's camera, which always stands `GROUND_DISTANCE` from its focus, objects start to
/// darken (cells): 3328 units before the focus.
const DARKENS_BEFORE_FOCUS: f32 = 3328.0 / 256.0;
/// On a mesh with an `ObjectMaterial`: under a see-through light grey; the original's is opaque (rev/camera.md "The hovered
/// object").
pub const FLAT: MeshTag = MeshTag::new(1);

#[derive(Asset, AsBindGroup, Reflect, Clone, Copy, Debug, PartialEq)]
pub struct ObjectLight {
    #[uniform(100)]
    params: Vec4,
}

impl ObjectLight {
    /// `light` seen from `distance` cells of the camera's focus: the darkening keeps its place around the focus when
    /// ours is nearer or further than the original's ever is.
    pub fn new(light: FaceLight, distance: f32) -> Self {
        ObjectLight {
            params: Vec4::new(
                light.start as f32,
                light.range as f32,
                distance - DARKENS_BEFORE_FOCUS,
                0.0,
            ),
        }
    }
}

impl MaterialExtension for ObjectLight {
    fn fragment_shader() -> ShaderRef {
        "embedded://game_client/object_light.wesl".into()
    }
}

/// The light every object is drawn in now.
#[derive(Resource, Clone, Copy, PartialEq)]
struct SceneLight(ObjectLight);

impl Default for SceneLight {
    fn default() -> Self {
        SceneLight(ObjectLight::new(FaceLight::default(), GROUND_DISTANCE))
    }
}

/// The `ObjectMaterial` made from each `StandardMaterial` still in use, so that what shared one still does.
#[derive(Resource, Default)]
struct Shaded(HashMap<AssetId<StandardMaterial>, Handle<ObjectMaterial>>);

pub struct ObjectLightPlugin;

impl Plugin for ObjectLightPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "object_light.wesl");
        app.add_plugins(MaterialPlugin::<ObjectMaterial>::default())
            .init_resource::<SceneLight>()
            .init_resource::<Shaded>()
            .add_systems(
                PostUpdate,
                (follow_light, shade_objects, forget_unused)
                    .chain()
                    .before(TransformSystems::Propagate),
            );
    }
}

fn follow_light(
    map: Option<Res<CurrentMap>>,
    rig: Option<Res<CameraRig>>,
    mut scene: ResMut<SceneLight>,
    mut mats: ResMut<Assets<ObjectMaterial>>,
) {
    let (Some(map), Some(rig)) = (map, rig) else {
        return;
    };
    let now = SceneLight(ObjectLight::new(map.0.face_light, rig.distance));
    if !scene.set_if_neq(now) {
        return;
    }
    for (_, m) in mats.iter_mut() {
        m.extension = now.0;
    }
}

/// Swaps the lit materials of what was just spawned; one whose material is still loading waits for it.
fn shade_objects(
    mut commands: Commands,
    fresh: Query<Entity, Changed<MeshMaterial3d<StandardMaterial>>>,
    parts: Query<&MeshMaterial3d<StandardMaterial>>,
    plain: Res<Assets<StandardMaterial>>,
    mut mats: ResMut<Assets<ObjectMaterial>>,
    mut shaded: ResMut<Shaded>,
    scene: Res<SceneLight>,
    mut loading: Local<Vec<Entity>>,
) {
    for e in std::mem::take(&mut *loading).into_iter().chain(&fresh) {
        let Ok(part) = parts.get(e) else { continue };
        let Some(base) = plain.get(&part.0) else {
            loading.push(e);
            continue;
        };
        if base.unlit {
            continue;
        }
        let material = shaded.0.entry(part.0.id()).or_insert_with(|| {
            mats.add(ObjectMaterial {
                base: base.clone(),
                extension: scene.0,
            })
        });
        commands
            .entity(e)
            .remove::<MeshMaterial3d<StandardMaterial>>()
            .insert(MeshMaterial3d(material.clone()));
    }
}

fn forget_unused(
    mut events: MessageReader<AssetEvent<StandardMaterial>>,
    mut shaded: ResMut<Shaded>,
) {
    for e in events.read() {
        if let AssetEvent::Removed { id } = e {
            shaded.0.remove(id);
        }
    }
}

/// How bright a face is drawn, `object_light.wesl`'s own rule: `normal` in the game's frame, `depth` cells in front of
/// the camera. Shades between whole ones are kept, where the original rounds down [ours: no bands across a face].
#[cfg(test)]
fn brightness(light: ObjectLight, normal: Vec3, depth: f32) -> f32 {
    let p = light.params;
    let lit = p.x + p.y * normal.normalize().dot(Vec3::ONE.normalize()).max(0.0);
    let shade = (lit - (depth - p.z).max(0.0)).max(1.0);
    if shade >= 32.0 {
        1.0
    } else {
        shade * 8.0 / 255.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game_frame::GamePos;

    const AWAY: Vec3 = Vec3::new(-1.0, 0.0, 0.0);
    const TO_SUN: Vec3 = Vec3::ONE;

    /// The percentages of rev/camera.md "Object face shading", at the bottom of the screen, the focus and 8 cells beyond.
    #[test]
    fn faces_are_as_bright_as_the_original_s_table() {
        let light = ObjectLight::new(FaceLight::default(), GROUND_DISTANCE);
        let depths = [
            GROUND_DISTANCE - 13.0,
            GROUND_DISTANCE,
            GROUND_DISTANCE + 8.0,
        ];
        for (normal, percent) in [
            (AWAY, [88.0, 47.0, 22.0]),
            (Vec3::Y, [100.0, 72.0, 47.0]),
            (Vec3::X, [100.0, 72.0, 47.0]),
            (Vec3::Z, [100.0, 72.0, 47.0]),
            (TO_SUN, [100.0, 91.0, 66.0]),
        ] {
            for (depth, want) in depths.into_iter().zip(percent) {
                let got = 100.0 * brightness(light, normal, depth);
                assert!(
                    (got - want).abs() < 3.2,
                    "{normal} at {depth}: {got} not {want}"
                );
            }
        }
    }

    #[test]
    fn the_darkening_stays_around_the_focus_from_any_distance() {
        let at = |distance| {
            brightness(
                ObjectLight::new(FaceLight::default(), distance),
                Vec3::Y,
                distance,
            )
        };
        assert!((at(100.0) - at(GROUND_DISTANCE)).abs() < 1e-4);
    }

    #[test]
    fn nothing_is_ever_black() {
        let light = ObjectLight::new(FaceLight::default(), GROUND_DISTANCE);
        assert!(brightness(light, AWAY, 500.0) > 0.0);
    }

    #[test]
    fn the_shader_s_sun_is_the_game_s() {
        let sun: Vec3 = GamePos(TO_SUN.normalize()).into();
        let written = include_str!("object_light.wesl")
            .lines()
            .find(|l| l.starts_with("const TO_SUN"))
            .unwrap();
        let numbers: Vec<f32> = written
            .split(['(', ')', ','])
            .filter_map(|s| s.trim().parse().ok())
            .collect();
        assert!((Vec3::from_slice(&numbers) - sun).length() < 1e-6);
    }

    fn app() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<StandardMaterial>()
            .init_asset::<ObjectMaterial>()
            .init_resource::<SceneLight>()
            .init_resource::<Shaded>()
            .add_systems(PostUpdate, (shade_objects, forget_unused).chain());
        app
    }

    fn material(app: &mut App, unlit: bool) -> Handle<StandardMaterial> {
        app.world_mut()
            .resource_mut::<Assets<StandardMaterial>>()
            .add(StandardMaterial { unlit, ..default() })
    }

    #[test]
    fn lit_things_are_shaded_and_glowing_ones_left() {
        let mut app = app();
        let (lit, glowing) = (material(&mut app, false), material(&mut app, true));
        let [a, b, c] =
            [&lit, &lit, &glowing].map(|m| app.world_mut().spawn(MeshMaterial3d(m.clone())).id());
        app.update();
        let shaded = |e| app.world().get::<MeshMaterial3d<ObjectMaterial>>(e);
        assert_eq!(shaded(a).unwrap().0, shaded(b).unwrap().0, "one for both");
        assert!(
            app.world()
                .get::<MeshMaterial3d<StandardMaterial>>(a)
                .is_none()
        );
        assert!(shaded(c).is_none());
    }

    #[test]
    fn a_material_no_longer_used_is_forgotten() {
        let mut app = app();
        let lit = material(&mut app, false);
        app.world_mut().spawn(MeshMaterial3d(lit.clone()));
        app.update();
        assert_eq!(app.world().resource::<Shaded>().0.len(), 1);
        drop(lit);
        (0..3).for_each(|_| app.update());
        assert!(app.world().resource::<Shaded>().0.is_empty());
    }
}
