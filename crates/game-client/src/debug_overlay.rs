//! The debug overlay (dev mode only, F4 or `DEBUG_OVERLAY=1`): outlines on the ground of the distances the
//! simulation decides by, drawn with gizmos (no meshes). Our own colours; nothing here is part of the game's look.

use crate::camera::{CameraRig, CurveParamsRes};
use crate::grounded::ground_point;
use crate::keymap::{DevMode, Shortcut, Shortcuts};
use crate::world::CurrentMap;
use bevy::camera::visibility::RenderLayers;
use bevy::prelude::*;
use game_core::challenge::{FIGHT_REACH, SHOVE_REACH};
use game_core::earthquake::SINK_RADIUS_CELLS;
use game_core::effect::EffectKind;
use game_core::erode::{JITTER_CELLS as ERODE_JITTER_CELLS, RADIUS_CELLS as ERODE_RADIUS_CELLS};
use game_core::firestorm::AREA_CELLS as FIRESTORM_AREA_CELLS;
use game_core::flatten::RADIUS_SQ as FLATTEN_RADIUS_SQ;
use game_core::melee::{MELEE_LEASH, RING_RADIUS};
use game_core::nearest::BLOCK_HALF_CELLS;
use game_core::sunken::REACH as ISLAND_REACH;
use game_core::swamp::HALF as SWAMP_HALF;
use game_core::swarm::LEASH_CELLS as SWARM_LEASH_CELLS;
use game_core::unit::Action;
use game_core::volcano::{RIM_RADIUS_CELLS, SHAKE_RADIUS_CELLS, SLOPE_RADIUS_CELLS};
use pop3_format::WORLD_UNITS_PER_CELL;
use std::f32::consts::TAU;

/// Lift above the ground, cells.
const LIFT: f32 = 0.03;
/// Points per circle, and per side of a square.
const CIRCLE_POINTS: usize = 48;
const SIDE_POINTS: usize = 8;
const CHALLENGE: Color = Color::srgb(1.0, 0.55, 0.1);
const MELEE: Color = Color::srgb(0.95, 0.15, 0.15);
const SERMON: Color = Color::srgb(0.75, 0.4, 1.0);
const WEAR: Color = Color::srgb(0.85, 0.1, 0.1);
const SIGHT: Color = Color::srgb(1.0, 0.9, 0.2);
const BOLT: Color = Color::srgb(0.3, 0.6, 1.0);
const SPELL: Color = Color::srgb(0.6, 0.9, 0.3);
const ASHES: Color = Color::srgb(0.6, 0.6, 0.6);
const WEAR_BACK: Color = Color::srgb(0.3, 0.3, 0.3);
const PATROL: Color = Color::srgb(0.3, 0.9, 0.9);
const FORMATION: Color = Color::srgb(0.95, 0.6, 0.95);
const FORMATION_WEDGE: Color = Color::srgb(1.0, 0.75, 0.3);
const PUSH: Color = Color::srgb(1.0, 0.25, 0.6);
/// A blast push's arrow: as long as that many turns of the velocity it added would carry the person.
const PUSH_ARROW_TICKS: f32 = 4.0;
/// Height units per cell, to stand a push's vertical part (one turn of it: four would tower over the view) up.
const HEIGHT_UNITS_PER_CELL: f32 = 256.0;
/// The wear bar: its height over the ground and its length, cells.
const BAR_LIFT: f32 = 1.2;
const BAR_LENGTH: f32 = 1.0;
/// A sermon's failed-attempt ticks: their height above the bar and their spacing, cells.
const ATTEMPT_TICK: f32 = 0.18;
const ATTEMPT_SPACING: f32 = 0.12;
/// A fighter's place: a small circle, cells.
const PLACE_MARK: f32 = 0.06;
/// How long a formation's heading arrow is, cells.
const FORMATION_ARROW: f32 = 1.5;

#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShowOverlay(pub bool);

pub struct DebugOverlayPlugin;

impl Plugin for DebugOverlayPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(ShowOverlay(
            std::env::var("DEBUG_OVERLAY").is_ok_and(|v| v == "1"),
        ))
        .add_systems(Startup, gizmo_layer)
        .add_systems(Update, (toggle, draw).chain());
    }
}

