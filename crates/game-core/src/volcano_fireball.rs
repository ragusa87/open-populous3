//! The fireballs a volcano throws (rev/fire.md "Volcano fireballs"): each flies from its own random kick, gravity
//! alone bending it, until it meets the ground, wherever that is; there, sea or land, it burns whatever stands on the
//! cell (`WorldEvent::BurnCell`, never a fire of its own on bare ground), pushes people with a simple blast that
//! panics no one, and bursts. A small and a big one differ only in looks.

use crate::angle::{Angle, TURN};
use crate::effect::{Effect, EffectKind};
use crate::event::WorldEvent;
use crate::map::{GameMap, Lcg};
use crate::time::{Countdown, Ticks};
use crate::tribes::Owner;
use crate::unit::cell_of;
use pop3_format::WORLD_UNITS_PER_CELL;

/// Its kick: world units a turn along a random heading, height units a turn up, each a base and a random part.
pub const KICK_OUT: (i32, u32) = (96, 128);
pub const KICK_UP: (i32, u32) = (256, 128);
/// Vertical speed lost a turn.
pub const GRAVITY: i32 = 32;
/// How long the burst where it lands shows, a small one's and a big one's.
pub const BURST_TICKS: Ticks = Ticks::new(14);
pub const BIG_BURST_TICKS: Ticks = Ticks::new(16);

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct VolcanoFireball {
    pub owner: Owner,
    pub big: bool,
    /// Where it is: world units and height.
    pub at: (u16, u16),
    pub height: i32,
    /// World units a turn along x and z, height units a turn up.
    pub vel: (i32, i32, i32),
}

impl VolcanoFireball {
    /// Thrown from `at`, `height` high, with a random kick.
    pub fn thrown(
        owner: Owner,
        big: bool,
        at: (u16, u16),
        height: i32,
        rng: &mut Lcg,
    ) -> VolcanoFireball {
        let mut roll = |(base, spread): (i32, u32)| base + (rng.next_u32() % spread) as i32;
        let (out, up) = (roll(KICK_OUT), roll(KICK_UP));
        let (dx, dz) = crate::steer::step(Angle::new(rng.next_u32() % TURN), out);
        VolcanoFireball {
            owner,
            big,
            at,
            height,
            vel: (dx, dz, up),
        }
    }

    /// One turn of flight.
    fn fly(&mut self) {
        self.vel.2 -= GRAVITY;
        self.at = (
            self.at.0.wrapping_add(self.vel.0 as u16),
            self.at.1.wrapping_add(self.vel.1 as u16),
        );
        self.height += self.vel.2;
    }
}

impl GameMap {
    /// Every volcano fireball flies a turn; those that met the ground land and are gone.
    pub(crate) fn tend_volcano_fireballs(&mut self) -> Vec<WorldEvent> {
        let mut balls = std::mem::take(&mut self.volcano_fireballs);
        let mut events = Vec::new();
        for (_, ball) in balls.iter_mut() {
            ball.fly();
        }
        balls.retain(|_, ball| {
            let (x, z) = ball.at;
            let ground = self
                .terrain
                .height_at(x as u32, z as u32, WORLD_UNITS_PER_CELL);
            let flying = ball.height > ground;
            if !flying {
                events.extend(self.volcano_landing(ball));
            }
            flying
        });
        self.volcano_fireballs = balls;
        events
    }

    fn volcano_landing(&self, ball: &VolcanoFireball) -> Vec<WorldEvent> {
        let cell = (cell_of(ball.at.0), cell_of(ball.at.1));
        let burst = if ball.big {
            BIG_BURST_TICKS
        } else {
            BURST_TICKS
        };
        let mut events = vec![
            WorldEvent::SpawnEffect(crate::blast::effect_with(
                ball.owner,
                ball.at,
                crate::blast::BlastConfig::TRAILING,
            )),
            WorldEvent::SpawnEffect(Effect::new(
                ball.owner,
                ball.at,
                Countdown::new(burst),
                EffectKind::Explosion,
            )),
        ];
        if self.flammable(cell) {
            events.push(WorldEvent::BurnCell { cell });
        }
        events
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::id::Id;
    use crate::terrain::Heightmap;
    use crate::tribes::TribeId;
    use crate::unit::{isqrt, torus_delta};

    const AT: (u16, u16) = (64 * 512, 64 * 512);

    fn flat(height: u16) -> GameMap {
        let mut terrain = Heightmap::new(128);
        for (x, z) in (0..128).flat_map(|z| (0..128).map(move |x| (x, z))) {
            terrain.set(x, z, height);
        }
        GameMap::bare("volcano-fireball-test", terrain, Vec::new())
    }

    #[test]
    fn lands_3_to_10_cells_out_after_15_to_24_turns_on_flat_ground() {
        for seed in 1..60 {
            let mut map = flat(200);
            let mut rng = Lcg(seed);
            let ball =
                VolcanoFireball::thrown(TribeId::Blue.into(), seed % 2 == 0, AT, 200, &mut rng);
            map.volcano_fireballs.insert(Id::from_raw(1), ball);
            let turns = (1..100).find(|_| !map.tend_volcano_fireballs().is_empty());
            assert!((15..=24).contains(&turns.unwrap()), "{turns:?}");
        }
        let mut map = flat(200);
        let mut rng = Lcg(7);
        let ball = VolcanoFireball::thrown(TribeId::Blue.into(), false, AT, 200, &mut rng);
        map.volcano_fireballs.insert(Id::from_raw(1), ball);
        while !map.volcano_fireballs.is_empty() {
            map.tick();
        }
        let (_, e) = map.effects.iter().next().expect("landed");
        let (dx, dz) = (torus_delta(AT.0, e.x), torus_delta(AT.1, e.z));
        let out = isqrt((dx * dx + dz * dz) as u32);
        assert!((2 * 512..=11 * 512).contains(&out), "{out}");
    }

    #[test]
    fn lights_no_fire_of_its_own_on_bare_ground_and_blasts_the_sea_too() {
        for height in [0, 200] {
            let map = flat(height);
            let ball = VolcanoFireball {
                owner: TribeId::Blue.into(),
                big: true,
                at: AT,
                height: 0,
                vel: (0, 0, 0),
            };
            let landed = map.volcano_landing(&ball);
            assert!(
                matches!(&landed[..], [WorldEvent::SpawnEffect(blast), WorldEvent::SpawnEffect(burst)]
                    if matches!(blast.kind, EffectKind::SimpleBlast(_)) && burst.kind == EffectKind::Explosion),
                "{landed:?}"
            );
        }
    }
}
