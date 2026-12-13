//! The original panel's frames (rev/ui.md "Side panel"): 9-slices of `hfx0-0.dat` pieces, corners at
//! their own size, edges and fill tiled, composed here into one image at the widget's size on screen.

use pop3_format::sprites::Sprite;

/// Where a frame's pieces are in the sprite bank; None for a piece the set does not have.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct FrameSet {
    pub tl: usize,
    pub tr: usize,
    pub bl: Option<usize>,
    pub br: Option<usize>,
    pub t: usize,
    pub b: Option<usize>,
    pub l: usize,
    pub r: usize,
    pub fill: Option<usize>,
}

impl FrameSet {
    /// Nine pieces from `first`, in the bank's order: TL, TR, BL, BR, T, B, L, R, fill (checked on the sprites).
    pub const fn nine(first: usize) -> Self {
        FrameSet {
            tl: first,
            tr: first + 1,
            bl: Some(first + 2),
            br: Some(first + 3),
            t: first + 4,
            b: Some(first + 5),
            l: first + 6,
            r: first + 7,
            fill: Some(first + 8),
        }
    }

    /// The same order without the fill (the minimap's rock ring, the thin bar frames).
    pub const fn hollow(first: usize) -> Self {
        FrameSet {
            fill: None,
            ..Self::nine(first)
        }
    }

    /// No bottom row (the backings and the page, which run on under what follows): TL, TR, T, L, R, fill.
    pub const fn open_bottom(first: usize) -> Self {
        FrameSet {
            tl: first,
            tr: first + 1,
            bl: None,
            br: None,
            t: first + 2,
            b: None,
            l: first + 3,
            r: first + 4,
            fill: Some(first + 5),
        }
    }

    /// The same frame for another state: every piece `by` further on (+9 hovered, +18 pressed for the colour buttons).
    pub fn shifted(self, by: usize) -> Self {
        let s = |i: usize| i + by;
        FrameSet {
            tl: s(self.tl),
            tr: s(self.tr),
            bl: self.bl.map(s),
            br: self.br.map(s),
            t: s(self.t),
            b: self.b.map(s),
            l: s(self.l),
            r: s(self.r),
            fill: self.fill.map(s),
        }
    }
}

/// RGBA pixels, `w` x `h`.
#[derive(Clone, Debug, PartialEq)]
pub struct Rgba {
    pub w: usize,
    pub h: usize,
    pub px: Vec<u8>,
}

impl Rgba {
    pub fn new(w: usize, h: usize) -> Self {
        Rgba {
            w,
            h,
            px: vec![0; w * h * 4],
        }
    }

    /// `sprite`'s opaque pixels with their top-left at (`x`, `y`), clipped to the image and to `clip` (right, bottom).
    fn blit(&mut self, sprite: &Sprite, palette: &[[u8; 3]], (x, y): (i64, i64), clip: (i64, i64)) {
        for (i, p) in sprite.pixels.iter().enumerate() {
            let Some(&[r, g, b]) = p.and_then(|p| palette.get(p as usize)) else {
                continue;
            };
            let (px, py) = (x + (i % sprite.width) as i64, y + (i / sprite.width) as i64);
            if px < 0
                || py < 0
                || px >= clip.0.min(self.w as i64)
                || py >= clip.1.min(self.h as i64)
            {
                continue;
            }
            self.px[(py as usize * self.w + px as usize) * 4..][..4]
                .copy_from_slice(&[r, g, b, 255]);
        }
    }

    /// `sprite` repeated from (`x0`, `y0`) up to `to` (right, bottom), each axis stepping by its size.
    fn tile(&mut self, sprite: &Sprite, palette: &[[u8; 3]], (x0, y0): (i64, i64), to: (i64, i64)) {
        let (sw, sh) = (sprite.width.max(1) as i64, sprite.height.max(1) as i64);
        let mut y = y0;
        while y < to.1 {
            let mut x = x0;
            while x < to.0 {
                self.blit(sprite, palette, (x, y), to);
                x += sw;
            }
            y += sh;
        }
    }
}

