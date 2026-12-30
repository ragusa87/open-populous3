//! The Angel of Death itself (`game_core::unit::UnitKind::AngelOfDeath`, `game_core::angel_of_death::Flight`): a
//! world view of each living one, the original "winged death" object-bank mesh rather than a 2D unit sprite
//! (rev/angel-of-death.md "Angel of Death mechanics" "Visuals" and "Angel of Death flight pose, wing beat and dive").
//!
//! One textured mesh at a time, its pose's base object (`catalog::WINGED_DEATH_BEATING` while closing in and
//! carrying, `WINGED_DEATH_GLIDING` otherwise), its points replaced every drawn frame by the 12-frame loop of its
//! morph record (`pop3_format::morph`, key frames and half-way points). A pose change walks a 0..5 counter one step a
//! turn, the points snapping through the transition frames (`WINGED_DEATH_TRANSITION`) from the last loop frame,
//! then switches (`Wings`). Turned by its heading and tilted by the simulation's own pitch and bank, lifted to its
//! flight height, glided between ticks (`Track`, `[ours]`: whether the original interpolates is not traced). The
//! loop runs at 12 frames a second of game time (`[ours]`: the original's draw rate is not measured). With
//! `--no-original`, our own (`angel_kit`): a body and two wings flapping with the same loop, swept back while gliding.

use crate::audio::{PlaySound, SoundCue};
use crate::camera::CurveParamsRes;
use crate::game_frame::GameYaw;
use crate::grounded::Grounded;
use crate::original_models::{OriginalObjects, atlas_image, object_mesh, solid_part, to_mesh};
use crate::sim_time::SimNow;
use crate::views::{WorldView, sync_views};
use crate::world::{CurrentMap, LevelList};
use bevy::ecs::system::SystemParamItem;
use bevy::prelude::*;
use bevy::render::render_resource::Face;
use game_core::angel_of_death::Flight;
use game_core::angel_of_death::{APPEAR_TURNS, Phase, Viewpoint};
use game_core::angle::{Angle, TURN};
use game_core::map::GameMap;
use game_core::time::{Tick, Ticks};
use game_core::tribes::{Owner, TribeId};
use game_core::unit::{Action, Unit, UnitId, UnitKind, torus_delta};
use pop3_format::morph::{MorphFrame, morph_points};
use pop3_format::{Atlas, Morph, Morphs, Object, ObjectBank, Theme, WORLD_UNITS_PER_CELL, catalog};
use std::collections::BTreeMap;

/// Turns of the original a second, and its loop frames a second (`[ours]`: one a drawn frame in the original, its
/// draw rate not measured): one clock for both.
const CLOCK_RATE: f32 = 12.0;
/// The transition counter's two ends: gliding, beating.
const GLIDING_END: u8 = 0;
const BEATING_END: u8 = 5;
/// Drawn frames a transition step's one-shot takes to land.
const ONE_SHOT_STEPS: u32 = 2;
/// Our own angel's (`angel_kit`) flap and sweep amplitudes (radians), and its wings' hinges: aside of its middle and over
/// it, and ahead of it, cells.
const FLAP: f32 = 0.6;
const SWEEP: f32 = 0.7;
const HINGE: Vec3 = Vec3::new(0.09, 0.05, -0.06);

const DEFAULT_THEME: u8 = 0;

fn radians(steps: i32) -> f32 {
    steps as f32 * std::f32::consts::TAU / TURN as f32
}

/// Its two poses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pose {
    Beating,
    Gliding,
}

impl Pose {
    /// The pose it asks for in `action`: beating from the moment it commits to a grab until it releases its victim.
    pub fn of(action: &Action) -> Pose {
        match action {
            Action::Closing { wait, .. } if wait.left() == Ticks::ZERO => Pose::Beating,
            Action::Carrying { .. } => Pose::Beating,
            _ => Pose::Gliding,
        }
    }

    fn end(self) -> u8 {
        match self {
            Pose::Beating => BEATING_END,
            Pose::Gliding => GLIDING_END,
        }
    }

    pub fn base(self) -> usize {
        match self {
            Pose::Beating => catalog::WINGED_DEATH_BEATING,
            Pose::Gliding => catalog::WINGED_DEATH_GLIDING,
        }
    }
}

/// A one-shot morph: from `from` to `to` over `ONE_SHOT_STEPS` frames from clock `start`, then held.
#[derive(Clone, Copy, Debug, PartialEq)]
struct OneShot {
    from: usize,
    to: usize,
    start: f32,
}

/// Its wings: the pose drawn, the transition counter, when its loop restarted, the key frame it last showed and the
/// one-shot under way, all on the clock (`CLOCK_RATE` a second).
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct Wings {
    pub drawn: Pose,
    counter: u8,
    turns: i64,
    cycle_start: f32,
    current: usize,
    one_shot: Option<OneShot>,
    /// Out of its statue: one key frame of the glide, still, until it first beats its wings.
    held: bool,
    /// Loops begun so far: each beat of the wings is heard (`flap_sounds`).
    flaps: u32,
}

/// Frames of either pose's loop, a turn each on our clock.
const LOOP_FRAMES: i64 = CLOCK_RATE as i64;

impl Wings {
    /// Gliding, set at once.
    pub fn new(clock: f32) -> Self {
        Wings {
            drawn: Pose::Gliding,
            counter: GLIDING_END,
            turns: clock.floor() as i64,
            cycle_start: clock.floor(),
            current: catalog::WINGED_DEATH_GLIDING + 1,
            one_shot: None,
            held: false,
            flaps: 0,
        }
    }

