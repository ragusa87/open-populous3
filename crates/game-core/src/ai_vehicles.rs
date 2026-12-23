//! A computer tribe's vehicles (ai-scripts.md "States" `BUILD_VEHICLE`, "Attacks and spells" `ATTACK_BY_BOAT`).
//! `STATE_BUILD_VEHICLE` (rev/vehicles.md "Building vehicles: STATE_BUILD_VEHICLE (task 16)" [exe]): a random kind
//! the tribe may still have more of is chosen, and its first empty finished hut is crewed by the nearest braves.
//! `ATTACK_BY_BOAT`/`ATTACK_BY_BALLOON` (rev/vehicles.md "ATTACK_BY_BOAT / ATTACK_BY_BALLOON (task 20's vehicle
//! part, 0x4CCEB0)" [exe]): the force boards the tribe's parked vehicles of that kind (`Voyage`), with a pilot each
//! for `bring_back`, goes by `m1` when set, and is put off to attack; the pilots go home only on a retreat.
//! `VEHICLE_PATROL num m1 m2 m3 m4 type`: a patrol in vehicles, how the markers are used unknown (the examples
//! alternate two). [guess: ours tops the patrol of that route up to `num` of the tribe's parked vehicles of the type,
//! each going round the markers given (a negative one left out) in order, on to the next once it stops]

use crate::ai::state;
use crate::building::{BuildingId, Stage};
use crate::command::Command;
use crate::map::GameMap;
use crate::time::{Countdown, Every, Ticks};
use crate::tribes::{Owner, TribeId};
use crate::unit::{Action, Order, Target, UnitId, UnitKind};
use crate::vehicle::{VehicleId, VehicleKind};

/// How often a tribe looks at its vehicle huts [guess: the native sweep's period].
pub const VEHICLE_EVERY: Every = Every::new(64);
/// `INT_ATTR_PEOPLE_PER_BOAT` / `_BALLOON`: a vehicle of the class for each this many of the tribe's people.
pub const PEOPLE_PER_BOAT: pop3_ai_script::field::InternalVar =
    pop3_ai_script::field::InternalVar(1020);
pub const PEOPLE_PER_BALLOON: pop3_ai_script::field::InternalVar =
    pop3_ai_script::field::InternalVar(1021);
/// How long riders get to board, and vehicles to arrive and put them off [guess].
pub const VOYAGE_WAIT: Ticks = Ticks::secs(30);
/// How long the vehicles get to reach `m1` (the task's counter passing 1800, rev/vehicles.md "ATTACK_BY_BOAT /
/// ATTACK_BY_BALLOON (task 20's vehicle part, 0x4CCEB0)" [exe]: a sum over busy slots, taken as turns [guess]).
pub const WAYPOINT_WAIT: Ticks = Ticks::new(1800);

/// How an `ATTACK_BY_BOAT`/`_BALLOON` goes: the vehicle kind, a pilot per vehicle (`bring_back`), the vehicles'
/// waypoint (`m1`) and whether balloons empty there (`EMPTY_AT_WAYPOINT`, read once).
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Trip {
    pub kind: VehicleKind,
    pub bring_back: bool,
    pub waypoint: Option<(u16, u16)>,
    pub empty_at_waypoint: bool,
}

/// Where a voyage is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
enum Leg {
    Boarding,
    ToWaypoint,
    Sailing,
}

/// An `ATTACK` force going by vehicle.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct Voyage {
    target: Target,
    damage: i32,
    vehicles: Vec<VehicleId>,
    /// Riders not put off yet.
    riders: Vec<UnitId>,
    /// One per vehicle with `bring_back`, never put off for the fight.
    pilots: Vec<UnitId>,
    leg: Leg,
    left: Countdown,
    trip: Trip,
    /// The script variable it reports into (`SET_ATTACK_VARIABLE`).
    report: u8,
}

/// A `VEHICLE_PATROL` errand: its firewarriors boarding its vehicles, then each vehicle driven along the route once,
/// with the index of the point it goes to.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct VehiclePatrol {
    route: Vec<(u16, u16)>,
    vehicles: Vec<(VehicleId, usize)>,
    #[serde(default)]
    riders: Vec<UnitId>,
    #[serde(default)]
    sailing: bool,
    #[serde(default = "boarding_wait")]
    left: Countdown,
}

fn boarding_wait() -> Countdown {
    Countdown::new(VOYAGE_WAIT)
}

impl GameMap {
    /// Whether `vehicle` is on one of `owner`'s voyages or patrols.
    pub(crate) fn ai_vehicle_busy(&self, owner: TribeId, vehicle: VehicleId) -> bool {
        self.ai_index(owner).is_some_and(|i| {
            self.ai[i]
                .voyages
                .iter()
                .any(|v| v.vehicles.contains(&vehicle))
                || self.ai[i]
                    .vehicle_patrols
                    .iter()
                    .any(|p| p.vehicles.iter().any(|&(id, _)| id == vehicle))
        })
    }

