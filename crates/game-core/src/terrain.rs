//! Authoritative, deterministic terrain: a wrapping (torus) heightmap of integers.

pub const SEA_LEVEL: u16 = 0;
pub const MAX_HEIGHT: u16 = 1024;
/// Height points this high or lower count as sea for the editor's smooth brush (the ALACN editor's number).
const SMOOTH_SEA: u16 = 7;

/// Wrapping square heightmap. Integer-only so lockstep peers stay in sync.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct Heightmap {
    size: usize,
    heights: Vec<u16>,
    /// Bumped on every write: walkers replan when it changed since their last plan.
    revision: u32,
}

/// Same ground, whatever the edit history.
impl PartialEq for Heightmap {
    fn eq(&self, other: &Self) -> bool {
        self.size == other.size && self.heights == other.heights
    }
}

impl Eq for Heightmap {}

/// Inclusive cell rectangle touched by an edit, in unwrapped coordinates
/// (may extend past the edges; consumers wrap with `rem_euclid`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct DirtyRect {
    pub min: (i32, i32),
    pub max: (i32, i32),
}

impl DirtyRect {
    /// One rectangle bounding every cell in `cells` (empty: a zero-size rect at the origin).
    pub fn bounding(cells: impl IntoIterator<Item = (i32, i32)>) -> Self {
        let mut min = (i32::MAX, i32::MAX);
        let mut max = (i32::MIN, i32::MIN);
        let mut any = false;
        for (x, z) in cells {
            any = true;
            min = (min.0.min(x), min.1.min(z));
            max = (max.0.max(x), max.1.max(z));
        }
        if !any {
            return DirtyRect {
                min: (0, 0),
                max: (0, 0),
            };
        }
        DirtyRect {
            min,
            max: (max.0 + 1, max.1 + 1),
        }
    }
}

/// A world offset (from a building's centre) in the building's own frame, turned by
/// `quarter_turns` (the inverse of its turn).
pub fn to_local((wx, wz): (i32, i32), quarter_turns: u8) -> (i32, i32) {
    match quarter_turns % 4 {
        0 => (wx, wz),
        1 => (-wz, wx),
        2 => (-wx, -wz),
        _ => (wz, -wx),
    }
}

/// Height points (cells, unwrapped).
pub type Points = Vec<(i32, i32)>;

/// A building-frame offset turned into world axes (the inverse of `to_local`).
pub fn to_world((lx, lz): (i32, i32), quarter_turns: u8) -> (i32, i32) {
    match quarter_turns % 4 {
        0 => (lx, lz),
        1 => (lz, -lx),
        2 => (-lx, -lz),
        _ => (-lz, lx),
    }
}

impl Heightmap {
    pub fn new(size: usize) -> Self {
        Heightmap {
            size,
            heights: vec![SEA_LEVEL; size * size],
            revision: 0,
        }
    }

    pub fn from_heights(size: usize, heights: Vec<u16>) -> Self {
        assert_eq!(heights.len(), size * size, "heightmap must be size*size");
        Heightmap {
            size,
            heights,
            revision: 0,
        }
    }

    pub fn size(&self) -> usize {
        self.size
    }

    pub fn revision(&self) -> u32 {
        self.revision
    }

    pub fn heights(&self) -> &[u16] {
        &self.heights
    }

    fn index(&self, x: i32, z: i32) -> usize {
        let s = self.size as i32;
        (z.rem_euclid(s) * s + x.rem_euclid(s)) as usize
    }

    /// Height at any integer cell; coordinates wrap on both axes.
    pub fn get(&self, x: i32, z: i32) -> u16 {
        self.heights[self.index(x, z)]
    }

    pub fn set(&mut self, x: i32, z: i32, h: u16) {
        let i = self.index(x, z);
        self.heights[i] = h.min(MAX_HEIGHT);
        self.revision = self.revision.wrapping_add(1);
    }

