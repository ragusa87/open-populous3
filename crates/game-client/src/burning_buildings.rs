//! A burning building's fires (`EffectKind::BuildingFire`, `game_core::fire::building_fire`), a world view
//! (`views::WorldView`) of each: a companion fire (`fire_flame`) without smoke, sized by its flame size, standing on
//! its own (`buildings.rs` draws the building and its own torches). It grows and fades within its own
//! `fire::FIRE_TICKS`, whether its building still stands or not.

use crate::effects::Puff;
use crate::fire_flame::{CompanionFire, CompanionFireAssets};
use crate::flame::{self, Flame, FlameFrames};
use crate::game_frame::GamePos;
use crate::grounded::Grounded;
use crate::sim_time::{SimNow, TICK_SECS, seed, ticks_f32};
use crate::views::{WorldView, sync_views};
use crate::world::{CurrentMap, LevelList};
use bevy::ecs::system::SystemParamItem;
use bevy::prelude::*;
use game_core::effect::{Effect, EffectKind};
use game_core::fire::FIRE_TICKS;
use game_core::id::Id;
use game_core::map::GameMap;
use game_core::time::{Tick, Ticks};
use pop3_format::WORLD_UNITS_PER_CELL;

const DEFAULT_THEME: u8 = 0;

/// A fire's growth to its full height, and its fading at the end.
const GROW: Ticks = Ticks::new(10);
const FADE: Ticks = Ticks::new(28);

/// How high a building's fire stands, of its full height, `turns` after it was lit.
fn fire_height(turns: f32) -> f32 {
    let grown = turns / ticks_f32(GROW);
    let left = (ticks_f32(FIRE_TICKS) - turns) / ticks_f32(FADE);
    grown.min(left).clamp(0.0, 1.0)
}

/// One building fire's view.
#[derive(Component)]
pub struct BurningBuildingView(CompanionFire);

impl WorldView for BurningBuildingView {
    type Model = (Id<Effect>, Effect);
    type Params = (
        Res<'static, CurrentMap>,
        Res<'static, LevelList>,
        ResMut<'static, FlameFrames>,
        Res<'static, CompanionFireAssets>,
        ResMut<'static, Assets<Image>>,
        ResMut<'static, Assets<StandardMaterial>>,
        Query<'static, 'static, &'static mut Transform, With<Flame>>,
        Query<'static, 'static, &'static mut Puff>,
    );

    fn models(map: &GameMap) -> impl Iterator<Item = &(Id<Effect>, Effect)> {
        map.effects
            .entries()
            .filter(|(_, e)| matches!(e.kind, EffectKind::BuildingFire { .. }))
    }

    fn id((id, _): &(Id<Effect>, Effect)) -> u32 {
        id.raw()
    }

    fn spawn(
        (id, e): &(Id<Effect>, Effect),
        view: &mut EntityCommands,
        (map, levels, frames, assets, images, mats, ..): &mut SystemParamItem<Self::Params>,
    ) -> Option<Self> {
        let EffectKind::BuildingFire { size } = e.kind else {
            return None;
        };
        let own = id.raw();
        let loop_frames = frames.get(levels, map.0.theme.unwrap_or(DEFAULT_THEME), images, mats);
        let offset = (seed(own) * flame::FRAMES as f32) as usize % flame::FRAMES;
        let frame = loop_frames.get(offset)?.clone();
        let cell = WORLD_UNITS_PER_CELL as f32;
        let scale = size as f32 / game_core::building_shape::SPELL_FIRE_SIZE as f32;
        let turn = seed(own.wrapping_add(1)) * std::f32::consts::TAU;
        view.insert((
            Grounded {
                at: Vec2::new(e.x as f32, e.z as f32) / cell,
                half: 0.0,
            },
            Transform::default(),
            Visibility::Visible,
        ));
        let mut fire = None;
        view.with_children(|v| {
            let mut sized = v.spawn((
                Transform::from_translation(Vec3::from(GamePos::ground(0.0, 0.0, 0.0)))
                    .with_rotation(Quat::from_rotation_y(turn))
                    .with_scale(Vec3::splat(scale)),
                Visibility::Inherited,
            ));
            fire = Some(CompanionFire::spawn(
                &mut sized, assets, frame, offset, None,
            ));
        });
        fire.map(BurningBuildingView)
    }

    fn update(
        &self,
        (_, e): &(Id<Effect>, Effect),
        now: SimNow,
        (map, .., flames, puffs): &mut SystemParamItem<Self::Params>,
    ) {
        let lit = Tick::from_wire(map.0.now.to_wire().wrapping_sub(e.left.done().get()));
        let secs = now.secs_since(lit);
        self.0.update(
            secs,
            ticks_f32(FIRE_TICKS) * TICK_SECS,
            fire_height(secs / TICK_SECS),
            flames,
            puffs,
        );
    }
}

pub struct BurningBuildingsPlugin;

impl Plugin for BurningBuildingsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            sync_views::<BurningBuildingView>.after(crate::buildings::RespawnBuildings),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fire_grows_in_10_turns_holds_and_fades_over_its_last_28() {
        let end = ticks_f32(FIRE_TICKS);
        let heights = [0.0, 5.0, 10.0, end - 28.0, end - 14.0, end].map(fire_height);
        assert_eq!(heights, [0.0, 0.5, 1.0, 1.0, 0.5, 0.0]);
    }
}
