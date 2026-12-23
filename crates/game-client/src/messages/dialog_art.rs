//! The message dialog's look from the install (rev/ui.md "Message dialog assets and colours", "Dialog layout"
//! [exe, files]): the info-window frame and its fill tile from `hfx0-0.dat` at 33 % over the scene, the text in the
//! `f00t3` glyphs (`f00t4` under 640x480), every pixel through the level's palette. Pure: composes RGBA pictures in
//! 640x480 units.

use pop3_format::{Sprite, SpriteBank};

/// The frame's sprites: corners, the two tiles of each edge (`[even, odd]`), and the fill.
pub const CORNERS: [usize; 4] = [1450, 1451, 1452, 1453];
pub const TOP: [usize; 2] = [1454, 1455];
pub const BOTTOM: [usize; 2] = [1456, 1457];
pub const LEFT: [usize; 2] = [1458, 1459];
pub const RIGHT: [usize; 2] = [1460, 1461];
pub const FILL: usize = 1462;
/// The frame and the fill's opacity over the scene (85 of 255).
pub const SEE_THROUGH: u8 = 85;
/// The dialog fonts, at 640x480 or more and under it.
pub const FONT_BIG: &str = "f00t3-0.dat";
pub const FONT_SMALL: &str = "f00t4-0.dat";

/// A picture, `w` x `h` RGBA rows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Picture {
    pub w: usize,
    pub h: usize,
    pub rgba: Vec<u8>,
}

impl Picture {
    pub fn new(w: usize, h: usize) -> Self {
        Picture {
            w,
            h,
            rgba: vec![0; w * h * 4],
        }
    }

    /// `s` with its top-left at (`x`, `y`), each pixel its palette colour at `alpha`, clipped.
    pub fn blit(&mut self, s: &Sprite, palette: &[[u8; 3]], x: i32, y: i32, alpha: u8) {
        for (i, p) in s.pixels.iter().enumerate() {
            let (px, py) = (x + (i % s.width) as i32, y + (i / s.width) as i32);
            let (Some(p), true) = (
                p,
                (0..self.w as i32).contains(&px) && (0..self.h as i32).contains(&py),
            ) else {
                continue;
            };
            let [r, g, b] = palette.get(*p as usize).copied().unwrap_or([0, 0, 0]);
            let k = (py as usize * self.w + px as usize) * 4;
            self.rgba[k..k + 4].copy_from_slice(&[r, g, b, alpha]);
        }
    }
}

/// A character's glyph in a 224-glyph font: Latin-1 from 0x20, anything else as '?'.
pub fn glyph(c: char) -> usize {
    match c as u32 {
        n @ 0x20..=0xFF => (n - 0x20) as usize,
        _ => glyph('?'),
    }
}

/// How wide `text` is in `font`.
pub fn text_width(font: &SpriteBank, text: &str) -> i32 {
    text.chars()
        .filter_map(|c| font.sprites.get(glyph(c)))
        .map(|s| s.width as i32)
        .sum()
}

/// The font's letter "A": its width and height (`aw`, `ah`).
pub fn letter_a(font: &SpriteBank) -> (i32, i32) {
    font.sprites
        .get(glyph('A'))
        .map_or((8, 12), |s| (s.width as i32, s.height as i32))
}

/// `text` wrapped at spaces to lines no wider than `width` (a word wider than that alone on its line); its own line
/// breaks kept.
pub fn wrap(font: &SpriteBank, text: &str, width: i32) -> Vec<String> {
    let mut lines = Vec::new();
    for para in text.split('\n') {
        let mut line = String::new();
        for word in para.split_whitespace() {
            let candidate = if line.is_empty() {
                word.to_string()
            } else {
                format!("{line} {word}")
            };
            if !line.is_empty() && text_width(font, &candidate) > width {
                lines.push(std::mem::take(&mut line));
                line = word.to_string();
            } else {
                line = candidate;
            }
        }
        lines.push(line);
    }
    lines
}

/// `lines` drawn left-aligned, one `ah` apart, opaque in the glyphs' own colours.
pub fn render_text(font: &SpriteBank, palette: &[[u8; 3]], lines: &[String]) -> Picture {
    let (_, ah) = letter_a(font);
    let w = lines
        .iter()
        .map(|l| text_width(font, l))
        .max()
        .unwrap_or(0)
        .max(1);
    let mut pic = Picture::new(w as usize, (ah * lines.len().max(1) as i32) as usize);
    for (row, line) in lines.iter().enumerate() {
        let mut x = 0;
        for c in line.chars() {
            if let Some(s) = font.sprites.get(glyph(c)) {
                pic.blit(s, palette, x, row as i32 * ah, 255);
                x += s.width as i32;
            }
        }
    }
    pic
}

/// The tile of an edge at index `i` along it: the even or odd sprite.
fn edge(pair: [usize; 2], i: i32) -> usize {
    pair[(i % 2) as usize]
}

