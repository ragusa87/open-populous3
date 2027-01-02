//! Braves building (docs/specs/buildings.md "Building it"): placing a plan, assigning braves to it
//! (`Order::Build`), and what each assigned brave does when it is free, every tick:
//! - carrying wood: takes it to the door, holds it `HAND_OVER` turns, then it is part of the building;
//! - new to a plan not flat yet: walks up to its middle and idles a while (`Gather`);
//! - plan not flat yet, a job every `PLAN_JOBS`: one brave fetches the first piece, others (`most_levellers`) jump on the
//!   footprint's height points off the site's level, nearest first, one brave per point, until each is there; once all are,
//!   the first piece has come and its own workers have stepped off it, the ring around is blended (`Building::flatten`) and it is under construction;
//! - under construction (walled, `GameMap::update_walls`): fetches wood while less is delivered and on the way than
//!   needed, else hammers by it;
//! - built: released.
//!
//! Integers only, units in id order.

use crate::building::{Building, BuildingId, BuildingKind, Stage};
use crate::command::Command;
use crate::map::{GameMap, torus_dist2};
use crate::placement::can_plan;
use crate::slots;
use crate::terrain::DirtyRect;
use crate::time::{Countdown, Ticks};
use crate::tribes::{Owner, TribeId};
use crate::unit::{
    Action, BUILD_TICKS, Inside, JUMP_TICKS, Order, Unit, UnitEvent, UnitId, UnitKind,
};
use crate::wood::WoodPiece;

/// How far a brave's jump moves a height point towards the site's level: a small hut's, any other kind's
/// (rev/buildings.md "Flattening jobs, levelling and plans" [exe]).
pub const JUMP_STEP_SMALL_HUT: u16 = 40;
pub const JUMP_STEP: u16 = 24;
/// A height point this near the site's level is level.
pub const LEVEL_SLACK: u16 = 1;
/// How long a brave holds the wood he brought before it is part of the building (rev/buildings.md "Measured on level 1: a
/// warrior hut built by 6 braves").
pub const HAND_OVER: Ticks = Ticks::new(7);
/// A brave at a plan with nothing to do idles this many turns, and up to `.1` - 1 more, before he looks again.
pub const PLAN_IDLE: (u32, u32) = (8, 8);

/// How long an idle member of a vehicle hut's crew stands at each point outside it, and up to `.1` - 1 turns more, and
/// how long one back with wood waits at its door before he puts it down (rev/vehicles.md "Vehicle huts: crew and wood
/// trips" [exe]).
const CREW_STAND: (u32, u32) = (16, 32);
const CREW_UNLOAD: Ticks = Ticks::new(8);
/// How far from its hut's crew point (`crew_point`) the idle crew mills about, world units (building type +0x24,
/// rev/vehicles.md "Vehicle huts: crew and wood trips" [exe]).
const CREW_AROUND: i32 = 128;

/// Where a vehicle hut's idle crew gathers (rev/vehicles.md "Vehicle huts: crew and wood trips" [exe]): its walk-in
/// point moved 512 along its facing (away from the door) for a boat hut, 1280 a quarter turn off it for a balloon
/// hut; None for any other building.
pub fn crew_point(b: &Building) -> Option<(u16, u16)> {
    let (ox, oz) = b.kind.footprint().offset;
    match b.kind {
        BuildingKind::BoatHut => Some(b.local_point((ox, oz + 512))),
        BuildingKind::AirshipHut => Some(b.local_point((ox - 1280, oz))),
        _ => None,
    }
}

/// How far a brave put to a plan not flat yet has come with gathering at it, before he takes a job (rev/buildings.md
/// "Flattening jobs, levelling and plans" [exe]); of a vehicle hut's crew, how far with milling about it (`New`: not
/// come to the hut yet).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Gather {
    #[default]
    New,
    /// Walking to his spot on the circle round its middle.
    Walking,
    /// Idling there.
    Waiting(Countdown),
    /// Done: ready for a job, handed out every `PLAN_JOBS`.
    Ready,
    /// Levelling the ground, point after point until none is left; then he gathers again.
    Levelling,
}

/// How far from a plan's middle its braves gather, world units: half its kind's work radius.
pub fn gather_radius(kind: BuildingKind) -> i32 {
    use BuildingKind::*;
    match kind {
        DrumTower | WallPiece => 16,
        Temple | SpyTraining | WarriorTraining | FirewarriorTraining | Reconversion => 256,
        _ => 128,
    }
}

/// How many braves at most level a plan of `kind` at once (rev/buildings.md "Flattening jobs, levelling and plans"
/// [exe]); the guard post's and what nobody builds are not in the list [guess].
pub fn most_levellers(kind: BuildingKind) -> usize {
    use BuildingKind::*;
    match kind {
        Hut { size: 1 } => 6,
        Hut { size: 2 } => 8,
        Hut { .. } => 10,
        DrumTower | Gate | BoatHut | AirshipHut => 8,
        SpyTraining | WarriorTraining | FirewarriorTraining => 11,
        WallPiece => 1,
        _ => 16,
    }
}

/// How far a jump at a plan of `kind` moves its height point.
pub fn jump_step(kind: BuildingKind) -> u16 {
    if kind == (BuildingKind::Hut { size: 1 }) {
        JUMP_STEP_SMALL_HUT
    } else {
        JUMP_STEP
    }
}

/// A click this close (world units) to a site's footprint is on it.
pub const AROUND: i32 = 400;
/// A brave this close (world units) to the door puts his wood on the pile.
pub const DELIVER_RADIUS: i64 = 512;
/// A brave kept in reserve (not one of the site's wood fetchers, nothing on the pile to build with) waits where
/// he stands this close to its footprint, world units, rather than walking in by the door (rev/buildings.md
/// "Building construction and wear": "the rest stay in reserve (role not identified)") [guess].
pub const RESERVE_AROUND: i32 = 1024;
/// A brave this close (world units) to a height point jumps on it.
pub const JUMP_RADIUS: i64 = 256;

/// How many of a site's `assigned` braves may be out bringing wood at once, `needed` pieces still short: half of
/// them, rounded down, at least one, no more than needed (rev/buildings.md "Building construction and wear" [exe]).
pub fn fetch_budget(assigned: usize, needed: usize) -> usize {
    (assigned / 2).max(1).min(needed)
}

/// How often a plan hands out its jobs (rev/buildings.md "Flattening jobs, levelling and plans" [exe]).
const PLAN_JOBS: crate::time::Every = crate::time::Every::new(16);

/// How often a plan's workers are looked for, and after how many looks in vain it goes.
const PLAN_CHECK: crate::time::Every = crate::time::Every::new(128);
const PLAN_CHECKS: u8 = 50;

impl GameMap {
    /// The building whose stored corner is `site`.
    pub fn building_at_corner(&self, site: (u16, u16)) -> Option<usize> {
        self.buildings.iter().position(|b| (b.x, b.z) == site)
    }

    /// The player's building still to be built (plan or under construction) whose footprint, grown by
    /// `AROUND`, holds world point `at`.
    pub fn site_at(&self, player: TribeId, at: (u16, u16)) -> Option<usize> {
        self.buildings
            .iter()
            .position(|b| b.owner == player && b.stage() != Stage::Built && b.covers(at, AROUND))
    }

    /// Places `player`'s plan of `kind` with its corner at `at` if it can stand there; its id.
    pub fn place_building(
        &mut self,
        player: TribeId,
        kind: BuildingKind,
        at: (u16, u16),
        facing: u8,
    ) -> Option<BuildingId> {
        let b = Building::placed(kind, player, at.0, at.1, facing % 8, &self.terrain);
        if self.balance.wood.building(kind) == 0 || !can_plan(self, &b) {
            return None;
        }
        if let Some(t) = self.tribe_state.get_mut(player.as_usize()) {
            t.buildings.placed(kind);
        }
        Some(self.add_building(b))
    }

    /// Removes `player`'s plan (not flat yet) whose footprint holds `at`: its braves stop, the wood
    /// brought is lost.
    pub fn cancel_building(&mut self, player: TribeId, at: (u16, u16)) {
        let Some(i) = self
            .buildings
            .iter()
            .position(|b| b.owner == player && b.stage() == Stage::Blueprint && b.covers(at, 0))
        else {
            return;
        };
        self.remove_building(i);
    }

    /// A plan nobody has worked on, nor has chained for later [ours], for `PLAN_CHECKS` checks is taken away, its
    /// wood lost (rev/buildings.md "Flattening jobs, levelling and plans").
    pub(crate) fn drop_unattended_plans(&mut self, now: crate::time::Tick) {
        if !PLAN_CHECK.fires(now, 0) {
            return;
        }
        for b in (0..self.buildings.len()).rev() {
            if self.buildings[b].stage() != Stage::Blueprint {
                continue;
            }
            let id = self.buildings[b].id;
            let attended = self.workers(id).next().is_some() || self.is_chained(&self.buildings[b]);
            let plan = &mut self.buildings[b];
            plan.unattended = if attended { 0 } else { plan.unattended + 1 };
            if plan.unattended >= PLAN_CHECKS {
                self.remove_building(b);
            }
        }
    }

    /// Switches dismantling of `player`'s building `building` (id), flat and taking wood. On, everyone
    /// inside walks out, its own braves among them assigned to take it apart instead (`dismantle_step`,
    /// up to `max_braves`: "brave leaving the building can dismantle it" rather than leaving the toggle
    /// with nobody ever actually doing the work); off, it is built again: braves bring its missing wood back.
    pub fn set_dismantling(&mut self, player: TribeId, building: BuildingId, on: bool) {
        let Some(b) = self.building_index(building).filter(|&b| {
            self.buildings[b].owner == player
                && self.buildings[b].flat
                && self.buildings[b].cost > 0
        }) else {
            return;
        };
        if self.buildings[b].dismantling == on {
            return;
        }
        self.buildings[b].dismantling = on;
        if on {
            let door = self.buildings[b].door();
            let max = self.buildings[b].kind.max_braves() as usize;
            let evicted: Vec<UnitId> = self
                .units
                .iter()
                .filter(|u| {
                    u.is_alive()
                        && u.kind == UnitKind::Brave
                        && u.inside.is_some_and(|i| i.building == building)
                })
                .map(|u| u.id)
                .collect();
            self.empty_building(building, door);
            for id in evicted.into_iter().take(max) {
                if let Some(i) = self.units.iter().position(|u| u.id == id) {
                    self.units[i].work = Some(building);
                }
            }
        }
    }

    /// Orders for the player's `units` clicked on the building `site` (index): braves work on it (in
    /// id order, the first ones up to its maximum are assigned), the others walk next to its door.
    pub fn build_orders(&self, player: TribeId, units: &[UnitId], site: usize) -> Vec<Command> {
        let Some(b) = self.buildings.get(site).filter(|b| b.owner == player) else {
            return Vec::new();
        };
        self.orders_to_build(b, units)
    }

