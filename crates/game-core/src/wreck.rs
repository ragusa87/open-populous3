//! Attacking a building (docs/specs/combat.md "Attacking a building"): the attacker hacks at its door, brings its
//! people out to fight them on the porch, then walks in and wears it down from inside; the building loses a piece of
//! wood each time its wear reaches its limit.

use crate::angle;
use crate::building::{Building, BuildingId, BuildingKind};
use crate::challenge::{Approach, Challenge, Role};
use crate::event::WorldEvent;
use crate::map::GameMap;
use crate::motion::{Motion, Velocity};
use crate::terrain::DirtyRect;
use crate::time::{Countdown, Every, Ticks};
use crate::unit::{Action, Target, UnitId, isqrt, torus_delta};
use pop3_format::WORLD_UNITS_PER_CELL;

/// Hacking at the door before anything else ("Attacking a building" [exe]).
pub const HACK_AT_DOOR: Ticks = Ticks::new(16);
/// A round of hacking: the first plus a draw below the second ("Attacking a building" [exe]).
pub const HACK_TICKS: (u32, u32) = (8, 16);
/// Between rounds the attacker walks to a point this far from the building's middle, inside its walls ("Attacking a
/// building" [exe]).
pub const WANDER: i32 = 360;
/// Draws for a spot clear of other buildings' walls before the attacker settles for the middle.
const WANDER_TRIES: u32 = 8;
/// An attacker this close to where it was going has arrived.
pub const ARRIVED: i32 = 32;
/// Each blow shakes the building for this many turns ("Attacking a building" [exe]).
pub const SHAKE_TICKS: u16 = 6;
/// Wear fades by one on this rhythm ("Attacking a building" [exe]).
pub const WEAR_DECAY: Every = Every::new(4);
/// After a piece of wood is lost to wear, nobody repairs the building for this long (constant.dat value).
pub const REPAIR_DELAY: Ticks = Ticks::new(1200);
/// Someone pulled out of a building is thrown from its door at this speed per turn (exe), lifted by this much so it
/// carries about as far as the original's slowing slide (guess).
pub const PULL_SPEED: i32 = 100;
pub const PULL_LIFT: i16 = 24;

