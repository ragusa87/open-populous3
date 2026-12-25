//! A hut's breeding and growth (huts-and-training.md "Huts" rules 5-6, rev/buildings.md "Huts: breeding and
//! growth", fully traced): two counters per hut, each on its own rhythm, independent of each other.
//!
//! Breeding (`Building::breed`, the tooltip's green bar), every `BREED_EVERY` (4) turns: with room in the
//! tribe's population (`headcount::Housing::room`), `breed` gains `BREED_STEP` x (occupants + 1); at its target
//! (`breed_target`, `HUT<n>_SPROG_TIME` x a population-band percentage), a fresh brave appears at the door and
//! `breed` restarts at 0. Without room, `breed` resets to 0 instead of holding full (confirmed [exe] - not what
//! an earlier, less detailed pass at huts-and-training.md's own rule 5 guessed).
//!
//! Growth (`Building::grow`, the red bar), every `GROW_EVERY` (16) turns, only a small or medium hut (a large one
//! has no next size): empty, nothing happens (kept, not reset); else `grow` gains `GROW_STEP` x occupants; at
//! `GROW_TARGET` (2400, exe-only, no `constant.dat` entry), if the next size's footprint fits
//! (`placement::can_place`, excluding the hut's own current self), the hut becomes that size outright: `kind`
//! changes in place (same id, so whoever is inside just stays inside - "move the people inside into it" falls
//! out for free), seeded with 1 of its `wood_cost` pieces already in (the exe's own "100 wood", matching our
//! piece-based accounting), `grow` back to 0 - the ordinary construction system (`work.rs`) then has braves
//! bring the rest, same as any other building under construction, since the hut is now simply
//! `Stage::UnderConstruction`. If the footprint does not fit, `grow` stays at its clamped target and this just
//! retries every future growth tick - simpler than the trace's own "retried every 128 turns" detail, `[ours]`,
//! since nothing is lost by checking more often.
//!
//! `SPROG%`'s band table (`Huts::sprog_pct`): the file's 20 values, one per band of 10 people.

use crate::balance::Huts;
use crate::building::{Building, BuildingKind};
use crate::map::GameMap;
use crate::slots;
use crate::unit::{Order, UnitId, UnitKind};

/// `SPROG%` for population band `band` (0..=19, already clamped).
fn sprog_pct(huts: &Huts, band: u32) -> u32 {
    huts.sprog_pct[(band as usize).min(huts.sprog_pct.len() - 1)]
}

/// The population band (0..=19, 10 people each) a tribe of `population` falls in [exe, confirmed]: not a % of
/// its cap, flat bands of 10 regardless of how many huts it has.
fn band(huts: &Huts, population: u16) -> u32 {
    (((population as u32) + 1) / 10).min(huts.sprog_pct.len() as u32 - 1)
}

/// How much `breed` must reach for a hut of `level` (1-3) at this population `band` to produce a brave.
fn breed_target(huts: &Huts, level: u8, band: u32) -> u16 {
    (huts.sprog_time[level.clamp(1, 3) as usize - 1] as u32 * sprog_pct(huts, band) / 100) as u16
}

/// The size a hut grows into next, None for a large one (no next size).
/// Pre-gathering's rhythm (rev/buildings.md "Who builds the next size": `class_counter & 0x7F`).
pub const PREGATHER_EVERY: crate::time::Every = crate::time::Every::new(128);
/// The last ring of the hut's wood-search zone (rev/buildings.md "Who builds the next size": rings 0-16).
pub const PREGATHER_CELLS: i32 = 16;

/// Where a tree `(dx, dz)` whole cells from a hut's door cell comes in the hut's wood search (rev/buildings.md "Who
/// builds the next size" [exe]): by ring outward (ring r: distance in `[r, r + 1)`, the last `PREGATHER_CELLS`),
/// then round from `back`, the side from the door towards the hut, in the +z -> +x -> -z -> -x sense whatever the
/// facing (`data/MWSEARCH.DAT`'s order). None past the last ring.
pub fn wood_search_rank(dx: i32, dz: i32, back: (i32, i32)) -> Option<(i32, i64)> {
    let d2 = dx * dx + dz * dz;
    let ring = (0..=PREGATHER_CELLS).find(|r| d2 < (r + 1) * (r + 1))?;
    let round = |(x, z): (i32, i32)| {
        let (quadrant, part) = crate::blast::clockwise_from_z(x, z);
        quadrant as i64 * 1_000_000 + part
    };
    Some((ring, (round((dx, dz)) - round(back)).rem_euclid(4_000_000)))
}

