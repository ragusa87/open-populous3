//! Reincarnation sites: where each tribe's shaman spawns and respawns.
//! Position is fixed for the whole game: no command moves one. Whether it's currently active can be
//! toggled at runtime (`GameMap::remove_reincarnation`/`restore_reincarnation`, `DO SET_REINCARNATION
//! ON/OFF`, ai-scripts.md) - a disabled site is simply skipped by `GameMap::site_of` and everything
//! built on it (no respawn, not drawn), without losing its place in `GameMap::sites`.

use crate::event::WorldEvent;
use crate::terrain::{DirtyRect, Heightmap};
use crate::time::{Countdown, Tick, Ticks};
use crate::tribes::TribeId;
use crate::unit::{UnitId, UnitKind, isqrt, torus_delta};
use pop3_format::{Level, WORLD_UNITS_PER_CELL};

/// Cells (around the site's own, either axis) whose wildmen join the tribe when its shaman appears.
pub const WELCOME_RANGE: i32 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ReincarnationSite {
    pub owner: TribeId,
    /// Centre in world units (512 per cell), wraps at 65536.
    pub x: u16,
    pub z: u16,
    /// The ground height the site is kept levelled to, every time its shaman spawns or respawns
    /// (rev/worship.md "Reincarnation sites": `tribe+0x915`, measured 127-128 around a site at 128) - a
    /// fixed value captured once (the terrain's own height at the site's cell, before any flattening), not
    /// recomputed from whatever the surrounding ground happens to be at each respawn. `flatten_for_spawn` floors
    /// it at `MIN_SPAWN_HEIGHT` only as a last-resort safety net (a site placed on a sea cell), not as the
    /// everyday target - that was the bug (docs/todo/terrain.md "Terrain", 2026-10-21): flooring a *live average* at a low 32
    /// let an otherwise-dry site read as water once `row_jitter` became a genuine row-scale mover.
    /// `GameMap::restore_reincarnation` is the one exception: re-enabling a disabled site re-reads this
    /// from the live terrain then (unless it's underwater), since the ground may have changed while it
    /// was off.
    pub height: u16,
    /// Whether this tribe's shaman can currently reincarnate here (`GameMap::site_of` skips a disabled
    /// one). Always `true` until `DO SET_REINCARNATION OFF`/`GameMap::remove_reincarnation` disables it.
    pub enabled: bool,
    /// Whether (re)spawning here runs the shaman's build/rebuild ritual (`SiteBuildState`, "Build/rebuild
    /// ritual" below) instead of placing her and the 8 pillars instantly: `true` for a real level
    /// (`sites_from_level`), `false` for every sandbox/generated/dev site (`at_cell`) - so none of the dev
    /// sandboxes (`just shot SHAMAN=...` and the many tests built on them) spend their first ~40 ticks
    /// locked out of a shaman they need usable immediately.
    pub animated: bool,
    /// Tick pillar slot `n` (`SLOTS`) was last (re)built by the ritual, `None` until its shot lands and
    /// settles (`GameMap::fire_site_pillar`, `tend_site_shots`). Meaningless (ignored, `pillar_built`)
    /// when `!animated`: such a site's 8 pillars simply always stand.
    pub pillars: [Option<Tick>; 8],
    /// The turn its pillars started sinking: its tribe went out (`GameMap::tribe_goes_out`); disabled from then.
    #[serde(default)]
    pub sunk: Option<Tick>,
}

/// The 8 pillar slots, cells from the site's cell, in slot order (rev/worship.md "Reincarnation
/// site"): an octagon, 3 cells out on the axes, (2, 2) on the diagonals. The build/rebuild ritual fires
/// its shots in reverse of this order (slot 7 first, slot 0 last).
pub const SLOTS: [(i32, i32); 8] = [
    (0, 3),
    (2, 2),
    (3, 0),
    (2, -2),
    (0, -3),
    (-2, -2),
    (-3, 0),
    (-2, 2),
];

impl ReincarnationSite {
    pub fn at_cell(owner: TribeId, (x, z): (i32, i32), height: u16) -> Self {
        let unit = |c: i32| {
            (c.rem_euclid(128) as u32 * WORLD_UNITS_PER_CELL + WORLD_UNITS_PER_CELL / 2) as u16
        };
        ReincarnationSite {
            owner,
            x: unit(x),
            z: unit(z),
            height,
            enabled: true,
            animated: false,
            pillars: [None; 8],
            sunk: None,
        }
    }

