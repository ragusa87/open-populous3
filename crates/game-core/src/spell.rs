//! Spells as cast on the map: terrain spells are brushes over the heightmap; Teleport moves the
//! caster's shaman (`GameMap::apply`). Mana, cooldowns and effects on units/buildings come later
//! (see docs/specs/spells.md).

use crate::spell_book::SpellKind;
use crate::terrain::{DirtyRect, Heightmap};

pub type Cell = (i32, i32);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum Spell {
    LandBridge {
        from: Cell,
        to: Cell,
    },
    /// Level the ground around the point `at` (world units) to its height (`flatten`); `cast`: the editor's instant
    /// brush, on the nearest height point.
    Flatten {
        at: (u16, u16),
    },
    /// Erode the ground around the height point `at` towards sea level over time (`erode`); `cast`: the editor's
    /// instant brush.
    Erode {
        at: Cell,
    },
    /// Editor-only instant brush (`cast`), never cast from a book.
    Raise {
        at: Cell,
    },
    /// Move the caster's shaman to `to` (world units), only onto ground she can walk.
    Teleport {
        to: (u16, u16),
    },
    /// A blast at `at` (world units): `blast::Blast` pushes the people around (no shot flying there yet).
    Blast {
        at: (u16, u16),
    },
    /// A bolt at `at` (world units): `lightning::effect`.
    Lightning {
        at: (u16, u16),
    },
    /// A swamp at `at` (world units): `swamp::effect`.
    Swamp {
        at: (u16, u16),
    },
    /// Shields the `SHIELD_NUM_PEOPLE` nearest own followers in the 3 × 3 cells around `at` (world units), as they
    /// stand when it releases (`GameMap::cast_nearest_status`).
    MagicalShield {
        at: (u16, u16),
    },
    /// Bloodlusts the `BLOODLUST_NUM_PEOPLE` nearest own followers around `at` (world units; see `MagicalShield`).
    Bloodlust {
        at: (u16, u16),
    },
    /// Turns the `INVIS_NUM_PEOPLE` nearest own followers around `at` (world units) invisible (see `MagicalShield`).
    Invisibility {
        at: (u16, u16),
    },
    /// The nearest wildman within range of `at` (world units) becomes a brave of the caster, every few turns for a
    /// while: `convert::effect`.
    Convert {
        at: (u16, u16),
    },
    /// The `HYPNO_NUM_PEOPLE` nearest people of other tribes around `at` (world units) join the caster's tribe for
    /// a while: `hypnotism::effect`.
    Hypnotism {
        at: (u16, u16),
    },
    /// A volcano at `at` (world units): `volcano::effect`.
    Volcano {
        at: (u16, u16),
    },
    /// A firestorm at `at` (world units): `firestorm::effect`.
    Firestorm {
        at: (u16, u16),
    },
    /// An earthquake at `at` (world units): `earthquake::effect`.
    Earthquake {
        at: (u16, u16),
    },
    /// Stops the match and settles it (`GameMap::start_armageddon`), centred on `at` (world units).
    Armageddon {
        at: (u16, u16),
    },
    /// An insect plague at `at` (world units): `swarm::effect`.
    Swarm {
        at: (u16, u16),
    },
    /// An Angel of Death at `at` (world units): `angel_of_death::cast`.
    AngelOfDeath {
        at: (u16, u16),
    },
    /// A Ghost Army at `at` (world units): `ghost_army::cast`.
    GhostArmy {
        at: (u16, u16),
    },
    /// A whirlwind at `at` (world units), drifting away from the caster later: `whirlwind::effect`.
    Whirlwind {
        at: (u16, u16),
    },
}

impl Spell {
    /// Where it is aimed, world units, for the spells aimed at a point or a cell (a cell: its centre); None for a
    /// brush (`Raise`).
    pub fn aim_point(&self) -> Option<(u16, u16)> {
        let centre = |(x, z): Cell| ((x * 512 + 256) as u16, (z * 512 + 256) as u16);
        match *self {
            Spell::Teleport { to } => Some(to),
            Spell::LandBridge { to, .. } | Spell::Erode { at: to } => Some(centre(to)),
            Spell::Raise { .. } => None,
            Spell::Flatten { at }
            | Spell::Blast { at }
            | Spell::Lightning { at }
            | Spell::Swamp { at }
            | Spell::MagicalShield { at }
            | Spell::Bloodlust { at }
            | Spell::Invisibility { at }
            | Spell::Convert { at }
            | Spell::Hypnotism { at }
            | Spell::Volcano { at }
            | Spell::Firestorm { at }
            | Spell::Earthquake { at }
            | Spell::Armageddon { at }
            | Spell::Swarm { at }
            | Spell::Whirlwind { at }
            | Spell::AngelOfDeath { at }
            | Spell::GhostArmy { at } => Some(at),
        }
    }

