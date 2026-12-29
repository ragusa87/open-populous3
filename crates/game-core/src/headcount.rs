//! A tribe's people counted by what they do and by kind (the Stats tab, docs/specs/ui-and-editor.md,
//! and the computer players), which unit a pick adds next, the tribe's housing (its population against
//! the room its huts give, docs/specs/huts-and-training.md rule 4), and its mana income (rule 7).

use crate::building::{BuildingKind, Stage};
use crate::mana::Mana;
use crate::map::GameMap;
use crate::tribes::TribeId;
use crate::unit::{Action, Unit, UnitId, UnitKind};

/// What a unit is doing, as the Stats tab rows group it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum State {
    Idle,
    Housed,
    Working,
    InBoat,
    InBalloon,
}

impl State {
    pub const ALL: [State; 5] = [
        State::Idle,
        State::Housed,
        State::Working,
        State::InBoat,
        State::InBalloon,
    ];

    fn index(self) -> usize {
        State::ALL.iter().position(|&s| s == self).unwrap_or(0)
    }
}

/// The counted kinds, in column order (not the shaman, not wildmen).
pub const KINDS: [UnitKind; 5] = [
    UnitKind::Brave,
    UnitKind::Warrior,
    UnitKind::Firewarrior,
    UnitKind::Preacher,
    UnitKind::Spy,
];

fn kind_index(kind: UnitKind) -> Option<usize> {
    KINDS.iter().position(|&k| k == kind)
}

/// Units per kind, in `KINDS` order.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Counts(pub [u16; 5]);

impl Counts {
    pub fn get(&self, kind: UnitKind) -> u16 {
        kind_index(kind).map_or(0, |k| self.0[k])
    }

    pub fn total(&self) -> u16 {
        self.0.iter().sum()
    }

    fn add(&mut self, kind: UnitKind) {
        if let Some(k) = kind_index(kind) {
            self.0[k] += 1;
        }
    }
}

/// A tribe's units per `State` and kind.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Headcount {
    rows: [Counts; 5],
}

impl Headcount {
    pub fn row(&self, state: State) -> &Counts {
        &self.rows[state.index()]
    }

    pub fn get(&self, state: State, kind: UnitKind) -> u16 {
        self.row(state).get(kind)
    }

    /// Every counted follower of the tribe, whatever it does.
    pub fn total(&self) -> u16 {
        self.rows.iter().map(Counts::total).sum()
    }
}

/// Room per hut size 1..=3 (`MAX_POP_VALUE__HUT_1..3`).
pub const SUPPLY: [u16; 3] = [3, 5, 7];
/// A tribe never has room for more, whatever its huts.
pub const MAX_POPULATION: u16 = 200;
/// A flat per-tribe base added on top of the huts' own supply, even with no huts at all
/// (rev/buildings.md "Huts: breeding and growth": `load_level` writes `tribe+0x921 = 6` for every
/// tribe unconditionally, not a `constant.dat` entry).
pub const BASE_POPULATION: u16 = 6;

/// A tribe's population and its built huts per size.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Housing {
    pub huts: [u16; 3],
    pub population: u16,
}

impl Housing {
    /// The room the huts give plus `BASE_POPULATION`, at most `MAX_POPULATION`.
    pub fn room(&self) -> u16 {
        (BASE_POPULATION
            + self
                .huts
                .iter()
                .zip(SUPPLY)
                .map(|(&n, s)| n * s)
                .sum::<u16>())
        .min(MAX_POPULATION)
    }

    /// No room left: breeding stops.
    pub fn full(&self) -> bool {
        self.population >= self.room()
    }
}

