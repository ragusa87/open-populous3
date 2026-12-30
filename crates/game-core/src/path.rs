//! Path finding on the cell grid (a torus): A* over the cells a mover can cross (land without
//! cliffs on foot, water cells by boat, anywhere by balloon), fastest rather than shortest (walkers
//! are slow uphill, so going around a hill can win), then straightened into a few waypoints.
//! Integer-only and deterministic (ties broken by cell index).

use crate::building::BuildingId;
use crate::terrain::Heightmap;
use crate::unit::{SLOPE_FACTOR_RANGE, is_sea, isqrt, slope_factor};
use crate::walkable;
use pop3_format::WORLD_UNITS_PER_CELL;
use std::cell::Cell;
use std::cmp::Reverse;
use std::collections::{BTreeMap, BinaryHeap, VecDeque};
use std::sync::Mutex;

const CELL: i32 = WORLD_UNITS_PER_CELL as i32;
/// Time to cross a cell on flat ground, straight and diagonally (path costs are in these units).
const STRAIGHT: u32 = 100;
const DIAGONAL: u32 = 141;
/// Straightened legs walk the slope sampled this often (world units, one flat-ground step).
const LEG_SAMPLE: i32 = 64;
/// Longest straightened leg, in cells: well under half the map, so the shortest way around the
/// torus between two waypoints is the leg that was checked.
const MAX_LEG_CELLS: i32 = 24;
const NEIGHBOURS: [(i32, i32); 8] = [
    (1, 0),
    (-1, 0),
    (0, 1),
    (0, -1),
    (1, 1),
    (1, -1),
    (-1, 1),
    (-1, -1),
];

/// The neighbours of `cell` (wrapped) a mover steps to, each with whether the step is diagonal: passable (`ok`), and a
/// diagonal only when both cells beside it are too (no cutting a corner past an impassable cell). Every search
/// here steps the same way, so a cell one finds reachable the others reach too.
fn steps(
    cell: (i32, i32),
    size: i32,
    ok: impl Fn((i32, i32)) -> bool,
) -> impl Iterator<Item = ((i32, i32), bool)> {
    let wrap = move |v: i32| match v {
        -1 => size - 1,
        v if v == size => 0,
        v => v,
    };
    let to = move |(dx, dz): (i32, i32)| (wrap(cell.0 + dx), wrap(cell.1 + dz));
    // The 4 straight ones, first in `NEIGHBOURS`: +x, -x, +z, -z.
    let beside: [bool; 4] = std::array::from_fn(|k| ok(to(NEIGHBOURS[k])));
    NEIGHBOURS
        .into_iter()
        .enumerate()
        .filter_map(move |(k, (dx, dz))| {
            let next = to((dx, dz));
            let diagonal = k >= 4;
            let open = if diagonal {
                beside[(dx < 0) as usize] && beside[2 + (dz < 0) as usize] && ok(next)
            } else {
                beside[k]
            };
            open.then_some((next, diagonal))
        })
}

/// How a mover crosses the map.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Mobility {
    /// On foot: land with a quarter gentle enough to stand on (`walkable::any_gentle`).
    Walk,
    /// Boats: water cells only (all four corners at sea level); walkers board them from the land next to them.
    Sail,
    /// Balloons: anywhere.
    Fly,
}

impl Mobility {
    pub fn passable(self, terrain: &Heightmap, cell: (i32, i32)) -> bool {
        match self {
            Mobility::Walk => !is_sea(terrain, cell) && walkable::any_gentle(terrain, cell),
            Mobility::Sail => is_sea(terrain, cell),
            Mobility::Fly => true,
        }
    }

    /// Time to cover `dist` (any length unit) climbing `rise` over it, `cell` being one cell in
    /// that unit: walkers follow `slope_speed`, vehicles ignore slopes.
    fn time(self, dist: i64, rise: i64, cell: i64) -> i64 {
        match self {
            Mobility::Walk if dist > 0 => {
                dist * 256 / slope_factor((rise * cell / dist) as i32) as i64
            }
            _ => dist,
        }
    }
}

/// The ground movers cross: the terrain, and for walkers the walls of the buildings standing on it.
pub trait Ground {
    fn terrain(&self) -> &Heightmap;

    /// A building's wall stands in `cell` (wrapped) and walkers may not cross it.
    fn walled(&self, _cell: (i32, i32)) -> bool {
        false
    }

    /// What makes `cell` (wrapped) unwalkable whatever its slope, if anything.
    fn blocked(&self, _cell: (i32, i32)) -> Option<Blocker> {
        None
    }

    /// Changes whenever what can be crossed does: walkers replan.
    fn revision(&self) -> (u32, u32) {
        (self.terrain().revision(), 0)
    }

    fn passable(&self, mob: Mobility, cell: (i32, i32)) -> bool {
        mob.passable(self.terrain(), cell)
            && !(mob == Mobility::Walk && (self.walled(cell) || self.blocked(cell).is_some()))
    }
    /// The searches that failed lately, if this ground remembers them (`FailedRoutes`).
    fn failed_routes(&self) -> Option<&SharedFailedRoutes> {
        None
    }

    /// Which of it walkers can go between, if this ground keeps that (`Regions`).
    fn regions(&self) -> Option<&SharedRegions> {
        None
    }

    /// Whether the routes found on it suit any other walker (`FoundRoute`): not one's inside a building.
    fn common(&self) -> bool {
        false
    }
}

/// `FailedRoutes` behind a lock, so the map that owns it stays shareable; locked only for a lookup or an entry.
#[derive(Debug, Default)]
pub struct SharedFailedRoutes(Mutex<FailedRoutes>);

impl SharedFailedRoutes {
    pub fn get(&self) -> std::sync::MutexGuard<'_, FailedRoutes> {
        self.0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    pub fn get_mut(&mut self) -> &mut FailedRoutes {
        self.0
            .get_mut()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

impl Clone for SharedFailedRoutes {
    fn clone(&self) -> Self {
        SharedFailedRoutes(Mutex::new(self.get().clone()))
    }
}

impl serde::Serialize for SharedFailedRoutes {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        self.get().serialize(s)
    }
}

impl<'de> serde::Deserialize<'de> for SharedFailedRoutes {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        FailedRoutes::deserialize(d).map(|f| SharedFailedRoutes(Mutex::new(f)))
    }
}

/// How long a failed search is remembered, turns, and how many are (rev/people.md "Route planning and following":
/// the 8-slot failed-route cache, 16 turns).
pub const FAILED_ROUTE_TURNS: u32 = 16;
pub const FAILED_ROUTE_SLOTS: usize = 8;

/// The failed-route cache: the last searches between two cells that found no route; another between the same two
/// cells within `FAILED_ROUTE_TURNS` fails at once. The oldest slot is replaced.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct FailedRoutes {
    /// The current turn (`GameMap::tick` sets it).
    pub now: u32,
    slots: Vec<FailedRoute>,
    /// The routes found lately, for a group sent to one place.
    #[serde(default)]
    found: Vec<FoundRoute>,
}

/// How long a found route is offered to others, turns, and how many are kept [ours: the original offers any route
/// still walked].
const FOUND_ROUTE_TURNS: u32 = 16;
const FOUND_ROUTE_SLOTS: usize = 32;

/// A route others may take instead of searching (rev/people.md "Route planning and following", `find_shared_route`
/// [exe]): to the same goal cell from the same cell or one next to its start.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
struct FoundRoute {
    mob: Mobility,
    from: (i32, i32),
    to: (i32, i32),
    /// The ground it was found on (`Ground::revision`).
    ground: (u32, u32),
    at: u32,
    points: Vec<(u16, u16)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
struct FailedRoute {
    from: (i32, i32),
    to: (i32, i32),
    mob: Mobility,
    at: u32,
}

impl FailedRoutes {
    /// Whether a search from cell `from` to cell `to` failed within the last `FAILED_ROUTE_TURNS`.
    pub fn failed(&self, mob: Mobility, from: (i32, i32), to: (i32, i32)) -> bool {
        self.slots.iter().any(|f| {
            (f.from, f.to, f.mob) == (from, to, mob)
                && self.now.wrapping_sub(f.at) < FAILED_ROUTE_TURNS
        })
    }

    /// Keeps a route found, in place of the oldest.
    fn keep(&mut self, route: FoundRoute) {
        if self.found.len() >= FOUND_ROUTE_SLOTS {
            self.found.remove(0);
        }
        self.found.push(route);
    }

    /// The last route found from a cell next to `from` to the cell `to` on this very ground.
    fn like(
        &self,
        mob: Mobility,
        from: (i32, i32),
        to: (i32, i32),
        ground: (u32, u32),
        size: i32,
    ) -> Option<&FoundRoute> {
        let next = |a: i32, b: i32| (a - b + 1).rem_euclid(size) <= 2;
        self.found.iter().rev().find(|f| {
            (f.mob, f.to, f.ground) == (mob, to, ground)
                && next(f.from.0, from.0)
                && next(f.from.1, from.1)
                && self.now.wrapping_sub(f.at) < FOUND_ROUTE_TURNS
        })
    }

