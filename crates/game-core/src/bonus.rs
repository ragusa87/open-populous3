//! A campaign level's bonus objectives (rev/levels.md "Campaign bonus objectives" [exe]): up to three per level,
//! each an `objectiv.dat` row tested every 16 turns after turn 16, in single player only; a met one is marked (its
//! campaign record flag, `0x200 << slot`) and its reward granted to the player at once: a spell or building becomes
//! available for the rest of the level, as if discovered (no charge added). Nothing on screen marks it.

use crate::building::{BuildingKind, Stage};
use crate::map::GameMap;
use crate::outcome::tribe_out_check_at;
use crate::spell_book::{Availability, SpellKind};
use crate::tribes::TribeId;
use crate::unit::{Action, UnitKind};
use pop3_format::objectives::ObjectiveRow;

/// The player: the local tribe.
const PLAYER: TribeId = TribeId::Blue;
/// A level's first objective slot's campaign record flag; the next ones are the bits after it.
pub const FIRST_FLAG: u16 = 0x200;
/// The record flag of a level the player's people fought on (same file, "Campaign progress and the tutorial flag").
pub const FOUGHT_FLAG: u16 = 0x8;

/// What meeting an objective gives the player (`reward_kind`, `reward_bit`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Reward {
    /// A spell, by model.
    Spell(u8),
    /// A building, by model.
    Building(u8),
    /// A vehicle, by its mask's bit [ours: no vehicle mask in play yet, carried over only].
    Vehicle(u8),
}

impl Reward {
    pub fn new(kind: u8, bit: u8) -> Option<Self> {
        match kind {
            1 => Some(Reward::Spell(bit)),
            2 => Some(Reward::Building(bit)),
            3 => Some(Reward::Vehicle(bit)),
            _ => None,
        }
    }
}

/// One objective slot of the level.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Objective {
    pub row: ObjectiveRow,
    pub reward: Reward,
    pub met: bool,
}

/// The campaign level number of `dat` (`levl2NNN.dat` is level NNN).
pub fn level_number(dat: &std::path::Path) -> Option<u8> {
    let stem = dat.file_stem()?.to_str()?.to_ascii_lowercase();
    stem.strip_prefix("levl2")?
        .parse::<u16>()
        .ok()?
        .try_into()
        .ok()
}

/// `dat`'s bonus objectives, from `levlspc2.dat` and `objectiv.dat` next to it; none for a level without a campaign
/// slot, or without those files.
pub fn load(dat: &std::path::Path) -> [Option<Objective>; 3] {
    let dir = dat.parent().unwrap_or(std::path::Path::new("."));
    let read = |name: &str| std::fs::read(pop3_format::find_file(dir, name)?).ok();
    let found = level_number(dat).and_then(|level| {
        let spec = pop3_format::objectives::CampaignSpec::parse(&read("levlspc2.dat")?).ok()?;
        let rows = pop3_format::objectives::parse_objectives(&read("objectiv.dat")?).ok()?;
        let slot = *spec.slot_of(level)?;
        Some(slot.objectives.map(|o| {
            let reward = Reward::new(o.reward_kind, o.reward_bit)?;
            Some(Objective {
                row: *rows.get(o.row as usize)?,
                reward,
                met: false,
            })
        }))
    });
    found.unwrap_or([None; 3])
}

impl GameMap {
    /// The record flags of the objectives met (`0x200 << slot`).
    pub fn bonus_flags(&self) -> u16 {
        self.bonus
            .iter()
            .enumerate()
            .filter(|(_, o)| o.is_some_and(|o| o.met))
            .fold(0, |f, (i, _)| f | FIRST_FLAG << i)
    }

    /// The campaign record flags this level gives (rev/levels.md "Campaign progress and the tutorial flag"): that the
    /// player's people fought, and the objectives met.
    pub fn record_flags(&self) -> u16 {
        self.bonus_flags() | if self.fought { FOUGHT_FLAG } else { 0 }
    }

    /// `fought` from the first of the player's people going to attack or fighting, on an order or on their own.
    pub(crate) fn note_fights(&mut self) {
        self.fought = self.fought
            || self.units.iter().any(|u| {
                u.owner == TribeId::Blue
                    && matches!(
                        u.action,
                        Action::Attacking { .. } | Action::Challenge { .. } | Action::Melee { .. }
                    )
            });
    }

    /// The rewards of the objectives met.
    pub fn bonus_rewards(&self) -> Vec<Reward> {
        self.bonus
            .iter()
            .flatten()
            .filter(|o| o.met)
            .map(|o| o.reward)
            .collect()
    }