/// Gizmos on their own layer, which only the game camera's ground view sees (`planet_view::GIZMO_LAYER`).
fn gizmo_layer(mut store: ResMut<GizmoConfigStore>) {
    store
        .config_mut::<DefaultGizmoConfigGroup>()
        .0
        .render_layers = RenderLayers::layer(crate::planet_view::GIZMO_LAYER);
}

fn toggle(shortcuts: Shortcuts, mut show: ResMut<ShowOverlay>) {
    if shortcuts.just_pressed(Shortcut::DebugOverlay) {
        show.0 = !show.0;
    }
}

/// A world position (world units) in cells.
pub fn cells((x, z): (u16, u16)) -> Vec2 {
    Vec2::new(x as f32, z as f32) / WORLD_UNITS_PER_CELL as f32
}

/// A world distance in cells.
pub fn cells_of(units: i32) -> f32 {
    units as f32 / WORLD_UNITS_PER_CELL as f32
}

/// The closed outline of a circle of `radius` around `centre`, first point repeated last.
pub fn outline_circle(centre: Vec2, radius: f32) -> Vec<Vec2> {
    (0..=CIRCLE_POINTS)
        .map(|k| centre + Vec2::from_angle(k as f32 * TAU / CIRCLE_POINTS as f32) * radius)
        .collect()
}

/// A straight segment from `a` to `a + delta` (cells), sampled along its length so it follows the ground instead
/// of just interpolating the height between its two ends.
pub fn line_cells(a: Vec2, delta: Vec2) -> Vec<Vec2> {
    (0..=SIDE_POINTS)
        .map(|k| a + delta * (k as f32 / SIDE_POINTS as f32))
        .collect()
}

/// The closed outline of the square `half` each side of `centre`, sampled along its sides to follow the ground.
pub fn outline_square(centre: Vec2, half: f32) -> Vec<Vec2> {
    let corners = [
        Vec2::new(-half, -half),
        Vec2::new(half, -half),
        Vec2::new(half, half),
        Vec2::new(-half, half),
        Vec2::new(-half, -half),
    ];
    let mut points: Vec<Vec2> = corners
        .windows(2)
        .flat_map(|w| {
            (0..SIDE_POINTS).map(move |k| centre + w[0].lerp(w[1], k as f32 / SIDE_POINTS as f32))
        })
        .collect();
    points.push(centre + corners[0]);
    points
}

