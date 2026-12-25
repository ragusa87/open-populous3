//! Firebolts in flight (`game_core::firebolt`), a world view (`views::WorldView`) of each: a small glowing ball at the
//! bolt's place and height, a warm glow on the ground under the hitting one (the original's ground light), and a
//! trail of smoke puffs, one dropped where each bolt is every turn, rising `PUFF_RISE` a turn for `PUFF_TURNS`
//! ("Firewarrior fire" [exe]). The other trails (Blast's fireball's, a volcano's, someone's thrown or on fire) are the
//! same puffs (`puffs`). Our own look.

use crate::camera::CurveParamsRes;
use crate::grounded::Grounded;
use crate::sim_time::{SimNow, seed};
use crate::units::SimClock;
use crate::views::{WorldView, sync_views};
use crate::world::CurrentMap;
use bevy::asset::RenderAssetUsages;
use bevy::ecs::system::SystemParamItem;
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use game_core::firebolt::{Firebolt, FireboltId};
use game_core::map::GameMap;
use game_core::time::Tick;
use pop3_format::WORLD_UNITS_PER_CELL;

/// The ball's radius, cells, and its colour.
const RADIUS: f32 = 0.09;
const GLOW: Color = Color::srgb(1.0, 0.75, 0.25);
/// The ground light's size across (cells), its colour and lift over the ground (render units).
const LIGHT_SIZE: f32 = 1.8;
const LIGHT: Color = Color::srgb(0.85, 0.47, 0.12);
const LIGHT_LIFT: f32 = 0.04;
/// A trail puff lives this many turns, rising this many height units a turn ("Firewarrior fire" [exe]).
const PUFF_TURNS: f32 = 4.0;
const PUFF_RISE: f32 = 20.0;
/// A puff's radius (cells) when dropped and when gone, its colour at first.
const PUFF_SIZE: (f32, f32) = (0.06, 0.15);
const PUFF: Color = Color::srgba(0.55, 0.52, 0.5, 0.55);
/// An ember in a trail: Blast's fireball's, and someone's a blast has just thrown.
const EMBER: Color = Color::srgba(1.0, 0.72, 0.25, 0.9);
/// The cream smoke of a big volcano fireball, this much bigger than a plain puff.
const CREAM: Color = Color::srgba(0.93, 0.87, 0.72, 0.6);
const CREAM_SCALE: f32 = 2.2;
/// Puffs a volcano fireball leaves along each turn's way.
const PUFFS_A_TURN: i32 = 4;

/// What a trail is made of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Puff {
    Smoke,
    Ember,
    Cream,
}

impl Puff {
    /// Its colour and how much bigger than a plain puff it is.
    fn look(self) -> (Color, f32) {
        match self {
            Puff::Smoke => (PUFF, 1.0),
            Puff::Ember => (EMBER, 0.9),
            Puff::Cream => (CREAM, CREAM_SCALE),
        }
    }
}

#[derive(Resource)]
pub struct BoltLook {
    mesh: Handle<Mesh>,
    material: Handle<StandardMaterial>,
    light_quad: Handle<Mesh>,
    light: Handle<StandardMaterial>,
}

/// One trail puff: dropped on turn `born` of game `game`, `lift` over the ground then (render units), its ball.
#[derive(Component)]
pub struct TrailPuff {
    born: Tick,
    game: u32,
    lift: f32,
    seed: f32,
    ball: Entity,
    puff: Puff,
}

/// A plain puff's look `turns` after it was dropped: its rise (height units), radius (cells) and share of its first
/// opacity; None once gone.
pub fn puff_pose(turns: f32) -> Option<(f32, f32, f32)> {
    let t = turns / PUFF_TURNS;
    (0.0..1.0).contains(&t).then_some({
        (
            turns * PUFF_RISE,
            PUFF_SIZE.0 + (PUFF_SIZE.1 - PUFF_SIZE.0) * t,
            1.0 - t,
        )
    })
}

/// One bolt's view: the view itself (moved along the ground) and its ball (lifted to the bolt's height).
#[derive(Component)]
pub struct FireboltView {
    me: Entity,
    ball: Entity,
}

