//! Footprints (rev/terrain.md "Terrain shading, footprints, sky and water scroll" [exe]): whoever walks on land leaves
//! marks that lighten the ground, a small blot each turn, kept until `MARKS` newer ones have been made. Drawn only, from where the
//! simulation has people walk: a loaded or rejoined game starts without any.
//!
//! The marks are counted per texel of a map-wide texture (`ground.wesl` lightens the land by it), far too large to send
//! again each turn: only the cells walked on are, written straight into the texture in the render world.

use crate::ground_material::{GroundMaterial, marks_image};
use crate::units::SimClock;
use crate::world::{CurrentMap, TerrainMaterial};
use bevy::platform::collections::{HashMap, HashSet};
use bevy::prelude::*;
use bevy::render::render_asset::RenderAssets;
use bevy::render::render_resource::{Extent3d, Origin3d, TexelCopyBufferLayout, TextureAspect};
use bevy::render::renderer::RenderQueue;
use bevy::render::texture::GpuImage;
use bevy::render::{Extract, ExtractSchedule, Render, RenderApp, RenderSystems};
use game_core::map::GameMap;
use game_core::unit::{Action, Unit, UnitId, UnitKind, torus_delta};
use pop3_format::WORLD_UNITS_PER_CELL;
use pop3_format::level::MAP_SIZE;
use std::collections::VecDeque;

/// Texels across a cell.
pub const TEXELS: usize = 32;
/// Texels across the map.
pub const SIDE: usize = MAP_SIZE * TEXELS;
/// World units across a texel.
const TEXEL_UNITS: usize = WORLD_UNITS_PER_CELL as usize / TEXELS;
/// The most marks kept, the oldest forgotten first, and the most on one cell.
const MARKS: usize = 65_536;
const CELL_MARKS: u16 = 1500;
/// Fade levels a mark adds to its texel, and the most a texel gets.
const MARK_LEVELS: u8 = 3;
const MAX_LEVELS: u8 = 12;
/// The marks left at once, in texels from the walker: a square, 16 units on by -x, -z and +x in turn [exe].
const BLOT: [(i32, i32); 4] = [(0, 0), (-1, 0), (-1, -1), (0, -1)];
/// The original marks on every drawn frame, at a place that changes once a turn: this many times a turn [ours: its frame
/// rate is not in the docs, 30 a second would be 2 or 3].
const TIMES: usize = 2;
/// Someone further than this from where it was a turn ago (world units) was moved, not walking.
const JUMP: f32 = 512.0;

/// The marks on the ground.
#[derive(Default)]
struct Marks {
    /// Marks per texel, row by row; empty until the first.
    count: Vec<u8>,
    per_cell: Vec<u16>,
    /// The texel of each mark, oldest first.
    order: VecDeque<u32>,
    /// Cells changed since last sent.
    changed: HashSet<usize>,
}

impl Marks {
    /// The cell texel `t` is on.
    fn cell(t: usize) -> usize {
        t / SIDE / TEXELS * MAP_SIZE + t % SIDE / TEXELS
    }

    fn mark(&mut self, (x, z): (i32, i32)) {
        if self.count.is_empty() {
            self.count = vec![0; SIDE * SIDE];
            self.per_cell = vec![0; MAP_SIZE * MAP_SIZE];
        }
        let side = SIDE as i32;
        let t = z.rem_euclid(side) as usize * SIDE + x.rem_euclid(side) as usize;
        let cell = Self::cell(t);
        if self.per_cell[cell] >= CELL_MARKS || self.count[t] == u8::MAX {
            return;
        }
        if self.order.len() >= MARKS
            && let Some(old) = self.order.pop_front()
        {
            let (old, was) = (old as usize, Self::cell(old as usize));
            self.count[old] -= 1;
            self.per_cell[was] -= 1;
            self.changed.insert(was);
        }
        self.count[t] += 1;
        self.per_cell[cell] += 1;
        self.order.push_back(t as u32);
        self.changed.insert(cell);
    }

    /// A turn's marks of a walker at a world point.
    fn tread(&mut self, (x, z): (u16, u16)) {
        let at = |c: u16| (c as usize / TEXEL_UNITS) as i32;
        for (dx, dz) in BLOT.into_iter().cycle().take(BLOT.len() * TIMES) {
            self.mark((at(x) + dx, at(z) + dz));
        }
    }

