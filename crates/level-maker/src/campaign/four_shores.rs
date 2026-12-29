//! 3, "Four shores" (docs/campaign/four-shores.md): Green raises a bridge to the player's island and comes over it for good.
//! Her pyramid teaches the same spell, which leads to an island she cannot reach, and to its totem.

use crate::land::{Land, Shore::Beach, Shore::Cliff, bed, crest};
use crate::playtest::{Errand, Player, What};
use crate::things::{Effect, Prayer};
use crate::{BLUE, Cell, GREEN, Made, Start};
use game_core::building::BuildingKind::{DrumTower, Hut, WarriorTraining};
use game_core::landscape::Landscape;
use game_core::spell_book::SpellKind;
use game_core::unit::UnitKind;

const HOME: Cell = (28, 72);
const TOWERS: Cell = (33, 88);
const LAND_BRIDGE: Cell = (68, 66);
const VILLAGE: Cell = (96, 32);
const TOTEM: Cell = (72, 98);
/// Where her bridge starts and lands.
const HERS: Cell = (58, 68);
const OURS: Cell = (46, 70);

pub fn make() -> Made {
    let mut land = Land::sea(0x45);
    // The player's island.
    land.coast(
        &[
            ((14, 70), Beach(4)),
            ((18, 56), Cliff),
            ((28, 50), Cliff),
            ((40, 54), Beach(3)),
            ((48, 64), Beach(4)),
            ((49, 74), Beach(4)),
            ((46, 88), Beach(3)),
            ((36, 98), Beach(4)),
            ((22, 96), Beach(4)),
            ((14, 84), Beach(4)),
        ],
        120,
    );
    land.ridge(&[
        crest((18, 62), 100, 4, 5),
        crest((26, 57), 300, 5, 7),
        crest((38, 60), 120, 5, 6),
    ]);
    // Green's outpost, a low island in the middle, and the neck up to her village.
    land.coast(
        &[
            ((56, 70), Beach(4)),
            ((58, 60), Beach(3)),
            ((66, 56), Beach(3)),
            ((74, 52), Beach(3)),
            ((80, 46), Beach(2)),
            ((85, 48), Beach(2)),
            ((82, 56), Beach(3)),
            ((79, 66), Beach(3)),
            ((74, 79), Beach(3)),
            ((64, 80), Beach(3)),
        ],
        110,
    );
    land.coast(
        &[
            ((80, 48), Beach(2)),
            ((80, 34), Cliff),
            ((84, 22), Cliff),
            ((96, 16), Cliff),
            ((108, 20), Cliff),
            ((114, 32), Cliff),
            ((110, 44), Cliff),
            ((98, 50), Cliff),
            ((86, 50), Beach(2)),
        ],
        230,
    );
    land.ridge(&[
        crest((86, 26), 160, 4, 6),
        crest((98, 21), 330, 4, 7),
        crest((109, 28), 200, 4, 6),
    ]);
    // The totem's: on its own, a bowl open to the north.
    land.coast(
        &[
            ((64, 98), Beach(4)),
            ((67, 90), Beach(3)),
            ((74, 88), Beach(3)),
            ((82, 93), Beach(3)),
            ((83, 102), Cliff),
            ((75, 109), Cliff),
            ((66, 106), Cliff),
        ],
        110,
    );
    land.ridge(&[
        crest((80, 98), 120, 5, 3),
        crest((76, 104), 260, 5, 3),
        crest((68, 102), 90, 4, 3),
    ]);
    land.valley(&[
        bed((28, 78), 90, 3),
        bed((22, 86), 40, 3),
        bed((16, 90), 0, 4),
    ]);
    land.village((HOME.0 as i32, HOME.1 as i32), 7)
        .village((TOWERS.0 as i32, TOWERS.1 as i32), 4)
        .village((LAND_BRIDGE.0 as i32, LAND_BRIDGE.1 as i32), 4)
        .village((VILLAGE.0 as i32, VILLAGE.1 as i32), 6)
        .village((TOTEM.0 as i32, TOTEM.1 as i32), 3)
        .ramp(&[(77, 57), (82, 50), (87, 43), (90, 37)], 5)
        .roughen(60)
        .weather(6);

    let mut made = Made::new(
        Start {
            number: 3013,
            name: "Four shores",
            tribes: 4,
            landscape: Landscape::Jungle,
            home: HOME,
            spells: &[SpellKind::Convert, SpellKind::Blast],
            buildings: &[Hut { size: 1 }, WarriorTraining],
        },
        land,
    );
    made.place("BRIDGE_PYRAMID", LAND_BRIDGE);
    made.place("TOTEM", TOTEM);
    made.place("BASE", VILLAGE);
    made.place("GUARDS", (66, 69));
    made.place("LANDING", OURS);
    made.person(BLUE, UnitKind::Shaman, HOME);
    made.people(
        BLUE,
        UnitKind::Brave,
        &[
            (26, 74),
            (30, 74),
            (28, 76),
            (24, 72),
            (32, 72),
            (26, 69),
            (30, 69),
        ],
    );
    made.building(BLUE, Hut { size: 1 }, (21, 70), 3);
    made.building(BLUE, Hut { size: 1 }, (23, 77), 2);
    made.building(BLUE, WarriorTraining, (35, 73), 3);
    made.people(BLUE, UnitKind::Warrior, &[(40, 69), (41, 72)]);
    made.wild(&[(38, 66), (43, 70), (42, 76), (41, 75), (40, 65)]);
    made.wild(&[(26, 86), (28, 89), (25, 90), (30, 86), (27, 92), (32, 93)]);
    made.wild(&[(18, 76), (19, 79), (21, 77)]);
    made.wild_crowd((28, 63), 6);
    made.wild_crowd((36, 81), 6);
    made.wild_crowd((40, 90), 4);
    made.wild_crowd((87, 23), 6);
    made.wild_crowd((105, 23), 6);
    made.wild_crowd((110, 32), 6);
    made.pyramid_of(TOWERS, 3, DrumTower, 50);
    made.pyramid(LAND_BRIDGE, 2, SpellKind::LandBridge, 80);
    let bridge = made.effect(Effect::LandBridge, HERS, OURS);
    made.event("BRIDGE", HERS, &[bridge]);
    let angel = made.effect(Effect::AngelOfDeath, VILLAGE, VILLAGE);
    let prayer = Prayer {
        people: 5,
        time: 420,
        gifts: 1,
    };
    made.totem(TOTEM, prayer, &[angel]);

    made.person(GREEN, UnitKind::Shaman, VILLAGE);
    made.building(GREEN, Hut { size: 1 }, (89, 30), 3);
    made.building(GREEN, Hut { size: 1 }, (103, 31), 1);
    made.building(GREEN, WarriorTraining, (97, 41), 0);
    made.people(
        GREEN,
        UnitKind::Brave,
        &[
            (94, 34),
            (98, 34),
            (92, 32),
            (100, 33),
            (96, 37),
            (93, 38),
            (100, 37),
        ],
    );
    made.people(
        GREEN,
        UnitKind::Warrior,
        &[(65, 68), (67, 70), (69, 69), (66, 72), (94, 40)],
    );

    made.wood(&[(18, 80), (24, 80), (30, 82), (22, 92), (17, 88)], 10, 1);
    made.wood(&[(30, 62), (40, 62), (46, 68), (36, 68)], 9, 2);
    made.wood(&[(34, 78), (44, 78), (44, 90), (38, 92)], 12, 3);
    made.wood(&[(60, 58), (72, 56), (76, 64), (62, 64)], 5, 4);
    made.wood(
        &[
            (84, 28),
            (92, 24),
            (104, 26),
            (109, 38),
            (104, 44),
            (86, 40),
        ],
        14,
        5,
    );
    made.plants(3013, 260);
    made.script(
        GREEN,
        include_str!("four_shores.green.txt"),
        &[SpellKind::Blast],
        &[Hut { size: 1 }, WarriorTraining, DrumTower],
    );
    made
}