fn draw(
    show: Res<ShowOverlay>,
    dev: Res<DevMode>,
    map: Res<CurrentMap>,
    rig: Res<CameraRig>,
    params: Res<CurveParamsRes>,
    mut gizmos: Gizmos,
) {
    if !(show.0 && dev.0) {
        return;
    }
    let map = &map.0;
    let on_ground = |p: Vec2| ground_point(&map.terrain, rig.focus, &params.0, p) + Vec3::Y * LIFT;
    let mut outline = |points: Vec<Vec2>, color: Color| {
        gizmos.linestrip(points.into_iter().map(on_ground), color)
    };
    for (_, e) in map.effects.iter() {
        let at = cells((e.x, e.z));
        match &e.kind {
            EffectKind::SimpleBlast(b) => {
                if let Some(r) = b.radius_cells() {
                    outline(outline_circle(at, r), SPELL);
                }
            }
            EffectKind::PanickingBlast(b) => {
                if let Some(r) = b.radius_cells() {
                    outline(outline_circle(at, r), SPELL);
                }
            }
            EffectKind::Flatten(_) => {
                outline(outline_circle(at, (FLATTEN_RADIUS_SQ as f32).sqrt()), SPELL)
            }
            EffectKind::Erode(_) => outline(
                outline_square(at, (ERODE_JITTER_CELLS + ERODE_RADIUS_CELLS) as f32),
                SPELL,
            ),
            EffectKind::Swamp(_) => outline(outline_square(at, SWAMP_HALF as f32 + 0.5), SPELL),
            EffectKind::Convert(c) => outline(
                outline_square(at.floor() + Vec2::splat(0.5), c.reach() as f32 + 0.5),
                SPELL,
            ),
            EffectKind::Hypnotism(_) | EffectKind::GhostArmy(_) => {
                outline(outline_square(at, BLOCK_HALF_CELLS), SPELL)
            }
            EffectKind::Volcano(_) => {
                outline(outline_circle(at, RIM_RADIUS_CELLS), SPELL);
                outline(
                    outline_circle(at, SLOPE_RADIUS_CELLS),
                    SPELL.with_alpha(0.6),
                );
                outline(
                    outline_circle(at, SHAKE_RADIUS_CELLS),
                    SPELL.with_alpha(0.3),
                );
            }
            EffectKind::Earthquake(_) => {
                outline(outline_circle(at, SINK_RADIUS_CELLS as f32), SPELL)
            }
            EffectKind::IslandRise(_) => outline(
                outline_square(at.floor() + Vec2::splat(0.5), ISLAND_REACH as f32 + 0.5),
                SPELL,
            ),
            EffectKind::Firestorm(_) => {
                outline(outline_square(at, FIRESTORM_AREA_CELLS as f32), SPELL)
            }
            EffectKind::Lightning(_) => outline(outline_square(at, 0.5), SPELL),
            EffectKind::Swarm(s) => {
                outline(
                    outline_circle(at, SWARM_LEASH_CELLS as f32),
                    SPELL.with_alpha(0.4),
                );
                outline(outline_square(cells(s.pos()), 1.5), SPELL);
            }
            EffectKind::Whirlwind(w) => {
                if let Some(bottom) = w.segments().last() {
                    outline(
                        outline_square(cells((bottom.x, bottom.z)).floor() + Vec2::splat(0.5), 0.5),
                        SPELL,
                    );
                }
            }
            EffectKind::LandBridge(_)
            | EffectKind::WhirlwindDust(_)
            | EffectKind::Lava(_)
            | EffectKind::Smoke
            | EffectKind::AshSmoke
            | EffectKind::GroundFire
            | EffectKind::BuildingFire { .. }
            | EffectKind::Explosion
            | EffectKind::Splash
            | EffectKind::Firebrand { .. }
            | EffectKind::AngelOfDeath(_)
            | EffectKind::AngelOfDeathShockwave(_) => {}
        }
    }
    for (_, c) in map.coordinators.challenges.iter() {
        let (Some(a), Some(t)) = (map.unit(c.attacker), map.unit(c.target)) else {
            continue;
        };
        let (a, t) = (cells((a.x, a.z)), cells((t.x, t.z)));
        outline(line_cells(a, torus_delta_cells(a, t)), CHALLENGE);
        outline(outline_circle(t, cells_of(FIGHT_REACH)), CHALLENGE);
        outline(
            outline_square(t, cells_of(SHOVE_REACH)),
            CHALLENGE.with_alpha(0.5),
        );
    }
    let lift_bar = |p: Vec2| on_ground(p) + Vec3::Y * BAR_LIFT;
    // Screen right at the current yaw, so every bar reads left-to-right under the camera, not the world's.
    let right = rig.right();
    for b in map.buildings.iter().filter(|b| b.wear > 0) {
        let Some(limit) = game_core::wreck::wear_limit(b.kind) else {
            continue;
        };
        let (start, fill) = bar(cells(b.centre()), b.wear as u32, limit as u32, right);
        gizmos.line(
            lift_bar(start),
            lift_bar(start + right * BAR_LENGTH),
            WEAR_BACK,
        );
        gizmos.line(lift_bar(start), lift_bar(start + fill), WEAR);
    }
    // A listener's progress to its next conversion chance (`Action::Listening::left`, sermon.rs): fills up, then
    // resets; a tick above the bar per check already missed, so a sermon stuck resetting still reads as making
    // progress.
    for l in &map.units {
        let Action::Listening { left, attempts, .. } = l.action else {
            continue;
        };
        let (start, fill) = bar(
            cells((l.x, l.z)),
            left.done().get(),
            left.total().get(),
            right,
        );
        gizmos.line(
            lift_bar(start),
            lift_bar(start + right * BAR_LENGTH),
            WEAR_BACK,
        );
        gizmos.line(lift_bar(start), lift_bar(start + fill), SERMON);
        for n in 0..attempts {
            let base =
                lift_bar(start + right * (ATTEMPT_SPACING * n as f32 + ATTEMPT_SPACING / 2.0));
            gizmos.line(base, base + Vec3::Y * ATTEMPT_TICK, SERMON);
        }
    }
    for push in push_totals(&map.blast_pushes) {
        let alpha =
            1.0 - map.now.since(push.at) as f32 / game_core::map::BLAST_PUSH_MEMORY.get() as f32;
        let colour = PUSH.with_alpha(alpha.clamp(0.2, 1.0));
        let from = cells(push.from);
        let centre = cells(push.centre);
        gizmos.linestrip(
            line_cells(centre, torus_delta_cells(centre, from))
                .into_iter()
                .map(on_ground),
            colour.with_alpha(0.25 * alpha.max(0.2)),
        );
        let (end, head) = push_arrow(from, push.vel);
        gizmos.linestrip(
            line_cells(from, end - from).into_iter().map(on_ground),
            colour,
        );
        for wing in head {
            gizmos.linestrip(
                line_cells(end, wing - end).into_iter().map(on_ground),
                colour,
            );
        }
        let base = on_ground(from);
        gizmos.line(
            base,
            base + Vec3::Y * push.vel.y as f32 / HEIGHT_UNITS_PER_CELL,
            colour,
        );
        for n in 0..push.count {
            gizmos.circle(
                Isometry3d::new(
                    base + Vec3::Y * 0.05 * (n + 1) as f32,
                    Quat::from_rotation_x(TAU / 4.0),
                ),
                0.04,
                colour,
            );
        }
    }
    let mut outline = |points: Vec<Vec2>, color: Color| {
        gizmos.linestrip(points.into_iter().map(on_ground), color)
    };
    for u in &map.units {
        let (x, z) = u.cell();
        let cell = Vec2::new(x as f32 + 0.5, z as f32 + 0.5);
        if u.kind.stats().throws && u.is_alive() {
            outline(
                outline_square(
                    cells((u.x, u.z)),
                    cells_of(game_core::firebolt::bolt_reach(map.altitude(u), false)),
                ),
                BOLT.with_alpha(0.5),
            );
        }
        if let Some(sight) = map.looking(u).filter(|&s| s > 0) {
            outline(outline_square(cell, sight_half(sight)), SIGHT);
        }
    }
    for (_, b) in map.bolts.iter() {
        let at = cells(b.at);
        outline(
            line_cells(at, torus_delta_cells(at, cells((b.aim.0, b.aim.1)))),
            BOLT,
        );
    }
    for p in &map.ashes.patches {
        let fade = (p.darkness - game_core::ashes::FADED) as f32
            / (game_core::ashes::DARK - game_core::ashes::FADED) as f32;
        for &(x, z) in &p.cells {
            outline(
                outline_square(Vec2::new(x as f32 + 0.5, z as f32 + 0.5), 0.5),
                ASHES.with_alpha(0.3 + 0.7 * fade),
            );
        }
    }
    for l in &map.units {
        let Action::Listening { preacher, .. } = l.action else {
            continue;
        };
        let Some(p) = map.unit(preacher) else {
            continue;
        };
        let p = cells((p.x, p.z));
        outline(
            line_cells(p, torus_delta_cells(p, cells((l.x, l.z)))),
            SERMON,
        );
    }
    for (id, m) in map.coordinators.melees.iter() {
        let at = cells(m.at);
        outline(outline_circle(at, cells_of(RING_RADIUS)), MELEE);
        outline(
            outline_circle(at, cells_of(MELEE_LEASH)),
            MELEE.with_alpha(0.4),
        );
        for u in &map.units {
            if let Action::Melee { melee, place, .. } = u.action
                && melee == id
            {
                outline(outline_circle(cells(place), PLACE_MARK), MELEE);
                let pos = cells((u.x, u.z));
                outline(
                    line_cells(pos, torus_delta_cells(pos, cells(place))),
                    MELEE.with_alpha(0.6),
                );
            }
        }
    }
    for (points, colour) in formation_marks(map) {
        outline(points, colour);
    }
    for u in &map.units {
        let points: Vec<Vec2> = u
            .queued_patrol()
            .iter()
            .filter_map(|id| patrol_point_at(map, id))
            .map(cells)
            .collect();
        for &p in &points {
            outline(outline_circle(p, PLACE_MARK), PATROL);
        }
        if let Some(&first) = points.first() {
            outline(points.iter().copied().chain([first]).collect(), PATROL);
        }
    }
}

