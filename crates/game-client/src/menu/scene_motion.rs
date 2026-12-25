//! How the main menu's painted scene moves (ui-and-editor.md "Main menu"), pure: each layer's place, the flows of
//! the clouds and water, the lightning and the rays, in pixels of the picture (`SIZE`), y down. `scene` draws them.

use bevy::math::{Affine2, Vec2};
use std::f32::consts::TAU;

/// The picture the layers are cut from.
pub const SIZE: Vec2 = Vec2::new(1730.0, 909.0);

const PARALLAX: f32 = 22.0;
const HAND_FLOAT: f32 = 7.0;
const HAND_PRESS: f32 = 16.0;
const CLOUD_DRIFT: f32 = 16.0;
const TREE_SWAY_DEGREES: f32 = 0.3;
const STRIKES_PER_MINUTE: f32 = 8.0;
const RAYS: f32 = 0.5;
/// Where a strike's bolt hangs from, and its scale (mirrored when negative).
const STRIKES: [(Vec2, f32); 3] = [
    (Vec2::new(530.0, 160.0), 1.0),
    (Vec2::new(640.0, 158.0), -0.8),
    (Vec2::new(455.0, 140.0), 1.1),
];

/// The layers, back to front, in the order of the shader's list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layer {
    Sky,
    Light,
    Valley,
    Hand,
    Ledge,
    Tree,
    /// Motes and leaves (`air`).
    Air,
}

impl Layer {
    /// Those the shader draws.
    pub const PAINTED: [Layer; 6] = [
        Layer::Sky,
        Layer::Light,
        Layer::Valley,
        Layer::Hand,
        Layer::Ledge,
        Layer::Tree,
    ];

    fn depth(self) -> f32 {
        match self {
            Layer::Sky => 0.15,
            Layer::Light => 0.2,
            Layer::Valley => 0.4,
            Layer::Hand => 0.75,
            Layer::Ledge => 1.0,
            Layer::Tree => 1.25,
            Layer::Air => 1.5,
        }
    }

    /// What it turns around, from the picture's middle.
    fn pivot(self) -> Vec2 {
        match self {
            Layer::Hand => SIZE * Vec2::new(0.25, -0.5),
            Layer::Tree => SIZE * Vec2::new(-0.5, 0.25),
            _ => Vec2::ZERO,
        }
    }
}

/// A layer's own motion over the parallax: its offset and its turn (radians, clockwise), and the most each may be.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Own {
    offset: Vec2,
    turn: f32,
    most_offset: f32,
    most_turn: f32,
}

fn own_motion(layer: Layer, time: f32, since_press: f32) -> Own {
    match layer {
        Layer::Hand => Own {
            offset: Vec2::new(
                (time * 0.43).sin() * HAND_FLOAT * 0.6,
                (time * 0.7).sin() * HAND_FLOAT + press(since_press) * HAND_PRESS,
            ),
            turn: ((time * 0.5).sin() * HAND_FLOAT * 0.06).to_radians(),
            most_offset: HAND_FLOAT + HAND_PRESS,
            most_turn: (HAND_FLOAT * 0.06).to_radians(),
        },
        Layer::Tree => Own {
            turn: (((time * 0.6).sin() + 0.4 * (time * 1.7).sin()) * TREE_SWAY_DEGREES)
                .to_radians(),
            most_turn: (1.4 * TREE_SWAY_DEGREES).to_radians(),
            ..Own::default()
        },
        Layer::Sky => Own {
            most_offset: CLOUD_DRIFT / 2.0,
            ..Own::default()
        },
        _ => Own::default(),
    }
}

/// How far a layer slides for a pointer at `eye` (-1..1 from the window's middle on each axis).
fn parallax(eye: Vec2, depth: f32) -> Vec2 {
    -eye * depth * PARALLAX * Vec2::new(1.0, 0.6)
}

/// The smallest scale that hides the picture's edges when it moves by up to `offset` and turns by up to `turn`
/// around `pivot` (from its middle).
fn cover(offset: Vec2, turn: f32, pivot: Vec2) -> f32 {
    let half = SIZE / 2.0;
    let farthest = half + pivot.abs();
    let turned = turn * Vec2::new(farthest.y, farthest.x);
    ((half + offset) / (half - turned)).max_element()
}

