//! Earthquake (rev/spell-effects.md "Per spell" 14), a timed controller effect (`effect::EffectKind::Earthquake`),
//! `DURATION_TURNS` (120, 10 s, file-confirmed) of shake. One of 4 ways is rolled on its first turn (`rand & 3`, the
//! original's at the effect's creation, rev/fire.md "Earthquake lava flows" [exe]). At `SINK_AT` (60, confirmed)
//! turns in, once: the half of the ground within `SINK_RADIUS_CELLS` (8) that way picks (`in_sunk_half`) sinks by up
//! to `SINK_AMOUNT` (600), with the `raise` brush (`TerrainChange::Sink`) rather than the trace's own distinct
//! `600 × (4096 − d) / 4096` falloff — an approximation, the same brush Erode uses — and a lava fissure opens along
//! the half-disc's straight edge (`lava::effect`, the "lava square" patch this module names it for, see its own doc:
//! it decays and self-destructs on its own), a strip of `FISSURE_CELLS` (2 x 10) cells, its open sea cells left
//! out. Each end of one long edge that is all land also starts a short lava flow, 1 time in 2. The "shake" itself is drawn client-side only
//! (`ground_shake.rs` [client], `ground_shake`, below): a trembling patch of ground, shared with Volcano's own
//! pre-eruption rumble the same way `lava` is shared by their aftermaths — its magnitude and reach are our own
//! guess, untraced.
//!
//! At `SHAKE_TURNS` (24, 56 and 88, confirmed), each building within `SHAKE_HALF_WIDTH_CELLS` (8, "16 × 16 cells")
//! of the cast point draws a `SHAKE_CHANCE` in `SHAKE_CHANCE_OUT_OF` (20/128) roll (rev/spell-effects.md "Per
//! spell" 14 and its own more detailed function-level row): a hit costs it one piece of wood outright (`[exe]`:
//! not the ordinary wear-threshold model "Attacking a building" uses, a direct loss every time, same primitive as
//! fire's own burn tick, `Building::lose_a_piece`), its occupants thrown out if its build stage was 3 or more
//! (`Building::throws_out`, same rule a wear hit already follows) and, only if that was its last piece, a partial
//! explosion (confirmed: "then a partial explosion, yes if the wood runs out" - not on every hit). `WorldEvent::Shake`
//! carries this through the effect's own read-only `tick` (`event.rs`, `GameMap::apply_event`).

use crate::effect::{Effect, EffectKind, TerrainChange};
use crate::event::WorldEvent;
use crate::map::{GameMap, Lcg};
use crate::time::{Countdown, Ticks};
use crate::tribes::Owner;
use crate::unit::{cell_of, torus_delta};

pub const DURATION_TURNS: u32 = 120;
pub const SINK_AT: u32 = 60;
pub const SINK_RADIUS_CELLS: i32 = 8;
pub const SINK_AMOUNT: i32 = 600;
/// The lava fissure's strip, cells across and along.
pub const FISSURE_CELLS: (i32, i32) = (2, 10);
/// Fraction of `DURATION_TURNS` the shake (`ground_shake`) takes to ramp up to, and back down from, full
/// intensity (a guess, untraced: a quick attack/release around an otherwise steady tremor).
const SHAKE_ATTACK: f32 = 0.06;
const SHAKE_RELEASE: f32 = 0.08;
/// The 3 turns each building in range rolls for a shake [exe, confirmed].
pub const SHAKE_TURNS: [u32; 3] = [24, 56, 88];
/// A building's chance of being shaken, out of `SHAKE_CHANCE_OUT_OF` [exe, confirmed].
pub const SHAKE_CHANCE: u32 = 20;
pub const SHAKE_CHANCE_OUT_OF: u32 = 128;
/// Half the side of the square of cells a shake reaches ("16 × 16 cells" [exe]).
pub const SHAKE_HALF_WIDTH_CELLS: i32 = 8;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Earthquake {
    /// Turns done.
    turn: u32,
    /// Its roll, 0-3: the sunk half and the fissure.
    #[serde(default)]
    way: u8,
}

