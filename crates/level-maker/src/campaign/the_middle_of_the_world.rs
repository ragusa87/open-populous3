//! 12, "The middle of the world" (docs/campaign/the-middle-of-the-world.md): four shamans round one mountain. Each that
//! falls leaves her memory in her circle, and whoever prays there turns it on the next.

use crate::land::{Land, Shore::Beach, Shore::Cliff, bed, crest};
use crate::playtest::{Errand, Player, What::Learn};
use crate::things::{Effect, Prayer};
use crate::{BLUE, Cell, GREEN, Made, RED, Start, YELLOW};
use game_core::building::BuildingKind::{
    AirshipHut, BoatHut, DrumTower, FirewarriorTraining, Hut, SpyTraining, Temple, WarriorTraining,
};
use game_core::landscape::Landscape;
use game_core::spell_book::SpellKind;
use game_core::unit::UnitKind;

const HOME: Cell = (64, 104);
const REDS: Cell = (22, 62);
const YELLOWS: Cell = (64, 22);
const GREENS: Cell = (106, 62);
const VOLCANO: Cell = (64, 63);

pub fn make() -> Made {
    let mut land = Land::sea(0x404);
    land.coast(
        &[
            ((8, 62), Cliff),
            ((14, 46), Beach(2)),
            ((32, 38), Beach(2)),
            ((44, 24), Beach(2)),
            ((52, 10), Cliff),
            ((76, 10), Cliff),
            ((84, 24), Beach(2)),
            ((96, 38), Beach(2)),
            ((114, 46), Beach(2)),
            ((120, 62), Cliff),
            ((114, 78), Beach(2)),
            ((96, 88), Beach(2)),
            ((84, 104), Beach(2)),
            ((76, 118), Cliff),
            ((52, 118), Cliff),
            ((44, 104), Beach(2)),
            ((32, 88), Beach(2)),
            ((14, 78), Beach(2)),
        ],
        140,
    );
    // The mountain: a table with the ruins on it, one ramp to each village; lava at its foot between them.
    land.plateau(
        &[
            (54, 56),
            (59, 52),
            (69, 52),
            (74, 56),
            (74, 69),
            (69, 74),
            (59, 74),
            (54, 69),
        ],
        640,
    );
    land.ramp(&[(64, 88), (64, 72)], 4)
        .ramp(&[(64, 38), (64, 54)], 4)
        .ramp(&[(39, 63), (56, 63)], 4)
        .ramp(&[(89, 63), (72, 63)], 4);
    for (x, z) in [(48, 48), (80, 48), (48, 79), (80, 79)] {
        land.valley(&[bed((x, z), 0, 4), bed((x + 2, z + 1), 0, 4)]);
    }
    land.ridge(&[
        crest((40, 92), 60, 4, 4),
        crest((46, 90), 200, 4, 4),
        crest((52, 92), 60, 4, 4),
    ]);
    land.ridge(&[
        crest((76, 92), 60, 4, 4),
        crest((82, 90), 200, 4, 4),
        crest((88, 90), 60, 4, 4),
    ]);
    for ((x, z), r) in [
        (HOME, 9),
        (REDS, 9),
        (YELLOWS, 8),
        (GREENS, 9),
        (VOLCANO, 4),
    ] {
        land.village((x as i32, z as i32), r);
    }
    land.roughen(60).weather(4);

    let mut made = Made::new(
        Start {
            number: 3022,
            name: "The middle of the world",
            tribes: 4,
            landscape: Landscape::Lava,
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
                SpellKind::Invisibility,
                SpellKind::Swamp,
                SpellKind::Firestorm,
                SpellKind::Earthquake,
                SpellKind::MagicalShield,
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
    made.place("VOLCANO", VOLCANO);
    made.place("REDS", REDS);
    made.place("YELLOWS", YELLOWS);
    made.place("GREENS", GREENS);
    made.place("FIRE", (46, 95));
    made.place("EAST_WAY", (84, 63));
    made.pyramid(VOLCANO, 0, SpellKind::Volcano, 120);
    let mountain = made.effect(Effect::Volcano, (46, 95), (46, 95));
    made.event("FIRE_BELOW", (46, 95), &[mountain]);
    // What each leaves in her circle once she is gone, turned on the next one round.
    let once = Prayer {
        people: 6,
        time: 200,
        gifts: 1,
    };
    for (tribe, circle, effect, on) in [
        (RED, (22, 65), Effect::AngelOfDeath, YELLOWS),
        (GREEN, (106, 65), Effect::Volcano, YELLOWS),
        (YELLOW, (64, 25), Effect::GhostArmy, (64, 30)),
    ] {
        let gift = made.effect(effect, on, on);
        let memory = made.totem(circle, once, &[gift]);
        made.when_gone(tribe, (circle.0 + 1, circle.1), &[memory]);
    }

    made.building(BLUE, Hut { size: 1 }, (55, 103), 3);
    made.building(BLUE, Hut { size: 1 }, (58, 111), 2);
    made.building(BLUE, Hut { size: 1 }, (69, 111), 2);
    made.building(BLUE, Hut { size: 1 }, (74, 104), 1);
    made.building(BLUE, WarriorTraining, (72, 95), 0);
    made.building(BLUE, FirewarriorTraining, (56, 95), 0);
    made.building(BLUE, Temple, (77, 98), 1);
    made.building(BLUE, DrumTower, (60, 90), 0);
    made.building(BLUE, DrumTower, (68, 90), 0);
    made.person(BLUE, UnitKind::Shaman, HOME);
    made.crowd(BLUE, UnitKind::Brave, (64, 106), 16);
    made.crowd(BLUE, UnitKind::Warrior, (64, 96), 8);
    made.crowd(BLUE, UnitKind::Firewarrior, (61, 93), 4);
    made.crowd(BLUE, UnitKind::Preacher, (68, 94), 3);
    made.wild_crowd((36, 82), 8);
    made.wild_crowd((92, 82), 8);
    made.wild_crowd((50, 86), 6);
    made.wild_crowd((78, 86), 6);
    made.wild_crowd((75, 111), 8);
    made.wild_crowd((31, 42), 6);
    made.wild_crowd((18, 78), 6);
    made.wild_crowd((40, 73), 6);
    made.wild_crowd((50, 22), 5);
    made.wild_crowd((82, 24), 4);
    made.wild_crowd((49, 38), 3);
    made.wild_crowd((106, 48), 6);
    made.wild_crowd((88, 50), 6);
    made.wild_crowd((117, 52), 6);

    made.building(RED, Hut { size: 1 }, (13, 62), 3);
    made.building(RED, Hut { size: 1 }, (17, 70), 2);
    made.building(RED, Hut { size: 1 }, (17, 54), 0);
    made.building(RED, WarriorTraining, (31, 61), 3);
    made.building(RED, FirewarriorTraining, (26, 70), 2);
    made.building(RED, DrumTower, (32, 69), 0);
    made.building(RED, Hut { size: 1 }, (22, 75), 0);
    made.building(RED, DrumTower, (36, 62), 0);
    made.building(RED, DrumTower, (36, 56), 0);
    made.building(RED, DrumTower, (28, 75), 0);
    made.person(RED, UnitKind::Shaman, REDS);
    made.crowd(RED, UnitKind::Brave, (22, 60), 15);
    made.crowd(RED, UnitKind::Warrior, (28, 65), 9);
    made.crowd(RED, UnitKind::Firewarrior, (30, 56), 6);

    made.building(YELLOW, Hut { size: 1 }, (56, 21), 3);
    made.building(YELLOW, Hut { size: 1 }, (59, 14), 2);
    made.building(YELLOW, Hut { size: 1 }, (70, 14), 2);
    made.building(YELLOW, Temple, (73, 22), 1);
    made.building(YELLOW, WarriorTraining, (59, 30), 0);
    made.building(YELLOW, DrumTower, (69, 32), 0);
    made.building(YELLOW, Hut { size: 1 }, (54, 26), 0);
    made.building(YELLOW, DrumTower, (64, 37), 0);
    made.building(YELLOW, DrumTower, (54, 32), 0);
    made.building(YELLOW, DrumTower, (74, 33), 0);
    made.person(YELLOW, UnitKind::Shaman, YELLOWS);
    made.crowd(YELLOW, UnitKind::Brave, (64, 20), 15);
    made.crowd(YELLOW, UnitKind::Preacher, (65, 29), 7);
    made.crowd(YELLOW, UnitKind::Warrior, (63, 33), 7);

    made.building(GREEN, Hut { size: 1 }, (114, 62), 1);
    made.building(GREEN, Hut { size: 1 }, (110, 70), 2);
    made.building(GREEN, Hut { size: 1 }, (110, 54), 0);
    made.building(GREEN, WarriorTraining, (97, 61), 1);
    made.building(GREEN, Temple, (101, 70), 2);
    made.building(GREEN, DrumTower, (96, 69), 0);
    made.building(GREEN, Hut { size: 1 }, (106, 75), 0);
    made.building(GREEN, DrumTower, (92, 62), 0);
    made.building(GREEN, DrumTower, (92, 56), 0);
    made.building(GREEN, DrumTower, (91, 68), 0);
    made.person(GREEN, UnitKind::Shaman, GREENS);
    made.crowd(GREEN, UnitKind::Brave, (106, 60), 15);
    made.crowd(GREEN, UnitKind::Warrior, (100, 65), 10);

    made.wood(&[(44, 98), (54, 96), (54, 114), (46, 114)], 7, 1);
    made.wood(&[(76, 104), (86, 102), (82, 116), (72, 118)], 7, 2);
    made.wood(&[(30, 76), (40, 84), (38, 90), (28, 82)], 10, 3);
    made.wood(&[(92, 74), (104, 78), (98, 86), (88, 84)], 10, 4);
    made.wood(&[(14, 42), (36, 40), (36, 52), (14, 52)], 9, 5);
    made.wood(&[(92, 40), (114, 42), (114, 54), (92, 52)], 9, 6);
    made.wood(&[(44, 20), (54, 14), (56, 40), (44, 40)], 8, 7);
    made.wood(&[(74, 12), (88, 26), (84, 42), (72, 40)], 8, 8);
    made.plants(3022, 160);
    let houses = |train| [Hut { size: 1 }, WarriorTraining, DrumTower, train];
    made.script(
        RED,
        include_str!("the_middle_of_the_world.red.txt"),
        &[SpellKind::Blast, SpellKind::Lightning, SpellKind::Firestorm],
        &houses(FirewarriorTraining),
    );
    made.script(
        YELLOW,
        include_str!("the_middle_of_the_world.yellow.txt"),
        &[SpellKind::Blast, SpellKind::Swarm, SpellKind::Hypnotism],
        &houses(Temple),
    );
    made.script(
        GREEN,
        include_str!("the_middle_of_the_world.green.txt"),
        &[
            SpellKind::Blast,
            SpellKind::Swarm,
            SpellKind::Swamp,
            SpellKind::Lightning,
        ],
        &houses(Temple),
    );
    made
}

pub const PLAYER: Player = Player {
    script: "#player",
    assault: 30,
    landing: None,
    errands: &[Errand {
        people: 50,
        fighters: 26,
        what: Learn(VOLCANO),
    }],
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::checks::Checks;

    #[test]
    fn the_mountain_has_a_way_down_to_everyone() {
        let checks = Checks::new(&make().level);
        let cell = |(x, z): Cell| (x as i32, z as i32);
        for to in [HOME, REDS, YELLOWS, GREENS] {
            assert!(checks.walk((64, 58), cell(to)), "{to:?}");
        }
        let huts = checks.room(Hut { size: 1 }, cell(HOME), 14);
        assert!(huts >= 7, "{huts} huts");
    }
}
