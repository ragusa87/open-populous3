//! The globe's state and input (rev/ui.md "Minimap and planet view" "Planet view": input,
//! transition), pure: the camera rig (`CameraRig::globe`) owns one while the planet view is open or on its way, and
//! moves its focus by what this returns, the globe centre being the camera focus as in the original.
//! Times are UI (camera) seconds, not sim time: the original counts frames, converted here at its frame rate where
//! the spec gives frames.

use crate::camera::torus_delta;
use bevy::math::Vec2;

/// The camera's rise before the morph and its settle after it: N frames, 3/4 of the frame rate (about 0.75 s).
pub const TRANSITION_SECS: f32 = 0.75;
/// The flat-to-sphere morph's 6 frames, at 30 frames a second [guess: the original's rate there is not traced].
pub const MORPH_SECS: f32 = 0.2;
/// A drag turns the globe this many cells per pixel times 1/R (R the disc's radius in pixels).
pub const DRAG_CELLS: f32 = 25.0;
/// The spin kept on release: at most 4 cells a frame, at 30 frames a second [guess, as `MORPH_SECS`].
pub const MAX_SPIN: f32 = 120.0;
/// Cells a second the arrow keys turn it (rev/ui.md "Planet view, dialog and panel details": about 15 at
/// 20 frames a second or more).
pub const KEY_TURN: f32 = 15.0;
/// How much faster the arrows turn it while Shift is held (same section).
pub const FAST_KEYS: f32 = 4.0;

/// The arrows' direction (x east, y north, -1..1) scaled for `Globe::keys`: four times with Shift (`fast`).
pub fn key_dir(dir: Vec2, fast: bool) -> Vec2 {
    if fast { dir * FAST_KEYS } else { dir }
}

/// Where the planet view is in its life.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Phase {
    /// The ground camera rising to its highest view, yaw easing to 0; seconds gone.
    Rising(f32),
    /// Flat to sphere; seconds gone.
    Morphing(f32),
    Open,
    /// Sphere back to flat over `secs`; seconds gone.
    Unmorphing {
        elapsed: f32,
        secs: f32,
    },
    /// The ground camera back to the saved view; seconds gone.
    Settling(f32),
}

/// What a step of the globe did.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Step {
    /// How far the centre moved (cells, north-up: +y is the map's +z).
    pub moved: Vec2,
    /// The way back to the ground view is over: the rig drops the globe.
    pub closed: bool,
}

/// A right click's turn to a cell, then a zoom in there.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Turn {
    /// The whole way, cells, the short way round.
    way: Vec2,
    elapsed: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Globe {
    pub phase: Phase,
    /// The spin kept from the last drag, cells a second; zero once a press stops it.
    pub spin: Vec2,
    /// Held by a left drag, and its last frame's move (cells a second).
    grab: Option<Vec2>,
    turn: Option<Turn>,
}

impl Globe {
    /// Opening, from the camera's rise.
    pub fn opening() -> Self {
        Globe {
            phase: Phase::Rising(0.0),
            spin: Vec2::ZERO,
            grab: None,
            turn: None,
        }
    }

    /// Already open (Shift or Ctrl + Enter, a save, a script).
    pub fn open() -> Self {
        Globe {
            phase: Phase::Open,
            ..Globe::opening()
        }
    }

    /// Takes input: open, and not turning to a right click.
    pub fn listens(&self) -> bool {
        self.phase == Phase::Open && self.turn.is_none()
    }

    /// The globe is what is drawn (between the camera's rise and settle).
    pub fn shown(&self) -> bool {
        matches!(
            self.phase,
            Phase::Morphing(_) | Phase::Open | Phase::Unmorphing { .. }
        )
    }

    /// On its way in or out (the music paused, the sounds stopped): not yet or no longer open.
    pub fn in_transition(&self) -> bool {
        self.phase != Phase::Open
    }

