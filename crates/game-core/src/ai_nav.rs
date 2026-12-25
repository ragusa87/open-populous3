//! `NAV_CHECK team target_type model remember $v` (rev/ai.md "AI script opcodes: buckets, NAV_CHECK, one-shots,
//! head triggers, flyby end"): whether the tribe's people can walk to an attack target, and with `remember` that
//! target handed to the next `ATTACK`.

use crate::ai::AttackGoal;
use crate::map::GameMap;
use crate::path::{Mobility, nearest_matching};
use crate::tribes::TribeId;
use crate::unit::Target;
use pop3_format::WORLD_UNITS_PER_CELL;

/// `NAV_CHECK`'s answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Nav {
    /// No target, or no own person near the source.
    Nothing = -1,
    Unreachable = 0,
    Reachable = 1,
}

/// How far from the source an own person may stand, in cells [guess: the original's radius is not traced].
pub const SOURCE_CELLS: i64 = 16;

fn cell_of((x, z): (u16, u16)) -> (i32, i32) {
    (
        (x as u32 / WORLD_UNITS_PER_CELL) as i32,
        (z as u32 / WORLD_UNITS_PER_CELL) as i32,
    )
}

impl GameMap {
    /// What `NAV_CHECK` aims at: a building of that kind, else any of the team's [guess: the original picks a random
    /// one; ours the first]; the shaman; for a marker its point, with the unit an `ATTACK` there would take.
    fn ai_nav_target(
        &self,
        owner: TribeId,
        team: TribeId,
        goal: AttackGoal,
    ) -> Option<((u16, u16), Option<Target>)> {
        if let AttackGoal::Marker(m) = goal {
            let at = self.marker_pos(m as i32)?;
            return Some((at, self.ai_attack_target(owner, team, goal)));
        }
        let target = self.ai_attack_target(owner, team, goal).or_else(|| {
            matches!(goal, AttackGoal::Building(Some(_)))
                .then(|| self.ai_attack_target(owner, team, AttackGoal::Building(None)))
                .flatten()
        })?;
        let at = match target {
            Target::Unit(u) => self.unit(u).map(|u| (u.x, u.z))?,
            Target::Building(b) => self.building(b).map(|b| (b.x, b.z))?,
        };
        Some((at, Some(target)))
    }

