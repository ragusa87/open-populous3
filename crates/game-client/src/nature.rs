//! Trees on the map as 3D models standing on the terrain: the original tree objects (bank 0, 60-71,
//! textured from the theme atlas) when the original files are allowed, else our own (`model_path`, see
//! assets/CREDITS.md). The tree's variant picks the model, its size
//! scales it, size 0 hides it. Each tree keeps its own turn so groves do not look copied.
//! The tree under the cursor (`HoveredTree`): resting on it for `HOVER_SECS`, or right-clicking it,
//! shows its tooltip (`tooltip`).

use crate::camera::GameCamera;
use crate::game_frame::GameYaw;
use crate::grounded::Grounded;
use crate::hud::PanelArea;
use crate::original_models::{OriginalObjects, atlas_image, object_mesh, to_mesh};
use crate::ui_button::Interaction;
use crate::world::{CurrentMap, LevelList};
use bevy::gltf::GltfAssetLabel;
use bevy::prelude::*;
use bevy::render::render_resource::Face;
use bevy::world_serialization::{WorldAsset, WorldAssetRoot};
use game_core::landscape::Landscape;
use game_core::tree::{MAX_SIZE, VARIANTS};
use game_core::tribes::TribeId;
use pop3_format::catalog::tree_object_in_bank;
use pop3_format::{Atlas, Theme, WORLD_UNITS_PER_CELL};

/// Our own models stand in `assets/3d/nature/<landscape>_<1 to LOOKS>.glb` (tools/generate_trees.py): each landscape has
/// its own trees, this many of them.
const LOOKS: usize = 4;

/// The file, under `assets/`, of the model of a tree's `variant` where our trees are drawn.
fn model_path(variant: usize, landscape: Landscape) -> String {
    let name = match landscape {
        Landscape::Meadow => "Meadow",
        Landscape::Jungle => "Jungle",
        Landscape::Desert => "Desert",
        Landscape::Snow => "Snow",
        Landscape::Highland => "Highland",
        Landscape::Lava => "Lava",
    };
    format!("3d/nature/{name}_{}.glb", variant % LOOKS + 1)
}

/// Its place among `TreeModels`.
fn model_index(variant: u8, landscape: Landscape) -> usize {
    let set = Landscape::ALL.iter().position(|&l| l == landscape);
    set.unwrap_or(0) * LOOKS + variant as usize % LOOKS
}

/// Theme whose atlas textures the original trees on maps without one (generated, sandboxes).
const DEFAULT_THEME: u8 = 0;
/// The models are about this many units tall; a full-size tree stands `FULL_HEIGHT` cells.
const MODEL_HEIGHT: f32 = 7.0;
pub const FULL_HEIGHT: f32 = 1.6;
/// Footprint half size (cells): the trunk rests on the lowest ground under it.
const TRUNK_HALF: f32 = 0.15;
/// Seconds the cursor rests on a tree before its wood shows.
pub const HOVER_SECS: f32 = 1.5;
/// A tree's hit box on screen: as wide as this fraction of its height, either side of the trunk.
const HIT_HALF_WIDTH: f32 = 0.3;

/// Share of its full size a tree of `size` shows: 0 for none, then from 40% (size 1) to all (size 4).
/// `size` is in whole-piece units but need not itself be a whole number (`Tree::visual_size`, continuous
/// while burning) - interpolated the same way between whichever two whole sizes it falls, so a burning
/// tree shrinks smoothly turn by turn instead of jumping once per whole piece lost.
pub fn size_factor(size: f32) -> f32 {
    let size = size.min(MAX_SIZE as f32);
    if size <= 0.0 {
        0.0
    } else {
        0.4 + 0.6 * (size - 1.0) / (MAX_SIZE - 1) as f32
    }
}

/// Open-source model scale for a tree's size (a full-size tree stands `FULL_HEIGHT` cells).
pub fn tree_scale(size: f32) -> f32 {
    size_factor(size) * FULL_HEIGHT / MODEL_HEIGHT
}

