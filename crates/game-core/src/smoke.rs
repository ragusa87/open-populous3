//! Smoke (rev/spells.md "Components": smoke 7/0x03, the building smokes 55 and 74-76), an effect only seen:
//! it does nothing to the world, the client draws it for its length. A burning building's structural hit gives off
//! damage smoke (`crate::fire`); the ashes of one destroyed smoke for as long as they are dark (`crate::ashes`).

use crate::effect::{Effect, EffectKind};
use crate::time::{Countdown, Ticks};
use crate::tribes::Owner;

/// How long a building's damage smoke lasts (a guess: the original's building smokes are not traced).
pub const DAMAGE_TICKS: Ticks = Ticks::new(36);

/// Damage smoke of a building of tribe `owner` standing at `at` (world units).
pub fn damage(owner: impl Into<Owner>, at: (u16, u16)) -> Effect {
    Effect::new(owner, at, Countdown::new(DAMAGE_TICKS), EffectKind::Smoke)
}

/// How long a destroyed building's ashes smoke: as long as they stay dark, and up to `ASHES_SPREAD` - 1 turns more
/// ("Building ashes" [exe]).
pub const ASHES_TICKS: Ticks = Ticks::new(crate::ashes::ASHES_FULL_TICKS);
const ASHES_SPREAD: u32 = 256;

/// The smoke over the ashes of a building of tribe `owner` that stood at `at` (world units).
pub fn ashes(owner: impl Into<Owner>, at: (u16, u16), rng: &mut crate::map::Lcg) -> Effect {
    let ticks = ASHES_TICKS + Ticks::new(rng.next_u32() % ASHES_SPREAD);
    Effect::new(owner, at, Countdown::new(ticks), EffectKind::AshSmoke)
}
