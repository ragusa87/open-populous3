//! The painted scene behind our main menu: its layers (`assets/menu`) mixed in one pass by `scene.wesl`, placed each
//! frame by `scene_motion`, with motes and leaves over it (`air`).

use super::nav::MenuNav;
use super::scene_motion::{Clock, Flow, Layer, clouds, flow, rays};
use super::{AppState, MenuSystems, air};
use bevy::asset::embedded_asset;
use bevy::image::ImageLoaderSettings;
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderType};
use bevy::shader::ShaderRef;

const SEED: u32 = 0x5EED_0001;
/// How far the water and the waterfall run before they start again, and in how long (seconds).
const WATER_RUN: (Vec2, f32) = (Vec2::new(10.0, 2.5), 5.0);
const FALLS_RUN: (Vec2, f32) = (Vec2::new(0.0, 20.0), 1.1);

/// The scene, hidden over a paused game.
#[derive(Component)]
pub(super) struct MenuScene;

#[derive(Resource)]
pub(super) struct SceneClock(pub Clock);

/// Kept in step with `scene.wesl`'s `Scene`.
#[derive(ShaderType, Clone, Debug, Default, PartialEq)]
struct SceneUniform {
    from_picture: [Vec4; 12],
    clouds: Vec4,
    water: Vec4,
    falls: Vec4,
    weights: Vec4,
    bolt: Vec4,
    rays_a: Vec4,
    rays_b: Vec4,
}

#[derive(Asset, TypePath, AsBindGroup, Clone, Debug)]
pub(super) struct SceneMaterial {
    #[uniform(0)]
    scene: SceneUniform,
    #[texture(1)]
    #[sampler(11)]
    sky: Handle<Image>,
    #[texture(2)]
    valley: Handle<Image>,
    #[texture(3)]
    hand: Handle<Image>,
    #[texture(4)]
    ledge: Handle<Image>,
    #[texture(5)]
    tree: Handle<Image>,
    #[texture(6)]
    water: Handle<Image>,
    #[texture(7)]
    water_mask: Handle<Image>,
    #[texture(8)]
    falls: Handle<Image>,
    #[texture(9)]
    falls_mask: Handle<Image>,
    #[texture(10)]
    bolt: Handle<Image>,
}

impl UiMaterial for SceneMaterial {
    fn fragment_shader() -> ShaderRef {
        "embedded://game_client/menu/scene.wesl".into()
    }
}

impl SceneMaterial {
    fn load(server: &AssetServer) -> Self {
        let layer = |name: &str| {
            server
                .load_builder()
                .with_settings(|s: &mut ImageLoaderSettings| s.is_srgb = false)
                .load(format!("menu/{name}.webp"))
        };
        SceneMaterial {
            scene: SceneUniform::default(),
            sky: layer("sky"),
            valley: layer("valley"),
            hand: layer("hand"),
            ledge: layer("ledge"),
            tree: layer("tree"),
            water: layer("water"),
            water_mask: layer("water-mask"),
            falls: layer("falls"),
            falls_mask: layer("falls-mask"),
            bolt: layer("bolt"),
        }
    }

    fn images(&self) -> [&Handle<Image>; 10] {
        [
            &self.sky,
            &self.valley,
            &self.hand,
            &self.ledge,
            &self.tree,
            &self.water,
            &self.water_mask,
            &self.falls,
            &self.falls_mask,
            &self.bolt,
        ]
    }
}

pub struct ScenePlugin;

impl Plugin for ScenePlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "scene.wesl");
        app.add_plugins(UiMaterialPlugin::<SceneMaterial>::default())
            .insert_resource(SceneClock(Clock::new(SEED)))
            .add_systems(
                Update,
                (move_scene, air::drift)
                    .chain()
                    .after(super::input::menu_input)
                    .in_set(MenuSystems)
                    .run_if(in_state(AppState::Menu))
                    .run_if(super::original_view::ours_draws),
            );
    }
}

