//! A building blowing up, drawn only (the simulation just removes it): its model's polygons fly off on their own,
//! spinning, out from the middle and up, and each is gone the moment it lands (rev/buildings.md "Flying faces
//! (the partial explosion)" [exe]). Started by a
//! `BuildingExploded` message while the building's view is still drawn: its meshes are copied, so the explosion
//! looks like whatever drew the building. A vehicle that bursts and an Angel of Death struck down go the same way, and a totem breaking up, piece by
//! piece. One that loses a piece of wood throws off its highest polygons, the last piece all that is left of it. Poses follow simulation time from the start tick, seeded by the
//! building's id. In the buildings sandbox, its row of `SANDBOX_BLASTS` blows up in a loop.

use crate::audio::{PlaySound, SoundCue};
use crate::buildings::{BuildingView, RespawnBuildings};
use crate::flame::Flame;
use crate::game_frame::GamePos;
use crate::grounded::{Grounded, Tilted};
use crate::object_light::ObjectMaterial;
use crate::original_models::{MeshData, to_mesh};
use crate::sim_time::SimNow;
use crate::units::SimClock;
use crate::units::dust::{DustAt, Look};
use crate::vehicles::VehicleView;
use crate::world::CurrentMap;
use bevy::camera::visibility::NoFrustumCulling;
use bevy::mesh::{Indices, VertexAttributeValues};
use bevy::prelude::*;
use game_core::building::{Building, BuildingId};
use game_core::map::{GameMap, SANDBOX_BLASTS, SANDBOX_BUILDINGS, sandbox_blast_corner};
use game_core::statue_angel::SHATTER_TURNS;
use game_core::time::{Tick, Ticks};

/// Seconds from the blast until the explosion is let go: every polygon has landed by then.
pub const DURATION: f32 = 3.0;
/// Gravity, cells per second squared.
const GRAVITY: f32 = 12.0;
/// Speed out from the middle, cells per second: the first plus up to the second.
const OUT_SPEED: (f32, f32) = (0.6, 1.4);
/// Speed up, cells per second: the first plus up to the second.
const UP_SPEED: (f32, f32) = (2.5, 4.0);
/// Spin, radians per second: the first plus up to the second.
const SPIN: (f32, f32) = (4.0, 10.0);
/// In the sandbox loop, how long the row stands between two explosions.
const STANDING: Ticks = Ticks::secs(2);

/// At most this many pieces of an explosion raise dust and clatter as they land [ours].
const SOUNDED: usize = 14;

/// The building `building` blows up at `start`.
#[derive(Message, Clone, Copy, Debug)]
pub struct BuildingExploded {
    pub building: BuildingId,
    pub start: Tick,
}

/// One flying polygon: its triangles' corners around its middle, in the model's frame.
#[derive(Clone, Debug, PartialEq)]
pub struct Shard {
    pub middle: Vec3,
    /// Each corner: offset from `middle`, normal, uv, colour.
    pub corners: Vec<(Vec3, Vec3, [f32; 2], [f32; 4])>,
}

/// One drawn part of the exploding building: its polygons, and the mesh redrawn each frame.
#[derive(Component)]
struct Pieces {
    shards: Vec<Shard>,
    mesh: Handle<Mesh>,
}

#[derive(Component)]
struct Explosion {
    start: Tick,
    seed: u32,
    game: u32,
    /// Seconds over which its polygons leave (`delay`).
    spread: f32,
    /// When and where (cells) some of its pieces land, in time order: `SOUNDED` of them at most.
    landings: Vec<(f32, Vec2)>,
    /// How many of them have landed.
    landed: usize,
}

pub struct ExplosionPlugin;

impl Plugin for ExplosionPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<BuildingExploded>()
            .add_systems(
                Update,
                (sandbox_loop, start_explosions.before(RespawnBuildings)).chain(),
            )
            .add_systems(
                Update,
                vehicles_explode
                    .after(crate::units::run_ticks)
                    .before(crate::views::sync_views::<VehicleView>),
            )
            .add_systems(
                Update,
                angels_break_up
                    .after(crate::units::run_ticks)
                    .before(crate::views::sync_views::<crate::angel_of_death::AngelOfDeathView>),
            )
            .add_systems(
                Update,
                lost_wood_flies
                    .after(crate::units::run_ticks)
                    .before(RespawnBuildings),
            )
            .add_systems(Update, statues_break_up.after(crate::units::run_ticks))
            .add_systems(Update, fly);
    }
}

