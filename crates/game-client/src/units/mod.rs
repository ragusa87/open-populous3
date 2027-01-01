//! Units on the map. Runs the simulation clock (`GameMap::tick` at `TICKS_PER_SECOND`), draws each
//! unit as a camera-facing sprite on the ground (its shadow under it, `shadow`), with a health bar
//! over the head of selected units.
//! Sprites are drawn pulled towards the camera along the eye-feet line (same picture on screen) so
//! the ground right around the feet never hides them.
//! Mouse selection and orders live in `selection`; Space looks at the player's shaman. The sprites
//! come from the original animations when allowed (`art`), else they are generated (`procedural`).

pub mod art;
pub mod atlas;
pub(crate) mod dust;
pub mod health_bar;
pub mod markers;
mod ours;
pub mod palette;
pub(crate) mod procedural;
pub mod selection;
mod shadow;
pub mod sheets;
pub mod sprite_material;
pub mod spy;
pub mod worship;

use crate::camera::{CameraRig, CurveParamsRes, GameCamera};
use crate::game_speed::GameSpeed;
use crate::grounded::{Grounded, render_pos};
use crate::sim_time::{SimNow, TICK_SECS};
use crate::world::{CurrentMap, LevelList, TerrainGlide, TerrainPatches};
use art::{Frame, Pose, frame_index};
use bevy::asset::RenderAssetUsages;
use bevy::image::ImageSampler;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use game_core::command::Command;
use game_core::schedule::Schedule;
use game_core::tribes::TribeId;
use game_core::unit::{Unit, UnitId, UnitKind};
pub use health_bar::HealthBars;
use pop3_format::WORLD_UNITS_PER_CELL;
use selection::Selection;
use sprite_material::UnitSpriteMaterial;
use std::collections::HashMap;

/// The local player's tribe.
pub const PLAYER: TribeId = TribeId::Blue;
/// Cells per sprite pixel: the ~34 px shaman stands about 0.39 cell tall, half a reincarnation
/// stone (400 units, 0.78 cell).
pub const PIXEL: f32 = 1.0 / 88.0;
/// Pixel-art frames drawn with `upload_frame`/`upload_frames` (markers, dust, wood, rocks) and the HUD's shaman are
/// uploaded upscaled (Scale2x twice) and filtered linearly instead of shown as blocks.
const UPSCALE_STEPS: usize = 2;
/// How far (cells) sprites are pulled towards the camera: ground rising less than this in front
/// of the feet does not cut them.
pub(crate) const PULL_TO_EYE: f32 = 0.6;
/// How far (cells) a unit up a lookout is pulled towards the camera, out of the tower's middle: short of the drum's
/// near rim, which covers its lower body (rev/camera.md "Draw order: faces and sprites, and a person up a tower").
pub const PERCH_PULL: f32 = 0.55;

/// The local player's commands, waiting for the tick they apply on (`game_core::schedule`). Input issues
/// them here, never to the map; `run_ticks` applies them. A new map starts a new schedule.
#[derive(Resource)]
pub struct GameSchedule(pub Schedule);

impl Default for GameSchedule {
    fn default() -> Self {
        GameSchedule(Schedule::single(PLAYER, game_core::time::Tick::ZERO))
    }
}

impl GameSchedule {
    pub fn issue(&mut self, command: Command) {
        self.0.issue(command);
    }
}

/// Tick times run at most per frame: past that a slow frame drops time instead of catching up.
const MAX_CATCH_UP: u32 = 4;

/// Fixed-step simulation clock, plus what the views need to draw between two ticks. It runs on the
/// real frame time (it drives the simulation); the world is drawn at `SimNow`, derived from the map's tick.
#[derive(Resource, Default)]
pub struct SimClock {
    acc: f32,
    /// Where each unit was before the last ticks run, to glide between them; sorted by id like `GameMap::units`.
    before: Vec<Before>,
    /// Who is being thrown by a shove and when that was first drawn (`ours::frame`), in `GameMap::units`' order.
    thrown: Vec<(UnitId, game_core::time::Tick)>,
    /// Ticks the last step ran (the game speed then), kept while paused: the drawn moment trails the map by
    /// one step (`SimNow::drawn`).
    step: u32,
    /// Ticks run this frame.
    pub ran: u32,
    /// Counts the games started (`new_game`): views of an earlier game are cleared (ids restart on a new map).
    pub game: u32,
}

impl SimClock {
    /// Ticks to run for a frame of `dt` seconds: whole tick times elapsed (at most `MAX_CATCH_UP`), each
    /// running `speed.ticks_per_step()` ticks. Paused, time stands still and nothing runs.
    pub fn steps_due(&mut self, dt: f32, speed: GameSpeed) -> u32 {
        let per_step = speed.ticks_per_step();
        self.ran = 0;
        if per_step == 0 {
            return 0;
        }
        self.acc += dt;
        let due = (self.acc / TICK_SECS) as u32;
        self.acc -= due as f32 * TICK_SECS;
        if due > MAX_CATCH_UP {
            self.acc = 0.0;
        }
        self.ran = due.min(MAX_CATCH_UP) * per_step;
        if self.ran > 0 {
            self.step = per_step;
        }
        self.ran
    }

    /// The ticks due could not all run (lockstep waiting for a peer): hold the picture at the last tick
    /// run instead of going back, and try again next frame.
    pub fn stalled(&mut self) {
        self.acc = TICK_SECS;
    }

    /// A new game: nothing to glide from, and the views of the last game go.
    pub fn new_game(&mut self) {
        *self = SimClock {
            game: self.game.wrapping_add(1),
            ..SimClock::default()
        };
    }

    /// The moment to draw the world at, the map being at `now`.
    pub fn now(&self, now: game_core::time::Tick) -> SimNow {
        SimNow::drawn(now, self.step.max(1), self.alpha())
    }

    /// Fraction of the current tick elapsed, 0..1.
    pub fn alpha(&self) -> f32 {
        (self.acc / TICK_SECS).clamp(0.0, 1.0)
    }

    /// Notes where every unit of `map` is, before ticks run.
    fn remember(&mut self, map: &game_core::map::GameMap) {
        self.before = map
            .units
            .iter()
            .map(|u| Before {
                id: u.id,
                at: (u.x, u.z),
                passing: crate::doorway::passing(u),
                height: u.motion.height.or_else(|| held_height(map, u)),
            })
            .collect();
    }

    /// Notes who is being thrown on `map`, `ran` ticks having just run: drawn from the moment before them on.
    fn note_thrown(&mut self, map: &game_core::map::GameMap, ran: u32) {
        let start = SimNow::drawn(map.now, ran, 0.0).tick;
        let thrown = map
            .units
            .iter()
            .filter(|u| ours::is_thrown(u))
            .map(|u| (u.id, self.thrown(u.id).unwrap_or(start)))
            .collect();
        self.thrown = thrown;
    }

    /// When `unit` began being thrown, if it is.
    fn thrown(&self, unit: UnitId) -> Option<game_core::time::Tick> {
        self.thrown.iter().find(|t| t.0 == unit).map(|t| t.1)
    }

    /// Where `unit` was before the last ticks; None for a unit new since.
    fn before(&self, unit: &Unit) -> Option<&Before> {
        self.before
            .binary_search_by_key(&unit.id, |b| b.id)
            .ok()
            .map(|k| &self.before[k])
    }

    /// Drawn position of `unit` in cells: between its previous and current tick position.
    pub fn cell_pos(&self, unit: &Unit) -> Vec2 {
        let prev = self.before(unit).map_or((unit.x, unit.z), |b| b.at);
        glide(prev, (unit.x, unit.z), self.alpha())
    }

    /// Where `unit` is drawn (cells), going through its building's door as the model has it, and whether the walls hide
    /// it by then (`doorway::through`). Just out of the door, it still glides from inside.
    pub fn door_pos(
        &self,
        unit: &Unit,
        map: &game_core::map::GameMap,
        doorways: &crate::doorway::Doorways,
    ) -> (Vec2, bool) {
        let was = || {
            self.before(unit)
                .filter(|b| !jumped(b.at, (unit.x, unit.z)))
                .and_then(|b| b.passing)
        };
        let building = crate::doorway::passing(unit).or_else(was);
        crate::doorway::through(map, doorways, building, unit, self.cell_pos(unit))
    }

    /// Drawn height above the ground of `unit`, grabbed by an Angel of Death, in render units: its captor's
    /// flight height glided like the captor's own body (`carried`).
    pub fn held_lift(
        &self,
        unit: &Unit,
        map: &game_core::map::GameMap,
        height_scale: f32,
    ) -> Option<f32> {
        let now = held_height(map, unit)?;
        let ground = map
            .terrain
            .height_at(unit.x as u32, unit.z as u32, WORLD_UNITS_PER_CELL);
        let prev = self.before(unit).and_then(|b| b.height).unwrap_or(now);
        Some(drawn_lift(
            Some(prev),
            Some(now),
            ground,
            self.alpha(),
            height_scale,
        ))
    }

    /// Drawn height above the ground of `unit` in cells (see `drawn_lift`).
    pub fn lift(
        &self,
        unit: &Unit,
        terrain: &game_core::terrain::Heightmap,
        height_scale: f32,
    ) -> f32 {
        let ground = terrain.height_at(unit.x as u32, unit.z as u32, WORLD_UNITS_PER_CELL);
        let prev = match self.before(unit) {
            Some(b) if !jumped(b.at, (unit.x, unit.z)) => b.height,
            _ => unit.motion.height,
        };
        drawn_lift(prev, unit.motion.height, ground, self.alpha(), height_scale)
    }
}

/// A unit before the last ticks: its id, position and height off the ground (`Motion::height`, or its captor's).
#[derive(Clone, Copy, Debug)]
struct Before {
    id: UnitId,
    at: (u16, u16),
    /// The building it was going through the door of.
    passing: Option<game_core::building::BuildingId>,
    height: Option<i32>,
}

/// Where the player's shaman is drawn, in cells.
pub fn player_shaman_cell(map: &game_core::map::GameMap, clock: &SimClock) -> Option<Vec2> {
    map.units
        .iter()
        .enumerate()
        .find(|(_, u)| u.owner == PLAYER)
        .map(|(_, u)| clock.cell_pos(u))
}

/// Moved more than a cell along an axis in one tick (teleport, reincarnation): drawn there at once.
fn jumped(a: (u16, u16), b: (u16, u16)) -> bool {
    let far =
        |a: u16, b: u16| game_core::unit::torus_delta(a, b).unsigned_abs() > WORLD_UNITS_PER_CELL;
    far(a.0, b.0) || far(a.1, b.1)
}

/// Position `alpha` of the way from `a` to `b` (world units, shortest way around the torus), in
/// cells. Jumps of more than a cell in one tick (teleport, reincarnation) are not glided: at `b`.
pub fn glide(a: (u16, u16), b: (u16, u16), alpha: f32) -> Vec2 {
    let alpha = if jumped(a, b) { 1.0 } else { alpha };
    let lerp = |a: u16, b: u16| {
        let d = game_core::unit::torus_delta(a, b) as f32;
        (a as f32 + d * alpha).rem_euclid(65536.0) / WORLD_UNITS_PER_CELL as f32
    };
    Vec2::new(lerp(a.0, b.0), lerp(a.1, b.1))
}

/// Map position in cells to world units (wraps).
pub fn world_units(cell: Vec2) -> (u16, u16) {
    let w = |c: f32| (c * WORLD_UNITS_PER_CELL as f32).rem_euclid(65536.0) as u32 as u16;
    (w(cell.x), w(cell.y))
}