    /// `NAV_CHECK`: from the own person nearest the source (the attack's gathering point, else the home point)
    /// within `SOURCE_CELLS`, whether a walk reaches the target or a cell next to it. With `remember` and a reachable
    /// target, the next `ATTACK` goes for it.
    pub(crate) fn ai_nav_check(
        &mut self,
        owner: TribeId,
        team: TribeId,
        goal: AttackGoal,
        remember: bool,
    ) -> Nav {
        let Some((at, target)) = self.ai_nav_target(owner, team, goal) else {
            return Nav::Nothing;
        };
        let Some(source) = self.ai_muster_point(owner).or_else(|| self.ai_home(owner)) else {
            return Nav::Nothing;
        };
        let reach = SOURCE_CELLS * WORLD_UNITS_PER_CELL as i64;
        let Some(from) = self
            .units
            .iter()
            .filter(|u| u.owner == owner && u.is_alive() && u.in_the_open())
            .map(|u| (crate::map::torus_dist2(source, (u.x, u.z)), (u.x, u.z)))
            .filter(|&(d, _)| d <= reach * reach)
            .min_by_key(|&(d, _)| d)
            .map(|(_, p)| p)
        else {
            return Nav::Nothing;
        };
        let size = self.terrain.size() as i32;
        let goal_cell = cell_of(at);
        let next_to = |(x, z): (i32, i32)| {
            let d = |a: i32, b: i32| (a - b).rem_euclid(size).min((b - a).rem_euclid(size));
            d(x, goal_cell.0) <= 1 && d(z, goal_cell.1) <= 1
        };
        let found =
            nearest_matching(&self.ground(), Mobility::Walk, cell_of(from), next_to).is_some();
        if !found {
            return Nav::Unreachable;
        }
        if remember && let Some(i) = self.ai_index(owner) {
            self.ai[i].nav_target = target;
        }
        Nav::Reachable
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::{NativeAi, state};
    use crate::site::ReincarnationSite;
    use crate::terrain::Heightmap;
    use crate::unit::UnitKind;
    use pop3_ai_script::field::InternalVar;

    /// Blue's site at (10, 32), red's shaman at (40, 32); with `sea`, sea strips down x = 22..30 and 52..60.
    fn map(sea: bool) -> (GameMap, crate::unit::UnitId) {
        let mut terrain = Heightmap::new(64);
        for z in 0..64 {
            for x in 0..64 {
                let wet = sea && ((22..30).contains(&x) || (52..60).contains(&x));
                terrain.set(x, z, if wet { 0 } else { 100 });
            }
        }
        let sites = vec![
            ReincarnationSite::at_cell(TribeId::Blue, (10, 32), 100),
            ReincarnationSite::at_cell(TribeId::Red, (40, 32), 100),
        ];
        let mut map = GameMap::bare("t", terrain, sites);
        map.ai.push(NativeAi::new(TribeId::Blue));
        map.spawn(TribeId::Blue, UnitKind::Warrior, (11 * 512, 32 * 512));
        let shaman = map
            .spawn(TribeId::Red, UnitKind::Shaman, (40 * 512, 32 * 512))
            .id;
        (map, shaman)
    }

    #[test]
    fn reachable_over_land_not_across_the_sea_and_nothing_without_a_target() {
        let (mut land, _) = map(false);
        assert_eq!(
            land.ai_nav_check(TribeId::Blue, TribeId::Red, AttackGoal::Shaman, false),
            Nav::Reachable
        );
        let (mut sea, _) = map(true);
        assert_eq!(
            sea.ai_nav_check(TribeId::Blue, TribeId::Red, AttackGoal::Shaman, false),
            Nav::Unreachable
        );
        assert_eq!(
            land.ai_nav_check(TribeId::Blue, TribeId::Yellow, AttackGoal::Shaman, false),
            Nav::Nothing
        );
    }

    #[test]
    fn nothing_without_an_own_person_near_the_source() {
        let (mut map, _) = map(false);
        map.units.retain(|u| u.owner != TribeId::Blue);
        map.spawn(TribeId::Blue, UnitKind::Brave, (50 * 512, 10 * 512));
        assert_eq!(
            map.ai_nav_check(TribeId::Blue, TribeId::Red, AttackGoal::Shaman, false),
            Nav::Nothing
        );
    }

    #[test]
    fn a_remembered_target_is_the_next_attacks_once() {
        let (mut map, shaman) = map(false);
        let hut = map
            .place_building(
                TribeId::Red,
                crate::building::BuildingKind::Hut { size: 1 },
                (40 * 512, 20 * 512),
                0,
            )
            .unwrap();
        map.ai_set_state(TribeId::Blue, state::AUTO_ATTACK, true);
        map.ai_set_attr(TribeId::Blue, InternalVar(1025), 1);
        map.ai_set_attr(TribeId::Blue, crate::ai_muster::DONT_GROUP_AT_DT, 1);
        let goal = AttackGoal::Building(None);
        assert_eq!(
            map.ai_nav_check(TribeId::Blue, TribeId::Red, goal, true),
            Nav::Reachable
        );
        let attacking = |map: &GameMap, t: Target| {
            map.units.iter().any(|u| {
                u.owner == TribeId::Blue
                    && matches!(u.action, crate::unit::Action::Attacking { target, .. } if target == t)
            })
        };
        map.ai_attack(TribeId::Blue, TribeId::Red, 1, AttackGoal::Shaman, 999);
        assert!(
            attacking(&map, Target::Building(hut)),
            "the remembered hut, not the shaman"
        );
        map.ai_attack(TribeId::Blue, TribeId::Red, 1, AttackGoal::Shaman, 999);
        map.spawn(TribeId::Blue, UnitKind::Warrior, (11 * 512, 33 * 512));
        map.ai_set_attr(TribeId::Blue, crate::ai_muster::DONT_GROUP_AT_DT, 1);
        map.ai_attack(TribeId::Blue, TribeId::Red, 1, AttackGoal::Shaman, 999);
        assert!(attacking(&map, Target::Unit(shaman)), "used once");
    }
}