/// A bolt's place in cells.
pub fn cells_at(b: &Firebolt) -> Vec2 {
    Vec2::new(b.at.0 as f32, b.at.1 as f32) / WORLD_UNITS_PER_CELL as f32
}

/// How high over the ground under it the bolt flies, in render units.
pub fn lift(map: &GameMap, b: &Firebolt, height_scale: f32) -> f32 {
    let ground = map
        .terrain
        .height_at(b.at.0 as u32, b.at.1 as u32, WORLD_UNITS_PER_CELL);
    (b.height - ground).max(0) as f32 * height_scale
}

impl WorldView for FireboltView {
    type Model = (FireboltId, Firebolt);
    type Params = (
        Res<'static, CurrentMap>,
        Res<'static, CurveParamsRes>,
        Res<'static, BoltLook>,
        Query<'static, 'static, &'static mut Grounded>,
        Query<'static, 'static, &'static mut Transform, Without<Grounded>>,
    );

    fn models(map: &GameMap) -> impl Iterator<Item = &(FireboltId, Firebolt)> {
        map.bolts.entries()
    }

    fn id((id, _): &(FireboltId, Firebolt)) -> u32 {
        id.raw()
    }

    fn spawn(
        (_, b): &(FireboltId, Firebolt),
        view: &mut EntityCommands,
        (map, params, look, ..): &mut SystemParamItem<Self::Params>,
    ) -> Option<Self> {
        let me = view.id();
        view.insert((
            Grounded {
                at: cells_at(b),
                half: 0.0,
            },
            Transform::default(),
            Visibility::Visible,
        ));
        let mut ball = Entity::PLACEHOLDER;
        let up = lift(&map.0, b, params.0.height_scale);
        view.with_children(|v| {
            ball = v
                .spawn((
                    Mesh3d(look.mesh.clone()),
                    MeshMaterial3d(look.material.clone()),
                    NotShadowCaster,
                    crate::hover::NoOutline,
                    Transform::from_xyz(0.0, up, 0.0).with_scale(Vec3::splat(RADIUS)),
                ))
                .id();
            if b.hits {
                let flat = Transform::from_xyz(0.0, LIGHT_LIFT, 0.0)
                    .with_rotation(Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2));
                v.spawn((
                    Mesh3d(look.light_quad.clone()),
                    MeshMaterial3d(look.light.clone()),
                    NotShadowCaster,
                    crate::hover::NoOutline,
                    flat,
                ));
            }
        });
        Some(FireboltView { me, ball })
    }

    fn update(
        &self,
        (_, b): &(FireboltId, Firebolt),
        _now: SimNow,
        (map, params, _, grounded, transforms): &mut SystemParamItem<Self::Params>,
    ) {
        if let Ok(mut g) = grounded.get_mut(self.me) {
            g.at = cells_at(b);
        }
        if let Ok(mut t) = transforms.get_mut(self.ball) {
            t.translation.y = lift(&map.0, b, params.0.height_scale);
        }
    }
}

pub struct FireboltsPlugin;

impl Plugin for FireboltsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, load_look).add_systems(
            Update,
            (sync_views::<FireboltView>, (drop_puffs, pose_puffs).chain())
                .after(crate::units::run_ticks),
        );
    }
}

fn load_look(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
) {
    let material = mats.add(StandardMaterial {
        base_color: GLOW,
        emissive: LinearRgba::from(GLOW) * 4.0,
        unlit: true,
        ..default()
    });
    const TEXTURE: usize = 32;
    let size = Extent3d {
        width: TEXTURE as u32,
        height: TEXTURE as u32,
        depth_or_array_layers: 1,
    };
    let glow = images.add(Image::new(
        size,
        TextureDimension::D2,
        crate::lightning::glow_texture(TEXTURE),
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    ));
    let light = mats.add(StandardMaterial {
        base_color: LIGHT,
        base_color_texture: Some(glow),
        alpha_mode: AlphaMode::Add,
        unlit: true,
        depth_bias: 50.0,
        ..default()
    });
    let light_quad = meshes.add(Rectangle::new(LIGHT_SIZE, LIGHT_SIZE));
    commands.insert_resource(BoltLook {
        mesh: meshes.add(Sphere::new(1.0)),
        material,
        light_quad,
        light,
    });
    commands.insert_resource(PuffBall(
        meshes.add(Sphere::new(1.0).mesh().ico(1).unwrap()),
    ));
}

