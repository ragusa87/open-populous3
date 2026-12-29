//! Changes to the world that an object makes to something else (architecture.md "The tick"): effects and
//! coordinators return them, the map applies each with its one rule (`GameMap::apply_event`), in order.

use crate::building::BuildingId;
use crate::effect::{DamageKind, Effect, TerrainChange};
use crate::motion::Velocity;
use crate::time::Tick;
use crate::tribes::{Owner, TribeId};
use crate::unit::{UnitId, UnitKind};
use crate::vehicle::VehicleId;
use std::collections::VecDeque;

/// One change, applied by the map. A unit or building gone meanwhile (its id missing) is skipped.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum WorldEvent {
    /// Hurts through `GameMap::damage`, the one hurt path; `from` is the attacker's tribe, if any.
    Damage {
        unit: UnitId,
        amount: u16,
        kind: DamageKind,
        from: Option<Owner>,
        /// The person who struck it, a fighter's blow or a firewarrior's bolt: a kill credits that person's `ATTACK`
        /// (`GameMap::ai_credit_kill`).
        #[serde(default)]
        by: Option<UnitId>,
    },
    /// Wears a vehicle down (`GameMap::damage_vehicle`): only an enemy's.
    DamageVehicle {
        vehicle: VehicleId,
        amount: u16,
        from: Owner,
    },
    /// Throws the unit (`Unit::fling`), unless its `kind` of push spares it (`effect::pushes`).
    Push {
        unit: UnitId,
        vel: Velocity,
        kind: PushKind,
    },
    Panic {
        unit: UnitId,
    },
    /// Catches fire (`Unit::catch_fire`, rev/fire.md "Volcano lava flow"): lava's own per-turn burn and
    /// Volcano's own turn-110 destruction alike — confirmed: the original never kills outright there, only sets
    /// this flag and lets it run its course.
    Ignite {
        unit: UnitId,
    },
    /// Struck by `from`'s lightning (`Unit::strike`): dead `STRUCK_TICKS` later, whatever happens meanwhile.
    Strike {
        unit: UnitId,
        from: Owner,
    },
    /// Leaves a trail of smoke behind for this many turns, a random count without one (`Unit::trail`).
    Trail {
        unit: UnitId,
        turns: Option<u8>,
    },
    /// A volcano throws a fireball (`crate::volcano_fireball`).
    ThrowFireball(crate::volcano_fireball::VolcanoFireball),
    /// The building's occupants are thrown out and panicked (`GameMap::throw_out`): a swarm's own raid.
    Raid {
        building: BuildingId,
    },
    /// Everyone aboard gets out, onto nearby land if the vehicle is close enough to some (`GameMap::unload`),
    /// else where it is (`GameMap::put_out`: falls from a balloon, drowns off a boat at sea): a swarm's own
    /// sting on a vehicle (docs/todo/units.md "Units").
    PutOut {
        vehicle: VehicleId,
    },
    /// Sets `building` alight, lit by tribe `by` (`Building::ignite`, `GameMap::set_fire`): carried for
    /// `stats[tribe][7]` (`BuildingBurnedDown` below) once the fire finishes it off.
    SetFire {
        building: BuildingId,
        by: Owner,
    },
    /// `amount` of wear, through the same accumulator "Attacking a building" hacking and firewarrior bolts feed
    /// (`Building::wear_down`): a blast's own `BLAST_DAMAGE_BLDG` (combat.md "Attacking a building").
    Wear {
        building: BuildingId,
        amount: u16,
        /// Who wore it.
        from: Option<Owner>,
    },
    /// Removes the building outright, bypassing the normal wood/wear-down model (`GameMap::burn_down`): Volcano's
    /// turn-110 destruction (docs/plans/spells.md "Volcano"), accepted as simpler than modelling a dedicated
    /// instant-destruction path through `fire`/`wreck`.
    Destroy {
        building: BuildingId,
    },
    /// A fire finished a building off (`crate::fire::tend_fires`), tallied by the tribe that lit it
    /// (`stats[tribe][7]` [exe], `GameMap::fires_put_out`). Fire-specific: `Destroy` and other
    /// `burn_down` callers (explosions, terrain) don't raise this.
    BuildingBurnedDown {
        tribe: Owner,
    },
    /// Sets what burns on the cell on fire (`GameMap::burn_cell_at`): its trees, plants and wood pieces.
    BurnCell {
        cell: (i32, i32),
    },
    /// A lava flow finished (`lava::Lava`, rev/fire.md "Volcano lava flow"): its whole reached footprint
    /// becomes a permanent building-ash scorch mark (`GameMap::ashes`, the same as a destroyed building's own).
    Scorch {
        cells: Vec<(i32, i32)>,
    },
    /// A new effect, ticking from the next turn; its id is given then.
    SpawnEffect(Effect),
    /// The Angel of Death's own cast sequence (`angel_of_death::Cast`) reaches its last turn: the real creature
    /// appears at `at`, owned by `owner` (`GameMap::tend_angels_of_death`).
    SpawnAngelOfDeath {
        owner: Owner,
        at: (u16, u16),
    },
    /// Ghost Army's own cast sequence (`ghost_army::Cast`) reaches its last turn: `count` ghosts of `kind`, owned
    /// by `owner`, each independently jittered around `at` (`GameMap::apply_event`, `ghost_army::SCATTER`).
    SpawnGhosts {
        owner: Owner,
        kind: UnitKind,
        count: u8,
        at: (u16, u16),
    },
    /// A ghost is destroyed outright, not through the normal death pipeline (`GameMap::destroy_ghost`): Ghost
    /// Army's own cap-cull culling an existing ghost to make room for a new batch past `GHOST_ARMY_MAX`. Every
    /// other ghost destruction (damage, conversion, hypnotism) instead branches to the same `destroy_ghost` from
    /// inside its own ordinary handler, since those already carry their own `WorldEvent`.
    DestroyGhost {
        unit: UnitId,
    },
    Terrain(TerrainChange),
    /// A coordinator tells one of its units where to go (a charge's target, a melee's place).
    Placed {
        unit: UnitId,
        at: (u16, u16),
    },
    /// A formation leads one of its members this turn (formation.rs), or lets it go.
    Led {
        unit: UnitId,
        lead: crate::formation::Lead,
    },
    /// A coordinator holds one of its units looking at a point, apart from its own movement facing (a challenge's
    /// waiting target looking at its attacker; combat.md "Challenge").
    Face {
        unit: UnitId,
        at: (u16, u16),
    },
    /// The attacker of a challenge starts its shove (`GameMap::shove`).
    Shove {
        attacker: UnitId,
    },
    /// A challenge's waiting target taunts, one of 3 (`combat::challenge::taunts`, combat.md "Challenge").
    Taunted {
        unit: UnitId,
        at: Tick,
        variant: u8,
    },
    /// Lifted by the whirlwind `by` (`GameMap::whirl`), its spiral starting at `step`.
    Whirl {
        unit: UnitId,
        by: crate::id::Id<Effect>,
        step: u8,
    },
    /// An Angel of Death a whirlwind runs over spins on the spot (`angel_of_death::SPIN_TURNS`).
    SpinAngel {
        unit: UnitId,
    },
    /// A whirlwind tears one load of wood off `building` (`GameMap::strip_wood`): dropped as a wood piece, the
    /// building destroyed with none left.
    StripWood {
        building: BuildingId,
    },
    /// A whirlwind tears one size off a tree of `cell`, and a branch it carries (`GameMap::tear_tree`).
    TearTree {
        cell: (i32, i32),
        by: crate::id::Id<Effect>,
    },
    /// A whirlwind carries off the wood piece at `at` (`GameMap::lift_wood`).
    LiftWood {
        at: (u16, u16),
        by: crate::id::Id<Effect>,
    },
    /// Earthquake's own building-shake (`earthquake::Earthquake::shake`): one piece of wood lost outright, the
    /// occupants of one at build stage 3 or more out, a partial explosion only if that was its last piece.
    Shake {
        building: BuildingId,
    },
    /// A blow in a melee (`GameMap::struck`); `knock`: the one struck is thrown back so, once it has reeled.
    Struck {
        attacker: UnitId,
        target: UnitId,
        blow: crate::combat::Blow,
        knock: Option<Velocity>,
    },
    /// A challenge won: the two fight in a new melee (`GameMap::start_melee`).
    StartMelee {
        attacker: UnitId,
        target: UnitId,
    },
    /// A melee ended with one tribe left standing ("Fight" [exe]: `stats[winner][0] += 1`, `GameMap::melee_wins`).
    FightWon {
        tribe: Owner,
    },
    /// The unit joins `tribe`, converted (`GameMap::change_owner`).
    ChangeOwner {
        unit: UnitId,
        tribe: TribeId,
    },
    /// The unit joins `tribe` like `ChangeOwner`, but remembers its own original tribe and reverts to it once
    /// `status::Statuses.hypnotized` runs out (`GameMap::hypnotize`, `GameMap::revert_expired_hypnosis`) — unless
    /// that tribe is wiped out by then, when the change stays permanent.
    Hypnotize {
        unit: UnitId,
        tribe: TribeId,
    },
    /// The unit leaves the coordinator `from` (`Unit::release`); nothing if it is in another one by now, or in none.
    Release {
        unit: UnitId,
        from: crate::coordinator::Link,
    },
    /// The unit attacks `at` back: a firewarrior hit by its bolt, a listener whose preacher was attacked. At once on
    /// its feet, else once it has landed.
    StrikeBack {
        unit: UnitId,
        at: UnitId,
    },
    /// Teleports `unit` to `to`, landing there like a teleported shaman (`Unit::arrive_at`): Armageddon's arrivals.
    Arrive {
        unit: UnitId,
        to: (u16, u16),
    },
    /// A wildman on a coast or sea cell in a Convert's square walks to `to`, inland, and waits there
    /// `convert::INLAND_WAIT` without wandering off (rev/spell-effects.md "Convert wild").
    StepInland {
        unit: UnitId,
        to: (u16, u16),
    },
    /// Sends `unit` walking to `to` (`Order::MoveTo`): Armageddon's fighters running into the middle.
    Rally {
        unit: UnitId,
        to: (u16, u16),
    },
    /// A preacher's convert walks off to `to` as a `Rally`, `brisk` world units a step quicker than its own pace
    /// (sermon.rs, "Sermon and wildmen timings" [exe]: its speed plus up to a quarter).
    WalkOff {
        unit: UnitId,
        to: (u16, u16),
        brisk: u8,
    },
    /// Sets `unit`'s Magical Shield to `steps` (0: none), whatever it had: Armageddon's own shield (armageddon.rs).
    Shield {
        unit: UnitId,
        steps: u8,
    },
    /// Declares the match's result (`GameMap::declare_outcome`), the hookable "the match ended" entry point.
    Declare {
        winner: Option<TribeId>,
        reason: crate::outcome::Reason,
    },
    /// Disables `tribe`'s reincarnation site (`GameMap::remove_reincarnation`): its shaman no longer
    /// comes back. `DO SET_REINCARNATION OFF` (ai-scripts.md); later also Armageddon's lightning-kill
    /// (docs/todo/spells.md "Armageddon").
    RemoveSite {
        tribe: TribeId,
    },
    /// Re-enables a site `RemoveSite` disabled, at its same position but with its height re-read from
    /// the live terrain (unless it's underwater, `GameMap::restore_reincarnation`). `DO
    /// SET_REINCARNATION ON`.
    RestoreSite {
        tribe: TribeId,
    },
    /// A script's `FLYBY_CREATE_NEW..=FLYBY_START` run started (`ai_script::ScriptEnv::on_flyby`):
    /// takes over the camera until it finishes or is cancelled (`GameMap::active_flyby`).
    StartFlyby(pop3_ai_script::interp::ResolvedFlyby),
    /// The build/rebuild ritual's shot for pillar slot `slot` landed and settled (`site::tend_site_shots`):
    /// it stands from now on (`ReincarnationSite::pillars`).
    SitePillarBuilt {
        owner: TribeId,
        slot: u8,
    },
}