    /// Ground height under a fixed-point position (`unit` world units per cell), bilinear between
    /// the four corners of its cell, integers only.
    #[inline]
    pub fn height_at(&self, x: u32, z: u32, unit: u32) -> i32 {
        let (cx, cz) = ((x / unit) as i32, (z / unit) as i32);
        let (fx, fz) = ((x % unit) as i64, (z % unit) as i64);
        let u = unit as i64;
        // Wrapped once for the four corners: the simulation asks for heights all the time.
        let size = self.size;
        let after = |c: usize| if c + 1 == size { 0 } else { c + 1 };
        let (x0, z0) = (cx as usize % size, cz as usize % size);
        let (xs, zs) = ([x0, after(x0)], [z0, after(z0)]);
        let h = |dx: usize, dz: usize| self.heights[zs[dz] * size + xs[dx]] as i64;
        let sum = h(0, 0) * (u - fx) * (u - fz)
            + h(1, 0) * fx * (u - fz)
            + h(0, 1) * (u - fx) * fz
            + h(1, 1) * fx * fz;
        (sum / (u * u)) as i32
    }

    pub fn is_water_at(&self, x: u16, z: u16) -> bool {
        self.height_at(x as u32, z as u32, 512) < 1
    }

    /// The height point's sea bit (rev/terrain.md "Sea, shore and land" [exe]): sea only when it and its 8
    /// neighbours are all at sea level, so the coast sits one point further out than its last height-0 point.
    pub fn is_water(&self, x: i32, z: i32) -> bool {
        (-1..=1).all(|dz| (-1..=1).all(|dx| self.get(x + dx, z + dz) == SEA_LEVEL))
    }

    /// A low, inland cell (land all around, below a third of the peak) to frame a level;
    /// falls back to the highest cell on maps without such ground.
    pub fn lowland_cell(&self) -> (i32, i32) {
        let peak = self.heights.iter().copied().max().unwrap_or(0);
        let cell = |i: usize| ((i % self.size) as i32, (i / self.size) as i32);
        let inland = |(x, z): (i32, i32)| {
            (-2..=2).all(|dz| (-2..=2).all(|dx| !self.is_water(x + dx, z + dz)))
        };
        (0..self.heights.len())
            .find(|&i| self.heights[i] <= peak / 3 && inland(cell(i)))
            .or_else(|| self.heights.iter().position(|&h| h == peak))
            .map(cell)
            .unwrap_or((0, 0))
    }

    /// Bilinear height for rendering (float use is fine outside the simulation).
    pub fn sample(&self, x: f32, z: f32) -> f32 {
        let (x0, z0) = (x.floor(), z.floor());
        let (fx, fz) = (x - x0, z - z0);
        let (x0, z0) = (x0 as i32, z0 as i32);
        let h = |dx, dz| self.get(x0 + dx, z0 + dz) as f32;
        let top = h(0, 0) * (1.0 - fx) + h(1, 0) * fx;
        let bot = h(0, 1) * (1.0 - fx) + h(1, 1) * fx;
        top * (1.0 - fz) + bot * fz
    }

    /// Generic circular brush. `op(current, falloff_0_to_256) -> new height`.
    pub fn apply_brush(
        &mut self,
        center: (i32, i32),
        radius: i32,
        mut op: impl FnMut(u16, i32) -> u16,
    ) -> DirtyRect {
        let r2 = radius * radius;
        for dz in -radius..=radius {
            for dx in -radius..=radius {
                let d2 = dx * dx + dz * dz;
                if d2 > r2 {
                    continue;
                }
                let falloff = 256 - d2 * 256 / (r2 + 1);
                let (x, z) = (center.0 + dx, center.1 + dz);
                let new = op(self.get(x, z), falloff);
                self.set(x, z, new);
            }
        }
        DirtyRect {
            min: (center.0 - radius, center.1 - radius),
            max: (center.0 + radius, center.1 + radius),
        }
    }

