//! Fully generated landscape theme, same shape as the original files
//! (palette + bigfade + disp + water noise), so the texture bake is identical with or
//! without the original game data.

use game_core::landscape::Landscape;
use pop3_format::theme::{
    BIGFADE_LAND_ROW, BIGFADE_ROWS, BIGFADE_WIDTH, CLIFF_ROWS, CLIFF_WIDTH, DISP_SIZE, FADE_ROWS,
    FADE_WIDTH, Theme,
};

/// Palette = 8 colour bands x 32 brightness levels.
const LEVELS: usize = 32;
/// First bigfade row where each of the 8 fallback bands starts (terrain-textures.md "Themes seen", docs/todo/terrain.md
/// "Terrain" — recalibrated 2026-10-21 for the real `height + 75 + (75 if blend != 0)` row formula, which the
/// old `POP3_ROW_SCALE`-era boundaries below were never updated for: `blend` alone adds ~150 to almost any
/// non-flat land cell, so ordinary modest terrain (height a few hundred, not a mountain) now reaches rows these
/// boundaries used to reserve for steep/tall ground, reading unexpectedly dark/near-black. Shifted so "grass"
/// (not "dark grass"/"rock") covers the bulk of ordinary terrain, and the top band only the genuine high end —
/// `altitude_cell` clamps the row actually picked per-cell to 1022, so nothing above that ever triggers from
/// height alone (only `row_jitter`'s own roll-over can still reach further into the table).
///
/// "Sand" starts well *below* `BIGFADE_LAND_ROW` (128), not at it (found 2026-10-21, `sandbox_spells`'
/// reincarnation site reading as deep water): `row_jitter`'s own scale fix (docs/todo/terrain.md "Terrain") made it a
/// genuine per-ROW mover, and this generator's low-frequency `disp` (then a smooth noise) commonly dips tens of rows negative
/// across a *whole region*, not just scattered pixels - flat land just above the threshold (height 64, blend 0,
/// `altitude` 139) can read dozens of rows lower than its own altitude across its entire footprint, landing
/// solidly in rows `BAND_STARTS` used to call "shallow water". Since `ground.wesl`'s shared formula must stay
/// exe-faithful (no clamp to add there) and this fallback's own bigfade table is the one thing fully ours to
/// shape, rows 100..127 - reachable by both the dedicated water lookup and an unlucky land jitter - are "sand"
/// now, so a land cell that dips there reads as a plausible wet shore, not committed ocean.
const BAND_STARTS: [usize; 8] = [0, 32, 100, 170, 260, 620, 860, 990];

/// Base colour per band, same order as `BAND_STARTS`, all ours: open sea (drawn as its own ramp, `sea_ramp`), shallow
/// water, shore, low ground, the bulk of ordinary land, higher ground, rock, and the highest ground.
fn band_colours(seed: u32, landscape: Landscape) -> [[u8; 3]; 8] {
    let shallows = mix(sea(landscape).0, sea(landscape).1, 0.35);
    let land = match landscape {
        Landscape::Meadow => [
            [206, 186, 128],
            [138, 160, 72],
            [84, 128, 52],
            [60, 92, 40],
            [118, 104, 88],
            high_ground(seed),
        ],
        Landscape::Jungle => [
            [150, 132, 84],
            [84, 122, 48],
            [40, 98, 44],
            [26, 72, 42],
            [78, 88, 66],
            [146, 160, 124],
        ],
        Landscape::Desert => [
            [234, 212, 156],
            [222, 188, 122],
            [210, 162, 92],
            [188, 124, 68],
            [158, 88, 54],
            [226, 178, 130],
        ],
        Landscape::Snow => [
            [176, 180, 180],
            [212, 222, 230],
            [232, 238, 246],
            [204, 218, 234],
            [130, 142, 160],
            [250, 252, 255],
        ],
        Landscape::Highland => [
            [160, 152, 134],
            [128, 130, 92],
            [112, 116, 92],
            [106, 104, 98],
            [92, 90, 92],
            [176, 176, 180],
        ],
        Landscape::Lava => [
            [92, 62, 50],
            [82, 68, 64],
            [70, 60, 60],
            [58, 50, 54],
            [96, 58, 46],
            [158, 142, 134],
        ],
    };
    let [shore, low, main, upper, rock, top] = land;
    [
        sea(landscape).0,
        shallows,
        shore,
        low,
        main,
        upper,
        rock,
        top,
    ]
}

