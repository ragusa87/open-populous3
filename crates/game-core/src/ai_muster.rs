//! An `ATTACK` force's muster (ai-scripts.md "Attacks and spells"): it gathers at the main drum tower's spot
//! (`SET_DRUM_TOWER_POS`), else the reincarnation site, before it sets off, unless `INT_ATTR_DONT_GROUP_AT_DT` is set;
//! with an `m1` marker it gathers there again on the way, "because units walk at different speeds".

use crate::command::Command;
use crate::map::GameMap;
use crate::time::{Countdown, Ticks};
use crate::tribes::TribeId;
use crate::unit::{Order, Target, UnitId};
use pop3_ai_script::field::InternalVar;
use pop3_format::WORLD_UNITS_PER_CELL;

/// `INT_ATTR_DONT_GROUP_AT_DT`: > 0, no gathering before an attack.
pub const DONT_GROUP_AT_DT: InternalVar = InternalVar(1042);
/// How close to the gathering point counts as there, in cells [guess].
pub const GATHERED_CELLS: u16 = 3;
/// How long the force waits for stragglers before it sets off anyway [guess].
pub const MUSTER_WAIT: Ticks = Ticks::secs(20);

/// A force gathering before its attack.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct Muster {
    pub(crate) target: Target,
    pub(crate) fighters: Vec<UnitId>,
    pub(crate) damage: i32,
    at: (u16, u16),
    left: Countdown,
    /// Where it gathers next (`m1`), before attacking.
    #[serde(default)]
    then: Option<(u16, u16)>,
    /// The script variable it reports into (`SET_ATTACK_VARIABLE`).
    #[serde(default)]
    report: u8,
}

impl GameMap {
    /// Where `owner`'s attack forces gather, None when they set off at once.
    pub(crate) fn ai_muster_point(&self, owner: TribeId) -> Option<(u16, u16)> {
        if self.ai_attr(owner, DONT_GROUP_AT_DT) > 0 {
            return None;
        }
        self.ai_gather_point(owner)
    }

    /// The main drum tower's spot, else the reincarnation site.
    pub(crate) fn ai_gather_point(&self, owner: TribeId) -> Option<(u16, u16)> {
        let i = self.ai_index(owner)?;
        self.ai[i]
            .drum_tower_pos
            .map(|(x, z)| {
                let half = WORLD_UNITS_PER_CELL as u16 / 2;
                (x.wrapping_add(half), z.wrapping_add(half))
            })
            .or_else(|| self.site_of(owner).map(|s| (s.x, s.z)))
    }

