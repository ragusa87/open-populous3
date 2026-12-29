//! The Encyclopaedia's topics (rev/menus.md "Encyclopaedia"): their numbers, which are locked until their spell or
//! building is there, the one for a thing or a panel widget, and the history of those read.

use crate::blueprint::Plan;
use crate::hover::HoverTarget;
use game_core::build_book::BuildAvailability;
use game_core::building::BuildingKind;
use game_core::map::GameMap;
use game_core::spell_book::{Availability, SpellKind};
use game_core::totem::TotemKind;
use game_core::tribes::TribeId;
use game_core::unit::UnitKind;
use game_core::vehicle::VehicleKind;

/// Topic N is language text `FIRST_TEXT + N`.
pub const FIRST_TEXT: usize = 983;
pub const MENU: usize = 0;
pub const HOME: usize = 1;
const TREES: usize = 3;
const WATER: usize = 4;
const SITE: usize = 5;
const STONE_HEAD: usize = 6;
const VAULT: usize = 7;
const TOTEM_POLE: usize = 8;
const WILDMEN: usize = 9;
const BOATS: usize = 10;
const BALLOONS: usize = 11;
const GUARD_POST: usize = 21;
const PANEL: usize = 63;
/// What a locked link opens.
pub const NOT_DISCOVERED: usize = 74;
#[cfg(test)]
pub const COUNT: usize = 88;

const SPELLS: [(usize, SpellKind); 20] = [
    (23, SpellKind::Blast),
    (24, SpellKind::Convert),
    (25, SpellKind::GhostArmy),
    (26, SpellKind::Swarm),
    (27, SpellKind::Invisibility),
    (28, SpellKind::LandBridge),
    (29, SpellKind::Lightning),
    (30, SpellKind::Hypnotism),
    (31, SpellKind::Whirlwind),
    (32, SpellKind::Swamp),
    (33, SpellKind::Flatten),
    (34, SpellKind::Earthquake),
    (35, SpellKind::Erosion),
    (36, SpellKind::Firestorm),
    (37, SpellKind::AngelOfDeath),
    (38, SpellKind::Volcano),
    (59, SpellKind::MagicalShield),
    (60, SpellKind::Teleport),
    (61, SpellKind::Bloodlust),
    (62, SpellKind::Armageddon),
];

const BUILDINGS: [(usize, BuildingKind); 8] = [
    (13, BuildingKind::Hut { size: 1 }),
    (14, BuildingKind::DrumTower),
    (15, BuildingKind::WarriorTraining),
    (16, BuildingKind::Temple),
    (17, BuildingKind::SpyTraining),
    (18, BuildingKind::FirewarriorTraining),
    (19, BuildingKind::BoatHut),
    (20, BuildingKind::AirshipHut),
];

/// The spell whose page topic `n` is.
pub fn spell(n: usize) -> Option<SpellKind> {
    SPELLS.iter().find(|s| s.0 == n).map(|s| s.1)
}

/// The page of spell `kind`.
pub fn of_spell(kind: SpellKind) -> Option<usize> {
    SPELLS.iter().find(|s| s.1 == kind).map(|s| s.0)
}

/// The pages of our panel's tabs, in their order: spells, buildings, statistics.
pub const OUR_TABS: [usize; 3] = [72, 71, PANEL];

/// The page of what the Build page places.
pub fn of_plan(plan: Plan) -> Option<usize> {
    match plan {
        Plan::Campfire => Some(GUARD_POST),
        Plan::Building(kind) => BUILDINGS.iter().find(|b| b.1 == kind).map(|b| b.0),
    }
}

/// What the Build page places that topic `n` is about: a building, or the guard post.
pub fn plan(n: usize) -> Option<Plan> {
    if n == GUARD_POST {
        return Some(Plan::Campfire);
    }
    let building = BUILDINGS.iter().find(|b| b.0 == n);
    building.map(|b| Plan::Building(b.1))
}

/// The building topic `n` needs: its own page's, or the one that makes what the page is about.
fn building(n: usize) -> Option<BuildingKind> {
    match n {
        BOATS | 55 => Some(BuildingKind::BoatHut),
        BALLOONS | 56 => Some(BuildingKind::AirshipHut),
        42 => Some(BuildingKind::WarriorTraining),
        43 => Some(BuildingKind::FirewarriorTraining),
        44 => Some(BuildingKind::Temple),
        45 | 57 => Some(BuildingKind::SpyTraining),
        _ => BUILDINGS.iter().find(|b| b.0 == n).map(|b| b.1),
    }
}

