//! A computer tribe's marker tasks (rev/ai.md "Rally, preach and convert at a marker (tasks 25, 11, 2)",
//! ai-scripts.md "People, buildings and orders"): `SEND_ALL_PEOPLE_TO_MARKER` rallies the whole tribe at one point
//! found round the marker, `PREACH_AT_MARKER` sends one preacher to preach there, `CONVERT_AT_MARKER` gives the
//! get-wildmen task (`WildHunt`, `STATE_SHAMAN_GET_WILDS`) its next target.

use crate::map::GameMap;
use crate::path::Ground;
use crate::tribes::TribeId;
use crate::unit::{Action, UnitId, UnitKind};
use pop3_format::WORLD_UNITS_PER_CELL;

/// Cells tried round a marker for a rally point (task 25's 23 tries).
pub const RALLY_TRIES: usize = 23;
/// `INT_ATTR_USE_PREACHER_FOR_DEFENCE`.
pub(crate) const USE_PREACHER_FOR_DEFENCE: pop3_ai_script::field::InternalVar =
    pop3_ai_script::field::InternalVar(1031);
/// The preacher patrol's radius round home before the tribe has any building, cells (task 11 from task 9); then
/// twice its farthest building's distance (`GameMap::ai_farthest_building`).
pub const PATROL_RADIUS: i32 = 24;

/// `INT_ATTR_EXPANSION`: how far from home, in half cells, the get-wildmen task looks for wildmen (task 2).
const EXPANSION: pop3_ai_script::field::InternalVar = pop3_ai_script::field::InternalVar(1000);
/// The blocks it counts them in, cells a side (task 2).
pub const WILD_BLOCK: i32 = 16;

/// The square round a point the get-wildmen task counts wildmen in, cells either side (task 2).
pub const WILD_RADIUS: i32 = 3;
/// How far the get-wildmen target moves at a try, cells (task 2).
pub const WILD_STEP: i32 = 3;
/// The get-wildmen task gives up once its counter passes this (task 2).
pub const WILD_GIVE_UP: u16 = 600;
/// More wildmen than this round her or at the target: the walk is cut short (task 2).
pub const WILD_CROWD: usize = 4;
/// At most this many at the target while she walks: she may cast early at a crowd round her (task 2).
pub const WILD_FEW: usize = 3;

/// The get-wildmen task under way (rev/ai.md "Rally, preach and convert at a marker", task 2): the shaman walked to
/// `target`, which drifts toward the densest wildmen; `counter` counts its turns.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct WildHunt {
    pub target: (u16, u16),
    pub counter: u16,
}

fn cell_of((x, z): (u16, u16)) -> (i32, i32) {
    (
        (x as u32 / WORLD_UNITS_PER_CELL) as i32,
        (z as u32 / WORLD_UNITS_PER_CELL) as i32,
    )
}

fn centre_of((cx, cz): (i32, i32), size: i32) -> (u16, u16) {
    let c = |v: i32| {
        (v.rem_euclid(size) as u32 * WORLD_UNITS_PER_CELL + WORLD_UNITS_PER_CELL / 2) as u16
    };
    (c(cx), c(cz))
}

impl GameMap {
    /// Plain walkable land for a rally point (the original's ground kind 0): no corner at sea level (not coast or
    /// sea), a quarter gentle enough to stand on, no building and nothing blocking it.
    pub(crate) fn rally_ground(&self, cell: (i32, i32)) -> bool {
        let (x, z) = cell;
        let dry = [(0, 0), (1, 0), (0, 1), (1, 1)]
            .iter()
            .all(|&(dx, dz)| !self.terrain.is_water(x + dx, z + dz));
        let ground = self.ground();
        dry && crate::walkable::any_gentle(&self.terrain, cell)
            && !ground.walled(cell)
            && ground.blocked(cell).is_none()
    }

    /// The rally point round `at`: the centre of the first cell of `RALLY_TRIES` along the original's square spiral
    /// round its cell (`ai_site::spiral`: ring 1 from (-1, +1), then ring 2, never the cell itself; rev/ai.md "Rally
    /// details, the wildmen task's start check, the drum tower garrison, the flyby tooltip") that is plain walkable
    /// land (`rally_ground`).
    pub fn rally_point(&self, at: (u16, u16)) -> Option<(u16, u16)> {
        let (cx, cz) = cell_of(at);
        let size = self.terrain.size() as i32;
        (0..RALLY_TRIES as u32)
            .map(|i| crate::ai_site::spiral(i, 0))
            .map(|(dx, dz)| (cx + dx, cz + dz))
            .find(|&c| self.rally_ground(c))
            .map(|c| centre_of(c, size))
    }

