//! What the planet view shows, one flat mark per thing (rev/ui.md "Minimap and planet view" "What the
//! globe shows"): person shapes by kind, building icons, vehicles, trees, pillars, prayer heads and the fights'
//! swords, the swarms' bees and the ground fires. Pure: the map in, the marks out; `draw` places them on the screen.

use game_core::building::{BuildingKind, Stage};
use game_core::effect::EffectKind;
use game_core::map::GameMap;
use game_core::totem::TotemKind;
use game_core::tribes::{Owner, TribeId};
use game_core::unit::UnitKind;
use game_core::vehicle::VehicleKind;
use pop3_format::WORLD_UNITS_PER_CELL;

/// A person's shape (`shapes::person`), in its tribe's shade with a near-black outline.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Shape {
    /// A filled disc this many pixels across, outline included: brave and wildman 5, shaman 7, Angel of Death 11.
    Disc(u8),
    /// Warrior.
    Diamond,
    /// Preacher.
    Plus,
    /// Spy: pointing up.
    Triangle,
    /// Firewarrior: 9 x 9, outline included.
    Square,
}

/// What draws an icon without the original sprites (`shapes::stand_in`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum StandIn {
    /// A building: a frame in its owner's colour round what it is for.
    Building(Look),
    /// A vehicle (`Look::Boat` or `Look::Balloon`), seen from the side: white, its sail or envelope of its owner's colour.
    Vehicle(Look),
    /// A prayer head, by its icon's look.
    Head(HeadLook),
    Campfire,
    /// A swamp: a headstone.
    Swamp,
}

/// What a building's stand-in shows inside its frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Look {
    /// The person it trains: that person's shape.
    Person(Shape),
    /// A drum tower by its last occupant's shape.
    Tower(Shape),
    /// An empty drum tower.
    Empty,
    Boat,
    Balloon,
    Vault,
    Prison,
    /// Anything else: a house.
    House,
}

/// A finished building's look, `last` a drum tower's last occupant (huts aside: `MarkKind::Hut`).
pub fn look(kind: BuildingKind, last: Option<UnitKind>) -> Look {
    match kind {
        BuildingKind::DrumTower => last.map_or(Look::Empty, |k| Look::Tower(shape(k))),
        BuildingKind::Temple => Look::Person(Shape::Plus),
        BuildingKind::SpyTraining => Look::Person(Shape::Triangle),
        BuildingKind::WarriorTraining => Look::Person(Shape::Diamond),
        BuildingKind::FirewarriorTraining => Look::Person(Shape::Square),
        BuildingKind::BoatHut => Look::Boat,
        BuildingKind::AirshipHut => Look::Balloon,
        BuildingKind::Vault => Look::Vault,
        BuildingKind::Prison => Look::Prison,
        _ => Look::House,
    }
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
    Person {
        shape: Shape,
        owner: Owner,
        translucent: bool,
    },
    /// An original panel sprite (`hfx0-0.dat`), `stand_in` without it.
    Icon {
        sprite: usize,
        owner: Owner,
        stand_in: StandIn,
    },
    /// A hut: the original's sprite for its places and the people inside (`hut_icon`), without it a white house
    /// with a ring per place on its wall, filled in its owner's colour for each person inside.
    Hut {
        owner: Owner,
        places: u8,
        inside: u8,
    },
    /// Trees and wood piles: a green triangle over a black one.
    Tree,
    /// A reincarnation site's stone: a small circle of its tribe's colour with a cross in it.
    Pillar(TribeId),
    /// A fight: crossed swords (hfx 59), bottom-centred on its middle person, blinking.
    Fight,
    /// A swarm: six small black squares (`shapes::bees`), in one of `BEE_PATTERNS` layouts.
    Bees(u8),
    /// A ground fire: its current sprite (`fire_sprite`), bottom-anchored.
    Fire(usize),
}

/// One mark: where (map cells) and what. Fights stand on their point; every other mark is centred on it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mark {
    pub at: (f32, f32),
    pub kind: MarkKind,
}

/// A ground fire's sprites (rev/spell-art.md "Effect sprites", type 0x0A), one frame a turn [ours: the original
/// advances them once per drawn frame].
pub const FIRE_SPRITES: (usize, u32) = (1120, 4);
/// How many layouts the bees cycle through, one a turn [ours].
pub const BEE_PATTERNS: u8 = 4;