/// The scene as a child of the menu's root, its pictures loaded behind the loading screen.
pub(super) fn spawn(
    root: &mut ChildSpawnerCommands,
    server: &AssetServer,
    materials: &mut Assets<SceneMaterial>,
    tracked: &mut crate::boot::TrackedAssets,
    clock: &mut Clock,
) {
    let material = SceneMaterial::load(server);
    tracked
        .0
        .extend(material.images().map(|h| h.clone().untyped()));
    root.spawn((
        MenuScene,
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            overflow: Overflow::clip(),
            ..default()
        },
        MaterialNode(materials.add(material)),
    ))
    .with_children(|scene| air::spawn(scene, &mut clock.rng));
}

/// Where the pointer is in the window, -1..1 from its middle on each axis.
fn pointer(at: Option<Vec2>, window: Vec2) -> Vec2 {
    at.map_or(Vec2::ZERO, |p| {
        (p / window * 2.0 - 1.0).clamp(-Vec2::ONE, Vec2::ONE)
    })
}

fn run_of(f: Flow, run: Vec2) -> Vec4 {
    let [a, b] = f.shift.map(|s| run * s);
    Vec4::new(a.x, a.y, b.x, b.y)
}

fn uniform(clock: &Clock) -> SceneUniform {
    let mut from_picture = [Vec4::ZERO; 12];
    for (i, layer) in Layer::PAINTED.into_iter().enumerate() {
        let m = clock.pose(layer).inverse();
        let (x, y) = (m.matrix2.x_axis, m.matrix2.y_axis);
        from_picture[2 * i] = Vec4::new(x.x, x.y, y.x, y.y);
        from_picture[2 * i + 1] = m.translation.extend(0.0).extend(0.0);
    }
    let sky = clouds(clock.time);
    let water = flow(clock.time, WATER_RUN.1);
    let falls = flow(clock.time, FALLS_RUN.1);
    let (at, scale, light) = clock.bolt();
    let [a, b, c, d, e] = rays(clock.time);
    SceneUniform {
        from_picture,
        clouds: run_of(sky, Vec2::X),
        water: run_of(water, WATER_RUN.0),
        falls: run_of(falls, FALLS_RUN.0),
        weights: Vec4::new(sky.weight, water.weight, falls.weight, 0.0),
        bolt: Vec4::new(at.x, at.y, scale, light),
        rays_a: Vec4::new(a, b, c, d),
        rays_b: Vec4::new(e, 0.0, 0.0, 0.0),
    }
}

/// The scene one frame on; the hand presses down when a page opens.
fn move_scene(
    time: Res<Time>,
    nav: Res<MenuNav>,
    window: Option<Single<&Window, With<bevy::window::PrimaryWindow>>>,
    scene: Single<&MaterialNode<SceneMaterial>, With<MenuScene>>,
    mut clock: ResMut<SceneClock>,
    mut materials: ResMut<Assets<SceneMaterial>>,
    mut depth: Local<usize>,
) {
    let look = window.map_or(Vec2::ZERO, |w| pointer(w.cursor_position(), w.size()));
    clock.0.advance(time.delta_secs().min(0.05), look);
    let before = std::mem::replace(&mut *depth, nav.depth());
    if before != 0 && nav.depth() > before {
        clock.0.press();
    }
    if let Some(mut material) = materials.get_mut(&scene.0) {
        material.scene = uniform(&clock.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pointer_reads_from_the_window_s_middle() {
        let window = Vec2::new(200.0, 100.0);
        assert_eq!(pointer(Some(Vec2::new(100.0, 50.0)), window), Vec2::ZERO);
        assert_eq!(
            pointer(Some(Vec2::new(200.0, 0.0)), window),
            Vec2::new(1.0, -1.0)
        );
        assert_eq!(pointer(None, window), Vec2::ZERO);
    }

    #[test]
    fn the_shader_gets_each_layer_s_way_back() {
        let clock = Clock::new(1);
        let u = uniform(&clock);
        let shown = clock
            .pose(Layer::Tree)
            .transform_point2(Vec2::new(300.0, 200.0));
        let (m, t) = (u.from_picture[10], u.from_picture[11]);
        let back = m.xy() * shown.x + m.zw() * shown.y + t.xy();
        assert!(back.distance(Vec2::new(300.0, 200.0)) < 0.01);
    }
}