    pub fn raise(&mut self, center: (i32, i32), radius: i32, amount: i32) -> DirtyRect {
        self.raise_where(center, radius, amount, |_| true)
    }

    /// `raise`, only on the height points whose offset from `center` passes `keep`.
    pub fn raise_where(
        &mut self,
        center: (i32, i32),
        radius: i32,
        amount: i32,
        keep: impl Fn((i32, i32)) -> bool,
    ) -> DirtyRect {
        let r2 = radius * radius;
        for dz in -radius..=radius {
            for dx in -radius..=radius {
                let d2 = dx * dx + dz * dz;
                if d2 > r2 || !keep((dx, dz)) {
                    continue;
                }
                let falloff = 256 - d2 * 256 / (r2 + 1);
                let (x, z) = (center.0 + dx, center.1 + dz);
                let h =
                    (self.get(x, z) as i32 + amount * falloff / 256).clamp(0, MAX_HEIGHT as i32);
                self.set(x, z, h as u16);
            }
        }
        DirtyRect {
            min: (center.0 - radius, center.1 - radius),
            max: (center.0 + radius, center.1 + radius),
        }
    }

    /// Set every cell in the radius to the center height (Flatten spell).
    pub fn flatten(&mut self, center: (i32, i32), radius: i32) -> DirtyRect {
        let target = self.get(center.0, center.1);
        self.apply_brush(center, radius, |_, _| target)
    }

    /// Level the ground around `centre` (world units, 512 per cell): height points within `flat`
    /// cells take their average height (at least `min`, so never sea), those out to `blend` cells
    /// are pulled halfway towards it, so the platform has no cliff. Integer, deterministic.
    pub fn level_around(
        &mut self,
        centre: (u16, u16),
        flat: i32,
        blend: i32,
        min: u16,
    ) -> DirtyRect {
        let (corners, within_flat, rect) = Self::disc_corners(centre, flat, blend);
        let inner: Vec<_> = corners
            .iter()
            .filter(|c| c.1 <= within_flat)
            .map(|c| c.0)
            .collect();
        let sum: u32 = inner.iter().map(|&(x, z)| self.get(x, z) as u32).sum();
        let target = ((sum / inner.len().max(1) as u32) as u16).max(min);
        self.level_corners(&corners, within_flat, target);
        rect
    }

    /// Level the ground around `centre` to a fixed `target` height instead of the surrounding average
    /// (`level_around`'s own one): height points within `flat` cells all become exactly `target`, those out to
    /// `blend` cells are pulled halfway towards it, so the platform has no cliff. For a reincarnation site, kept
    /// levelled to the same height every time its shaman spawns or respawns (`ReincarnationSite::height`,
    /// rev/worship.md "Reincarnation sites") - not recomputed from whatever the ground happens to be at
    /// each respawn, the bug `level_around`'s own live average had for this one caller.
    pub fn level_around_to(
        &mut self,
        centre: (u16, u16),
        flat: i32,
        blend: i32,
        target: u16,
    ) -> DirtyRect {
        let (corners, within_flat, rect) = Self::disc_corners(centre, flat, blend);
        self.level_corners(&corners, within_flat, target);
        rect
    }