    /// Aimed at the centre of the cell it was aimed in instead (a walk to cast's spell, rev/spells.md
    /// "Walk-to-cast (person state 38) and move arrival"), for the spells aimed at a point; others unchanged.
    pub fn at_cell_centre(self) -> Spell {
        let centre = |(x, z): (u16, u16)| ((x & !511) | 256, (z & !511) | 256);
        match self {
            Spell::Blast { at } => Spell::Blast { at: centre(at) },
            Spell::Lightning { at } => Spell::Lightning { at: centre(at) },
            Spell::Swamp { at } => Spell::Swamp { at: centre(at) },
            Spell::MagicalShield { at } => Spell::MagicalShield { at: centre(at) },
            Spell::Bloodlust { at } => Spell::Bloodlust { at: centre(at) },
            Spell::Invisibility { at } => Spell::Invisibility { at: centre(at) },
            Spell::Convert { at } => Spell::Convert { at: centre(at) },
            Spell::Hypnotism { at } => Spell::Hypnotism { at: centre(at) },
            Spell::Volcano { at } => Spell::Volcano { at: centre(at) },
            Spell::Firestorm { at } => Spell::Firestorm { at: centre(at) },
            Spell::Earthquake { at } => Spell::Earthquake { at: centre(at) },
            Spell::Armageddon { at } => Spell::Armageddon { at: centre(at) },
            Spell::Swarm { at } => Spell::Swarm { at: centre(at) },
            Spell::Whirlwind { at } => Spell::Whirlwind { at: centre(at) },
            Spell::AngelOfDeath { at } => Spell::AngelOfDeath { at: centre(at) },
            Spell::GhostArmy { at } => Spell::GhostArmy { at: centre(at) },
            other => other,
        }
    }

    /// The spell to cast when `kind` is aimed at `at` from `origin` (world units: the shaman, or the view on a god
    /// level): `at_point`'s, a land bridge from `origin`'s cell to `at`'s, a flatten on `at`, an erosion on `at`'s
    /// cell. None for spells not cast on a spot.
    pub fn aimed(kind: SpellKind, at: (u16, u16), origin: (u16, u16)) -> Option<Spell> {
        if let Some(spell) = Spell::at_point(kind, at) {
            return Some(spell);
        }
        let cell = |(x, z): (u16, u16)| ((x / 512) as i32, (z / 512) as i32);
        match kind {
            SpellKind::LandBridge => Some(Spell::LandBridge {
                from: cell(origin),
                to: cell(at),
            }),
            SpellKind::Flatten => Some(Spell::Flatten { at }),
            SpellKind::Erosion => Some(Spell::Erode { at: cell(at) }),
            _ => None,
        }
    }

    /// `kind` cast straight at `at` (world units), for every spell that needs nothing else to be aimed:
    /// no second point (land bridge), no cell rounding (flatten/erode) and no caster-relative origin.
    /// `ai.rs`'s automatic shaman casting uses this directly; the client's `ground_spell` (`hud::spells`)
    /// reuses it for the same cases and only adds its own handling for the rest.
    pub fn at_point(kind: SpellKind, at: (u16, u16)) -> Option<Spell> {
        match kind {
            SpellKind::Teleport => Some(Spell::Teleport { to: at }),
            SpellKind::Blast => Some(Spell::Blast { at }),
            SpellKind::Lightning => Some(Spell::Lightning { at }),
            SpellKind::Armageddon => Some(Spell::Armageddon { at }),
            SpellKind::Swamp => Some(Spell::Swamp { at }),
            SpellKind::Swarm => Some(Spell::Swarm { at }),
            SpellKind::Convert => Some(Spell::Convert { at }),
            SpellKind::Hypnotism => Some(Spell::Hypnotism { at }),
            SpellKind::Volcano => Some(Spell::Volcano { at }),
            SpellKind::Firestorm => Some(Spell::Firestorm { at }),
            SpellKind::Earthquake => Some(Spell::Earthquake { at }),
            SpellKind::MagicalShield => Some(Spell::MagicalShield { at }),
            SpellKind::Bloodlust => Some(Spell::Bloodlust { at }),
            SpellKind::Invisibility => Some(Spell::Invisibility { at }),
            SpellKind::AngelOfDeath => Some(Spell::AngelOfDeath { at }),
            SpellKind::GhostArmy => Some(Spell::GhostArmy { at }),
            SpellKind::Whirlwind => Some(Spell::Whirlwind { at }),
            SpellKind::LandBridge | SpellKind::Flatten | SpellKind::Erosion => None,
        }
    }

