//! Attacking a building (docs/specs/combat.md "Attacking a building"): the attacker walks in by the door to its
//! middle, pulls its people out one at a time to fight them by the door, then wears it down from inside; the building
//! loses a piece of wood each time its wear reaches its limit.

use crate::angle;
use crate::building::{Building, BuildingId, BuildingKind};
use crate::challenge::{Approach, Challenge, Role};
use crate::event::WorldEvent;
use crate::map::GameMap;
use crate::terrain::DirtyRect;
use crate::time::{Countdown, Every, Ticks};
use crate::unit::{Action, Target, UnitId, isqrt, torus_delta};

/// Hacking without damage in the middle before pulling one of its people out ("Attacking a building" step 37
/// [exe]).
pub const HACK_AT_DOOR: Ticks = Ticks::new(16);
/// A round of hacking: the first plus a draw below the second ("Attacking a building" [exe]).
pub const HACK_TICKS: (u32, u32) = (8, 16);
/// A prison is hacked at, for good, from a point this far from its centre, pushed out of its walls in steps of
/// `PRISON_STEP` ("Attacking a building" steps 52/53 [exe]).
pub const PRISON_REACH: i32 = 360;
pub const PRISON_STEP: i32 = 32;
/// Draws for a spot clear of other buildings' walls before the attacker settles for the middle.
const WANDER_TRIES: u32 = 8;
/// An attacker this close to where it was going has arrived.
pub const ARRIVED: i32 = 32;
/// At the door, per axis ("Attacking a building" step 30 [exe]).
pub const AT_DOOR: i32 = 56;
/// How long each of the two walks may take, to the door and in to the middle, before it looks for a target again
/// (steps 30 and 31 [exe]).
pub const WALK_TURNS: Ticks = Ticks::new(64);
/// In the middle, per axis (step 31 [exe]).
pub const IN_MIDDLE: i32 = 112;

/// Between rounds the attacker walks to a point this far from the building's middle, inside its walls (the building
/// type's `+0x22`, "Attacking a building" step 23 [exe]).
pub fn hack_reach(kind: BuildingKind) -> i32 {
    match kind {
        BuildingKind::DrumTower | BuildingKind::WallPiece | BuildingKind::GuardPost => 32,
        BuildingKind::Temple
        | BuildingKind::SpyTraining
        | BuildingKind::WarriorTraining
        | BuildingKind::FirewarriorTraining
        | BuildingKind::Reconversion => 512,
        BuildingKind::Prison => PRISON_REACH,
        BuildingKind::Hut { .. }
        | BuildingKind::Gate
        | BuildingKind::BoatHut
        | BuildingKind::AirshipHut
        | BuildingKind::Vault
        | BuildingKind::Other(_) => 256,
    }
}
/// Each blow shakes the building for this many turns ("Attacking a building" [exe]).
pub const SHAKE_TICKS: u16 = 6;
/// Wear fades by one on this rhythm ("Attacking a building" [exe]).
pub const WEAR_DECAY: Every = Every::new(4);
/// After a piece of wood is lost to wear, nobody repairs the building for this long (constant.dat value).
pub const REPAIR_DELAY: Ticks = Ticks::new(1200);

/// Where `prison` is attacked from, for good: `PRISON_REACH` from its centre towards `towards` (an offset from it),
/// pushed out of its walls (the cells it stands on) in `PRISON_STEP` steps ("Attacking a building" steps 52/53 [exe]).
pub fn prison_spot(prison: &Building, towards: (i32, i32)) -> (u16, u16) {
    let centre = prison.centre();
    let (dx, dz) = towards;
    let d = isqrt((dx * dx + dz * dz) as u32).max(1) as i32;
    (0..64)
        .map(|k| {
            let r = PRISON_REACH + k * PRISON_STEP;
            (
                centre.0.wrapping_add((dx * r / d) as u16),
                centre.1.wrapping_add((dz * r / d) as u16),
            )
        })
        .find(|&p| {
            let cell = (crate::unit::cell_of(p.0), crate::unit::cell_of(p.1));
            !prison.covers(crate::slots::cell_centre(cell), 0)
        })
        .unwrap_or_else(|| prison.door())
}

/// The side of a prison attacker `id` hacks it from, an offset from its centre: drawn at random in the original, from
/// its id here, so that it stays the same all along the way [ours].
fn prison_side(id: UnitId) -> (i32, i32) {
    let turn = (id.raw().wrapping_mul(2_654_435_761) >> 16) % angle::TURN;
    angle::rotate((PRISON_REACH, 0), turn)
}

/// Whether `u` has come to `to`.
fn arrived(u: &crate::unit::Unit, to: (u16, u16)) -> bool {
    arrived_within(u, to, ARRIVED)
}

/// Whether `u` is within `reach` of `to` on both axes.
fn arrived_within(u: &crate::unit::Unit, to: (u16, u16), reach: i32) -> bool {
    torus_delta(u.x, to.0).abs() <= reach && torus_delta(u.z, to.1).abs() <= reach
}

/// The wear a building takes before it loses a piece of wood, None when it never does ("Attacking a building"
/// [exe]).
pub fn wear_limit(kind: BuildingKind) -> Option<u16> {
    match kind {
        BuildingKind::Vault => None,
        BuildingKind::WallPiece | BuildingKind::Gate => Some(16_000),
        BuildingKind::Prison => Some(22_000),
        _ => Some(2000),
    }
}

/// A building at this build stage or later throws its people out when it loses a piece of wood ("Burning, flooding,
/// attacks and moving ground" [exe]).
pub const THROWS_OUT_FROM: u8 = 3;
/// One of the people inside is pulled out at most once in this long, whoever attacks (same section [exe]).
pub const PULL_EVERY: Ticks = Ticks::new(32);

