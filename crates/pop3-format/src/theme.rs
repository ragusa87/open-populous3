//! Landscape theme files from `data/` (one set per theme char `0-9a-z`):
//! `pal0-X.dat` palette, `bigf0-X.dat` height x brightness colour table,
//! `disp0-X.dat` detail noise, `sky0-X.dat` clouds, and `watdisp.dat` (the sea's noise, one file
//! for all themes). See docs/specs/terrain-textures.md.

use crate::level::LevelError;
use std::path::Path;

pub const BIGFADE_WIDTH: usize = 256;
pub const BIGFADE_ROWS: usize = 1152;
/// Rows below this are water/shore; land starts here.
pub const BIGFADE_LAND_ROW: usize = 128;
pub const DISP_SIZE: usize = 256;
/// `cliff0-X.dat` (terrain-textures.md "cliff"): `cliff[row * CLIFF_WIDTH + colour]`, row = blend / 4 (0..63),
/// colour a land colour (bigfade output, < `CLIFF_WIDTH`).
pub const CLIFF_ROWS: usize = 64;
pub const CLIFF_WIDTH: usize = 128;
/// `fade0-X.dat` (terrain-textures.md "fade"): a palette-space light table for object/sprite shading and fog of
/// war, loaded but not consumed by this renderer yet (docs/todo/terrain.md "Terrain").
pub const FADE_ROWS: usize = 64;
pub const FADE_WIDTH: usize = 256;
/// Water displacement, shared by every theme (same size as `disp`).
pub const WATER_FILE: &str = "watdisp.dat";
/// `sky0-X.dat`: 512 x 512 values 0..15, colour `palette[SKY_PALETTE + v]`.
pub const SKY_SIZE: usize = 512;
pub const SKY_PALETTE: usize = 112;
/// Theme 0's older sky: 640 x 480 raw palette indices.
pub const OLD_SKY: (usize, usize) = (640, 480);

#[derive(Clone, Debug)]
pub struct Theme {
    pub palette: Vec<[u8; 3]>,
    /// `BIGFADE_ROWS` rows (height) of `BIGFADE_WIDTH` palette indices (0 bright .. 255 dark).
    pub bigfade: Vec<u8>,
    pub disp: Vec<u8>,
    /// Sea noise (`watdisp.dat`, 256 x 256), picks the water row; `disp` when the file is missing.
    pub water: Vec<u8>,
    /// `CLIFF_ROWS` rows of `CLIFF_WIDTH` land-colour remaps ("cliff" above); identity (every row the same as
    /// row 0, `colour -> colour`) until `with_cliff` loads the real file.
    pub cliff: Vec<u8>,
    /// `FADE_ROWS` rows of `FADE_WIDTH` palette-index remaps ("fade" above), loaded but not consumed by this
    /// renderer yet; identity until `with_fade` loads the real file.
    pub fade: Vec<u8>,
}

/// Theme index (from the level header) to its file suffix: 0-9 then a-z.
pub fn theme_char(index: u8) -> char {
    std::char::from_digit(index as u32 % 36, 36).unwrap_or('0')
}

/// How much the `disp` noise jitters a bigfade row at that altitude index (terrain-textures.md "disp",
/// rev/terrain.md "Terrain land colour"): flat 320 below row 129, a +3/row ramp to 1024 at row 362, flat
/// above - the same raw `disp` byte barely moves the row on low/flat ground and up to ~3.2x as much on high
/// ground. A fixed curve baked once at level load in the original, a pure function of `row` here.
pub fn disp_sensitivity(row: usize) -> i32 {
    (3 * row as i32 - 64).clamp(320, 1024)
}

/// The index of `palette`'s entry nearest `rgb` (squared RGB distance, the first on a tie): how the original picks
/// its UI colour entries (rev/menus.md "Encyclopaedia", "UI colour entries").
pub fn nearest_entry(palette: &[[u8; 3]], rgb: [u8; 3]) -> usize {
    let dist = |c: &[u8; 3]| -> u32 {
        (0..3)
            .map(|k| (c[k] as i32 - rgb[k] as i32).pow(2) as u32)
            .sum()
    };
    palette
        .iter()
        .enumerate()
        .min_by_key(|&(i, c)| (dist(c), i))
        .map_or(0, |(i, _)| i)
}