/// A thing angle (2048ths of a turn) as a turn in the game's frame.
pub fn angle_yaw(angle: u16) -> GameYaw {
    GameYaw((angle % 2048) as f32 * std::f32::consts::TAU / 2048.0)
}

/// A tree as seen on screen: its index, trunk base and top (pixels).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TreeOnScreen {
    pub index: usize,
    pub base: Vec2,
    pub top: Vec2,
}

/// The tree under the cursor: inside a box around its trunk (`HIT_HALF_WIDTH` of its height either
/// side); the one nearest the camera (lowest base on screen) when several overlap.
pub fn tree_at(cursor: Vec2, trees: &[TreeOnScreen]) -> Option<usize> {
    trees
        .iter()
        .filter(|t| {
            let height = t.base.distance(t.top);
            let (lo, hi) = (t.top.y.min(t.base.y), t.top.y.max(t.base.y));
            (lo..=hi).contains(&cursor.y)
                && (cursor.x - (t.base.x + t.top.x) / 2.0).abs() <= height * HIT_HALF_WIDTH
        })
        .max_by(|a, b| a.base.y.total_cmp(&b.base.y))
        .map(|t| t.index)
}

/// Our own models, loaded only when a map needs them (`load_models`, `respawn_trees`): `LOOKS` for each landscape, in
/// `Landscape::ALL` order.
#[derive(Resource, Default)]
struct TreeModels(Vec<Handle<WorldAsset>>);

impl TreeModels {
    fn load(&mut self, assets: &AssetServer) -> &[Handle<WorldAsset>] {
        if self.0.is_empty() {
            self.0 = Landscape::ALL
                .iter()
                .flat_map(|&l| (0..LOOKS).map(move |k| model_path(k, l)))
                .map(|path| assets.load(GltfAssetLabel::Scene(0).from_asset(path)))
                .collect();
        }
        &self.0
    }

    /// The model of a tree's `variant` in `landscape`.
    fn of(
        &mut self,
        assets: &AssetServer,
        variant: u8,
        landscape: Landscape,
    ) -> Handle<WorldAsset> {
        self.load(assets)[model_index(variant, landscape)].clone()
    }
}

/// A tree's view: its index in `GameMap::trees`.
#[derive(Component)]
pub struct TreeView(pub usize);

/// A tree's model: index, model scale at full size (1 for original objects, which are in cells),
/// and full height in cells (for hovering).
#[derive(Component)]
pub struct TreeModel {
    index: usize,
    full_scale: f32,
    pub full_height: f32,
}

/// Original tree meshes by variant and their material, None without original files.
fn original_trees(
    levels: &LevelList,
    objects: &OriginalObjects,
    theme: u8,
    object_bank: u8,
    meshes: &mut Assets<Mesh>,
    images: &mut Assets<Image>,
    mats: &mut Assets<StandardMaterial>,
) -> Option<(Vec<(Handle<Mesh>, f32)>, Handle<StandardMaterial>)> {
    if !levels.original_art {
        return None;
    }
    let bank = objects.0.as_ref()?;
    let load = || -> Result<_, pop3_format::LevelError> {
        Ok((
            Atlas::load(&levels.data_dir, theme)?,
            Theme::load(&levels.data_dir, theme)?,
        ))
    };
    let (atlas, palette) = load()
        .map_err(|e| warn!("tree atlas for theme {theme}: {e}"))
        .ok()?;
    let trees = (0..VARIANTS as usize)
        .map(|v| {
            let obj = bank.get(tree_object_in_bank(object_bank, v as u8))?;
            let height =
                obj.points.iter().map(|p| p[1]).max().unwrap_or(0) as f32 * obj.cells_per_unit();
            Some((meshes.add(to_mesh(object_mesh(obj, TribeId::Blue))), height))
        })
        .collect::<Option<Vec<_>>>()?;
    // Index-0 texels are see-through (palm leaves): cut them out.
    let material = StandardMaterial {
        base_color_texture: Some(images.add(atlas_image(&atlas, &palette.palette))),
        alpha_mode: AlphaMode::Mask(0.5),
        perceptual_roughness: 0.95,
        cull_mode: Some(Face::Back),
        ..default()
    };
    Some((trees, mats.add(material)))
}

