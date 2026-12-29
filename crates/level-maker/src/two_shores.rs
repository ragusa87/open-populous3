//! Two islands and a strait: the player's tribe, with wildmen to convert and trees to cut, faces a small village that
//! never comes to it. Won by bridging the strait and defeating the village. The first level of ours: it
//! has no script, so no message, and its other tribe stands where it is.

use crate::land::Land;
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

pub fn make() -> Made {
    let mut land = Land::sea(0x5EA);
    // The player's island: a long one, a hill to its north, a pond in the woods to its south.
    land.island((44, 64), 17, 110, 4)
        .island((55, 58), 11, 110, 4)
        .hill((42, 52), 7, 330)
        .lake((40, 77), 2);
    // The village's, higher, a hill behind it.
    land.island((88, 60), 15, 150, 4).hill((95, 53), 6, 260);
    let homes = [(82, 55), (89, 66), (82, 65)];
    for (x, z) in homes {
        land.level((x as i32, z as i32), 3);
    }
    land.level((HOME.0 as i32, HOME.1 as i32), 3)
        .level((VILLAGE.0 as i32, VILLAGE.1 as i32), 3);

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
        (36, 70),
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

    made.grove(&[
        (36, 74),
        (38, 73),
        (43, 75),
        (45, 74),
        (47, 75),
        (44, 77),
        (37, 79),
        (49, 73),
        (51, 70),
        (32, 60),
        (34, 57),
        (36, 59),
        (33, 72),
        (48, 53),
        (50, 51),
        (57, 52),
        (60, 55),
        (61, 59),
        (59, 63),
        (50, 61),
        (52, 64),
        (46, 58),
    ]);
    made.grove(&[
        (88, 70),
        (91, 71),
        (94, 69),
        (97, 66),
        (98, 61),
        (87, 50),
        (84, 49),
        (90, 48),
        (81, 70),
    ]);
    made.plants(3001, 260);
    made
}