/// The polygons of `mesh`: triangles sharing a corner (a quad split in two, a flat-shaded face) fly together.
pub fn shatter(mesh: &MeshData) -> Vec<Shard> {
    let n = mesh.positions.len();
    let mut parent: Vec<usize> = (0..n).collect();
    fn root(parent: &mut [usize], mut i: usize) -> usize {
        while parent[i] != i {
            parent[i] = parent[parent[i]];
            i = parent[i];
        }
        i
    }
    for tri in mesh.indices.as_chunks::<3>().0 {
        let a = root(&mut parent, tri[0] as usize);
        for &v in &tri[1..] {
            let b = root(&mut parent, v as usize);
            parent[b] = a;
        }
    }
    let mut groups: Vec<(usize, Vec<u32>)> = Vec::new();
    for tri in mesh.indices.as_chunks::<3>().0 {
        let r = root(&mut parent, tri[0] as usize);
        match groups.iter_mut().find(|g| g.0 == r) {
            Some(g) => g.1.extend_from_slice(tri),
            None => groups.push((r, tri.to_vec())),
        }
    }
    groups
        .into_iter()
        .map(|(_, corners)| {
            let at = |i: u32| Vec3::from(mesh.positions[i as usize]);
            let middle = corners.iter().map(|&i| at(i)).sum::<Vec3>() / corners.len() as f32;
            let corners = corners
                .iter()
                .map(|&i| {
                    let i = i as usize;
                    let uv = mesh.uvs.get(i).copied().unwrap_or_default();
                    let colour = mesh.colors.get(i).copied().unwrap_or([1.0; 4]);
                    (
                        Vec3::from(mesh.positions[i]) - middle,
                        Vec3::from(mesh.normals.get(i).copied().unwrap_or([0.0, 1.0, 0.0])),
                        uv,
                        colour,
                    )
                })
                .collect();
            Shard { middle, corners }
        })
        .collect()
}

/// The highest of `shards`, `part` of them (0 to 1).
fn highest(mut shards: Vec<Shard>, part: f32) -> Vec<Shard> {
    let keep = (shards.len() as f32 * part).ceil() as usize;
    shards.sort_by(|a, b| b.middle.y.total_cmp(&a.middle.y));
    shards.truncate(keep);
    shards
}

/// How much of `was`, as drawn, a building's lost wood takes off it from the top (0 to 1), `now` what it is since: all
/// of it once it lies in ashes (`burnt`), none when it is taken apart, grows or goes some other way.
fn lost_part(was: &Building, now: Option<&Building>, burnt: bool) -> f32 {
    if was.dismantling || !was.flat || was.used == 0 {
        return 0.0;
    }
    match now {
        None if burnt => 1.0,
        Some(b) if b.kind == was.kind && !b.dismantling && b.used < was.used => {
            (was.used - b.used) as f32 / was.used as f32
        }
        _ => 0.0,
    }
}

/// A number in 0..1 from `seed`, the polygon `k` and which draw `salt` it is.
fn draw(seed: u32, k: usize, salt: u32) -> f32 {
    let mut h = seed ^ (k as u32).wrapping_mul(0x9E37_79B9) ^ salt.wrapping_mul(0x85EB_CA6B);
    h ^= h >> 16;
    h = h.wrapping_mul(0x7FEB_352D);
    h ^= h >> 15;
    h = h.wrapping_mul(0x846C_A68B);
    h ^= h >> 16;
    (h >> 8) as f32 / (1u32 << 24) as f32
}

fn between((low, span): (f32, f32), r: f32) -> f32 {
    low + span * r
}

/// The speed polygon `k` is thrown up at, and how long after the blast it lands.
fn landing(middle: Vec3, seed: u32, k: usize) -> (f32, f32) {
    let up = between(UP_SPEED, draw(seed, k, 3));
    let height = middle.y.max(0.0);
    (
        up,
        (up + (up * up + 2.0 * GRAVITY * height).sqrt()) / GRAVITY,
    )
}

/// When and where (the model's frame, flat) at most `SOUNDED` of the `shards` land, in time order.
fn landings(shards: &[Shard], seed: u32, spread: f32) -> Vec<(f32, Vec2)> {
    let step = shards.len().div_ceil(SOUNDED).max(1);
    let mut all: Vec<(f32, Vec2)> = shards
        .iter()
        .enumerate()
        .step_by(step)
        .map(|(k, s)| {
            let (_, t) = landing(s.middle, seed, k);
            (
                delay(seed, k, spread) + t,
                pose(s.middle, seed, k, t).0.xz(),
            )
        })
        .collect();
    all.sort_by(|a, b| a.0.total_cmp(&b.0));
    all
}

