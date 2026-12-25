//! Spell statuses on a person (rev/reference.md "Unit record": flag bits, each with its timer). Shield and
//! bloodlust run out (`Timed`, rev/spell-art.md "Status markers over people", Blinking).

use crate::time::{Every, Tick};

/// A timer's step: `*_COUNT_X8` durations count steps of 8 turns.
pub const STEP: Every = Every::new(8);
/// `SHIELD_COUNT_X8` (file 180, exe 180): about 120 s.
pub const SHIELD_STEPS: u8 = 180;
/// `BLOODLUST_COUNT_X8` (file 180, exe 90).
pub const BLOODLUST_STEPS: u8 = 180;
/// The marker blinks while this many steps or fewer are left: the last 120 turns, 10 s.
pub const BLINK_STEPS: u8 = 15;
/// `INVISIBLE_COUNT_X8` (file and exe 180): about 120 s, same length as Shield and Bloodlust (docs/specs/spells.md).
pub const INVIS_STEPS: u8 = 180;
/// `HYPNO_COUNT_X8` (file and exe 55): 440 turns, 36.7 s (docs/specs/spells.md).
pub const HYPNO_STEPS: u8 = 55;
/// `GIVE_UP_AND_SULK`'s hypnotism re-roll (`0x41CA10`, rev/orders.md "GIVE_UP_AND_SULK"/`0x41CA10`):
/// the floor every re-rolled countdown starts from, plus a uniform random extra on top in
/// `GIVEUP_HYPNO_RANGE_MIN..=GIVEUP_HYPNO_RANGE_MAX` steps.
pub const GIVEUP_HYPNO_BASIS: u8 = 8;
pub const GIVEUP_HYPNO_RANGE_MIN: u32 = 0;
pub const GIVEUP_HYPNO_RANGE_MAX: u32 = 63;
/// `SHIELD_NUM_PEOPLE`, `BLOODLUST_NUM_PEOPLE`, `INVIS_NUM_PEOPLE`, `HYPNO_NUM_PEOPLE` (file 6 each): nearest
/// people touched per cast (docs/specs/spells.md).
pub const SHIELD_NUM_PEOPLE: u32 = 6;
pub const BLOODLUST_NUM_PEOPLE: u32 = 6;
pub const INVIS_NUM_PEOPLE: u32 = 6;
pub const HYPNO_NUM_PEOPLE: u32 = 6;
/// `BLOODLUST_HEALTH_X` (file and exe 3): a bloodlusted defender takes `>> 3` (÷8) of an incoming blow or bolt
/// (combat.md "Fight numbers"); the attacker's own ×3 (`combat::BLOODLUST_STRENGTH`, `firebolt::BLOODLUST_DAMAGE`)
/// and this apply independently when both sides are bloodlusted (confirmed, docs/plans/spells.md).
pub const BLOODLUST_HEALTH_SHIFT: u16 = 3;
/// `GHOST_ARMY_MAX` (file and exe 60): a tribe's living ghosts, all kinds together; a cast past this culls one
/// existing ghost of the same count-tier (brave/shaman/specialist, `kind_stats::GhostCast`) instead of refusing
/// (`ghost_army.rs`).
pub const GHOST_ARMY_MAX: u32 = 60;

/// A status that runs out: the steps left, none when off.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Timed(u8);

impl Timed {
    pub fn steps(n: u8) -> Self {
        Timed(n)
    }

    pub fn is_on(self) -> bool {
        self.0 > 0
    }

    pub fn steps_left(self) -> u8 {
        self.0
    }

    /// Whether its marker shows at `now` on a person at `phase`: always until its last `BLINK_STEPS`, then 2 turns
    /// on, 2 off, as in the original ("Status markers over people").
    pub fn shown(self, now: Tick, phase: u32) -> bool {
        self.is_on() && (self.0 > BLINK_STEPS || now.to_wire().wrapping_add(phase) & 2 == 0)
    }

    /// Whether an invisible person of the player's is drawn see-through at `now`: always until its last 23 steps,
    /// then blinking faster and faster (rev/spell-art.md "Poses, invisibility, cursors and spell art").
    pub fn seen_through(self, now: Tick) -> bool {
        let mask = match self.0 {
            0 => return false,
            1..=5 => 1,
            6..=13 => 2,
            14..=23 => 4,
            _ => return true,
        };
        now.to_wire() & mask != 0
    }

