//! `STATE_POPULATE_DRUM_TOWER` (ai-scripts.md "States") and `PUT_PERSON_IN_DT`: a computer tribe mans its drum towers
//! (rev/ai.md "Rally details, the wildmen task's start check, the drum tower garrison, the flyby tooltip", task 7, and
//! "ATTACK, PUT_PERSON_IN_DT and the vehicle tasks" [exe]).

use crate::ai::state;
use crate::building::{BuildingId, BuildingKind, Stage};
use crate::command::Command;
use crate::map::GameMap;

use crate::tribes::TribeId;
use crate::unit::{Order, UnitKind};

/// Who `STATE_POPULATE_DRUM_TOWER` puts in a tower, the nearest of either.
pub const GARRISON_KINDS: [UnitKind; 2] = [UnitKind::Firewarrior, UnitKind::Preacher];

impl GameMap {
    /// One sweep of `STATE_POPULATE_DRUM_TOWER`: the first of the tribe's finished drum towers that is empty or, while
    /// it has a firewarrior, held by someone who is not one, is manned (`ai_man_tower`).
    pub(crate) fn ai_populate_drum_tower(&mut self, owner: TribeId) -> bool {
        {
            if !self.ai_state(owner, state::POPULATE_DRUM_TOWER) {
                return false;
            }
            let has_firewarrior = self
                .units
                .iter()
                .any(|u| u.owner == owner && u.kind == UnitKind::Firewarrior && u.is_alive());
            let tower = self
                .buildings
                .iter()
                .filter(|b| {
                    b.owner == owner
                        && b.kind == BuildingKind::DrumTower
                        && b.stage() == Stage::Built
                })
                .map(|b| b.id)
                .find(|&id| {
                    let mut inside = self.units_inside(id);
                    let held = self.people_inside(id) > 0;
                    !held || (has_firewarrior && inside.all(|u| u.kind != UnitKind::Firewarrior))
                });
            let Some(tower) = tower else {
                return false;
            };
            self.ai_man_tower(owner, tower, &GARRISON_KINDS);
            true
        }
    }

    /// `owner`'s drum tower `tower` manned by one of `allowed`: nothing while it holds one of them or the shaman;
    /// else anyone else inside is put out and the nearest of `allowed`, out in the open or housed, goes in.
    pub(crate) fn ai_man_tower(&mut self, owner: TribeId, tower: BuildingId, allowed: &[UnitKind]) {
        let keeps = |k: UnitKind| k == UnitKind::Shaman || allowed.contains(&k);
        if self.units_inside(tower).any(|u| keeps(u.kind)) {
            return;
        }
        let Some((door, site)) = self.building(tower).map(|b| (b.door(), (b.x, b.z))) else {
            return;
        };
        self.send_out(tower, door, |u| !keeps(u.kind));
        if self.units.iter().any(|u| u.heading_into() == Some(tower)) {
            return;
        }
        let skip = crate::ai_pick::Skip {
            buildings: false,
            training: true,
        };
        // Nobody across the sea [ours]: they would stand stranded where they are.
        let walks = |u: &crate::unit::Unit| {
            let from = u.inside.map_or((u.x, u.z), |i| i.door);
            let cell = (crate::unit::cell_of(from.0), crate::unit::cell_of(from.1));
            self.building(tower)
                .is_some_and(|b| self.walk_leads_in(cell, b))
        };
        let Some(unit) = self.ai_pick_one(site, skip, |u| {
            u.owner == owner
                && walks(u)
                && allowed.contains(&u.kind)
                && !u.statuses.ghost
                && u.aboard.is_none()
                && u.queued_patrol().is_empty()
                && (u.is_free() || u.inside.is_some_and(|i| i.building != tower))
        }) else {
            return;
        };
        self.ai_bring_out(unit);
        self.apply(&Command::OrderUnit {
            player: owner,
            unit,
            order: Order::Enter { site },
        });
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
    fn with_the_state_on_a_firewarrior_goes_in_warriors_and_braves_never() {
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
        assert!(!inside(warrior), "not a kind it takes");
        assert_eq!(map.people_inside(tower), 1);
    }

    fn put_in(
        map: &mut GameMap,
        tower: crate::building::BuildingId,
        kind: UnitKind,
    ) -> crate::unit::UnitId {
        let door = map.building(tower).unwrap().door();
        let id = map.spawn(TribeId::Red, kind, door).id;
        map.unit_mut(id).unwrap().inside = Some(crate::unit::Inside {
            building: tower,
            door,
        });
        id
    }

    #[test]
    fn a_brave_inside_is_put_out_for_the_nearest_firewarrior_or_preacher_a_preacher_is_kept() {
        let (mut map, tower) = map();
        let brave = put_in(&mut map, tower, UnitKind::Brave);
        let preacher = map
            .spawn(TribeId::Red, UnitKind::Preacher, (21 * 512, 22 * 512))
            .id;
        map.ai_man_tower(TribeId::Red, tower, &GARRISON_KINDS);
        assert!(map.units_inside(tower).all(|u| u.id != brave), "put out");
        assert!(map.unit(preacher).unwrap().heading_into() == Some(tower));

        let (mut held, tower) = super::tests::map();
        let preacher = put_in(&mut held, tower, UnitKind::Preacher);
        held.spawn(TribeId::Red, UnitKind::Firewarrior, (21 * 512, 22 * 512));
        held.ai_man_tower(TribeId::Red, tower, &GARRISON_KINDS);
        assert!(held.units_inside(tower).any(|u| u.id == preacher), "kept");
    }

    #[test]
    fn put_person_in_dt_puts_out_another_kind_and_skips_when_held() {
        let (mut map, tower) = map();
        let at = map.building(tower).map(|b| (b.x, b.z)).unwrap();
        let fw = put_in(&mut map, tower, UnitKind::Firewarrior);
        let warrior = map
            .spawn(TribeId::Red, UnitKind::Warrior, (21 * 512, 22 * 512))
            .id;
        map.put_person_in_tower(TribeId::Red, UnitKind::Warrior, at);
        assert!(
            map.units_inside(tower).all(|u| u.id != fw),
            "another kind put out"
        );
        assert!(map.unit(warrior).unwrap().heading_into() == Some(tower));
        map.put_person_in_tower(TribeId::Red, UnitKind::Firewarrior, at);
        assert!(
            map.unit(warrior).unwrap().heading_into() == Some(tower),
            "still"
        );
    }

    #[test]
    fn with_the_computer_off_nobody_goes_in() {
        let (mut map, tower) = map();
        map.spawn(TribeId::Red, UnitKind::Firewarrior, (16 * 512, 26 * 512));
        map.ai_set_state(TribeId::Red, state::POPULATE_DRUM_TOWER, true);
        map.computer_off = true;
        map.run(Ticks::new(300));
        assert_eq!(map.people_inside(tower), 0);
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