/// The meadow's highest ground: a few plausible tones, one per seed, not always snow.
const HIGH_GROUND: [[u8; 3]; 4] = [
    [236, 236, 240], // pale snow
    [190, 200, 210], // pale blue-grey rock
    [168, 150, 120], // sun-bleached sandy rock
    [140, 130, 122], // plain weathered rock, barely lighter than the band below
];

fn high_ground(seed: u32) -> [u8; 3] {
    HIGH_GROUND[(hash01(0xC0FFEE, 0, seed) * HIGH_GROUND.len() as f32) as usize % HIGH_GROUND.len()]
}

/// The open sea's two ends, crest and trough: what `ground.wesl`'s `water_colour` blends between, by how much a ripple
/// faces its light, are band 0's brightness columns 60 (crests) and 200 (troughs). Far apart, so the ripples show. Only
/// the sea reads band 0 (bigfade rows 0..31); with the original files the theme's own colours are used.
fn sea(landscape: Landscape) -> ([u8; 3], [u8; 3]) {
    match landscape {
        Landscape::Meadow => ([72, 134, 186], [4, 12, 30]),
        Landscape::Jungle => ([64, 146, 134], [4, 22, 26]),
        Landscape::Desert => ([70, 168, 190], [6, 34, 58]),
        Landscape::Snow => ([134, 176, 206], [16, 38, 66]),
        Landscape::Highland => ([98, 122, 142], [10, 18, 28]),
        Landscape::Lava => ([255, 122, 16], [84, 6, 2]),
    }
}

/// How much of its light the ground loses on its darkest slopes: snow stays bright, or it looks like grey rock.
fn darkening(landscape: Landscape) -> f32 {
    match landscape {
        Landscape::Snow => 0.5,
        _ => 0.85,
    }
}

fn mix(a: [u8; 3], b: [u8; 3], t: f32) -> [u8; 3] {
    [0, 1, 2].map(|i| (a[i] as f32 + (b[i] as f32 - a[i] as f32) * t).round() as u8)
}

/// Band 0's shade at `level`, linear from the crest to the trough.
fn sea_ramp(level: usize, landscape: Landscape) -> [u8; 3] {
    let (crest, trough) = sea(landscape);
    mix(crest, trough, level as f32 / (LEVELS - 1) as f32)
}

pub fn generate(seed: u32, landscape: Landscape) -> Theme {
    let colours = band_colours(seed, landscape);
    let mut palette = Vec::with_capacity(256);
    for (band, rgb) in colours.iter().enumerate() {
        for level in 0..LEVELS {
            if band == 0 {
                palette.push(sea_ramp(level, landscape));
                continue;
            }
            let light = 1.0 - level as f32 / (LEVELS - 1) as f32 * darkening(landscape);
            let tint = 0.94 + 0.06 * hash01(band as u32, level as u32, seed);
            palette.push(rgb.map(|c| (c as f32 * light * tint).min(255.0) as u8));
        }
    }
    let mut bigfade = Vec::with_capacity(BIGFADE_WIDTH * BIGFADE_ROWS);
    for row in 0..BIGFADE_ROWS {
        for col in 0..BIGFADE_WIDTH {
            let jitter = (hash01(row as u32, col as u32, seed ^ 0xB16F) * 48.0) as i32 - 24;
            let band = band_for(row as i32 + jitter, row);
            bigfade.push((band * LEVELS + col * LEVELS / BIGFADE_WIDTH) as u8);
        }
    }
    Theme {
        palette,
        bigfade,
        disp: crater_disp(seed, DISP_AMPLITUDE),
        water: water_noise(seed ^ 0x5EA),
        cliff: synthetic_cliff(),
        fade: identity_fade(),
    }
}