/// Cast by tribe `owner` at `at` (world units).
pub fn effect(owner: impl Into<Owner>, at: (u16, u16)) -> Effect {
    Effect::new(
        owner,
        at,
        Countdown::new(Ticks::new(DURATION_TURNS)),
        EffectKind::Earthquake(Earthquake::default()),
    )
}

impl Earthquake {
    /// One turn at `at`, cast by `owner`: the ground sinks and the fissure opens once, at `SINK_AT`; at each of
    /// `SHAKE_TURNS`, every building in range draws its own shake chance.
    pub fn turn(
        &mut self,
        at: (u16, u16),
        owner: Owner,
        world: &GameMap,
        rng: &mut Lcg,
    ) -> Vec<WorldEvent> {
        let mut events = Vec::new();
        if self.turn == 0 {
            self.way = (rng.next_u32() & 3) as u8;
        }
        if self.turn == SINK_AT {
            let cell = (cell_of(at.0), cell_of(at.1));
            events.push(WorldEvent::Terrain(TerrainChange::Sink {
                at: cell,
                radius: SINK_RADIUS_CELLS,
                by: -SINK_AMOUNT,
                way: self.way,
            }));
            let size = world.terrain.size() as i32;
            let (strip, ends) = fissure(cell, self.way, size);
            for end in ends {
                if rng.next_u32() & 1 == 0 && all_land(world, end) {
                    let from = crate::lava::cell_centre(end, size);
                    events.push(WorldEvent::SpawnEffect(crate::lava::flowing_for(
                        owner,
                        from,
                        size,
                        crate::lava::EARTHQUAKE_GROWTH_TURNS,
                    )));
                }
            }
            let dry = strip
                .into_iter()
                .filter(|&c| !crate::unit::is_sea(&world.terrain, c))
                .collect();
            events.push(WorldEvent::SpawnEffect(crate::lava::effect(owner, at, dry)));
        }
        if SHAKE_TURNS.contains(&self.turn) {
            events.extend(self.shake(at, world, rng));
        }
        self.turn += 1;
        events
    }

    /// Every building within `SHAKE_HALF_WIDTH_CELLS` of `at` draws its `SHAKE_CHANCE` in
    /// `SHAKE_CHANCE_OUT_OF` roll, in id order (deterministic for lockstep).
    fn shake(&self, at: (u16, u16), world: &GameMap, rng: &mut Lcg) -> Vec<WorldEvent> {
        let reach = SHAKE_HALF_WIDTH_CELLS * pop3_format::WORLD_UNITS_PER_CELL as i32;
        let in_range = world.buildings.iter().filter(|b| {
            let (x, z) = b.centre();
            torus_delta(at.0, x).abs() <= reach && torus_delta(at.1, z).abs() <= reach
        });
        let ids: Vec<_> = in_range.map(|b| b.id).collect();
        ids.into_iter()
            .filter(|_| rng.next_u32() % SHAKE_CHANCE_OUT_OF < SHAKE_CHANCE)
            .map(|building| WorldEvent::Shake { building })
            .collect()
    }

    /// The tremor (`effect::GroundShake`) running for the whole effect: a quick ramp up, a steady shake, a quick
    /// ramp down (a guess, untraced: the trace only says "shake").
    pub fn ground_shake(&self) -> Option<crate::effect::GroundShake> {
        let p = self.turn as f32 / DURATION_TURNS as f32;
        let intensity = if p < SHAKE_ATTACK {
            smoothstep(0.0, SHAKE_ATTACK, p)
        } else if p > 1.0 - SHAKE_RELEASE {
            smoothstep(1.0, 1.0 - SHAKE_RELEASE, p)
        } else {
            1.0
        };
        Some(crate::effect::GroundShake {
            radius_cells: SINK_RADIUS_CELLS as f32,
            intensity,
        })
    }
}

type Cell = (i32, i32);