/// From a layer's own pixels to where they show in the picture.
pub fn pose(layer: Layer, time: f32, eye: Vec2, since_press: f32) -> Affine2 {
    let own = own_motion(layer, time, since_press);
    let offset = parallax(eye, layer.depth()) + own.offset;
    let (middle, pivot) = (SIZE / 2.0, layer.pivot());
    let most = parallax(-Vec2::ONE, layer.depth()) + own.most_offset;
    let scale = cover(most, own.most_turn, pivot);
    Affine2::from_translation(middle + offset)
        * Affine2::from_scale(Vec2::splat(scale))
        * Affine2::from_translation(pivot)
        * Affine2::from_angle(own.turn)
        * Affine2::from_translation(-pivot - middle)
}

/// Two copies of a picture half a cycle apart, the second drawn over the first at `weight`: each jumps back (from
/// `shift` 0.5 to -0.5) only while it does not show.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Flow {
    pub shift: [f32; 2],
    pub weight: f32,
}

pub fn flow(time: f32, period: f32) -> Flow {
    let a = (time / period).rem_euclid(1.0);
    let b = (a + 0.5).fract();
    Flow {
        shift: [a - 0.5, b - 0.5],
        weight: 1.0 - (2.0 * b - 1.0).abs(),
    }
}

pub fn clouds(time: f32) -> Flow {
    let f = flow(time, 40.0);
    Flow {
        shift: f.shift.map(|s| s * CLOUD_DRIFT),
        ..f
    }
}

/// How bright the lightning is this long after the strike: the strike, a dark gap, a weaker one, a decay.
pub fn bolt_light(since: f32) -> f32 {
    match since {
        t if !(0.0..=0.9).contains(&t) => 0.0,
        t if t < 0.07 => 1.0,
        t if t < 0.12 => 0.15,
        t if t < 0.2 => 0.8,
        t => 0.8 * (1.0 - (t - 0.2) / 0.7).powi(2),
    }
}

/// The hand's dip after an entry is chosen: 0 to 1 and back.
fn press(since: f32) -> f32 {
    if !(0.0..=0.9).contains(&since) {
        return 0.0;
    }
    (std::f32::consts::PI * (since / 0.9).powf(0.55)).sin()
}

/// How bright each light ray is.
pub fn rays(time: f32) -> [f32; 5] {
    std::array::from_fn(|i| {
        let i = i as f32;
        RAYS * (0.5 + 0.5 * (time * (0.23 + i * 0.05) + i * 1.9).sin())
    })
}

/// `from` moved towards `to`, at `rate` a second whatever the frame rate.
pub fn approach(from: f32, to: f32, dt: f32, rate: f32) -> f32 {
    from + (to - from) * (1.0 - (-rate * dt).exp())
}

/// Random numbers for what is only looked at.
#[derive(Clone, Debug)]
pub struct Rng(pub u32);

impl Rng {
    pub fn between(&mut self, low: f32, high: f32) -> f32 {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        low + (high - low) * ((self.0 >> 8) as f32 / (1u32 << 24) as f32)
    }
}

/// The scene's clock: where the eye is, the last strike and the last press.
#[derive(Clone, Debug)]
pub struct Clock {
    pub time: f32,
    pub eye: Vec2,
    pub rng: Rng,
    pressed: f32,
    struck: f32,
    spot: usize,
    next_strike: f32,
}

impl Clock {
    pub fn new(seed: u32) -> Self {
        let mut rng = Rng(seed);
        Clock {
            time: 0.0,
            eye: Vec2::ZERO,
            pressed: f32::NEG_INFINITY,
            struck: f32::NEG_INFINITY,
            spot: 0,
            next_strike: strike_wait(&mut rng),
            rng,
        }
    }

    /// `dt` seconds on, the eye following the pointer (-1..1 from the window's middle).
    pub fn advance(&mut self, dt: f32, pointer: Vec2) {
        self.time += dt;
        self.eye = Vec2::new(
            approach(self.eye.x, pointer.x, dt, 3.0),
            approach(self.eye.y, pointer.y, dt, 3.0),
        );
        if self.time >= self.next_strike {
            self.struck = self.time;
            self.spot = (self.rng.between(0.0, STRIKES.len() as f32) as usize) % STRIKES.len();
            self.next_strike = self.time + strike_wait(&mut self.rng);
        }
    }

    pub fn press(&mut self) {
        self.pressed = self.time;
    }

    pub fn pose(&self, layer: Layer) -> Affine2 {
        pose(layer, self.time, self.eye, self.time - self.pressed)
    }

    /// The bolt's top, its scale and its light.
    pub fn bolt(&self) -> (Vec2, f32, f32) {
        let (at, scale) = STRIKES[self.spot];
        (at, scale, bolt_light(self.time - self.struck))
    }
}

