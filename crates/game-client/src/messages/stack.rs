//! The message icons falling into their column (rev/ui.md "Messages: icons and the message dialog", "Icon
//! physics"): oldest at the bottom of the screen, each newer one resting on the one before, dropped from the top
//! under gravity and bouncing. Heights and speeds in 1/65536 of the screen height, one step per frame of the
//! original.

use game_core::message::MessageId;

pub const SCREEN: i32 = 65536;
pub const GRAVITY: i32 = 1365;
/// An icon's height: 25 lines of 480.
pub const ICON_H: i32 = 25 * SCREEN / 480;
/// Steps a second: the original's frame rate where it was measured (35 fps) [guess for ours].
pub const STEPS_PER_SEC: f32 = 35.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Icon {
    pub id: MessageId,
    /// Its top.
    pub y: i32,
    /// Downwards.
    pub v: i32,
    /// The part of the impact speed kept on a bounce, /256.
    pub k: u32,
    pub landed: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    /// It touched what is under it for the first time.
    Landed(MessageId),
    Bounced,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Stack {
    pub icons: Vec<Icon>,
}

impl Stack {
    /// Follows the message list (oldest first, with each one's bounce): the gone are dropped, the new dropped in
    /// from the top at a speed drawn from its id.
    pub fn sync(&mut self, messages: &[(MessageId, u32)]) -> Vec<MessageId> {
        self.icons
            .retain(|i| messages.iter().any(|(id, _)| *id == i.id));
        let mut added = Vec::new();
        for &(id, k) in messages {
            if !self.icons.iter().any(|i| i.id == id) {
                self.icons.push(Icon {
                    id,
                    y: 0,
                    v: start_speed(id),
                    k,
                    landed: false,
                });
                added.push(id);
            }
        }
        self.icons
            .sort_by_key(|i| messages.iter().position(|(id, _)| *id == i.id));
        added
    }

    /// One frame: each icon moves, stops on what is under it (bouncing off it while fast enough), then falls faster.
    pub fn step(&mut self) -> Vec<Event> {
        let mut events = Vec::new();
        for i in 0..self.icons.len() {
            let floor = if i == 0 { SCREEN } else { self.icons[i - 1].y } - ICON_H;
            let icon = &mut self.icons[i];
            icon.y += icon.v;
            if icon.y >= floor {
                icon.y = floor;
                if !icon.landed {
                    icon.landed = true;
                    events.push(Event::Landed(icon.id));
                }
                if icon.v > GRAVITY {
                    icon.v = -((icon.v as i64 * icon.k as i64) >> 8) as i32;
                    events.push(Event::Bounced);
                } else {
                    icon.v = 0;
                }
            }
            icon.v += GRAVITY;
        }
        events
    }

    pub fn get(&self, id: MessageId) -> Option<&Icon> {
        self.icons.iter().find(|i| i.id == id)
    }
}

/// 1092 plus 0..546, drawn from the id.
fn start_speed(id: MessageId) -> i32 {
    1092 + (id.raw().wrapping_mul(2_654_435_761) % 546) as i32
}

#[cfg(test)]
mod tests {
    use super::*;
    use game_core::id::Id;

    fn falling(v: i32, k: u32) -> Stack {
        Stack {
            icons: vec![Icon {
                id: Id::from_raw(1),
                y: 0,
                v,
                k,
                landed: false,
            }],
        }
    }

    #[test]
    fn the_measured_fall_and_first_bounce() {
        let mut s = falling(1399, 100);
        let mut speeds = Vec::new();
        while !s.icons[0].landed {
            speeds.push(s.icons[0].v);
            s.step();
        }
        assert_eq!(speeds.last(), Some(&13684), "impact speed, after 10 frames");
        assert_eq!(speeds.len(), 10);
        assert_eq!(s.icons[0].v, -3980, "bounced up");
    }

    #[test]
    fn it_comes_to_rest_on_the_screen_bottom() {
        let mut s = falling(1399, 100);
        for _ in 0..200 {
            s.step();
        }
        assert_eq!(s.icons[0].y, SCREEN - ICON_H);
        assert_eq!(s.step(), Vec::new(), "no more bounces");
    }

    #[test]
    fn a_newer_icon_rests_on_the_one_before() {
        let mut s = Stack::default();
        s.sync(&[(Id::from_raw(1), 100), (Id::from_raw(2), 64)]);
        for _ in 0..300 {
            s.step();
        }
        assert_eq!(
            s.icons.iter().map(|i| i.y).collect::<Vec<_>>(),
            [SCREEN - ICON_H, SCREEN - 2 * ICON_H]
        );
    }

    #[test]
    fn removing_the_bottom_one_lets_the_rest_fall() {
        let mut s = Stack::default();
        s.sync(&[(Id::from_raw(1), 100), (Id::from_raw(2), 100)]);
        for _ in 0..300 {
            s.step();
        }
        assert!(s.sync(&[(Id::from_raw(2), 100)]).is_empty());
        for _ in 0..300 {
            s.step();
        }
        assert_eq!(s.icons[0].y, SCREEN - ICON_H);
    }

    #[test]
    fn new_icons_start_at_the_top_within_the_speed_range() {
        let mut s = Stack::default();
        let added = s.sync(&[(Id::from_raw(5), 100)]);
        assert_eq!(added, [Id::from_raw(5)]);
        let i = s.icons[0];
        assert_eq!(i.y, 0);
        assert!((1092..1638).contains(&i.v));
    }

    #[test]
    fn an_alert_bounces_lower_than_a_story_message() {
        let peak = |k| {
            let mut s = falling(1399, k);
            while !s.icons[0].landed {
                s.step();
            }
            let mut top = SCREEN;
            for _ in 0..30 {
                s.step();
                top = top.min(s.icons[0].y);
            }
            SCREEN - ICON_H - top
        };
        assert!(peak(64) < peak(100));
    }
}