/// A person's pushes from one blast, added up: what it was launched with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PushTotal {
    pub at: game_core::time::Tick,
    pub from: (u16, u16),
    pub centre: (u16, u16),
    pub vel: game_core::motion::Velocity,
    pub count: u32,
}

/// `pushes` grouped by person and blast centre, in order of their first push.
pub fn push_totals(pushes: &[game_core::map::BlastPush]) -> Vec<PushTotal> {
    let mut totals: Vec<(game_core::unit::UnitId, PushTotal)> = Vec::new();
    for p in pushes {
        match totals
            .iter_mut()
            .find(|(unit, t)| *unit == p.unit && t.centre == p.centre)
        {
            Some((_, t)) => {
                t.vel = game_core::motion::Velocity::new(
                    t.vel.x.saturating_add(p.vel.x),
                    t.vel.y.saturating_add(p.vel.y),
                    t.vel.z.saturating_add(p.vel.z),
                );
                (t.count, t.at) = (t.count + 1, p.at);
            }
            None => totals.push((
                p.unit,
                PushTotal {
                    at: p.at,
                    from: p.from,
                    centre: p.centre,
                    vel: p.vel,
                    count: 1,
                },
            )),
        }
    }
    totals.into_iter().map(|(_, t)| t).collect()
}

/// A push's horizontal arrow from `from` (cells): its tip (`PUSH_ARROW_TICKS` of the velocity) and the two ends
/// of its head.
pub fn push_arrow(from: Vec2, vel: game_core::motion::Velocity) -> (Vec2, [Vec2; 2]) {
    let along =
        Vec2::new(vel.x as f32, vel.z as f32) * PUSH_ARROW_TICKS / WORLD_UNITS_PER_CELL as f32;
    let end = from + along;
    let back = -along.normalize_or_zero() * 0.2;
    let side = back.perp() * 0.6;
    (end, [end + back + side, end + back - side])
}

