//! Shaman preview on the panel: her current sprite (same pose and view as on the map, larger), and beside our own box
//! what she is doing and her health. Clicking it selects her alone and looks at her.

use super::panel::{ShamanPreview, ShamanStatus};
use super::style;
use crate::camera::CameraRig;
use crate::texts::{t, t_name, t_with};
use crate::ui_button::Interaction;
use crate::units::selection::{Selection, selectable};
use crate::units::{PLAYER, SimClock, UnitSprites, health_color, player_shaman_cell};
use crate::world::CurrentMap;
use bevy::prelude::*;
use game_core::unit::{Action, Unit};

/// The height our box shows, in her picture's pixels, and what is left under her feet.
const HEIGHT: f32 = 50.0;
const UNDER_FEET: f32 = 3.0;

/// What the preview says about the shaman. Pure, so it is unit-tested.
#[derive(Clone, Debug, PartialEq)]
pub struct Status {
    pub title: String,
    pub health: f32,
    pub health_text: String,
}

pub fn status(unit: Option<&Unit>) -> Status {
    let Some(u) = unit else {
        return Status {
            title: t("no-shaman").into(),
            health: 0.0,
            health_text: String::new(),
        };
    };
    let title = match u.action {
        Action::Dead { left } => t_with(
            "reincarnating",
            [("secs", crate::sim_time::secs_left(left).to_string().into())],
        ),
        a => format!("{} ({})", t_name("Shaman"), t_name(a.name())),
    };
    Status {
        title,
        health: u.health.current() as f32 / u.health.max() as f32,
        health_text: format!("{} {} / {}", t("hp"), u.health.current(), u.health.max()),
    }
}

/// The original panel's small shaman box: her figure at the layout's own scale, no title nor health line (the
/// life bar is its own widget there).
#[derive(Component)]
pub struct CompactPreview;

/// The box's height in the original's layout units.
const COMPACT_HEIGHT: f32 = 35.0;

#[derive(Component)]
struct PreviewSprite;
#[derive(Component)]
struct PreviewTitle;
#[derive(Component)]
struct PreviewHealth;
#[derive(Component)]
struct PreviewHealthFill;

pub struct ShamanPreviewPlugin;

impl Plugin for ShamanPreviewPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, spawn_preview).add_systems(
            Update,
            (update_preview, preview_click.in_set(crate::menu::Gameplay)),
        );
    }
}

fn spawn_preview(
    mut commands: Commands,
    boxes: Query<Entity, With<ShamanPreview>>,
    status: Query<Entity, With<ShamanStatus>>,
) {
    for b in &boxes {
        commands.entity(b).with_child((
            PreviewSprite,
            ImageNode::default(),
            Node {
                position_type: PositionType::Absolute,
                ..default()
            },
        ));
    }
    for s in &status {
        commands.entity(s).with_children(|s| {
            s.spawn((
                PreviewTitle,
                style::text("", 14.0, style::CREAM),
                TextLayout::default().with_no_wrap(),
            ));
            s.spawn(style::bar_track()).with_children(|bar| {
                bar.spawn((PreviewHealthFill, style::bar_fill(health_color(1.0))));
                bar.spawn((PreviewHealth, style::bar_text()));
            });
        });
    }
}