    /// The orders `build_orders` will give once `place` (a `Command::PlaceBuilding`) placed its plan, to send
    /// with it on the same tick; none if it cannot be placed now.
    pub fn place_orders(&self, place: &Command, units: &[UnitId]) -> Vec<Command> {
        let Command::PlaceBuilding {
            player,
            kind,
            at,
            facing,
        } = *place
        else {
            return Vec::new();
        };
        let b = Building::placed(kind, player, at.0, at.1, facing % 8, &self.terrain);
        if self.balance.wood.building(kind) == 0 || !can_plan(self, &b) {
            return Vec::new();
        }
        self.orders_to_build(&b, units)
    }

    fn orders_to_build(&self, b: &Building, units: &[UnitId]) -> Vec<Command> {
        let Some(player) = b.owner.tribe() else {
            return Vec::new();
        };
        let mine = |u: &&Unit| u.owner == player && u.is_alive() && units.contains(&u.id);
        let mut braves: Vec<UnitId> = self
            .units
            .iter()
            .filter(mine)
            .filter(|u| u.kind == UnitKind::Brave)
            .map(|u| u.id)
            .collect();
        braves.sort_unstable();
        let others: Vec<UnitId> = units
            .iter()
            .copied()
            .filter(|id| !braves.contains(id))
            .collect();
        let build = braves.into_iter().map(|unit| Command::OrderUnit {
            player,
            unit,
            order: Order::Build { site: (b.x, b.z) },
        });
        build
            .chain(if others.is_empty() {
                Vec::new()
            } else {
                self.dispatch(player, &others, b.door())
            })
            .collect()
    }

    /// Living braves assigned to the building `building` (id).
    pub fn workers(&self, building: BuildingId) -> impl Iterator<Item = &Unit> {
        self.units
            .iter()
            .filter(move |u| u.is_alive() && u.work == Some(building))
    }

    /// Unit `i` takes `Order::Build`: a brave of the owner is assigned if the building still needs
    /// work and has room for him; otherwise he walks next to its door, after his chained orders if he has any.
    pub(crate) fn assign(&mut self, i: usize, site: (u16, u16)) {
        let Some(b) = self.building_at_corner(site).map(|b| &self.buildings[b]) else {
            return;
        };
        let u = &self.units[i];
        if u.kind != UnitKind::Brave || u.owner != b.owner || b.stage() == Stage::Built {
            return;
        }
        let room = self.workers(b.id).count() < b.kind.max_braves() as usize;
        let (door, id) = (b.door(), b.id);
        if room {
            self.units[i].start(Order::Stop);
            self.units[i].work = Some(id);
            self.units[i].gather = Gather::New;
        } else {
            let walk = Order::MoveTo {
                x: door.0,
                z: door.1,
            };
            if self.units[i].queued().is_empty() {
                self.units[i].start(walk);
            } else {
                self.units[i].enqueue(walk);
            }
        }
    }

    /// Chains the building of `order` for unit `i`: before its walks to sites that were full, the one it is on
    /// included (rev/buildings.md "Several plans at once: built in turn").
    pub(crate) fn chain_build(&mut self, i: usize, order: Order) {
        let doors: Vec<(u16, u16)> = self
            .buildings
            .iter()
            .filter(|b| b.owner == self.units[i].owner && b.stage() != Stage::Built)
            .map(Building::door)
            .collect();
        let to_site = |o: &Order| matches!(*o, Order::MoveTo { x, z } if doors.contains(&(x, z)));
        let u = &mut self.units[i];
        if let Action::Walking { to } = u.action
            && u.work.is_none()
        {
            let walk = Order::MoveTo { x: to.0, z: to.1 };
            if to_site(&walk) {
                u.start(Order::Stop);
                u.enqueue_before(walk, to_site);
            }
        }
        u.enqueue_before(order, to_site);
    }

    /// Whether `u` works on a building not finished yet: its chained orders wait for that.
    pub(crate) fn is_building(&self, u: &Unit) -> bool {
        u.work.and_then(|id| self.building(id)).is_some_and(|b| {
            matches!(
                b.stage(),
                Stage::Blueprint | Stage::UnderConstruction { .. }
            )
        })
    }

    /// Whether a living brave of its tribe has building `b` among its chained orders.
    fn is_chained(&self, b: &Building) -> bool {
        let build = Order::Build { site: (b.x, b.z) };
        self.units
            .iter()
            .any(|u| u.owner == b.owner && u.is_alive() && u.queued().contains(&build))
    }

    /// Unit `i` leaves the building it works on (another order), with the wood it carries.
    pub(crate) fn unassign(&mut self, i: usize) {
        self.units[i].work = None;
    }

    /// Assigned braves of `building` other than `except` bringing wood: carrying, fetching or cutting; a stranded one is not, so someone else goes instead.
    fn wood_on_the_way(&self, building: BuildingId, except: UnitId) -> usize {
        self.workers(building)
            .filter(|u| u.id != except)
            .filter(|u| !matches!(u.action, Action::Stranded { .. }))
            .filter(|u| u.carrying > 0 || u.fetching().is_some() || u.cutting().is_some())
            .count()
    }

    /// A jump landed or a piece is built in (or, while dismantling, pulled out): the site of unit `i`
    /// changes. The ground a jump moved.
    pub(crate) fn work_event(&mut self, i: usize, event: UnitEvent) -> Option<DirtyRect> {
        let b = self.building_index(self.units[i].work?)?;
        match event {
            UnitEvent::Jumped { at } => {
                let step = jump_step(self.buildings[b].kind);
                let (h, level) = (self.terrain.get(at.0, at.1), self.buildings[b].level);
                let h = if h < level {
                    (h + step).min(level)
                } else {
                    h.saturating_sub(step).max(level)
                };
                self.terrain.set(at.0, at.1, h);
                Some(DirtyRect {
                    min: (at.0 - 1, at.1 - 1),
                    max: at,
                })
            }
            UnitEvent::Built if self.buildings[b].dismantling => {
                self.dismantle_piece(self.buildings[b].id)
            }
            UnitEvent::Built => {
                let brought = std::mem::take(&mut self.units[i].carrying);
                self.buildings[b].stock += brought;
                self.build_in(b);
                None
            }
            _ => None,
        }
    }

    /// The wood brought to building `b`, once under construction and not burning, is part of it at once; with the last
    /// piece it stands, and its braves are released.
    fn build_in(&mut self, b: usize) {
        let huts = self.balance.huts;
        let b = &mut self.buildings[b];
        if !b.flat || b.stage() == Stage::Built || b.burning.is_some() || b.stock == 0 {
            return;
        }
        let pieces = b.stock.min(b.cost.saturating_sub(b.used));
        b.used += pieces;
        b.stock = 0;
        if b.stage() == Stage::Built {
            crate::hut_growth::on_completed(&huts, b);
            let (id, door) = (b.id, b.door());
            self.release_builders(id, door);
        }
    }

    /// One piece pulled out of `id` while it is being dismantled (`UnitEvent::Built`, from the same
    /// `Action::Building` round building uses, `dismantle_step`): dropped as a real `WoodPiece` near its door
    /// (`Building::pile_point`), `used` one lower. Unlike a destroyed building (`burn_down`), no ashes once
    /// none is left — the ground (and any tree it covered) is free right away (buildings.md "Dismantling").
    fn dismantle_piece(&mut self, id: BuildingId) -> Option<DirtyRect> {
        let b = self.building_index(id)?;
        let building = self.buildings[b].clone();
        let left = building.used.saturating_sub(1);
        let at = building.pile_point(left);
        self.wood.push(WoodPiece::new(at.0, at.1));
        self.buildings[b].used = left;
        if left == 0 {
            self.remove_building(b);
        }
        None
    }

    /// Those inside the building `building` matching `evict` walk out by its `door` to a free spot
    /// around it, released, their chained orders forgotten, then stand idle.
    pub(crate) fn send_out(
        &mut self,
        building: BuildingId,
        door: (u16, u16),
        evict: impl Fn(&Unit) -> bool,
    ) {
        for id in self.walk_out(building, door, evict) {
            if let Some(i) = self.unit_index(id) {
                self.units[i].clear_queue();
            }
        }
    }

    /// `send_out`, their chained orders kept; who left.
    fn walk_out(
        &mut self,
        building: BuildingId,
        door: (u16, u16),
        evict: impl Fn(&Unit) -> bool,
    ) -> Vec<UnitId> {
        let out: Vec<(UnitId, (u16, u16))> = self
            .units
            .iter()
            .filter(|u| {
                u.is_alive() && u.inside.is_some_and(|i| i.building == building) && evict(u)
            })
            .map(|u| (u.id, (u.x, u.z)))
            .collect();
        let ids: Vec<UnitId> = out.iter().map(|o| o.0).collect();
        let spots = slots::dispatch(&self.ground(), &out, door, &self.taken_spots(&ids));
        for u in self.units.iter_mut().filter(|u| ids.contains(&u.id)) {
            let to = spots.iter().find(|s| s.0 == u.id).map_or(door, |s| s.1);
            u.work = None;
            u.start(Order::MoveTo { x: to.0, z: to.1 });
        }
        ids
    }

    /// Everyone inside the building `building` is released and walks out by its `door` to a free spot
    /// around it, then stands idle: dismantling starting, or the building destroyed, burning or
    /// collapsing (`throw_out`) - the building itself stops holding anyone either way.
    pub(crate) fn empty_building(&mut self, building: BuildingId, door: (u16, u16)) {
        self.send_out(building, door, |_| true);
    }

    /// The braves working on `building` are released once its construction, repair or growth
    /// completes: they walk out by `door`, then go on with their chained orders; anyone else inside - the building's own long-standing
    /// occupants, housed there before this round of work started - stay put, matching the project's
    /// own "the hut stays usable all along" rule for growth (huts-and-training.md rule 6) and equally
    /// for a damaged-but-occupied building repaired the same way (buildings.md "Damage and repair").
    fn release_builders(&mut self, building: BuildingId, door: (u16, u16)) {
        self.walk_out(building, door, |u| u.work == Some(building));
    }

    /// Every free assigned brave goes on with his building, before his chained orders until it is built; returns the ground
    /// levelled around sites that became flat.
    pub(crate) fn work(&mut self) -> Vec<DirtyRect> {
        let mut dirty = Vec::new();
        for i in 0..self.units.len() {
            let u = &self.units[i];
            let Some(building) = u.work else { continue };
            if !u.is_alive() || !u.is_free() || !(u.queued().is_empty() || self.is_building(u)) {
                continue;
            }
            match self
                .building_index(building)
                .filter(|&b| self.buildings[b].stage() != Stage::Built || self.crewed(b))
            {
                Some(b) if self.buildings[b].repair_delay.is_some() => {}
                Some(b) if self.buildings[b].dismantling => dirty.extend(self.dismantle_step(i, b)),
                Some(b) => dirty.extend(self.work_on(i, b)),
                None => {
                    // A brave waiting in reserve outside stops hammering at nothing.
                    let u = &mut self.units[i];
                    u.work = None;
                    if u.inside.is_none() && u.action == Action::Hammering {
                        u.action = Action::Idle;
                    }
                }
            }
        }
        dirty
    }