    fn opponents(&self) -> Vec<TribeId> {
        self.tribes.all().filter(|&t| t != PLAYER).collect()
    }

    fn people(&self, tribe: TribeId) -> usize {
        self.units
            .iter()
            .filter(|u| u.owner == tribe && u.is_person())
            .count()
    }

    fn built(&self) -> impl Iterator<Item = &crate::building::Building> {
        self.buildings
            .iter()
            .filter(|b| b.owner == PLAYER && b.stage() == Stage::Built)
    }

    /// Whether objective `row` is met now.
    pub(crate) fn objective_met(&self, row: &ObjectiveRow) -> bool {
        let opponents_out = || self.opponents().into_iter().all(|t| self.people(t) == 0);
        match row.kind {
            1 => TribeId::from_u8(row.a.wrapping_sub(1) as u8).is_some_and(|t| self.people(t) == 0),
            2 => opponents_out(),
            3 => {
                let kills: u32 = self
                    .opponents()
                    .iter()
                    .map(|t| self.kills[PLAYER.as_usize()][t.as_usize()])
                    .sum();
                kills >= row.a
            }
            4 => self.village_met(row),
            5 => {
                opponents_out()
                    && !self
                        .units
                        .iter()
                        .any(|u| u.kind == UnitKind::Wildman && u.is_alive())
            }
            6 => self.people(PLAYER) as u32 >= row.a,
            7 => opponents_out() && !self.fought,
            8 => {
                let kind = BuildingKind::from_model(row.a as u8);
                self.built().filter(|b| b.kind == kind).count() as u32 >= row.b
            }
            _ => false,
        }
    }

    /// Kind 4: among the player's built buildings within `c` cells of the cell `a` (x in byte 0, z in byte 1, half
    /// cells), a drum tower, and their places adding up to `b` [guess: the distance is the wrapped straight line].
    fn village_met(&self, row: &ObjectiveRow) -> bool {
        let half_to_cell = |v: u32| ((v & 0xFF) as i32 + 1) / 2;
        let at = (half_to_cell(row.a), half_to_cell(row.a >> 8));
        let size = self.terrain.size() as i32;
        let d = |a: i32, b: i32| (a - b).rem_euclid(size).min((b - a).rem_euclid(size));
        let r = row.c as i32;
        let near: Vec<_> = self
            .built()
            .filter(|b| {
                let (x, z) = b.centre();
                let (dx, dz) = (
                    d(crate::unit::cell_of(x), at.0),
                    d(crate::unit::cell_of(z), at.1),
                );
                dx * dx + dz * dz <= r * r
            })
            .collect();
        let places: u32 = near.iter().map(|b| b.kind.capacity() as u32).sum();
        near.iter().any(|b| b.kind == BuildingKind::DrumTower) && places >= row.b
    }

    /// The player's reward, in its books for the rest of the level.
    pub(crate) fn grant(&mut self, reward: Reward) {
        let Some(t) = self.tribe_state.get_mut(PLAYER.as_usize()) else {
            return;
        };
        match reward {
            Reward::Spell(model) => {
                if let Some(kind) = SpellKind::from_model(model)
                    && t.spells
                        .slot(kind)
                        .is_some_and(|s| s.availability != Availability::Known)
                {
                    t.spells.set(kind, Availability::Known);
                }
            }
            Reward::Building(model) => {
                if let Some(kind) = crate::build_book::panel_kind(model) {
                    t.buildings
                        .set(kind, crate::build_book::BuildAvailability::Available);
                }
            }
            Reward::Vehicle(_) => {}
        }
    }

