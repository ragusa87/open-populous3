//! A level seen from above, to judge its land without starting the game: x to the right, z down, a cell `CELL_PIXELS`
//! wide. Heights in bands, a line between two, lit from the top left; red where nobody can walk; a faint line every 16
//! cells. Trees are small green dots, people dots and buildings squares in their tribe's colour.

use game_core::physics::walkable;
use game_core::terrain::Heightmap;
use pop3_format::level::{KIND_BUILDING, KIND_PERSON, KIND_SCENERY, MAP_SIZE};
use pop3_format::{Level, WORLD_UNITS_PER_CELL};

pub type Rgb = [u8; 3];

pub const CELL_PIXELS: usize = 8;
const SIDE: usize = MAP_SIZE * CELL_PIXELS;
const UNITS_PER_PIXEL: usize = WORLD_UNITS_PER_CELL as usize / CELL_PIXELS;
/// Height of one band.
const BAND: i32 = 64;
const SEA: Rgb = [58, 104, 150];
const STEEP: Rgb = [205, 60, 45];
const TREE: Rgb = [20, 75, 30];
const OUTLINE: Rgb = [20, 20, 20];
/// Wild people and what is nobody's.
const NOBODY: Rgb = [240, 240, 240];
const TRIBES: [Rgb; 4] = [[40, 90, 255], [255, 40, 40], [255, 225, 40], [60, 230, 70]];
/// The bands' colours, from the shore to the highest ground, shared out over the bands up to 1024.
const LAND: [Rgb; 6] = [
    [222, 206, 150],
    [150, 180, 95],
    [105, 150, 75],
    [165, 140, 90],
    [130, 105, 80],
    [235, 235, 235],
];
/// The heights from which each of `LAND` starts.
const FROM: [i32; 6] = [0, 64, 192, 384, 576, 832];

/// A square picture, `SIDE` pixels each way.
pub struct Picture {
    pixels: Vec<Rgb>,
}

/// `level` from above.
pub fn of(level: &Level) -> Picture {
    let terrain = Heightmap::from_heights(MAP_SIZE, level.heights.clone());
    let mut picture = Picture {
        pixels: (0..SIDE * SIDE)
            .map(|i| ground(&terrain, i % SIDE, i / SIDE))
            .collect(),
    };
    for kind in [KIND_SCENERY, KIND_BUILDING, KIND_PERSON] {
        for t in level.things.iter().filter(|t| t.kind == kind) {
            let owner = TRIBES.get(t.owner as usize).copied().unwrap_or(NOBODY);
            let at = (
                t.x as usize / UNITS_PER_PIXEL,
                t.z as usize / UNITS_PER_PIXEL,
            );
            match kind {
                KIND_BUILDING => picture.mark(at, 8, owner),
                KIND_PERSON => picture.mark(at, 3, owner),
                _ if t.tree_type().is_some_and(|tree| tree < 6) => picture.dot(at, 1, TREE),
                _ => {}
            }
        }
    }
    picture
}

/// The ground's colour at a pixel.
fn ground(terrain: &Heightmap, px: usize, pz: usize) -> Rgb {
    let height = |dx: usize, dz: usize| {
        let at = |p: usize| ((p % SIDE) * UNITS_PER_PIXEL + UNITS_PER_PIXEL / 2) as u32;
        terrain.height_at(at(px + dx), at(pz + dz), WORLD_UNITS_PER_CELL)
    };
    let (here, right, below) = (height(0, 0), height(1, 0), height(0, 1));
    let grid = px.is_multiple_of(16 * CELL_PIXELS) || pz.is_multiple_of(16 * CELL_PIXELS);
    let colour = if here <= 0 {
        SEA
    } else {
        let at = |p: usize| (p * UNITS_PER_PIXEL + UNITS_PER_PIXEL / 2) as u16;
        let flat = if walkable(terrain, (at(px), at(pz))) {
            band_colour(here)
        } else {
            STEEP
        };
        let lit = 100 + ((here - right) + (here - below)).clamp(-12, 12) * -3;
        let line = [right, below].iter().any(|h| h / BAND != here / BAND);
        scaled(flat, if line { lit * 3 / 4 } else { lit })
    };
    if grid { scaled(colour, 88) } else { colour }
}

