//! The attack order (docs/specs/combat.md "Attacking"): who may attack what, and the attacker kept on its target's
//! trail until it is close enough for a fight to start.

use crate::building::Building;
use crate::map::GameMap;
use crate::unit::{Action, Target, Unit, UnitKind};

/// Whether `attacker` may start a fight with `target`: both fight, of other tribes, the target alive. A preacher starts
/// one only with a preacher or a shaman ("Auto-attack" [exe]); attacked, it defends itself like anyone. Never a
/// wildman: no attack order can be armed on one, and the attack's own target check rejects it too (rev/orders.md
/// "Order validation: invisible enemies, wildmen, empty trees"); a click on one is a plain move. Alliances are not
/// checked here: a player may order an attack on an ally's person (same section), the auto-attack scan leaves allies
/// alone on its own (`spotting::first_seen`).
pub fn may_attack(attacker: &Unit, target: &Unit) -> bool {
    let preacher_may = attacker.kind != UnitKind::Preacher
        || matches!(target.kind, UnitKind::Preacher | UnitKind::Shaman);
    fights(attacker.kind)
        && preacher_may
        && target.kind.stats().fights
        && attacker.owner != target.owner
        && target.is_alive()
}

/// Whether `attacker` may shoot at `target` from afar without ever coming to blows: a firewarrior at another tribe's
/// Angel of Death, out of reach of any melee or challenge (`may_attack` keeps those to people who fight). `[ours]`:
/// the trace confirms only that its bolts hurt an angel (`firebolt::bolt_share`), not who aims at one.
pub fn may_shoot(attacker: &Unit, target: &Unit) -> bool {
    attacker.kind.stats().throws
        && target.kind == UnitKind::AngelOfDeath
        && attacker.owner != target.owner
        && target.is_alive()
}

/// Whether `attacker` may go for the building `b`: another tribe's, one that wears down. Never a neutral building
/// (a vault of knowledge): those are prayed at. Never a preacher: its attack on a building finds nothing and ends
/// (rev/combat.md "Attacking a building", who does what).
pub fn may_attack_building(attacker: &Unit, b: &Building) -> bool {
    fights(attacker.kind)
        && attacker.kind != UnitKind::Preacher
        && attacker.owner != b.owner
        && b.owner.tribe().is_some()
        && crate::wreck::wear_limit(b.kind).is_some()
}

/// Kinds that take an attack order.
fn fights(kind: UnitKind) -> bool {
    kind.stats().fights
}

impl GameMap {
    /// Where an attack on `target` leads, if `attacker` may make it: the person (an ally's too, but never preached
    /// to), or the building's door (never an ally's; a prison, the spot it is hacked from, `GameMap::prison_goal`).
    pub fn attack_goal(&self, attacker: &Unit, target: Target) -> Option<(u16, u16)> {
        match target {
            Target::Unit(id) => self
                .unit(id)
                .filter(|t| {
                    may_attack(attacker, t)
                        || may_shoot(attacker, t)
                        || (crate::sermon::may_preach(attacker, t)
                            && !self.tribes.allied(attacker.owner, t.owner))
                })
                .map(|t| (t.x, t.z)),
            Target::Building(id) => self
                .building(id)
                .filter(|b| {
                    may_attack_building(attacker, b) && !self.tribes.allied(attacker.owner, b.owner)
                })
                .map(|b| {
                    if b.kind == crate::building::BuildingKind::Prison {
                        self.prison_goal(attacker, b)
                    } else {
                        b.door()
                    }
                }),
        }
    }

    /// Unit `i` sets off to attack `target`, if it may, unmasking a spy it is aimed at the turn it starts; on a
    /// building, no longer invisible (`status::Statuses::invisible`).
    pub(crate) fn go_attack(&mut self, i: usize, target: Target) {
        if let Some(to) = self.attack_goal(&self.units[i], target) {
            let to = self.attack_way(&self.units[i], target, to);
            self.reveal_targeted(target);
            self.units[i].attack(target, to);
            if matches!(target, Target::Building(_)) {
                self.units[i].show_itself();
            }
        }
    }