/// Whether a hut at `grow` of `target` sends a brave for wood at turn `now`: from three quarters, every 128 turns.
pub fn pregathers(grow: u16, target: u16, now: crate::time::Tick) -> bool {
    grow as u32 * 4 >= target as u32 * 3 && PREGATHER_EVERY.fires(now, 0)
}

fn next_size(size: u8) -> Option<u8> {
    (size < 3).then_some(size + 1)
}

impl GameMap {
    /// Every built hut's breeding and growth for this turn (huts-and-training.md "Huts" rules 5-6).
    pub(crate) fn tend_huts(&mut self) {
        let now = self.now;
        let breeding = self.balance.huts.breed_every.fires(now, 0);
        let growing = self.balance.huts.grow_every.fires(now, 0);
        if !breeding && !growing {
            return;
        }
        let huts: Vec<usize> = (0..self.buildings.len())
            .filter(|&i| {
                matches!(self.buildings[i].kind, BuildingKind::Hut { .. })
                    && self.buildings[i].stage() == crate::building::Stage::Built
            })
            .collect();
        for i in huts {
            if breeding {
                self.tend_breeding(i);
            }
            // A hut `tend_breeding` just grew may have changed kind (no longer `Built`): growth only ever
            // applies to an already-stable hut, so re-check its stage rather than growing a brand new site.
            if growing && self.buildings[i].stage() == crate::building::Stage::Built {
                self.tend_growing(i);
            }
        }
    }

    fn tend_breeding(&mut self, i: usize) {
        let Some(owner) = self.buildings[i].owner.tribe() else {
            return;
        };
        let housing = self.housing(owner);
        if housing.population as u32 + 1 >= housing.room() as u32 {
            self.buildings[i].breed = 0;
            return;
        }
        let huts = self.balance.huts;
        let b = &mut self.buildings[i];
        let BuildingKind::Hut { size } = b.kind else {
            return;
        };
        b.breed = b
            .breed
            .saturating_add(huts.breed_step * (b.inside as u16 + 1));
        if b.breed >= breed_target(&huts, size, band(&huts, housing.population)) {
            b.breed = 0;
            let door = b.door();
            let taken = self.taken_spots(&[]);
            let spot = slots::free_spots_near(&self.ground(), slots::spot_of(door), &taken, 1)
                .first()
                .copied();
            let now = self.now;
            let born = self.spawn(owner, UnitKind::Brave, door);
            born.bred = Some((now, door));
            if let Some(spot) = spot {
                let (x, z) = slots::spot_centre(spot);
                born.start(Order::MoveTo { x, z });
            }
        }
    }

    fn tend_growing(&mut self, i: usize) {
        let huts = self.balance.huts;
        let b = &self.buildings[i];
        let BuildingKind::Hut { size } = b.kind else {
            return;
        };
        let Some(bigger_size) = next_size(size) else {
            return;
        };
        if b.inside == 0 {
            return;
        }
        let grow = b
            .grow
            .saturating_add(huts.grow_step * b.inside as u16)
            .min(huts.grow_target);
        self.buildings[i].grow = grow;
        let id = self.buildings[i].id;
        let bigger = Building {
            kind: BuildingKind::Hut { size: bigger_size },
            ..self.buildings[i].clone()
        };
        if grow < huts.grow_target {
            if pregathers(grow, huts.grow_target, self.now)
                && crate::placement::can_place(self, &bigger, Some(id))
            {
                self.pregather(id);
            }
            return;
        }
        if !crate::placement::can_place(self, &bigger, Some(id)) {
            return; // stays clamped at GROW_TARGET, tried again next growth tick
        }
        let cost = self
            .balance
            .wood
            .building(BuildingKind::Hut { size: bigger_size });
        let b = &mut self.buildings[i];
        b.kind = BuildingKind::Hut { size: bigger_size };
        b.cost = cost;
        b.used = 1;
        b.grow = 0;
        self.fit_entry(i);
        self.growth_builders(id);
    }