    pub fn remember(&mut self, mob: Mobility, from: (i32, i32), to: (i32, i32)) {
        let entry = FailedRoute {
            from,
            to,
            mob,
            at: self.now,
        };
        if self.slots.len() < FAILED_ROUTE_SLOTS {
            self.slots.push(entry);
        } else if let Some(oldest) = self.slots.iter_mut().min_by_key(|f| f.at) {
            *oldest = entry;
        }
    }
}

/// What makes a whole cell unwalkable, whatever its slope (rev/people.md "Walkable slope": the original's
/// cell flags 0x4 and 0x80000).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Blocker {
    /// One of the level's no-access squares (`GameMap::no_access`).
    NoAccess,
}

/// The blocked cells (wrapped), rebuilt from the map's objects (`GameMap::refresh_blockers`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Blockers {
    cells: BTreeMap<(i32, i32), Blocker>,
    revision: u32,
}

impl Blockers {
    /// Replaces the blocked cells; the revision changes only if they did (then true).
    pub fn set(&mut self, cells: BTreeMap<(i32, i32), Blocker>) -> bool {
        let changed = cells != self.cells;
        if changed {
            self.cells = cells;
            self.revision = self.revision.wrapping_add(1);
        }
        changed
    }

    pub fn at(&self, cell: (i32, i32)) -> Option<Blocker> {
        self.cells.get(&cell).copied()
    }

    pub fn revision(&self) -> u32 {
        self.revision
    }
}

/// Bare terrain: no walls.
impl Ground for Heightmap {
    fn terrain(&self) -> &Heightmap {
        self
    }
}

/// The cells buildings stand on (wrapped), each with its building's id: walkers go
/// around them and only in and out by the door.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Walls {
    cells: BTreeMap<(i32, i32), BuildingId>,
    revision: u32,
}

impl Walls {
    /// Replaces the walled cells; the revision changes only if they did (then true).
    pub fn set(&mut self, cells: BTreeMap<(i32, i32), BuildingId>) -> bool {
        let changed = cells != self.cells;
        if changed {
            self.cells = cells;
            self.revision = self.revision.wrapping_add(1);
        }
        changed
    }

    /// The building (id) whose wall is in `cell`, if any.
    pub fn at(&self, cell: (i32, i32)) -> Option<BuildingId> {
        self.cells.get(&cell).copied()
    }
}

/// Terrain with walls, as seen by one unit: `inside` is the building it is in (or going in or out
/// of), whose walls do not stop it.
pub struct Walled<'a> {
    pub terrain: &'a Heightmap,
    pub walls: &'a Walls,
    pub blockers: &'a Blockers,
    pub inside: Option<BuildingId>,
    /// The map's failed-route cache, when searches through this ground share it.
    pub failed: Option<&'a SharedFailedRoutes>,
    /// The map's regions, for whoever is outside every building.
    pub regions: Option<&'a SharedRegions>,
}

impl Ground for Walled<'_> {
    fn terrain(&self) -> &Heightmap {
        self.terrain
    }

    fn failed_routes(&self) -> Option<&SharedFailedRoutes> {
        self.failed
    }

    fn common(&self) -> bool {
        self.inside.is_none()
    }

    fn regions(&self) -> Option<&SharedRegions> {
        self.regions.filter(|_| self.common())
    }

    fn walled(&self, cell: (i32, i32)) -> bool {
        let size = self.terrain.size() as i32;
        self.walls
            .at((cell.0.rem_euclid(size), cell.1.rem_euclid(size)))
            .is_some_and(|b| Some(b) != self.inside)
    }

    fn blocked(&self, cell: (i32, i32)) -> Option<Blocker> {
        let size = self.terrain.size() as i32;
        self.blockers
            .at((cell.0.rem_euclid(size), cell.1.rem_euclid(size)))
    }

    fn revision(&self) -> (u32, u32) {
        (
            self.terrain.revision(),
            self.walls.revision.wrapping_add(self.blockers.revision),
        )
    }
}

/// Waypoints (world units) from `from` to `to` over cells `mob` can cross, ending exactly at
/// `to`; None when `to` cannot be reached. `straighten` merges cells into straight legs; without it
/// the route goes through every cell centre, starting with the centre of the current cell
/// (always safe, used when a straight leg was blocked).
pub fn route(
    ground: &impl Ground,
    mob: Mobility,
    from: (u16, u16),
    to: (u16, u16),
    straighten: bool,
) -> Option<Vec<(u16, u16)>> {
    let cache = ground
        .failed_routes()
        .filter(|_| straighten && mob == Mobility::Walk && ground.common());
    if let Some(shared) = cache.and_then(|c| shared_route(&c.get(), ground, mob, from, to)) {
        return Some(shared);
    }
    let points = search_route(ground, mob, from, to, straighten)?;
    if let Some(c) = cache {
        let mut c = c.get();
        let at = c.now;
        c.keep(FoundRoute {
            mob,
            from: cell_of(from),
            to: cell_of(to),
            ground: ground.revision(),
            at,
            points: points.clone(),
        });
    }
    Some(points)
}

/// A route someone else found that serves from `from` to `to` too, its end moved to `to`; only when the first leg and
/// the last are clear for this walker [ours].
fn shared_route(
    routes: &FailedRoutes,
    ground: &impl Ground,
    mob: Mobility,
    from: (u16, u16),
    to: (u16, u16),
) -> Option<Vec<(u16, u16)>> {
    let size = ground.terrain().size() as i32;
    let found = routes.like(mob, cell_of(from), cell_of(to), ground.revision(), size)?;
    let mut points = found.points.clone();
    *points.last_mut()? = to;
    let clear = |a: (u16, u16), b: (u16, u16)| {
        let here = (a.0 as i32, a.1 as i32);
        let there = (
            here.0 + crate::unit::torus_delta(a.0, b.0),
            here.1 + crate::unit::torus_delta(a.1, b.1),
        );
        leg_is_walkable(ground, mob, here, there)
    };
    let last = points.len().checked_sub(2).map_or(from, |k| points[k]);
    (clear(from, points[0]) && clear(last, to)).then_some(points)
}

/// `route`, searched anew: over whole cells; for walkers, when a step of that way is on ground too steep to set foot on
/// (a cell only needs one gentle half to count), over half cells.
fn search_route(
    ground: &impl Ground,
    mob: Mobility,
    from: (u16, u16),
    to: (u16, u16),
    straighten: bool,
) -> Option<Vec<(u16, u16)>> {
    let (cells, gentle) = searched_cells(ground, mob, cell_of(from), cell_of(to))?;
    let end = (to.0 as i32, to.1 as i32);
    let points = points_through(ground, from, &cells, CELL, Some(end));
    let legs = joined_legs(ground, mob, &points, gentle, straighten);
    let sure = mob != Mobility::Walk
        || legs
            .windows(2)
            .all(|w| footing_is_clear(ground.terrain(), w[0], w[1]));
    let legs = if sure {
        legs
    } else {
        let Some((halves, gentle, exact)) = searched_halves(ground, from, to) else {
            if let Some(c) = ground.failed_routes() {
                c.get().remember(mob, cell_of(from), cell_of(to));
            }
            return None;
        };
        let points = points_through(ground, from, &halves, CELL / 2, exact.then_some(end));
        joined_legs(ground, mob, &points, gentle, straighten)
    };
    Some(
        legs.into_iter()
            .skip(1)
            .map(|(x, z)| (x as u16, z as u16))
            .collect(),
    )
}

/// Unwrapped coordinates with the time to reach them: the start, the centre of every square of the way (`side` wide)
/// one step at a time, then the target `end` in the last one, if it is to be reached exactly.
fn points_through(
    ground: &impl Ground,
    from: (u16, u16),
    squares: &[((i32, i32), u32)],
    side: i32,
    end: Option<(i32, i32)>,
) -> TimedCells {
    let size = ground.terrain().size() as i32 * CELL / side;
    let step = |a: i32, b: i32| (b - a + size / 2).rem_euclid(size) - size / 2;
    let centre = |(x, z): (i32, i32)| (x * side + side / 2, z * side + side / 2);
    let start = (from.0 as i32, from.1 as i32);
    let mut at = (start.0 / side, start.1 / side);
    let mut points = vec![(start, 0), (centre(at), 0)];
    for w in squares.windows(2) {
        at = (
            at.0 + step(w[0].0.0, w[1].0.0),
            at.1 + step(w[0].0.1, w[1].0.1),
        );
        points.push((centre(at), w[1].1));
    }
    if let Some(end) = end {
        let end = (at.0 * side + end.0 % side, at.1 * side + end.1 % side);
        points.push((end, points[points.len() - 1].1));
    }
    points.dedup_by_key(|p| p.0);
    points
}

