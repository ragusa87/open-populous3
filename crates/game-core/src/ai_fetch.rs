//! A computer tribe's lost and far vehicles (rev/vehicles.md "Vehicle marks and counts shared by tasks 18 and 19"
//! [exe]). `STATE_FETCH_LOST_VEHICLE` (task 18, "FETCH_LOST_VEHICLE (task 18, 0x4CA320)"): the person nearest home
//! is sent aboard an empty vehicle resting away from the settlement area, one vehicle after another, each tried once
//! a run.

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
/// The slow sweep that starts a run [guess: the native slow sweep's period].
pub const FETCH_EVERY: Every = Every::new(64);
/// How long a walker gets to board (the task's counter passing 600: about a turn each, an estimate).
pub const WALKER_TICKS: Ticks = Ticks::new(600);
/// Where on the spiral round a lost vehicle its walker's destination is looked for: indices 8 to 23 (ring 2).
const DEST_FROM: u32 = 8;
const DEST_TRIES: u32 = 16;

/// A walker on his way to a lost vehicle.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Walker {
    vehicle: VehicleId,
    unit: UnitId,
    left: Countdown,
}

/// A tribe's fetch tasks under way.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Fetching {
    /// Task 18 runs: it takes the lost vehicles one after another.
    lost_run: bool,
    walker: Option<Walker>,
    /// Lost vehicles this run tried, cleared when it ends.
    tried: Vec<VehicleId>,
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
            } else if fetch.lost_run
                || FETCH_EVERY.fires(self.now, owner.as_u8() as u32 + FETCH_EVERY.period() / 2)
            {
                fetch.lost_run = true;
                match self.lost_vehicle(owner, &fetch.tried) {
                    Some(id) => match self.send_walker(owner, id) {
                        Some(unit) => {
                            fetch.walker = Some(Walker {
                                vehicle: id,
                                unit,
                                left: Countdown::new(WALKER_TICKS),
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

    fn ai_pick_walker(&self, owner: TribeId) -> Option<UnitId> {
        let home = self.ai_home(owner)?;
        self.ai_pick_one(home, crate::ai_pick::Skip::default(), |u| {
            u.owner == owner
                && !u.statuses.ghost
                && u.aboard.is_none()
                && (u.is_free() || u.inside.is_some())
        })
    }

    /// The person nearest home sent to board lost vehicle `id`, when he can walk to it.
    fn send_walker(&mut self, owner: TribeId, id: VehicleId) -> Option<UnitId> {
        let unit = self.ai_pick_walker(owner)?;
        let dest = self.lost_dest(id)?;
        let from = self
            .unit(unit)
            .map(|u| u.inside.map_or((u.x, u.z), |i| i.door))?;
        crate::path::route(&self.ground(), Mobility::Walk, from, dest, false)?;
        if let Some(v) = self.vehicles.get_mut(id) {
            v.brought_home = false;
        }
        self.ai_bring_out(unit);
        self.apply(&Command::OrderUnit {
            player: owner,
            unit,
            order: Order::Board { vehicle: id },
        });
        Some(unit)
    }

    /// Whether walker `w` is through: gone, aboard, at rest again, or out of time (his orders then stopped).
    fn walker_done(&mut self, owner: TribeId, w: &mut Walker) -> bool {
        let Some(u) = self.unit(w.unit).filter(|u| u.is_alive()) else {
            return true;
        };
        if u.aboard.is_some() || matches!(u.action, Action::Idle) {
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
        false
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
        map.tribes = map.tribes.clone().with_allies([0b1001, 0b0010, 0b0100, 0b1000]);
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
}