/// Whether `player` may read topic `n`: a spell's once it is his, a building's (its followers', its vehicles') once he
/// can build it, the others always.
pub fn open_to(map: &GameMap, player: TribeId, n: usize) -> bool {
    let state = &map.tribe_state[player.as_usize()];
    if let Some(kind) = spell(n) {
        return state.spells.slot(kind).is_some_and(|s| {
            !matches!(
                s.availability,
                Availability::Hidden | Availability::Discoverable
            )
        });
    }
    building(n).is_none_or(|kind| {
        state
            .buildings
            .slot(kind)
            .is_some_and(|s| s.availability == BuildAvailability::Available)
    })
}

/// The page of what the pointer is over in the world.
pub fn of_thing(map: &GameMap, thing: HoverTarget) -> Option<usize> {
    Some(match thing {
        HoverTarget::Unit(id) => match map.unit(id)?.shown_kind(crate::units::PLAYER) {
            UnitKind::Shaman => 40,
            UnitKind::Brave => 41,
            UnitKind::Warrior => 42,
            UnitKind::Firewarrior => 43,
            UnitKind::Preacher => 44,
            UnitKind::Spy => 45,
            UnitKind::Wildman => WILDMEN,
            UnitKind::AngelOfDeath => return None,
        },
        HoverTarget::Vehicle(id) => match map.vehicles.get(id)?.kind {
            VehicleKind::Boat => BOATS,
            VehicleKind::Balloon => BALLOONS,
        },
        HoverTarget::Wood(_) | HoverTarget::Tree(_) => TREES,
        HoverTarget::Totem(id) => match map.totems.iter().find(|t| t.id == id)?.kind {
            TotemKind::StoneHead => STONE_HEAD,
            TotemKind::Pole(_) => TOTEM_POLE,
            _ => return None,
        },
        HoverTarget::Building(id) => match map.building(id)?.kind {
            BuildingKind::Hut { .. } => 13,
            BuildingKind::Vault => VAULT,
            BuildingKind::GuardPost => GUARD_POST,
            kind => BUILDINGS.iter().find(|b| b.1 == kind).map_or(13, |b| b.0),
        },
        HoverTarget::Campfire(_) => GUARD_POST,
        HoverTarget::Swamp(_) | HoverTarget::Ashes(_) | HoverTarget::Unexplored(_) => return None,
    })
}

/// Whether a cell `(dx, dz)` from a reincarnation site's cell is in its area (rev/ui.md "Encyclopaedia: the query
/// button, inline pictures, the site's area" [exe]): the 3 x 3 neighbourhoods of the cells of disc 3 round it, a
/// 9 x 9 square without its corners, 77 cells.
pub fn in_site_area((dx, dz): (i32, i32)) -> bool {
    let (x, z) = (dx.abs(), dz.abs());
    x <= SITE_REACH && z <= SITE_REACH && !(x == SITE_REACH && z == SITE_REACH)
}

/// The page of the ground at `cell`: a reincarnation site's area (cells with a building left out), the sea.
pub fn of_ground(map: &GameMap, cell: (i32, i32)) -> Option<usize> {
    let size = map.terrain.size() as i32;
    let d = |a: i32, b: i32| {
        let d = (b - a).rem_euclid(size);
        if d > size / 2 { d - size } else { d }
    };
    let near = |at: (i32, i32)| in_site_area((d(at.0, cell.0), d(at.1, cell.1)));
    let centre = (cell.0 * 512 + 256, cell.1 * 512 + 256);
    let built = map
        .buildings
        .iter()
        .any(|b| b.covers((centre.0 as u16, centre.1 as u16), 0));
    if !built
        && map
            .sites
            .iter()
            .any(|s| near((i32::from(s.x / 512), i32::from(s.z / 512))))
    {
        Some(SITE)
    } else {
        map.terrain.is_water(cell.0, cell.1).then_some(WATER)
    }
}

/// How far along the axes from its cell a reincarnation site's area reaches, cells.
const SITE_REACH: i32 = 4;

/// The page of a panel widget, by the text number of its tooltip; the panel's own for one without a page.
pub fn of_widget(tooltip: usize) -> usize {
    match tooltip {
        753 => 64,
        758 => 66,
        759 | 968 => 67,
        965 => 68,
        952 | 953 => 69,
        761..=766 => 70,
        754 => 71,
        755 => 72,
        756 => 73,
        966 => 76,
        _ => PANEL,
    }
}

/// The topics read, as a browser keeps them: the oldest goes past `HISTORY`, a new one drops those gone back from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct History {
    read: Vec<usize>,
    at: usize,
}

