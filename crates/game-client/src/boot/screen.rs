//! The loading screen, shown while `AppState::Loading`: a title, a bar and the current step (`screen_text`). It stays
//! up after loading until the render world has had no pipeline compiling for a while (`Cover`), the game not ticking
//! meanwhile, so it starts with the world fully drawn rather than half drawn while its shaders compile.

use super::{BootStatus, LoadTarget, Stage, TrackedAssets, stage};
use crate::camera::OverlayCamera;
use crate::menu::AppState;
use crate::texts::{t, translated};
use bevy::prelude::*;
use bevy::render::render_resource::{CachedPipelineState, PipelineCache};
use bevy::render::{Render, RenderApp, RenderSystems};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

const TEXT: Color = Color::srgb(0.95, 0.85, 0.6);
const BAR_BACK: Color = Color::srgba(0.30, 0.18, 0.06, 0.9);
const BAR_FILL: Color = Color::srgb(0.80, 0.56, 0.20);
const BAR_WIDTH: f32 = 420.0;

#[derive(Component)]
struct LoadingRoot;
#[derive(Component)]
struct LoadingFill;
#[derive(Component)]
struct LoadingLabel;

/// The bar's fill (0 to 1) and the step's line for a loading pass at `stage`.
pub fn screen_text(stage: Stage, status: &BootStatus) -> (f32, String) {
    match stage {
        Stage::Boot => {
            let line = status.current().map_or_else(String::new, |j| {
                format!(
                    "{} {}/{}",
                    t(j.label),
                    j.progress.done().min(j.total),
                    j.total
                )
            });
            (status.fraction(), line)
        }
        Stage::Assets { loaded, total } => {
            (1.0, format!("{} {loaded}/{total}", t("loading-models")))
        }
        Stage::Map => (1.0, t("loading-map").to_string()),
    }
}

/// Quiet frames in a row, and seconds, with no pipeline compiling before the screen goes: a mesh's pipeline is only
/// queued once the render world has extracted and prepared it, some frames after it is spawned.
const QUIET_FRAMES: u32 = 10;
const QUIET_SECS: f32 = 0.3;
/// The screen goes after this long whatever the pipelines do.
const MAX_COVER_SECS: f32 = 5.0;

/// Pipelines queued or compiling, counted in the render world each frame.
#[derive(Resource, Clone, Default)]
struct CompilingPipelines(Arc<AtomicU32>);

/// The loading screen over the world: raised while loading, lowered once for good when nothing has compiled for a
/// while after it. The game does not tick while it is up (`world_shown`).
#[derive(Resource, Debug, Clone, Copy, PartialEq, Default)]
pub struct Cover {
    up: bool,
    quiet_frames: u32,
    quiet_secs: f32,
    secs: f32,
}

impl Cover {
    pub fn raised() -> Self {
        Self {
            up: true,
            ..default()
        }
    }

    pub fn is_up(&self) -> bool {
        self.up
    }

    pub fn step(&mut self, compiling: u32, dt: f32) {
        if !self.up {
            return;
        }
        self.secs += dt;
        (self.quiet_frames, self.quiet_secs) = if compiling == 0 {
            (self.quiet_frames + 1, self.quiet_secs + dt)
        } else {
            (0, 0.0)
        };
        let settled = self.quiet_frames >= QUIET_FRAMES && self.quiet_secs >= QUIET_SECS;
        self.up = !settled && self.secs < MAX_COVER_SECS;
    }
}

pub fn world_shown(cover: Res<Cover>) -> bool {
    !cover.up
}

pub struct LoadingScreenPlugin;

impl Plugin for LoadingScreenPlugin {
    fn build(&self, app: &mut App) {
        let compiling = CompilingPipelines::default();
        if let Some(render) = app.get_sub_app_mut(RenderApp) {
            render
                .insert_resource(compiling.clone())
                .add_systems(Render, count_compiling.in_set(RenderSystems::Cleanup));
        }
        app.insert_resource(compiling)
            .init_resource::<Cover>()
            .configure_sets(Update, crate::units::SimStep.run_if(world_shown))
            .add_systems(Startup, spawn_screen)
            .add_systems(PreUpdate, update_cover)
            .add_systems(Update, update_screen);
    }
}

fn update_cover(
    state: Res<State<AppState>>,
    time: Res<Time>,
    compiling: Res<CompilingPipelines>,
    mut cover: ResMut<Cover>,
) {
    if *state.get() == AppState::Loading {
        *cover = Cover::raised();
    } else if crate::dev::headless() {
        cover.up = false;
    } else {
        cover.step(compiling.0.load(Ordering::Relaxed), time.delta_secs());
    }
}

