//! What the planet view shows, one flat mark per thing (pop3-rev-analysis.md "Minimap and planet view" "What the
//! globe shows"): person shapes by kind, building icons, vehicles, trees, pillars, prayer heads and the fights'
//! swords. Pure: the map in, the marks out; `draw` places them on the screen.

use game_core::building::{BuildingKind, Stage};
use game_core::map::GameMap;
use game_core::totem::TotemKind;
use game_core::tribes::{Owner, TribeId};
use game_core::unit::UnitKind;
use game_core::vehicle::VehicleKind;
use pop3_format::WORLD_UNITS_PER_CELL;

/// A person's shape (`shapes::person`), in its tribe's shade with a near-black outline.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Shape {
    /// A filled disc this many pixels across: brave and wildman 5, shaman 7, Angel of Death 11.
    Disc(u8),
    /// Warrior.
    Diamond,
    /// Preacher.
    Plus,
    /// Spy: pointing up.
    Triangle,
    /// Firewarrior: 9 x 9.
    Square,
}

/// What draws an icon without the original sprites (`shapes::stand_in`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum StandIn {
    Building,
    /// A hut: one circle per place, filled for each person inside.
    Hut { places: u8, inside: u8 },
    Boat,
    Balloon,
    /// A prayer head, by its icon's look.
    Head(HeadLook),
    Campfire,
}

/// The three looks of the prayer heads' icons (`head_icon`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum HeadLook {
    /// The stone and winged-death totems (123).
    Totem,
    /// The stone head (124).
    StoneHead,
    /// A totem pole (122).
    Pole,
}