/// What `unit` is doing, None for those not counted: the dead, the shaman, wildmen, a Ghost Army copy
/// (docs/plans/ghost.md: never reaches the headcount increment, the population cap or the per-type count).
pub fn state_of(map: &GameMap, unit: &Unit) -> Option<State> {
    if !unit.is_alive() || unit.statuses.ghost || kind_index(unit.kind).is_none() {
        return None;
    }
    if let Some(v) = unit.aboard.and_then(|v| map.vehicle(v)) {
        return Some(match v.kind {
            crate::vehicle::VehicleKind::Boat => State::InBoat,
            crate::vehicle::VehicleKind::Balloon => State::InBalloon,
        });
    }
    let leaving = matches!(
        unit.action,
        Action::Walking { .. }
            | Action::Stranded { .. }
            | Action::Panicking { .. }
            | Action::OnFire { .. }
    );
    if let Some(inside) = unit.inside.filter(|_| !leaving) {
        let hut = map.building(inside.building).is_some_and(|b| {
            matches!(b.kind, BuildingKind::Hut { .. }) && b.stage() == Stage::Built
        });
        return Some(if hut { State::Housed } else { State::Working });
    }
    let working = match unit.action {
        Action::Chopping { .. }
        | Action::PickingUpWood { .. }
        | Action::Holding { .. }
        | Action::Flattening { .. }
        | Action::Building { .. }
        | Action::Entering { .. }
        | Action::Hammering
        | Action::Worshipping { .. }
        | Action::AroundFire { .. }
        | Action::Attacking { .. }
        | Action::Challenge { .. }
        | Action::Melee { .. }
        | Action::Hacking { .. }
        | Action::BreakingIn { .. }
        | Action::Arson { .. }
        | Action::TreeArson { .. }
        | Action::Throwing { .. }
        | Action::Preaching(_)
        | Action::Queuing { .. }
        | Action::Grazing { .. } => true,
        // `Action::BuildingSite` is the shaman's own: `kind_index` already returned None for her above.
        Action::Idle
        | Action::Listening { .. }
        | Action::Walking { .. }
        | Action::Scattering { .. }
        | Action::Stranded { .. }
        | Action::Casting { .. }
        | Action::Landing
        | Action::Boarding { .. }
        | Action::Alighting { .. }
        | Action::Drowning { .. }
        | Action::Tumbling
        | Action::Imprisoned { .. }
        | Action::Freed { .. }
        | Action::Panicking { .. }
        | Action::OnFire { .. }
        | Action::Dying { .. }
        | Action::Dead { .. }
        | Action::BuildingSite(_)
        | Action::Spirit { .. }
        | Action::Guarding { .. } => false,
        // Never reached for an Angel of Death itself (`kind_index` already returns None for it above); a grabbed
        // victim isn't working either.
        Action::Hunting
        | Action::Closing { .. }
        | Action::Carrying { .. }
        | Action::Grabbed { .. }
        | Action::Whirled { .. } => false,
        #[cfg(test)]
        Action::Gathered { .. } => true,
    };
    Some(if working || unit.busy() {
        State::Working
    } else {
        State::Idle
    })
}

/// The row of the original's Followers page `unit` counts in (rev/ui.md "Followers page"), None for no row: unlike
/// `state_of`, someone walking on an order is busy, and people guarding a camp fire, dying, drowning or flung about
/// are nowhere. Those aboard count by vehicle.
pub fn page_row(map: &GameMap, unit: &Unit) -> Option<State> {
    let state = state_of(map, unit)?;
    if unit.aboard.is_some() || unit.inside.is_some() {
        return Some(state);
    }
    match unit.action {
        Action::Guarding { .. }
        | Action::AroundFire { .. }
        | Action::Drowning { .. }
        | Action::Dying { .. }
        | Action::Dead { .. }
        | Action::Spirit { .. }
        | Action::Tumbling => None,
        Action::Walking { .. }
        | Action::Boarding { .. }
        | Action::Alighting { .. }
        | Action::Melee { .. }
        | Action::OnFire { .. }
        | Action::Grabbed { .. } => Some(State::Working),
        _ => Some(state),
    }
}

/// The kinds among the living units `ids` (the selection; an AI's group), unknown ids ignored.
pub fn kinds_of(map: &GameMap, ids: &[UnitId]) -> Counts {
    let mut counts = Counts::default();
    for u in map
        .units
        .iter()
        .filter(|u| u.is_alive() && ids.contains(&u.id))
    {
        counts.add(u.kind);
    }
    counts
}