/// A ground fire's sprite at `turn`.
pub fn fire_sprite(turn: u32) -> usize {
    FIRE_SPRITES.0 + (turn % FIRE_SPRITES.1) as usize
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

/// A hut's icon: one sprite per count of people inside, from 134 (3 places), 138 (4) or 143 (5), never more
/// than its places (rev/ui.md "Minimap and planet view" "Hut icons").
pub fn hut_icon(places: u8, inside: u8) -> usize {
    let first = match places {
        ..=3 => 134,
        4 => 138,
        _ => 143,
    };
    first + inside.min(places) as usize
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

/// A swamp's icon (rev/spell-effects.md "Swamp: drawing, and the reedy-grass / mist ground dressing").
pub const SWAMP_ICON: usize = 81;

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
    (
        (x as u32 / WORLD_UNITS_PER_CELL) as i32,
        (z as u32 / WORLD_UNITS_PER_CELL) as i32,
    )
}

/// Where another tribe's spies hide its people from `player` (rev/ui.md "What the globe shows"): each
/// finished drum tower of another tribe with a spy inside, its owner, centre (cells) and the spy's sight radius
/// raised by the ground's height there (`tower::coverage_radius`) [guess: any garrison slot; the radius the
/// same as the player's own towers' discs].
pub fn spy_cover(map: &GameMap, player: TribeId) -> Vec<(Owner, (f32, f32), f32)> {
    let Some(r) = map.balance.detection.radius(UnitKind::Spy) else {
        return Vec::new();
    };
    map.buildings
        .iter()
        .filter(|b| {
            b.kind == BuildingKind::DrumTower
                && b.stage() == Stage::Built
                && b.owner != Owner::Tribe(player)
        })
        .filter(|b| {
            map.units.iter().any(|u| {
                u.kind == UnitKind::Spy && u.inside.as_ref().is_some_and(|i| i.building == b.id)
            })
        })
        .map(|b| {
            let (x, z) = b.centre();
            let h = map
                .terrain
                .height_at(x as u32, z as u32, WORLD_UNITS_PER_CELL);
            (
                b.owner,
                cells((x, z)),
                game_core::tower::coverage_radius(r as i32, h) as f32,
            )
        })
        .collect()
}

/// Every mark `player` sees on `map`, at turn `turn` (the fights' blink). Another tribe's things (allies too) are
/// hidden on cells the player has not explored when the fog is on, and its people inside its own spy-garrisoned
/// towers' discs (`spy_cover`) or in a vehicle carrying a spy, with that vehicle [guess: only people and vehicles,
/// buildings stay]; the player's own always show; fights show through it. Another tribe's spy is a brave, in its
/// real colour until its disguise settles (`Unit::map_owner`). Of the effects, swarms, ground fires and swamps only (the
/// original's bee-dots 0x1B, fire 0x0A and headstone; its smoke puffs and falling sparks are client-side here, never on the
/// globe). Never shown: discoveries, shots, spells, people inside a building.
pub fn marks(map: &GameMap, player: TribeId, turn: u32) -> Vec<Mark> {
    let hidden = |owner: Owner, at: (u16, u16)| {
        owner != Owner::Tribe(player)
            && map
                .fog
                .as_ref()
                .is_some_and(|f| f.hides(player, cell_of(at)))
    };
    let cover = spy_cover(map, player);
    let size = map.terrain.size() as f32;
    let covered = |owner: Owner, at: (u16, u16)| {
        let at = cells(at);
        cover.iter().any(|&(o, c, r)| {
            let d = |a: f32, b: f32| ((a - b).rem_euclid(size)).min((b - a).rem_euclid(size));
            o == owner && d(at.0, c.0).hypot(d(at.1, c.1)) <= r
        })
    };
    let spy_aboard = |v: &game_core::vehicle::Vehicle| {
        v.owner != Owner::Tribe(player)
            && v.passengers.iter().any(|&id| {
                map.units
                    .iter()
                    .any(|u| u.id == id && u.kind == UnitKind::Spy)
            })
    };
    let mut out = Vec::new();
    for b in &map.buildings {
        if b.stage() != Stage::Built || hidden(b.owner, b.centre()) {
            continue;
        }
        let inside = || {
            map.units
                .iter()
                .filter(|u| u.inside.as_ref().is_some_and(|i| i.building == b.id))
        };
        let kind = match b.kind {
            BuildingKind::Hut { .. } => {
                let shown = if b.owner == Owner::Tribe(player) {
                    inside().count()
                } else {
                    0
                };
                let places = b.kind.capacity();
                MarkKind::Hut {
                    owner: b.owner,
                    places,
                    inside: shown.min(places as usize) as u8,
                }
            }
            BuildingKind::WallPiece | BuildingKind::Gate => continue,
            BuildingKind::DrumTower => {
                let last = inside().next_back().map(|u| u.kind);
                MarkKind::Icon {
                    sprite: tower_icon(last),
                    owner: b.owner,
                    stand_in: StandIn::Building(look(b.kind, last)),
                }
            }
            kind => MarkKind::Icon {
                sprite: building_icon(kind),
                owner: b.owner,
                stand_in: StandIn::Building(look(kind, None)),
            },
        };
        out.push(Mark {
            at: cells(b.centre()),
            kind,
        });
    }
    // Another tribe's camp fires never show: the original creates a guard post's marker for the local player only.
    for c in &map.campfires {
        if c.owner == Owner::Tribe(player) {
            out.push(Mark {
                at: cells((c.x, c.z)),
                kind: MarkKind::Icon {
                    sprite: CAMPFIRE_ICON,
                    owner: c.owner,
                    stand_in: StandIn::Campfire,
                },
            });
        }
    }
    for (_, v) in map.vehicles.iter() {
        if !hidden(v.owner, (v.x, v.z)) && !spy_aboard(v) {
            let stand_in = StandIn::Vehicle(if v.kind == VehicleKind::Boat {
                Look::Boat
            } else {
                Look::Balloon
            });
            out.push(Mark {
                at: cells((v.x, v.z)),
                kind: MarkKind::Icon {
                    sprite: vehicle_icon(v.kind, v.owner),
                    owner: v.owner,
                    stand_in,
                },
            });
        }
    }
    let scenery = |at: (u16, u16)| {
        map.fog
            .as_ref()
            .is_some_and(|f| f.hides(player, cell_of(at)))
    };
    for t in map
        .trees
        .iter()
        .filter(|t| t.size > 0 && !scenery((t.x, t.z)))
    {
        out.push(Mark {
            at: cells((t.x, t.z)),
            kind: MarkKind::Tree,
        });
    }
    for w in map.wood.iter().filter(|w| !scenery((w.x, w.z))) {
        out.push(Mark {
            at: cells((w.x, w.z)),
            kind: MarkKind::Tree,
        });
    }
    for s in &map.sites {
        for slot in 0..8u8 {
            let at = s.slot_target(slot);
            if s.pillar_built(slot).is_some() && !hidden(Owner::Tribe(s.owner), at) {
                out.push(Mark {
                    at: cells(at),
                    kind: MarkKind::Pillar(s.owner),
                });
            }
        }
    }
    for t in map
        .totems
        .iter()
        .filter(|t| !t.is_gone() && !scenery((t.x, t.z)))
    {
        out.push(Mark {
            at: cells((t.x, t.z)),
            kind: MarkKind::Icon {
                sprite: head_icon(t.kind),
                owner: Owner::Wild,
                stand_in: StandIn::Head(head_look(t.kind)),
            },
        });
    }
    for u in &map.units {
        let in_spy_vehicle = u
            .aboard
            .and_then(|id| map.vehicles.get(id))
            .is_some_and(spy_aboard);
        if u.inside.is_some()
            || hidden(u.owner, (u.x, u.z))
            || covered(u.owner, (u.x, u.z))
            || in_spy_vehicle
        {
            continue;
        }
        let translucent = u.statuses.ghost && u.owner == Owner::Tribe(player);
        out.push(Mark {
            at: cells((u.x, u.z)),
            kind: MarkKind::Person {
                shape: shape(u.shown_kind(player)),
                owner: u.map_owner(player),
                translucent,
            },
        });
    }
    for (_, e) in map.effects.iter() {
        let kind = match e.kind {
            EffectKind::Swarm(ref s) => {
                let at = s.pos();
                (!hidden(e.owner, at))
                    .then_some((at, MarkKind::Bees((turn % BEE_PATTERNS as u32) as u8)))
            }
            EffectKind::GroundFire => {
                let at = (e.x, e.z);
                (!hidden(e.owner, at)).then_some((at, MarkKind::Fire(fire_sprite(turn))))
            }
            EffectKind::Swamp(_) => {
                let at = (e.x, e.z);
                (!hidden(e.owner, at)).then_some((
                    at,
                    MarkKind::Icon {
                        sprite: SWAMP_ICON,
                        owner: e.owner,
                        stand_in: StandIn::Swamp,
                    },
                ))
            }
            _ => None,
        };
        if let Some((at, kind)) = kind {
            out.push(Mark {
                at: cells(at),
                kind,
            });
        }
    }
    if turn % (2 * FIGHT_BLINK_TURNS) < FIGHT_BLINK_TURNS {
        for (_, m) in map.coordinators.melees.iter() {
            let at = m
                .centre
                .and_then(|id| map.units.iter().find(|u| u.id == id))
                .map_or(m.at, |u| (u.x, u.z));
            out.push(Mark {
                at: cells(at),
                kind: MarkKind::Fight,
            });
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

    fn unit_at(
        map: &mut GameMap,
        kind: UnitKind,
        owner: TribeId,
        cell: (u16, u16),
    ) -> game_core::unit::UnitId {
        map.spawn(owner, kind, (cell.0 * 512 + 256, cell.1 * 512 + 256))
            .id
    }

    fn people(marks: &[Mark]) -> Vec<Shape> {
        marks
            .iter()
            .filter_map(|m| match m.kind {
                MarkKind::Person { shape, .. } => Some(shape),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn each_kind_of_person_has_its_shape() {
        assert_eq!(shape(UnitKind::Brave), Shape::Disc(5));
        assert_eq!(shape(UnitKind::Shaman), Shape::Disc(7));
        assert_eq!(shape(UnitKind::Warrior), Shape::Diamond);
        assert_eq!(shape(UnitKind::Firewarrior), Shape::Square);
    }

    #[test]
    fn a_building_shows_what_it_is_for() {
        assert_eq!(look(BuildingKind::Temple, None), Look::Person(Shape::Plus));
        assert_eq!(look(BuildingKind::AirshipHut, None), Look::Balloon);
        assert_eq!(look(BuildingKind::DrumTower, None), Look::Empty);
        assert_eq!(
            look(BuildingKind::DrumTower, Some(UnitKind::Spy)),
            Look::Tower(Shape::Triangle)
        );
        assert_eq!(look(BuildingKind::GuardPost, None), Look::House);
    }

    #[test]
    fn only_the_player_s_own_camp_fires_show() {
        let mut map = blank();
        map.campfires.push(game_core::campfire::Campfire::new(
            1,
            TribeId::Blue,
            (10, 10),
        ));
        map.campfires.push(game_core::campfire::Campfire::new(
            2,
            TribeId::Red,
            (20, 10),
        ));
        let fires = |player| {
            marks(&map, player, 0)
                .iter()
                .filter_map(|m| match m.kind {
                    MarkKind::Icon { sprite, owner, .. } if sprite == CAMPFIRE_ICON => Some(owner),
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(fires(TribeId::Blue), vec![Owner::Tribe(TribeId::Blue)]);
        assert_eq!(fires(TribeId::Red), vec![Owner::Tribe(TribeId::Red)]);
    }

    #[test]
    fn people_inside_a_building_are_not_drawn() {
        let mut map = blank();
        unit_at(&mut map, UnitKind::Brave, TribeId::Blue, (10, 10));
        let w = unit_at(&mut map, UnitKind::Warrior, TribeId::Blue, (12, 10));
        assert_eq!(
            people(&marks(&map, TribeId::Blue, 0)),
            vec![Shape::Disc(5), Shape::Diamond]
        );
        let b = map.new_id_of();
        map.units.iter_mut().find(|u| u.id == w).unwrap().inside = Some(game_core::unit::Inside {
            building: b,
            door: (0, 0),
        });
        assert_eq!(people(&marks(&map, TribeId::Blue, 0)), vec![Shape::Disc(5)]);
    }

    #[test]
    fn a_hut_s_icon_counts_its_people_from_its_size_s_first_sprite() {
        assert_eq!((hut_icon(3, 0), hut_icon(3, 3)), (134, 137));
        assert_eq!((hut_icon(4, 0), hut_icon(4, 4)), (138, 142));
        assert_eq!((hut_icon(5, 0), hut_icon(5, 5)), (143, 148));
        assert_eq!(hut_icon(3, 9), 137, "never past its places");
    }

    #[test]
    fn a_hut_s_occupants_show_on_the_player_s_own_only() {
        let mut map = blank();
        for owner in [TribeId::Blue, TribeId::Red] {
            let mut hut =
                Building::new(BuildingKind::Hut { size: 1 }, owner, 20 * 512, 20 * 512, 0);
            hut.id = map.new_id_of();
            let id = hut.id;
            map.buildings.push(hut);
            let u = unit_at(&mut map, UnitKind::Brave, owner, (20, 20));
            map.units.iter_mut().find(|x| x.id == u).unwrap().inside =
                Some(game_core::unit::Inside {
                    building: id,
                    door: (0, 0),
                });
        }
        let huts: Vec<(u8, u8)> = marks(&map, TribeId::Blue, 0)
            .iter()
            .filter_map(|m| match m.kind {
                MarkKind::Hut { places, inside, .. } => Some((places, inside)),
                _ => None,
            })
            .collect();
        assert_eq!(huts, vec![(3, 1), (3, 0)]);
    }

    #[test]
    fn unexplored_ground_hides_the_other_tribes_not_the_player() {
        let mut map = blank();
        map.fog = Some(game_core::fog::Fog::new(128, [TribeId::Blue].into_iter()));
        unit_at(&mut map, UnitKind::Brave, TribeId::Blue, (40, 40));
        unit_at(&mut map, UnitKind::Warrior, TribeId::Red, (60, 60));
        assert_eq!(people(&marks(&map, TribeId::Blue, 0)), vec![Shape::Disc(5)]);
        map.fog.as_mut().unwrap().reveal(TribeId::Blue, (60, 60), 2);
        assert_eq!(
            people(&marks(&map, TribeId::Blue, 0)),
            vec![Shape::Disc(5), Shape::Diamond]
        );
    }

    #[test]
    fn a_spy_in_a_tower_hides_its_tribe_s_people_round_it() {
        let mut map = blank();
        let mut tower = Building::new(BuildingKind::DrumTower, TribeId::Red, 50 * 512, 50 * 512, 0);
        tower.id = map.new_id_of();
        let id = tower.id;
        map.buildings.push(tower);
        unit_at(&mut map, UnitKind::Warrior, TribeId::Red, (52, 50));
        unit_at(&mut map, UnitKind::Brave, TribeId::Red, (70, 50));
        unit_at(&mut map, UnitKind::Firewarrior, TribeId::Green, (51, 50));
        assert_eq!(
            people(&marks(&map, TribeId::Blue, 0)).len(),
            3,
            "no spy yet"
        );
        let spy = unit_at(&mut map, UnitKind::Spy, TribeId::Red, (50, 50));
        map.units.iter_mut().find(|u| u.id == spy).unwrap().inside =
            Some(game_core::unit::Inside {
                building: id,
                door: (0, 0),
            });
        assert_eq!(
            people(&marks(&map, TribeId::Blue, 0)),
            vec![Shape::Disc(5), Shape::Square],
            "the near red warrior hidden"
        );
        assert_eq!(
            people(&marks(&map, TribeId::Red, 0)).len(),
            3,
            "never from its own tribe"
        );
    }

    #[test]
    fn a_vehicle_carrying_a_spy_is_hidden_with_its_riders() {
        let mut map = blank();
        let vehicle = |map: &GameMap| {
            marks(map, TribeId::Blue, 0)
                .iter()
                .filter(|m| {
                    matches!(
                        m.kind,
                        MarkKind::Icon {
                            stand_in: StandIn::Vehicle(_),
                            ..
                        }
                    )
                })
                .count()
        };
        let boat = map.add_vehicle(game_core::vehicle::Vehicle::new(
            VehicleKind::Boat,
            TribeId::Red,
            (30 * 512, 30 * 512),
            game_core::angle::Angle::ZERO,
        ));
        assert_eq!(vehicle(&map), 1);
        let spy = unit_at(&mut map, UnitKind::Spy, TribeId::Red, (30, 30));
        map.units.iter_mut().find(|u| u.id == spy).unwrap().aboard = Some(boat);
        map.vehicles.get_mut(boat).unwrap().passengers.push(spy);
        assert_eq!(vehicle(&map), 0);
        assert!(people(&marks(&map, TribeId::Blue, 0)).is_empty());
        assert_eq!(
            vehicle(&{
                let mut m = map.clone();
                m.vehicles.get_mut(boat).unwrap().owner = Owner::Tribe(TribeId::Blue);
                m
            }),
            1,
            "the player's own shows"
        );
    }

    #[test]
    fn another_tribe_s_spy_is_a_brave_in_its_colour_until_settled() {
        let mut map = blank();
        let spy = unit_at(&mut map, UnitKind::Spy, TribeId::Red, (30, 30));
        let person = |map: &GameMap, viewer| match marks(map, viewer, 0)[0].kind {
            MarkKind::Person { shape, owner, .. } => (shape, owner),
            _ => panic!("a person"),
        };
        let (red, green) = (Owner::Tribe(TribeId::Red), Owner::Tribe(TribeId::Green));
        assert_eq!(person(&map, TribeId::Red), (Shape::Triangle, red));
        assert_eq!(person(&map, TribeId::Blue), (Shape::Disc(5), red));
        map.units
            .iter_mut()
            .find(|u| u.id == spy)
            .unwrap()
            .statuses
            .disguise = Some(game_core::disguise::Disguise::new(
            TribeId::Green,
            game_core::time::Ticks::ZERO,
        ));
        assert_eq!(person(&map, TribeId::Blue), (Shape::Disc(5), green));
        assert_eq!(person(&map, TribeId::Red), (Shape::Triangle, red));
    }

    #[test]
    fn swarms_and_ground_fires_show_other_effects_do_not() {
        let mut map = blank();
        let at = (20 * 512, 20 * 512);
        for e in [
            game_core::swarm::effect(TribeId::Red, at),
            game_core::ground_fire::lightning(TribeId::Red, at),
            game_core::smoke::damage(TribeId::Red, at),
        ] {
            let id = map.new_id_of();
            map.effects.insert(id, e);
        }
        let kinds: Vec<MarkKind> = marks(&map, TribeId::Blue, 5)
            .iter()
            .map(|m| m.kind)
            .collect();
        assert_eq!(kinds, vec![MarkKind::Bees(1), MarkKind::Fire(1121)]);
    }

    #[test]
    fn a_fight_shows_its_swords_4_turns_in_8_for_everyone() {
        let mut map = blank();
        let (a, b) = (
            unit_at(&mut map, UnitKind::Warrior, TribeId::Red, (30, 30)),
            unit_at(&mut map, UnitKind::Warrior, TribeId::Green, (31, 30)),
        );
        let (a, b) = (
            map.units.iter().find(|u| u.id == a).unwrap().clone(),
            map.units.iter().find(|u| u.id == b).unwrap().clone(),
        );
        let id = map.new_id_of();
        map.coordinators
            .melees
            .insert(id, game_core::melee::Melee::new(&a, &b, 0));
        map.fog = Some(game_core::fog::Fog::new(128, [TribeId::Blue].into_iter()));
        let fights = |turn| {
            marks(&map, TribeId::Blue, turn)
                .iter()
                .filter(|m| m.kind == MarkKind::Fight)
                .count()
        };
        assert_eq!(
            (0..8).map(fights).collect::<Vec<_>>(),
            [1, 1, 1, 1, 0, 0, 0, 0],
            "through the fog"
        );
        assert!(
            people(&marks(&map, TribeId::Blue, 0)).is_empty(),
            "its fighters stay hidden"
        );
    }
}
