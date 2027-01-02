//! Generated building kit, made by tools/generate_buildings.py, embedded for synchronous stage
//! rendering. No install discovery or original data. GLBs are also directly editable in Blender.
//! Contract: named Body/Scaffold meshes, baked cell-space positions, triangle primitives with
//! normals, atlas UVs and material colours. Only the material named Tribe follows the owner. A node
//! named Door, optional, says where people go in: the door's own mesh, drawn with the body, or an empty node. A node
//! named Chimney, optional, says where the smoke of the people inside comes out.

use crate::game_frame::{GamePos, mirrored};
use crate::original_models::MeshData;
use crate::sites::tribe_color;
use bevy::asset::RenderAssetUsages;
use bevy::color::ColorToComponents;
use bevy::image::{
    CompressedImageFormats, Image, ImageFilterMode, ImageSampler, ImageSamplerDescriptor, ImageType,
};
use bevy::math::{Mat4, Vec2, Vec3};
use bevy::render::render_resource::TextureFormat;
use game_core::building::BuildingKind;
use game_core::tribes::Owner;
use std::sync::OnceLock;

const ATLAS: &[u8] = include_bytes!("../../../assets/3d/buildings/surfaces.png");

/// One shared grayscale surface atlas, multiplied by each vertex's material/tribe pigment.
/// Four reductions keep distant roofs stable; tile gutters still cover half a texel at mip 4.
pub fn surface_image() -> Image {
    let sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        lod_max_clamp: 4.0,
        ..Default::default()
    });
    let mut image = Image::from_buffer(
        ATLAS,
        ImageType::Extension("png"),
        CompressedImageFormats::NONE,
        true,
        sampler,
        RenderAssetUsages::default(),
    )
    .expect("bundled building surface PNG");
    let size = image.texture_descriptor.size;
    assert!(
        size.width == size.height && size.width.is_power_of_two() && size.width >= 32,
        "building atlas must be square, a power of two"
    );
    assert_eq!(
        image.texture_descriptor.format,
        TextureFormat::Rgba8UnormSrgb,
        "building atlas must be sRGB RGBA"
    );
    let data = image.data.as_mut().expect("building surface pixels");
    let mut level = data.clone();
    let mut side = size.width as usize;
    for _ in 0..4 {
        level = half_gray(&level, side);
        data.extend_from_slice(&level);
        side /= 2;
    }
    image.texture_descriptor.mip_level_count = 5;
    image
}

