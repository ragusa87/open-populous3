//! 6, "Borrowed faces" (docs/campaign/borrowed-faces.md): the player's bowl in the rocks has one way in, so that every
//! stranger comes by it. Yellow's spies do; the ruins that taught them stand just outside.

use crate::land::{Land, Shore::Beach, Shore::Cliff, bed, crest};
use crate::playtest::{Errand, Player, What::Learn};
use crate::{BLUE, Cell, Made, Start, YELLOW};
use game_core::building::BuildingKind::{DrumTower, Hut, SpyTraining, Temple, WarriorTraining};
use game_core::landscape::Landscape;
use game_core::spell_book::SpellKind;
use game_core::unit::UnitKind;

const HOME: Cell = (36, 86);
const VILLAGE: Cell = (90, 36);
const SPIES: Cell = (66, 80);
const HYPNOTISM: Cell = (64, 32);

pub fn make() -> Made {
    let mut land = Land::sea(0xFACE);
    land.coast(
        &[
            ((14, 88), Cliff),
            ((16, 70), Cliff),
            ((28, 58), Cliff),
            ((38, 44), Beach(3)),
            ((48, 26), Beach(3)),
            ((66, 18), Beach(3)),
            ((90, 16), Cliff),
            ((108, 26), Beach(3)),
            ((112, 46), Beach(4)),
            ((104, 66), Beach(3)),
            ((98, 86), Beach(4)),
            ((80, 100), Beach(4)),
            ((58, 108), Beach(3)),
            ((36, 110), Cliff),
            ((18, 104), Cliff),
        ],
        120,
    );
    // The bowl's rim, open on its east side only.
    land.plateau(
        &[
            (12, 70),
            (24, 60),
            (40, 60),
            (56, 66),
            (57, 76),
            (51, 77),
            (46, 70),
            (34, 67),
            (22, 74),
            (12, 78),
        ],
        720,
    );
    land.plateau(
        &[
            (57, 88),
            (57, 100),
            (46, 112),
            (32, 112),
            (36, 104),
            (46, 100),
            (51, 88),
        ],
        700,
    );
    land.ridge(&[
        crest((76, 60), 60, 4, 5),
        crest((84, 62), 260, 6, 6),
        crest((94, 60), 100, 5, 5),
    ]);
    // The jungle's river, from the hills to the north shore, a ford in its middle.
    land.valley(&[
        bed((76, 52), 60, 3),
        bed((68, 46), 40, 3),
        bed((56, 44), 24, 4),
        bed((46, 40), 0, 4),
        bed((38, 36), 0, 5),
    ]);
    land.village((HOME.0 as i32, HOME.1 as i32), 9)
        .village((VILLAGE.0 as i32, VILLAGE.1 as i32), 8)
        .village((SPIES.0 as i32, SPIES.1 as i32), 4)
        .village((HYPNOTISM.0 as i32, HYPNOTISM.1 as i32), 5)
        .roughen(60)
        .weather(6);

    let mut made = Made::new(
        Start {
            number: 3016,
            name: "Borrowed faces",
            tribes: 3,
            landscape: Landscape::Jungle,
            home: HOME,
            spells: &[
                SpellKind::Convert,
                SpellKind::Blast,
                SpellKind::LandBridge,
                SpellKind::Swarm,
                SpellKind::Flatten,
                SpellKind::Lightning,
            ],
            buildings: &[Hut { size: 1 }, WarriorTraining, DrumTower, Temple],
        },
        land,
    );
    made.place("SPIES", SPIES);
    made.place("HYPNOTISM", HYPNOTISM);
    made.place("BASE", VILLAGE);
    made.place("GATE", (54, 82));
    made.place("INSIDE", (46, 84));
    made.pyramid_of(SPIES, 1, SpyTraining, 70);
    made.pyramid(HYPNOTISM, 2, SpellKind::Hypnotism, 90);

    made.building(BLUE, Hut { size: 1 }, (27, 87), 3);
    made.building(BLUE, Hut { size: 1 }, (30, 94), 2);
    made.building(BLUE, Hut { size: 1 }, (31, 78), 0);
    made.building(BLUE, WarriorTraining, (43, 90), 1);
    made.building(BLUE, Temple, (41, 77), 0);
    made.building(BLUE, DrumTower, (50, 84), 3);
    made.person(BLUE, UnitKind::Shaman, HOME);
    made.crowd(BLUE, UnitKind::Brave, (36, 88), 11);
    made.crowd(BLUE, UnitKind::Warrior, (47, 82), 4);
    made.crowd(BLUE, UnitKind::Preacher, (45, 85), 2);
    made.wild_crowd((22, 82), 5);
    made.wild_crowd((68, 90), 7);
    made.wild_crowd((76, 78), 6);
    made.wild_crowd((60, 56), 6);

    made.building(YELLOW, Hut { size: 1 }, (82, 35), 3);
    made.building(YELLOW, Hut { size: 1 }, (98, 35), 1);
    made.building(YELLOW, Hut { size: 1 }, (92, 27), 2);
    made.building(YELLOW, SpyTraining, (86, 44), 0);
    made.building(YELLOW, WarriorTraining, (97, 43), 0);
    made.building(YELLOW, DrumTower, (68, 39), 0);
    made.building(YELLOW, DrumTower, (58, 36), 0);
    made.person(YELLOW, UnitKind::Shaman, VILLAGE);
    made.crowd(YELLOW, UnitKind::Brave, (90, 38), 11);
    made.crowd(YELLOW, UnitKind::Warrior, (84, 40), 4);
    made.crowd(YELLOW, UnitKind::Spy, (90, 47), 2);
    made.crowd(YELLOW, UnitKind::Preacher, (66, 36), 3);
    made.wild_crowd((104, 50), 5);
    made.wild_crowd((22, 103), 5);
    made.wild_crowd((47, 57), 4);
    made.wild_crowd((81, 27), 5);
    made.wild_crowd((72, 18), 5);
    made.wild_crowd((90, 20), 5);

    made.wood(&[(18, 90), (24, 92), (26, 102), (20, 102)], 9, 1);
    made.wood(&[(18, 78), (24, 76), (26, 82), (18, 84)], 6, 2);
    made.wood(&[(62, 88), (64, 100), (78, 96), (80, 86)], 18, 3);
    made.wood(&[(48, 48), (58, 50), (68, 56), (56, 60)], 14, 4);
    made.wood(&[(74, 22), (84, 20), (84, 28), (74, 32)], 10, 5);
    made.wood(&[(100, 48), (108, 44), (102, 60), (96, 54)], 10, 6);
    made.plants(3016, 320);
    made.script(
        YELLOW,
        include_str!("borrowed_faces.yellow.txt"),
        &[SpellKind::Blast, SpellKind::Swarm, SpellKind::Hypnotism],
        &[
            Hut { size: 1 },
            SpyTraining,
            WarriorTraining,
            Temple,
            DrumTower,
        ],
    );
    made
}

pub const PLAYER: Player = Player {
    script: "#player",
    assault: 24,
    landing: None,
    errands: &[
        Errand {
            people: 26,
            fighters: 6,
            what: Learn(SPIES),
        },
        Errand {
            people: 55,
            fighters: 24,
            what: Learn(HYPNOTISM),
        },
    ],
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::checks::Checks;

    #[test]
    fn the_bowl_has_one_way_in() {
        let mut level = make().level;
        let cell = |(x, z): Cell| (x as i32, z as i32);
        let checks = Checks::new(&level);
        assert!(checks.walk(cell(HOME), cell(VILLAGE)));
        let huts = checks.room(Hut { size: 1 }, cell(HOME), 14);
        assert!(huts >= 6, "{huts} huts");
        // The gap closed by water: nobody gets out any more.
        for z in 74..92usize {
            for x in 53..56usize {
                level.heights[z * 128 + x] = 0;
            }
        }
        assert!(!Checks::new(&level).walk(cell(HOME), cell(SPIES)));
    }
}