/// Our own shape, not traced data (terrain-textures.md "cliff": row 0 identity, higher rows shift toward
/// rockier colours), only loosely following the original file's description: `Theme::cliff`'s own land-colour
/// guard (`colour < CLIFF_WIDTH`) means only this generator's water/sand/light-grass bands (palette indices
/// 0..127, see `BANDS`) are ever reachable through it - lower fidelity here than the original-data path, as
/// elsewhere in `--no-original` mode.
fn synthetic_cliff() -> Vec<u8> {
    let mut cliff = Vec::with_capacity(CLIFF_WIDTH * CLIFF_ROWS);
    for row in 0..CLIFF_ROWS {
        let strength = ((row as i32 - 16).max(0) as f32 / (CLIFF_ROWS - 16) as f32).min(1.0);
        for colour in 0..CLIFF_WIDTH {
            cliff.push((colour + (strength * 40.0) as usize).min(CLIFF_WIDTH - 1) as u8);
        }
    }
    cliff
}

/// Identity: nothing reads `fade` yet (terrain-textures.md "fade", docs/todo/terrain.md "Terrain").
fn identity_fade() -> Vec<u8> {
    (0..FADE_ROWS * FADE_WIDTH)
        .map(|i| (i % FADE_WIDTH) as u8)
        .collect()
}

/// Band for a (jittered) row; water and land never bleed into each other.
fn band_for(jittered: i32, row: usize) -> usize {
    let is_land = row >= BIGFADE_LAND_ROW;
    let r = if is_land {
        jittered.max(BIGFADE_LAND_ROW as i32)
    } else {
        jittered.min(BIGFADE_LAND_ROW as i32 - 1)
    };
    BAND_STARTS
        .iter()
        .rposition(|&start| r >= start as i32)
        .unwrap_or(0)
}

/// How far `disp`'s own noise swings from a *signed* zero, as a fraction of the full signed range (docs/todo/terrain.md
/// "Terrain", 2026-10-21, `sandbox_spells`' reincarnation site): at the full range, `row_jitter`'s now-faithful
/// row scale (fixed from the old column-scale bug) swings flat, walkable land near the water threshold down
/// across the bigfade table's own water rows, visible as a fine vein pattern threading through otherwise-dry
/// ground - `disp_sensitivity`'s own 320 floor (never smaller, even on the lowest/flattest land) means there is
/// no "gentle near the shore" built into the shared, faithful formula to lean on instead. A value noise "centred
/// on 128" (the UNSIGNED byte's own midpoint) is actually centred on the SIGNED range's own *extreme* once read
/// as `i8` (raw 128 decodes to signed -128, not a small value - signed-near-zero needs raw bytes near 0 or near
/// 255), so taming it has to shrink the signed swing directly, not just narrow how close the raw byte gets to
/// 128. `water` keeps a full range (its own `water_noise`, 6..248) - it isn't vulnerable to this, reads
/// the byte unsigned, not signed, and the sea's own colour variety (shallow vs. deep) wants the contrast.
const DISP_AMPLITUDE: f32 = 0.35;

/// `water` (the sea's height texture, `watdisp.dat`'s shape: 256 x 256 unsigned bytes, 6..248 as the original's,
/// terrain-textures.md): ours, drawn from scratch. The sea reads it twice, scrolled in opposite directions, and
/// adds the two (`ground.wesl`'s `water_height_offset`), so it wants an irregular, turbulent field with no
/// direction of its own: periodic gradient noise with random gradient angles (`gradient_noise`) over five
/// octaves, broad swells to fine chop, its coordinates warped by two more such fields (`WATER_WARP`) into
/// swirls, and a share of ridged noise (`WATER_RIDGES`) for sharper crests. Tiles seamlessly: every octave's
/// lattice period divides the tile. Stretched to `WATER_RANGE`, its values bell-shaped round the middle.
fn water_noise(seed: u32) -> Vec<u8> {
    let field: Vec<f32> = (0..DISP_SIZE * DISP_SIZE)
        .map(|i| {
            let (u, v) = (
                (i % DISP_SIZE) as f32 / DISP_SIZE as f32,
                (i / DISP_SIZE) as f32 / DISP_SIZE as f32,
            );
            let (wu, wv) = (
                fractal(u, v, 4, 3, seed ^ 0x3A11),
                fractal(u, v, 4, 3, seed ^ 0x7C05),
            );
            let (u, v) = (u + WATER_WARP * wu, v + WATER_WARP * wv);
            let swell = fractal(u, v, 4, 5, seed);
            let ridges = 1.0 - 2.0 * fractal(u, v, 8, 3, seed ^ 0x51D6).abs();
            swell * (1.0 - WATER_RIDGES) + ridges * WATER_RIDGES * 0.5
        })
        .collect();
    let (lo, hi) = field
        .iter()
        .fold((f32::MAX, f32::MIN), |(lo, hi), &v| (lo.min(v), hi.max(v)));
    let (first, last) = (*WATER_RANGE.start() as f32, *WATER_RANGE.end() as f32);
    field
        .iter()
        .map(|&v| (first + (v - lo) / (hi - lo).max(1e-6) * (last - first)).round() as u8)
        .collect()
}