#[derive(Resource)]
struct PuffBall(Handle<Mesh>);

/// Where a puff is dropped: a seed, world units, height, and what it is.
type Drop = (u32, (u16, u16), i32, Puff);

/// The puffs of this turn: smoke behind each firebolt, small volcano fireball and trailing person (`Unit::trail`,
/// embers with it while fresh), embers behind Blast's fireball, cream smoke behind a big volcano fireball, and a
/// puff where something has just burst.
pub fn puffs(map: &GameMap) -> Vec<Drop> {
    let mut drops: Vec<Drop> = Vec::new();
    for (id, b) in map.bolts.entries() {
        drops.push((id.raw(), b.at, b.height, Puff::Smoke));
    }
    for (id, s) in map.spell_shots.entries() {
        if matches!(s.spell, game_core::spell::Spell::Blast { .. }) {
            drops.push((id.raw(), s.at, s.height, Puff::Ember));
        }
    }
    for (id, b) in map.volcano_fireballs.entries() {
        let puff = if b.big { Puff::Cream } else { Puff::Smoke };
        for k in 0..PUFFS_A_TURN {
            let back = |v: i32| v * k / PUFFS_A_TURN;
            let at = (
                b.at.0.wrapping_sub(back(b.vel.0) as u16),
                b.at.1.wrapping_sub(back(b.vel.1) as u16),
            );
            drops.push((id.raw() ^ k as u32, at, b.height - back(b.vel.2), puff));
        }
    }
    for u in map.units.iter().filter(|u| u.trail > 0 && u.is_alive()) {
        let (at, height) = ((u.x, u.z), map.altitude(u) as i32);
        let height = u.motion.height.unwrap_or(height);
        drops.push((u.id.raw(), at, height, Puff::Smoke));
        if u.trail > game_core::unit::TRAIL_EMBERS {
            drops.push((!u.id.raw(), at, height, Puff::Ember));
        }
    }
    for (id, e) in map.effects.entries() {
        let bursts = e.kind == game_core::effect::EffectKind::Explosion;
        if bursts && e.left.done().get() == 1 {
            let at = (e.x, e.z);
            let ground = map
                .terrain
                .height_at(at.0 as u32, at.1 as u32, WORLD_UNITS_PER_CELL);
            drops.push((id.raw(), at, ground, Puff::Smoke));
        }
    }
    drops
}

/// Each new turn, this turn's `puffs`.
fn drop_puffs(
    mut commands: Commands,
    map: Res<CurrentMap>,
    clock: Res<SimClock>,
    params: Res<CurveParamsRes>,
    ball: Res<PuffBall>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    mut last: Local<Option<(u32, Tick)>>,
) {
    let now = (clock.game, map.0.now);
    if *last == Some(now) {
        return;
    }
    *last = Some(now);
    for (id, at, height, puff) in puffs(&map.0) {
        let material = mats.add(StandardMaterial {
            base_color: puff.look().0,
            alpha_mode: AlphaMode::Blend,
            unlit: true,
            ..default()
        });
        let ground = map
            .0
            .terrain
            .height_at(at.0 as u32, at.1 as u32, WORLD_UNITS_PER_CELL);
        let lift = (height - ground).max(0) as f32 * params.0.height_scale;
        let mut root = commands.spawn((
            Grounded {
                at: Vec2::new(at.0 as f32, at.1 as f32) / WORLD_UNITS_PER_CELL as f32,
                half: 0.0,
            },
            Transform::default(),
            Visibility::Visible,
        ));
        let mut ball_id = Entity::PLACEHOLDER;
        root.with_children(|v| {
            ball_id = v
                .spawn((
                    Mesh3d(ball.0.clone()),
                    MeshMaterial3d(material),
                    NotShadowCaster,
                    crate::hover::NoOutline,
                    Transform::from_xyz(0.0, lift, 0.0),
                    Visibility::Hidden,
                ))
                .id();
        });
        root.insert(TrailPuff {
            born: map.0.now,
            game: clock.game,
            lift,
            seed: seed(id ^ map.0.now.to_wire()),
            ball: ball_id,
            puff,
        });
    }
}

