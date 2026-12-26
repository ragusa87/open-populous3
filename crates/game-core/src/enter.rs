//! Going inside (docs/specs/huts-and-training.md "Done"): followers ordered into one of their tribe's
//! built buildings with room (`BuildingKind::capacity`: huts rest people, a drum tower holds one)
//! walk to its door, in, and stay there (`Unit::inside`) until another order takes them out by the
//! door. Builders use the same way in (`crate::work`). Vehicles will hold people the same way.

use crate::building::{BuildingId, BuildingKind, Stage};
use crate::command::Command;
use crate::map::GameMap;
use crate::time::{Every, Tick};
use crate::tribes::TribeId;
use crate::unit::{Action, Inside, Order, Unit, UnitId, UnitKind};
use crate::work::work_point;

/// A click this close (world units) to a built building's footprint is on it.
pub const ENTER_MARGIN: i32 = 128;

/// A hut's door pull (rev/buildings.md "Repairs: who rebuilds a damaged building", "the hut's door pull";
/// live-checked, "Live check on level 1"): every 16 turns, each built hut with room takes in one still brave of its
/// tribe idle by its door. The only way a human tribe's braves go into huts on their own.
pub const DOOR_PULL: Every = Every::new(16);
/// Idle turns a brave must be past to be pulled in (same section: more than 16).
pub const DOOR_PULL_IDLE: u16 = 16;
/// The pull's centre: one cell out from the door along the hut's facing (same section).
const DOOR_PULL_OUT: i32 = 512;
/// The cells scanned round that centre, in order (same section).
pub const DOOR_PULL_CELLS: [(i32, i32); 9] = [
    (-1, 1),
    (0, 1),
    (1, 1),
    (1, 0),
    (1, -1),
    (0, -1),
    (-1, -1),
    (-1, 0),
    (0, 0),
];
/// How far a computer tribe's idle brave looks for a hut with room, cells (rev/buildings.md "Repairs: who rebuilds
/// a damaged building": the computer's auto-housing).
pub const HOUSE_CELLS_COMPUTER: i64 = 16;
/// Turns idle before a brave joins a plan by itself, and its retry period after (rev/buildings.md "Repairs: who
/// rebuilds a damaged building", "Measured on level 1: a warrior hut built by 6 braves").
pub const JOIN_IDLE: u32 = 256;
pub const JOIN_RETRY: u32 = 128;
/// How far an idle brave joins a plan, cells: a human tribe's, a computer tribe's (same sections).
pub const JOIN_CELLS: i64 = 16;
pub const JOIN_CELLS_COMPUTER: i64 = 48;

/// Whether a brave idle for `idle` turns looks for a plan to join this turn: at `JOIN_IDLE`, then every
/// `JOIN_RETRY`.
pub fn joins_now(idle: u32) -> bool {
    idle >= JOIN_IDLE && (idle - JOIN_IDLE).is_multiple_of(JOIN_RETRY)
}

/// Turns between a computer tribe's brave's own looks for a site short of hands, whatever its idle time, before its
/// own share of `JOIN_SWEEP_SPREAD` more (rev/buildings.md "Repairs: who rebuilds a damaged building", rev/people.md
/// [exe]: a counter past 1024 + the person's low byte).
pub const JOIN_SWEEP: u32 = 1024;
const JOIN_SWEEP_SPREAD: u32 = 256;

/// Whether the computer's brave `id` makes its slow sweep this turn.
fn sweeps_now(now: crate::time::Tick, id: crate::unit::UnitId) -> bool {
    let every = JOIN_SWEEP + 1 + id.raw() % JOIN_SWEEP_SPREAD;
    now.to_wire() > 0 && now.to_wire().is_multiple_of(every)
}

/// How far out an open cell is looked for around a walled-in door (cells) `[ours]`.
const WALLED_IN_REACH: i32 = 12;

impl GameMap {
    /// The player's built building with room for people (`BuildingKind::capacity`) whose footprint,
    /// grown by `ENTER_MARGIN`, holds `at`: a click there sends followers in.
    pub fn shelter_at(&self, player: TribeId, at: (u16, u16)) -> Option<usize> {
        self.buildings.iter().position(|b| {
            b.owner == player
                && b.stage() == Stage::Built
                && b.kind.capacity() > 0
                && b.covers(at, ENTER_MARGIN)
        })
    }

    /// Orders sending the player's followers among `units` into the building `house` (index), in id
    /// order; the shaman walks to its door.
    pub fn enter_orders(&self, player: TribeId, units: &[UnitId], house: usize) -> Vec<Command> {
        let Some(b) = self.buildings.get(house).filter(|b| b.owner == player) else {
            return Vec::new();
        };
        let mine = |u: &&Unit| u.owner == player && u.is_alive() && units.contains(&u.id);
        let mut going: Vec<UnitId> = self
            .units
            .iter()
            .filter(mine)
            .filter(|u| may_enter(u.kind, b.kind))
            .map(|u| u.id)
            .collect();
        going.sort_unstable();
        let others: Vec<UnitId> = units
            .iter()
            .copied()
            .filter(|id| !going.contains(id))
            .collect();
        let enter = going.into_iter().map(|unit| Command::OrderUnit {
            player,
            unit,
            order: Order::Enter { site: (b.x, b.z) },
        });
        enter
            .chain(if others.is_empty() {
                Vec::new()
            } else {
                self.dispatch(player, &others, b.door())
            })
            .collect()
    }