fn strike_wait(rng: &mut Rng) -> f32 {
    60.0 / STRIKES_PER_MINUTE * rng.between(0.5, 1.5)
}

/// How many screen pixels a picture pixel takes to fill a `window`, cropped on one axis.
pub fn cover_scale(window: Vec2) -> f32 {
    (window / SIZE).max_element()
}

/// A gentle 0 to 1 and back over `period`.
pub fn breathe(time: f32, period: f32) -> f32 {
    0.5 - 0.5 * (time / period * TAU).cos()
}

#[cfg(test)]
mod tests {
    use super::*;

    const LAYERS: [Layer; 7] = [
        Layer::Sky,
        Layer::Light,
        Layer::Valley,
        Layer::Hand,
        Layer::Ledge,
        Layer::Tree,
        Layer::Air,
    ];

    #[test]
    fn no_layer_shows_an_edge_wherever_the_pointer_is() {
        for layer in LAYERS {
            for step in 0..200 {
                let time = step as f32 * 0.37;
                for eye in [Vec2::ONE, -Vec2::ONE, Vec2::new(1.0, -1.0), Vec2::ZERO] {
                    let from_screen = pose(layer, time, eye, 0.2).inverse();
                    for corner in [Vec2::ZERO, SIZE, SIZE * Vec2::X, SIZE * Vec2::Y] {
                        let p = from_screen.transform_point2(corner);
                        assert!(
                            p.cmpge(Vec2::splat(-0.01)).all() && p.cmple(SIZE + 0.01).all(),
                            "{layer:?} at {time} s, eye {eye}: {p}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn nearer_layers_move_more_and_away_from_the_pointer() {
        let shift = |layer| {
            let middle = |eye| pose(layer, 0.0, eye, 9.0).transform_point2(SIZE / 2.0).x;
            middle(Vec2::X) - middle(Vec2::ZERO)
        };
        assert!(shift(Layer::Sky) < 0.0);
        assert!(shift(Layer::Ledge) < shift(Layer::Valley));
    }

    #[test]
    fn the_hand_dips_when_an_entry_is_chosen_then_comes_back() {
        let y = |since| {
            pose(Layer::Hand, 1.0, Vec2::ZERO, since)
                .transform_point2(SIZE / 2.0)
                .y
        };
        assert!(y(0.25) > y(9.0) + 10.0);
        assert_eq!(y(1.0), y(9.0));
    }

    #[test]
    fn a_flow_jumps_back_only_while_hidden() {
        let period = 5.0;
        let first_jumps = flow(period, period);
        assert_eq!(first_jumps.shift[0], -0.5);
        assert_eq!(first_jumps.weight, 1.0, "covered by the second copy");
        let second_jumps = flow(period / 2.0, period);
        assert_eq!(second_jumps.shift[1], -0.5);
        assert_eq!(second_jumps.weight, 0.0);
    }

    #[test]
    fn lightning_flashes_twice_then_fades() {
        assert_eq!(bolt_light(-0.1), 0.0);
        assert_eq!(bolt_light(0.0), 1.0);
        assert!(bolt_light(0.1) < bolt_light(0.15));
        assert!(bolt_light(0.3) > bolt_light(0.6));
        assert_eq!(bolt_light(2.0), 0.0);
    }

    #[test]
    fn the_clock_strikes_about_eight_times_a_minute() {
        let mut clock = Clock::new(7);
        let mut lit = false;
        let mut strikes = 0;
        for _ in 0..60 * 600 {
            clock.advance(1.0 / 60.0, Vec2::ZERO);
            let now = clock.bolt().2 > 0.0;
            strikes += u32::from(now && !lit);
            lit = now;
        }
        assert!((60..=100).contains(&strikes), "{strikes} in 10 minutes");
    }

    #[test]
    fn approach_does_not_depend_on_the_frame_rate() {
        let one = approach(0.0, 1.0, 0.1, 3.0);
        let two = approach(approach(0.0, 1.0, 0.05, 3.0), 1.0, 0.05, 3.0);
        assert!((one - two).abs() < 1e-5);
    }

    #[test]
    fn the_picture_fills_any_window() {
        for window in [Vec2::new(1280.0, 720.0), Vec2::new(800.0, 1200.0)] {
            let shown = SIZE * cover_scale(window);
            assert!(shown.cmpge(window - 0.01).all());
        }
    }
}
