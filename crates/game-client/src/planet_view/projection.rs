//! The globe's projection (rev/ui.md "Minimap and planet view" "Planet view"): an inverse stereographic
//! map of the 80 cells around the globe centre onto a disc on screen, north-up, height ignored. Pure: screen
//! positions are in window pixels, y down; map offsets in cells, x east, y the map's +z.

use crate::camera::torus_delta;
use bevy::math::Vec2;

/// The hemisphere drawn: offsets up to this many cells from the centre, which lands on the rim.
pub const HEMISPHERE: f32 = 40.0;
/// The disc's radius as a fraction of the window height.
pub const RADIUS_OF_HEIGHT: f32 = 0.4;
/// The original's screen height, which `FLAT_IN` and `FLAT_OUT` are for.
pub const ORIGINAL_LINES: f32 = 480.0;
/// The morph's flat end, pixels per cell on `ORIGINAL_LINES`, opening the globe.
pub const FLAT_IN: f32 = 21.0;
/// The morph's flat end, pixels per cell on `ORIGINAL_LINES`, closing it.
pub const FLAT_OUT: f32 = 18.0;
/// The shade that leaves a colour as it is (`shade` is 20..63).
pub const SHADE_NEUTRAL: f32 = 32.0;
/// `light`'s scale into `shade` (rev/ui.md "Planet view, dialog and panel details": 64, correcting the
/// "Planet view" formula's 16): 52 at the centre.
pub const SHADE_SCALE: f32 = 64.0;
/// Above this shade a specular term is added (same section: `8 shade` past 352).
pub const SPECULAR_FROM: f32 = 44.0;

/// Where the globe is on screen: its centre and radius, in window pixels (y down).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Disc {
    pub centre: Vec2,
    pub radius: f32,
}

impl Disc {
    /// The original's disc: centred in the part of the window right of the panel, radius 0.4 of its height.
    pub fn in_window(panel_width: f32, width: f32, height: f32) -> Self {
        Disc {
            centre: Vec2::new((panel_width + width) / 2.0, height / 2.0),
            radius: RADIUS_OF_HEIGHT * height,
        }
    }

    /// Screen point of a map offset `d` (cells, from `offset`), or `None` past the hemisphere's 40 cells.
    pub fn to_screen(&self, d: Vec2) -> Option<Vec2> {
        let d2 = d.length_squared();
        (d2 < HEMISPHERE * HEMISPHERE).then(|| {
            let k = 2.0 * HEMISPHERE * self.radius / (d2 + HEMISPHERE * HEMISPHERE);
            self.centre + Vec2::new(d.x, -d.y) * k
        })
    }

    /// The map offset (cells) under a screen point, or `None` off the sphere: `to_screen`'s inverse.
    pub fn to_map(&self, p: Vec2) -> Option<Vec2> {
        let v = p - self.centre;
        let len = v.length();
        if len == 0.0 {
            return Some(Vec2::ZERO);
        }
        let rho = len / (2.0 * HEMISPHERE * self.radius);
        let under = 1.0 - (2.0 * HEMISPHERE * rho).powi(2);
        if under < 0.0 {
            return None;
        }
        let d = (1.0 - under.sqrt()) / (2.0 * rho);
        let dir = v / len;
        Some(Vec2::new(dir.x, -dir.y) * d)
    }

    /// The morph's flat end of a map offset: `px_per_cell` (`FLAT_IN`/`FLAT_OUT`) pixels a cell on the
    /// original's 480 lines, scaled to the window as the radius is, north-up.
    pub fn flat(&self, d: Vec2, px_per_cell: f32) -> Vec2 {
        self.centre
            + Vec2::new(d.x, -d.y) * px_per_cell * self.radius / (RADIUS_OF_HEIGHT * ORIGINAL_LINES)
    }

    /// A mark's size at screen point `p`: full within R/sqrt(2) of the centre, then shrinking linearly to half at
    /// the rim (the original's curve between the two is not traced: a straight line [guess]).
    pub fn mark_scale(&self, p: Vec2) -> f32 {
        let inner = self.radius / std::f32::consts::SQRT_2;
        let r = (p - self.centre).length();
        if r <= inner {
            1.0
        } else {
            1.0 - 0.5 * ((r - inner) / (self.radius - inner)).min(1.0)
        }
    }