    /// Unit `i` takes `Order::Enter`: a follower of the owner walks to the built building's door
    /// (`come_in` once there).
    pub(crate) fn go_in(&mut self, i: usize, site: (u16, u16)) {
        let Some(b) = self.building_at_corner(site).map(|b| &self.buildings[b]) else {
            return;
        };
        let u = &self.units[i];
        if !may_enter(u.kind, b.kind)
            || u.owner != b.owner
            || b.stage() != Stage::Built
            || b.kind.capacity() == 0
        {
            return;
        }
        if crate::vehicle::VehicleKind::made_by(b.kind).is_some() {
            let site = (b.x, b.z);
            return self.join_crew(i, site);
        }
        if u.inside.is_some_and(|ins| ins.building == b.id) {
            self.units[i].start(Order::Stop);
            return;
        }
        let (building, door) = (b.id, b.door());
        if crate::training::trains(b.kind).is_some() {
            return self.join_queue(i, building);
        }
        self.units[i].go_enter(building, door);
    }

    /// Unit `i` is at the door of the building `building`: it puts down the wood it carries there, a pile a piece
    /// (rev/buildings.md "Who builds the next size", "Where the load goes" [exe]); in it goes if there is room, else
    /// it stays at the door, idle.
    pub(crate) fn come_in(&mut self, i: usize, building: BuildingId) {
        let u = &mut self.units[i];
        let at = (u.x, u.z);
        for _ in 0..std::mem::take(&mut u.carrying) {
            self.wood.push(crate::wood::WoodPiece::new(at.0, at.1));
        }
        let Some(b) = self.building(building).cloned() else {
            return;
        };
        if b.stage() != Stage::Built {
            return;
        }
        if self.people_inside(building) >= b.kind.capacity() as usize {
            if crate::training::trains(b.kind).is_some() {
                let unit = self.units[i].id;
                if let Some(k) = self.building_index(building) {
                    self.buildings[k].admitted.retain(|&u| u != unit);
                }
                self.join_queue(i, building);
                return;
            }
            // A shaman makes room: one occupant comes out (rev/buildings.md "A shaman entering a full building
            // pushes one occupant out"); which one is not traced, ours the lowest id.
            let Some(out) = (self.units[i].kind == UnitKind::Shaman)
                .then(|| {
                    self.units_inside(building)
                        .filter(|u| u.kind != UnitKind::Shaman)
                        .map(|u| u.id)
                        .min()
                })
                .flatten()
            else {
                return;
            };
            self.send_out(building, b.door(), |u| u.id == out);
        }
        let id = self.units[i].id;
        self.units[i].enter(
            Inside {
                building,
                door: b.door(),
            },
            work_point(&b, id),
        );
    }

    /// Living units in the building `building`, standing or walking in (not those walking out).
    pub fn people_inside(&self, building: BuildingId) -> usize {
        self.units_inside(building).count()
    }

    /// Shift + left click on one of `player`'s buildings (shortcuts.md "Buildings": "one follower comes
    /// out", the same gesture as "Shift + left click on a vehicle"): its own lowest-id occupant walks out
    /// by the door to a free spot around it, released (`GameMap::send_out`) - a no-op without one of
    /// theirs inside. `[ours]`: which one leaves isn't traced, only that exactly one does.
    pub fn eject(&mut self, player: TribeId, building: BuildingId) {
        let Some(b) = self
            .building_index(building)
            .filter(|&b| self.buildings[b].owner == player)
        else {
            return;
        };
        let door = self.buildings[b].door();
        let Some(id) = self
            .units_inside(building)
            .filter(|u| u.owner == player)
            .map(|u| u.id)
            .min()
        else {
            return;
        };
        self.send_out(building, door, |u| u.id == id);
    }

    /// The living units in the building `building`, standing or walking in (not those walking out).
    pub fn units_inside(&self, building: BuildingId) -> impl Iterator<Item = &Unit> {
        self.units.iter().filter(move |u| {
            u.is_alive()
                && u.inside.is_some_and(|i| i.building == building)
                && !matches!(u.action, Action::Walking { .. } | Action::Stranded { .. })
        })
    }

    /// Counts each building's people inside (`Building::inside`: a busy hut smokes).
    pub(crate) fn count_inside(&mut self) {
        for k in 0..self.buildings.len() {
            let id = self.buildings[k].id;
            self.buildings[k].inside = self.people_inside(id).min(u8::MAX as usize) as u8;
        }
    }

    /// People inside the building `building` plus those walking to its door to go in.
    fn taken_places(&self, building: BuildingId) -> usize {
        let coming = self
            .units
            .iter()
            .filter(|u| u.is_alive() && u.inside.is_none() && u.heading_into() == Some(building))
            .count();
        self.people_inside(building) + coming
    }

    /// A built hut with room left once those coming in are counted.
    fn hut_with_room(&self, k: usize) -> bool {
        let b = &self.buildings[k];
        matches!(b.kind, BuildingKind::Hut { .. })
            && b.stage() == Stage::Built
            && self.taken_places(b.id) < b.kind.capacity() as usize
    }

