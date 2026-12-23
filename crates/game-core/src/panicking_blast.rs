//! A panicking blast (rev/fire.md "Blast panic flag and burning people"), an effect
//! (`effect::EffectKind::PanickingBlast`): what a Firestorm fireball is where it lands, the only blast that panics
//! whom it hits. The same 3-turn, radius 2/4/5 shape as `blast::SimpleBlast` (`blast::RADII`, `blast::DAMAGE_PERSON`,
//! the same push), but everyone it hurts also panics (`WorldEvent::Panic`) unless shielded (inferred, not explicitly
//! confirmed, consistent with Shield blocking most offensive spells) and trails smoke meanwhile. Into the sea it only
//! splashes. A separate module rather than a flag on `SimpleBlast` so the two can diverge without a shared knob.

use crate::blast::{DAMAGE_BLDG, DAMAGE_PERSON, PUSH_RANGE, RADII, push};
use crate::building::Building;
use crate::effect::{DamageKind, Effect, EffectKind};
use crate::event::{PushKind, WorldEvent};
use crate::id::Registry;
use crate::time::{Countdown, Ticks};
use crate::tribes::{Owner, Tribes};
use crate::unit::{Unit, UnitId, UnitKind};
use crate::vehicle::Vehicle;
use pop3_format::WORLD_UNITS_PER_CELL;

/// Turns someone it panics trails smoke (`Unit::trail`).
pub const PANIC_TRAIL: u8 = 24;
/// The turn one falling into the sea splashes: as its ball gets there (`fireball_shot.rs` [client]), ours.
pub const SPLASH_AT: u8 = 5;

/// The effect's own life, longer than the blast's 3 active turns (`RADII`): the idle turns past it are a no-op for
/// `turn` (already short-circuits once `self.turn` runs past `RADII`'s bounds) but keep the effect, and so its
/// client-side fireball-shot view (`fireball_shot.rs` [client]), around long enough to fall, trail and burst
/// (rev/fire.md "Firestorm fireballs", docs/todo/spells.md).
pub const VISUAL_TICKS: Ticks = Ticks::secs(1);

#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PanickingBlast {
    /// Turns done.
    turn: u8,
    /// Units pushed so far (ids): each only once.
    pushed: Vec<UnitId>,
    /// It fell into the sea: a splash there, nothing else.
    #[serde(default)]
    pub wet: bool,
}

/// The blast of a fireball of tribe `owner`'s Firestorm landing at `at` (world units), in the sea if `wet`.
pub fn effect(owner: impl Into<Owner>, at: (u16, u16), wet: bool) -> Effect {
    Effect::new(
        owner,
        at,
        Countdown::new(VISUAL_TICKS),
        EffectKind::PanickingBlast(PanickingBlast {
            wet,
            ..PanickingBlast::default()
        }),
    )
}

impl PanickingBlast {
    /// Its current (or, between ticks, next) turn's radius, cells (`RADII`): for the debug overlay, `None` once
    /// it's run its course.
    pub fn radius_cells(&self) -> Option<f32> {
        RADII
            .get(self.turn as usize)
            .map(|&r| r as f32 / WORLD_UNITS_PER_CELL as f32)
    }

    /// The wear it puts on every building it reaches on its first turn, none on the others (rev/combat.md "Burning,
    /// flooding, attacks and moving ground"); to ask before that turn is run.
    pub fn wear(&self, at: (u16, u16), owner: Owner, buildings: &[Building]) -> Vec<WorldEvent> {
        if self.wet || self.turn != 0 {
            return Vec::new();
        }
        buildings
            .iter()
            .filter(|b| push(at, b.centre(), RADII[0]).is_some())
            .map(|b| WorldEvent::Wear {
                building: b.id,
                amount: DAMAGE_BLDG,
                from: Some(owner),
            })
            .collect()
    }