impl Theme {
    pub fn parse(pal: &[u8], bigfade: &[u8], disp: &[u8]) -> Result<Self, LevelError> {
        let check = |d: &[u8], n: usize| {
            if d.len() < n {
                Err(LevelError::BadSize {
                    expected: n,
                    got: d.len(),
                })
            } else {
                Ok(())
            }
        };
        check(pal, 1024)?;
        check(bigfade, BIGFADE_WIDTH * BIGFADE_ROWS)?;
        check(disp, DISP_SIZE * DISP_SIZE)?;
        let identity =
            |width: usize, rows: usize| (0..rows * width).map(|i| (i % width) as u8).collect();
        Ok(Theme {
            palette: pal
                .as_chunks::<4>()
                .0
                .iter()
                .take(256)
                .map(|c| [c[0], c[1], c[2]])
                .collect(),
            bigfade: bigfade[..BIGFADE_WIDTH * BIGFADE_ROWS].to_vec(),
            disp: disp[..DISP_SIZE * DISP_SIZE].to_vec(),
            water: disp[..DISP_SIZE * DISP_SIZE].to_vec(),
            cliff: identity(CLIFF_WIDTH, CLIFF_ROWS),
            fade: identity(FADE_WIDTH, FADE_ROWS),
        })
    }

    /// Uses `watdisp` as the sea noise.
    pub fn with_water(self, watdisp: &[u8]) -> Result<Self, LevelError> {
        let water = watdisp
            .get(..DISP_SIZE * DISP_SIZE)
            .ok_or(LevelError::BadSize {
                expected: DISP_SIZE * DISP_SIZE,
                got: watdisp.len(),
            })?;
        Ok(Theme {
            water: water.to_vec(),
            ..self
        })
    }

    /// Uses `cliff0-X.dat` for the cliff/lava/ash remap (terrain-textures.md "cliff").
    pub fn with_cliff(self, data: &[u8]) -> Result<Self, LevelError> {
        let cliff = data
            .get(..CLIFF_WIDTH * CLIFF_ROWS)
            .ok_or(LevelError::BadSize {
                expected: CLIFF_WIDTH * CLIFF_ROWS,
                got: data.len(),
            })?;
        Ok(Theme {
            cliff: cliff.to_vec(),
            ..self
        })
    }

    /// Uses `fade0-X.dat` (terrain-textures.md "fade"), loaded but not consumed yet.
    pub fn with_fade(self, data: &[u8]) -> Result<Self, LevelError> {
        let fade = data
            .get(..FADE_WIDTH * FADE_ROWS)
            .ok_or(LevelError::BadSize {
                expected: FADE_WIDTH * FADE_ROWS,
                got: data.len(),
            })?;
        Ok(Theme {
            fade: fade.to_vec(),
            ..self
        })
    }

    pub fn load(data_dir: &Path, index: u8) -> Result<Self, LevelError> {
        let c = theme_char(index);
        let read = |p: &str| std::fs::read(data_dir.join(format!("{p}0-{c}.dat")));
        let theme = Self::parse(&read("pal")?, &read("bigf")?, &read("disp")?)?;
        let theme = match read("cliff") {
            Ok(d) => theme.with_cliff(&d)?,
            Err(_) => theme,
        };
        let theme = match read("fade") {
            Ok(d) => theme.with_fade(&d)?,
            Err(_) => theme,
        };
        match crate::find_file(data_dir, WATER_FILE).map(std::fs::read) {
            Some(Ok(w)) => theme.with_water(&w),
            _ => Ok(theme),
        }
    }

    /// RGB for a bigfade row (clamped) and brightness column (0 = brightest).
    pub fn shade(&self, row: usize, brightness: u8) -> [u8; 3] {
        let row = row.min(BIGFADE_ROWS - 1);
        self.palette[self.bigfade[row * BIGFADE_WIDTH + brightness as usize] as usize]
    }

    /// `bigfade` read as one flat array (terrain-textures.md "bigfade"/"Our bake"): the original's own row-jitter
    /// is added directly to this flat index rather than to the row alone, so a large jitter or brightness value
    /// can legitimately roll over into the next row - not guarded against there, so not guarded against here
    /// either, only clamped to the table's own bounds.
    pub fn bigfade_flat(&self, index: i32) -> u8 {
        let max = (self.bigfade.len() - 1) as i32;
        self.bigfade[index.clamp(0, max) as usize]
    }

