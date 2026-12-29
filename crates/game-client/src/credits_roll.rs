//! The credits roll at the end of a campaign (docs/specs/ui-and-editor.md "Credits roll"): the lines of the credits page
//! rising over the whole window, over the main menu, until they are through or any key or click. `CREDITS_AT=<secs>`
//! (dev, with `POP3_START=menu`) opens it that far in, for shots.

use crate::camera::OverlayCamera;
use crate::levels::CustomWon;
use crate::menu::pages::CREDITS;
use crate::menu::{AppState, TEXT};
use crate::world::LevelList;
use bevy::prelude::*;

/// How much of the window's height the lines rise a second [ours].
const RISE: f32 = 0.09;
const BACKDROP: Color = Color::srgb(0.035, 0.03, 0.045);
/// The last of the original's campaign: it leads to the credits (rev/levels.md "Campaign progress and the tutorial flag").
const LAST_LEVEL: u8 = 25;

/// Whether the level just won ends its campaign: the original's last one, or the last of ours with all of ours won.
pub fn ends_campaign(
    won: Option<u8>,
    won_ours: Option<&str>,
    levels: &LevelList,
    all_won: &CustomWon,
) -> bool {
    won == Some(LAST_LEVEL)
        || won_ours.is_some_and(|folder| {
            levels.order.last().is_some_and(|last| last == folder)
                && levels
                    .order
                    .iter()
                    .all(|f| f == folder || all_won.0.contains(f))
        })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Size {
    Title,
    Line,
    /// Over a line: what it is about.
    Role,
}

impl Size {
    /// The text's height and the room over it, in hundredths of the window's height.
    fn heights(self) -> (f32, f32) {
        match self {
            Size::Title => (7.0, 12.0),
            Size::Line => (3.6, 1.0),
            Size::Role => (2.4, 5.0),
        }
    }
}

/// The roll's lines: the credits page's ("what: who" on two lines) between a title and a farewell.
fn lines() -> Vec<(Size, &'static str)> {
    let credits = CREDITS
        .iter()
        .skip(1)
        .flat_map(|l| match l.split_once(": ") {
            Some((role, who)) => vec![(Size::Role, role), (Size::Line, who)],
            None => vec![(Size::Role, ""), (Size::Line, l)],
        });
    [
        (Size::Title, "Open Populous"),
        (Size::Role, "by its contributors"),
    ]
    .into_iter()
    .chain(credits)
    .chain([(Size::Title, "Thank you for playing")])
    .collect()
}

/// How far the top of the lines is from the window's, `secs` in: they start under it.
fn top(secs: f32, window: f32) -> f32 {
    window * (1.0 - RISE * secs)
}

/// All `height` of them has left by the top.
fn through(secs: f32, window: f32, height: f32) -> bool {
    height > 0.0 && top(secs, window) + height < 0.0
}

/// To roll the credits.
#[derive(Message, Default)]
pub struct RollCredits {
    /// This far in, seconds.
    from: f32,
}

/// The roll on screen: when it started, seconds of `Time`.
#[derive(Resource, Default)]
pub struct Rolling(Option<f32>);

/// True while no credits roll (the menu's input and drawing wait).
pub fn no_roll(rolling: Res<Rolling>) -> bool {
    rolling.0.is_none()
}

#[derive(Component)]
struct RollRoot;
#[derive(Component)]
struct RollLines;

pub struct CreditsRollPlugin;

impl Plugin for CreditsRollPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Rolling>()
            .add_message::<RollCredits>()
            .add_systems(
                Update,
                (roll_from_env, roll)
                    .chain()
                    .after(crate::menu::MenuSystems)
                    .run_if(in_state(AppState::Menu)),
            );
    }
}

fn roll_from_env(mut done: Local<bool>, mut out: MessageWriter<RollCredits>) {
    if std::mem::replace(&mut *done, true) {
        return;
    }
    let at = std::env::var("CREDITS_AT").ok();
    if let Some(from) = at.and_then(|v| v.parse().ok()) {
        out.write(RollCredits { from });
    }
}

