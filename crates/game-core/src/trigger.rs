//! A level's trigger things (level-format.md "General (6), model 6, trigger") as a script fires them:
//! `TRIGGER_THING marker` (ai-scripts.md "Level events") gives the targets of the trigger on that marker's cell,
//! as a totem gives them when prayed at (`totem::gift`), the things it creates included.

use crate::building::Reward;
use crate::map::GameMap;
use crate::terrain::DirtyRect;
use crate::tribes::{Owner, TribeId};
use pop3_format::{Level, ThingData, WORLD_UNITS_PER_CELL};

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct LevelTrigger {
    /// The cell it stands on.
    pub cell: (u16, u16),
    /// The trigger thing's owner: who its gifts go to.
    pub owner: Owner,
    /// Its targets, in slot order.
    pub gifts: Vec<Reward>,
    /// How many times it can fire (`NumOccurences`; 0: no limit, as `Totem::occurrences`), and how many it did.
    pub occurrences: u8,
    pub fired: u8,
}

impl LevelTrigger {
    pub fn is_exhausted(&self) -> bool {
        self.occurrences > 0 && self.fired >= self.occurrences
    }
}

/// Every trigger thing of `level`, in slot order.
pub fn triggers_from_level(level: &Level) -> Vec<LevelTrigger> {
    level
        .things
        .iter()
        .filter_map(|t| match t.data() {
            ThingData::Trigger(trigger) => Some(LevelTrigger {
                cell: ((t.x as u32 / WORLD_UNITS_PER_CELL) as u16, (t.z as u32 / WORLD_UNITS_PER_CELL) as u16),
                owner: Owner::from_u8(t.owner),
                gifts: trigger.targets.iter().filter_map(|&slot| level.slot(slot)).map(|target| crate::totem::gift(target, trigger.create_player_owned != 0)).collect(),
                occurrences: trigger.occurrences.max(0) as u8,
                fired: 0,
            }),
            _ => None,
        })
        .collect()
}

impl GameMap {
    /// `TRIGGER_THING`: the first trigger on `cell` not exhausted gives its gifts, to its owner (`by` for a wild
    /// one [ours]). The ground they reshaped.
    pub(crate) fn fire_trigger_at(&mut self, cell: (u8, u8), by: TribeId) -> Vec<DirtyRect> {
        let cell = (cell.0 as u16, cell.1 as u16);
        let Some(t) = self.triggers.iter_mut().find(|t| t.cell == cell && !t.is_exhausted()) else { return Vec::new() };
        t.fired = t.fired.saturating_add(1);
        let (owner, gifts) = (t.owner.tribe().unwrap_or(by), t.gifts.clone());
        gifts.into_iter().filter_map(|g| self.give(owner, g)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::totem::SCENERY_TOTEM;
    use pop3_format::level::{DAT_SIZE, KIND_GENERAL, KIND_PERSON, KIND_SCENERY};

    fn level_with(things: &[[u8; 55]]) -> Level {
        let mut d = vec![0u8; DAT_SIZE];
        for (i, t) in things.iter().enumerate() {
            d[81_987 + i * 55..][..55].copy_from_slice(t);
        }
        Level::parse(&d).unwrap()
    }

    fn thing(model: u8, kind: u8, owner: u8, (cx, cz): (u16, u16)) -> [u8; 55] {
        let mut t = [0u8; 55];
        let (x, z) = ((cx * 512 + 256).to_le_bytes(), (cz * 512 + 256).to_le_bytes());
        t[..7].copy_from_slice(&[model, kind, owner, x[0], x[1], z[0], z[1]]);
        t
    }

    /// A walk-in trigger (type 0) firing `occurrences` times at most, with these 1-based target slots.
    fn trigger(cell: (u16, u16), occurrences: u8, targets: &[u16]) -> [u8; 55] {
        let mut t = thing(6, KIND_GENERAL, 0, cell);
        t[7..12].copy_from_slice(&[0, 1, 0, occurrences, 1]);
        for (i, s) in targets.iter().enumerate() {
            t[13 + 2 * i..][..2].copy_from_slice(&s.to_le_bytes());
        }
        t
    }

    #[test]
    fn a_level_trigger_keeps_its_cell_owner_and_gifts() {
        let level = level_with(&[trigger((5, 6), 1, &[2, 3]), totem_at((9, 9)), thing(3, KIND_PERSON, 1, (9, 10))]);
        let t = triggers_from_level(&level);
        assert_eq!(t.len(), 1);
        assert_eq!((t[0].cell, t[0].owner, t[0].occurrences), ((5, 6), Owner::Tribe(TribeId::Blue), 1));
        assert!(matches!(t[0].gifts[..], [Reward::WakeTotem { .. }, Reward::Person { .. }]));
    }

    fn totem_at(cell: (u16, u16)) -> [u8; 55] {
        thing(SCENERY_TOTEM, KIND_SCENERY, 255, cell)
    }

    #[test]
    fn firing_wakes_the_head_it_targets_once() {
        let level = level_with(&[trigger((5, 6), 1, &[2]), totem_at((9, 9))]);
        let mut map = GameMap::from_level(&level, "test", None, crate::balance::Balance::ours());
        assert!(map.totems[0].dormant, "a targeted head waits for its trigger");
        map.fire_trigger_at((9, 9), TribeId::Red);
        assert!(map.totems[0].dormant, "nothing on that cell");
        map.fire_trigger_at((5, 6), TribeId::Red);
        assert!(!map.totems[0].dormant);
        assert!(map.triggers[0].is_exhausted());
    }

    #[test]
    fn a_trigger_without_a_limit_brings_its_people_each_time() {
        let level = level_with(&[trigger((5, 6), 0, &[2]), thing(3, KIND_PERSON, 1, (9, 10))]);
        let mut map = GameMap::from_level(&level, "test", None, crate::balance::Balance::ours());
        let warriors = |m: &GameMap| m.units.iter().filter(|u| u.kind == crate::unit::UnitKind::Warrior).count();
        assert_eq!(warriors(&map), 0, "not placed at load");
        map.fire_trigger_at((5, 6), TribeId::Red);
        map.fire_trigger_at((5, 6), TribeId::Red);
        assert_eq!(warriors(&map), 2);
    }
}