    /// Free brave `i` goes on with building `b`.
    fn work_on(&mut self, i: usize, b: usize) -> Option<DirtyRect> {
        let (me, id, carrying) = (
            (self.units[i].x, self.units[i].z),
            self.units[i].id,
            self.units[i].carrying,
        );
        let building = self.buildings[b].clone();
        let site = building.id;
        if carrying > 0 {
            let door = building.door();
            if torus_dist2(me, door) <= DELIVER_RADIUS * DELIVER_RADIUS {
                if building.stage() == Stage::Built {
                    let u = &mut self.units[i];
                    match &mut u.gather {
                        Gather::Waiting(left) => {
                            if left.tick() {
                                (u.carrying, u.gather) = (0, Gather::Ready);
                                self.buildings[b].stock += carrying;
                            }
                        }
                        _ => u.gather = Gather::Waiting(Countdown::new(CREW_UNLOAD)),
                    }
                } else {
                    self.units[i].action = Action::Building {
                        left: Countdown::new(HAND_OVER),
                    };
                    self.units[i].facing = facing_to(me, building.centre());
                }
            } else {
                self.units[i].start(Order::MoveTo {
                    x: door.0,
                    z: door.1,
                });
            }
            return None;
        }
        if building.stage() == Stage::Built {
            return self.crew_step(i, b);
        }
        if !building.flat && !self.gathered(i, &building) {
            return None;
        }
        let assigned = self.workers(site).count();
        let wanted = fetch_budget(assigned, building.wood_wanted() as usize)
            > self.wood_on_the_way(site, id);
        if !building.flat {
            return self.plan_job(i, b, wanted);
        }
        if building.burning.is_some() {
            if wanted {
                self.fetch_wood(i);
            }
            return None;
        }
        // Wood that lay by the door already.
        self.build_in(b);
        if self.buildings[b].stage() == Stage::Built {
            return None;
        }
        let inside = self.units[i].inside.map(|i| i.building) == Some(site);
        let door = building.door();
        if wanted && self.went_for_wood(i) {
        } else if inside || building.covers(me, RESERVE_AROUND) {
            self.units[i].action = Action::Hammering;
            if !inside {
                self.units[i].facing = facing_to(me, building.centre());
            }
        } else if torus_dist2(me, door) <= DELIVER_RADIUS * DELIVER_RADIUS {
            self.units[i].enter(
                Inside {
                    building: site,
                    door,
                },
                work_point(&building, id),
            );
        } else {
            self.units[i].start(Order::MoveTo {
                x: door.0,
                z: door.1,
            });
        }
        None
    }

    /// Free brave `i` takes building `b` apart: in by the door (same spot as building it, `work_point`), then
    /// a round of `Action::Building` (reused, no "unbuilding" pose traced in the original either) before
    /// `dismantle_piece` pulls the next one out. No wood to fetch: nothing is brought in, only taken out.
    fn dismantle_step(&mut self, i: usize, b: usize) -> Option<DirtyRect> {
        let building = self.buildings[b].clone();
        if building.used == 0 {
            return None; // nothing built in yet to take apart; switching back to Build resumes from here
        }
        let (me, id) = ((self.units[i].x, self.units[i].z), self.units[i].id);
        let door = building.door();
        if self.units[i]
            .inside
            .is_some_and(|ins| ins.building == building.id)
        {
            self.units[i].action = Action::Building {
                left: Countdown::new(BUILD_TICKS),
            };
            self.units[i].facing = facing_to(me, building.centre());
        } else if torus_dist2(me, door) <= DELIVER_RADIUS * DELIVER_RADIUS {
            self.units[i].enter(
                Inside {
                    building: building.id,
                    door,
                },
                work_point(&building, id),
            );
        } else {
            self.units[i].start(Order::MoveTo {
                x: door.0,
                z: door.1,
            });
        }
        None
    }

    /// Whether building `b` is a built vehicle hut, whose crew works on vehicles (`crate::vehicle`).
    fn crewed(&self, b: usize) -> bool {
        let b = &self.buildings[b];
        b.stage() == Stage::Built && crate::vehicle::VehicleKind::made_by(b.kind).is_some()
    }

    /// Free crew member `i` of the vehicle hut `b` goes on: once he has been in, he is sent for wood in his turn
    /// (`vehicle::sends_for_wood`) while the pile and the wood on the way are short of the vehicle's cost, else he
    /// mills about outside (`mill_about`).
    fn crew_step(&mut self, i: usize, b: usize) -> Option<DirtyRect> {
        let building = self.buildings[b].clone();
        let (me, id) = ((self.units[i].x, self.units[i].z), self.units[i].id);
        let cost = crate::vehicle::VehicleKind::made_by(building.kind)
            .map_or(0, |k| self.balance.wood.vehicle(k));
        let on_the_way = self.wood_on_the_way(building.id, id);
        if building.burning.is_none()
            && self.units[i].gather != Gather::New
            && cost.saturating_sub(building.stock) as usize > on_the_way
            && crate::vehicle::sends_for_wood(
                self.workers(building.id).count(),
                on_the_way,
                building.crew_wait,
            )
        {
            self.fetch_wood(i);
            if !self.units[i].is_free() {
                self.buildings[b].crew_wait = 0;
                self.units[i].gather = Gather::Ready;
                return None;
            }
        }
        let door = building.door();
        let inside = self.units[i].inside.map(|ins| ins.building) == Some(building.id);
        if inside || self.units[i].gather != Gather::New {
            self.mill_about(i, &building);
        } else if torus_dist2(me, door) <= DELIVER_RADIUS * DELIVER_RADIUS {
            self.units[i].enter(
                Inside {
                    building: building.id,
                    door,
                },
                work_point(&building, id),
            );
        } else {
            self.units[i].start(Order::MoveTo {
                x: door.0,
                z: door.1,
            });
        }
        None
    }

    /// Idle crew member `i` of the vehicle hut `b` stands a while, then walks to a random point around it.
    fn mill_about(&mut self, i: usize, b: &Building) {
        match self.units[i].gather {
            Gather::Walking => {
                let (least, more) = CREW_STAND;
                let turns = least + self.rng.next_u32() % more;
                let u = &mut self.units[i];
                u.action = Action::Idle;
                u.gather = Gather::Waiting(Countdown::new(Ticks::new(turns)));
            }
            Gather::Waiting(mut left) => {
                self.units[i].gather = if left.tick() {
                    Gather::Ready
                } else {
                    Gather::Waiting(left)
                };
            }
            Gather::New | Gather::Ready | Gather::Levelling => {
                let to = self.point_around(b).or(crew_point(b)).unwrap_or(b.door());
                self.units[i].start(Order::MoveTo { x: to.0, z: to.1 });
                self.units[i].gather = Gather::Walking;
            }
        }
    }

    /// A random point `CREW_AROUND` from vehicle hut `b`'s crew point people can stand on, None when a few tries find
    /// none.
    fn point_around(&mut self, b: &Building) -> Option<(u16, u16)> {
        const TRIES: usize = 8;
        let (x, z) = crew_point(b)?;
        (0..TRIES).find_map(|_| {
            let angle = self.rng.next_u32() % crate::angle::TURN;
            let (dx, dz) = crate::angle::rotate((CREW_AROUND, 0), angle);
            let p = (x.wrapping_add(dx as u16), z.wrapping_add(dz as u16));
            let cell = ((p.0 / 512) as i32, (p.1 / 512) as i32);
            (!self.behind_walls(p)
                && !crate::unit::is_sea(&self.terrain, cell)
                && crate::physics::walkable(&self.terrain, p))
            .then_some(p)
        })
    }

    /// Whether brave `i` has gathered at plan `b` (`Gather`): he walks up to a random point on the circle round its
    /// middle, then idles there a while.
    fn gathered(&mut self, i: usize, b: &Building) -> bool {
        match self.units[i].gather {
            Gather::New => {
                let angle = self.rng.next_u32() % crate::angle::TURN;
                let (dx, dz) = crate::angle::rotate((gather_radius(b.kind), 0), angle);
                let (x, z) = b.centre();
                self.units[i].start(Order::MoveTo {
                    x: x.wrapping_add(dx as u16),
                    z: z.wrapping_add(dz as u16),
                });
                self.units[i].gather = Gather::Walking;
                false
            }
            Gather::Walking => {
                self.idle_at_plan(i, b);
                false
            }
            Gather::Waiting(mut left) => {
                let done = left.tick();
                self.units[i].gather = if done {
                    Gather::Ready
                } else {
                    Gather::Waiting(left)
                };
                done
            }
            Gather::Ready | Gather::Levelling => true,
        }
    }

    /// Brave `i` idles where he stands, facing the middle of plan `b`, before he looks for a job.
    fn idle_at_plan(&mut self, i: usize, b: &Building) {
        let (least, more) = PLAN_IDLE;
        let turns = least + self.rng.next_u32() % more;
        let u = &mut self.units[i];
        u.facing = facing_to((u.x, u.z), b.centre());
        u.action = Action::Idle;
        u.gather = Gather::Waiting(Countdown::new(Ticks::new(turns)));
    }

    /// Whether the plan's height point `p` is level.
    fn ground_done(&self, b: &Building, p: (i32, i32)) -> bool {
        self.terrain.get(p.0, p.1).abs_diff(b.level) <= LEVEL_SLACK
    }

    /// The height points of plan `b` still off its level.
    fn uneven(&self, b: &Building) -> Vec<(i32, i32)> {
        let mut points = b.ground_points();
        points.retain(|&p| !self.ground_done(b, p));
        points
    }

    /// Brave `i`, gathered at plan `b`, goes on levelling it, else takes the next job handed out: the first piece of
    /// wood when it is `wanted`, levelling unless enough do already, then, once the ground is level, the wood there
    /// and nobody in the way, the building's creation.
    fn plan_job(&mut self, i: usize, b: usize, wanted: bool) -> Option<DirtyRect> {
        if self.units[i].gather == Gather::Levelling {
            self.level_step(i, b);
            return None;
        }
        if !PLAN_JOBS.fires(self.now, 0) {
            self.units[i].action = Action::Idle;
            return None;
        }
        if wanted && self.went_for_wood(i) {
            return None;
        }
        let building = self.buildings[b].clone();
        if !self.uneven(&building).is_empty() {
            let levelling = self
                .workers(building.id)
                .filter(|u| u.gather == Gather::Levelling)
                .count();
            if levelling < most_levellers(building.kind) {
                self.units[i].gather = Gather::Levelling;
                self.level_step(i, b);
            } else {
                self.wait_at_site(i, &building);
            }
            return None;
        }
        if building.wood_wanted() > 0 || self.footprint_held(&building) {
            // Unless he was sent off the footprint himself.
            if self.units[i].is_free() {
                self.wait_at_site(i, &building);
            }
            return None;
        }
        self.buildings[b].flat = true;
        let dirty = self.buildings[b].flatten(&mut self.terrain);
        self.update_walls();
        self.clear_wood_under(&self.buildings[b].clone());
        self.clear_plants_under(b);
        self.build_in(b);
        Some(dirty)
    }

