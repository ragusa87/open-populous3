//! A computer tribe's lost and far vehicles (rev/vehicles.md "Vehicle marks and counts shared by tasks 18 and 19"
//! [exe]). `STATE_FETCH_LOST_VEHICLE` (task 18, "FETCH_LOST_VEHICLE (task 18, 0x4CA320)"): the person nearest home
//! is sent aboard an empty vehicle resting away from the settlement area, one vehicle after another, each tried once
//! a run. `STATE_FETCH_FAR_VEHICLE` (task 19, "FETCH_FAR_VEHICLE (task 19, 0x4CAAC0)"): a crewed vehicle at rest away
//! from home is driven back, and one of a class with more crews than `PREF_*_DRIVERS` emptied at home.

use crate::ai::state;
use crate::command::Command;
use crate::map::GameMap;
use crate::path::Mobility;
use crate::time::{Countdown, Every, Ticks};
use crate::tribes::{Owner, TribeId};
use crate::unit::{Action, Order, UnitId};
use crate::vehicle::{Vehicle, VehicleId, VehicleKind};
use pop3_ai_script::field::InternalVar;

/// `INT_ATTR_PREF_BOAT_DRIVERS` / `_BALLOON_DRIVERS`: crewed vehicles of the class the tribe keeps manned.
pub const PREF_BOAT_DRIVERS: InternalVar = InternalVar(1037);
pub const PREF_BALLOON_DRIVERS: InternalVar = InternalVar(1038);
/// How long a walker gets to board (the task's counter passing 600: about a turn each, an estimate).
pub const WALKER_TICKS: Ticks = Ticks::new(600);
/// Task 19's rhythm: (tribe x 2 + turn + 3) & 15 == 0.
pub const FAR_EVERY: Every = Every::new(16);
/// How far out of its door side a boat hut's launch water is, in cells, and how much further it is pushed while
/// the next cell is water.
const LAUNCH_CELLS: i32 = 3;
const LAUNCH_MORE: i32 = 2;
/// Within this many cells of its home berth a balloon counts as there.
const BERTH_CELLS: i32 = 10;

/// Where on the spiral round a lost vehicle its walker's destination is looked for: indices 8 to 23 (ring 2).
const DEST_FROM: u32 = 8;
const DEST_TRIES: u32 = 16;

/// A walker on his way to a lost vehicle.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Walker {
    vehicle: VehicleId,
    unit: UnitId,
    left: Countdown,
    /// The crewed vehicle taking him there when he cannot walk to it, and the cell it was picked on.
    #[serde(default)]
    ferry: Option<Ferry>,
}

/// A walker's ferry and the cell it was picked on.
pub type Ferry = (VehicleId, (i32, i32));

/// How near the lost vehicle, on both axes, he hops across from the ferry (rev/vehicles.md "The ferry trip" [exe]).
pub const HOP_REACH: i32 = 568;
/// How far the ferry may move (half cells, squared) before he reaches it: then he gives up.
const FERRY_MOVED: i32 = 100;

/// A tribe's fetch tasks under way.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Fetching {
    /// Task 18 runs: it takes the lost vehicles one after another.
    lost_run: bool,
    walker: Option<Walker>,
    /// Lost vehicles this run tried, cleared when it ends.
    tried: Vec<VehicleId>,
    /// Far vehicles task 19 passed on, cleared when none is left.
    passed: Vec<VehicleId>,
    /// Vehicles driven home to be emptied there once they stop.
    unload: Vec<VehicleId>,
}

fn pref_drivers(kind: VehicleKind) -> InternalVar {
    match kind {
        VehicleKind::Boat => PREF_BOAT_DRIVERS,
        VehicleKind::Balloon => PREF_BALLOON_DRIVERS,
    }
}

