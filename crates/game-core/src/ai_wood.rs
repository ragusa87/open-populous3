//! `STATE_FETCH_WOOD`, native task 1 (rev/ai.md "Wood, housing, converts and spare defenders (tasks 1, 3, 5, 15)"
//! [exe]): a wood party of up to 2 braves cuts wood at the first source found on the spiral round a centre and drops
//! it at a place. Two callers: the goal sweep while `EXTRA_WOOD_COLLECTION` is on (round the
//! `SET_WOOD_COLLECTION_RADII` point or home, the wood to the home point), and a build site whose work has not moved
//! for `STALL_TICKS` (round the site from ring 4, the wood to its door). At most `MAX_RUNS` at once.

use crate::ai::state;
use crate::building::{BuildingId, Stage};
use crate::command::Command;
use crate::map::GameMap;
use crate::tribes::TribeId;
use crate::unit::{Order, UnitId, UnitKind};

/// Wood parties a tribe runs at once.
pub const MAX_RUNS: usize = 2;
/// Spiral cells searched a turn.
pub const CELLS_PER_TURN: u32 = 40;
/// Braves a party takes.
pub const PARTY: usize = 2;
/// How long a site's work may stand still before it gets a wood party (the counter passing 200, about a turn
/// each, an estimate).
pub const STALL_TICKS: u16 = 200;
/// A stalled site's search starts at ring 4 of the spiral.
const SITE_FIRST: u32 = 48;
const SITE_LAST: u32 = 0x3FFF;

/// Where a party's wood goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Deliver {
    Home,
    Site(BuildingId),
}

/// A wood party's search under way.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct WoodRun {
    centre: (i32, i32),
    index: u32,
    last: u32,
    deliver: Deliver,
}

/// A tribe's wood tasks: its switch and search rings, the parties searching, and how long each site stood still.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Wood {
    /// `EXTRA_WOOD_COLLECTION ON`.
    pub extra: bool,
    /// `SET_WOOD_COLLECTION_RADII inner outer x z`: the rings and the centre (None: home).
    pub radii: (u8, u8, Option<(u16, u16)>),
    runs: Vec<WoodRun>,
    /// Each site being built: its stage when last seen, and the turns since that changed.
    stalls: Vec<(BuildingId, Stage, u16)>,
}

/// The spiral indices of rings `inner` to `outer` (all of it when both are 0): 4d(d - 1) to 4c(c + 1) - 1.
pub fn ring_indices(inner: u8, outer: u8) -> (u32, u32) {
    let (d, c) = (inner as u32, outer as u32);
    if d == 0 && c == 0 {
        return (0, u16::MAX as u32);
    }
    (
        4 * d * d.saturating_sub(1),
        (4 * c * (c + 1)).saturating_sub(1),
    )
}

impl GameMap {
    fn ai_wood(&mut self, owner: TribeId) -> Option<&mut Wood> {
        let i = self.ai_index(owner)?;
        Some(&mut self.ai[i].wood)
    }

    /// The goal sweep's call: a wood party round the radii point or home, when the state and
    /// `EXTRA_WOOD_COLLECTION` are on and fewer than `MAX_RUNS` run; whether one was started.
    pub(crate) fn ai_extra_wood(&mut self, owner: TribeId) -> bool {
        if !self.ai_state(owner, state::FETCH_WOOD) {
            return false;
        }
        let Some(home) = self.ai_home(owner) else {
            return false;
        };
        let Some(w) = self.ai_wood(owner) else {
            return false;
        };
        if !w.extra || w.runs.len() >= MAX_RUNS {
            return false;
        }
        let (inner, outer, point) = w.radii;
        let at = point.unwrap_or(home);
        let (index, last) = ring_indices(inner, outer);
        w.runs.push(WoodRun {
            centre: (crate::unit::cell_of(at.0), crate::unit::cell_of(at.1)),
            index,
            last,
            deliver: Deliver::Home,
        });
        true
    }

    /// Every turn: each computer tribe's sites under construction counted (a stalled one gets a party), and each
    /// party's search goes on.
    pub(crate) fn tend_ai_wood(&mut self) {
        for i in 0..self.ai.len() {
            let owner = self.ai[i].owner;
            self.ai_watch_stalls(owner);
            let runs = std::mem::take(&mut self.ai[i].wood.runs);
            let mut going = Vec::new();
            for mut run in runs {
                if !self.ai_wood_search(owner, &mut run) {
                    going.push(run);
                }
            }
            self.ai[i].wood.runs.extend(going);
        }
    }