    /// Sends `fighters` to `at` and keeps them there until they set off for `then`, else for `target`.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn ai_muster(
        &mut self,
        owner: TribeId,
        at: (u16, u16),
        target: Target,
        fighters: Vec<UnitId>,
        damage: i32,
        then: Option<(u16, u16)>,
        report: u8,
    ) {
        for c in self.move_orders(owner, &fighters, at) {
            self.apply(&c);
        }
        if let Some(i) = self.ai_index(owner) {
            self.ai[i].musters.push(Muster {
                target,
                fighters,
                damage,
                at,
                left: Countdown::new(MUSTER_WAIT),
                then,
                report,
            });
        }
    }

    /// Each gathering force, every turn: once every living fighter is at the point, or the wait is over, it moves on to
    /// gather at its next point, else sets off (`ai_launch`); with nobody left, it is dropped.
    pub(crate) fn tend_ai_musters(&mut self) {
        for i in 0..self.ai.len() {
            let owner = self.ai[i].owner;
            let musters = std::mem::take(&mut self.ai[i].musters);
            let mut waiting = Vec::new();
            for mut m in musters {
                m.fighters
                    .retain(|&u| self.unit(u).is_some_and(crate::unit::Unit::is_alive));
                if m.fighters.is_empty() {
                    self.ai_report(owner, m.report, crate::ai::attack_code::NOBODY_LEFT);
                    continue;
                }
                let late = m.left.tick();
                let here = m.fighters.iter().all(|&u| {
                    self.unit(u).is_some_and(|u| {
                        let cell = |a: u16, b: u16| crate::unit::torus_delta(a, b).unsigned_abs();
                        let reach = GATHERED_CELLS as u32 * WORLD_UNITS_PER_CELL;
                        cell(u.x, m.at.0) <= reach && cell(u.z, m.at.1) <= reach
                    })
                });
                if !(late || here) {
                    waiting.push(m);
                } else if let Some(next) = m.then {
                    self.ai_muster(owner, next, m.target, m.fighters, m.damage, None, m.report);
                } else {
                    self.ai_launch(owner, m.target, m.fighters, m.damage, m.report);
                }
            }
            self.ai[i].musters.extend(waiting);
        }
    }

    /// The force sets off: every fighter attacks `target`.
    pub(crate) fn ai_launch(
        &mut self,
        owner: TribeId,
        target: Target,
        fighters: Vec<UnitId>,
        damage: i32,
        report: u8,
    ) {
        self.ai_order_attack(owner, &fighters, target);
        self.ai_record_sortie(owner, target, fighters, damage, report, Vec::new());
    }

    /// Each of `fighters` attacks `target`, out of the hut or tower it was sent into while the others gathered.
    pub(crate) fn ai_order_attack(&mut self, owner: TribeId, fighters: &[UnitId], target: Target) {
        for &unit in fighters {
            self.ai_bring_out(unit);
            self.apply(&Command::OrderUnit {
                player: owner,
                unit,
                order: Order::Attack { target },
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::{AttackGoal, NativeAi, state};
    use crate::site::ReincarnationSite;
    use crate::terrain::Heightmap;
    use crate::unit::{Action, UnitKind};

    fn two_tribes() -> (GameMap, UnitId, Vec<UnitId>) {
        let mut terrain = Heightmap::new(64);
        for z in 0..64 {
            for x in 0..64 {
                terrain.set(x, z, 100);
            }
        }
        let sites = vec![
            ReincarnationSite::at_cell(TribeId::Blue, (32, 32), 100),
            ReincarnationSite::at_cell(TribeId::Red, (50, 32), 100),
        ];
        let mut map = GameMap::bare("t", terrain, sites);
        map.ai.push(NativeAi::new(TribeId::Blue));
        map.ai_set_state(TribeId::Blue, state::AUTO_ATTACK, true);
        map.ai_set_attr(TribeId::Blue, InternalVar(1025), 1);
        let shaman = map
            .spawn(TribeId::Red, UnitKind::Shaman, (50 * 512, 32 * 512))
            .id;
        let fighters = [(20, 32), (22, 40)]
            .into_iter()
            .map(|(x, z)| {
                map.spawn(TribeId::Blue, UnitKind::Warrior, (x * 512, z * 512))
                    .id
            })
            .collect();
        (map, shaman, fighters)
    }

    fn attacking(map: &GameMap, u: UnitId, target: UnitId) -> bool {
        matches!(map.unit(u).unwrap().action, Action::Attacking { target: Target::Unit(t), .. } if t == target)
    }

    fn near(map: &GameMap, u: UnitId, at: (u16, u16)) -> bool {
        let u = map.unit(u).unwrap();
        let reach = GATHERED_CELLS as i32 * WORLD_UNITS_PER_CELL as i32;
        crate::unit::torus_delta(u.x, at.0).abs() <= reach
            && crate::unit::torus_delta(u.z, at.1).abs() <= reach
    }

    #[test]
    fn the_force_gathers_at_the_site_then_sets_off_together() {
        let (mut map, shaman, fighters) = two_tribes();
        map.ai_attack(TribeId::Blue, TribeId::Red, 2, AttackGoal::Shaman, 999);
        assert!(
            fighters.iter().all(|&f| !attacking(&map, f, shaman)),
            "gathering first"
        );
        let site = map.site_of(TribeId::Blue).map(|s| (s.x, s.z)).unwrap();
        let set_off = (0..MUSTER_WAIT.get()).find(|_| {
            map.tick();
            fighters.iter().all(|&f| attacking(&map, f, shaman))
        });
        assert!(set_off.is_some(), "set off before the wait ran out");
        assert!(
            fighters.iter().all(|&f| near(&map, f, site)),
            "from the site"
        );
    }

    #[test]
    fn the_drum_tower_spot_is_the_gathering_point_and_dont_group_skips_it() {
        let (mut map, shaman, fighters) = two_tribes();
        map.ai_set_drum_tower_pos(TribeId::Blue, (26 * 512, 36 * 512));
        assert_eq!(
            map.ai_muster_point(TribeId::Blue),
            Some((26 * 512 + 256, 36 * 512 + 256))
        );
        map.ai_set_attr(TribeId::Blue, DONT_GROUP_AT_DT, 1);
        assert_eq!(map.ai_muster_point(TribeId::Blue), None);
        map.ai_attack(TribeId::Blue, TribeId::Red, 2, AttackGoal::Shaman, 999);
        assert!(
            fighters.iter().all(|&f| attacking(&map, f, shaman)),
            "off at once"
        );
    }

    #[test]
    fn with_m1_the_force_gathers_there_again_before_attacking() {
        let (mut map, shaman, fighters) = two_tribes();
        let m1 = (40 * 512 + 256, 20 * 512 + 256);
        map.ai_attack_via(
            TribeId::Blue,
            TribeId::Red,
            2,
            AttackGoal::Shaman,
            999,
            Some(m1),
            None,
        );
        let mut regrouped = false;
        let set_off = (0..3 * MUSTER_WAIT.get()).find(|_| {
            map.tick();
            regrouped |= fighters.iter().all(|&f| near(&map, f, m1));
            fighters.iter().all(|&f| attacking(&map, f, shaman))
        });
        assert!(set_off.is_some(), "set off in the end");
        assert!(regrouped, "all at m1 together first");
    }

    #[test]
    fn a_fighter_housed_while_the_others_gather_comes_out_to_attack() {
        use crate::building::{Building, BuildingKind};
        let (mut map, shaman, fighters) = two_tribes();
        let hut = map.add_building(Building::new(
            BuildingKind::Hut { size: 1 },
            TribeId::Blue,
            26 * 512,
            40 * 512,
            0,
        ));
        map.ai_attack(TribeId::Blue, TribeId::Red, 2, AttackGoal::Shaman, 999);
        let site = map.building(hut).map(|b| (b.x, b.z)).unwrap();
        map.apply(&Command::OrderUnit {
            player: TribeId::Blue,
            unit: fighters[1],
            order: Order::Enter { site },
        });
        let mut housed = false;
        for _ in 0..MUSTER_WAIT.get() + 2 {
            map.tick();
            housed |= map.unit(fighters[1]).unwrap().inside.is_some();
        }
        assert!(housed, "in the hut meanwhile");
        let late = map.unit(fighters[1]).unwrap();
        assert!(late.inside.is_none() && attacking(&map, fighters[1], shaman));
    }
}