pub const PLAYER: Player = Player {
    script: include_str!("four_shores.player.txt"),
    assault: 16,
    landing: None,
    errands: &[
        Errand {
            people: 8,
            fighters: 0,
            what: What::Learn(TOWERS),
        },
        Errand {
            people: 26,
            fighters: 9,
            what: What::Learn(LAND_BRIDGE),
        },
        Errand {
            people: 26,
            fighters: 6,
            what: What::Bridge((71, 76), (73, 91)),
        },
        Errand {
            people: 20,
            fighters: 0,
            what: What::Pray(TOTEM, 6),
        },
    ],
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::checks::Checks;

    #[test]
    fn the_islands_are_apart_until_someone_bridges_them() {
        let checks = Checks::new(&make().level);
        let cell = |(x, z): Cell| (x as i32, z as i32);
        assert!(!checks.walk(cell(HOME), (66, 69)));
        assert!(checks.walk((66, 69), cell(VILLAGE)), "the neck");
        assert!(!checks.walk((66, 69), cell(TOTEM)));
        assert!(checks.bridge((66, 72), cell(TOTEM), false));
        assert!(checks.walk((46, 70), cell(HOME)));
        let huts = checks.room(Hut { size: 1 }, cell(HOME), 12);
        assert!(huts >= 8, "{huts} huts");
    }
}