    /// Held on the climb-out's key frame, gliding, set at once.
    pub fn hold(&mut self) {
        *self = Wings {
            drawn: Pose::Gliding,
            counter: GLIDING_END,
            current: catalog::WINGED_DEATH_CLIMB_OUT,
            one_shot: None,
            held: true,
            ..*self
        };
    }

    /// One turn at `clock` asking for `request`.
    pub fn step(&mut self, request: Pose, clock: f32) {
        self.held &= request == Pose::Gliding;
        if self.held {
            return;
        }
        let end = request.end();
        if self.counter == end {
            if self.drawn != request || self.one_shot.is_some() {
                (self.drawn, self.cycle_start, self.one_shot) = (request, clock, None);
            }
            let turns = (clock - self.cycle_start).round() as i64;
            self.flaps += turns.rem_euclid(LOOP_FRAMES).eq(&0) as u32;
            return;
        }
        self.counter = if end > self.counter {
            self.counter + 1
        } else {
            self.counter - 1
        };
        let to = catalog::WINGED_DEATH_TRANSITION[self.counter as usize / 2];
        self.one_shot = Some(OneShot {
            from: self.current,
            to,
            start: clock,
        });
    }

    /// Every turn from the last one stepped up to `clock`, asking for `request` (at most a second's worth).
    pub fn advance(&mut self, request: Pose, clock: f32) {
        let now = clock.floor() as i64;
        self.turns = self.turns.max(now - CLOCK_RATE as i64);
        while self.turns < now {
            self.turns += 1;
            self.step(request, self.turns as f32);
        }
    }

    /// The morph shown at `clock`: the one-shot under way, else the loop of `morph`, remembering its key frame.
    pub fn shown(&mut self, morph: &Morph, clock: f32) -> Option<MorphFrame> {
        if self.held {
            return Some(MorphFrame {
                from: self.current,
                to: self.current,
                num: 0,
                den: 1,
            });
        }
        if let Some(o) = self.one_shot {
            let t = ((clock - o.start).max(0.0) as u32).min(ONE_SHOT_STEPS);
            return Some(MorphFrame {
                from: o.from,
                to: o.to,
                num: t,
                den: ONE_SHOT_STEPS,
            });
        }
        let frame = morph.frame((clock - self.cycle_start).max(0.0) as u32)?;
        self.current = frame.from;
        Some(frame)
    }

    /// The loop frame (0..`len`) at `clock`, None during a one-shot.
    pub fn loop_frame(&self, clock: f32, len: u32) -> Option<u32> {
        (self.one_shot.is_none() && !self.held && len > 0)
            .then(|| (clock - self.cycle_start).max(0.0) as u32 % len)
    }

    /// How far into gliding (1) from beating (0) it is: the counter's share.
    pub fn swept(&self) -> f32 {
        1.0 - self.counter as f32 / BEATING_END as f32
    }
}

/// `frame` of the bank's objects as a whole object: the base's faces, the points morphed.
pub fn posed(bank: &ObjectBank, base: usize, frame: MorphFrame) -> Option<Object> {
    let (base, from, to) = (
        bank.get(base)?,
        bank.objects.get(frame.from)?,
        bank.objects.get(frame.to)?,
    );
    if from.points.len() != base.points.len() || to.points.len() != base.points.len() {
        return None;
    }
    Some(Object {
        points: morph_points(&from.points, &to.points, frame.num, frame.den),
        faces: base.faces.clone(),
        scale: base.scale,
    })
}

/// The stand-in's wing angles (flap up, sweep back), radians: flapping with the loop while beating, swept back by
/// how far it is into gliding.
pub fn stand_in_wings(loop_frame: Option<u32>, swept: f32) -> (f32, f32) {
    let flap = loop_frame.map_or(0.0, |f| {
        (f as f32 / CLOCK_RATE * std::f32::consts::TAU).sin() * FLAP * (1.0 - swept)
    });
    (flap, SWEEP * swept)
}

/// How much of its size an appearing angel's body has: it grows from nothing over `GROW_TURNS` (rev/angel-of-death.md
/// "Angel of Death: end, kills, rivals, buildings and flight constants", spawn).
fn grown(phase: Phase) -> f32 {
    match phase {
        Phase::Appear { left } => {
            ((APPEAR_TURNS.saturating_sub(left)) as f32 / GROW_TURNS as f32).min(1.0)
        }
        _ => 1.0,
    }
}

/// What the simulation last had it at, to glide from: place, height, heading, pitch and bank.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Snap {
    at: (u16, u16),
    flight: Flight,
    /// How much of its size its body has, 0 to 1.
    grown: f32,
    /// Its time is up: it goes whole.
    leaving: bool,
}

impl Snap {
    fn of(u: &Unit) -> Snap {
        Snap {
            at: (u.x, u.z),
            flight: u.angel.map_or(Flight::default(), |a| a.flight),
            grown: u.angel.map_or(1.0, |a| grown(a.phase)),
            leaving: u
                .angel
                .is_some_and(|a| matches!(a.phase, Phase::Retire { .. })),
        }
    }
}

/// The two last snaps and the map tick of the newer one.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct Track {
    prev: Snap,
    cur: Snap,
    at: Tick,
}

impl Track {
    fn new(s: Snap, at: Tick) -> Self {
        Track {
            prev: s,
            cur: s,
            at,
        }
    }

    /// Takes the map's state at tick `now`, shifting the last one back once a tick.
    fn see(&mut self, s: Snap, now: Tick) {
        if now != self.at {
            (self.prev, self.at) = (self.cur, now);
        }
        self.cur = s;
    }

