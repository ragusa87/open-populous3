//! A level script's countdown (`SET_TIMER_GOING`, `GameMap::script_timer_left`) at the top right of the view, from
//! one second short of its length down to 0:00 (ai-scripts.md "Level events"), as long as it is going.

use crate::world::CurrentMap;
use bevy::prelude::*;
use game_core::time::TICKS_PER_SECOND;

#[derive(Component)]
struct TimerLabel;

pub struct ScriptTimerPlugin;

impl Plugin for ScriptTimerPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, spawn_label)
            .add_systems(Update, update_label);
    }
}

/// The countdown with `left` turns to go, as minutes and seconds, a second short: 900 s shows 14:59.
pub fn timer_text(left: u32) -> String {
    let secs = left.saturating_sub(1) / TICKS_PER_SECOND;
    format!("{}:{:02}", secs / 60, secs % 60)
}

fn spawn_label(mut commands: Commands) {
    commands.spawn((
        TimerLabel,
        Text::new(""),
        TextFont {
            font_size: FontSize::Px(26.0),
            ..default()
        },
        TextShadow::default(),
        Node {
            position_type: PositionType::Absolute,
            top: px(12),
            right: px(16),
            ..default()
        },
        Visibility::Hidden,
    ));
}

fn update_label(
    map: Res<CurrentMap>,
    mut q: Query<(&mut Text, &mut Visibility), With<TimerLabel>>,
) {
    let left = map.0.script_timer_left();
    for (mut text, mut vis) in &mut q {
        vis.set_if_neq(if left.is_some() {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
        if let Some(left) = left {
            let shown = timer_text(left);
            if text.0 != shown {
                text.0 = shown;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shows_a_second_short_down_to_zero() {
        assert_eq!(timer_text(900 * TICKS_PER_SECOND), "14:59");
        assert_eq!(timer_text(61 * TICKS_PER_SECOND + 1), "1:01");
        assert_eq!(timer_text(1), "0:00");
        assert_eq!(timer_text(0), "0:00");
    }
}