    /// Shared geometry for `level_around`/`level_around_to`: every corner within `blend` cells of `centre`
    /// (world units, 512 per cell) with its own squared distance, the squared-distance threshold marking the
    /// "inner" (`flat`) disc among them, and the `DirtyRect` the touched footprint needs.
    #[allow(clippy::type_complexity)]
    fn disc_corners(
        centre: (u16, u16),
        flat: i32,
        blend: i32,
    ) -> (Vec<((i32, i32), i64)>, i64, DirtyRect) {
        const UNIT: i64 = 512;
        let (cx, cz) = (
            (centre.0 as i64 / UNIT) as i32,
            (centre.1 as i64 / UNIT) as i32,
        );
        let r = blend + 1;
        let corners: Vec<((i32, i32), i64)> = (-r..=r + 1)
            .flat_map(|dz| (-r..=r + 1).map(move |dx| (cx + dx, cz + dz)))
            .map(|(x, z)| {
                let (dx, dz) = (
                    x as i64 * UNIT - centre.0 as i64,
                    z as i64 * UNIT - centre.1 as i64,
                );
                ((x, z), dx * dx + dz * dz)
            })
            .filter(|&(_, d2)| d2 <= (blend as i64 * UNIT).pow(2))
            .collect();
        let within_flat = (flat as i64 * UNIT).pow(2);
        let rect = DirtyRect {
            min: (cx - r, cz - r),
            max: (cx + r + 1, cz + r + 1),
        };
        (corners, within_flat, rect)
    }

    /// Sets every corner in `corners` to `target` if within `within_flat` (squared distance), else halfway
    /// towards it from its own current height.
    fn level_corners(&mut self, corners: &[((i32, i32), i64)], within_flat: i64, target: u16) {
        for &((x, z), d2) in corners {
            let h = if d2 <= within_flat {
                target
            } else {
                ((self.get(x, z) as u32 + target as u32) / 2) as u16
            };
            self.set(x, z, h);
        }
    }

    /// The height points of a building's footprint (see `level_rect`), unwrapped cell coordinates:
    /// those inside it, and those within a cell around it.
    pub fn rect_points(
        centre: (u16, u16),
        half: (i32, i32),
        offset: (i32, i32),
        quarter_turns: u8,
    ) -> (Points, Points) {
        const UNIT: i32 = 512;
        let (cx, cz) = (centre.0 as i32 / UNIT, centre.1 as i32 / UNIT);
        let r = (half.0.abs() + offset.0.abs()).max(half.1.abs() + offset.1.abs()) / UNIT + 2;
        let inside = |(lx, lz): (i32, i32), margin: i32| {
            (lx - offset.0).abs() <= half.0 + margin && (lz - offset.1).abs() <= half.1 + margin
        };
        let mut flat = Vec::new();
        let mut ring = Vec::new();
        for z in cz - r..=cz + r + 1 {
            for x in cx - r..=cx + r + 1 {
                let l = to_local(
                    (x * UNIT - centre.0 as i32, z * UNIT - centre.1 as i32),
                    quarter_turns,
                );
                if inside(l, 0) {
                    flat.push((x, z));
                } else if inside(l, UNIT) {
                    ring.push((x, z));
                }
            }
        }
        (flat, ring)
    }

    /// Level a building's footprint: a rectangle around `centre` (world units), `half` its half size and
    /// `offset` its centre's shift (world units, x and z in the building's own frame), turned by
    /// `quarter_turns` like the building (a turn takes its +z towards +x). Height points inside take
    /// their average height (at least `min`); those within a cell around it are pulled halfway, except
    /// sea, which stays sea (a boat hut's jetty keeps its water). Integer, deterministic.
    pub fn level_rect(
        &mut self,
        centre: (u16, u16),
        half: (i32, i32),
        offset: (i32, i32),
        quarter_turns: u8,
        min: u16,
    ) -> DirtyRect {
        let (flat, ring) = Self::rect_points(centre, half, offset, quarter_turns);
        let sum: u32 = flat.iter().map(|&(x, z)| self.get(x, z) as u32).sum();
        let target = ((sum / flat.len().max(1) as u32) as u16).max(min);
        for &(x, z) in &flat {
            self.set(x, z, target);
        }
        for &(x, z) in &ring {
            let h = self.get(x, z);
            if h != SEA_LEVEL {
                self.set(x, z, ((h as u32 + target as u32) / 2) as u16);
            }
        }
        let (cx, cz) = (centre.0 as i32 / 512, centre.1 as i32 / 512);
        let r = (half.0.abs() + offset.0.abs()).max(half.1.abs() + offset.1.abs()) / 512 + 2;
        DirtyRect {
            min: (cx - r, cz - r),
            max: (cx + r + 1, cz + r + 1),
        }
    }