    /// Brave `i` jumps on the nearest height point of plan `b` still off its level that no other
    /// brave is on or going to from nearer, walking there first; with none left he gathers again. A farther walker's
    /// claim does not count: on a crowded site it may never reach a point another brave stands on.
    fn level_step(&mut self, i: usize, b: usize) {
        let building = self.buildings[b].clone();
        let site = building.id;
        let (me, id) = ((self.units[i].x, self.units[i].z), self.units[i].id);
        let size = self.terrain.size() as i32;
        let world = |(x, z): (i32, i32)| {
            (
                (x.rem_euclid(size) * 512) as u16,
                (z.rem_euclid(size) * 512) as u16,
            )
        };
        let claimed = |p: (i32, i32)| {
            self.workers(site).any(|u| {
                u.id != id
                    && match u.action {
                        Action::Flattening { at, .. } => at == p,
                        Action::Walking { to } => {
                            to == world(p)
                                && (torus_dist2((u.x, u.z), to), u.id) < (torus_dist2(me, to), id)
                        }
                        _ => false,
                    }
            })
        };
        let Some(point) = self
            .uneven(&building)
            .into_iter()
            .filter(|&p| !claimed(p))
            .min_by_key(|&p| torus_dist2(me, world(p)))
        else {
            self.units[i].gather = Gather::New;
            self.gathered(i, &building);
            return;
        };
        let at = world(point);
        if torus_dist2(me, at) <= JUMP_RADIUS * JUMP_RADIUS {
            self.units[i].action = Action::Flattening {
                at: point,
                left: Countdown::new(JUMP_TICKS),
            };
        } else {
            self.units[i].start(Order::MoveTo { x: at.0, z: at.1 });
        }
    }

    /// The plants under building `b`, trodden down as its ground was flattened [ours].
    pub(crate) fn clear_plants_under(&mut self, b: usize) {
        let cells = self.buildings[b].walled_cells(self.terrain.size() as i32);
        self.plants
            .retain(|p| !cells.contains(&crate::tree::cell_at((p.x, p.z))));
    }

    /// Whether someone in the way keeps plan `b`'s building from being created (rev/buildings.md "Flattening jobs,
    /// levelling and plans" [exe]): an enemy or a vehicle on its cells is waited for, its tribe's people, its workers
    /// included, are sent off it. Whoever is neither walking nor idle there (praying, in a guard ring...) does not
    /// count, nor do wildmen [ours].
    fn footprint_held(&mut self, b: &Building) -> bool {
        let cells = b.walled_cells(self.terrain.size() as i32);
        let on = |x: u16, z: u16| cells.contains(&cell((x, z)));
        let in_the_way: Vec<usize> = (0..self.units.len())
            .filter(|&i| {
                let u = &self.units[i];
                u.is_person()
                    && u.owner != Owner::Wild
                    && u.in_the_open()
                    && on(u.x, u.z)
                    && (u.owner != b.owner
                        || matches!(u.action, Action::Idle | Action::Walking { .. }))
            })
            .collect();
        let mut held = self.vehicles.iter().any(|(_, v)| on(v.x, v.z));
        for i in in_the_way {
            let u = &self.units[i];
            if u.owner != b.owner {
                held |= !self.tribes.allied(b.owner, u.owner);
            } else if u.action == Action::Idle {
                held |= self.step_off(i, &cells);
            } else {
                held = true;
            }
        }
        held
    }

    /// Sends unit `i` to the nearest free spot off `cells`; false when there is none.
    fn step_off(&mut self, i: usize, cells: &[(i32, i32)]) -> bool {
        let u = &self.units[i];
        let mut taken = self.taken_spots(&[u.id]);
        taken.extend(cells.iter().flat_map(|&c| slots::cell_spots(c)));
        let from = slots::spot_of((u.x, u.z));
        let Some(&free) = slots::free_spots_near(&self.ground(), from, &taken, 1).first() else {
            return false;
        };
        let (x, z) = slots::spot_centre(free);
        self.units[i].start(Order::MoveTo { x, z });
        true
    }

    /// Brave `i` sets off for a tree or a piece of wood; false when there is none to fetch.
    fn went_for_wood(&mut self, i: usize) -> bool {
        self.fetch_wood(i);
        !self.units[i].is_free()
    }

    /// Brave `i`, with nothing to do at plan `b` for now, idles where he stands by it, or walks back to its door when he is
    /// away.
    fn wait_at_site(&mut self, i: usize, b: &Building) {
        let me = (self.units[i].x, self.units[i].z);
        if b.covers(me, AROUND) || torus_dist2(me, b.door()) <= DELIVER_RADIUS * DELIVER_RADIUS {
            self.idle_at_plan(i, b);
        } else {
            let door = b.door();
            self.units[i].start(Order::MoveTo {
                x: door.0,
                z: door.1,
            });
        }
    }

    /// Wood lying in `b`'s walls is moved out in front of its door, a little past its pile, where braves
    /// can still take it.
    fn clear_wood_under(&mut self, b: &Building) {
        let door = b.local_door();
        let mut k: i32 = 0;
        for w in 0..self.wood.len() {
            if self.walls.at(cell((self.wood[w].x, self.wood[w].z))) == Some(b.id) {
                let (col, row) = (k % 4, k / 4);
                let (x, z) = b.local_point((door.0 + (col * 2 - 3) * 80, door.1 - 350 - row * 90));
                self.wood[w] = WoodPiece::new(x, z);
                k += 1;
            }
        }
    }

    /// Whether a chained `Order::Build` still has a building to work on.
    pub(crate) fn still_building(&self, site: (u16, u16)) -> bool {
        self.building_at_corner(site)
            .is_some_and(|b| self.buildings[b].stage() != Stage::Built)
    }
}

fn cell((x, z): (u16, u16)) -> (i32, i32) {
    ((x as u32 / 512) as i32, (z as u32 / 512) as i32)
}

/// Where brave `id` builds inside `b`: around its centre, a third of a cell apart.
pub(crate) fn work_point(b: &Building, id: UnitId) -> (u16, u16) {
    let k = (id.raw() % 9) as i32;
    b.local_point((
        b.kind.footprint().offset.0 + (k % 3 - 1) * 170,
        b.kind.footprint().offset.1 + (k / 3 - 1) * 170,
    ))
}