    /// `VEHICLE_PATROL num m1..m4 kind` (rev/vehicles.md "VEHICLE_PATROL (task 27, 0x4CF970)" [exe]): with at least
    /// ceil(num / seats) of its free parked vehicles of `kind`, that many take the `num` firewarriors nearest home
    /// (`ai_pick`), as many as they seat, then drive the markers not -1 once, in order. Too few vehicles or no
    /// firewarrior: nothing.
    pub(crate) fn ai_vehicle_patrol(
        &mut self,
        owner: TribeId,
        num: i32,
        markers: [i32; 4],
        kind: VehicleKind,
    ) {
        let half = pop3_format::WORLD_UNITS_PER_CELL as u16 / 2;
        let route: Vec<(u16, u16)> = markers
            .iter()
            .filter_map(|&m| self.marker_pos(m))
            .map(|(x, z)| (x + half, z + half))
            .collect();
        let (Some(i), Some(home)) = (self.ai_index(owner), self.ai_home(owner)) else {
            return;
        };
        let num = num.max(0) as usize;
        if route.is_empty() || num == 0 {
            return;
        }
        let seats = kind.seats() as usize;
        let free: Vec<VehicleId> = self
            .vehicles
            .iter()
            .filter(|(_, v)| {
                v.kind == kind
                    && v.owner == Owner::Tribe(owner)
                    && v.state == crate::vehicle::State::Parked
                    && v.passengers.is_empty()
                    && !v.is_destroyed()
            })
            .map(|(id, _)| id)
            .filter(|&id| !self.ai_vehicle_busy(owner, id))
            .collect();
        let needed = num.div_ceil(seats);
        if free.len() < needed {
            return;
        }
        let vehicles: Vec<VehicleId> = free.into_iter().take(needed).collect();
        let riders = self.ai_pick(
            home,
            num.min(seats * needed),
            crate::ai_pick::Skip::default(),
            |u| {
                u.owner == owner
                    && u.kind == crate::unit::UnitKind::Firewarrior
                    && u.is_free()
                    && u.aboard.is_none()
                    && u.queued_patrol().is_empty()
            },
        );
        if riders.is_empty() {
            return;
        }
        for (k, &unit) in riders.iter().enumerate() {
            self.apply(&Command::OrderUnit {
                player: owner,
                unit,
                order: Order::Board {
                    vehicle: vehicles[k / seats],
                },
            });
        }
        self.ai[i].vehicle_patrols.push(VehiclePatrol {
            route,
            vehicles: vehicles.into_iter().map(|v| (v, 0)).collect(),
            riders,
            sailing: false,
            left: boarding_wait(),
        });
    }

    /// Each patrol, every turn: once its firewarriors are aboard or the wait is over its vehicles set off; each
    /// stopped goes on to its route's next point, and leaves the patrol after the last one, or destroyed.
    pub(crate) fn tend_ai_vehicle_patrols(&mut self) {
        for i in 0..self.ai.len() {
            let mut patrols = std::mem::take(&mut self.ai[i].vehicle_patrols);
            for p in &mut patrols {
                p.vehicles
                    .retain(|&(id, _)| self.vehicle(id).is_some_and(|v| !v.is_destroyed()));
                if !p.sailing {
                    let owner = self.ai[i].owner;
                    for k in 0..p.riders.len() {
                        let unit = p.riders[k];
                        let idle = self.unit(unit).is_some_and(|u| {
                            u.aboard.is_none() && matches!(u.action, Action::Idle)
                        });
                        let seat = p
                            .vehicles
                            .iter()
                            .map(|&(id, _)| id)
                            .find(|&id| self.vehicle(id).is_some_and(|x| x.welcomes(owner)));
                        if idle && let Some(vehicle) = seat {
                            self.apply(&Command::OrderUnit {
                                player: owner,
                                unit,
                                order: Order::Board { vehicle },
                            });
                        }
                    }
                    let aboard = p.riders.iter().all(|&u| {
                        self.unit(u)
                            .is_none_or(|u| !u.is_alive() || u.aboard.is_some())
                    });
                    if aboard || p.left.tick() {
                        p.sailing = true;
                        for &(id, _) in &p.vehicles {
                            self.move_vehicle(id, p.route[0]);
                        }
                    }
                    continue;
                }
                let mut going = Vec::new();
                for &(id, next) in &p.vehicles {
                    let parked = self
                        .vehicle(id)
                        .is_some_and(|v| v.state == crate::vehicle::State::Parked);
                    if !parked {
                        going.push((id, next));
                    } else if next + 1 < p.route.len() {
                        self.move_vehicle(id, p.route[next + 1]);
                        going.push((id, next + 1));
                    }
                }
                p.vehicles = going;
            }
            patrols.retain(|p| !p.vehicles.is_empty());
            self.ai[i].vehicle_patrols = patrols;
        }
    }

    /// `owner`'s vehicles of `kind`, not destroyed.
    pub(crate) fn ai_vehicles_of(&self, owner: TribeId, kind: VehicleKind) -> usize {
        self.vehicles
            .iter()
            .filter(|(_, v)| v.kind == kind && v.owner == Owner::Tribe(owner) && !v.is_destroyed())
            .count()
    }