    /// The tribe's sites being built (a plan or under construction): one whose stage has not changed for
    /// `STALL_TICKS` gets a wood party round it, with the state on and a party free.
    fn ai_watch_stalls(&mut self, owner: TribeId) {
        let sites: Vec<(BuildingId, Stage, (i32, i32))> = self
            .buildings
            .iter()
            .filter(|b| {
                b.owner == owner
                    && matches!(
                        b.stage(),
                        Stage::Blueprint | Stage::UnderConstruction { .. }
                    )
            })
            .map(|b| {
                let (x, z) = b.centre();
                (
                    b.id,
                    b.stage(),
                    (crate::unit::cell_of(x), crate::unit::cell_of(z)),
                )
            })
            .collect();
        let on = self.ai_state(owner, state::FETCH_WOOD);
        let Some(w) = self.ai_wood(owner) else {
            return;
        };
        w.stalls.retain(|s| sites.iter().any(|x| x.0 == s.0));
        for (id, stage, cell) in sites {
            let Some(k) = w.stalls.iter().position(|s| s.0 == id) else {
                w.stalls.push((id, stage, 0));
                continue;
            };
            let s = &mut w.stalls[k];
            if s.1 != stage {
                (s.1, s.2) = (stage, 0);
                continue;
            }
            s.2 += 1;
            if s.2 > STALL_TICKS {
                s.2 = 0;
                if on && w.runs.len() < MAX_RUNS {
                    w.runs.push(WoodRun {
                        centre: cell,
                        index: SITE_FIRST,
                        last: SITE_LAST,
                        deliver: Deliver::Site(id),
                    });
                }
            }
        }
    }

    /// Where a party's wood goes: the home point, or the site's door.
    fn wood_destination(&self, owner: TribeId, d: Deliver) -> Option<(u16, u16)> {
        match d {
            Deliver::Home => self.ai_home(owner),
            Deliver::Site(id) => self.building(id).map(|b| b.door()),
        }
    }

    /// `CELLS_PER_TURN` more cells of `run`'s spiral: the first holding an own idle person carrying wood sends him
    /// with it; the first with a tree with wood or a piece of wood on walkable ground gets the party (`PARTY` braves
    /// nearest the centre, none from a building, with a route there; else builders from the site when it has more
    /// than 2), who cut or pick up there and carry it to the destination. Whether the run is over.
    fn ai_wood_search(&mut self, owner: TribeId, run: &mut WoodRun) -> bool {
        let Some(dest) = self.wood_destination(owner, run.deliver) else {
            return true;
        };
        let size = self.terrain.size() as i32;
        for _ in 0..CELLS_PER_TURN {
            if run.index > run.last {
                return true;
            }
            let (dx, dz) = crate::ai_site::spiral(run.index, 0);
            run.index += 1;
            let cell = (
                (run.centre.0 + dx).rem_euclid(size),
                (run.centre.1 + dz).rem_euclid(size),
            );
            if crate::unit::is_sea(&self.terrain, cell) {
                continue;
            }
            let on = |x: u16, z: u16| (crate::unit::cell_of(x), crate::unit::cell_of(z)) == cell;
            if let Some(carrier) = self
                .units
                .iter()
                .find(|u| u.owner == owner && u.carrying > 0 && u.is_free() && on(u.x, u.z))
                .map(|u| u.id)
            {
                self.ai_carry_to(owner, carrier, None, dest);
                return true;
            }
            let walkable = crate::path::Mobility::Walk.passable(&self.terrain, cell);
            let source = self
                .trees
                .iter()
                .find(|t| t.cell() == cell && t.wood() > 0)
                .map(|t| Order::CutTree { tree: (t.x, t.z) })
                .or_else(|| {
                    self.wood
                        .iter()
                        .find(|w| on(w.x, w.z))
                        .map(|w| Order::PickUp { at: (w.x, w.z) })
                });
            let (Some(gather), true) = (source, walkable) else {
                continue;
            };
            for brave in self.ai_wood_party(owner, run, cell) {
                self.ai_carry_to(owner, brave, Some(gather), dest);
            }
            return true;
        }
        false
    }

    /// The party for the source on `cell`: the `PARTY` braves nearest the centre, free, none from a building, with a
    /// route there; none: up to `PARTY` builders of the party's site when it has more than 2.
    fn ai_wood_party(&self, owner: TribeId, run: &WoodRun, cell: (i32, i32)) -> Vec<UnitId> {
        let centre = crate::slots::cell_centre(run.centre);
        let target = crate::slots::cell_centre(cell);
        let skip = crate::ai_pick::Skip {
            buildings: true,
            training: true,
        };
        let ground = self.ground();
        let braves = self.ai_pick(centre, PARTY, skip, |u| {
            u.owner == owner
                && u.kind == UnitKind::Brave
                && u.is_free()
                && u.inside.is_none()
                && u.aboard.is_none()
                && crate::path::route(
                    &ground,
                    crate::path::Mobility::Walk,
                    (u.x, u.z),
                    target,
                    false,
                )
                .is_some()
        });
        if !braves.is_empty() {
            return braves;
        }
        let Deliver::Site(site) = run.deliver else {
            return Vec::new();
        };
        let builders: Vec<UnitId> = self
            .units
            .iter()
            .filter(|u| u.owner == owner && u.is_alive() && u.work == Some(site))
            .map(|u| u.id)
            .collect();
        if builders.len() > 2 {
            builders.into_iter().take(PARTY).collect()
        } else {
            Vec::new()
        }
    }