    /// How far the ground camera is to the globe's view, 0 the saved ground view, 1 its highest, eased.
    pub fn rise(&self) -> f32 {
        let ease = |t: f32| {
            let t = t.clamp(0.0, 1.0);
            t * t * (3.0 - 2.0 * t)
        };
        match self.phase {
            Phase::Rising(t) => ease(t / TRANSITION_SECS),
            Phase::Settling(t) => 1.0 - ease(t / TRANSITION_SECS),
            _ => 1.0,
        }
    }

    /// The morph's place: 0 the sphere, 1 flat (`projection::morph`).
    pub fn flatness(&self) -> f32 {
        match self.phase {
            Phase::Rising(_) | Phase::Settling(_) => 1.0,
            Phase::Morphing(t) => 1.0 - (t / MORPH_SECS).min(1.0),
            Phase::Open => 0.0,
            Phase::Unmorphing { elapsed, secs } => (elapsed / secs).min(1.0),
        }
    }

    /// The morph's flat end, pixels a cell: `FLAT_IN` opening, `FLAT_OUT` closing.
    pub fn flat_px_per_cell(&self) -> f32 {
        match self.phase {
            Phase::Unmorphing { .. } | Phase::Settling(_) => super::projection::FLAT_OUT,
            _ => super::projection::FLAT_IN,
        }
    }

    /// Enter: back to the ground where the centre is. Only once open; the zoom after a right click's turn
    /// (`jump`) unmorphs over N/2 instead of the morph's 6 frames.
    pub fn close(&mut self, jump: bool) {
        if self.phase == Phase::Open {
            let secs = if jump {
                TRANSITION_SECS / 2.0
            } else {
                MORPH_SECS
            };
            self.phase = Phase::Unmorphing { elapsed: 0.0, secs };
            (self.spin, self.grab, self.turn) = (Vec2::ZERO, None, None);
        }
    }

    /// A left press on the sphere: grabs it, which stops any spin (a plain click just stops it).
    pub fn grab(&mut self) {
        if self.listens() {
            self.spin = Vec2::ZERO;
            self.grab = Some(Vec2::ZERO);
        }
    }

    #[cfg(test)]
    pub fn grabbed(&self) -> bool {
        self.grab.is_some()
    }

    /// The pointer moved `px` pixels (y down) while grabbed, over `dt` seconds, on a disc of `radius` pixels: the
    /// sphere follows it, so the centre moves the other way, north-up.
    pub fn drag(&mut self, px: Vec2, radius: f32, dt: f32) -> Vec2 {
        let Some(grab) = self.grab.as_mut() else {
            return Vec2::ZERO;
        };
        let moved = Vec2::new(-px.x, px.y) * DRAG_CELLS / radius;
        *grab = if dt > 0.0 { moved / dt } else { Vec2::ZERO };
        moved
    }

    /// The left button let go: the last frame's move keeps it spinning, no friction.
    pub fn release(&mut self) {
        if let Some(last) = self.grab.take() {
            self.spin = last.clamp_length_max(MAX_SPIN);
        }
    }

    /// The arrow keys (x east, y north, `key_dir`) held for `dt` seconds.
    pub fn keys(&self, dir: Vec2, dt: f32) -> Vec2 {
        if self.listens() {
            dir * KEY_TURN * dt
        } else {
            Vec2::ZERO
        }
    }

    /// A right click on the sphere at map cell `to`, the centre at `from`: turns the short way there over N, then
    /// zooms in.
    pub fn turn_to(&mut self, from: Vec2, to: Vec2) {
        if self.listens() {
            self.release();
            self.spin = Vec2::ZERO;
            self.turn = Some(Turn {
                way: torus_delta(from, to),
                elapsed: 0.0,
            });
        }
    }

