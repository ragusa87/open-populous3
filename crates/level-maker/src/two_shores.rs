//! Two islands and a strait: the player's tribe, with wildmen to convert and trees to cut, faces a small village that
//! never comes to it. Won by bridging the strait and defeating the village. The first level of ours: it
//! has no script, so no message, and its other tribe stands where it is.

use crate::land::{Bed, Crest, Land, Shore::Beach, Shore::Cliff};
use crate::{BLUE, Made, RED, buildings, spells, theme};
use game_core::building::BuildingKind;
use game_core::landscape::Landscape;
use game_core::spell_book::SpellKind;
use game_core::unit::UnitKind;
use pop3_format::header::LevelHeader;
use pop3_format::write::pack_cell;
use pop3_format::{LevelVersion, Thing};

/// The player's shaman and the camera's start; the red shaman's place.
const HOME: (u8, u8) = (44, 66);
const VILLAGE: (u8, u8) = (88, 60);

fn crest(at: (i32, i32), height: i32, left: i32, right: i32) -> Crest {
    Crest {
        at,
        height,
        left,
        right,
    }
}

fn bed(at: (i32, i32), floor: i32, half: i32) -> Bed {
    Bed {
        at,
        floor,
        left: half,
        right: half,
    }
}

pub fn make() -> Made {
    let mut land = Land::sea(0x5EA);
    // The player's island: a bay to its south-west and one to its east, a cliff in the north under the hills, an arm of beach towards the strait.
    land.coast(
        &[
            ((29, 57), Beach(4)),
            ((34, 49), Beach(2)),
            ((40, 46), Cliff),
            ((47, 48), Cliff),
            ((53, 45), Cliff),
            ((60, 47), Beach(3)),
            ((67, 53), Beach(4)),
            ((65, 60), Beach(5)),
            ((58, 65), Beach(4)),
            ((58, 72), Beach(3)),
            ((55, 80), Beach(3)),
            ((46, 83), Beach(3)),
            ((37, 81), Beach(3)),
            ((33, 75), Beach(3)),
            ((36, 70), Beach(3)),
            ((30, 71), Beach(4)),
            ((26, 65), Beach(4)),
        ],
        110,
    );
    // Its hills, steeper to the sea, and a hollow from them down to the pond in the woods.
    land.ridge(&[
        crest((33, 58), 60, 5, 6),
        crest((39, 53), 330, 5, 8),
        crest((47, 51), 230, 5, 8),
        crest((56, 52), 90, 5, 7),
    ]);
    land.valley(&[
        bed((50, 57), 95, 3),
        bed((52, 66), 70, 3),
        bed((49, 72), 45, 4),
        bed((44, 76), 0, 5),
        bed((41, 77), 0, 5),
    ]);
    // The village's, higher: hills behind it to the north-east, falling into the sea.
    land.coast(
        &[
            ((75, 60), Beach(5)),
            ((77, 51), Beach(4)),
            ((84, 46), Beach(3)),
            ((93, 44), Cliff),
            ((101, 50), Cliff),
            ((103, 60), Cliff),
            ((99, 69), Beach(3)),
            ((91, 75), Beach(4)),
            ((82, 73), Beach(4)),
            ((76, 67), Beach(5)),
        ],
        150,
    );
    land.ridge(&[
        crest((87, 48), 80, 4, 6),
        crest((94, 51), 270, 5, 8),
        crest((99, 58), 200, 4, 7),
        crest((97, 65), 60, 4, 6),
    ]);
    let homes = [(82, 55), (89, 66), (82, 65)];
    for (x, z) in homes {
        land.village((x as i32, z as i32), 3);
    }
    land.village((HOME.0 as i32, HOME.1 as i32), 5)
        .village((VILLAGE.0 as i32, VILLAGE.1 as i32), 4)
        .roughen(70)
        .weather(6);

    let mut header = LevelHeader::starting_with(
        "Two shores",
        2,
        &spells(&[SpellKind::Blast, SpellKind::Convert, SpellKind::LandBridge]),
        &buildings(&[
            BuildingKind::Hut { size: 1 },
            BuildingKind::DrumTower,
            BuildingKind::WarriorTraining,
        ]),
        &[],
    );
    header.theme = theme(Landscape::Meadow);
    header.start = pack_cell(HOME);

    let mut made = Made {
        number: 3001,
        level: land.into_level(),
        header,
        version: LevelVersion::by("Open Populous", "Dec 28 2026"),
        scripts: Vec::new(),
    };

    made.person(BLUE, UnitKind::Shaman, HOME);
    for cell in [(41, 69), (43, 70), (45, 70), (47, 69), (40, 66), (48, 66)] {
        made.person(BLUE, UnitKind::Brave, cell);
    }
    let wild = [
        (52, 56),
        (54, 57),
        (56, 56),
        (53, 59),
        (57, 60),
        (55, 61),
        (34, 66),
        (33, 69),
        (37, 64),
        (35, 63),
    ];
    for (x, z) in wild {
        let wildman = Thing::at_cell(
            pop3_format::level::KIND_PERSON,
            crate::person_model(UnitKind::Wildman),
            pop3_format::write::NEUTRAL,
            (x, z),
        );
        made.level.push(wildman);
    }

    made.person(RED, UnitKind::Shaman, VILLAGE);
    for (k, cell) in homes.into_iter().enumerate() {
        let kind = if k == 2 {
            BuildingKind::DrumTower
        } else {
            BuildingKind::Hut { size: 1 }
        };
        made.building(RED, kind, cell, 1);
    }
    for cell in [(86, 64), (90, 57), (92, 61), (85, 57), (93, 64)] {
        made.person(RED, UnitKind::Brave, cell);
    }
    for cell in [(79, 60), (79, 62)] {
        made.person(RED, UnitKind::Warrior, cell);
    }

    // The woods round the pond, on the west shore and under the hills; the village's, behind it and to its south.
    made.wood(&[(37, 71), (46, 71), (53, 74), (50, 81), (39, 81)], 9, 1);
    made.wood(&[(30, 56), (37, 56), (36, 64), (30, 62)], 4, 2);
    made.wood(&[(44, 53), (58, 48), (64, 56), (62, 64), (52, 65)], 9, 3);
    made.wood(
        &[(84, 68), (95, 64), (99, 58), (99, 69), (90, 74), (80, 71)],
        6,
        4,
    );
    made.wood(&[(80, 50), (86, 46), (93, 47), (89, 53)], 3, 5);
    made.plants(3001, 260);
    made
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::checks::Checks;

    #[test]
    fn the_strait_is_crossed_with_a_bridge_only_and_there_is_room_for_a_village() {
        let checks = Checks::new(&make().level);
        let cell = |(x, z): (u8, u8)| (x as i32, z as i32);
        let (home, village) = (cell(HOME), cell(VILLAGE));
        assert!(!checks.walk(home, village));
        assert!(checks.bridge(home, village, false));
        for wild in [(55, 58), (34, 67)] {
            assert!(checks.walk(home, wild), "{wild:?}");
        }
        for house in [(82, 55), (89, 66), (82, 65)] {
            assert!(checks.walk((79, 61), (house.0 - 2, house.1)), "{house:?}");
        }
        let huts = checks.room(BuildingKind::Hut { size: 1 }, home, 9);
        assert!(huts >= 8, "{huts} huts");
    }
}
