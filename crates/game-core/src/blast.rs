//! The simple blast (rev/spells.md "Components", "Blast push and flight"), an effect
//! (`effect::EffectKind::SimpleBlast`): 3 turns, each walking the rings of cells around its own cell out to ring 2, 4
//! then 5 (`BlastConfig::rings`), in the original's ring order (`ring_walk`: each ring's first cell, straight +z,
//! comes twice, but the last ring's). Everyone in a walked cell but the caster's own shaman and angels is pushed (`push_from`), each visit
//! adding to its velocity: a hostile one every turn, with `DAMAGE_PERSON` each visit; a friendly one (own, allied or
//! wild, never hurt) only on the last turn, at most `BLAST_FRIEND_AFFECT` visits. A pushed person moves two steps
//! of its velocity on each turn it is pushed (`Unit::blast_pushed`, `physics::launch`), so it flies on between the
//! blast's turns and is pushed less, or not found, on the next. Each turn every vehicle in
//! the turn's radius takes `DAMAGE_PERSON` too (`GameMap::damage_vehicle` spares the caster's tribe;
//! rev/vehicles.md "Life, damage and destruction"). Every building whose centre ever enters that radius takes
//! `DAMAGE_BLDG` wear once (confirmed: unlike people/vehicles, not repeated every turn it stays in range), feeding
//! the same accumulator hacking and firewarrior bolts do (combat.md "Attacking a building"). In the tutorial,
//! Blast's own blast is the lethal short one (`BlastConfig::TUTORIAL`).
//!
//! Once the fireball lands, its own cast chain spawns this blast alongside two siblings (rev/fire.md
//! "Blast's own cast chain", `impact_events`): the burn cell (a tree there catches fire, or else a short ground
//! fire) and a short explosion burst (`explosion_effect`), purely cosmetic.

use crate::building::{Building, BuildingId};
use crate::effect::{DamageKind, Effect, EffectKind};
use crate::event::{PushKind, WorldEvent};
use crate::id::Registry;
use crate::motion::Velocity;
use crate::terrain::Heightmap;
use crate::time::{Countdown, Ticks};
use crate::tribes::{Owner, Tribes};
use crate::unit::{Unit, UnitKind, isqrt, torus_delta};
use crate::vehicle::Vehicle;
use pop3_format::WORLD_UNITS_PER_CELL;

/// Radius of each turn, in world units: the panicking blast's (`panicking_blast`), the simple blast's own campaign
/// rings (`BlastConfig::rings`) in world units.
pub const RADII: [u32; 3] = [
    2 * WORLD_UNITS_PER_CELL,
    4 * WORLD_UNITS_PER_CELL,
    5 * WORLD_UNITS_PER_CELL,
];
/// The push fades to 0 this far from the centre (2.5 cells; the panicking blast's reach too).
pub const PUSH_RANGE: u32 = 1280;
/// The push at the centre: outwards in world units per tick, up in height units per tick; it fades to 0 at
/// `PUSH_RANGE`.
pub const PUSH_OUT: i32 = 140;
pub const PUSH_UP: i32 = 98;
/// `BLAST_DAMAGE_PERSON` (exe 50, not in the file): each turn, to each person in the radius.
pub const DAMAGE_PERSON: u16 = 50;
/// `BLAST_DAMAGE_BLDG` (exe 40, rev/spells.md "Components"/"Attacking a building"): once, to each building
/// the blast ever reaches, feeding its wear accumulator.
pub const DAMAGE_BLDG: u16 = 40;
/// `BLAST_FRIEND_AFFECT` (exe 5): at most this many pushes of friendly people, on the last turn only, a person
/// visited twice counting twice ("Blast push and flight").
pub const BLAST_FRIEND_AFFECT: u8 = 5;
/// Turns of a simple blast.
pub const TURNS: u8 = 3;

/// One blast instance's numbers ("Blast push and flight": per-instance, set by whoever makes the blast).
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct BlastConfig {
    /// Where the push fades to 0, world units.
    pub reach: u32,
    /// The last ring walked: the first turn walks rings 0..=2, each turn 2 more, up to this.
    pub max_ring: u8,
    pub push_out: i32,
    pub push_up: i32,
    /// A hostile person hit dies (life + 1 damage) instead of losing `DAMAGE_PERSON`.
    pub lethal: bool,
}

impl BlastConfig {
    pub const CAMPAIGN: BlastConfig = BlastConfig {
        reach: PUSH_RANGE,
        max_ring: 5,
        push_out: PUSH_OUT,
        push_up: PUSH_UP,
        lethal: false,
    };
    /// The tutorial flag's branch ("Campaign progress and the tutorial flag", "simple blast"): 1 cell, rings 0..=2
    /// every turn, a low hop, lethal.
    pub const TUTORIAL: BlastConfig = BlastConfig {
        reach: WORLD_UNITS_PER_CELL,
        max_ring: 2,
        push_out: PUSH_OUT,
        push_up: 30,
        lethal: true,
    };

