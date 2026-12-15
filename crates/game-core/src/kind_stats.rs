//! What each kind of person is made of, in one table (docs/specs/combat.md): life, healing, and later its fighting
//! numbers. Values from rev/README.md, each field saying where.

use crate::time::Every;
use crate::unit::UnitKind;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct KindStats {
    /// Full life (constant.dat values; the wildman's 32 is the exe's own, no constant names it). This compiled-in default
    /// is what `Unit::new`/`Unit::change_owner` themselves still reset health to; the live simulation
    /// corrects it against a real install's own `LIFE_<P>` right after, through `Balance::units`
    /// (`GameMap::spawn`/`with_shamans`/`change_owner`, `balance.rs`) - everywhere else (tests, and every
    /// other field below) still reads this table directly.
    pub life: u16,
    /// Life regained every `HEAL_EVERY` turns, None for those who never heal ("Health and healing" [exe, measured]).
    pub heal: Option<u16>,
    /// A blow's strength at full life (constant.dat values, "Combat"): the default of `Balance::fight_damage`, which
    /// melee reads.
    pub fight_damage: u16,
    /// Who gives way when a melee is full: a lower rank is replaced ("Fight" [exe]).
    pub rank: u8,
    /// Turns per animation frame in a fight: the firewarrior's moves last twice as long ("Combat" [exe, measured]).
    pub pace: u32,
    /// Takes part in fights at all: never a wildman.
    pub fights: bool,
    /// Joins a melee already going on: never a firewarrior ("Fight" [exe]); it still fights when challenged.
    pub joins_melees: bool,
    /// Attacks by throwing fire from afar (`crate::firebolt`): the firewarrior.
    pub throws: bool,
    /// Wear it adds to a building per turn of hacking ("Attacking a building" [exe]).
    pub sabotage: u16,
    /// How far it looks for enemies, cells, with no order, and while working ("Auto-attack" [exe]).
    pub sight: u8,
    pub sight_at_work: u8,
    /// Its rhythm of looking ("Auto-attack" [exe]).
    pub look_every: Every,
    /// Ghost Army (docs/plans/ghost.md): `None` for a kind that can never be copied (Wildman, AngelOfDeath — never
    /// one of a tribe's own followers/shaman anyway). For the rest: `priority` picks among several kinds present at
    /// once (lower wins — shaman > firewarrior > preacher > spy > warrior > brave, traced,
    /// rev/spell-effects.md "Per spell" 9); `count` is how many ghosts are made when this kind wins.
    pub ghost_cast: Option<GhostCast>,
}

/// `KindStats::ghost_cast` (docs/plans/ghost.md): `priority` (lower wins a tie among several kinds present near a
/// Ghost Army cast), `count` (how many ghosts that kind's own cast makes).
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct GhostCast {
    pub priority: u8,
    pub count: u8,
}

const SHAMAN: KindStats = KindStats {
    life: 2000,
    heal: Some(32),
    fight_damage: 60,
    rank: 2,
    pace: 1,
    fights: true,
    joins_melees: true,
    throws: false,
    sabotage: 10,
    sight: 3,
    sight_at_work: 1,
    look_every: Every::new(4),
    ghost_cast: Some(GhostCast {
        priority: 0,
        count: 1,
    }),
};
const BRAVE: KindStats = KindStats {
    life: 1000,
    heal: Some(4),
    fight_damage: 60,
    rank: 1,
    pace: 1,
    fights: true,
    joins_melees: true,
    throws: false,
    sabotage: 7,
    sight: 5,
    sight_at_work: 1,
    look_every: Every::new(4),
    ghost_cast: Some(GhostCast {
        priority: 2,
        count: 6,
    }),
};
const WARRIOR: KindStats = KindStats {
    life: 1800,
    heal: Some(6),
    fight_damage: 360,
    rank: 2,
    pace: 1,
    fights: true,
    joins_melees: true,
    throws: false,
    sabotage: 12,
    sight: 5,
    sight_at_work: 1,
    look_every: Every::new(4),
    ghost_cast: Some(GhostCast {
        priority: 1,
        count: 3,
    }),
};
const PREACHER: KindStats = KindStats {
    life: 1100,
    heal: Some(4),
    fight_damage: 60,
    rank: 1,
    pace: 1,
    fights: true,
    joins_melees: true,
    throws: false,
    sabotage: 7,
    sight: 3,
    sight_at_work: 1,
    look_every: Every::new(2),
    ghost_cast: Some(GhostCast {
        priority: 1,
        count: 3,
    }),
};
const SPY: KindStats = KindStats {
    life: 600,
    heal: Some(4),
    fight_damage: 60,
    rank: 1,
    pace: 1,
    fights: true,
    joins_melees: true,
    throws: false,
    sabotage: 7,
    sight: 0,
    sight_at_work: 0,
    look_every: Every::new(4),
    ghost_cast: Some(GhostCast {
        priority: 1,
        count: 3,
    }),
};
const FIREWARRIOR: KindStats = KindStats {
    life: 700,
    heal: Some(6),
    fight_damage: 60,
    rank: 3,
    pace: 2,
    fights: true,
    joins_melees: false,
    throws: true,
    sabotage: 16,
    sight: 11,
    sight_at_work: 5,
    look_every: Every::new(4),
    ghost_cast: Some(GhostCast {
        priority: 1,
        count: 3,
    }),
};
const WILDMAN: KindStats = KindStats {
    life: 32,
    heal: None,
    fight_damage: 0,
    rank: 0,
    pace: 1,
    fights: false,
    joins_melees: false,
    throws: false,
    sabotage: 0,
    sight: 0,
    sight_at_work: 0,
    look_every: Every::new(4),
    ghost_cast: None,
};
/// `LIFE_AOD` (10 000, exe-confirmed). Never heals (docs/todo/combat.md "Health"), never fights the ordinary way (its own
/// grab/carry/release and angel-vs-angel exchange run entirely through `GameMap::tend_angels_of_death`, bypassing
/// `attack`/`melee` — `fights: false` here, together with it never being `UnitKind::Wildman`, is what already
/// keeps it out of `attack::may_attack`'s target list and spotting's own auto-attack scan, with no extra
/// exclusion needed there) — not traced either way, a deliberate simplification over threading a new exception
/// through the ordinary combat path for one kind.
const ANGEL_OF_DEATH: KindStats = KindStats {
    life: 10_000,
    heal: None,
    fight_damage: 0,
    rank: 0,
    pace: 1,
    fights: false,
    joins_melees: false,
    throws: false,
    sabotage: 0,
    sight: 0,
    sight_at_work: 0,
    look_every: Every::new(4),
    ghost_cast: None,
};

