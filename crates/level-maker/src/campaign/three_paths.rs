//! 9, "Three paths" (docs/campaign/three-paths.md): marsh between the player and Green, crossed by three paths a few
//! steps wide. Her swamps close one after the other; the ruins on the paths teach how to use that, and how to pass unseen.

use crate::land::{Land, Shore::Beach, Shore::Cliff, bed, crest};
use crate::playtest::{Errand, Player, What::Learn};
use crate::{BLUE, Cell, GREEN, Made, Start};
use game_core::building::BuildingKind::{
    AirshipHut, BoatHut, DrumTower, FirewarriorTraining, Hut, SpyTraining, Temple, WarriorTraining,
};
use game_core::landscape::Landscape;
use game_core::spell_book::SpellKind;
use game_core::unit::UnitKind;

const HOME: Cell = (60, 94);
const VILLAGE: Cell = (66, 26);
const INVISIBILITY: Cell = (28, 84);
const SWAMP: Cell = (62, 59);
/// The middle of each path, west to east.
const PATHS: [Cell; 3] = [(32, 58), (62, 52), (94, 57)];

pub fn make() -> Made {
    let mut land = Land::sea(0x3333);
    land.coast(
        &[
            ((16, 88), Beach(4)),
            ((18, 74), Beach(3)),
            ((34, 68), Beach(3)),
            ((52, 72), Beach(3)),
            ((70, 70), Beach(3)),
            ((90, 67), Beach(3)),
            ((104, 72), Beach(4)),
            ((108, 88), Beach(4)),
            ((92, 104), Beach(4)),
            ((66, 110), Beach(3)),
            ((38, 108), Beach(4)),
            ((22, 100), Beach(4)),
        ],
        90,
    );
    land.coast(
        &[
            ((22, 42), Beach(3)),
            ((24, 28), Beach(3)),
            ((40, 18), Cliff),
            ((66, 12), Cliff),
            ((92, 16), Cliff),
            ((106, 28), Beach(3)),
            ((106, 42), Beach(3)),
            ((92, 48), Beach(3)),
            ((74, 44), Beach(3)),
            ((52, 45), Beach(3)),
            ((36, 49), Beach(3)),
        ],
        110,
    );
    // The islet the middle path rests on.
    land.coast(
        &[
            ((56, 60), Beach(2)),
            ((59, 55), Beach(2)),
            ((66, 55), Beach(2)),
            ((69, 60), Beach(2)),
            ((65, 65), Beach(2)),
            ((58, 65), Beach(2)),
        ],
        80,
    );
    land.ridge(&[
        crest((40, 24), 100, 4, 5),
        crest((58, 19), 260, 4, 6),
        crest((80, 20), 180, 4, 5),
    ]);
    land.ridge(&[
        crest((78, 84), 60, 4, 4),
        crest((86, 82), 170, 4, 4),
        crest((94, 84), 60, 4, 4),
    ]);
    // Creeks: the land is as wet as the sea is shallow.
    land.valley(&[
        bed((44, 82), 40, 3),
        bed((42, 74), 16, 3),
        bed((42, 66), 0, 3),
    ]);
    land.valley(&[bed((84, 40), 40, 3), bed((82, 46), 0, 3)]);
    land.village((HOME.0 as i32, HOME.1 as i32), 9)
        .village((VILLAGE.0 as i32, VILLAGE.1 as i32), 9)
        .village((INVISIBILITY.0 as i32, INVISIBILITY.1 as i32), 3)
        .village((SWAMP.0 as i32, SWAMP.1 as i32), 3)
        .ramp(&[(33, 73), (32, 58), (32, 44)], 3)
        .ramp(&[(62, 74), (62, 62)], 3)
        .ramp(&[(62, 57), (62, 40)], 3)
        .ramp(&[(93, 72), (94, 57), (93, 43)], 3)
        .roughen(40)
        .weather(4);

    let mut made = Made::new(
        Start {
            number: 3019,
            name: "Three paths",
            tribes: 4,
            landscape: Landscape::Jungle,
            home: HOME,
            spells: &[
                SpellKind::Convert,
                SpellKind::Blast,
                SpellKind::LandBridge,
                SpellKind::Swarm,
                SpellKind::Flatten,
                SpellKind::Lightning,
                SpellKind::Hypnotism,
                SpellKind::Erosion,
                SpellKind::Whirlwind,
            ],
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
    made.place("INVISIBILITY", INVISIBILITY);
    made.place("SWAMP", SWAMP);
    made.place("BASE", VILLAGE);
    for (i, &path) in PATHS.iter().enumerate() {
        made.place(&format!("PATH{}", i + 1), path);
    }
    made.place("LAST", (94, 48));
    made.pyramid(INVISIBILITY, 1, SpellKind::Invisibility, 80);
    made.pyramid(SWAMP, 1, SpellKind::Swamp, 90);

    made.building(BLUE, Hut { size: 1 }, (51, 93), 3);
    made.building(BLUE, Hut { size: 1 }, (54, 101), 2);
    made.building(BLUE, Hut { size: 1 }, (64, 102), 2);
    made.building(BLUE, WarriorTraining, (69, 93), 1);
    made.building(BLUE, FirewarriorTraining, (52, 85), 0);
    made.building(BLUE, Temple, (67, 84), 0);
    made.building(BLUE, DrumTower, (60, 80), 0);
    made.person(BLUE, UnitKind::Shaman, HOME);
    made.crowd(BLUE, UnitKind::Brave, (60, 97), 14);
    made.crowd(BLUE, UnitKind::Warrior, (60, 86), 5);
    made.crowd(BLUE, UnitKind::Firewarrior, (57, 84), 3);
    made.crowd(BLUE, UnitKind::Preacher, (63, 87), 2);
    made.wild_crowd((38, 92), 7);
    made.wild_crowd((84, 94), 7);
    made.wild_crowd((96, 82), 6);
    made.wild_crowd((28, 92), 5);

    made.building(GREEN, Hut { size: 1 }, (57, 26), 3);
    made.building(GREEN, Hut { size: 1 }, (60, 34), 0);
    made.building(GREEN, Hut { size: 1 }, (76, 27), 1);
    made.building(GREEN, Hut { size: 1 }, (75, 34), 0);
    made.building(GREEN, WarriorTraining, (67, 35), 0);
    made.building(GREEN, Temple, (84, 30), 1);
    made.building(GREEN, DrumTower, (90, 40), 0);
    made.building(GREEN, DrumTower, (58, 41), 0);
    made.person(GREEN, UnitKind::Shaman, VILLAGE);
    made.crowd(GREEN, UnitKind::Brave, (66, 29), 16);
    made.crowd(GREEN, UnitKind::Warrior, (94, 44), 5);
    made.crowd(GREEN, UnitKind::Warrior, (68, 41), 7);
    made.crowd(GREEN, UnitKind::Preacher, (72, 40), 5);
    made.wild_crowd((36, 34), 7);
    made.wild_crowd((57, 17), 6);
    made.wild_crowd((76, 17), 6);
    made.wild_crowd((50, 42), 5);

    made.wood(&[(44, 96), (48, 104), (40, 104), (36, 98)], 10, 1);
    made.wood(&[(76, 90), (82, 98), (76, 104), (70, 102)], 11, 2);
    made.wood(&[(74, 76), (90, 72), (92, 78), (76, 80)], 11, 3);
    made.wood(&[(22, 78), (30, 76), (36, 80), (24, 80)], 6, 4);
    made.wood(&[(42, 28), (50, 26), (50, 40), (42, 42)], 12, 5);
    made.wood(&[(90, 22), (100, 28), (100, 36), (92, 34)], 10, 6);
    made.plants(3019, 380);
    made.script(
        GREEN,
        include_str!("three_paths.green.txt"),
        &[
            SpellKind::Blast,
            SpellKind::Swarm,
            SpellKind::Swamp,
            SpellKind::Lightning,
        ],
        &[Hut { size: 1 }, WarriorTraining, Temple, DrumTower],
    );
    made
}

pub const PLAYER: Player = Player {
    script: "#player",
    assault: 26,
    landing: None,
    errands: &[
        Errand {
            people: 30,
            fighters: 0,
            what: Learn(INVISIBILITY),
        },
        Errand {
            people: 50,
            fighters: 20,
            what: Learn(SWAMP),
        },
    ],
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::checks::Checks;

    #[test]
    fn each_path_leads_across_on_its_own() {
        let level = make().level;
        let cell = |(x, z): Cell| (x as i32, z as i32);
        let cut = |open: Option<usize>| {
            let mut level = level.clone();
            for z in 50..54usize {
                for x in 16..112usize {
                    let on = open.is_some_and(|k| x.abs_diff(PATHS[k].0 as usize) < 4);
                    if !on {
                        level.heights[z * 128 + x] = 0;
                    }
                }
            }
            Checks::new(&level).walk(cell(HOME), cell(VILLAGE))
        };
        assert!(!cut(None));
        for k in 0..3 {
            assert!(cut(Some(k)), "path {}", k + 1);
        }
        let huts = Checks::new(&level).room(Hut { size: 1 }, cell(HOME), 14);
        assert!(huts >= 9, "{huts} huts");
    }
}