/// The points of a route: straight legs over gentle ground when the way keeps to it, or every point.
fn joined_legs(
    ground: &impl Ground,
    mob: Mobility,
    points: &[((i32, i32), u32)],
    gentle: bool,
    straighten: bool,
) -> Vec<(i32, i32)> {
    match (straighten, gentle) {
        (true, true) => straighten_legs(&Gentle(ground), mob, points),
        (true, false) => straighten_legs(ground, mob, points),
        (false, _) => points.iter().map(|p| p.0).collect(),
    }
}

/// Which half cells walkers can go between on one ground: two have the same region when a route joins them.
#[derive(Debug)]
struct Regions {
    /// The ground they were worked out on (`Ground::revision`).
    ground: (u32, u32),
    /// Over gentle ground only, and over any one can stand on.
    gentle: Joined,
    any: Joined,
}

/// Each half cell's region, from 1; 0 where nobody can stand.
#[derive(Debug)]
struct Joined {
    /// Cells per side.
    size: i32,
    of: Vec<u16>,
}

/// How a walker gets from one cell to another.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reach {
    /// All the way over gentle ground (`WALK_ALT_DIFF2_SHALLOW`).
    Gentle,
    Steep,
    None,
}

impl Regions {
    fn new(ground: &impl Ground) -> Self {
        let size = ground.terrain().size() as i32;
        let halves = 2 * size;
        let mut spreads = vec![u16::MAX; (halves * halves) as usize];
        for cell in (0..size * size).map(|i| (i % size, i / size)) {
            let low = || ground.terrain().get(cell.0, cell.1) == crate::terrain::SEA_LEVEL;
            if !(low() && is_sea(ground.terrain(), cell))
                && !ground.walled(cell)
                && ground.blocked(cell).is_none()
            {
                for ((x, z), spread) in walkable::half_cells(ground.terrain(), cell) {
                    spreads[(z * halves + x) as usize] = spread;
                }
            }
        }
        Regions {
            ground: ground.revision(),
            gentle: Joined::new(size, &spreads, walkable::WALK_ALT_DIFF2_SHALLOW),
            any: Joined::new(size, &spreads, walkable::WALK_ALT_DIFF2),
        }
    }

    fn reach(&self, from: (i32, i32), to: (i32, i32)) -> Reach {
        match (self.gentle.joined(from, to), self.any.joined(from, to)) {
            (true, _) => Reach::Gentle,
            (_, true) => Reach::Steep,
            _ => Reach::None,
        }
    }
}

impl Joined {
    fn new(size: i32, spreads: &[u16], limit: u16) -> Self {
        let halves = 2 * size;
        let mut of = vec![0; spreads.len()];
        let mut last = 0;
        let mut open = Vec::new();
        for start in 0..of.len() {
            if of[start] != 0 || spreads[start] > limit {
                continue;
            }
            last += 1;
            of[start] = last;
            open.push(start as i32);
            while let Some(i) = open.pop() {
                let (x, z) = (i % halves, i / halves);
                for next in [
                    z * halves + (x + 1) % halves,
                    z * halves + (x + halves - 1) % halves,
                    (z + 1) % halves * halves + x,
                    (z + halves - 1) % halves * halves + x,
                ] {
                    let n = next as usize;
                    if of[n] == 0 && spreads[n] <= limit {
                        of[n] = last;
                        open.push(next);
                    }
                }
            }
        }
        Joined { size, of }
    }

    /// The region of one half cell.
    fn half(&self, (x, z): (i32, i32)) -> u16 {
        self.of[(z * 2 * self.size + x) as usize]
    }

    /// The regions a walker on a half cell can go into: its own, or those beside one that is in none.
    fn way_from(&self, (x, z): (i32, i32)) -> [u16; 4] {
        let halves = 2 * self.size;
        match self.half((x, z)) {
            0 => [(1, 0), (-1, 0), (0, 1), (0, -1)].map(|(dx, dz)| {
                self.half(((x + dx).rem_euclid(halves), (z + dz).rem_euclid(halves)))
            }),
            own => [own; 4],
        }
    }

    /// The regions of the four halves of `cell`.
    fn at(&self, (x, z): (i32, i32)) -> [u16; 4] {
        let (x, z) = (2 * x.rem_euclid(self.size), 2 * z.rem_euclid(self.size));
        [(0, 0), (1, 0), (0, 1), (1, 1)]
            .map(|(dx, dz)| self.of[((z + dz) * 2 * self.size + x + dx) as usize])
    }

    /// Whether a walker gets from cell `from` to cell `to`; one standing where nobody can (ground raised under him)
    /// steps off to any cell beside him.
    fn joined(&self, from: (i32, i32), to: (i32, i32)) -> bool {
        let there = self.at(to);
        let here = |cell| self.at(cell).iter().any(|r| *r != 0 && there.contains(r));
        here(from)
            || self.at(from) == [0; 4]
                && NEIGHBOURS
                    .iter()
                    .any(|&(dx, dz)| here((from.0 + dx, from.1 + dz)))
    }
}

/// `Regions` of the ground last asked about, worked out again when it has changed; derived from the map, never saved.
#[derive(Debug, Default)]
pub struct SharedRegions(Mutex<Option<Regions>>);

impl SharedRegions {
    /// How a walker gets from cell `from` to cell `to` over `ground`.
    pub fn reach(&self, ground: &impl Ground, from: (i32, i32), to: (i32, i32)) -> Reach {
        self.ask(ground, |r| r.reach(from, to))
    }

    /// Whether a walker gets from point `from` to the very half cell of point `to` over `ground`.
    pub(crate) fn points_joined(
        &self,
        ground: &impl Ground,
        from: (u16, u16),
        to: (u16, u16),
    ) -> bool {
        let half = |p: (u16, u16)| ((p.0 >> 8) as i32, (p.1 >> 8) as i32);
        half(from) == half(to) || self.halves_joined(ground, half(from), half(to))
    }

    /// Whether a walker gets from one half cell to another over `ground`, stepping off one too steep to stand on first.
    fn halves_joined(&self, ground: &impl Ground, from: (i32, i32), to: (i32, i32)) -> bool {
        self.ask(ground, |r| {
            let there = r.any.half(to);
            there != 0 && r.any.way_from(from).contains(&there)
        })
    }

    /// Whether gentle ground leads from one half cell to another, or, not `exact`, to any half of its cell; so that a
    /// search bound to fail does not look at all of it first.
    fn gently_joined(
        &self,
        ground: &impl Ground,
        from: (i32, i32),
        to: (i32, i32),
        exact: bool,
    ) -> bool {
        self.ask(ground, |r| {
            let there = if exact {
                [r.gentle.half(to); 4]
            } else {
                r.gentle.at((to.0 / 2, to.1 / 2))
            };
            r.gentle
                .way_from(from)
                .into_iter()
                .any(|h| h != 0 && there.contains(&h))
        })
    }

    fn ask<T>(&self, ground: &impl Ground, answer: impl FnOnce(&Regions) -> T) -> T {
        let mut kept = self
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let now = ground.revision();
        let regions = match kept.take() {
            Some(r) if r.ground == now => r,
            _ => Regions::new(ground),
        };
        answer(kept.insert(regions))
    }
}

impl Clone for SharedRegions {
    fn clone(&self) -> Self {
        SharedRegions::default()
    }
}

/// Cells from `from` to `to` (both included), 8-connected without cutting a corner past an
/// impassable cell, fastest for `mob` (see `step_time`). None if `to` is impassable or out of
/// reach. The start cell may be impassable (ground raised into a cliff under her): she can step
/// off it.
pub fn cell_path(
    ground: &impl Ground,
    mob: Mobility,
    from: (i32, i32),
    to: (i32, i32),
) -> Option<Vec<(i32, i32)>> {
    Some(
        timed_cell_path(ground, mob, from, to)?
            .into_iter()
            .map(|(c, _)| c)
            .collect(),
    )
}

/// Cells with the time to reach each.
type TimedCells = Vec<((i32, i32), u32)>;