    /// `SEND_ALL_PEOPLE_TO_MARKER`: every living person of the tribe but the drowning and ghosts (the shaman, the
    /// busy, the housed and the boarded too) is sent to one rally point round `at` (`rally_point`; none: nobody
    /// moves). No state gate and no return: each call is one more rally. Those inside a building come out at its
    /// door first [guess: what the original's held move does to them is not traced]. Those aboard stay aboard, their
    /// vehicle driven to the point (rev/vehicles.md "Vehicle passengers given an order", corrected and measured
    /// [exe, live]: a move keeps its rider aboard to the end).
    pub(crate) fn ai_send_all_to(&mut self, owner: TribeId, at: (u16, u16)) {
        let Some(point) = self.rally_point(at) else {
            return;
        };
        let people: Vec<UnitId> = self
            .units
            .iter()
            .filter(|u| {
                u.owner == owner
                    && u.is_person()
                    && !matches!(u.action, Action::Drowning { .. })
                    && u.kind != UnitKind::Wildman
            })
            .map(|u| u.id)
            .collect();
        for &id in &people {
            if let Some(i) = self.unit_index(id)
                && let Some(inside) = self.units[i].inside.take()
            {
                (self.units[i].x, self.units[i].z) = inside.door;
                self.units[i].action = Action::Idle;
            }
        }
        let mut vehicles: Vec<crate::vehicle::VehicleId> = Vec::new();
        for &id in &people {
            if let Some(v) = self.unit(id).and_then(|u| u.aboard)
                && !vehicles.contains(&v)
            {
                vehicles.push(v);
            }
        }
        for v in vehicles {
            self.apply(&crate::command::Command::MoveVehicle {
                player: owner,
                vehicle: v,
                to: point,
            });
        }
        let on_foot: Vec<UnitId> = people
            .into_iter()
            .filter(|&id| self.unit(id).is_some_and(|u| u.aboard.is_none()))
            .collect();
        for command in self.move_orders(owner, &on_foot, point) {
            self.apply(&command);
        }
    }
}

impl GameMap {
    /// Whether one of `owner`'s people already preaches on `cell`, or a preacher of it is on its way there: no
    /// second sermon at the same marker.
    fn preaching_at(&self, owner: TribeId, cell: (i32, i32)) -> bool {
        self.units.iter().any(|u| {
            u.owner == owner
                && u.is_alive()
                && match u.action {
                    Action::Preaching(_) => cell_of((u.x, u.z)) == cell,
                    Action::Walking { to } => u.kind == UnitKind::Preacher && cell_of(to) == cell,
                    _ => false,
                }
        })
    }

    /// A preacher task 11 may take: alive, not a ghost, at rest (idle in the open, resting in a hut) or already
    /// preaching; not in a tower or any other building than a hut (rev/ai.md "Rally, preach and convert at a
    /// marker": flags 0x47; a staffed building read as any non-hut [guess]).
    fn preacher_for_task(&self, u: &crate::unit::Unit) -> bool {
        if u.kind != UnitKind::Preacher || !u.is_person() || u.aboard.is_some() {
            return false;
        }
        match u.inside {
            Some(inside) => self
                .building(inside.building)
                .is_some_and(|b| matches!(b.kind, crate::building::BuildingKind::Hut { .. })),
            None => matches!(u.action, Action::Idle | Action::Preaching(_)) && u.work.is_none(),
        }
    }

