//! `STATE_POPULATE_DRUM_TOWER` (ai-scripts.md "States"): a computer tribe fills its drum towers' garrisons ("filling a
//! drum tower's garrison", rev/ai.md "Native AI": a real task, its rules not traced). [guess: ours sends one idle
//! trained follower into each own finished drum tower with room on every sweep, firewarriors first, then warriors,
//! then preachers, the nearest of its kind]

use crate::ai::state;
use crate::building::{BuildingKind, Stage};
use crate::command::Command;
use crate::map::{GameMap, torus_dist2};
use crate::time::Every;
use crate::tribes::TribeId;
use crate::unit::{Action, Order, UnitKind};

/// How often a tribe tops up its garrisons [guess: the native sweep's period].
pub const GARRISON_EVERY: Every = Every::new(64);
/// Who goes in, first first [guess].
pub const GARRISON_KINDS: [UnitKind; 3] =
    [UnitKind::Firewarrior, UnitKind::Warrior, UnitKind::Preacher];

impl GameMap {
    pub(crate) fn tend_ai_garrisons(&mut self) {
        let owners: Vec<TribeId> = self.ai.iter().map(|a| a.owner).collect();
        for owner in owners {
            if !self.ai_state(owner, state::POPULATE_DRUM_TOWER)
                || !GARRISON_EVERY
                    .fires(self.now, owner.as_u8() as u32 + GARRISON_EVERY.period() / 4)
            {
                continue;
            }
            let towers: Vec<_> = self
                .buildings
                .iter()
                .filter(|b| {
                    b.owner == owner
                        && b.kind == BuildingKind::DrumTower
                        && b.stage() == Stage::Built
                })
                .map(|b| (b.id, (b.x, b.z), b.kind.capacity() as usize))
                .collect();
            for (id, site, capacity) in towers {
                let coming = self
                    .units
                    .iter()
                    .filter(|u| u.heading_into() == Some(id))
                    .count();
                if self.people_inside(id) + coming >= capacity {
                    continue;
                }
                let Some(unit) = GARRISON_KINDS.iter().find_map(|&kind| {
                    self.units
                        .iter()
                        .filter(|u| {
                            u.owner == owner
                                && u.kind == kind
                                && !u.statuses.ghost
                                && matches!(u.action, Action::Idle)
                                && u.is_free()
                                && u.in_the_open()
                                && u.aboard.is_none()
                                && u.queued_patrol().is_empty()
                        })
                        .min_by_key(|u| torus_dist2(site, (u.x, u.z)))
                        .map(|u| u.id)
                }) else {
                    continue;
                };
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
    use crate::building::Building;
    use crate::site::ReincarnationSite;
    use crate::terrain::Heightmap;
    use crate::time::Ticks;

    fn map() -> (GameMap, crate::building::BuildingId) {
        let mut terrain = Heightmap::new(64);
        for z in 0..64 {
            for x in 0..64 {
                terrain.set(x, z, 100);
            }
        }
        let sites = vec![ReincarnationSite::at_cell(TribeId::Red, (20, 20), 100)];
        let mut map = GameMap::bare("t", terrain, sites);
        map.ai.push(NativeAi::new(TribeId::Red));
        let tower = map.add_building(Building::new(
            BuildingKind::DrumTower,
            TribeId::Red,
            24 * 512 + 256,
            20 * 512 + 256,
            0,
        ));
        (map, tower)
    }

    #[test]
    fn with_the_state_on_a_firewarrior_goes_in_before_a_warrior_braves_never() {
        let (mut map, tower) = map();
        let warrior = map
            .spawn(TribeId::Red, UnitKind::Warrior, (21 * 512, 22 * 512))
            .id;
        let fw = map
            .spawn(TribeId::Red, UnitKind::Firewarrior, (16 * 512, 26 * 512))
            .id;
        map.spawn(TribeId::Red, UnitKind::Brave, (23 * 512, 22 * 512));
        map.run(Ticks::new(70));
        assert_eq!(map.people_inside(tower), 0, "off by default");
        map.ai_set_state(TribeId::Red, state::POPULATE_DRUM_TOWER, true);
        map.run(Ticks::new(300));
        let inside = |u| {
            map.unit(u)
                .unwrap()
                .inside
                .is_some_and(|i| i.building == tower)
        };
        assert!(inside(fw));
        assert!(!inside(warrior), "a tower holds one");
        assert_eq!(map.people_inside(tower), 1);
    }

    #[test]
    fn a_tower_without_trained_followers_stays_empty() {
        let (mut map, tower) = map();
        map.spawn(TribeId::Red, UnitKind::Brave, (23 * 512, 22 * 512));
        map.ai_set_state(TribeId::Red, state::POPULATE_DRUM_TOWER, true);
        map.run(Ticks::new(300));
        assert_eq!(map.people_inside(tower), 0);
    }
}
