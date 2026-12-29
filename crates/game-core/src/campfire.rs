//! Camp fires: a tribe lights one in a single click (no wood, no braves) at a cell's centre, on
//! flat free ground (`can_place`). Units sent to it walk to its ring and stand guard on it
//! (`unit::Action::AroundFire`). It is the original's guard post (rev/orders.md "Guard posts (the camp fire)"):
//! its age grows every turn and it goes out past `BURN_OUT`, or once its cell is no longer all land; its guards
//! put its age back to 0 every `GUARD_RESET`, so a guarded one never goes out; a tribe keeps at most `MAX_POSTS`.
//! See docs/specs/buildings.md "Camp fire". Integers only.

use crate::map::GameMap;
use crate::patrol::PatrolAction;
use crate::placement::blocked_at;
use crate::time::{Every, Ticks};
use crate::tribes::{Owner, TribeId};
use crate::unit::{Order, UnitId};
use pop3_format::WORLD_UNITS_PER_CELL;

/// Age past which a camp fire goes out (rev/orders.md "Guard posts (the camp fire)": 3000 turns, about 250 s).
pub const BURN_OUT: Ticks = Ticks::new(3000);
/// How often a guarded camp fire's age goes back to 0 (same section).
pub const GUARD_RESET: Every = Every::new(256);
/// Camp fires one tribe keeps: lighting one more puts out its oldest (same section; the original counts the local
/// player's, the only ones it creates).
pub const MAX_POSTS: usize = 64;
/// Posts a unit holds at once, the one it guards and those chained after it with Ctrl (rev/orders.md "Vault order,
/// guard-post groups and the multiplayer flag": up to 8).
pub const CHAINED_POSTS: usize = 8;
/// Radius (world units) of the ring its guards stand on (rev/orders.md "Guard posts (the camp fire)" [exe,
/// measured]); `RING_SIDE` on a side next to an unusable cell, `RING_SMALL` at the bottom of a shrink.
pub const RING: i32 = 608;
pub const RING_SIDE: i32 = 224;
pub const RING_SMALL: i32 = 152;
/// The ring's turn (2048ths) and its radius change a turn while it turns, shrinks or grows.
pub const RING_TURN: u32 = 45;
pub const RING_STEP: i32 = 57;
/// Turns it holds, and turns it turns, each time.
pub const RING_HOLD: u8 = 6;
/// The most points a ring hands out; more guards share them.
pub const RING_MAX: usize = 100;
/// Points on the ring, evenly spread (`RING_DIRS`).
pub const RING_POINTS: u8 = 16;
/// How long its own idle people standing on its cell run off when it is lit (rev/orders.md "Guard posts (the camp
/// fire)" [exe]).
pub const SCATTER_TICKS: crate::time::Ticks = crate::time::Ticks::new(12);

/// The ring's directions, cos and sin of k/16 of a turn in 1024ths (+x first, towards +z).
const RING_DIRS: [(i32, i32); RING_POINTS as usize] = [
    (1024, 0),
    (946, 392),
    (724, 724),
    (392, 946),
    (0, 1024),
    (-392, 946),
    (-724, 724),
    (-946, 392),
    (-1024, 0),
    (-946, -392),
    (-724, -724),
    (-392, -946),
    (0, -1024),
    (392, -946),
    (724, -724),
    (946, -392),
];

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Campfire {
    /// Its guards' ring (`Ring`).
    #[serde(default)]
    pub ring: Ring,
    /// Unique on its map (`GameMap::place_campfire`).
    pub id: u32,
    pub owner: Owner,
    /// World units, a cell's centre.
    pub x: u16,
    pub z: u16,
    /// Turns since it was lit or its guards last put it back to 0 (`GUARD_RESET`).
    #[serde(alias = "unattended")]
    pub age: u16,
}

impl Campfire {
    /// A camp fire at the centre of `cell`.
    pub fn new(id: u32, owner: impl Into<Owner>, (cx, cz): (i32, i32)) -> Self {
        let owner = owner.into();
        let (x, z) = post_centre((cx, cz));
        Campfire {
            ring: Ring::default(),
            id,
            owner,
            x,
            z,
            age: 0,
        }
    }