    /// The door pull (`DOOR_PULL`, huts-and-training.md rule 3), every tribe while auto-housing is on: each built
    /// hut with room scans `DOOR_PULL_CELLS` round the cell one cell out from its door and sends the first brave of
    /// its tribe there, out in the open, genuinely idle (`Unit::idle_ticks`, standing still) more than
    /// `DOOR_PULL_IDLE` turns, in by the door. One per hut per scan; in a cell, the lowest index first.
    pub(crate) fn tend_hut_doors(&mut self, now: Tick) {
        if !self.auto_housing || !DOOR_PULL.fires(now, 0) {
            return;
        }
        let size = self.terrain.size() as i32;
        for k in 0..self.buildings.len() {
            let b = &self.buildings[k];
            let Some(tribe) = b.owner.tribe() else {
                continue;
            };
            if !self.hut_with_room(k) {
                continue;
            }
            let (dx, dz) = b.local_door();
            let (px, pz) = b.local_point((dx, dz - DOOR_PULL_OUT));
            let centre = (crate::unit::cell_of(px), crate::unit::cell_of(pz));
            let (id, door) = (b.id, b.door());
            let pulled = DOOR_PULL_CELLS.iter().find_map(|(dx, dz)| {
                let cell = (
                    (centre.0 + dx).rem_euclid(size),
                    (centre.1 + dz).rem_euclid(size),
                );
                self.units.iter().position(|u| {
                    u.kind == UnitKind::Brave
                        && u.owner.tribe() == Some(tribe)
                        && u.is_alive()
                        && u.in_the_open()
                        && u.idle_ticks() > DOOR_PULL_IDLE
                        && u.cell() == cell
                })
            });
            if let Some(i) = pulled {
                self.units[i].go_enter(id, door);
            }
        }
    }

    /// Those ordered away from a building whose door another one has walled shut (a level's layout, two plans placed
    /// before either had a door) are put down on the nearest open cell outside and walk on from there `[ours]`.
    /// Every turn: a walk that finds no way soon trades its target for the nearest place in reach.
    pub(crate) fn free_the_walled_in(&mut self) {
        for i in 0..self.units.len() {
            let u = &self.units[i];
            let (Some(inside), None, true) = (u.inside, u.work, u.is_alive()) else {
                continue;
            };
            let (Action::Walking { to } | Action::Stranded { to }) = u.action else {
                continue;
            };
            let door = (
                crate::unit::cell_of(inside.door.0),
                crate::unit::cell_of(inside.door.1),
            );
            let shut = |c| self.walls.at(c).is_some_and(|b| b != inside.building);
            if !shut(door) {
                continue;
            }
            let size = self.terrain.size() as i32;
            let r = WALLED_IN_REACH;
            let out = (-r..=r)
                .flat_map(|dz| (-r..=r).map(move |dx| (dx, dz)))
                .map(|(dx, dz)| {
                    let cell = (
                        (door.0 + dx).rem_euclid(size),
                        (door.1 + dz).rem_euclid(size),
                    );
                    (dx * dx + dz * dz, cell)
                })
                .filter(|&(_, c)| {
                    self.walls.at(c).is_none() && !crate::unit::is_sea(&self.terrain, c)
                })
                .min();
            let Some((_, cell)) = out else { continue };
            let middle = |c: i32| (c * 512 + 256) as u16;
            let u = &mut self.units[i];
            u.inside = None;
            (u.x, u.z) = (middle(cell.0), middle(cell.1));
            u.start(Order::MoveTo { x: to.0, z: to.1 });
        }
    }

    /// A computer tribe's own auto-housing (huts-and-training.md rule 3; rev/buildings.md "Repairs: who rebuilds a
    /// damaged building"): on the turns its idle brave looks for a plan (`joins_now`) and has joined none, it walks
    /// into the first of its tribe's built huts with room (creation order, not the nearest) within
    /// `HOUSE_CELLS_COMPUTER`, whatever `auto_housing` says. A human tribe's brave never searches: only the door pull
    /// (`tend_hut_doors`) houses it.
    /// Run after `tend_auto_work`, so a brave that just joined a plan is busy and stays on it.
    pub(crate) fn tend_auto_housing(&mut self) {
        let size = self.terrain.size() as i64;
        for i in 0..self.units.len() {
            let u = &self.units[i];
            let ready = u.kind == UnitKind::Brave
                && u.is_alive()
                && u.in_the_open()
                && !u.busy()
                && joins_now(u.idle_ticks() as u32);
            if !ready {
                continue;
            }
            let Some(owner) = u.owner.tribe().filter(|t| self.ai_index(*t).is_some()) else {
                continue;
            };
            let cell = u.cell();
            let gap = |a: i32, b: i32| {
                let d = (a as i64 - b as i64).rem_euclid(size);
                d.min(size - d)
            };
            let home = (0..self.buildings.len())
                .filter(|&k| {
                    self.buildings[k].owner.tribe() == Some(owner) && self.hut_with_room(k)
                })
                .map(|k| &self.buildings[k])
                .find(|b| {
                    let (bx, bz) = (crate::unit::cell_of(b.x), crate::unit::cell_of(b.z));
                    let (dx, dz) = (gap(cell.0, bx), gap(cell.1, bz));
                    dx * dx + dz * dz <= HOUSE_CELLS_COMPUTER * HOUSE_CELLS_COMPUTER
                })
                .map(|b| (b.id, b.door()));
            if let Some((building, door)) = home {
                self.units[i].go_enter(building, door);
            }
        }
    }

