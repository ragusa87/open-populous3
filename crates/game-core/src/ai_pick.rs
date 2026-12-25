//! The computer's worker picks (rev/ai.md "Worker selection and building sites" [exe]): every native task that
//! recruits people takes the nearest eligible ones to its anchor, by the sum of the wrapped x and z distances in half
//! cells, ties to the better availability tier (`tier`), then list order. A single pick stops at the first eligible
//! person of the best tier within 9 cells on both axes. A standing guard (`Unit::post`) is never picked.

use crate::building::BuildingKind;
use crate::map::GameMap;
use crate::unit::{Action, Unit, UnitId};

/// Availability tiers, best first: idle in the open, on a build order, then housed (a large hut, a hut or tower with
/// room, a full one, a training hut), then everyone else.
pub const IDLE: u8 = 0;
pub const BUILDING: u8 = 1;
pub const LARGE_HUT: u8 = 2;
pub const HUT_WITH_ROOM: u8 = 3;
pub const FULL_HUT: u8 = 4;
pub const TRAINING: u8 = 5;
pub const OTHER: u8 = 6;

/// The single pick's shortcut, half cells on both axes (9 cells).
pub const NEAR: i32 = 18;

/// A candidate's distance to the anchor in half cells: the sum, then each axis (`distance`).
pub type Distance = (i32, i32, i32);
/// A candidate's tier and distance.
pub type Rank = (u8, Distance);

/// Which tiers a search leaves out (the original's search flags).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Skip {
    /// Nobody pulled out of a building: tiers 2-5.
    pub buildings: bool,
    /// Nobody pulled out of a training hut: tier 5.
    pub training: bool,
}

impl Skip {
    fn skips(self, tier: u8) -> bool {
        (self.buildings && (LARGE_HUT..=TRAINING).contains(&tier))
            || (self.training && tier == TRAINING)
    }
}

/// A point's position in even half cells, as the original rounds it.
fn half_cells(p: (u16, u16)) -> (i32, i32) {
    ((p.0 as i32 >> 8) & !1, (p.1 as i32 >> 8) & !1)
}

/// The wrapped Manhattan distance between two points in half cells on a map of `size` cells, and each axis's.
pub fn distance(a: (u16, u16), b: (u16, u16), size: i32) -> Distance {
    let (a, b) = (half_cells(a), half_cells(b));
    let span = size * 2;
    let fold = |d: i32| {
        let d = d.rem_euclid(span);
        d.min(span - d)
    };
    let (dx, dz) = (fold(a.0 - b.0), fold(a.1 - b.1));
    (dx + dz, dx, dz)
}

/// The best of `candidates` (tier, distance as from `distance`) for a single pick: the first of the best tier within
/// `NEAR` on both axes, else the nearest, ties to the lower tier then the earlier one. Its index.
pub fn pick_one(candidates: &[Rank]) -> Option<usize> {
    let mut order: Vec<usize> = (0..candidates.len()).collect();
    order.sort_by_key(|&k| candidates[k].0);
    let mut best: Option<usize> = None;
    for k in order {
        let (_, (d, dx, dz)) = candidates[k];
        if dx <= NEAR && dz <= NEAR {
            return Some(k);
        }
        if best.is_none_or(|b| d < candidates[b].1.0) {
            best = Some(k);
        }
    }
    best
}

/// Up to `n` of `candidates`: the nearest, ties to the lower tier then the earlier one. Their indices, nearest first.
pub fn pick_many(candidates: &[Rank], n: usize) -> Vec<usize> {
    let mut order: Vec<usize> = (0..candidates.len()).collect();
    order.sort_by_key(|&k| (candidates[k].1.0, candidates[k].0, k));
    order.truncate(n);
    order
}

impl GameMap {
    /// How available `u` is to the computer (rev/ai.md "Worker selection and building sites").
    pub fn ai_tier(&self, u: &Unit) -> u8 {
        if let Some(inside) = u.inside {
            let Some(b) = self.building(inside.building) else {
                return OTHER;
            };
            return match b.kind {
                BuildingKind::Temple
                | BuildingKind::SpyTraining
                | BuildingKind::WarriorTraining
                | BuildingKind::FirewarriorTraining
                | BuildingKind::Reconversion => TRAINING,
                BuildingKind::Hut { size: 3 } => LARGE_HUT,
                BuildingKind::Hut { .. } | BuildingKind::DrumTower
                    if self.people_inside(b.id) >= b.kind.capacity() as usize =>
                {
                    FULL_HUT
                }
                BuildingKind::Hut { .. } | BuildingKind::DrumTower => HUT_WITH_ROOM,
                _ => OTHER,
            };
        }
        if u.aboard.is_some() {
            return OTHER;
        }
        if u.work.is_some()
            || matches!(
                u.action,
                Action::Building { .. } | Action::Flattening { .. }
            )
        {
            return BUILDING;
        }
        if u.is_free() { IDLE } else { OTHER }
    }

