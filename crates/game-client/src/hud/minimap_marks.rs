//! The minimap's marks (rev/ui.md "Minimap and planet view" "Minimap"): a dot per person and building
//! in tribe colours, the shaman a ringed disc, the fights' blinking swords, and at the centre a circle in the
//! player's colour with a white needle pointing north. Pure: the map in, the dots out, then painted into the
//! minimap's own (already turned) image through its `View`.
//!
//! Sizes are the original's base-image pixels, each 6/5 of a window pixel (its quad shows 5/6 of the image
//! across), times the image's pixels per window unit.

use super::minimap::{View, in_circle};
use crate::planet_view::marks::FIGHT_BLINK_TURNS;
use crate::planet_view::shapes::{self, OUTLINE};
use crate::units::procedural::tribe_rgb;
use bevy::math::Vec2;
use game_core::map::GameMap;
use game_core::tribes::{Owner, TribeId};
use game_core::unit::UnitKind;
use pop3_format::WORLD_UNITS_PER_CELL;

/// A base-image pixel in window pixels.
const BASE_PX: f32 = 6.0 / 5.0;
/// A wildman's dot [ours: the original's palette entry 0xBF is not resolved to a colour here].
const WILD: [u8; 3] = [170, 140, 100];
/// A building's dot is the tribe's second shade; ours: its colour this much darker [guess: the original's
/// 5-byte tribe colour record is not read].
const BUILDING_SHADE: f32 = 0.7;
/// The shaman's disc: `2 size - 1` base pixels across at full detail (size 3).
const SHAMAN_SIZE: f32 = 5.0;
/// The north needle's half width, the original's 0x50 of 2048 a turn.
const NEEDLE_HALF: f32 = 0x50 as f32 * std::f32::consts::TAU / 2048.0;
const NEEDLE: [u8; 3] = [255, 255, 255];

/// What marks a thing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dot {
    /// 1 base pixel.
    Wildman,
    /// 2 x 2 base pixels in the tribe's colour.
    Person(TribeId),
    /// A disc in the tribe's colour, ringed near-black.
    Shaman(TribeId),
    /// 2 x 2 base pixels in the tribe's darker colour.
    Building(TribeId),
    /// Crossed swords, centred.
    Fight,
}

fn cells((x, z): (u16, u16)) -> Vec2 {
    Vec2::new(x as f32, z as f32) / WORLD_UNITS_PER_CELL as f32
}

/// Every mark `player` sees at `turn` and its map point (cells): none on a cell `player` has not explored under fog,
/// whoever's; nothing for people inside a building, vehicles, trees, scenery or effects. Buildings first, then
/// people, then the fights' swords on top (blinking 4 turns on, 4 off).
pub fn dots(map: &GameMap, player: TribeId, turn: u32) -> Vec<(Vec2, Dot)> {
    let hidden = |at: Vec2| {
        map.fog
            .as_ref()
            .is_some_and(|f| f.hides(player, (at.x as i32, at.y as i32)))
    };
    let mut out = Vec::new();
    for b in &map.buildings {
        let at = cells(b.centre());
        if let (Some(t), false) = (b.owner.tribe(), hidden(at)) {
            out.push((at, Dot::Building(t)));
        }
    }
    for u in map
        .units
        .iter()
        .filter(|u| u.inside.is_none() && u.is_alive())
    {
        let at = cells((u.x, u.z));
        if hidden(at) {
            continue;
        }
        let dot = match (u.map_owner(player), u.kind) {
            (Owner::Tribe(t), UnitKind::Shaman) => Dot::Shaman(t),
            (Owner::Tribe(t), _) => Dot::Person(t),
            _ => Dot::Wildman,
        };
        out.push((at, dot));
    }
    if turn % (2 * FIGHT_BLINK_TURNS) < FIGHT_BLINK_TURNS {
        for (_, m) in map.coordinators.melees.iter() {
            let at = m
                .centre
                .and_then(|id| map.units.iter().find(|u| u.id == id))
                .map_or(m.at, |u| (u.x, u.z));
            out.push((cells(at), Dot::Fight));
        }
    }
    out
}

/// An RGBA image being painted, `w` x `h`, `k` of its pixels per window unit.
pub struct Canvas<'a> {
    pub px: &'a mut [u8],
    pub w: usize,
    pub h: usize,
    pub k: f32,
}