/// The tree under the cursor (index in `GameMap::trees`), since when (seconds), and whether it was
/// right-clicked; read by the selection so a right click on a tree does not deselect.
#[derive(Resource, Default, Debug, Clone, PartialEq)]
pub struct HoveredTree {
    pub tree: Option<usize>,
    pub since: f32,
    pub clicked: bool,
}

impl HoveredTree {
    /// The cursor is on `tree` at `now`: a new tree restarts the wait and forgets the click.
    pub fn update(&mut self, tree: Option<usize>, now: f32, right_click: bool) {
        if tree != self.tree {
            *self = HoveredTree {
                tree,
                since: now,
                clicked: false,
            };
        }
        self.clicked |= right_click && tree.is_some();
    }
}

pub struct NaturePlugin;

impl Plugin for NaturePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<TreeModels>()
            .add_systems(Startup, load_models)
            .add_systems(Update, (respawn_trees, grow_trees).chain())
            .init_resource::<HoveredTree>()
            .add_systems(
                Update,
                hover_tree
                    .before(crate::units::UnitInput)
                    .in_set(crate::menu::Gameplay),
            );
    }
}

/// The open-source models at boot, behind the loading screen, unless the original trees will stand in for them
/// (a theme whose original trees fail to load still gets them later, from `respawn_trees`).
fn load_models(
    levels: Res<LevelList>,
    objects: Res<OriginalObjects>,
    assets: Res<AssetServer>,
    mut models: ResMut<TreeModels>,
    mut tracked: ResMut<crate::boot::TrackedAssets>,
) {
    if levels.original_art && objects.0.is_some() {
        return;
    }
    tracked
        .0
        .extend(models.load(&assets).iter().map(|h| h.clone().untyped()));
}

/// What the tree views are drawn from, besides the map's theme and object bank: each tree's place, variant and turn
/// (its size is `grow_trees`'s).
pub fn tree_layout(map: &game_core::map::GameMap) -> Vec<(u16, u16, u8, u16)> {
    map.trees
        .iter()
        .map(|t| (t.x, t.z, t.variant, t.angle))
        .collect()
}

type TreesDrawn = (u32, bool, Option<u8>, u8, Vec<(u16, u16, u8, u16)>);

/// One view per tree, drawn again only when the trees' layout changes (`tree_layout`, a new map): the original
/// tree object when allowed, else the open-source model.
#[allow(clippy::too_many_arguments)]
fn respawn_trees(
    mut commands: Commands,
    map: Res<CurrentMap>,
    levels: Res<LevelList>,
    objects: Res<OriginalObjects>,
    assets: Res<AssetServer>,
    mut models: ResMut<TreeModels>,
    existing: Query<Entity, With<TreeView>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut images: ResMut<Assets<Image>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    clock: Res<crate::units::SimClock>,
    mut drawn: Local<Option<TreesDrawn>>,
) {
    if !map.is_changed() {
        return;
    }
    let key = (
        clock.game,
        levels.original_art,
        map.0.theme,
        map.0.object_bank,
        tree_layout(&map.0),
    );
    if !crate::views::layout_changed(&mut drawn, key) {
        return;
    }
    for e in &existing {
        commands.entity(e).despawn();
    }
    let theme = map.0.theme.unwrap_or(DEFAULT_THEME);
    let original = original_trees(
        &levels,
        &objects,
        theme,
        map.0.object_bank,
        &mut meshes,
        &mut images,
        &mut mats,
    );
    let cell = WORLD_UNITS_PER_CELL as f32;
    for (i, tree) in map.0.trees.iter().enumerate() {
        let at = Vec2::new(tree.x as f32 / cell, tree.z as f32 / cell);
        let mut view = commands.spawn((
            TreeView(i),
            crate::object_scale::Scaled(crate::object_scale::ObjectGroup::Trees),
            crate::hover::Hoverable::default(),
            Grounded {
                at,
                half: TRUNK_HALF,
            },
            Transform::from_rotation(angle_yaw(tree.angle).into()),
            Visibility::Hidden,
        ));
        match &original {
            Some((trees, material)) => {
                let (mesh, height) = &trees[tree.variant as usize % trees.len()];
                let model = TreeModel {
                    index: i,
                    full_scale: 1.0,
                    full_height: *height,
                };
                view.with_child((
                    model,
                    Mesh3d(mesh.clone()),
                    MeshMaterial3d(material.clone()),
                    Transform::from_scale(Vec3::splat(size_factor(tree.visual_size()))),
                ));
            }
            None => {
                let model = TreeModel {
                    index: i,
                    full_scale: FULL_HEIGHT / MODEL_HEIGHT,
                    full_height: FULL_HEIGHT,
                };
                view.with_child((
                    model,
                    WorldAssetRoot(models.of(&assets, tree.variant, map.0.landscape)),
                    Transform::from_scale(Vec3::splat(tree_scale(tree.visual_size()))),
                ));
            }
        }
    }
}