/// What a turn of wear does to a building.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Wear {
    Nothing,
    /// A piece of wood lost; `destroyed` when it was the last, `throws_out` when its people do not stay.
    Hit {
        destroyed: bool,
        throws_out: bool,
    },
}

impl Building {
    /// Whether losing a piece of wood now throws its people out.
    pub fn throws_out(&self) -> bool {
        self.build_stage() >= THROWS_OUT_FROM
    }

    /// `amount` of wear from an attacker; it shakes.
    pub fn wear_down(&mut self, amount: u16) {
        self.wear = self.wear.saturating_add(amount);
        self.shaking = SHAKE_TICKS;
    }

    /// One turn of its wear at turn `now`: it fades, and at its limit costs a piece of wood. Its shaking and repair
    /// delay count down.
    pub fn tend_wear(&mut self, now: crate::time::Tick) -> Wear {
        self.shaking = self.shaking.saturating_sub(1);
        if let Some(delay) = self.repair_delay.as_mut()
            && delay.tick()
        {
            self.repair_delay = None;
        }
        if WEAR_DECAY.fires(now, 0) {
            self.wear = self.wear.saturating_sub(1);
        }
        let Some(limit) = wear_limit(self.kind).filter(|&l| self.wear >= l) else {
            return Wear::Nothing;
        };
        self.wear -= limit;
        self.repair_delay = Some(Countdown::new(REPAIR_DELAY));
        let throws_out = self.throws_out();
        Wear::Hit {
            destroyed: self.lose_a_piece(),
            throws_out,
        }
    }
}

impl GameMap {
    /// `amount` of wear on `building` (`Building::wear_down`).
    pub(crate) fn wear(&mut self, building: BuildingId, amount: u16) {
        if let Some(i) = self.building_index(building) {
            self.buildings[i].wear_down(amount);
        }
    }

    /// Every building's wear for this turn: lost wood with damage smoke, the people of one nearly or wholly finished
    /// thrown out, a building with no wood left destroyed.
    pub(crate) fn tend_building_wear(&mut self) -> Vec<DirtyRect> {
        let now = self.now;
        let hits: Vec<(BuildingId, bool, bool)> = self
            .buildings
            .iter_mut()
            .filter_map(|b| match b.tend_wear(now) {
                Wear::Hit {
                    destroyed,
                    throws_out,
                } => Some((b.id, destroyed, throws_out)),
                Wear::Nothing => None,
            })
            .collect();
        let (mut events, mut dirty) = (Vec::new(), Vec::new());
        for (id, destroyed, throws_out) in hits {
            let Some(i) = self.building_index(id) else {
                continue;
            };
            let b = &self.buildings[i];
            events.push(WorldEvent::SpawnEffect(crate::smoke::damage(
                b.owner,
                b.centre(),
            )));
            if destroyed {
                events.extend(self.throw_out(id));
                dirty.extend(self.burn_down(id));
            } else if throws_out {
                events.extend(self.throw_out(id));
            }
        }
        dirty.extend(self.apply_events(events));
        dirty
    }

    /// The attackers of buildings: at the door, walking in to the middle, pulling people out, hacking round it.
    pub(crate) fn tend_wrecking(&mut self) {
        for i in 0..self.units.len() {
            if self.walks_too_long(i) {
                self.look_again(i);
                continue;
            }
            match self.units[i].action {
                Action::Attacking {
                    target: Target::Building(b),
                    to,
                } if !self.units[i].kind.stats().throws
                    && arrived_within(&self.units[i], to, self.reach_of(b)) =>
                {
                    self.walk_in(i, b)
                }
                Action::BreakingIn {
                    building,
                    to,
                    to_middle: true,
                } if arrived_within(&self.units[i], to, IN_MIDDLE) => {
                    self.in_the_middle(i, building)
                }
                Action::BreakingIn {
                    building,
                    to,
                    to_middle: false,
                } if arrived(&self.units[i], to) => {
                    let left = Countdown::new(self.hack_round());
                    self.units[i].action = Action::Hacking {
                        building,
                        left,
                        evicting: false,
                    };
                }
                Action::Hacking {
                    building,
                    left,
                    evicting,
                } => self.hack(i, building, left, evicting),
                _ => {}
            }
        }
    }

    /// Whether attacker `i` has been on its way to a building's door, or in to its middle, for `WALK_TURNS`.
    fn walks_too_long(&mut self, i: usize) -> bool {
        let now = self.now;
        let u = &mut self.units[i];
        let inside = match u.action {
            Action::Attacking {
                target: Target::Building(_),
                ..
            } if !u.kind.stats().throws => false,
            Action::BreakingIn {
                to_middle: true, ..
            } => true,
            _ => {
                u.siege_walk = None;
                return false;
            }
        };
        let since = match u.siege_walk {
            Some((since, was)) if was == inside => since,
            _ => now,
        };
        let over = now.since(since) as u32 >= WALK_TURNS.get();
        u.siege_walk = Some((if over { now } else { since }, inside));
        over
    }