    /// World-unit centre of pillar slot `slot` (`SLOTS`), the shaman's own standard shots aim at during the
    /// build/rebuild ritual.
    pub fn slot_target(&self, slot: u8) -> (u16, u16) {
        let (cx, cz) = self.cell();
        let (dx, dz) = SLOTS[slot as usize];
        let unit = |c: i32| {
            (c.rem_euclid(128) as u32 * WORLD_UNITS_PER_CELL + WORLD_UNITS_PER_CELL / 2) as u16
        };
        (unit(cx + dx), unit(cz + dz))
    }

    /// Tick pillar `slot` last stood up, for the client's rise animation: always `Tick::ZERO` (already
    /// standing, no animation) for a non-animated site - only an `animated` one tracks it live.
    pub fn pillar_built(&self, slot: u8) -> Option<Tick> {
        if !self.animated {
            return Some(Tick::ZERO);
        }
        self.pillars[slot as usize]
    }

    /// Cell containing the site centre.
    /// Whether a wildman standing on `cell` joins this site's tribe when its shaman appears: the
    /// levels place a tribe's first followers as wildmen in the ring of cells around its site
    /// (level 2: 8 around blue's), converted for free, no spell needed.
    pub fn welcomes(&self, cell: (i32, i32)) -> bool {
        let (sx, sz) = self.cell();
        let torus = |a: i32, b: i32| {
            let d = (a - b).rem_euclid(128);
            d.min(128 - d)
        };
        torus(sx, cell.0).max(torus(sz, cell.1)) <= WELCOME_RANGE
    }

    pub fn cell(&self) -> (i32, i32) {
        (
            (self.x as u32 / WORLD_UNITS_PER_CELL) as i32,
            (self.z as u32 / WORLD_UNITS_PER_CELL) as i32,
        )
    }

    /// Where the shaman appears, at game start and after each death.
    pub fn spawn_point(&self) -> (u16, u16) {
        (self.x, self.z)
    }
}

/// Ground made flat around a site when its shaman spawns. The stones stand 1.3 cells out and are
/// ~0.5 wide; the triangles under them have corners up to ~2.9 cells from the centre.
/// For a site without the build ritual, whose shaman comes back on ground levelled at once.
pub const SPAWN_FLAT_RADIUS: i32 = 3;
/// Ring around it pulled halfway towards the flat height, so the platform has no cliff.
pub const SPAWN_BLEND_RADIUS: i32 = 4;
/// The flattened ground is never lower than this: a flooded site comes back as land.
pub const MIN_SPAWN_HEIGHT: u16 = 32;

impl ReincarnationSite {
    /// Height points (cell corners) within `radius` cells of the site centre (the middle of its cell),
    /// with their squared distance in quarter cells (integer, deterministic).
    #[cfg(test)]
    fn corners_within(&self, radius: i32) -> impl Iterator<Item = ((i32, i32), i32)> {
        let (cx, cz) = self.cell();
        let r = radius + 1;
        (-r..=r + 1)
            .flat_map(move |dz| (-r..=r + 1).map(move |dx| (dx, dz)))
            .filter_map(move |(dx, dz)| {
                let d2 = (2 * dx - 1).pow(2) + (2 * dz - 1).pow(2);
                (d2 <= (2 * radius).pow(2)).then_some(((cx + dx, cz + dz), d2))
            })
    }

    /// Level the ground for a spawning shaman: the inner disc takes the site's own fixed `height` (at least
    /// `MIN_SPAWN_HEIGHT`, a last-resort floor, not the everyday target - a site placed on a sea cell), the ring
    /// around is blended halfway.
    pub fn flatten_for_spawn(&self, terrain: &mut Heightmap) -> DirtyRect {
        terrain.level_around_to(
            self.spawn_point(),
            SPAWN_FLAT_RADIUS,
            SPAWN_BLEND_RADIUS,
            self.height.max(MIN_SPAWN_HEIGHT),
        )
    }