    /// The building `attacker` goes into to reach its target, and whether it is in yet: someone standing in an enemy
    /// building's walls (an attacker walking in or hacking there) is reached by its door, then straight in (the
    /// challenge there carries them both out to fight, `challenge::Role::Carried`).
    pub fn way_in(
        &self,
        attacker: &Unit,
        target: Target,
    ) -> Option<(crate::building::BuildingId, bool)> {
        let Target::Unit(t) = target else {
            return None;
        };
        let t = self.unit(t).filter(|t| t.in_the_open())?;
        let b = self
            .walls
            .at(t.cell())
            .and_then(|b| self.building(b))
            .filter(|b| t.action.breaking_into() == Some(b.id))?;
        let door = b.door();
        let at_door = crate::unit::torus_delta(attacker.x, door.0).abs() <= crate::wreck::AT_DOOR
            && crate::unit::torus_delta(attacker.z, door.1).abs() <= crate::wreck::AT_DOOR;
        let inside = self.walls.at(attacker.cell()) == Some(b.id);
        Some((b.id, at_door || inside))
    }

    /// Where `attacker` walks to for its target at `goal`: the door first of the building it goes into (`way_in`), and
    /// the door too of any other whose walls hide the target for now (knocked down in there, carried out, at home)
    /// [ours]: no route leads through the walls, and it would give up as stranded.
    fn attack_way(&self, attacker: &Unit, target: Target, goal: (u16, u16)) -> (u16, u16) {
        if !matches!(target, Target::Unit(_)) {
            return goal;
        }
        match self.way_in(attacker, target) {
            Some((b, false)) => self.building(b).map_or(goal, |b| b.door()),
            Some((_, true)) => goal,
            None => {
                let cell = |p: (u16, u16)| (crate::unit::cell_of(p.0), crate::unit::cell_of(p.1));
                let walls = self.walls.at(cell(goal));
                walls
                    .filter(|_| walls != self.walls.at(attacker.cell()))
                    .and_then(|b| self.building(b))
                    .map_or(goal, |b| b.door())
            }
        }
    }

    /// Whether `attacker` waits beside its target `target` rather than closing in: the target is in a challenge (a
    /// pre-fight) and the attacker within reach of it (rev/combat.md "Pre-fight waits, settling and juggling":
    /// a third party never turns a pre-fight into a fight, only the pair's own second approach does). The
    /// original's 8-turn wait timer and its rescan are not modelled: ours waits as long as the duel lasts.
    pub(crate) fn waits_beside_duel(&self, attacker: &Unit, target: crate::unit::UnitId) -> bool {
        self.unit(target).is_some_and(|t| {
            matches!(self.linked(t), Some(crate::coordinator::Link::Challenge(_)))
                && crate::challenge::in_reach((attacker.x, attacker.z), (t.x, t.z))
        })
    }