    /// Where it is drawn at `drawn`: from the previous snap to the newer one over the tick before it.
    fn glide(&self, drawn: SimNow) -> (Vec2, Flight, f32) {
        let t = (drawn.tick.since(self.at) as f32 + 1.0 + drawn.frac).clamp(0.0, 1.0);
        glide_snap(self.prev, self.cur, t)
    }

    /// How much of its size it is drawn at.
    fn size(&self, drawn: SimNow) -> f32 {
        let t = (drawn.tick.since(self.at) as f32 + 1.0 + drawn.frac).clamp(0.0, 1.0);
        self.prev.grown + (self.cur.grown - self.prev.grown) * t
    }

    /// Whether it breaks up when gone from the map: one whose time was up just goes.
    pub fn shatters(&self) -> bool {
        !self.cur.leaving
    }
}

/// `t` of the way from `a` to `b`: place in cells (at once on a jump over a cell), the flight's height and tilt, and
/// the heading (steps, fractional) the short way round.
pub fn glide_snap(a: Snap, b: Snap, t: f32) -> (Vec2, Flight, f32) {
    let at = crate::units::glide(a.at, b.at, t);
    let lerp = |x: i32, y: i32| (x as f32 + (y - x) as f32 * t).round() as i32;
    let heading = a.flight.heading.signed() as f32
        + Angle::new(
            b.flight
                .heading
                .steps()
                .wrapping_sub(a.flight.heading.steps())
                % TURN,
        )
        .signed() as f32
            * t;
    let flight = Flight {
        height: lerp(a.flight.height, b.flight.height),
        pitch: lerp(a.flight.pitch, b.flight.pitch),
        bank: lerp(a.flight.bank, b.flight.bank),
        ..b.flight
    };
    (at, flight, heading)
}

/// Whether two places are more than a cell apart along an axis.
fn far(a: (u16, u16), b: (u16, u16)) -> bool {
    torus_delta(a.0, b.0).unsigned_abs() > WORLD_UNITS_PER_CELL
        || torus_delta(a.1, b.1).unsigned_abs() > WORLD_UNITS_PER_CELL
}

/// How high its body is drawn over the ground at `at` (cells), render units.
fn lift(map: &GameMap, at: Vec2, height: i32, height_scale: f32) -> f32 {
    let w = |c: f32| (c * WORLD_UNITS_PER_CELL as f32).rem_euclid(65536.0) as u32;
    let ground = map
        .terrain
        .height_at(w(at.x), w(at.y), WORLD_UNITS_PER_CELL);
    (height - ground).max(0) as f32 * height_scale
}

/// Its body's own turn: yaw from its `heading` (steps, fractional), nose up by `pitch`, leaning by `bank` towards a
/// growing heading. Its nose is the mesh's −z.
pub fn body_rotation(heading: f32, pitch: i32, bank: i32) -> Quat {
    let yaw: Quat =
        GameYaw(std::f32::consts::FRAC_PI_2 - heading * std::f32::consts::TAU / TURN as f32).into();
    yaw * Quat::from_rotation_x(radians(pitch)) * Quat::from_rotation_z(radians(bank))
}

/// The morphs, the atlas and the per-tribe materials made so far (the atlas texture is theme-wide, like
/// `buildings`/`vehicles`).
#[derive(Resource, Default)]
pub struct AngelLook {
    theme: Option<u8>,
    atlas: Option<Handle<Image>>,
    morphs: Option<Option<Morphs>>,
    materials: Vec<(Owner, Handle<StandardMaterial>)>,
}

impl AngelLook {
    fn prepare(&mut self, theme: u8, levels: &LevelList, images: &mut Assets<Image>) {
        if self.theme != Some(theme) {
            self.theme = Some(theme);
            self.atlas = angel_atlas(levels, theme, images);
            self.materials.clear();
        }
        if self.morphs.is_none() {
            self.morphs = Some(
                levels
                    .original_art
                    .then(|| {
                        Morphs::load(&levels.objects_dir, 0)
                            .map_err(|e| warn!("angel of death morphs: {e}"))
                            .ok()
                    })
                    .flatten(),
            );
        }
    }

    fn morph(&self, pose: Pose) -> Option<&Morph> {
        self.morphs.as_ref()?.as_ref()?.for_base(pose.base())
    }

    /// The material of `owner`: the theme's atlas (tribe colour baked into the mesh's own UVs), or plain, the colours
    /// in the mesh's vertices (`angel_kit`).
    fn material(
        &mut self,
        owner: Owner,
        mats: &mut Assets<StandardMaterial>,
    ) -> Handle<StandardMaterial> {
        if let Some((_, m)) = self.materials.iter().find(|(o, _)| *o == owner) {
            return m.clone();
        }
        let m = mats.add(match &self.atlas {
            Some(tex) => StandardMaterial {
                base_color_texture: Some(tex.clone()),
                perceptual_roughness: 0.95,
                cull_mode: Some(Face::Back),
                ..default()
            },
            None => StandardMaterial {
                perceptual_roughness: 0.9,
                ..default()
            },
        });
        self.materials.push((owner, m.clone()));
        m
    }
}

/// The theme's atlas as a texture, None without original files.
fn angel_atlas(levels: &LevelList, theme: u8, images: &mut Assets<Image>) -> Option<Handle<Image>> {
    if !levels.original_art {
        return None;
    }
    let load = || -> Result<_, pop3_format::LevelError> {
        Ok((
            Atlas::load(&levels.data_dir, theme)?,
            Theme::load(&levels.data_dir, theme)?,
        ))
    };
    let (atlas, palette) = load()
        .map_err(|e| warn!("angel of death atlas for theme {theme}: {e}"))
        .ok()?;
    Some(images.add(atlas_image(&atlas, &palette.palette)))
}