impl UnitKind {
    pub const fn stats(self) -> &'static KindStats {
        match self {
            UnitKind::Shaman => &SHAMAN,
            UnitKind::Brave => &BRAVE,
            UnitKind::Warrior => &WARRIOR,
            UnitKind::Preacher => &PREACHER,
            UnitKind::Spy => &SPY,
            UnitKind::Firewarrior => &FIREWARRIOR,
            UnitKind::Wildman => &WILDMAN,
            UnitKind::AngelOfDeath => &ANGEL_OF_DEATH,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fighting_numbers() {
        let rows: Vec<_> = UnitKind::ALL
            .iter()
            .map(|k| {
                (
                    k.stats().fight_damage,
                    k.stats().rank,
                    k.stats().pace,
                    k.stats().fights,
                    k.stats().joins_melees,
                )
            })
            .collect();
        assert_eq!(
            rows,
            [
                (60, 2, 1, true, true),
                (60, 1, 1, true, true),
                (360, 2, 1, true, true),
                (60, 1, 1, true, true),
                (60, 1, 1, true, true),
                (60, 3, 2, true, false),
                (0, 0, 1, false, false)
            ]
        );
    }

    #[test]
    fn wear_dealt_to_buildings() {
        assert_eq!(
            UnitKind::ALL.map(|k| k.stats().sabotage),
            [10, 7, 12, 7, 7, 16, 0]
        );
    }

    #[test]
    fn how_far_each_looks() {
        assert_eq!(
            UnitKind::ALL.map(|k| (
                k.stats().sight,
                k.stats().sight_at_work,
                k.stats().look_every.period()
            )),
            [
                (3, 1, 4),
                (5, 1, 4),
                (5, 1, 4),
                (3, 1, 2),
                (0, 0, 4),
                (11, 5, 4),
                (0, 0, 4)
            ]
        );
    }

    #[test]
    fn ghost_army_priority_and_count_per_kind() {
        let rows: Vec<_> = UnitKind::ALL.iter().map(|k| k.stats().ghost_cast).collect();
        assert_eq!(
            rows,
            [
                Some(GhostCast {
                    priority: 0,
                    count: 1
                }), // Shaman
                Some(GhostCast {
                    priority: 2,
                    count: 6
                }), // Brave
                Some(GhostCast {
                    priority: 1,
                    count: 3
                }), // Warrior
                Some(GhostCast {
                    priority: 1,
                    count: 3
                }), // Preacher
                Some(GhostCast {
                    priority: 1,
                    count: 3
                }), // Spy
                Some(GhostCast {
                    priority: 1,
                    count: 3
                }), // Firewarrior
                None, // Wildman
            ]
        );
    }

    #[test]
    fn the_table_as_traced() {
        let rows: Vec<_> = UnitKind::ALL
            .iter()
            .map(|k| (k.name(), k.stats().life, k.stats().heal))
            .collect();
        assert_eq!(
            rows,
            [
                ("Shaman", 2000, Some(32)),
                ("Brave", 1000, Some(4)),
                ("Warrior", 1800, Some(6)),
                ("Preacher", 1100, Some(4)),
                ("Spy", 600, Some(4)),
                ("Firewarrior", 700, Some(6)),
                ("Wildman", 32, None),
            ]
        );
    }
}