impl GameMap {
    /// `v` is parked by `owner`'s home: at rest at a resting place (a balloon also on no building), one of the 8
    /// cells round it in the tribe's settlement area (its own cell not tested).
    pub(crate) fn parked_by_home(&self, owner: TribeId, v: &Vehicle) -> bool {
        let cell = v.cell();
        if v.state != crate::vehicle::State::Parked
            || !crate::vehicle::resting(v.kind, &self.terrain, cell)
        {
            return false;
        }
        if v.kind == VehicleKind::Balloon
            && self
                .buildings
                .iter()
                .any(|b| b.covers(crate::slots::cell_centre(cell), 0))
        {
            return false;
        }
        (-1..=1)
            .flat_map(|dz| (-1..=1).map(move |dx| (dx, dz)))
            .filter(|&d| d != (0, 0))
            .any(|(dx, dz)| self.in_settlement(owner, (cell.0 + dx, cell.1 + dz)))
    }

    /// `owner`'s crewed vehicles of `kind`: carrying someone, its driver of the tribe and at rest.
    pub(crate) fn crewed_vehicles(&self, owner: TribeId, kind: VehicleKind) -> usize {
        self.vehicles
            .iter()
            .filter(|(_, v)| {
                v.kind == kind
                    && v.state == crate::vehicle::State::Parked
                    && v.passengers
                        .first()
                        .and_then(|&d| self.unit(d))
                        .is_some_and(|d| d.owner == owner)
            })
            .count()
    }

    /// Whether `owner` has fewer crewed vehicles of `kind` than its `PREF_*_DRIVERS`.
    fn crew_short(&self, owner: TribeId, kind: VehicleKind) -> bool {
        (self.crewed_vehicles(owner, kind) as i32) < self.ai_attr(owner, pref_drivers(kind))
    }

    /// The first lost vehicle for `owner`'s task 18: empty, free, not tried this run, its own or an unallied tribe's,
    /// resting but not parked by home, of a class short of crews or not brought home.
    fn lost_vehicle(&self, owner: TribeId, tried: &[VehicleId]) -> Option<VehicleId> {
        self.vehicles
            .iter()
            .find(|&(id, v)| {
                let ours = match v.owner {
                    Owner::Tribe(t) => t == owner || !self.tribes.same_team(owner, t),
                    _ => false,
                };
                ours && v.passengers.is_empty()
                    && !v.is_destroyed()
                    && !tried.contains(&id)
                    && !self.ai_vehicle_busy(owner, id)
                    && v.state == crate::vehicle::State::Parked
                    && crate::vehicle::resting(v.kind, &self.terrain, v.cell())
                    && !self.parked_by_home(owner, v)
                    && (self.crew_short(owner, v.kind) || !v.brought_home)
            })
            .map(|(id, _)| id)
    }

    /// The walker's destination by lost vehicle `id`: the first walkable cell of ring 2 of the spiral round it, else
    /// its own cell.
    fn lost_dest(&self, id: VehicleId) -> Option<(u16, u16)> {
        let cell = self.vehicle(id)?.cell();
        let size = self.terrain.size() as i32;
        let found = (DEST_FROM..DEST_FROM + DEST_TRIES)
            .map(|k| crate::ai_site::spiral(k, 0))
            .map(|(dx, dz)| {
                (
                    (cell.0 + dx).rem_euclid(size),
                    (cell.1 + dz).rem_euclid(size),
                )
            })
            .find(|&c| Mobility::Walk.passable(&self.terrain, c))
            .unwrap_or(cell);
        Some(crate::slots::cell_centre(found))
    }