/// The original sea texture's value range (terrain-textures.md: `watdisp.dat`, unsigned 6..248).
const WATER_RANGE: std::ops::RangeInclusive<u8> = 6..=248;
/// How far the sea texture's coordinates are pushed by its warp fields, in tiles.
const WATER_WARP: f32 = 0.06;
/// The ridged noise's share of the sea texture.
const WATER_RIDGES: f32 = 0.3;

/// `octaves` of `gradient_noise` at (u, v) in tiles, the first `period` lattice cells across the tile, each
/// next one twice as fine and half as strong; about -1..1, seamless across the tile.
fn fractal(u: f32, v: f32, period: u32, octaves: u32, seed: u32) -> f32 {
    let (mut sum, mut amp, mut norm) = (0.0, 1.0, 0.0);
    for o in 0..octaves {
        let p = period << o;
        sum += amp * gradient_noise(u * p as f32, v * p as f32, p, seed.wrapping_add(o * 0x9E37));
        norm += amp;
        amp *= 0.5;
    }
    sum / norm
}

/// Gradient noise at (x, y) on a lattice wrapping every `period` cells: a random unit gradient per lattice
/// point (any angle, so no direction is favoured), blended with a quintic fade; about -1..1.
fn gradient_noise(x: f32, y: f32, period: u32, seed: u32) -> f32 {
    let (fx, fy) = (x.floor(), y.floor());
    let (tx, ty) = (x - fx, y - fy);
    let (cx, cy) = (
        (fx as i64).rem_euclid(period as i64) as u32,
        (fy as i64).rem_euclid(period as i64) as u32,
    );
    let corner = |dx: u32, dy: u32| {
        let a = hash01((cx + dx) % period, (cy + dy) % period, seed) * std::f32::consts::TAU;
        a.cos() * (tx - dx as f32) + a.sin() * (ty - dy as f32)
    };
    let fade = |t: f32| t * t * t * (t * (t * 6.0 - 15.0) + 10.0);
    let (sx, sy) = (fade(tx), fade(ty));
    let top = corner(0, 0) + (corner(1, 0) - corner(0, 0)) * sx;
    let bottom = corner(0, 1) + (corner(1, 1) - corner(0, 1)) * sx;
    (top + (bottom - top) * sy) * std::f32::consts::SQRT_2
}

/// `disp` as a cratered surface, like the moon's (ours: the original's files are a fixed, authored detail pattern;
/// this one is drawn from scratch): many small craters, fewer medium, a few large, each a bowl with a raised rim,
/// over a fine grain, wrapping round the tile. Signed (raw byte 0 the signed zero, wrapping to 255 going
/// negative). The shader reads it twice: as the row jitter, and from two neighbouring texels' difference as the
/// fine brightness detail (`(below - here) / 4` columns). The detail wants the full signed range, but a negative
/// value moves a row down, and on flat land by the shore that reaches the water rows (`DISP_AMPLITUDE`): so the
/// bowls are read as positive, up to the full range, and only the rims go negative, never past `-amplitude`.
fn crater_disp(seed: u32, amplitude: f32) -> Vec<u8> {
    crater_field(seed)
        .iter()
        .map(|&v| ((-v).max(-amplitude) * 127.0) as i32 as u8)
        .collect()
}

/// How many craters of each size, their radius range (texels) and how deep for their size.
const CRATERS: [(u32, f32, f32); 3] = [(420, 1.5, 5.0), (70, 6.0, 16.0), (8, 18.0, 40.0)];
/// The fine grain's share of the surface's swing.
const GRAIN: f32 = 0.12;