/// `set` composed at `w` x `h`: the fill tiled under everything, the edges tiled between the corners, the corners
/// at their own size in the corners (a set without a bottom row lets the sides and fill run to the bottom). None
/// when a piece is missing from `sprites`.
pub fn compose(
    set: FrameSet,
    sprites: &[Sprite],
    palette: &[[u8; 3]],
    w: usize,
    h: usize,
) -> Option<Rgba> {
    let get = |i: usize| sprites.get(i);
    let piece = |i: Option<usize>| i.map(|i| get(i).ok_or(())).transpose();
    let (tl, tr, t, l, r) = (
        get(set.tl)?,
        get(set.tr)?,
        get(set.t)?,
        get(set.l)?,
        get(set.r)?,
    );
    let (bl, br, b, fill) = (
        piece(set.bl).ok()?,
        piece(set.br).ok()?,
        piece(set.b).ok()?,
        piece(set.fill).ok()?,
    );
    let (wi, hi) = (w as i64, h as i64);
    let mut out = Rgba::new(w, h);
    let bottom = bl.map_or(hi, |s| hi - s.height as i64);
    if let Some(fill) = fill {
        out.tile(
            fill,
            palette,
            (l.width as i64, t.height as i64),
            (wi - r.width as i64, b.map_or(hi, |s| hi - s.height as i64)),
        );
    }
    out.tile(
        t,
        palette,
        (tl.width as i64, 0),
        (wi - tr.width as i64, t.height as i64),
    );
    if let (Some(b), Some(bl), Some(br)) = (b, bl, br) {
        out.tile(
            b,
            palette,
            (bl.width as i64, hi - b.height as i64),
            (wi - br.width as i64, hi),
        );
    }
    out.tile(l, palette, (0, tl.height as i64), (l.width as i64, bottom));
    out.tile(
        r,
        palette,
        (wi - r.width as i64, tr.height as i64),
        (wi, br.map_or(hi, |s| hi - s.height as i64)),
    );
    out.blit(tl, palette, (0, 0), (wi, hi));
    out.blit(tr, palette, (wi - tr.width as i64, 0), (wi, hi));
    if let (Some(bl), Some(br)) = (bl, br) {
        out.blit(bl, palette, (0, hi - bl.height as i64), (wi, hi));
        out.blit(
            br,
            palette,
            (wi - br.width as i64, hi - br.height as i64),
            (wi, hi),
        );
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A `w` x `h` sprite of palette colour `c`.
    fn solid(w: usize, h: usize, c: u8) -> Sprite {
        Sprite {
            width: w,
            height: h,
            pixels: vec![Some(c); w * h],
        }
    }

    fn palette() -> Vec<[u8; 3]> {
        (0..=9u8).map(|i| [i, 0, 0]).collect()
    }

    /// Colour index at (x, y), 0 for transparent.
    fn at(img: &Rgba, x: usize, y: usize) -> u8 {
        let p = &img.px[(y * img.w + x) * 4..][..4];
        if p[3] == 0 { 0 } else { p[0] }
    }

    #[test]
    fn corners_edges_and_fill_land_where_they_belong() {
        // TL 1, TR 2, BL 3, BR 4, T 5, B 6, L 7, R 8, fill 9, each 2x2.
        let sprites: Vec<Sprite> = (1..=9).map(|c| solid(2, 2, c)).collect();
        let img = compose(FrameSet::nine(0), &sprites, &palette(), 7, 6).unwrap();
        assert_eq!(
            [
                at(&img, 0, 0),
                at(&img, 6, 0),
                at(&img, 0, 5),
                at(&img, 6, 5)
            ],
            [1, 2, 3, 4],
            "corners"
        );
        assert_eq!(
            [
                at(&img, 3, 0),
                at(&img, 3, 5),
                at(&img, 0, 3),
                at(&img, 6, 3)
            ],
            [5, 6, 7, 8],
            "edges"
        );
        assert_eq!(at(&img, 3, 3), 9, "fill");
    }

    #[test]
    fn a_frame_without_bottom_runs_its_sides_down() {
        // TL 1, TR 2, T 3, L 4, R 5, fill 6.
        let sprites: Vec<Sprite> = (1..=6).map(|c| solid(2, 2, c)).collect();
        let img = compose(FrameSet::open_bottom(0), &sprites, &palette(), 6, 7);
        let img = img.unwrap();
        assert_eq!([at(&img, 0, 6), at(&img, 5, 6), at(&img, 3, 6)], [4, 5, 6]);
    }

    #[test]
    fn a_hollow_frame_leaves_its_middle_clear() {
        let sprites: Vec<Sprite> = (1..=8).map(|c| solid(2, 2, c)).collect();
        let img = compose(FrameSet::hollow(0), &sprites, &palette(), 8, 8).unwrap();
        assert_eq!(at(&img, 4, 4), 0);
    }

    #[test]
    fn a_missing_piece_composes_nothing() {
        let sprites: Vec<Sprite> = (1..=5).map(|c| solid(2, 2, c)).collect();
        assert_eq!(compose(FrameSet::nine(0), &sprites, &palette(), 8, 8), None);
    }

    #[test]
    fn a_state_shifts_every_piece() {
        let hovered = FrameSet::nine(879).shifted(9);
        assert_eq!((hovered.tl, hovered.fill), (888, Some(896)));
        assert_eq!(FrameSet::open_bottom(701).shifted(6).bl, None);
    }
}