    pub fn cell(&self) -> (i32, i32) {
        cell_of((self.x, self.z))
    }

    pub fn centre(&self) -> (u16, u16) {
        (self.x, self.z)
    }

    /// Burnt out: older than `BURN_OUT`.
    pub fn is_out(&self) -> bool {
        self.age as u32 > BURN_OUT.get()
    }
}

/// The middle of a guard post's cell, its fire's place and its ring's centre.
pub fn post_centre((cx, cz): (i32, i32)) -> (u16, u16) {
    let centre = |c: i32| {
        (c.rem_euclid(128) as u32 * WORLD_UNITS_PER_CELL + WORLD_UNITS_PER_CELL / 2) as u16
    };
    (centre(cx), centre(cz))
}

/// A guard ring at a marker or a spot near home, put up by a computer tribe (`ai_guard`): a guard post without its fire,
/// which the original shows for the local player only (rev/orders.md "Guard posts (the camp fire)" [exe]). One for each
/// tribe and cell; it lasts while someone holds it or has it next (`patrol::PatrolAction::Ring`).
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct GuardRing {
    pub owner: TribeId,
    pub cell: (i32, i32),
    pub ring: Ring,
}

fn cell_of((x, z): (u16, u16)) -> (i32, i32) {
    (
        (x as u32 / WORLD_UNITS_PER_CELL) as i32,
        (z as u32 / WORLD_UNITS_PER_CELL) as i32,
    )
}

/// Point `k` (any value, taken modulo `RING_POINTS`) of the ring around `centre`.
pub fn ring_point(centre: (u16, u16), k: u8) -> (u16, u16) {
    let (dx, dz) = RING_DIRS[(k % RING_POINTS) as usize];
    (
        centre.0.wrapping_add((dx * RING / 1024) as u16),
        centre.1.wrapping_add((dz * RING / 1024) as u16),
    )
}

/// What a ring is doing (rev/orders.md "Guard posts (the camp fire)" [exe, measured]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum RingState {
    #[default]
    Hold,
    Turn,
    Shrink,
    Grow,
    /// A dance going round, `slot` the next to dance.
    Wave {
        slot: u8,
    },
}

/// A guard post's ring controller: its turn, radius, state and timer, and how many guards it counted last.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Ring {
    pub angle: u32,
    pub radius: i32,
    pub state: RingState,
    pub timer: u8,
    pub guards: u16,
}

impl Default for Ring {
    fn default() -> Self {
        Ring {
            angle: 0,
            radius: RING,
            state: RingState::Hold,
            timer: 0,
            guards: 0,
        }
    }
}

impl Ring {
    /// One turn with `n` guards, `roll` a random number for the end of a hold: hold `RING_HOLD` turns, then a roll of
    /// 32: under 2 with 6+ guards a dance wave, under 4 with 4+ a shrink, else a turn; a turn turns `RING_TURN` a
    /// turn for `RING_HOLD` turns; a shrink turns and shrinks `RING_STEP` a turn to `RING_SMALL`, then grows back to
    /// `RING`, then turns; a wave makes the next slot dance every 2 turns until past the guards (or `RING_MAX`),
    /// then turns. The slot dancing this turn, if any.
    pub fn step(&mut self, n: usize, roll: u32) -> Option<u8> {
        self.timer = self.timer.saturating_add(1);
        match self.state {
            RingState::Hold => {
                if self.timer >= RING_HOLD {
                    let r = roll & 31;
                    self.state = if r < 2 && n >= 6 {
                        RingState::Wave { slot: 0 }
                    } else if r < 4 && n >= 4 {
                        RingState::Shrink
                    } else {
                        RingState::Turn
                    };
                    self.timer = 0;
                }
            }
            RingState::Turn => {
                self.angle = (self.angle + RING_TURN) % crate::angle::TURN;
                if self.timer >= RING_HOLD {
                    (self.state, self.timer) = (RingState::Hold, 0);
                }
            }
            RingState::Shrink => {
                self.angle = (self.angle + RING_TURN) % crate::angle::TURN;
                self.radius = (self.radius - RING_STEP).max(RING_SMALL);
                if self.radius == RING_SMALL {
                    (self.state, self.timer) = (RingState::Grow, 0);
                }
            }
            RingState::Grow => {
                self.angle = (self.angle + RING_TURN) % crate::angle::TURN;
                self.radius = (self.radius + RING_STEP).min(RING);
                if self.radius == RING {
                    (self.state, self.timer) = (RingState::Turn, 0);
                }
            }
            RingState::Wave { slot } => {
                if self.timer.is_multiple_of(2) {
                    if slot as usize > n.min(RING_MAX) {
                        (self.state, self.timer) = (RingState::Turn, 0);
                    } else {
                        self.state = RingState::Wave { slot: slot + 1 };
                        return Some(slot);
                    }
                }
            }
        }
        None
    }