    /// `unit` gathers with `gather` (if any), then walks to `dest`, where it puts its load down.
    fn ai_carry_to(
        &mut self,
        owner: TribeId,
        unit: UnitId,
        gather: Option<Order>,
        dest: (u16, u16),
    ) {
        if let Some(u) = self.unit_mut(unit) {
            u.work = None;
        }
        let walk = Order::MoveTo {
            x: dest.0,
            z: dest.1,
        };
        match gather {
            Some(order) => {
                self.apply(&Command::OrderUnit {
                    player: owner,
                    unit,
                    order,
                });
                self.apply(&Command::QueueOrder {
                    player: owner,
                    unit,
                    order: walk,
                });
            }
            None => {
                self.apply(&Command::OrderUnit {
                    player: owner,
                    unit,
                    order: walk,
                });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::NativeAi;
    use crate::site::ReincarnationSite;
    use crate::terrain::Heightmap;

    #[test]
    fn the_rings_are_4d_d_minus_1_to_4c_c_plus_1_minus_1_and_0_0_is_everything() {
        assert_eq!(ring_indices(0, 0), (0, 65535));
        assert_eq!(ring_indices(1, 2), (0, 23));
        assert_eq!(ring_indices(3, 5), (24, 119));
    }

    fn map() -> GameMap {
        let mut terrain = Heightmap::new(64);
        for z in 0..64 {
            for x in 0..64 {
                terrain.set(x, z, 100);
            }
        }
        let sites = vec![ReincarnationSite::at_cell(TribeId::Red, (20, 20), 100)];
        let mut map = GameMap::bare("t", terrain, sites);
        map.ai.push(NativeAi::new(TribeId::Red));
        map
    }

    #[test]
    fn extra_wood_collection_sends_two_braves_to_cut_and_carry_home() {
        let mut map = map();
        map.trees.push(crate::tree::Tree::new((26, 20), 0, 4));
        let braves: Vec<UnitId> = (0..3)
            .map(|k| {
                map.spawn(TribeId::Red, UnitKind::Brave, ((21 + k) * 512, 22 * 512))
                    .id
            })
            .collect();
        assert!(!map.ai_extra_wood(TribeId::Red), "off by default");
        map.ai_set_state(TribeId::Red, state::FETCH_WOOD, true);
        assert!(
            !map.ai_extra_wood(TribeId::Red),
            "EXTRA_WOOD_COLLECTION off"
        );
        map.ai[0].wood.extra = true;
        assert!(map.ai_extra_wood(TribeId::Red));
        assert!(map.ai_extra_wood(TribeId::Red));
        assert!(!map.ai_extra_wood(TribeId::Red), "two at most");
        map.ai[0].wood.runs.truncate(1);
        for _ in 0..10 {
            map.tend_ai_wood();
        }
        let busy = braves
            .iter()
            .filter(|&&b| map.unit(b).unwrap().action != crate::unit::Action::Idle)
            .count();
        assert_eq!(busy, PARTY, "a party of two");
        let home = map.ai_home(TribeId::Red).unwrap();
        let piled = (0..1500).any(|_| {
            map.tick();
            map.wood.iter().any(|w| {
                crate::unit::torus_delta(w.x, home.0).abs() <= 1024
                    && crate::unit::torus_delta(w.z, home.1).abs() <= 1024
            })
        });
        assert!(piled, "the wood put down at home");
    }

    #[test]
    fn a_site_standing_still_200_turns_gets_a_party_to_its_door() {
        let mut map = map();
        let site = map.add_building(crate::building::Building::site(
            crate::building::BuildingKind::Hut { size: 1 },
            TribeId::Red,
            24 * 512,
            20 * 512,
            0,
        ));
        map.ai_set_state(TribeId::Red, state::FETCH_WOOD, true);
        for _ in 0..=STALL_TICKS {
            map.ai_watch_stalls(TribeId::Red);
        }
        assert!(map.ai[0].wood.runs.is_empty(), "not yet");
        map.ai_watch_stalls(TribeId::Red);
        assert_eq!(map.ai[0].wood.runs.len(), 1);
        assert_eq!(map.ai[0].wood.runs[0].deliver, Deliver::Site(site));
    }
}
