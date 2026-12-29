//! 11, "Empty hands" (docs/campaign/empty-hands.md): the old spells are gone, everyone's. Five ruins give the first ones
//! back while Red and Green find theirs by themselves; Yellow holds the player's south side, this time as a friend.

use crate::land::{Land, Shore::Beach, Shore::Cliff, bed, crest};
use crate::playtest::{Errand, Player, What::Learn};
use crate::{BLUE, Cell, GREEN, Made, RED, Start, YELLOW};
use game_core::building::BuildingKind::{
    AirshipHut, BoatHut, DrumTower, FirewarriorTraining, Hut, SpyTraining, Temple, WarriorTraining,
};
use game_core::landscape::Landscape;
use game_core::spell_book::SpellKind;
use game_core::unit::UnitKind;

const HOME: Cell = (32, 66);
const REDS: Cell = (62, 24);
const GREENS: Cell = (102, 62);
const YELLOWS: Cell = (66, 102);
const CONVERT: Cell = (32, 77);
const BLAST: Cell = (46, 52);
const SWARM: Cell = (54, 84);
const LIGHTNING: Cell = (68, 58);
const LAND_BRIDGE: Cell = (18, 104);

pub fn make() -> Made {
    let mut land = Land::sea(0xE4A);
    land.coast(
        &[
            ((16, 68), Beach(4)),
            ((20, 50), Beach(3)),
            ((34, 38), Beach(3)),
            ((42, 24), Cliff),
            ((52, 12), Cliff),
            ((74, 12), Cliff),
            ((86, 26), Beach(3)),
            ((98, 42), Beach(3)),
            ((114, 52), Cliff),
            ((116, 72), Cliff),
            ((104, 82), Beach(3)),
            ((86, 94), Beach(3)),
            ((78, 112), Beach(4)),
            ((56, 114), Beach(4)),
            ((44, 100), Beach(3)),
            ((26, 86), Beach(4)),
        ],
        150,
    );
    land.coast(
        &[
            ((10, 104), Beach(3)),
            ((14, 97), Beach(3)),
            ((22, 97), Beach(3)),
            ((27, 104), Beach(3)),
            ((22, 111), Beach(3)),
            ((13, 111), Beach(3)),
        ],
        110,
    );
    // The highland in the middle, a hollow on top of it, and ways up from three sides.
    land.ridge(&[
        crest((56, 46), 120, 5, 5),
        crest((68, 44), 330, 6, 6),
        crest((80, 50), 160, 5, 5),
    ]);
    land.ridge(&[
        crest((56, 68), 140, 5, 5),
        crest((68, 72), 330, 6, 6),
        crest((82, 70), 140, 5, 5),
    ]);
    land.ridge(&[
        crest((40, 32), 100, 4, 5),
        crest((46, 38), 260, 5, 5),
        crest((46, 44), 80, 4, 4),
    ]);
    land.valley(&[bed((88, 82), 90, 3), bed((92, 90), 0, 4)]);
    for ((x, z), r) in [
        (HOME, 9),
        (REDS, 9),
        (GREENS, 9),
        (YELLOWS, 8),
        (CONVERT, 3),
        (BLAST, 3),
        (SWARM, 3),
        (LIGHTNING, 7),
        (LAND_BRIDGE, 3),
    ] {
        land.village((x as i32, z as i32), r);
    }
    land.roughen(60).weather(6);

    let mut made = Made::new(
        Start {
            number: 3021,
            name: "Empty hands",
            tribes: 4,
            landscape: Landscape::Highland,
            home: HOME,
            spells: &[],
            buildings: &[
                Hut { size: 1 },
                WarriorTraining,
                DrumTower,
                Temple,
                SpyTraining,
                BoatHut,
                FirewarriorTraining,
                AirshipHut,
            ],
        },
        land,
    );
    made.header.allies[BLUE as usize] |= 1 << YELLOW;
    made.header.allies[YELLOW as usize] |= 1 << BLUE;
    for (name, cell, facing, spell, time) in [
        ("CONVERT", CONVERT, 2, SpellKind::Convert, 40),
        ("BLAST", BLAST, 0, SpellKind::Blast, 60),
        ("SWARM", SWARM, 2, SpellKind::Swarm, 70),
        ("LIGHTNING", LIGHTNING, 3, SpellKind::Lightning, 90),
        ("LAND_BRIDGE", LAND_BRIDGE, 0, SpellKind::LandBridge, 60),
    ] {
        made.place(name, cell);
        made.pyramid(cell, facing, spell, time);
    }
    made.place("BLAST_GUARDS", (46, 48));
    made.place("SWARM_GUARDS", (52, 79));
    made.place("TOWER1", (74, 55));
    made.place("TOWER2", (74, 62));
    made.place("HOME_TOWER", (92, 54));
    made.place("TOWER3", (88, 61));
    made.place("TOWER4", (92, 49));
    made.place("REDS", REDS);
    made.place("GREENS", GREENS);
    made.place("YELLOWS", YELLOWS);
    made.place("HOLLOW", (72, 58));

    made.building(BLUE, Hut { size: 1 }, (24, 66), 3);
    made.building(BLUE, Hut { size: 1 }, (27, 58), 0);
    made.building(BLUE, Hut { size: 1 }, (37, 58), 0);
    made.building(BLUE, WarriorTraining, (41, 66), 1);
    made.building(BLUE, DrumTower, (43, 57), 0);
    made.person(BLUE, UnitKind::Shaman, HOME);
    made.crowd(BLUE, UnitKind::Brave, (32, 68), 14);
    made.crowd(BLUE, UnitKind::Warrior, (38, 63), 5);
    made.wild_crowd((25, 76), 7);
    made.wild_crowd((40, 80), 7);
    made.wild_crowd((28, 48), 9);
    made.wild_crowd((44, 74), 6);
    made.wild_crowd((37, 87), 9);
    made.wild_crowd((80, 30), 5);
    made.wild_crowd((43, 30), 5);
    made.wild_crowd((70, 42), 4);
    made.wild_crowd((86, 78), 6);
    made.wild_crowd((95, 79), 6);
    made.wild_crowd((87, 47), 6);
    made.wild_crowd((110, 53), 6);
    made.wild_crowd((49, 94), 7);
    made.wild_crowd((82, 88), 6);
    made.wild_crowd((76, 111), 6);

    made.building(RED, Hut { size: 1 }, (53, 23), 3);
    made.building(RED, Hut { size: 1 }, (57, 16), 2);
    made.building(RED, Hut { size: 1 }, (68, 16), 2);
    made.building(RED, WarriorTraining, (63, 33), 0);
    made.building(RED, FirewarriorTraining, (72, 25), 1);
    made.building(RED, DrumTower, (55, 32), 0);
    made.building(RED, Hut { size: 1 }, (62, 15), 0);
    made.building(RED, DrumTower, (74, 30), 0);
    made.building(RED, DrumTower, (74, 35), 0);
    made.building(RED, DrumTower, (50, 34), 0);
    made.person(RED, UnitKind::Shaman, REDS);
    made.crowd(RED, UnitKind::Brave, (62, 26), 15);
    made.crowd(RED, UnitKind::Warrior, (59, 30), 7);
    made.crowd(RED, UnitKind::Firewarrior, (67, 30), 5);

    made.building(GREEN, Hut { size: 1 }, (110, 60), 1);
    made.building(GREEN, Hut { size: 1 }, (106, 70), 2);
    made.building(GREEN, Hut { size: 1 }, (97, 71), 2);
    made.building(GREEN, WarriorTraining, (93, 62), 3);
    made.building(GREEN, Temple, (103, 53), 0);
    made.building(GREEN, DrumTower, (74, 55), 3);
    made.building(GREEN, DrumTower, (74, 62), 3);
    made.building(GREEN, DrumTower, (92, 54), 0);
    made.building(GREEN, Hut { size: 1 }, (112, 65), 0);
    made.building(GREEN, DrumTower, (88, 61), 0);
    made.building(GREEN, DrumTower, (92, 49), 0);
    made.person(GREEN, UnitKind::Shaman, GREENS);
    made.crowd(GREEN, UnitKind::Brave, (102, 64), 15);
    made.crowd(GREEN, UnitKind::Warrior, (97, 58), 9);
    made.crowd(GREEN, UnitKind::Preacher, (96, 66), 4);
    // At the ruins, each time what one kind of unit answers best: warriors for preachers, preachers for firewarriors,
    // towers for spies.
    made.crowd(RED, UnitKind::Warrior, (46, 48), 4);
    made.crowd(GREEN, UnitKind::Preacher, (52, 79), 3);
    made.crowd(GREEN, UnitKind::Firewarrior, (72, 58), 2);
    made.crowd(GREEN, UnitKind::Firewarrior, (90, 58), 1);
    made.crowd(GREEN, UnitKind::Firewarrior, (94, 51), 1);

    made.building(YELLOW, Hut { size: 1 }, (58, 102), 3);
    made.building(YELLOW, Hut { size: 1 }, (74, 103), 1);
    made.building(YELLOW, Temple, (66, 93), 0);
    made.building(YELLOW, DrumTower, (74, 94), 0);
    made.building(YELLOW, Hut { size: 1 }, (52, 101), 0);
    made.building(YELLOW, Hut { size: 1 }, (66, 112), 0);
    made.person(YELLOW, UnitKind::Shaman, YELLOWS);
    made.crowd(YELLOW, UnitKind::Brave, (66, 105), 13);
    made.crowd(YELLOW, UnitKind::Preacher, (66, 98), 4);
    made.crowd(YELLOW, UnitKind::Warrior, (71, 98), 5);

    made.wood(&[(20, 54), (26, 52), (24, 62), (19, 62)], 5, 1);
    made.wood(&[(32, 82), (44, 84), (46, 92), (36, 88)], 11, 2);
    made.wood(&[(36, 46), (42, 46), (42, 54), (34, 54)], 7, 3);
    made.wood(&[(72, 12), (84, 20), (84, 38), (74, 40)], 9, 4);
    made.wood(&[(78, 60), (92, 58), (90, 74), (80, 72)], 7, 5);
    made.wood(&[(98, 72), (116, 72), (110, 84), (92, 86)], 3, 6);
    made.wood(&[(50, 92), (56, 96), (56, 106), (50, 104)], 9, 7);
    made.plants(3021, 260);
    made.script(
        RED,
        include_str!("empty_hands.red.txt"),
        &[],
        &[
            Hut { size: 1 },
            WarriorTraining,
            FirewarriorTraining,
            DrumTower,
        ],
    );
    made.script(
        YELLOW,
        include_str!("empty_hands.yellow.txt"),
        &[],
        &[Hut { size: 1 }, WarriorTraining, Temple, DrumTower],
    );
    made.script(
        GREEN,
        include_str!("empty_hands.green.txt"),
        &[],
        &[Hut { size: 1 }, WarriorTraining, Temple, DrumTower],
    );
    made
}

