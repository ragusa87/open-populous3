//! Wildmen's idle loop (rev/people.md "Wildmen", fully traced): with nothing else to do, an idle
//! wildman looks for a tree or plant to eat beside, within `TREE_SEARCH_RADIUS_CELLS`; failing that, a shore
//! cell to drink at, within `SHORE_SEARCH_RADIUS_CELLS`. Confirmed `[exe]`: the full cycle is state 1 -> 8 ->
//! (5 -> 15 eating, or 6 -> 16 drinking) -> 8 -> ..., with no hunger or thirst stat anywhere - both searches only
//! ever pick where an idle animation plays, never consuming anything. A meal lasts `meal_ticks` and the next
//! tree search waits `tree_rest` from arriving ("Eating at a tree"). No plant scenery (types 7/8, trees.md) is
//! modelled yet, so only trees are searched here; the original's own 14-byte coastal-shape table is not
//! implemented either, so "shore" substitutes `is_shore_cell`'s own neighbour-based approximation (a walkable
//! cell with a sea neighbour) - **both `[ours]`**. Timings (rev/preach.md "Sermon and wildmen timings" [exe]):
//! a search every `SEEK_EVERY`, the shore's run even while the tree rest runs; the shore rest from arriving
//! there (`shore_rest`), a drink of `drink_ticks` facing the sea, a walk to the shore given up after
//! `SHORE_WALK_TICKS`.
//! Drowning at the shore needs no code here: it already falls out of the generic per-turn drowning check once a
//! wildman stands on a wet spot (`Unit::tick`'s own drowning branch, kind-independent).

use crate::map::{GameMap, torus_cells, torus_dist2};
use crate::path::{Ground, Mobility};
use crate::time::{Every, Tick, Ticks};
use crate::unit::{Action, UnitKind, cell_of, is_sea};

/// A tree or plant within this many cells is eaten beside: the same radius byte as the shore search
/// ("Eating at a tree" [exe]).
pub const TREE_SEARCH_RADIUS_CELLS: i32 = 12;
/// A shore cell within this many cells is drunk at if no tree/plant was found [exe, confirmed].
pub const SHORE_SEARCH_RADIUS_CELLS: i32 = 12;
/// How often an idle wildman looks for somewhere to go, when a rest is over (rev/preach.md "Sermon and wildmen
/// timings").
pub const SEEK_EVERY: Every = Every::new(16);
/// A drink at the shore: `DRINK_MIN` + rand(`DRINK_SPAN`) turns (state 16, same section).
pub const DRINK_MIN: u32 = 50;
pub const DRINK_SPAN: u32 = 50;
/// No shore search for 4 x (`SHORE_REST_MIN` + rand(`SHORE_REST_SPAN`)) turns from reaching the shore (same
/// section: 116-228 turns, ticked down every 4).
pub const SHORE_REST_MIN: u32 = 29;
pub const SHORE_REST_SPAN: u32 = 29;
/// A walk to the shore is given up after this long (state 6, same section).
pub const SHORE_WALK_TICKS: Ticks = Ticks::new(128);
/// A meal beside a tree: `MEAL_MIN` + rand(`MEAL_SPAN`) turns (state 15's `+0x70`, "Eating at a tree" [exe]).
pub const MEAL_MIN: u32 = 50;
pub const MEAL_SPAN: u32 = 50;
/// No tree search for 4 x (`REST_MIN` + rand(`REST_SPAN`)) turns from arriving at a tree (`+0x7B`, from the
/// per-type byte 64 halved, ticked down every 4 turns: "Eating at a tree" [exe]).
pub const REST_MIN: u32 = 32;
pub const REST_SPAN: u32 = 32;
pub const REST_STEP: u32 = 4;

/// A walk to a tree is given up after this long (state 5's `+0x70`, "Eating at a tree" [exe]).
pub const TREE_WALK_TICKS: Ticks = Ticks::new(128);
/// Within this many world units of its tree on both axes, a wildman has arrived ("Eating at a tree" [exe]).
pub const TREE_REACH: i32 = 120;
/// And of its shore spot (state 6, "Sermon and wildmen timings").
pub const SHORE_REACH: i32 = 56;
/// Between searches it walks a random way for `STROLL_MIN` + rand(`STROLL_SPAN`) turns, then stands `STAND_MIN` +
/// rand(`STAND_SPAN`) turns, turning to face another way every `FACE_EVERY` (same section).
pub const STROLL_MIN: u32 = 32;
pub const STROLL_SPAN: u32 = 32;
pub const STAND_MIN: u32 = 64;
pub const STAND_SPAN: u32 = 64;
pub const FACE_EVERY: u32 = 32;
/// The headings tried for a stroll that ends on ground it can walk on [ours: the original just walks into things].
const STROLL_TRIES: u32 = 4;