    /// Turns since the guard on point `slot` was told to dance in the wave going round now, if it was.
    pub fn danced(&self, slot: u8) -> Option<u8> {
        match self.state {
            RingState::Wave { slot: next } if slot < next => {
                Some(self.timer.saturating_sub(2 * (slot + 1)))
            }
            _ => None,
        }
    }
}

/// The ring's `m` points round `centre` (`m` at most `RING_MAX`): point i at the ring's angle + i × 2048 / m, out
/// `side_radius` of its direction (x along sin, z along cos).
pub fn ring_points(
    centre: (u16, u16),
    ring: &Ring,
    m: usize,
    side_radius: impl Fn((i32, i32)) -> i32,
) -> Vec<(u16, u16)> {
    let m = m.min(RING_MAX);
    (0..m)
        .map(|i| {
            let a = ring.angle + i as u32 * (crate::angle::TURN / m as u32);
            let dir = (crate::angle::sin(a), crate::angle::cos(a));
            let r = side_radius(dir);
            (
                centre
                    .0
                    .wrapping_add((dir.0 * r / crate::angle::ONE) as u16),
                centre
                    .1
                    .wrapping_add((dir.1 * r / crate::angle::ONE) as u16),
            )
        })
        .collect()
}

/// The radius of a ring point in direction `dir`: `RING_SIDE` on a side of `bad` (+x, -x, +z, -z, by the direction's
/// larger axis), else the ring's `radius` [ours: the original blends between neighbouring sides by the angle].
fn side_radius(bad: [bool; 4], radius: i32, dir: (i32, i32)) -> i32 {
    let side = if dir.0.abs() >= dir.1.abs() {
        usize::from(dir.0 < 0)
    } else {
        2 + usize::from(dir.1 < 0)
    };
    if bad[side] {
        RING_SIDE.min(radius)
    } else {
        radius
    }
}

/// Each guard, at `from` in order, takes the nearest point not yet taken; with more guards than points the rest share
/// them in turn [ours: the original draws a random one].
pub fn share_points(from: &[(u16, u16)], points: &[(u16, u16)]) -> Vec<usize> {
    let mut taken = vec![false; points.len()];
    from.iter()
        .enumerate()
        .map(|(k, &at)| {
            let free = (0..points.len())
                .filter(|&p| !taken[p])
                .min_by_key(|&p| crate::map::torus_dist2(at, points[p]));
            match free {
                Some(p) => {
                    taken[p] = true;
                    p
                }
                None => k % points.len().max(1),
            }
        })
        .collect()
}

/// The ring point of `centre` closest to `from` (shortest way around the torus).
pub fn nearest_point(centre: (u16, u16), from: (u16, u16)) -> u8 {
    let (dx, dz) = (
        crate::unit::torus_delta(centre.0, from.0) as i64,
        crate::unit::torus_delta(centre.1, from.1) as i64,
    );
    (0..RING_POINTS)
        .max_by_key(|&k| {
            let (cx, cz) = RING_DIRS[k as usize];
            cx as i64 * dx + cz as i64 * dz
        })
        .unwrap_or(0)
}

/// The cell a camp fire lit at world point `p` takes.
pub fn cell_at(p: (u16, u16)) -> (i32, i32) {
    cell_of(p)
}