fn count_compiling(cache: Res<PipelineCache>, compiling: Res<CompilingPipelines>) {
    let n = cache
        .pipelines()
        .filter(|p| {
            matches!(
                p.state,
                CachedPipelineState::Queued | CachedPipelineState::Creating(_)
            )
        })
        .count();
    compiling.0.store(n as u32, Ordering::Relaxed);
}

fn spawn_screen(mut commands: Commands, overlay: Single<Entity, With<OverlayCamera>>) {
    commands
        .spawn((
            LoadingRoot,
            Node {
                position_type: PositionType::Absolute,
                width: percent(100),
                height: percent(100),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                row_gap: px(14),
                ..default()
            },
            BackgroundColor(crate::menu::BACKDROP),
            GlobalZIndex(i32::MAX - 5),
            UiTargetCamera(*overlay),
            Visibility::Hidden,
        ))
        .with_children(|root| {
            root.spawn((
                translated("loading"),
                TextFont {
                    font_size: FontSize::Px(40.0),
                    ..default()
                },
                TextColor(TEXT),
            ));
            root.spawn((
                Node {
                    width: px(BAR_WIDTH),
                    height: px(14),
                    ..default()
                },
                BackgroundColor(BAR_BACK),
            ))
            .with_child((
                LoadingFill,
                Node {
                    width: px(0),
                    height: percent(100),
                    ..default()
                },
                BackgroundColor(BAR_FILL),
            ));
            root.spawn((
                LoadingLabel,
                Text::new(""),
                TextFont {
                    font_size: FontSize::Px(15.0),
                    ..default()
                },
                TextColor(TEXT.with_alpha(0.8)),
            ));
        });
}

fn update_screen(
    state: Res<State<AppState>>,
    cover: Res<Cover>,
    target: Res<LoadTarget>,
    status: Res<BootStatus>,
    tracked: Res<TrackedAssets>,
    server: Res<AssetServer>,
    mut root: Query<&mut Visibility, With<LoadingRoot>>,
    mut fill: Query<&mut Node, With<LoadingFill>>,
    mut label: Query<&mut Text, With<LoadingLabel>>,
) {
    let loading = *state.get() == AppState::Loading;
    for mut v in &mut root {
        v.set_if_neq(if loading || cover.is_up() {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
    if !loading {
        return;
    }
    let (fraction, line) = screen_text(stage(*target, &status, tracked.count(&server)), &status);
    for mut n in &mut fill {
        n.width = px(BAR_WIDTH * fraction.clamp(0.0, 1.0));
    }
    for mut t in &mut label {
        if t.0 != line {
            t.0.clone_from(&line);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::boot::{JobPhase, JobStatus, Progress};

    #[test]
    fn the_cover_stays_until_nothing_has_compiled_for_a_while() {
        let mut cover = Cover::raised();
        for _ in 0..QUIET_FRAMES - 1 {
            cover.step(0, 0.1);
        }
        assert!(cover.is_up());
        cover.step(3, 0.1);
        for _ in 0..QUIET_FRAMES - 1 {
            cover.step(0, 0.1);
        }
        assert!(cover.is_up());
        cover.step(0, 0.1);
        assert!(!cover.is_up());
    }

    #[test]
    fn quiet_frames_alone_are_not_enough() {
        let mut cover = Cover::raised();
        for _ in 0..QUIET_FRAMES * 2 {
            cover.step(0, 0.01);
        }
        assert!(cover.is_up());
    }

    #[test]
    fn once_lowered_the_cover_stays_down() {
        let mut cover = Cover::raised();
        for _ in 0..QUIET_FRAMES {
            cover.step(0, 0.1);
        }
        cover.step(5, 0.1);
        assert!(!cover.is_up());
    }

    #[test]
    fn the_cover_goes_after_the_longest_wait() {
        let mut cover = Cover::raised();
        for _ in 0..60 {
            cover.step(1, 0.1);
        }
        assert!(!cover.is_up());
    }

    #[test]
    fn the_line_names_the_running_job_with_its_steps() {
        let progress = Progress::default();
        (0..12).for_each(|_| progress.step());
        let status = BootStatus(vec![JobStatus {
            label: "Unit sprites",
            progress,
            total: 28,
            phase: JobPhase::Running,
            install_progress: Progress::default(),
            install_total: 1,
        }]);
        let (fraction, line) = screen_text(Stage::Boot, &status);
        assert_eq!(line, "Unit sprites 12/28");
        assert!((fraction - 12.0 / 28.0).abs() < 1e-6);
        assert_eq!(
            screen_text(
                Stage::Assets {
                    loaded: 1,
                    total: 2
                },
                &status
            )
            .1,
            "Models 1/2"
        );
        assert_eq!(
            screen_text(Stage::Map, &status),
            (1.0, "Preparing the map".to_string())
        );
    }
}