/// Where a wildman walks to eat (a tree) or drink (a shore spot).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct GrazeWalk {
    pub drink: bool,
    pub at: (u16, u16),
    /// When it stops walking there (none: never, the shore's).
    pub give_up: Option<Tick>,
}

/// What a wildman on its way to graze does this turn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum WalkTurn {
    KeepGoing,
    Arrived,
    GiveUp,
}

/// Its walk this turn: given up once its tree or shore spot is gone or its time is out; at a tree, arrived
/// within `TREE_REACH`, at the shore within `SHORE_REACH`.
pub fn walk_turn(walk: GrazeWalk, from: (u16, u16), now: Tick, still_there: bool) -> WalkTurn {
    let reach = if walk.drink { SHORE_REACH } else { TREE_REACH };
    let near = |a: u16, b: u16| crate::unit::torus_delta(a, b).abs() <= reach;
    if !still_there || walk.give_up.is_some_and(|t| now.since(t) >= 0) {
        WalkTurn::GiveUp
    } else if near(from.0, walk.at.0) && near(from.1, walk.at.1) {
        WalkTurn::Arrived
    } else {
        WalkTurn::KeepGoing
    }
}

/// Whether wildman `u` is on the walk of its stroll.
fn strolling(u: &crate::unit::Unit, now: Tick) -> bool {
    matches!(u.action, Action::Walking { .. })
        && u.graze_walk().is_none()
        && u.stroll_until.since(now) > 0
}

fn draw(id: crate::unit::UnitId, now: Tick, salt: u32) -> u32 {
    crate::map::Lcg(
        id.raw()
            .wrapping_mul(2_654_435_761)
            .wrapping_add(now.to_wire())
            ^ salt,
    )
    .next_u32()
}

/// How long a wildman arriving at its tree at `now` eats there.
pub fn meal_ticks(id: crate::unit::UnitId, now: Tick) -> Ticks {
    Ticks::new(MEAL_MIN + draw(id, now, 0) % MEAL_SPAN)
}

/// How long a wildman reaching the shore at `now` drinks there.
pub fn drink_ticks(id: crate::unit::UnitId, now: Tick) -> Ticks {
    Ticks::new(DRINK_MIN + draw(id, now, 0xD21C) % DRINK_SPAN)
}

/// How long after reaching the shore at `now` a wildman looks for a shore again.
pub fn shore_rest(id: crate::unit::UnitId, now: Tick) -> Ticks {
    Ticks::new(REST_STEP * (SHORE_REST_MIN + draw(id, now, 0x5401) % SHORE_REST_SPAN))
}

/// How long after arriving at its tree at `now` a wildman looks for a tree again.
pub fn tree_rest(id: crate::unit::UnitId, now: Tick) -> Ticks {
    Ticks::new(REST_STEP * (REST_MIN + draw(id, now, 0x5EED) % REST_SPAN))
}

/// Each tribe adds this many people to the wildmen a level starts with, for `GameMap::respawn_wildman`.
pub const RESPAWN_PER_TRIBE: usize = 6;
/// It looks for a spot this many steps of `RESPAWN_STRIDE` cells in each of the 4 directions.
const RESPAWN_STEPS: i32 = 128;
const RESPAWN_STRIDE: i32 = 2;