/// The cratered height field, `DISP_SIZE` square, wrapping: 0 the plain, the deepest bowl -1, rims above 0.
fn crater_field(seed: u32) -> Vec<f32> {
    let n = DISP_SIZE as i32;
    let mut h: Vec<f32> = (0..DISP_SIZE * DISP_SIZE)
        .map(|i| GRAIN * (value_noise(i % DISP_SIZE, i / DISP_SIZE, 4, seed ^ 0x6A1) - 0.5))
        .collect();
    let mut k = 0u32;
    for (count, small, large) in CRATERS {
        for _ in 0..count {
            k += 1;
            let r = small + (large - small) * hash01(k, 2, seed).powi(2);
            let (cx, cz) = (hash01(k, 0, seed) * n as f32, hash01(k, 1, seed) * n as f32);
            // Bigger craters a little deeper, not so much that they flatten the small ones' detail.
            let depth = r.powf(0.3);
            let reach = (r * 2.0).ceil() as i32;
            for dz in -reach..=reach {
                for dx in -reach..=reach {
                    let (x, z) = (cx as i32 + dx, cz as i32 + dz);
                    let d =
                        ((x as f32 + 0.5 - cx).powi(2) + (z as f32 + 0.5 - cz).powi(2)).sqrt() / r;
                    let bowl = if d < 1.0 { -(1.0 - d * d) } else { 0.0 };
                    let rim = 0.45 * (-((d - 1.0) / 0.3).powi(2)).exp();
                    let i = (z.rem_euclid(n) * n + x.rem_euclid(n)) as usize;
                    h[i] += depth * (bowl + rim) * 0.05;
                }
            }
        }
    }
    let deepest = -h.iter().copied().fold(0.0, f32::min).min(-1e-6);
    h.iter().map(|v| (v / deepest).clamp(-1.0, 1.0)).collect()
}

fn value_noise(x: usize, y: usize, period: usize, seed: u32) -> f32 {
    let cells = (DISP_SIZE / period) as u32;
    let (cx, cy) = ((x / period) as u32, (y / period) as u32);
    let (fx, fy) = (
        (x % period) as f32 / period as f32,
        (y % period) as f32 / period as f32,
    );
    let corner = |dx: u32, dy: u32| hash01((cx + dx) % cells, (cy + dy) % cells, seed);
    let smooth = |t: f32| t * t * (3.0 - 2.0 * t);
    let (sx, sy) = (smooth(fx), smooth(fy));
    let top = corner(0, 0) + (corner(1, 0) - corner(0, 0)) * sx;
    let bot = corner(0, 1) + (corner(1, 1) - corner(0, 1)) * sx;
    top + (bot - top) * sy
}