/// The asset stores an angel's parts are made in.
#[derive(bevy::ecs::system::SystemParam)]
pub struct Assets3d<'w> {
    meshes: ResMut<'w, Assets<Mesh>>,
    materials: ResMut<'w, Assets<StandardMaterial>>,
    images: ResMut<'w, Assets<Image>>,
}

/// Where an angel holds its victim, in its view's own space (`Mouth::at`, under the view's scale and turn): the
/// tip of its head, moved with its glided height, heading and tilt (`units::pull_to_eye` draws the victim there).
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct Mouth {
    pub of: UnitId,
    pub at: Vec3,
}

/// The tip of the head among `positions` (a posed body): the frontmost point (−z) near its centre line, so never a
/// wing tip swept forward.
pub fn head_tip(positions: &[[f32; 3]]) -> Vec3 {
    let span = positions.iter().map(|p| p[0].abs()).fold(0.0, f32::max);
    positions
        .iter()
        .filter(|p| p[0].abs() <= span * 0.15)
        .map(|&p| Vec3::from(p))
        .min_by(|a, b| a.z.total_cmp(&b.z))
        .unwrap_or(Vec3::ZERO)
}

/// What its body is drawn with: the original's morphed mesh, or the stand-in's two wing pivots.
enum Body {
    Original { mesh: Handle<Mesh>, tribe: TribeId },
    StandIn { wings: [Entity; 2] },
}

/// One angel's view: the root (moved over the ground), its hull (lifted and turned) and its body.
#[derive(Component)]
pub struct AngelOfDeathView {
    me: Entity,
    hull: Entity,
    body: Body,
    born: Tick,
}

impl AngelOfDeathView {
    fn clock(&self, now: SimNow) -> f32 {
        now.secs_since(self.born).max(0.0) * CLOCK_RATE
    }
}

/// The original's mesh for the gliding pose's first loop frame, None without the files.
fn first_mesh(objects: &OriginalObjects, look: &AngelLook, tribe: TribeId) -> Option<Mesh> {
    let bank = objects.0.as_ref()?;
    let frame = look.morph(Pose::Gliding)?.frame(0)?;
    Some(to_mesh(object_mesh(
        &solid_part(&posed(bank, Pose::Gliding.base(), frame)?),
        tribe,
    )))
}

impl WorldView for AngelOfDeathView {
    type Model = Unit;
    type Params = (
        (
            Res<'static, CurrentMap>,
            Res<'static, CurveParamsRes>,
            Res<'static, LevelList>,
            Res<'static, OriginalObjects>,
        ),
        ResMut<'static, AngelLook>,
        Assets3d<'static>,
        Query<
            'static,
            'static,
            (
                &'static mut Grounded,
                &'static mut Track,
                &'static mut Wings,
                &'static mut Mouth,
            ),
        >,
        Query<'static, 'static, &'static mut Transform, Without<Grounded>>,
    );

    fn models(map: &GameMap) -> impl Iterator<Item = &Unit> {
        map.units
            .iter()
            .filter(|u| u.kind == UnitKind::AngelOfDeath)
    }

    fn id(u: &Unit) -> u32 {
        u.id.raw()
    }

