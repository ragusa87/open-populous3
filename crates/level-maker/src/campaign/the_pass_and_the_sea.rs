//! 7, "The pass and the sea" (docs/campaign/the-pass-and-the-sea.md): Green in a hollow behind a wall of rock with one
//! pass, biting at the player's coast from afar. Yellow sits on an island and wants to be left alone: the ruins there
//! are worth a boat.

use crate::land::{Land, Shore::Beach, Shore::Cliff, bed, crest};
use crate::playtest::{Errand, Player, What::Learn};
use crate::things::Effect;
use crate::{BLUE, Cell, GREEN, Made, RED, Start, YELLOW};
use game_core::building::BuildingKind::{
    BoatHut, DrumTower, FirewarriorTraining, Hut, SpyTraining, Temple, WarriorTraining,
};
use game_core::landscape::Landscape;
use game_core::spell_book::SpellKind;
use game_core::unit::UnitKind;

const HOME: Cell = (84, 88);
const VILLAGE: Cell = (82, 28);
const ISLAND: Cell = (22, 84);
const BOATS: Cell = (62, 86);
const FIRE: Cell = (18, 76);
const EROSION: Cell = (79, 66);

pub fn make() -> Made {
    let mut land = Land::sea(0x7A55);
    land.coast(
        &[
            ((48, 92), Beach(4)),
            ((48, 74), Beach(3)),
            ((50, 58), Cliff),
            ((52, 40), Cliff),
            ((58, 22), Cliff),
            ((74, 12), Cliff),
            ((96, 14), Cliff),
            ((110, 28), Cliff),
            ((114, 48), Cliff),
            ((114, 68), Beach(3)),
            ((112, 88), Beach(4)),
            ((100, 104), Beach(4)),
            ((78, 110), Beach(3)),
            ((58, 106), Beach(4)),
        ],
        130,
    );
    // The wall, and the pass through it.
    land.plateau(
        &[(46, 46), (60, 45), (75, 49), (75, 60), (60, 59), (46, 58)],
        760,
    );
    land.plateau(
        &[(84, 49), (98, 45), (118, 46), (118, 58), (98, 59), (84, 60)],
        760,
    );
    land.ridge(&[
        crest((66, 20), 120, 4, 5),
        crest((80, 17), 300, 4, 6),
        crest((98, 21), 160, 4, 5),
    ]);
    land.valley(&[
        bed((98, 72), 90, 3),
        bed((104, 80), 40, 3),
        bed((114, 84), 0, 4),
    ]);
    // Yellow's island.
    land.coast(
        &[
            ((10, 84), Beach(4)),
            ((12, 70), Beach(3)),
            ((24, 66), Cliff),
            ((34, 74), Beach(3)),
            ((35, 90), Beach(4)),
            ((24, 100), Beach(3)),
            ((13, 95), Cliff),
        ],
        120,
    );
    land.village((HOME.0 as i32, HOME.1 as i32), 9)
        .village((VILLAGE.0 as i32, VILLAGE.1 as i32), 9)
        .village((ISLAND.0 as i32, ISLAND.1 as i32), 6)
        .village((BOATS.0 as i32, BOATS.1 as i32), 3)
        .village((FIRE.0 as i32, FIRE.1 as i32), 3)
        .village((EROSION.0 as i32, EROSION.1 as i32), 3)
        .roughen(60)
        .weather(6);

    let mut made = Made::new(
        Start {
            number: 3017,
            name: "The pass and the sea",
            tribes: 4,
            landscape: Landscape::Meadow,
            home: HOME,
            spells: &[
                SpellKind::Convert,
                SpellKind::Blast,
                SpellKind::LandBridge,
                SpellKind::Swarm,
                SpellKind::Flatten,
                SpellKind::Lightning,
                SpellKind::Hypnotism,
            ],
            buildings: &[
                Hut { size: 1 },
                WarriorTraining,
                DrumTower,
                Temple,
                SpyTraining,
            ],
        },
        land,
    );
    made.place("BOATS", BOATS);
    made.place("FIRE", FIRE);
    made.place("EROSION", EROSION);
    made.place("BASE", VILLAGE);
    made.place("PASS", (79, 55));
    made.place("ISLAND", ISLAND);
    for (name, cell) in [
        ("SHORE1", (97, 101)),
        ("SHORE2", (108, 90)),
        ("SHORE3", (66, 103)),
    ] {
        let bite = made.effect(Effect::Erosion, cell, cell);
        made.event(name, cell, &[bite]);
    }
    made.pyramid_of(BOATS, 3, BoatHut, 60);
    made.pyramid_of(FIRE, 3, FirewarriorTraining, 80);
    made.pyramid(EROSION, 2, SpellKind::Erosion, 90);

    made.building(BLUE, Hut { size: 1 }, (75, 88), 3);
    made.building(BLUE, Hut { size: 1 }, (78, 96), 2);
    made.building(BLUE, Hut { size: 1 }, (88, 97), 2);
    made.building(BLUE, WarriorTraining, (92, 85), 1);
    made.building(BLUE, Temple, (76, 80), 0);
    made.building(BLUE, DrumTower, (84, 78), 0);
    made.person(BLUE, UnitKind::Shaman, HOME);
    made.crowd(BLUE, UnitKind::Brave, (84, 91), 12);
    made.crowd(BLUE, UnitKind::Warrior, (84, 82), 5);
    made.crowd(BLUE, UnitKind::Preacher, (88, 82), 2);
    made.wild_crowd((98, 92), 6);
    made.wild_crowd((68, 98), 6);
    made.wild_crowd((66, 76), 6);
    made.wild_crowd((94, 70), 6);

    made.building(GREEN, Hut { size: 1 }, (73, 28), 3);
    made.building(GREEN, Hut { size: 1 }, (76, 21), 2);
    made.building(GREEN, Hut { size: 1 }, (92, 28), 1);
    made.building(GREEN, WarriorTraining, (83, 37), 0);
    made.building(GREEN, Temple, (93, 36), 0);
    made.building(GREEN, DrumTower, (74, 42), 0);
    made.building(GREEN, DrumTower, (86, 43), 0);
    made.person(GREEN, UnitKind::Shaman, VILLAGE);
    made.crowd(GREEN, UnitKind::Brave, (82, 31), 12);
    made.crowd(GREEN, UnitKind::Warrior, (79, 41), 6);
    made.crowd(GREEN, UnitKind::Preacher, (81, 44), 2);
    made.wild_crowd((102, 38), 6);
    made.wild_crowd((101, 77), 8);
    made.wild_crowd((75, 103), 8);
    made.wild_crowd((13, 83), 5);
    made.wild_crowd((14, 69), 5);
    made.wild_crowd((66, 24), 6);
    made.wild_crowd((99, 27), 6);
    made.wild_crowd((83, 19), 3);
    made.wild_crowd((55, 31), 3);

    made.building(YELLOW, Hut { size: 1 }, (28, 82), 1);
    made.building(YELLOW, Hut { size: 1 }, (24, 91), 2);
    made.building(YELLOW, DrumTower, (28, 74), 1);
    made.person(YELLOW, UnitKind::Shaman, ISLAND);
    made.crowd(YELLOW, UnitKind::Brave, (22, 86), 5);
    made.crowd(YELLOW, UnitKind::Warrior, (20, 80), 3);

    made.wood(&[(92, 98), (100, 96), (98, 102), (90, 104)], 7, 1);
    made.wood(&[(66, 90), (72, 92), (72, 104), (62, 102)], 12, 2);
    made.wood(&[(56, 66), (70, 64), (70, 74), (54, 78)], 14, 3);
    made.wood(&[(98, 64), (108, 66), (108, 76), (102, 72)], 9, 4);
    made.wood(&[(60, 26), (68, 22), (68, 38), (58, 40)], 12, 5);
    made.wood(&[(98, 26), (104, 28), (106, 42), (98, 42)], 9, 6);
    made.wood(&[(14, 84), (18, 90), (18, 94), (13, 92)], 5, 7);
    made.plants(3017, 280);
    // Red is not here: its script tells the story, and ends it when Green is gone, whatever Yellow does.
    made.script(
        RED,
        include_str!("the_pass_and_the_sea.story.txt"),
        &[],
        &[],
    );
    made.script(
        GREEN,
        include_str!("the_pass_and_the_sea.green.txt"),
        &[
            SpellKind::Blast,
            SpellKind::Swarm,
            SpellKind::Lightning,
            SpellKind::Erosion,
        ],
        &[Hut { size: 1 }, WarriorTraining, Temple, DrumTower],
    );
    made.script(
        YELLOW,
        include_str!("the_pass_and_the_sea.yellow.txt"),
        &[SpellKind::Blast],
        &[Hut { size: 1 }, DrumTower],
    );
    made
}

pub const PLAYER: Player = Player {
    script: "#player",
    assault: 26,
    landing: None,
    errands: &[
        Errand {
            people: 28,
            fighters: 0,
            what: Learn(BOATS),
        },
        Errand {
            people: 50,
            fighters: 18,
            what: Learn(EROSION),
        },
    ],
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::checks::Checks;

    #[test]
    fn green_is_reached_by_the_pass_and_yellow_by_boat() {
        let level = make().level;
        let cell = |(x, z): Cell| (x as i32, z as i32);
        let checks = Checks::new(&level);
        assert!(checks.walk(cell(HOME), cell(VILLAGE)));
        assert!(!checks.walk(cell(HOME), cell(ISLAND)));
        assert!(checks.walk(cell(ISLAND), (21, 78)));
        assert!(
            checks.room(BoatHut, cell(BOATS), 16) > 0,
            "a shore for boats"
        );
        let huts = checks.room(Hut { size: 1 }, cell(HOME), 14);
        assert!(huts >= 9, "{huts} huts");
    }
}