/// The box of `cols` x `rows` tiles of `tile` pixels: corners, the top and bottom edges alternating along them (odd
/// tiles the second sprite), the side edges all of one sprite (the second when `cols` is even or at most 2), the fill
/// tile repeated over the inner tiles [guess: repeated, not stretched]; all at `SEE_THROUGH`.
pub fn render_box(
    hfx: &SpriteBank,
    palette: &[[u8; 3]],
    (cols, rows): (i32, i32),
    tile: (i32, i32),
) -> Picture {
    let (tw, th) = tile;
    let mut pic = Picture::new((cols * tw) as usize, (rows * th) as usize);
    let put = |pic: &mut Picture, i: usize, x: i32, y: i32| {
        if let Some(s) = hfx.sprites.get(i) {
            pic.blit(s, palette, x * tw, y * th, SEE_THROUGH);
        }
    };
    for y in 1..rows - 1 {
        for x in 1..cols - 1 {
            put(&mut pic, FILL, x, y);
        }
    }
    for x in 1..cols - 1 {
        put(&mut pic, edge(TOP, x), x, 0);
        put(&mut pic, edge(BOTTOM, x), x, rows - 1);
    }
    let side = usize::from(cols % 2 == 0 || cols <= 2);
    for y in 1..rows - 1 {
        put(&mut pic, LEFT[side], 0, y);
        put(&mut pic, RIGHT[side], cols - 1, y);
    }
    for (k, (x, y)) in [(0, 0), (cols - 1, 0), (0, rows - 1), (cols - 1, rows - 1)]
        .into_iter()
        .enumerate()
    {
        put(&mut pic, CORNERS[k], x, y);
    }
    pic
}

/// The dialog's measures (640x480 units) from its text block and labels (rev/ui.md "Dialog layout"): padding
/// `1.5 aw`, button height `1.375 ah`, each button its label plus two button heights wide, `3 aw` apart; the box the
/// wider of the text and the button row plus 4 paddings, the text, a button and 5 paddings high, in whole tiles.
#[derive(Clone, Debug, PartialEq)]
pub struct Measures {
    pub pad: f32,
    pub button_h: f32,
    pub button_w: Vec<f32>,
    pub gap: f32,
    pub tiles: (i32, i32),
}

impl Measures {
    /// The buttons' row, gaps included.
    pub fn row(&self) -> f32 {
        self.button_w.iter().sum::<f32>() + self.gap * self.button_w.len().saturating_sub(1) as f32
    }
}

pub fn measure(letter: (i32, i32), text: (i32, i32), labels: &[i32], tile: (i32, i32)) -> Measures {
    let (aw, ah) = (letter.0 as f32, letter.1 as f32);
    let pad = 1.5 * aw;
    let button_h = 1.375 * ah;
    let button_w: Vec<f32> = labels.iter().map(|&l| l as f32 + 2.0 * button_h).collect();
    let gap = 3.0 * aw;
    let row = button_w.iter().sum::<f32>() + gap * labels.len().saturating_sub(1) as f32;
    let w = (text.0 as f32).max(row) + 4.0 * pad;
    let h = text.1 as f32 + button_h + 5.0 * pad;
    Measures {
        pad,
        button_h,
        button_w,
        gap,
        tiles: (
            ((w / tile.0 as f32).ceil() as i32).max(3),
            ((h / tile.1 as f32).ceil() as i32).max(3),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A font whose glyphs are all `w` x `h` of index 1.
    fn font(w: usize, h: usize) -> SpriteBank {
        SpriteBank {
            sprites: (0..224)
                .map(|_| Sprite {
                    width: w,
                    height: h,
                    pixels: vec![Some(1); w * h],
                })
                .collect(),
        }
    }

    #[test]
    fn text_wraps_at_spaces_and_keeps_its_breaks() {
        let f = font(10, 19);
        assert_eq!(wrap(&f, "aa bb cc", 50), ["aa bb", "cc"]);
        assert_eq!(wrap(&f, "aa\nbb", 500), ["aa", "bb"]);
        assert_eq!(wrap(&f, "abcdefgh", 30), ["abcdefgh"], "a long word alone");
        assert_eq!(letter_a(&f), (10, 19));
    }

    #[test]
    fn the_text_is_drawn_in_its_glyphs_colours_one_letter_height_apart() {
        let f = font(2, 3);
        let palette = vec![[0, 0, 0], [9, 8, 7]];
        let pic = render_text(&f, &palette, &["ab".into(), "c".into()]);
        assert_eq!((pic.w, pic.h), (4, 6));
        assert_eq!(&pic.rgba[..4], &[9, 8, 7, 255]);
        let below = (3 * 4 + 2) * 4;
        assert_eq!(
            &pic.rgba[below..below + 4],
            &[0, 0, 0, 0],
            "the second line is shorter"
        );
    }

    #[test]
    fn the_box_is_whole_tiles_and_see_through() {
        let mut hfx = font(1, 1);
        hfx.sprites.resize(FILL + 1, hfx.sprites[0].clone());
        let palette = vec![[0, 0, 0], [5, 5, 5]];
        let pic = render_box(&hfx, &palette, (4, 3), (1, 1));
        assert_eq!((pic.w, pic.h), (4, 3));
        assert!(pic.rgba.chunks(4).all(|p| p[3] == SEE_THROUGH));
    }

    #[test]
    fn the_box_fits_the_text_or_the_buttons_plus_paddings() {
        let m = measure((10, 19), (200, 38), &[20], (16, 16));
        assert_eq!(m.pad, 15.0);
        assert_eq!(
            m.tiles,
            (17, 9),
            "ceil(260 / 16), ceil((38 + 26.125 + 75) / 16)"
        );
        let wide = measure((10, 19), (10, 19), &[20, 30, 40], (16, 16));
        assert!(wide.tiles.0 * 16 >= (wide.button_w.iter().sum::<f32>() + 2.0 * wide.gap) as i32);
    }
}