    /// `STATE_FETCH_LOST_VEHICLE`, every turn: a run starts on the slow sweep and takes the lost vehicles one after
    /// another: the person nearest home (any kind, housed ones too) is sent to board it when he can walk to it, else
    /// it is marked tried [ours: the original's ferry by a crewed vehicle is not done, its passenger's orders are
    /// not traced]. The vehicle is marked tried once he is aboard, at rest, gone, or after `WALKER_TICKS`; the run
    /// ends when no lost vehicle is left.
    pub(crate) fn tend_ai_fetch_lost(&mut self) {
        for i in 0..self.ai.len() {
            let owner = self.ai[i].owner;
            if !self.ai_state(owner, state::FETCH_LOST_VEHICLE) {
                let f = &mut self.ai[i].fetch;
                (f.lost_run, f.walker) = (false, None);
                f.tried.clear();
                continue;
            }
            let mut fetch = std::mem::take(&mut self.ai[i].fetch);
            if let Some(mut w) = fetch.walker.take() {
                if self.walker_done(owner, &mut w) {
                    fetch.tried.push(w.vehicle);
                } else {
                    fetch.walker = Some(w);
                }
            } else if fetch.lost_run {
                match self.lost_vehicle(owner, &fetch.tried) {
                    Some(id) => match self.send_walker(owner, id) {
                        Some((unit, ferry)) => {
                            fetch.walker = Some(Walker {
                                vehicle: id,
                                unit,
                                left: Countdown::new(WALKER_TICKS),
                                ferry,
                            })
                        }
                        None if self.ai_pick_walker(owner).is_none() => {
                            fetch.lost_run = false;
                            fetch.tried.clear();
                        }
                        None => fetch.tried.push(id),
                    },
                    None => {
                        fetch.lost_run = false;
                        fetch.tried.clear();
                    }
                }
            }
            self.ai[i].fetch = fetch;
        }
    }

    /// The goal sweep's fetch-lost-vehicle goal (task 18): with the state on and no run going, a run starts when
    /// some vehicle is lost; whether one did.
    pub(crate) fn ai_fetch_lost_vehicle(&mut self, owner: TribeId) -> bool {
        let Some(i) = self.ai_index(owner) else {
            return false;
        };
        if !self.ai_state(owner, state::FETCH_LOST_VEHICLE) || self.ai[i].fetch.lost_run {
            return false;
        }
        if self.lost_vehicle(owner, &self.ai[i].fetch.tried).is_none() {
            return false;
        }
        self.ai[i].fetch.lost_run = true;
        true
    }

    /// The goal sweep's fetch-far-vehicle goal (task 19): with the state on, the first far vehicle is taken in hand
    /// (`fetch_far`); whether there was one.
    pub(crate) fn ai_fetch_far_vehicle(&mut self, owner: TribeId) -> bool {
        let Some(i) = self.ai_index(owner) else {
            return false;
        };
        if !self.ai_state(owner, state::FETCH_FAR_VEHICLE) {
            return false;
        }
        let mut fetch = std::mem::take(&mut self.ai[i].fetch);
        let far = self.far_vehicle(owner, &fetch.passed);
        if let Some(id) = far {
            self.fetch_far(owner, id, &mut fetch);
        }
        self.ai[i].fetch = fetch;
        far.is_some()
    }

    fn ai_pick_walker(&self, owner: TribeId) -> Option<UnitId> {
        let home = self.ai_home(owner)?;
        self.ai_pick_one(home, crate::ai_pick::Skip::default(), |u| {
            u.owner == owner
                && !u.statuses.ghost
                && u.aboard.is_none()
                && (u.is_free() || u.inside.is_some())
        })
    }

    /// Whether `from` to `to` is walkable in a straight line, cell by cell (the original's step test, not a route): the
    /// ground only, sea and steep slopes [guess: whether the original's test stops at buildings is not traced].
    fn walks_straight(&self, from: (u16, u16), to: (u16, u16)) -> bool {
        let (dx, dz) = (
            crate::unit::torus_delta(from.0, to.0),
            crate::unit::torus_delta(from.1, to.1),
        );
        let steps = (dx.abs().max(dz.abs()) / 256).max(1);
        (0..=steps).all(|k| {
            let x = from.0.wrapping_add((dx * k / steps) as u16);
            let z = from.1.wrapping_add((dz * k / steps) as u16);
            Mobility::Walk.passable(
                &self.terrain,
                (crate::unit::cell_of(x), crate::unit::cell_of(z)),
            )
        })
    }

