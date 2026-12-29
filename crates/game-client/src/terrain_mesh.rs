//! The camera-centred terrain grid, in render space (`game_frame`: the game's z drawn mirrored).
//!
//! The mesh is flat and never changes. `ground.wesl` gives each point the height of the map's cell it stands over
//! (`Heights`, a texture) and bends it down with `y = height - k * (dx² + dz²)`, which makes the flat torus look like
//! a small planet. The render origin is the camera's focus: `placed` says where the grid stands around it.

use crate::game_frame::{GamePos, mirrored};
use bevy::math::{Vec2, Vec3};
use bevy::mesh::MeshTag;
use game_core::terrain::{DirtyRect, Heightmap};

#[derive(Clone, Copy, Debug)]
pub struct CurveParams {
    /// Cells drawn on each side of the focus.
    pub radius: i32,
    pub height_scale: f32,
    pub curvature: f32,
}

/// Height units per render unit at relief x1: the original's, 1024 = 4 cells (rev/camera.md "Landscape
/// projection").
pub const BASE_HEIGHT_SCALE: f32 = 1.0 / 256.0;
/// Default relief: the original's.
pub const DEFAULT_RELIEF: f32 = 1.0;
/// Default planet bend (`drop = curvature * distance²`): the original's 0.01097 per cell².
pub const DEFAULT_CURVATURE: f32 = 0.011;

impl Default for CurveParams {
    fn default() -> Self {
        CurveParams {
            radius: 64,
            height_scale: BASE_HEIGHT_SCALE * DEFAULT_RELIEF,
            curvature: DEFAULT_CURVATURE,
        }
    }
}

impl CurveParams {
    /// Relief multiplier relative to the original height ratio.
    pub fn relief(&self) -> f32 {
        self.height_scale / BASE_HEIGHT_SCALE
    }

    pub fn with_relief(self, relief: f32) -> Self {
        CurveParams {
            height_scale: BASE_HEIGHT_SCALE * relief,
            ..self
        }
    }
}

/// The grid's points, `radius` cells on each side of the one at its middle, clipped to a disc.
pub struct Grid {
    pub positions: Vec<[f32; 3]>,
    /// Each point's cell, from the grid's middle.
    pub cells: Vec<[f32; 2]>,
    pub indices: Vec<u32>,
}

pub fn drop_at(params: &CurveParams, dx: f32, dz: f32) -> f32 {
    params.curvature * (dx * dx + dz * dz)
}

pub fn grid(radius: i32) -> Grid {
    let r = radius;
    let n = (2 * r + 1) as usize;
    let cells: Vec<[f32; 2]> = (-r..=r)
        .flat_map(|j| (-r..=r).map(move |i| [i as f32, j as f32]))
        .collect();
    let positions = cells
        .iter()
        .map(|&[x, z]| Vec3::from(GamePos::ground(x, 0.0, z)).into())
        .collect();
    let mut indices = Vec::new();
    for j in 0..n - 1 {
        for i in 0..n - 1 {
            let (cx, cz) = (i as f32 + 0.5 - r as f32, j as f32 + 0.5 - r as f32);
            if cx * cx + cz * cz > (r * r) as f32 {
                continue;
            }
            let a = (j * n + i) as u32;
            let (b, c, d) = (a + 1, a + n as u32, a + n as u32 + 1);
            indices.extend(mirrored([a, c, b]).into_iter().chain(mirrored([b, c, d])));
        }
    }
    Grid {
        positions,
        cells,
        indices,
    }
}

/// Where the grid stands with the camera on `focus` of a map of `size` cells: its middle's place from the render origin,
/// and that point's cell (x in the low 16 bits, z in the high ones), as `ground.wesl` reads it.
pub fn placed(focus: Vec2, size: usize) -> (Vec3, MeshTag) {
    let cell = focus.floor();
    let from = cell - focus;
    let [x, z] = [cell.x, cell.y].map(|c| (c as i32).rem_euclid(size as i32) as u32);
    (
        GamePos::ground(from.x, 0.0, from.y).into(),
        MeshTag::new(x | z << 16),
    )
}

