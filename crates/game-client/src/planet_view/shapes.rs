//! The planet view's own pictures, RGBA pixels: the person shapes, the tree, the pillar (generated in both modes:
//! the original draws these as shapes too, rev/ui.md "Minimap and planet view" "What the globe shows"),
//! and our stand-ins for the icons the original takes from its panel sprites, for `--no-original` (assets.md).

use super::marks::{HeadLook, Look, Shape, StandIn};

/// A picture: width, height and RGBA rows, top first.
#[derive(Clone, Debug, PartialEq)]
pub struct Pixels {
    pub w: usize,
    pub h: usize,
    pub px: Vec<u8>,
}

/// The near-black outline round every shape.
pub const OUTLINE: [u8; 3] = [16, 12, 10];
const TREE_GREEN: [u8; 3] = [40, 150, 40];
const SWORD: [u8; 3] = [220, 220, 210];
const FIRE: [u8; 3] = [250, 150, 40];
const STONE: [u8; 3] = [170, 165, 150];
const POLE: [u8; 3] = [150, 100, 55];
/// Inside a building's frame.
/// The buildings' and huts' colour, whatever their tribe.
pub const WHITE: [u8; 3] = [245, 245, 240];
/// A hut place's circle: this many pixels across, this many apart.
const PLACE: usize = 5;
const PLACE_GAP: usize = 1;