    fn spawn(
        u: &Unit,
        view: &mut EntityCommands,
        ((map, params, levels, objects), look, assets, ..): &mut SystemParamItem<Self::Params>,
    ) -> Option<Self> {
        look.prepare(
            map.0.theme.unwrap_or(DEFAULT_THEME),
            levels,
            &mut assets.images,
        );
        let tribe = u.owner.tribe().unwrap_or(TribeId::Blue);
        let material = look.material(u.owner, &mut assets.materials);
        let snap = Snap::of(u);
        let me = view.id();
        let at = Vec2::new(u.x as f32, u.z as f32) / WORLD_UNITS_PER_CELL as f32;
        let pose = Transform::from_xyz(
            0.0,
            lift(&map.0, at, snap.flight.height, params.0.height_scale),
            0.0,
        )
        .with_rotation(body_rotation(snap.flight.heading.signed() as f32, 0, 0));
        view.insert((
            Grounded { at, half: 0.0 },
            Track::new(snap, map.0.now),
            Wings::new(0.0),
            Mouth {
                of: u.id,
                at: pose.transform_point(Vec3::NEG_Z * crate::angel_kit::MOUTH),
            },
            crate::object_scale::Scaled(crate::object_scale::ObjectGroup::Scenery),
            crate::hover::Hoverable::default(),
            Transform::default(),
            Visibility::Hidden,
        ));
        let original = first_mesh(objects, look, tribe).map(|m| assets.meshes.add(m));
        let (mut hull, mut wings) = (Entity::PLACEHOLDER, [Entity::PLACEHOLDER; 2]);
        view.with_children(|c| {
            let mut h = c.spawn((pose, Visibility::Inherited));
            match &original {
                Some(mesh) => {
                    h.with_children(|h| {
                        h.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(material.clone())));
                    });
                }
                None => {
                    let tribe = crate::sites::tribe_color(u.owner);
                    let body = assets.meshes.add(crate::angel_kit::body(tribe));
                    h.with_children(|h| {
                        h.spawn((Mesh3d(body), MeshMaterial3d(material.clone())));
                        for (k, side) in [-1.0f32, 1.0].into_iter().enumerate() {
                            let wing = assets.meshes.add(crate::angel_kit::wing(tribe, side));
                            wings[k] = h
                                .spawn((
                                    Mesh3d(wing),
                                    MeshMaterial3d(material.clone()),
                                    Transform::from_translation(HINGE * Vec3::new(side, 1.0, 1.0)),
                                    Visibility::Inherited,
                                ))
                                .id();
                        }
                    });
                }
            }
            hull = h.id();
        });
        let body = match original {
            Some(mesh) => Body::Original { mesh, tribe },
            None => Body::StandIn { wings },
        };
        Some(AngelOfDeathView {
            me,
            hull,
            body,
            born: map.0.now,
        })
    }

    fn update(
        &self,
        u: &Unit,
        now: SimNow,
        ((map, params, _, objects), look, assets, tracked, transforms): &mut SystemParamItem<
            Self::Params,
        >,
    ) {
        let Ok((mut g, mut track, mut wings, mut mouth)) = tracked.get_mut(self.me) else {
            return;
        };
        let snap = Snap::of(u);
        if far(track.cur.at, snap.at) {
            *track = Track::new(snap, map.0.now);
        }
        track.see(snap, map.0.now);
        let (at, flight, heading) = track.glide(now);
        g.at = at;
        let clock = self.clock(now);
        if u.angel
            .is_some_and(|a| matches!(a.phase, Phase::Statue | Phase::Rising { .. }))
        {
            wings.hold();
        }
        wings.advance(Pose::of(&u.action), clock);
        let mut tip = Vec3::NEG_Z * crate::angel_kit::MOUTH;
        if let Body::Original { mesh, tribe } = &self.body {
            let frame = look.morph(wings.drawn).and_then(|m| wings.shown(m, clock));
            if let Some(obj) = objects
                .0
                .as_ref()
                .zip(frame)
                .and_then(|(bank, frame)| posed(bank, wings.drawn.base(), frame))
            {
                let data = object_mesh(&solid_part(&obj), *tribe);
                tip = head_tip(&data.positions);
                assets.meshes.insert(mesh, to_mesh(data)).ok();
            }
        }
        if let Ok(mut t) = transforms.get_mut(self.hull) {
            t.translation.y = lift(&map.0, at, flight.height, params.0.height_scale);
            t.rotation = body_rotation(heading, flight.pitch, flight.bank);
            // Never quite nothing: a flat pose has no inverse.
            t.scale = Vec3::splat(track.size(now).max(0.01));
            mouth.at = t.transform_point(tip);
        }
        match &self.body {
            Body::Original { .. } => {}
            Body::StandIn { wings: pivots } => {
                let (flap, sweep) =
                    stand_in_wings(wings.loop_frame(clock, CLOCK_RATE as u32), wings.swept());
                for (k, side) in [-1.0f32, 1.0].into_iter().enumerate() {
                    if let Ok(mut t) = transforms.get_mut(pivots[k]) {
                        t.rotation = Quat::from_rotation_y(side * sweep)
                            * Quat::from_rotation_z(side * flap);
                    }
                }
            }
        }
    }
}

/// A puff of smoke (`effects::ROAR`) breathed out at `born` in `game`.
#[derive(Component)]
struct Breath {
    born: Tick,
    game: u32,
    puff: Entity,
}

/// How far from an appearing angel its puffs come out, cells, and how many a turn (rev/angel-of-death.md "Angel of Death:
/// end, kills, rivals, buildings and flight constants", spawn).
const APPEAR_REACH: f32 = 640.0 / WORLD_UNITS_PER_CELL as f32;
const APPEAR_PUFFS: u32 = 2;
/// Turns its body takes to grow to its size (same section).
const GROW_TURNS: u32 = 24;

/// Whether an Angel of Death is on its way to show itself, or soon will be: the simulation then needs to know where the
/// player looks.
fn wants_viewpoint(map: &GameMap) -> bool {
    use game_core::effect::EffectKind;
    !map.multiplayer
        && (map
            .effects
            .entries()
            .any(|(_, e)| matches!(e.kind, EffectKind::AngelOfDeath(_)))
            || map.units.iter().any(|u| {
                u.angel
                    .is_some_and(|a| matches!(a.phase, Phase::Appear { .. } | Phase::Show { .. }))
            }))
}

/// Where the camera looks, as the simulation takes it.
fn viewpoint(rig: &crate::camera::CameraRig) -> Viewpoint {
    let ahead = rig.forward();
    let steps = ahead.y.atan2(ahead.x) / std::f32::consts::TAU * TURN as f32;
    Viewpoint {
        at: crate::units::world_units(rig.focus),
        look: Angle::new((steps.round() as i32).rem_euclid(TURN as i32) as u32),
    }
}

/// Tells the simulation where the player looks (`Command::Look`) while an angel needs it, each time the camera moves.
fn tell_viewpoint(
    map: Res<CurrentMap>,
    rig: Res<crate::camera::CameraRig>,
    mut schedule: ResMut<crate::units::GameSchedule>,
    mut told: Local<Option<Viewpoint>>,
) {
    if !wants_viewpoint(&map.0) {
        *told = None;
        return;
    }
    let view = viewpoint(&rig);
    if told.is_none_or(|t| view.moved_from(&t)) {
        *told = Some(view);
        schedule.issue(game_core::command::Command::Look {
            player: crate::units::PLAYER,
            view,
        });
    }
}

