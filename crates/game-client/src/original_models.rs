//! Original 3D objects (`pop3_format::ObjectBank`) as Bevy meshes, textured from the theme's
//! `bl320` atlas. Only used when the original files are present (never with `--no-original`).

use crate::game_frame::{GamePos, mirrored};
use bevy::asset::RenderAssetUsages;
use bevy::image::{ImageFilterMode, ImageSampler, ImageSamplerDescriptor};
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use pop3_format::catalog::tribe_tile;
use pop3_format::objects::{ATLAS_HEIGHT, ATLAS_WIDTH, TILE};
use pop3_format::{Atlas, Object, ObjectBank};
use std::path::Path;

/// Rows appended under the atlas holding the 256 palette colours, for untextured faces.
const PALETTE_ROWS: usize = 8;
pub const IMAGE_HEIGHT: usize = ATLAS_HEIGHT + PALETTE_ROWS;

/// Bank 0 of the original objects, loaded once when original files are allowed.
#[derive(Resource, Default)]
pub struct OriginalObjects(pub Option<ObjectBank>);

impl OriginalObjects {
    pub fn load(objects_dir: &Path) -> Self {
        OriginalObjects(
            ObjectBank::load(objects_dir, 0)
                .map_err(|e| warn!("objects {}: {e}", objects_dir.display()))
                .ok(),
        )
    }
}

#[derive(Clone, Default, Debug, PartialEq)]
pub struct MeshData {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub uvs: Vec<[f32; 2]>,
    pub indices: Vec<u32>,
    /// Optional linear vertex colours (generated building materials). Empty for textured meshes.
    pub colors: Vec<[f32; 4]>,
}

/// Flat-shaded triangles (quads split 0-1-2, 0-2-3), in cells (1 cell = 512 units), drawn mirrored like the
/// world (`game_frame`: the objects are in the game's left-handed frame), with the
/// tribe-coloured tiles of `tribe` (objects are stored in blue).
pub fn object_mesh(obj: &Object, tribe: game_core::tribes::TribeId) -> MeshData {
    faces_mesh(obj, tribe, obj.faces.iter().map(|f| (f, false)))
}

/// A building's object at construction stage `stage` (0-3, `construction_stage`), as the original draws it
/// (rev/buildings.md "Drawing a building by stage" [exe]): only the faces whose stage byte shows them then,
/// those marked wood in plain wood (`WOOD_TILE`, the whole tile) instead of their own texture.
pub fn staged_object_mesh(obj: &Object, tribe: game_core::tribes::TribeId, stage: u8) -> MeshData {
    faces_mesh(
        obj,
        tribe,
        obj.faces
            .iter()
            .filter_map(|f| f.at_stage(stage).map(|wood| (f, wood))),
    )
}

/// The atlas tile of plain dark wood a building under construction shows its frame in [exe].
pub const WOOD_TILE: u16 = 250;

/// A whole tile's corners, 16.16 texels, for a face drawn in `WOOD_TILE`.
const WHOLE_TILE: [(i32, i32); 4] = [(0, 0), (32 << 16, 0), (32 << 16, 32 << 16), (0, 32 << 16)];