    /// Idle braves take a plan by themselves (rev/buildings.md "Repairs: who rebuilds a damaged building"): a brave
    /// out in the open, idle `JOIN_IDLE` turns (then every `JOIN_RETRY`), joins the first site of its tribe in
    /// creation order that is not built (a plan, a building under construction or damaged; ours also one being
    /// dismantled), whose roster is below its kind's idle cap (`max_joiners`) and that lies within `JOIN_CELLS`
    /// (squared whole-cell distance; a computer tribe's `JOIN_CELLS_COMPUTER`), assigned as `Order::Build` would.
    /// Run before `tend_auto_housing`: a computer brave houses itself only when it joined nothing.
    pub(crate) fn tend_auto_work(&mut self) {
        if !self.auto_work {
            return;
        }
        self.tend_join_sweep();
        let size = self.terrain.size() as i64;
        for i in 0..self.units.len() {
            let u = &self.units[i];
            let ready = u.kind == UnitKind::Brave
                && u.is_alive()
                && u.in_the_open()
                && !u.busy()
                && joins_now(u.idle_ticks() as u32);
            if !ready {
                continue;
            }
            let Some(owner) = u.owner.tribe() else {
                continue;
            };
            let reach = if self.ai_index(owner).is_some() {
                JOIN_CELLS_COMPUTER
            } else {
                JOIN_CELLS
            };
            let cell = u.cell();
            let gap = |a: i32, b: i32| {
                let d = (a as i64 - b as i64).rem_euclid(size);
                d.min(size - d)
            };
            let site = self
                .buildings
                .iter()
                .filter(|b| b.owner == owner && b.stage() != Stage::Built)
                .find(|b| {
                    let (bx, bz) = (crate::unit::cell_of(b.x), crate::unit::cell_of(b.z));
                    let (dx, dz) = (gap(cell.0, bx), gap(cell.1, bz));
                    dx * dx + dz * dz <= reach * reach
                        && self.workers(b.id).count() < b.kind.max_joiners() as usize
                })
                .map(|b| (b.x, b.z));
            if let Some(corner) = site {
                self.assign(i, corner);
            }
        }
    }

    /// A computer tribe's slow sweep (`sweeps_now`): its brave joins the first site of its tribe with fewer hands than
    /// a quarter of its roster cap, however far. Only a brave free to go [ours: the original's order goes to a busy
    /// one too].
    fn tend_join_sweep(&mut self) {
        for i in 0..self.units.len() {
            let u = &self.units[i];
            let ready = u.kind == UnitKind::Brave
                && u.truly_idle()
                && u.post().is_none()
                && u.in_the_open()
                && sweeps_now(self.now, u.id);
            let Some(owner) = u
                .owner
                .tribe()
                .filter(|t| ready && self.ai_index(*t).is_some())
            else {
                continue;
            };
            let site = self
                .buildings
                .iter()
                .filter(|b| b.owner == owner && b.stage() != Stage::Built)
                .find(|b| self.workers(b.id).count() < b.kind.max_braves() as usize / 4)
                .map(|b| (b.x, b.z));
            if let Some(corner) = site {
                self.assign(i, corner);
            }
        }
    }
}

