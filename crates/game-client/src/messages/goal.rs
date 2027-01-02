//! The level's objective, kept at hand (ui-and-editor.md "Notifications"): a star at the foot of the messages' column,
//! its text beside it while pointed at, or until clicked again. Our look and our levels only: it is the client's, not
//! a message of the simulation, so it neither holds the turn nor can be deleted.

use super::view::{CARD, CARD_TEXT, ICON, IconColumn, icon_node};
use super::{MessageBook, stack};
use crate::audio::{PlaySound, SoundCue};
use crate::hud::PanelLook;
use crate::hud::original_panel::ux;
use crate::hud::style::{GOLD, SLATE_DARK, text};
use crate::texts::t;
use crate::ui_button::Interaction;
use bevy::image::ImageSampler;
use bevy::prelude::*;

/// The star picture's side, pixels.
const STAR: usize = 48;
/// The star's inner corners, as a share of its points' distance.
const INNER: f32 = 0.45;

#[derive(Resource, Default)]
pub(super) struct Goal {
    text: Option<String>,
    /// Clicked: its text stays.
    pinned: bool,
}

impl Goal {
    pub fn shown(&self) -> bool {
        self.text.is_some()
    }
}

#[derive(Component)]
pub(super) struct GoalIcon;

#[derive(Component)]
pub(super) struct GoalCard;

/// The objective to show: the level's, without the original's panel.
fn wanted(look: PanelLook, objective: Option<&str>) -> Option<&str> {
    objective.filter(|_| look != PanelLook::Original)
}

pub(super) fn follow(
    mut commands: Commands,
    look: Res<PanelLook>,
    book: Res<MessageBook>,
    mut goal: ResMut<Goal>,
    mut images: ResMut<Assets<Image>>,
    column: Single<Entity, With<IconColumn>>,
    icons: Query<(Entity, &Interaction), With<GoalIcon>>,
    mut cards: Query<(Entity, &mut Visibility), With<GoalCard>>,
) {
    let want = wanted(*look, book.objective());
    if want != goal.text.as_deref() {
        for e in icons.iter().map(|i| i.0).chain(cards.iter().map(|c| c.0)) {
            commands.entity(e).despawn();
        }
        *goal = Goal {
            text: want.map(str::to_string),
            pinned: false,
        };
        if let Some(objective) = want {
            spawn(&mut commands, *column, objective, images.add(star_image()));
        }
        return;
    }
    let open = goal.pinned || icons.iter().any(|(_, i)| *i != Interaction::None);
    for (_, mut v) in &mut cards {
        v.set_if_neq(if open {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
}

pub(super) fn click(
    mouse: Res<ButtonInput<MouseButton>>,
    icons: Query<&bevy::picking::hover::Hovered, With<GoalIcon>>,
    mut goal: ResMut<Goal>,
    mut sounds: MessageWriter<PlaySound>,
) {
    if mouse.just_pressed(MouseButton::Left) && icons.iter().any(|h| h.get()) {
        goal.pinned = !goal.pinned;
        sounds.write(PlaySound::flat(SoundCue::Click));
    }
}

fn spawn(commands: &mut Commands, column: Entity, objective: &str, star: Handle<Image>) {
    commands
        .spawn((
            GoalIcon,
            crate::ui_button::button(),
            Node {
                border: UiRect::all(px(1)),
                border_radius: BorderRadius::all(px(6)),
                margin: UiRect::left(px(2)),
                ..icon_node(stack::SCREEN - stack::ICON_H)
            },
            BackgroundColor(SLATE_DARK.with_alpha(0.92)),
            BorderColor::all(GOLD),
            ChildOf(column),
        ))
        .with_child((
            ImageNode::new(star).with_color(GOLD),
            Node {
                height: percent(80),
                aspect_ratio: Some(1.0),
                ..default()
            },
            Pickable::IGNORE,
        ));
    commands
        .spawn((
            GoalCard,
            Node {
                position_type: PositionType::Absolute,
                left: ux(ICON.0 + 4.0),
                bottom: px(0),
                width: px(280),
                flex_direction: FlexDirection::Column,
                padding: UiRect::axes(px(14), px(10)),
                row_gap: px(4),
                border: UiRect::left(px(3)),
                border_radius: BorderRadius::all(px(6)),
                ..default()
            },
            BackgroundColor(CARD),
            BorderColor::all(GOLD),
            Visibility::Hidden,
            Pickable::IGNORE,
            ChildOf(column),
        ))
        .with_children(|card| {
            card.spawn(text(t("message-objective"), 13.0, GOLD));
            card.spawn(text(objective, 16.0, CARD_TEXT));
        });
}

fn star_image() -> Image {
    let mut image = crate::tooltip::pixel_image(STAR, STAR, star_pixels(STAR));
    image.sampler = ImageSampler::linear();
    image
}

/// Whether a point, from the star's centre with y down, lies in a five-pointed star whose points are 1 away.
fn in_star(x: f32, y: f32) -> bool {
    use std::f32::consts::PI;
    let sector = 2.0 * PI / 5.0;
    let from_notch = (x.atan2(-y).rem_euclid(sector) - sector / 2.0).abs();
    let angle = sector / 2.0 - from_notch;
    let (px, py) = (x.hypot(y) * angle.cos(), x.hypot(y) * angle.sin());
    let (ix, iy) = (INNER * (PI / 5.0).cos(), INNER * (PI / 5.0).sin());
    (ix - 1.0) * py - iy * (px - 1.0) >= 0.0
}

/// A white star, its edge smoothed (RGBA, `size` x `size`).
fn star_pixels(size: usize) -> Vec<u8> {
    const SUB: usize = 4;
    let at = |i: usize| (i as f32 + 0.5) / (size * SUB) as f32 * 2.0 - 1.0;
    (0..size * size)
        .flat_map(|i| {
            let (x, y) = (i % size * SUB, i / size * SUB);
            let inside = (0..SUB * SUB)
                .filter(|s| in_star(at(x + s % SUB), at(y + s / SUB)))
                .count();
            [255, 255, 255, (inside * 255 / (SUB * SUB)) as u8]
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_our_look_shows_a_level_s_objective() {
        assert_eq!(wanted(PanelLook::Original, Some("Win")), None);
        let ours = PanelLook::default();
        assert_ne!(ours, PanelLook::Original);
        assert_eq!(wanted(ours, Some("Win")), Some("Win"));
        assert_eq!(wanted(ours, None), None);
    }

    #[test]
    fn the_star_points_up_with_notches_between_its_points() {
        assert!(in_star(0.0, 0.0));
        assert!(in_star(0.0, -0.95), "a point at the top");
        assert!(!in_star(0.0, 0.6), "a notch at the bottom");
        assert!(in_star(0.0, 0.4));
        assert!(!in_star(0.0, -1.05));
    }

    #[test]
    fn the_picture_is_the_same_on_both_sides() {
        let px = star_pixels(STAR);
        assert_eq!(px.len(), STAR * STAR * 4);
        let alpha = |x: usize, y: usize| px[(y * STAR + x) * 4 + 3];
        for y in 0..STAR {
            for x in 0..STAR {
                assert!(alpha(x, y).abs_diff(alpha(STAR - 1 - x, y)) <= 32);
            }
        }
        assert_eq!((alpha(0, 0), alpha(STAR / 2, STAR / 2)), (0, 255));
    }
}