/// Where polygon `k` (its middle at `middle`) is `t` seconds after the blast, and how it is turned and scaled
/// about its middle: thrown out from the middle and up, spinning, until it lands, then gone (scale 0).
pub fn pose(middle: Vec3, seed: u32, k: usize, t: f32) -> (Vec3, Quat, f32) {
    let t = t.max(0.0);
    let flat = Vec2::new(middle.x, middle.z);
    let out = if flat.length() > 1e-3 {
        flat.normalize()
    } else {
        Vec2::from_angle(draw(seed, k, 0) * std::f32::consts::TAU)
    };
    let out = Vec2::from_angle((draw(seed, k, 1) - 0.5) * 0.8).rotate(out)
        * between(OUT_SPEED, draw(seed, k, 2));
    let (up, landing) = landing(middle, seed, k);
    let flying = t.min(landing);
    let at = middle
        + Vec3::new(
            out.x * flying,
            up * flying - 0.5 * GRAVITY * flying * flying,
            out.y * flying,
        );
    let axis = Vec3::new(
        draw(seed, k, 4) - 0.5,
        draw(seed, k, 5) - 0.5,
        draw(seed, k, 6) - 0.5,
    )
    .normalize_or(Vec3::X);
    let turn = Quat::from_axis_angle(axis, between(SPIN, draw(seed, k, 7)) * flying);
    let scale = if t < landing { 1.0 } else { 0.0 };
    (at, turn, scale)
}

/// How long after the start polygon `k` leaves, `spread` at most: until then it stands in its place.
fn delay(seed: u32, k: usize, spread: f32) -> f32 {
    spread * draw(seed, k, 8)
}

/// The polygons `t` seconds after the start, leaving over `spread` seconds, as one mesh's data.
pub fn blown(shards: &[Shard], seed: u32, spread: f32, t: f32) -> MeshData {
    let mut data = MeshData::default();
    for (k, s) in shards.iter().enumerate() {
        let (at, turn, scale) = pose(s.middle, seed, k, t - delay(seed, k, spread));
        for &(offset, normal, uv, colour) in &s.corners {
            data.indices.push(data.positions.len() as u32);
            data.positions.push((at + turn * offset * scale).into());
            data.normals.push((turn * normal).into());
            data.uvs.push(uv);
            data.colors.push(colour);
        }
    }
    data
}

/// The mesh asset's triangles, None without positions.
fn mesh_data(mesh: &Mesh) -> Option<MeshData> {
    let VertexAttributeValues::Float32x3(positions) = mesh.attribute(Mesh::ATTRIBUTE_POSITION)?
    else {
        return None;
    };
    let normals = match mesh.attribute(Mesh::ATTRIBUTE_NORMAL) {
        Some(VertexAttributeValues::Float32x3(n)) => n.clone(),
        _ => Vec::new(),
    };
    let uvs = match mesh.attribute(Mesh::ATTRIBUTE_UV_0) {
        Some(VertexAttributeValues::Float32x2(u)) => u.clone(),
        _ => Vec::new(),
    };
    let colors = match mesh.attribute(Mesh::ATTRIBUTE_COLOR) {
        Some(VertexAttributeValues::Float32x4(c)) => c.clone(),
        _ => Vec::new(),
    };
    let indices = match mesh.indices() {
        Some(Indices::U32(i)) => i.clone(),
        Some(Indices::U16(i)) => i.iter().map(|&i| i as u32).collect(),
        None => (0..positions.len() as u32).collect(),
    };
    (!indices.is_empty()).then(|| MeshData {
        positions: positions.clone(),
        normals,
        uvs,
        indices,
        colors,
    })
}

/// What a piece raises where it lands, and its sound: dust and a clatter, or a pale spray [ours: not the drowning's
/// splash] and a splash `at_sea`.
fn lands(at_sea: bool) -> (Look, SoundCue) {
    if at_sea {
        (Look::Mist, SoundCue::Splash)
    } else {
        (Look::Dust, SoundCue::DebrisLands)
    }
}