/// Whether every corner of `cell` is above sea level: a camp fire needs all land, and goes out once its cell is not
/// (rev/orders.md "Guard posts (the camp fire)").
pub fn all_land(terrain: &crate::terrain::Heightmap, (cx, cz): (i32, i32)) -> bool {
    [(0, 0), (1, 0), (0, 1), (1, 1)]
        .iter()
        .all(|&(dx, dz)| terrain.get(cx + dx, cz + dz) > crate::terrain::SEA_LEVEL)
}

/// Whether the camp fire on `cell` can still be guarded, the original's per-turn check of a guard-post group
/// (rev/orders.md "Vault order, guard-post groups and the multiplayer flag"): all land, all 4 quarter-cells walkable,
/// and no building, plan or site platform put on it since.
pub fn still_usable(map: &GameMap, cell: (i32, i32)) -> bool {
    flat_land(map, cell)
        && points(cell).into_iter().all(|p| {
            use crate::placement::Blocked;
            !matches!(
                blocked_at(map, p, None),
                Some(Blocked::Building | Blocked::Site | Blocked::Sea)
            )
        })
}

/// Land on all its corners and its 4 quarter-cells walkable (the 384 slope rule, `walkable::steep`).
fn flat_land(map: &GameMap, (cx, cz): (i32, i32)) -> bool {
    let slope = crate::walkable::Corners::of(&map.terrain, (cx, cz));
    all_land(&map.terrain, (cx, cz))
        && !crate::walkable::Quarter::ALL
            .iter()
            .any(|&q| crate::walkable::steep(&slope, q))
}

/// The points of `cell` checked for things on it: its centre and a quarter cell in from each corner.
fn points((cx, cz): (i32, i32)) -> [(u16, u16); 5] {
    let unit = WORLD_UNITS_PER_CELL as i32;
    let at = |fx: i32, fz: i32| {
        (
            ((cx * unit + fx).rem_euclid(128 * unit)) as u16,
            ((cz * unit + fz).rem_euclid(128 * unit)) as u16,
        )
    };
    let q = unit / 4;
    [
        at(unit / 2, unit / 2),
        at(q, q),
        at(unit - q, q),
        at(q, unit - q),
        at(unit - q, unit - q),
    ]
}

/// Whether a camp fire can be lit in `cell`, the original's guard-post rule (rev/orders.md "Guard posts (the camp
/// fire)"): land on all its corners, all 4 quarter-cells walkable (the 384 slope rule, `walkable::steep`), and
/// nothing on it (a building or plan, a site's platform, scenery but a stump: a tree with wood, a totem; another
/// camp fire), checked at its centre and a quarter cell in from each corner.
pub fn can_place(map: &GameMap, cell: (i32, i32)) -> bool {
    flat_land(map, cell)
        && points(cell)
            .into_iter()
            .all(|p| blocked_at(map, p, None).is_none())
}

impl GameMap {
    /// Which sides of the post on `cell` (+x, -x, +z, -z) have one of their 3 cells that cannot be stood on.
    fn bad_sides(&self, (cx, cz): (i32, i32)) -> [bool; 4] {
        [(1, 0), (-1, 0), (0, 1), (0, -1)].map(|(dx, dz): (i32, i32)| {
            (-1..=1).any(|k| !still_usable(self, (cx + dx + k * dz.abs(), cz + dz + k * dx.abs())))
        })
    }

    /// Turns since the guard `u` was told to dance by its post's ring (`Ring::danced`); none for one still on its way to
    /// its point (`unit::GUARD_ARRIVE`).
    pub fn guard_dance(&self, u: &crate::unit::Unit) -> Option<u8> {
        let crate::unit::Action::AroundFire {
            fire,
            point,
            spot: Some(spot),
            ..
        } = u.action
        else {
            return None;
        };
        let off = |a, b| crate::unit::torus_delta(a, b).abs();
        if off(u.x, spot.0).max(off(u.z, spot.1)) > crate::unit::GUARD_ARRIVE {
            return None;
        }
        let fires = self.campfires.iter().map(|c| (c.cell(), &c.ring));
        let posts = self.guard_rings.iter().map(|p| (p.cell, &p.ring));
        let (_, ring) = fires
            .chain(posts)
            .find(|&(cell, _)| post_centre(cell) == fire)?;
        ring.danced(point)
    }