/// A prayer head's look.
pub fn head_look(kind: TotemKind) -> HeadLook {
    match kind {
        TotemKind::StoneHead => HeadLook::StoneHead,
        TotemKind::Pole(_) => HeadLook::Pole,
        TotemKind::Totem | TotemKind::WingedDeath | TotemKind::Prayer => HeadLook::Totem,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MarkKind {
    /// `translucent`: the player's ghost army.
    Person { shape: Shape, owner: Owner, translucent: bool },
    /// An original panel sprite (`hfx0-0.dat`), `stand_in` without it.
    Icon { sprite: usize, owner: Owner, stand_in: StandIn },
    /// Trees and wood piles: a green triangle over a black one.
    Tree,
    /// A reincarnation site pillar: a grey disc with two rings of its tribe's colour.
    Pillar(TribeId),
    /// A fight: crossed swords (hfx 59), bottom-centred on its middle person, blinking.
    Fight,
}

/// One mark: where (map cells) and what. Fights stand on their point; every other mark is centred on it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mark {
    pub at: (f32, f32),
    pub kind: MarkKind,
}

/// The fight swords' sprite.
pub const SWORDS_SPRITE: usize = 59;
/// Turns the fight swords show, then hide.
pub const FIGHT_BLINK_TURNS: u32 = 4;

/// The shape of a person of `kind`.
pub fn shape(kind: UnitKind) -> Shape {
    match kind {
        UnitKind::Brave | UnitKind::Wildman => Shape::Disc(5),
        UnitKind::Shaman => Shape::Disc(7),
        UnitKind::AngelOfDeath => Shape::Disc(11),
        UnitKind::Warrior => Shape::Diamond,
        UnitKind::Preacher => Shape::Plus,
        UnitKind::Spy => Shape::Triangle,
        UnitKind::Firewarrior => Shape::Square,
    }
}

/// A hut's icon: its size's empty icon (small 134, medium 138, large 143) plus one per occupant, the size's last
/// icon when full. [guess: the three bases are the three hut sizes, each followed by its "n inside" icons up to the
/// next base; read from the sprite numbers, not traced.]
pub fn hut_icon(size: u8, occupants: usize) -> usize {
    let (base, next) = match size {
        0 | 1 => (134, 138),
        2 => (138, 143),
        _ => (143, 149),
    };
    base + occupants.min(next - base - 1)
}

/// A drum tower's icon: empty 120, else by who holds its last garrison slot.
pub fn tower_icon(last: Option<UnitKind>) -> usize {
    match last {
        None => 120,
        Some(UnitKind::Warrior) => 116,
        Some(UnitKind::Firewarrior) => 117,
        Some(UnitKind::Preacher) => 118,
        Some(UnitKind::Spy) => 119,
        Some(UnitKind::Shaman) => 133,
        Some(_) => 163,
    }
}

/// A finished building's icon (huts and towers aside).
pub fn building_icon(kind: BuildingKind) -> usize {
    match kind {
        BuildingKind::Temple => 166,
        BuildingKind::SpyTraining => 167,
        BuildingKind::WarriorTraining => 164,
        BuildingKind::FirewarriorTraining => 165,
        BuildingKind::BoatHut => 168,
        BuildingKind::AirshipHut => 169,
        BuildingKind::Vault => 121,
        BuildingKind::Prison => 149,
        _ => 1076,
    }
}

/// A prayer head's icon: 123 the stone and winged-death totems, 124 the stone head, 122 a totem pole.
pub fn head_icon(kind: TotemKind) -> usize {
    match kind {
        TotemKind::StoneHead => 124,
        TotemKind::Pole(_) => 122,
        TotemKind::Totem | TotemKind::WingedDeath | TotemKind::Prayer => 123,
    }
}

/// The camp fire's icon.
pub const CAMPFIRE_ICON: usize = 1083;

/// A vehicle's icon: boats 125 + tribe, balloons 129 + tribe.
pub fn vehicle_icon(kind: VehicleKind, owner: Owner) -> usize {
    let tribe = owner.tribe().map_or(0, |t| t as usize);
    match kind {
        VehicleKind::Boat => 125 + tribe,
        VehicleKind::Balloon => 129 + tribe,
    }
}

fn cells((x, z): (u16, u16)) -> (f32, f32) {
    let c = WORLD_UNITS_PER_CELL as f32;
    (x as f32 / c, z as f32 / c)
}

fn cell_of((x, z): (u16, u16)) -> (i32, i32) {
    ((x as u32 / WORLD_UNITS_PER_CELL) as i32, (z as u32 / WORLD_UNITS_PER_CELL) as i32)
}

/// Every mark `player` sees on `map`, at turn `turn` (the fights' blink). Another tribe's things (allies too) are
/// hidden on cells the player has not explored when the fog is on; the player's own always show; fights show
/// through it. Never shown: discoveries, shots, spells, people inside a building.
pub fn marks(map: &GameMap, player: TribeId, turn: u32) -> Vec<Mark> {
    let hidden = |owner: Owner, at: (u16, u16)| owner != Owner::Tribe(player) && map.fog.as_ref().is_some_and(|f| f.hides(player, cell_of(at)));
    let mut out = Vec::new();
    for b in &map.buildings {
        if b.stage() != Stage::Built || hidden(b.owner, b.centre()) {
            continue;
        }
        let inside = || map.units.iter().filter(|u| u.inside.as_ref().is_some_and(|i| i.building == b.id));
        let (sprite, stand_in) = match b.kind {
            BuildingKind::Hut { size } => {
                let shown = if b.owner == Owner::Tribe(player) { inside().count() } else { 0 };
                let places = b.kind.capacity();
                (hut_icon(size, shown), StandIn::Hut { places, inside: shown.min(places as usize) as u8 })
            }
            BuildingKind::DrumTower => (tower_icon(inside().last().map(|u| u.kind)), StandIn::Building),
            BuildingKind::WallPiece | BuildingKind::Gate => continue,
            kind => (building_icon(kind), StandIn::Building),
        };
        out.push(Mark { at: cells(b.centre()), kind: MarkKind::Icon { sprite, owner: b.owner, stand_in } });
    }
    for c in &map.campfires {
        if !hidden(c.owner, (c.x, c.z)) {
            out.push(Mark { at: cells((c.x, c.z)), kind: MarkKind::Icon { sprite: CAMPFIRE_ICON, owner: c.owner, stand_in: StandIn::Campfire } });
        }
    }
    for (_, v) in map.vehicles.iter() {
        if !hidden(v.owner, (v.x, v.z)) {
            let stand_in = if v.kind == VehicleKind::Boat { StandIn::Boat } else { StandIn::Balloon };
            out.push(Mark { at: cells((v.x, v.z)), kind: MarkKind::Icon { sprite: vehicle_icon(v.kind, v.owner), owner: v.owner, stand_in } });
        }
    }
    let scenery = |at: (u16, u16)| map.fog.as_ref().is_some_and(|f| f.hides(player, cell_of(at)));
    for t in map.trees.iter().filter(|t| t.size > 0 && !scenery((t.x, t.z))) {
        out.push(Mark { at: cells((t.x, t.z)), kind: MarkKind::Tree });
    }
    for w in map.wood.iter().filter(|w| !scenery((w.x, w.z))) {
        out.push(Mark { at: cells((w.x, w.z)), kind: MarkKind::Tree });
    }
    for s in &map.sites {
        for slot in 0..8u8 {
            let at = s.slot_target(slot);
            if s.pillar_built(slot).is_some() && !hidden(Owner::Tribe(s.owner), at) {
                out.push(Mark { at: cells(at), kind: MarkKind::Pillar(s.owner) });
            }
        }
    }
    for t in map.totems.iter().filter(|t| !t.is_gone() && !scenery((t.x, t.z))) {
        out.push(Mark { at: cells((t.x, t.z)), kind: MarkKind::Icon { sprite: head_icon(t.kind), owner: Owner::Wild, stand_in: StandIn::Head(head_look(t.kind)) } });
    }
    for u in &map.units {
        if u.inside.is_some() || hidden(u.owner, (u.x, u.z)) {
            continue;
        }
        let translucent = u.statuses.ghost && u.owner == Owner::Tribe(player);
        out.push(Mark { at: cells((u.x, u.z)), kind: MarkKind::Person { shape: shape(u.kind), owner: u.owner, translucent } });
    }
    if turn % (2 * FIGHT_BLINK_TURNS) < FIGHT_BLINK_TURNS {
        for (_, m) in map.coordinators.melees.iter() {
            let at = m.centre.and_then(|id| map.units.iter().find(|u| u.id == id)).map_or(m.at, |u| (u.x, u.z));
            out.push(Mark { at: cells(at), kind: MarkKind::Fight });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use game_core::building::Building;

    /// A map with no things at all.
    fn blank() -> GameMap {
        let mut map = GameMap::sandbox_walk();
        map.units.clear();
        map.buildings.clear();
        map.trees.clear();
        map.wood.clear();
        map.sites.clear();
        map.totems.clear();
        map.campfires.clear();
        map
    }

    fn unit_at(map: &mut GameMap, kind: UnitKind, owner: TribeId, cell: (u16, u16)) -> game_core::unit::UnitId {
        map.spawn(owner, kind, (cell.0 * 512 + 256, cell.1 * 512 + 256)).id
    }

    fn people(marks: &[Mark]) -> Vec<Shape> {
        marks.iter().filter_map(|m| match m.kind {
            MarkKind::Person { shape, .. } => Some(shape),
            _ => None,
        }).collect()
    }

    #[test]
    fn each_kind_of_person_has_its_shape() {
        assert_eq!(shape(UnitKind::Brave), Shape::Disc(5));
        assert_eq!(shape(UnitKind::Shaman), Shape::Disc(7));
        assert_eq!(shape(UnitKind::Warrior), Shape::Diamond);
        assert_eq!(shape(UnitKind::Firewarrior), Shape::Square);
    }

    #[test]
    fn a_hut_shows_its_occupants_up_to_its_size() {
        assert_eq!(hut_icon(1, 0), 134);
        assert_eq!(hut_icon(1, 2), 136);
        assert_eq!(hut_icon(1, 9), 137, "full");
        assert_eq!(hut_icon(2, 0), 138);
        assert_eq!(hut_icon(3, 5), 148);
    }

    #[test]
    fn people_inside_a_building_are_not_drawn() {
        let mut map = blank();
        unit_at(&mut map, UnitKind::Brave, TribeId::Blue, (10, 10));
        let w = unit_at(&mut map, UnitKind::Warrior, TribeId::Blue, (12, 10));
        assert_eq!(people(&marks(&map, TribeId::Blue, 0)), vec![Shape::Disc(5), Shape::Diamond]);
        let b = map.new_id_of();
        map.units.iter_mut().find(|u| u.id == w).unwrap().inside = Some(game_core::unit::Inside { building: b, door: (0, 0) });
        assert_eq!(people(&marks(&map, TribeId::Blue, 0)), vec![Shape::Disc(5)]);
    }

    #[test]
    fn a_hut_s_occupants_show_on_the_player_s_own_only() {
        let mut map = blank();
        for owner in [TribeId::Blue, TribeId::Red] {
            let mut hut = Building::new(BuildingKind::Hut { size: 1 }, owner, 20 * 512, 20 * 512, 0);
            hut.id = map.new_id_of();
            let id = hut.id;
            map.buildings.push(hut);
            let u = unit_at(&mut map, UnitKind::Brave, owner, (20, 20));
            map.units.iter_mut().find(|x| x.id == u).unwrap().inside = Some(game_core::unit::Inside { building: id, door: (0, 0) });
        }
        let icons: Vec<usize> = marks(&map, TribeId::Blue, 0).iter().filter_map(|m| match m.kind {
            MarkKind::Icon { sprite, .. } => Some(sprite),
            _ => None,
        }).collect();
        assert_eq!(icons, vec![135, 134]);
    }

    #[test]
    fn unexplored_ground_hides_the_other_tribes_not_the_player() {
        let mut map = blank();
        map.fog = Some(game_core::fog::Fog::new(128, [TribeId::Blue].into_iter()));
        unit_at(&mut map, UnitKind::Brave, TribeId::Blue, (40, 40));
        unit_at(&mut map, UnitKind::Spy, TribeId::Red, (60, 60));
        assert_eq!(people(&marks(&map, TribeId::Blue, 0)), vec![Shape::Disc(5)]);
        map.fog.as_mut().unwrap().reveal(TribeId::Blue, (60, 60), 2);
        assert_eq!(people(&marks(&map, TribeId::Blue, 0)), vec![Shape::Disc(5), Shape::Triangle]);
    }

    #[test]
    fn a_fight_shows_its_swords_4_turns_in_8_for_everyone() {
        let mut map = blank();
        let (a, b) = (unit_at(&mut map, UnitKind::Warrior, TribeId::Red, (30, 30)), unit_at(&mut map, UnitKind::Warrior, TribeId::Green, (31, 30)));
        let (a, b) = (map.units.iter().find(|u| u.id == a).unwrap().clone(), map.units.iter().find(|u| u.id == b).unwrap().clone());
        let id = map.new_id_of();
        map.coordinators.melees.insert(id, game_core::melee::Melee::new(&a, &b, 0));
        map.fog = Some(game_core::fog::Fog::new(128, [TribeId::Blue].into_iter()));
        let fights = |turn| marks(&map, TribeId::Blue, turn).iter().filter(|m| m.kind == MarkKind::Fight).count();
        assert_eq!((0..8).map(fights).collect::<Vec<_>>(), [1, 1, 1, 1, 0, 0, 0, 0], "through the fog");
        assert!(people(&marks(&map, TribeId::Blue, 0)).is_empty(), "its fighters stay hidden");
    }
}