/// Where the angel `u` gives off a puff of smoke this turn (`now`): offset over the ground (cells) and place in its
/// view, its `mouth` a turn it roars, `APPEAR_PUFFS` random spots about it a turn it appears.
fn puffs_out(u: &Unit, mouth: Vec3, now: Tick) -> Vec<(Vec2, Vec3)> {
    let Some(a) = u.angel else {
        return Vec::new();
    };
    let mut out = Vec::new();
    if a.roar > 0 {
        out.push((Vec2::ZERO, mouth));
    }
    if matches!(a.phase, Phase::Appear { .. }) {
        let draw = |k: u32| {
            crate::sim_time::seed(u.id.raw() ^ now.to_wire().wrapping_mul(8).wrapping_add(k)) * 2.0
                - 1.0
        };
        out.extend((0..APPEAR_PUFFS).map(|k| {
            let spot = Vec2::new(draw(2 * k), draw(2 * k + 1)) * APPEAR_REACH;
            (spot, Vec3::Y * mouth.y)
        }));
    }
    out
}

/// The smoke of the angels each turn (`puffs_out`), left behind as they fly on; each puff is posed from its own turn, then
/// gone.
#[allow(clippy::too_many_arguments)]
fn breathe(
    mut commands: Commands,
    map: Res<CurrentMap>,
    now: Res<SimNow>,
    clock: Res<crate::units::SimClock>,
    ball: Res<crate::smoke::SmokeBall>,
    angels: Query<(&Mouth, &Grounded, &crate::object_scale::Scaled)>,
    breaths: Query<(Entity, &Breath)>,
    mut puffs: Query<&mut crate::effects::Puff>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    mut last: Local<Option<Tick>>,
) {
    for (e, b) in &breaths {
        let secs = now.secs_since(b.born);
        if b.game != clock.game || secs > crate::effects::ROAR.life {
            commands.entity(e).despawn();
        } else if let Ok(mut puff) = puffs.get_mut(b.puff) {
            (puff.secs, puff.on) = (secs, true);
        }
    }
    if last.replace(map.0.now) == Some(map.0.now) {
        return;
    }
    for (mouth, grounded, scaled) in &angels {
        let out = map
            .0
            .unit(mouth.of)
            .map(|u| puffs_out(u, mouth.at, map.0.now));
        for (offset, origin) in out.into_iter().flatten() {
            let puff = commands
                .spawn((
                    crate::effects::Puff::new(crate::effects::ROAR, 0, origin),
                    Mesh3d(ball.0.clone()),
                    MeshMaterial3d(mats.add(StandardMaterial {
                        base_color: crate::smoke::COLOUR,
                        alpha_mode: AlphaMode::Blend,
                        unlit: true,
                        ..default()
                    })),
                    bevy::light::NotShadowCaster,
                    crate::hover::NoOutline,
                    Transform::default(),
                    Visibility::Hidden,
                ))
                .id();
            commands
                .spawn((
                    Breath {
                        born: map.0.now,
                        game: clock.game,
                        puff,
                    },
                    Grounded {
                        at: grounded.at + offset,
                        half: 0.0,
                    },
                    *scaled,
                    Transform::default(),
                    Visibility::Visible,
                ))
                .add_child(puff);
        }
    }
}

/// Its wings heard as each loop begins, in either pose (sound.md "Sound id table", 0xDB).
fn flap_sounds(
    angels: Query<(Entity, &Wings, &Grounded)>,
    mut before: Local<BTreeMap<Entity, u32>>,
    mut sounds: MessageWriter<PlaySound>,
) {
    let mut now = BTreeMap::new();
    for (e, wings, g) in &angels {
        if before.get(&e).is_some_and(|&f| f != wings.flaps) {
            sounds.write(PlaySound::at(SoundCue::AngelFlap, g.at));
        }
        now.insert(e, wings.flaps);
    }
    *before = now;
}

pub struct AngelOfDeathPlugin;