/// A route's cells (rev/people.md "Route planning and following" [exe]), and whether they keep to gentle ground: a
/// search remembered as failed fails at once (`FailedRoutes`); a walker's route goes over gentle ground
/// (`WALK_ALT_DIFF2_SHALLOW`) when it can, over any walkable ground otherwise; a search that finds nothing is
/// remembered.
fn searched_cells(
    ground: &impl Ground,
    mob: Mobility,
    from: (i32, i32),
    to: (i32, i32),
) -> Option<(TimedCells, bool)> {
    let size = ground.terrain().size() as i32;
    let wrap = |(x, z): (i32, i32)| (x.rem_euclid(size), z.rem_euclid(size));
    let (from, to) = (wrap(from), wrap(to));
    let cache = ground.failed_routes();
    if cache.is_some_and(|c| c.get().failed(mob, from, to)) {
        return None;
    }
    let reach = ground
        .regions()
        .filter(|_| mob == Mobility::Walk)
        .map(|r| r.reach(ground, from, to));
    let gentle = || search(&Gentle(ground), mob, from, to).map(|c| (c, true));
    let any = || search(ground, mob, from, to).map(|c| (c, false));
    let found = match reach {
        Some(Reach::Gentle) => gentle().or_else(any),
        Some(Reach::Steep) => any(),
        Some(Reach::None) => None,
        None if mob == Mobility::Walk => gentle().or_else(any),
        None => any(),
    };
    if found.is_none()
        && let Some(c) = cache
    {
        c.get().remember(mob, from, to);
    }
    found
}

/// `cell_path` with the time to reach each cell.
fn timed_cell_path(
    ground: &impl Ground,
    mob: Mobility,
    from: (i32, i32),
    to: (i32, i32),
) -> Option<Vec<((i32, i32), u32)>> {
    search(ground, mob, from, to)
}

/// `ground` for a walker keeping to gentle ground: only cells with a quarter spreading at most
/// `WALK_ALT_DIFF2_SHALLOW`.
struct Gentle<'a, G>(&'a G);

impl<G: Ground> Ground for Gentle<'_, G> {
    fn terrain(&self) -> &Heightmap {
        self.0.terrain()
    }
    fn walled(&self, cell: (i32, i32)) -> bool {
        self.0.walled(cell)
    }
    fn blocked(&self, cell: (i32, i32)) -> Option<Blocker> {
        self.0.blocked(cell)
    }
    fn revision(&self) -> (u32, u32) {
        self.0.revision()
    }
    fn passable(&self, mob: Mobility, cell: (i32, i32)) -> bool {
        self.0.passable(mob, cell)
            && (mob != Mobility::Walk
                || walkable::any_within(self.terrain(), cell, walkable::WALK_ALT_DIFF2_SHALLOW))
    }
}

/// What one search asks of each cell, asked once: crossing a map asks about most cells dozens of times.
struct Cells<'a, G> {
    ground: &'a G,
    mob: Mobility,
    size: i32,
    passable: Vec<Cell<Option<bool>>>,
    height: Vec<Cell<Option<i32>>>,
}

impl<'a, G: Ground> Cells<'a, G> {
    fn new(ground: &'a G, mob: Mobility) -> Self {
        let size = ground.terrain().size() as i32;
        let n = (size * size) as usize;
        Cells {
            ground,
            mob,
            size,
            passable: vec![Cell::new(None); n],
            height: vec![Cell::new(None); n],
        }
    }

    fn index(&self, (x, z): (i32, i32)) -> usize {
        (z * self.size + x) as usize
    }

    fn asked<T: Copy>(slot: &Cell<Option<T>>, ask: impl FnOnce() -> T) -> T {
        slot.get().unwrap_or_else(|| {
            let answer = ask();
            slot.set(Some(answer));
            answer
        })
    }

    /// Whether the mover can cross `cell` (wrapped).
    fn passable(&self, cell: (i32, i32)) -> bool {
        Self::asked(&self.passable[self.index(cell)], || {
            self.ground.passable(self.mob, cell)
        })
    }

    /// The height of the centre of `cell` (wrapped).
    fn height(&self, cell: (i32, i32)) -> i32 {
        Self::asked(&self.height[self.index(cell)], || {
            centre_height(self.ground.terrain(), cell)
        })
    }
}

/// A* from `from` to `to`.
fn search(
    ground: &impl Ground,
    mob: Mobility,
    from: (i32, i32),
    to: (i32, i32),
) -> Option<TimedCells> {
    let size = ground.terrain().size() as i32;
    let wrap = |(x, z): (i32, i32)| (x.rem_euclid(size), z.rem_euclid(size));
    let (from, to) = (wrap(from), wrap(to));
    let cells = Cells::new(ground, mob);
    if !cells.passable(to) {
        return None;
    }
    fastest(
        size,
        from,
        to,
        |c| c == to,
        |c| cells.passable(c),
        SURE_GUESS,
        |a, b, flat| step_time(mob, cells.height(b) - cells.height(a), flat),
    )
}

/// The way on foot over half cells (the original's own grid, rev/people.md "Route planning and following"): gentle ones
/// if they lead there, any one can stand on otherwise; whether it is gentle, and whether it ends in `to`'s own half (else,
/// that one being out of reach, in another of its cell).
fn searched_halves(
    ground: &impl Ground,
    from: (u16, u16),
    to: (u16, u16),
) -> Option<(TimedCells, bool, bool)> {
    let terrain = ground.terrain();
    let size = 2 * terrain.size() as i32;
    let half = |p: (u16, u16)| (p.0 as i32 / (CELL / 2), p.1 as i32 / (CELL / 2));
    let (start, goal) = (half(from), half(to));
    if let Some(shared) = ground.regions() {
        let exact = shared.halves_joined(ground, start, goal);
        let gentle_leads = shared.gently_joined(ground, start, goal, exact);
        // The regions already say where one can stand, for the whole map.
        return shared.ask(ground, |r| {
            let gentle = || halves_way(terrain, start, goal, exact, |h| r.gentle.half(h) != 0);
            let any = || halves_way(terrain, start, goal, exact, |h| r.any.half(h) != 0);
            let way = gentle_leads.then(gentle).flatten().map(|w| (w, true));
            let (way, gentle) = way.or_else(|| any().map(|w| (w, false)))?;
            Some((way, gentle, exact))
        });
    }
    let spreads = vec![Cell::new(None); (size * size) as usize];
    let spread = |h: (i32, i32)| {
        Cells::<Heightmap>::asked(&spreads[(h.1 * size + h.0) as usize], || {
            ground
                .passable(Mobility::Walk, (h.0 / 2, h.1 / 2))
                .then(|| walkable::half_spread(terrain, h))
        })
    };
    let exact = spread(goal).is_some_and(|s| s <= walkable::WALK_ALT_DIFF2);
    let limits = [walkable::WALK_ALT_DIFF2_SHALLOW, walkable::WALK_ALT_DIFF2];
    limits.into_iter().find_map(|limit| {
        let way = halves_way(terrain, start, goal, exact, |h| {
            spread(h).is_some_and(|s| s <= limit)
        })?;
        Some((way, limit == limits[0], exact))
    })
}

/// The way from half cell `start` to `goal` (or, not `exact`, to any half of its cell) over those `ok` accepts.
fn halves_way(
    terrain: &Heightmap,
    start: (i32, i32),
    goal: (i32, i32),
    exact: bool,
    ok: impl Fn((i32, i32)) -> bool,
) -> Option<TimedCells> {
    let size = 2 * terrain.size() as i32;
    const UNKNOWN: i32 = i32::MIN;
    let heights = vec![Cell::new(UNKNOWN); (size * size) as usize];
    let height = |(x, z): (i32, i32)| {
        let slot = &heights[(z * size + x) as usize];
        if slot.get() == UNKNOWN {
            let at = |c: i32| (c * CELL / 2 + CELL / 4) as u32;
            slot.set(terrain.height_at(at(x), at(z), CELL as u32));
        }
        slot.get()
    };
    let cell = |(x, z): (i32, i32)| (x / 2, z / 2);
    fastest(
        size,
        start,
        goal,
        |h| h == goal || !exact && cell(h) == cell(goal),
        ok,
        FLAT_GUESS,
        |a, b, flat| step_time(Mobility::Walk, 2 * (height(b) - height(a)), flat) / 2,
    )
}

/// What is left of a way, guessed: never more than the real time, as if all downhill at the top speed, so the way found
/// is the fastest; or as on flat ground, which looks at far fewer squares for a way that may be a little slower (256ths).
const SURE_GUESS: u32 = 256 * 256 / SLOPE_FACTOR_RANGE.1 as u32;
const FLAT_GUESS: u32 = 256;