impl GameMap {
    /// The spirit of a dead person (not a shaman, an angel or a ghost) that died at `at` has gone: a wildman is born
    /// in its place, somewhere on the map, if the level has fewer wildmen and people left than it started with
    /// wildmen plus `RESPAWN_PER_TRIBE` a tribe (rev/people.md "Wildman respawn and hut-growth wood" [exe]). Never in
    /// the tutorial, nor on a map that is no level.
    pub(crate) fn respawn_wildman(&mut self, at: (u16, u16)) {
        let Some(at_load) = self.wildmen_at_load.filter(|_| !self.tutorial) else {
            return;
        };
        let tribes: Vec<_> = self
            .tribes
            .all()
            .filter(|&t| self.tribe_state[t.as_usize()].out.is_none())
            .collect();
        let wild = self
            .units
            .iter()
            .filter(|u| u.kind == UnitKind::Wildman && u.is_alive())
            .count();
        let people: usize = tribes
            .iter()
            .map(|&t| self.headcount(t).total() as usize)
            .sum();
        if wild + people >= at_load as usize + RESPAWN_PER_TRIBE * tribes.len() {
            return;
        }
        let size = self.terrain.size() as i32;
        let roll = |map: &mut GameMap, n: i32| (map.rng.next_u32() % n as u32) as i32;
        let start = (roll(self, size), roll(self, size));
        let first = roll(self, 4);
        let free = |map: &GameMap, c: (i32, i32)| {
            !is_sea(&map.terrain, c)
                && map.walls.at(c).is_none()
                && map.ground().passable(Mobility::Walk, c)
                && !map
                    .buildings
                    .iter()
                    .any(|b| b.walled_cells(size).contains(&c))
        };
        let spot = (0..4)
            .map(|k| [(1, 0), (0, 1), (-1, 0), (0, -1)][((first + k) % 4) as usize])
            .flat_map(|(dx, dz)| {
                (0..RESPAWN_STEPS).map(move |n| {
                    let n = n * RESPAWN_STRIDE;
                    (
                        (start.0 + dx * n).rem_euclid(size),
                        (start.1 + dz * n).rem_euclid(size),
                    )
                })
            })
            .find(|&c| free(self, c))
            .map_or(at, crate::slots::cell_centre);
        self.spawn(crate::tribes::Owner::Wild, UnitKind::Wildman, spot);
    }

    /// Idle wildmen, on their own rhythm, go eat beside the nearest tree in reach, or else drink at the
    /// nearest shore cell in reach.
    pub(crate) fn tend_wildmen(&mut self) {
        let now = self.now;
        for i in 0..self.units.len() {
            let u = &self.units[i];
            if u.kind != UnitKind::Wildman {
                continue;
            }
            if let Some(walk) = u.graze_walk() {
                let there = if walk.drink {
                    self.is_shore_cell((cell_of(walk.at.0), cell_of(walk.at.1)))
                } else {
                    self.tree_at(walk.at)
                };
                match walk_turn(walk, (u.x, u.z), now, there) {
                    WalkTurn::GiveUp => self.units[i].stop_grazing(),
                    WalkTurn::Arrived => self.units[i].start_grazing(now),
                    WalkTurn::KeepGoing => {}
                }
            } else if let Action::Grazing {
                drink: true, at, ..
            } = u.action
            {
                self.face_the_sea(i, at);
            } else if let Action::Grazing {
                drink: false, at, ..
            } = u.action
            {
                if !self.tree_at(at) {
                    self.units[i].stop_grazing();
                }
            }
        }
        let seeking: Vec<usize> = (0..self.units.len())
            .filter(|&i| {
                let u = &self.units[i];
                u.kind == UnitKind::Wildman
                    && (u.action == Action::Idle || strolling(u, now))
                    && SEEK_EVERY.fires(now, u.id.raw())
                    && (now.since(u.tree_rest_until) >= 0 || now.since(u.shore_rest_until) >= 0)
            })
            .collect();
        for i in seeking {
            let at = (self.units[i].x, self.units[i].z);
            let tree = (now.since(self.units[i].tree_rest_until) >= 0)
                .then(|| self.nearest_tree(at))
                .flatten();
            if let Some(tree) = tree {
                self.units[i].go_graze(GrazeWalk {
                    drink: false,
                    at: tree,
                    give_up: Some(now + TREE_WALK_TICKS),
                });
            } else if let Some(shore) = (now.since(self.units[i].shore_rest_until) >= 0)
                .then(|| self.nearest_shore_cell(at))
                .flatten()
            {
                self.units[i].go_graze(GrazeWalk {
                    drink: true,
                    at: shore,
                    give_up: Some(now + SHORE_WALK_TICKS),
                });
            }
        }
        for i in 0..self.units.len() {
            let u = &self.units[i];
            if u.kind == UnitKind::Wildman && u.action == Action::Idle && u.is_alive() {
                self.stroll(i);
            }
        }
    }

