//! The planet view's own pictures, RGBA pixels: the person shapes, the tree, the pillar (generated in both modes:
//! the original draws these as shapes too, pop3-rev-analysis.md "Minimap and planet view" "What the globe shows"),
//! and our stand-ins for the icons the original takes from its panel sprites, for `--no-original` (assets.md).

use super::marks::{HeadLook, Shape, StandIn};

/// A picture: width, height and RGBA rows, top first.
#[derive(Clone, Debug, PartialEq)]
pub struct Pixels {
    pub w: usize,
    pub h: usize,
    pub px: Vec<u8>,
}

/// The near-black outline round every shape.
pub const OUTLINE: [u8; 3] = [16, 12, 10];
const PILLAR_GREY: [u8; 3] = [150, 150, 150];
const TREE_GREEN: [u8; 3] = [40, 150, 40];
const SWORD: [u8; 3] = [220, 220, 210];
const FIRE: [u8; 3] = [250, 150, 40];
const STONE: [u8; 3] = [170, 165, 150];
const POLE: [u8; 3] = [150, 100, 55];
/// A hut place's circle: this many pixels across, this many apart.
const PLACE: usize = 5;
const PLACE_GAP: usize = 1;

impl Pixels {
    fn new(w: usize, h: usize) -> Self {
        Pixels { w, h, px: vec![0; w * h * 4] }
    }

    fn set(&mut self, x: i32, y: i32, rgb: [u8; 3], a: u8) {
        if x < 0 || y < 0 || x as usize >= self.w || y as usize >= self.h {
            return;
        }
        let i = (y as usize * self.w + x as usize) * 4;
        self.px[i..i + 4].copy_from_slice(&[rgb[0], rgb[1], rgb[2], a]);
    }

    /// Fills where `inside(x, y)` holds (pixel centres) with `rgb`, and outlines it: every empty pixel touching it,
    /// sides or corners, in `OUTLINE`.
    fn shape(w: usize, h: usize, rgb: [u8; 3], a: u8, inside: impl Fn(f32, f32) -> bool) -> Self {
        let mut p = Pixels::new(w, h);
        let filled = |x: i32, y: i32| x >= 1 && y >= 1 && (x as usize) < w - 1 && (y as usize) < h - 1 && inside(x as f32 + 0.5, y as f32 + 0.5);
        for y in 0..h as i32 {
            for x in 0..w as i32 {
                if filled(x, y) {
                    p.set(x, y, rgb, a);
                } else if (-1..=1).any(|dy| (-1..=1).any(|dx| filled(x + dx, y + dy))) {
                    p.set(x, y, OUTLINE, a);
                }
            }
        }
        p
    }

    /// Whether pixel (x, y) is drawn (alpha > 0).
    pub fn drawn(&self, x: usize, y: usize) -> bool {
        self.px[(y * self.w + x) * 4 + 3] > 0
    }
}

/// A person's shape in `rgb`, outlined; half transparent when `translucent`.
pub fn person(shape: Shape, rgb: [u8; 3], translucent: bool) -> Pixels {
    let a = if translucent { 128 } else { 255 };
    match shape {
        Shape::Disc(d) => {
            let n = d as usize + 2;
            let (c, r) = (n as f32 / 2.0, d as f32 / 2.0);
            Pixels::shape(n, n, rgb, a, |x, y| (x - c).powi(2) + (y - c).powi(2) <= r * r)
        }
        Shape::Diamond => Pixels::shape(9, 9, rgb, a, |x, y| (x - 4.5).abs() + (y - 4.5).abs() <= 3.5),
        Shape::Plus => Pixels::shape(9, 9, rgb, a, |x, y| (x - 4.5).abs() <= 1.5 || (y - 4.5).abs() <= 1.5),
        Shape::Triangle => Pixels::shape(9, 9, rgb, a, |x, y| y >= 1.0 && (x - 4.5).abs() <= (y - 1.0) / 2.0),
        Shape::Square => Pixels::shape(11, 11, rgb, a, |_, _| true),
    }
}