/// A* over a wrapping grid of `size` squares a side, from `from` to the first square `arrived` accepts, `towards`
/// guiding it (`guess`); `time` takes a step's two squares and what it costs on flat ground.
fn fastest(
    size: i32,
    from: (i32, i32),
    towards: (i32, i32),
    arrived: impl Fn((i32, i32)) -> bool,
    ok: impl Fn((i32, i32)) -> bool,
    guess: u32,
    time: impl Fn((i32, i32), (i32, i32), u32) -> u32,
) -> Option<TimedCells> {
    let index = |(x, z): (i32, i32)| (z * size + x) as usize;
    let per_square = time(from, from, STRAIGHT);
    let heuristic = |(x, z): (i32, i32)| {
        let d = |a: i32, b: i32| (a - b).abs().min(size - (a - b).abs()) as u32;
        let (dx, dz) = (d(x, towards.0), d(z, towards.1));
        (STRAIGHT * dx.max(dz) + (DIAGONAL - STRAIGHT) * dx.min(dz)) * per_square / STRAIGHT * guess
            / 256
    };
    const NOWHERE: u32 = u32::MAX;
    #[derive(Clone, Copy)]
    struct Square {
        cost: u32,
        came_from: u32,
        done: bool,
    }
    let new = Square {
        cost: u32::MAX,
        came_from: NOWHERE,
        done: false,
    };
    let mut squares = vec![new; (size * size) as usize];
    let mut open = BinaryHeap::new();
    squares[index(from)].cost = 0;
    open.push(Reverse((heuristic(from), index(from) as u32)));
    while let Some(Reverse((_, i))) = open.pop() {
        let here = &mut squares[i as usize];
        if std::mem::replace(&mut here.done, true) {
            continue;
        }
        let reached = here.cost;
        let square = |i: u32| ((i as i32) % size, (i as i32) / size);
        let at = square(i);
        if arrived(at) {
            let mut path = vec![(at, reached)];
            let mut i = squares[i as usize].came_from;
            while i != NOWHERE {
                path.push((square(i), squares[i as usize].cost));
                i = squares[i as usize].came_from;
            }
            path.reverse();
            return Some(path);
        }
        for (next, diagonal) in steps(at, size, &ok) {
            let j = index(next);
            let there = &mut squares[j];
            if there.done {
                continue;
            }
            let c = reached + time(at, next, if diagonal { DIAGONAL } else { STRAIGHT });
            if c < there.cost {
                (there.cost, there.came_from) = (c, i);
                open.push(Reverse((c + heuristic(next), j as u32)));
            }
        }
    }
    None
}

/// The cell reachable by `mob` from `from` that is closest to `goal` (straight-line distance
/// around the torus, first found on ties): where to go to get next to something on ground it
/// cannot reach, such as a walker boarding a boat on the water, or a boat unloading at a shore.
/// The start cell counts even if impassable.
pub fn nearest_reachable(
    ground: &impl Ground,
    mob: Mobility,
    from: (i32, i32),
    goal: (i32, i32),
) -> (i32, i32) {
    let size = ground.terrain().size() as i32;
    let wrap = |(x, z): (i32, i32)| (x.rem_euclid(size), z.rem_euclid(size));
    let from = wrap(from);
    let dist2 = |(x, z): (i32, i32)| {
        let d = |a: i32, b: i32| (a - b).rem_euclid(size).min((b - a).rem_euclid(size));
        d(x, goal.0).pow(2) + d(z, goal.1).pow(2)
    };
    let mut seen = vec![false; (size * size) as usize];
    let mut queue = VecDeque::from([from]);
    seen[(from.1 * size + from.0) as usize] = true;
    let mut best = (dist2(from), from);
    while let Some(cell) = queue.pop_front() {
        if dist2(cell) < best.0 {
            best = (dist2(cell), cell);
        }
        for (next, _) in steps(cell, size, |c| ground.passable(mob, c)) {
            let i = (next.1 * size + next.0) as usize;
            if !seen[i] {
                seen[i] = true;
                queue.push_back(next);
            }
        }
    }
    best.1
}

/// The nearest cell (in steps of 8 neighbours, first found on ties) reachable by `mob` from `from` that `wanted`
/// accepts, `from` itself included; None when none is.
pub fn nearest_matching(
    ground: &impl Ground,
    mob: Mobility,
    from: (i32, i32),
    wanted: impl Fn((i32, i32)) -> bool,
) -> Option<(i32, i32)> {
    let size = ground.terrain().size() as i32;
    let wrap = |(x, z): (i32, i32)| (x.rem_euclid(size), z.rem_euclid(size));
    let from = wrap(from);
    let mut seen = vec![false; (size * size) as usize];
    let mut queue = VecDeque::from([from]);
    seen[(from.1 * size + from.0) as usize] = true;
    while let Some(cell) = queue.pop_front() {
        if wanted(cell) {
            return Some(cell);
        }
        for (next, _) in steps(cell, size, |c| ground.passable(mob, c)) {
            let i = (next.1 * size + next.0) as usize;
            if !seen[i] {
                seen[i] = true;
                queue.push_back(next);
            }
        }
    }
    None
}

/// How far in from a cell's edges `closest_point_in_cell` stays (world units), so the point is well inside it.
pub const CELL_INSET: i32 = 64;

/// The point of `cell` closest to `target` (world units, the short way around the torus): `target` itself when it is
/// in the cell, else clamped inside it, `CELL_INSET` from its edges.
pub fn closest_point_in_cell(cell: (i32, i32), target: (u16, u16)) -> (u16, u16) {
    let half = WORLD_UNITS_PER_CELL as i32 / 2;
    let along = |c: i32, t: u16| {
        let centre = (c as u32 * WORLD_UNITS_PER_CELL + WORLD_UNITS_PER_CELL / 2) as u16;
        let reach =
            crate::unit::torus_delta(centre, t).clamp(-(half - CELL_INSET), half - CELL_INSET);
        if crate::unit::torus_delta(centre, t).abs() < half {
            t
        } else {
            centre.wrapping_add(reach as u16)
        }
    };
    (along(cell.0, target.0), along(cell.1, target.1))
}

/// The average of a cell's corner heights.
fn centre_height(terrain: &Heightmap, (x, z): (i32, i32)) -> i32 {
    (0..4)
        .map(|k| terrain.get(x + k % 2, z + k / 2) as i32)
        .sum::<i32>()
        / 4
}

/// Time to step between two neighbour cells, `flat` on level ground, `rise` between their centre heights.
fn step_time(mob: Mobility, rise: i32, flat: u32) -> u32 {
    mob.time(flat as i64, rise as i64, STRAIGHT as i64) as u32
}

/// Time to walk a straight leg (unwrapped world units), its slope sampled every `LEG_SAMPLE`.
fn leg_time(terrain: &Heightmap, mob: Mobility, a: (i32, i32), b: (i32, i32)) -> u32 {
    let world = terrain.size() as i32 * CELL;
    let h = |(x, z): (i32, i32)| {
        terrain.height_at(
            x.rem_euclid(world) as u32,
            z.rem_euclid(world) as u32,
            CELL as u32,
        ) as i64
    };
    let (dx, dz) = (b.0 - a.0, b.1 - a.1);
    let len = isqrt((dx * dx + dz * dz) as u32) as i32;
    let n = (len / LEG_SAMPLE).max(1);
    let point = |k: i32| (a.0 + dx * k / n, a.1 + dz * k / n);
    let time: i64 = (0..n)
        .map(|k| mob.time((len / n) as i64, h(point(k + 1)) - h(point(k)), CELL as i64))
        .sum();
    (time * STRAIGHT as i64 / CELL as i64) as u32
}

/// Keep only the turning points: from each kept point, jump to the farthest next point that a
/// straight leg reaches over passable cells, no slower than the cells it skips (with a little
/// slack: the cell path zigzags, its heights are cell averages).
fn straighten_legs(
    ground: &impl Ground,
    mob: Mobility,
    points: &[((i32, i32), u32)],
) -> Vec<(i32, i32)> {
    let no_slower = |a: &((i32, i32), u32), b: &((i32, i32), u32)| {
        leg_time(ground.terrain(), mob, a.0, b.0) <= (b.1 - a.1) * 105 / 100 + STRAIGHT / 10
    };
    // Each leg tried goes over the same ground as the one before it: its cells and half cells are looked at once.
    let cells = Cells::new(ground, mob);
    let passable =
        |(x, z): (i32, i32)| cells.passable((x.rem_euclid(cells.size), z.rem_euclid(cells.size)));
    let halves = 2 * cells.size;
    let steep = vec![Cell::new(None); (halves * halves) as usize];
    let steep_at = |p: (u16, u16)| {
        let half = |v: u16| v as i32 / (CELL / 2) % halves;
        Cells::<Heightmap>::asked(&steep[(half(p.1) * halves + half(p.0)) as usize], || {
            walkable::steep_at(ground.terrain(), p)
        })
    };
    let walkable = |a, b| {
        leg_over(&passable, a, b) && (mob != Mobility::Walk || footing_over(&steep_at, a, b))
    };
    let mut out = vec![points[0].0];
    let mut at = 0;
    while at + 1 < points.len() {
        let mut next = at + 1;
        while next + 1 < points.len()
            && walkable(points[at].0, points[next + 1].0)
            && no_slower(&points[at], &points[next + 1])
        {
            next += 1;
        }
        out.push(points[next].0);
        at = next;
    }
    out
}

/// A straight leg `mob` can go along: over cells it can cross (`leg_is_clear`), and for walkers over no ground too
/// steep to set foot on.
pub fn leg_is_walkable(ground: &impl Ground, mob: Mobility, a: (i32, i32), b: (i32, i32)) -> bool {
    leg_is_clear(ground, mob, a, b)
        && (mob != Mobility::Walk || footing_is_clear(ground.terrain(), a, b))
}