    /// `ATTACK_BY_BOAT`/`_BALLOON`'s crew and boarding (rev/vehicles.md "ATTACK_BY_BOAT / ATTACK_BY_BALLOON (task 20's
    /// vehicle part, 0x4CCEB0)" [exe]): with fewer than ceil(`num` / seats) parked vehicles of the kind not on another
    /// errand (a seat fewer each for a pilot with `bring_back`) the attack is dropped (code 6); else all of them are
    /// claimed. Riders already aboard are put off, but for one kept as pilot with `bring_back`; an empty vehicle's
    /// pilot is the brave nearest home. Then the force is recruited, at most the seats claimed (none: code 4), and
    /// boards, the first vehicle filled first.
    pub(crate) fn ai_embark(
        &mut self,
        owner: TribeId,
        trip: Trip,
        target: Target,
        num: usize,
        damage: i32,
    ) {
        let claimed: Vec<VehicleId> = self
            .vehicles
            .iter()
            .filter(|(_, v)| {
                v.kind == trip.kind
                    && v.owner == Owner::Tribe(owner)
                    && v.state == crate::vehicle::State::Parked
            })
            .map(|(id, _)| id)
            .filter(|&id| !self.ai_vehicle_busy(owner, id))
            .collect();
        let report = self.ai_index(owner).map_or(0, |i| self.ai[i].attack_var);
        let per = (trip.kind.seats() - u8::from(trip.bring_back)).max(1) as usize;
        if claimed.len() < num.div_ceil(per) {
            self.ai_report(owner, report, crate::ai::attack_code::TOO_FEW_VEHICLES);
            return;
        }
        let home = self.ai_home(owner).unwrap_or((0, 0));
        let mut pilots: Vec<(UnitId, VehicleId, bool)> = Vec::new();
        for &vehicle in &claimed {
            let aboard = self
                .vehicle(vehicle)
                .map_or(Vec::new(), |v| v.passengers.clone());
            let kept = aboard.first().copied().filter(|_| trip.bring_back);
            let off: Vec<UnitId> = aboard.into_iter().filter(|&u| Some(u) != kept).collect();
            self.get_off(vehicle, &off);
            if let Some(pilot) = kept {
                pilots.push((pilot, vehicle, true));
                continue;
            }
            if !trip.bring_back {
                continue;
            }
            let skip = crate::ai_pick::Skip::default();
            let Some(pilot) = self.ai_pick_one(home, skip, |u| {
                u.owner == owner
                    && u.kind == UnitKind::Brave
                    && u.aboard.is_none()
                    && !pilots.iter().any(|p| p.0 == u.id)
                    && (u.is_free() || u.inside.is_some())
            }) else {
                continue;
            };
            pilots.push((pilot, vehicle, false));
        }
        let pilot_ids: Vec<UnitId> = pilots.iter().map(|p| p.0).collect();
        let riders = self.ai_attack_recruits(owner, num.min(per * claimed.len()), &pilot_ids);
        if riders.is_empty() {
            self.ai_report(owner, report, crate::ai::attack_code::NOBODY_BY_VEHICLE);
            return;
        }
        for &(pilot, vehicle, aboard) in &pilots {
            if !aboard {
                self.ai_bring_out(pilot);
                self.apply(&Command::OrderUnit {
                    player: owner,
                    unit: pilot,
                    order: Order::Board { vehicle },
                });
            }
        }
        for (k, &unit) in riders.iter().enumerate() {
            self.apply(&Command::OrderUnit {
                player: owner,
                unit,
                order: Order::Board {
                    vehicle: claimed[k / per],
                },
            });
        }
        if let Some(i) = self.ai_index(owner) {
            self.ai[i].voyages.push(Voyage {
                target,
                damage,
                vehicles: claimed,
                riders,
                pilots: pilot_ids,
                leg: Leg::Boarding,
                left: Countdown::new(VOYAGE_WAIT),
                trip,
                report,
            });
        }
    }

    pub(crate) fn target_point(&self, target: Target) -> Option<(u16, u16)> {
        match target {
            Target::Unit(u) => self.unit(u).filter(|u| u.is_alive()).map(|u| (u.x, u.z)),
            Target::Building(b) => self.building(b).map(|b| b.centre()),
        }
    }

    fn aboard_of(&self, units: &[UnitId], vehicle: VehicleId) -> Vec<UnitId> {
        units
            .iter()
            .copied()
            .filter(|&u| self.unit(u).is_some_and(|u| u.aboard == Some(vehicle)))
            .collect()
    }

    /// The voyage's vehicles carrying any of its riders.
    fn carrying(&self, v: &Voyage) -> Vec<VehicleId> {
        v.vehicles
            .iter()
            .copied()
            .filter(|&id| !self.aboard_of(&v.riders, id).is_empty())
            .collect()
    }