/// Who may go inside a building of `building`'s kind: anyone of the tribe, the shaman included (rev/buildings.md:
/// a shaman inside a building or a drum tower), never a wildman nor an angel; only braves crew a vehicle hut; the
/// shaman never into a training building [ours: she would be trained into its kind there].
pub(crate) fn may_enter(unit: UnitKind, building: BuildingKind) -> bool {
    match unit {
        UnitKind::Wildman | UnitKind::AngelOfDeath => false,
        _ if crate::vehicle::VehicleKind::made_by(building).is_some() => unit == UnitKind::Brave,
        UnitKind::Shaman => crate::training::trains(building).is_none(),
        _ => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::building::{Building, BuildingKind};
    use crate::tribes::Owner;

    fn corner(dx: i32, dz: i32) -> (u16, u16) {
        (((64 + dx) * 512) as u16, ((64 + dz) * 512) as u16)
    }

    /// A small, flat, self-contained map (no shaman, no sandbox fixtures) for `tend_auto_work`: it only
    /// needs one building and one brave, placed exactly where the test wants them, free of any
    /// incidental interaction with a shared sandbox's own showcase sites or free braves.
    fn bare() -> GameMap {
        let mut terrain = crate::terrain::Heightmap::new(64);
        for z in 0..64 {
            for x in 0..64 {
                terrain.set(x, z, 64);
            }
        }
        GameMap::bare("auto-work-test", terrain, Vec::new())
    }

    fn braves(map: &GameMap, n: usize) -> Vec<UnitId> {
        map.units
            .iter()
            .filter(|u| u.kind == UnitKind::Brave && u.campfire().is_none() && u.inside.is_none())
            .take(n)
            .map(|u| u.id)
            .collect()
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
    fn followers_rest_in_a_hut_up_to_its_room() {
        let mut map = GameMap::sandbox_buildings();
        let hut = map
            .buildings
            .iter()
            .position(|b| {
                b.owner == Owner::Tribe(TribeId::Blue)
                    && b.kind == BuildingKind::Hut { size: 1 }
                    && b.stage() == Stage::Built
                    && b.inside == 0
            })
            .unwrap();
        let id = map.buildings[hut].id;
        let units = braves(&map, 5);
        for c in map.enter_orders(TribeId::Blue, &units, hut) {
            map.apply(&c);
        }
        run_until(&mut map, 600, |m| {
            m.units
                .iter()
                .filter(|u| units.contains(&u.id))
                .all(|u| u.action == Action::Idle)
        })
        .expect("arrived");
        assert_eq!(map.people_inside(id), 3, "a small hut holds 3");
        assert_eq!(map.buildings[hut].inside, 3);
        let walled = map.buildings[hut].walled_cells(128);
        let outside = map
            .units
            .iter()
            .filter(|u| units.contains(&u.id) && u.inside.is_none())
            .count();
        assert_eq!(outside, 2, "the others wait at the door");
        let resting = map
            .units
            .iter()
            .find(|u| u.inside.is_some_and(|i| i.building == id))
            .unwrap()
            .id;
        assert!(walled.contains(&map.unit(resting).unwrap().cell()));
        map.apply(&Command::OrderUnit {
            player: TribeId::Blue,
            unit: resting,
            order: Order::MoveTo {
                x: corner(20, 10).0,
                z: corner(20, 10).1,
            },
        });
        map.tick();
        assert_eq!(map.buildings[hut].inside, 2, "leaving");
    }

    #[test]
    fn eject_sends_out_the_lowest_id_occupant_and_leaves_the_rest() {
        let mut map = GameMap::sandbox_buildings();
        let hut = map
            .buildings
            .iter()
            .position(|b| {
                b.owner == Owner::Tribe(TribeId::Blue)
                    && b.kind == BuildingKind::Hut { size: 1 }
                    && b.stage() == Stage::Built
                    && b.inside == 0
            })
            .unwrap();
        let id = map.buildings[hut].id;
        let units = braves(&map, 3);
        for c in map.enter_orders(TribeId::Blue, &units, hut) {
            map.apply(&c);
        }
        run_until(&mut map, 600, |m| m.people_inside(id) == 3).expect("all 3 in");
        let lowest = *units.iter().min().unwrap();
        map.apply(&Command::Eject {
            player: TribeId::Blue,
            building: id,
        });
        assert!(
            matches!(map.unit(lowest).unwrap().action, Action::Walking { .. }),
            "sent out by the door at once"
        );
        run_until(&mut map, 600, |m| m.unit(lowest).unwrap().inside.is_none())
            .expect("out the door");
        assert_eq!(map.people_inside(id), 2, "walked all the way out");
        run_until(&mut map, 600, |m| {
            m.unit(lowest).unwrap().action == Action::Idle
        })
        .expect("settles outside");
        for &u in &units {
            if u != lowest {
                assert_eq!(
                    map.unit(u).unwrap().inside,
                    Some(Inside {
                        building: id,
                        door: map.buildings[hut].door()
                    }),
                    "{u:?} stays"
                );
            }
        }
    }

    #[test]
    fn eject_is_a_no_op_without_one_of_the_players_own_inside() {
        let mut map = GameMap::sandbox_buildings();
        let hut = map
            .buildings
            .iter()
            .position(|b| {
                b.owner == Owner::Tribe(TribeId::Blue)
                    && b.kind == BuildingKind::Hut { size: 1 }
                    && b.stage() == Stage::Built
                    && b.inside == 0
            })
            .unwrap();
        let id = map.buildings[hut].id;
        map.apply(&Command::Eject {
            player: TribeId::Blue,
            building: id,
        });
        assert_eq!(map.people_inside(id), 0, "empty: nothing to eject");
        map.apply(&Command::Eject {
            player: TribeId::Red,
            building: id,
        });
        assert_eq!(map.people_inside(id), 0, "not their building either way");
    }

    /// A built small hut of blue's at (20, 20) cells, auto-work off so no plan pulls braves away.
    fn one_hut() -> (GameMap, BuildingId, (u16, u16)) {
        let mut map = bare();
        map.auto_work = false;
        let hut = map.add_building(Building::new(
            BuildingKind::Hut { size: 1 },
            TribeId::Blue,
            20 * 512,
            20 * 512,
            0,
        ));
        let door = map.building(hut).unwrap().door();
        (map, hut, door)
    }

    #[test]
    fn a_brave_idle_by_a_huts_door_is_pulled_in_on_a_scan_past_16_idle_turns() {
        let (mut map, hut, door) = one_hut();
        let brave = map.spawn(TribeId::Blue, UnitKind::Brave, door).id;
        let ordered = |m: &GameMap| {
            let u = m.unit(brave).unwrap();
            u.heading_into() == Some(hut) || u.inside.is_some()
        };
        let mut first = None;
        for turn in 1..=40 {
            map.tick();
            if first.is_none() && ordered(&map) {
                first = Some(turn);
            }
        }
        let turn = first.expect("pulled in by the door");
        assert!(
            (17..=33).contains(&turn),
            "the first scan after 16 idle turns, measured 17 to 33: {turn}"
        );
        run_until(&mut map, 300, |m| m.people_inside(hut) == 1).expect("went in");
    }

    #[test]
    fn one_brave_a_scan_and_none_past_its_room() {
        let (mut map, hut, door) = one_hut();
        let braves: Vec<UnitId> = (0..5)
            .map(|_| map.spawn(TribeId::Blue, UnitKind::Brave, door).id)
            .collect();
        for _ in 0..32 {
            map.tick();
        }
        let taken = |m: &GameMap| {
            braves
                .iter()
                .filter(|b| {
                    let u = m.unit(**b).unwrap();
                    u.heading_into() == Some(hut) || u.inside.is_some()
                })
                .count()
        };
        assert_eq!(taken(&map), 1, "one per hut per scan");
        for _ in 0..600 {
            map.tick();
        }
        assert_eq!(map.people_inside(hut), 3, "a small hut holds 3");
        assert_eq!(taken(&map), 3);
    }

    #[test]
    fn a_human_brave_idle_away_from_the_door_is_never_housed() {
        let (mut map, _, _) = one_hut();
        let brave = map
            .spawn(TribeId::Blue, UnitKind::Brave, (26 * 512, 20 * 512))
            .id;
        for _ in 0..3000 {
            map.tick();
        }
        assert!(map.unit(brave).unwrap().inside.is_none());
    }

    #[test]
    fn a_computer_brave_houses_itself_in_its_first_hut_with_room_within_16_cells() {
        let (mut map, hut, _) = one_hut();
        map.ai.push(crate::ai::NativeAi::new(TribeId::Blue));
        let brave = map
            .spawn(TribeId::Blue, UnitKind::Brave, (30 * 512, 20 * 512))
            .id;
        for _ in 0..(JOIN_IDLE - 1) {
            map.tick();
        }
        assert!(
            map.unit(brave).unwrap().heading_into().is_none(),
            "not before 256 idle turns"
        );
        run_until(&mut map, 600, |m| {
            m.unit(brave)
                .unwrap()
                .inside
                .is_some_and(|i| i.building == hut)
        })
        .expect("walked over and went in");
    }

    #[test]
    fn a_computer_brave_still_houses_itself_with_auto_housing_off() {
        let (mut map, hut, _) = one_hut();
        map.ai.push(crate::ai::NativeAi::new(TribeId::Blue));
        map.auto_housing = false;
        let brave = map
            .spawn(TribeId::Blue, UnitKind::Brave, (30 * 512, 20 * 512))
            .id;
        run_until(&mut map, 900, |m| {
            m.unit(brave)
                .unwrap()
                .inside
                .is_some_and(|i| i.building == hut)
        })
        .expect("its own search does not read the switch");
    }

    #[test]
    fn with_auto_housing_off_a_huts_door_pulls_nobody_in() {
        let mut map = GameMap::sandbox_buildings();
        let hut = map
            .buildings
            .iter()
            .position(|b| {
                b.owner == Owner::Tribe(TribeId::Blue)
                    && b.kind == BuildingKind::Hut { size: 1 }
                    && b.stage() == Stage::Built
                    && (b.inside as usize) < b.kind.capacity() as usize
            })
            .unwrap();
        let brave = map
            .spawn(TribeId::Blue, UnitKind::Brave, map.buildings[hut].door())
            .id;
        map.auto_housing = false;
        map.auto_work = false;
        for _ in 0..600 {
            map.tick();
        }
        let u = map.unit(brave).unwrap();
        assert!(
            u.inside.is_none() && u.work.is_none(),
            "neither housed nor put to work on its own"
        );
    }

    #[test]
    fn a_brave_still_assigned_to_a_task_never_auto_houses() {
        let mut map = GameMap::sandbox_buildings();
        let hut = map
            .buildings
            .iter()
            .position(|b| {
                b.owner == Owner::Tribe(TribeId::Blue)
                    && b.kind == BuildingKind::Hut { size: 1 }
                    && b.stage() == Stage::Built
                    && (b.inside as usize) < b.kind.capacity() as usize
            })
            .unwrap();
        let door = map.buildings[hut].door();
        let brave = map.spawn(TribeId::Blue, UnitKind::Brave, door).id;
        let site = map
            .buildings
            .iter()
            .find(|b| {
                b.owner == Owner::Tribe(TribeId::Blue)
                    && matches!(b.stage(), Stage::UnderConstruction { .. })
            })
            .unwrap()
            .id;
        // Standing idle right now (between two steps of its own task), but still assigned: `busy()` must
        // still hold off auto-housing, not just the moment-to-moment `Action::Idle` check.
        let k = map.unit_index(brave).unwrap();
        map.units[k].work = Some(site);
        for _ in 0..600 {
            map.tick();
        }
        assert!(
            map.unit(brave).unwrap().inside.is_none(),
            "still assigned to a task: never auto-houses"
        );
    }

    #[test]
    fn no_hut_close_enough_or_with_room_just_leaves_it_waiting() {
        let (mut map, _, _) = one_hut();
        map.ai.push(crate::ai::NativeAi::new(TribeId::Blue));
        let brave = map
            .spawn(TribeId::Blue, UnitKind::Brave, (40 * 512, 20 * 512))
            .id;
        for _ in 0..(JOIN_IDLE as usize * 3) {
            map.tick();
        }
        assert!(
            map.unit(brave).unwrap().inside.is_none(),
            "a computer brave with no hut within 16 cells: stays put"
        );
    }

    #[test]
    fn an_idle_brave_near_a_fresh_plan_joins_it_and_flattens_it() {
        let mut map = bare();
        let site = Building::site(
            BuildingKind::Hut { size: 1 },
            TribeId::Blue,
            20 * 512,
            20 * 512,
            0,
        );
        let id = map.add_building(site);
        map.wood
            .push(crate::wood::WoodPiece::new(24 * 512, 23 * 512));
        let brave = map
            .spawn(TribeId::Blue, UnitKind::Brave, (22 * 512, 20 * 512))
            .id;
        for _ in 0..(JOIN_IDLE - 1) {
            map.tick();
        }
        assert_eq!(
            map.unit(brave).unwrap().work,
            None,
            "not yet: still waiting out the delay"
        );
        run_until(&mut map, 600, |m| m.unit(brave).unwrap().work == Some(id))
            .expect("joined the site on its own");
        run_until(&mut map, 3000, |m| {
            m.buildings
                .iter()
                .find(|b| b.id == id)
                .is_some_and(|b| b.flat)
        })
        .expect("flattened it");
    }

    #[test]
    fn an_idle_brave_near_a_building_being_dismantled_joins_that_work() {
        let mut map = bare();
        let mut dismantling = Building::new(
            BuildingKind::Hut { size: 1 },
            TribeId::Blue,
            20 * 512,
            20 * 512,
            0,
        );
        dismantling.dismantling = true;
        let id = map.add_building(dismantling);
        let brave = map
            .spawn(TribeId::Blue, UnitKind::Brave, (22 * 512, 20 * 512))
            .id;
        run_until(&mut map, JOIN_IDLE as usize + 600, |m| {
            m.unit(brave).unwrap().work == Some(id)
        })
        .expect("joined the dismantling work on its own");
        run_until(&mut map, 3000, |m| m.building(id).is_none())
            .expect("took it apart, piece by piece");
    }

    #[test]
    fn a_brave_resting_in_a_hut_never_leaves_it_for_a_nearby_site() {
        let mut map = bare();
        let hut = map.add_building(Building::new(
            BuildingKind::Hut { size: 1 },
            TribeId::Blue,
            20 * 512,
            20 * 512,
            0,
        ));
        let site = map.add_building(Building::site(
            BuildingKind::Hut { size: 1 },
            TribeId::Blue,
            23 * 512,
            20 * 512,
            0,
        ));
        let door = map.building(hut).unwrap().door();
        let brave = map.spawn(TribeId::Blue, UnitKind::Brave, door).id;
        let k = map.unit_index(brave).unwrap();
        map.units[k].go_enter(hut, door);
        run_until(&mut map, 600, |m| m.people_inside(hut) == 1).expect("went in");
        for _ in 0..400 {
            map.tick();
        }
        assert_eq!(
            map.unit(brave).unwrap().work,
            None,
            "resting inside: never joins {site:?}"
        );
        assert_eq!(map.people_inside(hut), 1);
    }

    #[test]
    fn joining_at_256_idle_turns_then_every_128() {
        assert!(!joins_now(255) && joins_now(256) && !joins_now(300) && joins_now(384));
    }

    #[test]
    fn idle_braves_join_the_first_plan_up_to_its_idle_cap() {
        let mut map = bare();
        let first = map.add_building(Building::site(
            BuildingKind::Hut { size: 1 },
            TribeId::Blue,
            30 * 512,
            20 * 512,
            0,
        ));
        let nearer = map.add_building(Building::site(
            BuildingKind::Hut { size: 1 },
            TribeId::Blue,
            20 * 512,
            24 * 512,
            0,
        ));
        for k in 0..6 {
            map.spawn(TribeId::Blue, UnitKind::Brave, ((18 + k) * 512, 20 * 512));
        }
        run_until(&mut map, JOIN_IDLE as usize + 50, |m| {
            m.workers(first).count() > 0
        })
        .expect("joined");
        assert_eq!(
            map.workers(first).count(),
            4,
            "the first plan, up to its idle cap"
        );
        assert_eq!(map.workers(nearer).count(), 2, "the rest the next one");
    }

    #[test]
    fn a_computer_s_brave_joins_a_far_site_short_of_hands_on_its_slow_sweep() {
        let mut map = bare();
        map.auto_housing = false;
        map.ai.push(crate::ai::NativeAi::new(TribeId::Blue));
        let hut = map.add_building(Building::site(
            BuildingKind::Hut { size: 1 },
            TribeId::Blue,
            60 * 512,
            60 * 512,
            0,
        ));
        let braves: Vec<_> = (0..2)
            .map(|k| {
                map.spawn(TribeId::Blue, UnitKind::Brave, ((20 + k) * 512, 20 * 512))
                    .id
            })
            .collect();
        let at = |id: crate::unit::UnitId| JOIN_SWEEP + 1 + id.raw() % JOIN_SWEEP_SPREAD;
        map.now = crate::time::Tick::from_wire(at(braves[0]) - 1);
        map.tend_auto_work();
        assert_eq!(map.workers(hut).count(), 0, "not its turn yet");
        for id in braves {
            map.now = crate::time::Tick::from_wire(at(id));
            map.tend_auto_work();
        }
        assert_eq!(map.workers(hut).count(), 1, "a quarter of 6: one is enough");
    }

    #[test]
    fn a_plan_farther_than_16_cells_is_not_joined() {
        let mut map = bare();
        let far = map.add_building(Building::site(
            BuildingKind::Hut { size: 1 },
            TribeId::Blue,
            40 * 512,
            20 * 512,
            0,
        ));
        map.spawn(TribeId::Blue, UnitKind::Brave, (20 * 512, 20 * 512));
        for _ in 0..(JOIN_IDLE + 10) {
            map.tick();
        }
        assert_eq!(map.workers(far).count(), 0);
    }

    #[test]
    fn a_drum_tower_holds_one() {
        let mut map = GameMap::sandbox_buildings();
        let tower = map
            .buildings
            .iter()
            .position(|b| {
                b.owner == Owner::Tribe(TribeId::Blue)
                    && b.kind == BuildingKind::DrumTower
                    && b.stage() == Stage::Built
                    && b.inside == 0
            })
            .unwrap();
        let units = braves(&map, 2);
        assert_eq!(
            map.shelter_at(TribeId::Blue, map.buildings[tower].centre()),
            Some(tower)
        );
        for c in map.enter_orders(TribeId::Blue, &units, tower) {
            map.apply(&c);
        }
        run_until(&mut map, 800, |m| {
            m.units
                .iter()
                .filter(|u| units.contains(&u.id))
                .all(|u| u.action == Action::Idle)
        })
        .expect("arrived");
        assert_eq!(map.buildings[tower].inside, 1);
    }

    fn shaman(map: &GameMap) -> UnitId {
        map.shaman_of(TribeId::Blue).unwrap().id
    }

    fn free_tower(map: &GameMap) -> usize {
        map.buildings
            .iter()
            .position(|b| {
                b.owner == Owner::Tribe(TribeId::Blue)
                    && b.kind == BuildingKind::DrumTower
                    && b.stage() == Stage::Built
                    && b.inside == 0
            })
            .unwrap()
    }

    fn send_in(map: &mut GameMap, units: &[UnitId], building: usize) {
        for c in map.enter_orders(TribeId::Blue, units, building) {
            map.apply(&c);
        }
    }

    #[test]
    fn the_shaman_goes_into_a_drum_tower_and_pushes_its_occupant_out() {
        let mut map = GameMap::sandbox_buildings();
        let tower = free_tower(&map);
        let id = map.buildings[tower].id;
        let brave = braves(&map, 1);
        send_in(&mut map, &brave, tower);
        run_until(&mut map, 800, |m| m.people_inside(id) == 1).expect("the brave is in");
        let her = shaman(&map);
        send_in(&mut map, &[her], tower);
        run_until(&mut map, 1500, |m| {
            m.unit(her)
                .unwrap()
                .inside
                .is_some_and(|i| i.building == id)
                && m.people_inside(id) == 1
        })
        .expect("she is in, alone");
        assert!(
            map.units_inside(id).all(|u| u.id != brave[0]),
            "the brave made room"
        );
    }

    #[test]
    fn the_shaman_never_goes_into_a_training_building_nor_a_wildman_anywhere() {
        assert!(
            may_enter(UnitKind::Shaman, BuildingKind::DrumTower)
                && may_enter(UnitKind::Shaman, BuildingKind::Hut { size: 2 })
        );
        assert!(
            !may_enter(UnitKind::Shaman, BuildingKind::WarriorTraining)
                && !may_enter(UnitKind::Shaman, BuildingKind::BoatHut)
        );
        assert!(
            !may_enter(UnitKind::Wildman, BuildingKind::Hut { size: 1 })
                && !may_enter(UnitKind::AngelOfDeath, BuildingKind::DrumTower)
        );
        assert!(
            may_enter(UnitKind::Warrior, BuildingKind::DrumTower)
                && !may_enter(UnitKind::Warrior, BuildingKind::AirshipHut)
        );
    }

    #[test]
    fn a_teleport_takes_the_shaman_out_of_her_tower() {
        let mut map = GameMap::sandbox_buildings();
        let tower = free_tower(&map);
        let id = map.buildings[tower].id;
        let her = shaman(&map);
        send_in(&mut map, &[her], tower);
        run_until(&mut map, 1500, |m| m.people_inside(id) == 1).expect("she is in");
        let at = map.unit(her).map(|u| (u.x, u.z + 4 * 512)).unwrap();
        let _ = map.give(TribeId::Blue, crate::building::Reward::Teleport { to: at });
        map.tick();
        assert_eq!(map.unit(her).unwrap().inside, None);
        assert_eq!(
            (map.people_inside(id), map.buildings[tower].inside),
            (0, 0),
            "the tower is free again"
        );
    }
}