    /// The build ritual's ground levelling (`SiteBuildState::Levelling`), its turn `done`: each cell its disc has
    /// reached (`levelled`) moves its height point up to `LEVEL_STEP` towards the site's `height`.
    pub fn level_growing(&self, terrain: &mut Heightmap, done: Ticks) -> DirtyRect {
        let target = self.height.max(MIN_SPAWN_HEIGHT) as i32;
        let cells = self.levelled(done);
        for &(x, z) in &cells {
            let h = terrain.get(x, z) as i32;
            let step = (target - h).clamp(-LEVEL_STEP, LEVEL_STEP);
            terrain.set(x, z, (h + step) as u16);
        }
        DirtyRect::bounding(cells)
    }

    /// The cells the levelling touches on its turn `done`, not wrapped: those of the distance rings 0 to `LEVEL_RINGS`
    /// round the site within its disc, in the rings' own order; a ring's first cell comes twice (`blast::ring_walk`).
    pub fn levelled(&self, done: Ticks) -> Vec<(i32, i32)> {
        let (cx, cz) = self.cell();
        let r = level_radius(done);
        crate::blast::ring_walk(LEVEL_RINGS)
            .into_iter()
            .map(|(dx, dz)| (cx + dx, cz + dz))
            .filter(|&c| self.levelling_reaches(c, r))
            .collect()
    }
}

/// The levelling only touches the 45 cells of the distance rings 0 to this, each moving at most `LEVEL_STEP` a turn
/// (rev/buildings.md "Flattening jobs, levelling and plans" [exe]).
pub const LEVEL_RINGS: u8 = 3;
pub const LEVEL_STEP: i32 = 128;
/// The levelling disc grows this many world units a turn, up to `LEVEL_MAX_RADIUS` (rev/worship.md
/// "Levelling" [exe, measured]).
pub const LEVEL_GROWTH: u32 = 160;
pub const LEVEL_MAX_RADIUS: u32 = 2560;

/// The levelling disc's radius `done` turns in, world units.
pub fn level_radius(done: Ticks) -> u32 {
    (LEVEL_GROWTH * done.get()).min(LEVEL_MAX_RADIUS)
}

impl ReincarnationSite {
    /// Whether the levelling disc of radius `r` (world units) reaches `cell`, tested at its corner as the
    /// original ("Levelling"): the cells on the + side of the site are reached a little before the - side. A
    /// round disc is ours (the trace says "within the radius").
    pub fn levelling_reaches(&self, cell: (i32, i32), r: u32) -> bool {
        let corner = |c: i32| (c * WORLD_UNITS_PER_CELL as i32) as u16;
        let (dx, dz) = (
            torus_delta(self.x, corner(cell.0)) as i64,
            torus_delta(self.z, corner(cell.1)) as i64,
        );
        dx * dx + dz * dz <= (r as i64).pow(2)
    }
}

/// Who spawned a levelling, which sets its two flags (rev/worship.md "Levelling", "The two flags" [exe]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Levelling {
    /// The site's build or rebuild: wildmen converted, enemies untouched.
    Build,
    /// A dead shaman's spirit, 5 turns before her rebirth, her tribe still with people: enemies hurt, nobody
    /// converted.
    Rebirth,
}