    fn step(&mut self) {
        self.0 = self.0.saturating_sub(1);
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Statuses {
    /// Besides running out, ended (`Unit::show_itself`) by a fight, for both in it, an attack order on a building, a
    /// spy's arson, a preacher's strike and a firewarrior's shot; not by a pre-fight.
    pub invisible: Timed,
    pub shield: Timed,
    pub bloodlust: Timed,
    pub hypnotized: Timed,
    /// The tribe to revert to once `hypnotized` runs out (`GameMap::revert_expired_hypnosis`), unless that tribe
    /// is wiped out by then (`GameMap::tribe_wiped_out`), when the change stays permanent. Only meaningful while
    /// `hypnotized.is_on()`; `change_owner` (hypnotized away again, or for any other reason) clears both together.
    pub hypnotized_from: Option<crate::tribes::TribeId>,
    /// A Ghost Army copy: no real unit.
    pub ghost: bool,
    /// A spy's disguise (`disguise.rs`): lost with the rest on a change of tribe, so hypnotism both ways.
    pub disguise: Option<crate::disguise::Disguise>,
}

impl Statuses {
    pub fn is_none(self) -> bool {
        self == Statuses::default()
    }

    /// One turn at `now` for a person at `phase`: on its `STEP`, each running timer loses a step; a disguise settles
    /// a turn every turn.
    pub fn tick(&mut self, now: Tick, phase: u32) {
        if STEP.fires(now, phase) {
            self.shield.step();
            self.bloodlust.step();
            self.invisible.step();
            self.hypnotized.step();
        }
        if let Some(d) = self.disguise.as_mut() {
            d.tick();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invisibility_blinks_faster_and_faster_near_its_end() {
        let blinks = |steps: u8| {
            let seen: Vec<bool> = (0..16)
                .map(|t| Timed::steps(steps).seen_through(Tick::from_wire(t)))
                .collect();
            seen.windows(2).filter(|w| w[0] != w[1]).count()
        };
        assert_eq!([0, 24, 14, 6, 1].map(blinks), [0, 0, 3, 7, 15]);
        assert!(Timed::steps(24).seen_through(Tick::ZERO));
        assert!(!Timed::default().seen_through(Tick::from_wire(7)));
    }

    #[test]
    fn none_by_default() {
        assert!(Statuses::default().is_none());
        assert!(
            !Statuses {
                shield: Timed::steps(1),
                ..Statuses::default()
            }
            .is_none()
        );
    }

    #[test]
    fn a_step_every_8_turns_at_the_persons_phase_until_it_runs_out() {
        let mut s = Statuses {
            shield: Timed::steps(SHIELD_STEPS),
            bloodlust: Timed::steps(2),
            ..Statuses::default()
        };
        let run = |s: &mut Statuses, turns: std::ops::Range<u32>| {
            turns.for_each(|n| s.tick(Tick::from_wire(n), 3))
        };
        run(&mut s, 1..5);
        assert_eq!(
            s.shield.steps_left(),
            SHIELD_STEPS,
            "its first step is on turn 5 (5 + 3 = 8)"
        );
        run(&mut s, 5..6);
        assert_eq!(
            (s.shield.steps_left(), s.bloodlust.steps_left()),
            (SHIELD_STEPS - 1, 1)
        );
        run(&mut s, 6..14);
        assert!(!s.bloodlust.is_on(), "ran out");
        let last = 5 + 8 * (SHIELD_STEPS as u32 - 1);
        run(&mut s, 14..last);
        assert_eq!(s.shield.steps_left(), 1);
        run(&mut s, last..last + 1);
        assert!(s.is_none(), "about 120 s");
    }

    #[test]
    fn blinks_2_turns_on_2_off_in_its_last_steps_each_person_at_its_phase() {
        let shown = |t: Timed, phase: u32| {
            (0..8)
                .map(|n| t.shown(Tick::from_wire(n), phase))
                .collect::<Vec<_>>()
        };
        assert!(
            shown(Timed::steps(BLINK_STEPS + 1), 0).iter().all(|&s| s),
            "steady until the last steps"
        );
        assert_eq!(
            shown(Timed::steps(BLINK_STEPS), 0),
            [true, true, false, false, true, true, false, false]
        );
        assert_eq!(
            shown(Timed::steps(1), 1),
            [true, false, false, true, true, false, false, true],
            "another phase"
        );
        assert!(shown(Timed::default(), 0).iter().all(|&s| !s), "off");
    }
}