    /// The circular brush's height points around `center` with their heights.
    fn disc(&self, center: (i32, i32), radius: i32) -> Vec<((i32, i32), u16)> {
        (-radius..=radius)
            .flat_map(|dz| (-radius..=radius).map(move |dx| (dx, dz)))
            .filter(|(dx, dz)| dx * dx + dz * dz <= radius * radius)
            .map(|(dx, dz)| (center.0 + dx, center.1 + dz))
            .map(|(x, z)| ((x, z), self.get(x, z)))
            .collect()
    }

    /// The editor's levelling step: while the disc is uneven, its height points under the highest rise by `step` up to
    /// it (`step` negative: those over the lowest go down to it); once flat, all of it moves.
    pub fn level_step(&mut self, center: (i32, i32), radius: i32, step: i32) -> DirtyRect {
        let heights = self.disc(center, radius).into_iter().map(|(_, h)| h as i32);
        let (low, high) = heights.fold((i32::MAX, 0), |(l, h), v| (l.min(v), h.max(v)));
        let (floor, top) = match (low == high, step > 0) {
            (true, _) => (0, MAX_HEIGHT as i32),
            (false, true) => (0, high),
            (false, false) => (low, MAX_HEIGHT as i32),
        };
        self.apply_brush(center, radius, |h, _| {
            (h as i32 + step).clamp(floor, top) as u16
        })
    }

    /// The editor's smooth step: each height point of the disc moves by at most `step` towards the mean of itself and
    /// its 8 neighbours, those at `SMOOTH_SEA` or under left out, so the sea does not drag the coasts down. The sea
    /// itself stays.
    pub fn smooth(&mut self, center: (i32, i32), radius: i32, step: i32) -> DirtyRect {
        let moved: Vec<((i32, i32), u16)> = self
            .disc(center, radius)
            .into_iter()
            .filter(|&(_, h)| h > SMOOTH_SEA)
            .map(|((x, z), h)| {
                let land: Vec<i32> = (-1..=1)
                    .flat_map(|dz| (-1..=1).map(move |dx| (dx, dz)))
                    .map(|(dx, dz)| self.get(x + dx, z + dz))
                    .filter(|&n| n > SMOOTH_SEA)
                    .map(i32::from)
                    .collect();
                let mean = land.iter().sum::<i32>() / land.len() as i32;
                let h = h as i32;
                ((x, z), (h + (mean - h).clamp(-step, step)) as u16)
            })
            .collect();
        for ((x, z), h) in moved {
            self.set(x, z, h);
        }
        DirtyRect {
            min: (center.0 - radius, center.1 - radius),
            max: (center.0 + radius, center.1 + radius),
        }
    }

    /// Raise a walkable strip between two cells, interpolating heights (Land Bridge).
    /// Walks the shortest way around the torus.
    pub fn land_bridge(&mut self, a: (i32, i32), b: (i32, i32), min_height: u16) -> DirtyRect {
        self.wide_bridge(a, b, min_height, 1)
    }

