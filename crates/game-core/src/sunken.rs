//! A level's sunken island (level 10, buildings.md "The sunken island"): the level effect "atlantis set" puts the
//! land around it under the sea when the level starts, with what stands on it, and a trigger's "atlantis invoke"
//! brings it back, its buildings a build stage or more short (rev/combat.md "Burning, flooding, attacks and moving
//! ground" [exe]).

use crate::building::{Building, BuildingKind};
use crate::effect::{Effect, EffectKind, GroundShake, TerrainChange};
use crate::event::WorldEvent;
use crate::map::GameMap;
use crate::terrain::DirtyRect;
use crate::time::{Countdown, Ticks};
use crate::tree::Tree;
use crate::tribes::{Owner, TribeId};
use crate::unit::{UnitKind, cell_of};
use pop3_format::Level;
use pop3_format::level::KIND_EFFECT;

/// The level effect "atlantis set".
const EFFECT_SET: u8 = 89;
/// Cells either side of the effect's own: 25 x 25 in all [exe].
pub const REACH: i32 = 12;
/// How many objects it keeps, the others are lost [exe].
const MAX_OBJECTS: usize = 50;
/// How far below its place the land starts, and how much it comes up a turn [exe].
const DEPTH: i32 = 1100;
const RISE_PER_TURN: i32 = 4;
/// Turns it takes to come up [exe].
pub const RISE_TURNS: u32 = (DEPTH / RISE_PER_TURN) as u32;
/// How far its rumble is felt (a guess: the area and a little more).
const SHAKE_RADIUS_CELLS: f32 = 20.0;

/// A person kept under the sea.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
struct Person {
    owner: Owner,
    kind: UnitKind,
    at: (u16, u16),
}

/// What "atlantis set" keeps of the land it sank.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Island {
    /// The effect's place, world units, the middle of its area.
    pub at: (u16, u16),
    /// The heights of its area's points, rows of x from the lowest.
    heights: Vec<u16>,
    buildings: Vec<Building>,
    people: Vec<Person>,
    trees: Vec<Tree>,
    /// Coming up: a second gift changes nothing.
    rising: bool,
}

/// The rise itself, an effect in the middle of the island.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub struct Rise {
    /// Turns done.
    turn: u32,
}

impl Rise {
    pub fn turn(&mut self) -> Vec<WorldEvent> {
        self.turn += 1;
        vec![WorldEvent::Terrain(TerrainChange::IslandRise {
            turn: self.turn,
        })]
    }

    /// Its rumble, stronger as the land comes near the surface (a guess: only "a screen rumble" is traced).
    pub fn ground_shake(&self) -> GroundShake {
        GroundShake {
            radius_cells: SHAKE_RADIUS_CELLS,
            intensity: 0.3 + 0.5 * self.turn as f32 / RISE_TURNS as f32,
        }
    }
}

/// How high a point of height `h` stands `turn` turns into the rise; 0 while under the sea.
fn risen(h: u16, turn: u32) -> u16 {
    (h as i32 - DEPTH + RISE_PER_TURN * turn as i32).clamp(0, h as i32) as u16
}

/// The build stage a building comes back at (`Building::build_stage`): one short, two for a medium or large hut
/// [exe] for the huts; for the others only "one stage's worth" is traced.
fn stage_back(kind: BuildingKind) -> u8 {
    match kind {
        BuildingKind::Hut { size: 1 } => 2,
        BuildingKind::Hut { .. } => 1,
        _ => 3,
    }
}

impl Island {
    fn cell(&self) -> (i32, i32) {
        (cell_of(self.at.0), cell_of(self.at.1))
    }

    /// Its area's height points (cells, unwrapped) with their heights.
    fn points(&self) -> impl Iterator<Item = ((i32, i32), u16)> + '_ {
        let (cx, cz) = self.cell();
        area(cx, cz).zip(self.heights.iter().copied())
    }
}

/// The points of the area round `(cx, cz)`, unwrapped.
fn area(cx: i32, cz: i32) -> impl Iterator<Item = (i32, i32)> {
    (-REACH..=REACH).flat_map(move |dz| (-REACH..=REACH).map(move |dx| (cx + dx, cz + dz)))
}

/// Whether world point `at` is in the area round cell `(cx, cz)` of a map of `size` cells.
fn within((cx, cz): (i32, i32), at: (u16, u16), size: i32) -> bool {
    let near = |c: i32, p: u16| (cell_of(p) - c + REACH).rem_euclid(size) <= 2 * REACH;
    near(cx, at.0) && near(cz, at.1)
}

impl GameMap {
    /// The land round the level's "atlantis set" effect goes under the sea before the game starts, if it has one.
    pub(crate) fn with_sunken_island(mut self, level: &Level) -> Self {
        let set = level
            .things
            .iter()
            .find(|t| t.kind == KIND_EFFECT && t.model == EFFECT_SET);
        if let Some(t) = set {
            self.sink_island((t.x, t.z));
        }
        self
    }