/// Trees and wood piles: a green triangle over a black one, one pixel lower.
pub fn tree() -> Pixels {
    let mut p = Pixels::new(7, 8);
    let tri = |x: f32, y: f32, top: f32| y >= top && (x - 3.5).abs() <= (y - top) / 2.0 + 0.5 && y <= top + 6.0;
    for y in 0..8 {
        for x in 0..7 {
            let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
            if tri(fx, fy, 0.0) {
                p.set(x, y, TREE_GREEN, 255);
            } else if tri(fx, fy, 1.0) {
                p.set(x, y, OUTLINE, 255);
            }
        }
    }
    p
}

/// A reincarnation pillar: a grey disc with two rings of its tribe's colour.
pub fn pillar(rgb: [u8; 3]) -> Pixels {
    let mut p = Pixels::new(9, 9);
    for y in 0..9 {
        for x in 0..9 {
            let d = ((x as f32 - 4.0).powi(2) + (y as f32 - 4.0).powi(2)).sqrt();
            match d {
                d if d <= 1.5 => p.set(x, y, PILLAR_GREY, 255),
                d if d <= 2.5 => p.set(x, y, rgb, 255),
                d if d <= 3.2 => p.set(x, y, PILLAR_GREY, 255),
                d if d <= 4.2 => p.set(x, y, rgb, 255),
                _ => {}
            }
        }
    }
    p
}

/// Our crossed swords for a fight, without the original sprite.
pub fn swords() -> Pixels {
    let mut p = Pixels::new(11, 11);
    for pass in [OUTLINE, SWORD] {
        for i in 1..10 {
            let o = if pass == OUTLINE { [-1, 0, 1] } else { [0, 0, 0] };
            for d in o {
                p.set(i + d, i, pass, 255);
                p.set(10 - i + d, i, pass, 255);
            }
        }
    }
    p
}

/// A hut: a row of `places` circles in its owner's colour, the first `inside` filled, the others only outlined.
pub fn hut(places: u8, inside: u8, rgb: [u8; 3]) -> Pixels {
    let n = places.max(1) as usize;
    let mut p = Pixels::new(n * PLACE + (n - 1) * PLACE_GAP + 2, PLACE + 2);
    let r = PLACE as f32 / 2.0;
    for i in 0..n {
        let cx = 1.0 + (i * (PLACE + PLACE_GAP)) as f32 + r;
        for y in 0..p.h as i32 {
            for x in 0..p.w as i32 {
                let d = ((x as f32 + 0.5 - cx).powi(2) + (y as f32 + 0.5 - (1.0 + r)).powi(2)).sqrt();
                if d <= r - 1.0 && i < inside as usize {
                    p.set(x, y, rgb, 255);
                } else if d <= r && d > r - 1.0 {
                    p.set(x, y, rgb, 255);
                } else if d <= r + 1.0 && d > r {
                    p.set(x, y, OUTLINE, 255);
                }
            }
        }
    }
    p
}