impl GameMap {
    pub fn headcount(&self, tribe: TribeId) -> Headcount {
        let mut count = Headcount::default();
        for u in self.units.iter().filter(|u| u.owner == tribe) {
            if let Some(state) = state_of(self, u) {
                count.rows[state.index()].add(u.kind);
            }
        }
        count
    }

    /// The tribe's units doing `state`, of `kind` (any counted kind when None), in id order.
    pub fn units_in(
        &self,
        tribe: TribeId,
        state: State,
        kind: Option<UnitKind>,
    ) -> impl Iterator<Item = &Unit> {
        let mut units: Vec<&Unit> = self
            .units
            .iter()
            .filter(|u| {
                u.owner == tribe
                    && kind.is_none_or(|k| u.kind == k)
                    && state_of(self, u) == Some(state)
            })
            .collect();
        units.sort_by_key(|u| u.id);
        units.into_iter()
    }

    /// The unit a pick adds (rev/ui.md "Followers panel icons" [exe]): of the tribe's followers doing
    /// `state` not in `taken`, of `kind` or of any (never the shaman), the one nearest the camera's cell `near`
    /// across the map's edge, the lowest id on a tie.
    pub fn next_unit(
        &self,
        tribe: TribeId,
        state: State,
        kind: Option<UnitKind>,
        taken: &[UnitId],
        near: (i32, i32),
    ) -> Option<UnitId> {
        let size = self.terrain.size() as i32;
        let d = |a: i32, b: i32| {
            let d = (a - b).rem_euclid(size);
            d.min(size - d) as i64
        };
        self.units_in(tribe, state, kind)
            .filter(|u| KINDS.contains(&u.kind) && !taken.contains(&u.id))
            .min_by_key(|u| {
                let c = u.cell();
                (d(c.0, near.0).pow(2) + d(c.1, near.1).pow(2), u.id)
            })
            .map(|u| u.id)
    }

    /// The tribe's population (living units but the shaman, wildmen and any Ghost Army copy) and its built huts
    /// per size.
    pub fn housing(&self, tribe: TribeId) -> Housing {
        let population = self
            .units
            .iter()
            .filter(|u| {
                u.owner == tribe
                    && u.is_alive()
                    && !u.statuses.ghost
                    && kind_index(u.kind).is_some()
            })
            .count() as u16;
        let mut housing = Housing {
            huts: [0; 3],
            population,
        };
        for b in self
            .buildings
            .iter()
            .filter(|b| b.owner == tribe && b.stage() == Stage::Built)
        {
            if let BuildingKind::Hut { size } = b.kind {
                housing.huts[size.clamp(1, 3) as usize - 1] += 1;
            }
        }
        housing
    }

    /// The tribe's mana income this turn (huts-and-training.md rule 7, rev/economy.md "Income"): busy
    /// or idle followers (`mana_rate`) plus the shaman, always at her own flat rate, scaled by
    /// `HUMAN_MANA_ADJUST` (×1.25 default) — every tribe is treated as human until AI tribes exist (training.rs's
    /// `train_cost` has the same gap: "the computer players' 1000 once tribes have a controller"). A Ghost Army
    /// copy contributes nothing, a ghost shaman included (docs/plans/ghost.md: strongly implied, not
    /// independently traced at the income computation itself).
    pub fn mana_income(&self, tribe: TribeId) -> Mana {
        let income = &self.balance.income;
        let sum: u32 = self
            .units
            .iter()
            .filter(|u| u.owner == tribe && u.is_alive())
            .map(|u| match u.kind {
                _ if u.statuses.ghost => 0,
                UnitKind::Wildman | UnitKind::AngelOfDeath => 0,
                UnitKind::Shaman => mana_rate(income, UnitKind::Shaman, true),
                _ => mana_rate(
                    income,
                    u.kind,
                    matches!(
                        state_of(self, u),
                        Some(State::Housed) | Some(State::Working)
                    ),
                ),
            })
            .sum();
        let (num, den) = match self.tribes.controller(tribe) {
            crate::tribes::Controller::Human => (income.human_adjust_num, income.human_adjust_den),
            crate::tribes::Controller::Computer => {
                (income.computer_adjust_num, income.computer_adjust_den)
            }
        };
        Mana(sum * num / den)
    }
}