    /// Pre-gathering: the hut's first occupant brave with nothing in hand goes out for a load at the first tree
    /// with wood or piece on the ground in the hut's search order (`wood_search_rank`, round its door's cell; for a
    /// tribe with fog, on explored cells only), then comes back in, leaving the load as a pile by the door
    /// (`GameMap::come_in`); with none, the hut is flagged "no wood nearby".
    fn pregather(&mut self, id: crate::building::BuildingId) {
        let Some(b) = self.building_index(id) else {
            return;
        };
        let (site, door, centre, owner) = (
            (self.buildings[b].x, self.buildings[b].z),
            self.buildings[b].door(),
            self.buildings[b].centre(),
            self.buildings[b].owner.tribe(),
        );
        let back = (
            crate::unit::torus_delta(door.0, centre.0),
            crate::unit::torus_delta(door.1, centre.1),
        );
        self.buildings[b].no_wood_nearby = false;
        let Some(k) = (0..self.units.len()).find(|&k| {
            let u = &self.units[k];
            u.is_alive()
                && u.kind == UnitKind::Brave
                && u.carrying == 0
                && u.inside.is_some_and(|x| x.building == id)
        }) else {
            return;
        };
        let size = self.terrain.size() as i32;
        let cells = |v: u16, w: u16| {
            (crate::unit::cell_of(w) - crate::unit::cell_of(v) + size / 2).rem_euclid(size)
                - size / 2
        };
        let pieces = self
            .wood
            .iter()
            .map(|w| (w.x, w.z))
            .filter(|&p| {
                !self.behind_walls(p) && self.units.iter().all(|u| u.fetching() != Some(p))
            })
            .map(|at| (at, Order::PickUp { at }));
        let source = self
            .trees
            .iter()
            .filter(|t| t.wood() > 0)
            .map(|t| {
                let tree = (t.x, t.z);
                (tree, Order::CutTree { tree })
            })
            .chain(pieces)
            .filter(|&((x, z), _)| {
                let cell = (crate::unit::cell_of(x), crate::unit::cell_of(z));
                owner.is_none_or(|o| !self.fogged(o, cell))
            })
            .filter_map(|((x, z), order)| {
                wood_search_rank(cells(door.0, x), cells(door.1, z), back).map(|rank| (rank, order))
            })
            .min_by_key(|&(rank, _)| rank)
            .map(|(_, order)| order);
        let Some(source) = source else {
            self.buildings[b].no_wood_nearby = true;
            return;
        };
        let u = &mut self.units[k];
        u.inside = None;
        (u.x, u.z) = door;
        u.action = crate::unit::Action::Idle;
        u.clear_queue();
        self.start_order(k, source);
        self.units[k].enqueue(Order::Enter { site });
    }

    /// The hut `id` just grew: its occupants come out and build the next size (rev/buildings.md "Who builds the next
    /// size"): in slot order [ours: list order], the braves up to the first non-brave join its roster (up to
    /// `max_braves`; past it they only walk to the site); everyone else walks out.
    fn growth_builders(&mut self, id: crate::building::BuildingId) {
        let Some(b) = self.building_index(id) else {
            return;
        };
        let (corner, door, cap) = (
            (self.buildings[b].x, self.buildings[b].z),
            self.buildings[b].door(),
            self.buildings[b].kind.max_braves() as usize,
        );
        let inside: Vec<usize> = (0..self.units.len())
            .filter(|&k| {
                self.units[k].is_alive() && self.units[k].inside.is_some_and(|x| x.building == id)
            })
            .collect();
        let builders: Vec<UnitId> = inside
            .iter()
            .take_while(|&&k| self.units[k].kind == UnitKind::Brave)
            .take(cap)
            .map(|&k| self.units[k].id)
            .collect();
        self.send_out(id, door, |u| !builders.contains(&u.id));
        for unit in builders {
            if let Some(k) = self.unit_index(unit) {
                self.assign(k, corner);
            }
        }
    }