    /// The cliff/lava/ash remap (terrain-textures.md "cliff"): `row` = blend / 4 (0..63), `colour` a land colour
    /// (a `shade`/`bigfade_flat` output < `CLIFF_WIDTH`) - anything else (a water colour) passes through
    /// unchanged, the table has no entry for it.
    pub fn cliff(&self, row: usize, colour: u8) -> u8 {
        if colour as usize >= CLIFF_WIDTH {
            return colour;
        }
        let row = row.min(CLIFF_ROWS - 1);
        self.cliff[row * CLIFF_WIDTH + colour as usize]
    }

    /// Detail noise, wraps.
    pub fn disp(&self, x: usize, y: usize) -> u8 {
        self.disp[(y % DISP_SIZE) * DISP_SIZE + x % DISP_SIZE]
    }

    /// Mean of the detail noise: the files are not centred on 128 (theme 1: 88, theme 5: 162).
    pub fn disp_mean(&self) -> i32 {
        (self.disp.iter().map(|&d| d as u64).sum::<u64>() / self.disp.len().max(1) as u64) as i32
    }

    /// Sea noise, wraps.
    pub fn water(&self, x: usize, y: usize) -> u8 {
        self.water[(y % DISP_SIZE) * DISP_SIZE + x % DISP_SIZE]
    }

    /// The sea's own ripple/shimmer (rev/terrain.md "Water rendering (watdisp.dat)"): two reads of `water`,
    /// each scrolled `turn % 256` texels along the texture's own diagonal, in opposite directions, summed -
    /// `(x, y)` the same per-pixel coordinate `disp`/`water` are already sampled at elsewhere (`terrain_texture::
    /// PX_PER_CELL`). Returns `(height_offset, light)`: a small ripple height and a brightness-like "shimmer"
    /// clamped 1..32, the only two values the traced exe pseudocode computes directly.
    ///
    /// Confirmed by [peterderivaz/populous](https://github.com/peterderivaz/populous) (README "References") what
    /// consumes them: `height_offset` displaces the sea's own vertex altitude (`ground.wesl`'s `vertex`, via
    /// `water_height_offset` - a `textureSampleLevel`-based mirror of this same formula, since this Rust function
    /// itself is never called by the renderer, no GPU in `cargo test`), and the sea's lighting is then computed
    /// from THAT adjusted altitude instead of the land's real (flat, for open sea) terrain height - the same
    /// `game_core::shading::cell_light` formula, just fed a different height field (`ground.wesl`'s `water_light`
    /// mirrors it directly, not this struct's own `light` return value, which stays a left-over of the original
    /// pseudocode trace rather than what the shader actually uses for brightness).
    ///
    /// Reads `water` unsigned, like `Theme::water` always has (terrain-textures.md "watdisp.dat": measured
    /// unsigned, 6..248) - so `light`'s own lower clamp (1) is never actually reached, 16 (sum == 0) is the real
    /// floor; only relevant if a future trace finds the exe reads these two bytes signed instead, as it does for
    /// `disp`.
    pub fn water_shimmer(&self, x: i32, y: i32, turn: u32) -> (i32, i32) {
        let shift = (turn % 256) as i32;
        let at = |x: i32, y: i32| {
            self.water(
                x.rem_euclid(DISP_SIZE as i32) as usize,
                y.rem_euclid(DISP_SIZE as i32) as usize,
            ) as i32
        };
        let sum = at(x - shift, y - shift) + at(x + shift, y + shift);
        (sum / 8, (sum / 16 + 16).clamp(1, 32))
    }
}

/// A theme's sky: a tiling cloud layer, RGB row-major.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sky {
    pub width: usize,
    pub height: usize,
    pub rgb: Vec<[u8; 3]>,
}