    /// Every turn, before the units move: the camp fires' rings, then the computer tribes' (`GuardRing`). One of these
    /// nobody holds is dropped; one whose cell can no longer be guarded (`still_usable`) is lost, its guards going on
    /// to their next post (rev/orders.md "Vault order, guard-post groups and the multiplayer flag" [exe]).
    pub(crate) fn tend_guard_rings(&mut self) {
        for f in 0..self.campfires.len() {
            let c = &self.campfires[f];
            self.campfires[f].ring = self.tend_ring(c.owner, c.cell(), c.ring);
        }
        for mut post in std::mem::take(&mut self.guard_rings) {
            let points: Vec<_> = self
                .patrol_points
                .iter()
                .filter(|(_, p)| p.action == PatrolAction::Ring { cell: post.cell })
                .map(|(id, _)| id)
                .collect();
            let holders: Vec<usize> = (0..self.units.len())
                .filter(|&i| {
                    let u = &self.units[i];
                    u.owner == post.owner
                        && u.is_alive()
                        && u.queued_patrol().iter().any(|p| points.contains(&p))
                })
                .collect();
            if holders.is_empty() {
                continue;
            }
            if still_usable(self, post.cell) {
                post.ring = self.tend_ring(post.owner.into(), post.cell, post.ring);
                self.guard_rings.push(post);
                continue;
            }
            let centre = post_centre(post.cell);
            for i in holders {
                for &p in &points {
                    self.units[i].drop_patrol_point(p);
                }
                if self.units[i].campfire() == Some(centre) {
                    self.units[i].start(Order::Stop);
                }
            }
        }
    }

    /// Sends `owner`'s `units` to guard the ring round the first of `cells`, the next ones after it once it is lost.
    pub(crate) fn guard_cells(
        &mut self,
        owner: TribeId,
        units: &[UnitId],
        cells: impl IntoIterator<Item = (i32, i32)>,
    ) {
        for (k, cell) in cells.into_iter().enumerate() {
            if !self
                .guard_rings
                .iter()
                .any(|r| r.owner == owner && r.cell == cell)
            {
                self.guard_rings.push(GuardRing {
                    owner,
                    cell,
                    ring: Ring::default(),
                });
            }
            let action = PatrolAction::Ring { cell };
            if k == 0 {
                self.set_patrol(owner, units, action);
            } else {
                self.add_patrol_point_to(owner, units, action);
            }
        }
    }

    /// The walk of someone at `from` to the ring round `cell`: to its nearest point that can be stood on.
    pub(crate) fn ring_order(&self, cell: (i32, i32), from: (u16, u16)) -> Order {
        let fire = post_centre(cell);
        let ground = self.ground();
        let open = |k: &u8| {
            crate::path::Ground::passable(
                &ground,
                crate::path::Mobility::Walk,
                cell_of(ring_point(fire, *k)),
            )
        };
        let point = (0..RING_POINTS)
            .filter(open)
            .min_by_key(|&k| crate::map::torus_dist2(from, ring_point(fire, k)))
            .unwrap_or_else(|| nearest_point(fire, from));
        Order::Campfire { fire, point }
    }