    /// Task 9's preacher patrol (rev/ai.md "Rally, preach and convert at a marker"): with `STATE_PREACH` on and
    /// `INT_ATTR_USE_PREACHER_FOR_DEFENCE` set, no intruder in its base watch, on a 1-in-2 roll, the nearest eligible preacher walks to preach at a
    /// random point of plain land within twice its farthest building's distance of home (`PATROL_RADIUS` with none;
    /// 23 tries). Whether it went; on the other half the
    /// caller posts a spare defender instead (task 15, `ai_post_defender`).
    pub(crate) fn ai_preacher_patrol(&mut self, owner: TribeId) -> bool {
        let Some(i) = self.ai_index(owner) else {
            return false;
        };
        if !self.ai[i].state(crate::ai::state::PREACH)
            || self.ai[i].attr(USE_PREACHER_FOR_DEFENCE) == 0
            || self.ai_intruder(owner).is_some()
        {
            return false;
        }
        let Some(home) = self.ai_home(owner) else {
            return false;
        };
        let (hx, hz) = cell_of(home);
        let size = self.terrain.size() as i32;
        let radius = match self.ai_farthest_building(owner) {
            0 => PATROL_RADIUS,
            cells => 2 * cells,
        };
        let span = (2 * radius + 1) as u32;
        let mut point = None;
        for _ in 0..RALLY_TRIES {
            let dx = (self.rng.next_u32() % span) as i32 - radius;
            let dz = (self.rng.next_u32() % span) as i32 - radius;
            let cell = ((hx + dx).rem_euclid(size), (hz + dz).rem_euclid(size));
            let at = centre_of(cell, size);
            // A way must lead there [ours, as for whoever is sent]: not across the sea or up a cliff.
            if self.rally_ground(cell) && self.walk_leads_to(home, at) {
                point = Some(at);
                break;
            }
        }
        let Some(at) = point else {
            return false;
        };
        self.send_preacher(owner, at)
    }

    /// `PREACH_AT_MARKER` as task 11: with `STATE_PREACH` on and nobody of the tribe preaching at or bound for the
    /// marker's cell, the nearest eligible preacher (`preacher_for_task`, `send_preacher`; the first within 9 cells on both
    /// axes, in list order) walks to `at` and preaches there: its own scan starts a sermon with whoever comes near
    /// (`start_sermons`), again and again, until something re-tasks it; it does not come back. Ours has no task
    /// slots, so the "more than 4 of the 10 slots free" gate is not modelled; the original's attack-a-place walk and
    /// sermon-at-a-place order are a plain walk here, the scan running on the way as on any order.
    pub(crate) fn ai_preach_at(&mut self, owner: TribeId, at: (u16, u16)) {
        if !self.ai_state(owner, crate::ai::state::PREACH) || self.preaching_at(owner, cell_of(at))
        {
            return;
        }
        self.send_preacher(owner, at);
    }

    /// Task 11's walk: the eligible preacher (`preacher_for_task`) the computer's worker pick takes for `at`
    /// (`ai_pick_one`: the first of the best tier within 9 cells, else the nearest) comes out of its hut and walks to
    /// `at`. Whether one went.
    fn send_preacher(&mut self, owner: TribeId, at: (u16, u16)) -> bool {
        let Some(unit) = self.ai_pick_one(at, crate::ai_pick::Skip::default(), |u| {
            u.owner == owner
                && self.preacher_for_task(u)
                && self.walk_leads_to(Self::sets_off_from(u), at)
        }) else {
            return false;
        };
        self.ai_bring_out(unit);
        self.apply(&crate::command::Command::OrderUnit {
            player: owner,
            unit,
            order: crate::unit::Order::MoveTo { x: at.0, z: at.1 },
        });
        true
    }
}

impl GameMap {
    /// `CONVERT_AT_MARKER`: the next get-wildmen task goes to `at` instead of searching; a later call before it
    /// starts overwrites it. Nothing else: no task, no order.
    pub(crate) fn ai_convert_at(&mut self, owner: TribeId, at: (u16, u16)) {
        if let Some(i) = self.ai_index(owner) {
            self.ai[i].convert_target = Some(at);
        }
    }

    /// Wildmen in the square of `WILD_RADIUS` cells round `at`'s cell.
    fn wildmen_round(&self, at: (u16, u16)) -> usize {
        let (cx, cz) = cell_of(at);
        let size = self.terrain.size() as i32;
        let gap = |a: i32, b: i32| {
            let d = (a - b).rem_euclid(size);
            d.min(size - d)
        };
        self.units
            .iter()
            .filter(|u| u.kind == UnitKind::Wildman && u.is_alive())
            .filter(|u| {
                let (x, z) = cell_of((u.x, u.z));
                gap(x, cx) <= WILD_RADIUS && gap(z, cz) <= WILD_RADIUS
            })
            .count()
    }

    /// The target with the most wildmen of it and its four `WILD_STEP` neighbours (x first, then z), the first
    /// best kept.
    fn wild_climb(&self, target: (u16, u16)) -> ((u16, u16), usize) {
        let step = (WILD_STEP as u32 * WORLD_UNITS_PER_CELL) as u16;
        [
            target,
            (target.0.wrapping_add(step), target.1),
            (target.0.wrapping_sub(step), target.1),
            (target.0, target.1.wrapping_add(step)),
            (target.0, target.1.wrapping_sub(step)),
        ]
        .into_iter()
        .map(|t| (t, self.wildmen_round(t)))
        .fold((target, 0), |best, c| if c.1 > best.1 { c } else { best })
    }

