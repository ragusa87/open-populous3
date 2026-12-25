//! Menu nodes sliding into place when a page opens.

use bevy::prelude::*;
use bevy::ui::UiTransform;

/// `from` (pixels) to its place, once `delay` seconds have passed.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
#[require(UiTransform)]
pub(super) struct SlideIn {
    pub from: Vec2,
    pub delay: f32,
    pub length: f32,
    age: f32,
}

impl SlideIn {
    pub fn new(from: Vec2, delay: f32, length: f32) -> Self {
        SlideIn {
            from,
            delay,
            length,
            age: 0.0,
        }
    }

    fn offset(&self) -> Vec2 {
        let left = 1.0 - ((self.age - self.delay) / self.length).clamp(0.0, 1.0);
        self.from * left.powi(3)
    }
}

pub(super) fn slide(time: Res<Time>, mut nodes: Query<(&mut SlideIn, &mut UiTransform)>) {
    for (mut s, mut transform) in &mut nodes {
        let offset = s.offset();
        transform.set_if_neq(UiTransform::from_translation(Val2::px(offset.x, offset.y)));
        if s.age < s.delay + s.length {
            s.age += time.delta_secs().min(0.05);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_waits_then_slides_to_its_place_and_stays() {
        let at = |age| {
            SlideIn {
                age,
                ..SlideIn::new(Vec2::new(-100.0, 0.0), 0.5, 1.0)
            }
            .offset()
            .x
        };
        assert_eq!(at(0.2), -100.0);
        assert!(at(1.0) > -50.0 && at(1.0) < 0.0, "fast first");
        assert_eq!(at(1.5), 0.0);
        assert_eq!(at(9.0), 0.0);
    }
}