impl Canvas<'_> {
    /// Sets a pixel, if it is in the image and inside the round window.
    fn set(&mut self, x: i32, y: i32, rgb: [u8; 3]) {
        if x < 0 || y < 0 || x as usize >= self.w || y as usize >= self.h {
            return;
        }
        let at = Vec2::new(
            (x as f32 + 0.5) / self.w as f32 - 0.5,
            (y as f32 + 0.5) / self.h as f32 - 0.5,
        );
        if !in_circle(at) {
            return;
        }
        let i = (y as usize * self.w + x as usize) * 4;
        self.px[i..i + 4].copy_from_slice(&[rgb[0], rgb[1], rgb[2], 255]);
    }

    /// The image point of a window share (`View::window_at`).
    fn point(&self, at: Vec2) -> Vec2 {
        (at + 0.5) * Vec2::new(self.w as f32, self.h as f32)
    }

    /// A square `side` image pixels wide centred on `p`.
    fn square(&mut self, p: Vec2, side: f32, rgb: [u8; 3]) {
        let n = side.round().max(1.0) as i32;
        let (x0, y0) = (
            (p.x - n as f32 / 2.0).round() as i32,
            (p.y - n as f32 / 2.0).round() as i32,
        );
        for y in y0..y0 + n {
            for x in x0..x0 + n {
                self.set(x, y, rgb);
            }
        }
    }

    /// A disc `radius` image pixels round `p`, and a ring `ring` pixels wide inside its edge.
    fn disc(&mut self, p: Vec2, radius: f32, fill: Option<[u8; 3]>, ring: Option<([u8; 3], f32)>) {
        let r = radius.ceil() as i32 + 1;
        for dy in -r..=r {
            for dx in -r..=r {
                let (x, y) = (p.x.floor() as i32 + dx, p.y.floor() as i32 + dy);
                let d = (Vec2::new(x as f32 + 0.5, y as f32 + 0.5) - p).length();
                if d > radius {
                    continue;
                }
                match ring {
                    Some((rgb, width)) if d > radius - width => self.set(x, y, rgb),
                    _ => {
                        if let Some(rgb) = fill {
                            self.set(x, y, rgb);
                        }
                    }
                }
            }
        }
    }

    /// A filled triangle.
    fn triangle(&mut self, [a, b, c]: [Vec2; 3], rgb: [u8; 3]) {
        let (lo, hi) = (a.min(b).min(c).floor(), a.max(b).max(c).ceil());
        let side = |p: Vec2, q: Vec2, r: Vec2| (q - p).perp_dot(r - p);
        for y in lo.y as i32..=hi.y as i32 {
            for x in lo.x as i32..=hi.x as i32 {
                let p = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
                let (s1, s2, s3) = (side(a, b, p), side(b, c, p), side(c, a, p));
                if (s1 >= 0.0 && s2 >= 0.0 && s3 >= 0.0) || (s1 <= 0.0 && s2 <= 0.0 && s3 <= 0.0) {
                    self.set(x, y, rgb);
                }
            }
        }
    }

    /// `pic` centred on `p`, each of its pixels `scale` image pixels, its see-through pixels left out.
    fn picture(&mut self, p: Vec2, pic: &shapes::Pixels, scale: i32) {
        let (x0, y0) = (
            (p.x - (pic.w as i32 * scale) as f32 / 2.0).round() as i32,
            (p.y - (pic.h as i32 * scale) as f32 / 2.0).round() as i32,
        );
        for j in 0..pic.h {
            for i in 0..pic.w {
                let q = &pic.px[(j * pic.w + i) * 4..][..4];
                if q[3] < 128 {
                    continue;
                }
                for y in 0..scale {
                    for x in 0..scale {
                        self.set(
                            x0 + i as i32 * scale + x,
                            y0 + j as i32 * scale + y,
                            [q[0], q[1], q[2]],
                        );
                    }
                }
            }
        }
    }
}

/// A tribe's building colour.
fn building_rgb(t: TribeId) -> [u8; 3] {
    tribe_rgb(t as u8).map(|c| (c as f32 * BUILDING_SHADE) as u8)
}