    /// One turn of the blast at `at` cast by `owner`: the pushes, damage and panic it deals now. Friendly people and
    /// vehicles (own, allied, wildmen: `blast`'s test) are pushed but take no damage and do not panic
    /// (rev/spell-effects.md "Friendly fire").
    pub fn turn(
        &mut self,
        at: (u16, u16),
        owner: Owner,
        units: &[Unit],
        vehicles: &Registry<Vehicle>,
        tribes: &Tribes,
    ) -> Vec<WorldEvent> {
        if self.wet {
            self.turn = self.turn.saturating_add(1);
            let splash = (self.turn == SPLASH_AT).then(|| crate::splash::effect(owner, at));
            return splash.into_iter().map(WorldEvent::SpawnEffect).collect();
        }
        let friend = |o: Owner| o == Owner::Wild || tribes.friendly(owner, o);
        let Some(&radius) = RADII.get(self.turn as usize) else {
            return Vec::new();
        };
        self.turn += 1;
        let reach = radius.min(PUSH_RANGE);
        let mut events = Vec::new();
        for u in units.iter().filter(|u| u.is_alive() && u.in_the_open()) {
            // A *ghost* shaman is never exempt (docs/plans/ghost.md: "has no real body").
            let pushable = !(u.owner == owner && u.kind == UnitKind::Shaman && !u.statuses.ghost)
                && !self.pushed.contains(&u.id);
            if let Some(vel) = push(at, (u.x, u.z), reach).filter(|_| pushable) {
                self.pushed.push(u.id);
                events.push(WorldEvent::Push {
                    unit: u.id,
                    vel,
                    kind: PushKind::Spell,
                });
            }
            if push(at, (u.x, u.z), radius).is_some() && !friend(u.owner) {
                events.push(WorldEvent::Damage {
                    unit: u.id,
                    amount: DAMAGE_PERSON,
                    kind: DamageKind::Blast,
                    from: Some(owner),
                    by: None,
                });
                if !u.statuses.shield.is_on() {
                    events.push(WorldEvent::Panic { unit: u.id });
                    events.push(WorldEvent::Trail {
                        unit: u.id,
                        turns: Some(PANIC_TRAIL),
                    });
                }
            }
        }
        for (vehicle, _) in vehicles
            .iter()
            .filter(|(_, v)| push(at, (v.x, v.z), radius).is_some() && !friend(v.owner))
        {
            events.push(WorldEvent::DamageVehicle {
                vehicle,
                amount: DAMAGE_PERSON,
                from: owner,
            });
        }
        events
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::id::Id;
    use crate::tribes::TribeId;

    #[test]
    fn wears_the_buildings_it_reaches_on_its_first_turn_only() {
        use crate::building::BuildingKind;
        let hut = |x| Building::new(BuildingKind::Hut { size: 1 }, TribeId::Red, x, 5120, 0);
        let buildings = [hut(5120), hut(5120 + 4096)];
        let at = buildings[0].centre();
        let mut blast = PanickingBlast::default();
        let owner = Owner::Tribe(TribeId::Blue);
        assert_eq!(
            blast.wear(at, owner, &buildings),
            [WorldEvent::Wear {
                building: buildings[0].id,
                amount: DAMAGE_BLDG,
                from: Some(owner),
            }]
        );
        blast.turn(at, owner, &[], &Registry::default(), &Tribes::default());
        assert!(blast.wear(at, owner, &buildings).is_empty());
    }

    #[test]
    fn hurts_and_panics_everyone_in_reach_but_spares_a_shielded_ones_panic() {
        let shielded_id = Id::from_raw(2);
        let mut shielded = Unit::new(shielded_id, TribeId::Red, UnitKind::Brave, (5000, 5000));
        shielded.statuses.shield = crate::status::Timed::steps(crate::status::SHIELD_STEPS);
        let units = [
            Unit::new(Id::from_raw(1), TribeId::Red, UnitKind::Brave, (5000, 5000)),
            shielded,
        ];
        let vehicles = Registry::default();
        let events = PanickingBlast::default().turn(
            (5000, 5000),
            Owner::Tribe(TribeId::Blue),
            &units,
            &vehicles,
            &Tribes::default(),
        );
        let panicked: Vec<_> = events
            .iter()
            .filter_map(|e| {
                if let WorldEvent::Panic { unit } = e {
                    Some(*unit)
                } else {
                    None
                }
            })
            .collect();
        let damaged: Vec<_> = events
            .iter()
            .filter_map(|e| {
                if let WorldEvent::Damage { unit, .. } = e {
                    Some(*unit)
                } else {
                    None
                }
            })
            .collect();
        assert_eq!(
            panicked,
            [Id::from_raw(1)],
            "only the unshielded one panics"
        );
        assert!(
            damaged.contains(&Id::from_raw(1)) && damaged.contains(&shielded_id),
            "the shield doesn't block the push-radius damage itself here: GameMap::damage gates that"
        );
    }

    #[test]
    fn spares_the_casters_own_allies_and_wildmen() {
        let units = [
            Unit::new(
                Id::from_raw(1),
                TribeId::Blue,
                UnitKind::Brave,
                (5000, 5000),
            ),
            Unit::new(Id::from_raw(2), TribeId::Red, UnitKind::Brave, (5000, 5000)),
            Unit::new(
                Id::from_raw(3),
                TribeId::Yellow,
                UnitKind::Brave,
                (5000, 5000),
            ),
            Unit::new(
                Id::from_raw(4),
                Owner::Wild,
                UnitKind::Wildman,
                (5000, 5000),
            ),
        ];
        let tribes = Tribes::from_owners([TribeId::Blue, TribeId::Red, TribeId::Yellow])
            .with_allies([0b0011, 0b0011, 0b0100, 0b1000]);
        let hurt = |blast: PanickingBlast| -> Vec<UnitId> {
            let mut blast = blast;
            blast
                .turn(
                    (5000, 5000),
                    Owner::Tribe(TribeId::Blue),
                    &units,
                    &Registry::default(),
                    &tribes,
                )
                .iter()
                .filter_map(|e| match e {
                    WorldEvent::Damage { unit, .. } => Some(*unit),
                    _ => None,
                })
                .collect()
        };
        assert_eq!(
            hurt(PanickingBlast::default()),
            [Id::from_raw(3)],
            "only the enemy"
        );
    }

    #[test]
    fn into_the_sea_it_only_splashes() {
        let units = [Unit::new(
            Id::from_raw(1),
            TribeId::Red,
            UnitKind::Brave,
            (5000, 5000),
        )];
        let mut blast = PanickingBlast {
            wet: true,
            ..PanickingBlast::default()
        };
        let mut turn = || {
            let caster = Owner::Tribe(TribeId::Blue);
            blast.turn(
                (5000, 5000),
                caster,
                &units,
                &Registry::default(),
                &Tribes::default(),
            )
        };
        let all: Vec<_> = (0..VISUAL_TICKS.get()).flat_map(|_| turn()).collect();
        assert_eq!(
            all,
            [WorldEvent::SpawnEffect(crate::splash::effect(
                TribeId::Blue,
                (5000, 5000)
            ))]
        );
    }

    #[test]
    fn three_turns_then_over() {
        let units = [Unit::new(
            Id::from_raw(1),
            TribeId::Red,
            UnitKind::Brave,
            (5000, 5000),
        )];
        let vehicles = Registry::default();
        let mut blast = PanickingBlast::default();
        for _ in 0..RADII.len() {
            assert!(
                !blast
                    .turn(
                        (5000, 5000),
                        Owner::Tribe(TribeId::Blue),
                        &units,
                        &vehicles,
                        &Tribes::default()
                    )
                    .is_empty()
            );
        }
        assert!(
            blast
                .turn(
                    (5000, 5000),
                    Owner::Tribe(TribeId::Blue),
                    &units,
                    &vehicles,
                    &Tribes::default()
                )
                .is_empty(),
            "over"
        );
    }
}
