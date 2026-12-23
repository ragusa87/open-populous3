//! The campaign's abilities carried from level to level (rev/levels.md "Campaign bonus objectives" [exe]): the
//! player's learned spells, buildings and vehicles masks. A new campaign's come from `levlspc2.dat`'s head; a won
//! level's live masks (its discoveries and bonus rewards included) become the campaign's; a level started from the
//! star map gives the player the campaign's instead of its header's. A lost level carries nothing.

use crate::build_book::BuildAvailability;
use crate::map::GameMap;
use crate::spell_book::{Availability, SpellKind};
use crate::tribes::TribeId;

const PLAYER: TribeId = TribeId::Blue;

/// The campaign's masks: bit N = spell model N, building model N, vehicle N.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Abilities {
    pub spells: u32,
    pub buildings: u32,
    pub vehicles: u16,
}

impl Abilities {
    /// A new campaign's, from `levlspc2.dat`.
    pub fn new_campaign(spec: &pop3_format::objectives::CampaignSpec) -> Self {
        Abilities {
            spells: spec.spells,
            buildings: spec.buildings,
            vehicles: spec.vehicles,
        }
    }
}

fn has(mask: u32, model: u8) -> bool {
    model < 32 && mask & (1 << model) != 0
}

impl GameMap {
    /// The player's live masks at the end of a won level, the vehicles `kept` plus its vehicle rewards [ours: no
    /// vehicle mask in play].
    pub fn campaign_abilities(&self, kept: Abilities) -> Abilities {
        let Some(t) = self.tribe_state.get(PLAYER.as_usize()) else {
            return kept;
        };
        let spells = t
            .spells
            .slots
            .iter()
            .filter(|s| s.availability == Availability::Known)
            .fold(0, |m, s| m | 1 << s.kind.model());
        let buildings = t
            .buildings
            .slots
            .iter()
            .filter(|s| s.availability == BuildAvailability::Available)
            .fold(0, |m, s| m | 1 << crate::build_book::header_model(s.kind));
        let vehicles = self
            .bonus_rewards()
            .iter()
            .fold(kept.vehicles, |m, r| match r {
                crate::bonus::Reward::Vehicle(bit) if *bit < 16 => m | 1 << bit,
                _ => m,
            });
        Abilities {
            spells,
            buildings,
            vehicles,
        }
    }

    /// A level started from the star map: the player knows the campaign's spells and buildings, not the header's
    /// (none charged: charges come from mana); one the level only offers as a discovery stays "?".
    pub fn start_with(&mut self, a: Abilities) {
        let Some(t) = self.tribe_state.get_mut(PLAYER.as_usize()) else {
            return;
        };
        for s in t.spells.slots.iter_mut() {
            let model = s.kind.model();
            if SpellKind::from_model(model) != Some(s.kind) {
                continue;
            }
            if has(a.spells, model) {
                (s.availability, s.charges) = (Availability::Known, 0);
            } else if s.availability == Availability::Known {
                s.availability = if s.discovery_availability.is_some() {
                    Availability::Discoverable
                } else {
                    Availability::Hidden
                };
                s.charges = 0;
            }
        }
        for s in t.buildings.slots.iter_mut() {
            if has(a.buildings, crate::build_book::header_model(s.kind)) {
                s.availability = BuildAvailability::Available;
            } else if s.availability == BuildAvailability::Available {
                s.availability = BuildAvailability::Hidden;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::building::BuildingKind;

    #[test]
    fn a_won_level_s_masks_are_what_the_next_starts_with() {
        let mut map = GameMap::sandbox_walk();
        {
            let t = &mut map.tribe_state[0];
            for s in t.spells.slots.iter_mut() {
                s.availability = Availability::Hidden;
            }
            t.spells.set(SpellKind::Blast, Availability::Known);
            t.buildings = crate::build_book::BuildBook::all(BuildAvailability::Hidden);
            t.buildings
                .set(BuildingKind::DrumTower, BuildAvailability::Available);
        }
        let a = map.campaign_abilities(Abilities {
            vehicles: 2,
            ..Abilities::default()
        });
        assert_eq!(a.spells, 1 << SpellKind::Blast.model());
        assert_eq!(a.buildings, 1 << 4, "the drum tower's model");
        assert_eq!(a.vehicles, 2, "kept");

        let mut next = GameMap::sandbox_walk();
        next.tribe_state[0]
            .spells
            .set(SpellKind::Swarm, Availability::Known);
        next.start_with(a);
        let t = &next.tribe_state[0];
        assert_eq!(
            t.spells.slot(SpellKind::Blast).unwrap().availability,
            Availability::Known
        );
        assert_ne!(
            t.spells.slot(SpellKind::Swarm).unwrap().availability,
            Availability::Known,
            "the header's, not the campaign's"
        );
        assert_eq!(
            t.buildings
                .slot(BuildingKind::DrumTower)
                .unwrap()
                .availability,
            BuildAvailability::Available
        );
        assert_eq!(
            t.buildings.slot(BuildingKind::Temple).unwrap().availability,
            BuildAvailability::Hidden
        );
    }
}