pub const PLAYER: Player = Player {
    script: "#player",
    assault: 28,
    landing: None,
    errands: &[
        Errand {
            people: 1,
            fighters: 0,
            what: Learn(CONVERT),
        },
        Errand {
            people: 24,
            fighters: 10,
            what: Learn(BLAST),
        },
        Errand {
            people: 40,
            fighters: 16,
            what: Learn(SWARM),
        },
        Errand {
            people: 50,
            fighters: 20,
            what: Learn(LIGHTNING),
        },
    ],
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::checks::Checks;
    use game_core::{map::GameMap, tribes::TribeId};

    #[test]
    fn four_ruins_are_walked_to_and_the_fifth_needs_a_boat() {
        let checks = Checks::new(&make().level);
        let cell = |(x, z): Cell| (x as i32, z as i32);
        for to in [(32, 80), (46, 48), (54, 88), (64, 58)] {
            assert!(checks.walk(cell(HOME), to), "{to:?}");
        }
        for to in [REDS, GREENS, YELLOWS] {
            assert!(checks.walk(cell(HOME), cell(to)), "{to:?}");
        }
        assert!(!checks.walk(cell(HOME), (18, 100)));
        assert!(checks.room(BoatHut, cell(HOME), 22) > 0);
        let huts = checks.room(Hut { size: 1 }, cell(HOME), 14);
        assert!(huts >= 8, "{huts} huts");
    }

    #[test]
    fn the_guards_stay_at_their_ruins() {
        let file = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../assets/levels/empty-hands/levl3021.dat"
        );
        let mut map = GameMap::load_custom(std::path::Path::new(file))
            .unwrap()
            .seeded(7);
        for _ in 0..2160 {
            map.tick();
        }
        let near = |kind, (x, z): Cell| {
            let there = |v: u16, c: u8| (v as i32 / 512 - c as i32).abs() <= 7;
            let units = map.units.iter();
            units
                .filter(|u| {
                    u.owner != TribeId::Blue && u.kind == kind && there(u.x, x) && there(u.z, z)
                })
                .count()
        };
        assert!(near(UnitKind::Warrior, BLAST) >= 4, "Red's at Blast");
        assert!(near(UnitKind::Preacher, SWARM) >= 3, "Green's at Swarm");
        let manned = map.units.iter().filter(|u| {
            u.kind == UnitKind::Firewarrior
                && u.owner == TribeId::Green
                && u.inside.is_some()
                && u.x / 512 < 80
        });
        assert_eq!(manned.count(), 2, "both towers over the hollow");
    }

    #[test]
    fn yellow_is_a_friend() {
        let header = make().header;
        assert!(header.allied(BLUE, YELLOW) && header.allied(YELLOW, BLUE));
        assert!(!header.allied(BLUE, RED));
    }
}