impl Sky {
    /// `sky0-X.dat` with the theme's palette: 512 x 512 sky values (`palette[112 + v]`), or theme
    /// 0's 640 x 480 raw indices.
    pub fn parse(data: &[u8], palette: &[[u8; 3]]) -> Result<Self, LevelError> {
        let colour = |i: usize| palette.get(i).copied().unwrap_or_default();
        let (width, height, base) = match data.len() {
            n if n == SKY_SIZE * SKY_SIZE => (SKY_SIZE, SKY_SIZE, SKY_PALETTE),
            n if n == OLD_SKY.0 * OLD_SKY.1 => (OLD_SKY.0, OLD_SKY.1, 0),
            n => {
                return Err(LevelError::BadSize {
                    expected: SKY_SIZE * SKY_SIZE,
                    got: n,
                });
            }
        };
        let rgb = data
            .iter()
            .map(|&v| {
                colour(
                    base + if base == 0 {
                        v as usize
                    } else {
                        v as usize & 15
                    },
                )
            })
            .collect();
        Ok(Sky { width, height, rgb })
    }

    pub fn load(data_dir: &Path, index: u8, palette: &[[u8; 3]]) -> Result<Self, LevelError> {
        let name = format!("sky0-{}.dat", theme_char(index));
        Self::parse(
            &std::fs::read(
                crate::find_file(data_dir, &name).unwrap_or_else(|| data_dir.join(name)),
            )?,
            palette,
        )
    }
}

/// A theme's three sky pictures (rev/terrain.md "Sky (D3D)"), PNG files as they are in `d3d/`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SkyPictures {
    /// `DSky0-Xb`: fixed on screen, opaque.
    pub backdrop: Vec<u8>,
    /// `DSky0-X1`, then `DSky0-X2` over it: clouds.
    pub near: Vec<u8>,
    pub far: Vec<u8>,
}