fn faces_mesh<'a>(
    obj: &Object,
    tribe: game_core::tribes::TribeId,
    faces: impl Iterator<Item = (&'a pop3_format::Face, bool)>,
) -> MeshData {
    let scale = obj.cells_per_unit();
    let mut m = MeshData::default();
    for (face, wood) in faces {
        let corners: Vec<([f32; 3], [f32; 2])> = face
            .points
            .iter()
            .zip(&face.uv)
            .enumerate()
            .map(|(k, (&i, &uv))| {
                let p = obj.points[i as usize];
                let at = GamePos(Vec3::new(p[0] as f32, p[1] as f32, p[2] as f32) * scale);
                let uv = match wood {
                    true => face_uv(Some(WOOD_TILE), 0, WHOLE_TILE[k % 4]),
                    false => face_uv(
                        face.tile.map(|t| tribe_tile(t, tribe.as_u8())),
                        face.colour,
                        uv,
                    ),
                };
                (Vec3::from(at).into(), uv)
            })
            .collect();
        for tri in [mirrored([0, 1, 2]), mirrored([0, 2, 3])]
            .iter()
            .take(corners.len() - 2)
        {
            let [a, b, c] = tri.map(|k| corners[k as usize].0);
            let n = (Vec3::from(b) - Vec3::from(a))
                .cross(Vec3::from(c) - Vec3::from(a))
                .normalize_or(Vec3::Y);
            for &k in tri {
                m.indices.push(m.positions.len() as u32);
                m.positions.push(corners[k as usize].0);
                m.normals.push(n.into());
                m.uvs.push(corners[k as usize].1);
            }
        }
    }
    m
}

/// `obj` without its blended faces (the flames, drawn by `flame`).
pub fn solid_part(obj: &Object) -> Object {
    Object {
        points: obj.points.clone(),
        faces: obj
            .faces
            .iter()
            .filter(|f| !f.is_alpha())
            .cloned()
            .collect(),
        scale: obj.scale,
    }
}

/// Normalised UV in the atlas image (atlas + palette rows); flat faces sample their palette texel.
pub fn face_uv(tile: Option<u16>, colour: u8, (u, v): (i32, i32)) -> [f32; 2] {
    let (w, h) = (ATLAS_WIDTH as f32, IMAGE_HEIGHT as f32);
    match tile {
        Some(t) => {
            let (tx, ty) = Atlas::tile_origin(t);
            let texel = |c: i32| (c as f32 / 65536.0).clamp(0.5, TILE as f32 - 0.5);
            [(tx as f32 + texel(u)) / w, (ty as f32 + texel(v)) / h]
        }
        None => [
            (colour as f32 + 0.5) / w,
            (ATLAS_HEIGHT as f32 + PALETTE_ROWS as f32 / 2.0) / h,
        ],
    }
}

/// RGBA pixels of the atlas followed by the palette rows. Texels of index 0 are see-through, as in
/// the game (palm leaves, cut-out shapes): only materials with an alpha mask show it; the palette
/// rows (flat colours) stay opaque.
pub fn atlas_rgba(atlas: &Atlas, palette: &[[u8; 3]]) -> Vec<u8> {
    let rgba = |i: u8| {
        let c = palette.get(i as usize).copied().unwrap_or([255, 0, 255]);
        [c[0], c[1], c[2], 255]
    };
    let palette_row = (0..=255u8).flat_map(rgba);
    atlas
        .pixels
        .iter()
        .flat_map(|&i| if i == 0 { [0; 4] } else { rgba(i) })
        .chain(std::iter::repeat_n(palette_row, PALETTE_ROWS).flatten())
        .collect()
}

pub fn to_mesh(data: MeshData) -> Mesh {
    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, data.positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, data.normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, data.uvs)
    .with_inserted_indices(Indices::U32(data.indices));
    if !data.colors.is_empty() {
        mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, data.colors);
    }
    mesh
}

pub fn atlas_image(atlas: &Atlas, palette: &[[u8; 3]]) -> Image {
    let mut image = Image::new(
        Extent3d {
            width: ATLAS_WIDTH as u32,
            height: IMAGE_HEIGHT as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        atlas_rgba(atlas, palette),
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    );
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        mag_filter: ImageFilterMode::Nearest,
        min_filter: ImageFilterMode::Nearest,
        ..default()
    });
    image
}

#[cfg(test)]
mod tests {
    use super::*;
    use pop3_format::Face;

    fn quad() -> Object {
        Object {
            points: vec![[0, 0, 0], [512, 0, 0], [512, 512, 0], [0, 512, 0]],
            faces: vec![Face {
                tile: Some(9),
                colour: 0,
                points: vec![0, 1, 2, 3],
                uv: vec![(0, 0); 4],
                flags: 0,
                stages: 0,
            }],
            scale: 0,
        }
    }

