//! Flat-shaded solids our own models are put together from (`totem_kit`, `vehicle_kit`, `angel_kit`): boxes and columns with their
//! colours in the vertices, so that a whole model is one mesh with one plain material.

use bevy::prelude::*;

/// A colour as painted (sRGB).
pub type Rgb = [f32; 3];

#[derive(Clone, Copy, Debug)]
pub enum Solid {
    /// Width, height, depth.
    Box(f32, f32, f32),
    /// Sides, radius at the foot, at the top, height.
    Column(u32, f32, f32, f32),
}

/// One solid: its middle and turn (Euler, degrees), cells; its front is towards +z, turned about in
/// the end. `group`: what it moves with, the model's own matter.
#[derive(Clone, Copy, Debug)]
pub struct Part<G> {
    pub group: G,
    pub solid: Solid,
    pub at: Vec3,
    pub turn: Vec3,
    pub colour: Rgb,
}

pub const STONE: Rgb = [0.50, 0.48, 0.44];
pub const PALE: Rgb = [0.64, 0.61, 0.54];
pub const DARK: Rgb = [0.30, 0.29, 0.28];
pub const HOLLOW: Rgb = [0.10, 0.09, 0.09];
pub const WOOD: Rgb = [0.40, 0.25, 0.14];
pub const PALE_WOOD: Rgb = [0.58, 0.40, 0.23];
pub const RED: Rgb = [0.62, 0.17, 0.12];
pub const TEAL: Rgb = [0.13, 0.42, 0.42];
pub const GOLD: Rgb = [0.88, 0.63, 0.18];
pub const BONE: Rgb = [0.86, 0.82, 0.70];

/// `colour` as a solid's.
pub fn paint(colour: Color) -> Rgb {
    let c = colour.to_srgba();
    [c.red, c.green, c.blue]
}

pub fn part<G>(group: G, solid: Solid, at: [f32; 3], colour: Rgb) -> Part<G> {
    Part {
        group,
        solid,
        at: at.into(),
        turn: Vec3::ZERO,
        colour,
    }
}

/// `p` turned by these angles (degrees) about its own middle.
pub fn turned<G>(p: Part<G>, x: f32, y: f32, z: f32) -> Part<G> {
    Part {
        turn: Vec3::new(x, y, z),
        ..p
    }
}

/// `p` and its mirror across the middle (x).
pub fn pair<G: Copy>(p: Part<G>) -> [Part<G>; 2] {
    let mut q = p;
    q.at.x = -q.at.x;
    q.turn.y = -q.turn.y;
    q.turn.z = -q.turn.z;
    [p, q]
}

/// The solid alone, its colour in its vertices.
pub fn mesh_of<G>(p: &Part<G>) -> Mesh {
    let mesh = match p.solid {
        Solid::Box(w, h, d) => Cuboid::new(w, h, d).mesh().build(),
        Solid::Column(sides, foot, top, height) => ConicalFrustum {
            radius_top: top,
            radius_bottom: foot,
            height,
        }
        .mesh()
        .resolution(sides)
        .build(),
    };
    let turn = p.turn * std::f32::consts::PI / 180.0;
    let mesh = mesh
        .with_duplicated_vertices()
        .with_computed_flat_normals()
        .transformed_by(Transform {
            translation: p.at,
            rotation: Quat::from_euler(EulerRot::YXZ, turn.y, turn.x, turn.z),
            scale: Vec3::ONE,
        })
        // Towards the camera a new map starts with.
        .rotated_by(Quat::from_rotation_y(std::f32::consts::PI));
    let linear = Color::srgb_from_array(p.colour).to_linear().to_f32_array();
    let colours = vec![linear; mesh.count_vertices()];
    mesh.with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colours)
}

/// All of `parts` in one mesh.
pub fn merged<G>(parts: &[Part<G>]) -> Option<Mesh> {
    let mut meshes = parts.iter().map(mesh_of);
    let mut all = meshes.next()?;
    meshes.for_each(|m| all.merge(&m).expect("the same attributes"));
    Some(all)
}

/// The height of its highest point.
pub fn highest(mesh: &Mesh) -> Option<f32> {
    let points = mesh.attribute(Mesh::ATTRIBUTE_POSITION)?.as_float3()?;
    points.iter().map(|p| p[1]).reduce(f32::max)
}