    /// `b.breed`'s own ceiling right now (the tooltip's green bar denominator, `tooltips.md`): depends on
    /// the tribe's live population band, so it moves as the tribe grows. `None` for a non-hut building, or
    /// one not `Built` yet (`tend_huts`'s own gate - breeding hasn't started, so there's nothing to show).
    pub fn hut_breed_target(&self, b: &Building) -> Option<u16> {
        let BuildingKind::Hut { size } = b.kind else {
            return None;
        };
        (b.stage() == crate::building::Stage::Built).then_some(())?;
        let owner = b.owner.tribe()?;
        let huts = self.balance.huts;
        Some(breed_target(
            &huts,
            size,
            band(&huts, self.housing(owner).population),
        ))
    }

    /// `b.grow`'s own ceiling (`Huts::grow_target`, the tooltip's red bar denominator). `None` for a
    /// non-hut building, one not `Built` yet (same reasoning as `hut_breed_target`), or an already-large
    /// one with no next size to grow into.
    pub fn hut_grow_target(&self, b: &Building) -> Option<u16> {
        let BuildingKind::Hut { size } = b.kind else {
            return None;
        };
        (b.stage() == crate::building::Stage::Built).then_some(())?;
        next_size(size)?;
        Some(self.balance.huts.grow_target)
    }
}

impl GameMap {
    /// The huts standing when a level loads start like just completed ones (rev/buildings.md "Breeding" [exe,
    /// measured]).
    pub(crate) fn with_warm_huts(mut self) -> Self {
        for b in &mut self.buildings {
            if b.stage() == crate::building::Stage::Built {
                on_completed(&self.balance.huts, b);
            }
        }
        self
    }
}

