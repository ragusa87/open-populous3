//! Prayer gauges (docs/specs/worship.md, traced in rev/worship.md "The gauge"): counted in the
//! original's own units, `needed²` per unit of the level's `PrayTime`, so its integer rounding is the same. They
//! update on `RHYTHM`, filling on a soft curve of how many pray out of how many the place needs, and drain
//! linearly when nobody prays.

use crate::time::Every;

/// The gauge only moves every 4 turns (`class_counter & 3 == 0` [exe]), the same turns for every
/// gauge at once (phase 0).
pub const RHYTHM: Every = Every::new(4);

/// Steps per `PrayTime` unit for a place that needs `needed` (`C²` [exe]): a full group fills one unit an update,
/// and nobody praying drains one.
pub fn unit(needed: u16) -> u32 {
    let c = needed.max(1) as u32;
    c * c
}

/// Steps of a full gauge.
pub fn full(pray_time: u16, needed: u16) -> u32 {
    pray_time as u32 * unit(needed)
}

/// Steps gained an update with `praying` counted out of `needed`: `C² / (C − n + 1)²`, `n` capped at
/// `C` [exe].
pub fn gain(praying: u16, needed: u16) -> u32 {
    if praying == 0 {
        return 0;
    }
    let needed = needed.max(1);
    let short = (needed - praying.min(needed) + 1) as u32;
    unit(needed) / (short * short)
}

/// The gauge after one update: filling with `praying` out of `needed` (capped at `full`), or draining one
/// `unit` when nobody prays. Call only on `RHYTHM`'s ticks.
pub fn step(steps: u32, praying: u16, needed: u16, full: u32) -> u32 {
    if praying == 0 {
        steps.saturating_sub(unit(needed))
    } else {
        (steps + gain(praying, needed)).min(full)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_soft_curve_of_who_prays() {
        assert_eq!(gain(8, 8), 64);
        assert_eq!(gain(12, 8), 64, "more than needed: no faster");
        assert_eq!(gain(7, 8), 16, "25 %");
        assert_eq!(gain(6, 8), 7, "about 11 %");
        assert_eq!(gain(5, 8), 4, "about 6 %");
        assert_eq!(gain(4, 8), 2, "about 3 %");
        assert_eq!(gain(1, 8), 1, "about 1.6 %");
        assert_eq!(gain(1, 16), 1, "a lone prayer still moves");
        assert_eq!(gain(0, 8), 0);
        assert_eq!(gain(1, 0), 1, "no count: one is enough");
    }

    #[test]
    fn rounds_as_the_original_in_its_own_units() {
        assert_eq!(gain(2, 5), 1, "25 / 16: 4 % of a unit, not 256 / 16's 6 %");
        assert_eq!(gain(1, 3), 1, "9 / 9");
        assert_eq!(full(64, 8), 64 * 64);
    }

    #[test]
    fn fills_up_to_full_and_drains_linearly() {
        assert_eq!(step(0, 8, 8, 1000), 64);
        assert_eq!(step(990, 8, 8, 1000), 1000, "capped");
        assert_eq!(step(1000, 0, 8, 1000), 1000 - 64);
        assert_eq!(step(50, 0, 8, 1000), 0);
        assert_eq!(
            step(500, 0, 1, 1000),
            499,
            "a unit a update, as fast as a full group fills it"
        );
    }

    #[test]
    fn the_rhythm_fires_every_4_turns() {
        use crate::time::Tick;
        let fired = (0..12u32)
            .filter(|&t| RHYTHM.fires(Tick::from_wire(t), 0))
            .collect::<Vec<_>>();
        assert_eq!(fired, [0, 4, 8]);
    }
}