/// What the overlay draws for formations (formation.rs), each a line strip and its colour, in the grid's colour or
/// the wedge's: the point with an arrow along the heading; a big ring round the leader; each member's slot, solid
/// when it is in place, faint with a bright line from the member when it is hurrying there; and round every walker
/// waiting to try again (`formation_cooldown`: after a try or leaving one), a ring fading as the wait runs out.
pub fn formation_marks(map: &game_core::map::GameMap) -> Vec<(Vec<Vec2>, Color)> {
    use game_core::formation::{COOLDOWN, IN_PLACE, Shape};
    let mut marks = Vec::new();
    for f in &map.formations {
        let colour = if f.shape == Shape::Wedge {
            FORMATION_WEDGE
        } else {
            FORMATION
        };
        let at = cells(f.at);
        marks.push((outline_circle(at, PLACE_MARK * 2.0), colour));
        let (s, c) = (
            game_core::angle::sin(f.heading) as f32,
            game_core::angle::cos(f.heading) as f32,
        );
        let along = Vec2::new(c, s) / game_core::angle::ONE as f32 * FORMATION_ARROW;
        let end = at + along;
        marks.push((line_cells(at, along), colour));
        let back = -along * 0.25;
        for side in [back.perp() * 0.6, -back.perp() * 0.6] {
            marks.push((line_cells(end, back + side), colour));
        }
        if let Some(leader) = f.leader().and_then(|l| map.unit(l)) {
            marks.push((
                outline_circle(cells((leader.x, leader.z)), PLACE_MARK * 3.0),
                colour,
            ));
        }
        for &(id, k) in &f.members {
            let Some(u) = map.unit(id) else { continue };
            let (pos, slot) = (cells((u.x, u.z)), cells(f.slot(k)));
            let in_place =
                game_core::map::torus_dist2((u.x, u.z), f.slot(k)) <= (IN_PLACE as i64).pow(2);
            marks.push((
                outline_circle(slot, PLACE_MARK),
                colour.with_alpha(if in_place { 1.0 } else { 0.4 }),
            ));
            if !in_place {
                marks.push((line_cells(pos, torus_delta_cells(pos, slot)), colour));
            }
        }
    }
    for u in map
        .units
        .iter()
        .filter(|u| u.formation_cooldown() > 0 && matches!(u.action, Action::Walking { .. }))
    {
        if map.formations.iter().any(|f| f.has(u.id)) {
            continue;
        }
        let left = u.formation_cooldown() as f32 / COOLDOWN as f32;
        marks.push((
            outline_circle(cells((u.x, u.z)), PLACE_MARK * 1.5),
            FORMATION.with_alpha(0.15 + 0.6 * left),
        ));
    }
    marks
}