const HISTORY: usize = 64;

impl Default for History {
    fn default() -> Self {
        History {
            read: vec![HOME],
            at: 0,
        }
    }
}

impl History {
    pub fn topic(&self) -> usize {
        self.read[self.at]
    }

    /// Shows topic `n`; false when it is already there.
    pub fn open(&mut self, n: usize) -> bool {
        if n == self.topic() {
            return false;
        }
        self.read.truncate(self.at + 1);
        self.read.push(n);
        if self.read.len() > HISTORY {
            self.read.remove(0);
        }
        self.at = self.read.len() - 1;
        true
    }

    pub fn back(&mut self) -> bool {
        let moved = self.at > 0;
        self.at -= usize::from(moved);
        moved
    }

    pub fn forward(&mut self) -> bool {
        let moved = self.at + 1 < self.read.len();
        self.at += usize::from(moved);
        moved
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_history_goes_back_and_forth_and_forgets_the_oldest() {
        let mut h = History::default();
        assert_eq!(h.topic(), HOME);
        assert!(!h.back() && !h.forward() && !h.open(HOME));
        assert!(h.open(2) && h.open(3) && h.back());
        assert_eq!(h.topic(), 2);
        assert!(h.forward() && h.topic() == 3 && h.back());
        assert!(h.open(7));
        assert!(!h.forward(), "a new page drops those gone back from");
        assert!(h.back() && h.topic() == 2);
        for n in 0..200 {
            h.open(n % 50 + 10);
        }
        assert_eq!(h.read.len(), HISTORY);
        let steps = (0..100).filter(|_| h.back()).count();
        assert_eq!(steps, HISTORY - 1);
    }

    #[test]
    fn a_page_opens_with_its_spell_or_its_building() {
        let blue = TribeId::Blue;
        let mut map = GameMap::sandbox_buildings();
        map.tribe_state[blue.as_usize()]
            .spells
            .set(SpellKind::Volcano, Availability::Discoverable);
        assert!(!open_to(&map, blue, 38));
        map.tribe_state[blue.as_usize()]
            .spells
            .set(SpellKind::Volcano, Availability::Known);
        assert!(open_to(&map, blue, 38));
        for n in [17, 45, 57] {
            assert!(open_to(&map, blue, n), "{n}");
        }
        map.tribe_state[blue.as_usize()]
            .buildings
            .set(BuildingKind::SpyTraining, BuildAvailability::Discoverable);
        for n in [17, 45, 57] {
            assert!(!open_to(&map, blue, n), "{n}: the hut, the spy, sabotage");
        }
        assert!(open_to(&map, blue, 41) && open_to(&map, blue, NOT_DISCOVERED));
    }

    #[test]
    fn things_and_ground_have_their_page() {
        let map = GameMap::sandbox_buildings();
        let shaman = map.units.iter().find(|u| u.kind == UnitKind::Shaman);
        if let Some(s) = shaman {
            assert_eq!(of_thing(&map, HoverTarget::Unit(s.id)), Some(40));
        }
        let tower = map
            .buildings
            .iter()
            .find(|b| b.kind == BuildingKind::DrumTower)
            .unwrap();
        assert_eq!(of_thing(&map, HoverTarget::Building(tower.id)), Some(14));
        let sea = (0..128)
            .flat_map(|x| (0..128).map(move |z| (x, z)))
            .find(|&(x, z)| map.terrain.is_water(x, z))
            .unwrap();
        assert_eq!(of_ground(&map, sea), Some(WATER));
        assert_eq!((of_widget(753), of_widget(1)), (64, PANEL));
    }

    #[test]
    fn every_plan_and_spell_of_our_panel_has_its_page() {
        for i in 0..10 {
            if let Some(plan) = crate::hud::build::plan_at(i) {
                assert_eq!(of_plan(plan).and_then(super::plan), Some(plan));
            }
        }
        for s in &game_core::spell_book::SpellBook::unlimited().slots {
            assert_eq!(of_spell(s.kind).and_then(spell), Some(s.kind));
        }
        assert_eq!(OUR_TABS.len(), crate::hud::TABS.len());
    }

    #[test]
    fn a_site_s_area_is_77_cells_a_9_by_9_square_without_its_corners() {
        let cells = (-6..=6)
            .flat_map(|z| (-6..=6).map(move |x| (x, z)))
            .filter(|&c| in_site_area(c))
            .count();
        assert_eq!(cells, 77);
        assert!(in_site_area((4, 3)) && !in_site_area((4, 4)) && !in_site_area((5, 0)));
    }
}