impl SkyPictures {
    /// None when any of the three is missing.
    pub fn load(data_dir: &Path, index: u8) -> Option<Self> {
        let read = |part: char| {
            let name = format!("DSky0-{}{part}.png", theme_char(index));
            std::fs::read(crate::find_file(&data_dir.join("d3d"), &name)?).ok()
        };
        Some(SkyPictures {
            backdrop: read('b')?,
            near: read('1')?,
            far: read('2')?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_theme_s_sky_needs_its_three_pictures() {
        let dir = std::env::temp_dir().join(format!("pop3-sky-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("d3d")).unwrap();
        let put = |name: &str| std::fs::write(dir.join("d3d").join(name), name).unwrap();
        put("DSky0-1b.PNG");
        put("DSkY0-11.png");
        assert_eq!(SkyPictures::load(&dir, 1), None);
        put("DSky0-12.PNG");
        let sky = SkyPictures::load(&dir, 1).unwrap();
        assert_eq!(sky.near, b"DSkY0-11.png");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn nearest_entry_takes_the_closest_colour_the_first_on_a_tie() {
        let pal = [[0, 0, 0], [250, 250, 250], [10, 10, 10], [250, 250, 250]];
        assert_eq!(nearest_entry(&pal, [255, 255, 255]), 1);
        assert_eq!(nearest_entry(&pal, [12, 12, 12]), 2);
        assert_eq!(nearest_entry(&[], [1, 2, 3]), 0);
    }

    #[test]
    fn theme_chars() {
        assert_eq!(theme_char(0), '0');
        assert_eq!(theme_char(12), 'c');
        assert_eq!(theme_char(35), 'z');
    }

    #[test]
    fn disp_mean_is_the_files_own_average_not_assumed_centred_on_128() {
        let mut disp = vec![60u8; DISP_SIZE * DISP_SIZE];
        disp[0] = 60 + 128;
        let big = vec![0u8; BIGFADE_WIDTH * BIGFADE_ROWS];
        let t = Theme::parse(&[0; 1024], &big, &disp).unwrap();
        assert_eq!(t.disp_mean(), 60);
    }

    #[test]
    fn sky_values_are_palette_112_up() {
        let mut palette = vec![[0u8; 3]; 256];
        palette[112 + 4] = [10, 20, 30];
        palette[4] = [99, 99, 99];
        let mut data = vec![0u8; SKY_SIZE * SKY_SIZE];
        data[1] = 4;
        let sky = Sky::parse(&data, &palette).unwrap();
        assert_eq!(
            (sky.width, sky.height, sky.rgb[1]),
            (512, 512, [10, 20, 30])
        );
        let old = Sky::parse(&vec![4u8; 640 * 480], &palette).unwrap();
        assert_eq!(
            (old.width, old.rgb[0]),
            (640, [99, 99, 99]),
            "theme 0: raw indices"
        );
        assert!(Sky::parse(&[0; 100], &palette).is_err());
    }

    #[test]
    fn shade_uses_palette() {
        let mut pal = vec![0u8; 1024];
        pal[4 * 7..4 * 7 + 3].copy_from_slice(&[1, 2, 3]);
        let mut big = vec![0u8; BIGFADE_WIDTH * BIGFADE_ROWS];
        big[(BIGFADE_ROWS - 1) * BIGFADE_WIDTH + 5] = 7;
        let t = Theme::parse(&pal, &big, &[0; DISP_SIZE * DISP_SIZE]).unwrap();
        assert_eq!(t.shade(5000, 5), [1, 2, 3], "row clamps");
        assert!(Theme::parse(&pal, &[], &[]).is_err());
        assert_eq!(t.water(3, 4), 0, "disp until a watdisp is given");
        let mut wat = vec![0u8; DISP_SIZE * DISP_SIZE];
        wat[4 * DISP_SIZE + 3] = 200;
        let t = t.with_water(&wat).unwrap();
        assert_eq!(
            (t.water(3, 4), t.water(3 + DISP_SIZE, 4), t.disp(3, 4)),
            (200, 200, 0)
        );
        assert!(t.with_water(&[1, 2]).is_err());
    }

    #[test]
    fn cliff_is_identity_until_a_real_file_is_loaded() {
        let t = Theme::parse(
            &[0; 1024],
            &vec![0; BIGFADE_WIDTH * BIGFADE_ROWS],
            &[0; DISP_SIZE * DISP_SIZE],
        )
        .unwrap();
        assert_eq!(
            (t.cliff(0, 5), t.cliff(63, 5)),
            (5, 5),
            "identity row, every row the same"
        );
        assert_eq!(
            t.cliff(0, 200),
            200,
            "not a land colour (>= CLIFF_WIDTH): passed through"
        );
    }

    #[test]
    fn with_cliff_loads_the_real_table_rows_clamp_and_sizes_are_checked() {
        let t = Theme::parse(
            &[0; 1024],
            &vec![0; BIGFADE_WIDTH * BIGFADE_ROWS],
            &[0; DISP_SIZE * DISP_SIZE],
        )
        .unwrap();
        let mut data = vec![0u8; CLIFF_WIDTH * CLIFF_ROWS];
        data[5 * CLIFF_WIDTH + 7] = 99;
        data[(CLIFF_ROWS - 1) * CLIFF_WIDTH + 7] = 42;
        let t = t.with_cliff(&data).unwrap();
        assert_eq!(t.cliff(5, 7), 99);
        assert_eq!(t.cliff(500, 7), 42, "row clamps to the last one");
        assert!(
            Theme::parse(
                &[0; 1024],
                &vec![0; BIGFADE_WIDTH * BIGFADE_ROWS],
                &[0; DISP_SIZE * DISP_SIZE]
            )
            .unwrap()
            .with_cliff(&[1, 2])
            .is_err()
        );
    }

    #[test]
    fn with_fade_checks_its_size_but_nothing_reads_it_yet() {
        let t = Theme::parse(
            &[0; 1024],
            &vec![0; BIGFADE_WIDTH * BIGFADE_ROWS],
            &[0; DISP_SIZE * DISP_SIZE],
        )
        .unwrap();
        assert!(
            t.clone()
                .with_fade(&vec![0; FADE_WIDTH * FADE_ROWS])
                .is_ok()
        );
        assert!(t.with_fade(&[1, 2]).is_err());
    }

    #[test]
    fn bigfade_flat_reads_the_table_as_one_array_and_clamps_at_its_bounds() {
        let mut big = vec![0u8; BIGFADE_WIDTH * BIGFADE_ROWS];
        big[300] = 9;
        big[BIGFADE_WIDTH * BIGFADE_ROWS - 1] = 77;
        let t = Theme::parse(&[0; 1024], &big, &[0; DISP_SIZE * DISP_SIZE]).unwrap();
        assert_eq!(t.bigfade_flat(300), 9);
        assert_eq!(t.bigfade_flat(-5), t.bigfade_flat(0), "clamps below zero");
        assert_eq!(
            t.bigfade_flat(1_000_000),
            77,
            "clamps past the end, a large jitter rolls no further"
        );
    }

    #[test]
    fn water_shimmer_at_turn_zero_reads_the_same_texel_twice() {
        let mut big = vec![0u8; BIGFADE_WIDTH * BIGFADE_ROWS];
        big[0] = 0;
        let mut wat = vec![0u8; DISP_SIZE * DISP_SIZE];
        wat[4 * DISP_SIZE + 3] = 200;
        let t = Theme::parse(&[0; 1024], &big, &[0; DISP_SIZE * DISP_SIZE])
            .unwrap()
            .with_water(&wat)
            .unwrap();
        assert_eq!(
            t.water_shimmer(3, 4, 0),
            (200 * 2 / 8, (200 * 2 / 16 + 16i32).clamp(1, 32))
        );
    }

    #[test]
    fn water_shimmer_scrolls_diagonally_one_texel_per_turn_in_opposite_directions() {
        let mut wat = vec![0u8; DISP_SIZE * DISP_SIZE];
        wat[4 * DISP_SIZE + 3] = 10; // (x=3, y=4)
        wat[6 * DISP_SIZE + 5] = 20; // (x=5, y=6): one turn's shift away from (4,5) on the diagonal
        let t = Theme::parse(
            &[0; 1024],
            &vec![0; BIGFADE_WIDTH * BIGFADE_ROWS],
            &[0; DISP_SIZE * DISP_SIZE],
        )
        .unwrap()
        .with_water(&wat)
        .unwrap();
        // At (4, 5), turn 1: sample "-" reads (3, 4) (= 10), sample "+" reads (5, 6) (= 20).
        assert_eq!(
            t.water_shimmer(4, 5, 1),
            ((10 + 20) / 8, ((10 + 20) / 16 + 16i32).clamp(1, 32))
        );
    }

    #[test]
    fn water_shimmer_wraps_every_256_turns() {
        let mut wat = vec![0u8; DISP_SIZE * DISP_SIZE];
        wat[7 * DISP_SIZE + 7] = 55;
        let t = Theme::parse(
            &[0; 1024],
            &vec![0; BIGFADE_WIDTH * BIGFADE_ROWS],
            &[0; DISP_SIZE * DISP_SIZE],
        )
        .unwrap()
        .with_water(&wat)
        .unwrap();
        assert_eq!(
            t.water_shimmer(10, 10, 5),
            t.water_shimmer(10, 10, 5 + 256),
            "turn % 256 repeats"
        );
    }

    #[test]
    fn water_shimmer_light_is_16_at_its_lowest_and_clamps_at_32() {
        // Both reads unsigned (terrain-textures.md "watdisp.dat": unsigned), so `sum` never goes negative and
        // the formula's own lower clamp (1) is never actually reached - 16 (sum == 0) is the real floor.
        let t = Theme::parse(
            &[0; 1024],
            &vec![0; BIGFADE_WIDTH * BIGFADE_ROWS],
            &vec![0; DISP_SIZE * DISP_SIZE],
        )
        .unwrap()
        .with_water(&vec![0; DISP_SIZE * DISP_SIZE])
        .unwrap();
        assert_eq!(
            t.water_shimmer(0, 0, 0),
            (0, 16),
            "sum 0: height_offset 0, light at its own floor"
        );
        let t = t.with_water(&vec![255; DISP_SIZE * DISP_SIZE]).unwrap();
        assert_eq!(t.water_shimmer(0, 0, 0).1, 32, "sum 510: light ceils at 32");
    }

    #[test]
    fn disp_sensitivity_is_flat_below_129_ramps_then_flat_above_362() {
        assert_eq!(disp_sensitivity(0), 320);
        assert_eq!(disp_sensitivity(128), 320);
        assert_eq!(disp_sensitivity(200), 3 * 200 - 64);
        assert_eq!(disp_sensitivity(362), 1022);
        assert_eq!(disp_sensitivity(1000), 1024);
    }
}