    fn ai_candidates(
        &self,
        anchor: (u16, u16),
        skip: Skip,
        eligible: &impl Fn(&Unit) -> bool,
    ) -> Vec<(UnitId, Rank)> {
        let size = self.terrain.size() as i32;
        self.units
            .iter()
            .filter(|u| u.is_alive() && u.post().is_none() && eligible(u))
            .map(|u| (u.id, self.ai_tier(u)))
            .filter(|&(_, tier)| !skip.skips(tier))
            .map(|(id, tier)| {
                let u = self.unit(id).expect("listed");
                (id, (tier, distance((u.x, u.z), anchor, size)))
            })
            .collect()
    }

    /// The one eligible person the computer takes for a task anchored at `anchor` (`pick_one`).
    pub fn ai_pick_one(
        &self,
        anchor: (u16, u16),
        skip: Skip,
        eligible: impl Fn(&Unit) -> bool,
    ) -> Option<UnitId> {
        let found = self.ai_candidates(anchor, skip, &eligible);
        let ranked: Vec<_> = found.iter().map(|&(_, r)| r).collect();
        pick_one(&ranked).map(|k| found[k].0)
    }

    /// Up to `n` eligible people the computer takes for a task anchored at `anchor` (`pick_many`), nearest first.
    pub fn ai_pick(
        &self,
        anchor: (u16, u16),
        n: usize,
        skip: Skip,
        eligible: impl Fn(&Unit) -> bool,
    ) -> Vec<UnitId> {
        let found = self.ai_candidates(anchor, skip, &eligible);
        let ranked: Vec<_> = found.iter().map(|&(_, r)| r).collect();
        pick_many(&ranked, n)
            .into_iter()
            .map(|k| found[k].0)
            .collect()
    }

    /// Person `id`, picked by the computer while housed, comes out at its building's door to take its task.
    pub(crate) fn ai_bring_out(&mut self, id: UnitId) {
        let Some(i) = self.unit_index(id) else {
            return;
        };
        if let Some(inside) = self.units[i].inside.take() {
            let u = &mut self.units[i];
            (u.x, u.z) = inside.door;
            u.action = Action::Idle;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_distance_is_wrapped_manhattan_in_even_half_cells() {
        assert_eq!(distance((0, 0), (3 * 512, 2 * 512), 128), (10, 6, 4));
        assert_eq!(
            distance((300, 0), (0, 0), 128),
            (0, 0, 0),
            "rounded down to even"
        );
        assert_eq!(
            distance((0, 0), (127 * 512, 0), 128),
            (2, 2, 0),
            "across the edge"
        );
    }

    #[test]
    fn one_pick_takes_the_first_of_the_best_tier_within_nine_cells_else_the_nearest() {
        let c = [
            (HUT_WITH_ROOM, (4, 2, 2)),
            (IDLE, (30, 16, 14)),
            (IDLE, (20, 10, 10)),
        ];
        assert_eq!(
            pick_one(&c),
            Some(1),
            "the first idle one near enough, not the nearest"
        );
        let far = [(HUT_WITH_ROOM, (4, 2, 2)), (IDLE, (60, 40, 20))];
        assert_eq!(
            pick_one(&far),
            Some(0),
            "none near: the nearest, a housed one"
        );
        let tie = [(FULL_HUT, (50, 30, 20)), (IDLE, (50, 30, 20))];
        assert_eq!(pick_one(&tie), Some(1), "a tie to the lower tier");
        assert_eq!(pick_one(&[]), None);
    }

    #[test]
    fn many_picks_are_the_nearest_ties_to_the_lower_tier_then_list_order() {
        let c = [
            (IDLE, (40, 20, 20)),
            (LARGE_HUT, (10, 5, 5)),
            (IDLE, (10, 5, 5)),
            (IDLE, (10, 6, 4)),
        ];
        assert_eq!(pick_many(&c, 3), [2, 3, 1]);
        assert_eq!(pick_many(&c, 9).len(), 4);
    }

    #[test]
    fn skipping_buildings_leaves_tiers_two_to_five() {
        let s = Skip {
            buildings: true,
            training: false,
        };
        assert!(!s.skips(IDLE) && s.skips(LARGE_HUT) && s.skips(TRAINING) && !s.skips(OTHER));
        let t = Skip {
            buildings: false,
            training: true,
        };
        assert!(!t.skips(FULL_HUT) && t.skips(TRAINING));
    }
}