    /// Everything wiped, for another game.
    fn clear(&mut self) {
        for t in self.order.drain(..) {
            self.count[t as usize] = 0;
            self.changed.insert(Self::cell(t as usize));
        }
        self.per_cell.fill(0);
    }

    /// The fade levels of a cell's texels, row by row.
    fn tile(&self, cell: usize) -> Vec<u8> {
        let (x, z) = (cell % MAP_SIZE * TEXELS, cell / MAP_SIZE * TEXELS);
        (z..z + TEXELS)
            .flat_map(|z| &self.count[z * SIDE + x..z * SIDE + x + TEXELS])
            .map(|n| n.saturating_mul(MARK_LEVELS).min(MAX_LEVELS))
            .collect()
    }
}

/// Where someone was at each of the last `turns` turns, now at `to` and `from` before them, as if at an even pace; nothing
/// for who stood still or was moved.
fn trail(from: (u16, u16), to: (u16, u16), turns: u32) -> Vec<(u16, u16)> {
    let way = Vec2::new(
        torus_delta(from.0, to.0) as f32,
        torus_delta(from.1, to.1) as f32,
    );
    if way == Vec2::ZERO || way.length() > JUMP * turns as f32 {
        return Vec::new();
    }
    (1..=turns)
        .map(|k| {
            let by = way * k as f32 / turns as f32;
            (
                from.0.wrapping_add_signed(by.x.round() as i16),
                from.1.wrapping_add_signed(by.y.round() as i16),
            )
        })
        .collect()
}

/// Whether `u` leaves a trail as it moves: on its feet on land, not a shaman nor running from bees, whose animations
/// leave none [exe].
fn walks(map: &GameMap, u: &Unit) -> bool {
    let cell = |c: u16| (c / WORLD_UNITS_PER_CELL as u16) as i32;
    u.is_alive()
        && u.in_the_open()
        && !matches!(u.kind, UnitKind::AngelOfDeath | UnitKind::Shaman)
        && !matches!(u.action, Action::Panicking { .. })
        && !u.motion.airborne()
        && !game_core::unit::is_sea(&map.terrain, (cell(u.x), cell(u.z)))
}

/// The footprints of the game, and the cells to send to their texture this frame.
#[derive(Resource, Default)]
struct Footprints {
    marks: Marks,
    last: HashMap<UnitId, (u16, u16)>,
    game: u32,
    texture: Option<Handle<Image>>,
    tiles: Vec<Tile>,
}

/// A cell's levels (`Marks::tile`).
#[derive(Clone)]
struct Tile {
    cell: usize,
    levels: Vec<u8>,
}

/// Follows everyone after the ticks of the frame.
fn follow(map: Res<CurrentMap>, clock: Res<SimClock>, mut prints: ResMut<Footprints>) {
    let prints = &mut *prints;
    if prints.game != clock.game {
        prints.game = clock.game;
        prints.marks.clear();
        prints.last.clear();
    }
    if clock.ran > 0 {
        let mut last = HashMap::default();
        for u in map.0.units.iter().filter(|u| walks(&map.0, u)) {
            let at = (u.x, u.z);
            if let Some(&from) = prints.last.get(&u.id) {
                for there in trail(from, at, clock.ran) {
                    prints.marks.tread(there);
                }
            }
            last.insert(u.id, at);
        }
        prints.last = last;
    }
    prints.tiles = std::mem::take(&mut prints.marks.changed)
        .into_iter()
        .map(|cell| Tile {
            cell,
            levels: prints.marks.tile(cell),
        })
        .collect();
}

/// Gives the ground its texture of marks once someone has walked: until then the material's own, without any.
fn lay_texture(
    mut prints: ResMut<Footprints>,
    ground: Res<TerrainMaterial>,
    mut images: ResMut<Assets<Image>>,
    mut mats: ResMut<Assets<GroundMaterial>>,
) {
    if prints.texture.is_some() || prints.tiles.is_empty() {
        return;
    }
    if let Some(mut m) = mats.get_mut(&ground.0) {
        m.marks = images.add(marks_image(SIDE as u32));
        prints.texture = Some(m.marks.clone());
    }
}

/// The tiles not written yet: the texture may still be on its way.
#[derive(Resource, Default)]
struct Pending {
    texture: Option<AssetId<Image>>,
    tiles: Vec<Tile>,
}