    /// The last ring walked on turn `turn` (0-based): 2, 4, 5 in the campaign.
    pub fn rings(&self, turn: u8) -> u8 {
        (2 + 2 * turn).min(self.max_ring)
    }
}

impl Default for BlastConfig {
    fn default() -> Self {
        BlastConfig::CAMPAIGN
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SimpleBlast {
    /// Turns done.
    turn: u8,
    config: BlastConfig,
    /// Buildings already charged `DAMAGE_BLDG`: it is once per building, not every turn it stays in range.
    worn: Vec<BuildingId>,
}

/// A blast cast by tribe `owner` at `at` (world units).
pub fn effect(owner: impl Into<Owner>, at: (u16, u16)) -> Effect {
    effect_with(owner, at, BlastConfig::CAMPAIGN)
}

/// A blast with `config`'s numbers.
pub fn effect_with(owner: impl Into<Owner>, at: (u16, u16), config: BlastConfig) -> Effect {
    Effect::new(
        owner,
        at,
        Countdown::new(Ticks::new(TURNS as u32)),
        EffectKind::SimpleBlast(SimpleBlast {
            config,
            ..SimpleBlast::default()
        }),
    )
}

/// Blast's own blast on this map: the tutorial's lethal one while the tutorial runs (`GameMap::tutorial`). Only
/// Blast's: whether the other makers of a simple blast (lightning, vehicles, whirlwind) read the flag too is not
/// traced, a guess.
pub fn spell_config(tutorial: bool) -> BlastConfig {
    if tutorial {
        BlastConfig::TUTORIAL
    } else {
        BlastConfig::CAMPAIGN
    }
}

/// The cell offsets of rings 0..=`last` in the order the original's distance-ring iterator gives them
/// ("Blast push and flight"): ring k holds the offsets at distance [k, k + 1), clockwise from (0, +k) through +x;
/// its first cell comes again when the walk moves on to the next ring (the iterator's quirk), never after the last
/// one. The original reads these rings from MWSEARCH.DAT; computed here, they are the same cells in the same order
/// (rev/spells.md "Blast push and flight": ring r = floor(sqrt(dx² + dz²)) == r, by angle, no ties).
pub fn ring_walk(last: u8) -> Vec<(i32, i32)> {
    let mut walk = Vec::new();
    let r = last as i32 + 1;
    for k in 0..=last as i32 {
        let mut ring: Vec<(i32, i32)> = (-r..=r)
            .flat_map(|dz| (-r..=r).map(move |dx| (dx, dz)))
            .filter(|&(dx, dz)| (k * k..(k + 1) * (k + 1)).contains(&(dx * dx + dz * dz)))
            .collect();
        ring.sort_by_key(|&(dx, dz)| (clockwise_from_z(dx, dz), dx * dx + dz * dz));
        let first = ring[0];
        walk.extend(ring);
        if k < last as i32 {
            walk.push(first);
        }
    }
    walk
}

/// A sort key for the heading of `(dx, dz)`, clockwise from +z (0) through +x: exact, integers only.
pub(crate) fn clockwise_from_z(dx: i32, dz: i32) -> (u8, i64) {
    let (quadrant, a, b) = match (dx >= 0, dz > 0) {
        (true, true) => (0, dx, dz),
        (true, false) => (1, -dz, dx),
        (false, false) => (2, -dx, -dz),
        (false, true) => (3, dz, -dx),
    };
    (quadrant, (a as i64) * 1_000_000 / ((a + b).max(1) as i64))
}

/// Blast's own impact burst (rev/fire.md "Blast's own cast chain": effect 7/0x26, "explosion 1" - a
/// 30-frame alpha sprite, hfx 1099-1128, sound 0xB2 and the same dynamic ground-light call the flying shot itself
/// carries), an effect only seen: it does nothing to the world, the client draws it for its length
/// (`blast_impact.rs` [client]).
pub const EXPLOSION_TICKS: Ticks = Ticks::new(9);

/// Effect 39, "explosion 2", a trigger's gift (rev/worship.md "Worship: ... gift effects"): hfx 1108 at ground
/// height for 12 turns, sound 0xB2, a light, no damage; drawn as the same burst (`EffectKind::Explosion`).
pub const EXPLOSION_2_TICKS: Ticks = Ticks::new(12);

/// The burst lit by tribe `owner` at `at` (world units).
pub fn explosion_effect(owner: impl Into<Owner>, at: (u16, u16)) -> Effect {
    Effect::new(
        owner,
        at,
        Countdown::new(EXPLOSION_TICKS),
        EffectKind::Explosion,
    )
}

/// The sibling effects Blast's own cast chain spawns alongside the damaging blast once the fireball lands
/// (rev/fire.md "Blast's own cast chain"): the burn cell (a tree there catches fire, or else a short
/// ground fire) and the explosion burst. Still missing from this list: the plain grey smoke puff (7/0x03, 4-turn
/// life) the chain also spawns - a generic trail/puff primitive shared with the firewarrior's own bolt and other
/// shots, not modelled yet (docs/todo/spells.md "Shots").
pub fn impact_events(
    owner: impl Into<Owner>,
    at: (u16, u16),
    flammable: impl Fn((i32, i32)) -> bool,
) -> Vec<WorldEvent> {
    let owner = owner.into();
    vec![
        crate::ground_fire::burn_cell(owner, at, flammable),
        WorldEvent::SpawnEffect(explosion_effect(owner, at)),
    ]
}

pub type FireballId = crate::id::Id<Fireball>;

/// Blast's own fireball shot, flying from the shaman to the cast point before the blast lands
/// ("From cast to effect" [exe]): `FIREBALL_SPEED` (1000) world units per turn, a straight 3D line, no homing or
/// shield deflection - the general shot machinery every other spell shares (homing, the shield-deflection repeat)
/// is left for a later round (docs/todo/spells.md "Shots").
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Fireball {
    pub owner: Owner,
    /// Where it is now: world units and height.
    pub at: (u16, u16),
    pub height: i32,
    /// Where it lands: world units and the ground height there, read once at cast.
    pub aim: (u16, u16, i32),
}

/// `8/4`'s own speed ("From cast to effect" [exe]; the standard shot other spells use, 1400, is out of scope here).
pub const FIREBALL_SPEED: i32 = 1000;

/// A fireball cast by `owner`, starting at the shaman's own position (`from`, `height`) and flying to `at`, whose
/// ground height is `ground_at`.
pub fn fireball(
    owner: impl Into<Owner>,
    from: (u16, u16),
    height: i32,
    at: (u16, u16),
    ground_at: i32,
) -> Fireball {
    Fireball {
        owner: owner.into(),
        at: from,
        height,
        aim: (at.0, at.1, ground_at),
    }
}

/// The step a fireball at `at`/`h` makes towards `aim`: its next place, and whether it got there.
pub fn fly(at: (u16, u16), h: i32, aim: (u16, u16, i32)) -> ((u16, u16), i32, bool) {
    let (dx, dz, dy) = (
        torus_delta(at.0, aim.0),
        torus_delta(at.1, aim.1),
        aim.2 - h,
    );
    let d2 = (dx as i64).pow(2) + (dz as i64).pow(2) + (dy as i64).pow(2);
    if d2 <= (FIREBALL_SPEED as i64).pow(2) {
        return ((aim.0, aim.1), aim.2, true);
    }
    let d = isqrt(d2.min(u32::MAX as i64) as u32).max(1) as i32;
    let step = |v: i32| v * FIREBALL_SPEED / d;
    (
        (
            at.0.wrapping_add(step(dx) as u16),
            at.1.wrapping_add(step(dz) as u16),
        ),
        h + step(dy),
        false,
    )
}

impl crate::map::GameMap {
    /// Every Blast fireball flies a turn towards its target; those arriving spawn the blast and are gone.
    pub(crate) fn tend_fireballs(&mut self) -> Vec<WorldEvent> {
        let mut fireballs = std::mem::take(&mut self.fireballs);
        let mut arrived = Vec::new();
        let mut events = Vec::new();
        for (id, f) in fireballs.iter_mut() {
            let (at, height, there) = fly(f.at, f.height, f.aim);
            (f.at, f.height) = (at, height);
            if there {
                arrived.push(id);
                events.push(WorldEvent::SpawnEffect(effect_with(
                    f.owner,
                    f.at,
                    spell_config(self.tutorial),
                )));
                events.extend(impact_events(f.owner, f.at, |c| self.flammable(c)));
            }
        }
        fireballs.retain(|id, _| !arrived.contains(&id));
        self.fireballs = fireballs;
        events
    }
}

impl SimpleBlast {
    /// Its current (or, between ticks, next) turn's last ring, cells: for the debug overlay, `None` once it's run
    /// its course.
    pub fn radius_cells(&self) -> Option<f32> {
        (self.turn < TURNS).then(|| self.config.rings(self.turn) as f32 + 1.0)
    }

    pub fn config(&self) -> BlastConfig {
        self.config
    }

    /// One turn of the blast at `at` cast by `owner`: the pushes and damage it deals now. Every push of the turn
    /// comes before its damage: a person killed by the tutorial's lethal hit on its first visit still gets its
    /// second push, as measured (a 3-turn hop of 2 pushes).
    pub fn turn(
        &mut self,
        at: (u16, u16),
        owner: Owner,
        units: &[Unit],
        vehicles: &Registry<Vehicle>,
        buildings: &[Building],
        terrain: &Heightmap,
        tribes: &Tribes,
    ) -> Vec<WorldEvent> {
        if self.turn >= TURNS {
            return Vec::new();
        }
        let config = self.config;
        let last_ring = config.rings(self.turn);
        let last_turn = self.turn + 1 == TURNS;
        self.turn += 1;
        let radius = (last_ring as u32 + 1) * WORLD_UNITS_PER_CELL;
        let centre = (crate::unit::cell_of(at.0), crate::unit::cell_of(at.1));
        let near: Vec<&Unit> = units
            .iter()
            .filter(|u| {
                u.is_alive()
                    && u.in_the_open()
                    && offset(at, (u.x, u.z)).2 <= radius + 2 * WORLD_UNITS_PER_CELL
            })
            .collect();
        let mut pushes = Vec::new();
        let mut damage = Vec::new();
        let mut friends_pushed = 0u8;
        for (dx, dz) in ring_walk(last_ring) {
            let cell = (centre.0 + dx, centre.1 + dz);
            for u in near.iter().filter(|u| same_cell(u.cell(), cell)) {
                // A *ghost* shaman is never exempt (docs/plans/ghost.md: "has no real body").
                let casters_shaman =
                    u.owner == owner && u.kind == UnitKind::Shaman && !u.statuses.ghost;
                if casters_shaman || u.kind == UnitKind::AngelOfDeath {
                    continue;
                }
                let friendly = u.owner == Owner::Wild || tribes.same_team(owner, u.owner);
                if friendly && !(last_turn && friends_pushed < BLAST_FRIEND_AFFECT) {
                    continue;
                }
                friends_pushed += friendly as u8;
                let vel = push_from(terrain, at, (u.x, u.z), &config);
                pushes.push(WorldEvent::Push {
                    unit: u.id,
                    vel,
                    kind: PushKind::Blast { centre: at },
                });
                if !friendly {
                    let amount = if config.lethal {
                        u.health.current().saturating_add(1)
                    } else {
                        DAMAGE_PERSON
                    };
                    damage.push(WorldEvent::Damage {
                        unit: u.id,
                        amount,
                        kind: DamageKind::Blast,
                        from: Some(owner),
                    });
                }
            }
        }
        let mut events = pushes;
        events.extend(damage);
        for (vehicle, _) in vehicles
            .iter()
            .filter(|(_, v)| offset(at, (v.x, v.z)).2 <= radius)
        {
            events.push(WorldEvent::DamageVehicle {
                vehicle,
                amount: DAMAGE_PERSON,
                from: owner,
            });
        }
        let newly_reached: Vec<BuildingId> = buildings
            .iter()
            .filter(|b| offset(at, b.centre()).2 <= radius && !self.worn.contains(&b.id))
            .map(|b| b.id)
            .collect();
        for building in newly_reached {
            events.push(WorldEvent::Wear {
                building,
                amount: DAMAGE_BLDG,
                from: Some(owner),
            });
            self.worn.push(building);
        }
        events
    }
}

/// Whether two cells are the same, around the torus.
fn same_cell(a: (i32, i32), b: (i32, i32)) -> bool {
    let n = pop3_format::MAP_SIZE as i32;
    a.0.rem_euclid(n) == b.0.rem_euclid(n) && a.1.rem_euclid(n) == b.1.rem_euclid(n)
}

/// One push of the simple blast at `at` on someone at `pos` ("Blast push and flight"): straight away from the
/// centre (toward -z on it: the original's atan2 of (0, 0) is 0, half a turn added), `push_out × f` scaled by the
/// slope ahead, `push_up × f` up, f = (reach - d) / reach, d capped at `reach`: zero beyond it, still a push.
pub fn push_from(
    terrain: &Heightmap,
    at: (u16, u16),
    pos: (u16, u16),
    config: &BlastConfig,
) -> Velocity {
    let (dx, dz, d) = offset(at, pos);
    let fade = config.reach.saturating_sub(d) as i32;
    let reach = config.reach as i32;
    let (dx, dz, d) = if d == 0 { (0, -1, 1) } else { (dx, dz, d) };
    let out = slope_factor(terrain, pos, dx, dz, d, config.push_out * fade / reach);
    let along = |delta: i32| (out * delta / d as i32) as i16;
    Velocity::new(along(dx), (config.push_up * fade / reach) as i16, along(dz))
}

/// Horizontal distance from `at` to `pos` (torus-wrapped), and the raw deltas it came from.
fn offset(at: (u16, u16), pos: (u16, u16)) -> (i32, i32, u32) {
    let (dx, dz) = (torus_delta(at.0, pos.0), torus_delta(at.1, pos.1));
    (
        dx,
        dz,
        isqrt(dx.unsigned_abs().pow(2) + dz.unsigned_abs().pow(2)),
    )
}

/// The push on someone at `pos` from a blast at `at`, None beyond `reach`: away from the centre (straight up on it),
/// `(PUSH_RANGE - d) / PUSH_RANGE` of the full push at distance `d`.
pub fn push(at: (u16, u16), pos: (u16, u16), reach: u32) -> Option<Velocity> {
    let (dx, dz, d) = offset(at, pos);
    if d > reach {
        return None;
    }
    let fade = PUSH_RANGE.saturating_sub(d) as i32;
    let out = PUSH_OUT * fade / PUSH_RANGE as i32;
    let along = |delta: i32| {
        if d == 0 {
            0
        } else {
            (out * delta / d as i32) as i16
        }
    };
    Some(Velocity::new(
        along(dx),
        (PUSH_UP * fade / PUSH_RANGE as i32) as i16,
        along(dz),
    ))
}

/// `out`, scaled by how the ground rises or falls 32 world units ahead along the push direction `(dx, dz)` at
/// distance `d`: about ×1.06 on flat ground, up to ×2 where it falls away, floored at 3 against a rising slope
/// (rev/spells.md "Blast push and flight": `len ± len × clamp(|h|, 1, 16) / 16`, at least 3).
fn slope_factor(terrain: &Heightmap, pos: (u16, u16), dx: i32, dz: i32, d: u32, out: i32) -> i32 {
    if d == 0 || out == 0 {
        return out;
    }
    let (ox, oz) = (32 * dx / d as i32, 32 * dz / d as i32);
    let ahead = (
        pos.0.wrapping_add(ox as i16 as u16),
        pos.1.wrapping_add(oz as i16 as u16),
    );
    let here = terrain.height_at(pos.0 as u32, pos.1 as u32, WORLD_UNITS_PER_CELL);
    let there = terrain.height_at(ahead.0 as u32, ahead.1 as u32, WORLD_UNITS_PER_CELL);
    let h = here - there;
    let magnitude = h.unsigned_abs().clamp(1, 16) as i32;
    (if h >= 0 {
        out + out * magnitude / 16
    } else {
        out - out * magnitude / 16
    })
    .max(3)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::id::Id;
    use crate::tribes::TribeId;
    use pop3_format::MAP_SIZE;

    fn flat() -> Heightmap {
        Heightmap::new(MAP_SIZE)
    }

    #[test]
    fn pushes_away_and_up_fading_with_distance() {
        let at = (1000, 1000);
        assert_eq!(
            push(at, at, PUSH_RANGE),
            Some(Velocity::new(0, 98, 0)),
            "straight up on the centre"
        );
        assert_eq!(
            push(at, (1640, 1000), PUSH_RANGE),
            Some(Velocity::new(70, 49, 0)),
            "half way: half the push"
        );
        assert_eq!(
            push(at, (1000, 360), PUSH_RANGE),
            Some(Velocity::new(0, 49, -70))
        );
        assert_eq!(
            push(at, (1000 + 1280, 1000), PUSH_RANGE),
            Some(Velocity::ZERO),
            "the edge"
        );
        assert_eq!(push(at, (1000 + 1281, 1000), PUSH_RANGE), None);
        assert_eq!(
            push((10, 0), (65500, 0), PUSH_RANGE).map(|v| v.x < 0),
            Some(true),
            "across the map's edge"
        );
    }

    fn tribes() -> Tribes {
        Tribes::from_owners([TribeId::Blue, TribeId::Red])
    }

    /// The tribe `owner`'s blast at `at`, all 3 turns: each turn's events.
    fn run_blast(at: (u16, u16), config: BlastConfig, units: &[Unit]) -> Vec<Vec<WorldEvent>> {
        let mut blast = SimpleBlast {
            config,
            ..SimpleBlast::default()
        };
        let (vehicles, terrain) = (Registry::default(), flat());
        let turns = (0..=TURNS)
            .map(|_| {
                blast.turn(
                    at,
                    Owner::Tribe(TribeId::Blue),
                    units,
                    &vehicles,
                    &[],
                    &terrain,
                    &tribes(),
                )
            })
            .collect::<Vec<_>>();
        assert!(turns[TURNS as usize].is_empty(), "over after 3 turns");
        turns[..TURNS as usize].to_vec()
    }

    fn pushed(events: &[WorldEvent]) -> Vec<u32> {
        events
            .iter()
            .filter_map(|e| {
                if let WorldEvent::Push { unit, .. } = e {
                    Some(unit.raw())
                } else {
                    None
                }
            })
            .collect()
    }

    fn hit(events: &[WorldEvent]) -> Vec<u32> {
        events
            .iter()
            .filter_map(|e| {
                if let WorldEvent::Damage { unit, .. } = e {
                    Some(unit.raw())
                } else {
                    None
                }
            })
            .collect()
    }

    const C: u16 = 40 * 512;

    fn cell_centre(dx: i32, dz: i32) -> (u16, u16) {
        (
            (C as i32 + dx * 512 + 256) as u16,
            (C as i32 + dz * 512 + 256) as u16,
        )
    }

    #[test]
    fn rings_start_straight_along_z_and_repeat_their_first_cell() {
        let walk = ring_walk(2);
        assert_eq!(
            walk.len(),
            1 + 1 + 8 + 1 + 16,
            "rings of 1, 8 and 16 cells, each first cell twice but the last ring's"
        );
        assert_eq!(
            &walk[2..10],
            &[
                (0, 1),
                (1, 1),
                (1, 0),
                (1, -1),
                (0, -1),
                (-1, -1),
                (-1, 0),
                (-1, 1)
            ],
            "MWSEARCH.DAT's ring 1"
        );
        assert_eq!(
            &walk[11..16],
            &[(0, 2), (1, 2), (2, 2), (2, 1), (2, 0)],
            "ring 2 by angle: (1, 2) before the diagonal"
        );
        assert_eq!(&walk[..3], &[(0, 0), (0, 0), (0, 1)]);
        assert_eq!(walk[10], (0, 1), "ring 1 done: its first cell again");
        assert_eq!(walk[11], (0, 2));
        assert_eq!(walk.iter().filter(|&&c| c == (1, 0)).count(), 1);
        assert_eq!(ring_walk(5).len(), 109 + 5, "disc 5: 109 cells");
    }

    #[test]
    fn the_rings_grow_2_4_5_or_stay_at_2_in_the_tutorial() {
        assert_eq!(
            (0..TURNS)
                .map(|t| BlastConfig::CAMPAIGN.rings(t))
                .collect::<Vec<_>>(),
            [2, 4, 5]
        );
        assert_eq!(
            (0..TURNS)
                .map(|t| BlastConfig::TUTORIAL.rings(t))
                .collect::<Vec<_>>(),
            [2, 2, 2]
        );
    }

    #[test]
    fn on_the_centre_the_push_goes_to_minus_z_never_straight_up() {
        let at = cell_centre(0, 0);
        let v = push_from(&flat(), at, at, &BlastConfig::CAMPAIGN);
        assert_eq!((v.x, v.y), (0, 98));
        assert_eq!(v.z, -148, "140, x1.0625 by the flat-ground slope rule");
        let half = push_from(&flat(), at, (at.0 + 640, at.1), &BlastConfig::CAMPAIGN);
        assert_eq!(
            (half.x, half.y, half.z),
            (74, 49, 0),
            "half way: half the push"
        );
        assert_eq!(
            push_from(&flat(), at, (at.0 + 2000, at.1), &BlastConfig::CAMPAIGN),
            Velocity::ZERO,
            "beyond reach: a push of nothing"
        );
        assert!(
            push_from(&flat(), (10, 0), (65500, 0), &BlastConfig::CAMPAIGN).x < 0,
            "across the map's edge"
        );
    }

    #[test]
    fn an_enemy_on_a_doubled_cell_is_pushed_and_hit_twice_a_turn() {
        let enemy =
            |id, cell: (u16, u16)| Unit::new(Id::from_raw(id), TribeId::Red, UnitKind::Brave, cell);
        let units = [
            enemy(1, cell_centre(0, 0)),
            enemy(2, cell_centre(0, 1)),
            enemy(3, cell_centre(1, 0)),
            enemy(4, cell_centre(3, 0)),
        ];
        let turns = run_blast(cell_centre(0, 0), BlastConfig::CAMPAIGN, &units);
        assert_eq!(
            pushed(&turns[0]),
            [1, 1, 2, 3, 2],
            "the blast's own cell and (0, +1) come twice, (3, 0) is past ring 2"
        );
        assert_eq!(
            hit(&turns[0]),
            [1, 1, 2, 3, 2],
            "every push of a hostile one hurts"
        );
        assert_eq!(
            pushed(&turns[1]).iter().filter(|&&u| u == 4).count(),
            1,
            "ring 4 reaches it on the second turn"
        );
        assert_eq!(
            pushed(&turns[2]).len(),
            pushed(&turns[1]).len(),
            "pushed every turn it is found"
        );
    }

    #[test]
    fn friendly_people_are_pushed_on_the_last_turn_only_at_most_five_never_hurt() {
        let own = |id, cell| Unit::new(Id::from_raw(id), TribeId::Blue, UnitKind::Brave, cell);
        let mut units: Vec<Unit> = (1..=3).map(|i| own(i, cell_centre(0, 0))).collect();
        units.push(Unit::new(
            Id::from_raw(4),
            Owner::Wild,
            UnitKind::Wildman,
            cell_centre(1, 0),
        ));
        units.push(own(5, cell_centre(-1, 0)));
        let turns = run_blast(cell_centre(0, 0), BlastConfig::CAMPAIGN, &units);
        assert!(pushed(&turns[0]).is_empty() && pushed(&turns[1]).is_empty());
        assert_eq!(
            pushed(&turns[2]),
            [1, 2, 3, 1, 2],
            "the own cell's visits use up the 5, the wildman and 5 are left out"
        );
        assert!(turns.iter().all(|t| hit(t).is_empty()));
    }

    #[test]
    fn the_casters_shaman_and_angels_are_never_pushed_a_ghost_shaman_is() {
        let at = cell_centre(0, 0);
        let mut ghost = Unit::new(Id::from_raw(3), TribeId::Blue, UnitKind::Shaman, at);
        ghost.statuses.ghost = true;
        let units = [
            Unit::new(Id::from_raw(1), TribeId::Blue, UnitKind::Shaman, at),
            Unit::new(Id::from_raw(2), TribeId::Red, UnitKind::AngelOfDeath, at),
            ghost,
        ];
        let turns = run_blast(at, BlastConfig::CAMPAIGN, &units);
        assert_eq!(
            pushed(&turns[2]),
            [3, 3],
            "the ghost has no real body (docs/plans/ghost.md): an ordinary friend"
        );
    }

    #[test]
    fn the_tutorial_blast_kills_whom_it_hits_and_reaches_one_cell() {
        let units = [Unit::new(
            Id::from_raw(1),
            TribeId::Red,
            UnitKind::Brave,
            cell_centre(0, 0),
        )];
        let turns = run_blast(cell_centre(0, 0), BlastConfig::TUTORIAL, &units);
        let life = units[0].health.current();
        assert!(
            turns[0]
                .iter()
                .any(|e| matches!(e, WorldEvent::Damage { amount, .. } if *amount == life + 1))
        );
        let first_damage = turns[0]
            .iter()
            .position(|e| matches!(e, WorldEvent::Damage { .. }))
            .unwrap();
        assert_eq!(first_damage, 2, "both pushes before the lethal hit");
        let v = push_from(
            &flat(),
            cell_centre(0, 0),
            (cell_centre(0, 0).0 + 512, cell_centre(0, 0).1),
            &BlastConfig::TUTORIAL,
        );
        assert_eq!(v, Velocity::ZERO, "1 cell out: nothing");
    }

    #[test]
    fn the_horizontal_push_is_scaled_by_the_slope_along_it() {
        let mut downhill = flat();
        let mut uphill = flat();
        // Grid corners, world units exactly: `at` and `pos` sit on grid lines so `height_at` reads pure corner
        // heights, no bilinear blending to reason about. `pos` is on the corner 2 cells east of `at`; "ahead" (32
        // units further east) blends that corner with the next one east, so tilting the next corner tilts the
        // ground just ahead of the unit without moving the ground under it.
        let (here_cell, ahead_cell) = (12, 13);
        downhill.set(here_cell, 10, 100);
        downhill.set(ahead_cell, 10, 0);
        uphill.set(here_cell, 10, 0);
        uphill.set(ahead_cell, 10, 1024);
        let at = (
            10 * WORLD_UNITS_PER_CELL as u16 + 300,
            10 * WORLD_UNITS_PER_CELL as u16,
        );
        let pos = (
            here_cell as u16 * WORLD_UNITS_PER_CELL as u16,
            10 * WORLD_UNITS_PER_CELL as u16,
        );
        let flat_vel = push_from(&flat(), at, pos, &BlastConfig::CAMPAIGN);
        let down_vel = push_from(&downhill, at, pos, &BlastConfig::CAMPAIGN);
        let up_vel = push_from(&uphill, at, pos, &BlastConfig::CAMPAIGN);
        assert!(
            down_vel.x > flat_vel.x,
            "pushed harder where the ground falls away ahead"
        );
        assert!(up_vel.x < flat_vel.x, "pushed less climbing a rise");
        assert_eq!(
            flat_vel.y, down_vel.y,
            "the slope rule never touches the vertical push"
        );
        assert_eq!(flat_vel.y, up_vel.y);
    }

    #[test]
    fn a_pushed_person_moves_twice_its_velocity_on_each_turn_it_is_pushed() {
        let mut map = crate::map::GameMap::sandbox_walk();
        let s = &map.units[0];
        let at = (s.x.wrapping_add(2048), s.z);
        let enemy = map
            .spawn(
                TribeId::Red,
                UnitKind::Brave,
                (at.0, at.1.wrapping_add(100)),
            )
            .id;
        let friend = map
            .spawn(
                TribeId::Blue,
                UnitKind::Brave,
                (at.0, at.1.wrapping_sub(100)),
            )
            .id;
        map.add_effect(effect(TribeId::Blue, at));
        let z = |map: &crate::map::GameMap, id| map.unit(id).map(|u| u.z as i32).unwrap();
        let mut steps = Vec::new();
        let mut last = (z(&map, enemy), z(&map, friend));
        for _ in 0..=TURNS {
            map.tick();
            let now = (z(&map, enemy), z(&map, friend));
            steps.push((now.0 - last.0, now.1 - last.1));
            last = now;
        }
        assert!(
            steps[0].0 >= 370,
            "the enemy moves two capped steps on its push turn: {steps:?}"
        );
        assert_eq!(
            (steps[0].1, steps[1].1),
            (0, 0),
            "the friend is only pushed on the last turn"
        );
        assert!(steps[2].1 < -100, "and moves on it: {steps:?}");
        assert!(
            map.blast_pushes.iter().filter(|p| p.unit == enemy).count() >= 3,
            "twice in the blast's own cell, then found again further out: kept for the overlay"
        );
    }

    #[test]
    fn an_enemy_at_the_centre_loses_two_hits_a_turn_the_casters_and_the_shielded_none() {
        let mut map = crate::map::GameMap::sandbox_walk();
        let s = &map.units[0];
        let at = (s.x.wrapping_add(2048), s.z);
        let enemy = map.spawn(TribeId::Red, UnitKind::Brave, at).id;
        let mine = map
            .spawn(
                TribeId::Blue,
                UnitKind::Brave,
                (at.0, at.1.wrapping_add(200)),
            )
            .id;
        let shielded = map
            .spawn(
                TribeId::Red,
                UnitKind::Brave,
                (at.0, at.1.wrapping_sub(200)),
            )
            .id;
        map.unit_mut(shielded).unwrap().statuses.shield =
            crate::status::Timed::steps(crate::status::SHIELD_STEPS);
        map.add_effect(effect(TribeId::Blue, at));
        map.run(Ticks::new(RADII.len() as u32));
        assert!(map.effects.is_empty());
        let lost = |id| {
            let h = map.unit(id).unwrap().health;
            h.max() - h.current()
        };
        assert!(
            lost(enemy) >= 3 * DAMAGE_PERSON,
            "twice in the blast's own cell, then found again as it flies out: {}",
            lost(enemy)
        );
        assert_eq!(lost(mine), 0, "the caster's brave is not hurt");
        assert!(
            map.unit(mine).unwrap().motion.airborne(),
            "but pushed (on the last turn, as an ally)"
        );
        assert_eq!(lost(shielded), 0);
        assert!(!map.unit(shielded).unwrap().motion.airborne(), "nor pushed");
    }

    #[test]
    fn an_angel_of_death_is_never_pushed_even_the_casters_own_on_the_last_turn() {
        let mut map = crate::map::GameMap::sandbox_walk();
        let s = &map.units[0];
        let at = (s.x.wrapping_add(2048), s.z);
        let own_angel = map.spawn(TribeId::Blue, UnitKind::AngelOfDeath, at).id;
        let enemy_angel = map.spawn(TribeId::Red, UnitKind::AngelOfDeath, at).id;
        map.add_effect(effect(TribeId::Blue, at));
        map.run(Ticks::new(RADII.len() as u32));
        assert!(
            !map.unit(own_angel).unwrap().motion.airborne(),
            "not pushed, unlike an ordinary ally on the last turn"
        );
        assert!(
            !map.unit(enemy_angel).unwrap().motion.airborne(),
            "nor an enemy's"
        );
    }

    #[test]
    fn a_building_at_the_centre_wears_down_by_damage_bldg_once_not_every_turn() {
        let mut map = crate::map::GameMap::sandbox_walk();
        let s = &map.units[0];
        let at = (s.x.wrapping_add(2048), s.z);
        let building = map.add_building(crate::building::Building::new(
            crate::building::BuildingKind::Hut { size: 1 },
            TribeId::Red,
            at.0,
            at.1,
            0,
        ));
        map.add_effect(effect(TribeId::Blue, at));
        map.run(Ticks::new(RADII.len() as u32));
        assert_eq!(
            map.building(building).unwrap().wear,
            DAMAGE_BLDG,
            "once for the whole blast, unlike people/vehicles which take it every turn in range"
        );
    }

    #[test]
    fn impact_spawns_the_explosion_and_either_burns_a_tree_or_lights_a_ground_fire() {
        let at = (1024, 1024);
        let events = impact_events(TribeId::Blue, at, |c| c == (2, 2));
        assert_eq!(events[0], WorldEvent::BurnCell { cell: (2, 2) });
        assert_eq!(
            events[1],
            WorldEvent::SpawnEffect(explosion_effect(TribeId::Blue, at))
        );
        assert_eq!(
            impact_events(TribeId::Blue, at, |_| false),
            [
                WorldEvent::SpawnEffect(crate::ground_fire::effect(TribeId::Blue, at)),
                WorldEvent::SpawnEffect(explosion_effect(TribeId::Blue, at))
            ],
            "no tree: a ground fire instead"
        );
    }

    #[test]
    fn a_landed_fireball_spawns_the_blast_the_burn_cell_and_the_explosion_together() {
        let mut map = crate::map::GameMap::sandbox_walk();
        let (sx, sz) = (map.units[0].x, map.units[0].z);
        let at = (sx.wrapping_add(300), sz);
        let id = map.new_id_of();
        map.fireballs
            .insert(id, fireball(TribeId::Blue, (sx, sz), 0, at, 0));
        map.tick();
        let kinds: Vec<_> = map
            .effects
            .iter()
            .map(|(_, e)| std::mem::discriminant(&e.kind))
            .collect();
        assert!(
            kinds.contains(&std::mem::discriminant(&EffectKind::SimpleBlast(
                SimpleBlast::default()
            )))
        );
        assert!(kinds.contains(&std::mem::discriminant(&EffectKind::Explosion)));
        assert!(
            kinds.contains(&std::mem::discriminant(&EffectKind::GroundFire)),
            "bare ground: no tree to burn instead"
        );
    }
}
