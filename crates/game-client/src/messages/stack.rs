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
    /// It lies still on what is under it.
    pub resting: bool,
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
    /// What the column stands on, over the screen's bottom: the objective's tile (`goal`), else 0.
    pub base: i32,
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
                    resting: false,
                });
                added.push(id);
            }
        }
        self.icons
            .sort_by_key(|i| messages.iter().position(|(id, _)| *id == i.id));
        added
    }

    /// One frame: each icon moves, stops on what is under it (bouncing off it while fast enough), then falls faster.
    /// Landing on one still moving, it gives it its speed and stops instead; going up into the one above, the same
    /// [the speed given as it is: guess].
    pub fn step(&mut self) -> Vec<Event> {
        let mut events = Vec::new();
        for i in 0..self.icons.len() {
            let (below, rest) = self.icons.split_at_mut(i);
            let (icon, above) = rest.split_first_mut().expect("i is in range");
            let below = below.last_mut();
            let floor = below.as_ref().map_or(SCREEN - self.base, |b| b.y) - ICON_H;
            icon.y += icon.v;
            icon.resting = false;
            if icon.y >= floor {
                icon.y = floor;
                if !icon.landed {
                    icon.landed = true;
                    events.push(Event::Landed(icon.id));
                }
                if icon.v > GRAVITY {
                    events.push(Event::Bounced);
                    match below.filter(|b| !b.resting) {
                        Some(b) => (b.v, icon.v) = (icon.v, 0),
                        None => icon.v = -((icon.v as i64 * icon.k as i64) >> 8) as i32,
                    }
                } else {
                    (icon.v, icon.resting) = (0, true);
                }
            } else if let Some(over) = above.first_mut()
                && icon.v < 0
                && icon.y < over.y + ICON_H
            {
                icon.y = floor.min(over.y + ICON_H);
                (over.v, icon.v) = (icon.v, 0);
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
                resting: false,
            }],
            base: 0,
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
    fn an_icon_going_up_gives_its_speed_to_the_one_above() {
        let icon = |id, y, v, resting| Icon {
            id: Id::from_raw(id),
            y,
            v,
            k: 100,
            landed: true,
            resting,
        };
        let bottom = SCREEN - ICON_H;
        let mut s = Stack {
            icons: vec![
                icon(1, bottom, -4000, false),
                icon(2, bottom - ICON_H, GRAVITY, true),
            ],
            base: 0,
        };
        s.step();
        assert_eq!(s.icons[0].v, GRAVITY, "stopped");
        assert_eq!(
            s.icons[1].y,
            bottom - ICON_H - 4000,
            "thrown up in its place"
        );
    }

    #[test]
    fn an_icon_landing_on_a_moving_one_gives_it_its_speed() {
        let icon = |id, y, v| Icon {
            id: Id::from_raw(id),
            y,
            v,
            k: 100,
            landed: false,
            resting: false,
        };
        let mut s = Stack {
            icons: vec![icon(1, 30_000, 2000), icon(2, 30_000 - ICON_H, 9000)],
            base: 0,
        };
        s.step();
        assert_eq!((s.icons[0].v, s.icons[1].v), (9000, GRAVITY));
    }

    #[test]
    fn a_full_stack_comes_to_rest_without_overlaps() {
        let mut s = Stack::default();
        let all: Vec<_> = (1..=12).map(|i| (Id::from_raw(i), 100)).collect();
        for n in 1..=12 {
            s.sync(&all[..n]);
            for _ in 0..7 {
                s.step();
                for w in s.icons.windows(2) {
                    assert!(w[1].y <= w[0].y - ICON_H || !w[1].landed);
                }
            }
        }
        for _ in 0..600 {
            s.step();
        }
        assert!(s.icons.iter().all(|i| i.resting));
        assert_eq!(s.icons[11].y, SCREEN - 12 * ICON_H);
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
    fn the_column_stands_on_its_base_and_follows_it() {
        let mut s = Stack {
            base: ICON_H,
            ..Default::default()
        };
        s.sync(&[(Id::from_raw(1), 100)]);
        let rest = |s: &mut Stack| {
            for _ in 0..300 {
                s.step();
            }
            s.icons[0].y
        };
        assert_eq!(rest(&mut s), SCREEN - 2 * ICON_H);
        s.base = 0;
        assert_eq!(rest(&mut s), SCREEN - ICON_H);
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