impl Pixels {
    fn new(w: usize, h: usize) -> Self {
        Pixels {
            w,
            h,
            px: vec![0; w * h * 4],
        }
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
        let filled = |x: i32, y: i32| {
            x >= 1
                && y >= 1
                && (x as usize) < w - 1
                && (y as usize) < h - 1
                && inside(x as f32 + 0.5, y as f32 + 0.5)
        };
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
    #[cfg(test)]
    fn drawn(&self, x: usize, y: usize) -> bool {
        self.px[(y * self.w + x) * 4 + 3] > 0
    }
}

/// A person's shape in `rgb`, outlined, its size the whole mark's, outline included (rev/ui.md "Planet view,
/// dialog and panel details" live look: a brave is 5 x 5, a 3 x 3 colour in a near-black edge); half transparent
/// when `translucent`.
pub fn person(shape: Shape, rgb: [u8; 3], translucent: bool) -> Pixels {
    let a = if translucent { 128 } else { 255 };
    match shape {
        Shape::Disc(d) => {
            let n = d as usize;
            let (c, r) = (n as f32 / 2.0, (d as f32 - 2.0) / 2.0);
            Pixels::shape(n, n, rgb, a, |x, y| {
                (x - c).powi(2) + (y - c).powi(2) <= r * r
            })
        }
        Shape::Diamond => Pixels::shape(9, 9, rgb, a, |x, y| {
            (x - 4.5).abs() + (y - 4.5).abs() <= 3.5
        }),
        Shape::Plus => Pixels::shape(9, 9, rgb, a, |x, y| {
            (x - 4.5).abs() <= 1.5 || (y - 4.5).abs() <= 1.5
        }),
        Shape::Triangle => Pixels::shape(9, 9, rgb, a, |x, y| {
            y >= 1.0 && (x - 4.5).abs() <= (y - 1.0) / 2.0
        }),
        Shape::Square => Pixels::shape(9, 9, rgb, a, |_, _| true),
    }
}

/// Trees and wood piles: a green triangle over a black one, one pixel lower.
pub fn tree() -> Pixels {
    let mut p = Pixels::new(7, 8);
    let tri = |x: f32, y: f32, top: f32| {
        y >= top && (x - 3.5).abs() <= (y - top) / 2.0 + 0.5 && y <= top + 6.0
    };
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

/// A reincarnation site's stone: a small circle of its tribe's colour with a cross in it, outlined.
pub fn pillar(rgb: [u8; 3]) -> Pixels {
    let mut p = Pixels::new(9, 9);
    for y in 0..9 {
        for x in 0..9 {
            let (dx, dy) = (x as f32 - 4.0, y as f32 - 4.0);
            let d = (dx * dx + dy * dy).sqrt();
            let cross = (dx == 0.0 || dy == 0.0) && d <= 3.0;
            if (2.6..=3.6).contains(&d) || cross {
                p.set(x, y, rgb, 255);
            } else if d <= 4.6 && d > 3.6 {
                p.set(x, y, OUTLINE, 255);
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
            let o = if pass == OUTLINE {
                [-1, 0, 1]
            } else {
                [0, 0, 0]
            };
            for d in o {
                p.set(i + d, i, pass, 255);
                p.set(10 - i + d, i, pass, 255);
            }
        }
    }
    p
}

/// Where a hut's places sit on a 3 x 3 grid (column, row), as the pips of a die, the first ones filled first.
pub fn pips(places: u8) -> &'static [(usize, usize)] {
    match places {
        0 | 1 => &[(1, 1)],
        2 => &[(0, 0), (2, 2)],
        3 => &[(0, 0), (1, 1), (2, 2)],
        4 => &[(0, 0), (2, 0), (0, 2), (2, 2)],
        5 => &[(0, 0), (2, 0), (1, 1), (0, 2), (2, 2)],
        _ => &[(0, 0), (2, 0), (0, 1), (2, 1), (0, 2), (2, 2)],
    }
}

/// A hut: a white house seen from the front (`building`'s, wider) with its places on the wall as a die's pips
/// (`pips`): a dark ring each, the first `inside` filled with the colour `rgb` of the people in them.
pub fn hut(places: u8, inside: u8, rgb: [u8; 3]) -> Pixels {
    let grid = 3 * PLACE + 2 * PLACE_GAP;
    let (w, roof) = (grid + 4, 10usize);
    let mid = w as f32 / 2.0;
    let half = mid - 1.0;
    let (left, top) = (2usize, roof + 1);
    let h = top + grid + 4;
    let mut p = Pixels::shape(w, h, WHITE, 255, |x, y| {
        (x - mid).abs()
            <= if y < roof as f32 {
                (y - 0.5) + 0.5
            } else {
                half
            }
    });
    let r = PLACE as f32 / 2.0;
    for (i, &(col, row)) in pips(places).iter().enumerate() {
        let centre = |n: usize| (n * (PLACE + PLACE_GAP)) as f32 + r;
        let (cx, cy) = (left as f32 + centre(col), top as f32 + centre(row));
        for y in 0..h as i32 {
            for x in 0..w as i32 {
                let d = ((x as f32 + 0.5 - cx).powi(2) + (y as f32 + 0.5 - cy).powi(2)).sqrt();
                if d <= r - 1.0 && i < inside as usize {
                    p.set(x, y, rgb, 255);
                } else if d <= r && d > r - 1.0 {
                    p.set(x, y, OUTLINE, 255);
                }
            }
        }
    }
    p
}

impl Pixels {
    /// Draws `top` over this picture, its top-left corner at (x, y), where `top` is drawn.
    fn stamp(&mut self, top: &Pixels, x: i32, y: i32) {
        for ty in 0..top.h {
            for tx in 0..top.w {
                let i = (ty * top.w + tx) * 4;
                if top.px[i + 3] > 0 {
                    self.set(
                        x + tx as i32,
                        y + ty as i32,
                        [top.px[i], top.px[i + 1], top.px[i + 2]],
                        top.px[i + 3],
                    );
                }
            }
        }
    }
}

/// A building's sign on its wall, 7 x 7 (`Look`): the shape of the person it trains or holds, a boat, a balloon,
/// bars; none for an empty tower, a vault or a plain house.
fn sign(look: Look) -> Option<Pixels> {
    let inside: Box<dyn Fn(f32, f32) -> bool> = match look {
        Look::Tower(shape) => return sign(Look::Person(shape)),
        Look::Person(Shape::Disc(_)) => {
            Box::new(|x, y| (x - 3.5).powi(2) + (y - 3.5).powi(2) <= 6.3)
        }
        Look::Person(Shape::Diamond) => Box::new(|x, y| (x - 3.5).abs() + (y - 3.5).abs() <= 3.0),
        Look::Person(Shape::Plus) => {
            Box::new(|x, y| (x - 3.5).abs() <= 1.0 || (y - 3.5).abs() <= 1.0)
        }
        Look::Person(Shape::Triangle) => Box::new(|x, y| (x - 3.5).abs() <= (y - 0.5) / 2.0 + 0.5),
        Look::Person(Shape::Square) => {
            Box::new(|x, y| (x - 3.5).abs() <= 2.5 && (y - 3.5).abs() <= 2.5)
        }
        Look::Boat => Box::new(|x, y| {
            y >= 4.5 && (x - 3.5).abs() <= 3.5 - (y - 4.5)
                || (x - 3.5).abs() <= 0.5 && y < 4.5
                || (x > 3.5 && (0.5..4.0).contains(&y) && x - 3.5 <= (y - 0.5))
        }),
        Look::Balloon => Box::new(|x, y| {
            (x - 3.5).powi(2) + (y - 2.5).powi(2) <= 6.3 || y >= 5.5 && (x - 3.5).abs() <= 1.0
        }),
        Look::Prison => Box::new(|x, _| (x as i32) % 2 == 1),
        Look::Empty | Look::Vault | Look::House => return None,
    };
    let mut p = Pixels::new(7, 7);
    for y in 0..7 {
        for x in 0..7 {
            if inside(x as f32 + 0.5, y as f32 + 0.5) {
                p.set(x, y, OUTLINE, 255);
            }
        }
    }
    Some(p)
}

/// A building without its original icon: a white front view, outlined, as if the game were drawn from the side
/// (the original's icons are white, only their footprint cells carry the tribe's colour): a house with a pointed
/// roof, a crenellated drum tower, a stepped pyramid for the vault; the house and the tower wear their sign
/// (`sign`) on the wall.
pub fn building(look: Look) -> Pixels {
    let (mut p, wall) = match look {
        Look::Vault => (
            Pixels::shape(17, 13, WHITE, 255, |x, y| {
                (x - 8.5).abs() <= 1.5 + 2.0 * ((y - 1.0) / 3.0).floor().max(0.0) && y >= 1.0
            }),
            None,
        ),
        _ if tower(look) => (
            Pixels::shape(11, 17, WHITE, 255, |x, y| {
                (x - 5.5).abs() <= 3.5 && (y >= 4.0 || ((x - 1.0) as i32) % 3 != 2 && y >= 1.0)
            }),
            Some((2, 7)),
        ),
        _ => (
            Pixels::shape(15, 17, WHITE, 255, |x, y| {
                if y < 7.0 {
                    (x - 7.5).abs() <= (y - 0.5) + 0.5
                } else {
                    (x - 7.5).abs() <= 5.5
                }
            }),
            Some((4, 8)),
        ),
    };
    if let (Some(sign), Some((x, y))) = (sign(look), wall) {
        p.stamp(&sign, x, y);
    }
    p
}

/// Whether `look` is a drum tower's: an empty one, or one by its occupant (a training building's person is
/// `Look::Person` too, told apart by the caller through `Look::Tower`).
fn tower(look: Look) -> bool {
    matches!(look, Look::Empty | Look::Tower(_))
}

/// A vehicle without its original icon, seen from the side: a boat's white hull and mast with a sail of its
/// owner's colour; a balloon's envelope of its owner's colour over a white basket [guess: the balloon's mix by
/// analogy with the boat's].
pub fn vehicle(look: Look, rgb: [u8; 3]) -> Pixels {
    if look == Look::Balloon {
        let mut p = Pixels::shape(11, 15, WHITE, 255, |x, y| {
            (x - 5.5).powi(2) + (y - 5.0).powi(2) <= 16.0
                || y >= 11.0 && (x - 5.5).abs() <= 1.5
                || (x - 5.5).abs() <= 0.5 && y >= 8.0
        });
        for y in 0..15 {
            for x in 0..11 {
                if (x as f32 + 0.5 - 5.5).powi(2) + (y as f32 + 0.5 - 5.0).powi(2) <= 12.0 {
                    p.set(x, y, rgb, 255);
                }
            }
        }
        return p;
    }
    let hull = |x: f32, y: f32| y >= 10.0 && (x - 7.5).abs() <= 6.5 - (y - 10.0);
    let mast = |x: f32, y: f32| (x - 7.5).abs() <= 0.5 && y >= 1.0;
    let sail =
        |x: f32, y: f32| x > 8.0 && (2.0..9.0).contains(&y) && x - 8.0 <= (y - 2.0) * 0.8 + 0.5;
    let mut p = Pixels::shape(15, 14, WHITE, 255, |x, y| {
        hull(x, y) || mast(x, y) || sail(x, y)
    });
    for y in 0..14 {
        for x in 0..15 {
            if sail(x as f32 + 0.5, y as f32 + 0.5) {
                p.set(x, y, rgb, 255);
            }
        }
    }
    p
}

/// A swarm's bees: six 2 x 2 black squares in an 11 x 11 box, the original's bee-dot and its five satellite points
/// (rev/ui.md "What the globe shows"), laid out by `pattern` [ours: their spread and motion not traced].
pub fn bees(pattern: u8) -> Pixels {
    let mut p = Pixels::new(11, 11);
    let turn = pattern as f32 * std::f32::consts::FRAC_PI_2 / 3.0;
    for k in 0..6 {
        let (r, a) = if k == 0 {
            (0.0, 0.0)
        } else {
            (4.0, turn + k as f32 * std::f32::consts::TAU / 5.0)
        };
        let (x, y) = (
            (4.5 + r * a.cos()).round() as i32,
            (4.5 + r * a.sin()).round() as i32,
        );
        for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
            p.set(x + dx, y + dy, OUTLINE, 255);
        }
    }
    p
}

/// A ground fire without its original sprites: a small flame, outlined.
pub fn fire() -> Pixels {
    Pixels::shape(7, 9, FIRE, 255, |x, y| {
        (x - 3.5).abs() <= (y - 1.0) / 2.5 && y <= 7.5
    })
}

/// Our stand-in for an icon, without the original sprites, in its owner's colour `rgb`.
pub fn stand_in(kind: StandIn, rgb: [u8; 3]) -> Pixels {
    match kind {
        StandIn::Building(look) => building(look),
        StandIn::Vehicle(look) => vehicle(look, rgb),
        StandIn::Head(HeadLook::Totem) => Pixels::shape(7, 11, STONE, 255, |x, y| {
            (x - 3.5).abs() <= 1.0 && y >= 4.0 || (x - 3.5).powi(2) + (y - 3.0).powi(2) <= 3.0
        }),
        StandIn::Head(HeadLook::StoneHead) => {
            let mut p = Pixels::shape(9, 11, STONE, 255, |x, y| {
                (x - 4.5).powi(2) / 9.0 + (y - 5.0).powi(2) / 16.0 <= 1.0
            });
            for (x, y) in [(3, 4), (5, 4), (3, 7), (4, 7), (5, 7)] {
                p.set(x, y, OUTLINE, 255);
            }
            p
        }
        StandIn::Head(HeadLook::Pole) => Pixels::shape(9, 12, POLE, 255, |x, y| {
            (x - 4.5).abs() <= 1.0 && y >= 1.5 || (y - 3.5).abs() <= 1.0 && (x - 4.5).abs() <= 3.5
        }),
        StandIn::Swamp => Pixels::shape(7, 9, STONE, 255, |x, y| {
            (x - 3.5).abs() <= 2.0 && y >= 3.0 || (x - 3.5).powi(2) + (y - 3.0).powi(2) <= 4.5
        }),
        StandIn::Campfire => Pixels::shape(7, 7, FIRE, 255, |x, y| {
            (x - 3.5).powi(2) + (y - 3.5).powi(2) <= 5.0
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn count(p: &Pixels, rgb: [u8; 3]) -> usize {
        p.px.chunks(4).filter(|c| c[3] > 0 && c[..3] == rgb).count()
    }

    #[test]
    fn bees_are_six_2_x_2_squares_in_every_pattern() {
        for n in 0..super::super::marks::BEE_PATTERNS {
            assert_eq!(count(&bees(n), OUTLINE), 24, "pattern {n}");
        }
    }

    #[test]
    fn a_brave_is_a_3_x_3_colour_in_a_5_x_5_outline() {
        let rgb = [1, 2, 3];
        let p = person(Shape::Disc(5), rgb, false);
        assert_eq!((p.w, p.h), (5, 5));
        assert_eq!((count(&p, rgb), count(&p, OUTLINE)), (9, 16));
    }

    #[test]
    fn a_shaman_s_disc_is_7_across_outline_included() {
        let rgb = [1, 2, 3];
        let p = person(Shape::Disc(7), rgb, false);
        assert_eq!((p.w, p.h), (7, 7));
        assert!(p.drawn(3, 0) && !p.drawn(0, 0), "round");
        let across = (0..7)
            .filter(|&x| p.px[(3 * 7 + x) * 4..][..3] == rgb)
            .count();
        assert_eq!(across, 5);
    }

    #[test]
    fn the_shapes_differ() {
        let rgb = [200, 0, 0];
        let shapes = [
            Shape::Disc(5),
            Shape::Diamond,
            Shape::Plus,
            Shape::Triangle,
            Shape::Square,
        ]
        .map(|s| person(s, rgb, false));
        for (i, a) in shapes.iter().enumerate() {
            for b in &shapes[i + 1..] {
                assert_ne!(a, b);
            }
        }
        assert_eq!(
            (shapes[4].w, count(&shapes[4], rgb)),
            (9, 49),
            "the firewarrior's 9 x 9 square, outline included"
        );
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
    fn a_hut_is_a_white_house_with_its_places_as_a_die_s_pips_filled_for_those_inside() {
        let rgb = [0, 0, 250];
        assert!((1..=6).all(|n| pips(n).len() == n as usize));
        let p = hut(4, 1, rgb);
        assert_eq!((p.w, p.h), (21, 32));
        assert!(!p.drawn(0, 0) && !p.drawn(20, 0), "a pointed roof");
        let px = |(x, y): (usize, usize)| &p.px[(y * p.w + x) * 4..(y * p.w + x) * 4 + 3];
        let centre = |(c, r): (usize, usize)| (2 + c * 6 + 2, 11 + r * 6 + 2);
        assert_eq!(px(centre((0, 0))), &rgb, "the first place is taken");
        assert_eq!(
            px(centre((2, 0))),
            &WHITE,
            "the others empty, on the white wall"
        );
        assert_eq!(px((centre((2, 0)).0, 11)), &OUTLINE, "their ring");
        assert_eq!(px(centre((1, 1))), &WHITE, "4: no middle pip");
        assert_eq!(px((1, 29)), &WHITE, "white walls");
        assert!(count(&hut(3, 3, rgb), rgb) > count(&hut(3, 0, rgb), rgb));
    }

    #[test]
    fn a_building_is_a_white_front_view_with_its_sign() {
        let temple = building(Look::Person(Shape::Plus));
        assert_eq!((temple.w, temple.h), (15, 17));
        assert!(
            !temple.drawn(0, 0) && !temple.drawn(14, 0),
            "a pointed roof"
        );
        assert_eq!(
            &temple.px[(12 * 15 + 2) * 4..(12 * 15 + 2) * 4 + 3],
            &WHITE,
            "white walls"
        );
        assert!(
            count(&temple, OUTLINE) > count(&building(Look::House), OUTLINE),
            "its sign on the wall"
        );
        let looks = [
            Look::Person(Shape::Plus),
            Look::Person(Shape::Diamond),
            Look::Tower(Shape::Diamond),
            Look::Empty,
            Look::Boat,
            Look::Balloon,
            Look::Vault,
            Look::Prison,
            Look::House,
        ];
        let all: Vec<Pixels> = looks.iter().map(|&l| building(l)).collect();
        for (i, a) in all.iter().enumerate() {
            for b in &all[i + 1..] {
                assert_ne!(a, b);
            }
        }
        assert!(
            all.iter().all(|p| p
                .px
                .chunks(4)
                .all(|c| c[3] == 0 || c[..3] == WHITE || c[..3] == OUTLINE)),
            "no tribe colour"
        );
    }

    #[test]
    fn a_boat_is_white_with_a_sail_of_its_colour() {
        let rgb = [0, 200, 0];
        let boat = vehicle(Look::Boat, rgb);
        assert_ne!(boat, vehicle(Look::Balloon, rgb));
        assert!(count(&boat, WHITE) > 0 && count(&boat, rgb) > 0);
    }

    #[test]
    fn a_stone_is_a_circle_with_a_cross_of_its_colour() {
        let rgb = [0, 0, 255];
        let p = pillar(rgb);
        let is = |x: usize, y: usize| p.px[(y * 9 + x) * 4..(y * 9 + x) * 4 + 3] == rgb;
        assert!(is(4, 4) && is(4, 2) && is(2, 4), "the cross");
        assert!(is(1, 4) && is(7, 4), "the circle");
        assert!(!is(3, 3), "open between");
    }
}
