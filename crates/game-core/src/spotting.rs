//! Spotting (docs/specs/combat.md "Spotting"): people who see an enemy attack it on their own. On its rhythm each
//! fighter that is not busy looks over a square of cells around it, row by row, and goes for the first enemy it finds.

use crate::building::BuildingId;
use crate::coordinator::Link;
use crate::map::GameMap;
use crate::unit::{Action, Target, Unit, UnitId, UnitKind};

/// What the pray order adds to the sight at work ("Auto-attack" [exe], order kind 27).
const PRAYER_SIGHT: u8 = 2;

/// How far `u` looks now, cells; None when it is busy ("Auto-attack" [exe]). Walking on an order, attacking or
/// working, only its own cell (`sight_at_work`, the order bytes of the AI's templates; a self-issued attack's
/// full sight is not modelled [ours]), praying or on its way there `PRAYER_SIGHT` more; idle, hacking at a building, guarding a post (order kind 11) or the shaman
/// (rev/ui.md "A guard's own look"), its full `sight`.
pub fn sight_now(u: &Unit) -> Option<u8> {
    if !u.is_alive() || (!u.in_the_open() && !u.kind.stats().throws) || u.thrown() {
        return None;
    }
    let stats = u.kind.stats();
    match u.action {
        Action::Idle
        | Action::Holding { .. }
        | Action::Hacking { .. }
        | Action::Preaching(_)
        | Action::Guarding { .. }
        | Action::AroundFire { .. } => Some(stats.sight),
        Action::Stranded { .. } | Action::BreakingIn { .. } => Some(0),
        Action::Walking { .. } | Action::Worshipping { .. } if u.prayer().is_some() => {
            Some(stats.sight_at_work + PRAYER_SIGHT)
        }
        Action::Walking { .. }
        | Action::Scattering { .. }
        | Action::Attacking { .. }
        | Action::Queuing { .. }
        | Action::Chopping { .. }
        | Action::PickingUpWood { .. }
        | Action::Flattening { .. }
        | Action::Building { .. }
        | Action::Hammering
        | Action::Worshipping { .. }
        | Action::Grazing { .. }
        | Action::Arson { .. }
        | Action::TreeArson { .. } => Some(stats.sight_at_work),
        Action::Challenge { .. }
        | Action::Melee { .. }
        | Action::Listening { .. }
        | Action::Panicking { .. }
        | Action::OnFire { .. }
        | Action::Tumbling
        | Action::Imprisoned { .. }
        | Action::Freed { .. }
        | Action::Casting { .. }
        | Action::Landing
        | Action::Drowning { .. }
        | Action::Entering { .. }
        | Action::Boarding { .. }
        | Action::Alighting { .. }
        | Action::Throwing { .. }
        | Action::Dying { .. }
        | Action::Dead { .. }
        | Action::BuildingSite(_)
        | Action::Spirit { .. } => None,
        // An Angel of Death never auto-attacks or is auto-attacked (`kind_stats::ANGEL_OF_DEATH.fights` is
        // false, already keeping it off `sight_now`'s own callers' target lists either way); a grabbed victim
        // doesn't look for anyone either.
        Action::Hunting
        | Action::Closing { .. }
        | Action::Carrying { .. }
        | Action::Grabbed { .. }
        | Action::Whirled { .. } => None,
        #[cfg(test)]
        Action::Gathered { .. } => None,
    }
}

/// Kinds that look for a melee to start: the preacher only for a preacher or a shaman (`attack::may_attack`), the
/// firewarrior throws fire instead, the shaman only looks during some orders, spies and wildmen never look.
pub fn looks_for_melee(kind: UnitKind) -> bool {
    matches!(
        kind,
        UnitKind::Brave | UnitKind::Warrior | UnitKind::Preacher
    )
}

impl GameMap {
    /// How far `u` looks this turn, cells across, if it looks at all: a fighter by `sight_now` or from inside
    /// (`indoor_sight`), a reloaded thrower as far as its fire reaches ("Auto-attack" [exe]).
    pub fn looking(&self, u: &Unit) -> Option<u8> {
        let sight = match self.indoor_sight(u) {
            Some(sight) => sight,
            None => sight_now(u)?,
        };
        if u.kind.stats().throws {
            (u.reload == 0 && sight > 0)
                .then(|| crate::firebolt::reach_cells(self.altitude(u), self.in_tower(u)))
        } else {
            looks_for_melee(u.kind).then_some(sight)
        }
    }
}