    /// The ferry for `owner`'s walker (rev/vehicles.md "FETCH_LOST_VEHICLE (task 18, 0x4CA320)" [exe]): the first
    /// vehicle carrying someone, its driver of the tribe and at rest, free, with a seat left; not `lost`.
    fn ferry_for(&self, owner: TribeId, lost: VehicleId) -> Option<VehicleId> {
        self.vehicles
            .iter()
            .find(|&(id, v)| {
                id != lost
                    && v.state == crate::vehicle::State::Parked
                    && v.free_seats() > 0
                    && v.passengers
                        .first()
                        .and_then(|&d| self.unit(d))
                        .is_some_and(|d| d.owner == owner)
                    && !self.ai_vehicle_busy(owner, id)
            })
            .map(|(id, _)| id)
    }

    /// The person nearest home sent to board lost vehicle `id`: on foot when he can walk straight to it, else by a
    /// ferry he boards (`ferry_for`); None with neither.
    fn send_walker(&mut self, owner: TribeId, id: VehicleId) -> Option<(UnitId, Option<Ferry>)> {
        let unit = self.ai_pick_walker(owner)?;
        let dest = self.lost_dest(id)?;
        let from = self
            .unit(unit)
            .map(|u| u.inside.map_or((u.x, u.z), |i| i.door))?;
        let (boards, ferry) = if self.walks_straight(from, dest) {
            (id, None)
        } else {
            let f = self.ferry_for(owner, id)?;
            (f, Some((f, self.vehicle(f)?.cell())))
        };
        if let Some(v) = self.vehicles.get_mut(id) {
            v.brought_home = false;
        }
        self.ai_bring_out(unit);
        self.apply(&Command::OrderUnit {
            player: owner,
            unit,
            order: Order::Board { vehicle: boards },
        });
        Some((unit, ferry))
    }

    /// Whether walker `w` is through: gone, aboard the lost vehicle, at rest again ashore, the ferry gone too far
    /// before he got to it, or out of time (his orders then stopped). Aboard the ferry he drives it towards the lost
    /// vehicle and hops across within `HOP_REACH`.
    fn walker_done(&mut self, owner: TribeId, w: &mut Walker) -> bool {
        let Some(u) = self.unit(w.unit).filter(|u| u.is_alive()) else {
            return true;
        };
        let (aboard, idle) = (u.aboard, matches!(u.action, Action::Idle));
        if aboard == Some(w.vehicle) || (w.ferry.is_none() && aboard.is_some()) {
            return true;
        }
        if w.left.tick() {
            self.apply(&Command::OrderUnit {
                player: owner,
                unit: w.unit,
                order: Order::Stop,
            });
            return true;
        }
        let Some((ferry, picked)) = w.ferry else {
            return idle;
        };
        let (Some(f), Some(lost)) = (self.vehicle(ferry), self.vehicle(w.vehicle)) else {
            return true;
        };
        if aboard != Some(ferry) {
            let half = |a: i32, b: i32| 2 * (a - b);
            let (dx, dz) = (half(f.cell().0, picked.0), half(f.cell().1, picked.1));
            return idle || dx * dx + dz * dz >= FERRY_MOVED;
        }
        let near = crate::unit::torus_delta(f.x, lost.x).abs() <= HOP_REACH
            && crate::unit::torus_delta(f.z, lost.z).abs() <= HOP_REACH;
        let to = (lost.x, lost.z);
        if near {
            self.hop(w.unit, ferry, w.vehicle);
        } else if f.state == crate::vehicle::State::Parked {
            self.move_vehicle(ferry, to);
        }
        false
    }
}

impl GameMap {
    /// The first far vehicle for `owner`'s task 19: a vehicle at rest whose driver is of the tribe, free, not
    /// brought home, not passed on, and not parked by home.
    fn far_vehicle(&self, owner: TribeId, passed: &[VehicleId]) -> Option<VehicleId> {
        self.vehicles
            .iter()
            .find(|&(id, v)| {
                v.state == crate::vehicle::State::Parked
                    && v.passengers
                        .first()
                        .and_then(|&d| self.unit(d))
                        .is_some_and(|d| d.owner == owner && d.is_alive())
                    && !v.brought_home
                    && !passed.contains(&id)
                    && !self.ai_vehicle_busy(owner, id)
                    && !self.parked_by_home(owner, v)
            })
            .map(|(id, _)| id)
    }