#[allow(clippy::too_many_arguments)]
fn roll(
    mut commands: Commands,
    mut requests: MessageReader<RollCredits>,
    mut rolling: ResMut<Rolling>,
    time: Res<Time>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut buttons: ResMut<ButtonInput<MouseButton>>,
    camera: Single<(Entity, &Camera), With<OverlayCamera>>,
    root: Query<Entity, With<RollRoot>>,
    mut column: Query<(&mut Node, &ComputedNode), With<RollLines>>,
) {
    let now = time.elapsed_secs();
    let Some(window) = camera.1.logical_viewport_size() else {
        return;
    };
    if let Some(started) = rolling.0 {
        let secs = now - started;
        let skipped =
            keys.get_just_pressed().next().is_some() || buttons.get_just_pressed().next().is_some();
        let height = column
            .iter()
            .next()
            .map_or(0.0, |(_, c)| c.size().y * c.inverse_scale_factor());
        if skipped || through(secs, window.y, height) {
            rolling.0 = None;
            for e in &root {
                commands.entity(e).despawn();
            }
            // Not a pick in the menu under it.
            keys.reset_all();
            buttons.reset_all();
        }
        for (mut node, _) in &mut column {
            node.top = px(top(secs, window.y));
        }
        return;
    }
    let Some(request) = requests.read().last() else {
        return;
    };
    rolling.0 = Some(now - request.from);
    commands
        .spawn((
            RollRoot,
            Node {
                position_type: PositionType::Absolute,
                width: percent(100),
                height: percent(100),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Start,
                overflow: Overflow::clip(),
                ..default()
            },
            BackgroundColor(BACKDROP),
            GlobalZIndex(i32::MAX - 3),
            UiTargetCamera(camera.0),
        ))
        .with_children(|root| {
            root.spawn((
                RollLines,
                Node {
                    top: px(top(request.from, window.y)),
                    max_width: percent(90),
                    flex_shrink: 0.0,
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    ..default()
                },
            ))
            .with_children(|column| {
                for (size, text) in lines() {
                    let (height, over) = size.heights();
                    let alpha = if size == Size::Role { 0.65 } else { 1.0 };
                    column.spawn((
                        Text::new(text),
                        TextFont {
                            font_size: FontSize::Vh(height),
                            ..default()
                        },
                        TextLayout::justify(Justify::Center),
                        TextColor(TEXT.with_alpha(alpha)),
                        Node {
                            margin: UiRect::top(vh(over)),
                            ..default()
                        },
                    ));
                }
            });
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_campaign_ends_with_its_last_level() {
        let ours = LevelList {
            order: vec!["a".into(), "b".into()],
            ..default()
        };
        let won = |l: &[&str]| CustomWon(l.iter().map(|f| f.to_string()).collect());
        let none = won(&[]);
        assert!(ends_campaign(Some(25), None, &ours, &none));
        assert!(!ends_campaign(Some(24), None, &ours, &none));
        assert!(!ends_campaign(None, None, &ours, &none), "lost");
        assert!(ends_campaign(None, Some("b"), &ours, &won(&["a"])));
        assert!(!ends_campaign(None, Some("a"), &ours, &won(&["b"])));
        assert!(!ends_campaign(None, Some("b"), &ours, &none), "one left");
        let no_order = LevelList::default();
        assert!(
            !ends_campaign(None, Some("b"), &no_order, &none),
            "a level on its own"
        );
    }

    #[test]
    fn the_lines_rise_from_under_the_window_to_over_it() {
        assert_eq!(top(0.0, 720.0), 720.0);
        assert!(!through(0.0, 720.0, 1000.0));
        assert!(!through(1000.0, 720.0, 0.0), "not laid out yet");
        let end = (720.0 + 1000.0) / 720.0 / RISE;
        assert!(!through(end - 0.1, 720.0, 1000.0));
        assert!(through(end + 0.1, 720.0, 1000.0));
    }

    #[test]
    fn every_credit_is_in_the_roll() {
        let roll: String = lines().iter().map(|(_, l)| *l).collect();
        for word in CREDITS.iter().flat_map(|l| l.split(": ")) {
            let whole = word.split(", by").next().unwrap();
            assert!(roll.contains(whole), "{word}");
        }
    }
}