    /// The book spell this cast uses; None for `Raise`, the one remaining editor/dev-only terrain brush.
    pub fn kind(&self) -> Option<SpellKind> {
        match self {
            Spell::Teleport { .. } => Some(SpellKind::Teleport),
            Spell::Blast { .. } => Some(SpellKind::Blast),
            Spell::Lightning { .. } => Some(SpellKind::Lightning),
            Spell::Swamp { .. } => Some(SpellKind::Swamp),
            Spell::MagicalShield { .. } => Some(SpellKind::MagicalShield),
            Spell::Bloodlust { .. } => Some(SpellKind::Bloodlust),
            Spell::Invisibility { .. } => Some(SpellKind::Invisibility),
            Spell::Convert { .. } => Some(SpellKind::Convert),
            Spell::Hypnotism { .. } => Some(SpellKind::Hypnotism),
            Spell::Volcano { .. } => Some(SpellKind::Volcano),
            Spell::Firestorm { .. } => Some(SpellKind::Firestorm),
            Spell::Earthquake { .. } => Some(SpellKind::Earthquake),
            Spell::LandBridge { .. } => Some(SpellKind::LandBridge),
            Spell::Flatten { .. } => Some(SpellKind::Flatten),
            Spell::Armageddon { .. } => Some(SpellKind::Armageddon),
            Spell::Erode { .. } => Some(SpellKind::Erosion),
            Spell::Swarm { .. } => Some(SpellKind::Swarm),
            Spell::AngelOfDeath { .. } => Some(SpellKind::AngelOfDeath),
            Spell::GhostArmy { .. } => Some(SpellKind::GhostArmy),
            Spell::Whirlwind { .. } => Some(SpellKind::Whirlwind),
            Spell::Raise { .. } => None,
        }
    }

    /// Apply the terrain part of the spell and return the region to refresh (None: no terrain part).
    pub fn cast(&self, terrain: &mut Heightmap) -> Option<DirtyRect> {
        Some(match *self {
            Spell::LandBridge { from, to } => terrain.land_bridge(from, to, 32),
            Spell::Flatten { at } => terrain.flatten(crate::flatten::nearest_point(at), 4),
            Spell::Erode { at } => terrain.raise(at, 4, -120),
            Spell::Raise { at } => terrain.raise(at, 3, 64),
            Spell::Teleport { .. }
            | Spell::Blast { .. }
            | Spell::Lightning { .. }
            | Spell::Armageddon { .. }
            | Spell::Swamp { .. }
            | Spell::MagicalShield { .. }
            | Spell::Bloodlust { .. }
            | Spell::Invisibility { .. }
            | Spell::Convert { .. }
            | Spell::Hypnotism { .. }
            | Spell::Volcano { .. }
            | Spell::Firestorm { .. }
            | Spell::Earthquake { .. }
            | Spell::Swarm { .. }
            | Spell::AngelOfDeath { .. }
            | Spell::GhostArmy { .. }
            | Spell::Whirlwind { .. } => return None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn erode_lowers_ground() {
        let mut t = Heightmap::new(16);
        t.raise((8, 8), 5, 300);
        let before = t.get(8, 8);
        Spell::Erode { at: (8, 8) }.cast(&mut t);
        assert!(t.get(8, 8) < before);
    }

    #[test]
    fn angel_of_death_needs_only_a_point_like_blast_or_volcano() {
        assert_eq!(
            Spell::at_point(SpellKind::AngelOfDeath, (5, 6)),
            Some(Spell::AngelOfDeath { at: (5, 6) }),
            "a copy-paste bug once lumped it in with the spells needing special targeting (land bridge/flatten/erosion), silently eating every cast"
        );
        assert_eq!(
            Spell::at_point(SpellKind::LandBridge, (5, 6)),
            None,
            "still needs its own second point, not a plain `at`"
        );
    }

    #[test]
    fn ghost_army_also_needs_only_a_point() {
        assert_eq!(
            Spell::at_point(SpellKind::GhostArmy, (5, 6)),
            Some(Spell::GhostArmy { at: (5, 6) }),
            "the same copy-paste bug class as AngelOfDeath's own regression above"
        );
    }
}