    /// `shade` at screen point `p`.
    pub fn shade_at(&self, p: Vec2) -> f32 {
        shade((p - self.centre) / self.radius)
    }
}

/// The signed offset (cells) of a map cell from the globe centre, the short way round the torus.
pub fn offset(cell: Vec2, centre: Vec2) -> Vec2 {
    torus_delta(centre, cell)
}

/// The globe's light at a vertex before its scale, `n` its screen offset from the centre over the radius (y down):
/// lit from the upper right, a bright rim and a small highlight.
pub fn light(n: Vec2) -> f32 {
    let n2 = n.length_squared();
    let l = 0.8 * (1.05 - n2).max(0.0).sqrt() - 0.4 * n.y + 0.4 * n.x;
    (0.4 * l).max(-0.2) + (2.0 * (n2 - 0.9)).max(0.0) + 0.2 * l.powi(4) + 0.4
}

/// The globe's shade at a vertex: 20..63, `SHADE_NEUTRAL` leaving its colour as it is.
pub fn shade(n: Vec2) -> f32 {
    (SHADE_SCALE * light(n)).clamp(20.0, 63.0)
}

/// A shade's effect on a colour on the palette's scale (0..1): multiplied by the first, the second added. Below
/// `SHADE_NEUTRAL` the colour darkens (grey `min(8 shade, 255)`, as the 3D objects' faces); above `SPECULAR_FROM`
/// a neutral grey specular is added, `min((8 shade - 352)^2 / 200, 255)` out of 255 (rev/ui.md "Planet view,
/// dialog and panel details": 20 at the centre's 52, 115 at 63; the section's own worked values for 50 and 52
/// do not fit its formula, docs/todo/ui.md).
pub fn tint(shade: f32) -> (f32, f32) {
    let past = 8.0 * (shade - SPECULAR_FROM).max(0.0);
    (
        (8.0 * shade).min(255.0) / 255.0,
        (past * past / 200.0).min(255.0) / 255.0,
    )
}

/// The flat-to-sphere morph: `t` 0 is the sphere, 1 the flat end (the original's `t / 256`).
pub fn morph(sphere: Vec2, flat: Vec2, t: f32) -> Vec2 {
    sphere.lerp(flat, t)
}

#[cfg(test)]
mod tests {
    use super::*;

    const DISC: Disc = Disc {
        centre: Vec2::new(740.0, 360.0),
        radius: 288.0,
    };

    #[test]
    fn the_disc_sits_right_of_the_panel() {
        let d = Disc::in_window(200.0, 1280.0, 720.0);
        assert_eq!(d.centre, Vec2::new(740.0, 360.0));
        assert_eq!(d.radius, 288.0);
    }

    #[test]
    fn the_centre_cell_is_the_centre_and_north_is_up() {
        assert_eq!(DISC.to_screen(Vec2::ZERO), Some(DISC.centre));
        let north = DISC.to_screen(Vec2::new(0.0, 10.0)).unwrap();
        assert!(north.y < DISC.centre.y && north.x == DISC.centre.x);
        let east = DISC.to_screen(Vec2::new(10.0, 0.0)).unwrap();
        assert!(east.x > DISC.centre.x && east.y == DISC.centre.y);
    }

    #[test]
    fn forty_cells_is_the_rim_and_past_it_is_hidden() {
        let near = DISC.to_screen(Vec2::new(39.999, 0.0)).unwrap();
        assert!((near.x - DISC.centre.x - DISC.radius).abs() < 0.01);
        assert_eq!(DISC.to_screen(Vec2::new(40.0, 0.0)), None);
        assert_eq!(DISC.to_screen(Vec2::new(30.0, 30.0)), None);
        assert!(DISC.to_screen(Vec2::new(28.0, 28.0)).is_some());
    }

    #[test]
    fn near_the_centre_a_cell_is_about_r_over_20_pixels() {
        let p = DISC.to_screen(Vec2::new(0.1, 0.0)).unwrap();
        assert!(((p.x - DISC.centre.x) / 0.1 - DISC.radius / 20.0).abs() < 0.01);
    }