#[allow(clippy::type_complexity)]
fn update_preview(
    map: Res<CurrentMap>,
    rig: Res<CameraRig>,
    clock: Res<SimClock>,
    now: Res<crate::sim_time::SimNow>,
    sprites: Res<UnitSprites>,
    boxes: Query<(&ComputedNode, Has<CompactPreview>), With<ShamanPreview>>,
    mut sprite: Query<(&mut ImageNode, &mut Node, &mut Visibility), With<PreviewSprite>>,
    mut title: Query<&mut Text, (With<PreviewTitle>, Without<PreviewHealth>)>,
    mut health: Query<&mut Text, (With<PreviewHealth>, Without<PreviewTitle>)>,
    mut fill: Query<
        (&mut Node, &mut BackgroundColor),
        (With<PreviewHealthFill>, Without<PreviewSprite>),
    >,
) {
    let unit = map.0.shaman_of(PLAYER);
    let s = status(unit);
    let size = boxes
        .iter()
        .next()
        .map(|(c, compact)| (c.size() * c.inverse_scale_factor(), compact));
    let width = size.map_or(190.0, |s| s.0.x);
    let (scale, baseline) = match size {
        Some((s, true)) => (s.y / COMPACT_HEIGHT, s.y - 2.0 * s.y / COMPACT_HEIGHT),
        Some((s, false)) => (s.y / HEIGHT, s.y - UNDER_FEET * s.y / HEIGHT),
        None => (1.0, 0.0),
    };
    for (mut image, mut node, mut vis) in &mut sprite {
        match unit
            .and_then(|u| {
                sprites.frame_for(
                    u,
                    None,
                    !u.aboard
                        .and_then(|v| map.0.vehicle(v))
                        .is_some_and(crate::vehicles::under_way),
                    rig.yaw,
                    &clock,
                    *now,
                    map.0.outcome.is_some(),
                    None,
                    |_| true,
                )
            })
            .and_then(|f| f.portrait.as_ref())
        {
            Some(f) => {
                image.image = f.image.clone();
                image.rect = Some(f.rect);
                node.width = px(f.size.x * scale);
                node.height = px(f.size.y * scale);
                node.left = px(width / 2.0 - f.origin.x * scale);
                node.top = px(baseline - f.origin.y * scale);
                *vis = Visibility::Inherited;
            }
            None => *vis = Visibility::Hidden,
        }
    }
    for mut t in &mut title {
        t.0.clone_from(&s.title);
    }
    for mut t in &mut health {
        t.0.clone_from(&s.health_text);
    }
    for (mut node, mut bg) in &mut fill {
        node.width = percent(s.health * 100.0);
        bg.0 = health_color(s.health);
    }
}

/// What a click on the preview does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PreviewClick {
    /// Left: selects her alone, the camera stays.
    Select,
    /// Right: the camera flies to her, the selection stays.
    Look,
}

/// The click on the preview, from the buttons pressed this frame (left wins).
pub fn preview_click_of(left: bool, right: bool) -> Option<PreviewClick> {
    if left {
        Some(PreviewClick::Select)
    } else if right {
        Some(PreviewClick::Look)
    } else {
        None
    }
}

fn preview_click(
    q: Query<&Interaction, With<ShamanPreview>>,
    mouse: Res<ButtonInput<MouseButton>>,
    map: Res<CurrentMap>,
    clock: Res<SimClock>,
    mut rig: ResMut<CameraRig>,
    mut selection: ResMut<Selection>,
) {
    if q.iter().all(|i| *i == Interaction::None) {
        return;
    }
    match preview_click_of(
        mouse.just_pressed(MouseButton::Left),
        mouse.just_pressed(MouseButton::Right),
    ) {
        Some(PreviewClick::Select) => {
            if let Some(u) = map.0.shaman_of(PLAYER).filter(|u| selectable(u).is_some()) {
                selection.select_only(u.id);
            }
        }
        Some(PreviewClick::Look) => {
            if let Some(cell) = player_shaman_cell(&map.0, &clock) {
                rig.fly_to(cell);
            }
        }
        None => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use game_core::site::ReincarnationSite;

    #[test]
    fn left_selects_right_looks() {
        assert_eq!(preview_click_of(true, false), Some(PreviewClick::Select));
        assert_eq!(preview_click_of(false, true), Some(PreviewClick::Look));
        assert_eq!(preview_click_of(true, true), Some(PreviewClick::Select));
        assert_eq!(preview_click_of(false, false), None);
    }

    #[test]
    fn status_shows_action_and_health() {
        let mut u = Unit::shaman(
            game_core::id::Id::from_raw(1),
            &ReincarnationSite::at_cell(game_core::tribes::TribeId::Blue, (1, 1), 0),
        );
        u.health = game_core::health::Health::new(800, u.health.max());
        let s = status(Some(&u));
        assert_eq!(
            (s.title.as_str(), s.health, s.health_text.as_str()),
            ("Shaman (Idle)", 0.4, "HP 800 / 2000")
        );
        u.action = Action::Dead {
            left: game_core::time::Countdown::with_left(
                game_core::unit::REINCARNATION,
                game_core::time::Ticks::new(13),
            ),
        };
        assert_eq!(status(Some(&u)).title, "Reincarnating in 2s");
        assert_eq!(status(None).title, "No shaman");
    }
}