    #[test]
    fn a_model_is_drawn_at_its_own_scale() {
        let height = |scale| {
            object_mesh(
                &Object { scale, ..quad() },
                game_core::tribes::TribeId::Blue,
            )
            .positions
            .iter()
            .map(|p| p[1])
            .fold(f32::MIN, f32::max)
        };
        assert_eq!(height(0), 1.0, "no scale: 512 units a cell");
        assert_eq!(height(160), 1.25, "a building's: 1.25 times");
    }

    #[test]
    fn solid_part_leaves_out_the_blended_faces() {
        let mut obj = quad();
        obj.faces.push(Face {
            flags: pop3_format::objects::FACE_ALPHA,
            ..obj.faces[0].clone()
        });
        let solid = solid_part(&obj);
        assert_eq!((solid.faces.len(), solid.points.len()), (1, 4));
        assert!(!solid.faces[0].is_alpha());
    }

    #[test]
    fn quad_becomes_two_triangles_in_cells() {
        let m = object_mesh(&quad(), game_core::tribes::TribeId::Blue);
        assert_eq!(m.indices.len(), 6);
        assert_eq!(
            m.positions[1],
            [1.0, 1.0, 0.0],
            "corners 0, 2, 1: the front kept once mirrored"
        );
        assert_eq!(
            m.normals[0],
            [0.0, 0.0, -1.0],
            "facing the game's +z, drawn towards -z"
        );
    }

    #[test]
    fn tribe_recolours_blue_tiles() {
        let mut obj = quad();
        obj.faces[0].tile = Some(226);
        let (blue, red) = (
            object_mesh(&obj, game_core::tribes::TribeId::Blue),
            object_mesh(&obj, game_core::tribes::TribeId::Red),
        );
        assert_eq!(
            red.uvs[0][0] - blue.uvs[0][0],
            32.0 / 256.0,
            "next tile to the right"
        );
    }

    #[test]
    fn uvs_point_into_tile_or_palette_row() {
        let [u, v] = face_uv(Some(9), 0, (16 << 16, 40 << 16));
        assert_eq!(u * 256.0, 48.0);
        assert_eq!(v * IMAGE_HEIGHT as f32, 63.5, "clamped inside the tile");
        let [u, v] = face_uv(None, 7, (0, 0));
        assert_eq!(u * 256.0, 7.5);
        assert!(v * IMAGE_HEIGHT as f32 > ATLAS_HEIGHT as f32);
    }

    #[test]
    fn atlas_rgba_appends_palette() {
        let atlas = Atlas {
            pixels: vec![1; ATLAS_WIDTH * ATLAS_HEIGHT],
        };
        let mut pal = vec![[0u8; 3]; 256];
        pal[1] = [10, 20, 30];
        let px = atlas_rgba(&atlas, &pal);
        assert_eq!(px.len(), ATLAS_WIDTH * IMAGE_HEIGHT * 4);
        assert_eq!(&px[..4], &[10, 20, 30, 255]);
        let row = ATLAS_HEIGHT * ATLAS_WIDTH * 4;
        assert_eq!(&px[row + 4..row + 8], &[10, 20, 30, 255]);
    }

    #[test]
    fn index_0_texels_are_see_through_but_not_flat_colour_0() {
        let mut atlas = Atlas {
            pixels: vec![1; ATLAS_WIDTH * ATLAS_HEIGHT],
        };
        atlas.pixels[0] = 0;
        let px = atlas_rgba(&atlas, &vec![[5u8; 3]; 256]);
        assert_eq!(&px[..4], &[0, 0, 0, 0]);
        let row = ATLAS_HEIGHT * ATLAS_WIDTH * 4;
        assert_eq!(&px[row..row + 4], &[5, 5, 5, 255], "palette row: opaque");
    }
}