/// A drawn thing about to fly apart: its place, and its model as it stands there.
struct Blown {
    view: Entity,
    seed: u32,
    start: Tick,
    grounded: Grounded,
    tilted: Option<Tilted>,
    transform: Transform,
    scaled: Option<crate::object_scale::Scaled>,
    /// Its model may not be lit yet: parts with a plain material count too.
    plain: bool,
    /// Seconds over which its polygons leave one after the other; 0: all at once.
    spread: f32,
    /// How much of each part flies off, from the top (0 to 1).
    lost: f32,
}

type DrawnPart<'a, M> = (&'a Mesh3d, &'a MeshMaterial3d<M>);

/// Copies drawn things into explosions: their parts' polygons shattered, seen from both sides.
#[derive(bevy::ecs::system::SystemParam)]
struct Blaster<'w, 's> {
    commands: Commands<'w, 's>,
    clock: Res<'w, SimClock>,
    children: Query<'w, 's, &'static Children>,
    parents: Query<'w, 's, (&'static ChildOf, &'static Transform)>,
    shaded_parts: Query<'w, 's, DrawnPart<'static, ObjectMaterial>, Without<Flame>>,
    plain_parts: Query<'w, 's, DrawnPart<'static, StandardMaterial>, Without<Pieces>>,
    shaded: Res<'w, Assets<ObjectMaterial>>,
    meshes: ResMut<'w, Assets<Mesh>>,
    mats: ResMut<'w, Assets<StandardMaterial>>,
}

impl Blaster<'_, '_> {
    /// The mesh and material (before the objects' light) of `part`, if it is one of the model's; `plain`: one not lit
    /// yet counts too.
    fn part(&self, part: Entity, plain: bool) -> Option<(&Mesh3d, StandardMaterial)> {
        if let Ok((mesh, mat)) = self.shaded_parts.get(part) {
            return Some((mesh, self.shaded.get(&mat.0)?.base.clone()));
        }
        let (mesh, mat) = self.plain_parts.get(part).ok().filter(|_| plain)?;
        Some((mesh, self.mats.get(&mat.0)?.clone()))
    }

    /// The pose of `part` on its `view`.
    fn pose_on(&self, view: Entity, part: Entity) -> Transform {
        let mut pose = Transform::IDENTITY;
        let mut at = part;
        while at != view {
            let Ok((parent, t)) = self.parents.get(at) else {
                break;
            };
            pose = *t * pose;
            at = parent.parent();
        }
        pose
    }

    fn blow(&mut self, what: Blown) {
        let mut pieces = Vec::new();
        let mut whole: Vec<Shard> = Vec::new();
        for part in self.children.iter_descendants(what.view) {
            let Some((mesh, base)) = self.part(part, what.plain) else {
                continue;
            };
            let Some(data) = self.meshes.get(&mesh.0).and_then(mesh_data) else {
                continue;
            };
            let shards = shatter(&posed(data, self.pose_on(what.view, part)));
            let shards = highest(shards, what.lost);
            if shards.is_empty() {
                continue;
            }
            let mat = self.mats.add(StandardMaterial {
                cull_mode: None,
                double_sided: true,
                ..base
            });
            let mesh = self
                .meshes
                .add(to_mesh(blown(&shards, what.seed, what.spread, 0.0)));
            // The part with the most pieces stands for all of them.
            if shards.len() > whole.len() {
                whole = shards.clone();
            }
            pieces.push((
                Pieces {
                    shards,
                    mesh: mesh.clone(),
                },
                Mesh3d(mesh),
                MeshMaterial3d(mat),
                NoFrustumCulling,
            ));
        }
        let yaw = what
            .tilted
            .map_or(Quat::IDENTITY, |t| Quat::from_rotation_y(t.yaw.render()));
        let mut root = self.commands.spawn((
            Explosion {
                start: what.start,
                seed: what.seed,
                game: self.clock.game,
                spread: what.spread,
                landings: landings(&whole, what.seed, what.spread)
                    .into_iter()
                    .map(|(t, p)| {
                        let turned = yaw * (Vec3::new(p.x, 0.0, p.y) * what.transform.scale);
                        (t, what.grounded.at + GamePos::from_render(turned).xz())
                    })
                    .collect(),
                landed: 0,
            },
            what.grounded,
            what.transform,
            Visibility::Inherited,
        ));
        if let Some(tilted) = what.tilted {
            root.insert(tilted);
        }
        if let Some(scaled) = what.scaled {
            root.insert(scaled);
        }
        root.with_children(|r| {
            for p in pieces {
                r.spawn(p);
            }
        });
    }
}

