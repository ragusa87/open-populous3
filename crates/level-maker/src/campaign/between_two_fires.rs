//! 10, "Between two fires" (docs/campaign/between-two-fires.md): Red and Green fight each other over a field of old stones,
//! and the player's village lies at its south end. The stones give rage to whoever prays there first.

use crate::land::{Land, Shore::Beach, Shore::Cliff, bed, crest};
use crate::playtest::{Errand, Player, What::Learn};
use crate::things::Prayer;
use crate::{BLUE, Cell, GREEN, Made, RED, Start};
use game_core::building::BuildingKind::{
    AirshipHut, BoatHut, DrumTower, FirewarriorTraining, Hut, SpyTraining, Temple, WarriorTraining,
};
use game_core::landscape::Landscape;
use game_core::spell_book::SpellKind;
use game_core::unit::UnitKind;

const HOME: Cell = (64, 98);
const REDS: Cell = (26, 36);
const GREENS: Cell = (102, 36);
const FIRESTORM: Cell = (30, 60);
const EARTHQUAKE: Cell = (98, 60);
const STONES: [Cell; 3] = [(64, 50), (54, 60), (74, 60)];

pub fn make() -> Made {
    let mut land = Land::sea(0x2F);
    land.coast(
        &[
            ((12, 40), Beach(3)),
            ((14, 24), Cliff),
            ((28, 14), Cliff),
            ((46, 20), Beach(3)),
            ((64, 26), Beach(3)),
            ((82, 20), Beach(3)),
            ((100, 14), Cliff),
            ((114, 24), Cliff),
            ((116, 42), Beach(3)),
            ((110, 64), Beach(4)),
            ((98, 80), Beach(3)),
            ((92, 98), Beach(4)),
            ((78, 112), Beach(4)),
            ((50, 112), Beach(4)),
            ((36, 98), Beach(4)),
            ((30, 80), Beach(3)),
            ((18, 64), Beach(4)),
        ],
        130,
    );
    // Shoulders between each village and the field, and the player's gate at its south.
    land.ridge(&[
        crest((44, 28), 80, 4, 4),
        crest((46, 38), 330, 5, 5),
        crest((44, 48), 100, 4, 4),
    ]);
    land.ridge(&[
        crest((84, 28), 80, 4, 4),
        crest((82, 38), 330, 5, 5),
        crest((84, 48), 100, 4, 4),
    ]);
    land.ridge(&[
        crest((36, 80), 100, 4, 5),
        crest((46, 78), 340, 5, 6),
        crest((55, 78), 120, 4, 4),
    ]);
    land.ridge(&[
        crest((73, 78), 120, 4, 4),
        crest((82, 78), 340, 5, 6),
        crest((92, 80), 100, 4, 5),
    ]);
    // The field is worn hollow.
    land.valley(&[
        bed((56, 56), 80, 6),
        bed((64, 57), 70, 7),
        bed((72, 56), 80, 6),
    ]);
    land.village((HOME.0 as i32, HOME.1 as i32), 9)
        .village((REDS.0 as i32, REDS.1 as i32), 9)
        .village((GREENS.0 as i32, GREENS.1 as i32), 9)
        .village((FIRESTORM.0 as i32, FIRESTORM.1 as i32), 3)
        .village((EARTHQUAKE.0 as i32, EARTHQUAKE.1 as i32), 3)
        .roughen(60)
        .weather(6);

    let mut made = Made::new(
        Start {
            number: 3020,
            name: "Between two fires",
            tribes: 4,
            landscape: Landscape::Desert,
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
    made.place("FIRESTORM", FIRESTORM);
    made.place("EARTHQUAKE", EARTHQUAKE);
    made.place("REDS", REDS);
    made.place("GREENS", GREENS);
    made.place("FIELD", (64, 57));
    made.pyramid(FIRESTORM, 2, SpellKind::Firestorm, 90);
    made.pyramid(EARTHQUAKE, 2, SpellKind::Earthquake, 90);
    for cell in STONES {
        let rage = made.one_shot(cell, SpellKind::Bloodlust);
        let prayer = Prayer {
            people: 5,
            time: 200,
            gifts: 3,
        };
        made.totem(cell, prayer, &[rage]);
    }

    made.building(BLUE, Hut { size: 1 }, (55, 97), 3);
    made.building(BLUE, Hut { size: 1 }, (58, 105), 2);
    made.building(BLUE, Hut { size: 1 }, (68, 106), 2);
    made.building(BLUE, WarriorTraining, (73, 97), 1);
    made.building(BLUE, FirewarriorTraining, (55, 88), 0);
    made.building(BLUE, Temple, (74, 88), 0);
    made.building(BLUE, DrumTower, (64, 82), 0);
    made.person(BLUE, UnitKind::Shaman, HOME);
    made.crowd(BLUE, UnitKind::Brave, (64, 101), 14);
    made.crowd(BLUE, UnitKind::Warrior, (64, 88), 6);
    made.crowd(BLUE, UnitKind::Firewarrior, (60, 85), 4);
    made.crowd(BLUE, UnitKind::Preacher, (68, 86), 2);
    made.wild_crowd((46, 92), 7);
    made.wild_crowd((82, 94), 7);
    made.wild_crowd((64, 72), 8);

    for (owner, at, side) in [(RED, REDS, -1i32), (GREEN, GREENS, 1i32)] {
        // Green's village is Red's in a mirror.
        let cell = |dx: i32, dz: i32| ((at.0 as i32 - side * dx) as u8, (at.1 as i32 + dz) as u8);
        let away = if side < 0 { 3 } else { 1 };
        made.building(owner, Hut { size: 1 }, cell(-8, -2), away);
        made.building(owner, Hut { size: 1 }, cell(-5, -8), 2);
        made.building(owner, Hut { size: 1 }, cell(3, -9), 2);
        made.building(owner, WarriorTraining, cell(1, 8), 0);
        for (x, z) in [(-4, 9), (-10, -7)] {
            made.building(owner, Hut { size: 1 }, cell(x, z), 0);
        }
        for (x, z) in [(10, 5), (14, -6), (14, 0), (12, 10)] {
            made.building(owner, DrumTower, cell(x, z), 0);
        }
        made.person(owner, UnitKind::Shaman, at);
        made.crowd(owner, UnitKind::Brave, cell(0, 2), 15);
        made.crowd(owner, UnitKind::Warrior, cell(8, 1), 9);
    }
    made.building(RED, FirewarriorTraining, (17, 40), 3);
    made.building(GREEN, Temple, (111, 40), 1);
    made.crowd(RED, UnitKind::Firewarrior, (32, 42), 7);
    made.crowd(GREEN, UnitKind::Preacher, (96, 42), 7);
    made.crowd(RED, UnitKind::Warrior, (30, 56), 3);
    made.crowd(GREEN, UnitKind::Warrior, (98, 56), 3);
    made.wild_crowd((40, 24), 6);
    made.wild_crowd((88, 24), 6);
    made.wild_crowd((42, 99), 6);
    made.wild_crowd((30, 20), 6);
    made.wild_crowd((98, 20), 6);
    made.wild_crowd((24, 54), 5);
    made.wild_crowd((104, 54), 5);
    made.wild_crowd((43, 53), 6);
    made.wild_crowd((85, 53), 6);

    made.wood(&[(40, 96), (48, 98), (50, 108), (44, 104)], 11, 1);
    made.wood(&[(80, 98), (88, 96), (84, 106), (78, 106)], 11, 2);
    made.wood(&[(34, 18), (46, 18), (48, 36), (38, 40)], 10, 3);
    made.wood(&[(82, 18), (94, 18), (90, 40), (80, 36)], 10, 4);
    made.wood(&[(18, 48), (34, 48), (32, 62), (18, 60)], 9, 5);
    made.wood(&[(94, 48), (110, 48), (110, 60), (96, 62)], 9, 6);
    made.plants(3020, 200);
    made.script(
        RED,
        include_str!("between_two_fires.red.txt"),
        &[SpellKind::Blast, SpellKind::Lightning, SpellKind::Firestorm],
        &[
            Hut { size: 1 },
            WarriorTraining,
            FirewarriorTraining,
            DrumTower,
        ],
    );
    made.script(
        GREEN,
        include_str!("between_two_fires.green.txt"),
        &[SpellKind::Blast, SpellKind::Swarm, SpellKind::Earthquake],
        &[Hut { size: 1 }, WarriorTraining, Temple, DrumTower],
    );
    made
}

pub const PLAYER: Player = Player {
    script: "#player",
    assault: 28,
    landing: None,
    errands: &[
        Errand {
            people: 55,
            fighters: 24,
            what: Learn(FIRESTORM),
        },
        Errand {
            people: 55,
            fighters: 24,
            what: Learn(EARTHQUAKE),
        },
    ],
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::checks::Checks;

    #[test]
    fn the_field_leads_to_all_three() {
        let checks = Checks::new(&make().level);
        let cell = |(x, z): Cell| (x as i32, z as i32);
        for to in [HOME, REDS, GREENS] {
            assert!(checks.walk((64, 57), cell(to)), "{to:?}");
        }
        let huts = checks.room(Hut { size: 1 }, cell(HOME), 14);
        assert!(huts >= 9, "{huts} huts");
    }
}