    /// Keeps the land round `at` and what stands on it, then sinks it: buildings first, then people (never a
    /// shaman [ours]), then trees, `MAX_OBJECTS` in all; its plants are gone [ours].
    pub(crate) fn sink_island(&mut self, at: (u16, u16)) {
        let size = self.terrain.size() as i32;
        let cell = (cell_of(at.0), cell_of(at.1));
        let inside = |p: (u16, u16)| within(cell, p, size);
        let heights = area(cell.0, cell.1)
            .map(|(x, z)| self.terrain.get(x, z))
            .collect();
        let mut room = MAX_OBJECTS;
        let mut take = move || {
            let fits = room > 0;
            room -= fits as usize;
            fits
        };
        let mut island = Island {
            at,
            heights,
            buildings: Vec::new(),
            people: Vec::new(),
            trees: Vec::new(),
            rising: false,
        };
        while let Some(i) = self.buildings.iter().position(|b| inside(b.centre())) {
            if take() {
                island.buildings.push(self.buildings[i].clone());
            }
            self.remove_building(i);
        }
        self.units.retain(|u| {
            let sinks = u.kind != UnitKind::Shaman && inside((u.x, u.z));
            if sinks && take() {
                island.people.push(Person {
                    owner: u.owner,
                    kind: u.kind,
                    at: (u.x, u.z),
                });
            }
            !sinks
        });
        self.trees.retain(|t| {
            let sinks = inside((t.x, t.z));
            if sinks && take() {
                island.trees.push(t.clone());
            }
            !sinks
        });
        self.plants.retain(|p| !inside((p.x, p.z)));
        for (x, z) in area(cell.0, cell.1) {
            self.terrain.set(x, z, 0);
        }
        self.sunken = Some(island);
        self.update_walls();
    }

    /// "Atlantis invoke": what was built in the area since is destroyed and the island starts coming up, its
    /// buildings now `tribe`'s.
    pub(crate) fn raise_sunken_island(&mut self, tribe: TribeId) {
        let Some(island) = self.sunken.as_mut().filter(|i| !i.rising) else {
            return;
        };
        island.rising = true;
        for b in &mut island.buildings {
            b.owner = Owner::Tribe(tribe);
        }
        let (at, cell) = (island.at, island.cell());
        let size = self.terrain.size() as i32;
        let standing: Vec<WorldEvent> = self
            .buildings
            .iter()
            .filter(|b| within(cell, b.centre(), size))
            .map(|b| WorldEvent::Destroy { building: b.id })
            .collect();
        self.apply_events(standing);
        self.add_effect(Effect::new(
            tribe,
            at,
            Countdown::new(Ticks::new(RISE_TURNS)),
            EffectKind::IslandRise(Rise::default()),
        ));
    }

    /// The island `turn` turns into its rise: its land, never lowering what is there (a land bridge up to it
    /// stays) [ours], and what stands on it as soon as its own ground is dry [ours: the original has it there under
    /// the sea already]. The ground it changed.
    pub(crate) fn island_rises(&mut self, turn: u32) -> Option<DirtyRect> {
        let mut island = self.sunken.take()?;
        let last = turn >= RISE_TURNS;
        let mut changed = Vec::new();
        for (p, h) in island.points() {
            let up = risen(h, turn);
            if up > self.terrain.get(p.0, p.1) {
                self.terrain.set(p.0, p.1, up);
                changed.push(p);
            }
        }
        if changed.is_empty() && !last {
            self.sunken = Some(island);
            return None;
        }
        let dry = |map: &GameMap, at| last || island_dry(map, at);
        let (now, later): (Vec<_>, Vec<_>) = std::mem::take(&mut island.buildings)
            .into_iter()
            .partition(|b| {
                last || b
                    .ground_points()
                    .iter()
                    .all(|&(x, z)| self.terrain.get(x, z) > 0)
            });
        island.buildings = later;
        for b in now {
            self.building_back(b);
        }
        let (now, later): (Vec<_>, Vec<_>) = std::mem::take(&mut island.people)
            .into_iter()
            .partition(|p| dry(self, p.at));
        island.people = later;
        for p in now {
            self.spawn(p.owner, p.kind, p.at);
        }
        let (now, later): (Vec<_>, Vec<_>) = std::mem::take(&mut island.trees)
            .into_iter()
            .partition(|t| dry(self, (t.x, t.z)));
        island.trees = later;
        self.trees.extend(now);
        self.update_walls();
        if !last {
            self.sunken = Some(island);
        }
        (!changed.is_empty()).then(|| DirtyRect::bounding(changed))
    }

    /// `b` stands again, short of wood (`stage_back`): whoever is near repairs it as any damaged building.
    fn building_back(&mut self, b: Building) {
        let target = stage_back(b.kind);
        let id = self.add_building(b);
        let i = self.building_index(id).expect("just added");
        let b = &mut self.buildings[i];
        while b.used > 1 && b.build_stage() > target {
            b.used -= 1;
        }
    }
}