impl Plugin for AngelOfDeathPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<AngelLook>().add_systems(
            Update,
            (
                tell_viewpoint.before(crate::units::run_ticks),
                sync_views::<AngelOfDeathView>.after(crate::units::run_ticks),
                flap_sounds.in_set(crate::menu::Gameplay),
                breathe.after(sync_views::<AngelOfDeathView>),
            ),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_head_tip_is_the_frontmost_point_on_its_centre_line_not_a_forward_wing_tip() {
        let points = [
            [0.0, 0.0, 0.3],
            [0.05, 0.1, -0.4],
            [-1.0, 0.0, -0.6],
            [1.0, 0.2, 0.1],
            [0.0, -0.1, -0.2],
        ];
        assert_eq!(head_tip(&points), Vec3::new(0.05, 0.1, -0.4));
        assert_eq!(head_tip(&[]), Vec3::ZERO);
    }
    use game_core::time::Countdown;
    use game_core::unit::UnitId;

    fn obj(points: Vec<[i16; 3]>) -> Object {
        Object {
            points,
            faces: Vec::new(),
            scale: 0,
        }
    }

    fn angel_morph() -> Morph {
        Morph {
            base: 100,
            keys: (101..=106).collect(),
            steps: vec![1; 6],
        }
    }

    #[test]
    fn it_smokes_from_the_mouth_as_it_roars_and_round_it_as_it_appears() {
        let mut map = GameMap::sandbox_units();
        let id = map
            .spawn(TribeId::Red, UnitKind::AngelOfDeath, (64 * 512, 64 * 512))
            .id;
        let mouth = Vec3::new(0.0, 2.0, -0.5);
        let mut u = map.unit(id).unwrap().clone();
        u.angel = Some(game_core::angel_of_death::Angel::new(
            0,
            game_core::balance::Turns::new(100),
        ));
        let state = u.angel.as_mut().unwrap();
        (state.phase, state.roar) = (Phase::Hunt, 0);
        assert!(puffs_out(&u, mouth, map.now).is_empty(), "just hunting");
        u.angel.as_mut().unwrap().roar = 1;
        assert_eq!(puffs_out(&u, mouth, map.now), [(Vec2::ZERO, mouth)]);
        let state = u.angel.as_mut().unwrap();
        (state.roar, state.phase) = (0, Phase::Appear { left: 3 });
        let out = puffs_out(&u, mouth, map.now);
        assert_eq!(out.len(), 2);
        assert!(
            out.iter()
                .all(|(o, _)| o.abs().max_element() <= APPEAR_REACH)
        );
        assert_ne!(out[0], out[1]);
    }

    #[test]
    fn each_loop_of_the_wings_counts_a_flap_and_a_transition_none() {
        let mut w = Wings::new(0.0);
        (1..12).for_each(|t| w.step(Pose::Gliding, t as f32));
        assert_eq!(w.flaps, 0);
        w.step(Pose::Gliding, 12.0);
        assert_eq!(w.flaps, 1);
        (13..18).for_each(|t| w.step(Pose::Beating, t as f32));
        assert_eq!(w.flaps, 1, "snapping through the transition");
        w.step(Pose::Beating, 18.0);
        assert_eq!(w.flaps, 2, "its new loop begins");
    }

    #[test]
    fn out_of_its_statue_its_wings_are_still_until_they_first_beat() {
        let mut w = Wings::new(0.0);
        w.hold();
        (1..30).for_each(|t| w.step(Pose::Gliding, t as f32));
        let frame = w.shown(&angel_morph(), 30.5).unwrap();
        assert_eq!((frame.from, frame.to), (112, 112));
        assert_eq!((w.flaps, w.loop_frame(30.5, 12)), (0, None));
        w.step(Pose::Beating, 30.0);
        let frame = w.shown(&angel_morph(), 31.0).unwrap();
        assert_eq!((frame.from, frame.to), (112, 114), "on to the transition");
    }

    #[test]
    fn it_beats_its_wings_from_the_moment_it_commits_until_it_lets_go() {
        let target = UnitId::from_raw(1);
        assert_eq!(Pose::of(&Action::Hunting), Pose::Gliding);
        assert_eq!(
            Pose::of(&Action::Closing {
                target,
                wait: Countdown::new(Ticks::new(2))
            }),
            Pose::Gliding,
            "the standoff still glides"
        );
        assert_eq!(
            Pose::of(&Action::Closing {
                target,
                wait: Countdown::new(Ticks::ZERO)
            }),
            Pose::Beating
        );
        assert_eq!(
            Pose::of(&Action::Carrying {
                victim: target,
                left: Countdown::new(Ticks::new(28))
            }),
            Pose::Beating
        );
    }

    #[test]
    fn toward_beating_the_wings_snap_through_the_transition_frames_then_switch() {
        let mut w = Wings::new(0.0);
        let mut seen = Vec::new();
        for turn in 1..=6 {
            w.step(Pose::Beating, turn as f32);
            seen.push(w.one_shot.map(|o| o.to));
        }
        assert_eq!(
            seen,
            vec![Some(114), Some(115), Some(115), Some(116), Some(116), None]
        );
        assert_eq!(w.drawn, Pose::Beating, "switched on the 6th turn");
        assert_eq!(
            w.shown(&angel_morph(), 6.0),
            Some(MorphFrame {
                from: 101,
                to: 102,
                num: 0,
                den: 2
            }),
            "its loop from frame 0"
        );
    }

    #[test]
    fn toward_gliding_the_other_way_round_and_a_reversal_walks_back() {
        let mut w = Wings::new(0.0);
        (1..=6).for_each(|t| w.step(Pose::Beating, t as f32));
        let back: Vec<_> = (7..=12)
            .map(|t| {
                w.step(Pose::Gliding, t as f32);
                w.one_shot.map(|o| o.to)
            })
            .collect();
        assert_eq!(
            back,
            vec![Some(116), Some(115), Some(115), Some(114), Some(114), None]
        );
        assert_eq!(w.drawn, Pose::Gliding);
        let mut w = Wings::new(0.0);
        (1..=3).for_each(|t| w.step(Pose::Beating, t as f32));
        w.step(Pose::Gliding, 4.0);
        assert_eq!(
            (w.counter, w.drawn),
            (2, Pose::Gliding),
            "walked back a step, never having switched"
        );
    }

    #[test]
    fn a_one_shot_lands_in_two_frames_from_the_frozen_loop_frame_and_holds() {
        let mut w = Wings::new(0.0);
        let m = angel_morph();
        assert_eq!(
            w.shown(&m, 3.0).unwrap().from,
            102,
            "loop frame 3: from key 102"
        );
        w.step(Pose::Beating, 3.0);
        assert_eq!(
            w.shown(&m, 3.0),
            Some(MorphFrame {
                from: 102,
                to: 114,
                num: 0,
                den: 2
            })
        );
        assert_eq!(w.shown(&m, 4.5).unwrap().num, 1);
        assert_eq!(w.shown(&m, 9.0).unwrap().num, 2, "held");
    }

    #[test]
    fn the_loop_wraps_every_twelve_frames() {
        let mut w = Wings::new(0.0);
        let m = angel_morph();
        assert_eq!(w.shown(&m, 0.0), w.shown(&m, 12.0));
        assert_eq!(w.loop_frame(13.5, 12), Some(1));
        w.step(Pose::Beating, 14.0);
        assert_eq!(w.loop_frame(14.0, 12), None, "not during a one-shot");
    }

    #[test]
    fn advancing_steps_every_turn_passed_once() {
        let mut w = Wings::new(0.0);
        w.advance(Pose::Beating, 2.7);
        assert_eq!(w.counter, 2);
        w.advance(Pose::Beating, 2.9);
        assert_eq!(w.counter, 2, "no new turn");
    }

    #[test]
    fn a_posed_frame_has_the_base_faces_and_points_between_two_keys() {
        let mut bank = ObjectBank {
            objects: vec![Object::default(); 117],
        };
        let face = pop3_format::Face {
            tile: Some(1),
            colour: 0,
            points: vec![0, 1, 2],
            uv: vec![(0, 0); 3],
            flags: 0,
            stages: 0,
        };
        bank.objects[100] = Object {
            points: vec![[0; 3]; 3],
            faces: vec![face.clone()],
            scale: 0,
        };
        bank.objects[101] = obj(vec![[0, 0, 0], [10, 0, 0], [0, 10, 0]]);
        bank.objects[102] = obj(vec![[0, 0, 0], [20, 0, 0], [0, 30, 0]]);
        let p = posed(
            &bank,
            100,
            MorphFrame {
                from: 101,
                to: 102,
                num: 1,
                den: 2,
            },
        )
        .unwrap();
        assert_eq!(p.points, vec![[0, 0, 0], [15, 0, 0], [0, 20, 0]]);
        assert_eq!(p.faces, vec![face]);
    }

    #[test]
    fn the_stand_in_flaps_while_beating_and_sweeps_back_gliding() {
        assert_eq!(stand_in_wings(Some(0), 0.0), (0.0, 0.0));
        assert!(
            (stand_in_wings(Some(3), 0.0).0 - FLAP).abs() < 1e-5,
            "a quarter loop: wings up"
        );
        assert_eq!(stand_in_wings(None, 1.0), (0.0, SWEEP));
    }

    #[test]
    fn its_body_grows_as_it_appears_and_it_breaks_up_unless_its_time_was_up() {
        assert_eq!(grown(Phase::Appear { left: APPEAR_TURNS }), 0.0);
        let half = APPEAR_TURNS - GROW_TURNS / 2;
        assert_eq!(grown(Phase::Appear { left: half }), 0.5);
        assert_eq!(grown(Phase::Appear { left: 1 }), 1.0);
        assert_eq!(grown(Phase::Hunt), 1.0);
        let whole = snap((0, 0), 0, 0);
        assert!(Track::new(whole, Tick::ZERO).shatters());
        let leaving = Snap {
            leaving: true,
            ..whole
        };
        assert!(!Track::new(leaving, Tick::ZERO).shatters());
    }

    fn snap(at: (u16, u16), heading: u32, height: i32) -> Snap {
        Snap {
            grown: 1.0,
            leaving: false,
            at,
            flight: Flight {
                heading: Angle::new(heading),
                height,
                ..Flight::default()
            },
        }
    }

    #[test]
    fn it_glides_between_ticks_the_short_way_round() {
        let (at, f, heading) =
            glide_snap(snap((512, 512), 2000, 100), snap((1024, 512), 40, 300), 0.5);
        assert_eq!(at, Vec2::new(1.5, 1.0));
        assert_eq!(f.height, 200);
        assert!(
            (heading - -4.0).abs() < 1e-3,
            "across 0, not round the long way: {heading}"
        );
    }

    #[test]
    fn a_track_glides_over_the_tick_before_its_newer_snap() {
        let mut t = Track::new(snap((0, 0), 0, 0), Tick::from_wire(10));
        t.see(snap((100, 0), 0, 0), Tick::from_wire(11));
        let (at, ..) = t.glide(SimNow {
            tick: Tick::from_wire(10),
            frac: 0.5,
        });
        assert_eq!(at.x, 50.0 / WORLD_UNITS_PER_CELL as f32);
        let (at, ..) = t.glide(SimNow {
            tick: Tick::from_wire(11),
            frac: 0.0,
        });
        assert_eq!(at.x, 100.0 / WORLD_UNITS_PER_CELL as f32);
    }

    #[test]
    fn lift_never_goes_below_the_ground() {
        let map = GameMap::sandbox_units();
        let ground = map.terrain.height_at(1024, 1024, WORLD_UNITS_PER_CELL);
        assert_eq!(lift(&map, Vec2::splat(2.0), ground + 600, 0.5), 300.0);
        assert_eq!(lift(&map, Vec2::splat(2.0), ground - 600, 0.5), 0.0);
    }

    /// A drawn direction back in the game's frame (x, up, z).
    fn game(r: Vec3) -> Vec3 {
        Vec3::new(r.x, r.y, -r.z)
    }

    #[test]
    fn the_body_turns_with_its_heading_and_tilts_nose_up_and_into_the_turn() {
        let nose = |h: f32, pitch: i32| game(body_rotation(h, pitch, 0) * Vec3::NEG_Z);
        assert!((nose(0.0, 0) - Vec3::X).length() < 1e-5, "heading 0 is +x");
        assert!(
            (nose(512.0, 0) - Vec3::Z).length() < 1e-5,
            "a quarter turn is +z"
        );
        assert!(nose(0.0, 256).y > 0.5, "pitch: nose up");
        let toward_turn = |bank: i32| game(body_rotation(0.0, 0, bank) * body_side());
        assert!(
            toward_turn(256).y < -0.5,
            "the wing on the side it turns to dips: {}",
            toward_turn(256)
        );
    }

    /// The local direction that points to game +z (where a growing heading turns) at heading 0.
    fn body_side() -> Vec3 {
        let r = body_rotation(0.0, 0, 0);
        let want = Vec3::from(crate::game_frame::GamePos(Vec3::Z));
        r.inverse() * want
    }
}
