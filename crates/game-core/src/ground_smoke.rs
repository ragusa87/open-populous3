//! Smoke that stays over a place of the ground, revealed by a level's trigger until a script deletes it
//! (`DELETE_SMOKE_STUFF`; rev/worship.md "Smoking ground, and what a script can do about it"). Only seen: it does nothing
//! to the world, and goes on over ground that was filled.

use crate::id::Registry;
use crate::map::GameMap;
use crate::time::{Countdown, Tick, Ticks};
use crate::unit::cell_of;

/// The last turns of a deleted `SmokeKind::Column`; the others go at once [exe].
pub const LEAVE_TICKS: Ticks = Ticks::new(16);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum SmokeKind {
    /// Effect 0x4F, a firestorm's smoke: without a pause.
    Column,
    /// Effect 0x4B, a building's: one puff at a time.
    Puffs,
    /// Effect 0x55, a swamp's mist.
    Mist,
}

impl SmokeKind {
    /// The smoke a level's effect thing (class 7) of that model is.
    pub fn from_model(model: u8) -> Option<SmokeKind> {
        match model {
            0x4F => Some(SmokeKind::Column),
            0x4B => Some(SmokeKind::Puffs),
            0x55 => Some(SmokeKind::Mist),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct GroundSmoke {
    pub kind: SmokeKind,
    /// World units.
    pub at: (u16, u16),
    pub since: Tick,
    /// Deleted: gone when it ends.
    pub leaving: Option<Countdown>,
}

/// Whether `at` lies on the (2 `radius` + 1)² cells around `centre`, on a torus of `size` cells.
fn in_square(centre: (u16, u16), at: (u16, u16), radius: i32, size: i32) -> bool {
    let near = |a: u16, b: u16| {
        let d = (cell_of(a) - cell_of(b)).rem_euclid(size);
        d.min(size - d) <= radius
    };
    near(centre.0, at.0) && near(centre.1, at.1)
}

fn tend(smokes: &mut Registry<GroundSmoke>) {
    let mut gone = Vec::new();
    for (id, s) in smokes.iter_mut() {
        if s.leaving.as_mut().is_some_and(Countdown::tick) {
            gone.push(id);
        }
    }
    smokes.retain(|id, _| !gone.contains(&id));
}

impl GameMap {
    pub fn add_ground_smoke(&mut self, kind: SmokeKind, at: (u16, u16)) {
        let id = self.new_id_of();
        let smoke = GroundSmoke {
            kind,
            at,
            since: self.now,
            leaving: None,
        };
        self.ground_smokes.insert(id, smoke);
    }

    /// `DELETE_SMOKE_STUFF`: every smoke on the (2 `radius` + 1)² cells around `centre`.
    pub(crate) fn delete_ground_smoke(&mut self, centre: (u16, u16), radius: i32) {
        let size = self.terrain.size() as i32;
        let there = |s: &GroundSmoke| in_square(centre, s.at, radius, size);
        self.ground_smokes
            .retain(|_, s| s.kind == SmokeKind::Column || !there(s));
        for (_, s) in self.ground_smokes.iter_mut().filter(|(_, s)| there(s)) {
            s.leaving.get_or_insert(Countdown::new(LEAVE_TICKS));
        }
    }

    pub(crate) fn tend_ground_smokes(&mut self) {
        tend(&mut self.ground_smokes);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const AT: (u16, u16) = (20 * 512 + 256, 30 * 512 + 256);

    fn left(map: &GameMap) -> Vec<SmokeKind> {
        map.ground_smokes.iter().map(|(_, s)| s.kind).collect()
    }

    #[test]
    fn a_smoke_stays_until_deleted_and_a_column_fades_16_turns_more() {
        let mut map = GameMap::sandbox_walk();
        for kind in [SmokeKind::Column, SmokeKind::Puffs, SmokeKind::Mist] {
            map.add_ground_smoke(kind, AT);
        }
        map.run(Ticks::new(200));
        assert_eq!(left(&map).len(), 3);
        map.delete_ground_smoke(AT, 0);
        assert_eq!(left(&map), [SmokeKind::Column]);
        map.run(Ticks::new(LEAVE_TICKS.get() - 1));
        map.delete_ground_smoke(AT, 0);
        assert_eq!(left(&map).len(), 1, "deleted again: it ends no later");
        map.run(Ticks::new(1));
        assert!(left(&map).is_empty());
    }

    #[test]
    fn only_the_square_of_cells_is_cleared_across_the_edge_too() {
        let mut map = GameMap::sandbox_walk();
        let cell = |x: u16, z: u16| (x * 512 + 256, z * 512 + 256);
        let last = map.terrain.size() as u16 - 1;
        for at in [cell(last, 0), cell(2, 2), cell(3, 0)] {
            map.add_ground_smoke(SmokeKind::Mist, at);
        }
        map.delete_ground_smoke(cell(0, 0), 2);
        let kept: Vec<_> = map.ground_smokes.iter().map(|(_, s)| s.at).collect();
        assert_eq!(kept, [cell(3, 0)]);
    }
}