/// `data`, a part standing at `pose` on its view.
fn posed(mut data: MeshData, pose: Transform) -> MeshData {
    for p in &mut data.positions {
        *p = pose.transform_point(Vec3::from(*p)).into();
    }
    for n in &mut data.normals {
        *n = (pose.rotation * Vec3::from(*n)).into();
    }
    data
}

/// Each exploded building's view copied into an explosion.
fn start_explosions(
    mut exploded: MessageReader<BuildingExploded>,
    views: Query<(
        Entity,
        &BuildingView,
        &Grounded,
        &Tilted,
        &Transform,
        Option<&crate::object_scale::Scaled>,
    )>,
    mut blaster: Blaster,
) {
    for e in exploded.read() {
        let Some((view, _, grounded, tilted, transform, scaled)) =
            views.iter().find(|v| v.1.0 == e.building)
        else {
            continue;
        };
        blaster.blow(Blown {
            view,
            seed: e.building.raw(),
            start: e.start,
            grounded: *grounded,
            tilted: Some(*tilted),
            transform: *transform,
            scaled: scaled.copied(),
            plain: false,
            spread: 0.0,
            lost: 1.0,
        });
    }
}

/// A building that lost wood since the last frame (blows, fire, a whirlwind, an earthquake) throws off what is no longer
/// drawn of it (rev/combat.md "Burning, flooding, attacks and moving ground": the faces of the stage lost [exe]; ours
/// the highest polygons, as a building is drawn by height).
fn lost_wood_flies(
    map: Res<CurrentMap>,
    now: Res<SimNow>,
    views: Query<(
        Entity,
        &BuildingView,
        &Grounded,
        &Tilted,
        &Transform,
        Option<&crate::object_scale::Scaled>,
    )>,
    mut before: Local<(u32, Vec<Building>)>,
    mut blaster: Blaster,
) {
    let map = &map.0;
    let same = |a: &Building, b: &Building| {
        (a.id, a.kind, a.used, a.flat, a.dismantling)
            == (b.id, b.kind, b.used, b.flat, b.dismantling)
    };
    let (game, was) = &mut *before;
    if *game == blaster.clock.game {
        if was.len() == map.buildings.len()
            && was.iter().zip(&map.buildings).all(|(a, b)| same(a, b))
        {
            return;
        }
        for b in was.iter() {
            let cells = b.walled_cells(map.terrain.size() as i32);
            let burnt = cells.iter().any(|&c| !map.ashes.buildable(c));
            let lost = lost_part(b, map.building(b.id), burnt);
            if lost <= 0.0 {
                continue;
            }
            let Some((view, _, grounded, tilted, transform, scaled)) =
                views.iter().find(|v| v.1.0 == b.id)
            else {
                continue;
            };
            blaster.blow(Blown {
                view,
                // Each piece lost flies its own way.
                seed: b.id.raw() ^ (b.used as u32) << 24,
                start: now.tick,
                grounded: *grounded,
                tilted: Some(*tilted),
                transform: *transform,
                scaled: scaled.copied(),
                plain: false,
                spread: 0.0,
                lost,
            });
        }
    }
    *game = blaster.clock.game;
    was.clone_from(&map.buildings);
}

/// A vehicle gone from the map since its view was last posed, a boat on land or a balloon at the top of its rise
/// (vehicles.md), flies apart as a building does (rev/vehicles.md: the same partial explosion [exe]).
fn vehicles_explode(
    map: Res<CurrentMap>,
    now: Res<SimNow>,
    views: Query<(
        Entity,
        &crate::views::ViewOf,
        &crate::vehicles::Drawn,
        &Grounded,
        &Transform,
        Option<&crate::object_scale::Scaled>,
    )>,
    mut blaster: Blaster,
) {
    for (view, of, drawn, grounded, transform, scaled) in &views {
        let gone = map.0.vehicles.iter().all(|(id, _)| id.raw() != of.id);
        // A boat that sank went under water.
        if !gone || drawn.sinking || of.game != blaster.clock.game {
            continue;
        }
        blaster.blow(Blown {
            view,
            seed: of.id,
            start: now.tick,
            grounded: *grounded,
            tilted: None,
            transform: *transform,
            scaled: scaled.copied(),
            plain: true,
            spread: 0.0,
            lost: 1.0,
        });
    }
}

