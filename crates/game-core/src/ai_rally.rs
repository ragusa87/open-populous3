//! A computer tribe's idle followers stand round its main drum tower's spot (`SET_DRUM_TOWER_POS`): seen live on level
//! 25 (red builds its tower, the shaman goes in, followers gather round), no rule traced. [guess: ours brings its idle
//! trained followers inside its base watch back there on the native sweep's rhythm, half a sweep after it]

use crate::map::{GameMap, torus_dist2};
use crate::time::Every;
use crate::tribes::TribeId;
use crate::unit::{Action, UnitId, UnitKind};
use pop3_format::WORLD_UNITS_PER_CELL;

/// How often idle followers are brought back [guess: the native sweep's period].
pub const RALLY_EVERY: Every = Every::new(64);
/// Followers this close to the spot, in cells, already stand round it [guess].
pub const STAND_CELLS: i64 = 5;

impl GameMap {
    /// The drum tower spot's centre, once the tribe has a finished drum tower within `STAND_CELLS` of it.
    fn ai_rally_point(&self, owner: TribeId) -> Option<(u16, u16)> {
        let i = self.ai_index(owner)?;
        let half = WORLD_UNITS_PER_CELL as u16 / 2;
        let at = self.ai[i]
            .drum_tower_pos
            .map(|(x, z)| (x.wrapping_add(half), z.wrapping_add(half)))?;
        let reach = STAND_CELLS * WORLD_UNITS_PER_CELL as i64;
        self.buildings
            .iter()
            .any(|b| {
                b.owner == owner
                    && b.kind == crate::building::BuildingKind::DrumTower
                    && b.stage() == crate::building::Stage::Built
                    && torus_dist2(at, (b.x, b.z)) <= reach * reach
            })
            .then_some(at)
    }

    /// `owner`'s idle trained followers (not braves) in the open inside its base watch, farther than `STAND_CELLS`
    /// from `at` and not standing on one of its guard markers.
    fn ai_strays(&self, owner: TribeId, at: (u16, u16)) -> Vec<UnitId> {
        let Some(i) = self.ai_index(owner) else {
            return Vec::new();
        };
        let markers: Vec<(u8, u8)> = self.ai[i]
            .guards
            .markers_of([0, 1, 2, 3])
            .into_iter()
            .filter_map(|m| self.marker_cell(m))
            .collect();
        let cell = |(x, z): (u16, u16)| {
            (
                (x as u32 / WORLD_UNITS_PER_CELL) as u8,
                (z as u32 / WORLD_UNITS_PER_CELL) as u8,
            )
        };
        let near = STAND_CELLS * WORLD_UNITS_PER_CELL as i64;
        self.units
            .iter()
            .filter(|u| {
                u.owner == owner
                    && UnitKind::FOLLOWERS.contains(&u.kind)
                    && u.kind != UnitKind::Brave
                    && !u.statuses.ghost
                    && matches!(u.action, Action::Idle)
                    && u.is_free()
                    && u.post().is_none()
                    && u.in_the_open()
                    && u.work.is_none()
                    && u.aboard.is_none()
                    && u.queued_patrol().is_empty()
                    && torus_dist2(at, (u.x, u.z)) > near * near
                    && self.in_base_watch(owner, (u.x, u.z))
                    && !markers.contains(&cell((u.x, u.z)))
            })
            .map(|u| u.id)
            .collect()
    }

    pub(crate) fn tend_ai_rally(&mut self) {
        let owners: Vec<TribeId> = self.ai.iter().map(|a| a.owner).collect();
        for owner in owners {
            if !RALLY_EVERY.fires(self.now, owner.as_u8() as u32 + RALLY_EVERY.period() / 2) {
                continue;
            }
            let Some(at) = self.ai_rally_point(owner) else {
                continue;
            };
            let strays = self.ai_strays(owner, at);
            for c in self.move_orders(owner, &strays, at) {
                self.apply(&c);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::NativeAi;
    use crate::building::BuildingKind;
    use crate::site::ReincarnationSite;
    use crate::terrain::Heightmap;

    fn red_with_tower(built: bool) -> GameMap {
        let mut terrain = Heightmap::new(64);
        for z in 0..64 {
            for x in 0..64 {
                terrain.set(x, z, 100);
            }
        }
        let sites = vec![ReincarnationSite::at_cell(TribeId::Red, (20, 20), 100)];
        let mut map = GameMap::bare("t", terrain, sites);
        map.ai.push(NativeAi::new(TribeId::Red));
        map.ai_set_drum_tower_pos(TribeId::Red, (24 * 512, 20 * 512));
        if built {
            map.add_building(crate::building::Building::new(
                BuildingKind::DrumTower,
                TribeId::Red,
                24 * 512 + 256,
                20 * 512 + 256,
                0,
            ));
        } else {
            map.place_building(
                TribeId::Red,
                BuildingKind::DrumTower,
                (24 * 512, 20 * 512),
                0,
            )
            .unwrap();
        }
        map
    }

    fn rally(map: &mut GameMap) {
        for _ in 0..RALLY_EVERY.period() {
            map.tend_ai_rally();
            map.now = map.now.next();
        }
    }

    fn sent(map: &GameMap, u: UnitId) -> bool {
        !matches!(map.unit(u).unwrap().action, Action::Idle)
    }

    #[test]
    fn idle_warriors_in_the_base_walk_to_the_finished_tower_braves_and_the_near_stay() {
        let mut map = red_with_tower(true);
        let warrior = map
            .spawn(TribeId::Red, UnitKind::Warrior, (14 * 512, 20 * 512))
            .id;
        let brave = map
            .spawn(TribeId::Red, UnitKind::Brave, (14 * 512, 21 * 512))
            .id;
        let near = map
            .spawn(TribeId::Red, UnitKind::Warrior, (25 * 512, 21 * 512))
            .id;
        rally(&mut map);
        assert!(sent(&map, warrior));
        assert!(!sent(&map, brave));
        assert!(!sent(&map, near));
    }

    #[test]
    fn nothing_until_the_tower_stands() {
        let mut map = red_with_tower(false);
        let warrior = map
            .spawn(TribeId::Red, UnitKind::Warrior, (14 * 512, 20 * 512))
            .id;
        rally(&mut map);
        assert!(!sent(&map, warrior));
    }
}