    /// Whether `owner` has more crewed vehicles of `kind` than its `PREF_*_DRIVERS`.
    fn crew_surplus(&self, owner: TribeId, kind: VehicleKind) -> bool {
        (self.crewed_vehicles(owner, kind) as i32) > self.ai_attr(owner, pref_drivers(kind))
    }

    /// A boat's way home: 3 cells out of the door side of the tribe's first boat hut, up to 2 more while the next
    /// cell is water; with no boat hut, the home point.
    fn launch_water(&self, owner: TribeId) -> Option<(u16, u16)> {
        let Some(hut) = self
            .buildings
            .iter()
            .find(|b| b.owner == owner && b.kind == crate::building::BuildingKind::BoatHut)
        else {
            return self.ai_home(owner);
        };
        let (door, centre) = (hut.door(), hut.centre());
        let (dx, dz) = (
            crate::unit::torus_delta(centre.0, door.0),
            crate::unit::torus_delta(centre.1, door.1),
        );
        let step = if dx.abs() >= dz.abs() {
            (dx.signum(), 0)
        } else {
            (0, dz.signum())
        };
        let size = self.terrain.size() as i32;
        let door_cell = (crate::unit::cell_of(door.0), crate::unit::cell_of(door.1));
        let at = |n: i32| {
            (
                (door_cell.0 + step.0 * n).rem_euclid(size),
                (door_cell.1 + step.1 * n).rem_euclid(size),
            )
        };
        let mut n = LAUNCH_CELLS;
        while n < LAUNCH_CELLS + LAUNCH_MORE && crate::unit::is_sea(&self.terrain, at(n + 1)) {
            n += 1;
        }
        Some(crate::slots::cell_centre(at(n)))
    }

    /// Everyone aboard `id` gets off and walks to `owner`'s home point.
    fn empty_at_home(&mut self, owner: TribeId, id: VehicleId) {
        let (Some(home), Some(riders)) = (
            self.ai_home(owner),
            self.vehicle(id).map(|v| v.passengers.clone()),
        ) else {
            return;
        };
        self.unload(id);
        for unit in riders {
            if self.unit(unit).is_some_and(|u| u.aboard.is_none()) {
                self.apply(&Command::OrderUnit {
                    player: owner,
                    unit,
                    order: Order::MoveTo {
                        x: home.0,
                        z: home.1,
                    },
                });
            }
        }
    }

    /// `STATE_FETCH_FAR_VEHICLE`, every 16 turns: the first far vehicle is driven home, a boat to its hut's launch
    /// water (the home point when the tribe has more crewed boats than `PREF_BOAT_DRIVERS`, or no boat hut) and
    /// marked brought home; a balloon to the first vehicle-free cell of the 3 x 3 round the home point, emptied there
    /// when the tribe has more crewed balloons than `PREF_BALLOON_DRIVERS`; one already within 10 cells of it is
    /// passed on, emptied at once in that case. [ours: a boat goes by `move_vehicle`'s own route, not the original's
    /// waypoint (not traced); the start on the slow sweep is the same check]
    pub(crate) fn tend_ai_fetch_far(&mut self) {
        for i in 0..self.ai.len() {
            let owner = self.ai[i].owner;
            if !self.ai_state(owner, state::FETCH_FAR_VEHICLE) {
                let f = &mut self.ai[i].fetch;
                f.passed.clear();
                f.unload.clear();
                continue;
            }
            let mut fetch = std::mem::take(&mut self.ai[i].fetch);
            let unload = std::mem::take(&mut fetch.unload);
            for id in unload {
                match self.vehicle(id).map(|v| v.state) {
                    Some(crate::vehicle::State::Parked) => self.empty_at_home(owner, id),
                    Some(crate::vehicle::State::Moving { .. }) => fetch.unload.push(id),
                    _ => {}
                }
            }
            let phase = (owner.as_u8() as u32 * 2 + 3) % FAR_EVERY.period();
            if FAR_EVERY.fires(self.now, FAR_EVERY.period() - phase) {
                match self.far_vehicle(owner, &fetch.passed) {
                    Some(id) => self.fetch_far(owner, id, &mut fetch),
                    None => fetch.passed.clear(),
                }
            }
            self.ai[i].fetch = fetch;
        }
    }