    /// Whether the shaman may cast Convert now: not already casting or on her way to, charged, and the recent-casts
    /// bucket has room.
    fn wild_cast_gates(&self, owner: TribeId) -> bool {
        let free = self
            .shaman_of(owner)
            .is_some_and(|s| s.walking_to_cast().is_none() && s.casting().is_none());
        free && self.has_cast(owner, crate::spell_book::SpellKind::Convert)
            && self.ai_bucket_allows(owner, crate::spell_book::SpellKind::Convert)
    }

    /// The middle of the wildmen of the block of `WILD_BLOCK` cells a side holding the most of them, the nearest to
    /// `home` on a tie, of those whose centre lies within `reach` half cells of it [guess: in a straight line].
    fn wild_block(&self, home: (u16, u16), reach: i32) -> Option<(u16, u16)> {
        let block = |v: u16| cell_of((v, 0)).0 / WILD_BLOCK;
        let half = (WILD_BLOCK as u32 * WORLD_UNITS_PER_CELL / 2) as i32;
        let centre = |b: i32| (b * 2 * half + half) as u16;
        let reach = (reach.max(0) as i64 * WORLD_UNITS_PER_CELL as i64 / 2).pow(2);
        let mut blocks: std::collections::BTreeMap<(i32, i32), (i64, i64, i64)> =
            Default::default();
        for u in self
            .units
            .iter()
            .filter(|u| u.kind == UnitKind::Wildman && u.is_alive())
        {
            let sum = blocks.entry((block(u.z), block(u.x))).or_default();
            *sum = (sum.0 + 1, sum.1 + u.x as i64, sum.2 + u.z as i64);
        }
        blocks
            .into_iter()
            .map(|((bz, bx), sum)| {
                let d = crate::map::torus_dist2(home, (centre(bx), centre(bz)));
                (d, sum)
            })
            .filter(|&(d, _)| d <= reach)
            .min_by_key(|&(d, (n, ..))| (-n, d))
            .map(|(_, (n, x, z))| ((x / n) as u16, (z / n) as u16))
    }

    /// The get-wildmen task's start: with `STATE_SHAMAN_GET_WILDS` on and a wildman on the map, the target is the
    /// `CONVERT_AT_MARKER` cell (taken once) or else amid the wildmen of the fullest block (`wild_block`), snapped to
    /// walkable land (`rally_point`); her at rest (idle in the open), she walks there. A tribe owning no vehicle
    /// sends her only where a route leads; owning any, without that test (rev/ai.md "Rally details, the wildmen
    /// task's start check, the drum tower garrison, the flyby tooltip" [exe]).
    fn start_wild_hunt(&mut self, i: usize) {
        let owner = self.ai[i].owner;
        if !self.ai[i].state(crate::ai::state::SHAMAN_GET_WILDS)
            || !self
                .units
                .iter()
                .any(|u| u.kind == UnitKind::Wildman && u.is_alive())
        {
            return;
        }
        let home = self.ai_home(owner);
        let wanted = self.ai[i]
            .convert_target
            .take()
            .or_else(|| self.wild_block(home?, self.ai_attr(owner, EXPANSION)));
        let Some(target) = wanted.and_then(|w| self.rally_point(w)) else {
            return;
        };
        let Some((shaman, at)) = self
            .shaman_of(owner)
            .filter(|s| s.is_alive() && s.in_the_open() && s.action == Action::Idle)
            .map(|s| (s.id, (s.x, s.z)))
        else {
            return;
        };
        let has_vehicle = self.vehicles.entries().any(|(_, v)| v.owner == owner);
        let reachable = || {
            crate::path::route(
                &self.ground(),
                crate::path::Mobility::Walk,
                at,
                target,
                false,
            )
            .is_some()
        };
        if !has_vehicle && !reachable() {
            return;
        }
        self.apply(&crate::command::Command::OrderUnit {
            player: owner,
            unit: shaman,
            order: crate::unit::Order::MoveTo {
                x: target.0,
                z: target.1,
            },
        });
        self.ai[i].wild_hunt = Some(WildHunt { target, counter: 0 });
    }