/// Health bar colour: green when full, through yellow, to red.
pub fn health_color(fraction: f32) -> Color {
    let f = fraction.clamp(0.0, 1.0);
    Color::srgb((2.0 - 2.0 * f).min(1.0), (2.0 * f).min(1.0), 0.1)
}

/// A drawable frame: its quad anchored at the feet and its material.
#[derive(Clone)]
pub struct FrameAsset {
    pub mesh: Handle<Mesh>,
    pub material: Handle<StandardMaterial>,
}

/// A drawable unit frame: its quad (feet at the local origin), its kind and tribe's material, its size in base
/// pixels.
#[derive(Clone)]
pub struct UnitFrame {
    pub mesh: Handle<Mesh>,
    pub material: Handle<UnitSpriteMaterial>,
    pub size: Vec2,
    /// The player's shaman only: the frame as a plain RGBA image, for the HUD.
    pub portrait: Option<Portrait>,
}

/// A frame in an RGBA image (`ImageNode::rect`), size and feet in base pixels.
#[derive(Clone)]
pub struct Portrait {
    pub image: Handle<Image>,
    pub rect: Rect,
    pub size: Vec2,
    pub origin: Vec2,
}

/// Every kind's and tribe's frames, uploaded once: `kinds[kind][tribe][pose][dir][frame]`, kinds in
/// `UnitKind::ALL` order.
#[derive(Resource, Default)]
pub struct UnitSprites {
    kinds: Vec<Vec<Vec<Vec<Vec<UnitFrame>>>>>,
    /// Which kinds are drawn from our own sheets (`PreparedKind::ours`), in the same order.
    ours: Vec<bool>,
}

/// Whether nobody else stands idle in the unit's cell, its shared standing place.
fn stands_alone(map: &game_core::map::GameMap, u: &Unit) -> bool {
    !map.units.iter().any(|o| {
        o.id != u.id
            && o.cell() == u.cell()
            && o.is_alive()
            && o.inside.is_none()
            && o.aboard.is_none()
            && o.action == game_core::unit::Action::Idle
    })
}

impl UnitSprites {
    /// The frame showing `unit` from a camera at `yaw`; praying towards `worship` when it
    /// worships its shaman (`worship::worship_facing`).
    /// `aboard`: the vehicle it is on; not under way, its pedalling holds its first frame.
    /// `alone`: nobody else stands in its place (`stands_alone`), or no room for push-ups (rev/preach.md "Sermon and
    /// wildmen timings").
    /// `celebrating`: the match has ended and this unit is on the winning side (`GameMap::on_winning_side`) — an
    /// otherwise-idle unit cheers: our own art's `Pose::Victory` (`ours::pose`), and with the original's, where no real
    /// "happy" pose is traced, arms up (`Pose::Stranded`) under its `victory_bounce`. A unit mid-action keeps its own
    /// pose unchanged. The shaman has no Stranded art there; she gets her own cast pose instead (the
    /// closest thing to "excited" she has) — forced with no `Action::Casting` under it, so `frame_index` loops it
    /// by time instead of a one-shot countdown, same as Stranded already does for everyone else.
    pub fn frame_for(
        &self,
        unit: &Unit,
        worship: Option<u8>,
        aboard: Option<&game_core::vehicle::Vehicle>,
        yaw: f32,
        clock: &SimClock,
        now: SimNow,
        celebrating: bool,
        danced: Option<u8>,
        alone: impl Fn(&Unit) -> bool,
    ) -> Option<&UnitFrame> {
        let shown = unit.shown_kind(PLAYER);
        let (mut pose, facing) = worship
            .map_or((art::pose_of(unit, shown, now.tick), unit.facing), |f| {
                (Pose::Pray, f)
            });
        if pose == Pose::Pushup && !alone(unit) {
            pose = Pose::Idle;
        }
        let dance = art::dance_frame(shown, unit.carrying > 0, danced);
        if dance.is_some() {
            pose = Pose::Jump;
        }
        let ours = self.ours(shown);
        if ours {
            pose = ours::pose(pose, unit, celebrating, aboard.map(|v| v.kind));
        } else if celebrating && matches!(pose, Pose::Idle | Pose::CarryIdle) {
            pose = match shown {
                UnitKind::Shaman => Pose::Cast,
                _ => Pose::Stranded,
            };
        }
        // The art it is drawn from, its timing staying the shown kind's.
        let drawn = if ours {
            ours::look(unit, shown, pose)
        } else {
            shown
        };
        let kind = UnitKind::ALL.iter().position(|&k| k == drawn)?;
        // Wildmen have no tribe (`Owner::Wild`): one look for all. A disguised spy wears the look the player sees.
        let tribe = unit
            .shown_owner(now.tick)
            .tribe()
            .map_or(0, TribeId::as_usize);
        let frames = self.kinds.get(kind)?.get(tribe)?.get(pose as usize)?.get(
            if unit.action == game_core::unit::Action::Tumbling && unit.motion.airborne() {
                art::spun_dir(facing, now.tick, yaw)
            } else {
                art::shown_dir(shown, &unit.action, facing, yaw)
            },
        )?;
        let bored = matches!(pose, Pose::Scratch | Pose::Pushup)
            .then(|| art::bored(shown, unit.id, now.tick))
            .flatten();
        let kneeling = worship.and_then(|_| worship::kneeling_for(unit, now.tick));
        let frame = match bored {
            Some(b) => b.frame(shown).min(frames.len().saturating_sub(1)),
            None if let Some(turns) = kneeling => {
                worship::prayer_frame(frames.len(), turns, unit.id.raw())
            }
            None if let (Pose::Hammer, game_core::unit::Action::Building { left }) =
                (pose, unit.action) =>
            {
                art::hammer_frame(
                    frames.len(),
                    art::hammer_turn(left.done().get(), unit.id.raw()),
                )
            }
            None if let Some(frame) = dance => frame.min(frames.len().saturating_sub(1)),
            None if matches!(pose, Pose::Pedal | Pose::PedalBack)
                && !aboard.is_some_and(crate::vehicles::under_way) =>
            {
                0
            }
            None if ours
                && let Some(frame) = ours::frame(
                    pose,
                    frames.len(),
                    unit,
                    clock.thrown(unit.id),
                    now,
                    clock.alpha(),
                ) =>
            {
                frame
            }
            None => frame_index(pose, frames.len(), &unit.action, now, clock.alpha()),
        };
        frames.get(frame)
    }

    /// Whether `kind` is drawn from our own sheets, with their own poses and timing (`ours`).
    fn ours(&self, kind: UnitKind) -> bool {
        UnitKind::ALL
            .iter()
            .position(|&k| k == kind)
            .is_some_and(|i| self.ours.get(i) == Some(&true))
    }
}

/// Quad in the sprite's rectangle (base pixels), feet at the local origin, facing +Z, `uv`
/// (`[u_min, v_min, u_max, v_max]`) picking its sub-rect of a shared texture (a whole-texture frame
/// passes `[0, 0, 1, 1]`, see `sprite_quad`).
pub fn sprite_quad_uv(size: Vec2, origin: Vec2, uv: [f32; 4]) -> Mesh {
    let (l, r) = (-origin.x * PIXEL, (size.x - origin.x) * PIXEL);
    let (t, b) = (origin.y * PIXEL, (origin.y - size.y) * PIXEL);
    let [u0, v0, u1, v1] = uv;
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(
        Mesh::ATTRIBUTE_POSITION,
        vec![[l, t, 0.0], [r, t, 0.0], [r, b, 0.0], [l, b, 0.0]],
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 0.0, 1.0]; 4])
    .with_inserted_attribute(
        Mesh::ATTRIBUTE_UV_0,
        vec![[u0, v0], [u1, v0], [u1, v1], [u0, v1]],
    )
    .with_inserted_indices(Indices::U32(vec![0, 2, 1, 0, 3, 2]))
}

/// Quad in the sprite's rectangle (base pixels), feet at the local origin, facing +Z, the whole texture as UV.
pub fn sprite_quad(size: Vec2, origin: Vec2) -> Mesh {
    sprite_quad_uv(size, origin, [0.0, 0.0, 1.0, 1.0])
}

/// Mouse selection and orders to units: spell aiming runs after it (it may put the spell away).
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct UnitInput;

/// The simulation's ticks for this frame (`SimClock::ran`): what follows the map's time runs after it.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct SimStep;

/// Unit sprites take this frame's picture: halos and overlays drawn from them come after.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct UnitViews;

pub struct UnitsPlugin;

impl Plugin for UnitsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<SimClock>()
            .init_resource::<SimNow>()
            .init_resource::<GameSchedule>()
            .init_resource::<UnitSprites>()
            .init_resource::<GhostMaterials>()
            .add_plugins(sprite_material::UnitSpriteMaterialPlugin)
            .add_plugins((
                selection::SelectionPlugin,
                dust::DustPlugin,
                shadow::ShadowPlugin,
                markers::MarkersPlugin,
                health_bar::HealthBarPlugin,
            ))
            .add_plugins(crate::boot::BootJobPlugin::<UnitSpritesJob>::default())
            .add_systems(
                Update,
                (
                    (
                        selection::select_and_order.in_set(UnitInput),
                        look_at_shaman,
                    )
                        .run_if(not(crate::input_lock::input_locked)),
                    run_ticks.in_set(SimStep),
                    sync_unit_views,
                    animate_views.in_set(UnitViews),
                )
                    .chain()
                    .in_set(crate::menu::Gameplay),
            )
            .add_systems(
                PostUpdate,
                pull_to_eye
                    .after(crate::grounded::place_grounded)
                    .before(TransformSystems::Propagate),
            );
    }
}

/// The unit sprites, made at boot (`boot::BootJob`): each kind's art from the original files when allowed, else the
/// open-source sheets, else generated figures, every frame prepared off the main thread, then uploaded.
pub struct UnitSpritesJob;

/// Where the unit art comes from.
pub struct UnitArtSource {
    original: Option<std::path::PathBuf>,
}

/// Every kind's frames as colour indices packed into atlases with their colour tables (`prepare_kind`), in
/// `UnitKind::ALL` order: all the pixel work, done on the boot job's thread, so installing only registers assets.
pub type PreparedKinds = Vec<PreparedKind>;

impl crate::boot::BootJob for UnitSpritesJob {
    const LABEL: &'static str = "loading-sprites";
    type Input = UnitArtSource;
    type Output = PreparedKinds;

    fn input(world: &World) -> UnitArtSource {
        let levels = world.resource::<LevelList>();
        UnitArtSource {
            original: levels.original_art.then(|| levels.data_dir.clone()),
        }
    }

    fn steps(_: &UnitArtSource) -> u32 {
        1 + 2 * UnitKind::ALL.len() as u32
    }

    fn run(source: UnitArtSource, progress: crate::boot::Progress) -> PreparedKinds {
        let originals = source.original.and_then(|dir| {
            art::Originals::load(&dir)
                .map_err(|e| warn!("original unit sprites: {e}"))
                .ok()
        });
        progress.step();
        let arts = UnitKind::ALL
            .iter()
            .map(|&kind| {
                let original = originals.as_ref().and_then(|o| {
                    o.art(kind)
                        .map_err(|e| warn!("original {kind:?} sprites: {e}"))
                        .ok()
                });
                let sheets = match original {
                    Some(_) => None,
                    None => sheets::sheet_art(kind),
                };
                let ours = sheets.is_some();
                let tribes = original.or(sheets).unwrap_or_else(|| {
                    info!("{kind:?}: generated sprites");
                    art::generated_art(kind)
                });
                progress.step();
                KindArt { kind, tribes, ours }
            })
            .collect();
        prepare_kinds(arts, &progress)
    }