    /// Every 16 turns after turn 16, single player only: each objective not met yet is tested; a met one is marked
    /// and its reward granted.
    pub(crate) fn tend_bonus(&mut self) {
        if self.multiplayer
            || self.bonus.iter().all(Option::is_none)
            || !tribe_out_check_at(self.now)
        {
            return;
        }
        for i in 0..self.bonus.len() {
            let Some(o) = self.bonus[i].filter(|o| !o.met) else {
                continue;
            };
            if self.objective_met(&o.row) {
                self.bonus[i] = Some(Objective { met: true, ..o });
                self.grant(o.reward);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::building::Building;
    use crate::site::ReincarnationSite;
    use crate::terrain::Heightmap;
    use crate::time::Ticks;

    fn map() -> GameMap {
        let mut terrain = Heightmap::new(64);
        for z in 0..64 {
            for x in 0..64 {
                terrain.set(x, z, 100);
            }
        }
        let sites = vec![
            ReincarnationSite::at_cell(TribeId::Blue, (10, 10), 100),
            ReincarnationSite::at_cell(TribeId::Red, (50, 50), 100),
        ];
        GameMap::bare("t", terrain, sites)
    }

    fn row(kind: u32, a: u32, b: u32, c: u32) -> ObjectiveRow {
        ObjectiveRow { kind, a, b, c }
    }

    #[test]
    fn a_campaign_level_s_number_from_its_file_name() {
        use std::path::Path;
        assert_eq!(level_number(Path::new("x/LEVL2004.DAT")), Some(4));
        assert_eq!(level_number(Path::new("levl2079.dat")), Some(79));
        assert_eq!(level_number(Path::new("custom.dat")), None);
    }

    #[test]
    fn the_eight_kinds() {
        let mut map = map();
        let red = map
            .spawn(TribeId::Red, UnitKind::Brave, (50 * 512, 50 * 512))
            .id;
        map.spawn(TribeId::Blue, UnitKind::Brave, (10 * 512, 10 * 512));
        assert!(!map.objective_met(&row(1, 2, 0, 0)), "red has people");
        assert!(map.objective_met(&row(6, 1, 0, 0)));
        assert!(!map.objective_met(&row(6, 2, 0, 0)));
        map.kills[0][1] = 3;
        assert!(map.objective_met(&row(3, 3, 0, 0)) && !map.objective_met(&row(3, 4, 0, 0)));
        map.units.retain(|u| u.id != red);
        assert!(map.objective_met(&row(1, 2, 0, 0)) && map.objective_met(&row(2, 0, 0, 0)));
        map.spawn(
            crate::tribes::Owner::Wild,
            UnitKind::Wildman,
            (30 * 512, 30 * 512),
        );
        assert!(!map.objective_met(&row(5, 0, 0, 0)), "a wildman left");
        assert!(map.objective_met(&row(7, 0, 0, 0)));
        map.fought = true;
        assert!(!map.objective_met(&row(7, 0, 0, 0)), "fought");
        map.add_building(Building::new(
            BuildingKind::DrumTower,
            TribeId::Blue,
            20 * 512 + 256,
            20 * 512 + 256,
            0,
        ));
        let a = 40 | 40 << 8;
        assert!(
            map.objective_met(&row(4, a, 1, 3)),
            "a tower near cell (20, 20)"
        );
        assert!(!map.objective_met(&row(4, a, 2, 3)), "one place only");
        assert!(!map.objective_met(&row(4, 60 | 60 << 8, 1, 3)), "far");
        assert!(map.objective_met(&row(8, 4, 1, 0)) && !map.objective_met(&row(8, 4, 2, 0)));
    }

    #[test]
    fn someone_defending_themselves_has_fought_too() {
        let mut map = map();
        map.spawn(TribeId::Red, UnitKind::Brave, (10 * 512, 40 * 512));
        map.spawn(TribeId::Yellow, UnitKind::Warrior, (11 * 512, 40 * 512));
        // Red is still there after that fight.
        map.spawn(TribeId::Red, UnitKind::Brave, (55 * 512, 55 * 512));
        map.spawn(TribeId::Blue, UnitKind::Brave, (40 * 512, 10 * 512));
        map.run(Ticks::new(100));
        assert!(!map.fought, "others do");
        assert_eq!(map.record_flags(), 0);
        map.spawn(TribeId::Red, UnitKind::Warrior, (41 * 512, 10 * 512));
        map.run(Ticks::new(100));
        assert_eq!(map.record_flags(), FOUGHT_FLAG);
    }

    #[test]
    fn a_met_objective_grants_its_spell_on_a_tribe_out_turn_and_sets_its_flag() {
        let mut map = map();
        map.spawn(TribeId::Blue, UnitKind::Brave, (10 * 512, 10 * 512));
        map.bonus = [
            None,
            Some(Objective {
                row: row(6, 1, 0, 0),
                reward: Reward::Spell(SpellKind::Swarm.model()),
                met: false,
            }),
            None,
        ];
        map.tribe_state[0]
            .spells
            .set(SpellKind::Swarm, Availability::Hidden);
        map.run(Ticks::new(16));
        assert_eq!(map.bonus_flags(), 0, "not before turn 32");
        map.run(Ticks::new(16));
        assert_eq!(map.bonus_flags(), FIRST_FLAG << 1);
        let slot = map.tribe_state[0].spells.slot(SpellKind::Swarm).unwrap();
        assert_eq!((slot.availability, slot.charges), (Availability::Known, 0));
        assert_eq!(
            map.bonus_rewards(),
            vec![Reward::Spell(SpellKind::Swarm.model())]
        );
    }
}