    fn fetch_far(&mut self, owner: TribeId, id: VehicleId, fetch: &mut Fetching) {
        let Some((kind, cell)) = self.vehicle(id).map(|v| (v.kind, v.cell())) else {
            return;
        };
        let surplus = self.crew_surplus(owner, kind);
        match kind {
            VehicleKind::Boat => {
                let to = if surplus {
                    self.ai_home(owner)
                } else {
                    self.launch_water(owner)
                };
                if let Some(to) = to {
                    self.move_vehicle(id, to);
                    if let Some(v) = self.vehicles.get_mut(id) {
                        v.brought_home = true;
                    }
                }
            }
            VehicleKind::Balloon => {
                let Some(home) = self.ai_home(owner) else {
                    return;
                };
                let to = self
                    .waypoint_berths(home, 1)
                    .and_then(|b| b.first().copied())
                    .unwrap_or(home);
                let size = self.terrain.size() as i32;
                let d = |a: i32, b: i32| (a - b).rem_euclid(size).min((b - a).rem_euclid(size));
                let to_cell = (crate::unit::cell_of(to.0), crate::unit::cell_of(to.1));
                let (dx, dz) = (d(cell.0, to_cell.0), d(cell.1, to_cell.1));
                if dx * dx + dz * dz <= BERTH_CELLS * BERTH_CELLS {
                    fetch.passed.push(id);
                    if surplus {
                        self.empty_at_home(owner, id);
                    }
                } else {
                    self.move_vehicle(id, to);
                    if surplus {
                        fetch.unload.push(id);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::NativeAi;
    use crate::building::{Building, BuildingKind};
    use crate::site::ReincarnationSite;
    use crate::terrain::Heightmap;
    use crate::unit::UnitKind;

    pub(super) fn map() -> GameMap {
        let mut terrain = Heightmap::new(64);
        for z in 0..64 {
            for x in 0..64 {
                terrain.set(x, z, 100);
            }
        }
        let sites = vec![ReincarnationSite::at_cell(TribeId::Blue, (20, 20), 100)];
        let mut map = GameMap::bare("t", terrain, sites);
        map.ai.push(NativeAi::new(TribeId::Blue));
        map.add_building(Building::new(
            BuildingKind::Hut { size: 1 },
            TribeId::Blue,
            22 * 512 + 256,
            20 * 512 + 256,
            0,
        ));
        map
    }

    pub(super) fn balloon(map: &mut GameMap, owner: Owner, cell: (u16, u16)) -> VehicleId {
        map.add_vehicle(Vehicle::new(
            VehicleKind::Balloon,
            owner,
            (cell.0 * 512 + 256, cell.1 * 512 + 256),
            crate::angle::Angle::ZERO,
        ))
    }

    #[test]
    fn parked_by_home_is_a_neighbour_cell_in_the_settlement_area() {
        let mut map = map();
        let near = balloon(&mut map, Owner::Tribe(TribeId::Blue), (24, 24));
        let far = balloon(&mut map, Owner::Tribe(TribeId::Blue), (50, 50));
        let by = |m: &GameMap, id| m.parked_by_home(TribeId::Blue, m.vehicle(id).unwrap());
        assert!(by(&map, near));
        assert!(!by(&map, far));
        assert_eq!(map.lost_vehicle(TribeId::Blue, &[]), Some(far));
        assert_eq!(map.lost_vehicle(TribeId::Blue, &[far]), None, "tried");
    }

    #[test]
    fn the_person_nearest_home_boards_the_lost_vehicle_an_ally_s_is_left() {
        let mut map = map();
        let lost = balloon(&mut map, Owner::Tribe(TribeId::Blue), (40, 20));
        let ally = balloon(&mut map, Owner::Tribe(TribeId::Green), (20, 40));
        map.tribes = map
            .tribes
            .clone()
            .with_allies([0b1001, 0b0010, 0b0100, 0b1000]);
        let near = map
            .spawn(TribeId::Blue, UnitKind::Warrior, (21 * 512, 21 * 512))
            .id;
        map.spawn(TribeId::Blue, UnitKind::Brave, (30 * 512, 30 * 512));
        map.ai_set_state(TribeId::Blue, state::FETCH_LOST_VEHICLE, true);
        let aboard = (0..1500).any(|_| {
            map.tick();
            map.unit(near).unwrap().aboard == Some(lost)
        });
        assert!(aboard, "any kind, the nearest to home");
        map.run(Ticks::new(300));
        assert!(map.vehicle(ally).unwrap().passengers.is_empty());
        assert!(!map.ai[0].fetch.lost_run, "nothing left: the run ended");
    }

    #[test]
    fn an_enemy_s_empty_vehicle_is_taken_too() {
        let mut map = map();
        let enemy = balloon(&mut map, Owner::Tribe(TribeId::Red), (40, 20));
        assert_eq!(map.lost_vehicle(TribeId::Blue, &[]), Some(enemy));
        map.vehicles.get_mut(enemy).unwrap().brought_home = true;
        assert_eq!(map.lost_vehicle(TribeId::Blue, &[]), None, "brought home");
        map.ai_set_attr(TribeId::Blue, PREF_BALLOON_DRIVERS, 1);
        assert_eq!(
            map.lost_vehicle(TribeId::Blue, &[]),
            Some(enemy),
            "its class short of crews"
        );
    }

    fn crewed_balloon(map: &mut GameMap, cell: (u16, u16)) -> (VehicleId, UnitId) {
        let id = balloon(map, Owner::Tribe(TribeId::Blue), cell);
        let at = (cell.0 * 512 + 256, cell.1 * 512 + 256);
        let driver = map.spawn(TribeId::Blue, UnitKind::Brave, at).id;
        map.unit_mut(driver).unwrap().aboard = Some(id);
        map.vehicles
            .get_mut(id)
            .unwrap()
            .seat(driver, TribeId::Blue);
        (id, driver)
    }

    #[test]
    fn a_far_balloon_is_driven_to_a_free_cell_by_home_and_kept_while_crews_are_wanted() {
        let mut map = map();
        let (id, driver) = crewed_balloon(&mut map, (50, 20));
        map.ai_set_attr(TribeId::Blue, PREF_BALLOON_DRIVERS, 1);
        map.ai_set_state(TribeId::Blue, state::FETCH_FAR_VEHICLE, true);
        let home = map.ai_home(TribeId::Blue).unwrap();
        let near = |m: &GameMap| {
            let c = m.vehicle(id).unwrap().cell();
            (c.0 - crate::unit::cell_of(home.0)).abs() <= 1
                && (c.1 - crate::unit::cell_of(home.1)).abs() <= 1
        };
        let back = (0..3000).any(|_| {
            map.tick();
            near(&map) && map.vehicle(id).unwrap().state == crate::vehicle::State::Parked
        });
        assert!(back, "by the home point");
        assert_eq!(map.unit(driver).unwrap().aboard, Some(id), "still crewed");
    }

    #[test]
    fn with_more_crews_than_pref_drivers_the_balloon_is_emptied_at_home() {
        let mut map = map();
        let (id, driver) = crewed_balloon(&mut map, (50, 20));
        map.ai_set_state(TribeId::Blue, state::FETCH_FAR_VEHICLE, true);
        let off = (0..3000).any(|_| {
            map.tick();
            map.unit(driver).unwrap().aboard.is_none()
        });
        assert!(off, "PREF_BALLOON_DRIVERS 0: emptied");
        let c = map.vehicle(id).unwrap().cell();
        assert!((c.0 - 20).abs() <= 3 && (c.1 - 20).abs() <= 3, "{c:?}");
    }

    #[test]
    fn a_boat_goes_to_its_hut_s_launch_water_and_is_marked_brought_home() {
        let mut terrain = Heightmap::new(64);
        for z in 0..64 {
            for x in 0..64 {
                terrain.set(x, z, if x < 30 { 100 } else { 0 });
            }
        }
        let sites = vec![ReincarnationSite::at_cell(TribeId::Blue, (20, 20), 100)];
        let mut map = GameMap::bare("t", terrain, sites);
        map.ai.push(NativeAi::new(TribeId::Blue));
        map.add_building(Building::new(
            BuildingKind::BoatHut,
            TribeId::Blue,
            26 * 512 + 256,
            20 * 512 + 256,
            6,
        ));
        let launch = map.launch_water(TribeId::Blue).unwrap();
        assert!(crate::unit::is_sea(
            &map.terrain,
            (
                crate::unit::cell_of(launch.0),
                crate::unit::cell_of(launch.1)
            )
        ));
        let boat = map.add_vehicle(Vehicle::new(
            VehicleKind::Boat,
            Owner::Tribe(TribeId::Blue),
            (30 * 512 + 256, 50 * 512 + 256),
            crate::angle::Angle::ZERO,
        ));
        let driver = map
            .spawn(TribeId::Blue, UnitKind::Brave, (30 * 512, 50 * 512))
            .id;
        map.unit_mut(driver).unwrap().aboard = Some(boat);
        map.vehicles
            .get_mut(boat)
            .unwrap()
            .seat(driver, TribeId::Blue);
        map.ai_set_attr(TribeId::Blue, PREF_BOAT_DRIVERS, 1);
        assert_eq!(map.far_vehicle(TribeId::Blue, &[]), Some(boat));
        let mut fetch = Fetching::default();
        map.fetch_far(TribeId::Blue, boat, &mut fetch);
        assert!(map.vehicle(boat).unwrap().brought_home);
        assert_eq!(map.far_vehicle(TribeId::Blue, &[]), None, "brought home");
    }

    #[test]
    fn out_of_walking_reach_he_takes_a_ferry_and_hops_across() {
        let mut terrain = Heightmap::new(64);
        for z in 0..64 {
            for x in 0..64 {
                let land = (5..26).contains(&x) || (40..59).contains(&x);
                terrain.set(x, z, if land { 30 } else { 0 });
            }
        }
        let sites = vec![ReincarnationSite::at_cell(TribeId::Blue, (15, 32), 30)];
        let mut map = GameMap::bare("t", terrain, sites);
        map.ai.push(NativeAi::new(TribeId::Blue));
        map.add_building(Building::new(
            BuildingKind::Hut { size: 1 },
            TribeId::Blue,
            15 * 512,
            28 * 512,
            0,
        ));
        let boat = |map: &mut GameMap, cell: (u16, u16)| {
            map.add_vehicle(Vehicle::new(
                VehicleKind::Boat,
                Owner::Tribe(TribeId::Blue),
                (cell.0 * 512 + 256, cell.1 * 512 + 256),
                crate::angle::Angle::ZERO,
            ))
        };
        let lost = boat(&mut map, (37, 32));
        let ferry = boat(&mut map, (27, 32));
        let driver = map
            .spawn(
                TribeId::Blue,
                UnitKind::Brave,
                (26 * 512 + 256, 32 * 512 + 256),
            )
            .id;
        map.unit_mut(driver).unwrap().aboard = Some(ferry);
        map.vehicles
            .get_mut(ferry)
            .unwrap()
            .seat(driver, TribeId::Blue);
        let walker = map
            .spawn(TribeId::Blue, UnitKind::Brave, (16 * 512, 32 * 512))
            .id;
        map.ai_set_state(TribeId::Blue, state::FETCH_LOST_VEHICLE, true);
        let hopped = (0..2500).any(|_| {
            map.tick();
            map.unit(walker).unwrap().aboard == Some(lost)
        });
        assert!(
            hopped,
            "boarded the ferry, crossed, hopped onto the lost boat"
        );
        assert_eq!(
            map.unit(driver).unwrap().aboard,
            Some(ferry),
            "its crew stays aboard"
        );
    }
}