/// Next mip level of a square grayscale RGBA8 sRGB image (red channel read), each texel the mean
/// of its 2x2 parents in linear light so mip transitions keep the pigment's brightness.
fn half_gray(level: &[u8], side: usize) -> Vec<u8> {
    let linear = |v: u8| {
        let v = v as f32 / 255.0;
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    let mut next = Vec::with_capacity(side * side);
    for y in 0..side / 2 {
        for x in 0..side / 2 {
            let value = [(0, 0), (1, 0), (0, 1), (1, 1)]
                .into_iter()
                .map(|(dx, dy)| linear(level[((2 * y + dy) * side + 2 * x + dx) * 4]))
                .sum::<f32>()
                / 4.0;
            let srgb = if value <= 0.0031308 {
                value * 12.92
            } else {
                1.055 * value.powf(1.0 / 2.4) - 0.055
            };
            let v = (srgb * 255.0).round() as u8;
            next.extend_from_slice(&[v, v, v, 255]);
        }
    }
    next
}

/// One kit building: the finished `Body` and its timber `Scaffold`, in cells, with vertex colours.
struct Model {
    body: MeshData,
    scaffold: MeshData,
}

/// Every kind the kit draws, one bundled model each, in `MODELS` order.
pub const KINDS: [BuildingKind; 16] = [
    BuildingKind::Hut { size: 1 },
    BuildingKind::Hut { size: 2 },
    BuildingKind::Hut { size: 3 },
    BuildingKind::DrumTower,
    BuildingKind::Temple,
    BuildingKind::SpyTraining,
    BuildingKind::WarriorTraining,
    BuildingKind::FirewarriorTraining,
    BuildingKind::BoatHut,
    BuildingKind::AirshipHut,
    BuildingKind::Vault,
    BuildingKind::Prison,
    BuildingKind::Reconversion,
    BuildingKind::WallPiece,
    BuildingKind::Gate,
    BuildingKind::GuardPost,
];

macro_rules! asset {
    ($name:literal) => {
        include_bytes!(concat!("../../../assets/3d/buildings/", $name, ".glb")) as &[u8]
    };
}

const MODELS: [&[u8]; 16] = [
    asset!("hut_small"),
    asset!("hut_medium"),
    asset!("hut_large"),
    asset!("drum_tower"),
    asset!("temple"),
    asset!("spy_hut"),
    asset!("warrior_hut"),
    asset!("firewarrior_hut"),
    asset!("boat_hut"),
    asset!("airship_hut"),
    asset!("vault"),
    asset!("prison"),
    asset!("reconversion"),
    asset!("wall"),
    asset!("gate"),
    asset!("guard_post"),
];

/// The kit model drawing a kind, None for unknown model IDs. Huts of any other size are large.
fn index(kind: BuildingKind) -> Option<usize> {
    let kind = match kind {
        BuildingKind::Hut { size } if !(1..=2).contains(&size) => BuildingKind::Hut { size: 3 },
        kind => kind,
    };
    KINDS.iter().position(|&k| k == kind)
}

/// The kind's finished building with its `Tribe` material in the owner's colour, None for
/// unknown IDs. Each GLB is decoded once. Fail back to the diagnostic box if a future asset edit
/// breaks it; tests validate every shipped model before release.
pub fn body(kind: BuildingKind, owner: Owner) -> Option<MeshData> {
    let d = decoded(kind)?;
    Some(painted(&d.model.body, &d.tribe[0], owner))
}

/// The kind's timber construction frame, in the owner's colour like `body`.
pub fn scaffold(kind: BuildingKind, owner: Owner) -> Option<MeshData> {
    let d = decoded(kind)?;
    Some(painted(&d.model.scaffold, &d.tribe[1], owner))
}

/// Where the kind's fires burn (cells, building frame, drawn: `game_frame`), each drawn by `flame`: the
/// firewarrior hut's two braziers (tools/generate_buildings.py, game frame), their bowls' tops.
pub fn flame_bases(kind: BuildingKind) -> Vec<[f32; 3]> {
    let game: &[[f32; 3]] = match kind {
        BuildingKind::FirewarriorTraining => &[[-1.08, 0.76, -1.03], [1.08, 0.76, -1.03]],
        _ => &[],
    };
    game.iter()
        .map(|&p| Vec3::from(GamePos(Vec3::from(p))).into())
        .collect()
}

/// The middle of the threshold of the kind's doorway (cells, building frame), where its model marks it.
pub fn doorway(kind: BuildingKind) -> Option<Vec2> {
    decoded(kind)?.door
}

/// Where the smoke of the kind's people comes out (cells, building frame, drawn: `game_frame`), where its model marks it.
pub fn chimney(kind: BuildingKind) -> Option<Vec3> {
    decoded(kind)?.chimney
}

/// Where the node called `name` stands in the model (the game's frame), its parents' transforms applied: the middle of
/// its mesh, else its own origin.
fn marker(glb: &gltf::Gltf, name: &str) -> Option<Vec3> {
    fn find(node: gltf::Node, parent: Mat4, name: &str) -> Option<Vec3> {
        let here = parent * Mat4::from_cols_array_2d(&node.transform().matrix());
        if node.name() == Some(name) {
            let boxes = node
                .mesh()
                .into_iter()
                .flat_map(|mesh| mesh.primitives().collect::<Vec<_>>())
                .map(|p| p.bounding_box())
                .map(|b| (Vec3::from(b.min), Vec3::from(b.max)));
            let whole = boxes.reduce(|a, b| (a.0.min(b.0), a.1.max(b.1)));
            let middle = whole.map_or(Vec3::ZERO, |(min, max)| (min + max) / 2.0);
            return Some(here.transform_point3(middle));
        }
        node.children().find_map(|child| find(child, here, name))
    }
    glb.scenes()
        .flat_map(|scene| scene.nodes())
        .find_map(|node| find(node, Mat4::IDENTITY, name))
}

fn door_marker(glb: &gltf::Gltf) -> Option<Vec2> {
    marker(glb, "Door").map(|at| Vec2::new(at.x, at.z))
}

fn decoded(kind: BuildingKind) -> Option<&'static Decoded> {
    static KIT: OnceLock<Vec<Option<Decoded>>> = OnceLock::new();
    KIT.get_or_init(|| {
        KINDS
            .iter()
            .zip(MODELS)
            .map(|(&kind, bytes)| decode(bytes, set_back(kind)))
            .collect()
    })[index(kind)?]
    .as_ref()
}