    /// One turn of the ring of `owner`'s post on `cell`: it counts its guards (its tribe's people guarding it within
    /// 4 cells), steps (`Ring::step`), lays out its points when the count changed or it moves, shares them out
    /// again when the count changed (`share_points`), and gives each guard its point. The ring after it.
    fn tend_ring(&mut self, owner: Owner, cell: (i32, i32), mut ring: Ring) -> Ring {
        let centre = post_centre(cell);
        let reach = 4 * WORLD_UNITS_PER_CELL as i32;
        let guards: Vec<usize> = (0..self.units.len())
                .filter(|&i| {
                    let u = &self.units[i];
                    u.owner == owner
                        && u.is_alive()
                        && matches!(u.action, crate::unit::Action::AroundFire { fire, .. } if fire == centre)
                        && crate::unit::torus_delta(u.x, centre.0).abs() <= reach
                        && crate::unit::torus_delta(u.z, centre.1).abs() <= reach
                })
                .collect();
        let n = guards.len();
        let roll = if ring.state == RingState::Hold && ring.timer + 1 >= RING_HOLD && n > 0 {
            self.rng.next_u32()
        } else {
            u32::MAX
        };
        let changed = ring.guards as usize != n;
        ring.step(n, roll);
        ring.guards = n as u16;
        if n == 0 || !(changed || ring.state != RingState::Hold) {
            return ring;
        }
        let bad = self.bad_sides(cell);
        let points = ring_points(centre, &ring, n, |d| side_radius(bad, ring.radius, d));
        let slots: Vec<usize> = if changed {
            let from: Vec<(u16, u16)> = guards
                .iter()
                .map(|&i| (self.units[i].x, self.units[i].z))
                .collect();
            share_points(&from, &points)
        } else {
            guards
                .iter()
                .map(|&i| match self.units[i].action {
                    crate::unit::Action::AroundFire { point, .. } => point as usize % points.len(),
                    _ => 0,
                })
                .collect()
        };
        for (&i, &slot) in guards.iter().zip(&slots) {
            if let crate::unit::Action::AroundFire { point, spot, .. } = &mut self.units[i].action {
                *point = slot as u8;
                *spot = Some(points[slot]);
            }
        }
        ring
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::building::{Building, BuildingKind};
    use crate::tree::Tree;
    use crate::tribes::TribeId;

    /// Flat land at height 100, sea for x < 10, no buildings nor trees.
    fn map() -> GameMap {
        let mut m = GameMap::sandbox_buildings();
        m.buildings.clear();
        m.trees.clear();
        m.campfires.clear();
        for z in 0..128 {
            for x in 0..128 {
                m.terrain.set(x, z, if x < 10 { 0 } else { 100 });
            }
        }
        m
    }

    #[test]
    fn the_ring_is_a_circle_of_its_radius() {
        for (cx, cz) in RING_DIRS {
            let r = ((cx * cx + cz * cz) as f64).sqrt();
            assert!((r - 1024.0).abs() < 1.5, "{cx},{cz}");
        }
        let c = (1000, 1000);
        assert_eq!(ring_point(c, 0), (1000 + RING as u16, 1000));
        assert_eq!(ring_point(c, 4), (1000, 1000 + RING as u16));
        assert_eq!(ring_point(c, 20), ring_point(c, 4), "wraps around the ring");
        assert_eq!(
            ring_point((10, 10), 8).0,
            10u16.wrapping_sub(RING as u16),
            "wraps around the map"
        );
    }

    #[test]
    fn nearest_point_faces_the_unit() {
        let c = (5000, 5000);
        assert_eq!(nearest_point(c, (9000, 5000)), 0);
        assert_eq!(nearest_point(c, (5000, 1000)), 12);
        assert_eq!(nearest_point(c, (2000, 8000)), 6);
    }

    #[test]
    fn lit_at_a_cell_centre() {
        let f = Campfire::new(1, TribeId::Blue, (30, 40));
        assert_eq!(
            (f.x, f.z, f.cell()),
            (30 * 512 + 256, 40 * 512 + 256, (30, 40))
        );
        assert_eq!(
            Campfire::new(1, TribeId::Blue, (-1, 128)).cell(),
            (127, 0),
            "wraps"
        );
        assert_eq!(cell_at((30 * 512 + 511, 40 * 512)), (30, 40));
    }

    #[test]
    fn needs_flat_free_land() {
        let mut m = map();
        assert!(can_place(&m, (30, 30)));
        assert!(!can_place(&m, (5, 30)), "sea");
        assert!(!can_place(&m, (9, 30)), "a corner on the shore");
        m.terrain.set(41, 30, 100 + crate::walkable::WALK_ALT_DIFF2);
        assert!(can_place(&m, (40, 30)), "a slope still walkable");
        m.terrain
            .set(41, 30, 100 + crate::walkable::WALK_ALT_DIFF2 + 1);
        assert!(!can_place(&m, (40, 30)), "a quarter too steep");
        assert!(can_place(&m, (42, 32)), "away from it");
        m.trees.push(Tree::new((50, 50), 0, 3));
        assert!(!can_place(&m, (50, 50)), "a tree");
        m.add_building(Building::new(
            BuildingKind::Hut { size: 1 },
            TribeId::Blue,
            60 * 512,
            60 * 512,
            0,
        ));
        assert!(!can_place(&m, (60, 60)), "a building");
        let (sx, sz) = (m.sites[0].x / 512, m.sites[0].z / 512);
        assert!(!can_place(&m, (sx as i32, sz as i32)), "the site");
        m.campfires.push(Campfire::new(1, TribeId::Blue, (70, 70)));
        assert!(!can_place(&m, (70, 70)), "another camp fire");
        assert!(can_place(&m, (71, 70)), "next to it");
    }

    #[test]
    fn the_ring_holds_6_turns_then_turns_6_at_45_a_turn() {
        let mut r = Ring::default();
        for _ in 0..RING_HOLD {
            r.step(3, 31);
        }
        assert_eq!(
            (r.state, r.angle),
            (RingState::Turn, 0),
            "3 guards: only turns"
        );
        for _ in 0..RING_HOLD {
            r.step(3, 31);
        }
        assert_eq!((r.state, r.angle), (RingState::Hold, 6 * RING_TURN));
    }

    #[test]
    fn with_4_guards_a_low_roll_shrinks_it_to_152_and_back_with_6_a_lower_one_waves() {
        let mut r = Ring::default();
        for _ in 0..RING_HOLD {
            r.step(4, 3);
        }
        assert_eq!(r.state, RingState::Shrink);
        let turns = (0..40).take_while(|_| {
            r.step(4, 31);
            r.state == RingState::Shrink
        });
        assert_eq!(turns.count(), 7, "608 down to 152 by 57: 8 turns");
        assert_eq!((r.radius, r.state), (RING_SMALL, RingState::Grow));
        let mut w = Ring::default();
        for _ in 0..RING_HOLD {
            w.step(6, 1);
        }
        assert_eq!(w.state, RingState::Wave { slot: 0 });
        let danced: Vec<u8> = (0..20).filter_map(|_| w.step(6, 31)).collect();
        assert_eq!(
            danced,
            (0..=6).collect::<Vec<_>>(),
            "every 2 turns, slot by slot"
        );
        assert_eq!(w.danced(0), None, "the wave is over");
        let mut w = Ring {
            state: RingState::Wave { slot: 0 },
            ..Ring::default()
        };
        (0..5).for_each(|_| _ = w.step(6, 31));
        assert_eq!([0, 1, 2].map(|s| w.danced(s)), [Some(3), Some(1), None]);
    }

    #[test]
    fn only_a_guard_on_its_point_dances() {
        let mut m = GameMap::sandbox_units();
        let owner = m.units[0].owner.tribe().unwrap();
        let ring = Ring {
            state: RingState::Wave { slot: 1 },
            timer: 3,
            ..Ring::default()
        };
        let cell = m.units[0].cell();
        m.guard_rings = vec![GuardRing { owner, cell, ring }];
        let u = &mut m.units[0];
        let spot = (u.x, u.z);
        u.action = crate::unit::Action::AroundFire {
            fire: post_centre(cell),
            point: 0,
            stepping: false,
            spot: Some(spot),
        };
        let mut u = u.clone();
        assert_eq!(m.guard_dance(&u), Some(1));
        u.x = spot.0.wrapping_add(crate::unit::GUARD_ARRIVE as u16 + 1);
        assert_eq!(m.guard_dance(&u), None, "still walking to it");
    }

    #[test]
    fn points_spread_evenly_and_each_guard_takes_the_nearest_free() {
        let ring = Ring::default();
        let pts = ring_points((10_000, 10_000), &ring, 4, |_| RING);
        assert_eq!(
            pts[0],
            (10_000, 10_000 + RING as u16),
            "angle 0: along z (cos)"
        );
        assert_eq!(
            pts[1],
            (10_000 + RING as u16, 10_000),
            "a quarter turn later: along x (sin)"
        );
        let slots = share_points(&[pts[2], pts[2], pts[0]], &pts);
        assert_eq!(slots[0], 2);
        assert_ne!(slots[1], 2, "taken");
        assert_eq!(slots[2], 0);
    }
}
