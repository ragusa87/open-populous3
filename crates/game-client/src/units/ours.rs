//! What our own units (`sheets`) play where the original's do something else: poses it has not, and movements shown
//! from their first picture where the original's run on a common clock (docs/specs/unit-art.md "Our units"). Never
//! used with the original's files, whose look does not change.

use super::art::{Pose, TAUNT_DISPLAY};
use crate::sim_time::{SimNow, progress, seed};
use game_core::challenge::{CARRY_SPEED, CARRY_TICKS, Role};
use game_core::time::{Tick, Ticks};
use game_core::unit::{Action, Unit, UnitKind, torus_delta};
use game_core::vehicle::VehicleKind;

/// Turns each picture of `Pose::ShovedFall` is shown [guess, by eye: ten pictures over the second or so a throw and
/// its slide last].
const SHOVED_TURNS: f32 = 1.0;

/// The pose of ours to draw `unit` in where the original's would be in `pose`: `celebrating`, a winner with nothing to
/// do; `aboard`, what it rides.
pub fn pose(pose: Pose, unit: &Unit, celebrating: bool, aboard: Option<VehicleKind>) -> Pose {
    match pose {
        Pose::Idle | Pose::CarryIdle if celebrating => Pose::Victory,
        Pose::Idle if matches!(unit.action, Action::Stranded { .. }) => Pose::Unreachable,
        Pose::Pedal if aboard == Some(VehicleKind::Balloon) => Pose::PedalBack,
        Pose::Shoved => Pose::ShovedFall,
        pose => pose,
    }
}

/// The kind whose pictures to draw `unit`, `shown` as another, in `pose` with: a spy other tribes see as a brave sets
/// fire with its own, a brave having none. Crouching at the wall gives it away no sooner than the original's does, which
/// plays its own movement for it too (docs/specs/units.md "Spies") [guess: theirs leaves the outfit out, ours shows it].
pub fn look(unit: &Unit, shown: UnitKind, pose: Pose) -> UnitKind {
    if pose == Pose::SetFire && !super::sheets::plays(shown, pose) {
        unit.kind
    } else {
        shown
    }
}

/// The picture of `pose` (of `frames`) for the movements that start from their first, `thrown` when the unit was last
/// shoved (`SimClock::thrown`); None for the others (`art::frame_index`).
pub fn frame(
    pose: Pose,
    frames: usize,
    unit: &Unit,
    thrown: Option<Tick>,
    now: SimNow,
    alpha: f32,
) -> Option<usize> {
    let last = frames.checked_sub(1)?;
    let once = |share: f32| ((share.max(0.0) * frames as f32) as usize).min(last);
    match (pose, unit.action) {
        // One swing a piece cut and one a blow at a wall, whatever their lengths; a jump in or out of a vehicle.
        (Pose::Chop, Action::Chopping { left, .. } | Action::PickingUpWood { left, .. })
        | (Pose::Hack, Action::Hacking { left, .. })
        | (Pose::Jump, Action::Boarding { left, .. } | Action::Alighting { left, .. }) => {
            Some(once(progress(left, alpha)))
        }
        (Pose::TauntHide | Pose::TauntWave | Pose::TauntPunch, _) => {
            let (at, _) = unit.taunted()?;
            Some(once(now.turns_since(at) / TAUNT_DISPLAY.get() as f32))
        }
        (
            Pose::ShovedFall,
            Action::Challenge {
                role: Role::Carried { to },
                ..
            },
        ) => Some(once(carried(unit, to) / (SHOVED_TURNS * frames as f32))),
        (Pose::ShovedFall, _) => Some(thrown.map_or(0, |at| {
            once(now.turns_since(at) / (SHOVED_TURNS * frames as f32))
        })),
        // Each winner at its own moment, not all in step.
        (Pose::Victory, _) => {
            let secs = now.secs_in(Tick::ZERO, Ticks::secs(frames as u32));
            let at = secs * pose.fps() + seed(unit.id.raw()) * frames as f32;
            Some(at as usize % frames)
        }
        _ => None,
    }
}

/// Turns since someone carried out of a building to `to` was pulled out, from how far it still has to go.
fn carried(unit: &Unit, to: (u16, u16)) -> f32 {
    let (dx, dz) = (torus_delta(unit.x, to.0), torus_delta(unit.z, to.1));
    let left = (dx as f32).hypot(dz as f32) / CARRY_SPEED as f32;
    (CARRY_TICKS as f32 - left).max(0.0)
}

/// Whether `unit` is its own spirit, out of the body: drawn see-through, rising (`Unit::spirit_out`,
/// `Action::Spirit`).
pub fn is_spirit(unit: &Unit) -> bool {
    unit.spirit_out().is_some() || matches!(unit.action, Action::Spirit { climbing: true, .. })
}