    /// One kind per frame.
    fn install_steps(kinds: &PreparedKinds) -> u32 {
        kinds.len() as u32
    }

    fn install_step(
        mut kinds: PreparedKinds,
        world: &mut World,
    ) -> crate::boot::InstallProgress<PreparedKinds> {
        if kinds.is_empty() {
            return crate::boot::InstallProgress::Done;
        }
        let kind = kinds.remove(0);
        let ours = kind.ours;
        world.resource_scope(|world, mut images: Mut<Assets<Image>>| {
            world.resource_scope(|world, mut meshes: Mut<Assets<Mesh>>| {
                world.resource_scope(|world, mut mats: Mut<Assets<UnitSpriteMaterial>>| {
                    let tribes = upload_kind(kind, &mut images, &mut meshes, &mut mats);
                    let mut sprites = world.resource_mut::<UnitSprites>();
                    sprites.kinds.push(tribes);
                    sprites.ours.push(ours);
                });
            });
        });
        if kinds.is_empty() {
            crate::boot::InstallProgress::Done
        } else {
            crate::boot::InstallProgress::More(kinds)
        }
    }
}

/// One kind's art, every tribe's, and whether it is our own sheets.
struct KindArt {
    kind: UnitKind,
    tribes: Vec<art::TribeArt>,
    ours: bool,
}

/// Prepares every kind on its own thread: they share nothing. A `progress` step per kind done; the result keeps
/// `arts`' order.
fn prepare_kinds(arts: Vec<KindArt>, progress: &crate::boot::Progress) -> PreparedKinds {
    std::thread::scope(|s| {
        let running: Vec<_> = arts
            .into_iter()
            .map(|art| {
                s.spawn(move || {
                    let prepared = PreparedKind {
                        ours: art.ours,
                        ..prepare_kind(art.kind, &art.tribes)
                    };
                    progress.step();
                    prepared
                })
            })
            .collect();
        running
            .into_iter()
            .map(|t| t.join().expect("unit sprite preparation panicked"))
            .collect()
    })
}

/// One kind's sprites ready to upload: its index atlases, at most one per tribe (`palette::palettize`), and the
/// player's shaman as RGBA for the HUD.
pub struct PreparedKind {
    arts: Vec<PreparedArt>,
    portrait: Option<PreparedPortrait>,
    /// From our own sheets, not the original's files nor generated.
    ours: bool,
}

/// One index atlas, its colour table (`rows` rows per tribe, in `tribes` order) and where each frame is.
struct PreparedArt {
    atlas: palette::IndexAtlas,
    colours: Vec<u8>,
    rows: usize,
    tribes: Vec<usize>,
    /// Every frame is pixel art (scale 1): upscaled in the shader.
    pixel_art: bool,
    /// `[pose][dir][frame]`.
    frames: Vec<Vec<Vec<PreparedUnitFrame>>>,
}

struct PreparedUnitFrame {
    uv: [f32; 4],
    size: Vec2,
    origin: Vec2,
    /// Drawn blended, per tribe in `PreparedArt::tribes` order.
    blended: Vec<bool>,
}

struct PreparedPortrait {
    atlas: atlas::Atlas,
    /// `[pose][dir][frame]`: where in `atlas`, size and feet in base pixels.
    frames: Vec<Vec<Vec<(atlas::AtlasRect, Vec2, Vec2)>>>,
}

fn prepare_kind(kind: UnitKind, tribes: &[art::TribeArt]) -> PreparedKind {
    let arts = palette::palettize(tribes)
        .into_iter()
        .map(prepare_art)
        .collect();
    let portrait = (kind == UnitKind::Shaman)
        .then(|| tribes.get(PLAYER.as_usize()))
        .flatten()
        .map(prepare_portrait);
    PreparedKind {
        arts,
        portrait,
        ours: false,
    }
}

fn prepare_art(art: palette::IndexedArt) -> PreparedArt {
    let atlas = palette::build_index_atlas(&art, sprite_material::ATLAS_PAD);
    let tables: Vec<&[[u8; 4]]> = art.tables.iter().map(|(_, t)| t.as_slice()).collect();
    let (colours, rows) = sprite_material::colour_table(&tables);
    let mut rects = atlas.rects.iter();
    let frames = art
        .poses
        .iter()
        .map(|dirs| {
            dirs.iter()
                .map(|fs| {
                    fs.iter()
                        .map(|f| {
                            let rect = rects.next().expect("a rect per frame");
                            let s = f.scale as f32;
                            PreparedUnitFrame {
                                uv: rect.uv(atlas.width, atlas.height),
                                size: Vec2::new(f.width as f32, f.height as f32) / s,
                                origin: Vec2::new(f.origin.0 as f32, f.origin.1 as f32) / s,
                                blended: tables
                                    .iter()
                                    .map(|t| sprite_material::shows_partial_alpha(&f.index, t))
                                    .collect(),
                            }
                        })
                        .collect()
                })
                .collect()
        })
        .collect();
    let pixel_art = art.frames().all(|f| f.scale == 1);
    PreparedArt {
        atlas,
        colours,
        rows,
        tribes: art.tables.iter().map(|(t, _)| *t).collect(),
        pixel_art,
        frames,
    }
}

fn prepare_portrait(art: &art::TribeArt) -> PreparedPortrait {
    let prepared: Vec<Vec<Vec<PreparedFrame>>> = art
        .poses
        .iter()
        .map(|dirs| {
            dirs.iter()
                .map(|fs| fs.iter().map(prepare_frame).collect())
                .collect()
        })
        .collect();
    let pixels: Vec<Frame> = prepared
        .iter()
        .flatten()
        .flatten()
        .map(|p| p.pixels.clone())
        .collect();
    let atlas = atlas::build_atlas(&pixels, 0);
    let mut rects = atlas.rects.iter();
    let frames = prepared
        .iter()
        .map(|dirs| {
            dirs.iter()
                .map(|fs| {
                    fs.iter()
                        .map(|p| (*rects.next().expect("a rect per frame"), p.size, p.origin))
                        .collect()
                })
                .collect()
        })
        .collect();
    PreparedPortrait { atlas, frames }
}

