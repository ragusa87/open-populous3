//! A burning building's fires (`game_core::building::Building::burning`), a world view (`views::WorldView`) of each: one
//! companion fire (`fire_flame`), without smoke, on each of its fire points (rev/combat.md "Burning, flooding, attacks
//! and moving ground"), not parented to its model (`buildings.rs` draws the building and its own torches). The fires
//! grow and fade within the building's own fire (`fire::BURN_TICKS`; the original's last 8 turns more).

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
use game_core::building::Building;
use game_core::fire::BURN_TICKS;
use game_core::map::GameMap;
use game_core::time::Ticks;
use game_core::unit::torus_delta;
use pop3_format::WORLD_UNITS_PER_CELL;

const DEFAULT_THEME: u8 = 0;

/// A fire's growth to its full height, and its fading at the end.
const GROW: Ticks = Ticks::new(10);
const FADE: Ticks = Ticks::new(28);

/// How high a building's fire stands, of its full height, `turns` after it was lit.
fn fire_height(turns: f32) -> f32 {
    let grown = turns / ticks_f32(GROW);
    let left = (ticks_f32(BURN_TICKS) - turns) / ticks_f32(FADE);
    grown.min(left).clamp(0.0, 1.0)
}

/// One burning building's view: its fires.
#[derive(Component)]
pub struct BurningBuildingView(Vec<CompanionFire>);

impl WorldView for BurningBuildingView {
    type Model = Building;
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

    fn models(map: &GameMap) -> impl Iterator<Item = &Building> {
        map.buildings.iter().filter(|b| b.burning.is_some())
    }

    fn id(b: &Building) -> u32 {
        b.id.raw()
    }

    fn spawn(
        b: &Building,
        view: &mut EntityCommands,
        (map, levels, frames, assets, images, mats, ..): &mut SystemParamItem<Self::Params>,
    ) -> Option<Self> {
        let id = b.id.raw();
        let loop_frames = frames.get(levels, map.0.theme.unwrap_or(DEFAULT_THEME), images, mats);
        let (x, z) = b.centre();
        let cell = WORLD_UNITS_PER_CELL as f32;
        view.insert((
            Grounded {
                at: Vec2::new(x as f32, z as f32) / cell,
                half: 0.0,
            },
            Transform::default(),
            Visibility::Visible,
        ));
        let mut fires = Vec::new();
        view.with_children(|v| {
            for (k, fire) in map.0.building_fires(b).into_iter().enumerate() {
                let at = fire.at;
                let size =
                    fire.size as f32 / game_core::building_shape::SPELL_FIRE_SIZE as f32;
                let own = id.wrapping_mul(7).wrapping_add(k as u32);
                let offset = (seed(own) * flame::FRAMES as f32) as usize % flame::FRAMES;
                let Some(frame) = loop_frames.get(offset) else {
                    continue;
                };
                let off =
                    Vec2::new(torus_delta(x, at.0) as f32, torus_delta(z, at.1) as f32) / cell;
                let turn = seed(own.wrapping_add(1)) * std::f32::consts::TAU;
                let mut fire = v.spawn((
                    Transform::from_translation(Vec3::from(GamePos::ground(off.x, 0.0, off.y)))
                        .with_rotation(Quat::from_rotation_y(turn))
                        .with_scale(Vec3::splat(size)),
                    Visibility::Inherited,
                ));
                fires.push(CompanionFire::spawn(
                    &mut fire,
                    assets,
                    frame.clone(),
                    offset,
                    None,
                ));
            }
        });
        Some(BurningBuildingView(fires))
    }

    fn update(
        &self,
        b: &Building,
        now: SimNow,
        (map, .., flames, puffs): &mut SystemParamItem<Self::Params>,
    ) {
        let Some(lit) = b.lit_at(map.0.now) else {
            return;
        };
        let secs = now.secs_since(lit);
        for fire in &self.0 {
            fire.update(
                secs,
                ticks_f32(BURN_TICKS) * TICK_SECS,
                fire_height(secs / TICK_SECS),
                flames,
                puffs,
            );
        }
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
        let end = ticks_f32(BURN_TICKS);
        let heights = [0.0, 5.0, 10.0, end - 28.0, end - 14.0, end].map(fire_height);
        assert_eq!(heights, [0.0, 0.5, 1.0, 1.0, 0.5, 0.0]);
    }
}