/// Size changes (growth, cutting): scale, and hidden at size 0.
fn grow_trees(
    map: Res<CurrentMap>,
    mut models: Query<(&TreeModel, &mut Transform, &mut Visibility)>,
) {
    for (model, mut t, mut vis) in &mut models {
        let Some(tree) = map.0.trees.get(model.index) else {
            continue;
        };
        let scale = size_factor(tree.visual_size()) * model.full_scale;
        if t.scale.x != scale {
            t.scale = Vec3::splat(scale);
        }
        vis.set_if_neq(if tree.is_visible() {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
}

/// Which tree is under the cursor (not over the panel), and whether it
/// was right-clicked.
#[allow(clippy::too_many_arguments)]
fn hover_tree(
    time: Res<Time>,
    mouse: Res<ButtonInput<MouseButton>>,
    map: Res<CurrentMap>,
    windows: Query<&Window>,
    ui: Query<&Interaction>,
    cams: Query<(&Camera, &GlobalTransform), With<GameCamera>>,
    views: Query<(&TreeView, &GlobalTransform, &Visibility, &Children)>,
    models: Query<&TreeModel>,
    mut hover: ResMut<HoveredTree>,
    panel: Res<PanelArea>,
) {
    let cursor = windows.iter().next().and_then(Window::cursor_position);
    let over_ui = ui.iter().any(|i| *i != Interaction::None);
    let on_map = cursor.filter(|c| panel.on_map(*c) && !over_ui);
    let tree = on_map
        .zip(cams.iter().next())
        .and_then(|(c, (cam, cam_t))| {
            let on_screen: Vec<TreeOnScreen> = views
                .iter()
                .filter(|(v, _, vis, _)| {
                    **vis != Visibility::Hidden
                        && map.0.trees.get(v.0).is_some_and(|t| t.is_visible())
                })
                .filter_map(|(v, gt, _, children)| {
                    let full = children
                        .iter()
                        .find_map(|c| models.get(c).ok())?
                        .full_height;
                    let height = size_factor(map.0.trees[v.0].visual_size()) * full;
                    let base = cam.world_to_viewport(cam_t, gt.translation()).ok()?;
                    let top = cam
                        .world_to_viewport(cam_t, gt.translation() + Vec3::Y * height)
                        .ok()?;
                    Some(TreeOnScreen {
                        index: v.0,
                        base,
                        top,
                    })
                })
                .collect();
            tree_at(c, &on_screen)
        });
    hover.update(
        tree,
        time.elapsed_secs(),
        mouse.just_pressed(MouseButton::Right),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_landscape_has_its_own_trees() {
        let all: Vec<_> = Landscape::ALL
            .iter()
            .flat_map(|&l| (0..LOOKS).map(move |k| model_path(k, l)))
            .collect();
        let mut seen = std::collections::HashSet::new();
        for landscape in Landscape::ALL {
            for v in 0..VARIANTS {
                let path = model_path(v as usize, landscape);
                assert_eq!(all[model_index(v, landscape)], path);
                seen.insert(path);
            }
        }
        assert_eq!(seen.len(), all.len(), "every model stands somewhere");
    }

    #[test]
    fn cursor_on_a_tree_picks_the_nearest_one() {
        let far = TreeOnScreen {
            index: 1,
            base: Vec2::new(100.0, 200.0),
            top: Vec2::new(100.0, 100.0),
        };
        let near = TreeOnScreen {
            index: 2,
            base: Vec2::new(110.0, 260.0),
            top: Vec2::new(110.0, 120.0),
        };
        assert_eq!(
            tree_at(Vec2::new(105.0, 150.0), &[far, near]),
            Some(2),
            "overlapping: the one in front"
        );
        assert_eq!(
            tree_at(Vec2::new(100.0, 110.0), &[far, near]),
            Some(1),
            "only the far crown there"
        );
        assert_eq!(tree_at(Vec2::new(140.0, 150.0), &[far]), None, "beside it");
        assert_eq!(tree_at(Vec2::new(100.0, 90.0), &[far]), None, "above it");
    }

    #[test]
    fn a_right_click_on_a_tree_is_kept_until_it_leaves() {
        let mut h = HoveredTree::default();
        h.update(Some(4), 12.0, true);
        h.update(Some(4), 12.1, false);
        assert!(h.clicked, "stays while on it");
        h.update(None, 12.2, false);
        h.update(Some(4), 12.3, false);
        assert!(!h.clicked, "left and came back");
        h.update(None, 13.0, true);
        assert!(!h.clicked, "a right click on no tree");
    }

    #[test]
    fn levelling_the_ground_or_growing_keeps_the_tree_layout() {
        let mut map = game_core::map::GameMap::sandbox_walk();
        map.trees.push(game_core::tree::Tree::new((40, 40), 1, 2));
        let before = tree_layout(&map);
        let (x, z) = (40, 40);
        map.terrain.set(x, z, map.terrain.get(x, z) + 50);
        map.trees[0].size = 0;
        assert_eq!(tree_layout(&map), before);
        map.trees.push(game_core::tree::Tree::new((41, 40), 0, 3));
        assert_ne!(tree_layout(&map), before, "a tree added");
    }

    #[test]
    fn bigger_with_size_hidden_at_zero() {
        assert_eq!(
            (size_factor(0.0), size_factor(1.0), size_factor(4.0)),
            (0.0, 0.4, 1.0)
        );
        assert_eq!(tree_scale(0.0), 0.0);
        assert!(tree_scale(1.0) < tree_scale(2.0) && tree_scale(3.0) < tree_scale(4.0));
        assert!(
            (tree_scale(4.0) * MODEL_HEIGHT - FULL_HEIGHT).abs() < 1e-5,
            "full size is {FULL_HEIGHT} cells"
        );
        assert_eq!(tree_scale(9.0), tree_scale(4.0));
    }

    #[test]
    fn size_factor_interpolates_smoothly_between_whole_sizes() {
        // The fix: a burning tree's continuous `visual_size` (between, say, 2 and 3) must land strictly
        // between `size_factor(2.0)` and `size_factor(3.0)`, not jump straight to one or the other.
        let (two, mid, three) = (size_factor(2.0), size_factor(2.5), size_factor(3.0));
        assert!(two < mid && mid < three, "{two} < {mid} < {three}");
        assert_eq!(mid, (two + three) / 2.0, "linear between them");
    }

    #[test]
    fn thing_angles_in_radians() {
        assert_eq!(angle_yaw(0), GameYaw(0.0));
        assert!((angle_yaw(512).0 - std::f32::consts::FRAC_PI_2).abs() < 1e-6);
        assert_eq!(angle_yaw(2048 + 512), angle_yaw(512));
    }

    #[test]
    fn every_model_is_bundled() {
        for (k, l) in Landscape::ALL
            .iter()
            .flat_map(|&l| (0..LOOKS).map(move |k| (k, l)))
        {
            let path = format!(
                "{}/../../assets/{}",
                env!("CARGO_MANIFEST_DIR"),
                model_path(k, l)
            );
            assert!(std::path::Path::new(&path).exists(), "{path}");
        }
    }
}