/// The cells `sight` around `centre` covers, row by row from a corner: a square of `sight` rounded down to even, plus
/// one ("Auto-attack" [exe]).
pub fn square(centre: (i32, i32), sight: u8, size: i32) -> impl Iterator<Item = (i32, i32)> {
    let r = (sight / 2) as i32;
    (-r..=r).flat_map(move |dz| {
        (-r..=r).map(move |dx| {
            (
                (centre.0 + dx).rem_euclid(size),
                (centre.1 + dz).rem_euclid(size),
            )
        })
    })
}

/// The living people outside, by cell: built once for a turn of looking.
pub struct UnitGrid(Vec<((i32, i32), UnitId)>);

impl UnitGrid {
    pub fn new(units: &[Unit]) -> Self {
        let mut cells: Vec<((i32, i32), UnitId)> = units
            .iter()
            .filter(|u| u.is_alive() && u.in_the_open())
            .map(|u| (u.cell(), u.id))
            .collect();
        cells.sort_by_key(|&(cell, id)| (cell.1, cell.0, id));
        UnitGrid(cells)
    }

    /// The people in `cell`, in id order.
    pub fn at(&self, cell: (i32, i32)) -> impl Iterator<Item = UnitId> + '_ {
        let key = (cell.1, cell.0);
        let start = self.0.partition_point(|&(c, _)| (c.1, c.0) < key);
        self.0[start..]
            .iter()
            .take_while(move |&&(c, _)| c == cell)
            .map(|&(_, id)| id)
    }
}

impl GameMap {
    /// On the looking rhythm, fighters that are not busy attack the first enemy they see.
    pub(crate) fn spot_enemies(&mut self) {
        let now = self.now;
        let looks = |u: &Unit| {
            u.kind.stats().look_every.fires(now, 0)
                && if u.kind == UnitKind::Shaman {
                    !u.statuses.ghost && sight_now(u).is_some()
                } else {
                    self.looking(u).is_some_and(|s| s > 0)
                }
        };
        let lookers: Vec<usize> = (0..self.units.len())
            .filter(|&i| looks(&self.units[i]))
            .collect();
        if lookers.is_empty() {
            return;
        }
        let grid = UnitGrid::new(&self.units);
        for i in lookers {
            let found = if self.units[i].kind == UnitKind::Shaman {
                self.priest_seen(i, &grid)
            } else {
                self.first_seen(i, &grid)
            };
            if let Some(target) = found.filter(|&t| !self.units[i].attacks(t)) {
                let home = self
                    .indoor_sight(&self.units[i])
                    .and(self.units[i].inside)
                    .and_then(|x| self.building(x.building))
                    .map(|b| (b.x, b.z));
                if home.is_some() {
                    self.units[i].inside = None;
                }
                let guarding = self.units[i].guard_order();
                let wrecking = self.units[i].action.breaking_into();
                self.go_attack(i, target);
                if let Some(order) = guarding.filter(|_| self.units[i].attacks(target)) {
                    self.units[i].guard_after_fight(order);
                }
                if let Some(site) = home {
                    self.units[i].return_after_fight(site);
                }
                if let Some(b) = wrecking.filter(|_| self.units[i].attacks(target)) {
                    self.units[i].resume_after_fight(Target::Building(b));
                }
                if self.units[i].attacks(target) {
                    self.patrol_joins(i, target);
                }
            }
        }
    }

    /// Those on the same patrol as `i`, who sets off at `target`, go for it too if free to look for one themselves: a
    /// patrol fights together (units.md "Patrol orders" [ours]). Guards round a cell stay each to its own look.
    fn patrol_joins(&mut self, i: usize, target: Target) {
        let u = &self.units[i];
        let Some(point) = u.queued_patrol().front().filter(|&p| {
            self.patrol_points
                .get(p)
                .is_some_and(|p| !matches!(p.action, crate::patrol::PatrolAction::Ring { .. }))
        }) else {
            return;
        };
        let mates: Vec<usize> = (0..self.units.len())
            .filter(|&k| {
                let m = &self.units[k];
                k != i
                    && m.owner == u.owner
                    && m.is_alive()
                    && m.in_the_open()
                    && m.queued_patrol().iter().any(|p| p == point)
                    && matches!(m.action, Action::Idle | Action::Walking { .. })
                    && (looks_for_melee(m.kind) || m.kind.stats().throws)
            })
            .collect();
        for k in mates {
            self.go_attack(k, target);
        }
    }