/// Whether a height point at offset `(dx, dz)` from the cast cell is in the half `way` sinks (rev/fire.md "Earthquake
/// lava flows", the table of the 4 ways [exe]): 0 z < 0, 1 x >= 0, 2 z >= 0, 3 x < 0.
pub fn in_sunk_half(way: u8, (dx, dz): (i32, i32)) -> bool {
    match way & 3 {
        0 => dz < 0,
        1 => dx >= 0,
        2 => dz >= 0,
        _ => dx < 0,
    }
}

/// The cells of the fissure of way `way` (0-3) round `cell` on a `size`-cell torus, and the two ends of the long
/// edge its flows start from (rev/fire.md "Earthquake lava flows" [exe]): along x (ways 0, 2) or z (1, 3), cells
/// -5..4 along and -1..0 across, the flows from across 0 (ways 0, 1) or -1 (2, 3).
fn fissure(cell: Cell, way: u8, size: i32) -> (Vec<Cell>, [Cell; 2]) {
    let (across, along) = FISSURE_CELLS;
    let at = |a: i32, l: i32| {
        let (dx, dz) = if way & 1 == 0 { (l, a) } else { (a, l) };
        (
            (cell.0 + dx).rem_euclid(size),
            (cell.1 + dz).rem_euclid(size),
        )
    };
    let l0 = -along / 2;
    let strip = (-across + 1..=0)
        .flat_map(|a| (l0..l0 + along).map(move |l| (a, l)))
        .map(|(a, l)| at(a, l))
        .collect();
    let edge = if way & 2 == 0 { 0 } else { -1 };
    (strip, [at(edge, l0), at(edge, l0 + along - 1)])
}

/// Whether no corner of `cell` is water: neither sea nor any coast.
fn all_land(world: &GameMap, (x, z): (i32, i32)) -> bool {
    [(0, 0), (1, 0), (0, 1), (1, 1)]
        .iter()
        .all(|&(dx, dz)| !world.terrain.is_water(x + dx, z + dz))
}

fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::building::{Building, BuildingKind};
    use crate::command::Command;
    use crate::spell::Spell;
    use crate::spell_book::{Availability, SpellKind};
    use crate::terrain::Heightmap;
    use crate::tribes::TribeId;

    const AT: (u16, u16) = (
        64 * pop3_format::WORLD_UNITS_PER_CELL as u16 + 256,
        64 * pop3_format::WORLD_UNITS_PER_CELL as u16 + 256,
    );

    fn bare() -> GameMap {
        let mut terrain = Heightmap::new(128);
        for z in 0..128 {
            for x in 0..128 {
                terrain.set(x, z, 700);
            }
        }
        GameMap::bare("earthquake-test", terrain, Vec::new())
    }

    #[test]
    fn ground_shake_ramps_up_then_holds_then_ramps_down() {
        let mut quake = Earthquake::default();
        assert_eq!(
            quake.ground_shake().unwrap().intensity,
            0.0,
            "stands still the very first turn"
        );
        quake.turn = DURATION_TURNS / 2;
        assert_eq!(
            quake.ground_shake().unwrap().intensity,
            1.0,
            "full tremor at the midpoint"
        );
        quake.turn = DURATION_TURNS - 1;
        assert!(
            quake.ground_shake().unwrap().intensity < 1.0,
            "easing off right before it ends"
        );
    }

    #[test]
    fn shakes_without_touching_the_terrain_until_turn_60() {
        let mut map = bare();
        map.add_effect(effect(TribeId::Blue, AT));
        map.run(Ticks::new(SINK_AT));
        assert_eq!(map.terrain.get(64, 64), 700, "still just shaking");
    }

    #[test]
    fn sinks_the_half_its_roll_picks_and_opens_a_lava_fissure_at_turn_60() {
        let mut map = bare();
        map.add_effect(effect(TribeId::Blue, AT));
        map.run(Ticks::new(SINK_AT + 1));
        let sunk = [(0, -3), (3, 0), (0, 3), (-3, 0)]
            .map(|(dx, dz)| map.terrain.get(64 + dx, 64 + dz) < 700);
        assert_eq!(sunk.iter().filter(|&&s| s).count(), 1, "one half: {sunk:?}");
        assert!(
            map.effects
                .entries()
                .any(|(_, e)| matches!(e.kind, EffectKind::Lava(_))),
            "a fissure opened"
        );
    }

    #[test]
    fn its_fissure_is_a_2_by_10_strip_with_up_to_two_short_flows_on_land_only() {
        for way in 0..4 {
            let (strip, ends) = fissure((0, 0), way, 128);
            let distinct: std::collections::HashSet<_> = strip.iter().collect();
            assert_eq!(distinct.len(), 20);
            assert!(ends.iter().all(|e| strip.contains(e)) && ends[0] != ends[1]);
        }
        let flows = |map: &GameMap, seed: u32| {
            let mut quake = Earthquake {
                turn: SINK_AT,
                way: (seed & 3) as u8,
            };
            let events = quake.turn(AT, TribeId::Blue.into(), map, &mut Lcg(seed));
            let lava = |e: &&WorldEvent| matches!(e, WorldEvent::SpawnEffect(e) if matches!(e.kind, EffectKind::Lava(_)));
            events.iter().filter(lava).count() - 1
        };
        let land = bare();
        let counts: std::collections::HashSet<_> = (0..50).map(|s| flows(&land, s)).collect();
        assert_eq!(counts, [0, 1, 2].into());
        let sea = GameMap::bare("sea", Heightmap::new(128), Vec::new());
        assert!((0..50).all(|s| flows(&sea, s) == 0));
    }

    #[test]
    fn the_four_ways_follow_the_original_s_table() {
        assert!(in_sunk_half(0, (5, -1)) && !in_sunk_half(0, (5, 0)));
        assert!(in_sunk_half(1, (0, -7)) && !in_sunk_half(1, (-1, 0)));
        assert!(in_sunk_half(2, (-9, 0)) && !in_sunk_half(2, (0, -1)));
        assert!(in_sunk_half(3, (-1, 9)) && !in_sunk_half(3, (0, 0)));
        let ends = |way| fissure((10, 10), way, 128).1;
        assert_eq!(ends(0), [(5, 10), (14, 10)]);
        assert_eq!(ends(1), [(10, 5), (10, 14)]);
        assert_eq!(ends(2), [(5, 9), (14, 9)]);
        assert_eq!(ends(3), [(9, 5), (9, 14)]);
        let (strip, _) = fissure((10, 10), 0, 128);
        assert!(strip.contains(&(5, 9)) && strip.contains(&(14, 10)) && !strip.contains(&(15, 10)));
    }

    #[test]
    fn sinks_only_once_even_if_it_kept_running() {
        let mut map = bare();
        map.add_effect(effect(TribeId::Blue, AT));
        map.run(Ticks::new(SINK_AT + 1));
        let sunk = map.terrain.get(64, 64);
        map.run(Ticks::new(DURATION_TURNS - SINK_AT - 1));
        assert!(
            map.terrain.get(64, 64) >= sunk,
            "no second sink before the effect ends (its lava may pile up a little)"
        );
    }

    #[test]
    fn shake_only_reaches_buildings_within_the_16x16_square() {
        let mut map = bare();
        let near = map.add_building(Building::new(
            BuildingKind::Hut { size: 1 },
            TribeId::Blue,
            AT.0,
            AT.1,
            0,
        ));
        let edge = map.add_building(Building::new(
            BuildingKind::Hut { size: 1 },
            TribeId::Blue,
            AT.0.wrapping_add(7 * pop3_format::WORLD_UNITS_PER_CELL as u16),
            AT.1,
            0,
        ));
        let far = map.add_building(Building::new(
            BuildingKind::Hut { size: 1 },
            TribeId::Blue,
            AT.0.wrapping_add(20 * pop3_format::WORLD_UNITS_PER_CELL as u16),
            AT.1,
            0,
        ));
        let quake = Earthquake::default();
        let mut ever_shaken = std::collections::HashSet::new();
        for seed in 0..500u32 {
            let mut rng = Lcg(seed);
            for e in quake.shake(AT, &map, &mut rng) {
                if let WorldEvent::Shake { building } = e {
                    ever_shaken.insert(building);
                }
            }
        }
        assert!(
            ever_shaken.contains(&near),
            "well within range, hit over enough rolls"
        );
        assert!(
            ever_shaken.contains(&edge),
            "7 cells out, just inside the half-width"
        );
        assert!(
            !ever_shaken.contains(&far),
            "20 cells away: outside the 16 x 16 square"
        );
    }

    /// A unit standing inside `building`, at its door.
    fn put_someone_inside(
        map: &mut GameMap,
        building: crate::building::BuildingId,
    ) -> crate::unit::UnitId {
        let door = map.building(building).unwrap().door();
        let inside = map
            .spawn(TribeId::Red, crate::unit::UnitKind::Brave, door)
            .id;
        map.unit_mut(inside).unwrap().inside = Some(crate::unit::Inside { building, door });
        let i = map.building_index(building).unwrap();
        map.buildings[i].inside += 1;
        inside
    }

    #[test]
    fn a_shake_costs_one_piece_outright_and_a_nearly_whole_buildings_people_leave() {
        let mut map = bare();
        let hut = map.add_building(Building::new(
            BuildingKind::Hut { size: 1 },
            TribeId::Blue,
            AT.0,
            AT.1,
            0,
        ));
        let i = map.building_index(hut).unwrap();
        map.buildings[i].used = 2;
        let someone = put_someone_inside(&mut map, hut);
        let (_, events) = map.apply_event(WorldEvent::Shake { building: hut });
        assert_eq!(
            map.building(hut).unwrap().used,
            1,
            "one piece lost outright, not a wear threshold"
        );
        assert!(
            !events.contains(&WorldEvent::Panic { unit: someone }),
            "a half-built hut's people stay put short of destroying it"
        );

        let temple = map.add_building(Building::new(
            BuildingKind::Temple,
            TribeId::Blue,
            AT.0,
            AT.1.wrapping_add(2048),
            0,
        ));
        let i = map.building_index(temple).unwrap();
        map.buildings[i].used = 6;
        let someone = put_someone_inside(&mut map, temple);
        let (_, events) = map.apply_event(WorldEvent::Shake { building: temple });
        assert_eq!(map.building(temple).unwrap().used, 5);
        assert!(
            events.contains(&WorldEvent::Panic { unit: someone }),
            "one at build stage 3 loses its people"
        );
    }

    #[test]
    fn a_shake_on_the_last_piece_destroys_it() {
        let mut map = bare();
        let hut = map.add_building(Building::new(
            BuildingKind::Hut { size: 1 },
            TribeId::Blue,
            AT.0,
            AT.1,
            0,
        ));
        let i = map.building_index(hut).unwrap();
        map.buildings[i].used = 1;
        let someone = put_someone_inside(&mut map, hut);
        let (dirty, events) = map.apply_event(WorldEvent::Shake { building: hut });
        assert!(dirty.is_some(), "burnt down: the building's cells changed");
        assert!(
            events.contains(&WorldEvent::Panic { unit: someone }),
            "its people out too"
        );
        assert!(map.building(hut).is_none(), "gone");
    }

    #[test]
    fn casting_it_through_the_spell_book_adds_the_controller_effect() {
        let mut map = GameMap::sandbox_walk();
        map.tribe_state[0]
            .spells
            .set(SpellKind::Earthquake, Availability::Unlimited);
        let at = (map.units[0].x, map.units[0].z);
        map.apply(&Command::Cast {
            player: TribeId::Blue,
            spell: Spell::Earthquake { at },
            on: None,
        });
        map.run_cast();
        assert!(
            map.effects
                .entries()
                .any(|(_, e)| matches!(e.kind, EffectKind::Earthquake(_)))
        );
    }
}