/// Paints the dots where `view` shows them, then the centre's circle and north needle for `player`.
pub fn paint(canvas: &mut Canvas, view: &View, dots: &[(Vec2, Dot)], player: TribeId) {
    let base = BASE_PX * canvas.k;
    let swords = shapes::swords();
    for &(at, dot) in dots {
        let p = canvas.point(view.window_at(at));
        match dot {
            Dot::Wildman => canvas.square(p, base, WILD),
            Dot::Person(t) => canvas.square(p, 2.0 * base, tribe_rgb(t as u8)),
            Dot::Building(t) => canvas.square(p, 2.0 * base, building_rgb(t)),
            Dot::Shaman(t) => canvas.disc(
                p,
                SHAMAN_SIZE * base / 2.0,
                Some(tribe_rgb(t as u8)),
                Some((OUTLINE, base.max(1.0))),
            ),
            Dot::Fight => canvas.picture(p, &swords, canvas.k.round().max(1.0) as i32),
        }
    }
    let centre = canvas.point(Vec2::ZERO);
    let r = (super::minimap::WINDOW.0 as f32 / 16.0 + 2.0) * canvas.k;
    canvas.disc(
        centre,
        r,
        None,
        Some((tribe_rgb(player as u8), canvas.k.max(1.0))),
    );
    let north = canvas.point(view.window_at(view.focus + Vec2::Y)) - centre;
    let a = north.y.atan2(north.x);
    let towards = |angle: f32, len: f32| centre + Vec2::from_angle(angle) * len;
    canvas.triangle(
        [
            towards(a, r + 4.0 * canvas.k),
            towards(a - NEEDLE_HALF, r),
            towards(a + NEEDLE_HALF, r),
        ],
        NEEDLE,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use game_core::building::{Building, BuildingKind};

    fn view() -> View {
        View {
            focus: Vec2::new(64.0, 64.0),
            forward: Vec2::Y,
            right: Vec2::X,
            cells: Vec2::splat(128.0 * 5.0 / 6.0),
        }
    }

    #[test]
    fn window_at_undoes_point_at() {
        let mut v = view();
        (v.forward, v.right) = (Vec2::new(0.6, 0.8), Vec2::new(0.8, -0.6));
        for at in [Vec2::ZERO, Vec2::new(0.2, -0.1), Vec2::new(-0.4, 0.3)] {
            assert!((v.window_at(v.point_at(at)) - at).length() < 1e-4, "{at}");
        }
    }

    #[test]
    fn people_buildings_and_the_shaman_get_their_dots_fog_hides_them() {
        let mut map = GameMap::sandbox_walk();
        map.buildings.clear();
        map.buildings.push(Building::new(
            BuildingKind::Temple,
            TribeId::Red,
            60 * 512,
            60 * 512,
            0,
        ));
        let d = dots(&map, TribeId::Blue, 0);
        assert!(d.iter().any(|(_, k)| *k == Dot::Building(TribeId::Red)));
        assert!(
            d.iter().any(|(_, k)| *k == Dot::Shaman(TribeId::Blue)),
            "the sandbox's shaman"
        );
        assert!(d.iter().all(|(_, k)| *k != Dot::Fight));
        map.fog = Some(game_core::fog::Fog::new(128, [TribeId::Blue].into_iter()));
        assert!(
            dots(&map, TribeId::Blue, 0).is_empty(),
            "nothing on unexplored cells"
        );
    }

    #[test]
    fn a_settled_spy_shows_others_its_disguise_colour() {
        let mut map = GameMap::sandbox_walk();
        map.units.clear();
        map.buildings.clear();
        let spy = map
            .spawn(TribeId::Red, UnitKind::Spy, (40 * 512, 40 * 512))
            .id;
        let u = map.units.iter_mut().find(|u| u.id == spy).unwrap();
        u.statuses.disguise = Some(game_core::disguise::Disguise::new(
            TribeId::Green,
            game_core::time::Ticks::ZERO,
        ));
        let person = |viewer| dots(&map, viewer, 0)[0].1;
        assert_eq!(person(TribeId::Blue), Dot::Person(TribeId::Green));
        assert_eq!(person(TribeId::Red), Dot::Person(TribeId::Red));
    }

    #[test]
    fn a_person_is_a_square_in_its_colour_and_the_needle_points_north() {
        let (w, h) = (200, 192);
        let mut px = vec![0u8; w * h * 4];
        let mut canvas = Canvas {
            px: &mut px,
            w,
            h,
            k: 2.0,
        };
        let v = view();
        paint(
            &mut canvas,
            &v,
            &[(Vec2::new(84.0, 64.0), Dot::Person(TribeId::Red))],
            TribeId::Blue,
        );
        let at = |x: usize, y: usize| &px[(y * w + x) * 4..][..3];
        let east = Vec2::new(20.0 / v.cells.x + 0.5, 0.5) * Vec2::new(w as f32, h as f32);
        assert_eq!(
            at(east.x as usize, east.y as usize),
            tribe_rgb(TribeId::Red as u8),
            "20 cells east, right of the centre"
        );
        let (cx, cy) = (w / 2, h / 2);
        let r = ((100.0 / 16.0 + 2.0) * 2.0) as usize;
        assert_eq!(at(cx, cy - r - 3), NEEDLE, "north is up at yaw 0");
        assert_ne!(at(cx, cy + r + 3), NEEDLE, "not south");
        assert_eq!(
            at(cx + r - 1, cy),
            tribe_rgb(TribeId::Blue as u8),
            "the player's circle"
        );
        assert_eq!(at(cx, cy), [0, 0, 0], "its inside left clear");
    }
}