    /// `land_bridge`, `half` cells to each side.
    pub fn wide_bridge(
        &mut self,
        a: (i32, i32),
        b: (i32, i32),
        min_height: u16,
        half: i32,
    ) -> DirtyRect {
        let s = self.size as i32;
        let wrap_delta = |d: i32| (d + s / 2).rem_euclid(s) - s / 2;
        let (dx, dz) = (wrap_delta(b.0 - a.0), wrap_delta(b.1 - a.1));
        let steps = dx.abs().max(dz.abs()).max(1);
        let (ha, hb) = (self.get(a.0, a.1) as i32, self.get(b.0, b.1) as i32);
        for i in 0..=steps {
            let (x, z) = (a.0 + dx * i / steps, a.1 + dz * i / steps);
            let h = (ha + (hb - ha) * i / steps).max(min_height as i32) as u16;
            for oz in 1 - half..=half {
                for ox in 1 - half..=half {
                    if self.get(x + ox, z + oz) < h {
                        self.set(x + ox, z + oz, h);
                    }
                }
            }
        }
        DirtyRect {
            min: (a.0.min(a.0 + dx) + 1 - half, a.1.min(a.1 + dz) + 1 - half),
            max: (a.0.max(a.0 + dx) + half, a.1.max(a.1 + dz) + half),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn level_ground(height: u16) -> Heightmap {
        Heightmap::from_heights(128, vec![height; 128 * 128])
    }

    #[test]
    fn levelling_fills_up_to_the_highest_then_lifts_it_all() {
        let mut m = level_ground(100);
        m.set(10, 10, 150);
        m.level_step((10, 10), 2, 64);
        assert_eq!(
            (m.get(10, 10), m.get(11, 10), m.get(12, 12)),
            (150, 150, 100)
        );
        m.level_step((10, 10), 2, 64);
        assert_eq!(
            (m.get(10, 10), m.get(11, 10)),
            (214, 214),
            "flat: all rises"
        );
        m.set(10, 10, 100);
        m.level_step((10, 10), 2, -64);
        assert_eq!(
            (m.get(10, 10), m.get(11, 10)),
            (100, 150),
            "down to the lowest"
        );
    }

    #[test]
    fn smoothing_wears_a_peak_and_leaves_the_coast_alone() {
        let mut m = level_ground(100);
        m.set(10, 10, 280);
        m.smooth((10, 10), 1, 16);
        assert_eq!((m.get(10, 10), m.get(11, 10)), (264, 116));
        let mut m = level_ground(0);
        m.set(10, 10, 100);
        m.smooth((10, 10), 1, 16);
        assert_eq!(
            (m.get(10, 10), m.get(11, 10)),
            (100, 0),
            "sea is not counted"
        );
    }

    #[test]
    fn a_wide_bridge_is_as_wide_as_asked() {
        let mut m = level_ground(0);
        m.wide_bridge((10, 10), (20, 10), 32, 3);
        let across = (0..30).filter(|&z| m.get(15, z) == 32).count();
        assert_eq!(across, 6);
        let mut m = level_ground(0);
        m.land_bridge((10, 10), (20, 10), 32);
        assert_eq!((0..30).filter(|&z| m.get(15, z) == 32).count(), 2);
    }

    #[test]
    fn bounding_covers_every_cell_in_one_rect() {
        let rect = DirtyRect::bounding([(3, 4), (9, 4), (3, 11)]);
        assert_eq!(
            rect,
            DirtyRect {
                min: (3, 4),
                max: (10, 12)
            }
        );
        assert_eq!(
            DirtyRect::bounding(std::iter::empty()),
            DirtyRect {
                min: (0, 0),
                max: (0, 0)
            }
        );
    }

    #[test]
    fn height_at_blends_the_cell_corners() {
        let mut m = Heightmap::new(4);
        m.set(1, 0, 100);
        m.set(1, 1, 100);
        assert_eq!(m.height_at(0, 0, 512), 0);
        assert_eq!(m.height_at(256, 100, 512), 50, "halfway along x");
        assert_eq!(m.height_at(512, 0, 512), 100);
        assert_eq!(
            m.height_at(3 * 512 + 256, 0, 512),
            0,
            "wraps: the last cell blends into cell 0"
        );
    }

    #[test]
    fn wraps_both_axes() {
        let mut m = Heightmap::new(8);
        m.set(-1, -1, 50);
        assert_eq!(m.get(7, 7), 50);
        assert_eq!(m.get(15, 15), 50);
    }

    #[test]
    fn raise_is_strongest_at_center_and_clamped() {
        let mut m = Heightmap::new(16);
        m.raise((4, 4), 3, 100);
        assert_eq!(m.get(4, 4), 100);
        assert!(m.get(6, 4) < m.get(4, 4));
        assert_eq!(m.get(8, 4), 0);
        m.raise((4, 4), 3, 5000);
        assert_eq!(m.get(4, 4), MAX_HEIGHT);
    }

    #[test]
    fn flatten_lowers_toward_center() {
        let mut m = Heightmap::new(16);
        m.set(5, 5, 100);
        m.set(6, 5, 300);
        m.flatten((5, 5), 2);
        assert_eq!(m.get(6, 5), 100);
    }

    #[test]
    fn land_bridge_crosses_water_across_edge() {
        let mut m = Heightmap::new(16);
        m.set(14, 2, 200);
        m.set(2, 2, 200);
        m.land_bridge((14, 2), (2, 2), 10);
        for x in [14, 15, 0, 1, 2] {
            assert!(!m.is_water(x, 2), "cell {x} should be land");
        }
        assert!(m.is_water(8, 2), "bridge goes the short way round");
    }

    #[test]
    fn lowland_cell_prefers_inland_low_ground() {
        let mut m = Heightmap::new(16);
        m.raise((8, 8), 6, 300);
        m.set(8, 8, 1000);
        let (x, z) = m.lowland_cell();
        assert!(m.get(x, z) <= 333 && !m.is_water(x, z));
        assert_eq!(Heightmap::new(4).lowland_cell(), (0, 0));
    }

    #[test]
    fn every_write_bumps_the_revision_but_not_equality() {
        let mut m = Heightmap::new(4);
        let r = m.revision();
        m.set(1, 1, 0);
        assert_ne!(m.revision(), r);
        assert_eq!(m, Heightmap::new(4));
    }

    #[test]
    fn levelling_lifts_sunken_ground_above_the_sea() {
        let mut m = Heightmap::new(32);
        m.set(10, 10, 300);
        m.level_around((10 * 512, 10 * 512), 2, 3, 32);
        assert!(
            !m.is_water(10, 10) && !m.is_water(8, 10) && !m.is_water(12, 10),
            "flat disc out of the water"
        );
        assert_eq!(m.get(9, 10), m.get(11, 11), "flat");
        assert_eq!(
            m.get(10, 7),
            m.get(10, 10) / 2,
            "ring: halfway from the sea"
        );
        assert!(
            m.get(10, 6) == 0 && m.is_water(10, 5),
            "beyond: untouched, the sea from the point past the ring's neighbour"
        );
    }

    #[test]
    fn levelling_a_turned_rectangle_keeps_the_sea_beside_it() {
        let mut m = Heightmap::new(32);
        for z in 0..32 {
            for x in 0..10 {
                m.set(x, z, 200);
            }
        }
        // Half 1 x 2 cells at (10, 10), shifted 1 cell along its own -z, turned once: its own z runs
        // along world x (own -z = world -x), so it covers height points x 7..11, z 9..11.
        m.level_rect((10 * 512, 10 * 512), (512, 1024), (0, -512), 1, 64);
        let flat = m.get(10, 10);
        assert_eq!(
            flat,
            (3 * 200) / 5,
            "average of the block (3 land, 2 sea points a row)"
        );
        assert!(
            [(7, 9), (11, 11), (9, 10)]
                .iter()
                .all(|&(x, z)| m.get(x, z) == flat),
            "flat block"
        );
        assert_eq!(m.get(6, 10), (200 + flat) / 2, "land ring blended halfway");
        assert_eq!(m.get(12, 10), 0, "the sea beside it stays at sea level");
        assert_eq!(m.get(10, 13), 0, "beyond the ring: untouched");
    }

    #[test]
    fn sample_interpolates() {
        let mut m = Heightmap::new(4);
        m.set(1, 0, 100);
        assert_eq!(m.sample(0.5, 0.0), 50.0);
    }
}
