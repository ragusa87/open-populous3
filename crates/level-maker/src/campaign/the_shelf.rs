//! 2, "The shelf" (docs/campaign/the-shelf.md): a wide green valley against a narrow shelf under the cliffs. Red comes
//! early and in small numbers, and has no room to become many.

use crate::land::{Land, Shore::Beach, Shore::Cliff, bed, crest};
use crate::playtest::{Errand, Player, What::Learn};
use crate::{BLUE, Cell, Made, RED, Start};
use game_core::building::BuildingKind::{Hut, WarriorTraining};
use game_core::landscape::Landscape;
use game_core::spell_book::SpellKind;
use game_core::unit::UnitKind;

const HOME: Cell = (58, 92);
const VILLAGE: Cell = (62, 33);
const TRAINING: Cell = (78, 90);
const BLAST: Cell = (56, 63);

pub fn make() -> Made {
    let mut land = Land::sea(0x5E1F);
    land.coast(
        &[
            ((22, 90), Beach(4)),
            ((26, 74), Beach(3)),
            ((38, 60), Beach(4)),
            ((40, 46), Cliff),
            ((38, 30), Cliff),
            ((50, 20), Cliff),
            ((70, 19), Cliff),
            ((86, 26), Cliff),
            ((90, 40), Cliff),
            ((84, 54), Beach(3)),
            ((96, 64), Beach(4)),
            ((104, 78), Beach(4)),
            ((100, 94), Beach(4)),
            ((86, 106), Beach(4)),
            ((66, 110), Beach(3)),
            ((44, 110), Beach(3)),
            ((28, 104), Beach(4)),
        ],
        120,
    );
    // Hills on both sides of the valley, its stream down to the west shore.
    land.ridge(&[
        crest((36, 66), 80, 5, 5),
        crest((34, 76), 260, 5, 7),
        crest((34, 88), 120, 5, 6),
    ]);
    land.ridge(&[
        crest((82, 60), 90, 5, 5),
        crest((90, 70), 280, 7, 5),
        crest((94, 82), 140, 6, 5),
    ]);
    land.valley(&[
        bed((72, 66), 100, 3),
        bed((68, 78), 80, 3),
        bed((46, 80), 60, 3),
        bed((40, 98), 0, 5),
        bed((36, 104), 0, 5),
    ]);
    // The shelf: a step of rock between the cliff behind and the valley below, one ramp up to it.
    land.plateau(
        &[
            (44, 30),
            (50, 25),
            (70, 24),
            (82, 30),
            (82, 38),
            (70, 41),
            (54, 41),
            (44, 38),
        ],
        540,
    );
    land.village((HOME.0 as i32, HOME.1 as i32), 7)
        .village((VILLAGE.0 as i32, VILLAGE.1 as i32), 4)
        .village((TRAINING.0 as i32, TRAINING.1 as i32), 3)
        .village((BLAST.0 as i32, BLAST.1 as i32), 3)
        .ramp(&[(66, 58), (68, 50), (70, 40)], 5)
        .roughen(60)
        .weather(6);

    let mut made = Made::new(
        Start {
            number: 3012,
            name: "The shelf",
            tribes: 2,
            landscape: Landscape::Highland,
            home: HOME,
            spells: &[SpellKind::Convert],
            buildings: &[Hut { size: 1 }],
        },
        land,
    );
    made.place("BLAST", BLAST);
    made.place("TRAINING", TRAINING);
    made.place("BASE", VILLAGE);
    made.place("RAMP", (69, 44));
    made.place("FIELDS", (59, 82));
    made.person(BLUE, UnitKind::Shaman, HOME);
    made.people(
        BLUE,
        UnitKind::Brave,
        &[(56, 94), (60, 94), (58, 96), (54, 92), (62, 92), (56, 89)],
    );
    made.building(BLUE, Hut { size: 1 }, (50, 95), 3);
    made.wild(&[(48, 88), (46, 91), (49, 90), (45, 94), (44, 89)]);
    made.wild(&[(70, 86), (72, 88), (71, 92), (74, 94), (69, 90)]);
    made.wild(&[(50, 72), (53, 74), (56, 73), (51, 76), (60, 75), (62, 72)]);
    made.wild(&[(84, 80), (86, 83), (83, 85), (88, 86)]);
    made.wild_crowd((44, 35), 8);
    made.wild_crowd((62, 43), 6);
    made.wild_crowd((53, 25), 8);
    made.pyramid_of(TRAINING, 1, WarriorTraining, 50);
    made.pyramid(BLAST, 2, SpellKind::Blast, 80);

    made.person(RED, UnitKind::Shaman, VILLAGE);
    made.building(RED, Hut { size: 1 }, (54, 33), 2);
    made.building(RED, WarriorTraining, (74, 32), 2);
    made.people(
        RED,
        UnitKind::Brave,
        &[(60, 37), (63, 37), (58, 36), (66, 36), (57, 30), (66, 30)],
    );
    made.people(RED, UnitKind::Warrior, &[(68, 38), (71, 38), (69, 36)]);

    made.wood(
        &[(44, 98), (56, 100), (66, 100), (60, 106), (46, 106)],
        16,
        1,
    );
    made.wood(&[(28, 84), (40, 82), (44, 86), (38, 94), (28, 94)], 10, 2);
    made.wood(&[(80, 94), (94, 88), (96, 96), (84, 102)], 12, 3);
    made.wood(&[(64, 66), (78, 64), (82, 74), (70, 76)], 12, 4);
    made.wood(&[(46, 28), (78, 28), (79, 38), (48, 38)], 5, 5);
    made.plants(3012, 240);
    made.script(
        RED,
        include_str!("the_shelf.red.txt"),
        &[SpellKind::Blast],
        &[Hut { size: 1 }, WarriorTraining],
    );
    made
}

pub const PLAYER: Player = Player {
    script: "#player",
    assault: 18,
    landing: None,
    errands: &[
        Errand {
            people: 8,
            fighters: 0,
            what: Learn(TRAINING),
        },
        Errand {
            people: 18,
            fighters: 0,
            what: Learn(BLAST),
        },
    ],
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::checks::Checks;

    #[test]
    fn the_shelf_has_one_way_up_and_little_room() {
        let mut level = make().level;
        let checks = Checks::new(&level);
        let cell = |(x, z): Cell| (x as i32, z as i32);
        assert!(checks.walk(cell(HOME), cell(VILLAGE)));
        assert!(checks.walk(cell(HOME), (56, 66)));
        let hut = Hut { size: 1 };
        let valley = checks.room(hut, cell(HOME), 18);
        // The shelf alone: all that is lower gone.
        level
            .heights
            .iter_mut()
            .filter(|h| **h < 400)
            .for_each(|h| *h = 0);
        let shelf = Checks::new(&level).room(hut, cell(VILLAGE), 24);
        assert!(
            valley >= shelf * 2 && shelf >= 2,
            "{valley} and {shelf} huts"
        );
    }
}