    /// How far someone inside looks, round where it stands there, to walk out and fight what it sees (rev/combat.md
    /// "Occupants defending their building", "Training huts and vehicle huts" [exe]): housed, its full look; at a
    /// vehicle hut, as when at work, enemy people only; nobody else inside looks.
    fn indoor_sight(&self, u: &Unit) -> Option<u8> {
        if self.housed(u) {
            Some(u.kind.stats().sight)
        } else {
            self.at_vehicle_hut(u).then(|| u.kind.stats().sight_at_work)
        }
    }

    /// Whether `u` is one of a finished vehicle hut's crew, inside it.
    fn at_vehicle_hut(&self, u: &Unit) -> bool {
        u.is_alive()
            && u.aboard.is_none()
            && matches!(
                u.action,
                Action::Idle | Action::Building { .. } | Action::Hammering
            )
            && u.kind != UnitKind::Shaman
            && u.inside
                .and_then(|i| self.building(i.building))
                .is_some_and(|b| {
                    b.stage() == crate::building::Stage::Built
                        && crate::vehicle::VehicleKind::made_by(b.kind).is_some()
                })
    }

    /// Whether `u` lives in a hut, idle there.
    pub fn housed(&self, u: &Unit) -> bool {
        u.is_alive()
            && u.aboard.is_none()
            && u.action == Action::Idle
            && u.kind != UnitKind::Shaman
            && u.inside
                .and_then(|i| self.building(i.building))
                .is_some_and(|b| matches!(b.kind, crate::building::BuildingKind::Hut { .. }))
    }

    /// The shaman's own look (rev/combat.md "Auto-attack", "The shaman's own look" [exe]): only while she attacks
    /// on an order (at a building, between its hacking spots, never while she hacks: measured), the first free enemy preacher or shaman in her square (her own cell: sight at work 1, the AI
    /// templates' flag; a player's order's flag is not traced) - not fighting, not listening, visible, not allied,
    /// not a spy fooling her. Ordinary enemies she ignores.
    fn priest_seen(&self, i: usize, grid: &UnitGrid) -> Option<Target> {
        let u = &self.units[i];
        if self.armageddon().is_some()
            || !matches!(
                u.action,
                Action::Attacking { .. } | Action::BreakingIn { .. }
            )
        {
            return None;
        }
        let size = self.terrain.size() as i32;
        square(u.cell(), u.kind.stats().sight_at_work, size).find_map(|cell| {
            grid.at(cell)
                .filter_map(|id| self.unit(id))
                .find(|t| {
                    matches!(t.kind, UnitKind::Preacher | UnitKind::Shaman)
                        && t.owner != u.owner
                        && crate::attack::may_attack(u, t)
                        && self.linked(t).is_none()
                        && !t.locked()
                        && !t.statuses.invisible.is_on()
                        && !t.fools(u.owner)
                        && !self.tribes.allied(u.owner, t.owner)
                })
                .map(|t| Target::Unit(t.id))
        })
    }