/// What throws a unit, for its immunities.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum PushKind {
    Spell,
    /// A simple blast's push (`blast::SimpleBlast`) from its centre: the person moves twice its velocity on the
    /// next turn (`Unit::blast_pushed`, `physics::launch`).
    Blast {
        centre: (u16, u16),
    },
    /// A firewarrior's bolt: it throws the shielded too, though it does them no harm (rev/spell-effects.md "What
    /// Magical Shield stops").
    Bolt,
    /// A fighter's shove or knock: the shield does not stop it, and it stays in its fight (combat.md).
    Melee,
}

/// Applies `batch` in order with `apply`; what `apply` returns comes after the whole batch, never in its middle.
pub fn run_in_order(batch: Vec<WorldEvent>, mut apply: impl FnMut(WorldEvent) -> Vec<WorldEvent>) {
    let mut queue = VecDeque::from(batch);
    while let Some(event) = queue.pop_front() {
        queue.extend(apply(event));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::id::Id;

    #[test]
    fn in_emission_order_follow_ups_after_the_batch() {
        let panic = |unit| WorldEvent::Panic {
            unit: Id::from_raw(unit),
        };
        let mut applied = Vec::new();
        run_in_order(vec![panic(1), panic(2), panic(3)], |e| {
            applied.push(e.clone());
            match e {
                WorldEvent::Panic { unit } if unit == Id::from_raw(1) => vec![panic(10), panic(11)],
                WorldEvent::Panic { unit } if unit == Id::from_raw(10) => vec![panic(20)],
                _ => Vec::new(),
            }
        });
        assert_eq!(applied, [1, 2, 3, 10, 11, 20].map(panic));
    }
}