    /// Each voyage, every turn. Boarding: until everyone is aboard or the wait is over; then the sortie is recorded,
    /// those left ashore attack on foot, and the vehicles carrying riders go to `m1`, each to its own free cell of
    /// the 3 x 3 cells round it (none free: straight on), else to the target. At `m1`: once they all stopped, or
    /// after `WAYPOINT_WAIT`, balloons with `EMPTY_AT_WAYPOINT` put everyone but the pilot off and the others go on.
    /// Sailing: each vehicle stopped puts its riders off, and each rider off attacks. The pilots stay aboard.
    pub(crate) fn tend_ai_voyages(&mut self) {
        for i in 0..self.ai.len() {
            let owner = self.ai[i].owner;
            let voyages = std::mem::take(&mut self.ai[i].voyages);
            let mut going = Vec::new();
            for mut v in voyages {
                let alive =
                    |m: &GameMap, u: &UnitId| m.unit(*u).is_some_and(crate::unit::Unit::is_alive);
                v.riders.retain(|u| alive(self, u));
                v.pilots.retain(|u| alive(self, u));
                if self.target_point(v.target).is_none() {
                    self.ai_end_voyage(owner, &v);
                    continue;
                }
                let late = v.left.tick();
                match v.leg {
                    Leg::Boarding => {
                        let aboard = v
                            .riders
                            .iter()
                            .chain(&v.pilots)
                            .all(|&u| self.unit(u).is_some_and(|u| u.aboard.is_some()));
                        if aboard || late {
                            self.ai_set_sail(owner, &mut v);
                        } else {
                            self.ai_reboard(owner, &v);
                        }
                        going.push(v);
                    }
                    Leg::ToWaypoint => {
                        let carrying = self.carrying(&v);
                        let stopped = carrying.iter().all(|&id| {
                            self.vehicle(id).is_none_or(|x| {
                                !matches!(x.state, crate::vehicle::State::Moving { .. })
                            })
                        });
                        if stopped || late {
                            if v.trip.kind == VehicleKind::Balloon && v.trip.empty_at_waypoint {
                                for &id in &carrying {
                                    let off = self.aboard_of(&v.riders, id);
                                    self.get_off(id, &off);
                                }
                            }
                            self.ai_go_sailing(owner, &mut v);
                        }
                        going.push(v);
                    }
                    Leg::Sailing => {
                        v.riders.retain(|&u| {
                            self.unit(u).is_some_and(|u| {
                                u.aboard.is_some() && u.kind != UnitKind::Firewarrior
                            })
                        });
                        if v.riders.is_empty() || late {
                            self.ai_end_voyage(owner, &v);
                        } else {
                            going.push(v);
                        }
                    }
                }
            }
            self.ai[i].voyages.extend(going);
        }
    }

    /// The riders get their attack orders, those aboard still aboard (rev/vehicles.md "Vehicle passengers given an
    /// order" [exe, live]): their vehicles take them towards the target and put them off near it (`tend_riders`); a
    /// firewarrior fights from his.
    fn ai_go_sailing(&mut self, owner: TribeId, v: &mut Voyage) {
        self.ai_order_attack(owner, &v.riders, v.target);
        (v.leg, v.left) = (Leg::Sailing, Countdown::new(VOYAGE_WAIT));
    }

    /// Boarding over: the sortie recorded with every rider and the pilots, those ashore sent on foot, the vehicles off.
    fn ai_set_sail(&mut self, owner: TribeId, v: &mut Voyage) {
        self.ai_record_sortie(
            owner,
            v.target,
            v.riders.clone(),
            v.damage,
            v.report,
            v.pilots.clone(),
        );
        let ashore: Vec<UnitId> = v
            .riders
            .iter()
            .copied()
            .filter(|&u| self.unit(u).is_some_and(|u| u.aboard.is_none()))
            .collect();
        v.riders.retain(|u| !ashore.contains(u));
        self.ai_order_attack(owner, &ashore, v.target);
        let carrying = self.carrying(v);
        let berths = v
            .trip
            .waypoint
            .and_then(|m1| self.waypoint_berths(m1, carrying.len()));
        match berths {
            Some(berths) => {
                for (&id, at) in carrying.iter().zip(berths) {
                    self.move_vehicle(id, at);
                }
                (v.leg, v.left) = (Leg::ToWaypoint, Countdown::new(WAYPOINT_WAIT));
            }
            None => self.ai_go_sailing(owner, v),
        }
    }

    /// `n` centres of the cells of the 3 x 3 round `m1` with no vehicle on them, row by row; None when fewer.
    pub(crate) fn waypoint_berths(&self, m1: (u16, u16), n: usize) -> Option<Vec<(u16, u16)>> {
        let size = self.terrain.size() as i32;
        let centre = (crate::unit::cell_of(m1.0), crate::unit::cell_of(m1.1));
        let taken: Vec<(i32, i32)> = self.vehicles.iter().map(|(_, v)| v.cell()).collect();
        let free: Vec<(u16, u16)> = (-1..=1)
            .flat_map(|dz| (-1..=1).map(move |dx| (dx, dz)))
            .map(|(dx, dz)| {
                (
                    (centre.0 + dx).rem_euclid(size),
                    (centre.1 + dz).rem_euclid(size),
                )
            })
            .filter(|c| !taken.contains(c))
            .map(crate::slots::cell_centre)
            .take(n)
            .collect();
        (free.len() == n).then_some(free)
    }