fn band_colour(height: i32) -> Rgb {
    let height = height / BAND * BAND;
    let k = FROM.iter().rposition(|&from| height >= from).unwrap_or(0);
    LAND[k]
}

/// `colour` at `percent` of its brightness.
fn scaled(colour: Rgb, percent: i32) -> Rgb {
    colour.map(|c| (c as i32 * percent / 100).clamp(0, 255) as u8)
}

impl Picture {
    pub fn at(&self, x: usize, z: usize) -> Rgb {
        self.pixels[z % SIDE * SIDE + x % SIDE]
    }

    /// A square of `colour`, `half` pixels on each side of `centre`, going round the map's edges.
    fn dot(&mut self, centre: (usize, usize), half: usize, colour: Rgb) {
        for z in 0..=2 * half {
            for x in 0..=2 * half {
                let x = (centre.0 + x + SIDE - half) % SIDE;
                let z = (centre.1 + z + SIDE - half) % SIDE;
                self.pixels[z * SIDE + x] = colour;
            }
        }
    }

    /// The same with a dark edge.
    fn mark(&mut self, centre: (usize, usize), half: usize, colour: Rgb) {
        self.dot(centre, half, OUTLINE);
        self.dot(centre, half - 1, colour);
    }

    pub fn to_png(&self) -> Vec<u8> {
        let mut out = Vec::new();
        let mut encoder = png::Encoder::new(&mut out, SIDE as u32, SIDE as u32);
        encoder.set_color(png::ColorType::Rgb);
        encoder.set_depth(png::BitDepth::Eight);
        let written = encoder
            .write_header()
            .and_then(|mut w| w.write_image_data(self.pixels.as_flattened()));
        written.expect("a picture of a fixed size, written to memory");
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::land::{Land, Shore};
    use pop3_format::Thing;

    /// The middle of a cell, off the grid's lines.
    fn pixel(cell: usize) -> usize {
        cell * CELL_PIXELS + CELL_PIXELS / 2
    }

    #[test]
    fn sea_land_and_cliffs_look_different() {
        let mut level = Level::empty();
        for z in 20..40 {
            for x in 20..40 {
                level.heights[z * MAP_SIZE + x] = if x < 30 { 100 } else { 700 };
            }
        }
        let p = of(&level);
        assert_eq!(p.at(pixel(5), pixel(5)), SEA);
        assert_eq!(p.at(pixel(25), pixel(30)), LAND[1]);
        assert_eq!(p.at(pixel(35), pixel(30)), LAND[4]);
        let [r, g, b] = p.at(pixel(29), pixel(30));
        assert!(r > 3 * g / 2 && r > 3 * b / 2, "the step between them");
    }

    #[test]
    fn every_band_colour_starts_with_a_band() {
        assert!(FROM.iter().all(|f| f % BAND == 0));
        assert_eq!(
            [1, 63, 64, 1024].map(band_colour),
            [LAND[0], LAND[0], LAND[1], LAND[5]]
        );
    }

    #[test]
    fn things_show_in_their_tribe_s_colour_over_the_map_s_edge_too() {
        let mut land = Land::sea(1);
        let shore = [(118, 54), (10, 54), (10, 74), (118, 74)].map(|p| (p, Shore::Beach(3)));
        land.coast(&shore, 100);
        let mut level = land.into_level();
        level.push(Thing::at_cell(KIND_PERSON, 7, 1, (0, 64)));
        level.push(Thing::at_cell(KIND_BUILDING, 1, 0, (0, 60)));
        let p = of(&level);
        assert_eq!(p.at(pixel(0), pixel(64)), TRIBES[1]);
        assert_eq!(p.at(SIDE - 4, 60 * CELL_PIXELS), TRIBES[0]);
    }

    #[test]
    fn a_picture_is_a_png_of_the_whole_map() {
        let bytes = of(&Level::empty()).to_png();
        let info = png::Decoder::new(std::io::Cursor::new(bytes))
            .read_info()
            .unwrap();
        assert_eq!((info.info().width, info.info().height), (1024, 1024));
    }
}