/// Whether `u` has come to `to`.
fn arrived(u: &crate::unit::Unit, to: (u16, u16)) -> bool {
    torus_delta(u.x, to.0).abs() <= ARRIVED && torus_delta(u.z, to.1).abs() <= ARRIVED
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
    /// `amount` of wear on `building` (`Building::wear_down`), counted for `by`'s `ATTACK` sorties against it.
    pub(crate) fn wear(
        &mut self,
        building: BuildingId,
        amount: u16,
        by: Option<crate::tribes::TribeId>,
    ) {
        let Some(i) = self.building_index(building) else {
            return;
        };
        self.buildings[i].wear_down(amount);
        if let Some(by) = by {
            self.ai_record_sortie_damage(by, Target::Building(building), amount);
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

    /// The attackers of buildings: at the door, hacking, pulling people out, walking round it.
    pub(crate) fn tend_wrecking(&mut self) {
        for i in 0..self.units.len() {
            match self.units[i].action {
                Action::Attacking {
                    target: Target::Building(b),
                    to,
                } if !self.units[i].kind.stats().throws && arrived(&self.units[i], to) => {
                    let at_door = self.building(b).is_some_and(|b| b.door() == to);
                    let left = if at_door {
                        HACK_AT_DOOR
                    } else {
                        self.hack_round()
                    };
                    self.units[i].action = Action::Hacking {
                        building: b,
                        left: Countdown::new(left),
                        at_door,
                    };
                }
                Action::BreakingIn { building, to } if arrived(&self.units[i], to) => {
                    let left = Countdown::new(self.hack_round());
                    self.units[i].action = Action::Hacking {
                        building,
                        left,
                        at_door: false,
                    };
                }
                Action::Hacking {
                    building,
                    left,
                    at_door,
                } => self.hack(i, building, left, at_door),
                _ => {}
            }
        }
    }

    /// A spot `WANDER` from the middle of `building` in a drawn direction, not in another building's walls; a few
    /// draws, then its middle.
    fn wander_spot(&mut self, building: BuildingId, centre: (u16, u16)) -> (u16, u16) {
        let size = self.terrain.size() as i32;
        (0..WANDER_TRIES)
            .find_map(|_| {
                let (x, z) = angle::rotate((WANDER, 0), self.rng.next_u32() % angle::TURN);
                let to = (
                    centre.0.wrapping_add(x as u16),
                    centre.1.wrapping_add(z as u16),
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
            .unwrap_or(centre)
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

    /// One turn of unit `i` hacking at `building`.
    fn hack(&mut self, i: usize, building: BuildingId, mut left: Countdown, at_door: bool) {
        let attacker = &self.units[i];
        let Some(b) = self
            .building_index(building)
            .filter(|&b| crate::attack::may_attack_building(attacker, &self.buildings[b]))
        else {
            self.units[i].action = Action::Idle;
            return;
        };
        let amount = if at_door {
            0
        } else {
            attacker.kind.stats().sabotage
        };
        // A ghost's hits never damage a building (rev/spell-effects.md "Ghost Army mechanics" [exe]).
        if !attacker.statuses.ghost {
            let by = attacker.owner.tribe();
            self.wear(building, amount, by);
        }
        let centre = self.buildings[b].centre();
        self.units[i].face(centre);
        if !left.tick() {
            self.units[i].action = Action::Hacking {
                building,
                left,
                at_door,
            };
            return;
        }
        // On an unfinished one, whoever stands on it defends it.
        if let Some(j) = self.on_the_plan(i, b) {
            let (target, to) = (self.units[j].id, (self.units[j].x, self.units[j].z));
            self.units[i].attack(Target::Unit(target), to);
            self.units[i].resume_after_fight(Target::Building(building));
            return;
        }
        if at_door && self.occupied(building) {
            let now = self.now;
            let waits = self.buildings[b]
                .pulled
                .is_some_and(|t| (now.since(t) as u32) < PULL_EVERY.get());
            if waits || !self.pull_out(i, building) {
                // Another turn at the door.
                self.units[i].action = Action::Hacking {
                    building,
                    left: Countdown::new(Ticks::new(1)),
                    at_door,
                };
            }
            return;
        }
        let door = self.buildings[b].door();
        if !at_door && self.occupied(building) {
            self.units[i].attack(Target::Building(building), door);
            return;
        }
        let to = self.wander_spot(building, centre);
        self.units[i].action = Action::BreakingIn { building, to };
    }

    /// Unit `i` at the door pulls one of the people inside `building` out onto its porch and challenges them. The
    /// attacker goes back to the building once the fight is behind it, the one pulled out back in. False when nobody
    /// is inside.
    fn pull_out(&mut self, i: usize, building: BuildingId) -> bool {
        let Some(b) = self.building(building) else {
            return false;
        };
        let (door, centre, site) = (b.door(), b.centre(), (b.x, b.z));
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
        let (dx, dz) = (torus_delta(centre.0, door.0), torus_delta(centre.1, door.1));
        let d = isqrt((dx * dx + dz * dz) as u32).max(1) as i32;
        let vel = Velocity::new(
            (dx * PULL_SPEED / d) as i16,
            PULL_LIFT,
            (dz * PULL_SPEED / d) as i16,
        );
        let ground = self
            .terrain
            .height_at(door.0 as u32, door.1 as u32, WORLD_UNITS_PER_CELL);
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
        (pulled.x, pulled.z) = door;
        pulled.join(Action::Challenge {
            challenge: id,
            role: Role::Shoved,
        });
        pulled.motion = Motion::flying(vel, ground);
        pulled.return_after_fight(site);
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

    fn until(map: &mut GameMap, turns: u32, done: impl Fn(&GameMap) -> bool) -> Option<u32> {
        (1..=turns).find(|_| {
            map.tick();
            done(map)
        })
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
                Action::Hacking { at_door: false, .. }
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
                Action::Hacking { at_door: false, .. }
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
    fn those_inside_are_pulled_out_one_at_a_time() {
        let (mut map, hut, _) = siege(UnitKind::Brave);
        let inside = garrison(&mut map, hut, UnitKind::Brave, 2);
        let left = |m: &GameMap| {
            inside
                .iter()
                .filter(|&&id| m.unit(id).is_some_and(|u| u.inside.is_some()))
                .count()
        };
        until(&mut map, 300, |m| left(m) < 2).expect("brought out");
        assert_eq!(left(&map), 1, "the other stays in");
        let door = map.building(hut).unwrap().door();
        let out = inside
            .iter()
            .find(|&&id| map.unit(id).unwrap().inside.is_none());
        let u = map.unit(*out.unwrap()).unwrap();
        assert!(u.action.link().is_some(), "{:?} fights", u.action);
        assert!(
            torus_delta(u.x, door.0).abs() < 512 && torus_delta(u.z, door.1).abs() < 512,
            "on the porch"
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
                    Action::BreakingIn { .. } | Action::Hacking { at_door: false, .. }
                )
        })
        .expect("then the attacker goes on");
    }

    #[test]
    fn nobody_is_pulled_out_within_32_turns_of_the_last() {
        let (mut map, hut, a) = siege(UnitKind::Brave);
        garrison(&mut map, hut, UnitKind::Brave, 1);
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
    fn defenders_who_win_go_back_in() {
        let (mut map, hut, a) = siege(UnitKind::Brave);
        let inside = garrison(&mut map, hut, UnitKind::Warrior, 2);
        until(&mut map, 600, |m| m.unit(a).is_none_or(|u| !u.is_alive()))
            .expect("the attacker loses");
        until(&mut map, 300, |m| {
            inside.iter().all(|&id| {
                m.unit(id)
                    .unwrap()
                    .inside
                    .is_some_and(|i| i.building == hut)
            })
        })
        .expect("both back in");
    }

    #[test]
    fn the_winner_walks_in_and_hacks_from_inside() {
        let (mut map, hut, a) = siege(UnitKind::Warrior);
        garrison(&mut map, hut, UnitKind::Brave, 1);
        until(&mut map, 1000, |m| {
            matches!(
                m.unit(a).unwrap().action,
                Action::Hacking { at_door: false, .. }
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