/// An Angel of Death struck down breaks up where it flew (rev/angel-of-death.md "Angel of Death: end, kills, rivals,
/// buildings and flight constants", critical [exe]); one whose time is up goes whole.
fn angels_break_up(
    map: Res<CurrentMap>,
    now: Res<SimNow>,
    views: Query<(
        Entity,
        &crate::views::ViewOf,
        &crate::angel_of_death::Track,
        &Grounded,
        &Transform,
        Option<&crate::object_scale::Scaled>,
    )>,
    mut blaster: Blaster,
) {
    for (view, of, track, grounded, transform, scaled) in &views {
        let gone = map.0.units.iter().all(|u| u.id.raw() != of.id);
        if !gone || !track.shatters() || of.game != blaster.clock.game {
            continue;
        }
        blaster.blow(Blown {
            view,
            seed: of.id,
            start: now.tick,
            grounded: *grounded,
            tilted: None,
            transform: *transform,
            scaled: scaled.copied(),
            plain: true,
            spread: 0.0,
            lost: 1.0,
        });
    }
}

/// A totem breaking up under its statue angel (spells.md "Angel of Death") comes apart polygon by polygon over the
/// turns it takes, in any order [ours: the original's go by 3 stages of a twin model's faces], its own model out of sight
/// (`totems.rs`).
fn statues_break_up(
    map: Res<CurrentMap>,
    clock: Res<SimClock>,
    running: Query<&Explosion>,
    views: Query<(
        Entity,
        &crate::totems::TotemView,
        &Grounded,
        &Transform,
        Option<&crate::object_scale::Scaled>,
    )>,
    mut blaster: Blaster,
) {
    for (view, totem, grounded, transform, scaled) in &views {
        let Some(done) = map.0.breaking_up(totem.id) else {
            continue;
        };
        let seed = totem.id.raw();
        if running
            .iter()
            .any(|e| e.seed == seed && e.game == clock.game && e.spread > 0.0)
        {
            continue;
        }
        blaster.blow(Blown {
            view,
            seed,
            start: Tick::from_wire(map.0.now.to_wire().wrapping_sub(done)),
            grounded: *grounded,
            tilted: None,
            transform: *transform,
            scaled: scaled.copied(),
            plain: true,
            spread: SHATTER_TURNS as f32 * crate::sim_time::TICK_SECS,
            lost: 1.0,
        });
    }
}

/// Poses each explosion's polygons at the drawn moment, what `lands` says where one comes down; gone once over, or with its game.
fn fly(
    mut commands: Commands,
    now: Res<SimNow>,
    clock: Res<SimClock>,
    map: Res<CurrentMap>,
    mut explosions: Query<(Entity, &mut Explosion, &Children)>,
    pieces: Query<&Pieces>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut dust: MessageWriter<DustAt>,
    mut sounds: MessageWriter<PlaySound>,
) {
    for (e, mut explosion, children) in &mut explosions {
        let t = now.secs_since(explosion.start);
        if t > explosion.spread + DURATION || explosion.game != clock.game {
            commands.entity(e).despawn();
            continue;
        }
        while let Some(&(_, at)) = explosion
            .landings
            .get(explosion.landed)
            .filter(|(when, _)| *when <= t)
        {
            explosion.landed += 1;
            let cell = (at.x.floor() as i32, at.y.floor() as i32);
            let (look, sound) = lands(game_core::unit::is_sea(&map.0.terrain, cell));
            dust.write(DustAt {
                at,
                born: now.tick,
                look,
            });
            sounds.write(PlaySound::at(sound, at));
        }
        for p in pieces.iter_many(children).matched() {
            let data = blown(&p.shards, explosion.seed, explosion.spread, t);
            if let Some(mut mesh) = meshes.get_mut(&p.mesh) {
                mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, data.positions);
                mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, data.normals);
            }
        }
    }
}

/// The buildings sandbox's row blown up in a loop, by index; empty on any other map.
pub fn blast_row(map: &GameMap) -> Vec<usize> {
    if map.name != SANDBOX_BUILDINGS {
        return Vec::new();
    }
    let spots: Vec<_> = SANDBOX_BLASTS
        .iter()
        .enumerate()
        .map(|(i, &kind)| (kind, sandbox_blast_corner(i)))
        .collect();
    (0..map.buildings.len())
        .filter(|&i| {
            spots.contains(&(
                map.buildings[i].kind,
                (map.buildings[i].x, map.buildings[i].z),
            ))
        })
        .collect()
}