/// Whether `unit` is being thrown by a challenger's shove (`Pose::ShovedFall` from when that began).
pub fn is_thrown(unit: &Unit) -> bool {
    matches!(
        unit.action,
        Action::Challenge {
            role: Role::Shoved,
            ..
        }
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use game_core::id::Id;
    use game_core::map::GameMap;
    use game_core::time::Countdown;

    fn unit(action: Action) -> Unit {
        let mut u = GameMap::sandbox_units().units[0].clone();
        u.action = action;
        u
    }

    fn at(turn: u32) -> SimNow {
        SimNow {
            tick: Tick::from_wire(turn),
            frac: 0.0,
        }
    }

    #[test]
    fn winners_cheer_and_the_stranded_reach_out() {
        let idle = unit(Action::Idle);
        assert_eq!(pose(Pose::Idle, &idle, true, None), Pose::Victory);
        assert_eq!(pose(Pose::Idle, &idle, false, None), Pose::Idle);
        assert_eq!(pose(Pose::Walk, &idle, true, None), Pose::Walk, "busy");
        let stranded = unit(Action::Stranded { to: (0, 0) });
        assert_eq!(pose(Pose::Idle, &stranded, false, None), Pose::Unreachable);
        assert_eq!(
            pose(Pose::CarryIdle, &stranded, false, None),
            Pose::CarryIdle,
            "its hands are full"
        );
    }

    #[test]
    fn balloons_are_pedalled_backwards_boats_forwards() {
        let u = unit(Action::Idle);
        let aboard = |v| pose(Pose::Pedal, &u, false, Some(v));
        assert_eq!(aboard(VehicleKind::Balloon), Pose::PedalBack);
        assert_eq!(aboard(VehicleKind::Boat), Pose::Pedal);
    }

    #[test]
    fn a_swing_starts_at_its_first_picture_and_ends_with_the_cut() {
        let chop = |left| {
            unit(Action::Chopping {
                tree: (0, 0),
                left: Countdown::with_left(Ticks::new(20), Ticks::new(left)),
            })
        };
        // Whatever the common clock says.
        for turn in [3, 100, 1234] {
            let f = |left| frame(Pose::Chop, 10, &chop(left), None, at(turn), 0.0);
            assert_eq!([f(20), f(10), f(1)], [Some(0), Some(5), Some(9)]);
        }
        let u = unit(Action::Hacking {
            building: Id::from_raw(1),
            left: Countdown::new(Ticks::new(8)),
            evicting: false,
        });
        assert_eq!(frame(Pose::Hack, 9, &u, None, at(77), 0.0), Some(0));
    }

    #[test]
    fn a_throw_plays_once_then_is_held() {
        let u = unit(Action::Challenge {
            challenge: Id::from_raw(1),
            role: Role::Shoved,
        });
        let f = |turn| {
            let thrown = Some(Tick::from_wire(50));
            frame(Pose::ShovedFall, 10, &u, thrown, at(turn), 0.0)
        };
        assert_eq!([f(50), f(54), f(90)], [Some(0), Some(4), Some(9)]);
        assert_eq!(
            frame(Pose::ShovedFall, 10, &u, None, at(50), 0.0),
            Some(0),
            "not noted yet: just begun"
        );
    }

    #[test]
    fn only_to_set_fire_does_a_disguised_spy_use_its_own_pictures() {
        let mut spy = unit(Action::Idle);
        spy.kind = UnitKind::Spy;
        let drawn = |pose| look(&spy, UnitKind::Brave, pose);
        assert_eq!(drawn(Pose::SetFire), UnitKind::Spy);
        assert_eq!(drawn(Pose::Walk), UnitKind::Brave);
        assert_eq!(drawn(Pose::Throw), UnitKind::Brave);
    }

    #[test]
    fn someone_pulled_out_falls_from_the_door_on() {
        let u = unit(Action::Idle);
        let ahead = |turns: i32| (u.x.wrapping_add((CARRY_SPEED * turns) as u16), u.z);
        assert_eq!(carried(&u, ahead(CARRY_TICKS)), 0.0);
        assert_eq!(carried(&u, ahead(8)), 10.0);
        assert_eq!(carried(&u, ahead(0)), CARRY_TICKS as f32);
    }

    #[test]
    fn winners_do_not_jump_in_step_and_other_poses_are_left_alone() {
        let map = GameMap::sandbox_units();
        let frames: Vec<_> = map
            .units
            .iter()
            .map(|u| frame(Pose::Victory, 8, u, None, at(10), 0.0))
            .collect();
        assert!(frames.iter().any(|f| *f != frames[0]), "{frames:?}");
        assert_eq!(
            frame(Pose::Walk, 13, &map.units[0], None, at(10), 0.0),
            None
        );
    }
}
