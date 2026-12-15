//! `SET_BUCKET_USAGE` / `SET_BUCKET_COUNT_FOR_SPELL` (rev/ai.md "AI script opcodes: buckets, NAV_CHECK, one-shots,
//! head triggers, flyby end"): a computer tribe's per-spell "recent casts" bucket. Each cast fills one, up to the
//! spell's most charges; one drains every `n * 64` turns; while it is full the AI may not cast that spell.

use crate::map::GameMap;
use crate::spell_book::SpellKind;
use crate::time::{Countdown, Ticks};
use crate::tribes::TribeId;

const SPELLS: usize = SpellKind::ALL.len();
/// One drain per `n` of these turns.
const DRAIN_TURNS: u32 = 64;

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Buckets {
    usage: bool,
    count: [u8; SPELLS],
    fill: [u8; SPELLS],
    drain: [Option<Countdown>; SPELLS],
}

impl Default for Buckets {
    fn default() -> Self {
        Buckets {
            usage: false,
            count: [1; SPELLS],
            fill: [0; SPELLS],
            drain: [None; SPELLS],
        }
    }
}

impl Buckets {
    pub fn set_usage(&mut self, on: bool) {
        self.usage = on;
    }

    pub fn set_count(&mut self, kind: SpellKind, n: i32) {
        self.count[kind.index()] = n.clamp(0, u8::MAX as i32) as u8;
    }

    fn period(&self, i: usize) -> Countdown {
        Countdown::new(Ticks::new(self.count[i] as u32 * DRAIN_TURNS))
    }

    /// A cast of `kind`, which holds at most `max` charges.
    pub fn note_cast(&mut self, kind: SpellKind, max: u8) {
        let i = kind.index();
        if !self.usage || self.fill[i] >= max {
            return;
        }
        self.fill[i] += 1;
        if self.drain[i].is_none() {
            self.drain[i] = Some(self.period(i));
        }
    }

    /// One turn.
    pub fn tick(&mut self) {
        if !self.usage {
            return;
        }
        for i in 0..SPELLS {
            let Some(drain) = &mut self.drain[i] else {
                continue;
            };
            if !drain.tick() {
                continue;
            }
            self.fill[i] = self.fill[i].saturating_sub(1);
            self.drain[i] = (self.fill[i] > 0).then(|| self.period(i));
        }
    }

    /// Whether the AI may cast `kind` now.
    pub fn allows(&self, kind: SpellKind, max: u8) -> bool {
        !self.usage || self.fill[kind.index()] < max
    }
}

impl GameMap {
    fn ai_max_charges(&self, owner: TribeId, kind: SpellKind) -> u8 {
        self.tribe_state
            .get(owner as usize)
            .and_then(|t| t.spells.slot(kind))
            .map_or(1, |s| s.stats.max_charges)
    }

    /// Whether `owner`'s bucket lets its AI cast `kind`; always for a human tribe.
    pub(crate) fn ai_bucket_allows(&self, owner: TribeId, kind: SpellKind) -> bool {
        let max = self.ai_max_charges(owner, kind);
        self.ai_index(owner)
            .is_none_or(|i| self.ai[i].buckets.allows(kind, max))
    }

    pub(crate) fn ai_bucket_note_cast(&mut self, owner: TribeId, kind: SpellKind) {
        let max = self.ai_max_charges(owner, kind);
        if let Some(i) = self.ai_index(owner) {
            self.ai[i].buckets.note_cast(kind, max);
        }
    }

    pub(crate) fn ai_buckets_mut(&mut self, owner: TribeId) -> Option<&mut Buckets> {
        let i = self.ai_index(owner)?;
        Some(&mut self.ai[i].buckets)
    }

    pub(crate) fn tend_ai_buckets(&mut self) {
        for ai in &mut self.ai {
            ai.buckets.tick();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BLAST: SpellKind = SpellKind::Blast;

    #[test]
    fn off_by_default_never_blocks_or_fills() {
        let mut b = Buckets::default();
        for _ in 0..10 {
            b.note_cast(BLAST, 2);
        }
        assert!(b.allows(BLAST, 2));
        b.set_usage(true);
        assert!(b.allows(BLAST, 2), "nothing filled while off");
    }

    #[test]
    fn full_at_the_spells_charges_and_drains_one_every_n_times_64_turns() {
        let mut b = Buckets::default();
        b.set_usage(true);
        b.set_count(BLAST, 2);
        b.note_cast(BLAST, 2);
        assert!(b.allows(BLAST, 2));
        b.note_cast(BLAST, 2);
        b.note_cast(BLAST, 2);
        assert!(!b.allows(BLAST, 2), "full at 2");
        for _ in 0..127 {
            b.tick();
        }
        assert!(!b.allows(BLAST, 2), "not drained yet");
        b.tick();
        assert!(b.allows(BLAST, 2), "one drained after 128 turns");
        b.note_cast(BLAST, 2);
        assert!(!b.allows(BLAST, 2));
        assert!(
            b.allows(SpellKind::Lightning, 2),
            "each spell its own bucket"
        );
    }

    #[test]
    fn the_timer_restarts_while_some_is_left_and_stops_when_empty() {
        let mut b = Buckets::default();
        b.set_usage(true);
        b.note_cast(BLAST, 4);
        b.note_cast(BLAST, 4);
        for _ in 0..64 {
            b.tick();
        }
        assert_eq!(b.fill[BLAST.index()], 1);
        assert!(b.drain[BLAST.index()].is_some());
        for _ in 0..64 {
            b.tick();
        }
        assert_eq!(b.fill[BLAST.index()], 0);
        assert!(b.drain[BLAST.index()].is_none());
    }
}