    /// One turn of a running get-wildmen task; whether it goes on.
    fn step_wild_hunt(&mut self, owner: TribeId, hunt: &mut WildHunt) -> bool {
        let Some((shaman, at, resting)) = self
            .shaman_of(owner)
            .filter(|s| s.is_alive())
            .map(|s| (s.id, (s.x, s.z), s.action == Action::Idle))
        else {
            return false;
        };
        let stand_down = |map: &mut GameMap| {
            map.apply(&crate::command::Command::OrderUnit {
                player: owner,
                unit: shaman,
                order: crate::unit::Order::Stop,
            });
        };
        hunt.counter += 1;
        if hunt.counter > WILD_GIVE_UP {
            stand_down(self);
            return false;
        }
        let (target, n) = self.wild_climb(hunt.target);
        hunt.target = target;
        let cast = |map: &mut GameMap| {
            map.ai_cast_at(owner, crate::spell_book::SpellKind::Convert, target);
        };
        if !resting && n <= WILD_FEW {
            if self.wildmen_round(at) > WILD_CROWD && self.wild_cast_gates(owner) {
                cast(self);
                return false;
            }
            return true;
        }
        if n == 0 {
            stand_down(self);
            return false;
        }
        let in_range = self
            .cast_range(owner, crate::spell_book::SpellKind::Convert)
            .is_some_and(|r| crate::cast_range::within(at, target, r));
        if in_range && self.wild_cast_gates(owner) {
            cast(self);
            return false;
        }
        true
    }

    /// Each computer tribe's get-wildmen task, every turn: started when none runs (`start_wild_hunt`), else one
    /// step: count the wildmen round the target and move it toward more, cast Convert there once in range (early at
    /// a crowd round her while she walks), stand down with none left or after `WILD_GIVE_UP` turns [ours: one per
    /// turn, the original adds its busy task slots].
    pub(crate) fn tend_ai_wild_hunts(&mut self) {
        for i in 0..self.ai.len() {
            let owner = self.ai[i].owner;
            if let Some(mut hunt) = self.ai[i].wild_hunt {
                let goes_on = self.step_wild_hunt(owner, &mut hunt);
                self.ai[i].wild_hunt = goes_on.then_some(hunt);
            }
        }
    }