    /// The first enemy unit `i` sees, cell by cell: a person to fight, else (when idle) one already fighting or a
    /// building. An invisible person is skipped entirely (traced, rev/spell-effects.md "Per spell" 6): this is
    /// auto-targeting only, a player who already has their id can still order an attack on them directly
    /// (`attack::may_attack`, untraced either way). Someone listening to a sermon is fair game for a third party
    /// (`third_party_to_sermon`), which ends its sermon. A wildman (0xFF tribeless) is excluded here too, confirmed
    /// (rev/people.md "Wildmen"): `attack::may_attack` itself no longer excludes one, since an explicit
    /// player order is allowed through, so the scan must filter it out on its own. During Armageddon no shaman is
    /// auto-attacked, nor auto-attacks: the fighters settle it (armageddon.rs).
    fn first_seen(&self, i: usize, grid: &UnitGrid) -> Option<Target> {
        let u = &self.units[i];
        let arena = self.armageddon().is_some();
        if arena && u.kind == UnitKind::Shaman {
            return None;
        }
        let sight = self.looking(u)?;
        let throws = u.kind.stats().throws;
        let idle = matches!(u.action, Action::Idle | Action::Holding { .. })
            && !throws
            && !self.at_vehicle_hut(u);
        let size = self.terrain.size() as i32;
        square(u.cell(), sight, size).find_map(|cell| {
            // A ghost's own auto-target scan is restricted to enemy ghosts and enemy shamans only
            // (docs/plans/ghost.md, rev/spell-effects.md: "the real new combat mechanic").
            let people = grid.at(cell).filter_map(|id| self.unit(id)).filter(|t| {
                (crate::attack::may_attack(u, t) || crate::attack::may_shoot(u, t))
                    && t.kind != UnitKind::Wildman
                    && (!t.locked() || self.third_party_to_sermon(u, t))
                    && !t.statuses.invisible.is_on()
                    && !t.fools(u.owner)
                    && !self.tribes.allied(u.owner, t.owner)
                    && !(arena && t.kind == UnitKind::Shaman)
                    && (!u.statuses.ghost || t.statuses.ghost || t.kind == UnitKind::Shaman)
                    && (!throws || self.line_of_fire(u, Target::Unit(t.id)))
            });
            let mut fighting = None;
            for t in people {
                match self.linked(t) {
                    _ if throws => return Some(Target::Unit(t.id)),
                    Some(Link::Melee(_)) if idle && fighting.is_none() => {
                        fighting = Some(Target::Unit(t.id))
                    }
                    Some(Link::Melee(_)) => {}
                    _ => return Some(Target::Unit(t.id)),
                }
            }
            fighting.or_else(|| {
                if idle {
                    self.building_in(u, cell).map(Target::Building)
                } else {
                    None
                }
            })
        })
    }

    /// Whether `t` listens to a sermon whose preacher is neither `u`'s tribe nor its ally: ordinary attacks reach a
    /// mid-sermon candidate (rev/preach.md "Preacher conversion": 8 of 71 sermons ended so) [guess: whose
    /// fighters those were is not traced; the preacher's own side leaving its listeners alone is ours, else its
    /// converts and guards would undo every sermon near them].
    fn third_party_to_sermon(&self, u: &Unit, t: &Unit) -> bool {
        let Action::Listening { preacher, .. } = t.action else {
            return false;
        };
        self.unit(preacher)
            .is_some_and(|p| p.owner != u.owner && !self.tribes.allied(u.owner, p.owner))
    }