    /// An idle wildman's stroll: a walk along a random heading, then a stand, looking another way every so often; the
    /// next one once it is over.
    fn stroll(&mut self, i: usize) {
        let now = self.now;
        let left = self.units[i].stroll_until.since(now);
        if left > 0 {
            if (left as u32).is_multiple_of(FACE_EVERY) {
                self.units[i].facing = (self.rng.next_u32() % 8) as u8;
            }
            return;
        }
        let walk = STROLL_MIN + self.rng.next_u32() % STROLL_SPAN;
        let stand = STAND_MIN + self.rng.next_u32() % STAND_SPAN;
        let u = &mut self.units[i];
        u.stroll_until = now + Ticks::new(walk + stand);
        let (from, far) = ((u.x, u.z), u.speed * walk as i32);
        for _ in 0..STROLL_TRIES {
            let turn = self.rng.next_u32() % crate::angle::TURN;
            let (dx, dz) = crate::angle::rotate((0, far), turn);
            let to = (
                from.0.wrapping_add_signed(dx as i16),
                from.1.wrapping_add_signed(dz as i16),
            );
            let cell = (cell_of(to.0), cell_of(to.1));
            if !is_sea(&self.terrain, cell) && self.ground().passable(Mobility::Walk, cell) {
                self.units[i].start(crate::unit::Order::MoveTo { x: to.0, z: to.1 });
                return;
            }
        }
    }

    /// A wildman drinking at the shore spot `at` turns to its first sea neighbour, straight ones first (state 16 faces
    /// the sea).
    fn face_the_sea(&mut self, i: usize, at: (u16, u16)) {
        let cell = (cell_of(at.0), cell_of(at.1));
        let size = self.terrain.size() as i32;
        let sea = [
            (0, 1),
            (1, 0),
            (0, -1),
            (-1, 0),
            (1, 1),
            (1, -1),
            (-1, -1),
            (-1, 1),
        ]
        .into_iter()
        .find(|&(dx, dz)| {
            is_sea(
                &self.terrain,
                (
                    (cell.0 + dx).rem_euclid(size),
                    (cell.1 + dz).rem_euclid(size),
                ),
            )
        });
        if let Some((dx, dz)) = sea {
            self.units[i].facing = crate::unit::octant(dx, dz);
        }
    }

    /// Whether a standing tree is still at `at`.
    fn tree_at(&self, at: (u16, u16)) -> bool {
        self.trees
            .iter()
            .any(|t| t.is_visible() && (t.x, t.z) == at)
    }

    /// The nearest visible tree within `TREE_SEARCH_RADIUS_CELLS` of `at`, if any.
    fn nearest_tree(&self, at: (u16, u16)) -> Option<(u16, u16)> {
        self.trees
            .iter()
            .filter(|t| t.is_visible() && torus_cells(at, (t.x, t.z)) <= TREE_SEARCH_RADIUS_CELLS)
            .min_by_key(|t| torus_dist2(at, (t.x, t.z)))
            .map(|t| (t.x, t.z))
    }

    /// Whether `cell` is dry, walkable, and has a sea cell among its 4 neighbours (`[ours]`: a stand-in for the
    /// original's own coastal-shape table, not implemented).
    fn is_shore_cell(&self, cell: (i32, i32)) -> bool {
        let size = self.terrain.size() as i32;
        let wrap = |c: (i32, i32)| (c.0.rem_euclid(size), c.1.rem_euclid(size));
        !is_sea(&self.terrain, cell)
            && self.ground().passable(Mobility::Walk, cell)
            && [(-1, 0), (1, 0), (0, -1), (0, 1)]
                .iter()
                .any(|&(dx, dz)| is_sea(&self.terrain, wrap((cell.0 + dx, cell.1 + dz))))
    }

