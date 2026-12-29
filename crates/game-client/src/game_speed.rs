//! Game speed: the simulation paused or run several ticks per tick time (`SimClock::steps_due`): x1 to x5 one at a
//! time as the original, x1, x2, x4, x8 in dev mode. The camera, the HUD and purely visual motion keep their pace.
//! P pauses, Shift + `+` / `-` (and the numpad's) change the speed; the pause menu cycles it; `GAME_SPEED=0..8`
//! sets the start. A label at the top of the view shows it when not normal.

use crate::hud::RightOfPanel;
use crate::keymap::{Shortcut, Shortcuts};
use crate::texts::{t, t_with};
use bevy::prelude::*;

/// The original's speeds (rev/ui.md "Pause, game speed and cheat-mode keys" [exe]), and ours in dev mode.
pub const SPEEDS: [u8; 5] = [1, 2, 3, 4, 5];
pub const DEV_SPEEDS: [u8; 4] = [1, 2, 4, 8];

/// The speeds to step through.
pub fn speeds(dev: bool) -> &'static [u8] {
    if dev { &DEV_SPEEDS } else { &SPEEDS }
}

#[derive(Resource, Clone, Copy, Debug, PartialEq, Eq)]
pub struct GameSpeed {
    pub paused: bool,
    /// Ticks per tick time, one of `speeds`.
    pub times: u8,
}

impl Default for GameSpeed {
    fn default() -> Self {
        GameSpeed {
            paused: false,
            times: 1,
        }
    }
}

impl GameSpeed {
    pub fn from_env(value: Option<&str>) -> Self {
        match value.and_then(|v| v.parse::<u8>().ok()) {
            Some(0) => GameSpeed {
                paused: true,
                times: 1,
            },
            Some(n) if (1..=8).contains(&n) => GameSpeed {
                paused: false,
                times: n,
            },
            _ => GameSpeed::default(),
        }
    }

    /// Ticks run per tick time: 0 while paused.
    pub fn ticks_per_step(self) -> u32 {
        if self.paused { 0 } else { self.times as u32 }
    }

    pub fn toggle_pause(&mut self) {
        self.paused = !self.paused;
    }

    /// One step faster through `speeds(dev)` (it also resumes), up to the fastest.
    pub fn faster(&mut self, dev: bool) {
        self.paused = false;
        let top = *speeds(dev).last().unwrap();
        self.times = speeds(dev)
            .iter()
            .copied()
            .find(|&s| s > self.times)
            .unwrap_or(top.min(self.times.max(1)));
    }

    /// One step slower through `speeds(dev)` (it also resumes), down to normal.
    pub fn slower(&mut self, dev: bool) {
        self.paused = false;
        self.times = speeds(dev)
            .iter()
            .rev()
            .copied()
            .find(|&s| s < self.times)
            .unwrap_or(1);
    }

    /// Next speed round `speeds(dev)`, for the menus; `back`: the previous one.
    pub fn cycle(&mut self, back: bool, dev: bool) {
        let list = speeds(dev);
        let n = list.len();
        let i = list.iter().position(|&s| s >= self.times).unwrap_or(n - 1);
        self.times = list[if back { (i + n - 1) % n } else { (i + 1) % n }];
    }

    /// What the top of the view shows; None at normal speed.
    pub fn label(self) -> Option<String> {
        match (self.paused, self.times) {
            (true, _) => Some(t("paused").into()),
            (false, 1) => None,
            (false, n) => Some(t_with("speed", [("n", n.into())])),
        }
    }
}

#[derive(Component)]
struct SpeedLabel;

pub struct GameSpeedPlugin;

impl Plugin for GameSpeedPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(GameSpeed::from_env(
            std::env::var("GAME_SPEED").ok().as_deref(),
        ))
        .add_systems(Startup, spawn_label)
        .add_systems(
            Update,
            (speed_keys.in_set(crate::menu::Gameplay), update_label).chain(),
        );
    }
}