/// The main-thread half: one kind's textures, a mesh per frame and two materials per tribe (cut out, blended)
/// sharing them, so a crowd of a kind and tribe batches. `[tribe][pose][dir][frame]`.
fn upload_kind(
    kind: PreparedKind,
    images: &mut Assets<Image>,
    meshes: &mut Assets<Mesh>,
    mats: &mut Assets<UnitSpriteMaterial>,
) -> Vec<Vec<Vec<Vec<UnitFrame>>>> {
    let portraits = kind.portrait.map(|p| {
        let (width, height) = (p.atlas.width, p.atlas.height);
        let mut image = Image::new(
            Extent3d {
                width: width as u32,
                height: height as u32,
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            p.atlas.rgba,
            TextureFormat::Rgba8UnormSrgb,
            RenderAssetUsages::RENDER_WORLD,
        );
        image.sampler = ImageSampler::linear();
        let image = images.add(image);
        let at = |r: &atlas::AtlasRect| {
            Rect::new(
                r.x as f32,
                r.y as f32,
                (r.x + r.width) as f32,
                (r.y + r.height) as f32,
            )
        };
        p.frames
            .iter()
            .map(|dirs| {
                dirs.iter()
                    .map(|fs| {
                        fs.iter()
                            .map(|(r, size, origin)| Portrait {
                                image: image.clone(),
                                rect: at(r),
                                size: *size,
                                origin: *origin,
                            })
                            .collect::<Vec<_>>()
                    })
                    .collect::<Vec<_>>()
            })
            .collect::<Vec<_>>()
    });
    let mut tribes: Vec<Vec<Vec<Vec<UnitFrame>>>> = Vec::new();
    for art in kind.arts {
        let index = images.add(sprite_material::index_image(art.atlas));
        let colours = images.add(sprite_material::colour_image(art.colours));
        let quads: Vec<Vec<Vec<Handle<Mesh>>>> = art
            .frames
            .iter()
            .map(|dirs| {
                dirs.iter()
                    .map(|fs| {
                        fs.iter()
                            .map(|f| meshes.add(sprite_quad_uv(f.size, f.origin, f.uv)))
                            .collect()
                    })
                    .collect()
            })
            .collect();
        for (slot, &tribe) in art.tribes.iter().enumerate() {
            let looks = [false, true].map(|blend| {
                mats.add(UnitSpriteMaterial::sprite(
                    index.clone(),
                    colours.clone(),
                    slot * art.rows,
                    blend,
                    art.pixel_art,
                ))
            });
            let portrait = |p: usize, d: usize, i: usize| {
                (tribe == PLAYER.as_usize())
                    .then(|| portraits.as_ref()?.get(p)?.get(d)?.get(i).cloned())
                    .flatten()
            };
            let frames = art
                .frames
                .iter()
                .enumerate()
                .map(|(p, dirs)| {
                    dirs.iter()
                        .enumerate()
                        .map(|(d, fs)| {
                            fs.iter()
                                .enumerate()
                                .map(|(i, f)| UnitFrame {
                                    mesh: quads[p][d][i].clone(),
                                    material: looks[f.blended[slot] as usize].clone(),
                                    size: f.size,
                                    portrait: portrait(p, d, i),
                                })
                                .collect()
                        })
                        .collect()
                })
                .collect();
            if tribes.len() <= tribe {
                tribes.resize_with(tribe + 1, Vec::new);
            }
            tribes[tribe] = frames;
        }
    }
    tribes
}

/// A frame ready to upload: upscaled and edge-bled (`prepare_frame`, the only way to make one), with its quad's size
/// and feet in base pixels and whether it is drawn blended.
pub struct PreparedFrame {
    pixels: Frame,
    size: Vec2,
    origin: Vec2,
    blended: bool,
}

/// The CPU half of an upload: pixel art (scale 1) upscaled with Scale2x, edges bled so linear filtering does not
/// darken them; blended when the frame has see-through pixels (alpha sprites, `art::alpha_picture_frame`).
pub fn prepare_frame(f: &Frame) -> PreparedFrame {
    let blended = art::has_partial_alpha(f);
    let steps = if f.scale == 1 { UPSCALE_STEPS } else { 0 };
    let mut big = (0..steps).fold(f.clone(), |g, _| art::scale2x(&g));
    art::bleed_edges(&mut big);
    let s = f.scale as f32;
    PreparedFrame {
        pixels: big,
        size: Vec2::new(f.width as f32, f.height as f32) / s,
        origin: Vec2::new(f.origin.0 as f32, f.origin.1 as f32) / s,
        blended,
    }
}

/// The GPU half: the image, an unlit quad anchored at the feet, cut out or blended.
pub fn upload_prepared(
    p: PreparedFrame,
    images: &mut Assets<Image>,
    meshes: &mut Assets<Mesh>,
    mats: &mut Assets<StandardMaterial>,
) -> FrameAsset {
    let mut image = Image::new(
        Extent3d {
            width: p.pixels.width as u32,
            height: p.pixels.height as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        p.pixels.rgba,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    );
    image.sampler = ImageSampler::linear();
    let image = images.add(image);
    let material = mats.add(StandardMaterial {
        base_color_texture: Some(image.clone()),
        alpha_mode: if p.blended {
            AlphaMode::Blend
        } else {
            AlphaMode::Mask(0.5)
        },
        unlit: true,
        cull_mode: None,
        double_sided: true,
        ..default()
    });
    FrameAsset {
        mesh: meshes.add(sprite_quad(p.size, p.origin)),
        material,
    }
}

/// Prepares and uploads a frame at once (`prepare_frame`, `upload_prepared`).
pub fn upload_frame(
    f: &Frame,
    images: &mut Assets<Image>,
    meshes: &mut Assets<Mesh>,
    mats: &mut Assets<StandardMaterial>,
) -> FrameAsset {
    upload_prepared(prepare_frame(f), images, meshes, mats)
}

/// Packs and uploads a flat list of frames sharing at most two atlases (opaque/blended, same split as
/// `pack_tribe_atlases`/`upload_tribe_atlases`) instead of one image+material per frame - for a small
/// one-off sprite set with no (pose, direction) nesting to key by (status markers, the dust cloud, the
/// volcano rock sprite). docs/todo/performance.md "Unit sprites": "the same for markers, dust and wood" - `wood.rs`'s own
/// single frame has nothing to batch against, so it stays on plain `upload_frame`.
pub fn upload_frames(
    frames: &[Frame],
    images: &mut Assets<Image>,
    meshes: &mut Assets<Mesh>,
    mats: &mut Assets<StandardMaterial>,
) -> Vec<FrameAsset> {
    let prepared: Vec<PreparedFrame> = frames.iter().map(prepare_frame).collect();
    let mut assets: Vec<Option<FrameAsset>> = (0..prepared.len()).map(|_| None).collect();
    let (blended, opaque): (Vec<_>, Vec<_>) = prepared
        .into_iter()
        .enumerate()
        .partition(|(_, pf)| pf.blended);
    for (alpha_mode, group) in [(AlphaMode::Mask(0.5), opaque), (AlphaMode::Blend, blended)] {
        if group.is_empty() {
            continue;
        }
        let pixel_frames: Vec<Frame> = group.iter().map(|(_, pf)| pf.pixels.clone()).collect();
        let packed = atlas::build_atlas(&pixel_frames, 0);
        let mut image = Image::new(
            Extent3d {
                width: packed.width as u32,
                height: packed.height as u32,
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            packed.rgba,
            TextureFormat::Rgba8UnormSrgb,
            RenderAssetUsages::default(),
        );
        image.sampler = ImageSampler::linear();
        let image = images.add(image);
        let material = mats.add(StandardMaterial {
            base_color_texture: Some(image.clone()),
            alpha_mode,
            unlit: true,
            cull_mode: None,
            double_sided: true,
            ..default()
        });
        for ((idx, pf), rect) in group.into_iter().zip(packed.rects.iter()) {
            let mesh = meshes.add(sprite_quad_uv(
                pf.size,
                pf.origin,
                rect.uv(packed.width, packed.height),
            ));
            assets[idx] = Some(FrameAsset {
                mesh,
                material: material.clone(),
            });
        }
    }
    assets
        .into_iter()
        .map(|a| a.expect("every frame placed by its blended bucket"))
        .collect()
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn run_ticks(
    time: Res<Time>,
    speed: Res<GameSpeed>,
    mut clock: ResMut<SimClock>,
    mut schedule: ResMut<GameSchedule>,
    mut map: ResMut<CurrentMap>,
    mut patches: ResMut<TerrainPatches>,
    mut glide: ResMut<TerrainGlide>,
    mut drawn: ResMut<SimNow>,
) {
    // An open message holds the turn like a pause: the clock stands still too, or the units would keep gliding
    // over their last step again every tick time.
    if map.0.messages.holds_turn() {
        for command in schedule
            .0
            .take_held(game_core::command::Command::while_held)
        {
            map.0.apply(&command);
        }
        clock.ran = 0;
        return;
    }
    let due = clock.steps_due(time.delta_secs(), *speed);
    let (mut levelled, mut ran) = (Vec::new(), 0);
    if due > 0 {
        let map = &mut map.bypass_change_detection().0;
        clock.remember(map);
        glide.prev = Some(map.terrain.clone());
        while ran < due {
            let now = map.now;
            schedule.0.close_local(now);
            if !schedule.0.ready(now) {
                break;
            }
            let commands = schedule.0.take(now);
            levelled.extend(map.step(&commands));
            ran += 1;
        }
    }
    clock.ran = ran;
    if ran > 0 {
        clock.note_thrown(&map.0, ran);
    }
    if ran < due {
        clock.stalled();
    }
    drawn.set_if_neq(clock.now(map.0.now));
    if due > 0 {
        // Merged once here, not re-merged every reglide frame in `rebuild_terrain`: an ongoing effect (Volcano's
        // rise, lava flow) can hand back a few hundred adjacent small rects a tick, and this set gets walked by
        // `rebuild_terrain` on every one of the ~5 render frames the glide is in-flight for, not just once. The turn
        // before's cells too: its glide was cut short by this one, and they have their last bit to go.
        let before = std::mem::replace(&mut glide.landed, levelled.clone());
        let both = [levelled.as_slice(), before.as_slice()].concat();
        glide.rects = crate::terrain_texture::merge_dirty_rects(&both);
    }
    if !levelled.is_empty() {
        patches.0.extend(levelled);
        map.set_changed();
    }
}

/// Space looks at her when nothing before it applies (`keymap::space_action`: turning a plan, skipping a flyby; a
/// tower's alert, `stored.rs`).
fn look_at_shaman(
    keys: crate::keymap::Shortcuts,
    mut rig: ResMut<CameraRig>,
    map: Res<CurrentMap>,
    clock: Res<SimClock>,
    blueprint: Res<crate::blueprint::Blueprint>,
    answered: Res<crate::stored::Answered>,
) {
    let other = crate::keymap::space_action(blueprint.is_active(), crate::flyby::skippable(&map.0))
        == crate::keymap::SpaceAction::Other
        && (!keys.dev() || answered.pending(&map.0).is_none());
    if keys.just_pressed(crate::keymap::Shortcut::LookAtShaman)
        && other
        && let Some(cell) = player_shaman_cell(&map.0, &clock)
    {
        rig.fly_to(cell);
    }
}

/// A unit's view, by the unit's id; it lives as long as the unit is on the map (`sync_unit_views`).
#[derive(Component)]
pub struct UnitView(pub UnitId);
#[derive(Component)]
pub struct UnitSprite(pub UnitId);
/// Gives each unit on the map one view, matched by id (`views::plan`): a view is spawned when its unit appears and
/// despawned once it has left the map (or the game changed), never rebuilt in between.
fn sync_unit_views(
    mut commands: Commands,
    map: Res<CurrentMap>,
    clock: Res<SimClock>,
    existing: Query<(Entity, &crate::views::ViewOf), With<UnitView>>,
) {
    let ids: Vec<u32> = map.0.units.iter().map(|u| u.id.raw()).collect();
    let spawn = crate::views::despawn_gone(
        &mut commands,
        existing.iter().map(|(e, v)| (e, *v)),
        clock.game,
        &ids,
    );
    if spawn.is_empty() {
        return;
    }
    for m in spawn {
        let id = map.0.units[m].id;
        let of = crate::views::ViewOf {
            id: id.raw(),
            game: clock.game,
        };
        commands
            .spawn((
                UnitView(id),
                of,
                crate::object_scale::Scaled(crate::object_scale::ObjectGroup::Units),
                crate::hover::Hoverable::default(),
                Grounded {
                    at: Vec2::ZERO,
                    half: 0.0,
                },
                Transform::default(),
                Visibility::Hidden,
            ))
            .with_children(|v| {
                v.spawn((
                    UnitSprite(id),
                    markers::BodyHeight::default(),
                    Mesh3d::default(),
                    MeshMaterial3d::<UnitSpriteMaterial>::default(),
                    Transform::default(),
                ));
            });
    }
}

#[allow(clippy::too_many_arguments)]
/// A unit standing in a built building is not seen (one aboard a vehicle is, in it: `riding`) (walking in or out by the door it is, in a
/// building under construction, open, it is, and up a tower's lookout it is: `standing_in`).
/// Whether the player cannot see `u` at all: inside a building that hides its people (`hidden_inside`), or another
/// tribe's invisible person (rev/orders.md "Order validation: invisible enemies, wildmen, empty trees": not
/// drawn, so never hovered; the player's own are drawn translucent), or a dead shaman whose spirit is gone.
pub fn unseen(map: &game_core::map::GameMap, u: &game_core::unit::Unit) -> bool {
    hidden_inside(map, u)
        || invisible_to_player(u)
        || u.spirit_out()
            .is_some_and(|t| t >= game_core::unit::SPIRIT_CLIMB_TICKS.get())
}

/// Another tribe's invisible person: the player never sees it (no tribe sees them but under the free-spells cheat,
/// which ours does not have).
pub fn invisible_to_player(u: &game_core::unit::Unit) -> bool {
    u.statuses.invisible.is_on() && u.owner != PLAYER
}

/// A shaman in a prison stays in sight, standing in it (rev/worship.md "Worship: totem re-arm, head damage, gift
/// effects, cinematic, prison": she paces inside [ours: she stands still]).
pub fn hidden_inside(map: &game_core::map::GameMap, u: &game_core::unit::Unit) -> bool {
    standing_in(map, u).is_some_and(|b| {
        crate::buildings::lookout(b.kind).is_none()
            && !(u.kind == UnitKind::Shaman && b.kind == game_core::building::BuildingKind::Prison)
    })
}

/// The built building a unit stands in (not walking in or out of it).
pub fn standing_in<'a>(
    map: &'a game_core::map::GameMap,
    u: &game_core::unit::Unit,
) -> Option<&'a game_core::building::Building> {
    use game_core::unit::Action;
    if matches!(
        u.action,
        Action::Walking { .. } | Action::Stranded { .. } | Action::Entering { .. }
    ) {
        return None;
    }
    let b = map.building(u.inside?.building)?;
    (b.stage() == game_core::building::Stage::Built).then_some(b)
}

/// Where a unit up a lookout is drawn (map position, height in cells), if it is up one.
fn perched(
    map: &game_core::map::GameMap,
    heights: &crate::buildings::ModelHeights,
    u: &game_core::unit::Unit,
) -> Option<(Vec2, f32)> {
    let b = standing_in(map, u)?;
    crate::buildings::perch(b, *heights.0.get(&b.id)?)
}

/// Where someone hanging `hang` under a `mouth` is drawn, from their `feet` on the ground: never under it
/// (rev/angel-of-death.md, person state 40).
fn hung(mouth: Vec3, hang: f32, feet: Vec3) -> Vec3 {
    let from = mouth - Vec3::Y * hang - feet;
    from.with_y(from.y.max(0.0))
}

/// The Angel of Death holding `u`, if any.
fn held_by(u: &game_core::unit::Unit) -> Option<UnitId> {
    match u.action {
        game_core::unit::Action::Grabbed { by } => Some(by),
        _ => None,
    }
}

/// The flight height of the Angel of Death holding `u` (`Action::Grabbed`), terrain height units: the simulation
/// only copies its `x`/`z` to its captor's each tick, not its height (`game_core::angel_of_death::tend_one_angel`).
fn held_height(map: &game_core::map::GameMap, u: &game_core::unit::Unit) -> Option<i32> {
    let game_core::unit::Action::Grabbed { by } = u.action else {
        return None;
    };
    Some(map.unit(by)?.angel?.flight.height)
}

/// How high a jump into or out of a vehicle goes over the straight line, cells.
const HOP: f32 = 0.3;

/// How long one little victory jump takes, seconds.
const VICTORY_HOP_SECS: f32 = 0.6;

/// A winning-side unit's small happy jump once the match has ended (`start`: `GameMap::outcome.at`) — our own
/// invented stand-in for a "victory lap", since no such animation is traced in the original's identified sprites.
/// Loops every `VICTORY_HOP_SECS` on the same arc a vehicle boarding jump uses (`HOP`), each unit's own phase
/// offset by its stable id (`sim_time::seed`, never its list index) so they don't all hop in lockstep. Zero before
/// `start`.
fn victory_bounce(now: SimNow, start: Option<game_core::time::Tick>, id: u32) -> f32 {
    let Some(start) = start else { return 0.0 };
    let period = game_core::time::Ticks::new((VICTORY_HOP_SECS / TICK_SECS).round() as u32);
    let t = (now.secs_in(start, period) / VICTORY_HOP_SECS + crate::sim_time::seed(id)).fract();
    HOP * 4.0 * t * (1.0 - t)
}

/// `victory_bounce`'s `start`, gated to the winning side (`GameMap::on_winning_side`): nobody on the losing side
/// gets a happy jump.
fn bounce_start(
    map: &game_core::map::GameMap,
    owner: impl Into<game_core::tribes::Owner>,
) -> Option<game_core::time::Tick> {
    map.on_winning_side(owner)
        .then(|| map.outcome.map(|o| o.at))
        .flatten()
}

/// How far through a timed jump `left` the drawn moment is, 0..1 (one tick behind, gliding with `alpha`).
fn jump_progress(left: game_core::time::Countdown, alpha: f32) -> f32 {
    let total = left.total().get().max(1) as f32;
    ((left.done().get() as f32 - 1.0 + alpha) / total).clamp(0.0, 1.0)
}

/// From `to` (cells) back to world point `from`, the short way around the torus, cells.
fn back_to(to: Vec2, from: (u16, u16)) -> Vec2 {
    let cell = WORLD_UNITS_PER_CELL as f32;
    let world = |c: f32| (c * cell) as i64 as u16;
    let d = |a: f32, b: u16| game_core::unit::torus_delta(world(a), b) as f32 / cell;
    Vec2::new(d(to.x, from.0), d(to.y, from.1))
}

/// Where a unit aboard a vehicle, or jumping into or out of one, is drawn: map position (cells) and height over
/// the ground (render units). Aboard, on its seat (`vehicles::seat_offset`) at the vehicle's deck; boarding, on an
/// arc from where it stood to its seat; getting off, on an arc down from the vehicle to where it stands. `at` is
/// where the unit glides (`SimClock::cell_pos`).
pub fn riding(
    map: &game_core::map::GameMap,
    u: &game_core::unit::Unit,
    at: Vec2,
    alpha: f32,
    height_scale: f32,
) -> Option<(Vec2, f32)> {
    use game_core::unit::Action;
    let arc = |t: f32| HOP * 4.0 * t * (1.0 - t);
    if let Action::Alighting { from, height, left } = u.action {
        let t = jump_progress(left, alpha);
        let ground = map
            .terrain
            .height_at(u.x as u32, u.z as u32, WORLD_UNITS_PER_CELL);
        let start = (height as i32 - ground).max(0) as f32 * height_scale;
        return Some((
            at + back_to(at, from) * (1.0 - t),
            start * (1.0 - t) + arc(t),
        ));
    }
    let id = u.aboard?;
    let v = map.vehicle(id)?;
    let k = v.passengers.iter().position(|&p| p == u.id).unwrap_or(0);
    let (seat, deck) = (
        at + crate::vehicles::seat_offset(v, k),
        crate::vehicles::deck(map, id, v, height_scale, alpha),
    );
    Some(match u.action {
        Action::Boarding { from, left } => {
            let t = jump_progress(left, alpha);
            (seat + back_to(seat, from) * (1.0 - t), deck * t + arc(t))
        }
        _ => (seat, deck),
    })
}

/// The sprite's own visible opacity while Invisibility (or a Ghost Army copy, `Statuses::ghost`) is on, over the
/// local player's own units only (docs/plans/15-ghost-table-invisibility.md): `ghost0-X.dat`'s 66% mix
/// (`pop3_format::ghost`, sprites.md "Ghost") is a palette-index blend for the original's software renderer, with
/// no direct equivalent once sprites are RGBA textures - compositing at this alpha over whatever's behind it (the
/// GPU's own blending) already reads as "66% toward the background", so the table itself is only decoded for the
/// record, not replayed per pixel here. Which operand of the formula is the sprite is unresolved in the spec: 0.34
/// (`1 - 0.66`) was picked by eye against `just shot` as the reading that looks see-through rather than solid or
/// gone; 0.66 is the other candidate if a later look disagrees.
const GHOST_ALPHA: f32 = 0.34;

/// How solid a spirit out of its body is drawn with our art (`ours::is_spirit`) [guess, by eye: clearly see-through,
/// still seen against grass].
const SPIRIT_ALPHA: f32 = 0.55;

/// Translucent clones of the shared kind+tribe materials, one per material and opacity (its bits), made once: an
/// invisible unit can't have its shared material edited (every other unit of its kind and tribe would fade too).
#[derive(Resource, Default)]
struct GhostMaterials(HashMap<(AssetId<UnitSpriteMaterial>, u32), Handle<UnitSpriteMaterial>>);

/// The material to draw `base` with while see-through at `alpha`.
fn ghost_material(
    base: &Handle<UnitSpriteMaterial>,
    alpha: f32,
    ghosts: &mut GhostMaterials,
    mats: &mut Assets<UnitSpriteMaterial>,
) -> Handle<UnitSpriteMaterial> {
    let key = (base.id(), alpha.to_bits());
    if let Some(h) = ghosts.0.get(&key) {
        return h.clone();
    }
    let Some(ghost) = mats.get(base).map(|m| m.ghost(alpha)) else {
        return base.clone();
    };
    let handle = mats.add(ghost);
    ghosts.0.insert(key, handle.clone());
    handle
}

fn animate_views(
    map: Res<CurrentMap>,
    rig: Res<CameraRig>,
    clock: Res<SimClock>,
    now: Res<SimNow>,
    sprites: Res<UnitSprites>,
    mut views: Query<
        (
            &UnitView,
            &mut Grounded,
            &mut Transform,
            &mut crate::hover::Hoverable,
        ),
        Without<UnitSprite>,
    >,
    mut bodies: Query<(
        &UnitSprite,
        &mut markers::BodyHeight,
        &mut Mesh3d,
        &mut MeshMaterial3d<UnitSpriteMaterial>,
        &mut Visibility,
    )>,
    (mut sprite_mats, mut ghosts): (ResMut<Assets<UnitSpriteMaterial>>, ResMut<GhostMaterials>),
    (heights, doorways): (
        Res<crate::buildings::ModelHeights>,
        Res<crate::doorway::Doorways>,
    ),
    params: Res<CurveParamsRes>,
) {
    let facing_camera = Quat::from_rotation_y(rig.yaw) * Quat::from_rotation_x(-rig.pitch);
    for (view, mut ground, mut t, mut hover) in &mut views {
        let Some(u) = map.0.unit(view.0) else {
            continue;
        };
        // The player's own units show their health on hover: kept up to date, a converted unit changes hands.
        let health = u.owner == PLAYER;
        if hover.health != health {
            hover.health = health;
        }
        let (at, _) = clock.door_pos(u, &map.0, &doorways);
        ground.at = perched(&map.0, &heights, u)
            .or_else(|| riding(&map.0, u, at, clock.alpha(), params.0.height_scale))
            .map_or(at, |p| p.0);
        t.rotation = facing_camera;
    }
    for (body, mut height, mut mesh, mut mat, mut vis) in &mut bodies {
        let unit = map.0.unit(body.0);
        let hidden =
            unit.is_some_and(|u| unseen(&map.0, u) || clock.door_pos(u, &map.0, &doorways).1);
        vis.set_if_neq(if hidden {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        });
        let frame = unit.and_then(|u| {
            let worship = worship::worship_facing(u);
            sprites.frame_for(
                u,
                worship,
                u.aboard.and_then(|v| map.0.vehicle(v)),
                rig.yaw,
                &clock,
                *now,
                map.0.on_winning_side(u.owner),
                map.0.guard_dance(u),
                |u| stands_alone(&map.0, u),
            )
        });
        if let Some(f) = frame {
            height.0 = f.size.y * PIXEL;
        }
        if let Some(f) = frame
            && mesh.0 != f.mesh
        {
            mesh.0 = f.mesh.clone();
        }
        // Not folded into the mesh-changed check above: `upload_kind` shares one material across every
        // frame of a kind+tribe+alpha-mode, so a unit's material can need to change (invisible turning on/off)
        // on a tick whose mesh (its own small UV quad) doesn't - `set_if_neq` keeps this cheap either way.
        if let Some(f) = frame {
            let alpha = unit.and_then(|u| {
                let ghost = u.owner == PLAYER
                    && (u.statuses.invisible.seen_through(now.tick) || u.statuses.ghost);
                let spirit = || sprites.ours(u.kind) && ours::is_spirit(u);
                ghost
                    .then_some(GHOST_ALPHA)
                    .or_else(|| spirit().then_some(SPIRIT_ALPHA))
            });
            let material = match alpha {
                Some(alpha) => ghost_material(&f.material, alpha, &mut ghosts, &mut sprite_mats),
                None => f.material.clone(),
            };
            mat.set_if_neq(MeshMaterial3d(material));
        }
    }
}

/// Offset (render space) and scale that slide a sprite standing at `feet` towards `eye` by
/// `pull` along their line, keeping its picture: every point moves along its own line of sight.
pub fn toward_eye(feet: Vec3, eye: Vec3, pull: f32) -> (Vec3, f32) {
    let dist = feet.distance(eye);
    if dist <= pull * 2.0 {
        return (Vec3::ZERO, 1.0);
    }
    ((eye - feet) / dist * pull, (dist - pull) / dist)
}

/// Height above `ground` (cells) of a unit off the ground: its absolute height (terrain height units, drawn
/// with the terrain's `height_scale`) glided `alpha` of the way from the last tick's (`prev`, the ground when
/// it was on it); 0 on the ground.
pub fn drawn_lift(
    prev: Option<i32>,
    now: Option<i32>,
    ground: i32,
    alpha: f32,
    height_scale: f32,
) -> f32 {
    let Some(now) = now else { return 0.0 };
    let from = prev.unwrap_or(ground) as f32;
    ((from + (now as f32 - from) * alpha - ground as f32) * height_scale).max(0.0)
}

/// How far under the water a drowning unit is drawn (cells): `sunk` (`Action::Drowning`, terrain height units)
/// glided `alpha` of the way from the tick before, `DROWN_SINK` less; dying `in_sea`, at the depth it drowned at.
pub fn drawn_sink(
    action: &game_core::unit::Action,
    in_sea: bool,
    alpha: f32,
    height_scale: f32,
) -> f32 {
    use game_core::unit::{Action, DROWN_DEPTH, DROWN_SINK};
    match *action {
        Action::Drowning { sunk } => {
            let from = sunk.saturating_sub(DROWN_SINK) as f32;
            (from + (sunk as f32 - from) * alpha) * height_scale
        }
        Action::Dying { .. } if in_sea => DROWN_DEPTH as f32 * height_scale,
        _ => 0.0,
    }
}

/// How far over her body a dead shaman's climbing spirit is, terrain height units, `alpha` into the current turn.
fn spirit_lift(u: &Unit, alpha: f32) -> f32 {
    u.spirit_out().map_or(0.0, |t| {
        (t as f32 + alpha) * game_core::unit::SPIRIT_CLIMB_RATE as f32
    })
}

/// How deep (cells, in its view) a sinking unit's figure is wholly under: `[ours]`, by eye, the drawn figure being
/// shorter than `selection::UNIT_HEIGHT`, the height its picking box allows for.
const UNDER_AT: f32 = selection::UNIT_HEIGHT * 0.8;

/// Whether a unit doing `action` is wholly under the water: `sink` (`drawn_sink`, in its view) `UNDER_AT` or more,
/// or dying `in_sea`, where it drowned.
pub fn submerged(action: &game_core::unit::Action, in_sea: bool, sink: f32) -> bool {
    sink >= UNDER_AT || (in_sea && matches!(action, game_core::unit::Action::Dying { .. }))
}

/// A world-space lift (a lookout, a deck, a hold) as an offset inside a unit's view, whose children are drawn at
/// the units' scale.
fn in_unit_view(lift: Option<Vec3>, units_scale: f32) -> Vec3 {
    lift.map_or(Vec3::ZERO, |l| l / units_scale)
}

/// Pulls each unit's sprite, health bar and markers towards the camera (see `toward_eye`), in the view's
/// own (camera-facing) space, and lifts them off the ground (`drawn_lift`).
fn pull_to_eye(
    map: Res<CurrentMap>,
    rig: Res<CameraRig>,
    params: Res<CurveParamsRes>,
    clock: Res<SimClock>,
    now: Res<SimNow>,
    eye: Query<&Transform, (With<GameCamera>, Without<UnitView>)>,
    views: Query<(&UnitView, &Grounded, &Transform, &Children)>,
    mouths: Query<(&crate::angel_of_death::Mouth, &Transform), Without<UnitView>>,
    (water, sprites): (
        (
            Res<crate::world::TerrainMaterial>,
            Res<Assets<crate::ground_material::GroundMaterial>>,
            Res<Assets<Image>>,
        ),
        Res<UnitSprites>,
    ),
    mut parts: Query<
        (
            &mut Transform,
            Has<health_bar::HealthBar>,
            Option<&markers::MarkerSlot>,
        ),
        (
            Or<(
                With<UnitSprite>,
                With<health_bar::HealthBar>,
                With<markers::MarkerSlot>,
            )>,
            Without<UnitView>,
            Without<GameCamera>,
            Without<crate::angel_of_death::Mouth>,
        ),
    >,
    heights: Res<crate::buildings::ModelHeights>,
    sizes: Res<crate::object_scale::ObjectScale>,
) {
    use crate::object_scale::ObjectGroup;
    let Ok(eye) = eye.single() else { return };
    for (unit, ground, view, children) in &views {
        let Some(feet) = render_pos(&map.0.terrain, ground, rig.focus, &params.0) else {
            continue;
        };
        let u = map.0.unit(unit.0);
        // Up a lookout: on its platform, pulled further out of the tower's middle, seen over the drum's rim.
        let perch = u
            .and_then(|u| perched(&map.0, &heights, u))
            .map(|p| Vec3::Y * p.1 * sizes.get(ObjectGroup::Buildings));
        // Aboard: at the deck of a hull drawn at the buildings' scale, from a view drawn at the units' (its
        // children's offsets are scaled with it).
        let riding = u
            .and_then(|u| {
                riding(
                    &map.0,
                    u,
                    clock.cell_pos(u),
                    clock.alpha(),
                    params.0.height_scale,
                )
            })
            .map(|p| Vec3::Y * p.1 * sizes.get(ObjectGroup::Buildings));
        // Grabbed by an Angel of Death: hanging from its mouth as drawn (`angel_of_death::Mouth`), else at its
        // glided flight height.
        let mouth = u
            .and_then(held_by)
            .and_then(|by| mouths.iter().find(|(m, _)| m.of == by))
            .map(|(m, root)| {
                let hang = game_core::angel_of_death::HOLD_DROP as f32
                    * params.0.height_scale
                    * sizes.get(ObjectGroup::Scenery);
                hung(root.transform_point(m.at), hang, feet)
            });
        let carried = mouth.or_else(|| {
            u.and_then(|u| clock.held_lift(u, &map.0, params.0.height_scale))
                .map(|h| Vec3::Y * h * sizes.get(ObjectGroup::Scenery))
        });
        let up = perch.or(riding).or(carried);
        // Aboard, not pulled at all: its hull's near side hides it as it should (seen inside, not in front).
        let pull = if perch.is_some() {
            PERCH_PULL
        } else if riding.is_some() {
            0.0
        } else {
            PULL_TO_EYE
        };
        let (offset, scale) = toward_eye(feet + up.unwrap_or_default(), eye.translation, pull);
        // Drowning, and its spirit rising after: from the sea's surface as drawn, not from the seabed under it.
        let surface = |u: &game_core::unit::Unit| match u.action {
            game_core::unit::Action::Drowning { .. }
            | game_core::unit::Action::Spirit { climbing: true, .. }
                if game_core::unit::is_sea(&map.0.terrain, u.cell()) =>
            {
                crate::ground_material::drawn_water_lift(
                    &water.1,
                    &water.2,
                    &water.0.0,
                    &map.0.terrain,
                    ground.at,
                ) * params.0.height_scale
            }
            _ => 0.0,
        };
        // The surface and the sink are world heights: under the view's own units scale, like `riding`.
        let in_view = 1.0 / sizes.get(ObjectGroup::Units);
        let in_sea = u.is_some_and(|u| game_core::unit::is_sea(&map.0.terrain, u.cell()));
        let sink = u.map_or(0.0, |u| {
            drawn_sink(&u.action, in_sea, clock.alpha(), params.0.height_scale)
        }) * in_view;
        let under = u.is_some_and(|u| submerged(&u.action, in_sea, sink));
        let lift = u.map_or(0.0, |u| {
            clock.lift(u, &map.0.terrain, params.0.height_scale)
                + spirit_lift(u, clock.alpha()) * params.0.height_scale
                + surface(u) * in_view
        }) - sink;
        // Our own art jumps in its pictures (`Pose::Victory`).
        let bounce = u.filter(|u| !sprites.ours(u.kind)).map_or(0.0, |u| {
            victory_bounce(*now, bounce_start(&map.0, u.owner), u.id.raw())
        });
        let shown = in_unit_view(perch.or(riding).or(carried), sizes.get(ObjectGroup::Units));
        let local = view.rotation.inverse() * (offset + shown) + Vec3::Y * (lift + bounce) * scale;
        for &child in children {
            if let Ok((mut t, bar, marker)) = parts.get_mut(child) {
                let above = if bar {
                    health_bar::HEIGHT
                } else {
                    marker.map_or(0.0, |m| m.above)
                };
                let translation = local + Vec3::Y * above * scale;
                // Gone under: hidden, since a sprite pulled towards the eye is never hidden by the water itself.
                let scale = if under {
                    Vec3::ZERO
                } else {
                    Vec3::splat(scale)
                };
                if t.translation != translation {
                    t.translation = translation;
                }
                if t.scale != scale {
                    t.scale = scale;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_in_a_cell_do_not_stand_alone() {
        use game_core::tribes::TribeId;
        let mut map = game_core::map::GameMap::sandbox_walk();
        map.units.clear();
        let ids = [100, 300, 700].map(|x| {
            map.spawn(
                TribeId::Blue,
                UnitKind::Warrior,
                (30 * 512 + x, 30 * 512 + 100),
            )
            .id
        });
        let alone = ids.map(|id| stands_alone(&map, map.unit(id).unwrap()));
        assert_eq!(alone, [false, false, true]);
    }

    use game_core::time::{Tick, Ticks};
    use game_core::unit::Action;

    #[test]
    fn a_lift_lands_at_its_world_height_under_the_units_scale() {
        let lift = Vec3::Y * 1.372;
        assert!(
            (in_unit_view(Some(lift), 1.5) * 1.5 - lift).length() < 1e-6,
            "a lookout not lifted by the units' scale"
        );
        assert_eq!(in_unit_view(None, 1.5), Vec3::ZERO);
    }

    #[test]
    fn kinds_prepared_in_parallel_keep_their_order_and_match_one_at_a_time() {
        let kinds = [UnitKind::Brave, UnitKind::Wildman];
        let progress = crate::boot::Progress::default();
        let parallel = prepare_kinds(
            kinds
                .iter()
                .map(|&kind| KindArt {
                    kind,
                    tribes: art::generated_art(kind),
                    ours: false,
                })
                .collect(),
            &progress,
        );
        assert_eq!(progress.done(), kinds.len() as u32);
        let pixels = |k: &PreparedKind| {
            k.arts
                .iter()
                .map(|a| {
                    (
                        a.atlas.width,
                        a.atlas.height,
                        a.atlas.index.clone(),
                        a.colours.clone(),
                    )
                })
                .collect::<Vec<_>>()
        };
        for (kind, prepared) in kinds.iter().zip(parallel) {
            assert_eq!(
                pixels(&prepare_kind(*kind, &art::generated_art(*kind))),
                pixels(&prepared)
            );
        }
    }

    #[test]
    fn every_tribe_of_a_kind_gets_its_frames_and_only_the_player_s_shaman_a_portrait() {
        let shaman = prepare_kind(UnitKind::Shaman, &art::generated_art(UnitKind::Shaman));
        let brave = prepare_kind(UnitKind::Brave, &art::generated_art(UnitKind::Brave));
        let tribes = |k: &PreparedKind| {
            k.arts
                .iter()
                .flat_map(|a| a.tribes.clone())
                .collect::<Vec<_>>()
        };
        assert_eq!(
            tribes(&brave),
            (0..pop3_format::catalog::TRIBES as usize).collect::<Vec<_>>()
        );
        assert!(brave.portrait.is_none());
        let portrait = shaman.portrait.expect("the shaman's portrait");
        assert_eq!(portrait.frames.len(), shaman.arts[0].frames.len());
    }

    #[test]
    fn people_aboard_stand_on_the_deck_and_jump_in_from_where_they_stood() {
        use game_core::vehicle::{Vehicle, VehicleKind};
        let mut map = game_core::map::GameMap::sandbox_vehicles();
        let at = (60 * 512 + 256, 60 * 512 + 256);
        let v = map.add_vehicle(Vehicle::new(
            VehicleKind::Balloon,
            TribeId::Blue,
            at,
            game_core::angle::Angle::ZERO,
        ));
        let id = map.spawn(TribeId::Blue, UnitKind::Brave, at).id;
        map.unit_mut(id).unwrap().aboard = Some(v);
        map.vehicles.get_mut(v).unwrap().seat(id, TribeId::Blue);
        let cells = Vec2::new(60.5, 60.5);
        let deck = crate::vehicles::deck(&map, v, map.vehicle(v).unwrap(), 0.01, 0.0);
        let (pos, h) = riding(&map, map.unit(id).unwrap(), cells, 0.0, 0.01).unwrap();
        assert_eq!(h, deck, "on the basket's floor");
        assert!((pos - cells).length() < 0.1, "on its seat");
        let from = (58 * 512 + 256, 60 * 512 + 256);
        map.unit_mut(id).unwrap().action = Action::Boarding {
            from,
            left: game_core::time::Countdown::new(Ticks::new(7)),
        };
        let (pos, h) = riding(&map, map.unit(id).unwrap(), cells, 0.0, 0.01).unwrap();
        assert!(
            (pos - Vec2::new(58.5, 60.5)).length() < 0.1 && h == 0.0,
            "the jump starts where it stood"
        );
        assert_eq!(
            riding(&map, &map.units[0], cells, 0.0, 0.01),
            None,
            "on foot"
        );
    }

    #[test]
    fn a_victim_hangs_from_the_mouth_but_never_in_the_ground() {
        let feet = Vec3::new(4.0, 1.0, 4.0);
        let high = hung(Vec3::new(4.5, 3.0, 4.0), 0.25, feet);
        assert_eq!(high, Vec3::new(0.5, 1.75, 0.0));
        let low = hung(Vec3::new(4.5, 1.1, 4.0), 0.25, feet);
        assert_eq!(low, Vec3::new(0.5, 0.0, 0.0));
    }

    #[test]
    fn a_grabbed_victim_is_drawn_at_its_captors_flight_height_not_on_the_ground() {
        use game_core::angel_of_death::{Angel, Flight};
        let mut map = game_core::map::GameMap::sandbox_units();
        let at = (64 * 512, 64 * 512);
        let angel = map.spawn(TribeId::Red, UnitKind::AngelOfDeath, at).id;
        let ground = map.terrain.height_at(at.0 as u32, at.1 as u32, 512);
        let duration = map.balance.angels.duration;
        map.unit_mut(angel).unwrap().angel = Some(Angel {
            flight: Flight {
                height: ground + 1000,
                ..Flight::default()
            },
            ..Angel::new(0, duration)
        });
        let victim = map.spawn(TribeId::Blue, UnitKind::Brave, at).id;
        let clock = SimClock::default();
        assert_eq!(
            clock.held_lift(map.unit(victim).unwrap(), &map, 0.5),
            None,
            "not grabbed yet"
        );
        map.unit_mut(victim).unwrap().action = Action::Grabbed { by: angel };
        assert_eq!(
            clock.held_lift(map.unit(victim).unwrap(), &map, 0.5),
            Some(500.0)
        );
    }

    #[test]
    fn a_drowning_unit_sinks_smoothly_from_the_surface() {
        let drowning = |sunk| Action::Drowning { sunk };
        assert_eq!(drawn_sink(&Action::Idle, true, 0.5, 0.01), 0.0);
        assert_eq!(
            drawn_sink(&drowning(16), true, 0.0, 0.01),
            0.0,
            "from the surface"
        );
        assert_eq!(drawn_sink(&drowning(16), true, 0.5, 0.01), 0.08);
        assert!((drawn_sink(&drowning(240), true, 1.0, 0.01) - 2.4).abs() < 1e-5);
        let dying = Action::Dying {
            left: game_core::time::Countdown::new(Ticks::new(5)),
            fell: false,
        };
        assert!(
            (drawn_sink(&dying, true, 0.0, 0.01) - 2.56).abs() < 1e-5,
            "dead at the bottom, not back up"
        );
        assert_eq!(drawn_sink(&dying, false, 0.0, 0.01), 0.0, "on land");
        assert!(
            !submerged(&drowning(16), true, 0.08) && submerged(&drowning(240), true, 2.56),
            "hidden once wholly under"
        );
        assert!(
            submerged(&dying, true, 0.0) && !submerged(&dying, false, 0.0),
            "dying where it drowned"
        );
    }

    #[test]
    fn a_dancing_guard_plays_the_jump_once_a_firewarrior_half_as_fast() {
        let frames = |kind| -> Vec<Option<usize>> {
            [0, 1, 3, 4, 7, 8]
                .map(|d| art::dance_frame(kind, false, Some(d)))
                .to_vec()
        };
        assert_eq!(
            frames(UnitKind::Brave),
            [Some(0), Some(1), Some(3), None, None, None]
        );
        assert_eq!(
            frames(UnitKind::Firewarrior),
            [Some(0), Some(0), Some(1), Some(2), Some(3), None]
        );
        assert_eq!(art::dance_frame(UnitKind::Shaman, false, Some(0)), None);
        assert_eq!(art::dance_frame(UnitKind::Brave, true, Some(0)), None);
    }

    #[test]
    fn victory_bounce_is_zero_before_the_match_ends_then_loops_within_its_arc() {
        let at = |t: u32| SimNow {
            tick: Tick::from_wire(t),
            frac: 0.0,
        };
        assert_eq!(victory_bounce(at(100), None, 1), 0.0, "no match ended yet");
        let start = Tick::from_wire(100);
        let h = victory_bounce(at(130), Some(start), 1);
        assert!((0.0..=HOP).contains(&h), "{h} within the jump's own arc");
        let period_ticks = (VICTORY_HOP_SECS / TICK_SECS).round() as u32;
        assert_eq!(
            h,
            victory_bounce(at(130 + period_ticks), Some(start), 1),
            "loops every VICTORY_HOP_SECS"
        );
        assert_ne!(
            victory_bounce(at(100), Some(start), 1),
            victory_bounce(at(100), Some(start), 2),
            "different units are out of phase (not guaranteed never equal by height, but true for these seeds)"
        );
    }

    #[test]
    fn bounce_start_is_none_for_the_losing_side() {
        let mut map = game_core::map::GameMap::generate(1);
        map.declare_outcome(Some(TribeId::Blue), game_core::outcome::Reason::Eliminated);
        assert_eq!(
            bounce_start(&map, TribeId::Blue),
            Some(map.outcome.unwrap().at),
            "the winner celebrates"
        );
        assert_eq!(bounce_start(&map, TribeId::Red), None, "the loser doesn't");
    }

    #[test]
    fn a_jump_goes_through_its_turns_one_tick_behind() {
        let mut left = game_core::time::Countdown::new(Ticks::new(4));
        assert_eq!(jump_progress(left, 0.5), 0.0);
        left.tick();
        assert_eq!(jump_progress(left, 0.5), 0.125);
        (0..3).for_each(|_| _ = left.tick());
        assert_eq!(jump_progress(left, 1.0), 1.0);
    }

    #[test]
    fn each_unit_glides_from_its_own_spot_whoever_left_the_map() {
        let mut map = game_core::map::GameMap::sandbox_units();
        map.units.clear();
        let first = map.spawn(TribeId::Blue, UnitKind::Brave, (0, 0)).id;
        let second = map.spawn(TribeId::Blue, UnitKind::Brave, (512, 0)).id;
        let mut clock = SimClock {
            acc: TICK_SECS / 2.0,
            ..default()
        };
        clock.remember(&map);
        map.units.retain(|u| u.id != first);
        map.unit_mut(second).unwrap().x = 768;
        let late = map.spawn(TribeId::Blue, UnitKind::Brave, (2048, 0)).id;
        assert_eq!(
            clock.cell_pos(map.unit(second).unwrap()),
            Vec2::new(1.25, 0.0),
            "from its own spot, not the gone unit's"
        );
        assert_eq!(
            clock.cell_pos(map.unit(late).unwrap()),
            Vec2::new(4.0, 0.0),
            "new: drawn where it is"
        );
    }

    #[test]
    fn a_unit_leaving_the_map_takes_only_its_own_view_and_a_new_game_all_of_them() {
        use bevy::ecs::system::RunSystemOnce;
        let mut app = App::new();
        app.init_resource::<SimClock>()
            .insert_resource(CurrentMap(game_core::map::GameMap::sandbox_units()));
        let views = |app: &mut App| {
            app.world_mut().run_system_once(sync_unit_views).unwrap();
            let world = app.world_mut();
            world
                .query::<(Entity, &UnitView)>()
                .iter(world)
                .map(|(e, v)| (v.0, e))
                .collect::<std::collections::BTreeMap<_, _>>()
        };
        let before = views(&mut app);
        let gone = app.world().resource::<CurrentMap>().0.units[0].id;
        assert_eq!(
            before.len(),
            app.world().resource::<CurrentMap>().0.units.len()
        );
        app.world_mut()
            .resource_mut::<CurrentMap>()
            .0
            .units
            .remove(0);
        let after = views(&mut app);
        let mut kept = before.clone();
        kept.remove(&gone);
        assert_eq!(after, kept, "the others keep their own view");
        app.world_mut().resource_mut::<SimClock>().new_game();
        let fresh = views(&mut app);
        assert_eq!(fresh.len(), after.len());
        assert!(
            fresh.iter().all(|(id, e)| after[id] != *e),
            "a new game: every view rebuilt"
        );
    }

    #[test]
    fn orders_issued_reach_the_map_on_the_next_tick_and_wait_while_paused() {
        use bevy::ecs::system::RunSystemOnce;
        use game_core::unit::Order;
        let mut app = App::new();
        app.init_resource::<Time>()
            .init_resource::<SimClock>()
            .init_resource::<SimNow>()
            .init_resource::<GameSchedule>()
            .init_resource::<TerrainPatches>()
            .init_resource::<TerrainGlide>()
            .insert_resource(GameSpeed {
                paused: true,
                times: 1,
            })
            .insert_resource(CurrentMap(game_core::map::GameMap::sandbox_walk()));
        let tick_time = |app: &mut App| {
            app.world_mut()
                .resource_mut::<Time>()
                .advance_by(std::time::Duration::from_secs_f32(TICK_SECS * 1.01));
            app.world_mut().run_system_once(run_ticks).unwrap();
        };
        let shaman = &app.world().resource::<CurrentMap>().0.units[0];
        let (x, z) = (shaman.x, shaman.z + 2048);
        app.world_mut()
            .resource_mut::<GameSchedule>()
            .issue(Command::Order {
                player: PLAYER,
                order: Order::MoveTo { x, z },
            });
        tick_time(&mut app);
        assert_eq!(
            app.world().resource::<CurrentMap>().0.units[0].action,
            Action::Idle,
            "paused: waits"
        );
        app.world_mut().resource_mut::<GameSpeed>().paused = false;
        tick_time(&mut app);
        let map = &app.world().resource::<CurrentMap>().0;
        assert_eq!(
            (map.units[0].action, map.now.to_wire()),
            (Action::Walking { to: (x, z) }, 1)
        );
        assert_eq!(app.world().resource::<SimClock>().ran, 1);
    }

    #[test]
    fn an_open_message_holds_the_glide_between_ticks_still() {
        use bevy::ecs::system::RunSystemOnce;
        let mut app = App::new();
        app.init_resource::<Time>()
            .init_resource::<SimClock>()
            .init_resource::<SimNow>()
            .init_resource::<GameSchedule>()
            .init_resource::<TerrainPatches>()
            .init_resource::<TerrainGlide>()
            .insert_resource(GameSpeed {
                paused: false,
                times: 1,
            })
            .insert_resource(CurrentMap(game_core::map::GameMap::sandbox_walk()));
        let frame = |app: &mut App| {
            app.world_mut()
                .resource_mut::<Time>()
                .advance_by(std::time::Duration::from_secs_f32(TICK_SECS * 0.4));
            app.world_mut().run_system_once(run_ticks).unwrap();
            app.world().resource::<SimClock>().alpha()
        };
        frame(&mut app);
        app.world_mut()
            .resource_mut::<CurrentMap>()
            .0
            .messages
            .open_plain(game_core::message::MessageText::Script(1));
        let held = frame(&mut app);
        let now = app.world().resource::<CurrentMap>().0.now;
        for _ in 0..5 {
            assert_eq!(
                frame(&mut app),
                held,
                "units drawn where they stand, not gliding over their last step again"
            );
        }
        assert_eq!(
            app.world().resource::<CurrentMap>().0.now,
            now,
            "no tick while it is open"
        );
    }

    /// Frames of `dt` seconds at `speed`, the map's tick following the ticks run: the drawn moment after each.
    fn frames(
        c: &mut SimClock,
        now: &mut Tick,
        dt: f32,
        speed: GameSpeed,
        n: usize,
    ) -> Vec<SimNow> {
        (0..n)
            .map(|_| {
                *now = *now + Ticks::new(c.steps_due(dt, speed));
                c.now(*now)
            })
            .collect()
    }

    #[test]
    fn the_drawn_moment_stops_while_paused_and_follows_the_speed() {
        let (mut c, mut now) = (SimClock::default(), Tick::ZERO);
        frames(&mut c, &mut now, TICK_SECS * 0.25, GameSpeed::default(), 5);
        let paused = frames(
            &mut c,
            &mut now,
            TICK_SECS * 0.25,
            GameSpeed {
                paused: true,
                times: 1,
            },
            6,
        );
        assert!(paused.windows(2).all(|w| w[0] == w[1]), "frozen");
        let secs = |d: &SimNow| d.secs_since(Tick::ZERO);
        let gain = |c: &mut SimClock, now: &mut Tick, times| {
            let d = frames(
                c,
                now,
                TICK_SECS * 0.5,
                GameSpeed {
                    paused: false,
                    times,
                },
                9,
            );
            secs(&d[8]) - secs(&d[0])
        };
        let (mut c1, mut n1, mut c2, mut n2) = (
            SimClock::default(),
            Tick::ZERO,
            SimClock::default(),
            Tick::ZERO,
        );
        gain(&mut c1, &mut n1, 1);
        gain(&mut c2, &mut n2, 2);
        let (one, two) = (gain(&mut c1, &mut n1, 1), gain(&mut c2, &mut n2, 2));
        assert!(
            (two - 2.0 * one).abs() < 1e-4,
            "x2 runs twice as far per frame: {one} {two}"
        );
    }

    #[test]
    fn the_drawn_moment_comes_from_the_tick_alone() {
        let (mut stepped, mut a) = (SimClock::default(), Tick::ZERO);
        frames(&mut stepped, &mut a, TICK_SECS, GameSpeed::default(), 4);
        let (mut caught_up, mut b) = (SimClock::default(), Tick::ZERO);
        frames(
            &mut caught_up,
            &mut b,
            TICK_SECS * 4.0,
            GameSpeed::default(),
            1,
        );
        assert_eq!(
            (a, stepped.now(a)),
            (b, caught_up.now(b)),
            "four ticks in one frame land where four frames do"
        );
        let walk = Action::Walking { to: (0, 0) };
        assert_eq!(
            frame_index(Pose::Walk, 8, &walk, stepped.now(a), 0.0),
            frame_index(Pose::Walk, 8, &walk, caught_up.now(b), 0.0)
        );
        let mut played = SimClock::default();
        frames(
            &mut played,
            &mut a,
            TICK_SECS * 0.7,
            GameSpeed::default(),
            37,
        );
        let mut resynced = SimClock::default();
        resynced.new_game();
        resynced.steps_due(TICK_SECS * (1.0 + played.alpha()), GameSpeed::default());
        let at = Tick::from_wire(500);
        assert!(
            (played.now(at).secs_since(Tick::ZERO) - resynced.now(at).secs_since(Tick::ZERO)).abs()
                < 1e-4,
            "a resync draws what the game drew"
        );
    }

    #[test]
    fn a_stall_holds_the_picture() {
        let mut c = SimClock::default();
        c.steps_due(TICK_SECS * 0.9, GameSpeed::default());
        let at = Tick::from_wire(20);
        let before = c.now(at);
        assert_eq!(c.steps_due(TICK_SECS * 0.3, GameSpeed::default()), 1);
        c.stalled();
        assert!(
            c.now(at).secs_since(Tick::ZERO) >= before.secs_since(Tick::ZERO),
            "never back"
        );
        assert_eq!(
            c.now(at),
            SimNow {
                tick: at,
                frac: 0.0
            }
        );
    }

    #[test]
    fn a_new_game_clears_the_clock_and_counts() {
        let mut c = SimClock::default();
        c.steps_due(
            TICK_SECS * 2.5,
            GameSpeed {
                paused: false,
                times: 4,
            },
        );
        c.new_game();
        assert_eq!(
            (c.game, c.alpha(), c.now(Tick::from_wire(1))),
            (1, 0.0, SimNow::default())
        );
    }

    #[test]
    fn the_clock_runs_whole_tick_times_at_the_game_speed() {
        let normal = GameSpeed::default();
        let mut c = SimClock::default();
        assert_eq!(c.steps_due(TICK_SECS * 0.5, normal), 0);
        assert!((c.alpha() - 0.5).abs() < 1e-4);
        assert_eq!(c.steps_due(TICK_SECS * 0.6, normal), 1);
        assert_eq!(
            c.steps_due(
                TICK_SECS * 2.0,
                GameSpeed {
                    paused: false,
                    times: 4
                }
            ),
            8,
            "two tick times, 4 ticks each"
        );
        assert_eq!(c.ran, 8);
    }

    #[test]
    fn paused_time_stands_still_and_a_slow_frame_drops_its_backlog() {
        let mut c = SimClock::default();
        c.steps_due(TICK_SECS * 0.3, GameSpeed::default());
        let (alpha, drawn) = (c.alpha(), c.now(Tick::ZERO));
        assert_eq!(
            c.steps_due(
                5.0,
                GameSpeed {
                    paused: true,
                    times: 1
                }
            ),
            0
        );
        assert_eq!((c.alpha(), c.now(Tick::ZERO), c.ran), (alpha, drawn, 0));
        assert_eq!(c.steps_due(5.0, GameSpeed::default()), MAX_CATCH_UP);
        assert_eq!(
            c.steps_due(TICK_SECS * 0.5, GameSpeed::default()),
            0,
            "the backlog is gone"
        );
    }

    #[test]
    fn another_tribes_invisible_people_are_unseen_the_players_own_are_seen() {
        use game_core::unit::{Unit, UnitKind};
        let map = game_core::map::GameMap::sandbox_buildings();
        let mut enemy = Unit::new(
            game_core::id::Id::from_raw(1),
            TribeId::Red,
            UnitKind::Brave,
            (0, 0),
        );
        let mut own = Unit::new(
            game_core::id::Id::from_raw(2),
            PLAYER,
            UnitKind::Brave,
            (0, 0),
        );
        assert!(!unseen(&map, &enemy));
        enemy.statuses.invisible = game_core::status::Timed::steps(3);
        own.statuses.invisible = game_core::status::Timed::steps(3);
        assert!(
            unseen(&map, &enemy) && !shadow::casts_shadow(&enemy),
            "not drawn, no shadow, never hovered"
        );
        assert!(!unseen(&map, &own), "the player's own: drawn translucent");
    }

    #[test]
    fn units_inside_hide_unless_walking_through_the_door() {
        use game_core::unit::{Action, Inside, Unit, UnitKind};
        let map = game_core::map::GameMap::sandbox_buildings();
        let built = map
            .buildings
            .iter()
            .find(|b| b.stage() == game_core::building::Stage::Built)
            .unwrap();
        let open = map
            .buildings
            .iter()
            .find(|b| {
                matches!(
                    b.stage(),
                    game_core::building::Stage::UnderConstruction { .. }
                )
            })
            .unwrap();
        let mut u = Unit::new(
            game_core::id::Id::from_raw(1),
            TribeId::Blue,
            UnitKind::Brave,
            (0, 0),
        );
        assert!(!hidden_inside(&map, &u));
        u.inside = Some(Inside {
            building: built.id,
            door: (0, 0),
        });
        assert!(hidden_inside(&map, &u));
        u.action = Action::Entering { to: (1, 1) };
        assert!(!hidden_inside(&map, &u));
        (u.action, u.inside) = (
            Action::Hammering,
            Some(Inside {
                building: open.id,
                door: (0, 0),
            }),
        );
        assert!(!hidden_inside(&map, &u), "seen through the open frame");
        let mut map = map;
        let mut prison = game_core::building::Building::new(
            game_core::building::BuildingKind::Prison,
            TribeId::Red,
            40 * 512,
            40 * 512,
            0,
        );
        prison.flat = true;
        let prison = map.add_building(prison);
        u.action = Action::Idle;
        u.inside = Some(Inside {
            building: prison,
            door: (0, 0),
        });
        assert!(hidden_inside(&map, &u), "a brave");
        u.kind = UnitKind::Shaman;
        assert!(!hidden_inside(&map, &u), "the prisoner stays in sight");
    }

    #[test]
    fn drawn_at_the_unit_lift_like_the_terrain() {
        assert_eq!(drawn_lift(None, None, 100, 0.5, 0.01), 0.0, "on the ground");
        assert_eq!(
            drawn_lift(Some(400), Some(400), 100, 0.5, 0.01),
            3.0,
            "as high as ground 300 above"
        );
        assert_eq!(
            drawn_lift(None, Some(300), 100, 0.5, 0.01),
            1.0,
            "half way up from the ground"
        );
        assert_eq!(drawn_lift(Some(300), Some(500), 100, 0.25, 0.01), 2.5);
        assert_eq!(
            drawn_lift(Some(150), Some(90), 100, 1.0, 0.01),
            0.0,
            "never under the ground"
        );
    }

    #[test]
    fn pulled_towards_the_eye_looks_the_same() {
        let (feet, eye) = (Vec3::new(1.0, 2.0, 3.0), Vec3::new(4.0, 10.0, 15.0));
        let (offset, scale) = toward_eye(feet, eye, 0.6);
        assert!((offset.length() - 0.6).abs() < 1e-5);
        let dir = (eye - feet).normalize();
        assert!(
            offset.normalize().distance(dir) < 1e-5,
            "along the line of sight: the feet stay in place on screen"
        );
        let head = feet + Vec3::Y * 0.4;
        let pulled_head = feet + offset + Vec3::Y * 0.4 * scale;
        let (a, b) = ((head - eye).normalize(), (pulled_head - eye).normalize());
        assert!(
            a.distance(b) < 1e-5,
            "the head too: same picture, just closer"
        );
        assert_eq!(
            toward_eye(feet, feet + Vec3::Y, 0.6),
            (Vec3::ZERO, 1.0),
            "camera right on top: left alone"
        );
    }

    #[test]
    fn glides_between_ticks_across_the_edge() {
        let p = glide((65280, 512), (256, 512), 0.5);
        assert!(p.x.abs() < 1e-4 || (p.x - 128.0).abs() < 1e-4, "{p:?}");
        assert_eq!(p.y, 1.0);
        assert_eq!(glide((0, 0), (512, 1024), 1.0), Vec2::new(1.0, 2.0));
        assert_eq!(
            glide((0, 0), (20 * 512, 0), 0.1),
            Vec2::new(20.0, 0.0),
            "teleported: no slide across the map"
        );
    }

    #[test]
    fn cells_to_world_units_wrap() {
        assert_eq!(world_units(Vec2::new(1.5, -0.5)), (768, 65280));
        assert_eq!(world_units(Vec2::new(128.0, 0.0)), (0, 0));
    }

    #[test]
    fn health_colours() {
        assert_eq!(health_color(1.0), Color::srgb(0.0, 1.0, 0.1));
        assert_eq!(health_color(0.5), Color::srgb(1.0, 1.0, 0.1));
        assert_eq!(health_color(0.0), Color::srgb(1.0, 0.0, 0.1));
    }

    #[test]
    fn quad_hangs_from_the_feet() {
        let m = sprite_quad(Vec2::new(30.0, 40.0), Vec2::new(15.0, 38.0));
        let pos = m
            .attribute(Mesh::ATTRIBUTE_POSITION)
            .unwrap()
            .as_float3()
            .unwrap();
        assert_eq!(pos[0], [-15.0 * PIXEL, 38.0 * PIXEL, 0.0]);
        assert!(
            (pos[2][1] + 2.0 * PIXEL).abs() < 1e-6,
            "2 px under the feet"
        );
    }
}