    /// The nearest shore cell's centre within `SHORE_SEARCH_RADIUS_CELLS` of `at`, if any.
    fn nearest_shore_cell(&self, at: (u16, u16)) -> Option<(u16, u16)> {
        let size = self.terrain.size() as i32;
        let (cx, cz) = (crate::unit::cell_of(at.0), crate::unit::cell_of(at.1));
        let r = SHORE_SEARCH_RADIUS_CELLS;
        (-r..=r)
            .flat_map(|dz| (-r..=r).map(move |dx| (dx, dz)))
            .map(|(dx, dz)| ((cx + dx).rem_euclid(size), (cz + dz).rem_euclid(size)))
            .filter(|&cell| self.is_shore_cell(cell))
            .map(crate::slots::cell_centre)
            .min_by_key(|&p| torus_dist2(at, p))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::terrain::Heightmap;
    use crate::time::Ticks as T;
    use crate::tribes::Owner;
    use crate::tribes::TribeId;

    fn map_with(land: u16) -> GameMap {
        let mut terrain = Heightmap::new(64);
        for z in 0..64 {
            for x in 0..64 {
                terrain.set(x, z, land);
            }
        }
        GameMap::bare("wildman-test", terrain, Vec::new())
    }

    const AT: (u16, u16) = (32 * 512 + 256, 32 * 512 + 256);

    #[test]
    fn a_nearly_empty_level_gets_a_wildman_for_a_spirit_gone() {
        let mut terrain = crate::terrain::Heightmap::new(32);
        for z in 0..32 {
            for x in 0..32 {
                terrain.set(x, z, if x < 16 { 100 } else { 0 });
            }
        }
        let sites = vec![crate::site::ReincarnationSite::at_cell(
            TribeId::Blue,
            (8, 8),
            100,
        )];
        let mut map = GameMap::bare("t", terrain, sites);
        let wild = |m: &GameMap| {
            m.units
                .iter()
                .filter(|u| u.kind == UnitKind::Wildman)
                .count()
        };
        map.respawn_wildman((8 * 512, 8 * 512));
        assert_eq!(wild(&map), 0, "not a level");
        map.wildmen_at_load = Some(0);
        for _ in 0..20 {
            map.respawn_wildman((8 * 512, 8 * 512));
        }
        assert_eq!(wild(&map), RESPAWN_PER_TRIBE, "up to 6 for one tribe");
        assert!(map.units.iter().all(|u| !is_sea(&map.terrain, u.cell())));
        map.units.clear();
        map.tutorial = true;
        map.respawn_wildman((8 * 512, 8 * 512));
        assert_eq!(wild(&map), 0, "never in the tutorial");
    }

    #[test]
    fn an_idle_wildman_walks_to_the_nearest_tree_in_reach_then_eats() {
        let mut map = map_with(64);
        let w = map.spawn(Owner::Wild, UnitKind::Wildman, AT).id;
        map.trees = vec![crate::tree::Tree::new((35, 32), 0, 3)];
        let tree_pos = (map.trees[0].x, map.trees[0].z);
        map.run(T::new(SEEK_EVERY.period()));
        let arrived = (0..300).find(|_| {
            map.run(T::new(1));
            matches!(
                map.unit(w).unwrap().action,
                Action::Grazing { drink: false, .. }
            )
        });
        assert!(arrived.is_some(), "eating beside the tree");
        let (dx, dz) = (
            crate::unit::torus_delta(map.unit(w).unwrap().x, tree_pos.0),
            crate::unit::torus_delta(map.unit(w).unwrap().z, tree_pos.1),
        );
        assert!(
            (dx.pow(2) + dz.pow(2)) < (3 * 512i32).pow(2),
            "stood close to the tree it is eating beside"
        );
    }

    #[test]
    fn with_no_tree_in_reach_it_drinks_at_the_shore_instead() {
        let mut map = map_with(64);
        for z in 25..40 {
            for x in 40..64 {
                map.terrain.set(x, z, 0);
            }
        }
        let w = map.spawn(Owner::Wild, UnitKind::Wildman, AT).id;
        map.run(T::new(SEEK_EVERY.period()));
        let arrived = (0..400).find(|_| {
            map.run(T::new(1));
            matches!(
                map.unit(w).unwrap().action,
                Action::Grazing { drink: true, .. }
            )
        });
        assert!(arrived.is_some(), "drinking at the shore");
        let u = map.unit(w).unwrap();
        assert!(
            map.is_shore_cell((cell_of(u.x), cell_of(u.z))),
            "standing on the shore it drinks at"
        );
    }

    #[test]
    fn it_wanders_off_again_after_grazing_a_while() {
        let mut map = map_with(64);
        let w = eating_wildman(&mut map);
        assert!(
            matches!(map.unit(w).unwrap().action, Action::Grazing { .. }),
            "test setup: it is grazing"
        );
        map.run(T::new(MEAL_MIN + MEAL_SPAN));
        let grazing = |map: &GameMap| {
            let u = map.unit(w).unwrap();
            matches!(u.action, Action::Grazing { .. }) || u.graze_walk().is_some()
        };
        assert!(!grazing(&map), "left on its own after its meal");
        map.run(T::new(SEEK_EVERY.period() * 2));
        assert!(!grazing(&map), "resting before the next tree");
        map.run(T::new(REST_STEP * (REST_MIN + REST_SPAN)));
        let back = (0..300).any(|_| {
            map.run(T::new(1));
            matches!(
                map.unit(w).unwrap().action,
                Action::Grazing { drink: false, .. }
            )
        });
        assert!(back, "eats again once rested");
    }

    #[test]
    fn a_meal_and_the_rest_after_it_stay_in_the_traced_ranges() {
        let id = |n| crate::unit::UnitId::from_raw(n);
        for n in 0..200 {
            let now = Tick::from_wire(n * 37);
            let meal = meal_ticks(id(n), now).get();
            let rest = tree_rest(id(n), now).get();
            assert!((MEAL_MIN..MEAL_MIN + MEAL_SPAN).contains(&meal));
            assert!(
                (REST_STEP * REST_MIN..REST_STEP * (REST_MIN + REST_SPAN)).contains(&rest)
                    && rest % REST_STEP == 0
            );
            assert!(meal < rest, "the meal ends inside the rest");
            let drink = drink_ticks(id(n), now).get();
            let shore = shore_rest(id(n), now).get();
            assert!((DRINK_MIN..DRINK_MIN + DRINK_SPAN).contains(&drink));
            assert!(
                (116..=228).contains(&shore) && shore % REST_STEP == 0,
                "{shore}"
            );
        }
    }

    #[test]
    fn resting_from_its_tree_it_still_drinks_at_the_shore_facing_the_sea_then_rests_from_it() {
        let mut map = map_with(64);
        for z in 0..64 {
            for x in 40..64 {
                map.terrain.set(x, z, 0);
            }
        }
        let w = map.spawn(Owner::Wild, UnitKind::Wildman, AT).id;
        map.unit_mut(w).unwrap().tree_rest_until = Tick::from_wire(100_000);
        map.trees = vec![crate::tree::Tree::new((30, 32), 0, 3)];
        map.run(T::new(SEEK_EVERY.period()));
        let drinking = (0..400).any(|_| {
            map.run(T::new(1));
            matches!(
                map.unit(w).unwrap().action,
                Action::Grazing { drink: true, .. }
            )
        });
        assert!(drinking, "the shore search runs during the tree rest");
        map.run(T::new(1));
        assert_eq!(
            map.unit(w).unwrap().facing,
            crate::unit::octant(1, 0),
            "facing the sea to the east"
        );
        map.run(T::new(DRINK_MIN + DRINK_SPAN));
        let grazing = |map: &GameMap| {
            let u = map.unit(w).unwrap();
            matches!(u.action, Action::Grazing { .. }) || u.graze_walk().is_some()
        };
        assert!(!grazing(&map), "done drinking");
        map.run(T::new(SEEK_EVERY.period() / 2));
        assert!(!grazing(&map), "resting from the shore");
    }

    #[test]
    fn a_walk_to_a_tree_arrives_near_it_and_gives_up_when_it_is_gone_or_too_long() {
        let tree = GrazeWalk {
            drink: false,
            at: (1000, 1000),
            give_up: Some(Tick::from_wire(128)),
        };
        let now = Tick::from_wire(10);
        assert_eq!(
            walk_turn(tree, (900, 1100), now, true),
            WalkTurn::Arrived,
            "within 120 on both axes"
        );
        assert_eq!(walk_turn(tree, (879, 1000), now, true), WalkTurn::KeepGoing);
        assert_eq!(
            walk_turn(tree, (900, 1000), now, false),
            WalkTurn::GiveUp,
            "the tree is gone"
        );
        assert_eq!(
            walk_turn(tree, (0, 0), Tick::from_wire(128), true),
            WalkTurn::GiveUp,
            "out of time"
        );
        let shore = GrazeWalk {
            drink: true,
            at: (1000, 1000),
            give_up: None,
        };
        assert_eq!(
            walk_turn(shore, (1057, 1000), Tick::from_wire(9999), true),
            WalkTurn::KeepGoing,
            "within 56 on both axes"
        );
        assert_eq!(
            walk_turn(shore, (1056, 944), Tick::from_wire(9999), true),
            WalkTurn::Arrived
        );
        assert_eq!(
            walk_turn(shore, (0, 0), now, false),
            WalkTurn::GiveUp,
            "no longer shore"
        );
    }

    #[test]
    fn with_nothing_in_reach_it_strolls_then_stands_a_while() {
        let mut map = map_with(64);
        let w = map.spawn(Owner::Wild, UnitKind::Wildman, AT).id;
        map.tick();
        let over = map.unit(w).unwrap().stroll_until;
        let mut turns = [0u32; 2];
        while over.since(map.now) > 1 {
            let walking = map.unit(w).unwrap().action != Action::Idle;
            assert!(!walking || turns[1] == 0, "one walk, then it stands");
            turns[usize::from(!walking)] += 1;
            map.tick();
        }
        assert!((20..=70).contains(&turns[0]), "{turns:?}");
        assert!((50..=145).contains(&turns[1]), "{turns:?}");
        let u = map.unit(w).unwrap();
        assert!(torus_cells(AT, (u.x, u.z)) >= 2, "it went somewhere");
        map.run(T::new(2));
        assert!(map.unit(w).unwrap().action != Action::Idle, "off again");
    }

    fn eating_wildman(map: &mut GameMap) -> crate::unit::UnitId {
        let w = map.spawn(Owner::Wild, UnitKind::Wildman, AT).id;
        map.trees = vec![crate::tree::Tree::new((35, 32), 0, 3)];
        map.run(T::new(SEEK_EVERY.period()));
        (0..300).find(|_| {
            map.run(T::new(1));
            matches!(map.unit(w).unwrap().action, Action::Grazing { .. })
        });
        w
    }

    #[test]
    fn it_faces_its_tree_close_by_and_stops_eating_once_it_is_gone() {
        let mut map = map_with(64);
        let w = eating_wildman(&mut map);
        let u = map.unit(w).unwrap();
        let Action::Grazing {
            drink: false, at, ..
        } = u.action
        else {
            panic!("eating: {:?}", u.action)
        };
        assert_eq!(at, (map.trees[0].x, map.trees[0].z));
        let (dx, dz) = (
            crate::unit::torus_delta(u.x, at.0),
            crate::unit::torus_delta(u.z, at.1),
        );
        assert!(dx.abs() <= TREE_REACH && dz.abs() <= TREE_REACH);
        assert_eq!(u.facing, crate::unit::octant(dx, dz));
        map.trees.clear();
        map.run(T::new(1));
        assert_eq!(map.unit(w).unwrap().action, Action::Idle);
    }

    #[test]
    fn a_wildman_walking_to_a_tree_that_goes_stops() {
        let mut map = map_with(64);
        let w = map.spawn(Owner::Wild, UnitKind::Wildman, AT).id;
        map.trees = vec![crate::tree::Tree::new((40, 32), 0, 3)];
        map.run(T::new(SEEK_EVERY.period()));
        assert!(
            map.unit(w).unwrap().graze_walk().is_some(),
            "test setup: on its way"
        );
        map.trees.clear();
        map.run(T::new(1));
        assert_eq!(map.unit(w).unwrap().action, Action::Idle);
        assert!(map.unit(w).unwrap().graze_walk().is_none());
    }

    #[test]
    fn is_shore_cell_wants_dry_walkable_ground_next_to_the_sea() {
        let mut map = map_with(64);
        for z in 29..=32 {
            for x in 30..=33 {
                map.terrain.set(x, z, 0);
            }
        }
        assert!(
            !map.is_shore_cell((31, 30)),
            "wet itself: not shore, that's open sea"
        );
        assert!(
            map.is_shore_cell((30, 30)),
            "dry, right next to that sea cell"
        );
        assert!(
            !map.is_shore_cell((10, 10)),
            "far from any sea: just inland"
        );
    }
}