    /// Attacker `i` of a building looks for a target again: an enemy it may fight on the building's cells or by its
    /// door, nearest first, then back onto the building; else the building still, from its door.
    fn look_again(&mut self, i: usize) {
        let building = match self.units[i].action {
            Action::Attacking {
                target: Target::Building(b),
                ..
            } => b,
            Action::BreakingIn { building, .. } => building,
            _ => return,
        };
        let Some(b) = self.building(building) else {
            return;
        };
        let (u, me) = (&self.units[i], (self.units[i].x, self.units[i].z));
        let defender = self
            .units
            .iter()
            .filter(|t| {
                t.in_the_open()
                    && !t.locked()
                    && !t.statuses.invisible.is_on()
                    && !t.fools(u.owner)
                    && t.owner.tribe().is_some()
                    && crate::attack::may_attack(u, t)
                    && !self.tribes.allied(u.owner, t.owner)
                    && (b.covers((t.x, t.z), 0)
                        || crate::map::torus_dist2(b.door(), (t.x, t.z)) <= 512 * 512)
            })
            .min_by_key(|t| (crate::map::torus_dist2(me, (t.x, t.z)), t.id))
            .map(|t| t.id);
        match defender {
            Some(t) => {
                self.go_attack(i, Target::Unit(t));
                self.units[i].resume_after_fight(Target::Building(building));
            }
            None => {
                let to = b.door();
                self.units[i].back_to_the_door(building, to);
            }
        }
    }

    /// Unit `i` at the door of `building` walks in to its middle; at its spot by a prison, it hacks there for good.
    fn walk_in(&mut self, i: usize, building: BuildingId) {
        let Some(b) = self.building(building) else {
            self.units[i].action = Action::Idle;
            return;
        };
        self.units[i].action = if b.kind == BuildingKind::Prison {
            Action::Hacking {
                building,
                left: Countdown::new(self.hack_round()),
                evicting: false,
            }
        } else {
            Action::BreakingIn {
                building,
                to: b.middle(),
                to_middle: true,
            }
        };
    }

    /// Where `attacker` hacks `prison` from: the side drawn for it (`prison_side`), or its own when nobody can stand
    /// there [ours].
    pub(crate) fn prison_goal(
        &self,
        attacker: &crate::unit::Unit,
        prison: &Building,
    ) -> (u16, u16) {
        use crate::path::Ground;
        let drawn = prison_spot(prison, prison_side(attacker.id));
        let cell = (crate::unit::cell_of(drawn.0), crate::unit::cell_of(drawn.1));
        if self.ground().passable(crate::path::Mobility::Walk, cell) {
            return drawn;
        }
        let centre = prison.centre();
        let own = (
            torus_delta(centre.0, attacker.x),
            torus_delta(centre.1, attacker.z),
        );
        prison_spot(prison, own)
    }

    /// How near its goal an attacker of `building` has come to it: its door, or its spot by a prison.
    fn reach_of(&self, building: BuildingId) -> i32 {
        match self.building(building) {
            Some(b) if b.kind == BuildingKind::Prison => ARRIVED,
            _ => AT_DOOR,
        }
    }

    /// Unit `i` has walked in to the middle of `building`: it goes for whoever defends a plan, waits to pull out
    /// one of its people, or goes to hack at it ("Attacking a building" steps 31 and 37).
    fn in_the_middle(&mut self, i: usize, building: BuildingId) {
        let Some(b) = self.building_index(building) else {
            self.units[i].action = Action::Idle;
            return;
        };
        if self.defend_the_plan(i, b) {
            return;
        }
        if self.occupied(building) {
            self.units[i].action = Action::Hacking {
                building,
                left: Countdown::new(HACK_AT_DOOR),
                evicting: true,
            };
            return;
        }
        self.go_hack(i, b);
    }

    /// On an unfinished building, whoever stands on it defends it: unit `i` goes for the nearest, then back.
    fn defend_the_plan(&mut self, i: usize, b: usize) -> bool {
        let Some(j) = self.on_the_plan(i, b) else {
            return false;
        };
        let (target, to) = (self.units[j].id, (self.units[j].x, self.units[j].z));
        let building = self.buildings[b].id;
        self.units[i].attack(Target::Unit(target), to);
        self.units[i].resume_after_fight(Target::Building(building));
        true
    }

    /// Unit `i` goes to hack at building `b` from a spot round its middle (the shaman from the middle itself).
    fn go_hack(&mut self, i: usize, b: usize) {
        let (building, kind, middle) = (
            self.buildings[b].id,
            self.buildings[b].kind,
            self.buildings[b].middle(),
        );
        let to = if self.units[i].kind == crate::unit::UnitKind::Shaman {
            middle
        } else {
            self.hack_spot(building, kind, middle)
        };
        self.units[i].action = Action::BreakingIn {
            building,
            to,
            to_middle: false,
        };
    }

    /// A spot `hack_reach` from the middle of `building` in a drawn direction, not in another building's walls; a
    /// few draws, then its middle.
    fn hack_spot(
        &mut self,
        building: BuildingId,
        kind: BuildingKind,
        middle: (u16, u16),
    ) -> (u16, u16) {
        let size = self.terrain.size() as i32;
        let reach = hack_reach(kind);
        (0..WANDER_TRIES)
            .find_map(|_| {
                let (x, z) = angle::rotate((reach, 0), self.rng.next_u32() % angle::TURN);
                let to = (
                    middle.0.wrapping_add(x as u16),
                    middle.1.wrapping_add(z as u16),
                );
                let cell = (
                    (to.0 as u32 / 512) as i32 % size,
                    (to.1 as u32 / 512) as i32 % size,
                );
                self.walls
                    .at(cell)
                    .is_none_or(|b| b == building)
                    .then_some(to)
            })
            .unwrap_or(middle)
    }

    /// Whether anyone who can be pulled out is inside `building`.
    fn occupied(&self, building: BuildingId) -> bool {
        (0..self.units.len()).any(|j| {
            let u = &self.units[j];
            u.is_alive()
                && u.inside.is_some_and(|inside| inside.building == building)
                && !self.imprisoned(j)
        })
    }