/// The sandbox loop: the row blown up (removed, its explosion drawn) once it has stood `STANDING`, built again
/// whole (new ids: each round flies its own way) once the explosion is over.
#[derive(Default)]
struct Round {
    game: u32,
    next: Option<Tick>,
    blown: Vec<Building>,
    since: Tick,
}

fn sandbox_loop(
    mut map: ResMut<CurrentMap>,
    now: Res<SimNow>,
    clock: Res<SimClock>,
    mut round: Local<Round>,
    mut exploded: MessageWriter<BuildingExploded>,
) {
    if round.game != clock.game {
        *round = Round {
            game: clock.game,
            ..default()
        };
    }
    if round.blown.is_empty() {
        let next = *round.next.get_or_insert(now.tick + STANDING);
        let row = blast_row(&map.0);
        if now.secs_since(next) < 0.0 || row.is_empty() {
            return;
        }
        round.blown = row.iter().map(|&i| map.0.buildings[i].clone()).collect();
        round.since = now.tick;
        for b in &round.blown {
            exploded.write(BuildingExploded {
                building: b.id,
                start: now.tick,
            });
        }
        let gone: Vec<BuildingId> = round.blown.iter().map(|b| b.id).collect();
        map.0.buildings.retain(|b| !gone.contains(&b.id));
    } else if now.secs_since(round.since) > DURATION {
        for b in std::mem::take(&mut round.blown) {
            map.0.add_building(b);
        }
        round.next = Some(now.tick + STANDING);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_piece_splashes_at_sea_and_clatters_on_land() {
        assert_eq!(lands(true), (Look::Mist, SoundCue::Splash));
        assert_eq!(lands(false), (Look::Dust, SoundCue::DebrisLands));
    }

    #[test]
    fn lost_wood_takes_its_part_off_the_top() {
        use game_core::building::BuildingKind;
        use game_core::tribes::TribeId;
        let hut = Building::new(BuildingKind::Hut { size: 1 }, TribeId::Red, 0, 0, 0);
        let mut hit = hut.clone();
        hit.used -= 1;
        assert_eq!(lost_part(&hut, Some(&hit), false), 1.0 / hut.used as f32);
        assert_eq!(lost_part(&hit, Some(&hut), false), 0.0, "repaired");
        assert_eq!(lost_part(&hut, None, true), 1.0, "destroyed");
        assert_eq!(lost_part(&hut, None, false), 0.0, "removed");
        hit.dismantling = true;
        assert_eq!(lost_part(&hut, Some(&hit), false), 0.0, "taken apart");

        let shards = shatter(&quad_and_triangle());
        let top = highest(shards.clone(), 0.5);
        assert_eq!(top.len(), 1);
        assert!(shards.iter().all(|s| s.middle.y <= top[0].middle.y));
        assert_eq!(highest(shards.clone(), 1.0).len(), shards.len());
    }

    fn quad_and_triangle() -> MeshData {
        let positions = vec![
            [0.0, 1.0, 0.0],
            [1.0, 1.0, 0.0],
            [1.0, 2.0, 0.0],
            [0.0, 2.0, 0.0],
            [3.0, 0.0, 0.0],
            [4.0, 0.0, 0.0],
            [3.0, 0.0, 1.0],
        ];
        MeshData {
            normals: vec![[0.0, 0.0, 1.0]; 7],
            uvs: vec![[0.0; 2]; 7],
            indices: vec![0, 1, 2, 0, 2, 3, 4, 5, 6],
            positions,
            colors: Vec::new(),
        }
    }

    #[test]
    fn the_sandbox_row_is_found_on_the_sandbox_only() {
        let map = GameMap::sandbox_buildings();
        let row = blast_row(&map);
        assert_eq!(
            row.iter()
                .map(|&i| map.buildings[i].kind)
                .collect::<Vec<_>>(),
            SANDBOX_BLASTS
        );
        assert!(
            row.iter()
                .all(|&i| map.buildings[i].stage() == game_core::building::Stage::Built)
        );
        assert!(blast_row(&GameMap::sandbox_units()).is_empty());
    }

    #[test]
    fn a_quad_flies_as_one_polygon() {
        let shards = shatter(&quad_and_triangle());
        assert_eq!(shards.len(), 2);
        assert_eq!(shards[0].corners.len(), 6, "both triangles of the quad");
        assert_eq!(shards[0].middle, Vec3::new(0.5, 1.5, 0.0));
        assert_eq!(shards[1].corners.len(), 3);
    }

    #[test]
    fn at_the_blast_the_building_is_whole() {
        let data = quad_and_triangle();
        let shards = shatter(&data);
        let whole = blown(&shards, 7, 0.0, 0.0);
        let mut corners: Vec<[i32; 3]> = whole
            .positions
            .iter()
            .map(|p| p.map(|c| (c * 1000.0).round() as i32))
            .collect();
        corners.sort_unstable();
        corners.dedup();
        let mut expected: Vec<[i32; 3]> = data
            .positions
            .iter()
            .map(|p| p.map(|c| (c * 1000.0).round() as i32))
            .collect();
        expected.sort_unstable();
        assert_eq!(corners, expected);
    }

    #[test]
    fn polygons_fly_out_and_up_and_are_gone_once_they_land() {
        let middle = Vec3::new(1.0, 1.0, 0.0);
        let (early, _, scale) = pose(middle, 3, 0, 0.1);
        assert!(
            early.x > middle.x && early.y > middle.y && scale == 1.0,
            "out and up: {early}"
        );
        let (landed, _, scale) = pose(middle, 3, 0, 2.0);
        assert!(
            landed.y.abs() < 1e-3 && scale == 0.0,
            "landed and gone: {landed}"
        );
        let falling = (1..200)
            .map(|k| k as f32 / 100.0)
            .take_while(|&t| pose(middle, 3, 0, t).2 > 0.0)
            .last()
            .unwrap();
        assert!(
            pose(middle, 3, 0, falling).0.y > 0.0,
            "drawn only while in the air"
        );
    }

    #[test]
    fn a_vehicle_s_pieces_start_from_its_hull_s_pose() {
        let up = Transform::from_xyz(0.0, 2.0, 0.0)
            .with_rotation(Quat::from_rotation_y(std::f32::consts::FRAC_PI_2));
        let data = MeshData {
            positions: vec![[1.0, 0.0, 0.0]],
            normals: vec![[1.0, 0.0, 0.0]],
            ..default()
        };
        let there = posed(data.clone(), up);
        let at = Vec3::from(there.positions[0]);
        assert!(at.distance(Vec3::new(0.0, 2.0, -1.0)) < 1e-5, "{at}");
        assert!(Vec3::from(there.normals[0]).distance(Vec3::NEG_Z) < 1e-5);
        assert_eq!(
            posed(data.clone(), Transform::IDENTITY).positions,
            data.positions
        );
    }

    #[test]
    fn a_thing_breaking_up_keeps_its_polygons_in_place_until_each_one_s_turn() {
        let shards = shatter(&quad_and_triangle());
        let whole = blown(&shards, 7, 0.0, 0.0).positions;
        assert_eq!(blown(&shards, 7, 1000.0, 0.0).positions, whole);
        assert_ne!(
            blown(&shards, 7, 8.0, 8.2).positions,
            whole,
            "all gone from it"
        );
        for k in 0..50 {
            assert!((0.0..=8.0).contains(&delay(7, k, 8.0)));
            assert_eq!(delay(7, k, 0.0), 0.0);
        }
    }

    #[test]
    fn some_pieces_are_heard_landing_in_time_order() {
        let shard = shatter(&quad_and_triangle())[0].clone();
        let many = vec![shard; 100];
        let all = landings(&many, 3, 0.0);
        assert!(all.len() <= SOUNDED && all.len() > SOUNDED / 2);
        assert!(all.is_sorted_by(|a, b| a.0 <= b.0));
        assert!(all.iter().all(|l| l.0 > 0.0 && l.0 < DURATION));
        assert!(landings(&[], 3, 0.0).is_empty());
    }

    #[test]
    fn each_building_and_polygon_its_own_throw() {
        let middle = Vec3::new(1.0, 1.0, 1.0);
        assert_eq!(
            pose(middle, 5, 2, 0.3),
            pose(middle, 5, 2, 0.3),
            "same seed, same pose"
        );
        assert_ne!(pose(middle, 5, 2, 0.3).0, pose(middle, 6, 2, 0.3).0);
        assert_ne!(pose(middle, 5, 2, 0.3).0, pose(middle, 5, 3, 0.3).0);
    }
}