/// Mana per busy/idle person (`MANA_BUSY_BRAVES`/`MANA_IDLE_BRAVES`, `MANA_BUSY_SPECIALS`/`MANA_IDLE_SPECIALS`,
/// `MANA_F_SHAMEN`; huts-and-training.md rule 7): the shaman's own `busy` is always `true`, she gives the same
/// either way.
fn mana_rate(income: &crate::balance::Income, kind: UnitKind, busy: bool) -> u32 {
    match kind {
        UnitKind::Brave => {
            if busy {
                income.brave_busy
            } else {
                income.brave_idle
            }
        }
        UnitKind::Warrior | UnitKind::Spy | UnitKind::Firewarrior | UnitKind::Preacher => {
            if busy {
                income.specialist_busy
            } else {
                income.specialist_idle
            }
        }
        UnitKind::Shaman => income.shaman,
        UnitKind::Wildman | UnitKind::AngelOfDeath => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::building::{Building, BuildingId};
    use crate::totem::{Totem, TotemKind};
    use crate::unit::Inside;

    fn empty() -> GameMap {
        let mut map = GameMap::sandbox_units();
        map.units.clear();
        map.buildings.clear();
        map.totems.clear();
        map
    }

    fn add(map: &mut GameMap, owner: TribeId, kind: UnitKind) -> usize {
        map.spawn(owner, kind, (64 * 512, 64 * 512));
        map.units.len() - 1
    }

    fn hut(map: &mut GameMap, owner: TribeId, size: u8, at: u16) -> BuildingId {
        map.add_building(Building::new(BuildingKind::Hut { size }, owner, at, at, 0))
    }

    #[test]
    fn an_empty_tribe_counts_nothing() {
        let map = empty();
        assert_eq!(map.headcount(TribeId::Blue), Headcount::default());
        assert_eq!(map.housing(TribeId::Blue), Housing::default());
    }

    #[test]
    fn the_shaman_wildmen_the_dead_and_other_tribes_are_not_counted() {
        let mut map = empty();
        add(&mut map, TribeId::Blue, UnitKind::Shaman);
        add(&mut map, TribeId::Blue, UnitKind::Wildman);
        let dead = add(&mut map, TribeId::Blue, UnitKind::Brave);
        map.units[dead].action = Action::Dying {
            left: crate::time::Countdown::new(crate::time::Ticks::new(3)),
            fell: false,
        };
        add(&mut map, TribeId::Red, UnitKind::Warrior);
        assert_eq!(map.headcount(TribeId::Blue), Headcount::default());
        assert_eq!(map.housing(TribeId::Blue).population, 0);
        assert_eq!(
            map.headcount(TribeId::Red)
                .get(State::Idle, UnitKind::Warrior),
            1
        );
        assert_eq!(
            (
                map.headcount(TribeId::Blue).total(),
                map.headcount(TribeId::Red).total()
            ),
            (0, 1)
        );
    }

    #[test]
    fn a_ghost_army_copy_is_not_counted_either_headcount_housing_or_mana_income() {
        let mut map = empty();
        let ghost_brave = add(&mut map, TribeId::Blue, UnitKind::Brave);
        map.units[ghost_brave].statuses.ghost = true;
        let ghost_shaman = add(&mut map, TribeId::Blue, UnitKind::Shaman);
        map.units[ghost_shaman].statuses.ghost = true;
        assert_eq!(
            map.headcount(TribeId::Blue),
            Headcount::default(),
            "no ghost in any state/kind row"
        );
        assert_eq!(map.housing(TribeId::Blue).population, 0);
        assert_eq!(
            map.mana_income(TribeId::Blue),
            Mana(0),
            "a ghost shaman included: no income at all"
        );
    }

    #[test]
    fn each_brave_in_its_row() {
        let mut map = empty();
        let site = hut(&mut map, TribeId::Blue, 1, 10 * 512);
        let site_build = map.add_building(Building {
            used: 0,
            ..Building::new(
                BuildingKind::DrumTower,
                TribeId::Blue,
                20 * 512,
                20 * 512,
                0,
            )
        });
        add(&mut map, TribeId::Blue, UnitKind::Brave);
        let housed = add(&mut map, TribeId::Blue, UnitKind::Brave);
        map.units[housed].inside = Some(Inside {
            building: site,
            door: (0, 0),
        });
        let builder = add(&mut map, TribeId::Blue, UnitKind::Brave);
        map.units[builder].inside = Some(Inside {
            building: site_build,
            door: (0, 0),
        });
        map.units[builder].action = Action::Hammering;
        let chopping = add(&mut map, TribeId::Blue, UnitKind::Brave);
        map.units[chopping].action = Action::Chopping {
            tree: (0, 0),
            left: crate::time::Countdown::new(crate::time::Ticks::new(5)),
        };
        let carrying = add(&mut map, TribeId::Blue, UnitKind::Brave);
        map.units[carrying].carrying = 1;
        map.units[carrying].action = Action::Walking { to: (0, 0) };
        let praying = add(&mut map, TribeId::Blue, UnitKind::Brave);
        map.units[praying].action = Action::Worshipping {
            at: crate::unit::WorshipAt::Vault { corner: (0, 0) },
        };
        let walking = add(&mut map, TribeId::Blue, UnitKind::Brave);
        map.units[walking].action = Action::Walking { to: (0, 0) };
        let leaving = add(&mut map, TribeId::Blue, UnitKind::Brave);
        map.units[leaving].inside = Some(Inside {
            building: site,
            door: (0, 0),
        });
        map.units[leaving].action = Action::Walking { to: (0, 0) };
        let count = map.headcount(TribeId::Blue);
        assert_eq!(
            count.get(State::Idle, UnitKind::Brave),
            3,
            "standing, walking on a plain move, leaving the hut"
        );
        assert_eq!(count.get(State::Housed, UnitKind::Brave), 1);
        assert_eq!(
            count.get(State::Working, UnitKind::Brave),
            4,
            "builder inside a site, chopping, carrying, praying"
        );
        assert_eq!(
            count.row(State::InBoat).total() + count.row(State::InBalloon).total(),
            0
        );
        let all: u16 = State::ALL.iter().map(|&s| count.row(s).total()).sum();
        assert_eq!(all, map.housing(TribeId::Blue).population);
    }

    #[test]
    fn praying_at_a_totem_is_working() {
        let mut map = empty();
        let totem = map.add_totem(Totem::new(TotemKind::StoneHead, (0, 0)));
        let u = add(&mut map, TribeId::Blue, UnitKind::Preacher);
        map.units[u].action = Action::Worshipping {
            at: crate::unit::WorshipAt::Totem { id: totem },
        };
        assert_eq!(
            map.headcount(TribeId::Blue)
                .get(State::Working, UnitKind::Preacher),
            1
        );
    }

    #[test]
    fn picks_go_nearest_the_camera_first_and_skip_the_taken() {
        let mut map = empty();
        let warrior = add(&mut map, TribeId::Blue, UnitKind::Warrior);
        let a = add(&mut map, TribeId::Blue, UnitKind::Brave);
        let b = add(&mut map, TribeId::Blue, UnitKind::Brave);
        (map.units[b].x, map.units[warrior].x) = (70 * 512, 120 * 512);
        let (w, a, b) = (map.units[warrior].id, map.units[a].id, map.units[b].id);
        let near = (71, 64);
        assert_eq!(
            map.next_unit(TribeId::Blue, State::Idle, Some(UnitKind::Brave), &[], near),
            Some(b),
            "nearest the camera"
        );
        assert_eq!(
            map.next_unit(
                TribeId::Blue,
                State::Idle,
                Some(UnitKind::Brave),
                &[b],
                near
            ),
            Some(a)
        );
        assert_eq!(
            map.next_unit(
                TribeId::Blue,
                State::Idle,
                Some(UnitKind::Brave),
                &[a, b],
                near
            ),
            None
        );
        assert_eq!(
            map.next_unit(TribeId::Blue, State::Idle, None, &[a, b], (120, 64)),
            Some(w),
            "any kind"
        );
        assert_eq!(
            map.next_unit(TribeId::Blue, State::Idle, None, &[], (0, 64)),
            Some(w),
            "across the map's edge"
        );
        assert_eq!(
            map.next_unit(TribeId::Blue, State::Housed, None, &[], near),
            None
        );
        assert_eq!(
            map.units_in(TribeId::Blue, State::Idle, None)
                .map(|u| u.id)
                .collect::<Vec<_>>(),
            vec![w, a, b]
        );
    }

    #[test]
    fn kinds_of_ignores_unknown_and_dead_ids() {
        let mut map = empty();
        let a = add(&mut map, TribeId::Blue, UnitKind::Spy);
        let dead = add(&mut map, TribeId::Blue, UnitKind::Spy);
        map.units[dead].action = Action::Dead {
            left: crate::time::Countdown::new(crate::time::Ticks::new(3)),
        };
        let ids = [
            map.units[a].id,
            map.units[dead].id,
            crate::id::Id::from_raw(999),
        ];
        assert_eq!(kinds_of(&map, &ids).get(UnitKind::Spy), 1);
        assert_eq!(kinds_of(&map, &ids).total(), 1);
    }

    #[test]
    fn housing_counts_built_huts_by_size_up_to_two_hundred() {
        let mut map = empty();
        assert!(
            !map.housing(TribeId::Blue).full(),
            "the flat base of 6 gives room even with no hut"
        );
        assert_eq!(map.housing(TribeId::Blue).room(), BASE_POPULATION);
        hut(&mut map, TribeId::Blue, 1, 512);
        hut(&mut map, TribeId::Blue, 1, 2 * 512);
        hut(&mut map, TribeId::Blue, 3, 3 * 512);
        hut(&mut map, TribeId::Red, 2, 4 * 512);
        map.add_building(Building {
            used: 0,
            ..Building::new(
                BuildingKind::Hut { size: 2 },
                TribeId::Blue,
                5 * 512,
                5 * 512,
                0,
            )
        });
        for _ in 0..18 {
            add(&mut map, TribeId::Blue, UnitKind::Brave);
        }
        let housing = map.housing(TribeId::Blue);
        assert_eq!(housing.huts, [2, 0, 1], "built huts of the tribe only");
        assert_eq!(housing.room(), 19, "the huts' 13 plus the flat base of 6");
        assert_eq!(housing.population, 18);
        assert!(!housing.full());
        add(&mut map, TribeId::Blue, UnitKind::Warrior);
        assert!(map.housing(TribeId::Blue).full(), "at the room");
        assert_eq!(
            Housing {
                huts: [0, 0, 29],
                population: 0
            }
            .room(),
            MAX_POPULATION
        );
    }

    #[test]
    fn mana_income_is_zero_with_no_population() {
        let map = empty();
        assert_eq!(map.mana_income(TribeId::Blue), Mana::ZERO);
    }

    #[test]
    fn the_shaman_alone_still_gives_her_own_flat_rate() {
        let mut map = empty();
        add(&mut map, TribeId::Blue, UnitKind::Shaman);
        assert_eq!(
            map.mana_income(TribeId::Blue),
            Mana(37),
            "30 shaman mana x1.25 human adjust, truncated"
        );
    }

    #[test]
    fn a_busy_follower_gives_more_than_an_idle_one() {
        let mut map = empty();
        let idle = add(&mut map, TribeId::Blue, UnitKind::Brave);
        assert_eq!(
            map.mana_income(TribeId::Blue),
            Mana(5),
            "4 idle brave mana x1.25"
        );
        let site = hut(&mut map, TribeId::Blue, 1, 10 * 512);
        map.units[idle].inside = Some(Inside {
            building: site,
            door: (0, 0),
        });
        assert_eq!(
            map.mana_income(TribeId::Blue),
            Mana(18),
            "15 busy (housed) brave mana x1.25"
        );
    }

    #[test]
    fn wildmen_and_other_tribes_do_not_count() {
        let mut map = empty();
        add(&mut map, TribeId::Blue, UnitKind::Wildman);
        add(&mut map, TribeId::Red, UnitKind::Brave);
        assert_eq!(map.mana_income(TribeId::Blue), Mana::ZERO);
    }
}