    /// The person nearest attacker `i` standing on the cells of building `b`, not finished yet, whom he may fight.
    fn on_the_plan(&self, i: usize, b: usize) -> Option<usize> {
        let (attacker, b) = (&self.units[i], &self.buildings[b]);
        if b.stage() == crate::building::Stage::Built {
            return None;
        }
        let me = (attacker.x, attacker.z);
        (0..self.units.len())
            .filter(|&j| {
                let u = &self.units[j];
                u.inside.is_none()
                    && crate::attack::may_attack(attacker, u)
                    && !self.tribes.allied(attacker.owner, u.owner)
                    && b.covers((u.x, u.z), 0)
            })
            .min_by_key(|&j| crate::map::torus_dist2(me, (self.units[j].x, self.units[j].z)))
    }

    fn hack_round(&mut self) -> Ticks {
        Ticks::new(HACK_TICKS.0 + self.rng.next_u32() % HACK_TICKS.1)
    }

    /// One turn of unit `i` hacking at `building`: `evicting` in its middle without damage before a pull-out, else
    /// wearing it down.
    fn hack(&mut self, i: usize, building: BuildingId, mut left: Countdown, evicting: bool) {
        let attacker = &self.units[i];
        let Some(b) = self
            .building_index(building)
            .filter(|&b| crate::attack::may_attack_building(attacker, &self.buildings[b]))
        else {
            self.units[i].action = Action::Idle;
            return;
        };
        let amount = if evicting {
            0
        } else {
            attacker.kind.stats().sabotage
        };
        // A ghost's hits never damage a building (rev/spell-effects.md "Ghost Army mechanics" [exe]).
        if !attacker.statuses.ghost {
            self.wear(building, amount);
        }
        let centre = self.buildings[b].centre();
        self.units[i].face(centre);
        if !left.tick() {
            self.units[i].action = Action::Hacking {
                building,
                left,
                evicting,
            };
            return;
        }
        if self.defend_the_plan(i, b) {
            return;
        }
        if self.buildings[b].kind == BuildingKind::Prison {
            let left = Countdown::new(self.hack_round());
            self.units[i].action = Action::Hacking {
                building,
                left,
                evicting: false,
            };
            return;
        }
        let occupied = self.occupied(building);
        if evicting && occupied {
            let now = self.now;
            let waits = self.buildings[b]
                .pulled
                .is_some_and(|t| (now.since(t) as u32) < PULL_EVERY.get());
            if waits || !self.pull_out(i, building) {
                self.units[i].action = Action::Hacking {
                    building,
                    left: Countdown::new(Ticks::new(1)),
                    evicting,
                };
            }
            return;
        }
        if occupied {
            let middle = self.buildings[b].middle();
            self.units[i].action = Action::BreakingIn {
                building,
                to: middle,
                to_middle: true,
            };
            return;
        }
        self.go_hack(i, b);
    }