    /// Moves `dt` seconds on: the phases, the spin, a right click's turn.
    pub fn advance(&mut self, dt: f32) -> Step {
        let mut step = Step {
            moved: Vec2::ZERO,
            closed: false,
        };
        self.phase = match self.phase {
            Phase::Rising(t) if t + dt >= TRANSITION_SECS => Phase::Morphing(0.0),
            Phase::Rising(t) => Phase::Rising(t + dt),
            Phase::Morphing(t) if t + dt >= MORPH_SECS => Phase::Open,
            Phase::Morphing(t) => Phase::Morphing(t + dt),
            Phase::Open => Phase::Open,
            Phase::Unmorphing { elapsed, secs } if elapsed + dt >= secs => Phase::Settling(0.0),
            Phase::Unmorphing { elapsed, secs } => Phase::Unmorphing {
                elapsed: elapsed + dt,
                secs,
            },
            Phase::Settling(t) => {
                step.closed = t + dt >= TRANSITION_SECS;
                Phase::Settling(t + dt)
            }
        };
        if self.phase != Phase::Open {
            return step;
        }
        if let Some(turn) = self.turn.as_mut() {
            let before = (turn.elapsed / TRANSITION_SECS).min(1.0);
            turn.elapsed += dt;
            let after = (turn.elapsed / TRANSITION_SECS).min(1.0);
            step.moved = turn.way * (after - before);
            if after >= 1.0 {
                self.turn = None;
                self.close(true);
            }
        } else if self.grab.is_none() {
            step.moved = self.spin * dt;
        }
        step
    }
}

