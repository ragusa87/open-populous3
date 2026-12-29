//! 1, "First fires" (docs/campaign/first-fires.md): alone, no spell, no enemy. A flat ring for two or three huts, then a
//! valley one opens hut by hut, wild people along it and a pyramid on a hill halfway. Won at 30 people.

use crate::land::{Land, Shore::Beach, Shore::Cliff, bed, crest};
use crate::playtest::{Errand, Player, What::Learn};
use crate::{BLUE, Cell, Made, RED, Start};
use game_core::building::BuildingKind;
use game_core::landscape::Landscape;
use game_core::spell_book::SpellKind;
use game_core::unit::UnitKind;

const HOME: Cell = (38, 66);
const PYRAMID: Cell = (57, 49);

pub fn make() -> Made {
    let mut land = Land::sea(0xF1);
    land.coast(
        &[
            ((26, 66), Beach(4)),
            ((30, 54), Beach(3)),
            ((40, 45), Cliff),
            ((52, 39), Cliff),
            ((66, 40), Cliff),
            ((80, 44), Beach(3)),
            ((94, 50), Beach(4)),
            ((101, 61), Beach(4)),
            ((95, 74), Beach(4)),
            ((82, 82), Beach(3)),
            ((66, 85), Cliff),
            ((50, 83), Cliff),
            ((36, 80), Beach(3)),
            ((28, 75), Beach(4)),
        ],
        120,
    );
    // The valley's two sides, and the pyramid's hill on the north one.
    land.ridge(&[
        crest((36, 54), 120, 4, 6),
        crest((46, 50), 260, 5, 6),
        crest((66, 47), 300, 5, 7),
        crest((80, 50), 140, 5, 6),
    ]);
    land.ridge(&[
        crest((40, 77), 100, 5, 4),
        crest((54, 77), 330, 7, 5),
        crest((70, 77), 280, 7, 5),
        crest((84, 74), 80, 5, 5),
    ]);
    // A brook down to a pond where the valley is widest.
    land.valley(&[
        bed((64, 54), 100, 3),
        bed((70, 61), 70, 3),
        bed((77, 66), 0, 5),
        bed((80, 67), 0, 4),
    ]);
    land.village((HOME.0 as i32, HOME.1 as i32), 5)
        .village((PYRAMID.0 as i32, PYRAMID.1 as i32), 3)
        .village((54, 65), 4)
        .village((66, 67), 4)
        .village((88, 60), 5)
        .ramp(&[(53, 62), (56, 57), (57, 52)], 4)
        .roughen(70)
        .weather(6);

    let mut made = Made::new(
        Start {
            number: 3011,
            name: "First fires",
            // No second tribe on the map: its script only tells the story.
            tribes: 2,
            landscape: Landscape::Meadow,
            home: HOME,
            spells: &[],
            buildings: &[BuildingKind::Hut { size: 1 }],
        },
        land,
    );
    made.place("PYRAMID", PYRAMID);
    made.person(BLUE, UnitKind::Shaman, HOME);
    // The first four stand in her circle: she wakes among them, and they follow her.
    made.wild(&[(37, 65), (39, 65), (37, 67), (39, 67)]);
    made.wild(&[(50, 62), (52, 64), (51, 67), (54, 69), (49, 66)]);
    made.wild(&[(64, 63), (66, 65), (63, 67), (67, 69), (69, 66)]);
    made.wild(&[(84, 57), (86, 60), (88, 63), (90, 58), (83, 62), (91, 62)]);
    made.wild(&[(32, 72), (34, 74), (31, 69)]);
    made.pyramid(PYRAMID, 2, SpellKind::Convert, 60);

    made.wood(&[(28, 58), (36, 57), (44, 60), (32, 62)], 7, 1);
    made.wood(&[(44, 70), (60, 71), (72, 72), (58, 76), (46, 75)], 16, 2);
    made.wood(&[(62, 52), (76, 52), (80, 58), (70, 58)], 12, 3);
    made.wood(&[(82, 66), (96, 66), (92, 74), (82, 76)], 10, 4);
    made.plants(3011, 260);
    made.script(RED, include_str!("first_fires.story.txt"), &[], &[]);
    made
}

pub const PLAYER: Player = Player {
    script: include_str!("first_fires.player.txt"),
    assault: 0,
    landing: None,
    errands: &[Errand {
        people: 1,
        fighters: 0,
        what: Learn(PYRAMID),
    }],
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::checks::Checks;
    use crate::playtest::{Game, MINUTE};
    use game_core::tribes::TribeId;

    #[test]
    fn the_valley_opens_from_the_circle_and_everyone_wild_is_reached() {
        let checks = Checks::new(&make().level);
        let home = (HOME.0 as i32, HOME.1 as i32);
        for to in [(56, 53), (52, 64), (66, 66), (86, 60), (32, 72)] {
            assert!(checks.walk(home, to), "{to:?}");
        }
        let huts = |at, r| checks.room(BuildingKind::Hut { size: 1 }, at, r);
        assert!((2..=6).contains(&huts(home, 6)), "{}", huts(home, 6));
        assert!(huts((54, 65), 8) >= 4 && huts((86, 60), 9) >= 5);
    }

    #[test]
    fn it_is_won_at_thirty_people_and_not_by_waiting() {
        let made = make();
        assert!(Game::new(&made, 1, None).play(5 * MINUTE).is_none());
        let end = Game::new(&made, 1, Some(PLAYER)).play(25 * MINUTE);
        assert_eq!(end.map(|o| o.winner), Some(Some(TribeId::Blue)));
    }
}