    /// Unit `i` in the middle pulls one of the people inside `building` out: carried from where it stands straight
    /// out along the door line (`challenge::carry_point`), and challenges them there. The attacker goes back to the
    /// building once the fight is behind it; the one pulled out stays outside ("Measured with blind occupants").
    /// False when nobody is inside.
    fn pull_out(&mut self, i: usize, building: BuildingId) -> bool {
        let Some(b) = self.building(building) else {
            return false;
        };
        let (door, middle) = (b.door(), b.middle());
        let from = (self.units[i].x, self.units[i].z);
        let pulled = (0..self.units.len()).find(|&j| {
            self.units[j].is_alive()
                && !self.imprisoned(j)
                && self.units[j]
                    .inside
                    .is_some_and(|inside| inside.building == building)
        });
        let Some(j) = pulled else {
            return false;
        };
        let to = crate::challenge::carry_point(from, middle, door);
        let (attacker, target): (UnitId, UnitId) = (self.units[i].id, self.units[j].id);
        let base = self.units[i].speed;
        let speed = base + (self.rng.next_u32() % (base as u32 / 4).max(1)) as i32;
        let id = self.new_id_of();
        self.coordinators.challenges.insert(
            id,
            Challenge {
                approach: Approach::PulledOut { building },
                ..Challenge::new(attacker, target)
            },
        );
        let pulled = &mut self.units[j];
        pulled.inside = None;
        (pulled.x, pulled.z) = from;
        pulled.join(Action::Challenge {
            challenge: id,
            role: Role::Carried { to },
        });
        let a = &mut self.units[i];
        a.join(Action::Challenge {
            challenge: id,
            role: Role::Charging { to: door, speed },
        });
        a.resume_after_fight(Target::Building(building));
        if let Some(b) = self.building_index(building) {
            self.buildings[b].pulled = Some(self.now);
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::building::Stage;
    use crate::command::Command;
    use crate::time::Tick;
    use crate::tribes::TribeId;
    use crate::unit::{Order, UnitKind};

    /// A hut of tribe 1 and a warrior of tribe 0 ordered to attack it.
    fn siege(kind: UnitKind) -> (GameMap, BuildingId, UnitId) {
        let mut map = GameMap::sandbox_units().seeded(9);
        // Only the attacker matters here; `sandbox_units`'s own braves sit close enough to the hut below
        // (cell-wise) that a long-enough run auto-houses an idle Red one into it
        // (`GameMap::tend_hut_doors`), which crosses the attacker's path and derails the siege - not a
        // bug in that feature, just two unrelated fixtures placed too close together.
        map.units.clear();
        let hut = map.add_building(Building::new(
            BuildingKind::Hut { size: 1 },
            TribeId::Red,
            70 * 512,
            70 * 512,
            0,
        ));
        let door = map.building(hut).unwrap().door();
        let a = map
            .spawn(TribeId::Blue, kind, (door.0.wrapping_add(1024), door.1))
            .id;
        map.apply(&Command::OrderUnit {
            player: TribeId::Blue,
            unit: a,
            order: Order::Attack {
                target: Target::Building(hut),
            },
        });
        (map, hut, a)
    }

    fn until(map: &mut GameMap, turns: u32, mut done: impl FnMut(&GameMap) -> bool) -> Option<u32> {
        (1..=turns).find(|_| {
            map.tick();
            done(map)
        })
    }

    #[test]
    fn an_attacker_idle_in_the_middle_is_not_one_of_the_people_when_another_building_goes_up() {
        let (mut map, hut, a) = siege(UnitKind::Warrior);
        map.update_walls();
        let middle = map.building(hut).unwrap().middle();
        let u = map.unit_mut(a).unwrap();
        (u.x, u.z) = middle;
        u.action = Action::Idle;
        map.add_building(Building::new(
            BuildingKind::Hut { size: 1 },
            TribeId::Red,
            90 * 512,
            90 * 512,
            0,
        ));
        map.update_walls();
        assert!(map.unit(a).unwrap().inside.is_none());
    }

    #[test]
    fn an_attacker_64_turns_on_its_way_goes_for_whoever_stands_by_the_door() {
        let (mut map, hut, a) = siege(UnitKind::Warrior);
        let door = map.building(hut).unwrap().door();
        let i = map.units.iter().position(|u| u.id == a).unwrap();
        let watch = |map: &mut GameMap, turns: u32| {
            for _ in 0..turns {
                map.units[i].x = door.0.wrapping_add(3 * 512);
                map.now = map.now.next();
                map.tend_wrecking();
            }
        };
        watch(&mut map, 100);
        assert!(map.units[i].attacks(Target::Building(hut)), "nobody there");
        let guard = map.spawn(TribeId::Red, UnitKind::Brave, door).id;
        watch(&mut map, WALK_TURNS.get());
        assert!(map.units[i].attacks(Target::Unit(guard)));
    }

    #[test]
    fn wear_fades_and_costs_a_piece_at_its_limit() {
        let mut hut = Building::new(BuildingKind::Hut { size: 1 }, TribeId::Red, 0, 0, 0);
        let used = hut.used;
        hut.wear_down(10);
        assert_eq!(
            (hut.tend_wear(Tick::from_wire(4)), hut.wear, hut.shaking),
            (Wear::Nothing, 9, SHAKE_TICKS - 1)
        );
        assert_eq!(hut.tend_wear(Tick::from_wire(5)), Wear::Nothing);
        assert_eq!(hut.wear, 9, "only every 4 turns");
        hut.wear_down(2000);
        assert_eq!(
            hut.tend_wear(Tick::from_wire(5)),
            Wear::Hit {
                destroyed: false,
                throws_out: true
            }
        );
        assert_eq!((hut.used, hut.wear), (used - 1, 9));
        assert!(hut.repair_delay.is_some());
        let mut vault = Building::new(BuildingKind::Vault, TribeId::Red, 0, 0, 0);
        vault.wear_down(u16::MAX);
        assert_eq!(
            vault.tend_wear(Tick::from_wire(5)),
            Wear::Nothing,
            "never worn down"
        );
    }

    #[test]
    fn an_empty_hut_is_hacked_down_to_nothing() {
        let (mut map, hut, a) = siege(UnitKind::Warrior);
        until(&mut map, 300, |m| {
            matches!(
                m.unit(a).unwrap().action,
                Action::Hacking {
                    evicting: false,
                    ..
                }
            )
        })
        .expect("hacking");
        let took = until(&mut map, 2000, |m| {
            m.building(hut).is_some_and(|b| b.used < b.cost)
        })
        .expect("a piece lost");
        assert!(
            took > 2000 / 12,
            "about 2000 wear at 12 a turn, walks between rounds"
        );
        let b = map.building(hut).unwrap();
        assert!(matches!(b.stage(), Stage::UnderConstruction { .. }) && b.repair_delay.is_some());
        let cell = map.building(hut).unwrap().walled_cells(128)[0];
        until(&mut map, 6000, |m| m.building(hut).is_none()).expect("destroyed");
        assert!(!map.ashes.buildable(cell), "left in ashes");
        assert_eq!(
            map.unit(a).unwrap().action,
            Action::Idle,
            "nothing left to attack"
        );
    }

    #[test]
    fn a_ghost_hacks_at_a_hut_without_wearing_it() {
        let (mut map, hut, a) = siege(UnitKind::Warrior);
        map.unit_mut(a).unwrap().statuses.ghost = true;
        until(&mut map, 300, |m| {
            matches!(
                m.unit(a).unwrap().action,
                Action::Hacking {
                    evicting: false,
                    ..
                }
            )
        })
        .expect("hacking");
        (0..200).for_each(|_| _ = map.tick());
        let b = map.building(hut).unwrap();
        assert_eq!((b.wear, b.used), (0, b.cost));
    }

    #[test]
    fn hacking_stops_the_instant_the_match_has_ended() {
        let (mut map, hut, a) = siege(UnitKind::Warrior);
        until(&mut map, 300, |m| {
            matches!(m.unit(a).unwrap().action, Action::Hacking { .. })
        })
        .expect("hacking");
        map.declare_outcome(Some(TribeId::Blue), crate::outcome::Reason::Eliminated);
        assert_eq!(
            map.unit(a).unwrap().action,
            Action::Idle,
            "stood down the instant the match ended"
        );
        let wear = map.building(hut).unwrap().wear;
        map.run(crate::time::Ticks::new(500));
        assert_eq!(
            map.building(hut).unwrap().wear,
            wear,
            "no more wear once the match has ended"
        );
        assert_eq!(
            map.unit(a).unwrap().action,
            Action::Idle,
            "never resumes hacking"
        );
    }

    /// `n` people of `kind` of tribe 1 inside the hut.
    fn garrison(map: &mut GameMap, hut: BuildingId, kind: UnitKind, n: usize) -> Vec<UnitId> {
        let door = map.building(hut).unwrap().door();
        (0..n)
            .map(|_| {
                let id = map.spawn(TribeId::Red, kind, door).id;
                map.unit_mut(id).unwrap().enter(
                    crate::unit::Inside {
                        building: hut,
                        door,
                    },
                    door,
                );
                id
            })
            .collect()
    }

    #[test]
    fn those_inside_who_never_look_are_pulled_out_one_at_a_time() {
        let (mut map, hut, a) = siege(UnitKind::Brave);
        let inside = garrison(&mut map, hut, UnitKind::Spy, 2);
        let left = |m: &GameMap| {
            inside
                .iter()
                .filter(|&&id| m.unit(id).is_some_and(|u| u.inside.is_some()))
                .count()
        };
        until(&mut map, 300, |m| left(m) < 2).expect("brought out");
        assert_eq!(left(&map), 1, "the other stays in");
        let (door, middle) = {
            let b = map.building(hut).unwrap();
            (b.door(), b.middle())
        };
        let u = map.unit(a).unwrap();
        assert!(
            torus_delta(u.x, middle.0).abs() <= IN_MIDDLE
                && torus_delta(u.z, middle.1).abs() <= IN_MIDDLE,
            "pulled from the middle"
        );
        let out = *inside
            .iter()
            .find(|&&id| map.unit(id).unwrap().inside.is_none())
            .unwrap();
        assert!(map.unit(out).unwrap().action.link().is_some(), "it fights");
        map.run(Ticks::new(8));
        let u = map.unit(out).unwrap();
        assert!(
            crate::map::torus_dist2((u.x, u.z), door) < crate::map::torus_dist2((u.x, u.z), middle),
            "thrown out towards the door"
        );
    }

    #[test]
    fn a_plan_is_defended_by_whoever_stands_on_it() {
        let (mut map, hut, a) = siege(UnitKind::Warrior);
        let b = map.building_index(hut).unwrap();
        map.buildings[b].used = 1;
        assert_ne!(map.buildings[b].stage(), Stage::Built);
        let centre = map.buildings[b].centre();
        let builder = map.spawn(TribeId::Red, UnitKind::Brave, centre).id;
        until(&mut map, 300, |m| {
            m.unit(builder).is_none_or(|u| u.action.link().is_some())
        })
        .expect("he fights the attacker");
        until(&mut map, 600, |m| {
            m.building(hut).is_none()
                || matches!(
                    m.unit(a).unwrap().action,
                    Action::BreakingIn { .. }
                        | Action::Hacking {
                            evicting: false,
                            ..
                        }
                )
        })
        .expect("then the attacker goes on");
    }

    #[test]
    fn occupants_who_see_the_attacker_come_out_to_fight_it() {
        let (mut map, hut, a) = siege(UnitKind::Brave);
        let inside = garrison(&mut map, hut, UnitKind::Brave, 2);
        until(&mut map, 300, |m| {
            inside.iter().any(|&id| {
                m.unit(id)
                    .is_some_and(|u| u.inside.is_none() && u.action.link().is_some())
            })
        })
        .expect("one comes out and fights");
        assert_eq!(map.building(hut).unwrap().pulled, None, "nobody pulled out");
        assert!(
            !matches!(map.unit(a).unwrap().action, Action::Hacking { .. }),
            "met before it got in"
        );
    }

    #[test]
    fn a_spy_inside_never_looks_and_is_pulled_out() {
        let (mut map, hut, _) = siege(UnitKind::Brave);
        let spy = garrison(&mut map, hut, UnitKind::Spy, 1)[0];
        until(&mut map, 400, |m| m.unit(spy).unwrap().inside.is_none()).expect("out");
        assert!(map.building(hut).unwrap().pulled.is_some(), "pulled out");
    }

    #[test]
    fn nobody_is_pulled_out_within_32_turns_of_the_last() {
        let (mut map, hut, a) = siege(UnitKind::Brave);
        garrison(&mut map, hut, UnitKind::Spy, 1);
        until(&mut map, 300, |m| {
            matches!(m.unit(a).unwrap().action, Action::Hacking { .. })
        })
        .expect("at the door");
        let b = map.building_index(hut).unwrap();
        map.buildings[b].pulled = Some(map.now);
        let waited = until(&mut map, 100, |m| {
            m.unit(a).unwrap().action.link().is_some()
        });
        assert_eq!(waited, Some(PULL_EVERY.get()));
    }

    #[test]
    fn the_first_piece_lost_throws_its_people_out_the_next_ones_do_not() {
        let mut hut = Building::new(BuildingKind::Hut { size: 1 }, TribeId::Red, 0, 0, 0);
        assert_eq!(hut.build_stage(), 4);
        assert!(hut.throws_out());
        hut.lose_a_piece();
        assert_eq!(hut.build_stage(), 2);
        assert!(!hut.throws_out());
    }

    #[test]
    fn a_pulled_out_defender_who_wins_stays_outside() {
        let (mut map, hut, a) = siege(UnitKind::Brave);
        let weak = map.unit(a).unwrap().health.max();
        map.unit_mut(a).unwrap().health = crate::health::Health::new(1, weak);
        let spy = garrison(&mut map, hut, UnitKind::Spy, 1)[0];
        until(&mut map, 600, |m| m.unit(a).is_none_or(|u| !u.is_alive()))
            .expect("the attacker loses");
        map.run(Ticks::new(10));
        let u = map.unit(spy).unwrap();
        assert!(u.inside.is_none() && u.heading_into().is_none() && u.queued().is_empty());
    }

    #[test]
    fn the_pulled_out_are_carried_out_past_the_door() {
        let (mut map, hut, _) = siege(UnitKind::Brave);
        let spy = garrison(&mut map, hut, UnitKind::Spy, 1)[0];
        until(&mut map, 400, |m| m.unit(spy).unwrap().inside.is_none()).expect("out");
        let (door, middle) = {
            let b = map.building(hut).unwrap();
            (b.door(), b.middle())
        };
        until(&mut map, 30, |m| {
            !matches!(
                m.unit(spy).unwrap().action,
                Action::Challenge {
                    role: Role::Carried { .. },
                    ..
                }
            )
        })
        .expect("set down");
        let u = map.unit(spy).unwrap();
        let from_middle = crate::unit::isqrt(crate::map::torus_dist2((u.x, u.z), middle) as u32);
        let door_out = crate::unit::isqrt(crate::map::torus_dist2(door, middle) as u32);
        assert!(
            from_middle > door_out + 512,
            "{from_middle} past the door {door_out}"
        );
    }

    #[test]
    fn an_occupant_who_went_out_on_its_own_and_won_goes_back_in() {
        let (mut map, hut, a) = siege(UnitKind::Brave);
        let weak = map.unit(a).unwrap().health.max();
        map.unit_mut(a).unwrap().health = crate::health::Health::new(1, weak);
        let warrior = garrison(&mut map, hut, UnitKind::Warrior, 1)[0];
        until(&mut map, 600, |m| m.unit(a).is_none_or(|u| !u.is_alive()))
            .expect("the attacker loses");
        until(&mut map, 300, |m| {
            m.unit(warrior)
                .unwrap()
                .inside
                .is_some_and(|i| i.building == hut)
        })
        .expect("back in");
    }

    #[test]
    fn an_attacker_inside_is_reached_by_the_door_carried_out_then_goes_back_to_the_building() {
        let (mut map, hut, a) = siege(UnitKind::Shaman);
        until(&mut map, 400, |m| {
            matches!(
                m.unit(a).unwrap().action,
                Action::Hacking {
                    evicting: false,
                    ..
                }
            )
        })
        .expect("hacking inside");
        let door = map.building(hut).unwrap().door();
        let defender = map
            .spawn(
                TribeId::Red,
                UnitKind::Brave,
                (door.0, door.1.wrapping_sub(1024)),
            )
            .id;
        map.unit_mut(defender).unwrap().health = crate::health::Health::new(1, 100);
        map.apply(&Command::OrderUnit {
            player: TribeId::Red,
            unit: defender,
            order: Order::Attack {
                target: Target::Unit(a),
            },
        });
        let mut by_the_door = false;
        until(&mut map, 300, |m| {
            let d = m.unit(defender).unwrap();
            by_the_door |= arrived_within(d, door, AT_DOOR);
            matches!(
                m.unit(a).unwrap().action,
                Action::Challenge {
                    role: Role::Carried { .. },
                    ..
                }
            )
        })
        .expect("carried out");
        assert!(by_the_door, "came in by the door");
        until(&mut map, 1500, |m| {
            m.unit(defender).is_none_or(|u| !u.is_alive())
                && m.unit(a).unwrap().action.breaking_into() == Some(hut)
        })
        .expect("back at the building");
    }

    #[test]
    fn a_hacker_who_fights_someone_it_sees_goes_back_to_the_building() {
        let (mut map, hut, a) = siege(UnitKind::Warrior);
        until(&mut map, 400, |m| {
            matches!(
                m.unit(a).unwrap().action,
                Action::Hacking {
                    evicting: false,
                    ..
                }
            )
        })
        .expect("hacking inside");
        let door = map.building(hut).unwrap().door();
        let enemy = map.spawn(TribeId::Red, UnitKind::Brave, door).id;
        map.unit_mut(enemy).unwrap().health = crate::health::Health::new(1, 100);
        until(&mut map, 100, |m| {
            m.unit(a).unwrap().action.link().is_some()
        })
        .expect("fights");
        until(&mut map, 1500, |m| {
            m.unit(enemy).is_none_or(|u| !u.is_alive())
                && m.unit(a).unwrap().action.breaking_into() == Some(hut)
        })
        .expect("back at the building");
    }

    #[test]
    fn the_winner_walks_in_and_hacks_from_inside() {
        let (mut map, hut, a) = siege(UnitKind::Warrior);
        garrison(&mut map, hut, UnitKind::Brave, 1);
        until(&mut map, 1000, |m| {
            matches!(
                m.unit(a).unwrap().action,
                Action::Hacking {
                    evicting: false,
                    ..
                }
            )
        })
        .expect("hacking inside");
        let u = map.unit(a).unwrap();
        assert!(map.behind_walls((u.x, u.z)), "inside the walls");
        assert!(u.inside.is_none(), "not one of its people");
        let worn = until(&mut map, 300, |m| m.building(hut).unwrap().wear > 0);
        assert!(worn.is_some(), "it wears the hut down from there");
    }

    #[test]
    fn the_shaman_takes_up_a_priest_on_her_cell_only_between_hacking_rounds() {
        let (mut map, _, a) = siege(UnitKind::Shaman);
        until(&mut map, 400, |m| {
            matches!(
                m.unit(a).unwrap().action,
                Action::Hacking {
                    evicting: false,
                    ..
                }
            )
        })
        .expect("hacking");
        let at = {
            let u = map.unit(a).unwrap();
            (u.x, u.z)
        };
        let preacher = map.spawn(TribeId::Red, UnitKind::Preacher, at).id;
        map.unit_mut(preacher).unwrap().action = Action::Hammering;
        let mut looked_while_hacking = false;
        until(&mut map, 100, |m| {
            let u = m.unit(a).unwrap();
            let goes = u.attacks(Target::Unit(preacher)) || u.action.link().is_some();
            looked_while_hacking |= goes && matches!(u.action, Action::Hacking { .. });
            goes
        })
        .expect("takes it up");
        assert!(!looked_while_hacking);
        assert_eq!(map.unit(a).unwrap().action.breaking_into(), None);
    }

    #[test]
    fn the_shaman_hacks_from_the_middle_itself() {
        let (mut map, hut, a) = siege(UnitKind::Shaman);
        until(&mut map, 400, |m| {
            matches!(
                m.unit(a).unwrap().action,
                Action::Hacking {
                    evicting: false,
                    ..
                }
            )
        })
        .expect("hacking");
        let (u, middle) = (map.unit(a).unwrap(), map.building(hut).unwrap().middle());
        assert!(arrived(u, middle), "at the middle");
    }

    #[test]
    fn a_prison_is_hacked_from_outside_its_walls() {
        let mut map = GameMap::sandbox_units().seeded(9);
        map.units.clear();
        let prison = map.add_building(Building::new(
            BuildingKind::Prison,
            TribeId::Red,
            70 * 512,
            70 * 512,
            0,
        ));
        let door = map.building(prison).unwrap().door();
        let a = map
            .spawn(
                TribeId::Blue,
                UnitKind::Warrior,
                (door.0, door.1.wrapping_sub(1024)),
            )
            .id;
        map.apply(&Command::OrderUnit {
            player: TribeId::Blue,
            unit: a,
            order: Order::Attack {
                target: Target::Building(prison),
            },
        });
        until(&mut map, 400, |m| {
            matches!(m.unit(a).unwrap().action, Action::Hacking { .. })
        })
        .expect("hacking");
        let spot = {
            let u = map.unit(a).unwrap();
            (u.x, u.z)
        };
        assert!(!map.building(prison).unwrap().covers(spot, 0), "outside");
        map.run(Ticks::new(100));
        let u = map.unit(a).unwrap();
        assert!(
            matches!(u.action, Action::Hacking { .. }) && arrived(u, spot),
            "for good"
        );
        assert!(map.building(prison).unwrap().wear > 0);
    }

    #[test]
    fn attackers_of_a_prison_spread_round_it_each_keeping_its_side() {
        let mut map = GameMap::sandbox_units().seeded(9);
        map.units.clear();
        let prison = Building::new(BuildingKind::Prison, TribeId::Red, 70 * 512, 70 * 512, 0);
        let prison = map.add_building(prison);
        let door = map.building(prison).unwrap().door();
        let from = (door.0, door.1.wrapping_sub(1024));
        let ids: Vec<UnitId> = (0..12)
            .map(|_| map.spawn(TribeId::Blue, UnitKind::Warrior, from).id)
            .collect();
        let goals = |map: &GameMap| -> Vec<(u16, u16)> {
            ids.iter()
                .map(|&u| map.prison_goal(map.unit(u).unwrap(), map.building(prison).unwrap()))
                .collect()
        };
        let drawn = goals(&map);
        let centre = map.building(prison).unwrap().centre();
        let sides: std::collections::BTreeSet<(bool, bool)> = drawn
            .iter()
            .map(|p| {
                (
                    torus_delta(centre.0, p.0) > 0,
                    torus_delta(centre.1, p.1) > 0,
                )
            })
            .collect();
        assert_eq!(sides.len(), 4, "all round it: {drawn:?}");
        for u in &mut map.units {
            u.x = u.x.wrapping_add(2048);
        }
        assert_eq!(goals(&map), drawn, "wherever they stand");
        map.no_access.get_or_insert_default().insert((
            crate::unit::cell_of(drawn[0].0),
            crate::unit::cell_of(drawn[0].1),
        ));
        map.refresh_blockers();
        assert_ne!(goals(&map)[0], drawn[0], "nobody can stand there");
    }

    #[test]
    fn hack_spots_lie_at_the_type_s_reach_from_the_middle() {
        assert_eq!(hack_reach(BuildingKind::Hut { size: 2 }), 256);
        assert_eq!(hack_reach(BuildingKind::DrumTower), 32);
        assert_eq!(hack_reach(BuildingKind::Temple), 512);
        let mut map = GameMap::sandbox_units().seeded(3);
        let b = Building::new(BuildingKind::Temple, TribeId::Red, 70 * 512, 70 * 512, 0);
        let middle = b.middle();
        let temple = map.add_building(b);
        let spot = map.hack_spot(temple, BuildingKind::Temple, middle);
        let d = crate::unit::isqrt(crate::map::torus_dist2(spot, middle) as u32) as i32;
        assert!((d - 512).abs() <= 2, "{d}");
    }

    #[test]
    fn no_repairs_while_the_delay_runs() {
        let mut hut = Building::new(BuildingKind::Hut { size: 1 }, TribeId::Red, 0, 0, 0);
        hut.wear_down(2000);
        hut.tend_wear(Tick::from_wire(1));
        let delay = hut.repair_delay.unwrap().left().get();
        assert_eq!(delay, REPAIR_DELAY.get());
        for t in 0..delay {
            hut.tend_wear(Tick::from_wire(2 + t));
        }
        assert!(hut.repair_delay.is_none());
    }
}