    /// Every attacker follows its target; one whose target is gone, dead or no longer an enemy stops. A thrower in
    /// reach stops and throws when reloaded. While the target is in the air or tumbling the attacker's stuck watch
    /// (`unit::STUCK_WINDOW`) starts afresh `[ours]`: it may be sliding where no route leads for a while (a steep
    /// quarter, past Armageddon's rim), which is no reason to give the attacker up as stranded. One in reach of a
    /// target already in a challenge stands beside the duel (`waits_beside_duel`) until it becomes a melee, which
    /// `join_melees` then lets it join.
    pub(crate) fn tend_attacks(&mut self) {
        for i in 0..self.units.len() {
            let Action::Attacking { target, .. } = self.units[i].action else {
                continue;
            };
            if let Target::Unit(t) = target
                && self.unit(t).is_some_and(|t| t.thrown())
            {
                self.units[i].restart_stuck_watch();
            }
            let u = &self.units[i];
            if u.kind.stats().throws
                && let Some(goal) = self.attack_goal(u, target)
            {
                let reach = self.bolt_reach_of(u);
                let in_reach = crate::firebolt::in_reach((u.x, u.z), goal, reach)
                    && self.line_of_fire(u, target);
                let open = u.in_the_open();
                if let Some(vehicle) = self.drives(u) {
                    self.chase(vehicle, goal, in_reach);
                }
                if in_reach {
                    self.units[i].hold();
                    if self.units[i].reload == 0 {
                        self.throw_fire(i, target);
                    }
                }
                if in_reach || !open {
                    continue;
                }
            }
            match (self.attack_goal(&self.units[i], target), target) {
                (Some(_), Target::Unit(t)) if self.waits_beside_duel(&self.units[i], t) => {
                    self.units[i].hold()
                }
                (Some(to), Target::Unit(_)) => {
                    let to = self.attack_way(&self.units[i], target, to);
                    self.units[i].retarget(to)
                }
                (Some(to), Target::Building(_)) => self.units[i].retarget(to),
                (None, _) => {
                    if let Some(vehicle) = self.drives(&self.units[i]) {
                        self.end_chase(vehicle);
                    }
                    self.units[i].go_idle();
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::command::Command;
    use crate::effect::DamageKind;
    use crate::tribes::{Owner, TribeId};
    use crate::unit::{Order, UnitId};

    fn duel(attacker: UnitKind, target: UnitKind) -> (GameMap, UnitId, UnitId) {
        let mut map = GameMap::sandbox_units();
        let s = map.shaman_of(TribeId::Blue).unwrap();
        let at = (s.x.wrapping_add(1024), s.z);
        let a = map.spawn(TribeId::Blue, attacker, at).id;
        let t = map
            .spawn(TribeId::Red, target, (at.0.wrapping_add(6 * 512), at.1))
            .id;
        (map, a, t)
    }

    fn attack(map: &mut GameMap, a: UnitId, t: UnitId) {
        map.apply(&Command::OrderUnit {
            player: TribeId::Blue,
            unit: a,
            order: Order::Attack {
                target: Target::Unit(t),
            },
        });
    }

    #[test]
    fn an_attacker_come_where_its_target_was_goes_on_to_where_it_is_now_less_than_a_cell_off() {
        // A shaman never looks for a fight herself: only the attacker closes in here.
        let (mut map, a, t) = duel(UnitKind::Warrior, UnitKind::Shaman);
        map.units.retain(|u| u.id == a || u.id == t);
        attack(&mut map, a, t);
        let there = map.unit(t).map(|u| (u.x, u.z)).unwrap();
        let u = map.unit_mut(a).unwrap();
        (u.x, u.z) = there;
        map.unit_mut(t).unwrap().z = there.1.wrapping_add(400);
        for _ in 0..12 {
            map.tick();
        }
        let action = map.unit(a).unwrap().action;
        assert!(matches!(action, Action::Challenge { .. }), "{action:?}");
    }

    #[test]
    fn a_target_down_behind_a_building_s_walls_is_awaited_at_its_door() {
        let (mut map, a, t) = duel(UnitKind::Warrior, UnitKind::Brave);
        map.units.retain(|u| u.id == a || u.id == t);
        let at = map.unit(t).map(|u| (u.x, u.z)).unwrap();
        let hut = map.add_building(crate::building::Building::new(
            crate::building::BuildingKind::Hut { size: 1 },
            TribeId::Blue,
            at.0,
            at.1,
            0,
        ));
        map.update_walls();
        let (door, middle) = map.building(hut).map(|b| (b.door(), b.middle())).unwrap();
        attack(&mut map, a, t);
        for _ in 0..200 {
            // Held down in there.
            let u = map.unit_mut(t).unwrap();
            ((u.x, u.z), u.inside, u.action) = (middle, None, Action::Tumbling);
            map.tick();
            let action = map.unit(a).unwrap().action;
            assert!(matches!(action, Action::Attacking { .. }), "{action:?}");
        }
        let u = map.unit(a).unwrap();
        let off = |a: u16, b: u16| crate::unit::torus_delta(a, b).abs();
        assert!(off(u.x, door.0) + off(u.z, door.1) < 128, "at the door");
    }

    #[test]
    fn the_attacker_closes_in_on_a_walking_target() {
        let (mut map, a, t) = duel(UnitKind::Brave, UnitKind::Brave);
        attack(&mut map, a, t);
        assert!(matches!(
            map.unit(a).unwrap().action,
            Action::Attacking { .. }
        ));
        let start = map.unit(t).map(|u| (u.x, u.z)).unwrap();
        let to = (start.0.wrapping_add(4 * 512), start.1);
        map.unit_mut(t)
            .unwrap()
            .order(Order::MoveTo { x: to.0, z: to.1 });
        let caught = (1..400).find(|_| {
            map.tick();
            !matches!(map.unit(a).unwrap().action, Action::Attacking { .. })
        });
        assert!(caught.is_some(), "caught up");
        assert!(matches!(
            map.unit(a).unwrap().action,
            Action::Challenge { .. }
        ));
        let moved = map
            .unit(t)
            .map(|u| crate::map::torus_dist2(start, (u.x, u.z)))
            .unwrap();
        assert!(moved > 2 * 512 * 512, "it had walked off");
    }

    #[test]
    fn chasing_a_target_tumbling_out_of_reach_never_strands_the_attacker() {
        let (mut map, a, t) = duel(UnitKind::Warrior, UnitKind::Brave);
        attack(&mut map, a, t);
        let cell = map.unit(t).unwrap().cell();
        map.no_access.get_or_insert_default().insert(cell);
        map.refresh_blockers();
        for _ in 0..2 * crate::unit::STUCK_WINDOW.get() {
            if let Some(u) = map.unit_mut(t) {
                u.action = Action::Tumbling;
            }
            map.tick();
            assert!(
                !matches!(map.unit(a).unwrap().action, Action::Stranded { .. }),
                "waiting for it to land"
            );
        }
    }

    #[test]
    fn the_attack_stops_when_the_target_dies() {
        let (mut map, a, t) = duel(UnitKind::Warrior, UnitKind::Brave);
        attack(&mut map, a, t);
        map.damage(t, u16::MAX, DamageKind::Lightning, None);
        map.tick();
        assert_eq!(map.unit(a).unwrap().action, Action::Idle);
    }

    #[test]
    fn no_order_attacks_a_wildman_or_its_own() {
        let (mut map, a, t) = duel(UnitKind::Brave, UnitKind::Wildman);
        attack(&mut map, a, t);
        assert_eq!(
            map.unit(a).unwrap().action,
            Action::Idle,
            "a wildman is never a target"
        );
        let (mut map, a, _) = duel(UnitKind::Brave, UnitKind::Brave);
        let own = map.spawn(TribeId::Blue, UnitKind::Brave, (0, 0)).id;
        attack(&mut map, a, own);
        assert_eq!(map.unit(a).unwrap().action, Action::Idle);
    }

    #[test]
    fn a_direct_order_may_attack_an_allys_person() {
        let (mut map, a, t) = duel(UnitKind::Warrior, UnitKind::Brave);
        map.tribes = map
            .tribes
            .clone()
            .with_allies([0b0011, 0b0011, 0b0100, 0b1000]);
        attack(&mut map, a, t);
        assert!(
            matches!(map.unit(a).unwrap().action, Action::Attacking { .. }),
            "no alliance test on the order"
        );
    }

    #[test]
    fn neutral_buildings_are_prayed_at_not_attacked() {
        let (mut map, a, _) = duel(UnitKind::Warrior, UnitKind::Brave);
        let vault = map.add_building(Building::new(
            crate::building::BuildingKind::Vault,
            Owner::Wild,
            70 * 512,
            70 * 512,
            0,
        ));
        let neutral_hut = map.add_building(Building::new(
            crate::building::BuildingKind::Hut { size: 1 },
            Owner::Wild,
            80 * 512,
            80 * 512,
            0,
        ));
        for b in [vault, neutral_hut] {
            map.go_attack(map.unit_index(a).unwrap(), Target::Building(b));
            assert_eq!(map.unit(a).unwrap().action, Action::Idle);
        }
    }

    #[test]
    fn a_preacher_fights_preachers_and_shamans_and_preaches_to_the_rest() {
        for (target, fights) in [
            (UnitKind::Brave, false),
            (UnitKind::Warrior, false),
            (UnitKind::Preacher, true),
            (UnitKind::Shaman, true),
        ] {
            let (mut map, a, t) = duel(UnitKind::Preacher, target);
            // Alone with its target: the preacher's own scan would sit any other enemy it passes first.
            map.units
                .retain(|u| u.owner != crate::tribes::Owner::Tribe(TribeId::Red) || u.id == t);
            attack(&mut map, a, t);
            assert!(
                matches!(map.unit(a).unwrap().action, Action::Attacking { .. }),
                "{target:?}: it sets off"
            );
            let met = (0..300).find_map(|_| {
                map.tick();
                match map.unit(a).unwrap().action {
                    Action::Challenge { .. } | Action::Melee { .. } => Some(true),
                    Action::Preaching(_) => Some(false),
                    _ => None,
                }
            });
            assert_eq!(met, Some(fights), "{target:?}");
        }
    }

    #[test]
    fn an_enemy_building_is_attacked_at_its_door() {
        let (mut map, a, _) = duel(UnitKind::Brave, UnitKind::Brave);
        let id = map.add_building(Building::new(
            crate::building::BuildingKind::Hut { size: 1 },
            TribeId::Red,
            70 * 512,
            70 * 512,
            0,
        ));
        let door = map.building(id).unwrap().door();
        map.go_attack(map.unit_index(a).unwrap(), Target::Building(id));
        assert_eq!(
            map.unit(a).unwrap().action,
            Action::Attacking {
                target: Target::Building(id),
                to: door
            }
        );
    }
}