impl crate::map::GameMap {
    /// The levelling of `owner`'s site, its turn `done`, on what stands where it reaches (rev/worship.md "Levelling"
    /// [exe]): a `Build`'s wildmen become braves of `owner`; a `Rebirth`'s enemies, not the shaman nor anyone already
    /// panicking, panic and lose half their kind's life; every tree, plant and wood piece not already burning
    /// catches fire, whatever its wood; swamps go. What to apply next.
    pub(crate) fn sweep_levelling(
        &mut self,
        owner: TribeId,
        done: Ticks,
        by: Levelling,
    ) -> Vec<WorldEvent> {
        let Some(site) = self.sites.iter().find(|s| s.owner == owner && s.enabled) else {
            return Vec::new();
        };
        let size = self.terrain.size() as i32;
        let mut cells: Vec<(i32, i32)> = site
            .levelled(done)
            .into_iter()
            .map(|(x, z)| (x.rem_euclid(size), z.rem_euclid(size)))
            .collect();
        cells.sort_unstable();
        cells.dedup();
        let mut events = Vec::new();
        let mut converted: Vec<UnitId> = Vec::new();
        for u in self.units.iter().filter(|u| {
            u.is_alive() && u.in_the_open() && u.inside.is_none() && cells.contains(&u.cell())
        }) {
            match u.kind {
                UnitKind::Wildman if by == Levelling::Build => converted.push(u.id),
                UnitKind::Wildman | UnitKind::Shaman | UnitKind::AngelOfDeath => {}
                _ if by != Levelling::Rebirth
                    || self.tribes.friendly(owner, u.owner)
                    || matches!(u.action, crate::unit::Action::Panicking { .. }) => {}
                kind => {
                    events.push(WorldEvent::Damage {
                        unit: u.id,
                        amount: self.balance.units.life(kind) / 2,
                        kind: crate::effect::DamageKind::Blast,
                        from: Some(owner.into()),
                        by: None,
                    });
                    events.push(WorldEvent::Panic { unit: u.id });
                }
            }
        }
        let cell_at = |x: u16, z: u16| (crate::unit::cell_of(x), crate::unit::cell_of(z));
        let mut burning: Vec<(i32, i32)> = self
            .trees
            .iter()
            .filter(|t| t.burning.is_none())
            .map(|t| t.cell())
            .chain(self.plants.iter().map(|p| cell_at(p.x, p.z)))
            .chain(self.wood.iter().map(|w| cell_at(w.x, w.z)))
            .filter(|c| cells.contains(c))
            .collect();
        burning.sort_unstable();
        burning.dedup();
        events.extend(
            burning
                .into_iter()
                .map(|cell| WorldEvent::BurnCell { cell }),
        );
        let cell_of = crate::unit::cell_of;
        self.effects.retain(|_, e| {
            !matches!(e.kind, crate::effect::EffectKind::Swamp(_))
                || !cells.contains(&(cell_of(e.x), cell_of(e.z)))
        });
        for unit in converted {
            self.change_owner(unit, owner);
        }
        events
    }
}

/// Build/rebuild ritual (rev/worship.md "Build/rebuild ritual"): what an `animated`
/// `ReincarnationSite`'s shaman is doing before she's free, carried on her own `Action::BuildingSite`.
/// Walking to the anchor (state 0) isn't a state of its own here: she always spawns exactly on it (no site
/// relocation, `ReincarnationSite`'s own doc), so that leg is always zero distance.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum SiteBuildState {
    /// 12-turn settle before the ground levelling (state 1).
    Settling(Countdown),
    /// The ground levelling runs: `ReincarnationSite::level_growing` widens its footprint a little more
    /// every tick of this countdown (its own doc: our linear stand-in for the original's growing disc,
    /// docs/todo/terrain.md "Terrain" #302) until the pillars fire (state 2).
    Levelling(Countdown),
    /// One standard shot per pillar slot, one turn apart, slot order 7..0 (state 3). `fired`: how many
    /// have gone out so far.
    Firing { fired: u8 },
}

/// 12-turn settle before the levelling starts (measured).
pub const SETTLE_TICKS: Ticks = Ticks::new(12);
/// The ground levelling's own length (measured, "Levelling" below); only its timing is reproduced here
/// (docs/todo/terrain.md "Terrain" #302), not its growing-disc visual.
pub const LEVEL_TICKS: Ticks = Ticks::new(21);
/// A shot's speed, world units per turn: "the standard shot other spells use" (`blast::FIREBALL_SPEED`'s
/// own doc), 1400.
pub const STANDARD_SHOT_SPEED: i32 = 1400;

impl crate::map::GameMap {
    /// Unit `i`, a shaman firing pillar `slot` of her own `Action::BuildingSite` (state 3): a standard shot
    /// from where she stands to the slot's own target cell.
    pub(crate) fn fire_site_pillar(&mut self, i: usize, slot: u8) {
        let Some(owner) = self.units[i].owner.tribe() else {
            return;
        };
        let Some(site) = self
            .sites
            .iter()
            .find(|s| s.owner == owner && s.enabled && s.animated)
        else {
            return;
        };
        let target = site.slot_target(slot);
        let aim = (
            target.0,
            target.1,
            self.terrain
                .height_at(target.0 as u32, target.1 as u32, WORLD_UNITS_PER_CELL),
        );
        let (at, height) = (
            (self.units[i].x, self.units[i].z),
            self.altitude(&self.units[i]) as i32,
        );
        let id = self.new_id_of();
        self.site_shots.insert(
            id,
            SiteShot {
                owner,
                slot,
                at,
                height,
                aim,
            },
        );
    }

