//! A panicking blast (rev/spells.md "Components" "Fireball shots": "a simple blast (firestorm's also panics
//! everyone it hits)"), an effect (`effect::EffectKind::PanickingBlast`): the same 3-turn, radius 2/4/5 shape as
//! `blast::SimpleBlast` (`blast::RADII`, `blast::DAMAGE_PERSON`, the same push), but everyone it hurts also panics
//! (`WorldEvent::Panic`) unless shielded (inferred, not explicitly confirmed, consistent with Shield blocking most
//! offensive spells: docs/plans/spells.md "Firestorm"). What a fireball is, for Firestorm and Volcano alike
//! (`blast::SimpleBlast` itself stays pure, no panic flag, by the user's own call) — kept a separate module rather
//! than a flag on `SimpleBlast` so the two can diverge later without an awkward shared knob.

use crate::blast::{DAMAGE_PERSON, PUSH_RANGE, RADII, push};
use crate::effect::{DamageKind, Effect, EffectKind};
use crate::event::{PushKind, WorldEvent};
use crate::id::Registry;
use crate::time::{Countdown, Ticks};
use crate::tribes::{Owner, Tribes};
use crate::unit::{Unit, UnitId, UnitKind};
use crate::vehicle::Vehicle;
use pop3_format::WORLD_UNITS_PER_CELL;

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
    /// Firestorm's: friendly people and vehicles (own, allied, wildmen: `blast`'s test) take no damage and do not
    /// panic (rev/spell-effects.md "Friendly fire": firestorm does not damage allies). Volcano's hurt everyone.
    #[serde(default)]
    spares_friends: bool,
}

/// A panicking blast cast by tribe `owner` at `at` (world units).
pub fn effect(owner: impl Into<Owner>, at: (u16, u16)) -> Effect {
    Effect::new(
        owner,
        at,
        Countdown::new(VISUAL_TICKS),
        EffectKind::PanickingBlast(PanickingBlast::default()),
    )
}

/// A firestorm fireball's panicking blast, sparing the caster's friends (`PanickingBlast::spares_friends`).
pub fn sparing_effect(owner: impl Into<Owner>, at: (u16, u16)) -> Effect {
    Effect::new(
        owner,
        at,
        Countdown::new(VISUAL_TICKS),
        EffectKind::PanickingBlast(PanickingBlast {
            spares_friends: true,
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

    /// One turn of the blast at `at` cast by `owner`: the pushes, damage and panic it deals now.
    pub fn turn(
        &mut self,
        at: (u16, u16),
        owner: Owner,
        units: &[Unit],
        vehicles: &Registry<Vehicle>,
        tribes: &Tribes,
    ) -> Vec<WorldEvent> {
        let friend =
            |o: Owner| self.spares_friends && (o == Owner::Wild || tribes.same_team(owner, o));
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
                });
                if !u.statuses.shield.is_on() {
                    events.push(WorldEvent::Panic { unit: u.id });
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
    fn a_firestorm_blast_spares_the_casters_own_allies_and_wildmen_volcanos_does_not() {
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
        let sparing = PanickingBlast {
            spares_friends: true,
            ..PanickingBlast::default()
        };
        assert_eq!(hurt(sparing), [Id::from_raw(3)], "only the enemy");
        assert_eq!(
            hurt(PanickingBlast::default()).len(),
            4,
            "volcano's: everyone"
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