/// Every puff rises, grows and fades on simulation time; gone after its turns, or with its game.
fn pose_puffs(
    mut commands: Commands,
    now: Res<SimNow>,
    clock: Res<SimClock>,
    params: Res<CurveParamsRes>,
    puffs: Query<(Entity, &TrailPuff)>,
    mut balls: Query<(
        &mut Transform,
        &mut Visibility,
        &MeshMaterial3d<StandardMaterial>,
    )>,
    mut mats: ResMut<Assets<StandardMaterial>>,
) {
    for (e, p) in &puffs {
        let turns = now.turns_since(p.born);
        if p.game != clock.game || turns >= PUFF_TURNS || turns < -8.0 {
            commands.entity(e).despawn();
            continue;
        }
        let Ok((mut t, mut vis, mat)) = balls.get_mut(p.ball) else {
            continue;
        };
        let Some((rise, size, opacity)) = puff_pose(turns.max(0.0)).filter(|_| turns >= 0.0) else {
            vis.set_if_neq(Visibility::Hidden);
            continue;
        };
        let (colour, scale) = p.puff.look();
        let drift = (p.seed - 0.5) * 0.1 * turns;
        (t.translation, t.scale) = (
            Vec3::new(drift, p.lift + rise * params.0.height_scale, -drift),
            Vec3::splat(size * scale),
        );
        vis.set_if_neq(Visibility::Inherited);
        if let Some(mut m) = mats.get_mut(&mat.0) {
            m.base_color.set_alpha(colour.alpha() * opacity);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use game_core::unit::Target;

    #[test]
    fn the_ball_flies_over_the_ground_never_under_it() {
        let map = GameMap::sandbox_units();
        let b = Firebolt {
            owner: game_core::tribes::Owner::Tribe(game_core::tribes::TribeId::Blue),
            thrower: game_core::id::Id::from_raw(1),
            target: Target::Unit(game_core::id::Id::from_raw(2)),
            at: (1024, 512),
            height: 80,
            aim: (0, 0, 0),
            hits: true,
            bloodlusted: false,
            from_tower: false,
        };
        assert_eq!(cells_at(&b), Vec2::new(2.0, 1.0));
        let ground = map.terrain.height_at(1024, 512, WORLD_UNITS_PER_CELL);
        assert_eq!(lift(&map, &b, 0.5), ((80 - ground).max(0)) as f32 * 0.5);
        assert_eq!(
            lift(
                &map,
                &Firebolt {
                    height: ground - 10,
                    ..b
                },
                0.5
            ),
            0.0
        );
    }

    #[test]
    fn someone_thrown_trails_smoke_and_embers_then_smoke_alone() {
        let mut map = GameMap::sandbox_units();
        let kinds = |m: &GameMap| puffs(m).into_iter().map(|d| d.3).collect::<Vec<_>>();
        assert!(kinds(&map).is_empty());
        map.units[0].trail = game_core::unit::TRAIL_EMBERS + 1;
        assert_eq!(kinds(&map), [Puff::Smoke, Puff::Ember]);
        map.units[0].trail = game_core::unit::TRAIL_EMBERS;
        assert_eq!(kinds(&map), [Puff::Smoke]);
    }

    #[test]
    fn a_trail_puff_rises_grows_and_fades_over_four_turns() {
        let (r0, s0, o0) = puff_pose(0.0).unwrap();
        let (r1, s1, o1) = puff_pose(2.0).unwrap();
        assert_eq!(r0, 0.0);
        assert_eq!(r1, 2.0 * PUFF_RISE, "20 a turn");
        assert!(s1 > s0 && o1 < o0);
        assert!(puff_pose(PUFF_TURNS).is_none(), "gone after 4 turns");
    }
}