    /// Every site shot flies a turn towards its slot; on arrival any pillar already standing there is
    /// destroyed (a burst) and the new one appears at once (a second burst, a "pop-in" flash) - "nothing
    /// polls per turn to place a pillar" (rev/worship.md "Build/rebuild ritual"): the whole stagger
    /// between slots is pure shot travel time on top of the one-per-turn firing order, same as here.
    pub(crate) fn tend_site_shots(&mut self) -> Vec<WorldEvent> {
        let mut shots = std::mem::take(&mut self.site_shots);
        let mut arrived = Vec::new();
        let mut events = Vec::new();
        for (id, s) in shots.iter_mut() {
            let (at, height, there) = fly(s.at, s.height, s.aim);
            (s.at, s.height) = (at, height);
            if there {
                arrived.push(id);
                let replacing = self
                    .sites
                    .iter()
                    .any(|site| site.owner == s.owner && site.pillars[s.slot as usize].is_some());
                if replacing {
                    events.push(WorldEvent::SpawnEffect(crate::blast::explosion_effect(
                        s.owner, s.at,
                    )));
                }
                events.push(WorldEvent::SitePillarBuilt {
                    owner: s.owner,
                    slot: s.slot,
                });
                events.push(WorldEvent::SpawnEffect(crate::blast::explosion_effect(
                    s.owner, s.at,
                )));
            }
        }
        shots.retain(|id, _| !arrived.contains(&id));
        self.site_shots = shots;
        events
    }
}

/// One of the build/rebuild ritual's own standard shots in flight, from the shaman to one pillar slot.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SiteShot {
    pub owner: TribeId,
    pub slot: u8,
    /// Where it is now: world units and height.
    pub at: (u16, u16),
    pub height: i32,
    /// Where it lands: world units and the ground height there, read once at the shot.
    pub aim: (u16, u16, i32),
}

/// The step a site shot at `at`/`h` makes towards `aim`: its next place, and whether it got there (same
/// shape as `blast::fly`, at the standard shot's own speed instead of a fireball's).
fn fly(at: (u16, u16), h: i32, aim: (u16, u16, i32)) -> ((u16, u16), i32, bool) {
    let (dx, dz, dy) = (
        torus_delta(at.0, aim.0),
        torus_delta(at.1, aim.1),
        aim.2 - h,
    );
    let d2 = (dx as i64).pow(2) + (dz as i64).pow(2) + (dy as i64).pow(2);
    if d2 <= (STANDARD_SHOT_SPEED as i64).pow(2) {
        return ((aim.0, aim.1), aim.2, true);
    }
    let d = isqrt(d2.min(u32::MAX as i64) as u32).max(1) as i32;
    let step = |v: i32| v * STANDARD_SHOT_SPEED / d;
    (
        (
            at.0.wrapping_add(step(dx) as u16),
            at.1.wrapping_add(step(dz) as u16),
        ),
        h + step(dy),
        false,
    )
}

/// One site per tribe, at its shaman's start position; first shaman wins, sorted by owner. `height` is
/// captured once from `terrain`'s own value at the site's cell - the *original*, unmodified level terrain, not
/// recomputed later (`ReincarnationSite::height`'s own doc comment).
pub fn sites_from_level(level: &Level, terrain: &Heightmap) -> Vec<ReincarnationSite> {
    let mut sites: Vec<ReincarnationSite> = Vec::new();
    for t in level.things.iter().filter(|t| t.is_shaman()) {
        let Some(owner) = TribeId::from_u8(t.owner) else {
            continue;
        };
        if !sites.iter().any(|s| s.owner == owner) {
            let height = terrain.get(
                (t.x as u32 / WORLD_UNITS_PER_CELL) as i32,
                (t.z as u32 / WORLD_UNITS_PER_CELL) as i32,
            );
            sites.push(ReincarnationSite {
                owner,
                x: t.x,
                z: t.z,
                height,
                enabled: true,
                animated: true,
                pillars: [None; 8],
                sunk: None,
            });
        }
    }
    sites.sort_by_key(|s| s.owner);
    sites
}