    /// The goal sweep's get-wildmen goal (task 2): a hunt starts when none runs (`start_wild_hunt`); whether one did.
    pub(crate) fn ai_get_wildmen(&mut self, owner: TribeId) -> bool {
        let Some(i) = self.ai_index(owner) else {
            return false;
        };
        if self.ai[i].wild_hunt.is_some() {
            return false;
        }
        self.start_wild_hunt(i);
        self.ai[i].wild_hunt.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::NativeAi;
    use crate::site::ReincarnationSite;
    use crate::terrain::Heightmap;

    fn red_land() -> GameMap {
        let mut terrain = Heightmap::new(64);
        for z in 0..64 {
            for x in 0..64 {
                terrain.set(x, z, 100);
            }
        }
        let sites = vec![ReincarnationSite::at_cell(TribeId::Red, (20, 20), 100)];
        let mut map = GameMap::bare("t", terrain, sites).with_shamans();
        map.ai.push(NativeAi::new(TribeId::Red));
        map
    }

    fn moving(map: &GameMap, u: UnitId) -> bool {
        !matches!(map.unit(u).unwrap().action, Action::Idle)
    }

    #[test]
    fn the_rally_spiral_never_tries_the_marker_s_own_cell() {
        let tries: Vec<_> = (0..RALLY_TRIES as u32)
            .map(|i| crate::ai_site::spiral(i, 0))
            .collect();
        assert!(!tries.contains(&(0, 0)));
        assert_eq!(tries[0], (-1, 1));
        assert_eq!(tries[8], (-2, 2), "ring 2 from its corner");
        assert_eq!(tries[RALLY_TRIES - 1], (-2, 0), "the last tried");
    }

    #[test]
    fn the_rally_point_skips_the_sea_and_coast_round_the_marker() {
        let mut map = red_land();
        for z in 29..=31 {
            for x in 29..=31 {
                map.terrain.set(x, z, 0);
            }
        }
        let point = map.rally_point((30 * 512 + 256, 30 * 512 + 256)).unwrap();
        let cell = cell_of(point);
        assert!(map.rally_ground(cell));
        assert_ne!(cell, (30, 30));
        let mut sea = red_land();
        for z in 0..64 {
            for x in 0..64 {
                sea.terrain.set(x, z, 0);
            }
        }
        assert_eq!(sea.rally_point((30 * 512, 30 * 512)), None);
    }

    #[test]
    fn everyone_rallies_the_shaman_and_the_housed_too_ghosts_do_not() {
        let mut map = red_land();
        let shaman = map.shaman_of(TribeId::Red).unwrap().id;
        let brave = map
            .spawn(TribeId::Red, UnitKind::Brave, (10 * 512, 10 * 512))
            .id;
        let ghost = map
            .spawn(TribeId::Red, UnitKind::Brave, (11 * 512, 10 * 512))
            .id;
        map.unit_mut(ghost).unwrap().statuses.ghost = true;
        let housed = map
            .spawn(TribeId::Red, UnitKind::Brave, (12 * 512, 10 * 512))
            .id;
        map.unit_mut(housed).unwrap().inside = Some(crate::unit::Inside {
            building: crate::building::BuildingId::from_raw(99),
            door: (12 * 512, 11 * 512),
        });
        let blue = map
            .spawn(TribeId::Blue, UnitKind::Brave, (13 * 512, 10 * 512))
            .id;
        map.ai_send_all_to(TribeId::Red, (40 * 512 + 256, 40 * 512 + 256));
        assert!(moving(&map, shaman) && moving(&map, brave) && moving(&map, housed));
        assert!(map.unit(housed).unwrap().inside.is_none());
        assert!(!moving(&map, ghost), "a ghost gets no order");
        assert!(!moving(&map, blue));
    }

    fn preach_on(map: &mut GameMap) {
        let i = map.ai_index(TribeId::Red).unwrap();
        map.ai[i].set_state(crate::ai::state::PREACH, true);
    }

    #[test]
    fn preach_needs_the_state_and_takes_the_nearest_preacher() {
        let mut map = red_land();
        let far = map
            .spawn(TribeId::Red, UnitKind::Preacher, (2 * 512, 2 * 512))
            .id;
        let near = map
            .spawn(TribeId::Red, UnitKind::Preacher, (35 * 512, 35 * 512))
            .id;
        let at = (40 * 512 + 256, 40 * 512 + 256);
        map.ai_preach_at(TribeId::Red, at);
        assert!(!moving(&map, near), "STATE_PREACH off");
        preach_on(&mut map);
        map.ai_preach_at(TribeId::Red, at);
        assert!(moving(&map, near) && !moving(&map, far));
        map.ai_preach_at(TribeId::Red, at);
        assert!(!moving(&map, far), "one is already on its way there");
    }

    #[test]
    fn a_preacher_within_9_cells_is_taken_first_in_list_order() {
        let mut map = red_land();
        preach_on(&mut map);
        let far = map
            .spawn(TribeId::Red, UnitKind::Preacher, (25 * 512, 25 * 512))
            .id;
        let first = map
            .spawn(TribeId::Red, UnitKind::Preacher, (33 * 512, 33 * 512))
            .id;
        let nearer = map
            .spawn(TribeId::Red, UnitKind::Preacher, (39 * 512, 39 * 512))
            .id;
        map.ai_preach_at(TribeId::Red, (40 * 512, 40 * 512));
        assert!(moving(&map, first) && !moving(&map, nearer) && !moving(&map, far));
    }

    #[test]
    fn a_tower_garrison_and_a_busy_preacher_are_not_taken() {
        let mut map = red_land();
        preach_on(&mut map);
        let busy = map
            .spawn(TribeId::Red, UnitKind::Preacher, (35 * 512, 35 * 512))
            .id;
        map.unit_mut(busy).unwrap().action = Action::Walking { to: (0, 0) };
        let tower = map.add_building(crate::building::Building::new(
            crate::building::BuildingKind::DrumTower,
            TribeId::Red,
            30 * 512 + 256,
            30 * 512 + 256,
            0,
        ));
        let garrison = map
            .spawn(TribeId::Red, UnitKind::Preacher, (30 * 512, 30 * 512))
            .id;
        map.unit_mut(garrison).unwrap().inside = Some(crate::unit::Inside {
            building: tower,
            door: (30 * 512, 31 * 512),
        });
        map.ai_preach_at(TribeId::Red, (40 * 512, 40 * 512));
        assert_eq!(
            map.unit(busy).unwrap().action,
            Action::Walking { to: (0, 0) }
        );
        assert!(map.unit(garrison).unwrap().inside.is_some());
    }

    fn wild_on(map: &mut GameMap) {
        let i = map.ai_index(TribeId::Red).unwrap();
        map.ai[i].set_state(crate::ai::state::SHAMAN_GET_WILDS, true);
        let t = &mut map.tribe_state[TribeId::Red as usize];
        t.spells.set(
            crate::spell_book::SpellKind::Convert,
            crate::spell_book::Availability::Unlimited,
        );
    }

    #[test]
    fn convert_at_marker_alone_does_nothing() {
        let mut map = red_land();
        let shaman = map.shaman_of(TribeId::Red).unwrap().id;
        map.spawn(
            crate::tribes::Owner::Wild,
            UnitKind::Wildman,
            (30 * 512, 20 * 512),
        );
        map.ai_convert_at(TribeId::Red, (30 * 512, 20 * 512));
        map.tend_ai_wild_hunts();
        assert!(!moving(&map, shaman), "STATE_SHAMAN_GET_WILDS off");
        let i = map.ai_index(TribeId::Red).unwrap();
        assert!(map.ai[i].convert_target.is_some());
    }

    #[test]
    fn the_shaman_walks_to_the_marker_and_converts_the_wildmen_there() {
        let mut map = red_land();
        wild_on(&mut map);
        let wild: Vec<UnitId> = [(40, 20), (41, 20), (40, 21)]
            .into_iter()
            .map(|(x, z)| {
                map.spawn(
                    crate::tribes::Owner::Wild,
                    UnitKind::Wildman,
                    (x * 512, z * 512),
                )
                .id
            })
            .collect();
        map.ai_convert_at(TribeId::Red, (40 * 512 + 256, 20 * 512 + 256));
        let mut cast = false;
        for _ in 0..600 {
            map.tick();
            cast |= map.casts(TribeId::Red, crate::spell_book::SpellKind::Convert) > 0;
            if cast {
                break;
            }
        }
        assert!(cast, "she cast Convert there");
        let i = map.ai_index(TribeId::Red).unwrap();
        assert!(map.ai[i].convert_target.is_none(), "taken once");
        assert!(wild.iter().all(|&w| map.unit(w).is_some()));
    }

    #[test]
    fn with_no_vehicle_she_goes_only_where_a_route_leads() {
        for vehicle in [false, true] {
            let mut map = red_land();
            for z in 0..64 {
                for x in (32..36).chain(52..56) {
                    map.terrain.set(x, z, 0);
                }
            }
            wild_on(&mut map);
            let shaman = map.shaman_of(TribeId::Red).unwrap().id;
            map.spawn(
                crate::tribes::Owner::Wild,
                UnitKind::Wildman,
                (45 * 512, 20 * 512),
            );
            if vehicle {
                map.add_vehicle(crate::vehicle::Vehicle::new(
                    crate::vehicle::VehicleKind::Boat,
                    TribeId::Red,
                    (10 * 512, 10 * 512),
                    crate::angle::Angle::ZERO,
                ));
            }
            map.ai_convert_at(TribeId::Red, (45 * 512 + 256, 20 * 512 + 256));
            map.ai_get_wildmen(TribeId::Red);
            assert_eq!(moving(&map, shaman), vehicle, "vehicle {vehicle}");
        }
    }

    #[test]
    fn the_target_drifts_toward_the_densest_wildmen() {
        let mut map = red_land();
        for (x, z) in [(46, 20), (47, 20), (46, 21)] {
            map.spawn(
                crate::tribes::Owner::Wild,
                UnitKind::Wildman,
                (x * 512, z * 512),
            );
        }
        map.spawn(
            crate::tribes::Owner::Wild,
            UnitKind::Wildman,
            (40 * 512, 20 * 512),
        );
        let (t, n) = map.wild_climb((40 * 512 + 256, 20 * 512 + 256));
        assert_eq!((cell_of(t), n), ((43, 20), 3));
    }

    #[test]
    fn the_hunt_goes_amid_the_fullest_block_in_reach() {
        let mut map = red_land();
        let mut wild = |x: u16, z: u16| {
            map.spawn(
                crate::tribes::Owner::Wild,
                UnitKind::Wildman,
                (x * 512, z * 512),
            );
        };
        wild(18, 18);
        for (x, z) in [(34, 20), (36, 20), (35, 23)] {
            wild(x, z);
        }
        let home = (20 * 512, 20 * 512);
        assert_eq!(map.wild_block(home, 0), None, "nothing within 0");
        assert_eq!(map.wild_block(home, 14), Some((18 * 512, 18 * 512)));
        assert_eq!(map.wild_block(home, 48), Some((35 * 512, 21 * 512)));
    }

    #[test]
    fn a_preacher_is_only_sent_where_a_walk_leads() {
        let mut map = red_land();
        for z in 0..64 {
            for x in 30..34 {
                map.terrain.set(x, z, 0);
            }
            for x in 60..64 {
                map.terrain.set(x, z, 0);
            }
        }
        let p = map
            .spawn(TribeId::Red, UnitKind::Preacher, (20 * 512, 22 * 512))
            .id;
        let i = map.ai_index(TribeId::Red).unwrap();
        map.ai[i].set_state(crate::ai::state::PREACH, true);
        map.ai_preach_at(TribeId::Red, (45 * 512 + 256, 22 * 512 + 256));
        assert!(!moving(&map, p), "across the sea");
        map.ai_preach_at(TribeId::Red, (12 * 512 + 256, 22 * 512 + 256));
        assert!(moving(&map, p));
    }

    #[test]
    fn the_preacher_patrol_needs_the_state_and_the_attribute() {
        let sent = |state: bool, attr: i32| {
            let mut map = red_land();
            let i = map.ai_index(TribeId::Red).unwrap();
            map.ai[i].set_state(crate::ai::state::PREACH, state);
            map.ai[i].set_attr(USE_PREACHER_FOR_DEFENCE, attr);
            let p = map
                .spawn(TribeId::Red, UnitKind::Preacher, (20 * 512, 22 * 512))
                .id;
            let went = (0..16).any(|_| map.ai_preacher_patrol(TribeId::Red));
            (went, moving(&map, p))
        };
        assert_eq!(sent(false, 1), (false, false));
        assert_eq!(sent(true, 0), (false, false));
        assert_eq!(sent(true, 1), (true, true));
    }

    fn crew(
        map: &mut GameMap,
        kind: crate::vehicle::VehicleKind,
        cell: (u16, u16),
    ) -> (crate::vehicle::VehicleId, UnitId) {
        let at = (cell.0 * 512 + 256, cell.1 * 512 + 256);
        let v = map.add_vehicle(crate::vehicle::Vehicle::new(
            kind,
            crate::tribes::Owner::Tribe(TribeId::Red),
            at,
            crate::angle::Angle::ZERO,
        ));
        let u = map.spawn(TribeId::Red, UnitKind::Brave, at);
        u.aboard = Some(v);
        let id = u.id;
        map.vehicles.get_mut(v).unwrap().seat(id, TribeId::Red);
        (v, id)
    }

    #[test]
    fn people_aboard_stay_aboard_and_their_vehicle_goes() {
        let mut map = red_land();
        let (balloon, rider) = crew(&mut map, crate::vehicle::VehicleKind::Balloon, (30, 30));
        map.ai_send_all_to(TribeId::Red, (40 * 512 + 256, 40 * 512 + 256));
        map.run(crate::time::Ticks::new(400));
        assert_eq!(
            map.unit(rider).unwrap().aboard,
            Some(balloon),
            "a move keeps him aboard"
        );
        let v = map.vehicle(balloon).unwrap();
        assert!(v.x / 512 >= 37 && v.z / 512 >= 37, "driven there");

        let mut sea = red_land();
        for z in 0..64 {
            for x in 40..64 {
                sea.terrain.set(x, z, 0);
            }
        }
        let (boat, sailor) = crew(&mut sea, crate::vehicle::VehicleKind::Boat, (55, 30));
        sea.ai_send_all_to(TribeId::Red, (30 * 512 + 256, 30 * 512 + 256));
        assert_eq!(
            sea.unit(sailor).unwrap().aboard,
            Some(boat),
            "no way out: aboard"
        );
        assert!(matches!(
            sea.vehicle(boat).unwrap().state,
            crate::vehicle::State::Moving { .. }
        ));
    }

    #[test]
    fn no_rally_point_nobody_moves() {
        let mut map = red_land();
        let brave = map
            .spawn(TribeId::Red, UnitKind::Brave, (10 * 512, 10 * 512))
            .id;
        for z in 30..50 {
            for x in 30..50 {
                map.terrain.set(x, z, 0);
            }
        }
        map.ai_send_all_to(TribeId::Red, (40 * 512, 40 * 512));
        assert!(!moving(&map, brave));
    }
}