/// Whether a walker going straight from `a` to `b` (unwrapped world units) sets foot on no half cell too steep to stand
/// on after the one it starts in, looked at every `LEG_SAMPLE`.
fn footing_is_clear(terrain: &Heightmap, a: (i32, i32), b: (i32, i32)) -> bool {
    footing_over(|p| walkable::steep_at(terrain, p), a, b)
}

/// `footing_is_clear`, `steep` telling which points are too steep.
fn footing_over(steep: impl Fn((u16, u16)) -> bool, a: (i32, i32), b: (i32, i32)) -> bool {
    let (dx, dz) = (b.0 - a.0, b.1 - a.1);
    let n = (dx.abs().max(dz.abs()) / LEG_SAMPLE).max(1);
    let at = |k: i32| ((a.0 + dx * k / n) as u16, (a.1 + dz * k / n) as u16);
    let mut on = walkable::Quarter::at(at(0));
    (1..=n).map(at).all(|p| {
        let next = walkable::Quarter::at(p);
        let same = next == on;
        on = next;
        same || !steep(p)
    })
}

/// Every cell a straight leg touches after its first is passable (where it passes exactly
/// through a cell corner, both side cells must be), and the leg is short enough (see
/// `MAX_LEG_CELLS`).
pub fn leg_is_clear(ground: &impl Ground, mob: Mobility, a: (i32, i32), b: (i32, i32)) -> bool {
    leg_over(|c| ground.passable(mob, c), a, b)
}

/// `leg_is_clear`, `ok` telling which cells (unwrapped) are passable.
fn leg_over(ok: impl Fn((i32, i32)) -> bool, a: (i32, i32), b: (i32, i32)) -> bool {
    let (dx, dz) = ((b.0 - a.0) as i64, (b.1 - a.1) as i64);
    if dx.abs().max(dz.abs()) > (MAX_LEG_CELLS * CELL) as i64 {
        return false;
    }
    let (mut cx, mut cz) = (a.0.div_euclid(CELL), a.1.div_euclid(CELL));
    let end = (b.0.div_euclid(CELL), b.1.div_euclid(CELL));
    let (sx, sz) = (dx.signum() as i32, dz.signum() as i32);
    // Distance along each axis to the next cell border, compared as fractions of the leg.
    let border = |p: i32, c: i32, s: i32| {
        if s > 0 {
            ((c + 1) * CELL - p) as i64
        } else {
            (p - c * CELL) as i64
        }
    };
    let (mut nx, mut nz) = (border(a.0, cx, sx), border(a.1, cz, sz));
    let max_steps = (end.0 - cx).abs() + (end.1 - cz).abs() + 2;
    for _ in 0..max_steps {
        if (cx, cz) == end {
            return true;
        }
        let (tx, tz) = (nx * dz.abs(), nz * dx.abs());
        let step_x = dx != 0 && (dz == 0 || tx <= tz);
        let step_z = dz != 0 && (dx == 0 || tz <= tx);
        if step_x && step_z && !(ok((cx + sx, cz)) && ok((cx, cz + sz))) {
            return false;
        }
        if step_x {
            cx += sx;
            nx += CELL as i64;
        }
        if step_z {
            cz += sz;
            nz += CELL as i64;
        }
        if !ok((cx, cz)) {
            return false;
        }
    }
    (cx, cz) == end
}