    /// Riders standing idle short of their vehicle (it drifted off, or was out of reach) are sent to board again,
    /// into any of the voyage's vehicles with a seat; pilots into one without a pilot aboard.
    fn ai_reboard(&mut self, owner: TribeId, v: &Voyage) {
        for &pilot in &v.pilots {
            let idle = self
                .unit(pilot)
                .is_some_and(|u| u.aboard.is_none() && matches!(u.action, Action::Idle));
            let free = v.vehicles.iter().copied().find(|&id| {
                self.vehicle(id).is_some_and(|x| {
                    x.welcomes(owner) && !x.passengers.iter().any(|p| v.pilots.contains(p))
                })
            });
            if idle && let Some(vehicle) = free {
                self.apply(&Command::OrderUnit {
                    player: owner,
                    unit: pilot,
                    order: Order::Board { vehicle },
                });
            }
        }
        for &unit in &v.riders {
            let idle = self
                .unit(unit)
                .is_some_and(|u| u.aboard.is_none() && matches!(u.action, Action::Idle));
            let seat = v
                .vehicles
                .iter()
                .copied()
                .find(|&id| self.vehicle(id).is_some_and(|x| x.welcomes(owner)));
            if idle && let Some(vehicle) = seat {
                self.apply(&Command::OrderUnit {
                    player: owner,
                    unit,
                    order: Order::Board { vehicle },
                });
            }
        }
    }

    /// A voyage given up (its target gone, or riders still aboard after the wait): the vehicles still carrying riders
    /// go home with them [ours].
    fn ai_end_voyage(&mut self, owner: TribeId, v: &Voyage) {
        let Some(home) = self.ai_home(owner) else {
            return;
        };
        for id in self.carrying(v) {
            self.move_vehicle(id, home);
        }
    }

    /// An attack by vehicle's retreat (code 52): each pilot goes home, driving its vehicle when aboard.
    pub(crate) fn ai_pilots_home(&mut self, owner: TribeId, pilots: &[UnitId], home: (u16, u16)) {
        for &pilot in pilots {
            let Some(u) = self.unit(pilot).filter(|u| u.is_alive()) else {
                continue;
            };
            match u.aboard {
                Some(vehicle) => self.move_vehicle(vehicle, home),
                None => {
                    self.apply(&Command::OrderUnit {
                        player: owner,
                        unit: pilot,
                        order: Order::MoveTo {
                            x: home.0,
                            z: home.1,
                        },
                    });
                }
            }
        }
    }

    fn ai_release_crew(&mut self, hut: BuildingId) {
        let Some(door) = self.building(hut).map(|b| b.door()) else {
            return;
        };
        self.release_crew(hut, door);
    }

    /// Whether `owner` may build one more vehicle of `kind`: `PEOPLE_PER_*` not 0, and at most population / it of
    /// that class owned.
    fn ai_wants_vehicle(&self, owner: TribeId, kind: VehicleKind) -> bool {
        let per = match kind {
            VehicleKind::Boat => PEOPLE_PER_BOAT,
            VehicleKind::Balloon => PEOPLE_PER_BALLOON,
        };
        let a = self.ai_attr(owner, per);
        a > 0
            && self.housing(owner).population as i32 / a >= self.ai_vehicles_of(owner, kind) as i32
    }