/// Our stand-in for an icon, without the original sprites, in its owner's colour `rgb`.
pub fn stand_in(kind: StandIn, rgb: [u8; 3]) -> Pixels {
    match kind {
        StandIn::Building => Pixels::shape(11, 11, rgb, 255, |x, y| !((3.0..8.0).contains(&x) && (3.0..8.0).contains(&y)) || (y > 6.0 && (x - 5.5).abs() < 1.0)),
        StandIn::Boat => Pixels::shape(13, 7, rgb, 255, |x, y| y >= 2.5 && (x - 6.5).abs() <= 5.5 - (y - 2.5)),
        StandIn::Balloon => Pixels::shape(9, 12, rgb, 255, |x, y| (x - 4.5).powi(2) + (y - 4.0).powi(2) <= 9.0 || (y >= 9.0 && (x - 4.5).abs() <= 1.0)),
        StandIn::Hut { places, inside } => hut(places, inside, rgb),
        StandIn::Head(HeadLook::Totem) => Pixels::shape(7, 11, STONE, 255, |x, y| (x - 3.5).abs() <= 1.0 && y >= 4.0 || (x - 3.5).powi(2) + (y - 3.0).powi(2) <= 3.0),
        StandIn::Head(HeadLook::StoneHead) => {
            let mut p = Pixels::shape(9, 11, STONE, 255, |x, y| (x - 4.5).powi(2) / 9.0 + (y - 5.0).powi(2) / 16.0 <= 1.0);
            for (x, y) in [(3, 4), (5, 4), (3, 7), (4, 7), (5, 7)] {
                p.set(x, y, OUTLINE, 255);
            }
            p
        }
        StandIn::Head(HeadLook::Pole) => Pixels::shape(9, 12, POLE, 255, |x, y| (x - 4.5).abs() <= 1.0 && y >= 1.5 || (y - 3.5).abs() <= 1.0 && (x - 4.5).abs() <= 3.5),
        StandIn::Campfire => Pixels::shape(7, 7, FIRE, 255, |x, y| (x - 3.5).powi(2) + (y - 3.5).powi(2) <= 5.0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn count(p: &Pixels, rgb: [u8; 3]) -> usize {
        p.px.chunks(4).filter(|c| c[3] > 0 && c[..3] == rgb).count()
    }

    #[test]
    fn a_disc_is_its_size_across_with_an_outline() {
        let p = person(Shape::Disc(5), [1, 2, 3], false);
        assert_eq!((p.w, p.h), (7, 7));
        assert!(p.drawn(3, 1) && p.drawn(3, 5), "5 across inside");
        assert!(count(&p, OUTLINE) > 0);
        assert!(!p.drawn(0, 0), "round");
    }

    #[test]
    fn the_shapes_differ() {
        let rgb = [200, 0, 0];
        let shapes = [Shape::Disc(5), Shape::Diamond, Shape::Plus, Shape::Triangle, Shape::Square].map(|s| person(s, rgb, false));
        for (i, a) in shapes.iter().enumerate() {
            for b in &shapes[i + 1..] {
                assert_ne!(a, b);
            }
        }
        assert_eq!(count(&shapes[4], rgb), 81, "the firewarrior's 9 x 9 square");
    }

    #[test]
    fn a_ghost_is_half_transparent() {
        let p = person(Shape::Disc(5), [9, 9, 9], true);
        assert!(p.px.chunks(4).all(|c| c[3] == 0 || c[3] == 128));
    }

    #[test]
    fn the_spy_points_up() {
        let p = person(Shape::Triangle, [9, 9, 9], false);
        let width = |y: usize| (0..p.w).filter(|&x| p.drawn(x, y)).count();
        assert!(width(2) < width(7));
    }

    #[test]
    fn a_hut_has_a_circle_per_place_filled_for_those_inside() {
        let rgb = [0, 0, 250];
        let p = hut(4, 1, rgb);
        assert_eq!((p.w, p.h), (4 * 5 + 3 + 2, 7));
        let centre = |i: usize| (1 + i * 6 + 2, 3);
        let is = |(x, y): (usize, usize)| p.drawn(x, y) && p.px[(y * p.w + x) * 4 + 2] == 250;
        assert!(is(centre(0)), "the first place is taken");
        assert!(!is(centre(1)) && !is(centre(3)), "the others only outlined");
        assert!(is((centre(1).0, 1)), "their border");
        assert!(count(&hut(3, 3, rgb), rgb) > count(&hut(3, 0, rgb), rgb));
    }

    #[test]
    fn the_pillar_has_two_rings_of_its_colour() {
        let p = pillar([0, 0, 255]);
        let row: Vec<bool> = (0..9).map(|x| p.px[(4 * 9 + x) * 4 + 2] == 255 && p.px[(4 * 9 + x) * 4] == 0).collect();
        assert_eq!(row, [true, false, true, false, false, false, true, false, true]);
    }
}