/// Set once a hut's construction completes (`work::work_event`'s own `UnitEvent::Built` handler) or a level loads
/// with it standing: "the first brave comes quickly" rather than instantly or from a cold start.
pub(crate) fn on_completed(huts: &Huts, b: &mut Building) {
    if let BuildingKind::Hut { size } = b.kind {
        // The population band at this exact moment is not threaded through from here; using band 0 (the
        // fastest) is a deliberately small, documented simplification - the head start only shaves a handful
        // of turns off either way, and the next breeding tick immediately recomputes the real target with the
        // tribe's actual population.
        b.breed = breed_target(huts, size, 0).saturating_sub(huts.fresh_breed_head_start);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::building::Stage;
    use crate::terrain::Heightmap;
    use crate::time::Ticks;
    use crate::tribes::TribeId;
    use crate::unit::Unit;

    fn bare() -> GameMap {
        let mut terrain = Heightmap::new(64);
        for z in 0..64 {
            for x in 0..64 {
                terrain.set(x, z, 64);
            }
        }
        GameMap::bare("hut-growth-test", terrain, Vec::new())
    }

    fn built_hut(map: &mut GameMap, size: u8, at: (u16, u16)) -> crate::building::BuildingId {
        let mut b = Building::new(BuildingKind::Hut { size }, TribeId::Blue, at.0, at.1, 0);
        b.flat = true;
        map.add_building(b)
    }

    /// `n` real occupants, so `GameMap::count_inside` (run every tick) keeps the hut's own `inside` at `n`
    /// instead of wiping a hand-set value back to 0 on the very next tick.
    fn house_people(map: &mut GameMap, hut: crate::building::BuildingId, n: u8) {
        let door = map.building(hut).unwrap().door();
        for _ in 0..n {
            let id = map.spawn(TribeId::Blue, UnitKind::Brave, door).id;
            map.unit_mut(id).unwrap().inside = Some(crate::unit::Inside {
                building: hut,
                door,
            });
        }
        map.count_inside();
    }

    fn huts() -> Huts {
        crate::balance::Balance::ours().huts
    }

    #[test]
    fn sprog_pct_is_the_files_stairstep_not_a_line() {
        assert_eq!(
            (
                sprog_pct(&huts(), 0),
                sprog_pct(&huts(), 3),
                sprog_pct(&huts(), 18),
                sprog_pct(&huts(), 19)
            ),
            (30, 50, 195, 200)
        );
    }

    #[test]
    fn band_is_flat_tens_not_a_fraction_of_the_cap() {
        let huts = huts();
        assert_eq!(band(&huts, 0), 0);
        assert_eq!(band(&huts, 8), 0);
        assert_eq!(band(&huts, 9), 1);
        assert_eq!(band(&huts, 195), 19);
        assert_eq!(band(&huts, 10_000), 19, "clamped");
    }

    #[test]
    fn hut_breed_target_is_none_off_a_hut_and_matches_the_live_population_band_on_one() {
        let mut map = bare();
        let hut = built_hut(&mut map, 1, (20 * 512, 20 * 512));
        let tower = map.add_building(Building::new(
            BuildingKind::DrumTower,
            TribeId::Blue,
            10 * 512,
            10 * 512,
            0,
        ));
        assert_eq!(
            map.hut_breed_target(map.building(tower).unwrap()),
            None,
            "not a hut"
        );
        assert_eq!(
            map.hut_breed_target(map.building(hut).unwrap()),
            Some(breed_target(&huts(), 1, 0)),
            "band 0 at zero population"
        );
        for p in 0..9 {
            map.units.push(Unit::new(
                crate::id::Id::from_raw(1000 + p),
                TribeId::Blue,
                UnitKind::Brave,
                (0, 0),
            ));
        }
        map.units.sort_by_key(|u| u.id);
        assert_eq!(
            map.hut_breed_target(map.building(hut).unwrap()),
            Some(breed_target(&huts(), 1, 1)),
            "9 people: band 1 now"
        );
    }

    #[test]
    fn hut_breed_and_grow_targets_are_none_before_the_hut_is_built() {
        let mut map = bare();
        let plan = Building::placed(
            BuildingKind::Hut { size: 1 },
            TribeId::Blue,
            20 * 512,
            20 * 512,
            0,
            &map.terrain,
        );
        let id = map.add_building(plan);
        assert_eq!(
            map.building(id).unwrap().stage(),
            Stage::Blueprint,
            "test setup: not built yet"
        );
        assert_eq!(
            map.hut_breed_target(map.building(id).unwrap()),
            None,
            "breeding hasn't started: nothing to show"
        );
        assert_eq!(
            map.hut_grow_target(map.building(id).unwrap()),
            None,
            "growth hasn't started: nothing to show"
        );
    }

    #[test]
    fn hut_grow_target_is_none_off_a_hut_and_for_an_already_large_one() {
        let mut map = bare();
        let small = built_hut(&mut map, 1, (20 * 512, 20 * 512));
        let large = built_hut(&mut map, 3, (30 * 512, 30 * 512));
        let tower = map.add_building(Building::new(
            BuildingKind::DrumTower,
            TribeId::Blue,
            10 * 512,
            10 * 512,
            0,
        ));
        assert_eq!(
            map.hut_grow_target(map.building(tower).unwrap()),
            None,
            "not a hut"
        );
        assert_eq!(
            map.hut_grow_target(map.building(small).unwrap()),
            Some(huts().grow_target)
        );
        assert_eq!(
            map.hut_grow_target(map.building(large).unwrap()),
            None,
            "no next size"
        );
    }

    #[test]
    fn a_hut_breeds_a_brave_once_its_bar_is_full() {
        let mut map = bare();
        let huts = huts();
        let hut = built_hut(&mut map, 1, (20 * 512, 20 * 512));
        let before = map.units.len();
        let target = breed_target(&huts, 1, 0);
        let turns = target.div_ceil(huts.breed_step) * huts.breed_every.period() as u16;
        map.run(Ticks::new(turns as u32));
        assert!(map.units.len() > before, "a brave was born");
        assert_eq!(map.building(hut).unwrap().breed, 0, "restarted");
    }

    #[test]
    fn two_braves_bred_in_a_row_are_sent_to_different_spots_not_stacked_on_the_door() {
        let mut map = bare();
        let huts = huts();
        let hut = built_hut(&mut map, 1, (20 * 512, 20 * 512));
        let target = breed_target(&huts, 1, 0);
        map.buildings
            .iter_mut()
            .find(|b| b.id == hut)
            .unwrap()
            .breed = target - 1;
        map.run(Ticks::new(huts.breed_every.period()));
        assert_eq!(map.units.len(), 1, "first brave born");
        map.buildings
            .iter_mut()
            .find(|b| b.id == hut)
            .unwrap()
            .breed = target - 1;
        map.run(Ticks::new(huts.breed_every.period()));
        assert_eq!(map.units.len(), 2, "second brave born");
        // Let both braves finish walking to their assigned spot before checking where they ended up.
        map.run(Ticks::new(30));
        assert_ne!(
            (map.units[0].x, map.units[0].z),
            (map.units[1].x, map.units[1].z),
            "the two braves must end up on different spots, not piled on the door"
        );
    }

    #[test]
    fn breeding_stops_and_resets_once_the_tribe_has_no_room() {
        let mut map = bare();
        let hut = built_hut(&mut map, 1, (10 * 512, 10 * 512));
        map.buildings
            .iter_mut()
            .find(|b| b.id == hut)
            .unwrap()
            .breed = 50;
        let room = crate::headcount::SUPPLY[0] + crate::headcount::BASE_POPULATION;
        for p in 0..room {
            map.units.push(Unit::new(
                crate::id::Id::from_raw(1000 + p as u32),
                TribeId::Blue,
                UnitKind::Brave,
                (0, 0),
            ));
        }
        map.units.sort_by_key(|u| u.id);
        map.run(Ticks::new(huts().breed_every.period()));
        assert_eq!(
            map.building(hut).unwrap().breed,
            0,
            "no room: reset, not held full"
        );
    }

    #[test]
    fn a_small_hut_grows_into_a_medium_one_once_its_bar_is_full_and_there_is_room() {
        let mut map = bare();
        let huts = huts();
        let hut = built_hut(&mut map, 1, (20 * 512, 20 * 512));
        house_people(&mut map, hut, 3);
        let turns = huts.grow_target.div_ceil(huts.grow_step * 3) * huts.grow_every.period() as u16;
        map.run(Ticks::new(turns as u32 + huts.grow_every.period()));
        let b = map.building(hut).unwrap();
        assert_eq!(b.kind, BuildingKind::Hut { size: 2 }, "grown");
        assert_eq!(
            (b.used, b.grow, b.stage()),
            (1, 0, Stage::UnderConstruction { used: 1, of: 3 })
        );
        assert!(
            map.workers(hut).count() >= 3,
            "its braves (and any bred meanwhile) build the next size"
        );
        assert!(
            map.units
                .iter()
                .all(|u| !u.inside.is_some_and(|x| x.building == hut) || u.work == Some(hut)),
            "nobody stays housed"
        );
    }

    #[test]
    fn a_damaged_hut_neither_breeds_nor_grows_until_repaired() {
        let mut map = bare();
        let hut = built_hut(&mut map, 1, (20 * 512, 20 * 512));
        house_people(&mut map, hut, 3);
        let b = map.building_index(hut).unwrap();
        map.buildings[b].used -= 1;
        let before = (map.buildings[b].breed, map.buildings[b].grow);
        map.run(Ticks::new(256));
        let b = map.building(hut).unwrap();
        assert_eq!((b.breed, b.grow), before);
        assert_eq!(map.people_inside(hut), 3, "its people stay in");
    }

    #[test]
    fn pregathering_from_three_quarters_every_128_turns() {
        let at = |n| crate::time::Tick::from_wire(n);
        assert!(!pregathers(1799, 2400, at(128)));
        assert!(pregathers(1800, 2400, at(128)));
        assert!(!pregathers(1800, 2400, at(144)));
    }

    #[test]
    fn a_pregathering_brave_cuts_a_load_and_comes_back_in_with_it() {
        let mut map = bare();
        let hut = built_hut(&mut map, 1, (20 * 512, 20 * 512));
        house_people(&mut map, hut, 2);
        map.trees.push(crate::tree::Tree::new((24, 21), 0, 4));
        map.pregather(hut);
        let out: Vec<_> = map
            .units
            .iter()
            .filter(|u| u.inside.is_none())
            .map(|u| u.id)
            .collect();
        assert_eq!(out.len(), 1, "one brave goes");
        let brave = out[0];
        let back = (0..2000).any(|_| {
            map.tick();
            let u = map.unit(brave).unwrap();
            u.inside.is_some_and(|x| x.building == hut)
        });
        assert!(back, "in again");
        assert_eq!(
            map.unit(brave).unwrap().carrying,
            0,
            "its load left outside"
        );
        let door = map.building(hut).unwrap().door();
        assert!(
            map.wood
                .iter()
                .any(|w| crate::map::torus_dist2((w.x, w.z), door) < 256 * 256),
            "a pile by the door"
        );
    }

    #[test]
    fn a_pregathering_brave_takes_a_piece_lying_nearer_than_any_tree() {
        let mut map = bare();
        let hut = built_hut(&mut map, 1, (20 * 512, 20 * 512));
        house_people(&mut map, hut, 1);
        let door = map.building(hut).unwrap().door();
        map.trees.push(crate::tree::Tree::new((30, 21), 0, 4));
        map.wood
            .push(crate::wood::WoodPiece::new(door.0 + 1024, door.1));
        map.pregather(hut);
        let picked = (0..2000).any(|_| {
            map.tick();
            map.units.iter().any(|u| u.carrying == 1)
        });
        assert!(picked, "the piece taken");
        let back = (0..2000).any(|_| {
            map.tick();
            map.units
                .iter()
                .any(|u| u.inside.is_some_and(|x| x.building == hut))
        });
        assert!(back, "in again");
        assert_eq!(map.wood.len(), 1, "left by the door");
    }

    #[test]
    fn the_wood_search_goes_ring_by_ring_then_round_from_behind_the_door() {
        let back = (0, 1);
        assert_eq!(wood_search_rank(0, 0, back).unwrap().0, 0);
        assert_eq!(wood_search_rank(16, 0, back).unwrap().0, 16);
        assert_eq!(
            wood_search_rank(12, 12, back).unwrap().0,
            16,
            "16.97 cells: ring 16"
        );
        assert_eq!(wood_search_rank(17, 0, back), None);
        assert!(
            wood_search_rank(0, 3, back) > wood_search_rank(2, -2, back),
            "a nearer ring first"
        );
        let order = |back| {
            let mut ring: Vec<(i32, i32)> = vec![(0, 2), (2, 0), (0, -2), (-2, 0)];
            ring.sort_by_key(|&(x, z)| wood_search_rank(x, z, back));
            ring
        };
        assert_eq!(
            order((0, 1)),
            [(0, 2), (2, 0), (0, -2), (-2, 0)],
            "door at -z: from +z, round +z -> +x -> -z -> -x"
        );
        assert_eq!(
            order((1, 0)),
            [(2, 0), (0, -2), (-2, 0), (0, 2)],
            "door at -x: from +x, the same sense"
        );
    }

    #[test]
    fn the_wood_search_skips_trees_the_tribe_has_not_explored() {
        let mut map = bare();
        let hut = built_hut(&mut map, 1, (20 * 512, 20 * 512));
        house_people(&mut map, hut, 1);
        map.trees.push(crate::tree::Tree::new((24, 21), 0, 4));
        map.fog = Some(crate::fog::Fog::new(64, [TribeId::Blue].into_iter()));
        map.pregather(hut);
        assert!(
            map.building(hut).unwrap().no_wood_nearby,
            "a tree in the fog"
        );
        map.fog = None;
        map.pregather(hut);
        assert!(!map.building(hut).unwrap().no_wood_nearby);
    }

    #[test]
    fn no_tree_near_flags_the_hut() {
        let mut map = bare();
        let hut = built_hut(&mut map, 1, (20 * 512, 20 * 512));
        house_people(&mut map, hut, 1);
        map.pregather(hut);
        assert!(map.building(hut).unwrap().no_wood_nearby);
        assert!(map.units.iter().all(|u| u.inside.is_some()), "nobody went");
    }

    #[test]
    fn a_non_brave_occupant_stops_the_braves_after_it_and_walks_out() {
        let mut map = bare();
        let hut = built_hut(&mut map, 1, (20 * 512, 20 * 512));
        let door = map.building(hut).unwrap().door();
        let inside = crate::unit::Inside {
            building: hut,
            door,
        };
        let mut people = Vec::new();
        for kind in [UnitKind::Brave, UnitKind::Warrior, UnitKind::Brave] {
            let id = map.spawn(TribeId::Blue, kind, door).id;
            map.unit_mut(id).unwrap().inside = Some(inside);
            people.push(id);
        }
        map.count_inside();
        let b = map.building_index(hut).unwrap();
        map.buildings[b].kind = BuildingKind::Hut { size: 2 };
        map.buildings[b].cost = 3;
        map.buildings[b].used = 1;
        map.growth_builders(hut);
        let works = |id| map.unit(id).unwrap().work == Some(hut);
        assert!(works(people[0]));
        assert!(!works(people[1]) && !works(people[2]));
        assert!(matches!(
            map.unit(people[1]).unwrap().action,
            crate::unit::Action::Walking { .. }
        ));
    }

    #[test]
    fn an_empty_hut_never_grows_but_keeps_what_it_had() {
        let mut map = bare();
        let huts = huts();
        let hut = built_hut(&mut map, 1, (20 * 512, 20 * 512));
        map.buildings.iter_mut().find(|b| b.id == hut).unwrap().grow = huts.grow_target - 1;
        map.run(Ticks::new(huts.grow_every.period() * 5));
        let b = map.building(hut).unwrap();
        assert_eq!(
            (b.kind, b.grow),
            (BuildingKind::Hut { size: 1 }, huts.grow_target - 1),
            "empty: kept, not reset, not grown"
        );
    }

    #[test]
    fn a_large_hut_never_grows() {
        let mut map = bare();
        let hut = built_hut(&mut map, 3, (20 * 512, 20 * 512));
        house_people(&mut map, hut, 5);
        map.run(Ticks::new(huts().grow_every.period() * 50));
        assert_eq!(
            map.building(hut).unwrap().kind,
            BuildingKind::Hut { size: 3 }
        );
    }

    #[test]
    fn growth_is_blocked_when_the_bigger_footprint_does_not_fit() {
        let mut map = bare();
        let huts = huts();
        let hut = built_hut(&mut map, 1, (20 * 512, 20 * 512));
        built_hut(&mut map, 1, (21 * 512, 21 * 512));
        house_people(&mut map, hut, 3);
        let turns = huts.grow_target.div_ceil(huts.grow_step * 3) * huts.grow_every.period() as u16;
        map.run(Ticks::new(turns as u32 + huts.grow_every.period() * 5));
        let b = map.building(hut).unwrap();
        assert_eq!(
            b.kind,
            BuildingKind::Hut { size: 1 },
            "still small: nowhere to grow into"
        );
        assert_eq!(b.grow, huts.grow_target, "stays clamped, ready to retry");
    }

    #[test]
    fn an_empty_hut_of_a_level_sends_out_its_first_brave_in_about_108_turns() {
        let mut map = GameMap::sandbox_buildings();
        map.units.clear();
        map.buildings
            .retain(|b| b.kind == BuildingKind::Hut { size: 1 });
        map.buildings.truncate(1);
        map.buildings[0].breed = 0;
        let mut map = map.with_warm_huts();
        let owner = map.buildings[0].owner;
        let born = (1..400).find(|_| {
            map.tick();
            map.units.iter().any(|u| u.owner == owner)
        });
        assert!(born.is_some_and(|t| (100..=112).contains(&t)), "{born:?}");
    }

    #[test]
    fn on_completed_gives_a_small_head_start_not_an_instant_full_bar() {
        let huts = huts();
        let mut b = Building::new(BuildingKind::Hut { size: 1 }, TribeId::Blue, 0, 0, 0);
        on_completed(&huts, &mut b);
        assert_eq!(
            b.breed,
            breed_target(&huts, 1, 0) - huts.fresh_breed_head_start
        );
        assert!(
            b.breed > 0 && b.breed < breed_target(&huts, 1, 0),
            "close to full, not instant"
        );
    }
}