/// The ground camera on the way to and from the globe: (pitch, distance, yaw) `rise` of the way from the `saved`
/// ground view to `top` with yaw 0, the yaw the short way round.
pub fn camera_between(saved: (f32, f32, f32), top: (f32, f32), rise: f32) -> (f32, f32, f32) {
    use std::f32::consts::{PI, TAU};
    let yaw = (saved.2 + PI).rem_euclid(TAU) - PI;
    (
        saved.0 + (top.0 - saved.0) * rise,
        saved.1 + (top.1 - saved.1) * rise,
        yaw * (1.0 - rise),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(g: &mut Globe, secs: f32) -> Step {
        let mut total = Step {
            moved: Vec2::ZERO,
            closed: false,
        };
        for _ in 0..(secs * 100.0).round() as i32 {
            let s = g.advance(0.01);
            total.moved += s.moved;
            total.closed |= s.closed;
        }
        total
    }

    #[test]
    fn it_opens_by_rising_then_morphing() {
        let mut g = Globe::opening();
        assert!(!g.shown() && g.rise() == 0.0 && g.flatness() == 1.0);
        run(&mut g, TRANSITION_SECS / 2.0);
        assert!(g.rise() > 0.4 && g.rise() < 0.6 && !g.shown());
        run(&mut g, TRANSITION_SECS / 2.0 + 0.01);
        assert!(matches!(g.phase, Phase::Morphing(_)) && g.shown() && g.rise() == 1.0);
        run(&mut g, MORPH_SECS);
        assert_eq!((g.phase, g.flatness()), (Phase::Open, 0.0));
    }

    #[test]
    fn it_is_in_transition_until_open_and_once_closing() {
        let mut g = Globe::opening();
        assert!(g.in_transition());
        run(&mut g, TRANSITION_SECS + MORPH_SECS + 0.1);
        assert!(!g.in_transition());
        g.close(false);
        assert!(g.in_transition());
        assert!(!Globe::open().in_transition(), "Shift + Enter: at once");
    }

    #[test]
    fn it_closes_by_unmorphing_then_settling() {
        let mut g = Globe::open();
        g.close(false);
        assert!(g.shown() && g.flatness() == 0.0);
        run(&mut g, MORPH_SECS + 0.01);
        assert!(matches!(g.phase, Phase::Settling(_)) && !g.shown() && g.flatness() == 1.0);
        assert!(!run(&mut g, TRANSITION_SECS - 0.05).closed);
        assert!(run(&mut g, 0.06).closed);
    }

    #[test]
    fn enter_does_nothing_on_the_way() {
        let mut g = Globe::opening();
        g.close(false);
        assert_eq!(g.phase, Phase::Rising(0.0));
    }

    #[test]
    fn a_drag_follows_the_pointer_and_its_last_move_keeps_spinning() {
        let mut g = Globe::open();
        g.grab();
        let moved = g.drag(Vec2::new(10.0, -4.0), 250.0, 0.02);
        assert_eq!(
            moved,
            Vec2::new(-1.0, -0.4),
            "pulled right and up: the centre goes west and south"
        );
        assert_eq!(g.advance(0.02).moved, Vec2::ZERO, "held: no spin");
        g.release();
        assert_eq!(g.spin, Vec2::new(-50.0, -20.0));
        let s = run(&mut g, 1.0);
        assert!(
            (s.moved - Vec2::new(-50.0, -20.0)).length() < 1e-3,
            "no friction"
        );
        g.grab();
        g.release();
        assert_eq!(g.spin, Vec2::ZERO, "a plain click stops it");
    }

    #[test]
    fn a_still_release_and_a_flick_are_capped() {
        let mut g = Globe::open();
        g.grab();
        g.drag(Vec2::new(30.0, 0.0), 100.0, 0.016);
        g.drag(Vec2::ZERO, 100.0, 0.016);
        g.release();
        assert_eq!(g.spin, Vec2::ZERO, "stopped before letting go");
        g.grab();
        g.drag(Vec2::new(400.0, 0.0), 100.0, 0.016);
        g.release();
        assert!((g.spin.length() - MAX_SPIN).abs() < 1e-3);
    }

    #[test]
    fn shift_turns_it_four_times_faster() {
        assert_eq!(key_dir(Vec2::Y, false), Vec2::Y);
        assert_eq!(key_dir(Vec2::new(-1.0, 1.0), true), Vec2::new(-4.0, 4.0));
    }

    #[test]
    fn arrows_turn_it_north_up_only_once_open() {
        assert_eq!(
            Globe::open().keys(Vec2::new(0.0, 1.0), 0.5),
            Vec2::new(0.0, KEY_TURN / 2.0)
        );
        assert_eq!(Globe::opening().keys(Vec2::X, 0.5), Vec2::ZERO);
    }

    #[test]
    fn a_right_click_turns_the_short_way_then_zooms_in() {
        let mut g = Globe::open();
        g.spin = Vec2::X;
        g.turn_to(Vec2::new(250.0, 10.0), Vec2::new(6.0, 4.0));
        assert!(!g.listens());
        let s = run(&mut g, TRANSITION_SECS + 0.01);
        assert!(
            (s.moved - Vec2::new(12.0, -6.0)).length() < 1e-3,
            "across the edge, the spin dropped: {}",
            s.moved
        );
        assert!(
            matches!(g.phase, Phase::Unmorphing { secs, .. } if secs == TRANSITION_SECS / 2.0),
            "{:?}",
            g.phase
        );
        assert!(!run(&mut g, TRANSITION_SECS / 2.0).closed);
        assert!(run(&mut g, TRANSITION_SECS + 0.02).closed);
    }

    #[test]
    fn the_camera_rises_with_the_yaw_easing_to_zero() {
        let saved = (0.35, 25.4, 3.0 * std::f32::consts::FRAC_PI_2);
        assert_eq!(
            camera_between(saved, (1.35, 115.0), 1.0),
            (1.35, 115.0, 0.0)
        );
        let (p, d, yaw) = camera_between(saved, (1.35, 115.0), 0.0);
        assert!(
            (p, d) == (0.35, 25.4) && (yaw + std::f32::consts::FRAC_PI_2).abs() < 1e-5,
            "the same view, the short way"
        );
        let half = camera_between(saved, (1.35, 115.0), 0.5);
        assert!((half.2 + std::f32::consts::FRAC_PI_4).abs() < 1e-5);
    }
}