/// Heading from `from` to `to`.
fn facing_to(from: (u16, u16), to: (u16, u16)) -> u8 {
    let (dx, dz) = (
        crate::unit::torus_delta(from.0, to.0),
        crate::unit::torus_delta(from.1, to.1),
    );
    crate::unit::octant(dx, dz)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_vehicle_hut_s_crew_point_is_behind_a_boat_hut_and_beside_a_balloon_hut() {
        let hut = |kind, facing| {
            Building::new(
                kind,
                crate::tribes::TribeId::Blue,
                20 * 512,
                20 * 512,
                facing,
            )
        };
        let boat = hut(BuildingKind::BoatHut, 0);
        let (m, p) = (boat.middle(), crew_point(&boat).unwrap());
        assert_eq!(
            (p.0 as i32 - m.0 as i32, p.1 as i32 - m.1 as i32),
            (0, 512),
            "away from its door"
        );
        let turned = hut(BuildingKind::BoatHut, 2);
        let (m, p) = (turned.middle(), crew_point(&turned).unwrap());
        assert_eq!(
            (p.0 as i32 - m.0 as i32, p.1 as i32 - m.1 as i32),
            (512, 0),
            "turns with it"
        );
        let balloon = hut(BuildingKind::AirshipHut, 0);
        let (m, p) = (balloon.middle(), crew_point(&balloon).unwrap());
        assert_eq!(
            (p.0 as i32 - m.0 as i32, p.1 as i32 - m.1 as i32),
            (-1280, 0)
        );
        assert_eq!(crew_point(&hut(BuildingKind::Hut { size: 1 }, 0)), None);
    }
    use crate::map::GameMap;

    const C: i32 = 64;

    /// The buildings sandbox's free ground east of the site: 8 braves, a pile of wood, trees.
    /// The buildings sandbox with its braves joining no plan by themselves (`tend_auto_work`): these tests send
    /// their own.
    fn sandbox() -> GameMap {
        let mut map = GameMap::sandbox_buildings();
        map.auto_work = false;
        map
    }

    fn corner(dx: i32, dz: i32) -> (u16, u16) {
        (((C + dx) * 512) as u16, ((C + dz) * 512) as u16)
    }

    fn braves(map: &GameMap, n: usize) -> Vec<UnitId> {
        map.units
            .iter()
            .filter(|u| u.kind == UnitKind::Brave && u.campfire().is_none())
            .take(n)
            .map(|u| u.id)
            .collect()
    }

    fn place(map: &mut GameMap, kind: BuildingKind, at: (u16, u16), units: &[UnitId]) -> usize {
        map.apply(&Command::PlaceBuilding {
            player: TribeId::Blue,
            kind,
            at,
            facing: 0,
        });
        let site = map.building_at_corner(at).expect("placed");
        for c in map.build_orders(TribeId::Blue, units, site) {
            map.apply(&c);
        }
        site
    }

    fn run_until(
        map: &mut GameMap,
        ticks: usize,
        done: impl Fn(&GameMap) -> bool,
    ) -> Option<usize> {
        (0..ticks).find(|_| {
            map.tick();
            done(map)
        })
    }

    #[test]
    fn orders_sent_with_a_plan_are_those_given_once_it_is_placed() {
        let mut map = sandbox();
        let mut units = braves(&map, 3);
        units.push(
            map.units
                .iter()
                .find(|u| u.kind == UnitKind::Shaman)
                .unwrap()
                .id,
        );
        let place = Command::PlaceBuilding {
            player: TribeId::Blue,
            kind: BuildingKind::Hut { size: 1 },
            at: corner(24, 0),
            facing: 0,
        };
        let before = map.place_orders(&place, &units);
        assert_eq!(
            before.len(),
            4,
            "the braves build, the shaman goes to the door"
        );
        map.apply(&place);
        let site = map.building_at_corner(corner(24, 0)).unwrap();
        assert_eq!(before, map.build_orders(TribeId::Blue, &units, site));
        assert!(
            map.place_orders(&place, &units).is_empty(),
            "the place is taken now"
        );
    }

    #[test]
    fn a_plan_is_placed_only_where_it_can_stand() {
        let mut map = sandbox();
        let n = map.buildings.len();
        assert!(
            map.place_building(
                TribeId::Blue,
                BuildingKind::Hut { size: 1 },
                corner(24, 0),
                0
            )
            .is_some()
        );
        assert_eq!(map.buildings[n].stage(), Stage::Blueprint);
        assert!(
            map.place_building(
                TribeId::Blue,
                BuildingKind::Hut { size: 1 },
                corner(24, 0),
                0
            )
            .is_none(),
            "taken"
        );
        assert!(
            map.place_building(TribeId::Blue, BuildingKind::Vault, corner(30, 10), 0)
                .is_none(),
            "never built"
        );
        assert!(
            map.place_building(
                TribeId::Blue,
                BuildingKind::Hut { size: 1 },
                corner(60, 0),
                0
            )
            .is_none(),
            "sea"
        );
    }

    #[test]
    fn braves_flatten_fetch_and_build_a_hut() {
        let mut map = sandbox();
        let c = C + 24;
        for (k, (x, z)) in [(c, C - 1), (c + 1, C), (c - 1, C + 1)]
            .into_iter()
            .enumerate()
        {
            map.terrain.set(x, z, 64 + 40 * k as u16);
        }
        let units = braves(&map, 3);
        let site = place(
            &mut map,
            BuildingKind::Hut { size: 1 },
            corner(24, 0),
            &units,
        );
        let at = map.buildings[site].id;
        assert_eq!(map.workers(at).count(), 3);
        let flat = run_until(&mut map, 2000, |m| m.buildings[site].flat).expect("flattened");
        let b = &map.buildings[site];
        assert!(
            b.ground_points()
                .iter()
                .all(|&(x, z)| map.terrain.get(x, z) == b.level)
        );
        let built = run_until(&mut map, 6000, |m| {
            m.buildings[site].stage() == Stage::Built
        })
        .expect("built");
        assert!(flat < built);
        assert_eq!(
            (map.buildings[site].used, map.buildings[site].stock),
            (3, 0)
        );
        map.tick();
        assert_eq!(map.workers(at).count(), 0, "released");
    }

    #[test]
    fn only_as_many_braves_fetch_as_pieces_are_missing() {
        let mut map = sandbox();
        let units = braves(&map, 5);
        let site = place(
            &mut map,
            BuildingKind::Hut { size: 1 },
            corner(24, 0),
            &units,
        );
        let at = map.buildings[site].id;
        for _ in 0..300 {
            map.tick();
            let b = &map.buildings[site];
            let out = map
                .workers(at)
                .filter(|u| u.carrying > 0 || u.fetching().is_some() || u.cutting().is_some())
                .count();
            let limit = if b.flat { 3 } else { 1 };
            assert!(
                out + b.delivered() as usize <= limit,
                "{out} out, {} delivered",
                b.delivered()
            );
        }
    }

    #[test]
    fn extra_braves_beyond_the_maximum_are_not_assigned() {
        let mut map = sandbox();
        for k in 0..6u16 {
            map.spawn(
                TribeId::Blue,
                UnitKind::Brave,
                (corner(20, 6).0 + 170 * k, corner(20, 6).1),
            );
        }
        let units: Vec<UnitId> = map
            .units
            .iter()
            .filter(|u| u.kind == UnitKind::Brave)
            .map(|u| u.id)
            .collect();
        assert!(units.len() > 6);
        let site = place(
            &mut map,
            BuildingKind::Hut { size: 1 },
            corner(24, 0),
            &units,
        );
        let at = map.buildings[site].id;
        let assigned: Vec<UnitId> = map.workers(at).map(|u| u.id).collect();
        let mut first = units.clone();
        first.sort_unstable();
        assert_eq!(assigned, first[..6], "the first by id");
    }

    #[test]
    fn another_order_unassigns_and_the_brave_keeps_his_wood() {
        let mut map = sandbox();
        let units = braves(&map, 1);
        let site = place(
            &mut map,
            BuildingKind::Hut { size: 1 },
            corner(24, 0),
            &units,
        );
        map.buildings[site].flat = true;
        let at = map.buildings[site].id;
        run_until(&mut map, 2000, |m| {
            matches!(m.unit(units[0]).unwrap().action, Action::Building { .. })
        })
        .expect("hands his wood over");
        assert_eq!(map.buildings[site].used, 0, "not yet part of it");
        map.apply(&Command::OrderUnit {
            player: TribeId::Blue,
            unit: units[0],
            order: Order::Stop,
        });
        let b = &map.buildings[site];
        assert_eq!((b.stock, b.used, map.workers(at).count()), (0, 0, 0));
        assert_eq!(map.unit(units[0]).unwrap().carrying, 1);
    }

    #[test]
    fn braves_gather_round_a_plan_and_idle_before_they_take_a_job() {
        let mut map = sandbox();
        let units = braves(&map, 3);
        let site = place(
            &mut map,
            BuildingKind::Hut { size: 1 },
            corner(24, 0),
            &units,
        );
        let centre = map.buildings[site].centre();
        run_until(&mut map, 400, |m| {
            matches!(m.unit(units[0]).unwrap().gather, Gather::Waiting(_))
        })
        .expect("there");
        let u = map.unit(units[0]).unwrap();
        assert!(torus_dist2((u.x, u.z), centre) < 512 * 512);
        assert_eq!(u.action, Action::Idle);
        let idled = run_until(&mut map, 30, |m| {
            m.unit(units[0]).unwrap().gather == Gather::Ready
        })
        .expect("goes on") as u32;
        assert!(
            (PLAN_IDLE.0 - 1..=PLAN_IDLE.0 + PLAN_IDLE.1).contains(&idled),
            "{idled}"
        );
    }

    /// A flat hut plan with its braves gathered and its wood by the door, and `kind` of `owner` idle on it.
    fn flat_plan_with(owner: TribeId, kind: UnitKind) -> (GameMap, usize, UnitId) {
        let mut map = sandbox();
        let workers = braves(&map, 4);
        let site = place(
            &mut map,
            BuildingKind::Hut { size: 1 },
            corner(24, 0),
            &workers,
        );
        let b = map.buildings[site].clone();
        for p in b.ground_points() {
            map.terrain.set(p.0, p.1, b.level);
        }
        map.buildings[site].stock = b.cost;
        let on_it = map.spawn(owner, kind, b.centre()).id;
        (map, site, on_it)
    }

    #[test]
    fn the_tribe_s_people_are_sent_off_a_plan_before_it_is_built() {
        let (mut map, site, warrior) = flat_plan_with(TribeId::Blue, UnitKind::Warrior);
        let cells = map.buildings[site].walled_cells(map.terrain.size() as i32);
        run_until(&mut map, 1500, |m| m.buildings[site].flat).expect("built once he is off it");
        assert!(!cells.contains(&map.unit(warrior).unwrap().cell()));
    }

    #[test]
    fn a_plan_waits_for_an_enemy_or_a_vehicle_on_it() {
        let (mut map, site, enemy) = flat_plan_with(TribeId::Red, UnitKind::Brave);
        let b = map.buildings[site].clone();
        assert!(map.footprint_held(&b), "an enemy");
        let i = map.units.iter().position(|u| u.id == enemy).unwrap();
        map.units[i].owner = Owner::Wild;
        assert!(!map.footprint_held(&b), "nobody's");
        map.units[i].owner = Owner::Tribe(TribeId::Blue);
        map.units[i].work = Some(b.id);
        assert!(map.footprint_held(&b), "one of its workers");
        assert!(!map.units[i].is_free(), "sent off it");
        map.add_vehicle(crate::vehicle::Vehicle::new(
            crate::vehicle::VehicleKind::Balloon,
            TribeId::Blue,
            b.centre(),
            crate::angle::Angle::default(),
        ));
        assert!(map.footprint_held(&b), "a vehicle, whoever's");
    }

    #[test]
    fn a_jump_moves_its_point_40_at_a_small_hut_24_elsewhere() {
        assert_eq!(jump_step(BuildingKind::Hut { size: 1 }), 40);
        assert_eq!(jump_step(BuildingKind::Hut { size: 2 }), 24);
        assert_eq!(jump_step(BuildingKind::Temple), 24);
    }

    #[test]
    fn a_plan_is_cancelled_its_wood_lost_not_once_flat() {
        let mut map = sandbox();
        let units = braves(&map, 2);
        let site = place(&mut map, BuildingKind::DrumTower, corner(24, 0), &units);
        map.buildings[site].stock = 1;
        let centre = map.buildings[site].centre();
        let n = map.buildings.len();
        map.apply(&Command::CancelBuilding {
            player: TribeId::Red,
            at: centre,
        });
        assert_eq!(map.buildings.len(), n, "not theirs");
        map.buildings[site].flat = true;
        map.apply(&Command::CancelBuilding {
            player: TribeId::Blue,
            at: centre,
        });
        assert_eq!(map.buildings.len(), n, "flat: only dismantled");
        map.buildings[site].flat = false;
        let wood = map.wood.len();
        map.apply(&Command::CancelBuilding {
            player: TribeId::Blue,
            at: centre,
        });
        assert_eq!((map.buildings.len(), map.wood.len()), (n - 1, wood));
        assert!(map.units.iter().all(|u| u.work.is_none()));
        let gone =
            BuildingId::from_raw(map.buildings.iter().map(|b| b.id.raw()).max().unwrap() + 1);
        let again = map
            .place_building(TribeId::Blue, BuildingKind::DrumTower, corner(24, 0), 0)
            .unwrap();
        assert!(
            again > gone && map.building(gone).is_none(),
            "same corner, new id"
        );
    }

    #[test]
    fn a_plan_nobody_works_on_goes_after_50_checks() {
        let mut map = sandbox();
        let site = place(&mut map, BuildingKind::Hut { size: 1 }, corner(24, 0), &[]);
        let id = map.buildings[site].id;
        let check = |map: &mut GameMap, n: u32| {
            map.drop_unattended_plans(crate::time::Tick::from_wire(n * 128));
        };
        (1..50).for_each(|n| check(&mut map, n));
        assert!(map.building(id).is_some());
        let brave = braves(&map, 1)[0];
        let i = map.unit_index(brave).unwrap();
        map.units[i].work = Some(id);
        check(&mut map, 50);
        assert_eq!(map.building(id).unwrap().unattended, 0, "counted afresh");
        map.units[i].work = None;
        (51..101).for_each(|n| check(&mut map, n));
        assert!(map.building(id).is_none());
    }

    const HUT: BuildingKind = BuildingKind::Hut { size: 1 };

    /// Two hut plans in a row, the second chained for `units`; their ids.
    fn two_plans(map: &mut GameMap, units: &[UnitId]) -> [BuildingId; 2] {
        let first = place(map, HUT, corner(24, 0), units);
        let second = place(map, HUT, corner(24, 6), &[]);
        for &unit in units {
            chain(
                map,
                unit,
                Order::Build {
                    site: corner(24, 6),
                },
            );
        }
        [first, second].map(|b| map.buildings[b].id)
    }

    fn chain(map: &mut GameMap, unit: UnitId, order: Order) {
        map.apply(&Command::QueueOrder {
            player: TribeId::Blue,
            unit,
            order,
        });
    }

    fn is_built_id(map: &GameMap, id: BuildingId) -> bool {
        map.building(id).is_some_and(|b| b.stage() == Stage::Built)
    }

    fn twelve_braves(map: &mut GameMap) -> Vec<UnitId> {
        for k in 0..12u16 {
            let at = (corner(20, 3).0 + 170 * k, corner(20, 3).1);
            map.spawn(TribeId::Blue, UnitKind::Brave, at);
        }
        let mut all = braves(map, 100);
        all.split_off(all.len() - 12)
    }

    #[test]
    fn plans_placed_in_a_row_are_built_in_turn() {
        let mut map = sandbox();
        let units = braves(&map, 6);
        let [first, second] = two_plans(&mut map, &units);
        run_until(&mut map, 8000, |m| is_built_id(m, first)).expect("the first is built");
        assert_eq!(
            map.building(second).unwrap().used,
            0,
            "nobody left the first"
        );
        run_until(&mut map, 8000, |m| is_built_id(m, second)).expect("then the second");
    }

    #[test]
    fn braves_beyond_a_full_site_take_the_next_plan_at_once() {
        let mut map = sandbox();
        let units = twelve_braves(&mut map);
        let sites = two_plans(&mut map, &units);
        map.tick();
        assert_eq!(sites.map(|id| map.workers(id).count()), [6, 6]);
        let door = map.building(sites[0]).unwrap().door();
        let extra = map.workers(sites[1]).next().unwrap();
        assert_eq!(
            extra.queued(),
            [Order::MoveTo {
                x: door.0,
                z: door.1
            }],
            "to the full one only after"
        );
    }

    #[test]
    fn a_plan_chained_later_comes_before_the_walks_to_full_sites() {
        let mut map = sandbox();
        let units = twelve_braves(&mut map);
        let [_, second] = two_plans(&mut map, &units);
        map.tick();
        assert_eq!(map.unit(units[11]).unwrap().work, Some(second));
        let third = Order::Build {
            site: corner(18, 6),
        };
        place(&mut map, HUT, corner(18, 6), &[]);
        chain(&mut map, units[11], third);
        assert_eq!(map.unit(units[11]).unwrap().queued()[0], third);
    }

    #[test]
    fn a_cancelled_plan_is_skipped() {
        let mut map = sandbox();
        let units = braves(&map, 3);
        let [first, second] = two_plans(&mut map, &units);
        let site = corner(18, 6);
        place(&mut map, HUT, site, &[]);
        let third = map.buildings[map.building_at_corner(site).unwrap()].id;
        for &unit in &units {
            chain(&mut map, unit, Order::Build { site });
        }
        for id in [first, second] {
            let at = map.building(id).unwrap().middle();
            map.apply(&Command::CancelBuilding {
                player: TribeId::Blue,
                at,
            });
        }
        map.tick();
        map.tick();
        assert_eq!(map.workers(third).count(), 3);
    }

    #[test]
    fn a_plan_chained_by_a_busy_brave_is_kept() {
        let mut map = sandbox();
        let units = braves(&map, 1);
        let [_, second] = two_plans(&mut map, &units);
        for n in 1..=60 {
            map.drop_unattended_plans(crate::time::Tick::from_wire(n * 128));
        }
        assert!(map.building(second).is_some());
    }

    #[test]
    fn residents_stay_housed_through_a_repair_only_the_builder_is_released() {
        let mut map = sandbox();
        let hut = map
            .buildings
            .iter()
            .position(|b| {
                b.owner == Owner::Tribe(TribeId::Blue)
                    && b.kind == BuildingKind::Hut { size: 1 }
                    && b.stage() == Stage::Built
            })
            .unwrap();
        let site_id = map.buildings[hut].id;
        let door = map.buildings[hut].door();
        let three = braves(&map, 3);
        let (residents, builder) = (three[..2].to_vec(), three[2]);
        for &r in &residents {
            let k = map.units.iter().position(|u| u.id == r).unwrap();
            map.units[k].inside = Some(Inside {
                building: site_id,
                door,
            });
        }
        map.buildings[hut].used -= 1; // damaged, as wear does (wreck.rs): back under construction
        for c in map.build_orders(TribeId::Blue, &[builder], hut) {
            map.apply(&c);
        }
        run_until(&mut map, 2000, |m| m.buildings[hut].stage() == Stage::Built).expect("repaired");
        // The builder, idle right outside a hut with room, would be pulled back in by its door
        // (`GameMap::tend_hut_doors`) before this checks it was ever properly released.
        map.auto_housing = false;
        for _ in 0..60 {
            map.tick();
        }
        for &r in &residents {
            let u = map.units.iter().find(|u| u.id == r).unwrap();
            assert_eq!(
                u.inside,
                Some(Inside {
                    building: site_id,
                    door
                }),
                "resident {} was evicted by the repair finishing",
                r.raw()
            );
        }
        let b = map.units.iter().find(|u| u.id == builder).unwrap();
        assert!(
            b.inside.is_none() && b.work.is_none(),
            "the builder itself is released, same as any finished construction"
        );
    }

    #[test]
    fn a_damaged_building_is_repaired_like_a_fresh_construction_once_braves_are_assigned() {
        let mut map = sandbox();
        let hut = map
            .buildings
            .iter()
            .position(|b| {
                b.owner == Owner::Tribe(TribeId::Blue)
                    && b.kind == BuildingKind::Hut { size: 1 }
                    && b.stage() == Stage::Built
            })
            .unwrap();
        map.buildings[hut].used -= 1; // a piece lost, as wear does (wreck.rs)
        assert_eq!(
            map.buildings[hut].stage(),
            Stage::UnderConstruction { used: 2, of: 3 },
            "damage puts it back under construction"
        );
        let units = braves(&map, 1);
        for c in map.build_orders(TribeId::Blue, &units, hut) {
            map.apply(&c);
        }
        run_until(&mut map, 2000, |m| m.buildings[hut].stage() == Stage::Built)
            .expect("repaired by the same construction system");
    }

    #[test]
    fn dismantling_empties_a_built_building_until_switched_back() {
        let mut map = sandbox();
        let hut = map
            .buildings
            .iter()
            .position(|b| {
                b.owner == Owner::Tribe(TribeId::Blue)
                    && b.kind == BuildingKind::Hut { size: 1 }
                    && b.stage() == Stage::Built
            })
            .unwrap();
        let site = map.buildings[hut].id;
        let resting = braves(&map, 1)[0];
        let k = map.units.iter().position(|u| u.id == resting).unwrap();
        map.units[k].inside = Some(Inside {
            building: site,
            door: map.buildings[hut].door(),
        });
        map.apply(&Command::Dismantle {
            player: TribeId::Red,
            building: site,
            on: true,
        });
        assert!(!map.buildings[hut].dismantling, "not theirs");
        map.apply(&Command::Dismantle {
            player: TribeId::Blue,
            building: site,
            on: true,
        });
        assert_eq!(
            map.buildings[hut].stage(),
            Stage::Dismantling { used: 3, of: 3 }
        );
        assert!(
            matches!(map.units[k].action, Action::Walking { .. }),
            "walks out"
        );
        map.apply(&Command::Dismantle {
            player: TribeId::Blue,
            building: site,
            on: false,
        });
        assert_eq!(map.buildings[hut].stage(), Stage::Built);
    }

    #[test]
    fn dismantling_pulls_its_wood_out_one_piece_at_a_time_then_removes_the_building() {
        let mut map = sandbox();
        let hut = map
            .buildings
            .iter()
            .position(|b| {
                b.owner == Owner::Tribe(TribeId::Blue)
                    && b.kind == BuildingKind::Hut { size: 1 }
                    && b.stage() == Stage::Built
            })
            .unwrap();
        let (site, corner, cell) = (
            map.buildings[hut].id,
            (map.buildings[hut].x, map.buildings[hut].z),
            map.buildings[hut].walled_cells(128)[0],
        );
        let brave = braves(&map, 1)[0];
        map.apply(&Command::Dismantle {
            player: TribeId::Blue,
            building: site,
            on: true,
        });
        map.apply(&Command::OrderUnit {
            player: TribeId::Blue,
            unit: brave,
            order: Order::Build { site: corner },
        });
        let wood_before = map.wood.len();
        run_until(&mut map, 2000, |m| m.building(site).is_none()).expect("dismantled away");
        assert_eq!(
            map.wood.len(),
            wood_before + 3,
            "all 3 pieces dropped on the ground, one at a time"
        );
        assert!(
            map.ashes.buildable(cell),
            "no ashes once dismantled, unlike a destroyed building"
        );
        assert_eq!(
            map.units.iter().find(|u| u.id == brave).unwrap().work,
            None,
            "released"
        );
    }

    #[test]
    fn a_brave_evicted_by_dismantling_is_assigned_to_do_it_without_a_separate_order() {
        let mut map = sandbox();
        let hut = map
            .buildings
            .iter()
            .position(|b| {
                b.owner == Owner::Tribe(TribeId::Blue)
                    && b.kind == BuildingKind::Hut { size: 1 }
                    && b.stage() == Stage::Built
            })
            .unwrap();
        let site = map.buildings[hut].id;
        let resident = braves(&map, 1)[0];
        let k = map.units.iter().position(|u| u.id == resident).unwrap();
        map.units[k].inside = Some(Inside {
            building: site,
            door: map.buildings[hut].door(),
        });
        let wood_before = map.wood.len();
        map.apply(&Command::Dismantle {
            player: TribeId::Blue,
            building: site,
            on: true,
        });
        assert_eq!(
            map.units.iter().find(|u| u.id == resident).unwrap().work,
            Some(site),
            "picked up as a worker on its way out, no explicit order needed"
        );
        run_until(&mut map, 2000, |m| m.building(site).is_none())
            .expect("dismantled by the evicted resident alone");
        assert_eq!(
            map.wood.len(),
            wood_before + 3,
            "all 3 pieces dropped on the ground, one at a time"
        );
    }

    #[test]
    fn a_non_brave_occupant_leaves_but_is_never_put_to_work_dismantling() {
        let mut map = sandbox();
        let hut = map
            .buildings
            .iter()
            .position(|b| {
                b.owner == Owner::Tribe(TribeId::Blue)
                    && b.kind == BuildingKind::Hut { size: 1 }
                    && b.stage() == Stage::Built
            })
            .unwrap();
        let site = map.buildings[hut].id;
        let shaman = map.shaman_of(TribeId::Blue).unwrap().id;
        let k = map.units.iter().position(|u| u.id == shaman).unwrap();
        map.units[k].inside = Some(Inside {
            building: site,
            door: map.buildings[hut].door(),
        });
        map.apply(&Command::Dismantle {
            player: TribeId::Blue,
            building: site,
            on: true,
        });
        let s = map.units.iter().find(|u| u.id == shaman).unwrap();
        assert_eq!(s.work, None, "never a dismantling worker");
        assert!(
            matches!(s.action, Action::Walking { .. }),
            "still evicted like anyone else inside"
        );
    }

    #[test]
    fn a_site_dismantled_is_left_alone_until_switched_back() {
        let mut map = sandbox();
        let units = braves(&map, 1);
        let plan = place(
            &mut map,
            BuildingKind::Hut { size: 1 },
            corner(24, 0),
            &units,
        );
        let b = &mut map.buildings[plan];
        (b.flat, b.stock) = (true, 1);
        let at = b.id;
        map.apply(&Command::Dismantle {
            player: TribeId::Blue,
            building: at,
            on: true,
        });
        for _ in 0..300 {
            map.tick();
        }
        assert_eq!(
            (map.buildings[plan].used, map.buildings[plan].stock),
            (0, 1),
            "nobody builds it"
        );
        map.apply(&Command::Dismantle {
            player: TribeId::Blue,
            building: at,
            on: false,
        });
        run_until(&mut map, 600, |m| m.buildings[plan].used > 0).expect("built again");
    }

    #[test]
    fn wood_brought_goes_into_the_building() {
        let mut map = sandbox();
        map.wood.clear();
        let units = braves(&map, 1);
        let site = place(
            &mut map,
            BuildingKind::Hut { size: 1 },
            corner(24, 0),
            &units,
        );
        map.wood
            .push(WoodPiece::new(corner(22, 3).0, corner(22, 3).1));
        run_until(&mut map, 600, |m| {
            m.buildings[site].stock + m.buildings[site].used == 1
        })
        .expect("delivered");
        assert!(map.wood.is_empty());
    }

    #[test]
    fn two_sites_never_send_for_the_same_piece() {
        let mut map = sandbox();
        map.wood.clear();
        map.trees.clear();
        let units = braves(&map, 4);
        let hut = BuildingKind::Hut { size: 1 };
        place(&mut map, hut, corner(24, 0), &units[..2]);
        place(&mut map, hut, corner(24, 8), &units[2..]);
        for z in 2..8 {
            let at = corner(21, z);
            map.wood.push(WoodPiece::new(at.0, at.1));
        }
        let mut went = 0;
        for _ in 0..600 {
            map.tick();
            let mut fetched: Vec<_> = map.units.iter().filter_map(|u| u.fetching()).collect();
            let all = fetched.len();
            fetched.sort();
            fetched.dedup();
            assert_eq!(fetched.len(), all, "one brave a piece");
            went = went.max(all);
        }
        assert!(went >= 2 && map.wood.is_empty(), "{went} at once at most");
    }

    #[test]
    fn walkers_go_around_a_building_never_through_a_plan_is_walked_on() {
        let mut map = sandbox();
        let units = braves(&map, 1);
        let site = map
            .place_building(TribeId::Blue, BuildingKind::Temple, corner(24, 0), 0)
            .and_then(|id| map.building_index(id))
            .unwrap();
        map.tick();
        assert!(map.walls.at((C + 24, C)).is_none(), "a plan has no walls");
        map.buildings[site].flat = true;
        map.tick();
        let walled: Vec<(i32, i32)> = map.buildings[site].walled_cells(128);
        assert!(walled.iter().all(|&c| map.walls.at(c).is_some()));
        let u = map.units.iter().position(|u| u.id == units[0]).unwrap();
        (map.units[u].x, map.units[u].z) = (corner(19, 0).0 + 256, corner(19, 0).1 + 256);
        map.units[u].inside = None;
        let to = (corner(29, 0).0 + 256, corner(29, 0).1 + 256);
        map.apply(&Command::OrderUnit {
            player: TribeId::Blue,
            unit: units[0],
            order: Order::MoveTo { x: to.0, z: to.1 },
        });
        for _ in 0..400 {
            map.tick();
            assert!(
                !walled.contains(&map.units[u].cell()),
                "crossed the temple at {:?}",
                map.units[u].cell()
            );
        }
        let at = (map.units[u].x, map.units[u].z);
        assert!(
            crate::unit::arrived_near(at, to, UnitKind::Brave),
            "got there: {at:?} for {to:?}"
        );
    }

    #[test]
    fn builders_go_in_and_out_by_the_door() {
        let mut map = sandbox();
        let units = braves(&map, 4);
        let site = place(
            &mut map,
            BuildingKind::Hut { size: 1 },
            corner(24, 0),
            &units,
        );
        let (walled, door) = (
            map.buildings[site].walled_cells(128),
            map.buildings[site].door(),
        );
        let near_door = |p: (u16, u16)| torus_dist2(p, door) <= DELIVER_RADIUS * DELIVER_RADIUS;
        let pos = |m: &GameMap| {
            m.units
                .iter()
                .map(|u| (u.cell(), (u.x, u.z), u.inside))
                .collect::<Vec<_>>()
        };
        let mut before = pos(&map);
        let mut entered = 0;
        for _ in 0..600 {
            // Only steps across walls standing before the tick count: walls going up around a brave on
            // the footprint put him inside without a step.
            let up = map.walls.at(walled[0]).is_some();
            map.tick();
            let now = pos(&map);
            for (a, b) in before.iter().zip(&now) {
                if up && !walled.contains(&a.0) && walled.contains(&b.0) {
                    assert!(near_door(a.1), "walked in away from the door");
                    assert!(b.2.is_some(), "inside");
                    entered += 1;
                }
                if up && walled.contains(&a.0) && !walled.contains(&b.0) {
                    assert!(near_door(b.1), "walked out away from the door");
                }
            }
            before = now;
        }
        assert_eq!(map.buildings[site].stage(), Stage::Built);
        assert!(entered >= 1, "built from inside");
    }

    /// Bug repro, still open: a neighbour's house sealing a site's only door cell traps a worker inside
    /// it for good, and no order (a formation move among them) can free it, since leaving by the door
    /// is the only way out of a building under construction (docs/specs/buildings.md "Walking around
    /// buildings") and nothing ever reopens or routes around a blocked door. `placement::can_place`
    /// (`placement::door_refusal`) stops a *new* placement from causing this; this
    /// test seals the door with `add_building` directly (standing for a layout already on the map,
    /// e.g. an original level): ordered away, it is put down outside (`GameMap::free_the_walled_in`).
    #[test]
    fn a_worker_trapped_when_its_only_door_cell_gets_walled_gets_out_when_ordered_away() {
        let mut map = sandbox();
        let units = braves(&map, 6);
        let site = place(
            &mut map,
            BuildingKind::WarriorTraining,
            corner(24, 0),
            &units,
        );
        run_until(&mut map, 5000, |m| {
            m.buildings[site].flat && m.units.iter().any(|u| u.action == Action::Hammering)
        })
        .expect("flat and someone hammering");
        let (door, building) = (map.buildings[site].door(), map.buildings[site].id);
        let inside = work_point(&map.buildings[site], units[0]);
        let worker = map.units.iter_mut().find(|u| u.action == Action::Hammering);
        let worker = worker.unwrap();
        (worker.x, worker.z) = inside;
        worker.inside = Some(Inside { building, door });
        let door_cell = (crate::unit::cell_of(door.0), crate::unit::cell_of(door.1));
        assert!(map.walls.at(door_cell).is_none(), "the door is still open");

        // A neighbour's house (the player's own, so nothing ever attacks or dismantles it) lands
        // right on the one cell outside the door.
        let house = map.add_building(Building::new(
            BuildingKind::Hut { size: 1 },
            TribeId::Blue,
            corner(24, -3).0,
            corner(24, -3).1,
            0,
        ));
        map.tick();
        assert_eq!(
            map.walls.at(door_cell),
            Some(house),
            "the door is sealed now"
        );

        let trapped: Vec<UnitId> = map
            .units
            .iter()
            .filter(|u| units.contains(&u.id) && u.inside.is_some())
            .map(|u| u.id)
            .collect();
        assert!(
            !trapped.is_empty(),
            "at least one worker was inside when the door sealed"
        );

        let far = corner(40, 20);
        for c in map.move_orders(TribeId::Blue, &trapped, far) {
            map.apply(&c);
        }
        for _ in 0..1000 {
            map.tick();
            assert!(
                map.buildings.iter().any(|b| b.id == house),
                "the house never falls on its own"
            );
        }
        for &id in &trapped {
            let u = map.units.iter().find(|u| u.id == id).unwrap();
            assert!(
                u.inside.is_none() && torus_dist2((u.x, u.z), far) < 2048 * 2048,
                "brave {} never reached the order's target {far:?}, inside {:?}, at {:?} {:?}",
                id.raw(),
                u.inside,
                (u.x, u.z),
                u.action
            );
        }
    }

    #[test]
    fn a_crowded_site_finishes_its_last_flatten_point() {
        let mut map = sandbox();
        for k in 0..16u16 {
            map.spawn(
                TribeId::Blue,
                UnitKind::Brave,
                (
                    corner(20, 6).0 + 120 * (k % 8),
                    corner(20, 6).1 + 300 * (k / 8),
                ),
            );
        }
        let units: Vec<UnitId> = map
            .units
            .iter()
            .filter(|u| u.kind == UnitKind::Brave && u.campfire().is_none())
            .map(|u| u.id)
            .collect();
        let site = place(
            &mut map,
            BuildingKind::WarriorTraining,
            corner(24, 0),
            &units,
        );
        let points = map.buildings[site].ground_points();
        for (k, &(x, z)) in points.iter().enumerate() {
            map.terrain.set(x, z, 64 + 30 * (k as u16 % 4));
        }
        assert!(map.workers(map.buildings[site].id).count() >= 16);
        let mut most = 0;
        let level = (0..3000)
            .find(|_| {
                map.tick();
                let b = &map.buildings[site];
                let levelling = |u: &&Unit| u.gather == Gather::Levelling;
                most = most.max(map.workers(b.id).filter(levelling).count());
                b.flat || map.uneven(b).is_empty()
            })
            .expect("levelled");
        assert!(
            level < 200,
            "a brave standing on the last point jumps it, not one walking there from further: {level}"
        );
        assert!((2..=most_levellers(BuildingKind::WarriorTraining)).contains(&most));
        run_until(&mut map, 300, |m| m.buildings[site].flat).expect("they step off, it is made");
    }

    #[test]
    fn braves_jump_the_sandbox_mound_flat() {
        let mut map = sandbox();
        let units = braves(&map, 4);
        let site = place(
            &mut map,
            BuildingKind::Hut { size: 1 },
            corner(26, -6),
            &units,
        );
        assert!(!map.buildings[site].flat, "the mound is uneven");
        let jumps = (0..2000).filter(|_| {
            map.tick();
            map.units
                .iter()
                .any(|u| matches!(u.action, Action::Flattening { .. }))
        });
        assert!(jumps.count() > 0);
        assert!(map.buildings[site].flat);
    }

    #[test]
    fn once_built_everyone_inside_walks_out_and_idles() {
        let mut map = sandbox();
        let units = braves(&map, 4);
        let site = place(
            &mut map,
            BuildingKind::Hut { size: 1 },
            corner(24, 0),
            &units,
        );
        let at = map.buildings[site].id;
        run_until(&mut map, 2000, |m| {
            m.buildings[site].stage() == Stage::Built
        })
        .expect("built");
        assert!(
            map.units
                .iter()
                .filter(|u| u.inside.is_some_and(|i| i.building == at))
                .all(|u| matches!(u.action, Action::Walking { .. })),
            "on their way out"
        );
        // Out by the door with room inside: the door pull (`GameMap::tend_hut_doors`) would take some back in.
        map.auto_housing = false;
        run_until(&mut map, 300, |m| {
            m.units
                .iter()
                .filter(|u| units.contains(&u.id))
                .all(|u| u.inside.is_none() && !matches!(u.action, Action::Walking { .. }))
        })
        .expect("all out");
        let walled = map.buildings[site].walled_cells(128);
        for id in &units {
            let u = map.units.iter().find(|u| u.id == *id).unwrap();
            assert!(!walled.contains(&u.cell()) && u.work.is_none());
            assert!(
                matches!(u.action, Action::Idle | Action::Holding { .. }),
                "{:?}",
                u.action
            );
        }
    }

    #[test]
    fn trees_under_a_building_do_not_grow_back() {
        let mut map = sandbox();
        let at = corner(24, 0);
        map.trees.push(crate::tree::Tree::new((C + 24, C), 0, 0));
        let site = map
            .place_building(TribeId::Blue, BuildingKind::Hut { size: 1 }, at, 0)
            .and_then(|id| map.building_index(id))
            .unwrap();
        assert!(map.buildings[site].covers(
            (map.trees.last().unwrap().x, map.trees.last().unwrap().z),
            0
        ));
        map.run(crate::tree::GROW_TICKS * 2);
        assert_eq!(map.trees.last().unwrap().size, 0);
    }

    #[test]
    fn six_braves_on_a_hut_never_stand_idle_once_flat_the_waiting_ones_hammer_by_it() {
        let mut map = sandbox();
        for k in 0..2u16 {
            map.spawn(
                TribeId::Blue,
                UnitKind::Brave,
                (corner(20, 6).0 + 170 * k, corner(20, 6).1),
            );
        }
        let mut units = braves(&map, 5);
        units.push(map.units.last().unwrap().id);
        let site = place(
            &mut map,
            BuildingKind::Hut { size: 1 },
            corner(24, 0),
            &units,
        );
        let at = map.buildings[site].id;
        let mut idle = vec![0; units.len()];
        let mut hammered = false;
        while map.buildings[site].stage() != Stage::Built {
            map.tick();
            for (k, id) in units.iter().enumerate() {
                let u = map.units.iter().find(|u| u.id == *id).unwrap();
                let b = &map.buildings[site];
                hammered |= u.action == Action::Hammering
                    && u.work == Some(at)
                    && b.covers((u.x, u.z), RESERVE_AROUND);
                let building = b.flat;
                idle[k] = if building && u.action == Action::Idle {
                    idle[k] + 1
                } else {
                    0
                };
                assert!(idle[k] <= 2, "brave {} stands idle", id.raw());
            }
        }
        assert!(hammered);
    }

    #[test]
    fn braves_with_nothing_to_do_idle_by_a_plan_and_hammer_by_a_building() {
        let mut map = sandbox();
        let units = braves(&map, 8);
        assert_eq!(units.len(), 8);
        let site = place(&mut map, BuildingKind::Temple, corner(26, 2), &units);
        let at = map.buildings[site].id;
        let mut idle = vec![0; units.len()];
        let mut hammered_outside = false;
        for _ in 0..20_000 {
            map.tick();
            for (k, id) in units.iter().enumerate() {
                let u = map.unit(*id).unwrap();
                hammered_outside |= u.action == Action::Hammering && u.inside.is_none();
                let flat = map.buildings[site].flat;
                idle[k] = if flat && u.work == Some(at) && u.action == Action::Idle {
                    idle[k] + 1
                } else {
                    0
                };
                assert!(idle[k] <= 2, "brave {} stands idle", id.raw());
            }
            if map.buildings[site].stage() == Stage::Built {
                break;
            }
        }
        assert_eq!(map.buildings[site].stage(), Stage::Built);
        assert!(
            hammered_outside,
            "those waiting for wood hammer by the site"
        );
    }

    #[test]
    fn a_wood_fetcher_lost_is_replaced_by_one_of_the_hammering_braves() {
        let mut map = sandbox();
        map.wood.clear();
        let units = braves(&map, 5);
        let site = place(
            &mut map,
            BuildingKind::Hut { size: 1 },
            corner(24, 0),
            &units,
        );
        let at = map.buildings[site].id;
        let fetching = |m: &GameMap| {
            m.workers(at)
                .filter(|u| u.cutting().is_some() || u.carrying > 0)
                .map(|u| u.id)
                .collect::<Vec<_>>()
        };
        run_until(&mut map, 3000, |m| {
            m.buildings[site].flat
                && !fetching(m).is_empty()
                && m.workers(at).any(|u| u.action == Action::Hammering)
        })
        .expect("some fetch, the others hammer");
        let gone = fetching(&map);
        map.units.retain(|u| !gone.contains(&u.id));
        map.tick();
        assert!(
            !fetching(&map).is_empty(),
            "another brave went for the wood"
        );
        run_until(&mut map, 6000, |m| {
            m.buildings[site].stage() == Stage::Built
        })
        .expect("built");
    }

    #[test]
    fn half_the_assigned_braves_at_most_fetch_wood_at_once() {
        assert_eq!(fetch_budget(1, 3), 1, "at least one");
        assert_eq!(fetch_budget(6, 10), 3);
        assert_eq!(fetch_budget(7, 10), 3, "rounded down");
        assert_eq!(fetch_budget(10, 2), 2, "no more than needed");
        assert_eq!(fetch_budget(4, 0), 0);
    }

    #[test]
    fn a_stranded_fetcher_is_not_wood_on_the_way() {
        let mut map = sandbox();
        let units = braves(&map, 2);
        let site = place(
            &mut map,
            BuildingKind::Hut { size: 1 },
            corner(24, 0),
            &units,
        );
        let at = map.buildings[site].id;
        let u = map.unit_mut(units[0]).unwrap();
        (u.work, u.carrying) = (Some(at), 0);
        u.go_cut((1, 1), (2, 2));
        assert_eq!(map.wood_on_the_way(at, units[1]), 1);
        map.unit_mut(units[0]).unwrap().action = Action::Stranded { to: (2, 2) };
        assert_eq!(map.wood_on_the_way(at, units[1]), 0);
    }

    #[test]
    fn braves_taken_off_a_site_for_another_reach_it() {
        let mut map = sandbox();
        for k in 0..2u16 {
            map.spawn(
                TribeId::Blue,
                UnitKind::Brave,
                (corner(20, 6).0 + 170 * k, corner(20, 6).1),
            );
        }
        let mut units = braves(&map, 5);
        units.push(map.units.last().unwrap().id);
        map.wood.clear();
        let first = place(
            &mut map,
            BuildingKind::Hut { size: 1 },
            corner(24, 0),
            &units,
        );
        let centre = map.buildings[first].centre();
        for (dx, dz) in [(0, 0), (300, 200), (-250, -300)] {
            map.wood.push(WoodPiece::new(
                (centre.0 as i32 + dx) as u16,
                (centre.1 as i32 + dz) as u16,
            ));
        }
        for t in 0..400 {
            map.tick();
            if t > 100
                && map.units.iter().any(|u| {
                    units.contains(&u.id) && u.inside.is_some() && u.action == Action::Hammering
                })
            {
                break;
            }
        }
        assert!(map.buildings[first].flat);
        assert!(
            map.wood.iter().all(|w| !map.behind_walls((w.x, w.z))),
            "the wood under it was moved out by the door"
        );
        let second = place(
            &mut map,
            BuildingKind::Hut { size: 1 },
            corner(24, -8),
            &units,
        );
        for t in 0..1500 {
            map.tick();
            for u in map.units.iter().filter(|u| units.contains(&u.id)) {
                assert!(
                    !matches!(u.action, Action::Stranded { .. }),
                    "tick {t}: brave {} stranded at {:?} inside {:?}",
                    u.id.raw(),
                    (u.x, u.z),
                    u.inside
                );
            }
            if map.buildings[second].stage() == Stage::Built {
                return;
            }
        }
        panic!("second hut not built");
    }

    #[test]
    fn braves_moved_between_any_two_kinds_are_never_stranded() {
        for (k, &first_kind) in crate::build_book::BUILDABLE.iter().enumerate() {
            let second_kind =
                crate::build_book::BUILDABLE[(k + 2) % crate::build_book::BUILDABLE.len()];
            if first_kind == BuildingKind::BoatHut || second_kind == BuildingKind::BoatHut {
                continue;
            }
            let mut map = sandbox();
            let units = braves(&map, 5);
            let first = place(&mut map, first_kind, corner(26, 2), &units);
            run_until(&mut map, 600, |m| m.buildings[first].flat)
                .unwrap_or_else(|| panic!("{first_kind:?} flat"));
            let second = place(&mut map, second_kind, corner(26, -8), &units);
            for t in 0..2500 {
                map.tick();
                for u in map.units.iter().filter(|u| units.contains(&u.id)) {
                    assert!(
                        !matches!(u.action, Action::Stranded { .. }),
                        "{first_kind:?} -> {second_kind:?}, tick {t}: brave {} stranded at {:?} inside {:?}",
                        u.id.raw(),
                        u.cell(),
                        u.inside
                    );
                }
                if map.buildings[second].flat {
                    break;
                }
            }
            assert!(
                map.buildings[second].flat,
                "{first_kind:?} -> {second_kind:?}: second flattened"
            );
        }
    }

    #[test]
    fn warrior_hut_to_temple_anywhere_any_time() {
        for wait in [5, 120, 400] {
            for (dx, dz) in [
                (0, -6),
                (0, 6),
                (6, 0),
                (-6, 0),
                (0, -5),
                (5, 0),
                (0, 5),
                (-5, 0),
                (9, 9),
            ] {
                let mut map = sandbox();
                let units = braves(&map, 5);
                place(
                    &mut map,
                    BuildingKind::WarriorTraining,
                    corner(26, 2),
                    &units,
                );
                for _ in 0..wait {
                    map.tick();
                }
                map.apply(&Command::PlaceBuilding {
                    player: TribeId::Blue,
                    kind: BuildingKind::Temple,
                    at: corner(26 + dx, 2 + dz),
                    facing: 0,
                });
                let Some(second) = map.building_at_corner(corner(26 + dx, 2 + dz)) else {
                    continue;
                };
                for c in map.build_orders(TribeId::Blue, &units, second) {
                    map.apply(&c);
                }
                for t in 0..1000 {
                    map.tick();
                    for u in map.units.iter().filter(|u| units.contains(&u.id)) {
                        assert!(
                            !matches!(u.action, Action::Stranded { .. }),
                            "wait {wait}, temple at {dx},{dz}, tick {t}: brave {} stranded at {:?} ({:?}) inside {:?} to {:?}",
                            u.id.raw(),
                            u.cell(),
                            (u.x, u.z),
                            u.inside,
                            u.action
                        );
                    }
                }
            }
        }
    }
}