/// Where a patrol point currently is, to draw it: a `GoTo`'s hidden point, or a live `Attack` target's
/// current position (a unit or a building); None if either is gone (pruned next tick regardless).
fn patrol_point_at(
    map: &game_core::map::GameMap,
    id: game_core::patrol::PatrolPointId,
) -> Option<(u16, u16)> {
    match map.patrol_points.get(id)?.action {
        game_core::patrol::PatrolAction::GoTo(hp) => map.hidden_points.get(hp).map(|p| (p.x, p.z)),
        game_core::patrol::PatrolAction::Ring { cell } => {
            Some(game_core::campfire::post_centre(cell))
        }
        game_core::patrol::PatrolAction::Attack(game_core::unit::Target::Unit(target)) => {
            map.unit(target).map(|u| (u.x, u.z))
        }
        game_core::patrol::PatrolAction::Attack(game_core::unit::Target::Building(target)) => map
            .building(target)
            .map(game_core::building::Building::centre),
    }
}

/// Half the side of the square of cells `sight` looks over, cells.
pub fn sight_half(sight: u8) -> f32 {
    (sight / 2) as f32 + 0.5
}

/// A progress bar centred over `centre`, laid out along `right` (wear, a sermon's countdown, ...): where it
/// starts, and the vector to its filled end, out of `BAR_LENGTH` along `right`.
pub fn bar(centre: Vec2, done: u32, total: u32, right: Vec2) -> (Vec2, Vec2) {
    (
        centre - right * BAR_LENGTH / 2.0,
        right * BAR_LENGTH * (done as f32 / total.max(1) as f32).min(1.0),
    )
}

