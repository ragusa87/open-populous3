//! The smoke standing over a place of the ground (`game_core::ground_smoke`), a world view (`views::WorldView`) of each:
//! puffs coming out one after another for as long as it stands, posed from simulation time. Ours in both modes.

use crate::effects::{Curve, Emit, Puff, Puffs};
use crate::grounded::Grounded;
use crate::sim_time::{SimNow, TICK_SECS, seed};
use crate::smoke::SmokeBall;
use crate::views::{WorldView, sync_views};
use bevy::ecs::system::SystemParamItem;
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use game_core::ground_smoke::{GroundSmoke, LEAVE_TICKS, SmokeKind};
use game_core::id::Id;
use game_core::map::GameMap;
use pop3_format::WORLD_UNITS_PER_CELL;

/// A deleted column's last puffs are all gone as its last turns end.
const COLUMN_LIFE: f32 = LEAVE_TICKS.get() as f32 * TICK_SECS;

const COLUMN: Puffs = Puffs {
    count: 8,
    life: COLUMN_LIFE,
    emit: Emit::Burst,
    spread: (0.05, 0.35),
    spread_curve: Curve::EaseOut,
    rise: (0.0, 2.2),
    size: (0.2, 0.75),
    opacity: (0.6, 0.0),
    curve: Curve::Linear,
    shrink: 0.0,
    angle: (0.0, 2.4),
};

const PUFFS: Puffs = Puffs {
    count: 1,
    rise: (0.0, 1.4),
    ..COLUMN
};

const MIST: Puffs = Puffs {
    count: 5,
    life: 4.0,
    spread: (0.2, 0.7),
    rise: (0.05, 0.35),
    size: (0.4, 0.8),
    opacity: (0.3, 0.0),
    ..COLUMN
};

/// Pale enough to stand out on lava ground.
const GREY: Color = Color::srgba(0.58, 0.54, 0.52, 0.6);

/// A kind's puffs, the seconds from one of a puff's outings to its next, and its colour. A building's smoke rests about
/// as long as the original's (3 chances in 16 a turn: 5 turns) [ours: always the same].
fn look(kind: SmokeKind) -> (Puffs, f32, Color) {
    match kind {
        SmokeKind::Column => (COLUMN, COLUMN.life, GREY),
        SmokeKind::Puffs => (PUFFS, PUFFS.life + 5.0 * TICK_SECS, GREY),
        SmokeKind::Mist => (MIST, MIST.life, Color::srgba(0.75, 0.8, 0.72, 0.3)),
    }
}

/// Seconds into its own outing of puff `k` of `count`, `secs` after the smoke started, one outing every `period`; None
/// before its first, and for an outing that would start after `until`.
fn outing(k: usize, count: usize, secs: f32, period: f32, until: Option<f32>) -> Option<f32> {
    let late = secs - k as f32 * period / count as f32;
    let own = late.rem_euclid(period);
    (late >= 0.0 && until.is_none_or(|u| secs - own <= u)).then_some(own)
}

#[derive(Component)]
pub struct GroundSmokeView {
    puffs: Vec<Entity>,
}

impl WorldView for GroundSmokeView {
    type Model = (Id<GroundSmoke>, GroundSmoke);
    type Params = (
        Res<'static, SmokeBall>,
        ResMut<'static, Assets<StandardMaterial>>,
        Query<'static, 'static, &'static mut Puff>,
    );

    fn models(map: &GameMap) -> impl Iterator<Item = &Self::Model> {
        map.ground_smokes.entries()
    }

    fn id((id, _): &Self::Model) -> u32 {
        id.raw()
    }

    fn spawn(
        (id, s): &Self::Model,
        view: &mut EntityCommands,
        (ball, mats, _): &mut SystemParamItem<Self::Params>,
    ) -> Option<Self> {
        let cell = WORLD_UNITS_PER_CELL as f32;
        view.insert((
            Grounded {
                at: Vec2::new(s.at.0 as f32, s.at.1 as f32) / cell,
                half: 0.0,
            },
            Transform::from_rotation(Quat::from_rotation_y(
                seed(id.raw()) * std::f32::consts::TAU,
            )),
            Visibility::Visible,
        ));
        let (pattern, _, colour) = look(s.kind);
        let mut puffs = Vec::new();
        view.with_children(|v| {
            for k in 0..pattern.count {
                let material = mats.add(StandardMaterial {
                    base_color: colour,
                    alpha_mode: AlphaMode::Blend,
                    unlit: true,
                    ..default()
                });
                puffs.push(
                    v.spawn((
                        Puff::new(pattern, k, Vec3::ZERO),
                        Mesh3d(ball.0.clone()),
                        MeshMaterial3d(material),
                        NotShadowCaster,
                        crate::hover::NoOutline,
                        Transform::default(),
                        Visibility::Hidden,
                    ))
                    .id(),
                );
            }
        });
        Some(GroundSmokeView { puffs })
    }

    fn update(
        &self,
        (_, s): &Self::Model,
        now: SimNow,
        (_, _, puffs): &mut SystemParamItem<Self::Params>,
    ) {
        let secs = now.secs_since(s.since);
        let until = s
            .leaving
            .map(|l| secs - (l.done().get() as f32 + now.frac) * TICK_SECS);
        let (pattern, period, _) = look(s.kind);
        for (k, &p) in self.puffs.iter().enumerate() {
            if let Ok(mut puff) = puffs.get_mut(p) {
                let own = outing(k, pattern.count, secs, period, until);
                (puff.secs, puff.on) = (own.unwrap_or_default(), own.is_some());
            }
        }
    }
}

pub struct GroundSmokePlugin;

impl Plugin for GroundSmokePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            sync_views::<GroundSmokeView>.after(crate::units::run_ticks),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_columns_puffs_follow_each_other_without_a_pause() {
        let out = |secs: f32| {
            (0..COLUMN.count)
                .filter_map(|k| outing(k, COLUMN.count, secs, COLUMN.life, None))
                .filter(|&own| COLUMN.pose(0, own).is_some())
                .count()
        };
        assert_eq!(out(0.0), 1, "the first alone as it starts");
        assert!((1..200).all(|n| out(COLUMN.life + n as f32 * 0.1) == COLUMN.count));
    }

    #[test]
    fn a_buildings_smoke_rests_between_two_puffs() {
        let (pattern, period, _) = look(SmokeKind::Puffs);
        let seen = |secs| outing(0, 1, secs, period, None).and_then(|own| pattern.pose(0, own));
        assert!(seen(0.5 * pattern.life).is_some());
        assert!(seen(pattern.life + 0.1).is_none());
        assert!(seen(period + 0.1).is_some());
    }

    #[test]
    fn a_deleted_column_starts_no_puff_and_ends_with_its_last_turn() {
        let deleted = 10.0;
        let out = |after: f32| {
            (0..COLUMN.count)
                .filter_map(|k| {
                    outing(k, COLUMN.count, deleted + after, COLUMN.life, Some(deleted))
                })
                .count()
        };
        assert_eq!(out(0.0), COLUMN.count);
        let half = out(COLUMN.life / 2.0);
        assert!(half > 0 && half < COLUMN.count);
        assert_eq!(out(COLUMN.life - 0.001), 0);
    }
}