/// The ground's drawn height at each cell's corner, row by row, height units.
pub fn heights(map: &Heightmap) -> Vec<f32> {
    let size = map.size() as i32;
    (0..size)
        .flat_map(|z| (0..size).map(move |x| map.get(x, z) as f32))
        .collect()
}

/// Draws the cells of `dirty` again in `heights`: `glide = Some((prev, alpha))` as the blend between `prev`'s heights (the
/// map before the turn that changed them) and `map`'s own, at `alpha` (`SimClock`'s fraction of the turn): there are 12
/// turns a second and about 60 frames, so a volcano's rise would otherwise jump every ~5 frames.
pub fn touch_heights(
    heights: &mut [f32],
    map: &Heightmap,
    dirty: &[DirtyRect],
    glide: Option<(&Heightmap, f32)>,
) {
    let size = map.size() as i32;
    for rect in dirty {
        for z in rect.min.1..=rect.max.1 {
            for x in rect.min.0..=rect.max.0 {
                let now = map.get(x, z) as f32;
                let drawn = glide.map_or(now, |(prev, alpha)| {
                    let before = prev.get(x, z) as f32;
                    before + (now - before) * alpha.clamp(0.0, 1.0)
                });
                heights[(z.rem_euclid(size) * size + x.rem_euclid(size)) as usize] = drawn;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_grid_is_a_disc_facing_up() {
        let g = grid(4);
        assert_eq!(g.positions.len(), 81);
        assert_eq!(g.positions[40], [0.0, 0.0, 0.0]);
        assert_eq!(g.cells[0], [-4.0, -4.0]);
        assert_eq!(
            g.positions[0],
            [-4.0, 0.0, 4.0],
            "the game's z drawn mirrored"
        );
        assert!(g.indices.len() < 8 * 8 * 6, "its corners are cut");
        for t in g.indices.chunks(3) {
            let [a, b, c] = [t[0], t[1], t[2]].map(|i| Vec3::from(g.positions[i as usize]));
            assert!((b - a).cross(c - a).y > 0.0);
        }
    }

    #[test]
    fn the_grid_keeps_to_whole_cells_around_the_focus() {
        let (at, tag) = placed(Vec2::new(10.25, 127.5), 128);
        assert_eq!(at, Vec3::from(GamePos::ground(-0.25, 0.0, -0.5)));
        assert_eq!(tag, MeshTag::new(10 | 127 << 16));
        let (_, tag) = placed(Vec2::new(-0.5, 128.0), 128);
        assert_eq!(tag, MeshTag::new(127), "round the world");
    }

    #[test]
    fn default_relief_is_twice_the_original_ratio() {
        assert_eq!(CurveParams::default().relief(), DEFAULT_RELIEF);
        assert_eq!(
            CurveParams::default().with_relief(1.0).height_scale,
            BASE_HEIGHT_SCALE
        );
    }

    fn rect(min: (i32, i32), max: (i32, i32)) -> DirtyRect {
        DirtyRect { min, max }
    }

    #[test]
    fn a_change_glides_from_the_height_before_it() {
        let before = Heightmap::new(16);
        let mut now = before.clone();
        now.set(3, 4, 200);
        now.set(0, 15, 100);
        let mut drawn = heights(&before);
        let changed = [rect((3, 4), (3, 4)), rect((16, -1), (16, -1))];
        touch_heights(&mut drawn, &now, &changed, Some((&before, 0.25)));
        assert_eq!((drawn[4 * 16 + 3], drawn[15 * 16]), (50.0, 25.0));
        assert_eq!(drawn.iter().filter(|&&h| h != 0.0).count(), 2);
        touch_heights(&mut drawn, &now, &changed, Some((&before, 1.0)));
        assert_eq!(drawn, heights(&now));
        touch_heights(&mut drawn, &before, &changed, None);
        assert_eq!(drawn, heights(&before));
    }
}
