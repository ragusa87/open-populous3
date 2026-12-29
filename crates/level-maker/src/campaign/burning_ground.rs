//! 5, "Burning ground" (docs/campaign/burning-ground.md): cracked land that shakes from its pits until someone fills
//! them. Red watches from her side of the rift with one bolt of lightning at a time.

use crate::land::{Land, Shore::Beach, Shore::Cliff, bed, crest};
use crate::playtest::{Errand, Player, What};
use crate::things::{Effect, Prayer};
use crate::{BLUE, Cell, Made, RED, Start};
use game_core::building::BuildingKind::{DrumTower, Hut, Temple, WarriorTraining};
use game_core::landscape::Landscape;
use game_core::spell_book::SpellKind;
use game_core::unit::UnitKind;

const HOME: Cell = (38, 88);
const VILLAGE: Cell = (90, 34);
const FLATTEN: Cell = (62, 92);
const LIGHTNING: Cell = (44, 48);
/// The pits, in the order they shake.
pub const PITS: [Cell; 6] = [(50, 80), (30, 74), (56, 98), (52, 64), (74, 82), (80, 52)];
/// The ground round them is 130 high; one under `scripts` 70 is open.
const PIT_FLOOR: i32 = 24;

pub fn make() -> Made {
    let mut land = Land::sea(0xB0);
    land.coast(
        &[
            ((18, 88), Beach(2)),
            ((20, 70), Cliff),
            ((28, 54), Cliff),
            ((36, 38), Beach(2)),
            ((52, 28), Cliff),
            ((70, 20), Cliff),
            ((92, 16), Cliff),
            ((108, 28), Beach(2)),
            ((112, 48), Cliff),
            ((106, 68), Cliff),
            ((98, 86), Beach(2)),
            ((82, 102), Beach(2)),
            ((60, 110), Cliff),
            ((36, 106), Beach(2)),
            ((22, 100), Beach(2)),
        ],
        130,
    );
    // The rift, two ways left over it: one in the middle, one by the north-west ruins.
    land.valley(&[
        bed((66, 20), 0, 4),
        bed((66, 32), 0, 4),
        bed((68, 40), 0, 4),
    ]);
    land.valley(&[
        bed((74, 62), 0, 4),
        bed((86, 68), 0, 5),
        bed((100, 72), 0, 5),
        bed((108, 72), 0, 5),
    ]);
    land.ridge(&[
        crest((78, 24), 100, 4, 5),
        crest((90, 23), 320, 5, 6),
        crest((102, 28), 150, 5, 5),
    ]);
    land.ridge(&[
        crest((26, 62), 80, 4, 4),
        crest((36, 60), 260, 5, 6),
        crest((44, 66), 60, 4, 4),
    ]);
    land.ridge(&[
        crest((84, 84), 60, 4, 5),
        crest((90, 80), 220, 5, 5),
        crest((94, 76), 60, 4, 4),
    ]);
    land.village((HOME.0 as i32, HOME.1 as i32), 8)
        .village((VILLAGE.0 as i32, VILLAGE.1 as i32), 8)
        .village((FLATTEN.0 as i32, FLATTEN.1 as i32), 3)
        .village((LIGHTNING.0 as i32, LIGHTNING.1 as i32), 4)
        .roughen(70)
        .weather(6);
    for (x, z) in PITS.map(|(x, z)| (x as i32, z as i32)) {
        land.village((x, z), 3);
        land.valley(&[bed((x, z), PIT_FLOOR, 3), bed((x + 1, z), PIT_FLOOR, 3)]);
    }

    let mut made = Made::new(
        Start {
            number: 3015,
            name: "Burning ground",
            tribes: 2,
            landscape: Landscape::Lava,
            home: HOME,
            spells: &[
                SpellKind::Convert,
                SpellKind::Blast,
                SpellKind::LandBridge,
                SpellKind::Swarm,
            ],
            buildings: &[Hut { size: 1 }, WarriorTraining, DrumTower, Temple],
        },
        land,
    );
    made.place("FLATTEN", FLATTEN);
    made.place("LIGHTNING", LIGHTNING);
    made.place("BASE", VILLAGE);
    made.place("RIFT", (70, 50));
    for (i, &pit) in PITS.iter().enumerate() {
        let quake = made.effect(Effect::Earthquake, pit, pit);
        made.event(&format!("PIT{}", i + 1), pit, &[quake]);
    }
    let smokes = PITS.map(|pit| made.effect(Effect::Smoke, pit, pit));
    made.event("SMOKES", (48, 97), &smokes);
    made.pyramid(FLATTEN, 1, SpellKind::Flatten, 70);
    made.pyramid(LIGHTNING, 3, SpellKind::Lightning, 90);
    let once = |people| Prayer {
        people,
        time: 150,
        gifts: 1,
    };
    for cell in [(26, 82), (74, 94)] {
        let shield = made.one_shot(cell, SpellKind::MagicalShield);
        made.totem(cell, once(4), &[shield]);
    }
    // Under the rock until Flatten is known.
    let mana = made.mana((46, 98), 300_000);
    let hidden = made.totem((46, 98), once(6), &[mana]);
    made.event("HIDDEN", (47, 97), &[hidden]);

    made.building(BLUE, Hut { size: 1 }, (30, 89), 3);
    made.building(BLUE, Hut { size: 1 }, (33, 96), 2);
    made.building(BLUE, WarriorTraining, (45, 91), 1);
    made.building(BLUE, Temple, (37, 80), 0);
    made.building(BLUE, DrumTower, (45, 82), 0);
    made.person(BLUE, UnitKind::Shaman, HOME);
    made.crowd(BLUE, UnitKind::Brave, (38, 91), 10);
    made.crowd(BLUE, UnitKind::Warrior, (43, 85), 3);
    made.crowd(BLUE, UnitKind::Preacher, (41, 86), 1);
    made.wild_crowd((24, 92), 5);
    made.wild_crowd((54, 88), 6);
    made.wild_crowd((68, 98), 6);
    made.wild_crowd((38, 70), 5);
    made.wild_crowd((60, 74), 6);

    made.building(RED, Hut { size: 1 }, (82, 34), 3);
    made.building(RED, Hut { size: 1 }, (98, 35), 1);
    made.building(RED, Hut { size: 1 }, (100, 42), 1);
    made.building(RED, WarriorTraining, (90, 43), 0);
    made.building(RED, DrumTower, (80, 43), 1);
    made.person(RED, UnitKind::Shaman, VILLAGE);
    made.crowd(RED, UnitKind::Brave, (90, 37), 11);
    made.crowd(RED, UnitKind::Warrior, (85, 40), 5);
    made.wild_crowd((104, 50), 5);
    made.wild_crowd((20, 70), 4);
    made.wild_crowd((81, 25), 5);
    made.wild_crowd((99, 25), 5);
    made.wild_crowd((75, 34), 4);

    made.wood(&[(22, 76), (28, 78), (24, 96), (20, 94)], 8, 1);
    made.wood(&[(40, 100), (54, 104), (50, 108), (38, 104)], 10, 2);
    made.wood(&[(56, 68), (68, 70), (68, 84), (58, 82)], 11, 3);
    made.wood(&[(76, 26), (82, 26), (78, 40), (75, 38)], 7, 4);
    made.wood(&[(96, 46), (108, 40), (108, 54), (98, 58)], 12, 5);
    made.plants(3015, 160);
    made.script(
        RED,
        include_str!("burning_ground.red.txt"),
        &[SpellKind::Blast, SpellKind::Lightning],
        &[Hut { size: 1 }, WarriorTraining, DrumTower],
    );
    made
}

