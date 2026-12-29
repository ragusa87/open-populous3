//! 4, "The listeners" (docs/campaign/the-listeners.md): two walls of rock across the desert. Yellow's preachers sit in
//! the gap between them, round the ruins of the Swarm; the shore in the east goes round.

use crate::land::{Land, Shore::Beach, Shore::Cliff, bed, crest};
use crate::playtest::{Errand, Player, What::Learn};
use crate::{BLUE, Cell, Made, Start, YELLOW};
use game_core::building::BuildingKind::{DrumTower, Hut, Temple, WarriorTraining};
use game_core::landscape::Landscape;
use game_core::spell_book::SpellKind;
use game_core::unit::UnitKind;

const HOME: Cell = (46, 92);
const VILLAGE: Cell = (72, 30);
const TEMPLE: Cell = (90, 90);
const SWARM: Cell = (61, 60);

pub fn make() -> Made {
    let mut land = Land::sea(0x115);
    land.coast(
        &[
            ((22, 92), Beach(4)),
            ((18, 76), Beach(3)),
            ((22, 60), Cliff),
            ((24, 44), Cliff),
            ((34, 28), Beach(3)),
            ((50, 18), Beach(3)),
            ((72, 14), Cliff),
            ((92, 20), Beach(3)),
            ((104, 36), Beach(4)),
            ((108, 58), Beach(4)),
            ((106, 80), Beach(4)),
            ((98, 98), Beach(4)),
            ((78, 108), Beach(3)),
            ((52, 110), Beach(4)),
            ((32, 104), Beach(4)),
        ],
        130,
    );
    // The two walls, the gap between them and the way along the east shore.
    land.plateau(
        &[
            (16, 58),
            (28, 54),
            (42, 52),
            (54, 55),
            (54, 65),
            (42, 66),
            (28, 68),
            (16, 68),
        ],
        720,
    );
    land.plateau(
        &[(68, 55), (80, 50), (94, 51), (95, 61), (82, 66), (68, 65)],
        700,
    );
    // Dunes, and a dry river to the south shore.
    land.ridge(&[
        crest((28, 78), 80, 5, 4),
        crest((36, 78), 190, 4, 5),
        crest((46, 76), 60, 4, 4),
    ]);
    land.ridge(&[
        crest((80, 76), 60, 4, 5),
        crest((90, 78), 210, 5, 5),
        crest((98, 74), 90, 5, 4),
    ]);
    land.valley(&[
        bed((64, 74), 100, 3),
        bed((66, 88), 60, 3),
        bed((70, 100), 20, 4),
        bed((70, 110), 0, 4),
    ]);
    land.village((HOME.0 as i32, HOME.1 as i32), 8)
        .village((VILLAGE.0 as i32, VILLAGE.1 as i32), 8)
        .village((TEMPLE.0 as i32, TEMPLE.1 as i32), 3)
        .village((SWARM.0 as i32, SWARM.1 as i32), 4)
        .roughen(60)
        .weather(6);

    let mut made = Made::new(
        Start {
            number: 3014,
            name: "The listeners",
            tribes: 3,
            landscape: Landscape::Desert,
            home: HOME,
            spells: &[SpellKind::Convert, SpellKind::Blast, SpellKind::LandBridge],
            buildings: &[Hut { size: 1 }, WarriorTraining, DrumTower],
        },
        land,
    );
    made.place("TEMPLE", TEMPLE);
    made.place("SWARM", SWARM);
    made.place("BASE", VILLAGE);
    made.place("GAP", (61, 56));
    made.place("FIELDS", (48, 82));
    made.pyramid_of(TEMPLE, 1, Temple, 70);
    made.pyramid(SWARM, 2, SpellKind::Swarm, 80);

    made.building(BLUE, Hut { size: 1 }, (38, 93), 3);
    made.building(BLUE, Hut { size: 1 }, (41, 99), 2);
    made.building(BLUE, WarriorTraining, (54, 95), 1);
    made.building(BLUE, DrumTower, (49, 83), 0);
    made.person(BLUE, UnitKind::Shaman, HOME);
    made.crowd(BLUE, UnitKind::Brave, (46, 94), 9);
    made.crowd(BLUE, UnitKind::Warrior, (49, 88), 3);
    made.wild_crowd((30, 88), 8);
    made.wild_crowd((62, 98), 8);
    made.wild_crowd((76, 92), 7);
    made.wild_crowd((36, 73), 5);
    made.wild_crowd((86, 84), 5);

    made.building(YELLOW, Hut { size: 1 }, (64, 28), 3);
    made.building(YELLOW, Hut { size: 1 }, (68, 22), 2);
    made.building(YELLOW, Hut { size: 1 }, (80, 26), 1);
    made.building(YELLOW, Temple, (74, 37), 0);
    made.building(YELLOW, DrumTower, (63, 40), 0);
    made.building(YELLOW, DrumTower, (88, 40), 0);
    made.person(YELLOW, UnitKind::Shaman, VILLAGE);
    made.crowd(YELLOW, UnitKind::Brave, (72, 28), 10);
    made.crowd(YELLOW, UnitKind::Preacher, (61, 54), 3);
    made.crowd(YELLOW, UnitKind::Preacher, (72, 32), 2);
    made.crowd(YELLOW, UnitKind::Firewarrior, (66, 40), 3);
    made.wild_crowd((46, 34), 5);
    made.wild_crowd((94, 34), 5);
    made.wild_crowd((61, 19), 3);
    made.wild_crowd((84, 18), 3);

    made.wood(&[(24, 82), (32, 82), (34, 98), (28, 98)], 12, 1);
    made.wood(&[(50, 102), (62, 102), (60, 107), (48, 107)], 9, 2);
    made.wood(&[(74, 80), (84, 82), (82, 98), (76, 98)], 11, 3);
    made.wood(&[(50, 24), (60, 20), (60, 34), (48, 40)], 11, 4);
    made.wood(&[(86, 22), (96, 28), (98, 42), (90, 44)], 10, 5);
    made.plants(3014, 200);
    made.script(
        YELLOW,
        include_str!("the_listeners.yellow.txt"),
        &[SpellKind::Blast, SpellKind::Swarm],
        &[Hut { size: 1 }, Temple, WarriorTraining, DrumTower],
    );
    made
}

pub const PLAYER: Player = Player {
    script: "#player",
    assault: 24,
    landing: None,
    errands: &[
        Errand {
            people: 24,
            fighters: 4,
            what: Learn(TEMPLE),
        },
        Errand {
            people: 36,
            fighters: 12,
            what: Learn(SWARM),
        },
    ],
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::checks::Checks;

    #[test]
    fn the_walls_leave_the_gap_and_the_shore() {
        let checks = Checks::new(&make().level);
        let cell = |(x, z): Cell| (x as i32, z as i32);
        assert!(checks.walk(cell(HOME), cell(VILLAGE)));
        assert!(checks.walk(cell(HOME), (101, 57)), "round the walls");
        assert!(!checks.walk(cell(HOME), (40, 60)) && !checks.walk(cell(HOME), (82, 58)));
        let huts = checks.room(Hut { size: 1 }, cell(HOME), 14);
        assert!(huts >= 12, "{huts} huts");
    }
}