/// The tutorial keeps the game at its speed: pause only (ui-and-editor.md "Tutorial").
fn speed_keys(
    keys: Shortcuts,
    mut speed: ResMut<GameSpeed>,
    map: Option<Res<crate::world::CurrentMap>>,
    dev: Res<crate::keymap::DevMode>,
) {
    if keys.just_pressed(Shortcut::Pause) {
        speed.toggle_pause();
    }
    if map.is_some_and(|m| m.0.tutorial) {
        return;
    }
    if keys.just_pressed(Shortcut::Faster) {
        speed.faster(dev.0);
    }
    if keys.just_pressed(Shortcut::Slower) {
        speed.slower(dev.0);
    }
}

fn spawn_label(mut commands: Commands) {
    commands
        .spawn((
            RightOfPanel(0.0),
            Node {
                position_type: PositionType::Absolute,
                top: px(40),
                left: px(0),
                right: px(0),
                justify_content: JustifyContent::Center,
                ..default()
            },
        ))
        .with_child((
            SpeedLabel,
            Text::new(""),
            TextFont {
                font_size: FontSize::Px(22.0),
                ..default()
            },
            TextShadow::default(),
            Visibility::Hidden,
        ));
}

fn update_label(
    speed: Res<GameSpeed>,
    mut q: Query<(&mut Text, &mut Visibility), With<SpeedLabel>>,
) {
    if !speed.is_changed() {
        return;
    }
    let label = speed.label();
    for (mut text, mut vis) in &mut q {
        *vis = if label.is_some() {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        text.0 = label.clone().unwrap_or_default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn faster_and_slower_step_through_the_speeds_and_resume() {
        let mut s = GameSpeed::default();
        s.faster(true);
        s.faster(true);
        assert_eq!(s.ticks_per_step(), 4);
        s.faster(true);
        s.faster(true);
        assert_eq!(s.times, 8, "capped");
        s.toggle_pause();
        assert_eq!(s.ticks_per_step(), 0);
        s.slower(true);
        assert_eq!((s.paused, s.times), (false, 4), "slower resumes");
        for _ in 0..5 {
            s.slower(true);
        }
        assert_eq!(s.times, 1);
    }

    #[test]
    fn without_dev_mode_it_steps_one_at_a_time_up_to_five() {
        let mut s = GameSpeed::default();
        let seen: Vec<u8> = (0..6)
            .map(|_| {
                s.faster(false);
                s.times
            })
            .collect();
        assert_eq!(seen, [2, 3, 4, 5, 5, 5]);
        s.slower(false);
        assert_eq!(s.times, 4);
        let mut fast = GameSpeed {
            paused: false,
            times: 8,
        };
        fast.slower(false);
        assert_eq!(fast.times, 5, "from a dev speed, down into the list");
    }

    #[test]
    fn cycles_for_the_menu_and_reads_the_env() {
        let mut s = GameSpeed {
            paused: false,
            times: 8,
        };
        s.cycle(false, true);
        assert_eq!(s.times, 1);
        s.cycle(true, true);
        assert_eq!(s.times, 8, "backwards wraps too");
        s.cycle(false, false);
        assert_eq!(s.times, 1, "past x5 wraps without dev mode");
        assert_eq!(
            GameSpeed::from_env(Some("4")),
            GameSpeed {
                paused: false,
                times: 4
            }
        );
        assert_eq!(GameSpeed::from_env(Some("0")).ticks_per_step(), 0);
        assert_eq!(GameSpeed::from_env(Some("3")).times, 3);
        assert_eq!(
            GameSpeed::from_env(Some("9")),
            GameSpeed::default(),
            "not a speed"
        );
        assert_eq!(GameSpeed::from_env(None), GameSpeed::default());
    }

    #[test]
    fn labels_only_when_not_normal() {
        assert_eq!(GameSpeed::default().label(), None);
        assert_eq!(
            GameSpeed {
                paused: false,
                times: 2
            }
            .label()
            .as_deref(),
            Some("Speed x2")
        );
        assert_eq!(
            GameSpeed {
                paused: true,
                times: 2
            }
            .label()
            .as_deref(),
            Some("Paused")
        );
    }
}