/// Whether the ground at `at` is out of the sea.
fn island_dry(map: &GameMap, at: (u16, u16)) -> bool {
    map.terrain.height_at(at.0 as u32, at.1 as u32, 512) > 0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::terrain::Heightmap;

    const MID: (u16, u16) = (64 * 512 + 256, 6 * 512 + 256);

    fn at(dx: i32, dz: i32) -> (u16, u16) {
        let p = |c: u16, d: i32| (c as i32 + d * 512).rem_euclid(1 << 16) as u16;
        (p(MID.0, dx), p(MID.1, dz))
    }

    /// A low island across the map's seam with two huts, a tower, a wildman and a tree on it, and a brave and a hut
    /// well away from it.
    fn island() -> GameMap {
        let mut map = GameMap::bare("t", Heightmap::new(128), Vec::new());
        for (x, z) in area(64, 48) {
            map.terrain.set(x, z, 100);
        }
        for (x, z) in area(64, 6) {
            let far = (x - 64).abs().max((z - 6).abs());
            map.terrain.set(x, z, if far > 9 { 0 } else { 100 });
        }
        let blue = Owner::Tribe(TribeId::Blue);
        for (kind, (x, z)) in [
            (BuildingKind::Hut { size: 1 }, at(-5, -5)),
            (BuildingKind::Hut { size: 3 }, at(4, -7)),
            (BuildingKind::DrumTower, at(0, 0)),
            (BuildingKind::Hut { size: 1 }, at(0, 40)),
        ] {
            map.add_building(Building::new(kind, blue, x, z, 0));
        }
        map.spawn(Owner::Wild, UnitKind::Wildman, at(3, 3));
        map.spawn(blue, UnitKind::Brave, at(0, 45));
        map.trees.push(Tree::new((60, 8), 0, 100));
        map
    }

    #[test]
    fn the_island_sinks_with_what_stands_on_it_and_nothing_else() {
        let mut map = island();
        map.sink_island(MID);
        assert!(area(64, 6).all(|(x, z)| map.terrain.get(x, z) == 0));
        assert_eq!((map.buildings.len(), map.units.len()), (1, 1));
        assert_eq!(map.units[0].kind, UnitKind::Brave);
        assert!(map.trees.is_empty());
    }

    #[test]
    fn a_gift_brings_it_back_over_275_turns_its_buildings_short_of_wood() {
        let mut map = island();
        let before = map.terrain.clone();
        map.sink_island(MID);
        map.raise_sunken_island(TribeId::Red);
        for _ in 0..RISE_TURNS - 26 {
            map.tick();
        }
        assert_eq!(map.terrain.get(64, 6), 0, "still under the sea");
        assert_eq!(map.buildings.len(), 1);
        map.tick();
        assert_eq!(map.terrain.get(64, 6), 0);
        map.tick();
        assert_eq!(map.terrain.get(64, 6), 4, "4 a turn");
        assert_eq!(map.buildings.len(), 4, "there with their ground");
        for _ in 0..24 {
            map.tick();
        }
        for (x, z) in area(64, 6) {
            assert_eq!(map.terrain.get(x, z), before.get(x, z), "{x} {z}");
        }
        let back: Vec<_> = map.buildings[1..]
            .iter()
            .map(|b| (b.kind, b.owner, b.build_stage()))
            .collect();
        let red = Owner::Tribe(TribeId::Red);
        assert_eq!(
            back,
            [
                (BuildingKind::Hut { size: 1 }, red, 2),
                (BuildingKind::Hut { size: 3 }, red, 1),
                (BuildingKind::DrumTower, red, 3),
            ]
        );
        assert!(map.buildings[1..].iter().all(|b| b.wood_wanted() > 0));
        let wild = map.units.iter().find(|u| u.kind == UnitKind::Wildman);
        assert_eq!(wild.map(|u| u.owner), Some(Owner::Wild));
        assert_eq!(map.trees.len(), 1);
        assert!(map.sunken.is_none());
    }

    #[test]
    fn land_made_meanwhile_stays_and_a_building_on_it_is_destroyed() {
        let mut map = island();
        map.sink_island(MID);
        for (x, z) in area(64, 6).filter(|p| p.0 > 72) {
            map.terrain.set(x, z, 60);
        }
        let (x, z) = at(10, 0);
        let hut = map.add_building(Building::new(
            BuildingKind::Hut { size: 1 },
            TribeId::Red,
            x,
            z,
            0,
        ));
        map.raise_sunken_island(TribeId::Blue);
        assert!(map.building(hut).is_none());
        for _ in 0..RISE_TURNS {
            map.tick();
        }
        assert_eq!(map.terrain.get(75, 6), 60, "a bridge up to it");
        assert_eq!(map.terrain.get(73, 6), 100);
    }

    #[test]
    fn a_second_gift_or_none_sunken_changes_nothing() {
        let mut map = island();
        map.raise_sunken_island(TribeId::Blue);
        assert_eq!(map.effects.len(), 0);
        map.sink_island(MID);
        map.raise_sunken_island(TribeId::Blue);
        map.raise_sunken_island(TribeId::Blue);
        assert_eq!(map.effects.len(), 1);
    }
}