    /// One sweep of `STATE_BUILD_VEHICLE` (rev/vehicles.md "Building vehicles: STATE_BUILD_VEHICLE (task 16)"
    /// [exe]): of the kinds whose hut the tribe has finished and that it may still have more of (`ai_wants_vehicle`),
    /// one at random; with enough people at rest for its crew, its first empty finished hut takes its nearest
    /// braves. A hut whose kind is no longer wanted puts its crew out [ours].
    pub(crate) fn tend_ai_vehicle_huts(&mut self) {
        let owners: Vec<TribeId> = self.ai.iter().map(|a| a.owner).collect();
        for owner in owners {
            if !VEHICLE_EVERY.fires(
                self.now,
                owner.as_u8() as u32 + 3 * VEHICLE_EVERY.period() / 4,
            ) {
                continue;
            }
            let huts: Vec<(BuildingId, (u16, u16), VehicleKind)> = self
                .buildings
                .iter()
                .filter(|b| b.owner == owner && b.stage() == Stage::Built)
                .filter_map(|b| VehicleKind::made_by(b.kind).map(|k| (b.id, (b.x, b.z), k)))
                .collect();
            for &(hut, _, kind) in &huts {
                if self.workers(hut).count() > 0 && !self.ai_wants_vehicle(owner, kind) {
                    self.ai_release_crew(hut);
                }
            }
            if !self.ai_state(owner, state::BUILD_VEHICLE) {
                continue;
            }
            let mut kinds: Vec<VehicleKind> = huts
                .iter()
                .map(|h| h.2)
                .filter(|&k| self.ai_wants_vehicle(owner, k))
                .collect();
            kinds.dedup();
            if kinds.is_empty() {
                continue;
            }
            let kind = kinds[(self.rng.next_u32() as usize) % kinds.len()];
            let crew = kind.crew() as usize;
            let resting = |u: &crate::unit::Unit| {
                u.owner == owner
                    && u.kind != UnitKind::Shaman
                    && matches!(u.action, Action::Idle)
                    && u.is_free()
                    && u.work.is_none()
                    && u.aboard.is_none()
                    && u.queued_patrol().is_empty()
            };
            if self
                .units
                .iter()
                .filter(|u| u.is_alive() && resting(u))
                .count()
                < crew
            {
                continue;
            }
            let Some(&(_, site, _)) = huts.iter().find(|h| {
                h.2 == kind && self.people_inside(h.0) == 0 && self.workers(h.0).count() == 0
            }) else {
                continue;
            };
            let braves = self.ai_pick(site, crew, crate::ai_pick::Skip::default(), |u| {
                u.kind == UnitKind::Brave && u.in_the_open() && resting(u)
            });
            for unit in braves {
                self.apply(&Command::OrderUnit {
                    player: owner,
                    unit,
                    order: Order::Enter { site },
                });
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
    use crate::time::Ticks;
    use crate::vehicle::Vehicle;

    fn map() -> (GameMap, BuildingId) {
        let mut terrain = Heightmap::new(64);
        for z in 0..64 {
            for x in 0..64 {
                terrain.set(x, z, if x < 30 { 100 } else { 0 });
            }
        }
        let sites = vec![ReincarnationSite::at_cell(TribeId::Red, (15, 20), 100)];
        let mut map = GameMap::bare("t", terrain, sites);
        map.ai.push(NativeAi::new(TribeId::Red));
        let hut = map.add_building(Building::new(
            BuildingKind::BoatHut,
            TribeId::Red,
            26 * 512 + 256,
            20 * 512 + 256,
            0,
        ));
        for i in 0..6 {
            map.spawn(TribeId::Red, UnitKind::Brave, (18 * 512, (16 + i) * 512));
        }
        map.ai_set_attr(TribeId::Red, PEOPLE_PER_BOAT, 6);
        (map, hut)
    }

    #[test]
    fn with_people_per_boat_0_no_boat_is_built() {
        let (mut map, hut) = map();
        map.ai_set_attr(TribeId::Red, PEOPLE_PER_BOAT, 0);
        map.ai_set_state(TribeId::Red, state::BUILD_VEHICLE, true);
        map.run(Ticks::new(70));
        assert_eq!(map.workers(hut).count(), 0);
    }

    #[test]
    fn with_the_state_on_idle_braves_crew_the_boat_hut_up_to_its_crew() {
        let (mut map, hut) = map();
        map.run(Ticks::new(70));
        assert_eq!(map.workers(hut).count(), 0, "off by default");
        map.ai_set_state(TribeId::Red, state::BUILD_VEHICLE, true);
        map.run(Ticks::new(70));
        assert_eq!(map.workers(hut).count(), VehicleKind::Boat.crew() as usize);
    }

    #[test]
    fn the_crew_is_sent_out_once_the_tribe_has_its_boats() {
        let (mut map, hut) = map();
        map.ai_set_state(TribeId::Red, state::BUILD_VEHICLE, true);
        map.run(Ticks::new(70));
        assert!(map.workers(hut).count() > 0);
        for z in [10, 30] {
            map.add_vehicle(Vehicle::new(
                VehicleKind::Boat,
                Owner::Tribe(TribeId::Red),
                (40 * 512, z * 512),
                crate::angle::Angle::ZERO,
            ));
        }
        map.run(Ticks::new(70));
        assert_eq!(map.workers(hut).count(), 0);
    }

    /// Blue on land x 5..25, red on land x 40..58, sea between; a parked blue boat at (30, 32), 3 blue warriors at
    /// (22, 31..33), red's shaman at (45, 32).
    fn islands() -> (GameMap, crate::vehicle::VehicleId, Vec<UnitId>, UnitId) {
        let mut terrain = Heightmap::new(64);
        for z in 0..64 {
            for x in 0..64 {
                let land = (5..26).contains(&x) || (40..59).contains(&x);
                terrain.set(x, z, if land { 100 } else { 0 });
            }
        }
        let sites = vec![
            ReincarnationSite::at_cell(TribeId::Blue, (15, 32), 100),
            ReincarnationSite::at_cell(TribeId::Red, (50, 32), 100),
        ];
        let mut map = GameMap::bare("t", terrain, sites);
        map.ai.push(NativeAi::new(TribeId::Blue));
        map.ai_set_state(TribeId::Blue, state::AUTO_ATTACK, true);
        map.ai_set_attr(TribeId::Blue, pop3_ai_script::field::InternalVar(1025), 1);
        map.ai_set_attr(TribeId::Blue, crate::ai_muster::DONT_GROUP_AT_DT, 1);
        let boat = map.add_vehicle(Vehicle::new(
            VehicleKind::Boat,
            Owner::Tribe(TribeId::Blue),
            (30 * 512 + 256, 32 * 512 + 256),
            crate::angle::Angle::ZERO,
        ));
        let warriors = (31..34)
            .map(|z| {
                map.spawn(TribeId::Blue, UnitKind::Warrior, (22 * 512, z * 512))
                    .id
            })
            .collect();
        let shaman = map
            .spawn(TribeId::Red, UnitKind::Shaman, (45 * 512, 32 * 512))
            .id;
        (map, boat, warriors, shaman)
    }

    fn trip(kind: VehicleKind, bring_back: bool) -> Option<(VehicleKind, bool)> {
        Some((kind, bring_back))
    }

    #[test]
    fn an_attack_by_boat_takes_a_brave_pilot_lands_the_force_and_the_pilot_stays_aboard() {
        use crate::ai::AttackGoal;
        let (mut map, boat, warriors, shaman) = islands();
        let pilot = map
            .spawn(TribeId::Blue, UnitKind::Brave, (20 * 512, 30 * 512))
            .id;
        map.ai_attack_via(
            TribeId::Blue,
            TribeId::Red,
            3,
            AttackGoal::Shaman,
            999,
            None,
            trip(VehicleKind::Boat, true),
        );
        let (mut sailed, mut landed) = (false, false);
        for _ in 0..3000 {
            map.tick();
            sailed |= warriors
                .iter()
                .chain([&pilot])
                .all(|&w| map.unit(w).is_some_and(|u| u.aboard == Some(boat)));
            landed |= warriors.iter().any(|&w| {
                map.unit(w).is_some_and(|u| {
                    u.aboard.is_none()
                        && u.x / 512 >= 38
                        && matches!(u.action, Action::Attacking { target: Target::Unit(t), .. } if t == shaman)
                })
            });
            if landed {
                break;
            }
        }
        assert!(sailed, "all aboard together, the pilot too");
        assert!(landed, "put off on red's island and sent at the shaman");
        let ended = (0..VOYAGE_WAIT.get()).find(|_| {
            map.tick();
            map.ai[0].voyages.is_empty()
        });
        assert!(ended.is_some(), "every rider off");
        for _ in 0..300 {
            map.tick();
        }
        assert_eq!(
            map.unit(pilot).unwrap().aboard,
            Some(boat),
            "out of the fight"
        );
        assert!(
            map.vehicle(boat).is_some_and(|v| v.x / 512 >= 30),
            "not home without a retreat"
        );
    }

    #[test]
    fn a_firewarrior_in_the_force_fights_from_the_boat() {
        use crate::ai::AttackGoal;
        let (mut map, boat, warriors, _) = islands();
        let fw = map
            .spawn(TribeId::Blue, UnitKind::Firewarrior, (22 * 512, 30 * 512))
            .id;
        map.ai_attack_via(
            TribeId::Blue,
            TribeId::Red,
            4,
            AttackGoal::Shaman,
            999,
            None,
            trip(VehicleKind::Boat, false),
        );
        let landed = (0..3000).any(|_| {
            map.tick();
            warriors.iter().any(|&w| {
                map.unit(w)
                    .is_some_and(|u| u.aboard.is_none() && u.x / 512 >= 38)
            })
        });
        assert!(landed, "the warriors land");
        assert_eq!(map.unit(fw).unwrap().aboard, Some(boat), "he stays aboard");
    }

    #[test]
    fn a_retreat_sends_the_pilot_home_driving_its_vehicle() {
        let (mut map, boat, _, _) = islands();
        let pilot = map
            .spawn(TribeId::Blue, UnitKind::Brave, (20 * 512, 30 * 512))
            .id;
        map.run(Ticks::new(600));
        map.apply(&Command::OrderUnit {
            player: TribeId::Blue,
            unit: pilot,
            order: Order::Board { vehicle: boat },
        });
        let aboard = (0..2000).any(|_| {
            map.tick();
            map.unit(pilot).unwrap().aboard == Some(boat)
        });
        let u = map.unit(pilot).unwrap();
        assert!(aboard, "{:?} {:?}", (u.x / 512, u.z / 512), u.action);
        map.move_vehicle(boat, (36 * 512, 32 * 512));
        map.run(Ticks::new(600));
        assert!(map.vehicle(boat).unwrap().x / 512 >= 33);
        let home = map.ai_home(TribeId::Blue).unwrap();
        map.ai_pilots_home(TribeId::Blue, &[pilot], home);
        let back = (0..1500).any(|_| {
            map.tick();
            map.vehicle(boat).is_some_and(|v| v.x / 512 <= 27)
        });
        assert!(back, "to the home point's shore");
    }

    #[test]
    fn balloons_go_to_free_cells_round_m1_and_empty_there_with_empty_at_waypoint_read_once() {
        use crate::ai::AttackGoal;
        let (mut map, _, warriors, _) = islands();
        let balloon = map.add_vehicle(Vehicle::new(
            VehicleKind::Balloon,
            Owner::Tribe(TribeId::Blue),
            (21 * 512 + 256, 32 * 512 + 256),
            crate::angle::Angle::ZERO,
        ));
        let second = map.add_vehicle(Vehicle::new(
            VehicleKind::Balloon,
            Owner::Tribe(TribeId::Blue),
            (21 * 512 + 256, 34 * 512 + 256),
            crate::angle::Angle::ZERO,
        ));
        map.ai_set_attr(TribeId::Blue, crate::ai::EMPTY_AT_WAYPOINT, 1);
        let m1 = (12 * 512 + 256, 20 * 512 + 256);
        map.ai_attack_via(
            TribeId::Blue,
            TribeId::Red,
            3,
            AttackGoal::Shaman,
            999,
            Some(m1),
            trip(VehicleKind::Balloon, false),
        );
        assert_eq!(
            map.ai_attr(TribeId::Blue, crate::ai::EMPTY_AT_WAYPOINT),
            0,
            "reset"
        );
        assert_eq!(
            map.ai_attr(TribeId::Blue, crate::ai_muster::DONT_GROUP_AT_DT),
            0,
            "reset"
        );
        let off_at_m1 = (0..3000).any(|_| {
            map.tick();
            warriors.iter().all(|&w| {
                map.unit(w).is_some_and(|u| {
                    u.aboard.is_none()
                        && (u.x / 512).abs_diff(12) <= 3
                        && (u.z / 512).abs_diff(20) <= 3
                })
            })
        });
        assert!(off_at_m1, "everyone put off round m1");
        let cells: Vec<_> = [balloon, second]
            .iter()
            .map(|&b| map.vehicle(b).unwrap().cell())
            .collect();
        assert_ne!(cells[0], cells[1], "a cell each");
        assert!(
            cells
                .iter()
                .all(|c| (c.0 - 12).abs() <= 1 && (c.1 - 20).abs() <= 1),
            "{cells:?}"
        );
    }

    #[test]
    fn without_enough_vehicles_of_that_kind_the_attack_is_dropped() {
        use crate::ai::AttackGoal;
        let (mut map, _, warriors, _) = islands();
        map.tribe_scripts
            .push(crate::ai_script::TribeScript::empty(TribeId::Blue));
        map.ai_attack_via(
            TribeId::Blue,
            TribeId::Red,
            3,
            AttackGoal::Shaman,
            999,
            None,
            Some((VehicleKind::Balloon, false)),
        );
        assert!(map.ai[0].voyages.is_empty());
        assert!(
            warriors
                .iter()
                .all(|&w| map.unit(w).unwrap().action == Action::Idle),
            "nobody goes"
        );
        assert_eq!(
            map.tribe_scripts[0].var(0),
            crate::ai::attack_code::TOO_FEW_VEHICLES
        );
    }

    #[test]
    fn a_vehicle_patrol_takes_firewarriors_drives_its_markers_once_and_a_second_call_adds_none() {
        let (mut map, boat, _, _) = islands();
        let mut markers = [(0u8, 0u8); pop3_format::header::MARKERS];
        markers[3] = (31, 20);
        markers[4] = (31, 44);
        map.markers = Some(markers);
        map.ai_vehicle_patrol(TribeId::Blue, 1, [3, -1, 4, -1], VehicleKind::Boat);
        assert!(
            map.ai[0].vehicle_patrols.is_empty(),
            "no firewarrior: nothing"
        );
        let fw = map
            .spawn(TribeId::Blue, UnitKind::Firewarrior, (24 * 512, 32 * 512))
            .id;
        map.ai_vehicle_patrol(TribeId::Blue, 1, [3, -1, 4, -1], VehicleKind::Boat);
        map.ai_vehicle_patrol(TribeId::Blue, 1, [3, -1, 4, -1], VehicleKind::Boat);
        assert_eq!(
            map.ai[0].vehicle_patrols.len(),
            1,
            "no free boat for the second"
        );
        let near = |map: &GameMap, z: u16| {
            map.vehicle(boat)
                .is_some_and(|v| (v.z / 512).abs_diff(z) <= 1 && (v.x / 512).abs_diff(31) <= 1)
        };
        let (mut seen, mut rode) = (Vec::new(), false);
        for _ in 0..4000 {
            map.tick();
            rode |= map.unit(fw).unwrap().aboard == Some(boat) && !seen.is_empty();
            for z in [20, 44] {
                if near(&map, z) && seen.last() != Some(&z) {
                    seen.push(z);
                }
            }
        }
        assert_eq!(seen, [20, 44], "once, in order");
        assert!(map.ai[0].vehicle_patrols.is_empty(), "done");
        assert!(rode, "carried along");
    }
}
