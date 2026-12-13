//! Swamp (rev/spell-effects.md "Per spell" 11), an effect (`effect::EffectKind::Swamp`): no terrain change, lasts
//! `LIFETIME` turns. Every `KILL_EVERY` turns it kills outright everyone standing on its 3 × 3 cells, any tribe,
//! even the caster's own, shielded or not (`effect::hurts` never gates `DamageKind::Swamp`, docs/todo/mana.md "Mana"), and
//! inside a building there too — unlike lightning, it does not spare the people a building's walls hide.
//!
//! Several can stand on the same cell, any player's: unlike every other effect, a swamp is not self-contained, so
//! the kill itself is not its own turn but `GameMap::tend_swamps`, which sees every swamp at once and settles each
//! contested cell on the most recently cast one there (ids only grow, so the highest id is the newest). That one's
//! own tally is the one that grows; once it reaches `SWAMP_NUM_PEOPLE` it ends there and then, short of its full
//! `LIFETIME`. A tribe keeps at most `MAX_PER_TRIBE`: casting one more removes its oldest (`over_cap`).
//!
//! On the same turns it also ends once `RUINED_CELLS` of its cells are open sea (shores are fine) or lava at
//! `HEATED_BLEND` or more, whatever their slope (`ruined`). Checked before the kills, so a ruined swamp kills no
//! more: the order inside the original's sweep is a guess.

use crate::effect::{Effect, EffectKind};
use crate::id::Id;
use crate::time::{Countdown, Every, Ticks};
use crate::tribes::Owner;
use crate::unit::cell_of;

/// `SWAMP_NUM_PEOPLE` (exe 10): a swamp's own kills, after which it ends early.
pub const SWAMP_NUM_PEOPLE: u32 = 10;
/// A kill check every 4 turns (file and exe), the same turns for every swamp at once (phase 0).
pub const KILL_EVERY: Every = Every::new(4);
/// 32 000 turns (44 min), its full lifetime absent the kill cap.
pub const LIFETIME: Ticks = Ticks::new(32_000);
/// At most 30 swamps per tribe, the oldest going ("Per spell" 11).
pub const MAX_PER_TRIBE: usize = 30;
/// Half the side of its 3 × 3 cells.
pub const HALF: i32 = 1;
/// Bad cells (open sea or heated) among its 9 that end it ("Per spell" 11).
pub const RUINED_CELLS: usize = 5;
/// A lava cell's blend from which it counts as heated for a swamp (0x80, "Per spell" 11).
pub const HEATED_BLEND: u8 = 0x80;

/// One swamp's own state: who it has killed so far.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Swamp {
    pub processed: u32,
}

/// A swamp cast by tribe `owner` at `at` (world units).
pub fn effect(owner: impl Into<Owner>, at: (u16, u16)) -> Effect {
    Effect::new(
        owner,
        at,
        Countdown::new(LIFETIME),
        EffectKind::Swamp(Swamp::default()),
    )
}

/// The cells (wrapped, a `size`-cell-wide torus) a swamp at `at` covers: its own cell and the ring around it.
pub fn cells((x, z): (u16, u16), size: i32) -> Vec<(i32, i32)> {
    let (cx, cz) = (cell_of(x), cell_of(z));
    (-HALF..=HALF)
        .flat_map(|dz| {
            (-HALF..=HALF).map(move |dx| ((cx + dx).rem_euclid(size), (cz + dz).rem_euclid(size)))
        })
        .collect()
}

/// Whether a swamp at `at` is over: `RUINED_CELLS` or more of its cells `bad` (open sea or heated).
pub fn ruined(at: (u16, u16), size: i32, bad: impl Fn((i32, i32)) -> bool) -> bool {
    cells(at, size).into_iter().filter(|&c| bad(c)).count() >= RUINED_CELLS
}

