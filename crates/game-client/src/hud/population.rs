//! Our population bar, on every tab (docs/specs/ui-and-editor.md "Population"): "population / room" over a bar
//! from `GameMap::housing`, red and blinking once there is no room left.

use super::panel::PopulationStrip;
use super::style;
use crate::texts::t;
use crate::units::PLAYER;
use crate::world::CurrentMap;
use bevy::prelude::*;
use game_core::headcount::Housing;

/// The fill's colour, red when full.
const ROOM_LEFT: Color = Color::srgb(0.27, 0.59, 0.24);
const NO_ROOM: Color = Color::srgb(0.78, 0.24, 0.12);
/// The full bar blinks this many times a second.
const BLINK_HZ: f32 = 1.0;

#[derive(Component)]
struct CountText;

#[derive(Component)]
struct Fill;

/// What the strip shows: "population / room", the bar's share in percent, full.
#[derive(Clone, Debug, PartialEq)]
pub struct StripView {
    pub text: String,
    pub share: f32,
    pub full: bool,
}

pub fn strip_view(h: &Housing) -> StripView {
    let room = h.room();
    let share = if room == 0 {
        100.0
    } else {
        (h.population as f32 * 100.0 / room as f32).min(100.0)
    };
    StripView {
        text: format!("{} {} / {}", t("people"), h.population, room),
        share,
        full: h.full(),
    }
}

pub struct PopulationPlugin;

impl Plugin for PopulationPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(PostStartup, spawn_strip)
            .add_systems(Update, update_strip);
    }
}

fn spawn_strip(mut commands: Commands, strip: Query<Entity, With<PopulationStrip>>) {
    let Ok(strip) = strip.single() else { return };
    commands.entity(strip).with_children(|s| {
        s.spawn((Fill, style::bar_fill(ROOM_LEFT)));
        s.spawn((CountText, style::bar_text()));
    });
}

fn update_strip(
    time: Res<Time>,
    map: Res<CurrentMap>,
    mut text: Query<&mut Text, With<CountText>>,
    mut fill: Query<(&mut Node, &mut BackgroundColor), With<Fill>>,
) {
    let view = strip_view(&map.0.housing(PLAYER));
    for mut t in &mut text {
        if t.0 != view.text {
            t.0.clone_from(&view.text);
        }
    }
    let lit = !view.full || (time.elapsed_secs() * BLINK_HZ).fract() < 0.5;
    let shown = match (view.full, lit) {
        (false, _) => ROOM_LEFT,
        (true, true) => NO_ROOM,
        (true, false) => NO_ROOM.with_alpha(0.45),
    };
    for (mut node, mut bg) in &mut fill {
        node.width = percent(view.share);
        bg.set_if_neq(BackgroundColor(shown));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_strip_counts_against_the_room_and_turns_full() {
        let view = strip_view(&Housing {
            huts: [3, 2, 1],
            population: 23,
        });
        assert_eq!(
            view.text, "People 23 / 32",
            "the huts' 26 plus the flat base of 6"
        );
        assert!((view.share - 71.875).abs() < 0.1);
        assert!(!view.full);
        let at = strip_view(&Housing {
            huts: [1, 0, 0],
            population: 9,
        });
        assert!(at.full, "the hut's 3 plus the flat base of 6");
        let over = strip_view(&Housing {
            huts: [0; 3],
            population: 7,
        });
        assert_eq!(
            (over.text.as_str(), over.share, over.full),
            ("People 7 / 6", 100.0, true),
            "the flat base alone, exceeded"
        );
    }
}