fn cell_of((x, z): (u16, u16)) -> (i32, i32) {
    (x as i32 / CELL, z as i32 / CELL)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::unit::torus_delta;

    fn joined(r: &SharedRegions, t: &Heightmap, from: (i32, i32), to: (i32, i32)) -> bool {
        r.reach(t, from, to) != Reach::None
    }

    fn centre((cx, cz): (i32, i32)) -> (i32, i32) {
        (cx * CELL + CELL / 2, cz * CELL + CELL / 2)
    }

    fn offset(a: (u16, u16), b: (u16, u16)) -> (i32, i32) {
        (torus_delta(a.0, b.0), torus_delta(a.1, b.1))
    }

    /// Land at height 100 everywhere except the cells of the picture (top-left at cell 0,0): `#`
    /// made sea, `^` raised to 500 (a plateau ringed by cliffs).
    fn map(rows: &[&str]) -> Heightmap {
        let mut t = Heightmap::new(128);
        for z in 0..128 {
            for x in 0..128 {
                t.set(x, z, 100);
            }
        }
        for (z, row) in rows.iter().enumerate() {
            for (x, c) in row.chars().enumerate() {
                let (x, z) = (x as i32, z as i32);
                match c {
                    '#' => sea(&mut t, (x, z)),
                    '^' => [(0, 0), (1, 0), (0, 1), (1, 1)]
                        .iter()
                        .for_each(|(dx, dz)| t.set(x + dx, z + dz, 500)),
                    _ => {}
                }
            }
        }
        t
    }

    /// Makes the cell open sea: its corners and their neighbours at sea level (a sea point's 3 × 3 rule).
    fn sea(t: &mut Heightmap, (x, z): (i32, i32)) {
        for dz in -1..=2 {
            for dx in -1..=2 {
                t.set(x + dx, z + dz, 0);
            }
        }
    }

    fn at(cell: (i32, i32)) -> (u16, u16) {
        let c = centre(cell);
        (c.0 as u16, c.1 as u16)
    }

    #[test]
    fn half_cell_ways_are_the_same_with_and_without_the_maps_regions() {
        let mut rng = crate::map::Lcg(5);
        let mut t = Heightmap::new(32);
        for (x, z) in (0..32 * 32).map(|i| (i % 32, i / 32)) {
            t.set(x, z, 20 + (rng.next_u32() % 620) as u16);
        }
        let map = crate::map::GameMap::bare("bumps", t, Vec::new());
        let with = map.ground();
        let without = Walled {
            regions: None,
            ..map.ground()
        };
        let mut found = 0;
        for _ in 0..150 {
            let mut at = || (rng.next_u32() % (32 * CELL as u32)) as u16;
            let (from, to) = ((at(), at()), (at(), at()));
            let way = searched_halves(&with, from, to);
            let plain = searched_halves(&without, from, to);
            // Only the regions know beforehand that the very spot is out of reach, and aim for its cell instead.
            if plain.is_some() || way.as_ref().is_some_and(|w| w.2) {
                assert_eq!(way, plain, "{from:?} {to:?}");
                found += 1;
            }
        }
        assert!((20..150).contains(&found), "{found} with a way");
    }

    #[test]
    fn a_failed_search_is_remembered_16_turns_in_8_slots() {
        let mut f = FailedRoutes::default();
        f.remember(Mobility::Walk, (1, 1), (5, 5));
        f.now = 15;
        assert!(f.failed(Mobility::Walk, (1, 1), (5, 5)));
        assert!(!f.failed(Mobility::Walk, (5, 5), (1, 1)), "one way");
        assert!(!f.failed(Mobility::Sail, (1, 1), (5, 5)));
        f.now = 16;
        assert!(!f.failed(Mobility::Walk, (1, 1), (5, 5)), "forgotten");
        for k in 0..9 {
            f.now = 20 + k;
            f.remember(Mobility::Walk, (k as i32, 0), (9, 9));
        }
        assert!(
            !f.failed(Mobility::Walk, (0, 0), (9, 9)),
            "the oldest replaced"
        );
        assert!(f.failed(Mobility::Walk, (8, 0), (9, 9)));
    }

    #[test]
    fn a_route_that_failed_fails_at_once_until_forgotten() {
        let mut t = map(&["", "", "", "", "", "", "", "", "", ""]);
        for z in 0..128 {
            sea(&mut t, (20, z));
            sea(&mut t, (64, z));
        }
        let (walls, blockers, failed) = (
            Walls::default(),
            Blockers::default(),
            SharedFailedRoutes::default(),
        );
        let ground = |t: &Heightmap| -> bool {
            let g = Walled {
                terrain: t,
                walls: &walls,
                blockers: &blockers,
                inside: None,
                failed: Some(&failed),
                regions: None,
            };
            route(&g, Mobility::Walk, at((10, 10)), at((30, 10)), true).is_some()
        };
        assert!(!ground(&t), "the sea in between");
        let open = map(&[""]);
        assert!(!ground(&open), "remembered: no search");
        failed.get().now = FAILED_ROUTE_TURNS;
        assert!(ground(&open));
    }

    #[test]
    fn a_walker_keeps_to_gentle_ground_when_it_can() {
        let mut t = map(&[""]);
        for z in 0..=20 {
            t.set(10, z, 400);
        }
        let (from, to) = ((5, 10), (15, 10));
        let (cells, gentle) = searched_cells(&t, Mobility::Walk, from, to).unwrap();
        assert!(gentle);
        assert!(
            cells
                .iter()
                .all(|((x, z), _)| !((9..=10).contains(x) && *z <= 20)),
            "round the steep band"
        );
        let legs = route(&t, Mobility::Walk, at(from), at(to), true).unwrap();
        let mut prev = at(from);
        for &leg in &legs {
            assert!(leg_is_clear(
                &Gentle(&t),
                Mobility::Walk,
                (prev.0 as i32, prev.1 as i32),
                (leg.0 as i32, leg.1 as i32)
            ));
            prev = leg;
        }
        for z in 0..128 {
            t.set(10, z, 400);
            t.set(64, z, 400);
        }
        let (_, gentle) = searched_cells(&t, Mobility::Walk, from, to).unwrap();
        assert!(!gentle, "no gentle way round: over the band");
    }

    #[test]
    fn open_ground_is_one_straight_leg() {
        let t = map(&[]);
        assert_eq!(
            route(
                &t,
                Mobility::Walk,
                at((2, 2)),
                (9 * 512 + 3, 5 * 512 + 7),
                true
            ),
            Some(vec![(9 * 512 + 3, 5 * 512 + 7)])
        );
        assert_eq!(
            route(&t, Mobility::Walk, at((2, 2)), at((2, 2)), true),
            Some(vec![]),
            "already there"
        );
    }

    #[test]
    fn goes_around_a_lake() {
        let t = map(&["", "", "", "    ####", "    ####", "    ####", "    ####"]);
        let (from, to) = (at((2, 5)), at((10, 5)));
        let path = cell_path(&t, Mobility::Walk, (2, 5), (10, 5)).unwrap();
        assert!(path.iter().all(|&c| Mobility::Walk.passable(&t, c)));
        let legs = route(&t, Mobility::Walk, from, to, true).unwrap();
        assert!(legs.len() >= 2, "turns around the lake: {legs:?}");
        assert_eq!(legs.last(), Some(&to));
        let mut prev = (from.0 as i32, from.1 as i32);
        for &(x, z) in &legs {
            let (dx, dz) = offset((prev.0 as u16, prev.1 as u16), (x, z));
            let next = (prev.0 + dx, prev.1 + dz);
            assert!(
                leg_is_clear(&t, Mobility::Walk, prev, next),
                "leg {prev:?} -> {next:?}"
            );
            prev = next;
        }
    }

    #[test]
    fn unreachable_targets() {
        let ring = [
            "",
            "",
            "  ########",
            "  ########",
            "  ##....##",
            "  ##....##",
            "  ##....##",
            "  ##....##",
            "  ########",
            "  ########",
        ];
        let t = map(&ring);
        assert_eq!(
            route(&t, Mobility::Walk, at((0, 0)), at((5, 5)), true),
            None,
            "walled-off island"
        );
        assert_eq!(
            route(&t, Mobility::Walk, at((0, 0)), at((2, 2)), true),
            None,
            "sea"
        );
        assert!(
            route(&t, Mobility::Walk, at((5, 5)), at((5, 6)), true).is_some(),
            "inside the island"
        );
    }

    #[test]
    fn no_corner_cutting_between_two_sea_cells() {
        let t = map(&["", " #", "  #"]);
        let path = cell_path(&t, Mobility::Walk, (1, 2), (2, 1)).unwrap();
        assert!(path.len() > 3, "diagonal blocked, goes around: {path:?}");
        assert!(!leg_is_clear(
            &t,
            Mobility::Walk,
            centre((1, 2)),
            centre((2, 1))
        ));
    }

    #[test]
    fn wraps_around_the_map_edge() {
        let mut rows = vec![""; 128];
        let wall = "#".repeat(128);
        rows[10] = &wall;
        let t = map(&rows);
        let path = cell_path(&t, Mobility::Walk, (5, 9), (5, 11)).unwrap();
        assert_eq!(path.len(), 127, "the long way round the torus");
        let legs = route(&t, Mobility::Walk, at((5, 9)), at((5, 11)), true).unwrap();
        assert_eq!(legs.last(), Some(&at((5, 11))));
    }

    #[test]
    fn cell_by_cell_route_starts_at_the_current_cell_centre() {
        let t = map(&[]);
        let from = (2 * 512 + 10, 2 * 512 + 500);
        let legs = route(&t, Mobility::Walk, from, at((4, 2)), false).unwrap();
        assert_eq!(legs, vec![at((2, 2)), at((3, 2)), at((4, 2))]);
        assert_eq!(
            route(
                &t,
                Mobility::Walk,
                from,
                (2 * 512 + 300, 2 * 512 + 300),
                false
            )
            .unwrap(),
            vec![at((2, 2)), (2 * 512 + 300, 2 * 512 + 300)]
        );
    }

    #[test]
    fn cliffs_block_walkers_not_slopes() {
        let mut t = map(&["", "", "  ^^^^", "  ^^^^", "  ^^^^"]);
        let cliff = |t: &Heightmap, cell| !walkable::any_gentle(t, cell);
        assert!(
            cliff(&t, (1, 3)) && !cliff(&t, (3, 3)),
            "the ring around the plateau (400 up), not its top"
        );
        assert_eq!(
            cell_path(&t, Mobility::Walk, (0, 3), (3, 3)),
            None,
            "up the cliff"
        );
        assert!(
            cell_path(&t, Mobility::Walk, (3, 3), (3, 2)).is_some(),
            "on top"
        );
        assert!(
            cell_path(&t, Mobility::Walk, (1, 3), (0, 3)).is_some(),
            "steps off a cliff cell she stands on"
        );
        for x in 10..20 {
            for z in 0..128 {
                t.set(x, z, 100 + (x as u16 - 10) * walkable::WALK_ALT_DIFF2 / 4);
            }
        }
        assert!(
            cell_path(&t, Mobility::Walk, (8, 3), (21, 3)).is_some(),
            "steep but climbable ramp: 96 a cell"
        );
    }

    #[test]
    fn walkers_go_around_a_hill_when_faster() {
        let mut t = map(&[]);
        t.raise((20, 20), 7, 700);
        let height = |(x, z): (i32, i32)| t.get(x, z);
        let cells = cell_path(&t, Mobility::Walk, (10, 20), (30, 20)).unwrap();
        assert!(
            cells.iter().all(|&c| height(c) < 400),
            "skirts the top: {cells:?}"
        );
        let flying = cell_path(&t, Mobility::Fly, (10, 20), (30, 20)).unwrap();
        assert!(
            flying.iter().any(|&c| height(c) > 600),
            "a balloon flies over"
        );
        let legs = route(&t, Mobility::Walk, at((10, 20)), at((30, 20)), true).unwrap();
        let mut prev = centre((10, 20));
        for &(x, z) in &legs {
            let next = (x as i32, z as i32);
            for k in 0..=16 {
                let p = (
                    prev.0 + (next.0 - prev.0) * k / 16,
                    prev.1 + (next.1 - prev.1) * k / 16,
                );
                assert!(
                    t.height_at(p.0 as u32, p.1 as u32, 512) < 450,
                    "leg {prev:?} -> {next:?} cuts over the top"
                );
            }
            prev = next;
        }
    }

    #[test]
    fn a_gentle_rise_is_still_crossed_straight() {
        let mut t = map(&[]);
        t.raise((20, 20), 7, 60);
        assert_eq!(
            route(&t, Mobility::Walk, at((10, 20)), at((30, 20)), true),
            Some(vec![at((30, 20))])
        );
    }

    #[test]
    fn boats_sail_the_water_cells_only() {
        let t = map(&["", "", "", "    ####", "    ####", "    ####", "    ####"]);
        assert!(cell_path(&t, Mobility::Sail, (4, 3), (7, 6)).is_some());
        assert_eq!(
            cell_path(&t, Mobility::Sail, (4, 3), (8, 4)),
            None,
            "the coast is land for a boat"
        );
        assert_eq!(cell_path(&t, Mobility::Sail, (4, 3), (10, 3)), None, "land");
        assert_eq!(
            nearest_reachable(&t, Mobility::Sail, (5, 4), (12, 4)),
            (7, 4),
            "the water by the east shore"
        );
    }

    #[test]
    fn the_nearest_cell_wanted_within_reach() {
        let t = map(&["", "", "", "    ####", "    ####", "    ####", "    ####"]);
        assert_eq!(
            nearest_matching(&t, Mobility::Sail, (5, 4), |c| c.1 == 6),
            Some((5, 6)),
            "the south row, two steps straight down"
        );
        assert_eq!(
            nearest_matching(&t, Mobility::Sail, (5, 4), |c| c == (20, 20)),
            None,
            "inland"
        );
        assert_eq!(
            nearest_matching(&t, Mobility::Walk, (20, 20), |c| c == (20, 20)),
            Some((20, 20))
        );
    }

    #[test]
    fn balloons_fly_straight_over_everything() {
        let t = map(&["", "", "  ^^^^", "  ^^^^", "  #####"]);
        assert_eq!(
            route(&t, Mobility::Fly, at((0, 3)), at((9, 3)), true),
            Some(vec![at((9, 3))])
        );
    }

    #[test]
    fn a_balloon_reaches_any_target_cell() {
        let mut t = Heightmap::new(16);
        t.set(12, 4, 300);
        assert_eq!(
            nearest_reachable(&t, Mobility::Fly, (2, 2), (12, 4)),
            (12, 4),
            "over the sea"
        );
        assert_ne!(
            nearest_reachable(&t, Mobility::Walk, (2, 2), (12, 4)),
            (12, 4),
            "on foot from the sea it cannot"
        );
    }

    #[test]
    fn the_closest_point_of_a_cell_to_a_target() {
        assert_eq!(
            closest_point_in_cell((2, 3), (2 * 512 + 100, 3 * 512 + 400)),
            (2 * 512 + 100, 3 * 512 + 400),
            "inside: the target"
        );
        assert_eq!(
            closest_point_in_cell((2, 3), (9 * 512, 3 * 512 + 10)),
            (3 * 512 - CELL_INSET as u16, 3 * 512 + 10),
            "east: its east side"
        );
        assert_eq!(
            closest_point_in_cell((2, 3), (0, 0)),
            (2 * 512 + CELL_INSET as u16, 3 * 512 + CELL_INSET as u16),
            "north-west corner"
        );
        assert_eq!(
            closest_point_in_cell((127, 0), (100, 200)),
            ((65536 - CELL_INSET) as u16, 200),
            "across the map's edge"
        );
    }

    #[test]
    fn nearest_reachable_cell_to_something_on_the_water() {
        let t = map(&["", "", "", "    ####", "    ####", "    ####", "    ####"]);
        assert_eq!(
            nearest_reachable(&t, Mobility::Walk, (0, 0), (6, 4)),
            (6, 2)
        );
    }

    /// Bare land with a diamond of walled cells 5 steps from (20, 20): only diagonal neighbours touch along its
    /// sides, so nothing gets in without cutting a corner.
    struct DiagonalWall(Heightmap);

    impl Ground for DiagonalWall {
        fn terrain(&self) -> &Heightmap {
            &self.0
        }

        fn walled(&self, (x, z): (i32, i32)) -> bool {
            (x.rem_euclid(128) - 20).abs() + (z.rem_euclid(128) - 20).abs() == 5
        }
    }

    #[test]
    fn nearest_reachable_does_not_slip_between_two_diagonal_cells() {
        let ground = DiagonalWall(map(&[]));
        assert!(
            cell_path(&ground, Mobility::Walk, (2, 2), (20, 20)).is_none(),
            "no route into the diamond"
        );
        let near = nearest_reachable(&ground, Mobility::Walk, (2, 2), (20, 20));
        assert!(
            cell_path(&ground, Mobility::Walk, (2, 2), near).is_some(),
            "{near:?} is outside"
        );
        assert_eq!((near.0 - 20).abs() + (near.1 - 20).abs(), 6);
        assert_eq!(
            nearest_matching(&ground, Mobility::Walk, (2, 2), |c| c == (20, 20)),
            None
        );
    }

    /// Rough ground, full of cells only partly gentle enough to stand on.
    fn crags(seed: u32) -> Heightmap {
        let mut rng = crate::map::Lcg(seed);
        let mut t = Heightmap::new(128);
        for z in 0..128 {
            for x in 0..128 {
                t.set(x, z, 100 + (rng.next_u32() % 620) as u16);
            }
        }
        t
    }

    #[test]
    fn whoever_has_a_route_over_crags_gets_there() {
        let (mut arrived, mut none) = (0, 0);
        for seed in 1..40u32 {
            let t = crags(seed);
            let regions = SharedRegions::default();
            let mut rng = crate::map::Lcg(seed + 1000);
            let mut free = || loop {
                let mut at = || (20 * 512 + rng.next_u32() % (12 * 512)) as u16;
                let p = (at(), at());
                if !walkable::steep_at(&t, p) {
                    return p;
                }
            };
            let (from, to) = (free(), free());
            let found = route(&t, Mobility::Walk, from, to, true).is_some();
            assert!(
                !found || joined(&regions, &t, cell_of(from), cell_of(to)),
                "seed {seed}: a route between two regions"
            );
            if !found {
                none += 1;
                continue;
            }
            let mut u = crate::unit::Unit::new(
                crate::id::Id::from_raw(1),
                crate::tribes::TribeId::Blue,
                crate::unit::UnitKind::Brave,
                from,
            );
            u.order(crate::unit::Order::MoveTo { x: to.0, z: to.1 });
            for k in 0..3000 {
                u.tick(crate::time::Tick::from_wire(k), &t, None);
                if u.action == crate::unit::Action::Idle {
                    break;
                }
            }
            assert!(
                u.action == crate::unit::Action::Idle
                    && crate::unit::arrived_near((u.x, u.z), to, u.kind),
                "seed {seed}: {:?} at {:?}",
                u.action,
                (u.x, u.z)
            );
            arrived += 1;
        }
        assert!(
            arrived >= 10 && none >= 3,
            "{arrived} arrived, {none} cut off"
        );
    }

    #[test]
    fn regions_join_just_the_cells_a_route_joins() {
        let mut t = map(&[
            "..........",
            "..######..",
            "..#....#..",
            "..#....#..",
            "..######..",
        ]);
        let regions = SharedRegions::default();
        let cells = [(0, 0), (4, 2), (5, 3), (9, 4), (3, 1), (60, 60)];
        for from in cells {
            for to in cells {
                assert_eq!(
                    regions.reach(&t, from, to) != Reach::None,
                    cell_path(&t, Mobility::Walk, from, to).is_some(),
                    "{from:?} to {to:?}"
                );
            }
        }
        assert!(!joined(&regions, &t, (0, 0), (4, 2)));
        for z in 0..3 {
            for x in 4..6 {
                t.set(x, z, 100);
            }
        }
        assert!(
            joined(&regions, &t, (0, 0), (4, 2)),
            "a bridge: worked out again"
        );
    }

    #[test]
    fn a_search_asks_about_each_cell_once() {
        struct Counted(Heightmap, std::cell::RefCell<Vec<u32>>);
        impl Ground for Counted {
            fn terrain(&self) -> &Heightmap {
                &self.0
            }
            fn walled(&self, (x, z): (i32, i32)) -> bool {
                self.1.borrow_mut()[(z * self.0.size() as i32 + x) as usize] += 1;
                x == 6 || x == 1
            }
        }
        let t = map(&["1111111111"; 10]);
        let n = t.size() * t.size();
        let ground = Counted(t, vec![0; n].into());
        assert!(search(&ground, Mobility::Walk, (3, 3), (8, 3)).is_none());
        let asked = ground.1.into_inner();
        assert!(
            asked.iter().filter(|&&a| a > 0).count() > 20,
            "a real flood"
        );
        assert!(asked.iter().all(|&a| a <= 1), "{asked:?}");
    }

    #[test]
    fn a_group_shares_the_route_of_its_first() {
        let mut t = Heightmap::new(128);
        for z in 0..128 {
            for x in 0..128 {
                t.set(x, z, 100);
            }
        }
        let walls = {
            let mut w = Walls::default();
            w.set(
                (5..15)
                    .map(|z| ((20, z), crate::id::Id::from_raw(9)))
                    .collect(),
            );
            w
        };
        let (blockers, failed) = (Blockers::default(), SharedFailedRoutes::default());
        let ground = |inside| Walled {
            terrain: &t,
            walls: &walls,
            blockers: &blockers,
            inside,
            failed: Some(&failed),
            regions: None,
        };
        let at = |x: i32, z: i32, d: i32| ((x * 512 + 256 + d) as u16, (z * 512 + 256 + d) as u16);
        let first = route(
            &ground(None),
            Mobility::Walk,
            at(10, 10, 0),
            at(30, 10, 0),
            true,
        )
        .unwrap();
        assert!(first.len() > 1, "round the wall");
        let end = at(30, 10, 40);
        let next = route(&ground(None), Mobility::Walk, at(10, 11, 0), end, true).unwrap();
        assert_eq!(next[..next.len() - 1], first[..first.len() - 1]);
        assert_eq!(next.last(), Some(&end), "to its own place");
        assert_eq!(failed.get().found.len(), 1, "no second search");
        route(&ground(None), Mobility::Walk, at(10, 13, 0), end, true).unwrap();
        assert_eq!(failed.get().found.len(), 2, "too far from the start");
        failed.get().now += FOUND_ROUTE_TURNS;
        route(&ground(None), Mobility::Walk, at(10, 10, 0), end, true).unwrap();
        assert_eq!(failed.get().found.len(), 3, "too old");
    }
}
