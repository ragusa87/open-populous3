//! 8, "High islands" (docs/campaign/high-islands.md): snow, cliffs all round, and too much sea for a bridge or a boat to
//! help. Whoever builds balloons first chooses where the fight is.

use crate::land::{Land, Shore::Beach, Shore::Cliff, bed, crest};
use crate::playtest::{Errand, Player, What::Learn};
use crate::{BLUE, Cell, Made, RED, Start};
use game_core::building::BuildingKind::{
    AirshipHut, BoatHut, DrumTower, FirewarriorTraining, Hut, SpyTraining, Temple, WarriorTraining,
};
use game_core::landscape::Landscape;
use game_core::spell_book::SpellKind;
use game_core::unit::UnitKind;

const HOME: Cell = (30, 82);
const VILLAGE: Cell = (98, 32);
const BALLOONS: Cell = (62, 98);
const WHIRLWIND: Cell = (66, 60);

pub fn make() -> Made {
    let mut land = Land::sea(0x58);
    // The player's two, and the narrow back that joins them.
    land.coast(
        &[
            ((13, 82), Cliff),
            ((18, 68), Cliff),
            ((32, 63), Cliff),
            ((44, 70), Cliff),
            ((47, 84), Cliff),
            ((40, 98), Cliff),
            ((26, 102), Cliff),
            ((15, 94), Cliff),
        ],
        420,
    );
    land.coast(
        &[
            ((52, 98), Cliff),
            ((56, 88), Cliff),
            ((68, 88), Cliff),
            ((76, 98), Beach(5)),
            ((68, 108), Cliff),
            ((56, 108), Cliff),
        ],
        400,
    );
    land.ramp(&[(42, 89), (49, 93), (57, 97)], 4);
    land.coast(
        &[
            ((58, 61), Beach(3)),
            ((62, 53), Beach(3)),
            ((71, 54), Beach(3)),
            ((74, 62), Beach(3)),
            ((68, 69), Beach(3)),
            ((60, 68), Beach(3)),
        ],
        120,
    );
    // Red's, higher than all.
    land.coast(
        &[
            ((86, 34), Cliff),
            ((86, 22), Cliff),
            ((96, 14), Cliff),
            ((110, 18), Cliff),
            ((116, 32), Cliff),
            ((112, 46), Cliff),
            ((98, 50), Cliff),
            ((86, 47), Beach(6)),
        ],
        520,
    );
    land.ridge(&[
        crest((22, 72), 100, 4, 4),
        crest((32, 69), 240, 4, 5),
        crest((40, 74), 80, 4, 4),
    ]);
    land.ridge(&[
        crest((94, 20), 80, 4, 4),
        crest((104, 20), 240, 4, 5),
        crest((110, 28), 80, 4, 4),
    ]);
    land.valley(&[bed((22, 92), 340, 3), bed((26, 96), 320, 3)]);
    land.village((HOME.0 as i32, HOME.1 as i32), 9)
        .village((VILLAGE.0 as i32, VILLAGE.1 as i32), 9)
        .village((BALLOONS.0 as i32, BALLOONS.1 as i32), 5)
        .village((WHIRLWIND.0 as i32, WHIRLWIND.1 as i32), 3)
        .roughen(60)
        .weather(4);

    let mut made = Made::new(
        Start {
            number: 3018,
            name: "High islands",
            tribes: 2,
            landscape: Landscape::Snow,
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
            ],
            buildings: &[
                Hut { size: 1 },
                WarriorTraining,
                DrumTower,
                Temple,
                SpyTraining,
                BoatHut,
                FirewarriorTraining,
            ],
        },
        land,
    );
    made.place("BALLOONS", BALLOONS);
    made.place("WHIRLWIND", WHIRLWIND);
    made.place("BASE", VILLAGE);
    made.place("BLUE_FIELD", (38, 88));
    made.place("RED_FIELD", (94, 40));
    made.pyramid_of(BALLOONS, 1, AirshipHut, 70);
    made.pyramid(WHIRLWIND, 2, SpellKind::Whirlwind, 90);

    made.building(BLUE, Hut { size: 1 }, (22, 80), 3);
    made.building(BLUE, Hut { size: 1 }, (22, 88), 3);
    made.building(BLUE, Hut { size: 1 }, (38, 79), 1);
    made.building(BLUE, WarriorTraining, (31, 92), 2);
    made.building(BLUE, FirewarriorTraining, (40, 86), 1);
    made.building(BLUE, DrumTower, (30, 74), 0);
    made.person(BLUE, UnitKind::Shaman, HOME);
    made.crowd(BLUE, UnitKind::Brave, (30, 84), 13);
    made.crowd(BLUE, UnitKind::Warrior, (34, 78), 4);
    made.crowd(BLUE, UnitKind::Firewarrior, (27, 77), 3);
    made.wild_crowd((60, 92), 6);
    made.wild_crowd((66, 103), 6);
    made.wild_crowd((36, 94), 5);
    made.wild_crowd((20, 74), 5);

    made.building(RED, Hut { size: 1 }, (91, 30), 3);
    made.building(RED, Hut { size: 1 }, (107, 32), 1);
    made.building(RED, Hut { size: 1 }, (106, 40), 1);
    made.building(RED, WarriorTraining, (98, 42), 0);
    made.building(RED, AirshipHut, (99, 23), 2);
    made.building(RED, DrumTower, (91, 38), 0);
    made.person(RED, UnitKind::Shaman, VILLAGE);
    made.crowd(RED, UnitKind::Brave, (98, 34), 13);
    made.crowd(RED, UnitKind::Warrior, (94, 36), 5);
    made.crowd(RED, UnitKind::Warrior, (66, 56), 3);
    made.wild_crowd((110, 26), 4);
    made.wild_crowd((15, 81), 5);
    made.wild_crowd((46, 79), 5);
    made.wild_crowd((89, 23), 5);
    made.wild_crowd((106, 19), 6);
    made.wild_crowd((90, 45), 5);

    made.wood(&[(18, 80), (19, 90), (24, 98), (17, 92)], 5, 1);
    made.wood(&[(36, 90), (42, 90), (38, 97), (32, 98)], 4, 2);
    made.wood(&[(26, 68), (36, 72), (42, 74), (32, 78)], 6, 3);
    made.wood(&[(56, 92), (70, 92), (70, 104), (58, 105)], 14, 4);
    made.wood(&[(90, 44), (102, 46), (108, 44), (100, 48)], 6, 5);
    made.wood(&[(104, 22), (112, 28), (112, 40), (108, 28)], 9, 6);
    made.plants(3018, 160);
    made.script(
        RED,
        include_str!("high_islands.red.txt"),
        &[SpellKind::Blast, SpellKind::Lightning, SpellKind::Whirlwind],
        &[
            Hut { size: 1 },
            WarriorTraining,
            FirewarriorTraining,
            DrumTower,
            AirshipHut,
        ],
    );
    made
}

pub const PLAYER: Player = Player {
    script: include_str!("high_islands.player.txt"),
    assault: 10,
    landing: Some((94, 42)),
    errands: &[Errand {
        people: 24,
        fighters: 0,
        what: Learn(BALLOONS),
    }],
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::checks::Checks;

    #[test]
    fn no_bridge_leads_to_red() {
        let checks = Checks::new(&make().level);
        let cell = |(x, z): Cell| (x as i32, z as i32);
        assert!(
            checks.walk(cell(HOME), (59, 97)),
            "the back between the two"
        );
        assert!(!checks.bridge(cell(HOME), cell(VILLAGE), true));
        assert!(!checks.bridge(cell(WHIRLWIND), cell(VILLAGE), true));
        // By boat too, the long way: a beach each, with a slope up.
        assert!(checks.walk((74, 98), cell(HOME)), "the player's beach");
        assert!(checks.walk((88, 46), cell(VILLAGE)), "Red's beach");
        let huts = checks.room(Hut { size: 1 }, cell(HOME), 14);
        assert!(huts >= 5, "{huts} huts");
        assert!(checks.room(AirshipHut, (60, 98), 10) >= 1);
    }
}