fn hash01(x: u32, y: u32, seed: u32) -> f32 {
    let mut v =
        x.wrapping_mul(0x9E37_79B1) ^ y.wrapping_mul(0x85EB_CA77) ^ seed.wrapping_mul(0xC2B2_AE3D);
    v ^= v >> 15;
    v = v.wrapping_mul(0x2C1B_3C6D);
    v ^= v >> 13;
    (v >> 8) as f32 / (1u32 << 24) as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn has_original_shape_and_is_deterministic() {
        let t = generate(1, Landscape::Meadow);
        assert_eq!(t.palette.len(), 256);
        assert_eq!(t.bigfade.len(), BIGFADE_WIDTH * BIGFADE_ROWS);
        assert_eq!(t.disp.len(), DISP_SIZE * DISP_SIZE);
        assert_eq!(t.bigfade, generate(1, Landscape::Meadow).bigfade);
    }

    #[test]
    fn water_rows_are_blue_and_land_is_not() {
        let t = generate(3, Landscape::Meadow);
        let [r, _, b] = t.shade(10, 0);
        assert!(b > r, "water is blue");
        let [r, _, b] = t.shade(BIGFADE_LAND_ROW + 2, 0);
        assert!(r > b, "shore is sand");
    }

    #[test]
    fn the_high_ground_band_is_not_always_snow_white() {
        // Not every seed should land on the one pure-white `HIGH_GROUND` entry (terrain-textures.md "Themes
        // seen": only one sampled theme clearly does this in the real game) - a handful of seeds should land on
        // every other entry too.
        let distinct: std::collections::HashSet<_> = (0..40)
            .map(|seed| band_colours(seed, Landscape::Meadow)[7])
            .collect();
        assert!(
            distinct.len() > 1,
            "varies across seeds instead of being hardcoded"
        );
    }

    #[test]
    fn the_high_ground_band_still_reads_lighter_than_rock_below_it() {
        for (seed, l) in (0..10).flat_map(|s| Landscape::ALL.map(|l| (s, l))) {
            let t = generate(seed, l);
            let sum = |c: [u8; 3]| c.iter().map(|&v| v as u32).sum::<u32>();
            assert!(
                sum(t.shade(BIGFADE_ROWS - 1, 0)) > sum(t.shade(860, 0)),
                "{l:?}, seed {seed}: the top band should still read lighter than rock, whichever tone it picked"
            );
        }
    }

    #[test]
    fn ordinary_modest_terrain_reads_as_grass_not_rock() {
        // The real row formula (`height + 75 + 75 if blend != 0`) adds ~150 to almost any non-flat land cell -
        // a modest hill (height 300) should still land in "grass", not the "dark grass"/"rock" bands the old,
        // uncalibrated boundaries pushed it into (docs/todo/terrain.md "Terrain").
        let row = 300 + 150; // altitude_cell's own formula, blend != 0
        let band = band_for(row as i32, row);
        assert_eq!(
            band, 4,
            "row {row} should fall in the \"grass\" band (index 4), not dark grass/rock"
        );
    }

    #[test]
    fn a_flat_land_cells_own_jitter_undershoot_still_reads_sandy_not_deep_water() {
        // sandbox_spells' reincarnation site (docs/todo/terrain.md "Terrain", 2026-10-21): flat land just above the
        // land/water threshold (height 64, blend 0 -> altitude 139) whose own `row_jitter` dips tens of rows
        // negative (this generator's low-frequency `disp` (then a smooth noise) commonly does, across a whole region, not just
        // scattered pixels) must not land on a row that reads as deep/shallow water - band index 0 or 1.
        let row = 139 - 35; // altitude 139, a realistic jitter undershoot observed in practice
        let band = band_for(row as i32, row);
        assert!(
            band >= 2,
            "row {row} (band {band}) should read as sand or better, not water"
        );
    }

    #[test]
    fn each_landscape_has_its_own_ground_and_only_lava_has_no_blue_sea() {
        let ground = Landscape::ALL.map(|l| generate(1, l).shade(450, 0));
        for (i, a) in ground.iter().enumerate() {
            for b in &ground[..i] {
                let apart: u32 = (0..3).map(|k| a[k].abs_diff(b[k]) as u32).sum();
                assert!(apart > 30, "{a:?} and {b:?} look alike");
            }
        }
        for l in Landscape::ALL {
            let [r, _, b] = generate(1, l).shade(0, 60);
            assert_eq!(r > b, l == Landscape::Lava, "{l:?}");
        }
    }

    #[test]
    fn snow_still_looks_white_in_ordinary_light() {
        let [r, g, b] = generate(1, Landscape::Snow).shade(450, 128);
        assert!(r.min(g).min(b) > 150, "{r} {g} {b}");
    }

    #[test]
    fn brightness_columns_darken() {
        let t = generate(5, Landscape::Meadow);
        let sum = |c: [u8; 3]| c.iter().map(|&v| v as u32).sum::<u32>();
        assert!(sum(t.shade(400, 0)) > sum(t.shade(400, 255)));
    }

    #[test]
    fn the_detail_is_craters_bowls_ringed_by_rims() {
        let f = crater_field(7);
        assert_eq!(f, crater_field(7));
        let n = DISP_SIZE as i32;
        // The deepest bowl: somewhere round it, a rim higher than the surface's mean.
        let low = (0..f.len()).min_by(|&a, &b| f[a].total_cmp(&f[b])).unwrap() as i32;
        let (lx, lz) = (low % n, low / n);
        let ring = (-60..=60)
            .flat_map(|dz| (-60..=60).map(move |dx| (dx, dz)))
            .filter(|&(dx, dz)| dx * dx + dz * dz > 25);
        assert_eq!(f[low as usize], -1.0, "the deepest bowl");
        assert!(
            ring.map(|(dx, dz)| f[((lz + dz).rem_euclid(n) * n + (lx + dx).rem_euclid(n)) as usize])
                .fold(f32::MIN, f32::max) > 0.1,
            "its raised rim"
        );
        assert!(f.iter().all(|v| (-1.0..=1.0).contains(v)));
    }

    fn sea(seed: u32) -> Vec<u8> {
        generate(seed, Landscape::Meadow).water
    }

    #[test]
    fn the_sea_texture_is_fixed_by_its_seed() {
        assert_eq!(sea(4), sea(4));
        assert_ne!(sea(4), sea(5));
        assert_eq!(sea(4).len(), DISP_SIZE * DISP_SIZE);
    }

    #[test]
    fn the_sea_texture_spans_the_original_range() {
        let w = sea(4);
        assert_eq!(*w.iter().min().unwrap(), 6);
        assert_eq!(*w.iter().max().unwrap(), 248);
    }

    /// Mean absolute difference between texels `(dx, dy)` apart, wrapping.
    fn roughness(w: &[u8], dx: usize, dy: usize) -> f32 {
        let n = DISP_SIZE;
        let at = |x: usize, y: usize| w[(y % n) * n + x % n] as f32;
        (0..n * n)
            .map(|i| (at(i % n, i / n) - at(i % n + dx, i / n + dy)).abs())
            .sum::<f32>()
            / (n * n) as f32
    }

    #[test]
    fn the_sea_texture_tiles_seamlessly() {
        let w = sea(4);
        let n = DISP_SIZE;
        let across = |x0: usize, x1: usize| {
            (0..n)
                .map(|y| (w[y * n + x0] as f32 - w[y * n + x1] as f32).abs())
                .sum::<f32>()
                / n as f32
        };
        let down = |y0: usize, y1: usize| {
            (0..n)
                .map(|x| (w[y0 * n + x] as f32 - w[y1 * n + x] as f32).abs())
                .sum::<f32>()
                / n as f32
        };
        let typical = roughness(&w, 1, 0).max(roughness(&w, 0, 1));
        assert!(across(n - 1, 0) < typical * 2.0, "no seam left to right");
        assert!(down(n - 1, 0) < typical * 2.0, "no seam top to bottom");
    }

    #[test]
    fn the_sea_texture_has_no_direction() {
        let w = sea(4);
        let (h, v, d1, d2) = (
            roughness(&w, 3, 0),
            roughness(&w, 0, 3),
            roughness(&w, 2, 2),
            roughness(&w, 2, 254),
        );
        let (lo, hi) = [h, v, d1, d2]
            .iter()
            .fold((f32::MAX, f32::MIN), |(lo, hi), &r| (lo.min(r), hi.max(r)));
        assert!(
            hi / lo < 1.25,
            "about as rough every way: {h} {v} {d1} {d2}"
        );
    }

    #[test]
    fn the_sea_texture_is_bell_shaped_round_the_middle() {
        let w = sea(4);
        let n = w.len() as f32;
        let mean = w.iter().map(|&v| v as f32).sum::<f32>() / n;
        let sd = (w.iter().map(|&v| (v as f32 - mean).powi(2)).sum::<f32>() / n).sqrt();
        assert!((100.0..=156.0).contains(&mean), "mean {mean}");
        assert!((18.0..=60.0).contains(&sd), "spread {sd}");
        let tails = w.iter().filter(|&&v| !(40..=216).contains(&v)).count() as f32 / n;
        assert!(tails < 0.05, "few values near the ends: {tails}");
    }

    #[test]
    fn the_open_sea_s_crests_and_troughs_stand_apart() {
        for l in Landscape::ALL {
            let t = generate(1, l);
            let lum = |c: [u8; 3]| 0.3 * c[0] as f32 + 0.59 * c[1] as f32 + 0.11 * c[2] as f32;
            let (crest, trough) = (t.shade(0, 60), t.shade(0, 200));
            assert!(
                lum(crest) - lum(trough) > 50.0,
                "{l:?}: crest {crest:?} trough {trough:?}"
            );
        }
    }

    #[test]
    fn disp_tiles_seamlessly() {
        let t = generate(7, Landscape::Meadow);
        let d = |x, y| t.disp(x, y) as i8 as i32;
        assert!((d(255, 10) - d(0, 10)).abs() < 40, "wraps without a seam");
    }
}