/// Two sites for a generated map: tribe 0 on low inland ground, tribe 1 on the land
/// cell farthest from it on the torus.
pub fn generated_sites(terrain: &Heightmap) -> Vec<ReincarnationSite> {
    let first = terrain.lowland_cell();
    let s = terrain.size() as i32;
    let torus = |a: i32, b: i32| {
        let d = (a - b).rem_euclid(s);
        d.min(s - d)
    };
    let second = (0..s * s)
        .map(|i| (i % s, i / s))
        .filter(|&(x, z)| !terrain.is_water(x, z))
        .max_by_key(|&(x, z)| {
            (
                torus(x, first.0).pow(2) + torus(z, first.1).pow(2),
                -(z * s + x),
            )
        });
    let mut sites = vec![ReincarnationSite::at_cell(
        TribeId::Blue,
        first,
        terrain.get(first.0, first.1),
    )];
    sites.extend(
        second
            .filter(|&c| c != first)
            .map(|c| ReincarnationSite::at_cell(TribeId::Red, c, terrain.get(c.0, c.1))),
    );
    sites
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_levelling_disc_grows_160_a_turn_to_5_cells_and_reaches_the_plus_side_first() {
        assert_eq!(level_radius(Ticks::new(1)), 160);
        assert_eq!(level_radius(Ticks::new(3)), 480);
        assert_eq!(level_radius(Ticks::new(21)), 2560);
        let site = ReincarnationSite::at_cell(TribeId::Blue, (40, 40), 64);
        let first =
            |cell| (1..=21).find(|&t| site.levelling_reaches(cell, level_radius(Ticks::new(t))));
        assert_eq!(
            first((40, 40)),
            Some(3),
            "its own cell's corner is half a cell away on both axes: 362"
        );
        assert!(first((41, 40)) < first((39, 40)), "+ side first");
        assert_eq!(first((47, 40)), None, "past 5 cells");
        let edge = ReincarnationSite::at_cell(TribeId::Blue, (0, 0), 64);
        assert!(
            edge.levelling_reaches((127, 0), level_radius(Ticks::new(6))),
            "across the map's edge: 1.5 cells and half a cell out"
        );
    }

    #[test]
    fn the_levelling_brings_45_cells_to_the_sites_height_128_a_turn_at_most() {
        let mut t = Heightmap::new(128);
        let site = ReincarnationSite::at_cell(TribeId::Blue, (0, 40), 500);
        let mut cells = site.levelled(LEVEL_TICKS);
        cells.sort_unstable();
        cells.dedup();
        assert_eq!(cells.len(), 45);
        assert!(site.levelled(Ticks::new(2)).is_empty(), "not there yet");
        site.level_growing(&mut t, Ticks::new(3));
        assert_eq!(t.get(0, 40), 256, "its own cell comes twice in a turn");
        (4..=LEVEL_TICKS.get()).for_each(|n| {
            site.level_growing(&mut t, Ticks::new(n));
        });
        let level = |t: &Heightmap| {
            (0..128 * 128)
                .filter(|i| t.get(i % 128, i / 128) == 500)
                .count()
        };
        assert_eq!(level(&t), 45, "across the map's edge too");
        assert_eq!(t.get(4, 40), 0, "as steep an edge as the ground makes");
    }

    #[test]
    fn a_rebirth_levelling_panics_enemies_and_a_build_converts_both_burn_and_clear_swamps() {
        use crate::map::GameMap;
        let mut map = GameMap::sandbox_walk();
        map.units.clear();
        map.trees.clear();
        map.sites = vec![ReincarnationSite::at_cell(TribeId::Blue, (30, 30), 100)];
        let at = (31 * 512 + 100, 30 * 512 + 100);
        let foe = map.spawn(TribeId::Red, UnitKind::Brave, at).id;
        let own = map.spawn(TribeId::Blue, UnitKind::Brave, at).id;
        let wild = map
            .spawn(crate::tribes::Owner::Wild, UnitKind::Wildman, at)
            .id;
        let far = map
            .spawn(TribeId::Red, UnitKind::Brave, (36 * 512, 30 * 512))
            .id;
        map.add_effect(crate::swamp::effect(TribeId::Red, at));
        map.wood.push(crate::wood::WoodPiece::new(at.0, at.1));
        let events = map.sweep_levelling(TribeId::Blue, LEVEL_TICKS, Levelling::Rebirth);
        assert!(events.contains(&WorldEvent::Panic { unit: foe }));
        assert!(
            events.contains(&WorldEvent::BurnCell { cell: (31, 30) }),
            "the wood piece"
        );
        assert_eq!(
            events.len(),
            3,
            "one hurt and panicking, one burn: {events:?}"
        );
        assert!(
            [own, far]
                .iter()
                .all(|&u| !events.contains(&WorldEvent::Panic { unit: u }))
        );
        assert_eq!(
            map.unit(wild).unwrap().owner,
            crate::tribes::Owner::Wild,
            "a rebirth converts nobody"
        );
        assert!(map.effects.iter().next().is_none(), "no swamp left");
        map.wood.clear();
        map.apply_events(events);
        assert!(
            map.sweep_levelling(TribeId::Blue, LEVEL_TICKS, Levelling::Rebirth)
                .is_empty(),
            "once while panicking"
        );
        let events = map.sweep_levelling(TribeId::Blue, LEVEL_TICKS, Levelling::Build);
        assert!(events.is_empty(), "a build hurts nobody: {events:?}");
        assert_eq!(
            map.unit(wild).unwrap().owner,
            crate::tribes::Owner::Tribe(TribeId::Blue)
        );
    }

    #[test]
    fn welcomes_the_ring_around_it_across_the_edge() {
        let site = ReincarnationSite::at_cell(TribeId::Blue, (0, 46), 0);
        assert!(site.welcomes((0, 46)) && site.welcomes((127, 45)) && site.welcomes((1, 47)));
        assert!(!site.welcomes((2, 46)) && !site.welcomes((0, 48)));
    }
    use pop3_format::level::{DAT_SIZE, KIND_PERSON, PERSON_SHAMAN};

    fn level_with(things: &[[u8; 7]]) -> Level {
        let mut d = vec![0u8; DAT_SIZE];
        let base = d.len() - 95 - 2000 * 55;
        for (i, t) in things.iter().enumerate() {
            d[base + i * 55..base + i * 55 + 7].copy_from_slice(t);
        }
        Level::parse(&d).unwrap()
    }

    #[test]
    fn one_site_per_tribe_from_shamans() {
        let lvl = level_with(&[
            [PERSON_SHAMAN, KIND_PERSON, 1, 0x00, 0x09, 0x00, 0x1d],
            [2, KIND_PERSON, 0, 0x00, 0x01, 0x00, 0x01],
            [PERSON_SHAMAN, KIND_PERSON, 0, 0x00, 0x11, 0x00, 0xd7],
            [PERSON_SHAMAN, KIND_PERSON, 1, 0x00, 0x20, 0x00, 0x20],
        ]);
        let terrain = Heightmap::from_heights(pop3_format::MAP_SIZE, lvl.heights.clone());
        let sites = sites_from_level(&lvl, &terrain);
        assert_eq!(
            sites,
            vec![
                ReincarnationSite {
                    owner: TribeId::Blue,
                    x: 0x1100,
                    z: 0xd700,
                    height: 0,
                    enabled: true,
                    animated: true,
                    pillars: [None; 8],
                    sunk: None,
                },
                ReincarnationSite {
                    owner: TribeId::Red,
                    x: 0x0900,
                    z: 0x1d00,
                    height: 0,
                    enabled: true,
                    animated: true,
                    pillars: [None; 8],
                    sunk: None,
                },
            ]
        );
        assert_eq!(sites[0].cell(), (8, 107));
    }

    #[test]
    fn sites_from_level_captures_the_original_terrain_height() {
        let lvl = level_with(&[[PERSON_SHAMAN, KIND_PERSON, 0, 0x00, 0x11, 0x00, 0xd7]]);
        let mut terrain = Heightmap::from_heights(pop3_format::MAP_SIZE, lvl.heights.clone());
        terrain.set(8, 107, 200);
        let sites = sites_from_level(&lvl, &terrain);
        assert_eq!(sites[0].height, 200);
    }

    #[test]
    fn at_cell_is_cell_centre_and_wraps() {
        let s = ReincarnationSite::at_cell(TribeId::Yellow, (-1, 3), 0);
        assert_eq!((s.x, s.z), (127 * 512 + 256, 3 * 512 + 256));
        assert_eq!(s.cell(), (127, 3));
        assert_eq!(s.spawn_point(), (s.x, s.z));
    }

    #[test]
    fn spawn_flattens_the_ring_to_the_sites_own_stored_height() {
        // Not a live average of the surrounding ground (the bug, docs/todo/terrain.md "Terrain", 2026-10-21: a flooded site
        // or an unlucky `row_jitter` could then read as water) - the site's own fixed `height`, same every time.
        let mut t = Heightmap::new(32);
        let site = ReincarnationSite::at_cell(TribeId::Blue, (10, 10), 200);
        t.raise((10, 10), 6, 400); // the surrounding ground is quite different from the site's own height
        let before = t.clone();
        site.flatten_for_spawn(&mut t);
        let inner: Vec<_> = site
            .corners_within(SPAWN_FLAT_RADIUS)
            .map(|(c, _)| c)
            .collect();
        assert!(
            inner.iter().all(|&(x, z)| t.get(x, z) == 200),
            "inner disc is flat, at the site's own height"
        );
        assert!(
            inner.contains(&(8, 10)) && inner.contains(&(12, 12)),
            "covers the stone ring"
        );
        assert!(!inner.contains(&(7, 10)));
        let edge = before.get(7, 10);
        assert_eq!(t.get(7, 10), (edge + 200) / 2, "blend ring");
        assert_eq!(t.get(2, 2), before.get(2, 2), "far ground untouched");
    }

    #[test]
    fn flooded_site_becomes_land_across_the_map_edge() {
        let mut t = Heightmap::new(32);
        let site = ReincarnationSite::at_cell(TribeId::Red, (0, 31), 0); // height 0: MIN_SPAWN_HEIGHT's own floor kicks in
        site.flatten_for_spawn(&mut t);
        for (x, z) in [(0, 31), (1, 0), (31, 30), (2, 1)] {
            assert_eq!(t.get(x, z), MIN_SPAWN_HEIGHT, "({x},{z}) wraps and is land");
        }
        assert!(!t.is_water(0, 0));
    }

    #[test]
    fn generated_sites_are_on_land_and_far_apart() {
        let mut t = Heightmap::new(128);
        t.raise((10, 10), 4, 300);
        t.raise((74, 74), 4, 300);
        let sites = generated_sites(&t);
        assert_eq!(sites.len(), 2);
        for s in &sites {
            assert!(!t.is_water(s.cell().0, s.cell().1));
        }
        let (a, b) = (sites[0].cell(), sites[1].cell());
        assert!(
            (a.0 - b.0).abs() > 40 && (a.1 - b.1).abs() > 40,
            "{a:?} {b:?}"
        );
    }

    #[test]
    fn slot_targets_sit_on_the_octagon_around_the_site() {
        let site = ReincarnationSite::at_cell(TribeId::Blue, (10, 20), 0);
        let centre = (10, 20);
        for (slot, &(dx, dz)) in SLOTS.iter().enumerate() {
            assert_eq!(
                site.slot_target(slot as u8),
                ReincarnationSite::at_cell(TribeId::Blue, (centre.0 + dx, centre.1 + dz), 0)
                    .spawn_point()
            );
        }
    }

    #[test]
    fn pillar_built_is_always_up_without_animation_only_tracked_with_it() {
        let plain = ReincarnationSite::at_cell(TribeId::Blue, (10, 10), 0);
        assert_eq!(plain.pillar_built(3), Some(Tick::ZERO));
        let mut animated = ReincarnationSite {
            animated: true,
            ..plain
        };
        assert_eq!(animated.pillar_built(3), None, "not built yet");
        animated.pillars[3] = Some(Tick::from_wire(50));
        assert_eq!(animated.pillar_built(3), Some(Tick::from_wire(50)));
    }

    #[test]
    fn a_site_shot_reaches_its_aim_within_one_turn_at_short_range() {
        assert_eq!(fly((0, 0), 0, (100, 0, 0)), ((100, 0), 0, true));
    }

    #[test]
    fn a_site_shot_steps_at_its_own_speed_towards_a_far_aim() {
        let (at, height, there) = fly((0, 0), 0, (10_000, 0, 0));
        assert_eq!(
            (at, height, there),
            ((STANDARD_SHOT_SPEED as u16, 0), 0, false)
        );
    }
}