    /// An enemy building `u` may wear down standing on `cell`.
    fn building_in(&self, u: &Unit, cell: (i32, i32)) -> Option<BuildingId> {
        let centre = crate::slots::cell_centre(cell);
        self.buildings
            .iter()
            .find(|b| b.covers(centre, 0) && crate::attack::may_attack_building(u, b))
            .map(|b| b.id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::time::{Tick, Ticks};
    use crate::tribes::{Owner, TribeId};

    /// A brave of tribe 0 standing idle, and one of tribe 1 `gap` cells east of it.
    fn watch(gap: i32) -> (GameMap, UnitId, UnitId) {
        let mut map = GameMap::sandbox_units();
        let s = map.shaman_of(TribeId::Blue).unwrap();
        let at = (s.x.wrapping_add(1024), s.z.wrapping_add(3 * 512));
        let a = map.spawn(TribeId::Blue, UnitKind::Brave, at).id;
        let t = map
            .spawn(
                TribeId::Red,
                UnitKind::Brave,
                (at.0.wrapping_add((gap * 512) as u16), at.1),
            )
            .id;
        (map, a, t)
    }

    fn attacking(map: &GameMap, u: UnitId) -> Option<Target> {
        match map.unit(u)?.action {
            Action::Attacking { target, .. } => Some(target),
            _ => None,
        }
    }

    #[test]
    fn a_patrol_goes_for_an_enemy_one_of_them_sees_others_do_not() {
        use crate::command::Command;
        let (mut map, brave, enemy) = watch(-3);
        let at = map.unit(brave).map(|u| (u.x, u.z)).unwrap();
        let far = (at.0.wrapping_sub(10 * 512), at.1);
        map.units.retain(|u| u.id != brave);
        let spotter = map.spawn(TribeId::Blue, UnitKind::Warrior, at).id;
        let mate = map.spawn(TribeId::Blue, UnitKind::Warrior, far).id;
        let other = map.spawn(TribeId::Blue, UnitKind::Warrior, far).id;
        for at in [far, (far.0, far.1.wrapping_add(4 * 512))] {
            let (player, units) = (TribeId::Blue, vec![spotter, mate]);
            map.apply(&if at == far {
                Command::SetPatrol { player, units, at }
            } else {
                Command::AddPatrolPoint { player, units, at }
            });
        }
        let joins = (0..60).any(|_| {
            map.tick();
            attacking(&map, mate) == Some(Target::Unit(enemy))
        });
        let (s, m) = (map.unit(spotter).unwrap(), map.unit(mate).unwrap());
        assert!(joins, "{:?} {:?}", s.action, m.action);
        assert!(
            !matches!(s.action, Action::Walking { .. }),
            "{:?}",
            s.action
        );
        assert_eq!(attacking(&map, other), None, "not of the patrol");
    }

    #[test]
    fn a_vehicle_hut_s_crew_comes_out_for_an_enemy_on_its_own_cell_only() {
        use crate::building::{Building, BuildingKind};
        for (kind, near, comes) in [
            (BuildingKind::BoatHut, true, true),
            (BuildingKind::BoatHut, false, false),
            (BuildingKind::WarriorTraining, true, false),
        ] {
            let mut map = GameMap::sandbox_units();
            map.units.clear();
            let hut = map.add_building(Building::new(kind, TribeId::Blue, 70 * 512, 70 * 512, 0));
            let (door, middle) = map.building(hut).map(|b| (b.door(), b.middle())).unwrap();
            let crew = map.spawn(TribeId::Blue, UnitKind::Brave, middle).id;
            map.unit_mut(crew).unwrap().inside = Some(crate::unit::Inside {
                building: hut,
                door,
            });
            let at = if near {
                middle
            } else {
                (middle.0.wrapping_add(1024), middle.1)
            };
            let enemy = map.spawn(TribeId::Red, UnitKind::Brave, at).id;
            for _ in 0..16 {
                map.now = map.now.next();
                map.spot_enemies();
            }
            let u = map.unit(crew).unwrap();
            assert_eq!(u.attacks(Target::Unit(enemy)), comes, "{kind:?} {near}");
            assert_eq!(u.inside.is_none(), comes, "{kind:?} {near}");
        }
    }

    #[test]
    fn someone_praying_sees_the_next_cell_and_goes_back_to_pray_after_the_fight() {
        let praying = |gap| {
            let (mut map, a, t) = watch(gap);
            let i = map.units.iter().position(|u| u.id == a).unwrap();
            let mut totem = crate::totem::Totem::new(
                crate::totem::TotemKind::StoneHead,
                (map.units[i].x, map.units[i].z),
            );
            totem.pray_time = u16::MAX;
            let at = crate::unit::WorshipAt::Totem {
                id: map.add_totem(totem),
            };
            map.units[i].action = Action::Worshipping { at };
            // The enemy stays where it is.
            map.units.iter_mut().find(|u| u.id == t).unwrap().action = Action::Hammering;
            map.run(Ticks::new(4));
            (map, a, t, at)
        };
        let (map, a, _, at) = praying(2);
        assert_eq!(map.unit(a).unwrap().action, Action::Worshipping { at });
        let (mut map, a, t, at) = praying(1);
        assert_ne!(map.unit(a).unwrap().action, Action::Worshipping { at });
        map.units.retain(|u| u.id != t);
        let back = (0..400).any(|_| {
            map.tick();
            map.unit(a).unwrap().action == Action::Worshipping { at }
        });
        assert!(back, "{:?}", map.unit(a).unwrap().action);
    }

    #[test]
    fn a_brave_sees_two_cells_away_not_three() {
        let (mut map, a, _) = watch(2);
        map.run(Ticks::new(4));
        assert!(
            map.unit(a).is_some_and(|u| u.action != Action::Idle),
            "it went for the enemy"
        );
        let (mut map, a, _) = watch(3);
        map.run(Ticks::new(4));
        assert_eq!(attacking(&map, a), None);
    }

    #[test]
    fn the_automatic_scan_never_picks_a_wildman_even_in_reach() {
        let (mut map, a, t) = watch(1);
        map.unit_mut(t).unwrap().kind = UnitKind::Wildman;
        map.run(Ticks::new(4));
        assert_eq!(
            attacking(&map, a),
            None,
            "the scan skips it, unlike an explicit order (attack.rs)"
        );
    }

    #[test]
    fn a_ghosts_own_scan_only_goes_for_an_enemy_ghost_or_shaman() {
        let (mut map, a, _) = watch(1);
        map.unit_mut(a).unwrap().statuses.ghost = true;
        map.run(Ticks::new(4));
        assert_eq!(
            attacking(&map, a),
            None,
            "an ordinary enemy brave: not a valid target for a ghost's own scan"
        );

        let (mut map, a, t) = watch(1);
        map.unit_mut(a).unwrap().statuses.ghost = true;
        map.unit_mut(t).unwrap().statuses.ghost = true;
        map.run(Ticks::new(4));
        assert_eq!(
            attacking(&map, a),
            Some(Target::Unit(t)),
            "an enemy ghost: a valid target"
        );

        let (mut map, a, t) = watch(1);
        map.unit_mut(a).unwrap().statuses.ghost = true;
        map.unit_mut(t).unwrap().kind = UnitKind::Shaman;
        map.run(Ticks::new(4));
        assert_eq!(
            attacking(&map, a),
            Some(Target::Unit(t)),
            "an enemy shaman: a valid target even un-ghosted"
        );
    }

    #[test]
    fn a_preacher_fights_a_preacher_it_sees_never_a_brave() {
        let (mut map, a, t) = watch(1);
        map.unit_mut(a).unwrap().kind = UnitKind::Preacher;
        map.run(Ticks::new(4));
        assert_ne!(
            attacking(&map, a),
            Some(Target::Unit(t)),
            "a brave is no fight for a preacher"
        );
        let (mut map, a, t) = watch(1);
        map.unit_mut(a).unwrap().kind = UnitKind::Preacher;
        map.unit_mut(t).unwrap().kind = UnitKind::Preacher;
        map.run(Ticks::new(4));
        assert!(
            map.linked(map.unit(t).unwrap()).is_some()
                || attacking(&map, a) == Some(Target::Unit(t))
        );
    }

    #[test]
    fn row_by_row_from_a_corner() {
        let cells: Vec<_> = square((10, 10), 3, 128).collect();
        assert_eq!(cells.len(), 9, "3 rounds down to 2: a 3 × 3 square");
        assert_eq!((cells[0], cells[1], cells[8]), ((9, 9), (10, 9), (11, 11)));
        assert_eq!(
            square((0, 0), 1, 128).collect::<Vec<_>>(),
            [(0, 0)],
            "its own cell only"
        );
        assert!(
            square((0, 0), 5, 128).any(|c| c == (126, 126)),
            "across the map's edge"
        );
    }

    #[test]
    fn who_looks_how_far() {
        let (map, a, _) = watch(9);
        let mut u = map.unit(a).unwrap().clone();
        assert_eq!(sight_now(&u), Some(5));
        u.action = Action::Walking { to: (0, 0) };
        assert_eq!(sight_now(&u), Some(1), "walking on an order: its own cell");
        u.action = Action::Hammering;
        assert_eq!(sight_now(&u), Some(1), "working: its own cell");
        u.action = Action::AroundFire {
            fire: (0, 0),
            point: 0,
            stepping: false,
            spot: None,
        };
        assert_eq!(sight_now(&u), Some(5), "guarding a post");
        u.action = Action::Panicking {
            away: (1, 0),
            left: crate::time::Countdown::new(Ticks::new(3)),
        };
        assert_eq!(sight_now(&u), None, "busy");
        assert!(
            !looks_for_melee(UnitKind::Spy)
                && !looks_for_melee(UnitKind::Wildman)
                && looks_for_melee(UnitKind::Warrior)
                && looks_for_melee(UnitKind::Preacher)
        );
    }

    /// The Blue shaman attacking a cell, with a Red unit of `kind` standing on her cell.
    fn shaman_on_attack(kind: UnitKind) -> (GameMap, UnitId, UnitId) {
        let mut map = GameMap::sandbox_units();
        let s = map.shaman_of(TribeId::Blue).unwrap();
        let (sid, at) = (s.id, (s.x, s.z));
        let t = map.spawn(TribeId::Red, kind, at).id;
        let far = (at.0.wrapping_add(10 * 512), at.1);
        let foe = map.spawn(TribeId::Red, UnitKind::Brave, far).id;
        map.unit_mut(sid).unwrap().attack(Target::Unit(foe), far);
        map.now = Tick::from_wire(4);
        (map, sid, t)
    }

    #[test]
    fn the_attacking_shaman_switches_to_an_enemy_preacher_on_her_cell() {
        let (mut map, s, t) = shaman_on_attack(UnitKind::Preacher);
        map.spot_enemies();
        assert_eq!(attacking(&map, s), Some(Target::Unit(t)));
    }

    #[test]
    fn the_shaman_ignores_an_ordinary_enemy_and_never_looks_when_not_attacking() {
        let (mut map, s, t) = shaman_on_attack(UnitKind::Brave);
        map.spot_enemies();
        assert_ne!(attacking(&map, s), Some(Target::Unit(t)));
        let (mut map, s, _) = shaman_on_attack(UnitKind::Preacher);
        map.unit_mut(s).unwrap().action = Action::Idle;
        map.spot_enemies();
        assert_eq!(attacking(&map, s), None);
    }

    #[test]
    fn a_reloaded_firewarrior_looks_as_far_as_it_throws() {
        let (mut map, a, _) = watch(4);
        map.unit_mut(a).unwrap().kind = UnitKind::Firewarrior;
        let u = map.unit(a).unwrap().clone();
        assert_eq!(
            map.looking(&u),
            Some(crate::firebolt::reach_cells(map.altitude(&u), false))
        );
        map.unit_mut(a).unwrap().reload = 3;
        assert_eq!(map.looking(map.unit(a).unwrap()), None, "reloading");
        map.unit_mut(a).unwrap().reload = 0;
        map.run(Ticks::new(4));
        let thrown_at = match map.unit(a).unwrap().action {
            Action::Throwing {
                target: Target::Unit(x),
                ..
            }
            | Action::Attacking {
                target: Target::Unit(x),
                ..
            } => map.unit(x),
            _ => None,
        };
        assert!(
            thrown_at.is_some_and(|x| x.owner != Owner::Tribe(TribeId::Blue)),
            "throws at the first enemy it sees"
        );
    }

    #[test]
    fn a_listener_mid_sermon_is_picked_by_a_third_tribe_not_the_preachers() {
        let mut map = GameMap::sandbox_units().seeded(11);
        let s = map.shaman_of(TribeId::Blue).unwrap();
        let centre = |c: u16| (c / 512) * 512 + 256;
        let at = (
            centre(s.x.wrapping_add(1024)),
            centre(s.z.wrapping_sub(15 * 512)),
        );
        map.spawn(TribeId::Blue, UnitKind::Preacher, at);
        // At the far edge of the preacher's 3 x 3 square: someone can challenge it from outside the square.
        let l = map
            .spawn(
                TribeId::Red,
                UnitKind::Warrior,
                (at.0.wrapping_add(740), at.1),
            )
            .id;
        let listening =
            |m: &GameMap| matches!(m.unit(l).map(|u| u.action), Some(Action::Listening { .. }));
        (1..10)
            .find(|_| {
                map.tick();
                listening(&map)
            })
            .expect("sat down");
        let a = map
            .spawn(
                TribeId::Yellow,
                UnitKind::Brave,
                (at.0.wrapping_add(740 + 700), at.1),
            )
            .id;
        let own = map
            .spawn(
                TribeId::Blue,
                UnitKind::Brave,
                (at.0.wrapping_add(740), at.1.wrapping_add(2 * 512)),
            )
            .id;
        (1..60)
            .find(|_| {
                map.tick();
                !listening(&map)
            })
            .expect("a third tribe's brave goes for it, which ends its sermon");
        assert!(
            map.unit(a).is_some_and(|u| matches!(
                u.action,
                Action::Challenge { .. } | Action::Melee { .. }
            )),
            "{:?}",
            map.unit(a).map(|u| u.action)
        );
        assert_ne!(
            attacking(&map, own),
            Some(Target::Unit(l)),
            "the preacher's own side leaves its listener alone"
        );
    }

    #[test]
    fn the_grid_finds_people_by_cell() {
        let (map, a, t) = watch(2);
        let grid = UnitGrid::new(&map.units);
        let (ca, ct) = (map.unit(a).unwrap().cell(), map.unit(t).unwrap().cell());
        assert!(grid.at(ca).any(|id| id == a));
        assert_eq!(grid.at(ct).collect::<Vec<_>>(), [t]);
    }
}