pub const PLAYER: Player = Player {
    script: "#player",
    assault: 22,
    landing: None,
    errands: &[
        Errand {
            people: 24,
            fighters: 4,
            what: What::Learn(FLATTEN),
        },
        Errand {
            people: 40,
            fighters: 12,
            what: What::Learn(LIGHTNING),
        },
    ],
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::checks::Checks;
    use crate::playtest::Game;

    #[test]
    fn the_rift_is_crossed_on_foot_in_the_middle() {
        let checks = Checks::new(&make().level);
        let cell = |(x, z): Cell| (x as i32, z as i32);
        assert!(checks.walk(cell(HOME), cell(VILLAGE)));
        assert!(checks.walk(cell(HOME), (46, 51)));
        let huts = checks.room(Hut { size: 1 }, cell(HOME), 14);
        assert!(huts >= 9, "{huts} huts");
    }

    #[test]
    fn every_pit_smokes_from_the_start_until_it_is_filled() {
        let mut game = Game::new(&make(), 1, None);
        game.play(64);
        assert_eq!(game.map.ground_smokes.len(), PITS.len());
        let (x, z) = PITS[2];
        for (dx, dz) in (-1..=1).flat_map(|dx| (-1..=1).map(move |dz| (dx, dz))) {
            game.map.terrain.set(x as i32 + dx, z as i32 + dz, 130);
        }
        game.play(64);
        let smoking = |cell: Cell| {
            let on = |s: &game_core::ground_smoke::GroundSmoke| {
                (s.at.0 / 512, s.at.1 / 512) == (cell.0 as u16, cell.1 as u16)
            };
            game.map.ground_smokes.iter().any(|(_, s)| on(s))
        };
        assert_eq!(PITS.map(smoking), [true, true, false, true, true, true]);
    }

    #[test]
    fn every_pit_is_open_on_solid_ground() {
        let map = Game::new(&make(), 1, None).map;
        for (x, z) in PITS.map(|(x, z)| (x as i32, z as i32)) {
            assert!((1..70).contains(&map.terrain.get(x, z)), "{x},{z} open");
            assert!(
                map.terrain.get(x - 5, z) > 90,
                "{x},{z}: ground to level it from"
            );
        }
    }
}