/// From `a` to `b` (cells) the short way round the torus.
fn torus_delta_cells(a: Vec2, b: Vec2) -> Vec2 {
    let size = 65536.0 / WORLD_UNITS_PER_CELL as f32;
    let wrap = |d: f32| (d + size / 2.0).rem_euclid(size) - size / 2.0;
    Vec2::new(wrap(b.x - a.x), wrap(b.y - a.y))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_marching_formation_shows_its_point_heading_leader_and_slots() {
        use game_core::map::GameMap;
        use game_core::tribes::TribeId;
        use game_core::unit::{Order, UnitKind};
        let mut map = GameMap::sandbox_units();
        map.units.clear();
        map.trees.clear();
        let c = pop3_format::MAP_SIZE as i32 / 2;
        let to = game_core::slots::cell_centre((c + 14, c));
        for k in 0..3 {
            let u = map.spawn(
                TribeId::Blue,
                UnitKind::Brave,
                game_core::slots::cell_centre((c - 10, c + k)),
            );
            u.order(Order::MoveTo { x: to.0, z: to.1 });
        }
        assert!(formation_marks(&map).is_empty(), "nothing yet");
        for _ in 0..30 {
            map.tick();
        }
        assert_eq!(map.formations.len(), 1);
        let marks = formation_marks(&map);
        // The point, its arrow (shaft and two wings), the leader's ring, then three slots and some lines.
        assert!(marks.len() >= 8, "{}", marks.len());
        let f = &map.formations[0];
        let leader = map.unit(f.leader().unwrap()).unwrap();
        assert!(
            marks.iter().any(|(p, _)| p.len() == CIRCLE_POINTS + 1
                && (p[0] - cells((leader.x, leader.z))).length() > PLACE_MARK * 2.9),
            "the leader's big ring"
        );
        let shaft = &marks[1].0;
        assert!(
            (shaft.last().unwrap().x - shaft[0].x) > FORMATION_ARROW * 0.9,
            "the arrow points along +x"
        );
    }

    #[test]
    fn circles_and_squares_close_on_themselves() {
        let c = outline_circle(Vec2::new(10.0, 10.0), 2.0);
        assert!(
            c.iter()
                .all(|p| (p.distance(Vec2::new(10.0, 10.0)) - 2.0).abs() < 1e-4)
        );
        assert!(c[0].distance(*c.last().unwrap()) < 1e-4);
        let s = outline_square(Vec2::ZERO, 1.0);
        assert_eq!(s.len(), 4 * SIDE_POINTS + 1);
        assert!(
            s.iter().all(|p| p.x.abs().max(p.y.abs()) == 1.0),
            "on the square's sides"
        );
        assert_eq!(
            (s[0], *s.last().unwrap()),
            (Vec2::new(-1.0, -1.0), Vec2::new(-1.0, -1.0))
        );
    }

    #[test]
    fn a_line_is_sampled_along_its_length_not_just_its_ends() {
        let l = line_cells(Vec2::new(2.0, 2.0), Vec2::new(8.0, 0.0));
        assert_eq!(l.len(), SIDE_POINTS + 1);
        assert_eq!(l[0], Vec2::new(2.0, 2.0), "starts at a");
        assert_eq!(
            *l.last().unwrap(),
            Vec2::new(10.0, 2.0),
            "ends at a + delta"
        );
        assert_eq!(
            l[SIDE_POINTS / 2],
            Vec2::new(6.0, 2.0),
            "passes through points in between"
        );
    }

    #[test]
    fn the_sight_square_covers_whole_cells() {
        assert_eq!([0, 1, 3, 5].map(sight_half), [0.5, 0.5, 1.5, 2.5]);
    }

    #[test]
    fn a_progress_bar_fills_up_to_the_total() {
        assert_eq!(
            bar(Vec2::new(5.0, 5.0), 500, 2000, Vec2::X),
            (Vec2::new(4.5, 5.0), Vec2::new(0.25, 0.0)),
            "wear out of its limit"
        );
        assert_eq!(
            bar(Vec2::ZERO, 5000, 2000, Vec2::X).1,
            Vec2::X * BAR_LENGTH,
            "never past a full bar"
        );
        let left = game_core::time::Countdown::with_left(
            game_core::time::Ticks::new(500),
            game_core::time::Ticks::new(125),
        );
        assert_eq!(
            bar(Vec2::ZERO, left.done().get(), left.total().get(), Vec2::X).1,
            Vec2::new(0.75, 0.0),
            "a sermon's countdown, 3/4 of the way to its next check"
        );
    }

    #[test]
    fn a_progress_bar_follows_the_cameras_right() {
        let right = Vec2::new(0.0, 1.0);
        assert_eq!(
            bar(Vec2::new(5.0, 5.0), 500, 2000, right),
            (Vec2::new(5.0, 4.5), Vec2::new(0.0, 0.25)),
            "laid out along the given right, not the world's X axis"
        );
    }

    #[test]
    fn a_persons_pushes_from_one_blast_add_up() {
        use game_core::map::BlastPush;
        use game_core::motion::Velocity;
        let push = |unit: u32, centre, y| BlastPush {
            at: game_core::time::Tick::from_wire(unit),
            unit: game_core::id::Id::from_raw(unit),
            from: (0, 0),
            height: 0,
            centre,
            vel: Velocity::new(1, y, 2),
        };
        let totals = push_totals(&[
            push(1, (5, 5), 10),
            push(2, (5, 5), 3),
            push(1, (5, 5), 20),
            push(1, (9, 9), 1),
        ]);
        assert_eq!(
            totals
                .iter()
                .map(|t| (t.vel.y, t.count))
                .collect::<Vec<_>>(),
            [(30, 2), (3, 1), (1, 1)]
        );
        assert_eq!(totals[0].vel.x, 2);
    }

    #[test]
    fn a_push_arrow_points_along_its_velocity() {
        let (end, head) = push_arrow(Vec2::ZERO, game_core::motion::Velocity::new(0, 98, -128));
        assert_eq!(end, Vec2::new(0.0, -1.0));
        assert!(
            head.iter().all(|w| w.y > end.y),
            "the head's wings point back"
        );
        assert_eq!(
            push_arrow(Vec2::ONE, game_core::motion::Velocity::ZERO).0,
            Vec2::ONE
        );
    }

    #[test]
    fn the_short_way_across_the_edge() {
        assert_eq!(
            torus_delta_cells(Vec2::new(127.0, 0.0), Vec2::new(1.0, 0.0)),
            Vec2::new(2.0, 0.0)
        );
    }
}