    #[test]
    fn to_map_undoes_to_screen() {
        for d in [
            Vec2::new(0.5, 0.0),
            Vec2::new(-12.0, 7.0),
            Vec2::new(25.0, -25.0),
            Vec2::new(0.0, -39.0),
        ] {
            let back = DISC.to_map(DISC.to_screen(d).unwrap()).unwrap();
            assert!((back - d).length() < 1e-3, "{d} came back as {back}");
        }
        assert_eq!(DISC.to_map(DISC.centre), Some(Vec2::ZERO));
    }

    #[test]
    fn off_the_sphere_is_no_cell() {
        assert_eq!(
            DISC.to_map(DISC.centre + Vec2::new(DISC.radius + 1.0, 0.0)),
            None
        );
        let rim = DISC
            .to_map(DISC.centre + Vec2::new(0.0, -DISC.radius))
            .unwrap();
        assert!((rim - Vec2::new(0.0, 40.0)).length() < 1e-3);
    }

    #[test]
    fn offsets_wrap_the_short_way() {
        assert_eq!(
            offset(Vec2::new(2.0, 10.0), Vec2::new(254.0, 10.0)),
            Vec2::new(4.0, 0.0)
        );
        assert_eq!(
            offset(Vec2::new(250.0, 3.0), Vec2::new(4.0, 253.0)),
            Vec2::new(-10.0, 6.0)
        );
    }

    #[test]
    fn marks_shrink_to_half_at_the_rim() {
        assert_eq!(DISC.mark_scale(DISC.centre), 1.0);
        assert_eq!(
            DISC.mark_scale(DISC.centre + Vec2::new(DISC.radius * 0.7, 0.0)),
            1.0
        );
        assert_eq!(
            DISC.mark_scale(DISC.centre + Vec2::new(0.0, DISC.radius)),
            0.5
        );
        let mid = DISC.mark_scale(DISC.centre + Vec2::new(DISC.radius * 0.85, 0.0));
        assert!(mid > 0.5 && mid < 1.0);
    }

    #[test]
    fn the_light_comes_from_the_upper_right_with_a_bright_rim() {
        assert!(light(Vec2::new(0.4, -0.4)) > light(Vec2::ZERO));
        assert!(light(Vec2::ZERO) > light(Vec2::new(-0.4, 0.4)));
        assert!(
            light(Vec2::new(-0.99, 0.0)) > light(Vec2::new(-0.8, 0.0)),
            "the rim brightens"
        );
        for n in [
            Vec2::ZERO,
            Vec2::new(1.0, 1.0),
            Vec2::new(-0.7, 0.7),
            Vec2::new(0.6, -0.6),
        ] {
            assert!((20.0..=63.0).contains(&shade(n)));
        }
    }

    #[test]
    fn the_centre_is_shade_52_and_32_is_neutral() {
        assert!(
            (shade(Vec2::ZERO) - 52.0).abs() < 0.5,
            "{}",
            shade(Vec2::ZERO)
        );
        assert_eq!(tint(SHADE_NEUTRAL).1, 0.0);
        assert!((tint(SHADE_NEUTRAL).0 - 1.0).abs() < 0.01);
        assert!(tint(20.0).0 < 0.7, "darkened");
        assert_eq!(tint(52.0).0, 1.0);
        let add = |shade: f32| (tint(shade).1 * 255.0).round();
        assert_eq!(
            (add(44.0), add(52.0), add(63.0)),
            (0.0, 20.0, 116.0),
            "(8 shade - 352)^2 / 200: 115.52 at 63"
        );
        assert!(
            shade(Vec2::new(-0.6, 0.6)) < shade(Vec2::new(0.6, -0.6)),
            "lit from the upper right"
        );
    }

    #[test]
    fn the_morph_runs_from_the_sphere_to_the_flat_end() {
        let d = Vec2::new(10.0, 5.0);
        let sphere = DISC.to_screen(d).unwrap();
        let flat = DISC.flat(d, FLAT_IN);
        assert_eq!(
            flat,
            DISC.centre + Vec2::new(210.0, -105.0) * 1.5,
            "21 px on 480 lines, 31.5 on 720"
        );
        assert_eq!(morph(sphere, flat, 0.0), sphere);
        assert_eq!(morph(sphere, flat, 1.0), flat);
        assert_eq!(morph(sphere, flat, 0.5), (sphere + flat) / 2.0);
    }
}
