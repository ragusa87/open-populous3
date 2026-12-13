//! A short fire on the ground (rev/spells.md "Components": the fire 7/0x0A lightning lights where it burns no
//! tree), an effect only seen: it does nothing to the world, the client draws it for its length.

use crate::effect::{Effect, EffectKind};
use crate::event::WorldEvent;
use crate::time::{Countdown, Ticks};
use crate::tribes::Owner;
use crate::unit::cell_of;

/// How long it burns: brief, like the blast's own explosion burst it lands alongside (seen directly in-game; the
/// original's own burn-length fields were never decoded by trace, rev/fire.md "Fireball impact
/// (Firestorm, Blast)", so the exact turn count stays a guess).
pub const TICKS: Ticks = Ticks::new(9);

/// A fire lit by tribe `owner` at `at` (world units).
pub fn effect(owner: impl Into<Owner>, at: (u16, u16)) -> Effect {
    lasting(owner, at, TICKS)
}

/// The same fire, burning `ticks`: what is left where a plant or a wood piece burnt (`GameMap::burn_cell_at`).
pub fn lasting(owner: impl Into<Owner>, at: (u16, u16), ticks: Ticks) -> Effect {
    Effect::new(owner, at, Countdown::new(ticks), EffectKind::GroundFire)
}

/// The "burn cell" mechanic (rev/spells.md "Components" "Burn cell", 7/0x05; shared by Lightning's own
/// strike and Blast's own cast chain, both of which spawn this same effect): once, on the cell under `at`, whatever
/// burns there catches fire (`GameMap::flammable`: a tree with wood left, a plant, a wood piece), otherwise a short
/// ground fire is lit.
pub fn burn_cell(
    owner: impl Into<Owner>,
    at: (u16, u16),
    flammable: impl Fn((i32, i32)) -> bool,
) -> WorldEvent {
    let cell = (cell_of(at.0), cell_of(at.1));
    match flammable(cell) {
        true => WorldEvent::BurnCell { cell },
        false => WorldEvent::SpawnEffect(effect(owner, at)),
    }
}

/// How long a burnt wood piece's flame lasts: a guess, the original's burning wood pile is not traced; by the
/// shared burn helper's 100-wood floor (rev/fire.md "Ground fire, ignited trees, and a burning building's
/// flame") a pile of 100 is gone after its first turn, so a short flame like a bare-ground one.
pub const WOOD_PIECE_TICKS: Ticks = TICKS;

impl crate::map::GameMap {
    /// Whether a burn cell on `cell` has something to set alight: a tree with wood left, a plant or a wood piece.
    pub fn flammable(&self, cell: (i32, i32)) -> bool {
        let on = |x: u16, z: u16| (cell_of(x), cell_of(z)) == cell;
        self.trees.iter().any(|t| t.cell() == cell && t.wood() > 0)
            || self.plants.iter().any(|p| on(p.x, p.z))
            || self.wood.iter().any(|w| on(w.x, w.z))
    }

    /// A burn cell on `cell` ("Burn cell" 7/0x05: trees, plants, wood piles start burning): its trees catch fire;
    /// its plants and wood pieces burn away at once [ours: no burning state of their own], each leaving a flame
    /// where it stood, `tree::BURN_TICKS` for a plant (the traced length for an ignited tree or plant),
    /// `WOOD_PIECE_TICKS` for a wood piece. Camp fires (also listed) are not set alight.
    pub(crate) fn burn_cell_at(&mut self, cell: (i32, i32)) {
        self.trees
            .iter_mut()
            .filter(|t| t.cell() == cell)
            .for_each(|t| {
                t.ignite();
            });
        let on = |x: u16, z: u16| (cell_of(x), cell_of(z)) == cell;
        let plants: Vec<(u16, u16)> = self
            .plants
            .iter()
            .filter(|p| on(p.x, p.z))
            .map(|p| (p.x, p.z))
            .collect();
        let wood: Vec<(u16, u16)> = self
            .wood
            .iter()
            .filter(|w| on(w.x, w.z))
            .map(|w| (w.x, w.z))
            .collect();
        self.plants.retain(|p| !on(p.x, p.z));
        self.wood.retain(|w| !on(w.x, w.z));
        for at in plants {
            self.add_effect(lasting(Owner::Wild, at, crate::tree::BURN_TICKS));
        }
        for at in wood {
            self.add_effect(lasting(Owner::Wild, at, WOOD_PIECE_TICKS));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tribes::TribeId;

    #[test]
    fn a_burn_cell_sets_its_tree_alight_and_burns_its_plants_and_wood_away_leaving_flames() {
        let mut map = crate::map::GameMap::sandbox_walk();
        let (cell, at) = ((40, 40), (40 * 512 + 100, 40 * 512 + 300));
        map.trees.push(crate::tree::Tree::new(cell, 0, 3));
        map.plants.push(crate::plant::Plant {
            kind: crate::plant::PlantKind::Reeds,
            x: at.0,
            z: at.1,
        });
        map.wood.push(crate::wood::WoodPiece::new(at.0 + 50, at.1));
        map.wood.push(crate::wood::WoodPiece::new(41 * 512, at.1));
        assert!(map.flammable(cell) && !map.flammable((45, 45)));
        let fires = map
            .effects
            .iter()
            .filter(|(_, e)| e.kind == EffectKind::GroundFire)
            .count();
        map.burn_cell_at(cell);
        assert!(map.trees.last().unwrap().burning.is_some());
        assert!(
            map.plants
                .iter()
                .all(|p| (cell_of(p.x), cell_of(p.z)) != cell)
        );
        assert_eq!(
            map.wood.iter().filter(|w| w.x == 41 * 512).count(),
            1,
            "the next cell's piece is spared"
        );
        assert!(
            !map.wood
                .iter()
                .any(|w| (cell_of(w.x), cell_of(w.z)) == cell)
        );
        let lengths: Vec<Ticks> = map
            .effects
            .iter()
            .filter(|(_, e)| e.kind == EffectKind::GroundFire)
            .map(|(_, e)| e.left.total())
            .collect();
        assert_eq!(lengths.len(), fires + 2);
        assert!(lengths.contains(&crate::tree::BURN_TICKS) && lengths.contains(&WOOD_PIECE_TICKS));
    }

    #[test]
    fn burns_what_is_there_or_else_lights_a_ground_fire() {
        let at = (1024, 1024);
        assert_eq!(
            burn_cell(TribeId::Blue, at, |c| c == (2, 2)),
            WorldEvent::BurnCell { cell: (2, 2) }
        );
        assert_eq!(
            burn_cell(TribeId::Blue, at, |_| false),
            WorldEvent::SpawnEffect(effect(TribeId::Blue, at))
        );
    }
}