/// A decoded model and, per mesh, which vertices take the owner's colour.
struct Decoded {
    model: Model,
    tribe: [Vec<bool>; 2],
    /// See `doorway`.
    door: Option<Vec2>,
    /// See `chimney`.
    chimney: Option<Vec3>,
}

/// A copy of `mesh` with the vertices flagged in `tribe` in the owner's colour.
fn painted(mesh: &MeshData, tribe: &[bool], owner: Owner) -> MeshData {
    let colour = tribe_color(owner).to_linear().to_f32_array();
    let mut out = mesh.clone();
    out.colors
        .iter_mut()
        .zip(tribe)
        .filter(|(_, t)| **t)
        .for_each(|(c, _)| *c = colour);
    out
}

/// How far back (+z, cells) a model is moved to stand in the middle of its footprint: the small hut's is made at the
/// front of it, the back left empty.
fn set_back(kind: BuildingKind) -> f32 {
    match kind {
        BuildingKind::Hut { size: 1 } => 0.44,
        _ => 0.0,
    }
}

/// Decode just our bundled contract, not an arbitrary scene loader. The whole model is moved `back`.
fn decode(bytes: &[u8], back: f32) -> Option<Decoded> {
    let glb = gltf::Gltf::from_slice(bytes).ok()?;
    let blob = glb.blob.as_deref()?;
    let read = |name, with: Option<&str>| -> Option<(MeshData, Vec<bool>)> {
        let mesh = glb.meshes().find(|m| m.name() == Some(name))?;
        let more = glb.meshes().find(|m| with == m.name() && with.is_some());
        let mut out = MeshData::default();
        let mut tribe = Vec::new();
        for primitive in mesh
            .primitives()
            .chain(more.iter().flat_map(|m| m.primitives()))
        {
            if primitive.mode() != gltf::mesh::Mode::Triangles {
                return None;
            }
            let reader = primitive.reader(|buffer| match buffer.source() {
                gltf::buffer::Source::Bin => Some(blob),
                _ => None,
            });
            let positions: Vec<_> = reader.read_positions()?.collect();
            let normals: Vec<_> = reader.read_normals()?.collect();
            let uvs: Vec<_> = reader.read_tex_coords(0)?.into_f32().collect();
            if positions.len() != normals.len() || positions.len() != uvs.len() {
                return None;
            }
            let material = primitive.material();
            let is_tribe = material.name() == Some("Tribe");
            let colour = material.pbr_metallic_roughness().base_color_factor();
            let indices: Vec<_> = reader
                .read_indices()
                .map(|i| i.into_u32().collect())
                .unwrap_or_else(|| (0..positions.len() as u32).collect());
            if indices.len() % 3 != 0 {
                return None;
            }
            // Authored in the game's frame like the original objects: drawn mirrored (`game_frame`).
            let drawn = |v: [f32; 3]| <[f32; 3]>::from(Vec3::from(GamePos(Vec3::from(v))));
            for tri in indices.as_chunks::<3>().0 {
                for i in mirrored([tri[0], tri[1], tri[2]]) {
                    out.indices.push(out.positions.len() as u32);
                    let [x, y, z] = *positions.get(i as usize)?;
                    out.positions.push(drawn([x, y, z + back]));
                    out.normals.push(drawn(*normals.get(i as usize)?));
                    out.uvs.push(*uvs.get(i as usize)?);
                    out.colors.push(colour);
                    tribe.push(is_tribe);
                }
            }
        }
        (!out.indices.is_empty()).then_some((out, tribe))
    };
    let (body, body_tribe) = read("Body", Some("Door"))?;
    let (scaffold, scaffold_tribe) = read("Scaffold", None)?;
    Some(Decoded {
        model: Model { body, scaffold },
        tribe: [body_tribe, scaffold_tribe],
        door: door_marker(&glb).map(|at| at + Vec2::new(0.0, back)),
        chimney: marker(&glb, "Chimney").map(|at| GamePos(at + Vec3::Z * back).into()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::construction::built_part;
    use bevy::math::Vec3;
    use game_core::tribes::TribeId;

    fn gray(values: &[u8]) -> Vec<u8> {
        values.iter().flat_map(|&v| [v, v, v, 255]).collect()
    }

    #[test]
    fn half_gray_keeps_flat_areas_and_averages_in_linear_light() {
        assert_eq!(half_gray(&gray(&[200; 16]), 4), gray(&[200; 4]));
        // Black and white average to linear mid-grey, sRGB 188, not the sRGB midpoint 128.
        assert_eq!(half_gray(&gray(&[0, 255, 0, 255]), 2), gray(&[188]));
        assert_eq!(
            half_gray(
                &gray(&[0, 0, 255, 255, 0, 0, 255, 255, 9, 9, 9, 9, 9, 9, 9, 9]),
                4
            ),
            gray(&[0, 255, 9, 9])
        );
    }

    #[test]
    fn flames_sit_on_the_firewarrior_huts_braziers() {
        let body = body(
            BuildingKind::FirewarriorTraining,
            Owner::Tribe(TribeId::Blue),
        )
        .unwrap();
        for [x, y, z] in flame_bases(BuildingKind::FirewarriorTraining) {
            let rim = body.positions.iter().filter(|p| {
                (p[1] - y).abs() < 1e-3 && ((p[0] - x).powi(2) + (p[2] - z).powi(2)).sqrt() < 0.3
            });
            assert!(rim.count() > 0, "a bowl top at {x}, {y}, {z}");
        }
        assert!(flame_bases(BuildingKind::WarriorTraining).is_empty());
    }

    #[test]
    fn a_door_marker_is_read_through_its_parents() {
        let model = |name: &str| {
            let json = format!(
                r#"{{"asset":{{"version":"2.0"}},"scenes":[{{"nodes":[0]}}],"nodes":[
                {{"name":"Root","translation":[0.1,0,0],"children":[1]}},
                {{"name":"{name}","translation":[0.3,0,-0.7]}}]}}"#
            );
            door_marker(&gltf::Gltf::from_slice(json.as_bytes()).unwrap())
        };
        let door = model("Door").unwrap();
        assert!(door.distance(Vec2::new(0.4, -0.7)) < 1e-6, "{door}");
        assert_eq!(model("Body"), None);
    }

    #[test]
    fn a_chimney_marker_keeps_its_height() {
        let json = r#"{"asset":{"version":"2.0"},"scenes":[{"nodes":[0]}],"nodes":[
            {"name":"Root","translation":[0.1,0.2,0],"children":[1]},
            {"name":"Chimney","translation":[0.3,1,-0.7]}]}"#;
        let glb = gltf::Gltf::from_slice(json.as_bytes()).unwrap();
        let at = marker(&glb, "Chimney").unwrap();
        assert!(at.distance(Vec3::new(0.4, 1.2, -0.7)) < 1e-6, "{at}");
        assert_eq!(marker(&glb, "Door"), None);
    }

    #[test]
    fn every_hut_marks_its_door_and_smokes_from_its_roof_not_its_flag() {
        let blue = Owner::Tribe(TribeId::Blue);
        for size in 1..=3 {
            let kind = BuildingKind::Hut { size };
            assert!(doorway(kind).is_some(), "size {size}");
            let at = chimney(kind).unwrap();
            let body = body(kind, blue).unwrap();
            let roof = body
                .positions
                .iter()
                .zip(&body.colors)
                .filter(|(_, c)| **c != tribe_color(blue).to_linear().to_f32_array())
                .map(|(p, _)| Vec3::from(*p));
            let near = roof.map(|p| p.distance(at)).fold(f32::MAX, f32::min);
            assert!(near < 0.1, "size {size}: {near} from the roof");
        }
        assert_eq!(chimney(BuildingKind::DrumTower), None);
    }

    #[test]
    fn a_door_of_its_own_mesh_is_where_its_middle_is() {
        let json = r#"{"asset":{"version":"2.0"},"scenes":[{"nodes":[0]}],
            "nodes":[{"name":"Door","mesh":0}],
            "meshes":[{"primitives":[{"attributes":{"POSITION":0}}]}],
            "buffers":[{"byteLength":36}],"bufferViews":[{"buffer":0,"byteLength":36}],
            "accessors":[{"bufferView":0,"componentType":5126,"count":3,"type":"VEC3",
                "min":[-0.3,0,-0.9],"max":[0.5,0.7,-0.7]}]}"#;
        let door = door_marker(&gltf::Gltf::from_slice(json.as_bytes()).unwrap()).unwrap();
        assert!(door.distance(Vec2::new(0.1, -0.8)) < 1e-6, "{door}");
    }

    #[test]
    fn the_small_hut_stands_in_the_middle_of_its_footprint() {
        let kind = BuildingKind::Hut { size: 1 };
        for mesh in [body(kind, Owner::Wild), scaffold(kind, Owner::Wild)] {
            let at = mesh.unwrap().positions.into_iter().map(Vec3::from);
            let (min, max) = at.fold((Vec3::MAX, Vec3::MIN), |(a, b), p| (a.min(p), b.max(p)));
            let middle = (min + max) / 2.0;
            assert!(middle.x.abs() < 0.1 && middle.z.abs() < 0.1, "{middle}");
        }
    }

    #[test]
    fn a_marked_doorway_is_on_the_door_side_of_the_footprint() {
        for kind in KINDS {
            let Some(door) = doorway(kind) else { continue };
            let f = kind.footprint();
            let at = |v: i32| v as f32 / 512.0;
            assert!(
                (door.x - at(f.offset.0)).abs() < at(f.half.0),
                "{kind:?}: x {door}"
            );
            // On the -z half, no further out than the eaves may go.
            let out = at(f.offset.1) - door.y;
            assert!(
                (0.0..=at(f.half.1) + 0.12).contains(&out),
                "{kind:?}: z {door}"
            );
        }
    }

    #[test]
    fn kit_covers_named_kinds_with_valid_geometry_and_footprints() {
        for id in 1..=19 {
            let kind = BuildingKind::from_model(id);
            assert_eq!(
                index(kind).is_none(),
                matches!(kind, BuildingKind::Other(_)),
                "{kind:?}"
            );
        }
        assert_eq!(
            index(BuildingKind::Hut { size: 7 }),
            index(BuildingKind::Hut { size: 3 })
        );
        for kind in KINDS {
            let model = Model {
                body: body(kind, Owner::Tribe(TribeId::Blue))
                    .expect("named building must have a valid GLB"),
                scaffold: scaffold(kind, Owner::Tribe(TribeId::Blue)).unwrap(),
            };
            for mesh in [&model.body, &model.scaffold] {
                assert_eq!(mesh.positions.len(), mesh.normals.len());
                assert_eq!(mesh.positions.len(), mesh.colors.len());
                assert_eq!(mesh.positions.len(), mesh.uvs.len());
                assert!(mesh.positions.iter().flatten().all(|v| v.is_finite()));
                assert!(
                    mesh.uvs
                        .iter()
                        .flatten()
                        .all(|v| v.is_finite() && (0.0..=1.0).contains(v))
                );
                for tri in mesh.indices.as_chunks::<3>().0.iter() {
                    let [a, b, c] = [0, 1, 2].map(|k| Vec3::from(mesh.positions[tri[k] as usize]));
                    let normal = Vec3::from(mesh.normals[tri[0] as usize]);
                    assert!((normal.length() - 1.0).abs() < 1e-5);
                    assert!(
                        (b - a).cross(c - a).dot(normal) > 1e-8,
                        "{kind:?}: degenerate or reversed triangle"
                    );
                }
            }
            let f = kind.footprint();
            for &drawn in &model.body.positions {
                let [x, y, z] = GamePos::from_render(Vec3::from(drawn)).0.to_array();
                // Eaves/posts get 0.12 cell of visual allowance. Boat piers intentionally
                // extend beyond the land footprint on +Z into the launch channel.
                assert!((-0.04..3.0).contains(&y), "{kind:?}: vertical bounds {y}");
                assert!(
                    (x - f.offset.0 as f32 / 512.0).abs() <= f.half.0 as f32 / 512.0 + 0.12,
                    "{kind:?}: x {x}"
                );
                if kind == BuildingKind::BoatHut && z > 0.7 {
                    assert!(z <= 2.1);
                } else {
                    assert!(
                        (z - f.offset.1 as f32 / 512.0).abs() <= f.half.1 as f32 / 512.0 + 0.12,
                        "{kind:?}: z {z}"
                    );
                }
            }
        }
    }

    #[test]
    fn construction_preserves_colours_and_grows_for_every_wood_piece() {
        for kind in game_core::build_book::BUILDABLE {
            let full = body(kind, Owner::Tribe(TribeId::Blue)).unwrap();
            let cost = kind.default_wood_cost();
            assert!(built_part(&full, 0, cost).indices.is_empty());
            let mut last = 0;
            for used in 1..=cost {
                let part = built_part(&full, used, cost);
                assert!(part.indices.len() > last);
                assert_eq!(part.colors.len(), part.positions.len());
                for ((p, c), uv) in part.positions.iter().zip(&part.colors).zip(&part.uvs) {
                    assert!(
                        full.positions
                            .iter()
                            .zip(&full.colors)
                            .zip(&full.uvs)
                            .any(|((fp, fc), fuv)| p == fp && c == fc && uv == fuv)
                    );
                }
                last = part.indices.len();
            }
            assert_eq!(last, full.indices.len());
        }
    }

    #[test]
    fn only_tribe_material_changes_between_owners() {
        let blue_owner = Owner::Tribe(TribeId::Blue);
        for kind in game_core::build_book::BUILDABLE {
            let blue = body(kind, blue_owner).unwrap();
            for owner in [
                Owner::Tribe(TribeId::Red),
                Owner::Tribe(TribeId::Yellow),
                Owner::Tribe(TribeId::Green),
                Owner::Wild,
            ] {
                let other = body(kind, owner).unwrap();
                assert_eq!(blue.positions, other.positions);
                assert_eq!(blue.uvs, other.uvs);
                let changed: Vec<_> = blue
                    .colors
                    .iter()
                    .zip(&other.colors)
                    .filter(|(a, b)| a != b)
                    .collect();
                assert!(!changed.is_empty() && changed.len() < blue.colors.len());
                assert!(changed.iter().all(|(a, b)| **a
                    == tribe_color(blue_owner).to_linear().to_f32_array()
                    && **b == tribe_color(owner).to_linear().to_f32_array()));
            }
            assert_eq!(
                body(kind, blue_owner).unwrap(),
                blue,
                "painting an owner leaves the cached model untouched"
            );
        }
    }

    #[test]
    fn glbs_link_the_shared_atlas_and_uvs_stay_inside_material_gutters() {
        for bytes in MODELS {
            let glb = gltf::Gltf::from_slice(bytes).unwrap();
            let blob = glb.blob.as_deref().unwrap();
            for mesh in glb.meshes() {
                for primitive in mesh.primitives() {
                    let mat = primitive.material();
                    let tile = mat.index().unwrap();
                    let texture = mat.pbr_metallic_roughness().base_color_texture().unwrap();
                    assert_eq!(texture.tex_coord(), 0);
                    let gltf::image::Source::Uri { uri, mime_type } =
                        texture.texture().source().source()
                    else {
                        panic!("atlas must be linked, not embedded")
                    };
                    assert_eq!((uri, mime_type), ("surfaces.png", Some("image/png")));
                    let reader = primitive.reader(|_| Some(blob));
                    let uvs: Vec<_> = reader.read_tex_coords(0).unwrap().into_f32().collect();
                    for [u, v] in &uvs {
                        let x = u * 512.0 - (tile % 4 * 128) as f32;
                        let y = v * 512.0 - (tile / 4 * 128) as f32;
                        assert!(
                            (8.49..=119.51).contains(&x) && (8.49..=119.51).contains(&y),
                            "UV outside its material tile"
                        );
                    }
                    for tri in uvs.as_chunks::<3>().0.iter() {
                        let a = bevy::math::Vec2::from(tri[1]) - bevy::math::Vec2::from(tri[0]);
                        let b = bevy::math::Vec2::from(tri[2]) - bevy::math::Vec2::from(tri[0]);
                        assert!(
                            (a.x * b.y - a.y * b.x).abs() > 1e-10,
                            "collapsed UV triangle"
                        );
                    }
                }
            }
        }
        let image = surface_image();
        assert_eq!(image.texture_descriptor.mip_level_count, 5);
        let data = image.data.unwrap();
        assert_eq!(
            data.len(),
            [512, 256, 128, 64, 32]
                .into_iter()
                .map(|n| n * n * 4)
                .sum::<usize>()
        );
        assert!(
            data.as_chunks::<4>()
                .0
                .iter()
                .all(|p| p[0] == p[1] && p[1] == p[2] && p[3] == 255),
            "neutral opaque detail preserves tribe hue"
        );
        // The unused bottom-right tile is plain white at every level.
        let mut start = 0;
        for side in [512, 256, 128, 64, 32] {
            assert_eq!(data[start + ((side - 1) * side + side - 1) * 4], 255);
            start += side * side * 4;
        }
    }
}
