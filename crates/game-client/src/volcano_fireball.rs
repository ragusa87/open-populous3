//! A volcano's fireballs in the air (`game_core::volcano_fireball::VolcanoFireball`): a flickering ball, a big one
//! bigger, trailing smoke (`firebolts::puffs`). Our own look, `blast_fireball.rs`'s flame.

use crate::blast_fireball::{FlameLook, flicker};
use crate::camera::CurveParamsRes;
use crate::grounded::Grounded;
use crate::sim_time::{SimNow, seed};
use crate::views::{WorldView, sync_views};
use crate::world::CurrentMap;
use bevy::ecs::system::SystemParamItem;
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use game_core::id::Id;
use game_core::map::GameMap;
use game_core::volcano_fireball::VolcanoFireball;
use pop3_format::WORLD_UNITS_PER_CELL;

/// How much bigger than Blast's fireball: a small one, a big one.
const SIZES: (f32, f32) = (0.8, 1.7);

/// One fireball's view: the view itself (moved over the ground) and its flame (lifted to the fireball's height).
#[derive(Component)]
pub struct VolcanoFireballView {
    me: Entity,
    flame: Entity,
    seed: f32,
}

/// Its place in cells, and its height over the ground there in render units.
fn place(map: &GameMap, b: &VolcanoFireball, height_scale: f32) -> (Vec2, f32) {
    let (x, z) = b.at;
    let ground = map
        .terrain
        .height_at(x as u32, z as u32, WORLD_UNITS_PER_CELL);
    (
        Vec2::new(x as f32, z as f32) / WORLD_UNITS_PER_CELL as f32,
        (b.height - ground).max(0) as f32 * height_scale,
    )
}

impl WorldView for VolcanoFireballView {
    type Model = (Id<VolcanoFireball>, VolcanoFireball);
    type Params = (
        Res<'static, CurrentMap>,
        Res<'static, CurveParamsRes>,
        Res<'static, FlameLook>,
        Query<'static, 'static, &'static mut Grounded>,
        Query<'static, 'static, &'static mut Transform, Without<Grounded>>,
    );

    fn models(map: &GameMap) -> impl Iterator<Item = &Self::Model> {
        map.volcano_fireballs.entries()
    }

    fn id((id, _): &Self::Model) -> u32 {
        id.raw()
    }

    fn spawn(
        (id, b): &Self::Model,
        view: &mut EntityCommands,
        (map, params, look, ..): &mut SystemParamItem<Self::Params>,
    ) -> Option<Self> {
        let me = view.id();
        let (at, up) = place(&map.0, b, params.0.height_scale);
        view.insert((
            Grounded { at, half: 0.0 },
            Transform::default(),
            Visibility::Visible,
        ));
        let mut flame = Entity::PLACEHOLDER;
        view.with_children(|v| {
            flame = v
                .spawn((
                    Mesh3d(look.mesh.clone()),
                    MeshMaterial3d(look.material.clone()),
                    NotShadowCaster,
                    crate::hover::NoOutline,
                    Transform::from_xyz(0.0, up, 0.0).with_scale(Vec3::ZERO),
                ))
                .id();
        });
        Some(VolcanoFireballView {
            me,
            flame,
            seed: seed(id.raw()),
        })
    }

    fn update(
        &self,
        (_, b): &Self::Model,
        now: SimNow,
        (map, params, _, grounded, transforms): &mut SystemParamItem<Self::Params>,
    ) {
        let (at, up) = place(&map.0, b, params.0.height_scale);
        if let Ok(mut g) = grounded.get_mut(self.me) {
            g.at = at;
        }
        if let Ok(mut t) = transforms.get_mut(self.flame) {
            let secs = now.secs_since(game_core::time::Tick::ZERO);
            let size = if b.big { SIZES.1 } else { SIZES.0 };
            t.translation.y = up;
            t.scale = Vec3::splat(flicker(secs, self.seed) * size);
        }
    }
}

pub struct VolcanoFireballPlugin;

impl Plugin for VolcanoFireballPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            sync_views::<VolcanoFireballView>.after(crate::units::run_ticks),
        );
    }
}