fn extract(prints: Extract<Res<Footprints>>, mut pending: ResMut<Pending>) {
    pending.texture = prints.texture.as_ref().map(|t| t.id());
    pending.tiles.extend(prints.tiles.iter().cloned());
}

fn write(
    mut pending: ResMut<Pending>,
    images: Res<RenderAssets<GpuImage>>,
    queue: Res<RenderQueue>,
) {
    let Some(image) = pending.texture.and_then(|t| images.get(t)) else {
        return;
    };
    for Tile { cell, levels } in pending.tiles.drain(..) {
        let mut to = image.texture.as_image_copy();
        to.origin = Origin3d {
            x: (cell % MAP_SIZE * TEXELS) as u32,
            y: (cell / MAP_SIZE * TEXELS) as u32,
            z: 0,
        };
        to.aspect = TextureAspect::All;
        queue.write_texture(
            to,
            &levels,
            TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(TEXELS as u32),
                rows_per_image: None,
            },
            Extent3d {
                width: TEXELS as u32,
                height: TEXELS as u32,
                depth_or_array_layers: 1,
            },
        );
    }
}

pub struct FootprintsPlugin;

impl Plugin for FootprintsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Footprints>().add_systems(
            Update,
            (follow, lay_texture).chain().after(crate::units::run_ticks),
        );
        if let Some(render) = app.get_sub_app_mut(RenderApp) {
            render
                .init_resource::<Pending>()
                .add_systems(ExtractSchedule, extract)
                .add_systems(Render, write.in_set(RenderSystems::PrepareResources));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn total(m: &Marks) -> usize {
        m.count.iter().map(|&n| n as usize).sum()
    }

    #[test]
    fn a_turn_leaves_a_square_and_the_oldest_marks_go_once_there_are_65536() {
        let mut m = Marks::default();
        m.tread((512, 512));
        assert_eq!(total(&m), 4 * TIMES);
        let marked = |x: usize, z: usize| m.count[z * SIDE + x] as usize;
        assert_eq!(
            [
                marked(32, 32),
                marked(31, 32),
                marked(31, 31),
                marked(32, 31)
            ],
            [TIMES; 4]
        );
        for k in 0..MARKS / (4 * TIMES) {
            let (x, z) = (k % 1024, k / 1024);
            m.tread((x as u16 * 64, 30_000 + z as u16 * 64));
        }
        assert_eq!(total(&m), MARKS);
        assert_eq!(m.tile(MAP_SIZE + 1)[0], 0, "the first forgotten");
        assert!(m.per_cell.iter().all(|&n| n <= CELL_MARKS));
    }

    #[test]
    fn a_trodden_texel_lightens_by_3_a_mark_up_to_12_and_a_cell_takes_1500() {
        let mut m = Marks::default();
        let level = |m: &Marks| m.tile(0)[8 * TEXELS + 8];
        let levels: Vec<u8> = (0..6)
            .map(|_| {
                m.mark((8, 8));
                level(&m)
            })
            .collect();
        assert_eq!(levels, [3, 6, 9, 12, 12, 12]);
        (0..2000).for_each(|k| m.mark((k % 32, k / 32 % 32)));
        assert_eq!(m.per_cell[0], CELL_MARKS);
        m.changed.clear();
        m.clear();
        assert_eq!((total(&m), level(&m)), (0, 0));
        assert_eq!(m.changed.len(), 1, "wiped off the texture too");
    }

    #[test]
    fn a_trail_has_a_place_a_turn_across_the_edge_and_none_for_who_stays_or_is_moved() {
        assert_eq!(trail((65_500, 1000), (24, 1000), 1), [(24, 1000)]);
        assert_eq!(
            trail((65_500, 1000), (24, 1000), 2),
            [(65_530, 1000), (24, 1000)]
        );
        assert!(trail((5, 5), (5, 5), 4).is_empty());
        assert!(trail((0, 0), (9000, 0), 4).is_empty());
    }

    #[test]
    fn only_people_on_foot_on_land_leave_any() {
        let map = GameMap::sandbox_units();
        let mut u = map.units[0].clone();
        u.kind = UnitKind::Brave;
        assert!(walks(&map, &u));
        u.motion.height = Some(900);
        assert!(!walks(&map, &u), "in the air");
        u.motion.height = None;
        for kind in [UnitKind::AngelOfDeath, UnitKind::Shaman] {
            u.kind = kind;
            assert!(!walks(&map, &u), "{kind:?}");
        }
    }
}
