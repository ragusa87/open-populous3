//! New converts (rev/ai.md "Wood, housing, converts and spare defenders (tasks 1, 3, 5, 15)" [exe]): a wildman made
//! a brave by the Convert spell, or someone won by a sermon, is marked new (`Unit::fresh`). A computer tribe with
//! `STATE_BRING_NEW_PEOPLE_BACK` sends its new people to its home point (task 5, the goal sweep's last resort);
//! otherwise, any tribe's, the mark goes once the person has idled `FRESH_IDLE` turns, the person walking to its
//! tribe's nearest drum tower door, or its tribe's position, when `FAR_CELLS` or more away.

use crate::ai::state;
use crate::building::{BuildingKind, Stage};
use crate::command::Command;
use crate::map::GameMap;
use crate::tribes::TribeId;
use crate::unit::{Order, UnitId};

/// Idle turns after which a new person's mark goes.
pub const FRESH_IDLE: u16 = 256;
/// How far (cells, on either axis) from its tribe's tower or position a new person walks back.
pub const FAR_CELLS: i32 = 16;

impl GameMap {
    /// `STATE_BRING_NEW_PEOPLE_BACK`, one sweep: every new person of the tribe walks to the home point, its mark
    /// cleared; whether anyone was.
    pub(crate) fn ai_bring_new_people_back(&mut self, owner: TribeId) -> bool {
        if !self.ai_state(owner, state::BRING_NEW_PEOPLE_BACK) {
            return false;
        }
        let Some(home) = self.ai_home(owner) else {
            return false;
        };
        let fresh: Vec<UnitId> = self
            .units
            .iter()
            .filter(|u| u.owner == owner && u.fresh && u.is_alive())
            .map(|u| u.id)
            .collect();
        for &id in &fresh {
            if let Some(u) = self.unit_mut(id) {
                u.fresh = false;
            }
            self.apply(&Command::OrderUnit {
                player: owner,
                unit: id,
                order: Order::MoveTo {
                    x: home.0,
                    z: home.1,
                },
            });
        }
        !fresh.is_empty()
    }

    /// Where `owner`'s new people idle back to: its nearest finished drum tower's door, else its position (its
    /// reincarnation site).
    fn fresh_rest_point(&self, owner: TribeId, from: (u16, u16)) -> Option<(u16, u16)> {
        self.buildings
            .iter()
            .filter(|b| {
                b.owner == owner && b.kind == BuildingKind::DrumTower && b.stage() == Stage::Built
            })
            .map(|b| b.door())
            .min_by_key(|&d| crate::map::torus_dist2(from, d))
            .or_else(|| self.site_of(owner).map(|s| (s.x, s.z)))
    }

    /// Every turn, every tribe: a new person idle `FRESH_IDLE` turns loses its mark, walking back
    /// (`fresh_rest_point`) when `FAR_CELLS` or more away.
    pub(crate) fn tend_converts(&mut self) {
        for i in 0..self.units.len() {
            let u = &self.units[i];
            if !u.fresh || u.idle_ticks() < FRESH_IDLE {
                continue;
            }
            let (at, owner) = ((u.x, u.z), u.owner.tribe());
            self.units[i].fresh = false;
            let Some(owner) = owner else {
                continue;
            };
            let Some(to) = self.fresh_rest_point(owner, at) else {
                continue;
            };
            let far = |a: u16, b: u16| {
                crate::unit::torus_delta(a, b).abs()
                    >= FAR_CELLS * pop3_format::WORLD_UNITS_PER_CELL as i32
            };
            if far(at.0, to.0) || far(at.1, to.1) {
                self.units[i].order(Order::MoveTo { x: to.0, z: to.1 });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::NativeAi;
    use crate::site::ReincarnationSite;
    use crate::terrain::Heightmap;
    use crate::time::Ticks;
    use crate::unit::UnitKind;

    fn map() -> GameMap {
        let mut terrain = Heightmap::new(64);
        for z in 0..64 {
            for x in 0..64 {
                terrain.set(x, z, 100);
            }
        }
        let sites = vec![ReincarnationSite::at_cell(TribeId::Red, (10, 10), 100)];
        let mut map = GameMap::bare("t", terrain, sites);
        map.ai.push(NativeAi::new(TribeId::Red));
        map
    }

    #[test]
    fn task_5_sends_the_new_people_home_and_clears_their_mark() {
        let mut map = map();
        let new = map
            .spawn(TribeId::Red, UnitKind::Brave, (40 * 512, 40 * 512))
            .id;
        map.unit_mut(new).unwrap().fresh = true;
        let old = map
            .spawn(TribeId::Red, UnitKind::Brave, (41 * 512, 40 * 512))
            .id;
        assert!(
            !map.ai_bring_new_people_back(TribeId::Red),
            "off by default"
        );
        map.ai_set_state(TribeId::Red, state::BRING_NEW_PEOPLE_BACK, true);
        assert!(map.ai_bring_new_people_back(TribeId::Red));
        assert!(!map.unit(new).unwrap().fresh);
        assert!(map.unit(new).unwrap().action != crate::unit::Action::Idle);
        assert_eq!(
            map.unit(old).unwrap().action,
            crate::unit::Action::Idle,
            "only the new"
        );
        assert!(
            !map.ai_bring_new_people_back(TribeId::Red),
            "nobody new left"
        );
    }

    #[test]
    fn an_idle_new_person_far_from_its_tribe_walks_back_after_256_turns() {
        let mut map = map();
        let far = map
            .spawn(TribeId::Red, UnitKind::Brave, (40 * 512, 10 * 512))
            .id;
        let near = map
            .spawn(TribeId::Red, UnitKind::Brave, (14 * 512, 10 * 512))
            .id;
        for id in [far, near] {
            map.unit_mut(id).unwrap().fresh = true;
        }
        map.run(Ticks::new(FRESH_IDLE as u32 - 10));
        assert!(map.unit(far).unwrap().fresh, "not yet");
        map.run(Ticks::new(20));
        assert!(!map.unit(far).unwrap().fresh && !map.unit(near).unwrap().fresh);
        assert!(map.unit(far).unwrap().x / 512 < 40, "walking back");
    }
}