/// The swamps of `owner` among `effects` past `MAX_PER_TRIBE`, oldest first (ids only grow).
pub fn over_cap<'a>(
    effects: impl Iterator<Item = (Id<Effect>, &'a Effect)>,
    owner: Owner,
) -> Vec<Id<Effect>> {
    let mut own: Vec<Id<Effect>> = effects
        .filter(|(_, e)| e.owner == owner && matches!(e.kind, EffectKind::Swamp(_)))
        .map(|(id, _)| id)
        .collect();
    own.sort();
    own.truncate(own.len().saturating_sub(MAX_PER_TRIBE));
    own
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::GameMap;
    use crate::status::{SHIELD_STEPS, Timed};
    use crate::terrain::Heightmap;
    use crate::tribes::TribeId;
    use crate::unit::UnitKind;

    #[test]
    fn covers_its_cell_and_the_ring_around_it_wrapped_at_the_edge() {
        let at = cells((0, 0), 128);
        assert_eq!(at.len(), 9);
        assert!(
            at.contains(&(0, 0)) && at.contains(&(1, 1)) && at.contains(&(127, 127)),
            "wraps past the map's edge"
        );
    }

    const AT: (u16, u16) = (10 * 512 + 256, 20 * 512 + 256);

    fn bare() -> GameMap {
        let mut land = Heightmap::new(128);
        for z in 0..128 {
            for x in 0..128 {
                land.set(x, z, 200);
            }
        }
        GameMap::bare("swamp-test", land, Vec::new())
    }

    #[test]
    fn kills_everyone_on_its_cells_every_four_turns_any_tribe_shielded_or_inside_a_building() {
        let mut map = bare();
        map.add_effect(effect(TribeId::Blue, AT));
        let own = map.spawn(TribeId::Blue, UnitKind::Brave, AT).id;
        let foe = map.spawn(TribeId::Red, UnitKind::Brave, AT).id;
        let shielded = map.spawn(TribeId::Red, UnitKind::Brave, AT).id;
        map.unit_mut(shielded).unwrap().statuses.shield = Timed::steps(SHIELD_STEPS);
        let inside = map.spawn(TribeId::Red, UnitKind::Brave, AT).id;
        map.unit_mut(inside).unwrap().inside = Some(crate::unit::Inside {
            building: crate::id::Id::from_raw(50),
            door: AT,
        });
        let all = [own, foe, shielded, inside];
        map.run(Ticks::new(3));
        assert!(
            all.iter().all(|&u| map.unit(u).unwrap().is_alive()),
            "not yet its turn"
        );
        map.tick();
        assert!(
            all.iter().all(|&u| !map.unit(u).unwrap().is_alive()),
            "its own tribe, a shielded enemy, and one hidden inside a building: none spared"
        );
    }

    #[test]
    fn the_later_cast_swamp_claims_an_overlapping_cell_and_its_tally_grows() {
        let mut map = bare();
        let first = map.add_effect(effect(TribeId::Blue, AT));
        let second = map.add_effect(effect(TribeId::Red, AT));
        map.spawn(TribeId::Yellow, UnitKind::Brave, AT);
        map.run(Ticks::new(4));
        let processed = |e: &GameMap, id| match e.effects.get(id).map(|e| &e.kind) {
            Some(EffectKind::Swamp(s)) => s.processed,
            _ => panic!("gone or not a swamp"),
        };
        assert_eq!(
            (processed(&map, first), processed(&map, second)),
            (0, 1),
            "the later one claims the overlap, not the earlier"
        );
    }

    #[test]
    fn ends_once_its_own_tally_reaches_swamp_num_people_short_of_its_full_lifetime() {
        let mut map = bare();
        let id = map.add_effect(effect(TribeId::Blue, AT));
        for n in 0..SWAMP_NUM_PEOPLE {
            map.spawn(
                TribeId::Red,
                UnitKind::Brave,
                (AT.0.wrapping_add(n as u16), AT.1),
            );
        }
        map.run(Ticks::new(4));
        assert!(
            !map.effects.contains(id),
            "ended early, long before its 32 000-turn lifetime"
        );
    }

    #[test]
    fn ruined_from_five_bad_cells() {
        let bad = |n: i32| move |(x, z): (i32, i32)| (z - 19) * 3 + (x - 9) < n;
        assert!(!ruined(AT, 128, bad(4)));
        assert!(ruined(AT, 128, bad(5)));
    }

    fn sea_points(
        map: &mut GameMap,
        xs: std::ops::RangeInclusive<i32>,
        zs: std::ops::RangeInclusive<i32>,
    ) {
        for z in zs {
            for x in xs.clone() {
                map.terrain.set(x, z, 0);
            }
        }
    }

    #[test]
    fn ends_on_its_next_sweep_once_five_of_its_cells_are_open_sea_shores_aside() {
        let mut map = bare();
        let id = map.add_effect(effect(TribeId::Blue, AT));
        sea_points(&mut map, 0..=11, 0..=127);
        map.run(Ticks::new(8));
        assert!(
            map.effects.contains(id),
            "3 open sea cells, the next column only shore"
        );
        sea_points(&mut map, 12..=12, 0..=22);
        let brave = map
            .spawn(
                TribeId::Red,
                UnitKind::Brave,
                (11 * 512 + 256, 21 * 512 + 256),
            )
            .id;
        map.run(Ticks::new(4));
        assert!(!map.effects.contains(id), "5 open sea cells");
        assert!(
            map.unit(brave).unwrap().is_alive(),
            "a ruined swamp kills no more"
        );
    }

    #[test]
    fn ends_once_five_of_its_cells_are_heated_lava() {
        let mut map = bare();
        let id = map.add_effect(effect(TribeId::Blue, AT));
        map.add_effect(crate::lava::effect(
            TribeId::Red,
            AT,
            vec![(9, 19), (10, 19), (11, 19), (9, 20)],
        ));
        map.run(Ticks::new(4));
        assert!(map.effects.contains(id), "4 heated cells");
        map.add_effect(crate::lava::effect(TribeId::Red, AT, vec![(10, 20)]));
        map.run(Ticks::new(4));
        assert!(!map.effects.contains(id));
    }

    #[test]
    fn a_tribes_31st_swamp_removes_its_oldest_only() {
        let mut map = bare();
        let foe = map.add_effect(effect(TribeId::Red, AT));
        let ids: Vec<_> = (0..=MAX_PER_TRIBE)
            .map(|_| map.add_effect(effect(TribeId::Blue, AT)))
            .collect();
        assert!(!map.effects.contains(ids[0]), "the oldest went");
        assert!(
            ids[1..].iter().all(|&id| map.effects.contains(id)),
            "the 30 newest stay"
        );
        assert!(
            map.effects.contains(foe),
            "another tribe's own count is its own"
        );
    }
}
